struct SkyUniforms {
    inv_view_proj: mat4x4<f32>,
    time_sec: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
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
    let nx00 = mix(n000, n100, u.x);
    let nx10 = mix(n010, n110, u.x);
    let nx01 = mix(n001, n101, u.x);
    let nx11 = mix(n011, n111, u.x);
    let nxy0 = mix(nx00, nx10, u.y);
    let nxy1 = mix(nx01, nx11, u.y);
    return mix(nxy0, nxy1, u.z);
}

fn fbm(p: vec3<f32>) -> f32 {
    var val = 0.0;
    var amp = 0.5;
    var freq = 1.0;
    for (var i = 0; i < 4; i = i + 1) {
        val += amp * noise3(p * freq);
        freq *= 2.04;
        amp *= 0.5;
    }
    return val;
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
    let core = exp(-d * d * 24.0);
    let temp = hash31(cell + vec3<f32>(23.4, 1.9, 8.8));
    let tint = mix(vec3<f32>(1.0, 0.72, 0.50), vec3<f32>(0.68, 0.84, 1.0), temp);
    let twinkle = 0.92 + 0.08 * sin(sky.time_sec * (1.2 + rnd * 2.5) + rnd * 40.0);
    let intensity = pow((rnd - threshold) / (1.0 - threshold), 1.8) * brightness * twinkle;
    return tint * core * intensity;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let far_h = sky.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let near_h = sky.inv_view_proj * vec4<f32>(in.ndc, 0.0, 1.0);
    let dir = normalize(far_h.xyz / far_h.w - near_h.xyz / near_h.w);

    // Deep cosmos base.
    var color = vec3<f32>(0.004, 0.006, 0.014);

    // Tilted Milky Way galactic band.
    let gal_normal = normalize(vec3<f32>(0.32, 0.78, 0.54));
    let lat = dot(dir, gal_normal);
    let band = exp(-lat * lat * 18.0);
    let clouds = fbm(dir * 5.2 + vec3<f32>(1.2, 3.7, 0.9));
    let dust = fbm(dir * 12.0 + vec3<f32>(5.4, 2.1, 4.3));
    let core_dir = normalize(vec3<f32>(-0.82, 0.25, 0.51));
    let core = pow(max(dot(dir, core_dir), 0.0), 4.0);

    let mw_cool = vec3<f32>(0.045, 0.068, 0.13) * band * smoothstep(0.28, 0.85, clouds);
    let mw_warm = vec3<f32>(0.18, 0.12, 0.08) * band * core * (0.4 + 0.6 * clouds);
    let dust_mask = 1.0 - 0.58 * band * smoothstep(0.45, 0.82, dust);
    color += (mw_cool + mw_warm) * dust_mask;

    // Subtle multi-scale procedural starfields (with HDR highlights for bloom).
    color += star_layer(dir, 140.0, 0.988, 3.8);
    color += star_layer(dir, 260.0, 0.991, 1.9);
    color += star_layer(dir, 420.0, 0.993, 0.85);

    return vec4<f32>(color, 1.0);
}
