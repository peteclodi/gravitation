struct GpuParticle {
    pos_temp: vec4<f32>,    // xyz = rel pos, w = temp_norm
    vel_host: vec4<f32>,    // xyz = vel, w = host_idx (-1 free)
    ring_params: vec4<f32>, // x = r, y = theta, z = omega, w = tilt
};

struct HostBody {
    pos_mass: vec4<f32>, // xyz = rel pos, w = mass_solar
    vel_rad: vec4<f32>,  // xyz = vel, w = radius_au
};

struct ComputeParams {
    dt_days: f32,
    particle_count: u32,
    host_count: u32,
    g_const: f32,
};

@group(0) @binding(0) var<uniform> cfg: ComputeParams;
@group(0) @binding(1) var<storage, read_write> particles: array<GpuParticle>;
@group(0) @binding(2) var<storage, read> hosts: array<HostBody>;

@compute @workgroup_size(128)
fn cs_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= cfg.particle_count) {
        return;
    }

    var p = particles[idx];
    let host_idx = i32(round(p.vel_host.w));

    // Analytic Keplerian ring advance (unconditionally stable at any time warp).
    if (host_idx >= 0 && u32(host_idx) < cfg.host_count) {
        let h = hosts[u32(host_idx)];
        let r = p.ring_params.x;
        let omega = p.ring_params.z;
        let theta = p.ring_params.y + omega * cfg.dt_days;
        let tilt = p.ring_params.w;
        let s_t = sin(theta);
        let c_t = cos(theta);
        let s_tilt = sin(tilt);
        let c_tilt = cos(tilt);

        let lx = r * c_t;
        let ly = r * s_t;
        p.pos_temp = vec4<f32>(
            h.pos_mass.x + lx,
            h.pos_mass.y + ly * c_tilt,
            h.pos_mass.z + ly * s_tilt,
            p.pos_temp.w,
        );
        p.ring_params.y = theta;
        particles[idx] = p;
        return;
    }

    // Symplectic Euler/Verlet step for free debris particles with smooth cooling.
    var acc = vec3<f32>(0.0);
    for (var i = 0u; i < cfg.host_count; i = i + 1u) {
        let h = hosts[i];
        if (h.pos_mass.w <= 0.0) {
            continue;
        }
        let d = p.pos_temp.xyz - h.pos_mass.xyz;
        let soft = max(h.vel_rad.w * 0.05, 1e-6);
        let r2 = dot(d, d) + soft * soft;
        let inv_r3 = 1.0 / (r2 * sqrt(r2));
        acc -= d * (cfg.g_const * h.pos_mass.w * inv_r3);
    }

    let next_vel = p.vel_host.xyz + acc * cfg.dt_days;
    let next_pos = p.pos_temp.xyz + next_vel * cfg.dt_days;
    let cool = exp(-abs(cfg.dt_days) * 0.035);
    let next_temp = select(p.pos_temp.w, 0.16 + (p.pos_temp.w - 0.16) * cool, p.pos_temp.w > 0.16);

    p.pos_temp = vec4<f32>(next_pos, next_temp);
    p.vel_host = vec4<f32>(next_vel, -1.0);
    particles[idx] = p;
}
