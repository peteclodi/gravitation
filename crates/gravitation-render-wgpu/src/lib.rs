//! Shared native `wgpu` 3D HDR renderer for Gravitation (Windows DX12/Vulkan/GL,
//! Linux/Crostini Vulkan/GL, and Android/Fire HD 10 Vulkan/GLES3).

pub mod camera;
pub mod mesh;
pub mod renderer;
pub mod textures;
pub mod tier;

pub use camera::{CameraRenderView, OrbitCamera};
pub use mesh::{
    build_spacetime_grid_indices, build_uv_sphere, GridVertex, LineVertex, SphereVertex,
};
pub use renderer::{
    supported_msaa_samples, supports_hdr_render_and_filter, GravitationRenderer, RenderPerfStats,
    BLOOM_WGSL, BODY_PBR_WGSL, LENSING_TONEMAP_WGSL, LINES_WGSL, PARTICLES_WGSL,
    PARTICLE_COMPUTE_WGSL, RING_DISK_WGSL, SKYBOX_WGSL, SPACETIME_GRID_WGSL, SPECTACLE_WGSL,
};
pub use textures::{
    decode_all_atlas_layers, generate_mipmaps_rgba8, MipLevel, PlanetTextureAtlas, PlanetTextureId,
    ATLAS_LAYER_COUNT,
};
pub use tier::{
    classify_adapter, normalize_msaa_samples, step_down_quality, NativeQualityTier,
    RenderQualitySettings,
};

#[cfg(test)]
mod tests {
    use gravitation_sim::gravitation_core::units::km_to_au;
    use gravitation_sim::gravitation_core::{ScenarioKind, Vec3 as SimVec3};
    use gravitation_sim::{SimRuntime, SpaceshipState, AUTO_ZOOM_STANDOFF_KM};
    use naga::valid::{Capabilities, ValidationFlags, Validator};

    use super::*;

    #[test]
    fn all_wgsl_shaders_pass_strict_naga_validation() {
        let shaders = [
            ("skybox.wgsl", SKYBOX_WGSL),
            ("body_pbr.wgsl", BODY_PBR_WGSL),
            ("particles.wgsl", PARTICLES_WGSL),
            ("particle_compute.wgsl", PARTICLE_COMPUTE_WGSL),
            ("spacetime_grid.wgsl", SPACETIME_GRID_WGSL),
            ("lines.wgsl", LINES_WGSL),
            ("spectacle.wgsl", SPECTACLE_WGSL),
            ("ring_disk.wgsl", RING_DISK_WGSL),
            ("bloom.wgsl", BLOOM_WGSL),
            ("lensing_tonemap.wgsl", LENSING_TONEMAP_WGSL),
        ];

        let mut validator = Validator::new(ValidationFlags::all(), Capabilities::all());
        for (name, source) in shaders {
            let module = naga::front::wgsl::parse_str(source).unwrap_or_else(|err| {
                panic!(
                    "WGSL parse failed for {name}: {}",
                    err.emit_to_string(source)
                )
            });
            validator
                .validate(&module)
                .unwrap_or_else(|err| panic!("WGSL validation failed for {name}: {err:?}"));
        }
    }

    #[test]
    fn embedded_nasa_textures_decode_and_generate_mipmaps() {
        let layers = decode_all_atlas_layers(64, 32).expect("embedded NASA textures must decode");
        assert_eq!(layers.len(), ATLAS_LAYER_COUNT as usize);
        assert!(layers.iter().all(|l| l.len() == 64 * 32 * 4));

        let mips = generate_mipmaps_rgba8(64, 32, layers[0].clone());
        assert_eq!(mips[0].width, 64);
        assert_eq!(mips[0].height, 32);
        assert_eq!(mips.last().unwrap().width, 1);
        assert_eq!(mips.last().unwrap().height, 1);
    }

    #[test]
    fn adapter_classification_and_progressive_step_down() {
        let default_limits = wgpu::Limits::default();
        let gtx_1060 = classify_adapter(
            "NVIDIA GeForce GTX 1060 3GB",
            wgpu::DeviceType::DiscreteGpu,
            wgpu::Backend::Dx12,
            &default_limits,
        );
        assert_eq!(gtx_1060.tier, NativeQualityTier::Ultra);
        assert!(!gtx_1060.show_spacetime_grid);
        assert!(gtx_1060.enable_compute_particles);

        let gtx_650 = classify_adapter(
            "NVIDIA GeForce GTX 650 Ti BOOST",
            wgpu::DeviceType::DiscreteGpu,
            wgpu::Backend::Vulkan,
            &default_limits,
        );
        assert_eq!(gtx_650.tier, NativeQualityTier::High);
        assert_eq!(gtx_650.msaa_samples, 1);

        let fire_hd = classify_adapter(
            "Mali-G52 MC2",
            wgpu::DeviceType::IntegratedGpu,
            wgpu::Backend::Gl,
            &default_limits,
        );
        assert_eq!(fire_hd.tier, NativeQualityTier::Balanced);
        assert!(!fire_hd.enable_compute_particles);
        assert_eq!(normalize_msaa_samples(2, 4), 1);
        assert_eq!(normalize_msaa_samples(4, 1), 1);
        assert_eq!(normalize_msaa_samples(4, 4), 4);

        let mut degraded = gtx_1060;
        let mut steps = 0_usize;
        while step_down_quality(&mut degraded) {
            steps += 1;
            assert_ne!(
                degraded.msaa_samples, 2,
                "step_down_quality must never emit unsupported MSAA 2x"
            );
            assert!(steps < 24, "step_down_quality must terminate");
        }
        assert_eq!(degraded.tier, NativeQualityTier::Balanced);
        assert_eq!(degraded.msaa_samples, 1);
        assert!(!degraded.enable_hdr_bloom);
        assert!(!degraded.enable_gravitational_lensing);
    }

    #[test]
    fn orbit_and_spaceship_camera_math_handles_extreme_zoom() {
        let mut cam = OrbitCamera::new(18.0);
        let view_far = cam.to_render_view(16.0 / 9.0);
        assert!(view_far.view_proj.is_finite());
        assert!(view_far.inv_view_proj.is_finite());
        let (ray_o, ray_d) = view_far.screen_ray(0.0, 0.0);
        // Center ray must point toward origin along forward direction.
        assert!(ray_d.dot(view_far.forward) > 0.999);
        assert!(ray_o.is_finite());

        let standoff = km_to_au(AUTO_ZOOM_STANDOFF_KM);
        cam.focus_and_zoom_to(SimVec3::new(1.0, 0.0, 0.0), Some(2), standoff);
        for _ in 0..120 {
            cam.step(0.05, Some(SimVec3::new(1.0, 0.0, 0.0)));
        }
        assert!((cam.distance_au - standoff).abs() / standoff < 0.02);
        let view_close = cam.to_render_view(16.0 / 9.0);
        assert!(view_close.view_proj.is_finite());
        assert!(view_close.project_rel(glam::Vec3::ZERO).is_some());

        let mut ship = SpaceshipState::new();
        ship.enter_from_orbit_camera(SimVec3::ZERO, 10.0, 0.0, 0.0);
        let ship_view = CameraRenderView::from_spaceship(&ship, 16.0 / 9.0, 55.0_f32.to_radians());
        assert!(ship_view.view_proj.is_finite());
        assert!(ship_view.origin_au.distance(ship.position()) < 1e-12);
    }

    #[test]
    fn headless_noop_renderer_initializes_encodes_and_resizes() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::NOOP,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let Some(adapter) =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(),
                compatible_surface: None,
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            }))
            .ok()
        else {
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("headless_test_device"),
            ..Default::default()
        }))
        .expect("noop device");

        let mut quality = RenderQualitySettings::for_tier(NativeQualityTier::Balanced);
        quality.show_spacetime_grid = true;
        let mut renderer = GravitationRenderer::new(
            &device,
            &queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            320,
            180,
            quality,
        )
        .expect("renderer init on noop backend");

        let mut runtime = SimRuntime::new(ScenarioKind::OurSolarSystem);
        runtime.add_preset_body(
            gravitation_sim::gravitation_core::BodyKind::BlackHole,
            SimVec3::new(0.0, 0.0, 0.0),
            SimVec3::ZERO,
        );
        runtime.step(1.0);
        runtime.update_spacetime_grid(SimVec3::ZERO, 18.0, 64, 1.0);
        renderer.record_trails(&runtime);
        renderer.trigger_event(
            &gravitation_sim::gravitation_core::SimEvent::Merger {
                survivor_id: 1,
                absorbed_id: 2,
                position: SimVec3::new(1.0, 0.0, 0.0),
                impact_energy: 0.02,
                ejecta_mass: 0.001,
            },
            18.0,
        );

        let cam = OrbitCamera::new(18.0).to_render_view(320.0 / 180.0);
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("noop_target"),
            size: wgpu::Extent3d {
                width: 320,
                height: 180,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("noop_frame"),
        });
        renderer.encode_frame(
            &device,
            &queue,
            &mut encoder,
            &view,
            &runtime,
            &cam,
            1.0,
            0.5,
        );
        queue.submit(Some(encoder.finish()));

        renderer.resize(&device, &queue, 640, 360);
        let mut high_q = RenderQualitySettings::for_tier(NativeQualityTier::High);
        high_q.render_scale = 0.75;
        renderer.set_quality(&device, &queue, high_q);
        assert_eq!(renderer.quality().tier, NativeQualityTier::High);
        assert_eq!(renderer.quality().msaa_samples, 1);

        let stats_after_first = renderer.last_perf_stats();
        assert!(stats_after_first.draw_calls > 0);
        assert_eq!(stats_after_first.hdr_width, 240);
        assert_eq!(stats_after_first.hdr_height, 135);

        let mut encoder2 = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("noop_frame_scaled"),
        });
        let target2 = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("noop_target_640"),
            size: wgpu::Extent3d {
                width: 640,
                height: 360,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view2 = target2.create_view(&wgpu::TextureViewDescriptor::default());
        renderer.encode_frame(
            &device,
            &queue,
            &mut encoder2,
            &view2,
            &runtime,
            &cam,
            1.0,
            0.6,
        );
        queue.submit(Some(encoder2.finish()));
        let stats_scaled = renderer.last_perf_stats();
        assert_eq!(stats_scaled.hdr_width, 480);
        assert_eq!(stats_scaled.hdr_height, 270);

        let mut ultra_q = RenderQualitySettings::for_tier(NativeQualityTier::Ultra);
        ultra_q.max_particles = 10_000;
        if let Ok(mut renderer_gpu) = GravitationRenderer::new_with_limits(
            &device,
            &queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            320,
            180,
            ultra_q,
            1,
        ) {
            if renderer_gpu.supports_gpu_compute_particles() {
                let cores = [
                    (SimVec3::new(-12.0, 0.0, 0.0), SimVec3::ZERO, 100.0),
                    (SimVec3::new(12.0, 0.0, 0.0), SimVec3::ZERO, 80.0),
                ];
                let seeded = renderer_gpu.seed_gpu_galaxies(&queue, &cores);
                assert_eq!(seeded, 10_000);
                assert_eq!(renderer_gpu.gpu_particle_count(), 10_000);
                let mut enc3 = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("noop_frame_compute"),
                });
                renderer_gpu
                    .encode_frame(&device, &queue, &mut enc3, &view, &runtime, &cam, 1.0, 0.7);
                queue.submit(Some(enc3.finish()));
                let cs = renderer_gpu.last_perf_stats();
                assert_eq!(cs.gpu_particles, 10_000);
                assert!(cs.compute_active);
            }
        }

        let mut no_compute = RenderQualitySettings::for_tier(NativeQualityTier::High);
        no_compute.enable_compute_particles = false;
        let renderer_nc = GravitationRenderer::new_with_limits(
            &device,
            &queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            320,
            180,
            no_compute,
            1,
        )
        .expect("renderer init without compute");
        assert!(!renderer_nc.quality().enable_compute_particles);
    }
}
