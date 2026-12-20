//! `winit` + `wgpu` native desktop application shell (DX12 / Vulkan / Metal / OpenGL fallback).
#![allow(clippy::cast_possible_truncation)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use gravitation_hud::egui_wgpu;
use gravitation_hud::{HudAction, HudWgpuRenderer, PersistedNativeSettings};
use gravitation_render_wgpu::{classify_adapter, GravitationRenderer};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
#[cfg(not(target_os = "android"))]
use winit::window::{Fullscreen, Icon, Window, WindowId};
#[cfg(target_os = "android")]
use winit::window::{Fullscreen, Window, WindowId};

use crate::session::{AppSession, TouchPhaseKind};

#[cfg(not(target_os = "android"))]
const ICON_PNG: &[u8] = include_bytes!("../../../assets/icons/128x128.png");

struct GpuState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface_config: wgpu::SurfaceConfiguration,
    renderer: GravitationRenderer,
    hud_renderer: HudWgpuRenderer,
    egui_state: egui_winit::State,
    session: AppSession,
    last_frame: Instant,
    trail_accum_sec: f32,
}

impl std::fmt::Debug for GpuState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GpuState")
            .field("width", &self.surface_config.width)
            .field("height", &self.surface_config.height)
            .field("tier", &self.session.quality.tier)
            .finish_non_exhaustive()
    }
}

/// Top-level `winit` `ApplicationHandler` owning the native window and GPU pipeline.
#[derive(Debug, Default)]
pub struct DesktopApp {
    gpu: Option<GpuState>,
    custom_settings_path: Option<PathBuf>,
    saved_session: Option<AppSession>,
    init_error: Option<String>,
}

impl DesktopApp {
    pub fn run() -> Result<(), String> {
        let event_loop =
            EventLoop::new().map_err(|err| format!("failed to create event loop: {err}"))?;
        Self::run_with_event_loop(
            event_loop,
            PersistedNativeSettings::default_desktop_settings_path(),
        )
    }

    pub fn run_with_event_loop(
        event_loop: EventLoop<()>,
        settings_path: Option<PathBuf>,
    ) -> Result<(), String> {
        event_loop.set_control_flow(ControlFlow::Poll);
        let mut app = Self {
            custom_settings_path: settings_path,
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
        window: Arc<Window>,
        settings_path: Option<PathBuf>,
        existing_session: Option<AppSession>,
    ) -> Result<GpuState, String> {
        let size = window.inner_size();
        let width = size.width.max(320);
        let height = size.height.max(200);

        let primary_backends =
            wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::METAL;
        let (instance, surface, adapter) =
            request_best_adapter(Arc::clone(&window), primary_backends)
                .or_else(|_| request_best_adapter(Arc::clone(&window), wgpu::Backends::GL))?;

        let _ = instance;
        let info = adapter.get_info();
        let initial_quality = classify_adapter(
            &info.name,
            info.device_type,
            info.backend,
            &adapter.limits(),
        );

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("gravitation_native_device"),
            required_features: wgpu::Features::empty(),
            required_limits: adapter.limits().using_resolution(wgpu::Limits::default()),
            ..Default::default()
        }))
        .map_err(|err| format!("failed to create GPU device: {err}"))?;

        let caps = surface.get_capabilities(&adapter);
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

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width,
            height,
            present_mode,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &surface_config);

        let session =
            existing_session.unwrap_or_else(|| AppSession::new(initial_quality, settings_path));
        let renderer = GravitationRenderer::new(
            &device,
            &queue,
            surface_format,
            width,
            height,
            session.quality.clone(),
        )?;
        let hud_renderer = HudWgpuRenderer::new(&device, surface_format);
        let egui_state = egui_winit::State::new(
            session.hud.context().clone(),
            session.hud.context().viewport_id(),
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );

        Ok(GpuState {
            window,
            surface,
            device,
            queue,
            surface_config,
            renderer,
            hud_renderer,
            egui_state,
            session,
            last_frame: Instant::now(),
            trail_accum_sec: 0.0,
        })
    }

    fn render_frame(gpu: &mut GpuState) {
        let now = Instant::now();
        let dt_sec = now
            .duration_since(gpu.last_frame)
            .as_secs_f32()
            .clamp(0.0005, 0.1);
        gpu.last_frame = now;

        let raw_input = gpu.egui_state.take_egui_input(&gpu.window);
        let width = gpu.surface_config.width;
        let height = gpu.surface_config.height;

        let (full_output, dt_days) = gpu.session.step_frame(dt_sec, width, height, raw_input);
        gpu.egui_state
            .handle_platform_output(&gpu.window, full_output.platform_output.clone());

        if gpu.session.quality_dirty {
            gpu.renderer
                .set_quality(&gpu.device, gpu.session.quality.clone());
            gpu.session.quality_dirty = false;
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

        let frame = match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                gpu.surface.configure(&gpu.device, &gpu.surface_config);
                return;
            }
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => return,
        };
        let target_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let aspect = width.max(1) as f32 / height.max(1) as f32;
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

        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point: gpu.window.scale_factor() as f32,
        };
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
        gpu.queue.present(frame);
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
        match Self::init_gpu(window, self.custom_settings_path.clone(), existing) {
            Ok(gpu) => {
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
        let vw = f64::from(gpu.surface_config.width);
        let vh = f64::from(gpu.surface_config.height);

        match event {
            WindowEvent::CloseRequested => {
                gpu.session.save_settings();
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                let w = new_size.width.max(1);
                let h = new_size.height.max(1);
                gpu.surface_config.width = w;
                gpu.surface_config.height = h;
                gpu.surface.configure(&gpu.device, &gpu.surface_config);
                gpu.renderer.resize(&gpu.device, w, h);
            }
            WindowEvent::RedrawRequested => {
                Self::render_frame(gpu);
                gpu.window.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                if !egui_resp.consumed {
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
            gpu.window.request_redraw();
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
        KeyCode::KeyE | KeyCode::Space => gpu.session.held_keys.up = pressed && !consumed_by_ui,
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

fn request_best_adapter(
    window: Arc<Window>,
    backends: wgpu::Backends,
) -> Result<(wgpu::Instance, wgpu::Surface<'static>, wgpu::Adapter), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let surface = instance
        .create_surface(window)
        .map_err(|err| format!("failed to create surface: {err}"))?;
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(&surface),
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|err| format!("no compatible GPU adapter found for {backends:?}: {err}"))?;
    Ok((instance, surface, adapter))
}

#[cfg(not(target_os = "android"))]
fn load_window_icon() -> Option<Icon> {
    let img = image::load_from_memory_with_format(ICON_PNG, image::ImageFormat::Png).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Icon::from_rgba(rgba.into_raw(), w, h).ok()
}
