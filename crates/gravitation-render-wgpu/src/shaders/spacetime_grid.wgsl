struct GridUniforms {
    view_proj: mat4x4<f32>,
    grid_segments: f32,
    opacity: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(0) var<uniform> grid: GridUniforms;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) depth: f32,
    @location(2) ripple: f32,
    @location(3) uv: vec2<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) depth: f32,
    @location(1) ripple: f32,
    @location(2) uv: vec2<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    out.clip_pos = grid.view_proj * vec4<f32>(in.pos, 1.0);
    out.depth = in.depth;
    out.ripple = in.ripple;
    out.uv = in.uv;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let scaled = in.uv * max(grid.grid_segments * 0.5, 4.0);
    let cell = abs(fract(scaled - 0.5) - 0.5) / max(fwidth(scaled), vec2<f32>(1e-4));
    let line = 1.0 - min(min(cell.x, cell.y), 1.0);

    // Edge radial fade keeps grid floating cleanly in space.
    let edge_d = length((in.uv - 0.5) * 2.0);
    let fade = 1.0 - smoothstep(0.62, 1.0, edge_d);

    let well_t = clamp(-in.depth * 0.35, 0.0, 1.0);
    let base_col = mix(vec3<f32>(0.06, 0.24, 0.52), vec3<f32>(0.18, 0.85, 1.0), well_t);
    let gw_glow = vec3<f32>(1.4, 0.45, 0.95) * abs(in.ripple) * 1.8;

    let color = (base_col * (0.18 + line * 0.95) + gw_glow * (0.35 + line * 0.65));
    let alpha = (0.08 + line * 0.42 + abs(in.ripple) * 0.28) * fade * grid.opacity;
    return vec4<f32>(color, clamp(alpha, 0.0, 0.85));
}
