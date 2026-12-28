use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::config::AppSettings;
use crate::state::{LayoutState, PlaybackState, PlaybackStatus, SpotifyConnectionState};
use crate::theme::{
    self, ACCENT_AMBER, AMBER_BG, CHASSIS_BG, CHASSIS_RAISED, DARK_BEVEL, LCD_BG, LCD_DIM,
    LCD_PILL_BG, LCD_PRIMARY, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::ui::settings::{self, SettingsActions};
use crate::ui::visualizer::{self, VisualizerState};

/// User actions emitted by the Transport Deck during a frame.
#[derive(Debug, Default)]
pub struct DeckActions {
    pub prev_track: bool,
    pub play: bool,
    pub pause: bool,
    pub stop: bool,
    pub next_track: bool,
    pub seek_fraction: Option<f32>,
    pub toggle_shuffle: bool,
    pub cycle_repeat: bool,
    pub volume_committed: bool,
    pub dismiss_notice: bool,
    pub open_settings: bool,
    pub settings_actions: SettingsActions,
    pub settings_changed: bool,
    pub settings_committed: bool,
}

/// Renders either the full Transport Deck or the compact WindowShade mini bar.
#[allow(clippy::too_many_arguments)]
pub fn render(
    ui: &mut Ui,
    layout: &mut LayoutState,
    playback: &mut PlaybackState,
    settings: &mut AppSettings,
    spotify_state: &SpotifyConnectionState,
    client_id_input: &mut String,
    status_notice: Option<&str>,
    visualizer: &VisualizerState,
    marquee_text: &str,
    marquee_offset: f32,
) -> DeckActions {
    let mut actions = DeckActions::default();

    if layout.mini_mode && layout.docked_mode {
        render_windowshade_bar(ui, layout, playback, visualizer, marquee_text, &mut actions);
        return actions;
    }

    render_top_bar(ui, layout, playback.status);
    ui.add_space(4.0);
    render_lcd_panel(ui, playback, marquee_text, marquee_offset);
    ui.add_space(5.0);
    render_seek_bar(ui, playback, &mut actions);
    ui.add_space(5.0);
    render_controls_row(ui, playback, &mut actions);
    ui.add_space(4.0);
    render_volume_balance_row(ui, playback, &mut actions);

    if should_show_status_strip(spotify_state, status_notice) {
        ui.add_space(4.0);
        render_status_strip(ui, spotify_state, status_notice, &mut actions);
    }

    if layout.docked_mode && layout.any_docked_module_open() {
        ui.add_space(6.0);
        render_docked_modules(
            ui,
            layout,
            playback.status,
            settings,
            spotify_state,
            client_id_input,
            visualizer,
            &mut actions,
        );
    }

    actions
}

fn should_show_status_strip(
    spotify_state: &SpotifyConnectionState,
    status_notice: Option<&str>,
) -> bool {
    status_notice.is_some() || !matches!(spotify_state, SpotifyConnectionState::Disconnected)
}

fn render_status_strip(
    ui: &mut Ui,
    spotify_state: &SpotifyConnectionState,
    status_notice: Option<&str>,
    actions: &mut DeckActions,
) {
    let (label, color, is_notice) = if let Some(notice) = status_notice {
        (notice.to_string(), ACCENT_AMBER, true)
    } else {
        match spotify_state {
            SpotifyConnectionState::Authorizing { .. } => (
                "Spotify auth open in browser — waiting for callback...".to_string(),
                ACCENT_AMBER,
                false,
            ),
            SpotifyConnectionState::Connected {
                user_name,
                device_name,
            } => {
                let dev = device_name.as_deref().unwrap_or("No active device");
                (format!("Spotify: {user_name} • {dev}"), LCD_PRIMARY, false)
            }
            SpotifyConnectionState::Error(err) => (err.clone(), ACCENT_AMBER, false),
            SpotifyConnectionState::Disconnected => return,
        }
    };

    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 16.0), Sense::click());
    if resp.clicked() {
        if is_notice {
            actions.dismiss_notice = true;
        } else {
            actions.open_settings = true;
        }
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(2), LCD_BG);
        painter.rect_stroke(
            rect,
            CornerRadius::same(2),
            Stroke::new(1.0_f32, DARK_BEVEL),
            StrokeKind::Inside,
        );
        let clipped = painter.with_clip_rect(rect.shrink2(Vec2::new(6.0, 0.0)));
        clipped.text(
            Pos2::new(rect.left() + 6.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::monospace(8.5),
            color,
        );
    }
    resp.on_hover_text(if is_notice {
        "Click to dismiss"
    } else {
        "Click to open Spotify Settings (CFG)"
    });
}

fn render_top_bar(ui: &mut Ui, layout: &mut LayoutState, status: PlaybackStatus) {
    let available_width = ui.available_width();
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(available_width, 20.0), Sense::hover());

    if ui.is_rect_visible(bar_rect) {
        theme::paint_beveled_rect(ui.painter(), bar_rect, DARK_BEVEL, true);

        let led_color = match status {
            PlaybackStatus::Playing => LCD_PRIMARY,
            PlaybackStatus::Paused => ACCENT_AMBER,
            PlaybackStatus::Stopped => Color32::from_rgb(0x4E, 0x54, 0x60),
        };
        let led_center = Pos2::new(bar_rect.left() + 10.0, bar_rect.center().y);
        ui.painter().circle_filled(led_center, 3.5, led_color);

        ui.painter().text(
            Pos2::new(bar_rect.left() + 20.0, bar_rect.center().y),
            Align2::LEFT_CENTER,
            "AMPBEAR",
            FontId::monospace(10.5),
            ACCENT_AMBER,
        );
    }

    let toggles_rect = Rect::from_min_max(
        Pos2::new(bar_rect.right() - 228.0, bar_rect.top() + 2.0),
        Pos2::new(bar_rect.right() - 3.0, bar_rect.bottom() - 2.0),
    );
    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(toggles_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if theme::draw_lcd_pill(ui, "_", layout.mini_mode)
                .on_hover_text("Toggle WindowShade Mini-Player")
                .clicked()
            {
                layout.toggle_mini();
            }
            let mode_label = if layout.docked_mode { "DCK" } else { "FLT" };
            if theme::draw_lcd_pill(ui, mode_label, !layout.docked_mode)
                .on_hover_text("Toggle Docked (Wayland-safe) vs Floating Viewports")
                .clicked()
            {
                layout.toggle_docked();
            }
            if theme::draw_lcd_pill(ui, "CFG", layout.show_settings)
                .on_hover_text("Toggle Settings & Spotify panel")
                .clicked()
            {
                layout.toggle_cfg();
            }
            if theme::draw_lcd_pill(ui, "ART", layout.show_art)
                .on_hover_text("Toggle Album Art panel")
                .clicked()
            {
                layout.toggle_art();
            }
            if theme::draw_lcd_pill(ui, "LIB", layout.show_library)
                .on_hover_text("Toggle Library panel")
                .clicked()
            {
                layout.toggle_lib();
            }
            if theme::draw_lcd_pill(ui, "VIS", layout.show_visualizer)
                .on_hover_text("Toggle Spectrum Visualizer panel")
                .clicked()
            {
                layout.toggle_vis();
            }
        },
    );
}

fn render_lcd_panel(
    ui: &mut Ui,
    playback: &PlaybackState,
    marquee_text: &str,
    marquee_offset: f32,
) {
    let available_width = ui.available_width();
    let (lcd_rect, _) = ui.allocate_exact_size(Vec2::new(available_width, 58.0), Sense::hover());

    if !ui.is_rect_visible(lcd_rect) {
        return;
    }

    let painter = ui.painter();
    theme::paint_beveled_rect(painter, lcd_rect, LCD_BG, true);

    let divider_x = lcd_rect.left() + 108.0;
    painter.line_segment(
        [
            Pos2::new(divider_x, lcd_rect.top() + 7.0),
            Pos2::new(divider_x, lcd_rect.bottom() - 7.0),
        ],
        Stroke::new(1.0_f32, LCD_DIM),
    );

    let glyph = match playback.status {
        PlaybackStatus::Playing => "▶",
        PlaybackStatus::Paused => "❚❚",
        PlaybackStatus::Stopped => "■",
    };
    let glyph_color = match playback.status {
        PlaybackStatus::Playing => LCD_PRIMARY,
        PlaybackStatus::Paused => ACCENT_AMBER,
        PlaybackStatus::Stopped => LCD_DIM,
    };

    painter.text(
        Pos2::new(lcd_rect.left() + 10.0, lcd_rect.top() + 16.0),
        Align2::LEFT_CENTER,
        glyph,
        FontId::monospace(10.0),
        glyph_color,
    );
    painter.text(
        Pos2::new(lcd_rect.left() + 10.0, lcd_rect.top() + 43.0),
        Align2::LEFT_CENTER,
        format!("/ {}", playback.formatted_duration()),
        FontId::monospace(9.5),
        LCD_PRIMARY.linear_multiply(0.7),
    );
    painter.text(
        Pos2::new(divider_x - 8.0, lcd_rect.top() + 24.0),
        Align2::RIGHT_CENTER,
        playback.formatted_elapsed(),
        FontId::monospace(23.0),
        LCD_PRIMARY,
    );

    let marquee_rect = Rect::from_min_max(
        Pos2::new(divider_x + 8.0, lcd_rect.top() + 7.0),
        Pos2::new(lcd_rect.right() - 8.0, lcd_rect.top() + 29.0),
    );
    let clipped = painter.with_clip_rect(marquee_rect);
    let font = FontId::monospace(12.0);
    let galley = clipped.layout_no_wrap(marquee_text.to_string(), font.clone(), LCD_PRIMARY);
    let text_width = galley.size().x;
    let avail_w = marquee_rect.width();

    if text_width <= avail_w {
        clipped.galley(
            Pos2::new(
                marquee_rect.left(),
                marquee_rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            LCD_PRIMARY,
        );
    } else {
        let gap = 36.0;
        let cycle = text_width + gap;
        let shift = marquee_offset.rem_euclid(cycle);
        let y = marquee_rect.center().y - galley.size().y * 0.5;
        let first_x = marquee_rect.left() - shift;
        clipped.text(
            Pos2::new(first_x, y),
            Align2::LEFT_TOP,
            marquee_text,
            font.clone(),
            LCD_PRIMARY,
        );
        clipped.text(
            Pos2::new(first_x + cycle, y),
            Align2::LEFT_TOP,
            marquee_text,
            font,
            LCD_PRIMARY,
        );
    }

    let pills_rect = Rect::from_min_max(
        Pos2::new(divider_x + 8.0, lcd_rect.top() + 34.0),
        Pos2::new(lcd_rect.right() - 8.0, lcd_rect.bottom() - 7.0),
    );
    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(pills_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            theme::draw_spec_badge(ui, &playback.track.bitrate_label(), ACCENT_AMBER, AMBER_BG);
            theme::draw_spec_badge(
                ui,
                &playback.track.sample_rate_label(),
                ACCENT_AMBER,
                AMBER_BG,
            );
            theme::draw_spec_badge(ui, playback.track.channel_label(), LCD_PRIMARY, LCD_PILL_BG);
            theme::draw_spec_badge(
                ui,
                playback.track.source.pill_label(),
                TEXT_MUTED,
                DARK_BEVEL,
            );
        },
    );
}

fn render_seek_bar(ui: &mut Ui, playback: &PlaybackState, actions: &mut DeckActions) {
    let available_width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(available_width, 14.0), Sense::click_and_drag());

    if (response.clicked() || response.drag_stopped())
        && let Some(pos) = response.interact_pointer_pos()
    {
        let frac = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        actions.seek_fraction = Some(frac);
    }

    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter();
    let trough = rect.shrink2(Vec2::new(0.0, 3.0));
    theme::paint_beveled_rect(painter, trough, LCD_BG, true);

    let frac = if response.dragged() {
        response
            .interact_pointer_pos()
            .map(|p| ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0))
            .unwrap_or_else(|| playback.progress_fraction())
    } else {
        playback.progress_fraction()
    };

    let fill_w = (trough.width() - 2.0) * frac;
    if fill_w > 0.0 {
        let fill_rect = Rect::from_min_max(
            Pos2::new(trough.left() + 1.0, trough.top() + 1.0),
            Pos2::new(trough.left() + 1.0 + fill_w, trough.bottom() - 1.0),
        );
        painter.rect_filled(fill_rect, CornerRadius::same(1), LCD_PRIMARY);
    }

    let thumb_x = trough.left() + trough.width() * frac;
    let thumb_rect = Rect::from_center_size(
        Pos2::new(
            thumb_x.clamp(rect.left() + 5.0, rect.right() - 5.0),
            rect.center().y,
        ),
        Vec2::new(10.0, 12.0),
    );
    let thumb_fill = if response.hovered() || response.dragged() {
        ACCENT_AMBER
    } else {
        CHASSIS_RAISED
    };
    theme::paint_beveled_rect(painter, thumb_rect, thumb_fill, false);
}

fn render_controls_row(ui: &mut Ui, playback: &PlaybackState, actions: &mut DeckActions) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if theme::draw_transport_button(ui, "|<", "Previous / Restart track", false).clicked() {
            actions.prev_track = true;
        }
        if theme::draw_transport_button(ui, ">", "Play", playback.status == PlaybackStatus::Playing)
            .clicked()
        {
            actions.play = true;
        }
        if theme::draw_transport_button(
            ui,
            "||",
            "Pause",
            playback.status == PlaybackStatus::Paused,
        )
        .clicked()
        {
            actions.pause = true;
        }
        if theme::draw_transport_button(
            ui,
            "[]",
            "Stop",
            playback.status == PlaybackStatus::Stopped,
        )
        .clicked()
        {
            actions.stop = true;
        }
        if theme::draw_transport_button(ui, ">|", "Next track", false).clicked() {
            actions.next_track = true;
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if theme::draw_lcd_pill(ui, playback.repeat.label(), playback.repeat.is_active())
                .on_hover_text("Cycle repeat mode (Off / All / One)")
                .clicked()
            {
                actions.cycle_repeat = true;
            }
            if theme::draw_lcd_pill(ui, "SHF", playback.shuffle)
                .on_hover_text("Toggle shuffle")
                .clicked()
            {
                actions.toggle_shuffle = true;
            }
        });
    });
}

fn render_volume_balance_row(ui: &mut Ui, playback: &mut PlaybackState, actions: &mut DeckActions) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;

        ui.label(
            RichText::new("VOL")
                .monospace()
                .size(10.0)
                .color(TEXT_MUTED),
        );
        let vol_resp = ui.add(
            egui::Slider::new(&mut playback.volume, 0.0..=1.0)
                .show_value(false)
                .trailing_fill(true),
        );
        if vol_resp.changed() {
            actions.settings_changed = true;
        }
        if vol_resp.drag_stopped() {
            actions.settings_committed = true;
            actions.volume_committed = true;
        }
        ui.label(
            RichText::new(format!("{:3}%", (playback.volume * 100.0).round() as u32))
                .monospace()
                .size(10.0)
                .color(LCD_PRIMARY),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;

            let bal_label = if playback.balance.abs() < 0.02 {
                "C".to_string()
            } else if playback.balance < 0.0 {
                format!("L{}", (playback.balance.abs() * 100.0).round() as u32)
            } else {
                format!("R{}", (playback.balance * 100.0).round() as u32)
            };
            ui.label(
                RichText::new(bal_label)
                    .monospace()
                    .size(10.0)
                    .color(ACCENT_AMBER),
            );

            let bal_resp = ui
                .add(egui::Slider::new(&mut playback.balance, -1.0..=1.0).show_value(false))
                .on_hover_text("Balance (double-click to center)");
            if bal_resp.double_clicked() {
                playback.balance = 0.0;
                actions.settings_changed = true;
                actions.settings_committed = true;
            } else {
                if bal_resp.changed() {
                    actions.settings_changed = true;
                }
                if bal_resp.drag_stopped() {
                    actions.settings_committed = true;
                }
            }

            ui.label(
                RichText::new("BAL")
                    .monospace()
                    .size(10.0)
                    .color(TEXT_MUTED),
            );
        });
    });
}

/// Renders the compact single-row WindowShade Mini-Player strip.
pub fn render_windowshade_bar(
    ui: &mut Ui,
    layout: &mut LayoutState,
    playback: &PlaybackState,
    visualizer: &VisualizerState,
    marquee_text: &str,
    actions: &mut DeckActions,
) {
    let available_width = ui.available_width();
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(available_width, 28.0), Sense::hover());
    if ui.is_rect_visible(bar_rect) {
        theme::paint_beveled_rect(ui.painter(), bar_rect, DARK_BEVEL, true);
    }

    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(bar_rect.shrink2(Vec2::new(4.0, 3.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if theme::draw_transport_button(ui, "|<", "Previous", false).clicked() {
                actions.prev_track = true;
            }
            if playback.status == PlaybackStatus::Playing {
                if theme::draw_transport_button(ui, "||", "Pause", true).clicked() {
                    actions.pause = true;
                }
            } else if theme::draw_transport_button(ui, ">", "Play", false).clicked() {
                actions.play = true;
            }
            if theme::draw_transport_button(ui, "[]", "Stop", false).clicked() {
                actions.stop = true;
            }
            if theme::draw_transport_button(ui, ">|", "Next", false).clicked() {
                actions.next_track = true;
            }

            visualizer::render_mini_meter(ui, visualizer);

            ui.label(
                RichText::new(playback.formatted_elapsed())
                    .monospace()
                    .size(12.0)
                    .color(LCD_PRIMARY),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(marquee_text)
                        .monospace()
                        .size(10.5)
                        .color(TEXT_PRIMARY),
                )
                .truncate(),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::draw_lcd_pill(ui, "+", true)
                    .on_hover_text("Restore full Transport Deck")
                    .clicked()
                {
                    layout.toggle_mini();
                }
            });
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn render_docked_modules(
    ui: &mut Ui,
    layout: &mut LayoutState,
    status: PlaybackStatus,
    settings: &mut AppSettings,
    spotify_state: &SpotifyConnectionState,
    client_id_input: &mut String,
    visualizer: &VisualizerState,
    actions: &mut DeckActions,
) {
    if layout.show_visualizer {
        let vis_label = match status {
            PlaybackStatus::Playing => "LIVE 20-BAND",
            PlaybackStatus::Paused => "PAUSED",
            PlaybackStatus::Stopped => "IDLE",
        };
        visualizer::render(ui, visualizer, vis_label);
        ui.add_space(4.0);
    }

    if layout.show_settings {
        actions.settings_actions =
            settings::render(ui, settings, layout, spotify_state, client_id_input);
        ui.add_space(4.0);
    }

    render_phase4_placeholder(
        ui,
        layout.show_library,
        "LIBRARY",
        "Phase 4 — Playlists, Daily Mixes, Radio, and Local tabs",
    );
    render_phase4_placeholder(
        ui,
        layout.show_art,
        "ALBUM ART",
        "Phase 4 — High-res LRU cover cache & optional Canvas feed",
    );
}

pub fn render_phase4_placeholder(ui: &mut Ui, visible: bool, title: &str, subtitle: &str) {
    if !visible {
        return;
    }
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 40.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        theme::paint_beveled_rect(painter, rect, LCD_BG, true);
        painter.text(
            Pos2::new(rect.left() + 10.0, rect.top() + 12.0),
            Align2::LEFT_CENTER,
            title,
            FontId::monospace(9.5),
            ACCENT_AMBER,
        );
        painter.text(
            Pos2::new(rect.left() + 10.0, rect.top() + 26.0),
            Align2::LEFT_CENTER,
            subtitle,
            FontId::monospace(9.5),
            TEXT_MUTED,
        );
        painter.rect_stroke(
            rect,
            CornerRadius::same(2),
            Stroke::new(1.0_f32, CHASSIS_BG),
            StrokeKind::Inside,
        );
    }
}

use egui::RichText;
