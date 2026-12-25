//! Drop-in `egui` floating trigger pill and bug report capture modal.
//!
//! Enabled via the `egui-widget` Cargo feature. Works across Windows, Linux, macOS,
//! and Android (with a touch-friendly pill option and `F9` desktop shortcut).

use egui::{Align2, Color32, ComboBox, Context, Frame, Id, Key, RichText, Stroke, Vec2};

use crate::client::{
    BugDraft, BugSmasherClient, DiskAttachmentSelection, UploadHandle, UploadStatus,
};
use crate::types::{
    AppCapability, BugPlatform, BugPriority, BugSeverity, CaptureTarget, HostAppProfile,
    WidgetCorner,
};

/// Visual and interaction configuration for [`BugSmasherEguiWidget`].
#[derive(Debug, Clone)]
pub struct BugSmasherWidgetConfig {
    /// Viewport corner where the floating trigger pill is anchored.
    pub corner: WidgetCorner,
    /// Margin offset `[x, y]` in logical points from the anchored corner.
    pub offset: [f32; 2],
    /// Enables larger touch targets (`>= 44pt`) tailored for Android phones/tablets.
    pub touch_friendly: bool,
    /// Enables the `F9` keyboard shortcut to open the capture modal.
    pub enable_hotkey: bool,
    /// Text rendered on the floating trigger pill button.
    pub pill_label: String,
}

impl Default for BugSmasherWidgetConfig {
    fn default() -> Self {
        Self {
            corner: WidgetCorner::BottomRight,
            offset: [14.0, 14.0],
            touch_friendly: cfg!(target_os = "android"),
            enable_hotkey: true,
            pill_label: "Report Bug".to_owned(),
        }
    }
}

/// Action returned from [`BugSmasherEguiWidget::show`] for the host render loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetAction {
    /// No special host action required on this frame.
    None,
    /// Host should capture the active `wgpu` framebuffer and call
    /// [`BugSmasherEguiWidget::set_screenshot_png`].
    RequestScreenshot,
    /// User submitted a report and a non-blocking background upload was spawned.
    Submitted,
}

/// Live status banner state displayed inside the modal and pill.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UploadBannerState {
    /// No upload in flight or recently completed.
    #[default]
    Idle,
    /// Background thread is uploading metadata and artifacts.
    Uploading,
    /// Report was successfully ingested and finalized.
    Succeeded {
        /// Server-assigned bug report identifier.
        bug_id: String,
    },
    /// Report submission failed.
    Failed {
        /// Human-readable error summary.
        message: String,
    },
}

/// Toggle flags for primary diagnostic payloads in the modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DiagnosticToggles {
    screenshot: bool,
    logs: bool,
    custom_state: bool,
}

impl Default for DiagnosticToggles {
    fn default() -> Self {
        Self {
            screenshot: true,
            logs: true,
            custom_state: true,
        }
    }
}

/// Stateful drop-in `egui` Bug Smasher reporting widget.
#[derive(Debug)]
pub struct BugSmasherEguiWidget {
    config: BugSmasherWidgetConfig,
    is_open: bool,
    include_minidump: bool,
    toggles: DiagnosticToggles,
    title: String,
    description: String,
    severity: BugSeverity,
    priority: BugPriority,
    screenshot_png: Option<Vec<u8>>,
    active_upload: Option<UploadHandle>,
    banner: UploadBannerState,
}

impl Default for BugSmasherEguiWidget {
    fn default() -> Self {
        Self::new(BugSmasherWidgetConfig::default())
    }
}

impl BugSmasherEguiWidget {
    /// Creates a new widget instance with the provided visual/input configuration.
    pub fn new(config: BugSmasherWidgetConfig) -> Self {
        Self {
            config,
            is_open: false,
            include_minidump: true,
            toggles: DiagnosticToggles::default(),
            title: String::new(),
            description: String::new(),
            severity: BugSeverity::Medium,
            priority: BugPriority::P3,
            screenshot_png: None,
            active_upload: None,
            banner: UploadBannerState::Idle,
        }
    }

    /// Opens the capture modal and returns [`WidgetAction::RequestScreenshot`].
    pub fn open(&mut self) -> WidgetAction {
        self.is_open = true;
        if matches!(self.banner, UploadBannerState::Failed { .. }) {
            self.banner = UploadBannerState::Idle;
        }
        WidgetAction::RequestScreenshot
    }

    /// Closes the capture modal.
    pub fn close(&mut self) {
        self.is_open = false;
    }

    /// Returns `true` when the capture modal is open.
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// Supplies freshly captured PNG screenshot bytes to attach to the current draft.
    pub fn set_screenshot_png(&mut self, png_bytes: Vec<u8>) {
        self.screenshot_png = if png_bytes.is_empty() {
            None
        } else {
            Some(png_bytes)
        };
    }

    /// Clears any staged screenshot preview bytes.
    pub fn clear_screenshot(&mut self) {
        self.screenshot_png = None;
    }

    /// Returns the size in bytes of the currently staged screenshot, if any.
    pub fn screenshot_size_bytes(&self) -> Option<usize> {
        self.screenshot_png.as_ref().map(Vec::len)
    }

    /// Returns the current upload banner state.
    pub fn banner(&self) -> &UploadBannerState {
        &self.banner
    }

    /// Updates draft title programmatically (useful for pre-filling or tests).
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    /// Updates draft description programmatically.
    pub fn set_description(&mut self, description: impl Into<String>) {
        self.description = description.into();
    }

    /// Updates draft severity programmatically (synchronizes P1–P4 priority).
    pub fn set_severity(&mut self, severity: BugSeverity) {
        self.severity = severity;
        self.priority = BugPriority::from_severity(severity);
    }

    /// Updates draft P1–P5 priority programmatically (synchronizes legacy severity).
    pub fn set_priority(&mut self, priority: BugPriority) {
        self.priority = priority;
        self.severity = priority.to_severity();
    }

    /// Returns the currently selected P1–P5 priority.
    pub fn priority(&self) -> BugPriority {
        self.priority
    }

    /// Polls any in-flight background upload without blocking the render loop.
    pub fn poll_upload(&mut self) {
        let Some(handle) = self.active_upload.as_mut() else {
            return;
        };
        match handle.poll() {
            UploadStatus::InProgress => {}
            UploadStatus::Succeeded(result) => {
                self.banner = UploadBannerState::Succeeded {
                    bug_id: result.bug_id,
                };
                self.active_upload = None;
                self.title.clear();
                self.description.clear();
                self.screenshot_png = None;
            }
            UploadStatus::Failed(message) => {
                self.banner = UploadBannerState::Failed { message };
                self.active_upload = None;
            }
        }
    }

    /// Starts an asynchronous upload from the current modal form state.
    pub fn trigger_submit(&mut self, client: &BugSmasherClient) -> WidgetAction {
        if self.active_upload.is_some() || self.title.trim().is_empty() {
            return WidgetAction::None;
        }
        let mut draft = BugDraft::new(self.title.clone(), self.description.clone());
        draft.priority = Some(self.priority);
        draft.severity = self.priority.to_severity();
        draft.capture_target = Some(CaptureTarget::native_window(Some(
            "egui_capture_modal".to_owned(),
        )));
        draft.screenshot_png = if self.toggles.screenshot {
            self.screenshot_png.clone()
        } else {
            None
        };
        draft.include_logs = self.toggles.logs;
        draft.include_custom_state = self.toggles.custom_state;
        draft.disk_attachments =
            DiskAttachmentSelection::from_flags(self.toggles.logs, self.include_minidump);

        self.active_upload = Some(client.submit_async(draft));
        self.banner = UploadBannerState::Uploading;
        WidgetAction::Submitted
    }

    /// Renders the floating trigger pill and (when open) the bug report capture modal.
    ///
    /// Polls background uploads non-blockingly every frame and requests repaints while uploading.
    pub fn show(&mut self, ctx: &Context, client: &BugSmasherClient) -> WidgetAction {
        self.poll_upload();
        if self.active_upload.is_some() {
            ctx.request_repaint();
        }

        let profile = client.host_profile();
        let mut action = WidgetAction::None;

        // Global F9 desktop shortcut (disabled on Android and while typing in an egui text field).
        if self.config.enable_hotkey
            && profile.platform != BugPlatform::Android
            && !ctx.egui_wants_keyboard_input()
            && ctx.input(|input| input.key_pressed(Key::F9))
        {
            if self.is_open {
                self.is_open = false;
            } else {
                action = self.open();
            }
        }

        self.render_trigger_pill(ctx, &profile, &mut action);

        if self.is_open {
            self.render_capture_modal(ctx, client, &profile, &mut action);
        }

        action
    }

    fn render_trigger_pill(
        &mut self,
        ctx: &Context,
        profile: &HostAppProfile,
        action: &mut WidgetAction,
    ) {
        let (align, offset) = corner_anchor(self.config.corner, self.config.offset);
        let is_touch = self.config.touch_friendly || profile.touch_friendly;
        let min_size = if is_touch {
            Vec2::new(132.0, 46.0)
        } else {
            Vec2::new(104.0, 30.0)
        };

        egui::Area::new(Id::unique("bug_smasher_trigger_pill"))
            .anchor(align, offset)
            .interactable(true)
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    let button = egui::Button::new(
                        RichText::new(&self.config.pill_label)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(Color32::from_rgb(205, 58, 47))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(255, 160, 145)))
                    .min_size(min_size);

                    if ui.add(button).clicked() {
                        if self.is_open {
                            self.is_open = false;
                        } else {
                            *action = self.open();
                        }
                    }

                    if !self.is_open {
                        render_compact_status_chip(ui, &self.banner);
                    }
                });
            });
    }

    fn render_capture_modal(
        &mut self,
        ctx: &Context,
        client: &BugSmasherClient,
        profile: &HostAppProfile,
        action: &mut WidgetAction,
    ) {
        let mut open = self.is_open;
        let is_uploading = self.active_upload.is_some();
        let is_touch = self.config.touch_friendly || profile.touch_friendly;

        egui::Window::new("Report a Bug")
            .id(Id::unique("bug_smasher_capture_modal"))
            .collapsible(false)
            .resizable(true)
            .default_width(if is_touch { 440.0 } else { 400.0 })
            .open(&mut open)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(Color32::from_rgb(28, 36, 48))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(64, 92, 118)))
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(&profile.summary)
                                .small()
                                .strong()
                                .color(Color32::from_rgb(175, 224, 218)),
                        );
                    });
                ui.add_space(6.0);

                ui.label(RichText::new("Title").strong());
                ui.add_enabled(
                    !is_uploading,
                    egui::TextEdit::singleline(&mut self.title)
                        .hint_text("Short summary of the issue")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);

                ui.label(RichText::new("Description").strong());
                ui.add_enabled(
                    !is_uploading,
                    egui::TextEdit::multiline(&mut self.description)
                        .hint_text("Steps to reproduce, expected vs. actual behavior")
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);

                self.render_priority_selector(ui, is_uploading);
                ui.add_space(8.0);

                self.render_diagnostic_toggles(ui, client, profile, is_uploading, action);
                ui.add_space(8.0);

                render_banner(ui, &self.banner);
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    let can_submit = !is_uploading && !self.title.trim().is_empty();
                    let submit_btn = egui::Button::new(
                        RichText::new(if is_uploading {
                            "Uploading..."
                        } else {
                            "Submit Bug Report"
                        })
                        .strong(),
                    )
                    .min_size(if is_touch {
                        Vec2::new(150.0, 44.0)
                    } else {
                        Vec2::new(130.0, 28.0)
                    });

                    if ui.add_enabled(can_submit, submit_btn).clicked() {
                        *action = self.trigger_submit(client);
                    }

                    let close_btn = egui::Button::new("Close").min_size(if is_touch {
                        Vec2::new(72.0, 44.0)
                    } else {
                        Vec2::new(56.0, 28.0)
                    });
                    if ui.add(close_btn).clicked() {
                        self.is_open = false;
                    }

                    if self.config.enable_hotkey && profile.platform != BugPlatform::Android {
                        ui.label(RichText::new("F9 to toggle").small().weak());
                    }
                });
            });

        self.is_open = open;
    }

    fn render_priority_selector(&mut self, ui: &mut egui::Ui, is_uploading: bool) {
        ui.label(RichText::new("Priority (P1 Critical – P5 Trivial)").strong());
        ui.add_enabled_ui(!is_uploading, |ui| {
            let selected_label = format!(
                "{} {} · {}",
                self.priority.symbol(),
                self.priority.code(),
                self.priority.label()
            );
            ComboBox::from_id_salt("bug_smasher_priority_combo")
                .selected_text(selected_label)
                .width(240.0)
                .show_ui(ui, |ui| {
                    for variant in BugPriority::ALL {
                        let text = format!(
                            "{} {} · {} — {}",
                            variant.symbol(),
                            variant.code(),
                            variant.label(),
                            variant.description()
                        );
                        if ui
                            .selectable_value(&mut self.priority, variant, text)
                            .changed()
                        {
                            self.severity = variant.to_severity();
                        }
                    }
                });
        });
        ui.label(
            RichText::new(format!(
                "{} {} — {}",
                self.priority.symbol(),
                self.priority.code(),
                self.priority.description()
            ))
            .small()
            .color(priority_text_color(self.priority)),
        );
    }

    fn render_diagnostic_toggles(
        &mut self,
        ui: &mut egui::Ui,
        client: &BugSmasherClient,
        profile: &HostAppProfile,
        is_uploading: bool,
        action: &mut WidgetAction,
    ) {
        ui.label(RichText::new("Diagnostics").strong());
        ui.add_enabled_ui(!is_uploading, |ui| {
            ui.horizontal(|ui| {
                let screenshot_label = match self.screenshot_png.as_ref() {
                    Some(bytes) => format!("Screenshot ({})", format_byte_size(bytes.len())),
                    None => "Screenshot (pending capture)".to_owned(),
                };
                ui.checkbox(&mut self.toggles.screenshot, screenshot_label);
                if ui.small_button("Recapture").clicked() {
                    *action = WidgetAction::RequestScreenshot;
                }
            });

            let log_kind = if profile.has_capability(AppCapability::AndroidLogcat) {
                "App & Breadcrumb Logs"
            } else {
                "Application Logs"
            };
            let log_label = format!("{log_kind} ({} entries)", client.log_count());
            ui.checkbox(&mut self.toggles.logs, log_label);

            let state_label = format!("Custom State ({} keys)", client.custom_state_count());
            ui.checkbox(&mut self.toggles.custom_state, state_label);

            let dump_count = client.attached_minidump_count();
            if profile.has_capability(AppCapability::CrashMinidump) || dump_count > 0 {
                let dump_label = format!("Crash Minidump ({dump_count} attached)");
                ui.add_enabled(
                    dump_count > 0,
                    egui::Checkbox::new(&mut self.include_minidump, dump_label),
                );
            }
        });
    }
}

fn priority_text_color(priority: BugPriority) -> Color32 {
    match priority {
        BugPriority::P1 => Color32::from_rgb(255, 160, 160),
        BugPriority::P2 => Color32::from_rgb(255, 196, 138),
        BugPriority::P3 => Color32::from_rgb(252, 232, 138),
        BugPriority::P4 => Color32::from_rgb(165, 206, 255),
        BugPriority::P5 => Color32::from_rgb(203, 213, 225),
    }
}

fn corner_anchor(corner: WidgetCorner, offset: [f32; 2]) -> (Align2, Vec2) {
    let [x, y] = offset;
    match corner {
        WidgetCorner::BottomRight => (Align2::RIGHT_BOTTOM, Vec2::new(-x, -y)),
        WidgetCorner::BottomLeft => (Align2::LEFT_BOTTOM, Vec2::new(x, -y)),
        WidgetCorner::TopRight => (Align2::RIGHT_TOP, Vec2::new(-x, y)),
        WidgetCorner::TopLeft => (Align2::LEFT_TOP, Vec2::new(x, y)),
    }
}

fn render_banner(ui: &mut egui::Ui, banner: &UploadBannerState) {
    match banner {
        UploadBannerState::Idle => {}
        UploadBannerState::Uploading => {
            Frame::new()
                .fill(Color32::from_rgb(35, 52, 74))
                .stroke(Stroke::new(1.0, Color32::from_rgb(100, 165, 240)))
                .inner_margin(6.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new("Uploading bug report and artifacts...")
                                .color(Color32::WHITE),
                        );
                    });
                });
        }
        UploadBannerState::Succeeded { bug_id } => {
            Frame::new()
                .fill(Color32::from_rgb(24, 72, 42))
                .stroke(Stroke::new(1.0, Color32::from_rgb(80, 200, 120)))
                .inner_margin(6.0)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("Submitted! Bug ID: {bug_id}"))
                            .color(Color32::WHITE)
                            .strong(),
                    );
                });
        }
        UploadBannerState::Failed { message } => {
            Frame::new()
                .fill(Color32::from_rgb(92, 26, 26))
                .stroke(Stroke::new(1.0, Color32::from_rgb(235, 95, 95)))
                .inner_margin(6.0)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("Upload failed: {message}")).color(Color32::WHITE),
                    );
                });
        }
    }
}

fn render_compact_status_chip(ui: &mut egui::Ui, banner: &UploadBannerState) {
    match banner {
        UploadBannerState::Idle => {}
        UploadBannerState::Uploading => {
            ui.label(
                RichText::new("Uploading...")
                    .small()
                    .color(Color32::LIGHT_BLUE),
            );
        }
        UploadBannerState::Succeeded { bug_id } => {
            ui.label(
                RichText::new(format!("Sent #{bug_id}"))
                    .small()
                    .color(Color32::LIGHT_GREEN),
            );
        }
        UploadBannerState::Failed { .. } => {
            ui.label(
                RichText::new("Upload failed")
                    .small()
                    .color(Color32::LIGHT_RED),
            );
        }
    }
}

fn format_byte_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        let kb = bytes / 1024;
        let tenths = ((bytes % 1024) * 10) / 1024;
        format!("{kb}.{tenths} KB")
    } else {
        let mb = bytes / (1024 * 1024);
        let tenths = ((bytes % (1024 * 1024)) * 10) / (1024 * 1024);
        format!("{mb}.{tenths} MB")
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::client::{BugSmasherConfig, ClientError, HttpResponse, Transport};

    #[derive(Debug)]
    struct StubSuccessTransport;

    impl Transport for StubSuccessTransport {
        fn post_json(
            &self,
            url: &str,
            _ingest_key: &str,
            _body: &[u8],
        ) -> Result<HttpResponse, ClientError> {
            if url.ends_with("/finalize") {
                return Ok(HttpResponse {
                    status: 200,
                    body: r#"{"ok":true}"#.to_owned(),
                });
            }
            Ok(HttpResponse {
                status: 201,
                body: r#"{
                    "bugId": "bug_egui_99",
                    "status": "open",
                    "uploadGrants": [
                        {
                            "artifactId": "screenshot",
                            "uploadUrl": "http://127.0.0.1:9/upload/screenshot",
                            "gcsPath": "bugs/bug_egui_99/screenshot.png",
                            "expiresAt": "2026-12-23T22:00:00.000Z"
                        }
                    ],
                    "createdAt": "2026-12-23T21:18:17.000Z"
                }"#
                .to_owned(),
            })
        }

        fn put_bytes(
            &self,
            _url: &str,
            _content_type: &str,
            _body: &[u8],
        ) -> Result<HttpResponse, ClientError> {
            Ok(HttpResponse {
                status: 200,
                body: String::new(),
            })
        }
    }

    fn make_client() -> BugSmasherClient {
        BugSmasherClient::with_transport(
            BugSmasherConfig::new("http://127.0.0.1:9", "bsk_test_key"),
            Arc::new(StubSuccessTransport),
        )
        .unwrap()
    }

    #[test]
    fn widget_open_screenshot_and_async_submit_transitions() {
        let client = make_client();
        let mut widget = BugSmasherEguiWidget::default();
        assert!(!widget.is_open());
        assert_eq!(widget.banner(), &UploadBannerState::Idle);

        assert_eq!(widget.open(), WidgetAction::RequestScreenshot);
        assert!(widget.is_open());

        widget.set_screenshot_png(vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
        assert_eq!(widget.screenshot_size_bytes(), Some(8));

        // Submitting with empty title is ignored.
        assert_eq!(widget.trigger_submit(&client), WidgetAction::None);

        widget.set_title("Frame drop on zoom");
        widget.set_description("Dropped below 30 FPS.");
        widget.set_severity(BugSeverity::High);

        assert_eq!(widget.trigger_submit(&client), WidgetAction::Submitted);
        assert_eq!(widget.banner(), &UploadBannerState::Uploading);

        // Poll until background thread completes.
        let deadline = Instant::now() + Duration::from_secs(3);
        while widget.banner() == &UploadBannerState::Uploading && Instant::now() < deadline {
            widget.poll_upload();
            std::thread::sleep(Duration::from_millis(5));
        }

        assert_eq!(
            widget.banner(),
            &UploadBannerState::Succeeded {
                bug_id: "bug_egui_99".to_owned(),
            }
        );
        assert_eq!(widget.screenshot_size_bytes(), None);
    }

    #[test]
    fn widget_renders_headless_and_handles_f9_hotkey() {
        let client = make_client();
        let ctx = Context::default();
        let mut widget = BugSmasherEguiWidget::new(BugSmasherWidgetConfig {
            touch_friendly: true,
            ..BugSmasherWidgetConfig::default()
        });

        let mut raw_input = egui::RawInput::default();
        raw_input.events.push(egui::Event::Key {
            key: Key::F9,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });

        let mut frame_action = WidgetAction::None;
        let mut out1 = ctx.run_ui(raw_input, |ui| {
            frame_action = widget.show(ui.ctx(), &client);
        });
        out1.textures_delta.clear();
        assert_eq!(frame_action, WidgetAction::RequestScreenshot);
        assert!(widget.is_open());

        // Render a second frame with modal open and screenshot attached.
        widget.set_screenshot_png(vec![1u8; 2048]);
        let mut out2 = ctx.run_ui(egui::RawInput::default(), |ui| {
            let act = widget.show(ui.ctx(), &client);
            assert_eq!(act, WidgetAction::None);
        });
        out2.textures_delta.clear();
    }

    #[test]
    fn formats_byte_sizes_cleanly() {
        assert_eq!(format_byte_size(512), "512 B");
        assert_eq!(format_byte_size(2048), "2.0 KB");
        assert_eq!(format_byte_size(2 * 1024 * 1024), "2.0 MB");
    }

    #[test]
    fn android_profile_disables_f9_hotkey_and_hides_minidump_by_default() {
        let mut cfg = BugSmasherConfig::new("http://127.0.0.1:9", "bsk_android_test");
        cfg.platform = BugPlatform::Android;
        let client = BugSmasherClient::with_transport(cfg, Arc::new(StubSuccessTransport)).unwrap();
        let profile = client.host_profile();
        assert!(profile.touch_friendly);
        assert!(profile.has_capability(AppCapability::AndroidLogcat));
        assert!(!profile.has_capability(AppCapability::CrashMinidump));

        let ctx = Context::default();
        let mut widget = BugSmasherEguiWidget::default();
        let mut raw_input = egui::RawInput::default();
        raw_input.events.push(egui::Event::Key {
            key: Key::F9,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        let mut out = ctx.run_ui(raw_input, |ui| {
            let act = widget.show(ui.ctx(), &client);
            assert_eq!(act, WidgetAction::None);
        });
        out.textures_delta.clear();
        assert!(!widget.is_open());

        widget.set_priority(BugPriority::P1);
        assert_eq!(widget.priority(), BugPriority::P1);
        widget.set_severity(BugSeverity::Low);
        assert_eq!(widget.priority(), BugPriority::P4);
    }
}
