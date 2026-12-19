//! First-person flight-sim cockpit overlay for Spaceship Mode.
//!
//! Draws canopy struts, scrolling heading tape, dynamic pitch ladder, boresight reticle,
//! Left MFD proximity radar, Right MFD throttle & tablet touch thrust controls, and lower
//! instrument deck with local Schwarzschild gravitational time dilation.
#![allow(clippy::cast_possible_truncation)]

use egui::{Align2, Color32, CornerRadius, FontId, Order, Pos2, Rect, Stroke, StrokeKind, Vec2};
use gravitation_sim::{
    SpaceshipTelemetry, DEFAULT_CRUISE_SPEED_AU_PER_SEC, MAX_CRUISE_SPEED_AU_PER_SEC,
    MIN_CRUISE_SPEED_AU_PER_SEC,
};

use crate::format::format_distance_km;
use crate::panels::HudAction;
use crate::theme::{ACCENT_ALERT, ACCENT_CYAN, ACCENT_GOLD, ACCENT_GREEN, TEXT_MUTED};

const SPEED_PRESETS: [f64; 5] = [0.01, 0.1, DEFAULT_CRUISE_SPEED_AU_PER_SEC, 1.0, 2.5];

/// Virtual thrust input returned each frame from tablet/mouse touch thrust buttons.
#[derive(Debug, Default, Copy, Clone)]
pub struct TouchThrustInput {
    pub forward: f64,
    pub strafe: f64,
    pub vertical: f64,
}

pub fn draw_spaceship_cockpit(
    ctx: &egui::Context,
    telemetry: &SpaceshipTelemetry,
    actions: &mut Vec<HudAction>,
) -> TouchThrustInput {
    let screen = ctx.content_rect();
    let hud_painter = ctx.layer_painter(egui::LayerId::new(
        Order::Background,
        egui::Id::unique("cockpit_canopy_layer"),
    ));

    // 1. Canopy struts & glare shield silhouette framing the 3D viewport.
    let strut_col = Color32::from_rgba_unmultiplied(12, 20, 34, 210);
    let edge_col = Color32::from_rgba_unmultiplied(86, 240, 255, 48);
    let w = screen.width();
    let h = screen.height();

    let left_strut = [
        Pos2::new(screen.left(), screen.top() + h * 0.22),
        Pos2::new(screen.left() + w * 0.08, screen.top()),
        Pos2::new(screen.left() + w * 0.105, screen.top()),
        Pos2::new(screen.left() + w * 0.025, screen.top() + h * 0.26),
    ];
    let right_strut = [
        Pos2::new(screen.right(), screen.top() + h * 0.22),
        Pos2::new(screen.right() - w * 0.08, screen.top()),
        Pos2::new(screen.right() - w * 0.105, screen.top()),
        Pos2::new(screen.right() - w * 0.025, screen.top() + h * 0.26),
    ];
    hud_painter.add(egui::Shape::convex_polygon(
        left_strut.to_vec(),
        strut_col,
        Stroke::new(1.0, edge_col),
    ));
    hud_painter.add(egui::Shape::convex_polygon(
        right_strut.to_vec(),
        strut_col,
        Stroke::new(1.0, edge_col),
    ));

    // Subtle lower glare-shield arc along the bottom edge.
    let deck_top = screen.bottom() - 88.0;
    hud_painter.rect_filled(
        Rect::from_min_max(Pos2::new(screen.left(), deck_top), screen.max),
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(6, 10, 19, 175),
    );
    hud_painter.line_segment(
        [
            Pos2::new(screen.left(), deck_top),
            Pos2::new(screen.right(), deck_top),
        ],
        Stroke::new(1.2, edge_col),
    );

    // 2. Upper scrolling heading tape.
    draw_heading_tape(&hud_painter, screen, telemetry.yaw_deg);

    // 3. Center dynamic pitch ladder & boresight reticle.
    draw_pitch_ladder_and_reticle(&hud_painter, screen, telemetry.pitch_deg);

    // 4. Pulsing collision shield alert banner.
    if telemetry.collision_shield_active {
        let body_name = telemetry.shielded_body_name.as_deref().unwrap_or("OBJECT");
        let banner_rect = Rect::from_center_size(
            Pos2::new(screen.center().x, screen.top() + 126.0),
            Vec2::new(340.0, 34.0),
        );
        hud_painter.rect_filled(
            banner_rect,
            CornerRadius::same(8),
            Color32::from_rgba_unmultiplied(180, 32, 32, 225),
        );
        hud_painter.rect_stroke(
            banner_rect,
            CornerRadius::same(8),
            Stroke::new(1.6, ACCENT_ALERT),
            StrokeKind::Outside,
        );
        hud_painter.text(
            banner_rect.center(),
            Align2::CENTER_CENTER,
            format!("SHIELD ACTIVE — DEFLECTING {body_name}"),
            FontId::proportional(14.0),
            Color32::WHITE,
        );
    }

    // 5. Left MFD: Proximity Radar.
    egui::Area::new(egui::Id::unique("cockpit_left_mfd"))
        .anchor(Align2::LEFT_BOTTOM, Vec2::new(16.0, -98.0))
        .show(ctx, |ui| {
            egui::Frame::window(ui.style())
                .fill(Color32::from_rgba_unmultiplied(6, 14, 24, 215))
                .stroke(Stroke::new(1.0, edge_col))
                .show(ui, |ui| {
                    ui.set_width(184.0);
                    ui.label(
                        egui::RichText::new("PROXIMITY RADAR")
                            .color(ACCENT_CYAN)
                            .small()
                            .strong(),
                    );
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::splat(168.0), egui::Sense::hover());
                    draw_radar_scope(ui.painter(), rect, telemetry);
                });
        });

    // 6. Right MFD: Throttle, Speed Presets, Brake & Touch Thrust Pad.
    let mut thrust = TouchThrustInput::default();
    let mut cruise = telemetry.cruise_speed_au_per_sec;
    egui::Area::new(egui::Id::unique("cockpit_right_mfd"))
        .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-16.0, -98.0))
        .show(ctx, |ui| {
            egui::Frame::window(ui.style())
                .fill(Color32::from_rgba_unmultiplied(6, 14, 24, 215))
                .stroke(Stroke::new(1.0, edge_col))
                .show(ui, |ui| {
                    ui.set_width(226.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("FLIGHT CONTROLS")
                                .color(ACCENT_CYAN)
                                .small()
                                .strong(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("EXIT").clicked() {
                                actions.push(HudAction::ToggleFlightMode);
                            }
                        });
                    });

                    ui.label(
                        egui::RichText::new(format!(
                            "{:.3} AU/s  ({:.0} km/s)",
                            telemetry.speed_au_per_sec, telemetry.speed_km_s
                        ))
                        .color(ACCENT_GREEN)
                        .monospace()
                        .strong(),
                    );

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Cruise").color(TEXT_MUTED).small());
                        let slider = egui::Slider::new(
                            &mut cruise,
                            MIN_CRUISE_SPEED_AU_PER_SEC..=MAX_CRUISE_SPEED_AU_PER_SEC,
                        )
                        .logarithmic(true)
                        .suffix(" AU/s");
                        if ui.add(slider).changed() {
                            actions.push(HudAction::SetCruiseSpeed(cruise));
                        }
                    });

                    ui.horizontal_wrapped(|ui| {
                        for preset in SPEED_PRESETS {
                            let selected =
                                (telemetry.cruise_speed_au_per_sec - preset).abs() < 1e-3;
                            let label = if preset < 0.1 {
                                format!("{preset:.2}")
                            } else {
                                format!("{preset:.1}")
                            };
                            if ui.selectable_label(selected, label).clicked() {
                                actions.push(HudAction::SetCruiseSpeed(preset));
                            }
                        }
                        if ui.button("BRAKE [X]").clicked() {
                            actions.push(HudAction::SpaceshipBrake);
                        }
                    });

                    ui.separator();
                    ui.label(
                        egui::RichText::new("Touch Thrust")
                            .color(TEXT_MUTED)
                            .small(),
                    );
                    ui.horizontal(|ui| {
                        if ui
                            .add_sized([50.0, 30.0], egui::Button::new("UP"))
                            .is_pointer_button_down_on()
                        {
                            thrust.vertical += 1.0;
                        }
                        if ui
                            .add_sized([56.0, 30.0], egui::Button::new("FWD"))
                            .is_pointer_button_down_on()
                        {
                            thrust.forward += 1.0;
                        }
                        if ui
                            .add_sized([50.0, 30.0], egui::Button::new("DN"))
                            .is_pointer_button_down_on()
                        {
                            thrust.vertical -= 1.0;
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui
                            .add_sized([50.0, 30.0], egui::Button::new("LT"))
                            .is_pointer_button_down_on()
                        {
                            thrust.strafe -= 1.0;
                        }
                        if ui
                            .add_sized([56.0, 30.0], egui::Button::new("REV"))
                            .is_pointer_button_down_on()
                        {
                            thrust.forward -= 1.0;
                        }
                        if ui
                            .add_sized([50.0, 30.0], egui::Button::new("RT"))
                            .is_pointer_button_down_on()
                        {
                            thrust.strafe += 1.0;
                        }
                    });
                });
        });

    // 7. Lower Instrument Deck.
    egui::Area::new(egui::Id::unique("cockpit_lower_deck"))
        .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -14.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let nearest_label = telemetry
                    .nearest_body_name
                    .as_deref()
                    .unwrap_or("Deep Space");
                let dist_label = telemetry
                    .nearest_distance_km
                    .map_or_else(|| "—".to_owned(), format_distance_km);

                ui.label(
                    egui::RichText::new(format!("NEAREST: {nearest_label}  {dist_label}"))
                        .color(ACCENT_GOLD)
                        .monospace(),
                );
                ui.separator();
                ui.label(
                    egui::RichText::new(format!("dτ/dt: {:.6}", telemetry.local_time_dilation))
                        .color(ACCENT_CYAN)
                        .monospace(),
                );
                ui.separator();
                ui.label(
                    egui::RichText::new(
                        "WASD Move • Q/E Vert • Drag Look • Wheel Speed • Shift Boost • X Brake",
                    )
                    .color(TEXT_MUTED)
                    .small(),
                );
            });
        });

    thrust
}

fn draw_heading_tape(painter: &egui::Painter, screen: Rect, yaw_deg: f64) {
    let tape_w = (screen.width() * 0.42).clamp(260.0, 480.0);
    let tape_rect = Rect::from_center_size(
        Pos2::new(screen.center().x, screen.top() + 74.0),
        Vec2::new(tape_w, 30.0),
    );
    painter.rect_filled(
        tape_rect,
        CornerRadius::same(6),
        Color32::from_rgba_unmultiplied(6, 14, 24, 170),
    );
    painter.rect_stroke(
        tape_rect,
        CornerRadius::same(6),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(86, 240, 255, 70)),
        StrokeKind::Outside,
    );

    let px_per_deg = tape_w / 100.0;
    let base_deg = (yaw_deg / 10.0).floor() * 10.0;
    for step in -6..=6 {
        let tick_deg = base_deg + f64::from(step) * 10.0;
        let diff = tick_deg - yaw_deg;
        let x = tape_rect.center().x + (diff as f32) * px_per_deg;
        if x < tape_rect.left() + 8.0 || x > tape_rect.right() - 8.0 {
            continue;
        }
        painter.line_segment(
            [
                Pos2::new(x, tape_rect.bottom() - 8.0),
                Pos2::new(x, tape_rect.bottom()),
            ],
            Stroke::new(1.0, ACCENT_CYAN),
        );
        let wrapped = tick_deg.rem_euclid(360.0).round() as i32;
        let label = match wrapped {
            0 | 360 => "N".to_owned(),
            90 => "E".to_owned(),
            180 => "S".to_owned(),
            270 => "W".to_owned(),
            d => format!("{d:03}"),
        };
        painter.text(
            Pos2::new(x, tape_rect.top() + 10.0),
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(10.0),
            Color32::from_rgb(200, 224, 245),
        );
    }

    // Center HDG readout triangle & value.
    let cx = tape_rect.center().x;
    painter.line_segment(
        [
            Pos2::new(cx, tape_rect.bottom()),
            Pos2::new(cx, tape_rect.bottom() + 6.0),
        ],
        Stroke::new(2.0, ACCENT_GOLD),
    );
    painter.text(
        Pos2::new(cx, tape_rect.bottom() + 15.0),
        Align2::CENTER_CENTER,
        format!("HDG {:03}°", yaw_deg.rem_euclid(360.0).round() as i32),
        FontId::monospace(11.0),
        ACCENT_GOLD,
    );
}

fn draw_pitch_ladder_and_reticle(painter: &egui::Painter, screen: Rect, pitch_deg: f64) {
    let center = screen.center();
    let hud_col = Color32::from_rgba_unmultiplied(86, 240, 255, 165);
    let px_per_deg = 4.2_f32;

    for rung in [-30, -20, -10, 0, 10, 20, 30] {
        let dy = (f64::from(rung) - pitch_deg) as f32 * px_per_deg;
        let y = center.y - dy;
        if y < screen.top() + 120.0 || y > screen.bottom() - 120.0 {
            continue;
        }
        let gap = 36.0;
        let len = if rung == 0 { 68.0 } else { 32.0 };
        painter.line_segment(
            [
                Pos2::new(center.x - gap - len, y),
                Pos2::new(center.x - gap, y),
            ],
            Stroke::new(1.2, hud_col),
        );
        painter.line_segment(
            [
                Pos2::new(center.x + gap, y),
                Pos2::new(center.x + gap + len, y),
            ],
            Stroke::new(1.2, hud_col),
        );
        if rung != 0 {
            painter.text(
                Pos2::new(center.x + gap + len + 12.0, y),
                Align2::LEFT_CENTER,
                format!("{rung:+}"),
                FontId::monospace(10.0),
                hud_col,
            );
        }
    }

    // Boresight reticle.
    painter.circle_stroke(center, 14.0, Stroke::new(1.4, ACCENT_GREEN));
    painter.circle_filled(center, 2.2, ACCENT_GREEN);
    painter.line_segment(
        [
            Pos2::new(center.x - 24.0, center.y),
            Pos2::new(center.x - 14.0, center.y),
        ],
        Stroke::new(1.4, ACCENT_GREEN),
    );
    painter.line_segment(
        [
            Pos2::new(center.x + 14.0, center.y),
            Pos2::new(center.x + 24.0, center.y),
        ],
        Stroke::new(1.4, ACCENT_GREEN),
    );
}

fn draw_radar_scope(painter: &egui::Painter, rect: Rect, telemetry: &SpaceshipTelemetry) {
    let center = rect.center();
    let radius = rect.width().min(rect.height()) * 0.48;
    let ring_col = Color32::from_rgba_unmultiplied(86, 240, 255, 68);

    painter.circle_filled(
        center,
        radius,
        Color32::from_rgba_unmultiplied(4, 16, 24, 210),
    );
    for frac in [0.33_f32, 0.66, 1.0] {
        painter.circle_stroke(center, radius * frac, Stroke::new(1.0, ring_col));
    }
    // Forward field-of-view cone.
    let cone_dx = radius * 0.55;
    let cone_dy = radius * 0.82;
    painter.line_segment(
        [center, Pos2::new(center.x - cone_dx, center.y - cone_dy)],
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(77, 255, 158, 95)),
    );
    painter.line_segment(
        [center, Pos2::new(center.x + cone_dx, center.y - cone_dy)],
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(77, 255, 158, 95)),
    );

    // Ship marker at center.
    painter.circle_filled(center, 3.0, ACCENT_GREEN);

    let max_dist = telemetry
        .radar_contacts
        .iter()
        .map(|c| c.dist_au)
        .fold(1.0_f64, f64::max)
        .max(0.05);

    for contact in &telemetry.radar_contacts {
        let nx = (contact.rel_right / max_dist).clamp(-1.0, 1.0) as f32;
        let ny = (contact.rel_forward / max_dist).clamp(-1.0, 1.0) as f32;
        let mut offset = Vec2::new(nx, -ny) * (radius * 0.92);
        if offset.length() > radius * 0.92 {
            offset = offset.normalized() * (radius * 0.92);
        }
        let pos = center + offset;
        #[allow(clippy::cast_sign_loss)]
        let col = Color32::from_rgb(
            (contact.accent_rgb[0].clamp(0.0, 1.0) * 255.0) as u8,
            (contact.accent_rgb[1].clamp(0.0, 1.0) * 255.0) as u8,
            (contact.accent_rgb[2].clamp(0.0, 1.0) * 255.0) as u8,
        );
        painter.circle_filled(pos, 3.4, col);
        painter.text(
            pos + Vec2::new(5.0, -5.0),
            Align2::LEFT_BOTTOM,
            &contact.short_name,
            FontId::proportional(9.5),
            col,
        );
    }
}
