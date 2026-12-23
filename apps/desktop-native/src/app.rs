//! `winit` + `wgpu` native desktop application shell (DX12 / Vulkan / Metal / OpenGL / WARP fallback).
#![allow(clippy::cast_possible_truncation)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gravitation_hud::egui_wgpu;
use gravitation_hud::{HudAction, HudWgpuRenderer, PersistedNativeSettings};
use gravitation_render_wgpu::{
    classify_adapter, normalize_msaa_samples, supported_msaa_samples,
    supports_hdr_render_and_filter, CameraRenderView, GravitationRenderer, RenderQualitySettings,
};
use gravitation_sim::gravitation_core::{BodyKind, Vec3 as SimVec3};
use gravitation_sim::scenario_descriptor;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
#[cfg(not(target_os = "android"))]
use winit::window::{CursorIcon, Fullscreen, Icon, Window, WindowId};
#[cfg(target_os = "android")]
use winit::window::{Fullscreen, Window, WindowId};

use crate::bug_smasher::DesktopBugSmasher;
use crate::diag::{self, BackendChoice, LaunchConfig};
use crate::session::{AppSession, TouchPhaseKind};

#[cfg(not(target_os = "android"))]
const ICON_PNG: &[u8] = include_bytes!("../../../assets/icons/128x128.png");

struct GpuState {
    window: Arc<Window>,
    renderer: GravitationRenderer,
    hud_renderer: HudWgpuRenderer,
    egui_state: egui_winit::State,
    session: AppSession,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface_config: wgpu::SurfaceConfiguration,
    surface_supports_copy_src: bool,
    // Keep the wgpu::Instance alive strictly until AFTER surface/device/queue drop.
    _instance: wgpu::Instance,
    minimized: bool,
    frames_rendered: u32,
    max_msaa_samples: u32,
    backend_label: String,
    adapter_label: String,
    last_frame: Instant,
    trail_accum_sec: f32,
    perf_tracker: diag::FramePerfTracker,
}

impl std::fmt::Debug for GpuState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GpuState")
            .field("width", &self.surface_config.width)
            .field("height", &self.surface_config.height)
            .field("tier", &self.session.quality.tier)
            .field("backend", &self.backend_label)
            .field("adapter", &self.adapter_label)
            .field("msaa", &self.session.quality.msaa_samples)
            .field("max_msaa", &self.max_msaa_samples)
            .field("frames_rendered", &self.frames_rendered)
            .finish_non_exhaustive()
    }
}

/// Top-level `winit` `ApplicationHandler` owning the native window and GPU pipeline.
#[derive(Debug, Default)]
pub struct DesktopApp {
    gpu: Option<GpuState>,
    custom_settings_path: Option<PathBuf>,
    saved_session: Option<AppSession>,
    initial_bug_smasher: Option<DesktopBugSmasher>,
    config: LaunchConfig,
    init_error: Option<String>,
}

impl DesktopApp {
    pub fn run() -> Result<(), String> {
        Self::run_with_config(LaunchConfig::default())
    }

    pub fn run_with_config(config: LaunchConfig) -> Result<(), String> {
        let event_loop =
            EventLoop::new().map_err(|err| format!("failed to create event loop: {err}"))?;
        let settings_path = if config.smoke_test_frames.is_some() {
            None
        } else {
            PersistedNativeSettings::default_desktop_settings_path()
        };
        Self::run_with_event_loop_and_config(event_loop, settings_path, config)
    }

    pub fn run_with_event_loop(
        event_loop: EventLoop<()>,
        settings_path: Option<PathBuf>,
    ) -> Result<(), String> {
        Self::run_with_event_loop_and_config(event_loop, settings_path, LaunchConfig::default())
    }

    pub fn run_with_event_loop_and_config(
        event_loop: EventLoop<()>,
        settings_path: Option<PathBuf>,
        config: LaunchConfig,
    ) -> Result<(), String> {
        Self::run_with_event_loop_config_and_bug_smasher(event_loop, settings_path, config, None)
    }

    pub fn run_with_event_loop_config_and_bug_smasher(
        event_loop: EventLoop<()>,
        settings_path: Option<PathBuf>,
        config: LaunchConfig,
        bug_smasher: Option<DesktopBugSmasher>,
    ) -> Result<(), String> {
        event_loop.set_control_flow(ControlFlow::Wait);
        let mut app = Self {
            custom_settings_path: settings_path,
            initial_bug_smasher: bug_smasher,
            config,
            ..Self::default()
        };
        event_loop
            .run_app(&mut app)
            .map_err(|err| format!("event loop exited with error: {err}"))?;
        if let Some(err) = app.init_error {
            return Err(err);
        }
        Ok(())
    }

    fn init_gpu(
        window: &Arc<Window>,
        settings_path: Option<&PathBuf>,
        existing_session: Option<AppSession>,
        config: &LaunchConfig,
    ) -> Result<GpuState, String> {
        let size = window.inner_size();
        let width = size.width.max(320);
        let height = size.height.max(200);
        diag::log_info(&format!(
            "Initializing GPU surface ({width}x{height}, scale_factor={:.2}, backend_override={:?}, tier_override={:?})",
            window.scale_factor(),
            config.backend_override,
            config.tier_override
        ));

        let candidates = backend_candidates(config.backend_override.unwrap_or(BackendChoice::Auto));
        let mut errors = Vec::new();
        let mut session_slot = existing_session;

        for (backends, force_fallback, label) in candidates {
            diag::log_info(&format!(
                "Trying GPU candidate: {label} (backends={backends:?}, fallback={force_fallback})"
            ));
            let window_clone = Arc::clone(window);
            let settings_clone = settings_path.cloned();
            let tier_override = config.tier_override;
            let log_path_override = config.log_path.clone();
            let dump_dir_override = config.dump_dir.clone();
            let taken_session = session_slot.take();

            let attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                try_init_candidate(
                    window_clone,
                    width,
                    height,
                    backends,
                    force_fallback,
                    label,
                    settings_clone,
                    taken_session,
                    tier_override,
                    log_path_override,
                    dump_dir_override,
                )
            }));

            match attempt {
                Ok(Ok(gpu)) => {
                    let (hdr_w, hdr_h) = gpu.renderer.hdr_dimensions();
                    diag::log_info(&format!(
                        "GPU initialized successfully: backend={} adapter='{}' tier={:?} msaa={}x (max={}x) format={:?} present={:?} scale={:.2} bloom_mips={} bh_steps={} compute={} hdr={}x{} log='{}'",
                        gpu.backend_label,
                        gpu.adapter_label,
                        gpu.session.quality.tier,
                        gpu.session.quality.msaa_samples,
                        gpu.max_msaa_samples,
                        gpu.surface_config.format,
                        gpu.surface_config.present_mode,
                        gpu.session.quality.render_scale,
                        gpu.session.quality.bloom_mips,
                        gpu.session.quality.bh_raymarch_steps,
                        gpu.session.quality.enable_compute_particles,
                        hdr_w,
                        hdr_h,
                        diag::current_log_path().display()
                    ));
                    return Ok(gpu);
                }
                Ok(Err(boxed_err)) => {
                    let (err, returned_session) = *boxed_err;
                    diag::log_error(&format!("GPU candidate {label} failed: {err}"));
                    session_slot = returned_session;
                    errors.push(format!("{label}: {err}"));
                }
                Err(panic_payload) => {
                    let msg = panic_message(&panic_payload);
                    diag::log_error(&format!("GPU candidate {label} panicked: {msg}"));
                    errors.push(format!("{label} panicked: {msg}"));
                }
            }
        }

        Err(format!(
            "No compatible GPU backend succeeded. Attempts:\n  - {}",
            errors.join("\n  - ")
        ))
    }

    fn render_frame(
        gpu: &mut GpuState,
        event_loop: &ActiveEventLoop,
        smoke_target: Option<u32>,
    ) -> Result<(), String> {
        if gpu.minimized {
            return Ok(());
        }

        if let Some(target) = smoke_target {
            match gpu.frames_rendered {
                4 => {
                    diag::log_info("Smoke test: enabling spacetime grid");
                    gpu.session
                        .apply_hud_action(HudAction::SetShowSpacetimeGrid(true));
                }
                8 => {
                    diag::log_info(
                        "Smoke test: spawning Black Hole (accretion disk + jets + lensing)",
                    );
                    gpu.session.runtime.add_preset_body(
                        BodyKind::BlackHole,
                        SimVec3::new(0.4, 0.0, 0.0),
                        SimVec3::ZERO,
                    );
                }
                12 => {
                    diag::log_info("Smoke test: entering Spaceship Cockpit mode");
                    gpu.session.toggle_flight_mode_shortcut();
                }
                16 => {
                    diag::log_info("Smoke test: returning to Orbit mode & opening Challenges");
                    gpu.session.toggle_flight_mode_shortcut();
                    gpu.session.hud.state.show_challenges = true;
                }
                _ => {}
            }
            if gpu.frames_rendered >= target {
                diag::log_info(&format!(
                    "SMOKE_TEST_PASSED frames={} backend={} adapter='{}' tier={:?} msaa={}x compute={}",
                    gpu.frames_rendered,
                    gpu.backend_label,
                    gpu.adapter_label,
                    gpu.session.quality.tier,
                    gpu.session.quality.msaa_samples,
                    gpu.session.quality.enable_compute_particles
                ));
                event_loop.exit();
                return Ok(());
            }
        }

        let frame_t0 = Instant::now();
        let now = frame_t0;
        let dt_sec = now
            .duration_since(gpu.last_frame)
            .as_secs_f32()
            .clamp(0.0005, 0.1);
        gpu.last_frame = now;

        let raw_input = gpu.egui_state.take_egui_input(&gpu.window);
        let width = gpu.surface_config.width.max(1);
        let height = gpu.surface_config.height.max(1);

        let (full_output, dt_days) = gpu.session.step_frame(dt_sec, width, height, raw_input);
        if gpu.session.pending_open_log_folder {
            gpu.session.pending_open_log_folder = false;
            diag::open_log_folder();
        }
        if gpu.session.exit_requested {
            diag::log_info("Exiting cleanly to complete in-app update");
            gpu.session.save_settings();
            event_loop.exit();
            return Ok(());
        }
        gpu.egui_state
            .handle_platform_output(&gpu.window, full_output.platform_output.clone());

        if gpu.session.quality_dirty {
            gpu.session.quality.msaa_samples =
                normalize_msaa_samples(gpu.session.quality.msaa_samples, gpu.max_msaa_samples);
            let q_t0 = Instant::now();
            let (targets_rebuilt, pipelines_rebuilt) =
                gpu.renderer
                    .set_quality(&gpu.device, &gpu.queue, gpu.session.quality.clone());
            let q_ms = q_t0.elapsed().as_secs_f32() * 1000.0;
            diag::log_info(&format!(
                "QUALITY_APPLIED tier={:?} scale={:.2} msaa={}x bloom={}({}) lensing={} bh_steps={} particles={} targets_rebuilt={targets_rebuilt} pipelines_rebuilt={pipelines_rebuilt} rebuild_ms={q_ms:.2}",
                gpu.session.quality.tier,
                gpu.session.quality.render_scale,
                gpu.session.quality.msaa_samples,
                gpu.session.quality.enable_hdr_bloom,
                gpu.session.quality.bloom_mips,
                gpu.session.quality.enable_gravitational_lensing,
                gpu.session.quality.bh_raymarch_steps,
                gpu.session.quality.max_particles,
            ));
            gpu.session.quality_dirty = false;
        }
        if gpu.session.pending_gpu_particle_clear {
            gpu.renderer.clear_gpu_particles();
            gpu.session.pending_gpu_particle_clear = false;
        }
        if gpu.session.pending_gpu_galaxy_seed {
            let cores: Vec<(SimVec3, SimVec3, f64)> = gpu
                .session
                .runtime
                .bodies()
                .iter()
                .take(2)
                .map(|b| (b.position, b.velocity, b.mass))
                .collect();
            if cores.len() >= 2 {
                let seeded = gpu.renderer.seed_gpu_galaxies(&gpu.queue, &cores);
                diag::log_info(&format!("Seeded {seeded} GPU compute galaxy stars"));
            }
            gpu.session.pending_gpu_galaxy_seed = false;
        }
        if gpu.session.cleared_all_trails {
            gpu.renderer.clear_trails();
            gpu.renderer.clear_spectacles();
            gpu.session.cleared_all_trails = false;
        }
        if let Some(id) = gpu.session.cleared_trail_body.take() {
            gpu.renderer.clear_trail_for(id);
        }
        gpu.renderer
            .set_selected_body(gpu.session.hud.state.selected_body_id);

        if let Some((ref pts, color)) = gpu.session.preview_line {
            gpu.renderer.set_preview_line(pts, color);
        } else {
            gpu.renderer.clear_preview_line();
        }

        gpu.trail_accum_sec += dt_sec;
        if dt_days > 0.0 && gpu.trail_accum_sec >= 0.05 {
            gpu.renderer.record_trails(&gpu.session.runtime);
            gpu.trail_accum_sec = 0.0;
        }

        let acq_t0 = Instant::now();
        let frame = match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                diag::log_warn("Surface outdated/lost — reconfiguring swapchain");
                gpu.surface.configure(&gpu.device, &gpu.surface_config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout => {
                diag::log_warn("Surface acquire timed out");
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Occluded => return Ok(()),
            wgpu::CurrentSurfaceTexture::Validation => {
                diag::log_error("Surface acquire reported validation error");
                return Ok(());
            }
        };
        let acquire_ms = acq_t0.elapsed().as_secs_f32() * 1000.0;
        let target_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let smoke_scope = smoke_target
            .is_some()
            .then(|| gpu.device.push_error_scope(wgpu::ErrorFilter::Validation));

        let aspect = width as f32 / height as f32;
        let camera = gpu.session.active_camera_view(aspect);
        for ev in gpu.session.pending_visual_events.drain(..) {
            gpu.renderer
                .trigger_event(&ev, camera.reference_distance_au);
        }
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("gravitation_desktop_frame"),
            });

        let encode_t0 = Instant::now();
        gpu.renderer.encode_frame(
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            &target_view,
            &gpu.session.runtime,
            &camera,
            dt_days,
            gpu.session.sim_time_sec,
        );
        let encode_ms = encode_t0.elapsed().as_secs_f32() * 1000.0;
        let stats = gpu.renderer.last_perf_stats();
        let perf = &mut gpu.session.hud.state.perf_telemetry;
        perf.render_ms = if perf.render_ms <= 0.0 {
            encode_ms
        } else {
            perf.render_ms * 0.85 + encode_ms * 0.15
        };
        perf.draw_calls = stats.draw_calls;
        perf.gpu_particles = stats.gpu_particles;
        perf.cpu_particles = stats.cpu_particles;
        perf.hdr_width = stats.hdr_width;
        perf.hdr_height = stats.hdr_height;
        perf.compute_active = stats.compute_active;

        let scale_factor = (gpu.window.scale_factor() as f32).clamp(0.5, 4.0);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point: scale_factor,
        };
        let sub_t0 = Instant::now();
        gpu.hud_renderer.encode(
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            &target_view,
            screen,
            gpu.session.hud.context(),
            full_output,
        );

        gpu.queue.submit(Some(encoder.finish()));

        if gpu.session.bug_smasher.take_pending_screenshot() {
            match capture_active_frame_png(gpu, &frame.texture, &camera, dt_days) {
                Ok(png_bytes) => {
                    let byte_len = png_bytes.len();
                    gpu.session.bug_smasher.set_screenshot_png(png_bytes);
                    diag::log_info(&format!(
                        "Bug Smasher captured framebuffer PNG ({width}x{height}, {byte_len} bytes)"
                    ));
                }
                Err(err) => {
                    diag::log_warn(&format!(
                        "Bug Smasher framebuffer capture unavailable (continuing without screenshot): {err}"
                    ));
                }
            }
        }

        gpu.queue.present(frame);
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        let submit_ms = sub_t0.elapsed().as_secs_f32() * 1000.0;

        let prev_pres = gpu.session.hud.state.perf_telemetry.present_ms;
        gpu.session.hud.state.perf_telemetry.present_ms = if prev_pres <= 0.0 {
            submit_ms
        } else {
            prev_pres * 0.85 + submit_ms * 0.15
        };

        let total_ms = frame_t0.elapsed().as_secs_f32() * 1000.0;
        if smoke_target.is_none() {
            let sample = diag::FramePerfSample {
                total_ms,
                sim_ms: gpu.session.hud.state.perf_telemetry.sim_ms,
                hud_ms: gpu.session.hud.state.perf_telemetry.hud_ms,
                acquire_ms,
                encode_ms,
                submit_ms,
                substeps: gpu.session.hud.state.perf_telemetry.substeps,
                draw_calls: stats.draw_calls,
                hi_bodies: stats.hi_bodies,
                lo_bodies: stats.lo_bodies,
                gpu_particles: stats.gpu_particles,
                cpu_particles: stats.cpu_particles,
                hdr_width: stats.hdr_width,
                hdr_height: stats.hdr_height,
                tier_label: gpu.session.quality.tier.label(),
                scenario_label: scenario_descriptor(gpu.session.hud.state.active_scenario).title,
                days_per_second: gpu.session.hud.state.days_per_second,
            };
            let (slow_msg, summary_msg) = gpu.perf_tracker.record(&sample);
            if let Some(msg) = slow_msg {
                diag::log_warn(&msg);
            }
            if let Some(msg) = summary_msg {
                diag::log_perf(&msg);
            }
        }

        if let Some(scope) = smoke_scope {
            let _ = gpu.device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(5)),
            });
            if let Some(err) = pollster::block_on(scope.pop()) {
                return Err(format!(
                    "wgpu validation error on frame {}: {err}",
                    gpu.frames_rendered
                ));
            }
        }

        gpu.frames_rendered = gpu.frames_rendered.saturating_add(1);
        Ok(())
    }
}

impl ApplicationHandler for DesktopApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_some() {
            return;
        }
        #[cfg_attr(target_os = "android", allow(unused_mut))]
        let mut attrs = Window::default_attributes()
            .with_title("Gravitation — Relativistic N-Body Simulator")
            .with_inner_size(LogicalSize::new(1440.0, 900.0))
            .with_min_inner_size(LogicalSize::new(640.0, 420.0));
        #[cfg(not(target_os = "android"))]
        if let Some(icon) = load_window_icon() {
            attrs = attrs.with_window_icon(Some(icon));
        }

        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(err) => {
                self.init_error = Some(format!("failed to create window: {err}"));
                event_loop.exit();
                return;
            }
        };

        let existing = self.saved_session.take();
        match Self::init_gpu(
            &window,
            self.custom_settings_path.as_ref(),
            existing,
            &self.config,
        ) {
            Ok(mut gpu) => {
                if let Some(mut bs) = self.initial_bug_smasher.take() {
                    let log_path = self
                        .config
                        .log_path
                        .clone()
                        .or_else(|| bs.log_path().map(Path::to_path_buf));
                    let dump_dir = self
                        .config
                        .dump_dir
                        .clone()
                        .or_else(|| bs.dump_dir().map(Path::to_path_buf));
                    bs.set_paths(log_path, dump_dir);
                    let adapter_summary = gpu
                        .session
                        .bug_smasher
                        .adapter_summary()
                        .unwrap_or(&gpu.adapter_label)
                        .to_owned();
                    bs.set_gpu_info(
                        gpu.backend_label.clone(),
                        adapter_summary,
                        gpu.surface_config.width,
                        gpu.surface_config.height,
                        gpu.window.scale_factor(),
                    );
                    gpu.session.set_bug_smasher(bs);
                }
                if self.config.smoke_test_frames.is_none()
                    && self.config.write_diagnostic_dump.is_none()
                    && cfg!(not(target_os = "android"))
                {
                    gpu.session.updater.check_for_updates_async();
                }
                gpu.window.request_redraw();
                self.gpu = Some(gpu);
            }
            Err(err) => {
                self.init_error = Some(err);
                event_loop.exit();
            }
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(gpu) = self.gpu.take() {
            gpu.session.save_settings();
            self.saved_session = Some(gpu.session);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };

        let egui_resp = gpu.egui_state.on_window_event(&gpu.window, &event);
        let vw = f64::from(gpu.surface_config.width.max(1));
        let vh = f64::from(gpu.surface_config.height.max(1));

        match event {
            WindowEvent::CloseRequested => {
                gpu.session.save_settings();
                event_loop.exit();
            }
            WindowEvent::Focused(false) => {
                gpu.session.space_pan_held = false;
                gpu.session.held_keys.clear();
                #[cfg(not(target_os = "android"))]
                gpu.window.set_cursor(CursorIcon::Default);
            }
            WindowEvent::Resized(new_size) => {
                if new_size.width == 0 || new_size.height == 0 {
                    gpu.minimized = true;
                    return;
                }
                gpu.minimized = false;
                let w = new_size.width;
                let h = new_size.height;
                gpu.surface_config.width = w;
                gpu.surface_config.height = h;
                gpu.surface.configure(&gpu.device, &gpu.surface_config);
                gpu.renderer.resize(&gpu.device, &gpu.queue, w, h);
                gpu.session
                    .bug_smasher
                    .update_viewport(w, h, gpu.window.scale_factor());
                let (hdr_w, hdr_h) = gpu.renderer.hdr_dimensions();
                diag::log_info(&format!("Window resized to {w}x{h} (HDR {hdr_w}x{hdr_h})"));
            }
            WindowEvent::RedrawRequested => {
                if let Err(err) = Self::render_frame(gpu, event_loop, self.config.smoke_test_frames)
                {
                    diag::log_error(&format!("Fatal render error: {err}"));
                    self.init_error = Some(err);
                    event_loop.exit();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if !egui_resp.consumed || gpu.session.space_pan_held {
                    gpu.session.on_cursor_moved(position.x, position.y, vw, vh);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if !egui_resp.consumed {
                    let pressed = state == ElementState::Pressed;
                    match button {
                        MouseButton::Left => {
                            gpu.session.on_mouse_button(true, false, pressed, vw, vh);
                        }
                        MouseButton::Right => {
                            gpu.session.on_mouse_button(false, true, pressed, vw, vh);
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if !egui_resp.consumed {
                    let scroll_y = match delta {
                        MouseScrollDelta::LineDelta(_, y) => -f64::from(y),
                        MouseScrollDelta::PixelDelta(pos) => -pos.y * 0.025,
                    };
                    gpu.session.on_mouse_wheel(scroll_y);
                }
            }
            WindowEvent::Touch(touch) => {
                if !egui_resp.consumed {
                    let phase = match touch.phase {
                        TouchPhase::Started => TouchPhaseKind::Started,
                        TouchPhase::Moved => TouchPhaseKind::Moved,
                        TouchPhase::Ended | TouchPhase::Cancelled => TouchPhaseKind::Ended,
                    };
                    gpu.session.on_touch(
                        touch.id,
                        touch.location.x,
                        touch.location.y,
                        phase,
                        vw,
                        vh,
                    );
                }
            }
            WindowEvent::KeyboardInput { event: key_ev, .. } => {
                handle_key_input(gpu, &key_ev, egui_resp.consumed);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(gpu) = &self.gpu {
            if !gpu.minimized {
                gpu.window.request_redraw();
            }
        }
    }
}

fn handle_key_input(gpu: &mut GpuState, key_ev: &winit::event::KeyEvent, consumed_by_ui: bool) {
    let pressed = key_ev.state == ElementState::Pressed;
    let PhysicalKey::Code(code) = key_ev.physical_key else {
        return;
    };

    // Always track flight key release so keys never get stuck when opening menus.
    match code {
        KeyCode::KeyW | KeyCode::ArrowUp => {
            gpu.session.held_keys.forward = pressed && !consumed_by_ui;
        }
        KeyCode::KeyS | KeyCode::ArrowDown => {
            gpu.session.held_keys.backward = pressed && !consumed_by_ui;
        }
        KeyCode::KeyA | KeyCode::ArrowLeft => {
            gpu.session.held_keys.left = pressed && !consumed_by_ui;
        }
        KeyCode::KeyD | KeyCode::ArrowRight => {
            gpu.session.held_keys.right = pressed && !consumed_by_ui;
        }
        KeyCode::KeyE => gpu.session.held_keys.up = pressed && !consumed_by_ui,
        KeyCode::Space => {
            if gpu.session.runtime.spaceship().is_active() {
                gpu.session.held_keys.up = pressed && !consumed_by_ui;
                gpu.session.space_pan_held = false;
            } else {
                gpu.session.held_keys.up = false;
                gpu.session.space_pan_held = pressed && !consumed_by_ui;
                #[cfg(not(target_os = "android"))]
                gpu.window.set_cursor(if gpu.session.space_pan_held {
                    CursorIcon::Grab
                } else {
                    CursorIcon::Default
                });
            }
        }
        KeyCode::KeyQ => gpu.session.held_keys.down = pressed && !consumed_by_ui,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => gpu.session.held_keys.boost = pressed,
        _ => {}
    }

    if !pressed || consumed_by_ui || key_ev.repeat {
        return;
    }

    match code {
        KeyCode::KeyX => gpu.session.apply_hud_action(HudAction::SpaceshipBrake),
        KeyCode::KeyC | KeyCode::Tab => gpu.session.toggle_flight_mode_shortcut(),
        KeyCode::KeyG => {
            let next = !gpu.session.quality.show_spacetime_grid;
            gpu.session
                .apply_hud_action(HudAction::SetShowSpacetimeGrid(next));
        }
        KeyCode::KeyH => {
            let next = !gpu.session.quality.show_habitable_zone;
            gpu.session
                .apply_hud_action(HudAction::SetShowHabitableZone(next));
        }
        KeyCode::KeyT => {
            let next = !gpu.session.quality.show_floating_labels;
            gpu.session
                .apply_hud_action(HudAction::SetShowFloatingLabels(next));
        }
        KeyCode::KeyF | KeyCode::KeyZ => gpu.session.zoom_selected_shortcut(),
        KeyCode::KeyR | KeyCode::Home => gpu
            .session
            .apply_hud_action(HudAction::RecenterOnCenterOfMass),
        KeyCode::Escape => gpu.session.cancel_or_exit_shortcut(),
        KeyCode::F11 => {
            let is_fs = gpu.window.fullscreen().is_some();
            gpu.window.set_fullscreen(if is_fs {
                None
            } else {
                Some(Fullscreen::Borderless(None))
            });
        }
        KeyCode::Digit1 => gpu.session.trigger_dock_shortcut(0),
        KeyCode::Digit2 => gpu.session.trigger_dock_shortcut(1),
        KeyCode::Digit3 => gpu.session.trigger_dock_shortcut(2),
        KeyCode::Digit4 => gpu.session.trigger_dock_shortcut(3),
        KeyCode::Digit5 => gpu.session.trigger_dock_shortcut(4),
        KeyCode::Digit6 => gpu.session.trigger_dock_shortcut(5),
        KeyCode::Digit7 => gpu.session.trigger_dock_shortcut(6),
        _ => {}
    }
}

fn backend_candidates(choice: BackendChoice) -> Vec<(wgpu::Backends, bool, &'static str)> {
    match choice {
        BackendChoice::Dx12 => vec![(wgpu::Backends::DX12, false, "DX12")],
        BackendChoice::Vulkan => vec![(wgpu::Backends::VULKAN, false, "Vulkan")],
        BackendChoice::Gl => vec![(wgpu::Backends::GL, false, "OpenGL")],
        BackendChoice::Warp => vec![(wgpu::Backends::DX12, true, "DX12-WARP")],
        BackendChoice::Auto => {
            if cfg!(target_os = "windows") {
                vec![
                    (wgpu::Backends::DX12, false, "DX12"),
                    (wgpu::Backends::VULKAN, false, "Vulkan"),
                    (wgpu::Backends::GL, false, "OpenGL"),
                    (wgpu::Backends::DX12, true, "DX12-WARP"),
                ]
            } else if cfg!(target_os = "macos") {
                vec![
                    (wgpu::Backends::METAL, false, "Metal"),
                    (wgpu::Backends::GL, false, "OpenGL"),
                ]
            } else {
                vec![
                    (wgpu::Backends::VULKAN, false, "Vulkan"),
                    (wgpu::Backends::GL, false, "OpenGL"),
                ]
            }
        }
    }
}

type CandidateInitError = Box<(String, Option<AppSession>)>;

#[allow(clippy::too_many_arguments)]
fn try_init_candidate(
    window: Arc<Window>,
    width: u32,
    height: u32,
    backends: wgpu::Backends,
    force_fallback_adapter: bool,
    label: &str,
    settings_path: Option<PathBuf>,
    existing_session: Option<AppSession>,
    tier_override: Option<gravitation_render_wgpu::NativeQualityTier>,
    log_path_override: Option<PathBuf>,
    dump_dir_override: Option<PathBuf>,
) -> Result<GpuState, CandidateInitError> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let surface = match instance.create_surface(Arc::clone(&window)) {
        Ok(s) => s,
        Err(err) => {
            return Err(Box::new((
                format!("failed to create surface: {err}"),
                existing_session,
            )));
        }
    };
    let adapter = match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(&surface),
        force_fallback_adapter,
        apply_limit_buckets: false,
    })) {
        Ok(a) => a,
        Err(err) => {
            return Err(Box::new((
                format!("no compatible adapter for {backends:?}: {err}"),
                existing_session,
            )));
        }
    };

    let info = adapter.get_info();
    diag::log_info(&format!(
        "Adapter found [{label}]: name='{}' backend={:?} type={:?} driver='{}' driver_info='{}'",
        info.name, info.backend, info.device_type, info.driver, info.driver_info
    ));

    if !supports_hdr_render_and_filter(&adapter) {
        return Err(Box::new((
            "adapter lacks Rgba16Float HDR render attachment or filtering support".to_owned(),
            existing_session,
        )));
    }

    let adapter_limits = adapter.limits();
    let default_limits = wgpu::Limits::default()
        .using_resolution(adapter_limits.clone())
        .using_alignment(adapter_limits.clone());
    let downlevel_limits = wgpu::Limits::downlevel_webgl2_defaults()
        .using_resolution(adapter_limits.clone())
        .using_alignment(adapter_limits);

    let (device, queue) =
        match pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("gravitation_native_device"),
            required_features: wgpu::Features::empty(),
            required_limits: default_limits,
            ..Default::default()
        }))
        .or_else(|first_err| {
            diag::log_info(&format!(
                "Retrying {label} request_device with downlevel limits after: {first_err}"
            ));
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("gravitation_native_device_downlevel"),
                required_features: wgpu::Features::empty(),
                required_limits: downlevel_limits,
                ..Default::default()
            }))
        }) {
            Ok(pair) => pair,
            Err(err) => {
                return Err(Box::new((
                    format!("failed to create GPU device: {err}"),
                    existing_session,
                )));
            }
        };

    device.on_uncaptured_error(Arc::new(|err| {
        diag::log_error(&format!("wgpu uncaptured error: {err}"));
    }));
    device.set_device_lost_callback(|reason, msg| {
        diag::log_error(&format!("wgpu device lost (reason={reason:?}): {msg}"));
    });

    let caps = surface.get_capabilities(&adapter);
    if caps.formats.is_empty() || caps.present_modes.is_empty() || caps.alpha_modes.is_empty() {
        return Err(Box::new((
            "surface reported empty capabilities (formats/present_modes/alpha_modes)".to_owned(),
            existing_session,
        )));
    }
    let surface_format = caps
        .formats
        .iter()
        .copied()
        .find(wgpu::TextureFormat::is_srgb)
        .unwrap_or(caps.formats[0]);
    let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::AutoVsync) {
        wgpu::PresentMode::AutoVsync
    } else {
        caps.present_modes[0]
    };

    let surface_supports_copy_src = caps.usages.contains(wgpu::TextureUsages::COPY_SRC);
    let surface_usage = if surface_supports_copy_src {
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC
    } else {
        wgpu::TextureUsages::RENDER_ATTACHMENT
    };
    let surface_config = wgpu::SurfaceConfiguration {
        usage: surface_usage,
        format: surface_format,
        color_space: wgpu::SurfaceColorSpace::Auto,
        width,
        height,
        present_mode,
        alpha_mode: caps.alpha_modes[0],
        view_formats: vec![],
        desired_maximum_frame_latency: 2,
    };

    let mut initial_quality =
        classify_adapter(&info.name, info.device_type, info.backend, &device.limits());
    if let Some(tier) = tier_override {
        let mut overridden = RenderQualitySettings::for_tier(tier);
        overridden.enable_compute_particles = initial_quality.enable_compute_particles;
        initial_quality = overridden;
    }

    let mut session =
        existing_session.unwrap_or_else(|| AppSession::new(initial_quality.clone(), settings_path));
    if tier_override.is_some() {
        session.quality = initial_quality;
    }
    let max_msaa_samples = supported_msaa_samples(&adapter, 4);
    session.quality.msaa_samples =
        normalize_msaa_samples(session.quality.msaa_samples, max_msaa_samples);
    if device.limits().max_storage_buffers_per_shader_stage < 2
        || device.limits().max_compute_workgroups_per_dimension == 0
    {
        session.quality.enable_compute_particles = false;
    }

    let validation_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    surface.configure(&device, &surface_config);

    let renderer = match GravitationRenderer::new_with_limits(
        &device,
        &queue,
        surface_format,
        width,
        height,
        session.quality.clone(),
        max_msaa_samples,
    ) {
        Ok(r) => r,
        Err(err) => {
            drop(pollster::block_on(validation_scope.pop()));
            return Err(Box::new((err, Some(session))));
        }
    };
    session.quality = renderer.quality().clone();
    session.gpu_compute_available = renderer.has_gpu_compute_pipeline();

    let hud_renderer = HudWgpuRenderer::new(&device, surface_format);
    let _ = device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(Duration::from_secs(5)),
    });
    if let Some(err) = pollster::block_on(validation_scope.pop()) {
        return Err(Box::new((
            format!("wgpu validation error during init: {err}"),
            Some(session),
        )));
    }

    let scale_factor = (window.scale_factor() as f32).clamp(0.5, 4.0);
    let egui_state = egui_winit::State::new(
        session.hud.context().clone(),
        session.hud.context().viewport_id(),
        &window,
        Some(scale_factor),
        None,
        Some(device.limits().max_texture_dimension_2d as usize),
    );

    let backend_label = format!("{label} ({:?})", info.backend);
    let adapter_summary = crate::bug_smasher::format_adapter_summary(&info);
    let effective_log =
        log_path_override.or_else(|| session.bug_smasher.log_path().map(Path::to_path_buf));
    let effective_dump =
        dump_dir_override.or_else(|| session.bug_smasher.dump_dir().map(Path::to_path_buf));
    session.bug_smasher.set_paths(effective_log, effective_dump);
    session.bug_smasher.set_gpu_info(
        backend_label.clone(),
        adapter_summary,
        width,
        height,
        window.scale_factor(),
    );

    Ok(GpuState {
        window,
        renderer,
        hud_renderer,
        egui_state,
        session,
        surface,
        device,
        queue,
        surface_config,
        surface_supports_copy_src,
        _instance: instance,
        minimized: false,
        frames_rendered: 0,
        max_msaa_samples,
        backend_label,
        adapter_label: info.name,
        last_frame: Instant::now(),
        trail_accum_sec: 0.0,
        perf_tracker: diag::FramePerfTracker::new(),
    })
}

fn capture_active_frame_png(
    gpu: &mut GpuState,
    frame_texture: &wgpu::Texture,
    camera: &CameraRenderView,
    dt_days: f64,
) -> Result<Vec<u8>, String> {
    let width = gpu.surface_config.width.max(1);
    let height = gpu.surface_config.height.max(1);
    let format = gpu.surface_config.format;

    if gpu.surface_supports_copy_src {
        return bug_smasher_rust::copy_texture_to_png(
            &gpu.device,
            &gpu.queue,
            frame_texture,
            width,
            height,
            format,
        );
    }

    // Fallback when swapchain surfaces do not advertise COPY_SRC: render a one-shot offscreen copy.
    let offscreen = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("bug_smasher_offscreen_capture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let offscreen_view = offscreen.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("bug_smasher_offscreen_capture_encoder"),
        });
    gpu.renderer.encode_frame(
        &gpu.device,
        &gpu.queue,
        &mut encoder,
        &offscreen_view,
        &gpu.session.runtime,
        camera,
        dt_days,
        gpu.session.sim_time_sec,
    );
    gpu.queue.submit(Some(encoder.finish()));

    bug_smasher_rust::copy_texture_to_png(
        &gpu.device,
        &gpu.queue,
        &offscreen,
        width,
        height,
        format,
    )
}

fn panic_message(payload: &Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic payload".to_owned()
    }
}

#[cfg(not(target_os = "android"))]
fn load_window_icon() -> Option<Icon> {
    let img = image::load_from_memory_with_format(ICON_PNG, image::ImageFormat::Png).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Icon::from_rgba(rgba.into_raw(), w, h).ok()
}
