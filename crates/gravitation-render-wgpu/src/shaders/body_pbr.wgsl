struct StarLight {
    pos_lum: vec4<f32>,   // xyz = camera-relative position, w = luminosity_solar
    color_pad: vec4<f32>, // rgb = linear color, w = unused
};

struct BodyFrameUniforms {
    view_proj: mat4x4<f32>,
    eye_rel: vec4<f32>,       // xyz = camera eye rel position, w = time_sec
    saturn_pos_rad: vec4<f32>, // xyz = Saturn rel pos, w = physical/display radius (0 if none)
    stars: array<StarLight, 4>,
    star_count: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
};

struct BodyInstance {
    pos_radius: vec4<f32>,     // xyz = rel pos, w = display radius
    color_emissive: vec4<f32>, // rgb = linear tint/accent, w = emissive strength
    params: vec4<f32>,         // x = spin_phase, y = axial_tilt_rad, z = tex_index (-1 proc), w = body_kind_code
    extra: vec4<f32>,          // x = temp_k, y = selected (0/1), z = magnetic_tilt, w = luminosity
    orientation: vec4<f32>,    // x = precession_rad
};

@group(0) @binding(0) var<uniform> frame: BodyFrameUniforms;
@group(0) @binding(1) var<uniform> body: BodyInstance;
@group(1) @binding(0) var planet_tex: texture_2d_array<f32>;
@group(1) @binding(1) var planet_samp: sampler;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) local_pos: vec3<f32>,
};

fn rot_z(v: vec3<f32>, a: f32) -> vec3<f32> {
    let s = sin(a);
    let c = cos(a);
    return vec3<f32>(v.x * c - v.y * s, v.x * s + v.y * c, v.z);
}

fn rot_x(v: vec3<f32>, a: f32) -> vec3<f32> {
    let s = sin(a);
    let c = cos(a);
    return vec3<f32>(v.x, v.y * c - v.z * s, v.y * s + v.z * c);
}

@vertex
fn vs_main(in: VsIn) -> VsOut {
    let spun = rot_z(in.pos, body.params.x);
    let tilted = rot_x(spun, body.params.y);
    let oriented = rot_z(tilted, body.orientation.x);
    let n_spun = rot_z(in.normal, body.params.x);
    let n_tilted = rot_x(n_spun, body.params.y);
    let n_oriented = rot_z(n_tilted, body.orientation.x);

    let world = body.pos_radius.xyz + oriented * body.pos_radius.w;
    var out: VsOut;
    out.clip_pos = frame.view_proj * vec4<f32>(world, 1.0);
    out.world_pos = world;
    out.world_normal = normalize(n_oriented);
    out.uv = in.uv;
    out.local_pos = in.pos;
    return out;
}

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn saturn_ring_shadow(world_pos: vec3<f32>, light_dir: vec3<f32>, tilt: f32) -> f32 {
    // Transform hit point and ray into Saturn's un-tilted ring frame (ring plane is z = 0).
    let rel = world_pos - body.pos_radius.xyz;
    let p_local = rot_x(rel, -tilt);
    let d_local = rot_x(light_dir, -tilt);
    if (abs(d_local.z) < 1e-4) {
        return 1.0;
    }
    let t = -p_local.z / d_local.z;
    if (t <= 0.0) {
        return 1.0;
    }
    let hit = p_local + d_local * t;
    let r_norm = length(hit.xy) / max(body.pos_radius.w, 1e-6);
    if (r_norm < 1.24 || r_norm > 2.35) {
        return 1.0;
    }
    // Cassini Division (1.94..2.06) and Encke Gap (2.22..2.26) let sunlight pass cleanly.
    if ((r_norm > 1.94 && r_norm < 2.06) || (r_norm > 2.22 && r_norm < 2.26)) {
        return 0.94;
    }
    let band = 0.28 + 0.22 * sin(r_norm * 42.0);
    return clamp(band, 0.18, 0.65);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let v = normalize(frame.eye_rel.xyz - in.world_pos);
    let ndotv = clamp(dot(n, v), 0.0, 1.0);
    let tex_idx = i32(round(body.params.z));
    let kind_code = i32(round(body.params.w));
    let time = frame.eye_rel.w;

    // Black Hole: pitch-black event horizon shadow + luminous 1.5 r_s photon ring.
    if (kind_code == 9) {
        let rim = pow(1.0 - ndotv, 4.8);
        let swirl = 0.78 + 0.22 * sin(atan2(in.local_pos.y, in.local_pos.x) * 6.0 - time * 2.2);
        let photon_color = vec3<f32>(1.65, 0.92, 0.42) * rim * swirl * 2.8;
        let core_mask = smoothstep(0.05, 0.26, 1.0 - ndotv);
        var out_bh = photon_color * core_mask;
        if (body.extra.y > 0.5) {
            out_bh += vec3<f32>(0.25, 0.75, 1.0) * pow(1.0 - ndotv, 3.0) * 0.6;
        }
        return vec4<f32>(out_bh, 1.0);
    }

    // Stars & emissive compact remnants (Blue Giant, Sun, Red Dwarf, White Dwarf, Neutron Star, Pulsar).
    let is_emissive = body.color_emissive.w > 0.01;
    if (is_emissive) {
        var base_col = body.color_emissive.rgb;
        if (tex_idx >= 0) {
            let drift_uv = vec2<f32>(in.uv.x + time * 0.004, in.uv.y);
            let tex_col = textureSample(planet_tex, planet_samp, drift_uv, tex_idx).rgb;
            let gran = 0.85 + 0.30 * noise2(in.uv * 28.0 + vec2<f32>(time * 0.08, -time * 0.05));
            base_col = mix(base_col, tex_col * vec3<f32>(1.25, 1.05, 0.85), 0.78) * gran;
        } else {
            let plasma = 0.78 + 0.35 * noise2(in.uv * 22.0 + vec2<f32>(time * 0.12, time * 0.07));
            base_col *= plasma;
        }
        let limb = 0.42 + 0.58 * pow(ndotv, 0.45);
        let corona_rim = pow(1.0 - ndotv, 2.6) * body.color_emissive.rgb * 1.15;
        var out_star = base_col * limb * body.color_emissive.w + corona_rim;

        // Pulsar magnetic pole hotspots.
        if (kind_code == 8) {
            let pole_axis = normalize(vec3<f32>(sin(body.extra.z), 0.0, cos(body.extra.z)));
            let pole = pow(abs(dot(normalize(in.local_pos), pole_axis)), 18.0);
            out_star += vec3<f32>(1.2, 2.2, 3.2) * pole * 2.5;
        }
        // Magnetar ultra-magnetized dipole glow & starquake flare pulses.
        if (kind_code == 14) {
            let pole_axis = normalize(vec3<f32>(sin(body.extra.z), 0.0, cos(body.extra.z)));
            let pole = pow(abs(dot(normalize(in.local_pos), pole_axis)), 10.0);
            let quake = pow(0.5 + 0.5 * sin(time * 5.0), 6.0);
            out_star += vec3<f32>(2.8, 0.9, 3.6) * (pole * 2.2 + quake * 1.4);
        }

        if (body.extra.y > 0.5) {
            out_star += vec3<f32>(0.3, 0.9, 1.0) * pow(1.0 - ndotv, 3.0) * 0.7;
        }
        return vec4<f32>(out_star, 1.0);
    }

    // Lit PBR planets and moons.
    var albedo = body.color_emissive.rgb;
    if (tex_idx >= 0) {
        albedo = textureSample(planet_tex, planet_samp, in.uv, tex_idx).rgb;
    }

    // Earth climate state (Frozen < 273 K, Living 273-373 K, Molten Lava > 373 K) & clouds.
    var cloud_alpha = 0.0;
    var freeze_factor = 0.0;
    var boil_factor = 0.0;
    var lava_emit = vec3<f32>(0.0);
    if (kind_code == 5) {
        let temp_k = body.extra.x;
        freeze_factor = 1.0 - smoothstep(235.0, 273.0, temp_k);
        boil_factor = smoothstep(355.0, 430.0, temp_k);
        // Subtract time offset so cloud features advance toward increasing u (west -> east).
        let cloud_uv = vec2<f32>(in.uv.x - time * 0.0025, in.uv.y);
        let clouds = textureSample(planet_tex, planet_samp, cloud_uv, 3).rgb;
        cloud_alpha = smoothstep(0.28, 0.78, clouds.r) * 0.78 * (1.0 - boil_factor);
        albedo = mix(albedo, vec3<f32>(0.86, 0.93, 1.0), freeze_factor * 0.84);
        albedo = mix(albedo, vec3<f32>(0.16, 0.08, 0.06), boil_factor * 0.88);
        albedo = mix(albedo * (1.0 - cloud_alpha * 0.25), vec3<f32>(0.94, 0.96, 1.0), cloud_alpha);

        let crack_a = abs(sin(in.local_pos.x * 13.0 + sin(in.local_pos.y * 9.0 + time * 0.18) * 1.4));
        let crack_b = abs(cos(in.local_pos.z * 15.0 + cos(in.local_pos.x * 11.0) * 1.2));
        let vein = smoothstep(0.08, 0.0, crack_a * crack_b);
        lava_emit = mix(vec3<f32>(1.0, 0.33, 0.05), vec3<f32>(1.0, 0.82, 0.40), vein)
            * vein * boil_factor * 2.2
            + vec3<f32>(1.0, 0.30, 0.07) * boil_factor * 0.22;
    }

    // Accumulate lighting from up to 4 stars in the system.
    var lit = albedo * 0.055; // faint galactic ambient so night sides remain legible
    var primary_ndotl = 0.0;
    let count = min(frame.star_count, 4u);
    for (var i = 0u; i < count; i = i + 1u) {
        let s = frame.stars[i];
        let to_star = s.pos_lum.xyz - in.world_pos;
        let l = normalize(to_star);
        var ndotl = max(dot(n, l), 0.0);
        if (kind_code == 11 && ndotl > 0.0) {
            ndotl *= saturn_ring_shadow(in.world_pos, l, body.params.y);
        }
        if (i == 0u) {
            primary_ndotl = ndotl;
        }
        let h = normalize(l + v);
        let spec_pow = select(18.0, 56.0, kind_code == 5);
        let spec_str = select(0.06, 0.34 * (1.0 - cloud_alpha), kind_code == 5);
        let spec = pow(max(dot(n, h), 0.0), spec_pow) * spec_str * step(0.01, ndotl);
        let lum_boost = clamp(0.65 + 0.35 * log2(1.0 + max(s.pos_lum.w, 0.0)), 0.55, 2.1);
        lit += (albedo * ndotl * 1.15 + vec3<f32>(spec)) * s.color_pad.rgb * lum_boost;
    }

    // Earth night-side city lights, lava emission, & warm twilight terminator.
    if (kind_code == 5) {
        let night = smoothstep(0.12, -0.18, primary_ndotl);
        let city_mask = smoothstep(0.84, 0.96, noise2(in.uv * 85.0))
            * (1.0 - cloud_alpha * 0.8)
            * (1.0 - boil_factor);
        lit += vec3<f32>(1.0, 0.72, 0.36) * night * city_mask * 0.35;
        let twilight = exp(-pow(primary_ndotl * 6.0, 2.0)) * pow(1.0 - ndotv, 2.2);
        lit += vec3<f32>(0.95, 0.42, 0.22) * twilight * 0.28 * (1.0 - freeze_factor * 0.6);
        lit += lava_emit;
    }

    // Atmospheric Rayleigh Fresnel rim.
    if (kind_code == 5) {
        let atmo_col = mix(vec3<f32>(0.28, 0.62, 1.0), vec3<f32>(0.68, 0.92, 1.0), freeze_factor);
        lit += atmo_col * pow(1.0 - ndotv, 3.2) * (0.28 + 0.72 * primary_ndotl) * 0.85 * (1.0 - boil_factor * 0.7);
    } else if (kind_code == 11) {
        lit += vec3<f32>(0.96, 0.82, 0.52) * pow(1.0 - ndotv, 3.4) * (0.25 + 0.75 * primary_ndotl) * 0.55;
    } else if (kind_code == 4) {
        lit += vec3<f32>(0.92, 0.68, 0.45) * pow(1.0 - ndotv, 3.4) * (0.25 + 0.75 * primary_ndotl) * 0.48;
    } else if (kind_code == 15) {
        lit += vec3<f32>(0.98, 0.80, 0.48) * pow(1.0 - ndotv, 3.1) * (0.28 + 0.72 * primary_ndotl) * 0.62;
    } else if (kind_code == 16) {
        lit += vec3<f32>(0.90, 0.46, 0.28) * pow(1.0 - ndotv, 3.8) * (0.20 + 0.80 * primary_ndotl) * 0.34;
    } else if (kind_code == 17) {
        lit += vec3<f32>(0.58, 0.90, 0.94) * pow(1.0 - ndotv, 3.3) * (0.26 + 0.74 * primary_ndotl) * 0.50;
    } else if (kind_code == 18) {
        lit += vec3<f32>(0.30, 0.56, 1.0) * pow(1.0 - ndotv, 3.1) * (0.26 + 0.74 * primary_ndotl) * 0.60;
    }

    if (body.extra.y > 0.5) {
        lit += vec3<f32>(0.25, 0.88, 1.0) * pow(1.0 - ndotv, 3.0) * 0.65;
    }

    return vec4<f32>(lit, 1.0);
}
