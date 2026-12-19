//! Dark translucent cosmic `egui` theme tuned for both desktop mouse and tablet multi-touch.

use egui::{Color32, CornerRadius, Stroke, Visuals};

pub const ACCENT_CYAN: Color32 = Color32::from_rgb(86, 240, 255);
pub const ACCENT_GOLD: Color32 = Color32::from_rgb(255, 207, 92);
pub const ACCENT_GREEN: Color32 = Color32::from_rgb(77, 255, 158);
pub const ACCENT_ALERT: Color32 = Color32::from_rgb(255, 92, 92);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(154, 174, 204);

pub fn apply_cosmic_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = Color32::from_rgba_unmultiplied(8, 13, 24, 218);
    visuals.window_fill = Color32::from_rgba_unmultiplied(10, 16, 30, 226);
    visuals.window_stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(92, 160, 255, 72));
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.extreme_bg_color = Color32::from_rgba_unmultiplied(4, 7, 14, 230);
    visuals.faint_bg_color = Color32::from_rgba_unmultiplied(24, 38, 66, 95);
    visuals.override_text_color = Some(Color32::from_rgb(232, 241, 255));
    visuals.hyperlink_color = ACCENT_CYAN;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(86, 240, 255, 64);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT_CYAN);

    visuals.widgets.noninteractive.bg_fill = Color32::from_rgba_unmultiplied(18, 28, 48, 160);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Color32::from_rgb(212, 226, 248));
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(22, 34, 58, 195);
    visuals.widgets.inactive.bg_stroke =
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(120, 168, 255, 58));
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(36, 60, 98, 225);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_CYAN);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = Color32::from_rgba_unmultiplied(54, 128, 168, 240);
    visuals.widgets.active.bg_stroke = Stroke::new(1.2, ACCENT_CYAN);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    ctx.set_visuals(visuals);
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        style.spacing.interact_size = egui::vec2(40.0, 32.0);
        style.spacing.window_margin = egui::Margin::same(10);
    });
}
