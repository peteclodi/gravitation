struct BloomUniforms {
    texel_size: vec2<f32>,
    threshold: f32,
    strength: f32,
};

@group(0) @binding(0) var<uniform> bloom: BloomUniforms;
@group(0) @binding(1) var src_tex: texture_2d<f32>;
@group(0) @binding(2) var src_samp: sampler;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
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
    out.clip_pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

fn sanitize_rgb(c: vec3<f32>) -> vec3<f32> {
    return select(vec3<f32>(0.0), max(c, vec3<f32>(0.0)), c == c);
}

fn soft_threshold(color: vec3<f32>, thr: f32) -> vec3<f32> {
    let lum = max(color.r, max(color.g, color.b));
    let knee = thr * 0.5 + 1e-4;
    let soft = clamp(lum - thr + knee, 0.0, 2.0 * knee);
    let contrib = (soft * soft) / (4.0 * knee);
    let keep = max(contrib, lum - thr) / max(lum, 1e-5);
    return color * max(keep, 0.0);
}

@fragment
fn fs_downsample_threshold(in: VsOut) -> @location(0) vec4<f32> {
    let t = bloom.texel_size;
    // Compact Dual-Kawase 5-tap downsample with optional soft HDR threshold.
    let c0 = sanitize_rgb(textureSample(src_tex, src_samp, in.uv).rgb) * 0.5;
    let c1 = sanitize_rgb(textureSample(src_tex, src_samp, in.uv + vec2<f32>(-t.x, -t.y)).rgb) * 0.125;
    let c2 = sanitize_rgb(textureSample(src_tex, src_samp, in.uv + vec2<f32>(t.x, -t.y)).rgb) * 0.125;
    let c3 = sanitize_rgb(textureSample(src_tex, src_samp, in.uv + vec2<f32>(-t.x, t.y)).rgb) * 0.125;
    let c4 = sanitize_rgb(textureSample(src_tex, src_samp, in.uv + vec2<f32>(t.x, t.y)).rgb) * 0.125;
    var sum = c0 + c1 + c2 + c3 + c4;
    if (bloom.threshold > 0.0) {
        sum = soft_threshold(sum, bloom.threshold);
    }
    return vec4<f32>(sum, 1.0);
}

@fragment
fn fs_upsample_tent(in: VsOut) -> @location(0) vec4<f32> {
    let t = bloom.texel_size;
    // 9-tap tent filter for smooth wide-radius bloom halos.
    var sum = sanitize_rgb(textureSample(src_tex, src_samp, in.uv).rgb) * 4.0;
    sum += sanitize_rgb(textureSample(src_tex, src_samp, in.uv + vec2<f32>(-t.x, 0.0)).rgb) * 2.0;
    sum += sanitize_rgb(textureSample(src_tex, src_samp, in.uv + vec2<f32>(t.x, 0.0)).rgb) * 2.0;
    sum += sanitize_rgb(textureSample(src_tex, src_samp, in.uv + vec2<f32>(0.0, -t.y)).rgb) * 2.0;
    sum += sanitize_rgb(textureSample(src_tex, src_samp, in.uv + vec2<f32>(0.0, t.y)).rgb) * 2.0;
    sum += sanitize_rgb(textureSample(src_tex, src_samp, in.uv + vec2<f32>(-t.x, -t.y)).rgb);
    sum += sanitize_rgb(textureSample(src_tex, src_samp, in.uv + vec2<f32>(t.x, -t.y)).rgb);
    sum += sanitize_rgb(textureSample(src_tex, src_samp, in.uv + vec2<f32>(-t.x, t.y)).rgb);
    sum += sanitize_rgb(textureSample(src_tex, src_samp, in.uv + vec2<f32>(t.x, t.y)).rgb);
    return vec4<f32>((sum / 16.0) * bloom.strength, 1.0);
}
