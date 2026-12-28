use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind,
    TextureHandle, Ui, Vec2,
};

use crate::artwork::ArtCache;
use crate::config::AppSettings;
use crate::state::{
    ConfigTab, EqState, LayoutState, LibraryState, PlaybackState, PlaybackStatus, ReceiverStatus,
    SpotifyConnectionState, SpotifyDevice,
};
use crate::theme::{
    self, ACCENT_AMBER, CHROME_TOP, DARK_BEVEL, DRAWER_BG, GOLD_RAIL, LCD_BG, LCD_DIM, LCD_GLASS,
    LCD_GRID, LCD_TICKER_BG, SEEK_LIME, STEEL_BOT, STEEL_EDGE, STEEL_MID, STEEL_TOP, TEXT_MUTED,
    TEXT_PRIMARY, TITLE_BAR_BG, TransportIcon,
};
use crate::ui::art::{self, ArtActions};
use crate::ui::library::{self, LibraryActions};
use crate::ui::settings::{self, SettingsActions};
use crate::ui::visualizer::{self, BAND_COUNT, VisualizerState};

/// User actions emitted by the Winamp 5.x Modern deck during a frame.
#[derive(Debug, Default)]
pub struct DeckActions {
    pub prev_track: bool,
    pub play: bool,
    pub pause: bool,
    pub stop: bool,
    pub next_track: bool,
    pub open_file: bool,
    pub browse_folder: bool,
    pub rescan_local: bool,
    pub quit: bool,
    pub seek_fraction: Option<f32>,
    pub toggle_shuffle: bool,
    pub cycle_repeat: bool,
    pub toggle_mute: bool,
    pub toggle_mini: bool,
    pub volume_changed: bool,
    pub volume_committed: bool,
    pub dismiss_notice: bool,
    pub open_config_tab: Option<ConfigTab>,
    pub sync_spotify: bool,
    pub copy_auth_url: Option<String>,
    pub settings_actions: SettingsActions,
    pub library_actions: LibraryActions,
    pub art_actions: ArtActions,
    pub settings_changed: bool,
    pub settings_committed: bool,
}

/// Renders the fixed AmpBear (Winamp 5.x Modern style) top deck.
#[allow(clippy::too_many_arguments)]
pub fn render_deck_header(
    ui: &mut Ui,
    brand_icon: Option<&TextureHandle>,
    layout: &mut LayoutState,
    playback: &mut PlaybackState,
    muted: bool,
    spotify_state: &SpotifyConnectionState,
    status_notice: Option<&str>,
    visualizer: &VisualizerState,
    marquee_text: &str,
    marquee_offset: f32,
) -> DeckActions {
    let mut actions = DeckActions::default();

    if layout.mini_mode && layout.docked_mode {
        render_windowshade_bar(
            ui,
            brand_icon,
            playback,
            visualizer,
            marquee_text,
            &mut actions,
        );
        return actions;
    }

    let frame = egui::Frame::new()
        .fill(STEEL_MID)
        .stroke(Stroke::new(1.0_f32, DARK_BEVEL))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(0));

    frame.show(ui, |ui| {
        render_winamp_titlebar(ui, brand_icon, layout, playback.status, &mut actions);
        render_menu_bar(ui, layout, &mut actions);
        ui.add_space(2.0);

        ui.horizontal(|ui| {
            ui.add_space(6.0);
            let visor_w = (ui.available_width() - 56.0).max(320.0);
            render_lcd_visor(
                ui,
                visor_w,
                playback,
                visualizer,
                marquee_text,
                marquee_offset,
            );

            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.add_space(10.0);
                if theme::draw_chrome_capsule(
                    ui,
                    playback.repeat.label(),
                    playback.repeat.is_active(),
                    "Cycle repeat mode (Off / All / One)",
                )
                .clicked()
                {
                    actions.cycle_repeat = true;
                }
                ui.add_space(7.0);
                if theme::draw_chrome_capsule(ui, "SHF", playback.shuffle, "Toggle shuffle")
                    .clicked()
                {
                    actions.toggle_shuffle = true;
                }
            });
            ui.add_space(4.0);
        });

        ui.add_space(4.0);

        // Seek bar + right chrome capsule well (Vector Eject / PL / ART / VIS).
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            let right_well_w = 160.0;
            let seek_w = (ui.available_width() - right_well_w - 18.0).max(160.0);
            let mut seek_frac = playback.progress_fraction();
            let seek_resp = theme::draw_winamp_rail_slider(
                ui,
                ui.id().with("main_seek_rail"),
                &mut seek_frac,
                0.0..=1.0,
                false,
                seek_w,
            )
            .on_hover_text("Seek track");
            if seek_resp.clicked() || seek_resp.drag_stopped() {
                actions.seek_fraction = Some(seek_frac);
            }

            ui.add_space(4.0);
            let (well_rect, _) =
                ui.allocate_exact_size(Vec2::new(right_well_w, 21.0), Sense::hover());
            if ui.is_rect_visible(well_rect) {
                ui.painter().rect_filled(
                    well_rect,
                    CornerRadius::same(10),
                    Color32::from_rgb(0x16, 0x19, 0x22),
                );
                ui.painter().rect_stroke(
                    well_rect,
                    CornerRadius::same(10),
                    Stroke::new(1.0_f32, STEEL_EDGE.linear_multiply(0.35)),
                    StrokeKind::Inside,
                );
            }
            ui.allocate_new_ui(
                egui::UiBuilder::new()
                    .max_rect(well_rect.shrink2(Vec2::new(4.0, 2.0)))
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if theme::draw_chrome_icon_capsule(
                        ui,
                        TransportIcon::Eject,
                        false,
                        "Open local audio file...",
                    )
                    .clicked()
                    {
                        actions.open_file = true;
                    }
                    if theme::draw_chrome_capsule(
                        ui,
                        "PL",
                        layout.show_library,
                        "Toggle Playlist / Library",
                    )
                    .clicked()
                    {
                        layout.toggle_lib();
                    }
                    if theme::draw_chrome_capsule(ui, "ART", layout.show_art, "Toggle Album Art")
                        .clicked()
                    {
                        layout.toggle_art();
                    }
                    if theme::draw_chrome_capsule(
                        ui,
                        "VIS",
                        layout.show_visualizer,
                        "Toggle expanded Spectrum Analyzer",
                    )
                    .clicked()
                    {
                        layout.toggle_vis();
                    }
                },
            );
        });

        ui.add_space(4.0);

        // Bottom row: 5 circular chrome transport buttons + mute/volume + Spotify status + CONFIG + Bear emblem.
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.spacing_mut().item_spacing.x = 2.0;

            if theme::draw_chrome_circle_button(
                ui,
                TransportIcon::Prev,
                24.0,
                false,
                false,
                "Previous / Restart track",
            )
            .clicked()
            {
                actions.prev_track = true;
            }
            if theme::draw_chrome_circle_button(
                ui,
                TransportIcon::Play,
                29.0,
                true,
                playback.status == PlaybackStatus::Playing,
                "Play",
            )
            .clicked()
            {
                actions.play = true;
            }
            if theme::draw_chrome_circle_button(
                ui,
                TransportIcon::Pause,
                24.0,
                false,
                playback.status == PlaybackStatus::Paused,
                "Pause",
            )
            .clicked()
            {
                actions.pause = true;
            }
            if theme::draw_chrome_circle_button(
                ui,
                TransportIcon::Stop,
                24.0,
                false,
                playback.status == PlaybackStatus::Stopped,
                "Stop",
            )
            .clicked()
            {
                actions.stop = true;
            }
            if theme::draw_chrome_circle_button(
                ui,
                TransportIcon::Next,
                24.0,
                false,
                false,
                "Next track",
            )
            .clicked()
            {
                actions.next_track = true;
            }

            ui.add_space(8.0);
            if theme::draw_mute_circle_button(ui, muted).clicked() {
                actions.toggle_mute = true;
            }

            let vol_resp = theme::draw_winamp_rail_slider(
                ui,
                ui.id().with("main_vol_rail"),
                &mut playback.volume,
                0.0..=1.0,
                false,
                104.0,
            )
            .on_hover_text(format!(
                "Volume: {}%",
                (playback.volume * 100.0).round() as u32
            ));
            if vol_resp.changed() {
                actions.volume_changed = true;
                actions.settings_changed = true;
            }
            if vol_resp.drag_stopped() {
                actions.settings_committed = true;
                actions.volume_committed = true;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(8.0);
                ui.spacing_mut().item_spacing.x = 6.0;

                // Real AmpBear bear emblem (replaces the Winamp lightning bolt).
                let (bear_rect, bear_resp) =
                    ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                if bear_resp.clicked() {
                    actions.open_config_tab = Some(ConfigTab::Spotify);
                }
                if ui.is_rect_visible(bear_rect) {
                    let ring_col = if spotify_state.is_connected() {
                        SEEK_LIME
                    } else if bear_resp.hovered() {
                        ACCENT_AMBER
                    } else {
                        GOLD_RAIL
                    };
                    ui.painter()
                        .rect_filled(bear_rect, CornerRadius::same(4), DARK_BEVEL);
                    if let Some(tex) = brand_icon {
                        ui.painter().image(
                            tex.id(),
                            bear_rect.shrink(1.5),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    ui.painter().rect_stroke(
                        bear_rect,
                        CornerRadius::same(4),
                        Stroke::new(1.0_f32, ring_col),
                        StrokeKind::Inside,
                    );
                }
                bear_resp.on_hover_text("AmpBear — Spotify Connect Settings");

                // CONFIG sculpted tab toggle.
                let (cfg_rect, cfg_resp) =
                    ui.allocate_exact_size(Vec2::new(60.0, 20.0), Sense::click());
                if cfg_resp.clicked() {
                    layout.toggle_cfg();
                }
                if ui.is_rect_visible(cfg_rect) {
                    let painter = ui.painter();
                    let (t, m, b) = if layout.show_settings {
                        (STEEL_TOP, STEEL_MID, DRAWER_BG)
                    } else if cfg_resp.hovered() {
                        (STEEL_TOP, STEEL_MID, STEEL_BOT)
                    } else {
                        (STEEL_MID, STEEL_BOT, DARK_BEVEL)
                    };
                    theme::paint_metallic_surface(painter, cfg_rect, t, m, b, 3);
                    if layout.show_settings {
                        painter.line_segment(
                            [
                                Pos2::new(cfg_rect.left() + 6.0, cfg_rect.bottom() - 2.0),
                                Pos2::new(cfg_rect.right() - 6.0, cfg_rect.bottom() - 2.0),
                            ],
                            Stroke::new(1.5_f32, GOLD_RAIL),
                        );
                    }
                    painter.text(
                        cfg_rect.center(),
                        Align2::CENTER_CENTER,
                        "CONFIG",
                        FontId::monospace(8.5),
                        if layout.show_settings {
                            ACCENT_AMBER
                        } else {
                            CHROME_TOP
                        },
                    );
                }
                cfg_resp.on_hover_text("Toggle CONFIG drawer (Equalizer, Spotify, Audio)");

                // Quick Spotify status pill.
                match spotify_state {
                    SpotifyConnectionState::Disconnected => {
                        if theme::draw_lcd_pill(ui, "● SPOTIFY", false)
                            .on_hover_text("Connect Spotify OAuth PKCE")
                            .clicked()
                        {
                            actions.open_config_tab = Some(ConfigTab::Spotify);
                        }
                    }
                    SpotifyConnectionState::Authorizing { auth_url } => {
                        if theme::draw_lcd_pill(ui, "● AUTH...", true)
                            .on_hover_text("Waiting for browser auth — click to copy URL")
                            .clicked()
                        {
                            actions.copy_auth_url = Some(auth_url.clone());
                        }
                    }
                    SpotifyConnectionState::Connected {
                        user_name,
                        device_name,
                    } => {
                        let dev = device_name.as_deref().unwrap_or("idle");
                        if theme::draw_primary_pill(ui, "● SPOTIFY")
                            .on_hover_text(format!(
                                "Connected: {user_name} ({dev}) — click to sync"
                            ))
                            .clicked()
                        {
                            actions.sync_spotify = true;
                        }
                    }
                    SpotifyConnectionState::Error(err) => {
                        if theme::draw_lcd_pill(ui, "● ERR", true)
                            .on_hover_text(err)
                            .clicked()
                        {
                            actions.open_config_tab = Some(ConfigTab::Spotify);
                        }
                    }
                }
            });
        });

        ui.add_space(5.0);
    });

    if let Some(notice) = status_notice {
        ui.add_space(3.0);
        render_notice_toast(ui, notice, &mut actions);
    }

    actions
}

fn render_winamp_titlebar(
    ui: &mut Ui,
    brand_icon: Option<&TextureHandle>,
    layout: &mut LayoutState,
    status: PlaybackStatus,
    actions: &mut DeckActions,
) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 19.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter();
    painter.rect_filled(
        rect,
        CornerRadius {
            nw: 5,
            ne: 5,
            sw: 0,
            se: 0,
        },
        TITLE_BAR_BG,
    );

    // Mini real Bear emblem in top-left titlebar.
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 11.0, rect.center().y),
        Vec2::splat(13.0),
    );
    if let Some(tex) = brand_icon {
        painter.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        let led_col = match status {
            PlaybackStatus::Playing => SEEK_LIME,
            PlaybackStatus::Paused => ACCENT_AMBER,
            PlaybackStatus::Stopped => GOLD_RAIL,
        };
        painter.circle_filled(icon_rect.center(), 3.2, led_col);
    }

    // Twin iconic gold horizontal rails flanking centered "AMPBEAR".
    let title_center = rect.center().x - 12.0;
    let rail_col = Stroke::new(1.2_f32, GOLD_RAIL);
    let left_end = title_center - 38.0;
    let right_start = title_center + 38.0;
    let right_end = rect.right() - 66.0;
    for dy in [-2.5_f32, 0.5_f32, 3.5_f32] {
        painter.line_segment(
            [
                Pos2::new(rect.left() + 23.0, rect.center().y + dy),
                Pos2::new(left_end, rect.center().y + dy),
            ],
            rail_col,
        );
        if right_end > right_start {
            painter.line_segment(
                [
                    Pos2::new(right_start, rect.center().y + dy),
                    Pos2::new(right_end, rect.center().y + dy),
                ],
                rail_col,
            );
        }
    }

    painter.text(
        Pos2::new(title_center, rect.center().y),
        Align2::CENTER_CENTER,
        "AMPBEAR",
        FontId::monospace(9.5),
        CHROME_TOP,
    );

    let controls_rect = Rect::from_min_max(
        Pos2::new(rect.right() - 60.0, rect.top() + 1.5),
        Pos2::new(rect.right() - 4.0, rect.bottom() - 1.5),
    );
    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(controls_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if theme::draw_lcd_pill(ui, "_", layout.mini_mode)
                .on_hover_text("WindowShade mini mode")
                .clicked()
            {
                actions.toggle_mini = true;
            }
            let mode = if layout.docked_mode { "DCK" } else { "FLT" };
            if theme::draw_lcd_pill(ui, mode, !layout.docked_mode)
                .on_hover_text("Toggle Docked vs Floating OS windows")
                .clicked()
            {
                layout.toggle_docked();
            }
        },
    );
}

fn render_menu_bar(ui: &mut Ui, layout: &mut LayoutState, actions: &mut DeckActions) {
    let prev_bg = ui.style().visuals.widgets.inactive.bg_fill;
    let prev_stroke = ui.style().visuals.widgets.inactive.bg_stroke;
    let prev_weak = ui.style().visuals.widgets.inactive.weak_bg_fill;

    ui.style_mut().visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    ui.style_mut().visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    ui.style_mut().visuals.widgets.inactive.bg_stroke = Stroke::NONE;

    ui.horizontal(|ui| {
        ui.add_space(6.0);
        ui.spacing_mut().item_spacing.x = 10.0;

        ui.menu_button(
            RichText::new("File")
                .monospace()
                .size(9.5)
                .color(CHROME_TOP),
            |ui| {
                if ui.button("Open Audio File...").clicked() {
                    actions.open_file = true;
                    ui.close_menu();
                }
                if ui.button("Add Music Folder...").clicked() {
                    actions.browse_folder = true;
                    ui.close_menu();
                }
                if ui.button("Rescan Local Library").clicked() {
                    actions.rescan_local = true;
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Quit").clicked() {
                    actions.quit = true;
                    ui.close_menu();
                }
            },
        );

        ui.menu_button(
            RichText::new("Play")
                .monospace()
                .size(9.5)
                .color(CHROME_TOP),
            |ui| {
                if ui.button("Play").clicked() {
                    actions.play = true;
                    ui.close_menu();
                }
                if ui.button("Pause").clicked() {
                    actions.pause = true;
                    ui.close_menu();
                }
                if ui.button("Stop").clicked() {
                    actions.stop = true;
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Previous Track").clicked() {
                    actions.prev_track = true;
                    ui.close_menu();
                }
                if ui.button("Next Track").clicked() {
                    actions.next_track = true;
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Toggle Shuffle").clicked() {
                    actions.toggle_shuffle = true;
                    ui.close_menu();
                }
                if ui.button("Cycle Repeat").clicked() {
                    actions.cycle_repeat = true;
                    ui.close_menu();
                }
            },
        );

        ui.menu_button(
            RichText::new("Options")
                .monospace()
                .size(9.5)
                .color(CHROME_TOP),
            |ui| {
                if ui.button("Spotify Connect...").clicked() {
                    actions.open_config_tab = Some(ConfigTab::Spotify);
                    ui.close_menu();
                }
                if ui.button("Equalizer...").clicked() {
                    actions.open_config_tab = Some(ConfigTab::Equalizer);
                    ui.close_menu();
                }
                if ui.button("Audio & Folders...").clicked() {
                    actions.open_config_tab = Some(ConfigTab::Audio);
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Toggle Docked / Floating Viewports").clicked() {
                    layout.toggle_docked();
                    ui.close_menu();
                }
            },
        );

        ui.menu_button(
            RichText::new("View")
                .monospace()
                .size(9.5)
                .color(CHROME_TOP),
            |ui| {
                if ui.button("Playlist / Library (PL)").clicked() {
                    layout.toggle_lib();
                    ui.close_menu();
                }
                if ui.button("Album Art (ART)").clicked() {
                    layout.toggle_art();
                    ui.close_menu();
                }
                if ui.button("Big Spectrum Analyzer (VIS)").clicked() {
                    layout.toggle_vis();
                    ui.close_menu();
                }
                if ui.button("WindowShade Mini (_)").clicked() {
                    actions.toggle_mini = true;
                    ui.close_menu();
                }
            },
        );
    });

    ui.style_mut().visuals.widgets.inactive.bg_fill = prev_bg;
    ui.style_mut().visuals.widgets.inactive.weak_bg_fill = prev_weak;
    ui.style_mut().visuals.widgets.inactive.bg_stroke = prev_stroke;
}

fn paint_micro_pill(painter: &egui::Painter, pos: Pos2, text: &str, color: Color32) -> f32 {
    let w = (text.len() as f32 * 5.2 + 8.0).max(26.0);
    let rect = Rect::from_min_size(pos, Vec2::new(w, 12.0));
    painter.rect_filled(rect, CornerRadius::same(2), LCD_BG);
    painter.rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(0.9_f32, color.linear_multiply(0.55)),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::monospace(7.5),
        color,
    );
    w
}

/// Pure painter-based LCD visor (never mutates outer horizontal UI cursor!).
fn render_lcd_visor(
    ui: &mut Ui,
    width: f32,
    playback: &PlaybackState,
    visualizer: &VisualizerState,
    marquee_text: &str,
    marquee_offset: f32,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 64.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter();
    let rad = CornerRadius::same(7);
    painter.rect_filled(rect, rad, LCD_GLASS);
    painter.rect_stroke(
        rect,
        rad,
        Stroke::new(1.5_f32, DARK_BEVEL),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        rect.shrink(1.5),
        CornerRadius::same(6),
        Stroke::new(0.8_f32, STEEL_EDGE.linear_multiply(0.3)),
        StrokeKind::Inside,
    );

    let upper_bot = rect.bottom() - 21.0;

    // 1. State glyph + glowing lime clock.
    let glyph = match playback.status {
        PlaybackStatus::Playing => "▶",
        PlaybackStatus::Paused => "❚❚",
        PlaybackStatus::Stopped => "■",
    };
    painter.text(
        Pos2::new(rect.left() + 10.0, rect.top() + 20.0),
        Align2::LEFT_CENTER,
        glyph,
        FontId::monospace(9.5),
        if playback.status == PlaybackStatus::Playing {
            SEEK_LIME
        } else {
            LCD_DIM
        },
    );
    painter.text(
        Pos2::new(rect.left() + 22.0, rect.top() + 20.0),
        Align2::LEFT_CENTER,
        playback.formatted_elapsed(),
        FontId::monospace(21.0),
        SEEK_LIME,
    );

    // 2. Micro status badges (pure painter — zero layout side effects!).
    let mut bx = rect.left() + 100.0;
    let row1_y = rect.top() + 8.0;
    let row2_y = rect.top() + 23.0;
    if playback.track.bitrate_kbps > 0 {
        let kb = format!("{}K", playback.track.bitrate_kbps);
        bx += paint_micro_pill(painter, Pos2::new(bx, row1_y), &kb, ACCENT_AMBER) + 3.0;
    }
    let khz = format!("{}kHz", (playback.track.sample_rate_hz / 1000).max(1));
    bx += paint_micro_pill(painter, Pos2::new(bx, row1_y), &khz, ACCENT_AMBER) + 3.0;
    paint_micro_pill(
        painter,
        Pos2::new(bx, row1_y),
        playback.track.source.pill_label(),
        TEXT_MUTED,
    );

    let mut bx2 = rect.left() + 100.0;
    bx2 += paint_micro_pill(
        painter,
        Pos2::new(bx2, row2_y),
        playback.track.channel_label(),
        SEEK_LIME,
    ) + 3.0;
    if playback.shuffle {
        bx2 += paint_micro_pill(painter, Pos2::new(bx2, row2_y), "SHF", SEEK_LIME) + 3.0;
    }
    if playback.repeat.is_active() {
        paint_micro_pill(
            painter,
            Pos2::new(bx2, row2_y),
            playback.repeat.label(),
            SEEK_LIME,
        );
    }

    // 3. Center: Mirrored stereo BEAT meter (L ◀━━━ BEAT ━━━▶ R).
    let beat_left = rect.left() + 236.0;
    let spec_w = 104.0;
    let beat_right = (rect.right() - spec_w - 14.0).max(beat_left + 44.0);
    let beat_mid_x = (beat_left + beat_right) * 0.5;
    let energy_l = visualizer.bands[1..6].iter().sum::<f32>() / 5.0;
    let energy_r = visualizer.bands[6..11].iter().sum::<f32>() / 5.0;
    let half_span = ((beat_right - beat_left) * 0.5 - 4.0).max(16.0);
    let cols = 10_usize;
    let step = half_span / cols as f32;

    for side in [-1.0_f32, 1.0_f32] {
        let energy = if side < 0.0 { energy_l } else { energy_r };
        let lit_cols = (energy * cols as f32 * 1.4).round() as usize;
        for c in 0..cols {
            let x = beat_mid_x + side * (c as f32 * step + 2.0);
            let bar_h = 4.0 + (c as f32 / (cols - 1) as f32) * 14.0;
            let top = rect.top() + 24.0 - bar_h;
            let col = if c < lit_cols {
                SEEK_LIME.linear_multiply(0.85)
            } else {
                LCD_GRID
            };
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(x - step * 0.34, top),
                    Pos2::new(x + step * 0.34, rect.top() + 24.0),
                ),
                CornerRadius::ZERO,
                col,
            );
        }
    }
    painter.text(
        Pos2::new(beat_mid_x, rect.top() + 31.0),
        Align2::CENTER_CENTER,
        "BEAT",
        FontId::monospace(7.5),
        SEEK_LIME.linear_multiply(0.85),
    );
    painter.text(
        Pos2::new(beat_left + 2.0, rect.top() + 31.0),
        Align2::LEFT_CENTER,
        "L",
        FontId::monospace(7.5),
        TEXT_MUTED,
    );
    painter.text(
        Pos2::new(beat_right - 2.0, rect.top() + 31.0),
        Align2::RIGHT_CENTER,
        "R",
        FontId::monospace(7.5),
        TEXT_MUTED,
    );

    // 4. Right: Built-in live 16-band LCD spectrum analyzer.
    let spec_rect = Rect::from_min_max(
        Pos2::new(rect.right() - spec_w - 8.0, rect.top() + 6.0),
        Pos2::new(rect.right() - 8.0, upper_bot - 2.0),
    );
    painter.rect_filled(spec_rect, CornerRadius::same(2), LCD_BG);
    let rows = 8_usize;
    let bars = 16_usize;
    let bw = (spec_rect.width() - (bars - 1) as f32 * 1.5) / bars as f32;
    let rh = (spec_rect.height() - (rows - 1) as f32 * 1.0) / rows as f32;
    for i in 0..bars {
        let src = (i * BAND_COUNT) / bars;
        let lit = (visualizer.bands[src] * rows as f32).round() as usize;
        let peak_row = if visualizer.peaks[src] > 0.05 {
            Some(
                ((visualizer.peaks[src] * rows as f32).ceil() as usize)
                    .saturating_sub(1)
                    .min(rows - 1),
            )
        } else {
            None
        };
        let x = spec_rect.left() + i as f32 * (bw + 1.5);
        for r in 0..rows {
            let y1 = spec_rect.bottom() - r as f32 * (rh + 1.0);
            let sr = Rect::from_min_max(Pos2::new(x, y1 - rh), Pos2::new(x + bw, y1));
            let col = if peak_row == Some(r) && lit <= r {
                ACCENT_AMBER
            } else if r < lit {
                if r >= rows - 1 {
                    ACCENT_AMBER
                } else {
                    SEEK_LIME
                }
            } else {
                LCD_GRID
            };
            painter.rect_filled(sr, CornerRadius::ZERO, col);
        }
    }

    // 5. Full-width scrolling glowing lime marquee ticker.
    let ticker = Rect::from_min_max(
        Pos2::new(rect.left() + 6.0, upper_bot),
        Pos2::new(rect.right() - 6.0, rect.bottom() - 4.0),
    );
    painter.rect_filled(ticker, CornerRadius::same(3), LCD_TICKER_BG);
    let clipped = painter.with_clip_rect(ticker.shrink2(Vec2::new(6.0, 0.0)));
    let font = FontId::monospace(10.5);
    let display_text = if playback.track.duration_ms > 0 {
        format!(
            "{} ({})",
            marquee_text.to_uppercase(),
            playback.formatted_duration()
        )
    } else {
        marquee_text.to_uppercase()
    };
    let galley = clipped.layout_no_wrap(display_text.clone(), font.clone(), SEEK_LIME);
    let text_w = galley.size().x;
    let avail_w = ticker.width() - 12.0;
    let y = ticker.center().y - galley.size().y * 0.5;
    if text_w <= avail_w {
        clipped.galley(Pos2::new(ticker.left() + 6.0, y), galley, SEEK_LIME);
    } else {
        let gap = 42.0;
        let cycle = text_w + gap;
        let shift = marquee_offset.rem_euclid(cycle);
        let x0 = ticker.left() + 6.0 - shift;
        clipped.text(
            Pos2::new(x0, y),
            Align2::LEFT_TOP,
            &display_text,
            font.clone(),
            SEEK_LIME,
        );
        clipped.text(
            Pos2::new(x0 + cycle, y),
            Align2::LEFT_TOP,
            &display_text,
            font,
            SEEK_LIME,
        );
    }
}

fn render_notice_toast(ui: &mut Ui, notice: &str, actions: &mut DeckActions) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 19.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    theme::paint_beveled_rect(ui.painter(), rect, LCD_BG, true);
    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(6.0, 1.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(notice)
                        .monospace()
                        .size(8.5)
                        .color(ACCENT_AMBER),
                )
                .truncate(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::draw_lcd_pill(ui, "×", false).clicked() {
                    actions.dismiss_notice = true;
                }
            });
        },
    );
}

/// Renders the recessed Winamp 5.x Modern lower drawer (`CONFIG`, `VIS`, `PL`, `ART`).
#[allow(clippy::too_many_arguments)]
pub fn render_docked_modules(
    ui: &mut Ui,
    layout: &mut LayoutState,
    config_tab: &mut ConfigTab,
    eq: &mut EqState,
    playback: &mut PlaybackState,
    settings: &mut AppSettings,
    library: &mut LibraryState,
    art_cache: &mut ArtCache,
    spotify_state: &SpotifyConnectionState,
    receiver_status: &ReceiverStatus,
    spotify_devices: &[SpotifyDevice],
    selected_spotify_device: &mut Option<String>,
    client_id_input: &mut String,
    available_devices: &[String],
    new_folder_input: &mut String,
    visualizer: &VisualizerState,
    actions: &mut DeckActions,
) {
    if !layout.docked_mode || layout.mini_mode || !layout.any_docked_module_open() {
        return;
    }

    let drawer = egui::Frame::new()
        .fill(DRAWER_BG)
        .stroke(Stroke::new(1.0_f32, DARK_BEVEL))
        .corner_radius(CornerRadius {
            nw: 0,
            ne: 0,
            sw: 6,
            se: 6,
        })
        .inner_margin(egui::Margin::same(6));

    drawer.show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("ampbear_dock_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if layout.show_settings {
                    if theme::draw_module_header(ui, "CONFIG — EQUALIZER / SPOTIFY / AUDIO") {
                        layout.show_settings = false;
                    } else {
                        actions.settings_actions = settings::render(
                            ui,
                            config_tab,
                            eq,
                            &mut playback.balance,
                            settings,
                            layout,
                            spotify_state,
                            receiver_status,
                            spotify_devices,
                            selected_spotify_device,
                            client_id_input,
                            available_devices,
                            new_folder_input,
                        );
                    }
                    ui.add_space(5.0);
                }

                if layout.show_visualizer {
                    if theme::draw_module_header(ui, "SPECTRUM ANALYZER") {
                        layout.show_visualizer = false;
                    } else {
                        let vis_label = match playback.status {
                            PlaybackStatus::Playing => "LIVE 20-BAND",
                            PlaybackStatus::Paused => "PAUSED",
                            PlaybackStatus::Stopped => "IDLE",
                        };
                        visualizer::render(ui, visualizer, vis_label);
                    }
                    ui.add_space(5.0);
                }

                if layout.show_library && layout.show_art && ui.available_width() >= 540.0 {
                    ui.columns(2, |cols| {
                        if theme::draw_module_header(&mut cols[0], "PLAYLIST & LIBRARY") {
                            layout.show_library = false;
                        } else {
                            actions.library_actions = library::render(
                                &mut cols[0],
                                library,
                                spotify_state.is_connected(),
                                client_id_input,
                            );
                        }
                        if theme::draw_module_header(&mut cols[1], "ALBUM ART") {
                            layout.show_art = false;
                        } else {
                            actions.art_actions =
                                art::render(&mut cols[1], &playback.track, art_cache, settings);
                        }
                    });
                } else {
                    if layout.show_library {
                        if theme::draw_module_header(ui, "PLAYLIST & LIBRARY") {
                            layout.show_library = false;
                        } else {
                            actions.library_actions = library::render(
                                ui,
                                library,
                                spotify_state.is_connected(),
                                client_id_input,
                            );
                        }
                        ui.add_space(5.0);
                    }
                    if layout.show_art {
                        if theme::draw_module_header(ui, "ALBUM ART") {
                            layout.show_art = false;
                        } else {
                            actions.art_actions =
                                art::render(ui, &playback.track, art_cache, settings);
                        }
                    }
                }
            });
    });
}

/// Renders the compact single-row WindowShade Mini-Player strip.
pub fn render_windowshade_bar(
    ui: &mut Ui,
    brand_icon: Option<&TextureHandle>,
    playback: &PlaybackState,
    visualizer: &VisualizerState,
    marquee_text: &str,
    actions: &mut DeckActions,
) {
    let available_width = ui.available_width();
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(available_width, 28.0), Sense::hover());
    if ui.is_rect_visible(bar_rect) {
        theme::paint_metallic_surface(ui.painter(), bar_rect, STEEL_TOP, STEEL_MID, STEEL_BOT, 4);
    }

    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(bar_rect.shrink2(Vec2::new(6.0, 2.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if let Some(tex) = brand_icon {
                ui.add(egui::Image::new((tex.id(), Vec2::splat(16.0))));
            }
            if theme::draw_chrome_circle_button(ui, TransportIcon::Prev, 18.0, false, false, "Prev")
                .clicked()
            {
                actions.prev_track = true;
            }
            if playback.status == PlaybackStatus::Playing {
                if theme::draw_chrome_circle_button(
                    ui,
                    TransportIcon::Pause,
                    18.0,
                    false,
                    true,
                    "Pause",
                )
                .clicked()
                {
                    actions.pause = true;
                }
            } else if theme::draw_chrome_circle_button(
                ui,
                TransportIcon::Play,
                20.0,
                true,
                false,
                "Play",
            )
            .clicked()
            {
                actions.play = true;
            }
            if theme::draw_chrome_circle_button(ui, TransportIcon::Stop, 18.0, false, false, "Stop")
                .clicked()
            {
                actions.stop = true;
            }
            if theme::draw_chrome_circle_button(ui, TransportIcon::Next, 18.0, false, false, "Next")
                .clicked()
            {
                actions.next_track = true;
            }
            if theme::draw_chrome_circle_button(
                ui,
                TransportIcon::Eject,
                18.0,
                false,
                false,
                "Open file",
            )
            .clicked()
            {
                actions.open_file = true;
            }

            visualizer::render_mini_meter(ui, visualizer);

            ui.label(
                RichText::new(playback.formatted_elapsed())
                    .monospace()
                    .size(11.5)
                    .color(SEEK_LIME),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(marquee_text)
                        .monospace()
                        .size(10.0)
                        .color(TEXT_PRIMARY),
                )
                .truncate(),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::draw_chrome_capsule(ui, "+", true, "Restore full deck").clicked() {
                    actions.toggle_mini = true;
                }
            });
        },
    );
}
