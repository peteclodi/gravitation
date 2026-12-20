// Analytical translucent planetary ring sheet shader (Saturn Cassini profile & Uranus narrow bands).
// Drawn with alpha blending, depth-read enabled, depth-write off, no backface culling.

struct RingFrameUniforms {
    view_proj: mat4x4<f32>,
    eye_rel: vec4<f32>,      // xyz = camera eye rel position, w = time_sec
    star_pos_lum: vec4<f32>, // xyz = primary star rel pos, w = star active (0/1)
};

@group(0) @binding(0) var<uniform> frame: RingFrameUniforms;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) local_pos: vec2<f32>, // normalized in outer radius units [-1, 1]
    @location(1) world_pos: vec3<f32>,
    @location(2) planet_center: vec3<f32>,
    @location(3) planet_rad: f32,
    @location(4) outer_ratio: f32,
    @location(5) ring_kind: f32, // 0 = Saturn, 1 = Uranus
};

@vertex
fn vs_main(
    @builtin(vertex_index) vid: u32,
    @location(0) center_rad: vec4<f32>,   // xyz = planet rel pos, w = planet display radius
    @location(1) axis_u_ratio: vec4<f32>, // xyz = half-extent U vector (outer_r), w = outer_ratio
    @location(2) axis_v_kind: vec4<f32>,  // xyz = half-extent V vector (outer_r), w = kind (0 Saturn, 1 Uranus)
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
    let world = center_rad.xyz + axis_u_ratio.xyz * corner.x + axis_v_kind.xyz * corner.y;

    var out: VsOut;
    out.clip_pos = frame.view_proj * vec4<f32>(world, 1.0);
    out.local_pos = corner;
    out.world_pos = world;
    out.planet_center = center_rad.xyz;
    out.planet_rad = center_rad.w;
    out.outer_ratio = axis_u_ratio.w;
    out.ring_kind = axis_v_kind.w;
    return out;
}

// Ray-sphere eclipse shadow cast by the host planet across its rings.
fn planet_eclipse_shadow(world_pos: vec3<f32>, center: vec3<f32>, planet_r: f32) -> f32 {
    if (frame.star_pos_lum.w < 0.5 || planet_r <= 0.0) {
        return 1.0;
    }
    let rel = world_pos - center;
    let to_star = normalize(frame.star_pos_lum.xyz - center);
    let proj = dot(rel, to_star);
    if (proj >= 0.0) {
        return 1.0;
    }
    let perp = rel - to_star * proj;
    let dist_axis = length(perp);
    // Crisp penumbra shadow band crossing the night-side ring face.
    return mix(0.06, 1.0, smoothstep(planet_r * 0.94, planet_r * 1.05, dist_axis));
}

// High-frequency radial ringlet modulation matching Cassini ISS imagery.
fn saturn_ring_profile(r: f32) -> vec4<f32> {
    if (r < 1.16 || r > 2.38) {
        return vec4<f32>(0.0);
    }

    let fine_a = 0.5 + 0.5 * sin(r * 210.0);
    let fine_b = 0.5 + 0.5 * sin(r * 490.0 + 1.4);
    let fine_c = 0.5 + 0.5 * cos(r * 920.0 - 0.7);
    let ringlets = 0.62 + 0.22 * fine_a + 0.10 * fine_b + 0.06 * fine_c;

    var alpha = 0.0;
    var color = vec3<f32>(0.84, 0.78, 0.66);

    // D Ring (innermost faint dust sheet: 1.16 .. 1.24 R)
    if (r >= 1.16 && r < 1.24) {
        let fade = smoothstep(1.16, 1.22, r);
        alpha = 0.055 * fade;
        color = vec3<f32>(0.55, 0.52, 0.48);
    }
    // C Ring ("Crepe Ring": translucent cool slate-taupe, 1.24 .. 1.52 R)
    else if (r >= 1.24 && r < 1.52) {
        let c_env = smoothstep(1.24, 1.28, r) * (0.65 + 0.35 * sin(r * 85.0));
        alpha = (0.14 + 0.10 * fine_a) * c_env;
        color = mix(vec3<f32>(0.56, 0.52, 0.47), vec3<f32>(0.72, 0.66, 0.58), fine_a);
    }
    // B Ring (brightest, densest icy cream-ochre ringlets, 1.52 .. 1.94 R)
    else if (r >= 1.52 && r < 1.94) {
        let t = (r - 1.52) / (1.94 - 1.52);
        let b_peak = 0.78 + 0.20 * sin(t * 3.14159);
        let edge_out = 1.0 - smoothstep(1.925, 1.942, r);
        alpha = clamp((0.68 + 0.26 * ringlets) * b_peak * edge_out, 0.0, 0.94);
        let c_warm = vec3<f32>(0.86, 0.78, 0.61);
        let c_ivory = vec3<f32>(0.97, 0.92, 0.80);
        let c_ochre = vec3<f32>(0.74, 0.64, 0.49);
        color = mix(c_ochre, c_warm, smoothstep(0.0, 0.45, ringlets));
        color = mix(color, c_ivory, smoothstep(0.60, 0.98, ringlets) * b_peak);
    }
    // Cassini Division (1.94 .. 2.06 R — razor-sharp dark resonant gap with tenuous inner dust)
    else if (r >= 1.94 && r < 2.06) {
        let wall = (1.0 - smoothstep(1.94, 1.955, r)) + smoothstep(2.045, 2.06, r);
        alpha = 0.025 + 0.14 * clamp(wall, 0.0, 1.0);
        color = vec3<f32>(0.42, 0.40, 0.37);
    }
    // A Ring (2.06 .. 2.31 R) with Encke Gap (2.22 .. 2.255 R) & Keeler Gap (2.29 .. 2.30 R)
    else if (r >= 2.06 && r < 2.31) {
        let encke = smoothstep(2.218, 2.225, r) * (1.0 - smoothstep(2.250, 2.258, r));
        let keeler = smoothstep(2.287, 2.290, r) * (1.0 - smoothstep(2.298, 2.302, r));
        let gap_mask = 1.0 - clamp(encke + keeler, 0.0, 1.0);
        let edge_in = smoothstep(2.06, 2.075, r);
        let edge_out = 1.0 - smoothstep(2.30, 2.312, r);
        alpha = (0.46 + 0.22 * ringlets) * edge_in * edge_out * gap_mask;
        color = mix(vec3<f32>(0.68, 0.65, 0.59), vec3<f32>(0.86, 0.82, 0.74), ringlets);
    }
    // F Ring (narrow braided outer arc around 2.35 R)
    else if (r >= 2.33 && r < 2.37) {
        let f_band = exp(-pow((r - 2.35) / 0.008, 2.0));
        alpha = 0.26 * f_band;
        color = vec3<f32>(0.88, 0.85, 0.78);
    }

    return vec4<f32>(color, alpha);
}

// Uranus narrow dark-slate & ice-cyan discrete ring bands (alpha, beta, eta, gamma, delta, epsilon).
fn uranus_ring_profile(r: f32) -> vec4<f32> {
    if (r < 1.54 || r > 2.08) {
        return vec4<f32>(0.0);
    }
    let band_a = exp(-pow((r - 1.62) / 0.011, 2.0)) * 0.34;
    let band_b = exp(-pow((r - 1.68) / 0.010, 2.0)) * 0.28;
    let band_eta = exp(-pow((r - 1.75) / 0.009, 2.0)) * 0.24;
    let band_gamma = exp(-pow((r - 1.82) / 0.011, 2.0)) * 0.36;
    let band_delta = exp(-pow((r - 1.89) / 0.010, 2.0)) * 0.30;
    let band_eps = exp(-pow((r - 1.98) / 0.022, 2.0)) * 0.62;
    let veil = smoothstep(1.56, 1.64, r) * (1.0 - smoothstep(1.98, 2.05, r)) * 0.045;
    let alpha = clamp(band_a + band_b + band_eta + band_gamma + band_delta + band_eps + veil, 0.0, 0.78);
    let tint = mix(vec3<f32>(0.42, 0.56, 0.64), vec3<f32>(0.70, 0.88, 0.96), smoothstep(0.15, 0.62, alpha));
    return vec4<f32>(tint, alpha);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let r_norm = length(in.local_pos) * in.outer_ratio;
    var prof: vec4<f32>;
    if (in.ring_kind < 0.5) {
        prof = saturn_ring_profile(r_norm);
    } else {
        prof = uranus_ring_profile(r_norm);
    }
    if (prof.a < 0.008) {
        discard;
    }

    let shadow = planet_eclipse_shadow(in.world_pos, in.planet_center, in.planet_rad);

    // Subtle Mie forward/back-scattering + opposition surge when illuminated from behind camera.
    let v = normalize(frame.eye_rel.xyz - in.world_pos);
    var scatter = 1.0;
    if (frame.star_pos_lum.w >= 0.5) {
        let l = normalize(frame.star_pos_lum.xyz - in.world_pos);
        let phase = dot(l, -v); // +1 forward scatter, -1 opposition
        let forward = pow(max(phase, 0.0), 4.0) * 0.28;
        let opposition = pow(max(-phase, 0.0), 6.0) * 0.18;
        scatter = 0.88 + forward + opposition;
    }

    let final_rgb = prof.rgb * shadow * scatter * 1.12;
    return vec4<f32>(final_rgb, prof.a);
}
