struct ParticleUniforms {
    view_proj: mat4x4<f32>,
    cam_right: vec4<f32>,      // xyz = camera right, w = particle base size
    cam_up: vec4<f32>,         // xyz = camera up, w = unused
    saturn_pos_rad: vec4<f32>,   // xyz = Saturn rel pos, w = Saturn radius (0 if absent)
    primary_star_pos: vec4<f32>, // xyz = primary star rel pos, w = active (0/1)
    origin_offset: vec4<f32>,    // xyz = camera origin (AU) subtracted for GPU-resident buffer, w = size boost
};

@group(0) @binding(0) var<uniform> params: ParticleUniforms;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) local_uv: vec2<f32>,
    @location(1) temp_norm: f32,
    @location(2) world_pos: vec3<f32>,
};

@vertex
fn vs_main(
    @builtin(vertex_index) vid: u32,
    @location(0) inst_pos_temp: vec4<f32>,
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
    let temp = clamp(inst_pos_temp.w, 0.0, 1.0);
    let rel_pos = inst_pos_temp.xyz - params.origin_offset.xyz;
    let size_boost = max(params.origin_offset.w, 1.0);
    // Delicate icy sparkle particles sit inside analytical ring_disk.wgsl sheets without confetti.
    let size = params.cam_right.w * mix(0.22, 1.65, smoothstep(0.05, 0.45, temp)) * size_boost;
    let world = rel_pos
        + params.cam_right.xyz * (corner.x * size)
        + params.cam_up.xyz * (corner.y * size);

    var out: VsOut;
    out.clip_pos = params.view_proj * vec4<f32>(world, 1.0);
    out.local_uv = corner;
    out.temp_norm = temp;
    out.world_pos = world;
    return out;
}

fn blackbody_ramp(t: f32) -> vec3<f32> {
    let uranus_ice = vec3<f32>(0.54, 0.70, 0.78);
    let ice = vec3<f32>(0.76, 0.70, 0.58);
    let ember = vec3<f32>(1.5, 0.52, 0.16);
    let hot = vec3<f32>(2.4, 1.65, 0.82);
    let white = vec3<f32>(3.0, 2.85, 3.1);
    if (t < 0.075) {
        return mix(uranus_ice * 0.78, uranus_ice, smoothstep(0.02, 0.075, t));
    }
    if (t < 0.35) {
        return mix(ice * mix(0.75, 1.12, smoothstep(0.08, 0.22, t)), ember, smoothstep(0.24, 0.35, t));
    }
    if (t < 0.72) {
        return mix(ember, hot, (t - 0.35) / 0.37);
    }
    return mix(hot, white, (t - 0.72) / 0.28);
}

fn saturn_eclipse_shadow(world_pos: vec3<f32>) -> f32 {
    if (params.saturn_pos_rad.w <= 0.0 || params.primary_star_pos.w < 0.5) {
        return 1.0;
    }
    let rel = world_pos - params.saturn_pos_rad.xyz;
    let to_star = normalize(params.primary_star_pos.xyz - params.saturn_pos_rad.xyz);
    let proj = dot(rel, to_star);
    if (proj >= 0.0) {
        return 1.0;
    }
    let perp = rel - to_star * proj;
    let dist_from_axis = length(perp);
    let r = params.saturn_pos_rad.w;
    return mix(0.14, 1.0, smoothstep(r * 0.90, r * 1.06, dist_from_axis));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.local_uv, in.local_uv);
    if (r2 > 1.0) {
        discard;
    }
    let falloff = exp(-r2 * 4.2);
    let shadow = select(1.0, saturn_eclipse_shadow(in.world_pos), in.temp_norm < 0.36);
    let color = blackbody_ramp(in.temp_norm) * shadow;
    let alpha = falloff * mix(0.28, 0.88, in.temp_norm);
    return vec4<f32>(color * alpha, alpha);
}
