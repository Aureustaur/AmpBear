use egui::{
    Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};

/// Dark brushed-metal chassis background (`#2A2D34`).
pub const CHASSIS_BG: Color32 = Color32::from_rgb(0x2A, 0x2D, 0x34);
/// Slightly raised metal highlight for top/left bevel edges (`#363A43`).
pub const CHASSIS_RAISED: Color32 = Color32::from_rgb(0x36, 0x3A, 0x43);
/// Dark bevel and structural border (`#181A1F`).
pub const DARK_BEVEL: Color32 = Color32::from_rgb(0x18, 0x1A, 0x1F);
/// Recessed black LCD panel background (`#050705`).
pub const LCD_BG: Color32 = Color32::from_rgb(0x05, 0x07, 0x05);
/// Classic lime-green LCD text and visualizer bars (`#00FF41`).
pub const LCD_PRIMARY: Color32 = Color32::from_rgb(0x00, 0xFF, 0x41);
/// Dimmed green for unlit LCD tracks and segments (`#0A4A1A`).
pub const LCD_DIM: Color32 = Color32::from_rgb(0x0A, 0x4A, 0x1A);
/// Amber accent for bitrate/sample-rate pills and active indicators (`#FFB800`).
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(0xFF, 0xB8, 0x00);
/// Warm dark tint behind active amber pills (`#241C08`).
pub const AMBER_BG: Color32 = Color32::from_rgb(0x24, 0x1C, 0x08);
/// Dark green tint behind active lime pills (`#071E0C`).
pub const LCD_PILL_BG: Color32 = Color32::from_rgb(0x07, 0x1E, 0x0C);
/// Muted metallic label text (`#9BA1AE`).
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x9B, 0xA1, 0xAE);
/// Crisp light foreground text (`#E2E6EE`).
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xE2, 0xE6, 0xEE);

/// Applies the Winamp 5.6 "Modern Classic" visual theme to the `egui` context.
pub fn apply_winamp_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = CHASSIS_BG;
    visuals.window_fill = CHASSIS_BG;
    visuals.extreme_bg_color = LCD_BG;
    visuals.faint_bg_color = DARK_BEVEL;
    visuals.code_bg_color = LCD_BG;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.hyperlink_color = ACCENT_AMBER;
    visuals.warn_fg_color = ACCENT_AMBER;

    visuals.selection.bg_fill = LCD_PILL_BG;
    visuals.selection.stroke = Stroke::new(1.0_f32, LCD_PRIMARY);

    let radius = CornerRadius::same(2);

    visuals.window_corner_radius = radius;
    visuals.window_stroke = Stroke::new(1.0_f32, DARK_BEVEL);

    visuals.widgets.noninteractive.bg_fill = CHASSIS_BG;
    visuals.widgets.noninteractive.weak_bg_fill = CHASSIS_BG;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, DARK_BEVEL);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_MUTED);
    visuals.widgets.noninteractive.corner_radius = radius;

    visuals.widgets.inactive.bg_fill = CHASSIS_RAISED;
    visuals.widgets.inactive.weak_bg_fill = CHASSIS_BG;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, DARK_BEVEL);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = radius;

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x40, 0x45, 0x50);
    visuals.widgets.hovered.weak_bg_fill = CHASSIS_RAISED;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_AMBER);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, ACCENT_AMBER);
    visuals.widgets.hovered.corner_radius = radius;

    visuals.widgets.active.bg_fill = DARK_BEVEL;
    visuals.widgets.active.weak_bg_fill = DARK_BEVEL;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, LCD_PRIMARY);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, LCD_PRIMARY);
    visuals.widgets.active.corner_radius = radius;

    visuals.widgets.open.bg_fill = DARK_BEVEL;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT_AMBER);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, ACCENT_AMBER);
    visuals.widgets.open.corner_radius = radius;

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(4.0, 4.0);
    style.spacing.button_padding = Vec2::new(6.0, 2.0);
    style.spacing.slider_width = 96.0;
    style.spacing.interact_size = Vec2::new(24.0, 18.0);
    ctx.set_style(style);
}

/// Draws a crisp 1px Winamp-style inset or outset beveled rectangle.
pub fn paint_beveled_rect(painter: &Painter, rect: Rect, fill: Color32, recessed: bool) {
    painter.rect_filled(rect, CornerRadius::same(2), fill);

    let (top_left, bottom_right) = if recessed {
        (DARK_BEVEL, CHASSIS_RAISED)
    } else {
        (CHASSIS_RAISED, DARK_BEVEL)
    };

    let tl_stroke = Stroke::new(1.0_f32, top_left);
    let br_stroke = Stroke::new(1.0_f32, bottom_right);

    let left = rect.left() + 0.5;
    let right = rect.right() - 0.5;
    let top = rect.top() + 0.5;
    let bottom = rect.bottom() - 0.5;

    painter.line_segment([Pos2::new(left, bottom), Pos2::new(left, top)], tl_stroke);
    painter.line_segment([Pos2::new(left, top), Pos2::new(right, top)], tl_stroke);
    painter.line_segment([Pos2::new(right, top), Pos2::new(right, bottom)], br_stroke);
    painter.line_segment(
        [Pos2::new(left, bottom), Pos2::new(right, bottom)],
        br_stroke,
    );
}

/// Draws a compact retro status or toggle pill (amber when active, dim metal when inactive).
pub fn draw_lcd_pill(ui: &mut Ui, label: &str, active: bool) -> Response {
    let desired = Vec2::new((label.len() as f32 * 6.8 + 12.0).max(32.0), 16.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let (fill, border, text_color) = if active {
            (AMBER_BG, ACCENT_AMBER, ACCENT_AMBER)
        } else if response.hovered() {
            (CHASSIS_RAISED, ACCENT_AMBER, TEXT_PRIMARY)
        } else {
            (DARK_BEVEL, Color32::from_rgb(0x3D, 0x41, 0x4A), TEXT_MUTED)
        };

        painter.rect_filled(rect, CornerRadius::same(2), fill);
        painter.rect_stroke(
            rect,
            CornerRadius::same(2),
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::monospace(9.5),
            text_color,
        );
    }

    response
}

/// Draws a read-only LCD pill badge (e.g., bitrate or sample rate).
pub fn draw_spec_badge(ui: &mut Ui, text: &str, color: Color32, bg: Color32) {
    let width = (text.len() as f32 * 6.1 + 10.0).max(36.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 15.0), Sense::hover());

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(2), bg);
        painter.rect_stroke(
            rect,
            CornerRadius::same(2),
            Stroke::new(1.0_f32, color.linear_multiply(0.65)),
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::monospace(9.0),
            color,
        );
    }
}

/// Draws a tactile raised/sunken Winamp transport key.
pub fn draw_transport_button(ui: &mut Ui, symbol: &str, tooltip: &str, active: bool) -> Response {
    let desired = Vec2::new(34.0, 22.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    let recessed = active || response.is_pointer_button_down_on();

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if active {
            LCD_PILL_BG
        } else if response.hovered() {
            Color32::from_rgb(0x41, 0x46, 0x52)
        } else {
            CHASSIS_BG
        };
        paint_beveled_rect(painter, rect, fill, recessed);

        let fg = if active {
            LCD_PRIMARY
        } else if response.hovered() {
            ACCENT_AMBER
        } else {
            TEXT_PRIMARY
        };

        let offset = if recessed {
            Vec2::new(0.5, 0.5)
        } else {
            Vec2::ZERO
        };

        painter.text(
            rect.center() + offset,
            egui::Align2::CENTER_CENTER,
            symbol,
            egui::FontId::monospace(11.0),
            fg,
        );

        if active {
            painter.rect_stroke(
                rect.shrink(1.0),
                CornerRadius::same(1),
                Stroke::new(1.0_f32, LCD_PRIMARY.linear_multiply(0.55)),
                StrokeKind::Inside,
            );
        }
    }

    response.on_hover_text(tooltip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_matches_spec_hex_values() {
        assert_eq!(CHASSIS_BG, Color32::from_rgb(0x2A, 0x2D, 0x34));
        assert_eq!(DARK_BEVEL, Color32::from_rgb(0x18, 0x1A, 0x1F));
        assert_eq!(LCD_BG, Color32::from_rgb(0x05, 0x07, 0x05));
        assert_eq!(LCD_PRIMARY, Color32::from_rgb(0x00, 0xFF, 0x41));
        assert_eq!(ACCENT_AMBER, Color32::from_rgb(0xFF, 0xB8, 0x00));
    }

    #[test]
    fn apply_winamp_theme_sets_visuals() {
        let ctx = egui::Context::default();
        apply_winamp_theme(&ctx);
        let style = ctx.style();
        assert_eq!(style.visuals.panel_fill, CHASSIS_BG);
        assert_eq!(style.visuals.window_fill, CHASSIS_BG);
        assert_eq!(style.visuals.extreme_bg_color, LCD_BG);
        assert_eq!(style.visuals.faint_bg_color, DARK_BEVEL);
    }
}
