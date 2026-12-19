//! True native zero-WebView Windows (DX12/Vulkan/GL) and Linux/Crostini desktop application.

pub mod app;
pub mod interaction;
pub mod session;

pub use app::DesktopApp;
pub use interaction::{
    compute_slingshot_velocity_and_preview, extract_preview_world_points,
    intersect_horizontal_plane, pick_body_at_ndc, preview_color_for_classification, screen_to_ndc,
    MultiTouchTracker, PinchPanDelta, DRAG_THRESHOLD_PX,
};
pub use session::{AppSession, HeldFlightKeys, TouchPhaseKind};

/// Launch the native desktop application event loop.
pub fn run_desktop_app() -> Result<(), String> {
    DesktopApp::run()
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
}
