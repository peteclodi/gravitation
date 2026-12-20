struct SkyUniforms {
    cam_forward: vec4<f32>, // xyz = forward, w = tan_half_fov
    cam_right: vec4<f32>,   // xyz = right, w = aspect
    cam_up: vec4<f32>,      // xyz = up, w = time_sec
};

@group(0) @binding(0) var<uniform> sky: SkyUniforms;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let p = positions[idx];
    var out: VsOut;
    out.clip_pos = vec4<f32>(p, 0.9999, 1.0);
    out.ndc = p;
    return out;
}

fn hash31(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn star_layer(dir: vec3<f32>, scale: f32, threshold: f32, brightness: f32) -> vec3<f32> {
    let cell = floor(dir * scale);
    let rnd = hash31(cell);
    if (rnd < threshold) {
        return vec3<f32>(0.0);
    }
    let jitter = vec3<f32>(
        hash31(cell + vec3<f32>(11.3, 4.1, 7.2)),
        hash31(cell + vec3<f32>(2.7, 17.9, 5.5)),
        hash31(cell + vec3<f32>(9.1, 3.3, 13.7)),
    );
    let center = normalize(cell + 0.25 + jitter * 0.5);
    let d = length(dir - center) * scale;
    let core = exp(-d * d * 48.0);
    let temp = hash31(cell + vec3<f32>(23.4, 1.9, 8.8));
    let tint = mix(vec3<f32>(1.0, 0.80, 0.62), vec3<f32>(0.76, 0.88, 1.0), temp);
    let intensity = pow((rnd - threshold) / (1.0 - threshold), 1.6) * brightness;
    return tint * core * intensity;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Reconstruct ray directly from orthonormal camera basis — zero matrix inversion, NaN-free at any zoom.
    let dir = normalize(
        sky.cam_forward.xyz
        + sky.cam_right.xyz * (in.ndc.x * sky.cam_right.w * sky.cam_forward.w)
        + sky.cam_up.xyz * (in.ndc.y * sky.cam_forward.w)
    );

    // Calm deep-cosmos base with one lightweight analytic galactic band.
    var color = vec3<f32>(0.004, 0.006, 0.014);
    let gal_normal = normalize(vec3<f32>(0.32, 0.78, 0.54));
    let lat = dot(dir, gal_normal);
    let band = exp(-lat * lat * 12.0) * (0.65 + 0.35 * sin(dir.x * 3.1 + dir.z * 2.4));
    color += vec3<f32>(0.016, 0.024, 0.050) * band;

    // Two crisp, pinpoint, non-blooming star layers (< 0.92 HDR bloom threshold).
    color += star_layer(dir, 180.0, 0.992, 0.58);
    color += star_layer(dir, 320.0, 0.994, 0.34);

    return vec4<f32>(max(color, vec3<f32>(0.0)), 1.0);
}
