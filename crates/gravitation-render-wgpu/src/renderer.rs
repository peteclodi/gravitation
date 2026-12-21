//! Native `wgpu` HDR 3D renderer:
//! Skybox -> Spacetime Grid (default OFF) -> Orbit Trails -> PBR NASA 2K Planets ->
//! Instanced Particles (with optional WGSL Compute) -> Dual-Kawase Bloom ->
//! Full-Screen Schwarzschild Gravitational Lensing + ACES Filmic Tonemapping.
#![allow(clippy::cast_possible_truncation)]

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use glam::Vec3 as GlVec3;
use gravitation_sim::gravitation_core::units::G;
use gravitation_sim::gravitation_core::{BodyKind, SimEvent, Vec3 as SimVec3};
use gravitation_sim::{
    catalog_entry, compute_exhibit_radius_au, encode_body_kind, BodyCategory, SimRuntime,
};
use wgpu::util::DeviceExt;

use crate::camera::CameraRenderView;
use crate::mesh::{
    build_spacetime_grid_indices, build_uv_sphere, GridVertex, LineVertex, SphereVertex,
};
use crate::textures::{PlanetTextureAtlas, PlanetTextureId};
use crate::tier::{normalize_msaa_samples, RenderQualitySettings};

pub const SKYBOX_WGSL: &str = include_str!("shaders/skybox.wgsl");
pub const BODY_PBR_WGSL: &str = include_str!("shaders/body_pbr.wgsl");
pub const PARTICLES_WGSL: &str = include_str!("shaders/particles.wgsl");
pub const PARTICLE_COMPUTE_WGSL: &str = include_str!("shaders/particle_compute.wgsl");
pub const SPACETIME_GRID_WGSL: &str = include_str!("shaders/spacetime_grid.wgsl");
pub const LINES_WGSL: &str = include_str!("shaders/lines.wgsl");
pub const SPECTACLE_WGSL: &str = include_str!("shaders/spectacle.wgsl");
pub const RING_DISK_WGSL: &str = include_str!("shaders/ring_disk.wgsl");
pub const BLOOM_WGSL: &str = include_str!("shaders/bloom.wgsl");
pub const LENSING_TONEMAP_WGSL: &str = include_str!("shaders/lensing_tonemap.wgsl");

const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const MAX_TRAIL_POINTS: usize = 160;
const BLOOM_MIPS: usize = 4;
const SPECTACLE_POOL_SIZE: usize = 24;
const MAX_SPECTACLE_INSTANCES: usize = 192;
const MAX_RING_DISKS: usize = 16;

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct RingFrameUniforms {
    view_proj: [[f32; 4]; 4],
    eye_rel: [f32; 4],
    star_pos_lum: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct RingDiskInstance {
    center_rad: [f32; 4],
    axis_u_ratio: [f32; 4],
    axis_v_kind: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct SpectacleFrameUniforms {
    view_proj: [[f32; 4]; 4],
    eye_rel_time: [f32; 4],
    params: [f32; 4], // x = bh_raymarch_steps
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct SpectacleInstance {
    center_mode: [f32; 4],
    axis_u_p0: [f32; 4],
    axis_v_p1: [f32; 4],
    color_boost: [f32; 4],
}

#[derive(Copy, Clone, Debug)]
struct SpectacleSlot {
    active: bool,
    is_roche: bool,
    age_sec: f32,
    duration_sec: f32,
    base_radius_au: f32,
    max_radius_au: f32,
    world_pos: SimVec3,
}

impl Default for SpectacleSlot {
    fn default() -> Self {
        Self {
            active: false,
            is_roche: false,
            age_sec: 0.0,
            duration_sec: 1.5,
            base_radius_au: 0.05,
            max_radius_au: 0.4,
            world_pos: SimVec3::ZERO,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct SkyUniforms {
    forward: [f32; 4], // xyz = forward, w = tan_half_fov
    right: [f32; 4],   // xyz = right, w = aspect
    up: [f32; 4],      // xyz = up, w = time_sec
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct StarLight {
    pos_lum: [f32; 4],
    color_pad: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct BodyFrameUniforms {
    view_proj: [[f32; 4]; 4],
    eye_rel: [f32; 4],
    saturn_pos_rad: [f32; 4],
    stars: [StarLight; 4],
    star_count: u32,
    _pad: [u32; 3],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct BodyInstanceUniform {
    pos_radius: [f32; 4],
    color_emissive: [f32; 4],
    params: [f32; 4],
    extra: [f32; 4],
    orientation: [f32; 4], // x = precession_rad
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct ParticleUniforms {
    view_proj: [[f32; 4]; 4],
    cam_right: [f32; 4],
    cam_up: [f32; 4],
    saturn_pos_rad: [f32; 4],
    primary_star_pos: [f32; 4],
    origin_offset: [f32; 4], // xyz = origin_au for GPU-resident buffer, w = size boost
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct GpuParticle {
    pos_temp: [f32; 4],
    vel_host: [f32; 4],
    ring_params: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct ComputeHostBody {
    pos_mass: [f32; 4],
    vel_rad: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct ComputeParams {
    dt_days: f32,
    particle_count: u32,
    host_count: u32,
    g_const: f32,
    softening_au: f32,
    enable_cooling: u32,
    _pad0: u32,
    _pad1: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct GridUniforms {
    view_proj: [[f32; 4]; 4],
    grid_segments: f32,
    opacity: f32,
    _pad: [f32; 2],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct LineUniforms {
    view_proj: [[f32; 4]; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct BloomUniforms {
    texel_size: [f32; 2],
    threshold: f32,
    strength: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct LensEntry {
    uv_radii: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct PostUniforms {
    aspect: f32,
    exposure: f32,
    bloom_intensity: f32,
    enable_lensing: f32,
    lens_count: u32,
    enable_bloom: u32,
    _pad: [u32; 2],
    lenses: [LensEntry; 8],
}

/// Per-frame GPU performance telemetry snapshot exposed to the native HUD.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct RenderPerfStats {
    pub draw_calls: u32,
    pub gpu_particles: usize,
    pub cpu_particles: usize,
    pub hdr_width: u32,
    pub hdr_height: u32,
    pub render_scale: f32,
    pub bloom_mips: usize,
    pub bh_steps: u32,
    pub compute_active: bool,
}

#[derive(Debug)]
struct RenderTargets {
    surface_width: u32,
    surface_height: u32,
    hdr_width: u32,
    hdr_height: u32,
    render_scale: f32,
    bloom_mips: usize,
    _msaa_samples: u32,
    _hdr_color: wgpu::Texture,
    hdr_view: wgpu::TextureView,
    _msaa_color: Option<wgpu::Texture>,
    msaa_view: Option<wgpu::TextureView>,
    _depth: wgpu::Texture,
    depth_view: wgpu::TextureView,
    bloom_textures: Vec<(wgpu::Texture, wgpu::TextureView, u32, u32)>,
    bloom_down_bgs: Vec<wgpu::BindGroup>,
    bloom_up_bgs: Vec<wgpu::BindGroup>,
    post_bg: wgpu::BindGroup,
}

impl RenderTargets {
    #[allow(clippy::too_many_arguments, clippy::cast_sign_loss)]
    fn create(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_width: u32,
        surface_height: u32,
        render_scale: f32,
        msaa_samples: u32,
        bloom_mips: usize,
        bloom_bgl: &wgpu::BindGroupLayout,
        bloom_down_bufs: &[wgpu::Buffer],
        bloom_up_bufs: &[wgpu::Buffer],
        post_bgl: &wgpu::BindGroupLayout,
        post_uniform_buf: &wgpu::Buffer,
        linear_sampler: &wgpu::Sampler,
    ) -> Self {
        let sw = surface_width.max(1);
        let sh = surface_height.max(1);
        let scale = render_scale.clamp(0.5, 1.0);
        let w = ((sw as f32 * scale).round() as u32)
            .max(160)
            .min(sw.max(160));
        let h = ((sh as f32 * scale).round() as u32).max(90).min(sh.max(90));
        let samples = msaa_samples.max(1);
        let mips = bloom_mips.clamp(1, BLOOM_MIPS);

        let hdr_color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hdr_scene_color"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let hdr_view = hdr_color.create_view(&wgpu::TextureViewDescriptor::default());

        let (msaa_color, msaa_view) = if samples > 1 {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("hdr_scene_msaa"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format: HDR_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            (Some(tex), Some(view))
        } else {
            (None, None)
        };

        let depth = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene_depth"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());

        let mut bloom_textures = Vec::with_capacity(mips);
        let mut bw = (w / 2).max(1);
        let mut bh = (h / 2).max(1);
        for level in 0..mips {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(&format!("bloom_mip_{level}")),
                size: wgpu::Extent3d {
                    width: bw,
                    height: bh,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: HDR_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            bloom_textures.push((tex, view, bw, bh));
            bw = (bw / 2).max(1);
            bh = (bh / 2).max(1);
        }

        // Pre-build static bloom downsample/upsample BindGroups & uniforms (zero per-frame allocations!).
        let mut bloom_down_bgs = Vec::with_capacity(mips);
        for level in 0..mips {
            let (src_view, src_w, src_h, thr) = if level == 0 {
                (&hdr_view, w, h, 0.92_f32)
            } else {
                let (_, ref view, lw, lh) = bloom_textures[level - 1];
                (view, lw, lh, 0.0_f32)
            };
            queue.write_buffer(
                &bloom_down_bufs[level],
                0,
                bytemuck::bytes_of(&BloomUniforms {
                    texel_size: [1.0 / src_w.max(1) as f32, 1.0 / src_h.max(1) as f32],
                    threshold: thr,
                    strength: 1.0,
                }),
            );
            bloom_down_bgs.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("bloom_down_bg_cached"),
                layout: bloom_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: bloom_down_bufs[level].as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(src_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(linear_sampler),
                    },
                ],
            }));
        }

        let mut bloom_up_bgs = Vec::with_capacity(mips.saturating_sub(1));
        for level in 0..(mips.saturating_sub(1)) {
            let (_, ref src_view, src_w, src_h) = bloom_textures[level + 1];
            queue.write_buffer(
                &bloom_up_bufs[level],
                0,
                bytemuck::bytes_of(&BloomUniforms {
                    texel_size: [1.0 / src_w.max(1) as f32, 1.0 / src_h.max(1) as f32],
                    threshold: 0.0,
                    strength: 0.85,
                }),
            );
            bloom_up_bgs.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("bloom_up_bg_cached"),
                layout: bloom_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: bloom_up_bufs[level].as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(src_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(linear_sampler),
                    },
                ],
            }));
        }

        let post_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("post_bg_cached"),
            layout: post_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: post_uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&hdr_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&bloom_textures[0].1),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(linear_sampler),
                },
            ],
        });

        Self {
            surface_width: sw,
            surface_height: sh,
            hdr_width: w,
            hdr_height: h,
            render_scale: scale,
            bloom_mips: mips,
            _msaa_samples: samples,
            _hdr_color: hdr_color,
            hdr_view,
            _msaa_color: msaa_color,
            msaa_view,
            _depth: depth,
            depth_view,
            bloom_textures,
            bloom_down_bgs,
            bloom_up_bgs,
            post_bg,
        }
    }
}

/// Query whether an adapter supports `Rgba16Float` HDR render attachment + filtering.
pub fn supports_hdr_render_and_filter(adapter: &wgpu::Adapter) -> bool {
    let features = adapter.get_texture_format_features(HDR_FORMAT);
    features
        .allowed_usages
        .contains(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING)
        && features
            .flags
            .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE)
}

/// Query portable MSAA sample count supported by both HDR color and depth targets (`1` or `4`).
pub fn supported_msaa_samples(adapter: &wgpu::Adapter, requested: u32) -> u32 {
    if requested < 4 {
        return 1;
    }
    let hdr = adapter.get_texture_format_features(HDR_FORMAT).flags;
    let depth = adapter.get_texture_format_features(DEPTH_FORMAT).flags;
    if hdr.contains(
        wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4
            | wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE,
    ) && depth.contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4)
    {
        4
    } else {
        1
    }
}

#[derive(Debug)]
struct ComputeParticleResources {
    params_buf: wgpu::Buffer,
    particles_buf: wgpu::Buffer,
    hosts_buf: wgpu::Buffer,
    capacity: usize,
    active_count: usize,
    bg: wgpu::BindGroup,
    pipeline: wgpu::ComputePipeline,
}

/// Shared native `wgpu` 3D renderer used by Windows, Linux/Crostini, and Android/Fire HD 10.
#[derive(Debug)]
pub struct GravitationRenderer {
    surface_format: wgpu::TextureFormat,
    quality: RenderQualitySettings,
    max_msaa_samples: u32,
    targets: RenderTargets,
    _atlas: PlanetTextureAtlas,
    linear_sampler: wgpu::Sampler,

    sphere_vb: wgpu::Buffer,
    sphere_ib: wgpu::Buffer,
    sphere_index_count: u32,
    sphere_lo_vb: wgpu::Buffer,
    sphere_lo_ib: wgpu::Buffer,
    sphere_lo_index_count: u32,

    sky_uniform_buf: wgpu::Buffer,
    sky_bg: wgpu::BindGroup,
    sky_pipeline: wgpu::RenderPipeline,

    body_frame_buf: wgpu::Buffer,
    body_instance_buf: wgpu::Buffer,
    max_body_uniforms: usize,
    body_frame_bgl: wgpu::BindGroupLayout,
    body_frame_bg: wgpu::BindGroup,
    body_tex_bg: wgpu::BindGroup,
    body_pipeline: wgpu::RenderPipeline,

    particle_uniform_buf: wgpu::Buffer,
    particle_instance_buf: wgpu::Buffer,
    particle_capacity: usize,
    particle_bg: wgpu::BindGroup,
    particle_pipeline: wgpu::RenderPipeline,

    gpu_particle_uniform_buf: wgpu::Buffer,
    gpu_particle_bg: wgpu::BindGroup,
    gpu_particle_pipeline: wgpu::RenderPipeline,

    compute: Option<ComputeParticleResources>,

    grid_uniform_buf: wgpu::Buffer,
    grid_vb: wgpu::Buffer,
    grid_ib: wgpu::Buffer,
    grid_index_count: u32,
    grid_segments_built: usize,
    grid_bg: wgpu::BindGroup,
    grid_pipeline: wgpu::RenderPipeline,

    line_uniform_buf: wgpu::Buffer,
    line_vb: wgpu::Buffer,
    line_capacity: usize,
    line_bg: wgpu::BindGroup,
    line_pipeline: wgpu::RenderPipeline,

    spectacle_uniform_buf: wgpu::Buffer,
    spectacle_instance_buf: wgpu::Buffer,
    spectacle_bg: wgpu::BindGroup,
    spectacle_pipeline: wgpu::RenderPipeline,
    spectacle_slots: Vec<SpectacleSlot>,
    spectacle_cursor: usize,
    spectacle_scratch: Vec<SpectacleInstance>,
    ring_disk_uniform_buf: wgpu::Buffer,
    ring_disk_instance_buf: wgpu::Buffer,
    ring_disk_bg: wgpu::BindGroup,
    ring_disk_pipeline: wgpu::RenderPipeline,
    ring_disk_scratch: Vec<RingDiskInstance>,
    last_time_sec: f32,

    bloom_bgl: wgpu::BindGroupLayout,
    bloom_down_pipeline: wgpu::RenderPipeline,
    bloom_up_pipeline: wgpu::RenderPipeline,
    bloom_down_uniform_bufs: Vec<wgpu::Buffer>,
    bloom_up_uniform_bufs: Vec<wgpu::Buffer>,

    post_uniform_buf: wgpu::Buffer,
    post_bgl: wgpu::BindGroupLayout,
    post_pipeline: wgpu::RenderPipeline,

    selected_body_id: Option<u64>,
    visual_spin_phases: HashMap<u64, f64>,
    trails: HashMap<u64, Vec<SimVec3>>,
    trail_scratch: Vec<LineVertex>,
    preview_points_world: Vec<SimVec3>,
    preview_color: [f32; 4],
    particle_scratch: Vec<[f32; 4]>,
    body_hi_scratch: Vec<BodyInstanceUniform>,
    body_lo_scratch: Vec<BodyInstanceUniform>,
    body_upload_scratch: Vec<BodyInstanceUniform>,
    host_scratch: Vec<ComputeHostBody>,
    last_stats: RenderPerfStats,
}

impl GravitationRenderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        quality: RenderQualitySettings,
    ) -> Result<Self, String> {
        let max_msaa = normalize_msaa_samples(quality.msaa_samples, 4);
        Self::new_with_limits(
            device,
            queue,
            surface_format,
            width,
            height,
            quality,
            max_msaa,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_with_limits(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        mut quality: RenderQualitySettings,
        max_msaa_samples: u32,
    ) -> Result<Self, String> {
        let max_msaa_samples = normalize_msaa_samples(max_msaa_samples, 4);
        quality.msaa_samples = normalize_msaa_samples(quality.msaa_samples, max_msaa_samples);

        let (mut atlas_w, mut atlas_h) = quality.atlas_dimensions();
        if device.limits().max_texture_dimension_2d < 2048 {
            atlas_w = 1024;
            atlas_h = 512;
        }
        let atlas = PlanetTextureAtlas::upload(device, queue, atlas_w, atlas_h)?;

        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post_linear_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let (sphere_verts, sphere_indices) = build_uv_sphere(48, 32);
        let sphere_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sphere_vb"),
            contents: bytemuck::cast_slice(&sphere_verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let sphere_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sphere_ib"),
            contents: bytemuck::cast_slice(&sphere_indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let (sphere_lo_verts, sphere_lo_indices) = build_uv_sphere(16, 12);
        let sphere_lo_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sphere_lo_vb"),
            contents: bytemuck::cast_slice(&sphere_lo_verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let sphere_lo_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sphere_lo_ib"),
            contents: bytemuck::cast_slice(&sphere_lo_indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        // --- Skybox ---
        let sky_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("skybox_wgsl"),
            source: wgpu::ShaderSource::Wgsl(SKYBOX_WGSL.into()),
        });
        let sky_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky_uniform_buf"),
            size: std::mem::size_of::<SkyUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sky_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky_bgl"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::FRAGMENT)],
        });
        let sky_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sky_bg"),
            layout: &sky_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: sky_uniform_buf.as_entire_binding(),
            }],
        });
        let sky_pipeline = create_sky_pipeline(device, &sky_shader, &sky_bgl, quality.msaa_samples);

        // --- Bodies (hardware instanced across hi/lo LOD spheres) ---
        let body_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("body_pbr_wgsl"),
            source: wgpu::ShaderSource::Wgsl(BODY_PBR_WGSL.into()),
        });
        let body_size = std::mem::size_of::<BodyInstanceUniform>() as u64;
        let max_body_uniforms = 64_usize;

        let body_frame_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("body_frame_buf"),
            size: std::mem::size_of::<BodyFrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let body_instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("body_instance_buf"),
            size: body_size * max_body_uniforms as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let body_frame_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("body_frame_bgl"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let body_tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("body_tex_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let body_frame_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("body_frame_bg"),
            layout: &body_frame_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: body_frame_buf.as_entire_binding(),
            }],
        });
        let body_tex_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("body_tex_bg"),
            layout: &body_tex_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&atlas.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&atlas.sampler),
                },
            ],
        });
        let body_pipeline = create_body_pipeline(
            device,
            &body_shader,
            &body_frame_bgl,
            &body_tex_bgl,
            quality.msaa_samples,
        );

        // --- Particles (instanced quads) ---
        let particle_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("particles_wgsl"),
            source: wgpu::ShaderSource::Wgsl(PARTICLES_WGSL.into()),
        });
        let particle_capacity = quality.max_particles.max(256);
        let particle_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("particle_uniform_buf"),
            size: std::mem::size_of::<ParticleUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let particle_instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("particle_instance_buf"),
            size: (particle_capacity * std::mem::size_of::<[f32; 4]>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let particle_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particle_bgl"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let particle_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("particle_bg"),
            layout: &particle_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: particle_uniform_buf.as_entire_binding(),
            }],
        });
        let particle_pipeline = create_particle_pipeline(
            device,
            &particle_shader,
            &particle_bgl,
            quality.msaa_samples,
            std::mem::size_of::<[f32; 4]>() as u64,
        );

        let gpu_particle_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gpu_particle_uniform_buf"),
            size: std::mem::size_of::<ParticleUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let gpu_particle_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gpu_particle_bg"),
            layout: &particle_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: gpu_particle_uniform_buf.as_entire_binding(),
            }],
        });
        let gpu_particle_pipeline = create_particle_pipeline(
            device,
            &particle_shader,
            &particle_bgl,
            quality.msaa_samples,
            std::mem::size_of::<GpuParticle>() as u64,
        );

        // --- Optional GPU Compute Particle Pipeline (only when adapter supports storage buffers + compute) ---
        let limits = device.limits();
        let compute = if quality.enable_compute_particles
            && limits.max_storage_buffers_per_shader_stage >= 2
            && limits.max_compute_workgroups_per_dimension > 0
        {
            let compute_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("particle_compute_wgsl"),
                source: wgpu::ShaderSource::Wgsl(PARTICLE_COMPUTE_WGSL.into()),
            });
            let compute_capacity = quality.max_particles.clamp(10_000, 100_000);
            let compute_params_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("compute_params_buf"),
                size: std::mem::size_of::<ComputeParams>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let compute_particles_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("compute_particles_buf"),
                size: (compute_capacity * std::mem::size_of::<GpuParticle>()) as u64,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let compute_hosts_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("compute_hosts_buf"),
                size: (64 * std::mem::size_of::<ComputeHostBody>()) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let compute_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("compute_bgl"),
                entries: &[
                    uniform_entry(0, wgpu::ShaderStages::COMPUTE),
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: false },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: true },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });
            let compute_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("compute_bg"),
                layout: &compute_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: compute_params_buf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: compute_particles_buf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: compute_hosts_buf.as_entire_binding(),
                    },
                ],
            });
            let compute_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("compute_pl"),
                bind_group_layouts: &[Some(&compute_bgl)],
                immediate_size: 0,
            });
            let compute_pipeline =
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some("particle_compute_pipeline"),
                    layout: Some(&compute_pl),
                    module: &compute_shader,
                    entry_point: Some("cs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    cache: None,
                });
            Some(ComputeParticleResources {
                params_buf: compute_params_buf,
                particles_buf: compute_particles_buf,
                hosts_buf: compute_hosts_buf,
                capacity: compute_capacity,
                active_count: 0,
                bg: compute_bg,
                pipeline: compute_pipeline,
            })
        } else {
            quality.enable_compute_particles = false;
            None
        };

        // --- Spacetime Grid (default OFF) ---
        let grid_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("spacetime_grid_wgsl"),
            source: wgpu::ShaderSource::Wgsl(SPACETIME_GRID_WGSL.into()),
        });
        let grid_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grid_uniform_buf"),
            size: std::mem::size_of::<GridUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let grid_segments_built = quality.spacetime_grid_segments.clamp(8, 128);
        let grid_indices = build_spacetime_grid_indices(grid_segments_built);
        let grid_side = grid_segments_built + 1;
        let grid_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grid_vb"),
            size: (grid_side * grid_side * std::mem::size_of::<GridVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let grid_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("grid_ib"),
            contents: bytemuck::cast_slice(&grid_indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let grid_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grid_bgl"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let grid_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("grid_bg"),
            layout: &grid_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: grid_uniform_buf.as_entire_binding(),
            }],
        });
        let grid_pipeline =
            create_grid_pipeline(device, &grid_shader, &grid_bgl, quality.msaa_samples);

        // --- Orbit Trails & Preview Lines ---
        let line_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lines_wgsl"),
            source: wgpu::ShaderSource::Wgsl(LINES_WGSL.into()),
        });
        let line_capacity = 8_192_usize;
        let line_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("line_uniform_buf"),
            size: std::mem::size_of::<LineUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let line_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("line_vb"),
            size: (line_capacity * std::mem::size_of::<LineVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let line_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("line_bgl"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX)],
        });
        let line_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("line_bg"),
            layout: &line_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: line_uniform_buf.as_entire_binding(),
            }],
        });
        let line_pipeline =
            create_line_pipeline(device, &line_shader, &line_bgl, quality.msaa_samples);

        // --- Kerr Black Hole Accretion Disk, Relativistic Jets & Collision Fireballs ---
        let spectacle_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("spectacle_wgsl"),
            source: wgpu::ShaderSource::Wgsl(SPECTACLE_WGSL.into()),
        });
        let spectacle_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("spectacle_uniform_buf"),
            size: std::mem::size_of::<SpectacleFrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let spectacle_instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("spectacle_instance_buf"),
            size: (MAX_SPECTACLE_INSTANCES * std::mem::size_of::<SpectacleInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let spectacle_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("spectacle_bgl"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let spectacle_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("spectacle_bg"),
            layout: &spectacle_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: spectacle_uniform_buf.as_entire_binding(),
            }],
        });
        let spectacle_pipeline = create_spectacle_pipeline(
            device,
            &spectacle_shader,
            &spectacle_bgl,
            quality.msaa_samples,
        );

        let ring_disk_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ring_disk_wgsl"),
            source: wgpu::ShaderSource::Wgsl(RING_DISK_WGSL.into()),
        });
        let ring_disk_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ring_disk_uniform_buf"),
            size: std::mem::size_of::<RingFrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ring_disk_instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ring_disk_instance_buf"),
            size: (MAX_RING_DISKS * std::mem::size_of::<RingDiskInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ring_disk_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ring_disk_bgl"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let ring_disk_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ring_disk_bg"),
            layout: &ring_disk_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: ring_disk_uniform_buf.as_entire_binding(),
            }],
        });
        let ring_disk_pipeline = create_ring_disk_pipeline(
            device,
            &ring_disk_shader,
            &ring_disk_bgl,
            quality.msaa_samples,
        );

        // --- Dual-Kawase HDR Bloom ---
        let bloom_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bloom_wgsl"),
            source: wgpu::ShaderSource::Wgsl(BLOOM_WGSL.into()),
        });
        let bloom_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom_bgl"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::FRAGMENT),
                tex2d_entry(1, wgpu::ShaderStages::FRAGMENT),
                sampler_entry(2, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let bloom_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bloom_pl"),
            bind_group_layouts: &[Some(&bloom_bgl)],
            immediate_size: 0,
        });
        let bloom_down_pipeline = create_fullscreen_pipeline(
            device,
            "bloom_down",
            &bloom_pl,
            &bloom_shader,
            "fs_downsample_threshold",
            HDR_FORMAT,
            false,
        );
        let bloom_up_pipeline = create_fullscreen_pipeline(
            device,
            "bloom_up",
            &bloom_pl,
            &bloom_shader,
            "fs_upsample_tent",
            HDR_FORMAT,
            true,
        );
        let bloom_down_uniform_bufs: Vec<wgpu::Buffer> = (0..BLOOM_MIPS)
            .map(|i| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("bloom_down_u_{i}")),
                    size: std::mem::size_of::<BloomUniforms>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .collect();
        let bloom_up_uniform_bufs: Vec<wgpu::Buffer> = (0..BLOOM_MIPS)
            .map(|i| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("bloom_up_u_{i}")),
                    size: std::mem::size_of::<BloomUniforms>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .collect();

        // --- Full-Screen Schwarzschild Lensing + ACES Tonemap ---
        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lensing_tonemap_wgsl"),
            source: wgpu::ShaderSource::Wgsl(LENSING_TONEMAP_WGSL.into()),
        });
        let post_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("post_uniform_buf"),
            size: std::mem::size_of::<PostUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post_bgl"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::FRAGMENT),
                tex2d_entry(1, wgpu::ShaderStages::FRAGMENT),
                tex2d_entry(2, wgpu::ShaderStages::FRAGMENT),
                sampler_entry(3, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let post_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post_pl"),
            bind_group_layouts: &[Some(&post_bgl)],
            immediate_size: 0,
        });
        let post_pipeline = create_fullscreen_pipeline(
            device,
            "lensing_tonemap",
            &post_pl,
            &post_shader,
            "fs_main",
            surface_format,
            false,
        );

        let targets = RenderTargets::create(
            device,
            queue,
            width,
            height,
            quality.render_scale,
            quality.msaa_samples,
            quality.bloom_mips,
            &bloom_bgl,
            &bloom_down_uniform_bufs,
            &bloom_up_uniform_bufs,
            &post_bgl,
            &post_uniform_buf,
            &linear_sampler,
        );

        Ok(Self {
            surface_format,
            quality,
            max_msaa_samples,
            targets,
            _atlas: atlas,
            linear_sampler,
            sphere_vb,
            sphere_ib,
            sphere_index_count: sphere_indices.len() as u32,
            sphere_lo_vb,
            sphere_lo_ib,
            sphere_lo_index_count: sphere_lo_indices.len() as u32,
            sky_uniform_buf,
            sky_bg,
            sky_pipeline,
            body_frame_buf,
            body_instance_buf,
            max_body_uniforms,
            body_frame_bgl,
            body_frame_bg,
            body_tex_bg,
            body_pipeline,
            particle_uniform_buf,
            particle_instance_buf,
            particle_capacity,
            particle_bg,
            particle_pipeline,
            gpu_particle_uniform_buf,
            gpu_particle_bg,
            gpu_particle_pipeline,
            compute,
            grid_uniform_buf,
            grid_vb,
            grid_ib,
            grid_index_count: grid_indices.len() as u32,
            grid_segments_built,
            grid_bg,
            grid_pipeline,
            line_uniform_buf,
            line_vb,
            line_capacity,
            line_bg,
            line_pipeline,
            spectacle_uniform_buf,
            spectacle_instance_buf,
            spectacle_bg,
            spectacle_pipeline,
            spectacle_slots: vec![SpectacleSlot::default(); SPECTACLE_POOL_SIZE],
            spectacle_cursor: 0,
            spectacle_scratch: Vec::with_capacity(MAX_SPECTACLE_INSTANCES),
            ring_disk_uniform_buf,
            ring_disk_instance_buf,
            ring_disk_bg,
            ring_disk_pipeline,
            ring_disk_scratch: Vec::with_capacity(MAX_RING_DISKS),
            last_time_sec: 0.0,
            bloom_bgl,
            bloom_down_pipeline,
            bloom_up_pipeline,
            bloom_down_uniform_bufs,
            bloom_up_uniform_bufs,
            post_uniform_buf,
            post_bgl,
            post_pipeline,
            selected_body_id: None,
            visual_spin_phases: HashMap::new(),
            trails: HashMap::new(),
            trail_scratch: Vec::with_capacity(2_048),
            preview_points_world: Vec::new(),
            preview_color: [0.3, 1.0, 0.62, 0.9],
            particle_scratch: Vec::with_capacity(2_048),
            body_hi_scratch: Vec::with_capacity(max_body_uniforms),
            body_lo_scratch: Vec::with_capacity(max_body_uniforms),
            body_upload_scratch: Vec::with_capacity(max_body_uniforms),
            host_scratch: Vec::with_capacity(64),
            last_stats: RenderPerfStats::default(),
        })
    }

    pub fn surface_format(&self) -> wgpu::TextureFormat {
        self.surface_format
    }

    pub fn quality(&self) -> &RenderQualitySettings {
        &self.quality
    }

    pub fn set_selected_body(&mut self, body_id: Option<u64>) {
        self.selected_body_id = body_id;
    }

    pub fn set_preview_line(&mut self, points_world: &[SimVec3], color: [f32; 4]) {
        self.preview_points_world.clear();
        self.preview_points_world.extend_from_slice(points_world);
        self.preview_color = color;
    }

    pub fn clear_preview_line(&mut self) {
        self.preview_points_world.clear();
    }

    pub fn has_gpu_compute_pipeline(&self) -> bool {
        self.compute.is_some()
    }

    pub fn supports_gpu_compute_particles(&self) -> bool {
        self.compute.is_some() && self.quality.enable_compute_particles
    }

    pub fn gpu_particle_count(&self) -> usize {
        self.compute.as_ref().map_or(0, |c| c.active_count)
    }

    pub fn last_perf_stats(&self) -> RenderPerfStats {
        self.last_stats
    }

    pub fn clear_gpu_particles(&mut self) {
        if let Some(compute) = &mut self.compute {
            compute.active_count = 0;
        }
    }

    /// Deterministically seed up to `compute_capacity.min(quality.max_particles)` spiral galaxy
    /// stars directly into GPU VRAM for zero-CPU-cost WGSL compute simulation & direct rendering.
    pub fn seed_gpu_galaxies(
        &mut self,
        queue: &wgpu::Queue,
        cores: &[(SimVec3, SimVec3, f64)],
    ) -> usize {
        let Some(compute) = &mut self.compute else {
            return 0;
        };
        if !self.quality.enable_compute_particles || cores.len() < 2 {
            compute.active_count = 0;
            return 0;
        }

        let total = self.quality.max_particles.min(compute.capacity).max(2_000);
        let total = total.min(compute.capacity);
        let per_galaxy = total / 2;
        let mut particles = Vec::with_capacity(per_galaxy * 2);

        let configs = [
            (
                cores[0],
                9.5_f64,
                0.38_f64,
                0.18_f64,
                0.0_f32,
                0x6A1A_0001_u64,
            ),
            (
                cores[1],
                7.8_f64,
                -0.52_f64,
                0.42_f64,
                0.55_f32,
                0x6A1A_0002_u64,
            ),
        ];

        for ((center_pos, center_vel, core_mass), disk_r, tilt_x, tilt_y, warm_bias, mut seed) in
            configs
        {
            if core_mass <= 0.0 {
                continue;
            }
            let mu = G * core_mass;
            let (sx, cx) = tilt_x.sin_cos();
            let (sy, cy) = tilt_y.sin_cos();
            let mut next_f64 = || -> f64 {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                ((seed >> 11) as f64) / ((1_u64 << 53) as f64)
            };

            for i in 0..per_galaxy {
                let u = next_f64();
                let r_norm = u.powf(0.68);
                let r = disk_r * (0.07 + 0.93 * r_norm);
                let arm = if (i & 1) == 0 {
                    0.0
                } else {
                    std::f64::consts::PI
                };
                let swirl = r_norm * 4.4;
                let scatter = (next_f64() - 0.5) * (0.45 + 0.55 * r_norm);
                let theta = (arm + swirl + scatter).rem_euclid(std::f64::consts::TAU);
                let z_local = (next_f64() - 0.5) * disk_r * (0.04 + 0.08 * (1.0 - r_norm));

                let (sin_t, cos_t) = theta.sin_cos();
                let lx = r * cos_t;
                let ly = r * sin_t;

                let ry1 = ly * cx - z_local * sx;
                let rz1 = ly * sx + z_local * cx;
                let rx = lx * cy + rz1 * sy;
                let rz = -lx * sy + rz1 * cy;

                let soft_r = (r * r + (disk_r * 0.08).powi(2)).sqrt();
                let v_circ = (mu / soft_r).sqrt();
                let lvx = -v_circ * sin_t;
                let lvy = v_circ * cos_t;
                let rvy1 = lvy * cx;
                let rvz1 = lvy * sx;
                let rvx = lvx * cy + rvz1 * sy;
                let rvz = -lvx * sy + rvz1 * cy;

                let temp = if r_norm < 0.25 {
                    (0.55 + warm_bias * 0.22 + next_f64() as f32 * 0.14).clamp(0.45, 0.92)
                } else {
                    (0.04 + r_norm as f32 * 0.08 + warm_bias * 0.18 + next_f64() as f32 * 0.05)
                        .clamp(0.03, 0.42)
                };

                particles.push(GpuParticle {
                    pos_temp: [
                        (center_pos.x + rx) as f32,
                        (center_pos.y + ry1) as f32,
                        (center_pos.z + rz) as f32,
                        temp,
                    ],
                    vel_host: [
                        (center_vel.x + rvx) as f32,
                        (center_vel.y + rvy1) as f32,
                        (center_vel.z + rvz) as f32,
                        -1.0,
                    ],
                    ring_params: [0.0; 4],
                });
            }
        }

        compute.active_count = particles.len();
        if !particles.is_empty() {
            queue.write_buffer(&compute.particles_buf, 0, bytemuck::cast_slice(&particles));
        }
        compute.active_count
    }

    pub fn resize(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        if self.targets.surface_width == width && self.targets.surface_height == height {
            return;
        }
        self.targets = RenderTargets::create(
            device,
            queue,
            width,
            height,
            self.quality.render_scale,
            self.quality.msaa_samples,
            self.quality.bloom_mips,
            &self.bloom_bgl,
            &self.bloom_down_uniform_bufs,
            &self.bloom_up_uniform_bufs,
            &self.post_bgl,
            &self.post_uniform_buf,
            &self.linear_sampler,
        );
    }

    pub fn set_quality(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mut quality: RenderQualitySettings,
    ) {
        quality.msaa_samples = normalize_msaa_samples(quality.msaa_samples, self.max_msaa_samples);
        quality.render_scale = quality.render_scale.clamp(0.5, 1.0);
        quality.bloom_mips = quality.bloom_mips.clamp(1, BLOOM_MIPS);
        if self.compute.is_none() {
            quality.enable_compute_particles = false;
        }
        let msaa_changed = quality.msaa_samples != self.quality.msaa_samples;
        let targets_changed = msaa_changed
            || (quality.render_scale - self.targets.render_scale).abs() > 0.005
            || quality.bloom_mips != self.targets.bloom_mips;
        self.quality = quality;
        if targets_changed {
            self.targets = RenderTargets::create(
                device,
                queue,
                self.targets.surface_width,
                self.targets.surface_height,
                self.quality.render_scale,
                self.quality.msaa_samples,
                self.quality.bloom_mips,
                &self.bloom_bgl,
                &self.bloom_down_uniform_bufs,
                &self.bloom_up_uniform_bufs,
                &self.post_bgl,
                &self.post_uniform_buf,
                &self.linear_sampler,
            );
        }
        if msaa_changed {
            let sky_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("skybox_wgsl"),
                source: wgpu::ShaderSource::Wgsl(SKYBOX_WGSL.into()),
            });
            let sky_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("sky_bgl"),
                entries: &[uniform_entry(0, wgpu::ShaderStages::FRAGMENT)],
            });
            self.sky_pipeline =
                create_sky_pipeline(device, &sky_shader, &sky_bgl, self.quality.msaa_samples);

            let body_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("body_pbr_wgsl"),
                source: wgpu::ShaderSource::Wgsl(BODY_PBR_WGSL.into()),
            });
            let body_tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("body_tex_bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2Array,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
            self.body_pipeline = create_body_pipeline(
                device,
                &body_shader,
                &self.body_frame_bgl,
                &body_tex_bgl,
                self.quality.msaa_samples,
            );

            let particle_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("particles_wgsl"),
                source: wgpu::ShaderSource::Wgsl(PARTICLES_WGSL.into()),
            });
            let particle_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("particle_bgl"),
                entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
            });
            self.particle_pipeline = create_particle_pipeline(
                device,
                &particle_shader,
                &particle_bgl,
                self.quality.msaa_samples,
                std::mem::size_of::<[f32; 4]>() as u64,
            );
            self.gpu_particle_pipeline = create_particle_pipeline(
                device,
                &particle_shader,
                &particle_bgl,
                self.quality.msaa_samples,
                std::mem::size_of::<GpuParticle>() as u64,
            );

            let grid_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("spacetime_grid_wgsl"),
                source: wgpu::ShaderSource::Wgsl(SPACETIME_GRID_WGSL.into()),
            });
            let grid_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("grid_bgl"),
                entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
            });
            self.grid_pipeline =
                create_grid_pipeline(device, &grid_shader, &grid_bgl, self.quality.msaa_samples);

            let line_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("lines_wgsl"),
                source: wgpu::ShaderSource::Wgsl(LINES_WGSL.into()),
            });
            let line_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("line_bgl"),
                entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX)],
            });
            self.line_pipeline =
                create_line_pipeline(device, &line_shader, &line_bgl, self.quality.msaa_samples);

            let spectacle_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("spectacle_wgsl"),
                source: wgpu::ShaderSource::Wgsl(SPECTACLE_WGSL.into()),
            });
            let spectacle_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("spectacle_bgl"),
                entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
            });
            self.spectacle_pipeline = create_spectacle_pipeline(
                device,
                &spectacle_shader,
                &spectacle_bgl,
                self.quality.msaa_samples,
            );

            let ring_disk_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("ring_disk_wgsl"),
                source: wgpu::ShaderSource::Wgsl(RING_DISK_WGSL.into()),
            });
            let ring_disk_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ring_disk_bgl"),
                entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
            });
            self.ring_disk_pipeline = create_ring_disk_pipeline(
                device,
                &ring_disk_shader,
                &ring_disk_bgl,
                self.quality.msaa_samples,
            );
        }
    }

    pub fn trigger_event(&mut self, event: &SimEvent, camera_distance_au: f64) {
        let display_scale = (camera_distance_au * 0.045).max(1e-4) as f32;
        let idx = self.spectacle_cursor;
        self.spectacle_cursor = (self.spectacle_cursor + 1) % self.spectacle_slots.len();
        match *event {
            SimEvent::Merger {
                position,
                impact_energy,
                ..
            } => {
                let energy_factor = (1.0 + impact_energy.max(0.0).sqrt() * 12.0).min(2.2) as f32;
                self.spectacle_slots[idx] = SpectacleSlot {
                    active: true,
                    is_roche: false,
                    age_sec: 0.0,
                    duration_sec: 1.85,
                    base_radius_au: (display_scale * 0.28).max(1e-4),
                    max_radius_au: (display_scale * 3.0 * energy_factor).max(2e-3),
                    world_pos: position,
                };
            }
            SimEvent::RocheDisruption {
                position,
                roche_radius_au,
                ..
            } => {
                let rr = roche_radius_au as f32;
                self.spectacle_slots[idx] = SpectacleSlot {
                    active: true,
                    is_roche: true,
                    age_sec: 0.0,
                    duration_sec: 1.25,
                    base_radius_au: (rr * 1.1).max(display_scale * 0.22).max(1e-4),
                    max_radius_au: (rr * 3.8).max(display_scale * 1.75).max(1e-3),
                    world_pos: position,
                };
            }
            SimEvent::StellarEvolution {
                position,
                is_supernova,
                ..
            } => {
                if is_supernova {
                    self.spectacle_slots[idx] = SpectacleSlot {
                        active: true,
                        is_roche: false,
                        age_sec: 0.0,
                        duration_sec: 2.4,
                        base_radius_au: (display_scale * 0.4).max(1e-4),
                        max_radius_au: (display_scale * 5.5).max(5e-3),
                        world_pos: position,
                    };
                }
            }
        }
    }

    pub fn clear_spectacles(&mut self) {
        for slot in &mut self.spectacle_slots {
            slot.active = false;
        }
    }

    pub fn clear_trails(&mut self) {
        self.trails.clear();
    }

    pub fn clear_trail_for(&mut self, body_id: u64) {
        self.trails.remove(&body_id);
    }

    pub fn record_trails(&mut self, runtime: &SimRuntime) {
        let bodies = runtime.bodies();
        self.trails
            .retain(|id, _| bodies.iter().any(|b| b.id == *id));
        for b in bodies {
            let trail = self.trails.entry(b.id).or_default();
            let push = trail
                .last()
                .is_none_or(|prev| prev.distance(b.position) > 1e-6);
            if push {
                if trail.len() >= MAX_TRAIL_POINTS {
                    trail.remove(0);
                }
                trail.push(b.position);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn encode_frame(
        &mut self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        runtime: &SimRuntime,
        camera: &CameraRenderView,
        dt_days: f64,
        sim_time_sec: f32,
    ) {
        let bodies = runtime.bodies();
        let origin = camera.origin_au;
        let view_proj_arr = camera.view_proj.to_cols_array_2d();
        let frame_dt_sec = f64::from((sim_time_sec - self.last_time_sec).clamp(0.0, 0.1));

        // 1. Skybox uniform (direct orthonormal camera basis — zero matrix inversion, NaN-free).
        let tan_half_fov = (camera.fov_y_rad * 0.5).tan().max(0.01);
        queue.write_buffer(
            &self.sky_uniform_buf,
            0,
            bytemuck::bytes_of(&SkyUniforms {
                forward: [
                    camera.forward.x,
                    camera.forward.y,
                    camera.forward.z,
                    tan_half_fov,
                ],
                right: [
                    camera.right.x,
                    camera.right.y,
                    camera.right.z,
                    camera.aspect,
                ],
                up: [camera.up.x, camera.up.y, camera.up.z, sim_time_sec],
            }),
        );

        // 2. Collect star lights, Saturn shadow caster, and gravitational lens uniforms.
        let mut stars = [StarLight {
            pos_lum: [0.0; 4],
            color_pad: [1.0, 0.95, 0.85, 0.0],
        }; 4];
        let mut star_count = 0_u32;
        let mut saturn_pos_rad = [0.0_f32; 4];
        let mut uranus_pos_rad = [0.0_f32; 4];
        let mut lenses = [LensEntry { uv_radii: [0.0; 4] }; 8];
        let mut lens_count = 0_u32;

        let draw_body_count = bodies.len().min(self.max_body_uniforms);
        self.body_hi_scratch.clear();
        self.body_lo_scratch.clear();
        self.host_scratch.clear();
        let half_fov_tan_lod = (camera.fov_y_rad * 0.5).tan().max(0.1);
        let hdr_h_f32 = self.targets.hdr_height.max(1) as f32;
        let mut has_bright_sources = false;

        for b in bodies.iter().take(draw_body_count) {
            let entry = catalog_entry(b.kind);
            if entry.emissive_strength > 0.5
                || matches!(
                    b.kind,
                    BodyKind::BlackHole | BodyKind::BlueGiant | BodyKind::Sun | BodyKind::Magnetar
                )
            {
                has_bright_sources = true;
            }
            if b.mass > 0.0 && self.host_scratch.len() < 64 {
                self.host_scratch.push(ComputeHostBody {
                    pos_mass: [
                        b.position.x as f32,
                        b.position.y as f32,
                        b.position.z as f32,
                        b.mass as f32,
                    ],
                    vel_rad: [
                        b.velocity.x as f32,
                        b.velocity.y as f32,
                        b.velocity.z as f32,
                        b.radius as f32,
                    ],
                });
            }
            let rel_d = b.position - origin;
            let rel = [rel_d.x as f32, rel_d.y as f32, rel_d.z as f32];
            let display_r =
                compute_exhibit_radius_au(b.kind, b.radius, camera.reference_distance_au) as f32;

            if b.kind == BodyKind::Saturn {
                saturn_pos_rad = [rel[0], rel[1], rel[2], display_r];
            } else if b.kind == BodyKind::Uranus {
                uranus_pos_rad = [rel[0], rel[1], rel[2], display_r];
            }
            if matches!(
                entry.category,
                BodyCategory::Star | BodyCategory::CompactRemnant
            ) && b.kind != BodyKind::BlackHole
                && (star_count as usize) < 4
            {
                stars[star_count as usize] = StarLight {
                    pos_lum: [rel[0], rel[1], rel[2], b.luminosity_solar as f32],
                    color_pad: [
                        entry.accent_rgb[0],
                        entry.accent_rgb[1],
                        entry.accent_rgb[2],
                        0.0,
                    ],
                };
                star_count += 1;
            }

            // Collect compact/massive gravitational lenses for full-screen ray bending.
            if self.quality.enable_gravitational_lensing
                && (lens_count as usize) < 8
                && (b.kind == BodyKind::BlackHole
                    || b.kind == BodyKind::NeutronStar
                    || b.kind == BodyKind::Pulsar
                    || b.kind == BodyKind::BlueGiant)
            {
                if let Some(ndc) = camera.project_rel(GlVec3::from_array(rel)) {
                    let uv_x = ndc[0] * 0.5 + 0.5;
                    let uv_y = 0.5 - ndc[1] * 0.5;
                    let dist = GlVec3::from_array(rel).distance(camera.eye_rel).max(1e-5);
                    let apparent_r = (display_r / (dist * half_fov_tan_lod * 2.0)).clamp(0.0, 0.35);
                    let (einstein_r, shadow_r) = match b.kind {
                        BodyKind::BlackHole => (apparent_r * 2.4, apparent_r * 0.98),
                        BodyKind::NeutronStar | BodyKind::Pulsar => (apparent_r * 1.9, 0.0),
                        _ => (apparent_r * 1.35, 0.0),
                    };
                    if uv_x > -0.25
                        && uv_x < 1.25
                        && uv_y > -0.25
                        && uv_y < 1.25
                        && einstein_r > 0.002
                    {
                        lenses[lens_count as usize] = LensEntry {
                            uv_radii: [uv_x, uv_y, einstein_r, shadow_r],
                        };
                        lens_count += 1;
                    }
                }
            }

            // Calm visual spin capped so planets never strobe at 1d/s–12d/s while preserving order.
            let spin_phase = if b.spin_period_days.abs() > 1e-9 && dt_days > 0.0 {
                let raw_omega = std::f64::consts::TAU * (dt_days / b.spin_period_days);
                let max_dtheta = 0.60 * frame_dt_sec;
                let damped = if max_dtheta > 0.0 {
                    raw_omega / (1.0 + raw_omega.abs() / max_dtheta)
                } else {
                    0.0
                };
                let entry_phase = self.visual_spin_phases.entry(b.id).or_insert(0.0);
                *entry_phase = (*entry_phase + damped).rem_euclid(std::f64::consts::TAU);
                *entry_phase as f32
            } else {
                *self.visual_spin_phases.get(&b.id).unwrap_or(&0.0) as f32
            };
            let tilt = b.axial_tilt_rad as f32;
            let precession = ((runtime.time_days() * b.precession_rate_rad_per_day)
                .rem_euclid(std::f64::consts::TAU)) as f32;
            let tex_idx = PlanetTextureId::from_texture_key(entry.texture_key) as f32;
            let body_u = BodyInstanceUniform {
                pos_radius: [rel[0], rel[1], rel[2], display_r],
                color_emissive: [
                    entry.accent_rgb[0],
                    entry.accent_rgb[1],
                    entry.accent_rgb[2],
                    entry.emissive_strength,
                ],
                params: [
                    spin_phase,
                    tilt,
                    tex_idx,
                    f32::from(encode_body_kind(b.kind)),
                ],
                extra: [
                    b.effective_temp_k as f32,
                    if self.selected_body_id == Some(b.id) {
                        1.0
                    } else {
                        0.0
                    },
                    b.magnetic_tilt_rad as f32,
                    b.luminosity_solar as f32,
                ],
                orientation: [precession, 0.0, 0.0, 0.0],
            };
            // Partition bodies into hi-detail vs lo-detail LOD spheres (cutoff: 18 px diameter).
            let dist = GlVec3::from_array(rel).distance(camera.eye_rel).max(1e-5);
            let px_diam = (display_r / (dist * half_fov_tan_lod)) * hdr_h_f32;
            if px_diam >= 18.0 || self.selected_body_id == Some(b.id) {
                self.body_hi_scratch.push(body_u);
            } else {
                self.body_lo_scratch.push(body_u);
            }
        }

        let hi_body_count = self.body_hi_scratch.len();
        let lo_body_count = self.body_lo_scratch.len();
        if hi_body_count + lo_body_count > 0 {
            self.body_upload_scratch.clear();
            self.body_upload_scratch
                .extend_from_slice(&self.body_hi_scratch);
            self.body_upload_scratch
                .extend_from_slice(&self.body_lo_scratch);
            queue.write_buffer(
                &self.body_instance_buf,
                0,
                bytemuck::cast_slice(&self.body_upload_scratch),
            );
        }

        // Fallback sun light if scene has no stars.
        if star_count == 0 {
            stars[0] = StarLight {
                pos_lum: [10.0, -8.0, 12.0, 1.0],
                color_pad: [1.0, 0.96, 0.88, 0.0],
            };
            star_count = 1;
        }

        queue.write_buffer(
            &self.body_frame_buf,
            0,
            bytemuck::bytes_of(&BodyFrameUniforms {
                view_proj: view_proj_arr,
                eye_rel: [
                    camera.eye_rel.x,
                    camera.eye_rel.y,
                    camera.eye_rel.z,
                    sim_time_sec,
                ],
                saturn_pos_rad,
                stars,
                star_count,
                _pad: [0; 3],
            }),
        );

        // 3. Particles upload + optional compute pass.
        self.particle_scratch.clear();
        let src_particles = runtime.particles_f32();
        let p_count = (src_particles.len() / 4).min(self.particle_capacity);
        let saturn_scale_ratio =
            bodies
                .iter()
                .find(|b| b.kind == BodyKind::Saturn)
                .map_or(1.0_f32, |sat| {
                    let disp = compute_exhibit_radius_au(
                        sat.kind,
                        sat.radius,
                        camera.reference_distance_au,
                    );
                    (disp / sat.radius.max(1e-9)) as f32
                });
        let uranus_scale_ratio =
            bodies
                .iter()
                .find(|b| b.kind == BodyKind::Uranus)
                .map_or(1.0_f32, |ura| {
                    let disp = compute_exhibit_radius_au(
                        ura.kind,
                        ura.radius,
                        camera.reference_distance_au,
                    );
                    (disp / ura.radius.max(1e-9)) as f32
                });
        let saturn_rel = GlVec3::new(saturn_pos_rad[0], saturn_pos_rad[1], saturn_pos_rad[2]);
        let uranus_rel = GlVec3::new(uranus_pos_rad[0], uranus_pos_rad[1], uranus_pos_rad[2]);

        for i in 0..p_count {
            let b = i * 4;
            let mut px = src_particles[b];
            let mut py = src_particles[b + 1];
            let mut pz = src_particles[b + 2];
            let temp = src_particles[b + 3];
            // Scale cold Saturn & Uranus ring particles proportionally with their Exhibit display radii.
            if self.quality.show_saturn_rings && temp < 0.36 {
                let p = GlVec3::new(px, py, pz);
                let mut scaled_done = false;
                if saturn_pos_rad[3] > 0.0 {
                    let delta = p - saturn_rel;
                    if delta.length() < (saturn_pos_rad[3] / saturn_scale_ratio.max(1e-4)) * 3.0 {
                        let scaled = saturn_rel + delta * saturn_scale_ratio;
                        px = scaled.x;
                        py = scaled.y;
                        pz = scaled.z;
                        scaled_done = true;
                    }
                }
                if !scaled_done && uranus_pos_rad[3] > 0.0 {
                    let delta = p - uranus_rel;
                    if delta.length() < (uranus_pos_rad[3] / uranus_scale_ratio.max(1e-4)) * 2.6 {
                        let scaled = uranus_rel + delta * uranus_scale_ratio;
                        px = scaled.x;
                        py = scaled.y;
                        pz = scaled.z;
                    }
                }
            }
            self.particle_scratch.push([px, py, pz, temp]);
        }
        if !self.particle_scratch.is_empty() {
            queue.write_buffer(
                &self.particle_instance_buf,
                0,
                bytemuck::cast_slice(&self.particle_scratch),
            );
        }

        let particle_base_size = (camera.reference_distance_au * 0.0042).clamp(1e-5, 0.08) as f32;
        queue.write_buffer(
            &self.particle_uniform_buf,
            0,
            bytemuck::bytes_of(&ParticleUniforms {
                view_proj: view_proj_arr,
                cam_right: [
                    camera.right.x,
                    camera.right.y,
                    camera.right.z,
                    particle_base_size,
                ],
                cam_up: [camera.up.x, camera.up.y, camera.up.z, 0.0],
                saturn_pos_rad,
                primary_star_pos: [
                    stars[0].pos_lum[0],
                    stars[0].pos_lum[1],
                    stars[0].pos_lum[2],
                    1.0,
                ],
                origin_offset: [0.0, 0.0, 0.0, 1.0],
            }),
        );

        // GPU-resident compute particle pass (Colliding Galaxies up to 100k stars directly in VRAM!).
        let mut gpu_draw_count = 0_usize;
        let mut compute_active = false;
        if let Some(compute) = &self.compute {
            if self.quality.enable_compute_particles && compute.active_count > 0 {
                gpu_draw_count = compute.active_count;
                compute_active = true;
                queue.write_buffer(
                    &self.gpu_particle_uniform_buf,
                    0,
                    bytemuck::bytes_of(&ParticleUniforms {
                        view_proj: view_proj_arr,
                        cam_right: [
                            camera.right.x,
                            camera.right.y,
                            camera.right.z,
                            particle_base_size,
                        ],
                        cam_up: [camera.up.x, camera.up.y, camera.up.z, 0.0],
                        saturn_pos_rad: [0.0; 4],
                        primary_star_pos: [0.0; 4],
                        origin_offset: [origin.x as f32, origin.y as f32, origin.z as f32, 1.35],
                    }),
                );
                if dt_days > 0.0 && !self.host_scratch.is_empty() {
                    queue.write_buffer(
                        &compute.hosts_buf,
                        0,
                        bytemuck::cast_slice(&self.host_scratch),
                    );
                    queue.write_buffer(
                        &compute.params_buf,
                        0,
                        bytemuck::bytes_of(&ComputeParams {
                            dt_days: dt_days as f32,
                            particle_count: gpu_draw_count as u32,
                            host_count: self.host_scratch.len() as u32,
                            g_const: G as f32,
                            softening_au: 0.65,
                            enable_cooling: 0,
                            _pad0: 0,
                            _pad1: 0,
                        }),
                    );
                    let mut cpass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("particle_compute_pass"),
                        timestamp_writes: None,
                    });
                    cpass.set_pipeline(&compute.pipeline);
                    cpass.set_bind_group(0, &compute.bg, &[]);
                    let workgroups = (gpu_draw_count as u32).div_ceil(128).max(1);
                    cpass.dispatch_workgroups(workgroups, 1, 1);
                }
            }
        }

        // 4. Orbit trails upload.
        self.trail_scratch.clear();
        if self.quality.show_orbit_trails {
            for b in bodies {
                if let Some(pts) = self.trails.get(&b.id) {
                    if pts.len() < 2 {
                        continue;
                    }
                    let rgb = catalog_entry(b.kind).accent_rgb;
                    let denom = (pts.len() - 1) as f32;
                    for pair_i in 0..(pts.len() - 1) {
                        if self.trail_scratch.len() + 2 > self.line_capacity {
                            break;
                        }
                        let p0 = pts[pair_i] - origin;
                        let p1 = pts[pair_i + 1] - origin;
                        let a0 = (pair_i as f32 / denom) * 0.85;
                        let a1 = ((pair_i + 1) as f32 / denom) * 0.85;
                        self.trail_scratch.push(LineVertex {
                            pos: [p0.x as f32, p0.y as f32, p0.z as f32],
                            color: [rgb[0], rgb[1], rgb[2], a0],
                        });
                        self.trail_scratch.push(LineVertex {
                            pos: [p1.x as f32, p1.y as f32, p1.z as f32],
                            color: [rgb[0], rgb[1], rgb[2], a1],
                        });
                    }
                }
            }
        }
        if self.preview_points_world.len() >= 2 {
            for pair_i in 0..(self.preview_points_world.len() - 1) {
                if self.trail_scratch.len() + 2 > self.line_capacity {
                    break;
                }
                let p0 = self.preview_points_world[pair_i] - origin;
                let p1 = self.preview_points_world[pair_i + 1] - origin;
                self.trail_scratch.push(LineVertex {
                    pos: [p0.x as f32, p0.y as f32, p0.z as f32],
                    color: self.preview_color,
                });
                self.trail_scratch.push(LineVertex {
                    pos: [p1.x as f32, p1.y as f32, p1.z as f32],
                    color: self.preview_color,
                });
            }
        }
        queue.write_buffer(
            &self.line_uniform_buf,
            0,
            bytemuck::bytes_of(&LineUniforms {
                view_proj: view_proj_arr,
            }),
        );
        if !self.trail_scratch.is_empty() {
            queue.write_buffer(&self.line_vb, 0, bytemuck::cast_slice(&self.trail_scratch));
        }

        // 5. Optional spacetime curvature grid upload.
        let mut draw_grid = false;
        if self.quality.show_spacetime_grid {
            let segs = self.grid_segments_built;
            let side = segs + 1;
            let grid_z = runtime.spacetime_grid_f32();
            let grid_r = runtime.spacetime_ripple_f32();
            if grid_z.len() == side * side && grid_r.len() == side * side {
                let half_ext = (camera.reference_distance_au * 1.15).max(0.01);
                let step = (2.0 * half_ext) / segs as f64;
                let mut verts = Vec::with_capacity(side * side);
                for iy in 0..side {
                    let wy = -half_ext + iy as f64 * step;
                    let v = iy as f32 / segs as f32;
                    for ix in 0..side {
                        let wx = -half_ext + ix as f64 * step;
                        let u = ix as f32 / segs as f32;
                        let idx = iy * side + ix;
                        verts.push(GridVertex {
                            pos: [wx as f32, wy as f32, grid_z[idx]],
                            depth: grid_z[idx],
                            ripple: grid_r[idx],
                            uv: [u, v],
                            pad: 0.0,
                        });
                    }
                }
                queue.write_buffer(&self.grid_vb, 0, bytemuck::cast_slice(&verts));
                queue.write_buffer(
                    &self.grid_uniform_buf,
                    0,
                    bytemuck::bytes_of(&GridUniforms {
                        view_proj: view_proj_arr,
                        grid_segments: segs as f32,
                        opacity: 0.85,
                        _pad: [0.0; 2],
                    }),
                );
                draw_grid = true;
            }
        }

        // 5b. Populate analytical Saturn & Uranus ring disks (Cassini/Encke/Uranus bands).
        self.ring_disk_scratch.clear();
        if self.quality.show_saturn_rings {
            for b in bodies {
                if self.ring_disk_scratch.len() >= MAX_RING_DISKS {
                    break;
                }
                let (outer_ratio, ring_kind) = match b.kind {
                    BodyKind::Saturn => (2.40_f32, 0.0_f32),
                    BodyKind::Uranus => (2.10_f32, 1.0_f32),
                    _ => continue,
                };
                let rel_d = b.position - origin;
                let disp_r =
                    compute_exhibit_radius_au(b.kind, b.radius, camera.reference_distance_au)
                        as f32;
                let half_ext = disp_r * outer_ratio;
                let precession = (b.precession_rate_rad_per_day * runtime.time_days())
                    .rem_euclid(std::f64::consts::TAU) as f32;
                let q = glam::Quat::from_rotation_z(precession)
                    * glam::Quat::from_rotation_x(b.axial_tilt_rad as f32);
                let u_vec = q * GlVec3::X * half_ext;
                let v_vec = q * GlVec3::Y * half_ext;
                self.ring_disk_scratch.push(RingDiskInstance {
                    center_rad: [rel_d.x as f32, rel_d.y as f32, rel_d.z as f32, disp_r],
                    axis_u_ratio: [u_vec.x, u_vec.y, u_vec.z, outer_ratio],
                    axis_v_kind: [v_vec.x, v_vec.y, v_vec.z, ring_kind],
                });
            }
            if !self.ring_disk_scratch.is_empty() {
                queue.write_buffer(
                    &self.ring_disk_uniform_buf,
                    0,
                    bytemuck::bytes_of(&RingFrameUniforms {
                        view_proj: view_proj_arr,
                        eye_rel: [
                            camera.eye_rel.x,
                            camera.eye_rel.y,
                            camera.eye_rel.z,
                            sim_time_sec,
                        ],
                        star_pos_lum: [
                            stars[0].pos_lum[0],
                            stars[0].pos_lum[1],
                            stars[0].pos_lum[2],
                            1.0,
                        ],
                    }),
                );
                queue.write_buffer(
                    &self.ring_disk_instance_buf,
                    0,
                    bytemuck::cast_slice(&self.ring_disk_scratch),
                );
            }
        }

        // 5c. Populate Kerr Black Hole ray-marched disks, jets, solar coronas, and fireballs.
        let dt_sec = (sim_time_sec - self.last_time_sec).clamp(0.0, 0.1);
        self.last_time_sec = sim_time_sec;
        self.spectacle_scratch.clear();
        let bh_rot = glam::Quat::from_euler(glam::EulerRot::XYZ, 0.46, 0.28, 0.0);
        let bh_u_dir = bh_rot * GlVec3::X;
        let bh_jet_dir = (bh_rot * GlVec3::Z).normalize();

        for b in bodies {
            // Mode 5: Volumetric solar corona & prominence loops around stars.
            if matches!(
                b.kind,
                BodyKind::Sun | BodyKind::BlueGiant | BodyKind::RedDwarf
            ) && self.spectacle_scratch.len() < MAX_SPECTACLE_INSTANCES
            {
                let rel_d = b.position - origin;
                let disp_r =
                    compute_exhibit_radius_au(b.kind, b.radius, camera.reference_distance_au)
                        as f32;
                let corona_half = disp_r * 3.15;
                let tint = match b.kind {
                    BodyKind::BlueGiant => [0.38, 0.72, 1.0, 0.85],
                    BodyKind::RedDwarf => [1.0, 0.36, 0.18, 0.75],
                    _ => [1.0, 0.62, 0.22, 0.90],
                };
                self.spectacle_scratch.push(SpectacleInstance {
                    center_mode: [rel_d.x as f32, rel_d.y as f32, rel_d.z as f32, 5.0],
                    axis_u_p0: [
                        camera.right.x * corona_half,
                        camera.right.y * corona_half,
                        camera.right.z * corona_half,
                        0.0,
                    ],
                    axis_v_p1: [
                        camera.up.x * corona_half,
                        camera.up.y * corona_half,
                        camera.up.z * corona_half,
                        0.0,
                    ],
                    color_boost: tint,
                });
            }
            if self.quality.show_habitable_zone
                && b.luminosity_solar > 1e-4
                && self.spectacle_scratch.len() < MAX_SPECTACLE_INSTANCES
            {
                let rel_d = b.position - origin;
                let r_outer = (1.37 * b.luminosity_solar.sqrt()) as f32;
                self.spectacle_scratch.push(SpectacleInstance {
                    center_mode: [rel_d.x as f32, rel_d.y as f32, rel_d.z as f32, 4.0],
                    axis_u_p0: [r_outer, 0.0, 0.0, 0.0],
                    axis_v_p1: [0.0, r_outer, 0.0, 0.0],
                    color_boost: [1.0, 1.0, 1.0, 1.0],
                });
            }
            if b.kind == BodyKind::Magnetar
                && self.spectacle_scratch.len() + 2 <= MAX_SPECTACLE_INSTANCES
            {
                let rel_d = b.position - origin;
                let center = [rel_d.x as f32, rel_d.y as f32, rel_d.z as f32];
                let display_r =
                    compute_exhibit_radius_au(b.kind, b.radius, camera.reference_distance_au)
                        as f32;
                let view_dir = (GlVec3::from_array(center) - camera.eye_rel).normalize_or_zero();
                let raw_side = bh_jet_dir.cross(view_dir);
                let side = if raw_side.length_squared() > 1e-5 {
                    raw_side.normalize()
                } else {
                    bh_u_dir
                };
                let jet_half_len = display_r * 6.5;
                let jet_half_w = display_r * 0.65;
                for sign in [1.0_f32, -1.0_f32] {
                    let dir = bh_jet_dir * sign;
                    let mid = GlVec3::from_array(center) + dir * jet_half_len;
                    self.spectacle_scratch.push(SpectacleInstance {
                        center_mode: [mid.x, mid.y, mid.z, 1.0],
                        axis_u_p0: [
                            side.x * jet_half_w,
                            side.y * jet_half_w,
                            side.z * jet_half_w,
                            0.0,
                        ],
                        axis_v_p1: [
                            dir.x * jet_half_len,
                            dir.y * jet_half_len,
                            dir.z * jet_half_len,
                            0.0,
                        ],
                        color_boost: [0.95, 0.35, 1.0, 0.85],
                    });
                }
            }
            if b.kind != BodyKind::BlackHole {
                continue;
            }
            if self.spectacle_scratch.len() + 4 > MAX_SPECTACLE_INSTANCES {
                break;
            }
            let rel_d = b.position - origin;
            let center = [rel_d.x as f32, rel_d.y as f32, rel_d.z as f32];
            let display_r =
                compute_exhibit_radius_au(b.kind, b.radius, camera.reference_distance_au) as f32;
            let mass = b.mass.max(1.0);
            let mass_scale = (mass / 10.0).powf(0.32).clamp(0.75, 2.6) as f32;
            let intensity = (0.95 + mass.log10() * 0.45).min(2.2) as f32;
            let r_scaled = display_r * mass_scale;

            // Mode 2: Deep sapphire-indigo corona + Einstein ring billboard.
            let corona_half = r_scaled * 5.25;
            self.spectacle_scratch.push(SpectacleInstance {
                center_mode: [center[0], center[1], center[2], 2.0],
                axis_u_p0: [
                    camera.right.x * corona_half,
                    camera.right.y * corona_half,
                    camera.right.z * corona_half,
                    0.0,
                ],
                axis_v_p1: [
                    camera.up.x * corona_half,
                    camera.up.y * corona_half,
                    camera.up.z * corona_half,
                    0.0,
                ],
                color_boost: [1.0, 1.0, 1.0, intensity],
            });

            // Mode 0: Camera-facing ray-marched Kerr Black Hole (warped over/under arches + Doppler).
            let disk_half = r_scaled * 7.5;
            self.spectacle_scratch.push(SpectacleInstance {
                center_mode: [center[0], center[1], center[2], 0.0],
                axis_u_p0: [
                    camera.right.x * disk_half,
                    camera.right.y * disk_half,
                    camera.right.z * disk_half,
                    disk_half,
                ],
                axis_v_p1: [
                    camera.up.x * disk_half,
                    camera.up.y * disk_half,
                    camera.up.z * disk_half,
                    display_r * 1.15,
                ],
                color_boost: [1.0, 1.0, 1.0, intensity],
            });

            // Mode 1: Twin camera-aligned electric-cyan relativistic polar jets.
            let view_dir = (GlVec3::from_array(center) - camera.eye_rel).normalize_or_zero();
            let raw_side = bh_jet_dir.cross(view_dir);
            let side = if raw_side.length_squared() > 1e-5 {
                raw_side.normalize()
            } else {
                bh_u_dir
            };
            let jet_half_len = r_scaled * 10.0;
            let jet_half_w = r_scaled * 0.95;
            for sign in [1.0_f32, -1.0_f32] {
                let dir = bh_jet_dir * sign;
                let mid = GlVec3::from_array(center) + dir * jet_half_len;
                self.spectacle_scratch.push(SpectacleInstance {
                    center_mode: [mid.x, mid.y, mid.z, 1.0],
                    axis_u_p0: [
                        side.x * jet_half_w,
                        side.y * jet_half_w,
                        side.z * jet_half_w,
                        0.0,
                    ],
                    axis_v_p1: [
                        dir.x * jet_half_len,
                        dir.y * jet_half_len,
                        dir.z * jet_half_len,
                        0.0,
                    ],
                    color_boost: [1.0, 1.0, 1.0, intensity],
                });
            }
        }

        let min_vis_r = (camera.reference_distance_au * 0.04).max(1e-4) as f32;
        for slot in &mut self.spectacle_slots {
            if !slot.active {
                continue;
            }
            slot.age_sec += dt_sec;
            if slot.age_sec >= slot.duration_sec {
                slot.active = false;
                continue;
            }
            if self.spectacle_scratch.len() >= MAX_SPECTACLE_INSTANCES {
                break;
            }
            let progress = (slot.age_sec / slot.duration_sec).clamp(0.0, 1.0);
            let ease_out = 1.0 - (1.0 - progress).powf(2.2);
            let raw_r = slot.base_radius_au + (slot.max_radius_au - slot.base_radius_au) * ease_out;
            let half_r = raw_r.max(min_vis_r * (0.6 + ease_out * 2.2));
            let rel_d = slot.world_pos - origin;
            self.spectacle_scratch.push(SpectacleInstance {
                center_mode: [rel_d.x as f32, rel_d.y as f32, rel_d.z as f32, 3.0],
                axis_u_p0: [
                    camera.right.x * half_r,
                    camera.right.y * half_r,
                    camera.right.z * half_r,
                    progress,
                ],
                axis_v_p1: [
                    camera.up.x * half_r,
                    camera.up.y * half_r,
                    camera.up.z * half_r,
                    if slot.is_roche { 1.0 } else { 0.0 },
                ],
                color_boost: [1.0, 1.0, 1.0, 1.0],
            });
        }

        if !self.spectacle_scratch.is_empty() {
            queue.write_buffer(
                &self.spectacle_uniform_buf,
                0,
                bytemuck::bytes_of(&SpectacleFrameUniforms {
                    view_proj: view_proj_arr,
                    eye_rel_time: [
                        camera.eye_rel.x,
                        camera.eye_rel.y,
                        camera.eye_rel.z,
                        sim_time_sec,
                    ],
                    params: [self.quality.bh_raymarch_steps as f32, 0.0, 0.0, 0.0],
                }),
            );
            queue.write_buffer(
                &self.spectacle_instance_buf,
                0,
                bytemuck::cast_slice(&self.spectacle_scratch),
            );
        }

        let mut draw_calls = 0_u32;

        // --- Pass 2: HDR Scene Pass (with optional MSAA resolve) ---
        {
            let (color_view, resolve_target) = match &self.targets.msaa_view {
                Some(msaa) => (msaa, Some(&self.targets.hdr_view)),
                None => (&self.targets.hdr_view, None),
            };
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hdr_scene_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.targets.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            // Skybox (depth write off).
            rpass.set_pipeline(&self.sky_pipeline);
            rpass.set_bind_group(0, &self.sky_bg, &[]);
            rpass.draw(0..3, 0..1);
            draw_calls += 1;

            // Optional spacetime grid.
            if draw_grid {
                rpass.set_pipeline(&self.grid_pipeline);
                rpass.set_bind_group(0, &self.grid_bg, &[]);
                rpass.set_vertex_buffer(0, self.grid_vb.slice(..));
                rpass.set_index_buffer(self.grid_ib.slice(..), wgpu::IndexFormat::Uint32);
                rpass.draw_indexed(0..self.grid_index_count, 0, 0..1);
                draw_calls += 1;
            }

            // Orbit trails.
            if !self.trail_scratch.is_empty() {
                rpass.set_pipeline(&self.line_pipeline);
                rpass.set_bind_group(0, &self.line_bg, &[]);
                rpass.set_vertex_buffer(0, self.line_vb.slice(..));
                rpass.draw(0..self.trail_scratch.len() as u32, 0..1);
                draw_calls += 1;
            }

            // Hardware-instanced PBR planets & stars across hi/lo LOD spheres (<= 2 draw calls total!).
            if hi_body_count + lo_body_count > 0 {
                rpass.set_pipeline(&self.body_pipeline);
                rpass.set_bind_group(0, &self.body_frame_bg, &[]);
                rpass.set_bind_group(1, &self.body_tex_bg, &[]);
                rpass.set_vertex_buffer(1, self.body_instance_buf.slice(..));
                if hi_body_count > 0 {
                    rpass.set_vertex_buffer(0, self.sphere_vb.slice(..));
                    rpass.set_index_buffer(self.sphere_ib.slice(..), wgpu::IndexFormat::Uint32);
                    rpass.draw_indexed(0..self.sphere_index_count, 0, 0..hi_body_count as u32);
                    draw_calls += 1;
                }
                if lo_body_count > 0 {
                    let start = hi_body_count as u32;
                    let end = start + lo_body_count as u32;
                    rpass.set_vertex_buffer(0, self.sphere_lo_vb.slice(..));
                    rpass.set_index_buffer(self.sphere_lo_ib.slice(..), wgpu::IndexFormat::Uint32);
                    rpass.draw_indexed(0..self.sphere_lo_index_count, 0, start..end);
                    draw_calls += 1;
                }
            }

            // Analytical translucent planetary rings (Saturn Cassini/Encke + Uranus vertical bands).
            if !self.ring_disk_scratch.is_empty() {
                rpass.set_pipeline(&self.ring_disk_pipeline);
                rpass.set_bind_group(0, &self.ring_disk_bg, &[]);
                rpass.set_vertex_buffer(0, self.ring_disk_instance_buf.slice(..));
                rpass.draw(0..6, 0..self.ring_disk_scratch.len() as u32);
                draw_calls += 1;
            }

            // Kerr Black Hole ray-marched disks, twin cyan jets, solar coronas, & collision fireballs.
            if !self.spectacle_scratch.is_empty() {
                rpass.set_pipeline(&self.spectacle_pipeline);
                rpass.set_bind_group(0, &self.spectacle_bg, &[]);
                rpass.set_vertex_buffer(0, self.spectacle_instance_buf.slice(..));
                rpass.draw(0..6, 0..self.spectacle_scratch.len() as u32);
                draw_calls += 1;
            }

            // GPU-resident compute particles (zero PCIe copy, direct VRAM vertex binding!).
            if gpu_draw_count > 0 {
                if let Some(compute) = &self.compute {
                    rpass.set_pipeline(&self.gpu_particle_pipeline);
                    rpass.set_bind_group(0, &self.gpu_particle_bg, &[]);
                    rpass.set_vertex_buffer(0, compute.particles_buf.slice(..));
                    rpass.draw(0..6, 0..gpu_draw_count as u32);
                    draw_calls += 1;
                }
            }

            // CPU-stepped particles (Saturn/Uranus glints, Roche streams, merger ejecta).
            if !self.particle_scratch.is_empty() {
                rpass.set_pipeline(&self.particle_pipeline);
                rpass.set_bind_group(0, &self.particle_bg, &[]);
                rpass.set_vertex_buffer(0, self.particle_instance_buf.slice(..));
                rpass.draw(0..6, 0..self.particle_scratch.len() as u32);
                draw_calls += 1;
            }
        }

        // --- Pass 3: Dual-Kawase HDR Bloom (cached BindGroups, tier mip cap, auto-bypass when dark) ---
        let run_bloom = self.quality.enable_hdr_bloom
            && (has_bright_sources || !self.spectacle_scratch.is_empty());
        if run_bloom {
            let mips = self.targets.bloom_mips;
            for level in 0..mips {
                let (_, ref dst_view, _, _) = self.targets.bloom_textures[level];
                let mut bpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bloom_down_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: dst_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                bpass.set_pipeline(&self.bloom_down_pipeline);
                bpass.set_bind_group(0, &self.targets.bloom_down_bgs[level], &[]);
                bpass.draw(0..3, 0..1);
                draw_calls += 1;
            }

            for level in (0..(mips.saturating_sub(1))).rev() {
                let (_, ref dst_view, _, _) = self.targets.bloom_textures[level];
                let mut bpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bloom_up_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: dst_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                bpass.set_pipeline(&self.bloom_up_pipeline);
                bpass.set_bind_group(0, &self.targets.bloom_up_bgs[level], &[]);
                bpass.draw(0..3, 0..1);
                draw_calls += 1;
            }
        }

        // --- Pass 4: Full-Screen Schwarzschild Lensing + Upscale + Bloom + ACES Tonemap (cached BindGroup) ---
        queue.write_buffer(
            &self.post_uniform_buf,
            0,
            bytemuck::bytes_of(&PostUniforms {
                aspect: camera.aspect,
                exposure: self.quality.exposure,
                bloom_intensity: self.quality.bloom_intensity,
                enable_lensing: if self.quality.enable_gravitational_lensing {
                    1.0
                } else {
                    0.0
                },
                lens_count,
                enable_bloom: u32::from(run_bloom),
                _pad: [0; 2],
                lenses,
            }),
        );
        let mut ppass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lensing_tonemap_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        ppass.set_pipeline(&self.post_pipeline);
        ppass.set_bind_group(0, &self.targets.post_bg, &[]);
        ppass.draw(0..3, 0..1);
        draw_calls += 1;

        self.last_stats = RenderPerfStats {
            draw_calls,
            gpu_particles: gpu_draw_count,
            cpu_particles: self.particle_scratch.len(),
            hdr_width: self.targets.hdr_width,
            hdr_height: self.targets.hdr_height,
            render_scale: self.targets.render_scale,
            bloom_mips: if run_bloom {
                self.targets.bloom_mips
            } else {
                0
            },
            bh_steps: self.quality.bh_raymarch_steps,
            compute_active,
        };
    }
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn tex2d_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn create_sky_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    bgl: &wgpu::BindGroupLayout,
    msaa_samples: u32,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("sky_pl"),
        bind_group_layouts: &[Some(bgl)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("sky_pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: HDR_FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: msaa_samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

fn create_body_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    frame_bgl: &wgpu::BindGroupLayout,
    tex_bgl: &wgpu::BindGroupLayout,
    msaa_samples: u32,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("body_pl"),
        bind_group_layouts: &[Some(frame_bgl), Some(tex_bgl)],
        immediate_size: 0,
    });
    let vb_layout = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<SphereVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 12,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 24,
                shader_location: 2,
                format: wgpu::VertexFormat::Float32x2,
            },
        ],
    };
    let inst_layout = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<BodyInstanceUniform>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 3,
                format: wgpu::VertexFormat::Float32x4,
            },
            wgpu::VertexAttribute {
                offset: 16,
                shader_location: 4,
                format: wgpu::VertexFormat::Float32x4,
            },
            wgpu::VertexAttribute {
                offset: 32,
                shader_location: 5,
                format: wgpu::VertexFormat::Float32x4,
            },
            wgpu::VertexAttribute {
                offset: 48,
                shader_location: 6,
                format: wgpu::VertexFormat::Float32x4,
            },
            wgpu::VertexAttribute {
                offset: 64,
                shader_location: 7,
                format: wgpu::VertexFormat::Float32x4,
            },
        ],
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("body_pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(vb_layout), Some(inst_layout)],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: HDR_FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: msaa_samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

fn create_particle_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    bgl: &wgpu::BindGroupLayout,
    msaa_samples: u32,
    instance_stride: u64,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("particle_pl"),
        bind_group_layouts: &[Some(bgl)],
        immediate_size: 0,
    });
    let inst_layout = wgpu::VertexBufferLayout {
        array_stride: instance_stride,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &[wgpu::VertexAttribute {
            offset: 0,
            shader_location: 0,
            format: wgpu::VertexFormat::Float32x4,
        }],
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("particle_pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(inst_layout)],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: HDR_FORMAT,
                blend: Some(wgpu::BlendState {
                    color: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::One,
                        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                        operation: wgpu::BlendOperation::Add,
                    },
                    alpha: wgpu::BlendComponent::OVER,
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: msaa_samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

fn create_grid_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    bgl: &wgpu::BindGroupLayout,
    msaa_samples: u32,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("grid_pl"),
        bind_group_layouts: &[Some(bgl)],
        immediate_size: 0,
    });
    let vb_layout = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GridVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 12,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32,
            },
            wgpu::VertexAttribute {
                offset: 16,
                shader_location: 2,
                format: wgpu::VertexFormat::Float32,
            },
            wgpu::VertexAttribute {
                offset: 20,
                shader_location: 3,
                format: wgpu::VertexFormat::Float32x2,
            },
        ],
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("grid_pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(vb_layout)],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: HDR_FORMAT,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: msaa_samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

fn create_line_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    bgl: &wgpu::BindGroupLayout,
    msaa_samples: u32,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("line_pl"),
        bind_group_layouts: &[Some(bgl)],
        immediate_size: 0,
    });
    let vb_layout = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<LineVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 12,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32x4,
            },
        ],
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("line_pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(vb_layout)],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: HDR_FORMAT,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::LineList,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: msaa_samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

fn create_spectacle_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    bgl: &wgpu::BindGroupLayout,
    msaa_samples: u32,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("spectacle_pl"),
        bind_group_layouts: &[Some(bgl)],
        immediate_size: 0,
    });
    let inst_layout = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<SpectacleInstance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x4,
            },
            wgpu::VertexAttribute {
                offset: 16,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32x4,
            },
            wgpu::VertexAttribute {
                offset: 32,
                shader_location: 2,
                format: wgpu::VertexFormat::Float32x4,
            },
            wgpu::VertexAttribute {
                offset: 48,
                shader_location: 3,
                format: wgpu::VertexFormat::Float32x4,
            },
        ],
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("spectacle_pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(inst_layout)],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: HDR_FORMAT,
                blend: Some(wgpu::BlendState {
                    color: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::One,
                        dst_factor: wgpu::BlendFactor::One,
                        operation: wgpu::BlendOperation::Add,
                    },
                    alpha: wgpu::BlendComponent::OVER,
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: msaa_samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

fn create_ring_disk_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    bgl: &wgpu::BindGroupLayout,
    msaa_samples: u32,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("ring_disk_pl"),
        bind_group_layouts: &[Some(bgl)],
        immediate_size: 0,
    });
    let inst_layout = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<RingDiskInstance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x4,
            },
            wgpu::VertexAttribute {
                offset: 16,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32x4,
            },
            wgpu::VertexAttribute {
                offset: 32,
                shader_location: 2,
                format: wgpu::VertexFormat::Float32x4,
            },
        ],
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ring_disk_pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(inst_layout)],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: HDR_FORMAT,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: msaa_samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

fn create_fullscreen_pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    fs_entry: &str,
    format: wgpu::TextureFormat,
    additive: bool,
) -> wgpu::RenderPipeline {
    let blend = if additive {
        Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        })
    } else {
        None
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fs_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}
