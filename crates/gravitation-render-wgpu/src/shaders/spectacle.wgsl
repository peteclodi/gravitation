struct SpectacleFrameUniforms {
    view_proj: mat4x4<f32>,
    eye_rel_time: vec4<f32>, // xyz = camera eye rel position, w = time_sec
    params: vec4<f32>,       // x = bh_raymarch_steps
};

@group(0) @binding(0) var<uniform> frame: SpectacleFrameUniforms;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) local_uv: vec2<f32>, // [-1, 1] x [-1, 1]
    @location(1) mode: f32,
    @location(2) p0: f32,
    @location(3) p1: f32,
    @location(4) color_boost: vec4<f32>,
    @location(5) world_pos: vec3<f32>,
    @location(6) center_pos: vec3<f32>,
};

@vertex
fn vs_main(
    @builtin(vertex_index) vid: u32,
    @location(0) center_mode: vec4<f32>, // xyz = rel_pos, w = mode
    @location(1) axis_u_p0: vec4<f32>,   // xyz = half_u vector, w = param0
    @location(2) axis_v_p1: vec4<f32>,   // xyz = half_v vector, w = param1
    @location(3) color_boost: vec4<f32>, // rgb = tint, w = boost
) -> VsOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    let corner = corners[vid];
    var world = center_mode.xyz + axis_u_p0.xyz * corner.x + axis_v_p1.xyz * corner.y;

    // For Mode 0 (ray-marched Kerr BH), shift the billboard slightly toward the camera so
    // the front equatorial accretion disk crosses cleanly in front of the opaque shadow sphere.
    if (center_mode.w < 0.5 && axis_v_p1.w > 0.0) {
        let to_eye = frame.eye_rel_time.xyz - center_mode.xyz;
        let dist = length(to_eye);
        if (dist > axis_v_p1.w * 1.6) {
            world += (to_eye / dist) * axis_v_p1.w;
        }
    }

    var out: VsOut;
    out.clip_pos = frame.view_proj * vec4<f32>(world, 1.0);
    out.local_uv = corner;
    out.mode = center_mode.w;
    out.p0 = axis_u_p0.w;
    out.p1 = axis_v_p1.w;
    out.color_boost = color_boost;
    out.world_pos = world;
    out.center_pos = center_mode.xyz;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let time = frame.eye_rel_time.w;
    let boost = in.color_boost.w;
    let p = in.local_uv;

    // Mode 0: Interstellar-grade Ray-Marched Kerr Black Hole (bounded 28-step geodesic warp!)
    // Shows warped upper & lower accretion disk arches, photon ring, Doppler beaming, & shadow.
    if (in.mode < 0.5) {
        let r_quad = length(p);
        if (r_quad > 1.0) {
            discard;
        }
        let disk_half = max(in.p0, 1e-4);
        let rs = disk_half * 0.145;
        let ro = frame.eye_rel_time.xyz - in.center_pos;
        let rd = normalize(in.world_pos - frame.eye_rel_time.xyz);

        // Advance ray start onto bounding sphere around the black hole for fast, precise marching.
        let r_bound = disk_half * 1.15;
        let b_proj = dot(ro, rd);
        let c_quad = dot(ro, ro) - r_bound * r_bound;
        var t_start = 0.0;
        if (c_quad > 0.0) {
            let disc = b_proj * b_proj - c_quad;
            if (disc < 0.0) {
                discard;
            }
            t_start = max(-b_proj - sqrt(disc), 0.0);
        }

        // Fixed tilted accretion disk normal (matches relativistic jet axis).
        let disk_n = normalize(vec3<f32>(0.275, -0.44, 0.855));
        let disk_u = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), disk_n));
        let disk_v = normalize(cross(disk_n, disk_u));

        var pos = ro + rd * t_start;
        var dir = rd;
        var accum_rgb = vec3<f32>(0.0);
        var accum_a = 0.0;
        var hit_horizon = false;
        let max_steps = clamp(i32(round(frame.params.x)), 10, 28);
        let step_len = (r_bound * 2.0) / f32(max_steps);
        let inner_r = rs * 1.65;
        let outer_r = disk_half * 0.96;

        for (var i = 0; i < 28; i = i + 1) {
            if (i >= max_steps) {
                break;
            }
            let r2 = max(dot(pos, pos), 1e-8);
            let r = sqrt(r2);
            if (r < rs * 1.02) {
                hit_horizon = true;
                break;
            }
            // Curved-spacetime gravitational ray deflection toward the singularity.
            let bend = (1.5 * rs * rs) / (r2 * r);
            dir = normalize(dir - pos * (bend * step_len * 3.8));
            let next_pos = pos + dir * step_len;

            // Check equatorial disk plane crossing for glowing plasma arches.
            let h0 = dot(pos, disk_n);
            let h1 = dot(next_pos, disk_n);
            if (h0 * h1 <= 0.0) {
                let frac = abs(h0) / max(abs(h0 - h1), 1e-6);
                let hit_p = mix(pos, next_pos, frac);
                let rad = length(hit_p);
                if (rad >= inner_r && rad <= outer_r) {
                    let norm_r = (rad - inner_r) / max(outer_r - inner_r, 1e-5);
                    let px = dot(hit_p, disk_u);
                    let py = dot(hit_p, disk_v);
                    let theta = atan2(py, px);
                    let omega = 2.4 / pow(max(norm_r + 0.14, 0.14), 1.08);
                    let phi = theta + 4.2 / (norm_r + 0.22) - time * omega;

                    let w1 = sin(phi * 3.0 + norm_r * 14.0);
                    let w2 = cos(phi * 7.0 - norm_r * 24.0);
                    let fil = clamp(0.68 + (w1 * 0.45 + w2 * 0.35) * 0.62, 0.22, 1.4);

                    // Relativistic Doppler beaming: approaching side burns hotter & brighter.
                    let tangent = normalize(disk_u * (-sin(theta)) + disk_v * cos(theta));
                    let doppler = clamp(1.0 + dot(tangent, -rd) * 0.56, 0.42, 1.65);

                    let env = smoothstep(0.0, 0.08, norm_r) * pow(clamp(1.0 - norm_r, 0.0, 1.0), 1.35);
                    let heat = clamp((1.0 - norm_r) * 0.9 + fil * 0.35, 0.0, 1.0);
                    let c_red = vec3<f32>(0.68, 0.08, 0.02);
                    let c_org = vec3<f32>(1.0, 0.36, 0.05);
                    let c_gld = vec3<f32>(1.0, 0.72, 0.22);
                    let c_wht = vec3<f32>(1.0, 0.98, 0.92);
                    var dc = mix(c_red, c_org, smoothstep(0.0, 0.38, heat));
                    dc = mix(dc, c_gld, smoothstep(0.35, 0.70, heat));
                    dc = mix(dc, c_wht, smoothstep(0.70, 0.98, heat));

                    let emit = env * fil * doppler * boost * 1.45;
                    accum_rgb += dc * emit * (1.0 - accum_a * 0.62);
                    accum_a = clamp(accum_a + env * fil * 0.95, 0.0, 0.98);
                }
            }

            // Razor-sharp photon-ring graze accumulation near 1.5 r_s.
            let ring_graze = exp(-pow((r - rs * 1.48) / (rs * 0.19), 2.0));
            accum_rgb += vec3<f32>(1.35, 0.90, 0.48) * ring_graze * 0.12 * boost * (1.0 - accum_a * 0.3);

            pos = next_pos;
        }

        // Pitch-black shadow fill if ray falls inside the event horizon.
        if (hit_horizon) {
            accum_a = max(accum_a, 0.98);
        }
        let quad_fade = 1.0 - smoothstep(0.84, 1.0, r_quad);
        if (accum_a * quad_fade < 0.01) {
            discard;
        }
        return vec4<f32>(accum_rgb * quad_fade, accum_a * quad_fade);
    }

    // Mode 1: Twin Electric-Cyan Relativistic Polar Jets (p.x = across width, p.y = along axis [-1, 1])
    if (in.mode < 1.5) {
        let u_abs = abs(p.x);
        let axial_t = clamp((p.y + 1.0) * 0.5, 0.0, 1.0);
        let base_fade = smoothstep(0.0, 0.05, axial_t);
        let tip_fade = pow(clamp(1.0 - axial_t, 0.0, 1.0), 1.28);
        let radial_core = exp(-u_abs * u_abs * 18.0);
        let radial_sheath = exp(-u_abs * u_abs * 4.5) * 0.68;
        let pulse = 0.76 + 0.24 * sin(axial_t * 28.0 - time * 14.0);

        let c_cobalt = vec3<f32>(0.05, 0.42, 1.0);
        let c_cyan = vec3<f32>(0.16, 0.86, 1.0);
        let c_white = vec3<f32>(0.92, 1.0, 1.0);
        let jet_c = (mix(c_cobalt, c_cyan, smoothstep(0.0, 0.5, radial_sheath)) * radial_sheath
            + c_white * radial_core * 1.35) * in.color_boost.rgb;

        let alpha = clamp((radial_core + radial_sheath) * base_fade * tip_fade * pulse * boost, 0.0, 0.96);
        return vec4<f32>(jet_c * base_fade * tip_fade * pulse * boost * 2.1, alpha);
    }

    // Mode 2: Black Hole Deep Sapphire-Indigo Outer Corona & Golden Einstein Ring
    if (in.mode < 2.5) {
        let r = length(p);
        if (r > 1.0) {
            discard;
        }
        let ring = pow(clamp(1.0 - abs(r - 0.28) * 7.5, 0.0, 1.0), 2.0);
        let inner_blue = pow(clamp(1.0 - r * 1.2, 0.0, 1.0), 2.2) * 0.62;
        let outer_indigo = pow(clamp(1.0 - r, 0.0, 1.0), 2.4) * 0.52;
        let c_ring = vec3<f32>(1.0, 0.85, 0.60) * ring;
        let c_blue = vec3<f32>(0.11, 0.37, 1.0) * inner_blue;
        let c_indigo = vec3<f32>(0.05, 0.16, 0.66) * outer_indigo;
        let out_c = (c_ring + c_blue + c_indigo) * boost * 1.35;
        let alpha = clamp((ring + inner_blue + outer_indigo) * boost, 0.0, 0.95);
        return vec4<f32>(out_c, alpha);
    }

    // Mode 5: Volumetric Solar Corona & Prominence Loops halo around stars
    if (in.mode >= 4.5) {
        let r = length(p);
        if (r > 1.0 || r < 0.24) {
            discard;
        }
        let ang = atan2(p.y, p.x);
        let streamers = 0.72
            + 0.28 * sin(ang * 8.0 + time * 0.24)
            + 0.18 * cos(ang * 13.0 - time * 0.36);
        let inner = smoothstep(0.24, 0.34, r);
        let falloff = pow(clamp(1.0 - (r - 0.30) / 0.70, 0.0, 1.0), 2.8);
        let prom = pow(clamp(1.0 - abs(r - 0.35) * 14.0, 0.0, 1.0), 2.0)
            * smoothstep(0.35, 0.9, sin(ang * 5.0 + time * 0.42));
        let out_c = in.color_boost.rgb * (inner * falloff * streamers * 0.72 + prom * 0.95) * boost;
        let alpha = clamp(inner * falloff * 0.45 + prom * 0.42, 0.0, 0.72);
        return vec4<f32>(out_c, alpha);
    }

    // Mode 4: Habitable Zone ("Goldilocks") Annulus around luminous stars.
    // Normalized outer radius 1.0 = 1.37 * sqrt(L) AU; inner edge 0.693 = 0.95 * sqrt(L) AU.
    if (in.mode >= 3.5) {
        let r = length(p);
        if (r > 1.0 || r < 0.64) {
            discard;
        }
        let inner_fade = smoothstep(0.66, 0.71, r);
        let outer_fade = 1.0 - smoothstep(0.96, 1.0, r);
        let band = inner_fade * outer_fade;
        let inner_rim = pow(clamp(1.0 - abs(r - 0.693) * 26.0, 0.0, 1.0), 2.0);
        let outer_rim = pow(clamp(1.0 - abs(r - 0.985) * 26.0, 0.0, 1.0), 2.0);
        let rims = inner_rim + outer_rim;
        let out_c = vec3<f32>(0.12, 0.91, 0.50) * (band * 0.34)
            + vec3<f32>(0.38, 1.0, 0.67) * (rims * 0.62);
        let alpha = clamp(band * 0.18 + rims * 0.38, 0.0, 0.55);
        return vec4<f32>(out_c * boost, alpha);
    }

    // Mode 3: Multi-Stage Collision Fireball & Shockwave (p0 = progress [0, 1], p1 = is_roche [0/1])
    let progress = clamp(in.p0, 0.0, 1.0);
    let is_roche = in.p1;
    let dist = length(p);
    if (dist > 1.05) {
        discard;
    }
    let ang = atan2(p.y, p.x);

    // Stage 1: blinding white-hot ignition core flash (0..0.35).
    let flash_fade = pow(clamp(1.0 - progress * 2.6, 0.0, 1.0), 1.8);
    let core_flash = pow(clamp(1.0 - dist, 0.0, 1.0), 2.8) * flash_fade;

    // Stage 2: turbulent billowing orange-gold plasma fireball (0..0.92).
    let lobe = sin(ang * 7.0 + time * 3.0) * 0.09 + cos(ang * 11.0 - dist * 14.0) * 0.07;
    let fb_radius = 0.15 + progress * 0.57;
    let fb_edge = fb_radius - (dist + lobe);
    let fb_mask = smoothstep(-0.18, 0.22, fb_edge);
    let fb_heat = clamp(fb_edge / max(fb_radius, 0.12), 0.0, 1.0);
    let fb_fade = pow(clamp(1.0 - progress / 0.92, 0.0, 1.0), 1.25);

    let c_fb_base = mix(vec3<f32>(0.76, 0.14, 0.03), vec3<f32>(1.0, 0.54, 0.12), smoothstep(0.08, 0.55, fb_heat));
    let c_fb = mix(c_fb_base, vec3<f32>(1.0, 0.96, 0.77), smoothstep(0.58, 0.95, fb_heat));

    // Stage 3: crisp expanding outer blast shockwave ring (0.18..0.96).
    let ring_fade = pow(clamp(1.0 - progress, 0.0, 1.0), 1.5);
    let ring_pos = 0.18 + progress * 0.78;
    let ring = pow(clamp(1.0 - abs(dist - ring_pos) * 8.0, 0.0, 1.0), 2.0);

    let merger_c = vec3<f32>(1.0, 1.0, 1.0) * (core_flash * 2.6)
        + c_fb * (fb_mask * fb_fade * 2.3)
        + vec3<f32>(1.0, 0.52, 0.20) * (ring * ring_fade * 1.75);
    let roche_c = vec3<f32>(0.62, 0.98, 1.0) * (core_flash * 2.0)
        + vec3<f32>(1.0, 0.75, 0.33) * (ring * ring_fade * 1.55);

    let merger_a = core_flash + fb_mask * fb_fade + ring * ring_fade;
    let roche_a = core_flash + ring * ring_fade;
    return vec4<f32>(
        mix(merger_c, roche_c, is_roche) * boost,
        clamp(mix(merger_a, roche_a, is_roche) * boost, 0.0, 0.96),
    );
}
