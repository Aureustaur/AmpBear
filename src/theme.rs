use std::ops::RangeInclusive;

use egui::{
    Align2, Color32, CornerRadius, FontId, Id, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2,
};

// Core Winamp / AmpBear constants (kept compatible with existing tests & specs).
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

// Winamp 5.x Modern steel-indigo metallic & chrome skin palette.
pub const STEEL_TOP: Color32 = Color32::from_rgb(0x4E, 0x54, 0x6E);
pub const STEEL_MID: Color32 = Color32::from_rgb(0x37, 0x3B, 0x50);
pub const STEEL_BOT: Color32 = Color32::from_rgb(0x26, 0x29, 0x3A);
pub const STEEL_EDGE: Color32 = Color32::from_rgb(0x73, 0x7A, 0x9B);
pub const DRAWER_BG: Color32 = Color32::from_rgb(0x2B, 0x2F, 0x40);
pub const TITLE_BAR_BG: Color32 = Color32::from_rgb(0x11, 0x12, 0x18);
pub const GOLD_RAIL: Color32 = Color32::from_rgb(0xC9, 0xA0, 0x4B);
pub const LCD_GLASS: Color32 = Color32::from_rgb(0x08, 0x0D, 0x10);
pub const LCD_TICKER_BG: Color32 = Color32::from_rgb(0x04, 0x07, 0x09);
pub const LCD_GRID: Color32 = Color32::from_rgb(0x0E, 0x26, 0x16);
pub const SEEK_LIME: Color32 = Color32::from_rgb(0x7B, 0xFF, 0x2F);
pub const CHROME_TOP: Color32 = Color32::from_rgb(0xE8, 0xEC, 0xF5);
pub const CHROME_MID: Color32 = Color32::from_rgb(0xAE, 0xB5, 0xC9);
pub const CHROME_BOT: Color32 = Color32::from_rgb(0x69, 0x70, 0x86);

/// Vector-drawn classic Winamp transport glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportIcon {
    Prev,
    Play,
    Pause,
    Stop,
    Next,
    Eject,
}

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

    visuals.widgets.noninteractive.bg_fill = STEEL_MID;
    visuals.widgets.noninteractive.weak_bg_fill = STEEL_MID;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, DARK_BEVEL);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_MUTED);
    visuals.widgets.noninteractive.corner_radius = radius;

    visuals.widgets.inactive.bg_fill = STEEL_MID;
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, DARK_BEVEL);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = radius;

    visuals.widgets.hovered.bg_fill = STEEL_TOP;
    visuals.widgets.hovered.weak_bg_fill = STEEL_TOP;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, GOLD_RAIL);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, CHROME_TOP);
    visuals.widgets.hovered.corner_radius = radius;

    visuals.widgets.active.bg_fill = DARK_BEVEL;
    visuals.widgets.active.weak_bg_fill = DARK_BEVEL;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, SEEK_LIME);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, SEEK_LIME);
    visuals.widgets.active.corner_radius = radius;

    visuals.widgets.open.bg_fill = STEEL_BOT;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, GOLD_RAIL);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, ACCENT_AMBER);
    visuals.widgets.open.corner_radius = radius;

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(4.0, 3.0);
    style.spacing.button_padding = Vec2::new(5.0, 1.5);
    style.spacing.slider_width = 96.0;
    style.spacing.interact_size = Vec2::new(22.0, 16.0);
    ctx.set_style(style);
}

/// Paints a smooth multi-band vertical metallic gradient with top specular rim and dark border.
pub fn paint_metallic_surface(
    painter: &Painter,
    rect: Rect,
    top: Color32,
    mid: Color32,
    bot: Color32,
    radius: u8,
) {
    let r = CornerRadius::same(radius);
    painter.rect_filled(rect, r, bot);

    let strips = 8_usize;
    let sh = (rect.height() - 2.0).max(1.0) / strips as f32;
    for i in 0..strips {
        let t = i as f32 / (strips - 1) as f32;
        let col = if t < 0.5 {
            lerp_color(top, mid, t * 2.0)
        } else {
            lerp_color(mid, bot, (t - 0.5) * 2.0)
        };
        let y0 = rect.top() + 1.0 + i as f32 * sh;
        let y1 = y0 + sh + 0.5;
        let band = Rect::from_min_max(
            Pos2::new(rect.left() + 1.0, y0),
            Pos2::new(rect.right() - 1.0, y1.min(rect.bottom() - 1.0)),
        );
        let br = if i == 0 {
            CornerRadius {
                nw: radius.saturating_sub(1),
                ne: radius.saturating_sub(1),
                sw: 0,
                se: 0,
            }
        } else if i == strips - 1 {
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: radius.saturating_sub(1),
                se: radius.saturating_sub(1),
            }
        } else {
            CornerRadius::ZERO
        };
        painter.rect_filled(band, br, col);
    }

    // Crisp 1px top metallic highlight.
    painter.line_segment(
        [
            Pos2::new(rect.left() + radius as f32 + 1.0, rect.top() + 1.5),
            Pos2::new(rect.right() - radius as f32 - 1.0, rect.top() + 1.5),
        ],
        Stroke::new(1.0_f32, STEEL_EDGE.linear_multiply(0.75)),
    );
    painter.rect_stroke(
        rect,
        r,
        Stroke::new(1.0_f32, DARK_BEVEL),
        StrokeKind::Inside,
    );
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// Draws a crisp 1px Winamp-style inset or outset beveled rectangle.
pub fn paint_beveled_rect(painter: &Painter, rect: Rect, fill: Color32, recessed: bool) {
    painter.rect_filled(rect, CornerRadius::same(2), fill);

    let (top_left, bottom_right) = if recessed {
        (DARK_BEVEL, STEEL_EDGE.linear_multiply(0.45))
    } else {
        (STEEL_EDGE.linear_multiply(0.6), DARK_BEVEL)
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

/// Draws a dark-metal Winamp docked module title bar with a right-aligned close button.
pub fn draw_module_header(ui: &mut Ui, title: &str) -> bool {
    let mut closed = false;
    let width = ui.available_width();
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
    if ui.is_rect_visible(bar_rect) {
        let painter = ui.painter();
        paint_metallic_surface(painter, bar_rect, STEEL_TOP, STEEL_MID, STEEL_BOT, 2);
        painter.text(
            Pos2::new(bar_rect.left() + 8.0, bar_rect.center().y),
            Align2::LEFT_CENTER,
            title,
            FontId::monospace(9.0),
            CHROME_TOP,
        );
    }

    let close_rect = Rect::from_min_max(
        Pos2::new(bar_rect.right() - 22.0, bar_rect.top() + 2.0),
        Pos2::new(bar_rect.right() - 2.0, bar_rect.bottom() - 2.0),
    );
    let close_resp = ui.interact(
        close_rect,
        ui.id().with(("mod_close", title)),
        Sense::click(),
    );
    if close_resp.clicked() {
        closed = true;
    }
    if ui.is_rect_visible(close_rect) {
        let fg = if close_resp.hovered() {
            ACCENT_AMBER
        } else {
            DARK_BEVEL
        };
        let fill = if close_resp.hovered() {
            STEEL_BOT
        } else {
            CHROME_MID
        };
        ui.painter()
            .rect_filled(close_rect, CornerRadius::same(2), fill);
        ui.painter().text(
            close_rect.center(),
            Align2::CENTER_CENTER,
            "×",
            FontId::monospace(10.5),
            fg,
        );
    }
    closed
}

/// Draws a glossy Winamp 5.x Modern circular chrome transport button.
pub fn draw_chrome_circle_button(
    ui: &mut Ui,
    icon: TransportIcon,
    diameter: f32,
    hero_play: bool,
    active: bool,
    tooltip: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter + 4.0), Sense::click());
    let pressed = response.is_pointer_button_down_on();

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let center = rect.center();
        let outer_r = diameter * 0.5 + 1.5;

        // Recessed dark socket ring.
        painter.circle_filled(center, outer_r, Color32::from_rgb(0x13, 0x15, 0x1E));
        let rim = if active {
            SEEK_LIME
        } else if response.hovered() {
            GOLD_RAIL
        } else {
            STEEL_EDGE.linear_multiply(0.55)
        };
        painter.circle_stroke(center, outer_r, Stroke::new(1.0_f32, rim));

        // Glossy metallic body.
        let r = diameter * 0.5 - if pressed { 0.5 } else { 0.0 };
        let base_col = if pressed {
            CHROME_BOT
        } else if response.hovered() {
            CHROME_TOP
        } else {
            CHROME_MID
        };
        painter.circle_filled(center, r, base_col);
        // Bottom shade arc effect via offset lower circle clipped? Approximate cleanly:
        painter.circle_filled(
            center + Vec2::new(0.0, r * 0.14),
            r * 0.86,
            if pressed { CHROME_BOT } else { CHROME_MID },
        );
        // Top specular highlight crescent.
        painter.circle_filled(
            center + Vec2::new(0.0, -r * 0.28),
            r * 0.56,
            CHROME_TOP.linear_multiply(0.88),
        );
        painter.circle_stroke(center, r, Stroke::new(1.0_f32, DARK_BEVEL));

        // Icon glyph.
        let glyph_offset = if pressed {
            Vec2::new(0.5, 0.5)
        } else {
            Vec2::ZERO
        };
        let c = center + glyph_offset;
        let s = diameter * 0.22;
        let fg = if hero_play {
            if active {
                Color32::from_rgb(0x0B, 0x5C, 0x16)
            } else {
                Color32::from_rgb(0x2D, 0x6B, 0x1A)
            }
        } else if active {
            Color32::from_rgb(0x11, 0x3F, 0x16)
        } else {
            Color32::from_rgb(0x18, 0x1B, 0x24)
        };

        match icon {
            TransportIcon::Prev => {
                painter.add(Shape::convex_polygon(
                    vec![
                        c + Vec2::new(-s * 1.1, 0.0),
                        c + Vec2::new(0.0, -s * 0.85),
                        c + Vec2::new(0.0, s * 0.85),
                    ],
                    fg,
                    Stroke::NONE,
                ));
                painter.add(Shape::convex_polygon(
                    vec![
                        c + Vec2::new(-s * 0.1, 0.0),
                        c + Vec2::new(s * 1.0, -s * 0.85),
                        c + Vec2::new(s * 1.0, s * 0.85),
                    ],
                    fg,
                    Stroke::NONE,
                ));
            }
            TransportIcon::Play => {
                let tri_fill = if active {
                    SEEK_LIME
                } else {
                    Color32::from_rgb(0x8D, 0xE8, 0x38)
                };
                painter.add(Shape::convex_polygon(
                    vec![
                        c + Vec2::new(-s * 0.72, -s * 1.0),
                        c + Vec2::new(s * 1.05, 0.0),
                        c + Vec2::new(-s * 0.72, s * 1.0),
                    ],
                    tri_fill,
                    Stroke::new(1.0_f32, fg),
                ));
            }
            TransportIcon::Pause => {
                let bar_w = (s * 0.56).max(2.5);
                let bar_h = s * 1.75;
                painter.rect_filled(
                    Rect::from_center_size(c + Vec2::new(-s * 0.52, 0.0), Vec2::new(bar_w, bar_h)),
                    CornerRadius::ZERO,
                    fg,
                );
                painter.rect_filled(
                    Rect::from_center_size(c + Vec2::new(s * 0.52, 0.0), Vec2::new(bar_w, bar_h)),
                    CornerRadius::ZERO,
                    fg,
                );
            }
            TransportIcon::Stop => {
                painter.rect_filled(
                    Rect::from_center_size(c, Vec2::splat(s * 1.5)),
                    CornerRadius::same(1),
                    fg,
                );
            }
            TransportIcon::Next => {
                painter.add(Shape::convex_polygon(
                    vec![
                        c + Vec2::new(-s * 1.0, -s * 0.85),
                        c + Vec2::new(s * 0.1, 0.0),
                        c + Vec2::new(-s * 1.0, s * 0.85),
                    ],
                    fg,
                    Stroke::NONE,
                ));
                painter.add(Shape::convex_polygon(
                    vec![
                        c + Vec2::new(0.0, -s * 0.85),
                        c + Vec2::new(s * 1.1, 0.0),
                        c + Vec2::new(0.0, s * 0.85),
                    ],
                    fg,
                    Stroke::NONE,
                ));
            }
            TransportIcon::Eject => {
                painter.add(Shape::convex_polygon(
                    vec![
                        c + Vec2::new(0.0, -s * 0.9),
                        c + Vec2::new(s * 0.95, s * 0.15),
                        c + Vec2::new(-s * 0.95, s * 0.15),
                    ],
                    fg,
                    Stroke::NONE,
                ));
                painter.rect_filled(
                    Rect::from_center_size(c + Vec2::new(0.0, s * 0.65), Vec2::new(s * 1.9, 2.0)),
                    CornerRadius::ZERO,
                    fg,
                );
            }
        }
    }

    response.on_hover_text(tooltip)
}

/// Draws a circular chrome speaker/mute button.
pub fn draw_mute_circle_button(ui: &mut Ui, muted: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let c = rect.center();
        let r = 8.5;
        painter.circle_filled(c, r, CHROME_MID);
        painter.circle_filled(
            c + Vec2::new(0.0, -2.0),
            r * 0.55,
            CHROME_TOP.linear_multiply(0.8),
        );
        let stroke = if muted {
            ACCENT_AMBER
        } else if response.hovered() {
            GOLD_RAIL
        } else {
            DARK_BEVEL
        };
        painter.circle_stroke(c, r, Stroke::new(1.0_f32, stroke));

        let fg = Color32::from_rgb(0x18, 0x1B, 0x24);
        painter.rect_filled(
            Rect::from_center_size(c + Vec2::new(-2.4, 0.0), Vec2::new(3.0, 4.0)),
            CornerRadius::ZERO,
            fg,
        );
        painter.add(Shape::convex_polygon(
            vec![
                c + Vec2::new(-1.0, -2.0),
                c + Vec2::new(2.2, -4.2),
                c + Vec2::new(2.2, 4.2),
                c + Vec2::new(-1.0, 2.0),
            ],
            fg,
            Stroke::NONE,
        ));
        if muted {
            painter.line_segment(
                [c + Vec2::new(-4.5, -4.5), c + Vec2::new(4.5, 4.5)],
                Stroke::new(1.6_f32, Color32::from_rgb(0xC9, 0x2A, 0x2A)),
            );
        } else {
            painter.line_segment(
                [c + Vec2::new(4.0, -2.5), c + Vec2::new(4.0, 2.5)],
                Stroke::new(1.2_f32, Color32::from_rgb(0x1B, 0x6E, 0x24)),
            );
        }
    }
    response.on_hover_text(if muted { "Unmute" } else { "Mute" })
}

/// Draws a glossy Winamp 5.x Modern rounded silver capsule toggle pill (`PL`, `ART`, `SHF`, `REP`).
pub fn draw_chrome_capsule(ui: &mut Ui, label: &str, active: bool, tooltip: &str) -> Response {
    let width = (label.len() as f32 * 6.0 + 18.0).max(32.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 17.0), Sense::click());
    let pressed = response.is_pointer_button_down_on();

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let rad = CornerRadius::same(8);
        let fill_bot = if pressed {
            CHROME_BOT
        } else if response.hovered() {
            CHROME_TOP
        } else {
            CHROME_MID
        };
        painter.rect_filled(rect, rad, fill_bot);
        // Glossy top sheen.
        let top_half = Rect::from_min_max(
            rect.min + Vec2::new(2.0, 1.0),
            Pos2::new(rect.right() - 2.0, rect.center().y),
        );
        painter.rect_filled(
            top_half,
            CornerRadius {
                nw: 6,
                ne: 6,
                sw: 0,
                se: 0,
            },
            CHROME_TOP.linear_multiply(0.9),
        );

        let border = if active {
            SEEK_LIME
        } else if response.hovered() {
            GOLD_RAIL
        } else {
            DARK_BEVEL
        };
        painter.rect_stroke(rect, rad, Stroke::new(1.2_f32, border), StrokeKind::Inside);

        let text_x = rect.center().x + if active { 2.5 } else { 0.0 };
        if active {
            painter.circle_filled(
                Pos2::new(rect.left() + 6.5, rect.center().y),
                2.2,
                SEEK_LIME,
            );
        }
        painter.text(
            Pos2::new(text_x, rect.center().y),
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(8.5),
            Color32::from_rgb(0x14, 0x17, 0x20),
        );
    }

    response.on_hover_text(tooltip)
}

/// Draws a glossy Winamp 5.x Modern rounded silver capsule with a crisp vector transport icon.
pub fn draw_chrome_icon_capsule(
    ui: &mut Ui,
    icon: TransportIcon,
    active: bool,
    tooltip: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(34.0, 17.0), Sense::click());
    let pressed = response.is_pointer_button_down_on();

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let rad = CornerRadius::same(8);
        let fill_bot = if pressed {
            CHROME_BOT
        } else if response.hovered() {
            CHROME_TOP
        } else {
            CHROME_MID
        };
        painter.rect_filled(rect, rad, fill_bot);
        let top_half = Rect::from_min_max(
            rect.min + Vec2::new(2.0, 1.0),
            Pos2::new(rect.right() - 2.0, rect.center().y),
        );
        painter.rect_filled(
            top_half,
            CornerRadius {
                nw: 6,
                ne: 6,
                sw: 0,
                se: 0,
            },
            CHROME_TOP.linear_multiply(0.9),
        );
        let border = if active {
            SEEK_LIME
        } else if response.hovered() {
            GOLD_RAIL
        } else {
            DARK_BEVEL
        };
        painter.rect_stroke(rect, rad, Stroke::new(1.2_f32, border), StrokeKind::Inside);

        let c = rect.center()
            + if pressed {
                Vec2::new(0.5, 0.5)
            } else {
                Vec2::ZERO
            };
        let fg = Color32::from_rgb(0x14, 0x17, 0x20);
        if matches!(icon, TransportIcon::Eject) {
            painter.add(Shape::convex_polygon(
                vec![
                    c + Vec2::new(0.0, -4.0),
                    c + Vec2::new(4.5, 0.8),
                    c + Vec2::new(-4.5, 0.8),
                ],
                fg,
                Stroke::NONE,
            ));
            painter.rect_filled(
                Rect::from_center_size(c + Vec2::new(0.0, 3.0), Vec2::new(9.0, 1.8)),
                CornerRadius::ZERO,
                fg,
            );
        }
    }

    response.on_hover_text(tooltip)
}

/// Draws a recessed Winamp Modern seek/volume/balance groove with glossy silver capsule thumb.
pub fn draw_winamp_rail_slider(
    ui: &mut Ui,
    id: Id,
    value: &mut f32,
    range: RangeInclusive<f32>,
    centered: bool,
    width: f32,
) -> Response {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(f32::EPSILON);

    let (rect, mut response) =
        ui.allocate_exact_size(Vec2::new(width.max(54.0), 16.0), Sense::click_and_drag());
    let _ = id;

    if (response.clicked() || response.dragged())
        && let Some(pos) = response.interact_pointer_pos()
    {
        let frac = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        let new_val = min + frac * span;
        if (new_val - *value).abs() > 0.0001 {
            *value = new_val;
            response.mark_changed();
        }
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let trough = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), 6.0));
        painter.rect_filled(
            trough,
            CornerRadius::same(3),
            Color32::from_rgb(0x0B, 0x0E, 0x13),
        );
        painter.rect_stroke(
            trough,
            CornerRadius::same(3),
            Stroke::new(1.0_f32, STEEL_EDGE.linear_multiply(0.35)),
            StrokeKind::Inside,
        );

        let frac = ((*value - min) / span).clamp(0.0, 1.0);
        let inner = trough.shrink(1.5);

        if centered {
            let mid_x = inner.center().x;
            painter.line_segment(
                [
                    Pos2::new(mid_x, trough.top() - 2.0),
                    Pos2::new(mid_x, trough.bottom() + 2.0),
                ],
                Stroke::new(1.0_f32, GOLD_RAIL.linear_multiply(0.6)),
            );
            let target_x = inner.left() + inner.width() * frac;
            let bar = Rect::from_min_max(
                Pos2::new(mid_x.min(target_x), inner.top()),
                Pos2::new(mid_x.max(target_x), inner.bottom()),
            );
            if bar.width() > 0.5 {
                painter.rect_filled(bar, CornerRadius::same(2), ACCENT_AMBER);
            }
        } else {
            let fill_w = inner.width() * frac;
            if fill_w > 0.5 {
                let bar =
                    Rect::from_min_max(inner.min, Pos2::new(inner.left() + fill_w, inner.bottom()));
                painter.rect_filled(bar, CornerRadius::same(2), SEEK_LIME);
            }
        }

        // Glossy horizontal chrome pill thumb.
        let thumb_w = 18.0;
        let thumb_h = 9.0;
        let thumb_x = (rect.left() + rect.width() * frac)
            .clamp(rect.left() + thumb_w * 0.5, rect.right() - thumb_w * 0.5);
        let thumb = Rect::from_center_size(
            Pos2::new(thumb_x, rect.center().y),
            Vec2::new(thumb_w, thumb_h),
        );
        let rad = CornerRadius::same(4);
        painter.rect_filled(
            thumb,
            rad,
            if response.hovered() || response.dragged() {
                CHROME_TOP
            } else {
                CHROME_MID
            },
        );
        painter.rect_filled(
            Rect::from_min_max(
                thumb.min + Vec2::new(2.0, 1.0),
                Pos2::new(thumb.right() - 2.0, thumb.center().y),
            ),
            CornerRadius::same(2),
            CHROME_TOP,
        );
        painter.rect_stroke(
            thumb,
            rad,
            Stroke::new(
                1.0_f32,
                if response.hovered() || response.dragged() {
                    GOLD_RAIL
                } else {
                    DARK_BEVEL
                },
            ),
            StrokeKind::Inside,
        );
    }

    response
}

/// Draws a classic Winamp Modern vertical EQ fader (`-12 dB .. +12 dB`).
pub fn draw_vertical_eq_slider(ui: &mut Ui, id: Id, value_db: &mut f32, label: &str) -> Response {
    let total = Vec2::new(26.0, 114.0);
    let (rect, mut response) = ui.allocate_exact_size(total, Sense::click_and_drag());
    let _ = id;

    let slot_top = rect.top() + 8.0;
    let slot_bot = rect.bottom() - 20.0;
    let slot_h = (slot_bot - slot_top).max(1.0);

    if (response.clicked() || response.dragged())
        && let Some(pos) = response.interact_pointer_pos()
    {
        let frac = (1.0 - (pos.y - slot_top) / slot_h).clamp(0.0, 1.0);
        *value_db = -12.0 + frac * 24.0;
        response.mark_changed();
    }
    if response.double_clicked() {
        *value_db = 0.0;
        response.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let mid_x = rect.center().x;
        let mid_y = slot_top + slot_h * 0.5;

        // 0 dB center line tick.
        painter.line_segment(
            [Pos2::new(mid_x - 8.0, mid_y), Pos2::new(mid_x + 8.0, mid_y)],
            Stroke::new(1.0_f32, STEEL_EDGE.linear_multiply(0.5)),
        );

        // Recessed vertical groove.
        let groove = Rect::from_min_max(
            Pos2::new(mid_x - 2.5, slot_top),
            Pos2::new(mid_x + 2.5, slot_bot),
        );
        painter.rect_filled(
            groove,
            CornerRadius::same(2),
            Color32::from_rgb(0x09, 0x0C, 0x10),
        );
        painter.rect_stroke(
            groove,
            CornerRadius::same(2),
            Stroke::new(1.0_f32, DARK_BEVEL),
            StrokeKind::Inside,
        );

        // Silver vertical pill thumb.
        let frac = ((*value_db + 12.0) / 24.0).clamp(0.0, 1.0);
        let thumb_y = slot_bot - frac * slot_h;
        let thumb = Rect::from_center_size(Pos2::new(mid_x, thumb_y), Vec2::new(11.0, 18.0));
        painter.rect_filled(
            thumb,
            CornerRadius::same(5),
            if response.hovered() || response.dragged() {
                CHROME_TOP
            } else {
                CHROME_MID
            },
        );
        painter.rect_filled(
            Rect::from_min_max(
                thumb.min + Vec2::new(2.0, 2.0),
                Pos2::new(thumb.center().x, thumb.bottom() - 2.0),
            ),
            CornerRadius::same(3),
            CHROME_TOP,
        );
        painter.rect_stroke(
            thumb,
            CornerRadius::same(5),
            Stroke::new(
                1.0_f32,
                if response.hovered() || response.dragged() {
                    GOLD_RAIL
                } else {
                    DARK_BEVEL
                },
            ),
            StrokeKind::Inside,
        );

        painter.text(
            Pos2::new(mid_x, rect.bottom() - 8.0),
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(7.5),
            CHROME_TOP.linear_multiply(0.85),
        );
    }

    response.on_hover_text(format!(
        "{label}: {:+.1} dB (double-click to reset)",
        *value_db
    ))
}

/// Draws a compact retro status or toggle pill (amber when active, dim metal when inactive).
pub fn draw_lcd_pill(ui: &mut Ui, label: &str, active: bool) -> Response {
    let desired = Vec2::new((label.len() as f32 * 6.4 + 12.0).max(26.0), 16.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let (fill, border, text_color) = if active {
            (AMBER_BG, ACCENT_AMBER, ACCENT_AMBER)
        } else if response.hovered() {
            (STEEL_TOP, GOLD_RAIL, CHROME_TOP)
        } else {
            (DARK_BEVEL, Color32::from_rgb(0x45, 0x4B, 0x62), TEXT_MUTED)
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
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(8.5),
            text_color,
        );
    }

    response
}

/// Draws a prominent lime-accented primary action pill.
pub fn draw_primary_pill(ui: &mut Ui, label: &str) -> Response {
    let desired = Vec2::new((label.len() as f32 * 6.6 + 14.0).max(40.0), 17.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let (fill, border, fg) = if response.hovered() {
            (Color32::from_rgb(0x0E, 0x35, 0x16), SEEK_LIME, SEEK_LIME)
        } else {
            (LCD_PILL_BG, LCD_PRIMARY.linear_multiply(0.85), LCD_PRIMARY)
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
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(8.5),
            fg,
        );
    }

    response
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
