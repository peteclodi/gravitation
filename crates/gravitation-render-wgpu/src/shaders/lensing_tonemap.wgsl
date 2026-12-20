struct LensEntry {
    // xy = screen UV, z = Einstein radius (in screen-height units), w = shadow radius (0 if none)
    uv_radii: vec4<f32>,
};

struct PostUniforms {
    aspect: f32,
    exposure: f32,
    bloom_intensity: f32,
    enable_lensing: f32,
    lens_count: u32,
    enable_bloom: u32,
    _pad0: u32,
    _pad1: u32,
    lenses: array<LensEntry, 8>,
};

@group(0) @binding(0) var<uniform> post: PostUniforms;
@group(0) @binding(1) var scene_tex: texture_2d<f32>;
@group(0) @binding(2) var bloom_tex: texture_2d<f32>;
@group(0) @binding(3) var lin_samp: sampler;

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

fn aces_filmic(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var sample_uv = in.uv;
    var photon_glow = vec3<f32>(0.0);
    var shadow_mask = 1.0;

    if (post.enable_lensing > 0.5 && post.lens_count > 0u) {
        var total_offset = vec2<f32>(0.0);
        let count = min(post.lens_count, 8u);
        for (var i = 0u; i < count; i = i + 1u) {
            let lens = post.lenses[i].uv_radii;
            var d = in.uv - lens.xy;
            d.x *= post.aspect;
            let r = length(d);
            let r_e = lens.z;
            let r_s = lens.w;

            // Smooth Schwarzschild ray deflection creating Einstein rings around compact masses.
            if (r_e > 1e-4 && r > 1e-5 && r < r_e * 8.0) {
                let falloff = 1.0 - smoothstep(r_e * 3.0, r_e * 8.0, r);
                let defl = (r_e * r_e) / max(r, r_e * 0.55) * falloff;
                let dir = d / r;
                var off = -dir * defl * 0.58;
                off.x /= max(post.aspect, 0.1);
                total_offset += off;

                if (r_s > 0.0) {
                    let ring_d = (r - r_s * 1.48) / max(r_s * 0.18, 0.002);
                    photon_glow += vec3<f32>(1.55, 0.96, 0.48) * exp(-ring_d * ring_d) * 0.55;
                    shadow_mask *= smoothstep(r_s * 0.85, r_s * 1.05, r);
                }
            }
        }
        sample_uv = clamp(in.uv + total_offset, vec2<f32>(0.001), vec2<f32>(0.999));
    }

    var hdr = sanitize_rgb(textureSample(scene_tex, lin_samp, sample_uv).rgb) * shadow_mask + photon_glow;
    if (post.enable_bloom > 0u) {
        let bloom_rgb = sanitize_rgb(textureSample(bloom_tex, lin_samp, sample_uv).rgb);
        hdr += bloom_rgb * post.bloom_intensity;
    }

    let mapped = aces_filmic(sanitize_rgb(hdr) * post.exposure);
    return vec4<f32>(mapped, 1.0);
}
