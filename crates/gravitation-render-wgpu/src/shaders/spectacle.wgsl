struct SpectacleFrameUniforms {
    view_proj: mat4x4<f32>,
    eye_rel_time: vec4<f32>, // xyz = camera eye rel position, w = time_sec
};

@group(0) @binding(0) var<uniform> frame: SpectacleFrameUniforms;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) local_uv: vec2<f32>, // [-1, 1] x [-1, 1]
    @location(1) mode: f32,
    @location(2) p0: f32,
    @location(3) p1: f32,
    @location(4) color_boost: vec4<f32>,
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
    let world = center_mode.xyz + axis_u_p0.xyz * corner.x + axis_v_p1.xyz * corner.y;

    var out: VsOut;
    out.clip_pos = frame.view_proj * vec4<f32>(world, 1.0);
    out.local_uv = corner;
    out.mode = center_mode.w;
    out.p0 = axis_u_p0.w;
    out.p1 = axis_v_p1.w;
    out.color_boost = color_boost;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let time = frame.eye_rel_time.w;
    let boost = in.color_boost.w;
    let p = in.local_uv;

    // Mode 0: Kerr Black Hole Swirling Accretion Disk (Keplerian shear + Doppler beaming)
    if (in.mode < 0.5) {
        let r = length(p);
        if (r > 1.0 || r < 0.12) {
            discard;
        }
        let theta = atan2(p.y, p.x);
        let inner = smoothstep(0.14, 0.24, r);
        let outer = pow(clamp(1.0 - r, 0.0, 1.0), 1.35);
        let envelope = inner * outer;

        let omega = 2.2 / pow(max(r, 0.16), 1.1);
        let twist = 3.2 / (r + 0.18);
        let phi = theta + twist - time * omega;

        let w1 = sin(phi * 3.0 + r * 10.0);
        let w2 = cos(phi * 7.0 - r * 20.0);
        let w3 = sin(phi * 11.0 + r * 28.0 - time * 2.4);
        let filament = clamp(0.68 + (w1 * 0.45 + w2 * 0.35 + w3 * 0.28) * 0.62, 0.25, 1.35);

        // Relativistic Doppler beaming brightens the approaching (+u) limb.
        let doppler = clamp(0.88 + (p.x / max(r, 0.12)) * 0.52, 0.38, 1.55);
        let heat = clamp((1.0 - smoothstep(0.16, 0.78, r)) * 0.88 + filament * 0.38, 0.0, 1.0);

        let c_crimson = vec3<f32>(0.56, 0.07, 0.02);
        let c_orange = vec3<f32>(1.0, 0.35, 0.05);
        let c_gold = vec3<f32>(1.0, 0.67, 0.18);
        let c_white = vec3<f32>(1.0, 0.97, 0.90);
        let base_c = mix(c_crimson, c_orange, smoothstep(0.05, 0.42, heat));
        let mid_c = mix(base_c, c_gold, smoothstep(0.38, 0.72, heat));
        let disk_c = mix(mid_c, c_white, smoothstep(0.72, 0.98, heat));

        let strength = envelope * filament * doppler * boost;
        let alpha = clamp(strength * 1.05, 0.0, 0.96);
        return vec4<f32>(disk_c * strength * 1.95, alpha);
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
