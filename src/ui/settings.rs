use std::path::PathBuf;

use egui::{RichText, Ui};

use crate::config::{self, AppSettings, MAX_CROSSFADE_MS};
use crate::spotify::REDIRECT_URI;
use crate::state::{LayoutState, SpotifyConnectionState};
use crate::theme::{self, ACCENT_AMBER, LCD_BG, LCD_PRIMARY, TEXT_MUTED, TEXT_PRIMARY};

/// User actions emitted by the Settings (`CFG`) panel.
#[derive(Debug, Default)]
pub struct SettingsActions {
    pub connect_spotify: bool,
    pub disconnect_spotify: bool,
    pub sync_spotify: bool,
    pub refresh_devices: bool,
    pub audio_device_changed: bool,
    pub browse_local_folder: bool,
    pub rescan_local: bool,
    pub settings_changed: bool,
    pub settings_committed: bool,
}

/// Renders the compact Winamp-styled Settings, Spotify Connect & Local Audio panel.
pub fn render(
    ui: &mut Ui,
    settings: &mut AppSettings,
    layout: &mut LayoutState,
    spotify_state: &SpotifyConnectionState,
    client_id_input: &mut String,
    available_devices: &[String],
    new_folder_input: &mut String,
) -> SettingsActions {
    let mut actions = SettingsActions::default();

    let frame = egui::Frame::new()
        .fill(LCD_BG)
        .stroke(egui::Stroke::new(1.0_f32, theme::DARK_BEVEL))
        .corner_radius(egui::CornerRadius::same(2))
        .inner_margin(egui::Margin::same(8));

    frame.show(ui, |ui| {
        ui.label(
            RichText::new("SPOTIFY CONNECT (OAUTH PKCE)")
                .monospace()
                .size(10.0)
                .color(ACCENT_AMBER),
        );
        ui.add_space(3.0);

        let (status_text, status_color) = match spotify_state {
            SpotifyConnectionState::Disconnected => ("DISCONNECTED".to_string(), TEXT_MUTED),
            SpotifyConnectionState::Authorizing { .. } => {
                ("WAITING FOR BROWSER AUTH...".to_string(), ACCENT_AMBER)
            }
            SpotifyConnectionState::Connected {
                user_name,
                device_name,
            } => {
                let dev = device_name.as_deref().unwrap_or("No active device");
                (format!("CONNECTED: {user_name} ({dev})"), LCD_PRIMARY)
            }
            SpotifyConnectionState::Error(err) => (format!("ERROR: {err}"), ACCENT_AMBER),
        };
        ui.label(
            RichText::new(status_text)
                .monospace()
                .size(9.5)
                .color(status_color),
        );

        ui.label(
            RichText::new(
                "Create a free app in the Spotify Developer Dashboard, add the Redirect URI below, and paste your Client ID.",
            )
            .monospace()
            .size(8.5)
            .color(TEXT_MUTED),
        );
        ui.add_space(3.0);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("CLIENT ID")
                    .monospace()
                    .size(9.5)
                    .color(TEXT_MUTED),
            );
            let edit = ui.add(
                egui::TextEdit::singleline(client_id_input)
                    .hint_text("Spotify app Client ID")
                    .desired_width((ui.available_width() - 8.0).clamp(140.0, 260.0))
                    .font(egui::FontId::monospace(10.0)),
            );
            if edit.changed() {
                settings.spotify_client_id = Some(client_id_input.trim().to_string());
                actions.settings_changed = true;
            }
            if edit.lost_focus() {
                actions.settings_committed = true;
            }
        });

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(
                RichText::new(format!("Redirect URI: {REDIRECT_URI}"))
                    .monospace()
                    .size(8.5)
                    .color(TEXT_MUTED),
            );
            if theme::draw_lcd_pill(ui, "COPY URI", false).clicked() {
                ui.ctx().copy_text(REDIRECT_URI.to_string());
            }
            if theme::draw_lcd_pill(ui, "DASHBOARD ↗", false).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(
                    "https://developer.spotify.com/dashboard",
                ));
            }
        });

        if let SpotifyConnectionState::Authorizing { auth_url } = spotify_state {
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                if theme::draw_lcd_pill(ui, "COPY URL", true)
                    .on_hover_text("Copy Spotify authorization URL")
                    .clicked()
                {
                    ui.ctx().copy_text(auth_url.clone());
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(auth_url)
                            .monospace()
                            .size(8.5)
                            .color(LCD_PRIMARY),
                    )
                    .truncate(),
                );
            });
        }

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if spotify_state.is_connected() {
                if theme::draw_lcd_pill(ui, "SYNC", true)
                    .on_hover_text("Poll active Spotify Connect device now")
                    .clicked()
                {
                    actions.sync_spotify = true;
                }
                if theme::draw_lcd_pill(ui, "DISCONNECT", false)
                    .on_hover_text("Clear cached Spotify token and return to demo deck")
                    .clicked()
                {
                    actions.disconnect_spotify = true;
                }
            } else if theme::draw_lcd_pill(ui, "CONNECT", true)
                .on_hover_text("Start Spotify OAuth PKCE flow in your browser")
                .clicked()
            {
                settings.spotify_client_id = Some(client_id_input.trim().to_string());
                actions.settings_changed = true;
                actions.settings_committed = true;
                actions.connect_spotify = true;
            }
        });

        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);

        ui.label(
            RichText::new("LOCAL AUDIO & OUTPUT DEVICE")
                .monospace()
                .size(10.0)
                .color(ACCENT_AMBER),
        );
        ui.add_space(3.0);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("DEVICE")
                    .monospace()
                    .size(9.5)
                    .color(TEXT_MUTED),
            );
            let current_label = settings
                .audio_output_device
                .as_deref()
                .unwrap_or("System Default");
            egui::ComboBox::from_id_salt("ampbear_audio_device")
                .selected_text(RichText::new(current_label).monospace().size(9.0))
                .width(190.0)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(settings.audio_output_device.is_none(), "System Default")
                        .clicked()
                    {
                        settings.audio_output_device = None;
                        actions.audio_device_changed = true;
                        actions.settings_changed = true;
                        actions.settings_committed = true;
                    }
                    for dev in available_devices {
                        let selected =
                            settings.audio_output_device.as_deref() == Some(dev.as_str());
                        if ui.selectable_label(selected, dev).clicked() {
                            settings.audio_output_device = Some(dev.clone());
                            actions.audio_device_changed = true;
                            actions.settings_changed = true;
                            actions.settings_committed = true;
                        }
                    }
                });
            if theme::draw_lcd_pill(ui, "REFRESH", false).clicked() {
                actions.refresh_devices = true;
            }
        });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if theme::draw_primary_pill(ui, "BROWSE FOLDER...")
                .on_hover_text("Open native folder chooser to add a music directory")
                .clicked()
            {
                actions.browse_local_folder = true;
            }
            if theme::draw_lcd_pill(ui, "RESCAN", false).clicked() {
                actions.rescan_local = true;
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(new_folder_input)
                    .hint_text("Or paste /path/to/music")
                    .desired_width((ui.available_width() - 56.0).clamp(120.0, 260.0))
                    .font(egui::FontId::monospace(9.5)),
            );
            if theme::draw_lcd_pill(ui, "ADD", true).clicked() {
                let trimmed = new_folder_input.trim();
                if !trimmed.is_empty() {
                    let path = PathBuf::from(trimmed);
                    if !settings.local_folders.contains(&path) {
                        settings.local_folders.push(path);
                        actions.settings_changed = true;
                        actions.settings_committed = true;
                        actions.rescan_local = true;
                    }
                    new_folder_input.clear();
                }
            }
        });

        let mut remove_idx: Option<usize> = None;
        for (idx, folder) in settings.local_folders.iter().enumerate() {
            ui.horizontal(|ui| {
                if theme::draw_lcd_pill(ui, "X", false).clicked() {
                    remove_idx = Some(idx);
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(folder.display().to_string())
                            .monospace()
                            .size(8.5)
                            .color(TEXT_PRIMARY),
                    )
                    .truncate(),
                );
            });
        }
        if let Some(idx) = remove_idx {
            settings.local_folders.remove(idx);
            actions.settings_changed = true;
            actions.settings_committed = true;
            actions.rescan_local = true;
        }

        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);

        ui.label(
            RichText::new("WINDOW LAYOUT & PLAYBACK")
                .monospace()
                .size(10.0)
                .color(ACCENT_AMBER),
        );
        ui.add_space(3.0);

        ui.horizontal(|ui| {
            let label = if layout.docked_mode {
                "DOCKED (WAYLAND-SAFE)"
            } else {
                "FLOATING VIEWPORTS"
            };
            if theme::draw_lcd_pill(ui, label, layout.docked_mode)
                .on_hover_text("Switch between docked panels and detachable OS windows")
                .clicked()
            {
                layout.toggle_docked();
                settings.docked_fallback = layout.docked_mode;
                actions.settings_changed = true;
                actions.settings_committed = true;
            }
            if config::detect_wayland() {
                ui.label(
                    RichText::new("Wayland detected")
                        .monospace()
                        .size(8.5)
                        .color(TEXT_MUTED),
                );
            }
        });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("BITRATE")
                    .monospace()
                    .size(9.5)
                    .color(TEXT_MUTED),
            );
            for rate in [96_u32, 160, 320] {
                if theme::draw_lcd_pill(ui, &format!("{rate}"), settings.bitrate_kbps == rate)
                    .clicked()
                {
                    settings.bitrate_kbps = rate;
                    actions.settings_changed = true;
                    actions.settings_committed = true;
                }
            }
        });

        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("CROSSFADE")
                    .monospace()
                    .size(9.5)
                    .color(TEXT_MUTED),
            );
            let resp = ui.add(
                egui::Slider::new(&mut settings.crossfade_ms, 0..=MAX_CROSSFADE_MS)
                    .show_value(false),
            );
            if resp.changed() {
                actions.settings_changed = true;
            }
            if resp.drag_stopped() {
                actions.settings_committed = true;
            }
            ui.label(
                RichText::new(format!("{} ms", settings.crossfade_ms))
                    .monospace()
                    .size(9.5)
                    .color(TEXT_PRIMARY),
            );
        });

        ui.horizontal(|ui| {
            if ui
                .checkbox(
                    &mut settings.gapless_playback,
                    RichText::new("Gapless playback")
                        .monospace()
                        .size(9.5)
                        .color(TEXT_PRIMARY),
                )
                .changed()
            {
                actions.settings_changed = true;
                actions.settings_committed = true;
            }
            if ui
                .checkbox(
                    &mut settings.canvas_enabled,
                    RichText::new("Canvas video")
                        .monospace()
                        .size(9.5)
                        .color(TEXT_PRIMARY),
                )
                .changed()
            {
                actions.settings_changed = true;
                actions.settings_committed = true;
            }
        });
    });

    actions
}
