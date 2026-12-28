use egui::{Align2, CornerRadius, FontId, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::artwork::ArtCache;
use crate::config::AppSettings;
use crate::state::TrackMetadata;
use crate::theme::{self, ACCENT_AMBER, DARK_BEVEL, LCD_BG, LCD_PRIMARY, TEXT_MUTED, TEXT_PRIMARY};

/// User actions emitted by the Album Art (`ART`) pop-out / docked panel.
#[derive(Debug, Default)]
pub struct ArtActions {
    pub settings_changed: bool,
    pub settings_committed: bool,
}

/// Renders the high-res Album Art cover view with Canvas toggle.
pub fn render(
    ui: &mut Ui,
    track: &TrackMetadata,
    art_cache: &mut ArtCache,
    settings: &mut AppSettings,
) -> ArtActions {
    let mut actions = ArtActions::default();

    let frame = egui::Frame::new()
        .fill(LCD_BG)
        .stroke(Stroke::new(1.0_f32, DARK_BEVEL))
        .corner_radius(CornerRadius::same(2))
        .inner_margin(egui::Margin::same(8));

    frame.show(ui, |ui| {
        let side = ui.available_width().clamp(120.0, 260.0);
        ui.vertical_centered(|ui| {
            let tex_id = track
                .art_key
                .as_deref()
                .and_then(|key| art_cache.get(key))
                .map(|handle| handle.id());

            if let Some(id) = tex_id {
                ui.add(
                    egui::Image::new((id, Vec2::splat(side))).corner_radius(CornerRadius::same(2)),
                );
            } else {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
                if ui.is_rect_visible(rect) {
                    let painter = ui.painter();
                    theme::paint_beveled_rect(painter, rect, DARK_BEVEL, true);
                    painter.rect_stroke(
                        rect.shrink(6.0),
                        CornerRadius::same(2),
                        Stroke::new(1.0_f32, LCD_PRIMARY.linear_multiply(0.35)),
                        StrokeKind::Inside,
                    );
                    painter.text(
                        rect.center() - Vec2::new(0.0, 8.0),
                        Align2::CENTER_CENTER,
                        "AMPBEAR",
                        FontId::monospace(14.0),
                        ACCENT_AMBER,
                    );
                    painter.text(
                        rect.center() + Vec2::new(0.0, 10.0),
                        Align2::CENTER_CENTER,
                        "NO COVER ART",
                        FontId::monospace(9.5),
                        TEXT_MUTED,
                    );
                }
            }

            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    RichText::new(&track.title)
                        .monospace()
                        .size(10.5)
                        .color(LCD_PRIMARY),
                )
                .truncate(),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(if track.album.is_empty() {
                        track.artist.clone()
                    } else {
                        format!("{} — {}", track.artist, track.album)
                    })
                    .monospace()
                    .size(9.0)
                    .color(TEXT_PRIMARY),
                )
                .truncate(),
            );

            ui.add_space(4.0);
            let canvas_label = if settings.canvas_enabled {
                "CANVAS: ON"
            } else {
                "CANVAS: OFF"
            };
            if theme::draw_lcd_pill(ui, canvas_label, settings.canvas_enabled)
                .on_hover_text("Toggle optional Spotify Canvas video feed flag")
                .clicked()
            {
                settings.canvas_enabled = !settings.canvas_enabled;
                actions.settings_changed = true;
                actions.settings_committed = true;
            }
        });
    });

    actions
}
