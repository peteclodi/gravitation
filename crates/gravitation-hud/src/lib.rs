//! Native `egui` + `egui-wgpu` cosmic HUD, first-person flight-sim cockpit,
//! and `< 30 FPS` adaptive performance guard with JSON settings persistence.

pub mod cockpit;
pub mod format;
pub mod guard;
pub mod panels;
pub mod theme;

use gravitation_render_wgpu::RenderQualitySettings;
use gravitation_sim::{SimRuntime, SpaceshipTelemetry};

pub use cockpit::{draw_spaceship_cockpit, TouchThrustInput};
pub use egui;
pub use egui_wgpu;
pub use format::{
    classify_earth_climate, format_distance_au, format_distance_km, format_orbit_class,
    format_scientific, format_sim_time,
};
pub use guard::{AdaptivePerformanceGuard, PersistedNativeSettings};
pub use panels::{
    CatalogTabFilter, FlightMode, HudAction, HudState, SpawnPlacementMode, ToastMessage,
};
pub use theme::apply_cosmic_theme;

/// Output of one headless `GravitationHud::run_frame` pass.
pub struct HudFrameOutput {
    pub full_output: egui::FullOutput,
    pub actions: Vec<HudAction>,
    pub touch_thrust: TouchThrustInput,
    pub wants_pointer: bool,
    pub wants_keyboard: bool,
}

impl std::fmt::Debug for HudFrameOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HudFrameOutput")
            .field("actions", &self.actions)
            .field("touch_thrust", &self.touch_thrust)
            .field("wants_pointer", &self.wants_pointer)
            .field("wants_keyboard", &self.wants_keyboard)
            .finish_non_exhaustive()
    }
}

/// Platform-agnostic native HUD controller owning the `egui::Context` and UI state.
pub struct GravitationHud {
    ctx: egui::Context,
    pub state: HudState,
}

impl std::fmt::Debug for GravitationHud {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GravitationHud")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl Default for GravitationHud {
    fn default() -> Self {
        Self::new()
    }
}

impl GravitationHud {
    pub fn new() -> Self {
        let ctx = egui::Context::default();
        apply_cosmic_theme(&ctx);
        Self {
            ctx,
            state: HudState::default(),
        }
    }

    pub fn context(&self) -> &egui::Context {
        &self.ctx
    }

    pub fn run_frame(
        &mut self,
        raw_input: egui::RawInput,
        dt_sec: f32,
        runtime: &SimRuntime,
        ship_telemetry: &SpaceshipTelemetry,
        quality: &RenderQualitySettings,
        fps: f32,
    ) -> HudFrameOutput {
        self.state.tick_toast(dt_sec);
        let mut actions = Vec::new();
        let mut touch_thrust = TouchThrustInput::default();

        let ctx = self.ctx.clone();
        let full_output = ctx.run_ui(raw_input, |ui| {
            let ui_ctx = ui.ctx().clone();
            panels::draw_top_bar(ui, &mut self.state, runtime, quality, fps, &mut actions);
            if self.state.flight_mode == FlightMode::Spaceship {
                touch_thrust = draw_spaceship_cockpit(&ui_ctx, ship_telemetry, &mut actions);
            } else {
                panels::draw_object_roster(ui, &mut self.state, runtime, &mut actions);
                panels::draw_right_panels(ui, &mut self.state, runtime, quality, &mut actions);
                panels::draw_celestial_dock(ui, &mut self.state, &mut actions);
                panels::draw_conservation_hud(&ui_ctx, &self.state, runtime, &mut actions);
            }
            panels::draw_toast(&ui_ctx, &self.state);
        });

        let wants_pointer = ctx.egui_wants_pointer_input();
        let wants_keyboard = ctx.egui_wants_keyboard_input();

        HudFrameOutput {
            full_output,
            actions,
            touch_thrust,
            wants_pointer,
            wants_keyboard,
        }
    }
}

/// Thin `wgpu` overlay renderer that composites `egui` HUD & cockpit primitives atop the 3D scene.
pub struct HudWgpuRenderer {
    renderer: egui_wgpu::Renderer,
}

impl std::fmt::Debug for HudWgpuRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HudWgpuRenderer").finish_non_exhaustive()
    }
}

impl HudWgpuRenderer {
    pub fn new(device: &wgpu::Device, output_format: wgpu::TextureFormat) -> Self {
        let renderer =
            egui_wgpu::Renderer::new(device, output_format, egui_wgpu::RendererOptions::default());
        Self { renderer }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        screen: egui_wgpu::ScreenDescriptor,
        ctx: &egui::Context,
        full_output: egui::FullOutput,
    ) {
        let mut textures_delta = full_output.textures_delta;
        for (id, image_deltas) in &textures_delta.set {
            for image_delta in image_deltas {
                self.renderer
                    .update_texture(device, queue, *id, image_delta);
            }
        }

        let paint_jobs = ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
        self.renderer
            .update_buffers(device, queue, encoder, &paint_jobs, &screen);

        {
            let rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("gravitation_egui_hud_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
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
            let mut rpass_static = rpass.forget_lifetime();
            self.renderer
                .render(&mut rpass_static, &paint_jobs, &screen);
        }

        for id in &textures_delta.free {
            self.renderer.free_texture(id);
        }
        textures_delta.clear();
    }
}

#[cfg(test)]
mod tests {
    use gravitation_render_wgpu::NativeQualityTier;
    use gravitation_sim::gravitation_core::ScenarioKind;
    use gravitation_sim::SpaceshipRadarContact;

    use super::*;

    fn raw_input_1280x720() -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..Default::default()
        }
    }

    fn sample_cockpit_telemetry(shield_active: bool) -> SpaceshipTelemetry {
        SpaceshipTelemetry {
            active: true,
            speed_km_s: 74_798_935.0,
            speed_au_per_sec: 0.5,
            cruise_speed_au_per_sec: 0.5,
            yaw_deg: 42.0,
            pitch_deg: -6.5,
            local_time_dilation: 0.999_999,
            nearest_body_name: Some("Earth".to_owned()),
            nearest_distance_km: Some(1_000_000.0),
            collision_shield_active: shield_active,
            shielded_body_name: shield_active.then(|| "Earth".to_owned()),
            radar_contacts: vec![SpaceshipRadarContact {
                id: 1,
                short_name: "Sun".to_owned(),
                accent_rgb: [1.0, 0.81, 0.36],
                rel_right: 0.2,
                rel_forward: 0.8,
                dist_au: 1.0,
            }],
        }
    }

    #[test]
    fn adaptive_guard_steps_down_below_30_fps_and_persists_json() {
        let mut quality = RenderQualitySettings::for_tier(NativeQualityTier::Ultra);
        assert!(!quality.show_spacetime_grid);

        let mut guard = AdaptivePerformanceGuard::new();
        // Warmup frames at 60 FPS should never trigger downgrade.
        for _ in 0..120 {
            assert!(guard.record_frame(1.0 / 60.0, &mut quality).is_none());
        }
        assert_eq!(quality.tier, NativeQualityTier::Ultra);

        // Sustained 20 FPS (50 ms/frame) for > 3 seconds triggers progressive step-down.
        let mut toast = None;
        for _ in 0..90 {
            if let Some(msg) = guard.record_frame(0.05, &mut quality) {
                toast = Some(msg);
                break;
            }
        }
        assert!(toast.is_some());
        assert!(guard.is_auto_downgraded());
        assert!(quality.max_particles < 120_000);

        let saved = PersistedNativeSettings::from_state(&quality, true, true, true);
        assert!(!saved.show_spacetime_grid);
        assert!(saved.audio_muted);
        assert!(saved.invert_controls);

        let tmp_path =
            std::env::temp_dir().join(format!("gravitation_hud_test_{}.json", std::process::id()));
        saved.save_to_path(&tmp_path).expect("save json");
        let loaded = PersistedNativeSettings::load_from_path(&tmp_path).expect("load json");
        let _ = std::fs::remove_file(&tmp_path);
        assert_eq!(loaded, saved);
    }

    #[test]
    fn headless_hud_runs_orbit_and_cockpit_modes() {
        let mut hud = GravitationHud::new();
        hud.state.selected_body_id = Some(1);
        hud.state.show_relativity_lab = true;
        hud.state.show_conservation_hud = true;
        hud.state.push_toast("Binary Merger Detected", 4.0);

        let runtime = SimRuntime::new(ScenarioKind::OurSolarSystem);
        let quality = RenderQualitySettings::for_tier(NativeQualityTier::High);
        let idle_ship = sample_cockpit_telemetry(false);

        let mut orbit_out = hud.run_frame(
            raw_input_1280x720(),
            0.016,
            &runtime,
            &idle_ship,
            &quality,
            60.0,
        );
        assert_ne!(orbit_out.full_output.shapes.len(), 0);
        orbit_out.full_output.textures_delta.clear();

        hud.state.flight_mode = FlightMode::Spaceship;
        let shield_ship = sample_cockpit_telemetry(true);
        let mut ship_out = hud.run_frame(
            raw_input_1280x720(),
            0.016,
            &runtime,
            &shield_ship,
            &quality,
            60.0,
        );
        assert_ne!(ship_out.full_output.shapes.len(), 0);
        // Verify shield banner text was actually emitted in cockpit primitives.
        let saw_shield = ship_out.full_output.shapes.iter().any(|cs| {
            matches!(&cs.shape, egui::epaint::Shape::Text(ts) if ts.galley.job.text.contains("SHIELD ACTIVE"))
        });
        assert!(saw_shield, "expected SHIELD ACTIVE alert in cockpit output");
        ship_out.full_output.textures_delta.clear();
    }

    #[test]
    fn headless_noop_hud_wgpu_renderer_encodes_cockpit_frame() {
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
            label: Some("hud_noop_device"),
            ..Default::default()
        }))
        .expect("noop device");

        let mut hud = GravitationHud::new();
        hud.state.flight_mode = FlightMode::Spaceship;
        let runtime = SimRuntime::new(ScenarioKind::OurSolarSystem);
        let quality = RenderQualitySettings::for_tier(NativeQualityTier::Balanced);
        let ship = sample_cockpit_telemetry(true);
        let out = hud.run_frame(raw_input_1280x720(), 0.016, &runtime, &ship, &quality, 60.0);

        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hud_noop_target"),
            size: wgpu::Extent3d {
                width: 1280,
                height: 720,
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

        let mut hud_renderer = HudWgpuRenderer::new(&device, wgpu::TextureFormat::Rgba8UnormSrgb);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("hud_noop_encoder"),
        });
        hud_renderer.encode(
            &device,
            &queue,
            &mut encoder,
            &view,
            egui_wgpu::ScreenDescriptor {
                size_in_pixels: [1280, 720],
                pixels_per_point: 1.0,
            },
            hud.context(),
            out.full_output,
        );
        queue.submit(Some(encoder.finish()));
    }
}
