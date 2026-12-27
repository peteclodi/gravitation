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

@group(0) @binding(0) var<uniform> frame: BodyFrameUniforms;
@group(1) @binding(0) var planet_tex: texture_2d_array<f32>;
@group(1) @binding(1) var planet_samp: sampler;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) inst_pos_radius: vec4<f32>,     // xyz = rel pos, w = display radius
    @location(4) inst_color_emissive: vec4<f32>, // rgb = linear tint/accent, w = emissive strength
    @location(5) inst_params: vec4<f32>,         // x = spin_phase, y = axial_tilt_rad, z = tex_index, w = body_kind_code
    @location(6) inst_extra: vec4<f32>,          // x = temp_k, y = selected, z = magnetic_tilt, w = luminosity
    @location(7) inst_orientation: vec4<f32>,    // x = precession_rad
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) local_pos: vec3<f32>,
    @location(4) @interpolate(flat) inst_pos_radius: vec4<f32>,
    @location(5) @interpolate(flat) inst_color_emissive: vec4<f32>,
    @location(6) @interpolate(flat) inst_params: vec4<f32>,
    @location(7) @interpolate(flat) inst_extra: vec4<f32>,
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
    let spun = rot_z(in.pos, in.inst_params.x);
    let tilted = rot_x(spun, in.inst_params.y);
    let oriented = rot_z(tilted, in.inst_orientation.x);
    let n_spun = rot_z(in.normal, in.inst_params.x);
    let n_tilted = rot_x(n_spun, in.inst_params.y);
    let n_oriented = rot_z(n_tilted, in.inst_orientation.x);

    let world = in.inst_pos_radius.xyz + oriented * in.inst_pos_radius.w;
    var out: VsOut;
    out.clip_pos = frame.view_proj * vec4<f32>(world, 1.0);
    out.world_pos = world;
    out.world_normal = normalize(n_oriented);
    out.uv = in.uv;
    out.local_pos = in.pos;
    out.inst_pos_radius = in.inst_pos_radius;
    out.inst_color_emissive = in.inst_color_emissive;
    out.inst_params = in.inst_params;
    out.inst_extra = in.inst_extra;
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

fn hash31(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let n000 = hash31(i + vec3<f32>(0.0, 0.0, 0.0));
    let n100 = hash31(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash31(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash31(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash31(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash31(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash31(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash31(i + vec3<f32>(1.0, 1.0, 1.0));
    let x00 = mix(n000, n100, u.x);
    let x10 = mix(n010, n110, u.x);
    let x01 = mix(n001, n101, u.x);
    let x11 = mix(n011, n111, u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z);
}

fn fbm3_2oct(p: vec3<f32>) -> f32 {
    return 0.5 * noise3(p) + 0.25 * noise3(p * 2.03);
}

fn fbm3_3oct(p: vec3<f32>) -> f32 {
    return 0.5 * noise3(p) + 0.25 * noise3(p * 2.03) + 0.125 * noise3(p * 4.12);
}

// Compute procedural surface color for the 5 new major moons (Io, Europa, Ganymede, Callisto, Titan).
fn procedural_moon_albedo(kind_code: i32, lp: vec3<f32>, time: f32, uv_footprint: f32) -> vec3<f32> {
    if (uv_footprint > 0.035) {
        if (kind_code == 19) { return vec3<f32>(0.85, 0.72, 0.22); }
        if (kind_code == 20) { return vec3<f32>(0.86, 0.83, 0.78); }
        if (kind_code == 21) { return vec3<f32>(0.54, 0.50, 0.45); }
        if (kind_code == 22) { return vec3<f32>(0.34, 0.31, 0.28); }
        return vec3<f32>(0.83, 0.59, 0.27);
    }
    let dir = normalize(lp);
    let n1 = fbm3_2oct(dir * 5.2);
    let n2 = fbm3_2oct(dir * 13.5 + vec3<f32>(2.4, -1.7, 3.1));

    // Io (19): volcanic sulfur plains, rust silicate patches, dark calderas
    if (kind_code == 19) {
        let sulfur = mix(vec3<f32>(0.78, 0.66, 0.16), vec3<f32>(0.96, 0.88, 0.34), smoothstep(0.28, 0.72, n1));
        let rust = vec3<f32>(0.74, 0.36, 0.12);
        var col = mix(sulfur, rust, smoothstep(0.55, 0.78, n2) * 0.72);
        let caldera = smoothstep(0.76, 0.84, noise3(dir * 16.0));
        col = mix(col, vec3<f32>(0.09, 0.06, 0.04), caldera * 0.88);
        return col;
    }
    // Europa (20): bright water-ice crust crisscrossed with reddish-brown tectonic lineae
    if (kind_code == 20) {
        let ice = mix(vec3<f32>(0.80, 0.78, 0.74), vec3<f32>(0.96, 0.94, 0.90), smoothstep(0.2, 0.8, n1));
        let ridge_a = abs(sin(dot(dir, vec3<f32>(18.0, 9.0, -13.0)) + n1 * 4.2));
        let ridge_b = abs(sin(dot(dir, vec3<f32>(-11.0, 21.0, 7.0)) + n2 * 3.8));
        let crack = smoothstep(0.14, 0.0, ridge_a) + smoothstep(0.12, 0.0, ridge_b);
        return mix(ice, vec3<f32>(0.54, 0.34, 0.22), clamp(crack * 0.55, 0.0, 0.78));
    }
    // Ganymede (21): dark ancient cratered regio vs pale grooved icy plains
    if (kind_code == 21) {
        let dark_regio = vec3<f32>(0.32, 0.28, 0.24);
        let grooved_ice = mix(vec3<f32>(0.62, 0.59, 0.54), vec3<f32>(0.80, 0.76, 0.70), smoothstep(0.3, 0.8, n2));
        return mix(dark_regio, grooved_ice, smoothstep(0.38, 0.62, n1));
    }
    // Callisto (22): dark ancient rock-ice peppered with bright white impact rays
    if (kind_code == 22) {
        let base_c = mix(vec3<f32>(0.22, 0.20, 0.18), vec3<f32>(0.38, 0.34, 0.30), n1);
        let craters = smoothstep(0.74, 0.84, noise3(dir * 26.0));
        return mix(base_c, vec3<f32>(0.82, 0.80, 0.76), craters * 0.78);
    }
    // Titan (23): thick golden-orange photochemical haze with faint equatorial hydrocarbon bands
    let band = 0.5 + 0.5 * sin(dir.z * 9.0 + n1 * 1.6 + time * 0.002);
    let haze_a = vec3<f32>(0.76, 0.50, 0.20);
    let haze_b = vec3<f32>(0.90, 0.68, 0.34);
    return mix(haze_a, haze_b, smoothstep(0.2, 0.8, band * 0.65 + n2 * 0.35));
}

fn saturn_ring_shadow(world_pos: vec3<f32>, light_dir: vec3<f32>, tilt: f32, center_rad: vec4<f32>) -> f32 {
    // Transform hit point and ray into Saturn's un-tilted ring frame (ring plane is z = 0).
    let rel = world_pos - center_rad.xyz;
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
    let r_norm = length(hit.xy) / max(center_rad.w, 1e-6);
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
    // Evaluate screen-space derivatives unconditionally in uniform control flow for DX12 safety.
    let duv_x = dpdx(in.uv);
    let duv_y = dpdy(in.uv);
    let dp_x = dpdx(in.world_pos);
    let dp_y = dpdy(in.world_pos);
    let uv_footprint = length(duv_x) + length(duv_y);

    let n = normalize(in.world_normal);
    let v = normalize(frame.eye_rel.xyz - in.world_pos);
    let ndotv = clamp(dot(n, v), 0.0, 1.0);
    let tex_idx = i32(round(in.inst_params.z));
    let kind_code = i32(round(in.inst_params.w));
    let time = frame.eye_rel.w;

    // Black Hole: pitch-black event horizon shadow + luminous 1.5 r_s photon ring.
    if (kind_code == 9) {
        let rim = pow(1.0 - ndotv, 4.8);
        let swirl = 0.78 + 0.22 * sin(atan2(in.local_pos.y, in.local_pos.x) * 6.0 - time * 2.2);
        let photon_color = vec3<f32>(1.65, 0.92, 0.42) * rim * swirl * 2.8;
        let core_mask = smoothstep(0.05, 0.26, 1.0 - ndotv);
        var out_bh = photon_color * core_mask;
        if (in.inst_extra.y > 0.5) {
            out_bh += vec3<f32>(0.25, 0.75, 1.0) * pow(1.0 - ndotv, 3.0) * 0.6;
        }
        return vec4<f32>(out_bh, 1.0);
    }

    // Stars & emissive compact remnants (Blue Giant, Sun, Red Dwarf, White Dwarf, Neutron Star, Pulsar).
    let is_emissive = in.inst_color_emissive.w > 0.01;
    if (is_emissive) {
        // Physically calibrated 5,778 K G2V solar photosphere:
        // Fine granulation + subtle SDO texture modulation + rare compact sunspots + Eddington limb darkening.
        if (kind_code == 1) {
            let p_dir = normalize(in.local_pos);
            let boil_a = fbm3_3oct(p_dir * 16.0 + vec3<f32>(time * 0.05, -time * 0.03, time * 0.04));
            let boil_b = fbm3_2oct(p_dir * 34.0 - vec3<f32>(time * 0.08, time * 0.05, -time * 0.06));
            let grain = clamp(boil_a * 0.56 + boil_b * 0.44, 0.0, 1.0);
            let spot_mask = smoothstep(0.14, 0.05, noise3(p_dir * 5.2 + vec3<f32>(1.7, -2.3, 0.5)));

            var tex_factor = 1.0;
            if (tex_idx >= 0) {
                let drift_uv = vec2<f32>(in.uv.x + time * 0.0018, in.uv.y);
                let tex_col = textureSampleGrad(planet_tex, planet_samp, drift_uv, tex_idx, duv_x, duv_y).rgb;
                let tex_lum = dot(tex_col, vec3<f32>(0.299, 0.587, 0.114));
                tex_factor = 0.84 + 0.28 * tex_lum;
            }

            let c_spot = vec3<f32>(0.28, 0.06, 0.01);
            let c_limb = vec3<f32>(1.05, 0.26, 0.04);
            let c_amber = vec3<f32>(1.28, 0.56, 0.12);
            let c_gold = vec3<f32>(1.52, 1.16, 0.50);
            let c_core = vec3<f32>(1.72, 1.58, 1.24);

            // Authentic Eddington center-to-limb darkening (white-gold core -> amber -> fiery limb)
            let mu = pow(max(ndotv, 0.02), 0.55);
            let limb = 0.46 + 0.54 * mu;
            var sun_c = mix(c_limb, c_amber, smoothstep(0.06, 0.34, mu));
            sun_c = mix(sun_c, c_gold, smoothstep(0.28, 0.66, mu));
            sun_c = mix(sun_c, c_core, smoothstep(0.60, 0.94, mu) * (0.72 + 0.28 * grain));
            sun_c = sun_c * (0.88 + 0.24 * grain) * tex_factor;
            sun_c = mix(sun_c, c_spot, spot_mask * 0.78);

            let chromo_rim = pow(1.0 - ndotv, 2.8) * vec3<f32>(1.15, 0.34, 0.05) * 0.72;
            var out_sun = sun_c * limb + chromo_rim;
            if (in.inst_extra.y > 0.5) {
                out_sun += vec3<f32>(0.3, 0.9, 1.0) * pow(1.0 - ndotv, 3.0) * 0.7;
            }
            return vec4<f32>(out_sun, 1.0);
        }

        let p_dir = normalize(in.local_pos);
        // Nebula (24): animated H-alpha magenta + O-III cyan + violet ionized gas cloud.
        if (kind_code == 24) {
            let n1 = fbm3_3oct(p_dir * 3.8 + vec3<f32>(time * 0.04, -time * 0.03, time * 0.02));
            let n2 = fbm3_2oct(p_dir * 7.5 - vec3<f32>(time * 0.05, time * 0.04, -time * 0.03));
            let wisps = clamp(n1 * 0.65 + n2 * 0.55, 0.0, 1.0);
            let h_alpha = vec3<f32>(1.0, 0.36, 0.66);
            let o_iii = vec3<f32>(0.28, 0.94, 1.0);
            let violet = vec3<f32>(0.38, 0.22, 1.0);
            let cloud = mix(violet, mix(h_alpha, o_iii, smoothstep(0.25, 0.78, n2)), wisps);
            let core_soft = pow(max(ndotv, 0.0), 1.35);
            var out_neb = cloud * (0.42 + 1.05 * wisps) * (0.35 + 0.65 * core_soft);
            if (in.inst_extra.y > 0.5) {
                out_neb += vec3<f32>(0.3, 0.9, 1.0) * pow(1.0 - ndotv, 3.0) * 0.7;
            }
            return vec4<f32>(out_neb, 1.0);
        }

        // Protostar (25): turbulent golden-amber/crimson contracting young star with dusty rim.
        if (kind_code == 25) {
            let boil = fbm3_3oct(p_dir * 11.0 + vec3<f32>(time * 0.14, -time * 0.09, time * 0.07));
            let hot_spot = smoothstep(0.55, 0.85, boil);
            let base_p = mix(vec3<f32>(0.78, 0.22, 0.09), vec3<f32>(1.25, 0.60, 0.24), boil);
            let limb = 0.42 + 0.58 * pow(max(ndotv, 0.02), 0.5);
            let dust_rim = pow(1.0 - ndotv, 2.4) * vec3<f32>(1.2, 0.42, 0.36) * 0.85;
            var out_proto = (base_p + vec3<f32>(1.45, 1.25, 0.85) * hot_spot * 0.65) * limb + dust_rim;
            if (in.inst_extra.y > 0.5) {
                out_proto += vec3<f32>(0.3, 0.9, 1.0) * pow(1.0 - ndotv, 3.0) * 0.7;
            }
            return vec4<f32>(out_proto, 1.0);
        }

        var base_col = in.inst_color_emissive.rgb;
        if (tex_idx >= 0) {
            let drift_uv = vec2<f32>(in.uv.x + time * 0.004, in.uv.y);
            let tex_col = textureSampleGrad(planet_tex, planet_samp, drift_uv, tex_idx, duv_x, duv_y).rgb;
            let gran = 0.82 + 0.36 * fbm3_2oct(p_dir * 10.0 + vec3<f32>(time * 0.08, -time * 0.06, 0.0));
            base_col = mix(base_col, tex_col * vec3<f32>(1.15, 1.0, 0.88), 0.72) * gran;
        } else {
            let plasma = 0.70 + 0.56 * fbm3_2oct(p_dir * 8.5 + vec3<f32>(time * 0.12, time * 0.07, -time * 0.05));
            base_col *= plasma;
        }
        let limb = 0.44 + 0.56 * pow(ndotv, 0.48);
        let corona_rim = pow(1.0 - ndotv, 2.6) * in.inst_color_emissive.rgb * 0.88;
        let hdr_gain = clamp(in.inst_color_emissive.w * 0.62, 0.8, 1.9);
        var out_star = base_col * limb * hdr_gain + corona_rim;

        // Pulsar magnetic pole hotspots.
        if (kind_code == 8) {
            let pole_axis = normalize(vec3<f32>(sin(in.inst_extra.z), 0.0, cos(in.inst_extra.z)));
            let pole = pow(abs(dot(p_dir, pole_axis)), 18.0);
            out_star += vec3<f32>(1.2, 2.2, 3.2) * pole * 2.5;
        }
        // Magnetar ultra-magnetized dipole glow & starquake flare pulses.
        if (kind_code == 14) {
            let pole_axis = normalize(vec3<f32>(sin(in.inst_extra.z), 0.0, cos(in.inst_extra.z)));
            let pole = pow(abs(dot(p_dir, pole_axis)), 10.0);
            let quake = pow(0.5 + 0.5 * sin(time * 5.0), 6.0);
            out_star += vec3<f32>(2.8, 0.9, 3.6) * (pole * 2.2 + quake * 1.4);
        }

        if (in.inst_extra.y > 0.5) {
            out_star += vec3<f32>(0.3, 0.9, 1.0) * pow(1.0 - ndotv, 3.0) * 0.7;
        }
        return vec4<f32>(out_star, 1.0);
    }

    // Lit PBR planets and moons.
    var albedo = in.inst_color_emissive.rgb;
    var is_ocean = 0.0;
    var n_shaded = n;
    if (kind_code >= 19 && kind_code <= 23) {
        albedo = procedural_moon_albedo(kind_code, in.local_pos, time, uv_footprint);
    } else if (tex_idx >= 0) {
        albedo = textureSampleGrad(planet_tex, planet_samp, in.uv, tex_idx, duv_x, duv_y).rgb;
        // Close-up micro-bump relief via explicit gradient taps (legal in non-uniform branches).
        if (uv_footprint < 0.018) {
            let luma_w = vec3<f32>(0.299, 0.587, 0.114);
            let lum = dot(albedo, luma_w);
            let lum_x = dot(textureSampleGrad(planet_tex, planet_samp, in.uv + duv_x, tex_idx, duv_x, duv_y).rgb, luma_w);
            let lum_y = dot(textureSampleGrad(planet_tex, planet_samp, in.uv + duv_y, tex_idx, duv_x, duv_y).rgb, luma_w);
            let d_lum_x = lum_x - lum;
            let d_lum_y = lum_y - lum;
            let bump_str = select(1.8, 0.85, kind_code == 4 || kind_code == 11 || kind_code == 17 || kind_code == 18);
            let grad_t = dp_x * d_lum_x + dp_y * d_lum_y;
            let grad_len = length(grad_t);
            if (grad_len > 1e-6) {
                n_shaded = normalize(n - (grad_t / max(length(dp_x) + length(dp_y), 1e-5)) * bump_str);
            }
        }
        if (kind_code == 5) {
            is_ocean = smoothstep(0.02, 0.14, albedo.b - max(albedo.r * 1.08, albedo.g * 0.92));
        }
    }

    // Earth climate state (Frozen < 273 K, Living 273-373 K, Molten Lava > 373 K), clouds & cast shadow.
    var cloud_alpha = 0.0;
    var cloud_shadow = 0.0;
    var freeze_factor = 0.0;
    var boil_factor = 0.0;
    var lava_emit = vec3<f32>(0.0);
    if (kind_code == 5) {
        let temp_k = in.inst_extra.x;
        freeze_factor = 1.0 - smoothstep(235.0, 273.0, temp_k);
        boil_factor = smoothstep(355.0, 430.0, temp_k);
        // Subtract time offset so cloud features advance toward increasing u (west -> east).
        let cloud_uv = vec2<f32>(in.uv.x - time * 0.0025, in.uv.y);
        let clouds = textureSampleGrad(planet_tex, planet_samp, cloud_uv, 3, duv_x, duv_y).rgb;
        let c_shadow_sample = textureSampleGrad(planet_tex, planet_samp, cloud_uv + vec2<f32>(0.004, 0.002), 3, duv_x, duv_y).rgb;
        cloud_alpha = smoothstep(0.28, 0.78, clouds.r) * 0.78 * (1.0 - boil_factor);
        cloud_shadow = smoothstep(0.32, 0.78, c_shadow_sample.r) * 0.34 * (1.0 - cloud_alpha) * (1.0 - boil_factor);
        albedo = albedo * (1.0 - cloud_shadow);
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
    var primary_mie = 0.0;
    let count = min(frame.star_count, 4u);
    for (var i = 0u; i < count; i = i + 1u) {
        let s = frame.stars[i];
        let to_star = s.pos_lum.xyz - in.world_pos;
        let l = normalize(to_star);
        var ndotl = max(dot(n_shaded, l), 0.0);
        if (kind_code == 11 && ndotl > 0.0) {
            ndotl *= saturn_ring_shadow(in.world_pos, l, in.inst_params.y, in.inst_pos_radius);
        }
        if (i == 0u) {
            primary_ndotl = ndotl;
            primary_mie = pow(max(dot(l, -v), 0.0), 5.0);
        }
        let h = normalize(l + v);
        let spec_pow = select(select(18.0, 64.0, kind_code == 20), 72.0, kind_code == 5);
        var spec_str = 0.05;
        if (kind_code == 5) {
            spec_str = mix(0.04, 0.56, is_ocean) * (1.0 - cloud_alpha) * (1.0 - freeze_factor * 0.5);
        } else if (kind_code == 20) {
            spec_str = 0.28;
        }
        let spec = pow(max(dot(n_shaded, h), 0.0), spec_pow) * spec_str * step(0.01, ndotl);
        let lum_boost = clamp(0.65 + 0.35 * log2(1.0 + max(s.pos_lum.w, 0.0)), 0.55, 2.1);
        lit += (albedo * ndotl * 1.18 + vec3<f32>(spec)) * s.color_pad.rgb * lum_boost;
    }

    // Io volcanic night-side lava hotspots.
    if (kind_code == 19) {
        let vent = smoothstep(0.84, 0.94, noise3(normalize(in.local_pos) * 18.0));
        let pulse = 0.75 + 0.25 * sin(time * 2.5);
        lit += vec3<f32>(1.4, 0.38, 0.04) * vent * pulse;
    }

    // Earth night-side city lights, lava emission, & warm sunrise/sunset Rayleigh terminator.
    if (kind_code == 5) {
        let night = smoothstep(0.12, -0.18, primary_ndotl);
        let city_mask = smoothstep(0.84, 0.96, noise2(in.uv * 85.0))
            * (1.0 - is_ocean * 0.9)
            * (1.0 - cloud_alpha * 0.8)
            * (1.0 - boil_factor);
        lit += vec3<f32>(1.0, 0.72, 0.36) * night * city_mask * 0.42;
        let twilight = exp(-pow(primary_ndotl * 5.2, 2.0)) * pow(1.0 - ndotv, 1.85);
        lit += vec3<f32>(1.0, 0.42, 0.16) * twilight * 0.42 * (1.0 - freeze_factor * 0.6);
        lit += lava_emit;
    }

    // Physically-inspired Rayleigh / Mie atmospheric limb + forward scattering glow.
    let rim3 = pow(1.0 - ndotv, 3.1);
    let sun_lit_rim = 0.24 + 0.76 * primary_ndotl;
    if (kind_code == 5) {
        let atmo_col = mix(vec3<f32>(0.24, 0.58, 1.0), vec3<f32>(0.68, 0.92, 1.0), freeze_factor);
        let mie_col = vec3<f32>(1.0, 0.62, 0.30) * primary_mie * 0.38;
        lit += (atmo_col * rim3 * sun_lit_rim * 0.95 + mie_col * rim3) * (1.0 - boil_factor * 0.7);
    } else if (kind_code == 11) {
        lit += vec3<f32>(0.96, 0.82, 0.52) * pow(1.0 - ndotv, 3.4) * sun_lit_rim * 0.55;
    } else if (kind_code == 4) {
        lit += vec3<f32>(0.92, 0.68, 0.45) * pow(1.0 - ndotv, 3.4) * sun_lit_rim * 0.52;
    } else if (kind_code == 15) {
        let mie_v = vec3<f32>(1.0, 0.74, 0.36) * primary_mie * 0.32;
        lit += (vec3<f32>(0.98, 0.80, 0.48) * sun_lit_rim * 0.68 + mie_v) * rim3;
    } else if (kind_code == 16) {
        let term = exp(-pow(primary_ndotl * 6.0, 2.0)) * 0.16;
        lit += vec3<f32>(0.90, 0.46, 0.28) * pow(1.0 - ndotv, 3.4) * (sun_lit_rim * 0.38 + term);
    } else if (kind_code == 17) {
        lit += vec3<f32>(0.58, 0.90, 0.94) * pow(1.0 - ndotv, 3.3) * sun_lit_rim * 0.52;
    } else if (kind_code == 18) {
        lit += vec3<f32>(0.30, 0.56, 1.0) * pow(1.0 - ndotv, 3.1) * sun_lit_rim * 0.62;
    } else if (kind_code == 23) {
        // Titan's iconic thick golden-orange Rayleigh/Mie haze shell
        let mie_t = vec3<f32>(1.0, 0.64, 0.24) * primary_mie * 0.42;
        lit += (vec3<f32>(0.96, 0.62, 0.22) * sun_lit_rim * 0.88 + mie_t) * pow(1.0 - ndotv, 2.7);
    }

    if (in.inst_extra.y > 0.5) {
        lit += vec3<f32>(0.25, 0.88, 1.0) * pow(1.0 - ndotv, 3.0) * 0.65;
    }

    return vec4<f32>(lit, 1.0);
}
