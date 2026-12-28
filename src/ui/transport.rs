use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

use crate::artwork::ArtCache;
use crate::config::AppSettings;
use crate::state::{
    LayoutState, LibraryState, PlaybackState, PlaybackStatus, SpotifyConnectionState,
};
use crate::theme::{
    self, ACCENT_AMBER, AMBER_BG, CHASSIS_RAISED, DARK_BEVEL, LCD_BG, LCD_DIM, LCD_PILL_BG,
    LCD_PRIMARY, TEXT_MUTED, TEXT_PRIMARY, TransportIcon,
};
use crate::ui::art::{self, ArtActions};
use crate::ui::library::{self, LibraryActions};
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
    pub open_file: bool,
    pub seek_fraction: Option<f32>,
    pub toggle_shuffle: bool,
    pub cycle_repeat: bool,
    pub toggle_mini: bool,
    pub volume_changed: bool,
    pub volume_committed: bool,
    pub dismiss_notice: bool,
    pub open_settings: bool,
    pub sync_spotify: bool,
    pub copy_auth_url: Option<String>,
    pub settings_actions: SettingsActions,
    pub library_actions: LibraryActions,
    pub art_actions: ArtActions,
    pub settings_changed: bool,
    pub settings_committed: bool,
}

/// Renders the fixed Transport Deck header (always visible, never scrolled away).
#[allow(clippy::too_many_arguments)]
pub fn render_deck_header(
    ui: &mut Ui,
    layout: &mut LayoutState,
    playback: &mut PlaybackState,
    spotify_state: &SpotifyConnectionState,
    status_notice: Option<&str>,
    visualizer: &VisualizerState,
    marquee_text: &str,
    marquee_offset: f32,
) -> DeckActions {
    let mut actions = DeckActions::default();

    if layout.mini_mode && layout.docked_mode {
        render_windowshade_bar(ui, playback, visualizer, marquee_text, &mut actions);
        return actions;
    }

    render_top_bar(ui, layout, playback.status, &mut actions);
    ui.add_space(4.0);
    render_lcd_panel(ui, playback, marquee_text, marquee_offset);
    ui.add_space(5.0);
    render_seek_bar(ui, playback, &mut actions);
    ui.add_space(5.0);
    render_controls_row(ui, playback, &mut actions);
    ui.add_space(4.0);
    render_volume_balance_row(ui, playback, &mut actions);
    ui.add_space(4.0);
    render_status_strip(ui, spotify_state, status_notice, &mut actions);

    actions
}

/// Renders docked modules inside a vertical `ScrollArea` so nothing is ever clipped.
#[allow(clippy::too_many_arguments)]
pub fn render_docked_modules(
    ui: &mut Ui,
    layout: &mut LayoutState,
    playback: &PlaybackState,
    settings: &mut AppSettings,
    library: &mut LibraryState,
    art_cache: &mut ArtCache,
    spotify_state: &SpotifyConnectionState,
    client_id_input: &mut String,
    available_devices: &[String],
    new_folder_input: &mut String,
    visualizer: &VisualizerState,
    actions: &mut DeckActions,
) {
    if !layout.docked_mode || layout.mini_mode || !layout.any_docked_module_open() {
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("ampbear_dock_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Render CFG first so clicking "CFG" or "CONNECT SPOTIFY" is immediately visible.
            if layout.show_settings {
                if theme::draw_module_header(ui, "SETTINGS & SPOTIFY CONNECT") {
                    layout.show_settings = false;
                } else {
                    actions.settings_actions = settings::render(
                        ui,
                        settings,
                        layout,
                        spotify_state,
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
                    if theme::draw_module_header(&mut cols[0], "LIBRARY") {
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
                    if theme::draw_module_header(ui, "LIBRARY") {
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
                        actions.art_actions = art::render(ui, &playback.track, art_cache, settings);
                    }
                }
            }
        });
}

fn render_status_strip(
    ui: &mut Ui,
    spotify_state: &SpotifyConnectionState,
    status_notice: Option<&str>,
    actions: &mut DeckActions,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter();
    theme::paint_beveled_rect(painter, rect, LCD_BG, true);

    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(5.0, 1.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;

            if let Some(notice) = status_notice {
                let dot_rect = ui
                    .allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover())
                    .0;
                ui.painter()
                    .circle_filled(dot_rect.center(), 3.0, ACCENT_AMBER);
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
                    if theme::draw_lcd_pill(ui, "×", false)
                        .on_hover_text("Dismiss notice")
                        .clicked()
                    {
                        actions.dismiss_notice = true;
                    }
                });
                return;
            }

            match spotify_state {
                SpotifyConnectionState::Disconnected => {
                    let dot_rect = ui
                        .allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover())
                        .0;
                    ui.painter()
                        .circle_filled(dot_rect.center(), 3.0, ACCENT_AMBER);
                    ui.label(
                        RichText::new("SPOTIFY: NOT CONNECTED")
                            .monospace()
                            .size(8.5)
                            .color(TEXT_MUTED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if theme::draw_lcd_pill(ui, "OPEN FILE", false)
                            .on_hover_text("Open a local audio file")
                            .clicked()
                        {
                            actions.open_file = true;
                        }
                        if theme::draw_primary_pill(ui, "CONNECT SPOTIFY")
                            .on_hover_text("Open Spotify OAuth PKCE setup")
                            .clicked()
                        {
                            actions.open_settings = true;
                        }
                    });
                }
                SpotifyConnectionState::Authorizing { auth_url } => {
                    let dot_rect = ui
                        .allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover())
                        .0;
                    ui.painter()
                        .circle_filled(dot_rect.center(), 3.0, ACCENT_AMBER);
                    ui.label(
                        RichText::new("Waiting for Spotify browser auth...")
                            .monospace()
                            .size(8.5)
                            .color(ACCENT_AMBER),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::draw_lcd_pill(ui, "COPY URL", true).clicked() {
                            actions.copy_auth_url = Some(auth_url.clone());
                        }
                    });
                }
                SpotifyConnectionState::Connected {
                    user_name,
                    device_name,
                } => {
                    let dot_rect = ui
                        .allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover())
                        .0;
                    ui.painter()
                        .circle_filled(dot_rect.center(), 3.0, LCD_PRIMARY);
                    let dev = device_name.as_deref().unwrap_or("No active device");
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("SPOTIFY: {user_name} • {dev}"))
                                .monospace()
                                .size(8.5)
                                .color(LCD_PRIMARY),
                        )
                        .truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::draw_lcd_pill(ui, "SYNC", true)
                            .on_hover_text("Poll active Spotify Connect device")
                            .clicked()
                        {
                            actions.sync_spotify = true;
                        }
                    });
                }
                SpotifyConnectionState::Error(err) => {
                    let dot_rect = ui
                        .allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover())
                        .0;
                    ui.painter()
                        .circle_filled(dot_rect.center(), 3.0, ACCENT_AMBER);
                    ui.add(
                        egui::Label::new(
                            RichText::new(err).monospace().size(8.5).color(ACCENT_AMBER),
                        )
                        .truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::draw_lcd_pill(ui, "CFG", true).clicked() {
                            actions.open_settings = true;
                        }
                    });
                }
            }
        },
    );
}

fn render_top_bar(
    ui: &mut Ui,
    layout: &mut LayoutState,
    status: PlaybackStatus,
    actions: &mut DeckActions,
) {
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
        Pos2::new(bar_rect.right() - 240.0, bar_rect.top() + 2.0),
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
                actions.toggle_mini = true;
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
            if playback.track.bitrate_kbps > 0 {
                theme::draw_spec_badge(ui, &playback.track.bitrate_label(), ACCENT_AMBER, AMBER_BG);
            }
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
        if theme::draw_transport_icon_button(
            ui,
            TransportIcon::Prev,
            "Previous / Restart track",
            false,
        )
        .clicked()
        {
            actions.prev_track = true;
        }
        if theme::draw_transport_icon_button(
            ui,
            TransportIcon::Play,
            "Play",
            playback.status == PlaybackStatus::Playing,
        )
        .clicked()
        {
            actions.play = true;
        }
        if theme::draw_transport_icon_button(
            ui,
            TransportIcon::Pause,
            "Pause",
            playback.status == PlaybackStatus::Paused,
        )
        .clicked()
        {
            actions.pause = true;
        }
        if theme::draw_transport_icon_button(
            ui,
            TransportIcon::Stop,
            "Stop",
            playback.status == PlaybackStatus::Stopped,
        )
        .clicked()
        {
            actions.stop = true;
        }
        if theme::draw_transport_icon_button(ui, TransportIcon::Next, "Next track", false).clicked()
        {
            actions.next_track = true;
        }
        if theme::draw_transport_icon_button(ui, TransportIcon::Eject, "Open audio file...", false)
            .clicked()
        {
            actions.open_file = true;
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
    let slider_w = ((ui.available_width() - 180.0) * 0.5).clamp(72.0, 140.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;

        ui.label(
            RichText::new("VOL")
                .monospace()
                .size(10.0)
                .color(TEXT_MUTED),
        );
        let vol_resp = theme::draw_winamp_slider(
            ui,
            ui.id().with("vol_slider"),
            &mut playback.volume,
            0.0..=1.0,
            false,
            slider_w,
        )
        .on_hover_text("Volume");
        if vol_resp.changed() {
            actions.volume_changed = true;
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

            let bal_resp = theme::draw_winamp_slider(
                ui,
                ui.id().with("bal_slider"),
                &mut playback.balance,
                -1.0..=1.0,
                true,
                slider_w,
            )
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
            if theme::draw_transport_icon_button(ui, TransportIcon::Prev, "Previous", false)
                .clicked()
            {
                actions.prev_track = true;
            }
            if playback.status == PlaybackStatus::Playing {
                if theme::draw_transport_icon_button(ui, TransportIcon::Pause, "Pause", true)
                    .clicked()
                {
                    actions.pause = true;
                }
            } else if theme::draw_transport_icon_button(ui, TransportIcon::Play, "Play", false)
                .clicked()
            {
                actions.play = true;
            }
            if theme::draw_transport_icon_button(ui, TransportIcon::Stop, "Stop", false).clicked() {
                actions.stop = true;
            }
            if theme::draw_transport_icon_button(ui, TransportIcon::Next, "Next", false).clicked() {
                actions.next_track = true;
            }
            if theme::draw_transport_icon_button(ui, TransportIcon::Eject, "Open file", false)
                .clicked()
            {
                actions.open_file = true;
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
                    actions.toggle_mini = true;
                }
            });
        },
    );
}
