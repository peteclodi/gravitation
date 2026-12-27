//! Control panels, object roster, body inspector, relativity lab, spawn dock, and conservation HUD.

use egui::{Align2, Color32, RichText, Stroke, Vec2};
use gravitation_render_wgpu::{NativeQualityTier, RenderQualitySettings};
use gravitation_sim::gravitation_core::units::au_per_day_to_km_per_s;
use gravitation_sim::gravitation_core::{BodyKind, RelativityMode, ScenarioKind};
use gravitation_sim::{
    catalog_entry, dock_catalog, scenario_descriptor, scenario_descriptors, BodyCategory,
    ChallengeId, ChallengeSnapshot, GoldilocksZoneState, SimRuntime,
};

use crate::format::{
    classify_earth_climate, format_egui_units, format_scientific, format_sim_time,
};
use crate::theme::{ACCENT_ALERT, ACCENT_CYAN, ACCENT_GOLD, ACCENT_GREEN, TEXT_MUTED};
use crate::thumbnails::BodyThumbnailAtlas;

const TIME_WARP_PRESETS: [(&str, f64); 5] = [
    ("0.05d/s", 0.05),
    ("1d/s", 1.0),
    ("12d/s", 12.0),
    ("60d/s", 60.0),
    ("1 yr/s", 365.25),
];

const C_SCALE_PRESETS: [(&str, f64); 4] = [
    ("1.0c", 1.0),
    ("0.25c", 0.25),
    ("0.10c", 0.10),
    ("0.05c", 0.05),
];

/// Camera & control mode.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum FlightMode {
    Orbit,
    Spaceship,
}

/// New-body spawn interaction mode.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SpawnPlacementMode {
    AutoOrbit,
    FreeDrop,
    Slingshot,
}

/// Active tab inside the bottom Celestial Spawn Dock.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum CatalogTabFilter {
    StarsAndWorlds,
    CompactAndRelativistic,
}

/// Action emitted by the HUD for the native host app to execute cleanly.
#[derive(Debug, Clone)]
pub enum HudAction {
    LoadScenario(ScenarioKind),
    ResetScenario,
    TogglePause,
    SetDaysPerSecond(f64),
    ToggleFlightMode,
    SelectBody(Option<u64>),
    AutoZoomToBody(u64),
    FollowBody(Option<u64>),
    RemoveBody(u64),
    StartPlacement(BodyKind),
    SetPlacementMode(SpawnPlacementMode),
    SetRapidFirePlacement(bool),
    SetRelativityMode(RelativityMode),
    SetSpeedOfLightScale(f64),
    SetCollisionsEnabled(bool),
    SetRocheEnabled(bool),
    SetShowSpacetimeGrid(bool),
    SetShowOrbitTrails(bool),
    SetShowHabitableZone(bool),
    SetShowFloatingLabels(bool),
    SetInvertControls(bool),
    SetAudioMuted(bool),
    SetQualityTier(NativeQualityTier),
    SetRenderScale(f32),
    ResetAutoTunedSettings,
    ResetChallenges,
    ZeroBarycenterMomentum,
    SetCruiseSpeed(f64),
    SpaceshipBrake,
    RecenterOnCenterOfMass,
    SyncLiveSolarSystemDate,
    CheckForUpdates,
    InstallAvailableUpdate,
    OpenLogFolder,
    OpenBugReport,
}

/// Lifecycle state for the native cloud auto-updater.
#[derive(Debug, Clone, PartialEq)]
pub enum UpdatePhase {
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
        short_sha: String,
        built_at: String,
        size_label: String,
        can_auto_install: bool,
    },
    Downloading {
        version: String,
        progress: f32,
    },
    Installing {
        version: String,
    },
    Error(String),
}

/// UI metadata and live phase for in-app updates.
#[derive(Debug, Clone)]
pub struct UpdateHudState {
    pub current_version: String,
    pub current_short_sha: String,
    pub current_built_at: String,
    pub phase: UpdatePhase,
}

impl Default for UpdateHudState {
    fn default() -> Self {
        Self {
            current_version: "2.0.0".to_owned(),
            current_short_sha: "dev".to_owned(),
            current_built_at: String::new(),
            phase: UpdatePhase::Idle,
        }
    }
}

/// Formats an ISO-8601 UTC timestamp like `"2026-12-27T17:26:29.867Z"` as `"2026-12-27 17:26 UTC"`.
pub fn format_built_at_label(iso: &str) -> String {
    let trimmed = iso.trim();
    if trimmed.is_empty() {
        return "local dev".to_owned();
    }
    if let Some((date_part, rest)) = trimmed.split_once('T') {
        let time_short = if rest.len() >= 5 { &rest[..5] } else { rest };
        if date_part.len() == 10 && time_short.len() == 5 && time_short.contains(':') {
            return format!("{date_part} {time_short} UTC");
        }
    }
    trimmed.to_owned()
}

/// Live CPU/GPU timing & resource telemetry displayed in Relativity Lab.
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct PerfTelemetrySummary {
    pub sim_ms: f32,
    pub hud_ms: f32,
    pub render_ms: f32,
    pub present_ms: f32,
    pub substeps: usize,
    pub draw_calls: u32,
    pub gpu_particles: usize,
    pub cpu_particles: usize,
    pub hdr_width: u32,
    pub hdr_height: u32,
    pub compute_active: bool,
}

#[derive(Debug, Clone)]
pub struct ToastMessage {
    pub text: String,
    pub remaining_sec: f32,
}

/// Persistent UI state owned by `GravitationHud`.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct HudState {
    pub active_scenario: ScenarioKind,
    pub paused: bool,
    pub days_per_second: f64,
    pub flight_mode: FlightMode,
    pub placement_mode: SpawnPlacementMode,
    pub rapid_fire_placement: bool,
    pub pending_place_kind: Option<BodyKind>,
    pub selected_body_id: Option<u64>,
    pub followed_body_id: Option<u64>,
    pub relativity_mode: RelativityMode,
    pub speed_of_light_scale: f64,
    pub collisions_enabled: bool,
    pub roche_enabled: bool,
    pub invert_controls: bool,
    pub audio_muted: bool,
    pub show_relativity_lab: bool,
    pub show_challenges: bool,
    pub show_conservation_hud: bool,
    pub show_roster: bool,
    pub dock_tab: CatalogTabFilter,
    pub auto_downgraded: bool,
    pub toast: Option<ToastMessage>,
    pub update: UpdateHudState,
    pub perf_telemetry: PerfTelemetrySummary,
    pub bug_reporter_enabled: bool,
}

impl Default for HudState {
    fn default() -> Self {
        Self {
            active_scenario: ScenarioKind::OurSolarSystem,
            paused: false,
            days_per_second: 12.0,
            flight_mode: FlightMode::Orbit,
            placement_mode: SpawnPlacementMode::AutoOrbit,
            rapid_fire_placement: false,
            pending_place_kind: None,
            selected_body_id: None,
            followed_body_id: None,
            relativity_mode: RelativityMode::PostNewtonianFull,
            speed_of_light_scale: 1.0,
            collisions_enabled: true,
            roche_enabled: true,
            invert_controls: false,
            audio_muted: true,
            show_relativity_lab: false,
            show_challenges: false,
            show_conservation_hud: false,
            show_roster: true,
            dock_tab: CatalogTabFilter::StarsAndWorlds,
            auto_downgraded: false,
            toast: None,
            update: UpdateHudState::default(),
            perf_telemetry: PerfTelemetrySummary::default(),
            bug_reporter_enabled: false,
        }
    }
}

impl HudState {
    pub fn push_toast(&mut self, text: impl Into<String>, duration_sec: f32) {
        self.toast = Some(ToastMessage {
            text: text.into(),
            remaining_sec: duration_sec.max(1.0),
        });
    }

    pub fn tick_toast(&mut self, dt_sec: f32) {
        if let Some(toast) = &mut self.toast {
            toast.remaining_sec -= dt_sec.max(0.0);
            if toast.remaining_sec <= 0.0 {
                self.toast = None;
            }
        }
    }
}

pub fn draw_top_bar(
    ui: &mut egui::Ui,
    state: &mut HudState,
    runtime: &SimRuntime,
    quality: &RenderQualitySettings,
    challenges: &ChallengeSnapshot,
    fps: f32,
    actions: &mut Vec<HudAction>,
) {
    egui::Panel::top("gravitation_top_bar").show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("GRAVITATION").color(ACCENT_CYAN).strong());

            let current_title = scenario_descriptor(state.active_scenario).title;
            egui::ComboBox::from_id_salt("scenario_combo")
                .selected_text(current_title)
                .width(162.0)
                .show_ui(ui, |ui| {
                    for desc in scenario_descriptors() {
                        if ui
                            .selectable_label(state.active_scenario == desc.kind, desc.title)
                            .clicked()
                        {
                            state.active_scenario = desc.kind;
                            state.days_per_second = desc.default_time_warp_days_per_sec;
                            state.relativity_mode = desc.default_relativity_mode;
                            state.speed_of_light_scale = desc.default_c_scale;
                            actions.push(HudAction::LoadScenario(desc.kind));
                        }
                    }
                });

            if ui.button("Reset").clicked() {
                actions.push(HudAction::ResetScenario);
            }

            if ui
                .button("Recenter (R)")
                .on_hover_text(
                    "Recenter camera on the gravitational center of mass of all objects (R / Home)",
                )
                .clicked()
            {
                actions.push(HudAction::RecenterOnCenterOfMass);
            }

            let play_label = if state.paused { "Play" } else { "Pause" };
            if ui.button(play_label).clicked() {
                state.paused = !state.paused;
                actions.push(HudAction::TogglePause);
            }

            for (label, warp) in TIME_WARP_PRESETS {
                let active = (state.days_per_second - warp).abs() < 1e-3;
                if ui.selectable_label(active, label).clicked() {
                    state.days_per_second = warp;
                    actions.push(HudAction::SetDaysPerSecond(warp));
                }
            }

            ui.separator();

            let ship_active = state.flight_mode == FlightMode::Spaceship;
            let ship_btn = ui.selectable_label(
                ship_active,
                if ship_active {
                    "Orbit Cam"
                } else {
                    "Spaceship"
                },
            );
            if ship_btn.clicked() {
                state.flight_mode = if ship_active {
                    FlightMode::Orbit
                } else {
                    FlightMode::Spaceship
                };
                actions.push(HudAction::ToggleFlightMode);
            }

            if ui
                .selectable_label(
                    state.show_roster,
                    format!("Objects ({})", runtime.body_count()),
                )
                .clicked()
            {
                state.show_roster = !state.show_roster;
            }
            if ui
                .selectable_label(state.show_relativity_lab, "Lab")
                .on_hover_text("Relativity Lab & Settings")
                .clicked()
            {
                state.show_relativity_lab = !state.show_relativity_lab;
            }
            if ui
                .selectable_label(
                    state.show_challenges,
                    format!("Challenges ({}/5)", challenges.completed_count),
                )
                .clicked()
            {
                state.show_challenges = !state.show_challenges;
            }
            if ui
                .selectable_label(state.show_conservation_hud, "Laws")
                .on_hover_text("Conservation Laws HUD")
                .clicked()
            {
                state.show_conservation_hud = !state.show_conservation_hud;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let fps_col = if fps >= 50.0 {
                    ACCENT_GREEN
                } else if fps >= 30.0 {
                    ACCENT_GOLD
                } else {
                    ACCENT_ALERT
                };
                ui.label(
                    RichText::new(format!("{fps:.0} FPS • {}", quality.tier.label()))
                        .color(fps_col)
                        .monospace()
                        .small(),
                );
                ui.label(
                    RichText::new(format_sim_time(runtime.time_days()))
                        .color(TEXT_MUTED)
                        .monospace()
                        .small(),
                );
                let built_label = format_built_at_label(&state.update.current_built_at);
                let version_pill = if state.update.current_built_at.trim().is_empty() {
                    format!(
                        "v{} ({})",
                        state.update.current_version, state.update.current_short_sha
                    )
                } else {
                    format!("v{} · {}", state.update.current_version, built_label)
                };
                let version_tip = format!(
                    "Gravitation v{} ({})\nBuilt: {}",
                    state.update.current_version, state.update.current_short_sha, built_label
                );
                ui.label(
                    RichText::new(version_pill)
                        .color(TEXT_MUTED)
                        .monospace()
                        .small(),
                )
                .on_hover_text(version_tip);
                match &state.update.phase {
                    UpdatePhase::Available {
                        version,
                        short_sha,
                        built_at,
                        size_label,
                        can_auto_install,
                    } => {
                        let avail_built = format_built_at_label(built_at);
                        let tip = if *can_auto_install {
                            format!(
                                "Update to v{version} ({short_sha}, {size_label})\nBuilt: {avail_built}\nSHA-256 verified in-app install & relaunch"
                            )
                        } else {
                            format!(
                                "New build v{version} ({short_sha}, {size_label})\nBuilt: {avail_built}\nAvailable on the downloads page"
                            )
                        };
                        let btn = egui::Button::new(
                            RichText::new(format!("Update v{version}"))
                                .color(ACCENT_GREEN)
                                .strong()
                                .small(),
                        )
                        .stroke(Stroke::new(1.2, ACCENT_GREEN.gamma_multiply(0.8)));
                        if ui.add(btn).on_hover_text(tip).clicked() {
                            actions.push(HudAction::InstallAvailableUpdate);
                        }
                    }
                    UpdatePhase::Downloading { version, progress } => {
                        let pct = (progress.clamp(0.0, 1.0) * 100.0).round();
                        ui.label(
                            RichText::new(format!("Updating v{version} ({pct:.0}%)"))
                                .color(ACCENT_CYAN)
                                .monospace()
                                .small(),
                        );
                    }
                    UpdatePhase::Installing { version } => {
                        ui.label(
                            RichText::new(format!("Installing v{version}…"))
                                .color(ACCENT_GREEN)
                                .monospace()
                                .small(),
                        );
                    }
                    UpdatePhase::Idle | UpdatePhase::UpToDate | UpdatePhase::Error(_) => {
                        if ui
                            .small_button("Updates")
                            .on_hover_text("Check cloud for newer app releases")
                            .clicked()
                        {
                            actions.push(HudAction::CheckForUpdates);
                        }
                    }
                    UpdatePhase::Checking => {
                        ui.label(RichText::new("Checking…").color(ACCENT_CYAN).small());
                    }
                }
            });
        });
    });
}

pub fn draw_object_roster(
    ui: &mut egui::Ui,
    state: &mut HudState,
    runtime: &SimRuntime,
    actions: &mut Vec<HudAction>,
) {
    if !state.show_roster {
        return;
    }
    egui::Panel::left("object_roster_panel")
        .resizable(true)
        .default_size(228.0)
        .min_size(180.0)
        .max_size(320.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("OBJECTS").color(ACCENT_CYAN).small().strong());
                ui.label(
                    RichText::new(format!("({})", runtime.body_count()))
                        .color(TEXT_MUTED)
                        .small(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("Today (JPL)")
                        .on_hover_text(
                            "Sync Our Solar System planets & major moons to today's real NASA JPL ephemeris positions",
                        )
                        .clicked()
                    {
                        actions.push(HudAction::SyncLiveSolarSystemDate);
                    }
                });
            });
            ui.separator();

            egui::ScrollArea::vertical().show(ui, |ui| {
                for body in runtime.bodies() {
                    let entry = catalog_entry(body.kind);
                    let accent = rgb_to_color32(entry.accent_rgb);
                    let selected = state.selected_body_id == Some(body.id);

                    ui.horizontal(|ui| {
                        let (dot_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot_rect.center(), 4.5, accent);

                        let label_resp = ui.selectable_label(selected, &body.name);
                        if label_resp.clicked() {
                            state.selected_body_id = Some(body.id);
                            state.followed_body_id = Some(body.id);
                            actions.push(HudAction::SelectBody(Some(body.id)));
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("1M km").clicked() {
                                state.selected_body_id = Some(body.id);
                                actions.push(HudAction::AutoZoomToBody(body.id));
                            }
                        });
                    });
                    ui.label(
                        RichText::new(format!("   {}", format_egui_units(entry.mass_label)))
                            .color(TEXT_MUTED)
                            .small(),
                    );
                }
            });
        });
}

pub fn draw_right_panels(
    ui: &mut egui::Ui,
    state: &mut HudState,
    runtime: &SimRuntime,
    quality: &RenderQualitySettings,
    actions: &mut Vec<HudAction>,
) {
    let has_selection = state
        .selected_body_id
        .is_some_and(|id| runtime.bodies().iter().any(|b| b.id == id));
    if !has_selection && !state.show_relativity_lab {
        return;
    }

    egui::Panel::right("right_inspector_lab_panel")
        .resizable(true)
        .default_size(278.0)
        .min_size(220.0)
        .max_size(360.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                if let Some(sel_id) = state.selected_body_id {
                    if let Some(body) = runtime.bodies().iter().find(|b| b.id == sel_id) {
                        let entry = catalog_entry(body.kind);
                        ui.label(
                            RichText::new("INSPECTOR")
                                .color(ACCENT_CYAN)
                                .small()
                                .strong(),
                        );
                        ui.label(RichText::new(&body.name).strong());
                        ui.label(
                            RichText::new(format!(
                                "{} • {}",
                                format_egui_units(entry.mass_label),
                                format_egui_units(entry.radius_label)
                            ))
                            .color(TEXT_MUTED)
                            .small(),
                        );

                        let speed_kms = au_per_day_to_km_per_s(body.velocity.norm());
                        ui.label(format!("Speed: {speed_kms:.2} km/s"));
                        ui.label(format!("Temp: {:.0} K", body.effective_temp_k));

                        if body.kind == BodyKind::Earth {
                            let (climate_label, climate_col) =
                                classify_earth_climate(body.effective_temp_k);
                            ui.label(RichText::new(climate_label).color(climate_col).small());
                        }

                        ui.label(
                            RichText::new(format!("dτ/dt: {:.8}", body.proper_time_rate))
                                .monospace()
                                .small(),
                        );
                        let drift_days = body.proper_time - runtime.time_days();
                        ui.label(
                            RichText::new(format!("Clock Δ: {drift_days:.4e} d"))
                                .color(TEXT_MUTED)
                                .monospace()
                                .small(),
                        );

                        ui.horizontal_wrapped(|ui| {
                            if ui.small_button("1M km Zoom").clicked() {
                                actions.push(HudAction::AutoZoomToBody(body.id));
                            }
                            let is_following = state.followed_body_id == Some(body.id);
                            if ui
                                .selectable_label(
                                    is_following,
                                    if is_following { "Unfollow" } else { "Follow" },
                                )
                                .clicked()
                            {
                                let next = if is_following { None } else { Some(body.id) };
                                state.followed_body_id = next;
                                actions.push(HudAction::FollowBody(next));
                            }
                            if ui.small_button("Remove").clicked() {
                                state.selected_body_id = None;
                                actions.push(HudAction::RemoveBody(body.id));
                            }
                        });
                        ui.separator();
                    }
                }

                if state.show_relativity_lab {
                    draw_relativity_lab_contents(ui, state, runtime, quality, actions);
                }
            });
        });
}

fn draw_relativity_lab_contents(
    ui: &mut egui::Ui,
    state: &mut HudState,
    runtime: &SimRuntime,
    quality: &RenderQualitySettings,
    actions: &mut Vec<HudAction>,
) {
    ui.label(
        RichText::new("RELATIVITY LAB & SETTINGS")
            .color(ACCENT_CYAN)
            .small()
            .strong(),
    );

    ui.label(RichText::new("Gravity Model").color(TEXT_MUTED).small());
    ui.horizontal_wrapped(|ui| {
        let modes = [
            (RelativityMode::NewtonianOnly, "Newtonian"),
            (RelativityMode::PostNewtonian1PN, "1PN"),
            (RelativityMode::PostNewtonianFull, "1PN + 2.5PN GW"),
        ];
        for (mode, label) in modes {
            if ui
                .selectable_label(state.relativity_mode == mode, label)
                .clicked()
            {
                state.relativity_mode = mode;
                actions.push(HudAction::SetRelativityMode(mode));
            }
        }
    });

    ui.label(
        RichText::new("Speed of Light Scale")
            .color(TEXT_MUTED)
            .small(),
    );
    let mut c_scale = state.speed_of_light_scale;
    if ui
        .add(
            egui::Slider::new(&mut c_scale, 0.02..=1.0)
                .logarithmic(true)
                .suffix(" c"),
        )
        .changed()
    {
        state.speed_of_light_scale = c_scale;
        actions.push(HudAction::SetSpeedOfLightScale(c_scale));
    }
    ui.horizontal_wrapped(|ui| {
        for (label, scale) in C_SCALE_PRESETS {
            let active = (state.speed_of_light_scale - scale).abs() < 1e-3;
            if ui.selectable_label(active, label).clicked() {
                state.speed_of_light_scale = scale;
                actions.push(HudAction::SetSpeedOfLightScale(scale));
            }
        }
    });

    let diag = runtime.diagnostics_f64();
    ui.label(
        RichText::new(format!(
            "GW Strain: h+ {}  h× {}",
            format_scientific(diag[15]),
            format_scientific(diag[16])
        ))
        .monospace()
        .small(),
    );

    ui.separator();

    let mut collisions = state.collisions_enabled;
    if ui
        .checkbox(&mut collisions, "Collisions & Mergers")
        .changed()
    {
        state.collisions_enabled = collisions;
        actions.push(HudAction::SetCollisionsEnabled(collisions));
    }

    let mut roche = state.roche_enabled;
    if ui.checkbox(&mut roche, "Roche Tidal Disruption").changed() {
        state.roche_enabled = roche;
        actions.push(HudAction::SetRocheEnabled(roche));
    }

    let mut grid = quality.show_spacetime_grid;
    if ui.checkbox(&mut grid, "Spacetime Curvature Grid").changed() {
        actions.push(HudAction::SetShowSpacetimeGrid(grid));
    }

    let mut trails = quality.show_orbit_trails;
    if ui.checkbox(&mut trails, "Orbit Trails").changed() {
        actions.push(HudAction::SetShowOrbitTrails(trails));
    }

    let mut hz = quality.show_habitable_zone;
    if ui.checkbox(&mut hz, "Habitable Zone Rings (H)").changed() {
        actions.push(HudAction::SetShowHabitableZone(hz));
    }

    let mut labels = quality.show_floating_labels;
    if ui.checkbox(&mut labels, "Floating Labels (T)").changed() {
        actions.push(HudAction::SetShowFloatingLabels(labels));
    }

    let mut invert = state.invert_controls;
    if ui.checkbox(&mut invert, "Invert Y Controls").changed() {
        state.invert_controls = invert;
        actions.push(HudAction::SetInvertControls(invert));
    }

    let mut muted = state.audio_muted;
    if ui.checkbox(&mut muted, "Mute Cosmic Audio").changed() {
        state.audio_muted = muted;
        actions.push(HudAction::SetAudioMuted(muted));
    }

    ui.separator();
    ui.label(
        RichText::new("Native Quality Tier")
            .color(TEXT_MUTED)
            .small(),
    );
    ui.horizontal_wrapped(|ui| {
        for tier in [
            NativeQualityTier::Balanced,
            NativeQualityTier::High,
            NativeQualityTier::Ultra,
        ] {
            if ui
                .selectable_label(quality.tier == tier, format!("{tier:?}"))
                .clicked()
            {
                actions.push(HudAction::SetQualityTier(tier));
            }
        }
    });

    let mut render_scale_pct = (quality.render_scale.clamp(0.5, 1.0) * 100.0).round();
    ui.horizontal(|ui| {
        ui.label(RichText::new("3D Render Scale").color(TEXT_MUTED).small());
        let resp = ui.add(
            egui::Slider::new(&mut render_scale_pct, 50.0..=100.0)
                .step_by(5.0)
                .suffix("%"),
        );
        if resp.changed() {
            actions.push(HudAction::SetRenderScale(render_scale_pct / 100.0));
        }
    });

    let perf = state.perf_telemetry;
    ui.add_space(2.0);
    ui.label(
        RichText::new("LIVE PERFORMANCE")
            .color(ACCENT_CYAN)
            .small()
            .strong(),
    );
    ui.label(
        RichText::new(format!(
            "Sim {:.2}ms (sub {}) • HUD {:.2}ms",
            perf.sim_ms, perf.substeps, perf.hud_ms
        ))
        .color(TEXT_MUTED)
        .monospace()
        .small(),
    );
    ui.label(
        RichText::new(format!(
            "Enc {:.2}ms • Pres {:.2}ms",
            perf.render_ms, perf.present_ms
        ))
        .color(TEXT_MUTED)
        .monospace()
        .small(),
    );
    ui.label(
        RichText::new(format!(
            "HDR {}×{} • {} draws",
            perf.hdr_width, perf.hdr_height, perf.draw_calls
        ))
        .color(TEXT_MUTED)
        .monospace()
        .small(),
    );
    let mode_tag = if perf.compute_active {
        " (WGSL Compute)"
    } else {
        ""
    };
    ui.label(
        RichText::new(format!(
            "Particles: {} GPU / {} CPU{mode_tag}",
            perf.gpu_particles, perf.cpu_particles
        ))
        .color(TEXT_MUTED)
        .monospace()
        .small(),
    );
    ui.horizontal(|ui| {
        if ui.small_button("Open Log Folder").clicked() {
            actions.push(HudAction::OpenLogFolder);
        }
        if state.bug_reporter_enabled && ui.small_button("Report Bug (F9)").clicked() {
            actions.push(HudAction::OpenBugReport);
        }
    });

    if state.auto_downgraded {
        ui.label(
            RichText::new("Auto-tuned to hold ≥ 30 FPS")
                .color(ACCENT_GOLD)
                .small(),
        );
    }
    if ui.button("Reset Auto-Tuned Settings").clicked() {
        state.auto_downgraded = false;
        actions.push(HudAction::ResetAutoTunedSettings);
    }

    ui.separator();
    ui.label(
        RichText::new("APP UPDATES")
            .color(ACCENT_CYAN)
            .small()
            .strong(),
    );
    ui.label(
        RichText::new(format!(
            "Current: v{} ({})",
            state.update.current_version, state.update.current_short_sha
        ))
        .color(TEXT_MUTED)
        .monospace()
        .small(),
    );
    ui.label(
        RichText::new(format!(
            "Built: {}",
            format_built_at_label(&state.update.current_built_at)
        ))
        .color(TEXT_MUTED)
        .monospace()
        .small(),
    );

    let mut check_enabled = true;
    let mut install_label: Option<&'static str> = None;
    match &state.update.phase {
        UpdatePhase::Idle => {}
        UpdatePhase::Checking => {
            check_enabled = false;
            ui.label(RichText::new("Checking cloud…").color(ACCENT_CYAN).small());
        }
        UpdatePhase::UpToDate => {
            ui.label(RichText::new("Up to date").color(ACCENT_GREEN).small());
        }
        UpdatePhase::Available {
            version,
            short_sha,
            built_at,
            size_label,
            can_auto_install,
        } => {
            let ready_text = if built_at.trim().is_empty() {
                format!("v{version} ({short_sha}, {size_label}) ready")
            } else {
                format!(
                    "v{version} ({short_sha}, {size_label}) · Built {}",
                    format_built_at_label(built_at)
                )
            };
            ui.label(RichText::new(ready_text).color(ACCENT_GREEN).small());
            install_label = Some(if *can_auto_install {
                "Install & Relaunch"
            } else {
                "Open Downloads"
            });
        }
        UpdatePhase::Downloading { progress, .. } => {
            check_enabled = false;
            let pct = (progress.clamp(0.0, 1.0) * 100.0).round();
            ui.label(
                RichText::new(format!("Downloading {pct:.0}%"))
                    .color(ACCENT_CYAN)
                    .small(),
            );
        }
        UpdatePhase::Installing { .. } => {
            check_enabled = false;
            ui.label(
                RichText::new("Installing & relaunching…")
                    .color(ACCENT_GREEN)
                    .small(),
            );
        }
        UpdatePhase::Error(msg) => {
            ui.label(RichText::new(msg).color(ACCENT_ALERT).small());
        }
    }

    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(check_enabled, egui::Button::new("Check for Updates"))
            .clicked()
        {
            actions.push(HudAction::CheckForUpdates);
        }
        if let Some(label) = install_label {
            if ui.button(label).clicked() {
                actions.push(HudAction::InstallAvailableUpdate);
            }
        }
    });
}

pub fn draw_celestial_dock(
    ui: &mut egui::Ui,
    state: &mut HudState,
    thumbnails: &BodyThumbnailAtlas,
    actions: &mut Vec<HudAction>,
) {
    // Keep the viewport clear for the 1st-person cockpit while flying.
    if state.flight_mode == FlightMode::Spaceship {
        return;
    }

    egui::Panel::bottom("celestial_spawn_dock").show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut state.dock_tab,
                CatalogTabFilter::StarsAndWorlds,
                "Stars & Worlds",
            );
            ui.selectable_value(
                &mut state.dock_tab,
                CatalogTabFilter::CompactAndRelativistic,
                "Compact & Relativistic",
            );

            ui.separator();
            if ui
                .selectable_label(
                    state.placement_mode == SpawnPlacementMode::AutoOrbit,
                    "Auto-Orbit",
                )
                .clicked()
            {
                state.placement_mode = SpawnPlacementMode::AutoOrbit;
                actions.push(HudAction::SetPlacementMode(SpawnPlacementMode::AutoOrbit));
            }
            if ui
                .selectable_label(state.placement_mode == SpawnPlacementMode::FreeDrop, "Drop")
                .clicked()
            {
                state.placement_mode = SpawnPlacementMode::FreeDrop;
                actions.push(HudAction::SetPlacementMode(SpawnPlacementMode::FreeDrop));
            }
            if ui
                .selectable_label(
                    state.placement_mode == SpawnPlacementMode::Slingshot,
                    "Slingshot",
                )
                .clicked()
            {
                state.placement_mode = SpawnPlacementMode::Slingshot;
                actions.push(HudAction::SetPlacementMode(SpawnPlacementMode::Slingshot));
            }
            if ui
                .selectable_label(state.rapid_fire_placement, "Rapid-Fire")
                .clicked()
            {
                state.rapid_fire_placement = !state.rapid_fire_placement;
                actions.push(HudAction::SetRapidFirePlacement(state.rapid_fire_placement));
            }
        });

        ui.horizontal_wrapped(|ui| {
            for entry in dock_catalog() {
                let in_tab = match state.dock_tab {
                    CatalogTabFilter::StarsAndWorlds => entry.dock_primary,
                    CatalogTabFilter::CompactAndRelativistic => {
                        !entry.dock_primary
                            || matches!(
                                entry.category,
                                BodyCategory::CompactRemnant | BodyCategory::Probe
                            )
                    }
                };
                if !in_tab {
                    continue;
                }
                let active = state.pending_place_kind == Some(entry.kind);
                let accent = rgb_to_color32(entry.accent_rgb);
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(108.0, 48.0), egui::Sense::click());
                let fill = if active {
                    Color32::from_rgba_unmultiplied(16, 46, 70, 240)
                } else if resp.hovered() {
                    Color32::from_rgba_unmultiplied(24, 38, 62, 238)
                } else {
                    Color32::from_rgba_unmultiplied(12, 20, 38, 226)
                };
                let stroke = Stroke::new(
                    if active {
                        1.8
                    } else if resp.hovered() {
                        1.3
                    } else {
                        1.0
                    },
                    if active {
                        ACCENT_CYAN
                    } else {
                        accent.gamma_multiply(if resp.hovered() { 0.85 } else { 0.55 })
                    },
                );
                ui.painter().rect(
                    rect,
                    egui::CornerRadius::same(8),
                    fill,
                    stroke,
                    egui::StrokeKind::Inside,
                );

                let thumb_size = 34.0;
                let thumb_rect = egui::Rect::from_center_size(
                    egui::pos2(rect.left() + 23.0, rect.center().y),
                    Vec2::splat(thumb_size),
                );
                if let Some(tex_id) = thumbnails.texture_id(entry.kind) {
                    ui.painter().image(
                        tex_id,
                        thumb_rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    ui.painter()
                        .circle_filled(thumb_rect.center(), 10.0, accent);
                }

                let text_x = rect.left() + 45.0;
                let name_galley = ui.painter().layout_no_wrap(
                    entry.short_name.to_owned(),
                    egui::FontId::proportional(12.0),
                    if active { Color32::WHITE } else { accent },
                );
                let mass_galley = ui.painter().layout_no_wrap(
                    format_egui_units(entry.mass_label),
                    egui::FontId::monospace(9.5),
                    TEXT_MUTED,
                );
                ui.painter().galley(
                    egui::pos2(text_x, rect.center().y - 13.0),
                    name_galley,
                    Color32::WHITE,
                );
                ui.painter().galley(
                    egui::pos2(text_x, rect.center().y + 2.0),
                    mass_galley,
                    TEXT_MUTED,
                );

                if resp.on_hover_text(entry.fact_card).clicked() {
                    state.pending_place_kind = if active { None } else { Some(entry.kind) };
                    actions.push(HudAction::StartPlacement(entry.kind));
                }
            }
        });
    });
}

pub fn draw_conservation_hud(
    ctx: &egui::Context,
    state: &HudState,
    runtime: &SimRuntime,
    actions: &mut Vec<HudAction>,
) {
    if !state.show_conservation_hud {
        return;
    }
    let diag = runtime.diagnostics_f64();
    let p_mag = (diag[4] * diag[4] + diag[5] * diag[5] + diag[6] * diag[6]).sqrt();
    let l_mag = (diag[7] * diag[7] + diag[8] * diag[8] + diag[9] * diag[9]).sqrt();

    egui::Area::new(egui::Id::unique("conservation_hud"))
        .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-16.0, -102.0))
        .show(ctx, |ui| {
            egui::Frame::window(ui.style()).show(ui, |ui| {
                ui.label(
                    RichText::new("CONSERVATION LAWS")
                        .color(ACCENT_CYAN)
                        .small()
                        .strong(),
                );
                ui.label(
                    RichText::new(format!("ΔE/E₀: {}", format_scientific(diag[14])))
                        .monospace()
                        .small(),
                );
                ui.label(
                    RichText::new(format!("|P|: {}", format_scientific(p_mag)))
                        .monospace()
                        .small(),
                );
                ui.label(
                    RichText::new(format!("|L|: {}", format_scientific(l_mag)))
                        .monospace()
                        .small(),
                );
                if ui.small_button("Zero Barycenter").clicked() {
                    actions.push(HudAction::ZeroBarycenterMomentum);
                }
            });
        });
}

pub fn draw_challenges_window(
    ctx: &egui::Context,
    state: &mut HudState,
    snapshot: &ChallengeSnapshot,
    actions: &mut Vec<HudAction>,
) {
    if !state.show_challenges {
        return;
    }
    let mut open = state.show_challenges;
    egui::Window::new("Cosmic Challenges")
        .open(&mut open)
        .resizable(false)
        .default_width(320.0)
        .anchor(Align2::RIGHT_TOP, Vec2::new(-16.0, 52.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} / 5 Completed", snapshot.completed_count))
                        .color(ACCENT_GREEN)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Reset Progress").clicked() {
                        actions.push(HudAction::ResetChallenges);
                    }
                });
            });
            ui.separator();

            for status in &snapshot.statuses {
                let border_col = if status.completed {
                    ACCENT_GREEN.gamma_multiply(0.75)
                } else {
                    Color32::from_rgba_unmultiplied(120, 175, 240, 72)
                };
                egui::Frame::group(ui.style())
                    .stroke(Stroke::new(1.0, border_col))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let icon = if status.completed { "✓" } else { "○" };
                            let icon_col = if status.completed {
                                ACCENT_GREEN
                            } else {
                                TEXT_MUTED
                            };
                            ui.label(RichText::new(icon).color(icon_col).strong());
                            ui.label(RichText::new(status.id.title()).strong());
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(&status.status_text)
                                            .color(if status.completed {
                                                ACCENT_GREEN
                                            } else {
                                                ACCENT_CYAN
                                            })
                                            .monospace()
                                            .small(),
                                    );
                                },
                            );
                        });
                        ui.label(
                            RichText::new(status.id.description())
                                .color(TEXT_MUTED)
                                .small(),
                        );

                        if status.id == ChallengeId::GoldilocksArchitect {
                            ui.horizontal(|ui| {
                                let (cold_col, right_col, hot_col) = match snapshot.goldilocks_state
                                {
                                    GoldilocksZoneState::TooCold => {
                                        (Color32::from_rgb(92, 200, 255), TEXT_MUTED, TEXT_MUTED)
                                    }
                                    GoldilocksZoneState::JustRight => {
                                        (TEXT_MUTED, ACCENT_GREEN, TEXT_MUTED)
                                    }
                                    GoldilocksZoneState::TooHot => {
                                        (TEXT_MUTED, TEXT_MUTED, Color32::from_rgb(255, 107, 74))
                                    }
                                    GoldilocksZoneState::None => {
                                        (TEXT_MUTED, TEXT_MUTED, TEXT_MUTED)
                                    }
                                };
                                ui.label(RichText::new("Too Cold").color(cold_col).small());
                                ui.label(RichText::new("•").color(TEXT_MUTED).small());
                                ui.label(RichText::new("Just Right").color(right_col).small());
                                ui.label(RichText::new("•").color(TEXT_MUTED).small());
                                ui.label(RichText::new("Too Hot").color(hot_col).small());
                            });
                            let temp_text = snapshot.earth_temp_k.map_or_else(
                                || "Add an Earth to measure climate".to_owned(),
                                |k| format!("Earth: {k:.0} K (target 273–373 K)"),
                            );
                            ui.label(
                                RichText::new(temp_text)
                                    .color(TEXT_MUTED)
                                    .monospace()
                                    .small(),
                            );
                        }

                        ui.add(
                            egui::ProgressBar::new(status.progress.clamp(0.0, 1.0))
                                .desired_height(6.0),
                        );
                    });
                ui.add_space(4.0);
            }
        });
    state.show_challenges = open;
}

pub fn draw_toast(ctx: &egui::Context, state: &HudState) {
    if let Some(toast) = &state.toast {
        egui::Area::new(egui::Id::unique("gravitation_toast"))
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 56.0))
            .show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .stroke(Stroke::new(1.2, ACCENT_GOLD))
                    .show(ui, |ui| {
                        ui.label(RichText::new(&toast.text).color(ACCENT_GOLD).strong());
                    });
            });
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn rgb_to_color32(rgb: [f32; 3]) -> Color32 {
    Color32::from_rgb(
        (rgb[0].clamp(0.0, 1.0) * 255.0) as u8,
        (rgb[1].clamp(0.0, 1.0) * 255.0) as u8,
        (rgb[2].clamp(0.0, 1.0) * 255.0) as u8,
    )
}
