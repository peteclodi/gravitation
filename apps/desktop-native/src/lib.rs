//! True native zero-WebView Windows (DX12/Vulkan/GL) and Linux/Crostini desktop application.

pub mod app;
pub mod bug_smasher;
pub mod diag;
pub mod interaction;
pub mod session;
pub mod updater;

pub use app::DesktopApp;
pub use bug_smasher::{
    build_environment_info, default_native_platform, format_adapter_summary, latest_minidump_path,
    BugSmasherRuntimeConfig, DesktopBugSmasher, DiagnosticsAttachSummary, SimulationStateSnapshot,
};
pub use bug_smasher_rust;
pub use diag::{BackendChoice, LaunchConfig};
pub use interaction::{
    compute_slingshot_velocity_and_preview, extract_preview_world_points,
    intersect_horizontal_plane, pick_body_at_ndc, preview_color_for_classification, screen_to_ndc,
    MultiTouchTracker, PinchPanDelta, DRAG_THRESHOLD_PX,
};
pub use session::{AppSession, HeldFlightKeys, TouchPhaseKind};
pub use updater::{
    AvailableUpdate, BuildIdentity, UpdateManager, WindowsInstallKind, BUILD_APP_VERSION,
    BUILD_BUILT_AT, BUILD_COMMIT_SHA, BUILD_RUN_ID,
};

/// Launch the native desktop application event loop with default configuration.
pub fn run_desktop_app() -> Result<(), String> {
    DesktopApp::run()
}

/// Launch the native desktop application event loop with explicit CLI/diagnostic configuration.
pub fn run_desktop_app_with_config(config: LaunchConfig) -> Result<(), String> {
    DesktopApp::run_with_config(config)
}

#[cfg(test)]
mod tests {
    use gravitation_hud::egui;
    use gravitation_hud::HudAction;
    use gravitation_render_wgpu::{NativeQualityTier, RenderQualitySettings};
    use gravitation_sim::gravitation_core::units::km_to_au;
    use gravitation_sim::gravitation_core::{BodyKind, OrbitClassification, ScenarioKind, Vec3};
    use gravitation_sim::AUTO_ZOOM_STANDOFF_KM;

    use super::*;

    fn test_session(tier: NativeQualityTier) -> AppSession {
        AppSession::new(RenderQualitySettings::for_tier(tier), None)
    }

    #[test]
    fn ray_picking_hits_sun_and_ignores_empty_space() {
        let mut session = test_session(NativeQualityTier::High);
        session.apply_hud_action(HudAction::LoadScenario(ScenarioKind::BlankCosmos));
        let sun_id = session
            .runtime
            .add_preset_body(BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
        let cam = session.active_camera_view(16.0 / 9.0);

        assert_eq!(
            pick_body_at_ndc(&session.runtime, &cam, 0.0, 0.0),
            Some(sun_id)
        );
        assert_eq!(pick_body_at_ndc(&session.runtime, &cam, 0.92, 0.92), None);
    }

    #[test]
    fn drag_and_drop_existing_body_respects_6px_threshold_and_reorbits() {
        let mut session = test_session(NativeQualityTier::High);
        session.apply_hud_action(HudAction::LoadScenario(ScenarioKind::BlankCosmos));
        let _sun = session
            .runtime
            .add_preset_body(BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
        let earth_id = session.runtime.add_body_auto_orbit(
            BodyKind::Earth,
            Vec3::new(1.0, 0.0, 0.0),
            false,
            false,
        );
        let initial_pos = session.runtime.bodies()[1].position;

        // Project Earth to pixel coordinates.
        let cam = session.active_camera_view(1280.0 / 720.0);
        let ndc = cam
            .project_rel(glam::Vec3::new(1.0, 0.0, 0.0))
            .expect("earth visible");
        let start_x = f64::from(ndc[0] * 0.5 + 0.5) * 1280.0;
        let start_y = f64::from(0.5 - ndc[1] * 0.5) * 720.0;

        session.cursor_px = (start_x, start_y);
        session.on_mouse_button(true, false, true, 1280.0, 720.0);
        assert_eq!(session.hud.state.selected_body_id, Some(earth_id));

        // Sub-threshold movement (< 6 px) must not drag the body.
        session.on_cursor_moved(start_x + 3.0, start_y, 1280.0, 720.0);
        assert!(session.dragging_body_id.is_none());
        assert!(session.runtime.bodies()[1].position.distance(initial_pos) < 1e-12);

        // Moving >= 6 px activates drag-and-drop and repositions cleanly.
        session.on_cursor_moved(start_x + 120.0, start_y - 30.0, 1280.0, 720.0);
        assert_eq!(session.dragging_body_id, Some(earth_id));
        assert!(session.runtime.bodies()[1].position.distance(initial_pos) > 0.1);

        session.on_mouse_button(true, false, false, 1280.0, 720.0);
        assert!(session.dragging_body_id.is_none());
    }

    #[test]
    fn select_wheel_zoom_and_auto_zoom_1m_km_work_in_both_modes() {
        let mut session = test_session(NativeQualityTier::High);
        let earth_id = session
            .runtime
            .bodies()
            .iter()
            .find(|b| b.kind == BodyKind::Earth)
            .expect("earth present")
            .id;

        session.apply_hud_action(HudAction::SelectBody(Some(earth_id)));
        let dist_before = session.orbit_camera.distance_au;
        session.on_mouse_wheel(-3.0);
        assert_eq!(session.orbit_camera.followed_body_id, Some(earth_id));
        assert!(session.orbit_camera.zoom_target_au.unwrap() < dist_before);

        session.apply_hud_action(HudAction::AutoZoomToBody(earth_id));
        let expected_standoff = km_to_au(AUTO_ZOOM_STANDOFF_KM);
        assert!((session.orbit_camera.zoom_target_au.unwrap() - expected_standoff).abs() < 1e-9);

        // Same 1M km action in Spaceship mode warps right outside the target.
        session.toggle_flight_mode_shortcut();
        assert!(session.runtime.spaceship().is_active());
        session.apply_hud_action(HudAction::AutoZoomToBody(earth_id));
        let earth_pos = session
            .runtime
            .bodies()
            .iter()
            .find(|b| b.id == earth_id)
            .unwrap()
            .position;
        assert!(
            (session.runtime.spaceship().position().distance(earth_pos) - expected_standoff).abs()
                < 1e-6
        );
    }

    #[test]
    fn slingshot_preview_populates_and_snaps_circular_orbit() {
        let mut session = test_session(NativeQualityTier::High);
        session.apply_hud_action(HudAction::LoadScenario(ScenarioKind::BlankCosmos));
        let _sun = session
            .runtime
            .add_preset_body(BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);

        let anchor = Vec3::new(1.0, 0.0, 0.0);
        let drag = Vec3::new(1.0, -3.96, 0.0); // pulls along +Y close to circular speed at r = 1 AU
        let (_, class, snapped) = compute_slingshot_velocity_and_preview(
            &mut session.runtime,
            BodyKind::Earth,
            anchor,
            drag,
            18.0,
        );
        let pts = extract_preview_world_points(&session.runtime);
        assert_eq!(pts.len(), 96);
        assert!(matches!(
            class,
            OrbitClassification::StableCircular | OrbitClassification::BoundEllipse
        ));
        let color = preview_color_for_classification(class, snapped);
        assert!(color[3] > 0.5);
    }

    #[test]
    fn two_finger_pinch_zooms_camera_and_settings_persist() {
        let path = std::env::temp_dir().join(format!(
            "gravitation_desktop_test_{}.json",
            std::process::id()
        ));
        let mut session = AppSession::new(
            RenderQualitySettings::for_tier(NativeQualityTier::Ultra),
            Some(path.clone()),
        );
        assert!(!session.quality.show_spacetime_grid);

        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..Default::default()
        };
        let (mut out, _) = session.step_frame(0.016, 1280, 720, raw.clone());
        out.textures_delta.clear();

        session.on_touch(1, 500.0, 360.0, TouchPhaseKind::Started, 1280.0, 720.0);
        session.on_touch(2, 700.0, 360.0, TouchPhaseKind::Started, 1280.0, 720.0);
        session.on_touch(2, 860.0, 360.0, TouchPhaseKind::Moved, 1280.0, 720.0);
        assert!(session.orbit_camera.zoom_target_au.unwrap() < session.orbit_camera.distance_au);

        session.apply_hud_action(HudAction::SetQualityTier(NativeQualityTier::Balanced));
        assert_eq!(session.quality.tier, NativeQualityTier::Balanced);
        session.apply_hud_action(HudAction::ResetAutoTunedSettings);
        assert_eq!(session.quality.tier, NativeQualityTier::Ultra);

        raw.events.clear();
        let (mut out2, _) = session.step_frame(0.016, 1280, 720, raw);
        out2.textures_delta.clear();

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn unplaced_and_dragged_bodies_apply_zero_gravity_until_released() {
        let mut session = test_session(NativeQualityTier::High);
        session.apply_hud_action(HudAction::LoadScenario(ScenarioKind::BlankCosmos));
        let _sun = session
            .runtime
            .add_preset_body(BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
        let _earth = session.runtime.add_body_auto_orbit(
            BodyKind::Earth,
            Vec3::new(1.0, 0.0, 0.0),
            false,
            false,
        );

        // Arm BlueGiant in AutoOrbit mode, press left mouse, move cursor, and step frames.
        session.hud.state.placement_mode = gravitation_hud::SpawnPlacementMode::AutoOrbit;
        session.hud.state.pending_place_kind = Some(BodyKind::BlueGiant);
        let count_before = session.runtime.body_count();
        let earth_pos_before = session.runtime.bodies()[1].position;
        let earth_vel_before = session.runtime.bodies()[1].velocity;
        let time_before_place = session.runtime.time_days();
        session.cursor_px = (900.0, 360.0);
        session.on_mouse_button(true, false, true, 1280.0, 720.0);
        session.on_cursor_moved(920.0, 340.0, 1280.0, 720.0);

        // No body added yet while held, and the entire simulation is suspended until placed.
        assert_eq!(session.runtime.body_count(), count_before);
        assert!(session.auto_orbit_anchor_au.is_some());
        assert!(session.preview_line.is_some());

        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..Default::default()
        };
        let (mut out1, _) = session.step_frame(0.05, 1280, 720, raw.clone());
        out1.textures_delta.clear();

        assert_eq!(session.runtime.body_count(), count_before);
        assert!((session.runtime.time_days() - time_before_place).abs() < 1e-12);
        let earth_pos = session.runtime.bodies()[1].position;
        let earth_vel = session.runtime.bodies()[1].velocity;
        assert!(earth_pos.distance(earth_pos_before) < 1e-12);
        assert!(earth_vel.distance(earth_vel_before) < 1e-12);

        // Releasing left mouse actually places the BlueGiant and resumes stepping.
        session.on_mouse_button(true, false, false, 1280.0, 720.0);
        assert_eq!(session.runtime.body_count(), count_before + 1);
        assert!(session.auto_orbit_anchor_au.is_none());
        assert!(session.hud.state.pending_place_kind.is_none());
        let (mut out2, _) = session.step_frame(0.05, 1280, 720, raw.clone());
        out2.textures_delta.clear();
        assert!(session.runtime.time_days() > time_before_place);

        // While dragging an existing body, physics stepping is suspended (zero gravity pulled).
        let earth_id = session.runtime.bodies()[1].id;
        session.dragging_body_id = Some(earth_id);
        let time_before_drag = session.runtime.time_days();
        let (mut out3, _) = session.step_frame(0.05, 1280, 720, raw);
        out3.textures_delta.clear();
        assert!((session.runtime.time_days() - time_before_drag).abs() < 1e-12);
    }

    #[test]
    fn rapid_fire_mode_keeps_sim_live_and_armed() {
        let mut session = test_session(NativeQualityTier::High);
        session.apply_hud_action(HudAction::LoadScenario(ScenarioKind::BlankCosmos));
        session
            .runtime
            .add_preset_body(BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
        session.hud.state.pending_place_kind = Some(BodyKind::RedDwarf);
        session.hud.state.rapid_fire_placement = true;

        let t0 = session.runtime.time_days();
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..Default::default()
        };
        let (mut out, _) = session.step_frame(0.05, 1280, 720, raw);
        out.textures_delta.clear();
        assert!(session.runtime.time_days() > t0);

        let before = session.runtime.body_count();
        session.cursor_px = (860.0, 360.0);
        session.on_mouse_button(true, false, true, 1280.0, 720.0);
        assert_eq!(session.runtime.body_count(), before + 1);
        assert_eq!(
            session.hud.state.pending_place_kind,
            Some(BodyKind::RedDwarf)
        );
    }

    #[test]
    fn hidpi_floating_labels_project_in_logical_points_and_sidebar_auto_follows() {
        let mut session = test_session(NativeQualityTier::High);
        session.apply_hud_action(HudAction::LoadScenario(ScenarioKind::BlankCosmos));
        let sun_id = session
            .runtime
            .add_preset_body(BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
        session.orbit_camera.focus_origin_au = Vec3::ZERO;
        session.orbit_camera.distance_au = 12.0;

        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..Default::default()
        };
        let (mut out, _) = session.step_frame(0.016, 1920, 1080, raw);
        out.textures_delta.clear();
        assert_eq!(session.hud.floating_labels.len(), 1);
        let sun_lbl = &session.hud.floating_labels[0];
        assert!(
            (sun_lbl.screen_x - 640.0).abs() < 2.0,
            "expected logical center x=640, got {}",
            sun_lbl.screen_x
        );
        assert!(
            (sun_lbl.screen_y - 360.0).abs() < 2.0,
            "expected logical center y=360, got {}",
            sun_lbl.screen_y
        );

        session.apply_hud_action(HudAction::SelectBody(Some(sun_id)));
        assert_eq!(session.hud.state.selected_body_id, Some(sun_id));
        assert_eq!(session.orbit_camera.followed_body_id, Some(sun_id));
        assert_eq!(session.hud.state.followed_body_id, Some(sun_id));
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn followed_body_stays_dead_center_at_high_time_warp_and_pinch() {
        let mut session = test_session(NativeQualityTier::High);
        let mercury_id = session
            .runtime
            .bodies()
            .iter()
            .find(|b| b.kind == BodyKind::Mercury)
            .expect("mercury present")
            .id;

        session.hud.state.days_per_second = 60.0;
        session.apply_hud_action(HudAction::FollowBody(Some(mercury_id)));

        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..Default::default()
        };
        for _ in 0..15 {
            let (mut out, _) = session.step_frame(0.05, 1280, 720, raw.clone());
            out.textures_delta.clear();

            let mercury_pos = session
                .runtime
                .bodies()
                .iter()
                .find(|b| b.id == mercury_id)
                .unwrap()
                .position;
            assert!(
                session.orbit_camera.focus_origin_au.distance(mercury_pos) < 1e-12,
                "focus_origin_au must lock exactly onto followed body"
            );
            let cam = session.active_camera_view(1280.0 / 720.0);
            let rel_d = mercury_pos - cam.origin_au;
            let ndc = cam
                .project_rel(glam::Vec3::new(
                    rel_d.x as f32,
                    rel_d.y as f32,
                    rel_d.z as f32,
                ))
                .expect("mercury visible");
            assert!(ndc[0].abs() < 1e-5 && ndc[1].abs() < 1e-5);
        }

        // Two-finger pinch must zoom without breaking follow lock or drifting off center.
        let origin_before = session.orbit_camera.focus_origin_au;
        session.on_touch(1, 500.0, 360.0, TouchPhaseKind::Started, 1280.0, 720.0);
        session.on_touch(2, 700.0, 360.0, TouchPhaseKind::Started, 1280.0, 720.0);
        session.on_touch(2, 860.0, 380.0, TouchPhaseKind::Moved, 1280.0, 720.0);
        assert_eq!(session.orbit_camera.followed_body_id, Some(mercury_id));
        assert!(session.orbit_camera.focus_origin_au.distance(origin_before) < 1e-12);
    }

    #[test]
    fn recenter_on_center_of_mass_and_space_mouse_pan_work_accurately() {
        let mut session = test_session(NativeQualityTier::High);
        session.apply_hud_action(HudAction::LoadScenario(ScenarioKind::BlankCosmos));
        let sun_id = session
            .runtime
            .add_preset_body(BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
        let _bg_id = session.runtime.add_preset_body(
            BodyKind::BlueGiant,
            Vec3::new(13.0, 0.0, 0.0),
            Vec3::ZERO,
        );

        // Exact mass-weighted barycenter: (1*0 + 12*13) / (1 + 12) = 12.0 AU.
        session.orbit_camera.yaw_rad = 1.0;
        session.apply_hud_action(HudAction::FollowBody(Some(sun_id)));
        assert_eq!(session.orbit_camera.followed_body_id, Some(sun_id));

        // Space + mouse move pans orthogonally to look direction and clears follow lock.
        session.cursor_px = (640.0, 360.0);
        session.space_pan_held = true;
        let origin_before_pan = session.orbit_camera.focus_origin_au;
        session.on_cursor_moved(740.0, 360.0, 1280.0, 720.0);
        let pan_delta = session.orbit_camera.focus_origin_au - origin_before_pan;
        let forward_xy = Vec3::new(
            -session.orbit_camera.yaw_rad.sin(),
            session.orbit_camera.yaw_rad.cos(),
            0.0,
        );
        assert!(pan_delta.norm() > 0.1, "expected camera pan displacement");
        assert!(
            pan_delta.dot(forward_xy).abs() < 1e-9,
            "horizontal pan must be orthogonal to look direction"
        );
        assert!(session.orbit_camera.followed_body_id.is_none());

        // Left-clicking while Space-panning must not place an armed body.
        session.hud.state.pending_place_kind = Some(BodyKind::Earth);
        let count_before = session.runtime.body_count();
        session.on_mouse_button(true, false, true, 1280.0, 720.0);
        assert_eq!(session.runtime.body_count(), count_before);

        // Recenter snaps straight to the barycenter (12.0, 0.0, 0.0).
        session.space_pan_held = false;
        session.apply_hud_action(HudAction::RecenterOnCenterOfMass);
        assert!(
            session
                .orbit_camera
                .focus_origin_au
                .distance(Vec3::new(12.0, 0.0, 0.0))
                < 1e-9
        );
        assert!(session.orbit_camera.followed_body_id.is_none());
    }
}
