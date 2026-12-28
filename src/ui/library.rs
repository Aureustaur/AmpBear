use egui::{CornerRadius, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::spotify::REDIRECT_URI;
use crate::state::{
    LibrarySort, LibraryState, LibraryTab, TrackMetadata, TrackSource, format_mm_ss,
};
use crate::theme::{
    self, ACCENT_AMBER, CHASSIS_RAISED, DARK_BEVEL, LCD_BG, LCD_PILL_BG, LCD_PRIMARY, TEXT_MUTED,
    TEXT_PRIMARY,
};

/// User actions emitted by the tabbed Library panel.
#[derive(Debug, Default)]
pub struct LibraryActions {
    pub refresh_spotify: bool,
    pub rescan_local: bool,
    pub browse_local_folder: bool,
    pub browse_local_file: bool,
    pub connect_spotify: bool,
    pub select_playlist: Option<String>,
    pub play_playlist: Option<String>,
    pub play_track: Option<TrackMetadata>,
    pub toggle_like: Option<(String, bool)>,
    pub add_to_playlist: Option<(String, String)>,
    pub start_radio: Option<(Option<String>, String)>,
    pub copy_text: Option<String>,
}

/// Filters tracks by case-insensitive substring match and sorts by column/direction.
pub fn filter_and_sort_tracks(
    tracks: &[TrackMetadata],
    query: &str,
    sort: LibrarySort,
    ascending: bool,
) -> Vec<TrackMetadata> {
    let q = query.trim().to_ascii_lowercase();
    let mut out: Vec<TrackMetadata> = tracks
        .iter()
        .filter(|t| {
            if q.is_empty() {
                return true;
            }
            t.title.to_ascii_lowercase().contains(&q)
                || t.artist.to_ascii_lowercase().contains(&q)
                || t.album.to_ascii_lowercase().contains(&q)
        })
        .cloned()
        .collect();

    out.sort_by(|a, b| {
        let ord = match sort {
            LibrarySort::Title => a
                .title
                .to_ascii_lowercase()
                .cmp(&b.title.to_ascii_lowercase()),
            LibrarySort::Artist => a
                .artist
                .to_ascii_lowercase()
                .cmp(&b.artist.to_ascii_lowercase())
                .then_with(|| {
                    a.title
                        .to_ascii_lowercase()
                        .cmp(&b.title.to_ascii_lowercase())
                }),
            LibrarySort::Duration => a.duration_ms.cmp(&b.duration_ms),
        };
        if ascending { ord } else { ord.reverse() }
    });
    out
}

/// Renders the compact Winamp-styled tabbed Library (`LIB`).
pub fn render(
    ui: &mut Ui,
    library: &mut LibraryState,
    spotify_connected: bool,
    client_id_input: &mut String,
) -> LibraryActions {
    let mut actions = LibraryActions::default();

    let frame = egui::Frame::new()
        .fill(LCD_BG)
        .stroke(Stroke::new(1.0_f32, DARK_BEVEL))
        .corner_radius(CornerRadius::same(2))
        .inner_margin(egui::Margin::same(6));

    frame.show(ui, |ui| {
        // Tab bar.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            for (tab, label) in [
                (LibraryTab::Playlists, "PLAYLISTS"),
                (LibraryTab::DailyMixes, "MIXES"),
                (LibraryTab::Radio, "RADIO"),
                (LibraryTab::Local, "LOCAL"),
            ] {
                if theme::draw_lcd_pill(ui, label, library.active_tab == tab).clicked() {
                    library.active_tab = tab;
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                if library.active_tab == LibraryTab::Local {
                    let label = if library.scanning_local {
                        "SCANNING"
                    } else {
                        "RESCAN"
                    };
                    if theme::draw_lcd_pill(ui, label, !library.scanning_local).clicked() {
                        actions.rescan_local = true;
                    }
                    if theme::draw_lcd_pill(ui, "FOLDER", false).clicked() {
                        actions.browse_local_folder = true;
                    }
                    if theme::draw_primary_pill(ui, "OPEN").clicked() {
                        actions.browse_local_file = true;
                    }
                } else if spotify_connected {
                    let label = if library.loading_spotify_library {
                        "LOADING"
                    } else {
                        "REFRESH"
                    };
                    if theme::draw_lcd_pill(ui, label, !library.loading_spotify_library).clicked() {
                        actions.refresh_spotify = true;
                    }
                }
            });
        });

        ui.add_space(4.0);

        // Search & sort bar.
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut library.search_query)
                    .hint_text("Search title, artist, album...")
                    .desired_width((ui.available_width() - 148.0).max(80.0))
                    .font(egui::FontId::monospace(9.5)),
            );

            for (col, label) in [
                (LibrarySort::Title, "TIT"),
                (LibrarySort::Artist, "ART"),
                (LibrarySort::Duration, "LEN"),
            ] {
                let active = library.sort_by == col;
                let text = if active {
                    if library.sort_ascending {
                        format!("{label}▲")
                    } else {
                        format!("{label}▼")
                    }
                } else {
                    label.to_string()
                };
                if theme::draw_lcd_pill(ui, &text, active).clicked() {
                    if active {
                        library.sort_ascending = !library.sort_ascending;
                    } else {
                        library.sort_by = col;
                        library.sort_ascending = true;
                    }
                }
            }
        });

        ui.add_space(4.0);

        // Main content area.
        let list_height = ui.available_height().clamp(110.0, 220.0);
        ScrollArea::vertical()
            .max_height(list_height)
            .auto_shrink([false, false])
            .show(ui, |ui| match library.active_tab {
                LibraryTab::Playlists => {
                    if !spotify_connected {
                        render_spotify_connect_card(ui, client_id_input, &mut actions);
                        return;
                    }
                    if library.playlists.is_empty() {
                        ui.label(
                            RichText::new("No playlists loaded yet — click REFRESH.")
                                .monospace()
                                .size(9.5)
                                .color(TEXT_MUTED),
                        );
                        return;
                    }
                    if let Some(selected_id) = library.selected_playlist_id.clone() {
                        let pl_name = library
                            .playlists
                            .iter()
                            .find(|p| p.id == selected_id)
                            .map(|p| p.name.as_str())
                            .unwrap_or("Playlist");
                        ui.horizontal(|ui| {
                            if theme::draw_lcd_pill(ui, "< BACK", true).clicked() {
                                library.selected_playlist_id = None;
                            }
                            if theme::draw_primary_pill(ui, "PLAY ALL").clicked() {
                                actions.play_playlist = Some(selected_id.clone());
                            }
                            ui.label(
                                RichText::new(pl_name)
                                    .monospace()
                                    .size(9.5)
                                    .color(ACCENT_AMBER),
                            );
                        });
                        ui.add_space(2.0);
                        let rows = filter_and_sort_tracks(
                            &library.playlist_tracks,
                            &library.search_query,
                            library.sort_by,
                            library.sort_ascending,
                        );
                        if rows.is_empty() {
                            ui.label(
                                RichText::new("Loading tracks (or playlist is empty)...")
                                    .monospace()
                                    .size(9.0)
                                    .color(TEXT_MUTED),
                            );
                        } else {
                            render_track_rows(ui, library, &rows, &mut actions);
                        }
                    } else {
                        for (idx, pl) in library.playlists.iter().enumerate() {
                            let width = ui.available_width();
                            let (row_rect, resp) =
                                ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::click());
                            let play_rect = egui::Rect::from_min_size(
                                row_rect.min + Vec2::new(2.0, 2.0),
                                Vec2::new(22.0, 16.0),
                            );
                            let play_resp = ui.interact(
                                play_rect,
                                ui.id().with(("pl_play", &pl.id)),
                                Sense::click(),
                            );
                            if play_resp.clicked() {
                                actions.play_playlist = Some(pl.id.clone());
                            } else if resp.clicked() {
                                library.selected_playlist_id = Some(pl.id.clone());
                                actions.select_playlist = Some(pl.id.clone());
                            }

                            if ui.is_rect_visible(row_rect) {
                                let painter = ui.painter();
                                let row_bg = if resp.hovered() {
                                    LCD_PILL_BG
                                } else if idx % 2 == 0 {
                                    LCD_BG
                                } else {
                                    egui::Color32::from_rgb(0x0A, 0x0F, 0x13)
                                };
                                painter.rect_filled(row_rect, CornerRadius::same(1), row_bg);

                                // Compact green play button.
                                let p_fill = if play_resp.hovered() {
                                    egui::Color32::from_rgb(0x11, 0x3F, 0x1A)
                                } else {
                                    egui::Color32::from_rgb(0x07, 0x1E, 0x0C)
                                };
                                painter.rect_filled(play_rect, CornerRadius::same(2), p_fill);
                                painter.rect_stroke(
                                    play_rect,
                                    CornerRadius::same(2),
                                    Stroke::new(0.9_f32, LCD_PRIMARY.linear_multiply(0.75)),
                                    StrokeKind::Inside,
                                );
                                let c = play_rect.center();
                                painter.add(egui::Shape::convex_polygon(
                                    vec![
                                        c + Vec2::new(-2.5, -3.5),
                                        c + Vec2::new(3.5, 0.0),
                                        c + Vec2::new(-2.5, 3.5),
                                    ],
                                    LCD_PRIMARY,
                                    Stroke::NONE,
                                ));

                                // Left-aligned playlist name + muted owner, right-aligned amber track count.
                                let count_str = format!("{}", pl.track_count);
                                let title_clip = painter.with_clip_rect(egui::Rect::from_min_max(
                                    egui::Pos2::new(play_rect.right() + 6.0, row_rect.top()),
                                    egui::Pos2::new(row_rect.right() - 42.0, row_rect.bottom()),
                                ));
                                let label = format!("{}  —  {}", pl.name, pl.owner);
                                title_clip.text(
                                    egui::Pos2::new(play_rect.right() + 6.0, row_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    label,
                                    egui::FontId::monospace(9.5),
                                    if resp.hovered() {
                                        LCD_PRIMARY
                                    } else {
                                        TEXT_PRIMARY
                                    },
                                );
                                painter.text(
                                    egui::Pos2::new(row_rect.right() - 6.0, row_rect.center().y),
                                    egui::Align2::RIGHT_CENTER,
                                    count_str,
                                    egui::FontId::monospace(9.0),
                                    ACCENT_AMBER,
                                );
                            }
                            play_resp.on_hover_text("Play playlist");
                        }
                    }
                }
                LibraryTab::DailyMixes => {
                    if !spotify_connected {
                        render_spotify_connect_card(ui, client_id_input, &mut actions);
                        return;
                    }
                    let rows = filter_and_sort_tracks(
                        &library.daily_mixes,
                        &library.search_query,
                        library.sort_by,
                        library.sort_ascending,
                    );
                    if rows.is_empty() {
                        ui.label(
                            RichText::new("No mix tracks yet — click REFRESH.")
                                .monospace()
                                .size(9.5)
                                .color(TEXT_MUTED),
                        );
                    } else {
                        render_track_rows(ui, library, &rows, &mut actions);
                    }
                }
                LibraryTab::Radio => {
                    if !spotify_connected {
                        render_spotify_connect_card(ui, client_id_input, &mut actions);
                        return;
                    }
                    if let Some(ref seed) = library.radio_seed_label {
                        ui.label(
                            RichText::new(format!("RADIO SEED: {seed}"))
                                .monospace()
                                .size(9.0)
                                .color(ACCENT_AMBER),
                        );
                    }
                    let rows = filter_and_sort_tracks(
                        &library.radio_tracks,
                        &library.search_query,
                        library.sort_by,
                        library.sort_ascending,
                    );
                    if rows.is_empty() {
                        ui.label(
                            RichText::new("Right-click any track and choose 'Start Radio'.")
                                .monospace()
                                .size(9.5)
                                .color(TEXT_MUTED),
                        );
                    } else {
                        render_track_rows(ui, library, &rows, &mut actions);
                    }
                }
                LibraryTab::Local => {
                    let rows = filter_and_sort_tracks(
                        &library.local_tracks,
                        &library.search_query,
                        library.sort_by,
                        library.sort_ascending,
                    );
                    if rows.is_empty() {
                        ui.vertical_centered(|ui| {
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new("No local audio files indexed yet.")
                                    .monospace()
                                    .size(9.5)
                                    .color(TEXT_PRIMARY),
                            );
                            ui.label(
                                RichText::new(
                                    "Drag & drop audio files anywhere onto AmpBear, or choose:",
                                )
                                .monospace()
                                .size(8.5)
                                .color(TEXT_MUTED),
                            );
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.add_space(8.0);
                                if theme::draw_primary_pill(ui, "BROWSE FOLDER").clicked() {
                                    actions.browse_local_folder = true;
                                }
                                if theme::draw_lcd_pill(ui, "OPEN FILE", true).clicked() {
                                    actions.browse_local_file = true;
                                }
                            });
                        });
                    } else {
                        render_track_rows(ui, library, &rows, &mut actions);
                    }
                }
            });

        // Artist / Track Drill-down bar.
        ui.add_space(4.0);
        render_drilldown_bar(ui, library, &mut actions);
    });

    actions
}

fn render_spotify_connect_card(
    ui: &mut Ui,
    client_id_input: &mut String,
    actions: &mut LibraryActions,
) {
    let card = egui::Frame::new()
        .fill(DARK_BEVEL)
        .stroke(Stroke::new(1.0_f32, ACCENT_AMBER.linear_multiply(0.45)))
        .corner_radius(CornerRadius::same(2))
        .inner_margin(egui::Margin::same(8));

    card.show(ui, |ui| {
        ui.label(
            RichText::new("CONNECT SPOTIFY (OAUTH PKCE)")
                .monospace()
                .size(10.0)
                .color(ACCENT_AMBER),
        );
        ui.add_space(2.0);
        ui.label(
            RichText::new("Paste your Spotify Developer Client ID below to control Spotify Connect, Playlists, Mixes & Radio.")
                .monospace()
                .size(8.5)
                .color(TEXT_MUTED),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(client_id_input)
                    .hint_text("Spotify Client ID...")
                    .desired_width((ui.available_width() - 122.0).clamp(110.0, 260.0))
                    .font(egui::FontId::monospace(9.5)),
            );
            if theme::draw_primary_pill(ui, "CONNECT SPOTIFY").clicked() {
                actions.connect_spotify = true;
            }
        });
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if theme::draw_lcd_pill(ui, "COPY REDIRECT URI", false).clicked() {
                actions.copy_text = Some(REDIRECT_URI.to_string());
            }
            if theme::draw_lcd_pill(ui, "OPEN DASHBOARD ↗", false).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(
                    "https://developer.spotify.com/dashboard",
                ));
            }
        });
    });
}

fn render_track_rows(
    ui: &mut Ui,
    library: &mut LibraryState,
    rows: &[TrackMetadata],
    actions: &mut LibraryActions,
) {
    let playlists_snapshot = library.playlists.clone();
    let liked_snapshot = library.liked_track_ids.clone();

    for track in rows {
        let is_selected = library.selected_track.as_ref() == Some(track);
        let width = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 19.0), Sense::click());

        if resp.clicked() {
            library.selected_track = Some(track.clone());
        }
        if resp.double_clicked() {
            actions.play_track = Some(track.clone());
        }

        if ui.is_rect_visible(rect) {
            let bg = if is_selected {
                LCD_PILL_BG
            } else if resp.hovered() {
                CHASSIS_RAISED
            } else {
                LCD_BG
            };
            let painter = ui.painter();
            painter.rect_filled(rect, CornerRadius::same(1), bg);
            if is_selected {
                painter.rect_stroke(
                    rect,
                    CornerRadius::same(1),
                    Stroke::new(1.0_f32, LCD_PRIMARY.linear_multiply(0.6)),
                    StrokeKind::Inside,
                );
            }
            let text_color = if is_selected {
                LCD_PRIMARY
            } else {
                TEXT_PRIMARY
            };
            let left_text = format!("{} — {}", track.artist, track.title);
            let clipped = painter.with_clip_rect(rect.shrink2(Vec2::new(4.0, 0.0)));
            let dur_rect = egui::Rect::from_min_max(
                egui::Pos2::new(rect.right() - 44.0, rect.top()),
                rect.max,
            );
            let title_clip = painter.with_clip_rect(egui::Rect::from_min_max(
                egui::Pos2::new(rect.left() + 4.0, rect.top()),
                egui::Pos2::new(dur_rect.left() - 2.0, rect.bottom()),
            ));
            title_clip.text(
                egui::Pos2::new(rect.left() + 4.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                left_text,
                egui::FontId::monospace(9.5),
                text_color,
            );
            clipped.text(
                egui::Pos2::new(rect.right() - 4.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                format_mm_ss(track.duration_ms),
                egui::FontId::monospace(9.0),
                ACCENT_AMBER,
            );
        }

        resp.context_menu(|ui| {
            if ui.button("Play Now").clicked() {
                actions.play_track = Some(track.clone());
                ui.close_menu();
            }
            if let TrackSource::Spotify(ref tid) = track.source {
                let is_liked = liked_snapshot.contains(tid);
                let like_label = if is_liked {
                    "Unlike Track"
                } else {
                    "Like Track"
                };
                if ui.button(like_label).clicked() {
                    actions.toggle_like = Some((tid.clone(), !is_liked));
                    ui.close_menu();
                }
                if !playlists_snapshot.is_empty() {
                    ui.menu_button("Add to Playlist", |ui| {
                        for pl in &playlists_snapshot {
                            if ui.button(&pl.name).clicked() {
                                actions.add_to_playlist = Some((pl.id.clone(), tid.clone()));
                                ui.close_menu();
                            }
                        }
                    });
                }
                if ui.button("Start Radio").clicked() {
                    actions.start_radio = Some((
                        track.artist_id.clone(),
                        format!("{} — {}", track.artist, track.title),
                    ));
                    ui.close_menu();
                }
            }
            if let Some(ref url) = track.external_url
                && ui.button("Copy Link / Path").clicked()
            {
                actions.copy_text = Some(url.clone());
                ui.close_menu();
            }
            if ui.button("Inspect Track").clicked() {
                library.selected_track = Some(track.clone());
                ui.close_menu();
            }
        });
    }
}

fn render_drilldown_bar(ui: &mut Ui, library: &LibraryState, actions: &mut LibraryActions) {
    let frame = egui::Frame::new()
        .fill(DARK_BEVEL)
        .stroke(Stroke::new(1.0_f32, CHASSIS_RAISED))
        .corner_radius(CornerRadius::same(2))
        .inner_margin(egui::Margin::same(4));

    frame.show(ui, |ui| {
        if let Some(ref sel) = library.selected_track {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("{} — {}", sel.artist, sel.title))
                                .monospace()
                                .size(9.5)
                                .color(LCD_PRIMARY),
                        )
                        .truncate(),
                    );
                    let album = if sel.album.is_empty() {
                        "Single / Local"
                    } else {
                        sel.album.as_str()
                    };
                    ui.label(
                        RichText::new(format!(
                            "{album} • {} • {}",
                            sel.sample_rate_label(),
                            sel.bitrate_label()
                        ))
                        .monospace()
                        .size(8.5)
                        .color(TEXT_MUTED),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if let Some(ref url) = sel.external_url
                        && theme::draw_lcd_pill(ui, "COPY", false).clicked()
                    {
                        actions.copy_text = Some(url.clone());
                    }
                    if matches!(sel.source, TrackSource::Spotify(_))
                        && theme::draw_lcd_pill(ui, "RADIO", false).clicked()
                    {
                        actions.start_radio = Some((
                            sel.artist_id.clone(),
                            format!("{} — {}", sel.artist, sel.title),
                        ));
                    }
                    if theme::draw_lcd_pill(ui, "PLAY", true).clicked() {
                        actions.play_track = Some(sel.clone());
                    }
                });
            });
        } else {
            ui.label(
                RichText::new(
                    "Select a track to inspect, double-click to play, right-click for actions.",
                )
                .monospace()
                .size(8.5)
                .color(TEXT_MUTED),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(title: &str, artist: &str, duration_ms: u64) -> TrackMetadata {
        TrackMetadata {
            title: title.to_string(),
            artist: artist.to_string(),
            album: "Test Album".to_string(),
            duration_ms,
            bitrate_kbps: 320,
            sample_rate_hz: 44_100,
            channels: 2,
            source: TrackSource::Demo,
            art_key: None,
            external_url: None,
            artist_id: None,
        }
    }

    #[test]
    fn filters_and_sorts_tracks_correctly() {
        let tracks = vec![
            mk("Zulu", "Beta", 300_000),
            mk("Alpha", "Gamma", 120_000),
            mk("Echo", "Alpha Artist", 200_000),
        ];

        let filtered = filter_and_sort_tracks(&tracks, "alpha", LibrarySort::Title, true);
        assert_eq!(filtered.len(), 2);
        assert_eq!(filtered[0].title, "Alpha");
        assert_eq!(filtered[1].title, "Echo");

        let by_dur_desc = filter_and_sort_tracks(&tracks, "", LibrarySort::Duration, false);
        assert_eq!(by_dur_desc[0].duration_ms, 300_000);
        assert_eq!(by_dur_desc[2].duration_ms, 120_000);

        let by_artist = filter_and_sort_tracks(&tracks, "", LibrarySort::Artist, true);
        assert_eq!(by_artist[0].artist, "Alpha Artist");
    }
}
