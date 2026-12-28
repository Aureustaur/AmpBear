use std::path::PathBuf;

use egui::{CornerRadius, RichText, Stroke, Ui, Vec2};

use crate::config::{self, AppSettings, MAX_CROSSFADE_MS};
use crate::receiver;
use crate::spotify::REDIRECT_URI;
use crate::state::{
    ConfigTab, EqState, LayoutState, ReceiverStatus, SpotifyConnectionState, SpotifyDevice,
};
use crate::theme::{
    self, ACCENT_AMBER, CHROME_TOP, DARK_BEVEL, DRAWER_BG, GOLD_RAIL, LCD_GLASS, LCD_PRIMARY,
    STEEL_BOT, STEEL_MID, STEEL_TOP, TEXT_MUTED, TEXT_PRIMARY,
};

const EQ_LABELS: [&str; 10] = [
    "70", "180", "320", "600", "1K", "3K", "6K", "12K", "14K", "16K",
];

/// User actions emitted by the Winamp Modern lower `CONFIG` drawer.
#[derive(Debug, Default)]
pub struct SettingsActions {
    pub connect_spotify: bool,
    pub disconnect_spotify: bool,
    pub sync_spotify: bool,
    pub refresh_spotify_devices: bool,
    pub spotify_device_changed: bool,
    pub start_receiver: bool,
    pub stop_receiver: bool,
    pub recheck_receiver: bool,
    pub receiver_backend_changed: bool,
    pub refresh_devices: bool,
    pub audio_device_changed: bool,
    pub browse_local_folder: bool,
    pub rescan_local: bool,
    pub eq_changed: bool,
    pub balance_changed: bool,
    pub balance_committed: bool,
    pub settings_changed: bool,
    pub settings_committed: bool,
}

/// Renders the Winamp 5.x Modern tabbed lower `CONFIG` drawer (`SPOTIFY`, `AUDIO & FOLDERS`, `EQUALIZER`).
#[allow(clippy::too_many_arguments)]
pub fn render(
    ui: &mut Ui,
    tab: &mut ConfigTab,
    eq: &mut EqState,
    balance: &mut f32,
    settings: &mut AppSettings,
    layout: &mut LayoutState,
    spotify_state: &SpotifyConnectionState,
    receiver_status: &ReceiverStatus,
    spotify_devices: &[SpotifyDevice],
    selected_spotify_device: &mut Option<String>,
    client_id_input: &mut String,
    available_devices: &[String],
    new_folder_input: &mut String,
) -> SettingsActions {
    let mut actions = SettingsActions::default();

    let outer = egui::Frame::new()
        .fill(DRAWER_BG)
        .stroke(Stroke::new(1.0_f32, DARK_BEVEL))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::same(8));

    outer.show(ui, |ui| {
        match *tab {
            ConfigTab::Spotify => render_spotify_tab(
                ui,
                settings,
                spotify_state,
                receiver_status,
                spotify_devices,
                selected_spotify_device,
                client_id_input,
                &mut actions,
            ),
            ConfigTab::Audio => render_audio_tab(
                ui,
                settings,
                layout,
                available_devices,
                new_folder_input,
                &mut actions,
            ),
            ConfigTab::Equalizer => render_equalizer_tab(ui, eq, balance, &mut actions),
        }

        ui.add_space(6.0);
        // Classic Winamp Modern bottom sculpted drawer tabs.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (target, label) in [
                (ConfigTab::Equalizer, "EQUALIZER"),
                (ConfigTab::Spotify, "SPOTIFY"),
                (ConfigTab::Audio, "AUDIO & OPTIONS"),
            ] {
                let active = *tab == target;
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(110.0, 19.0), egui::Sense::click());
                if resp.clicked() {
                    *tab = target;
                }
                if ui.is_rect_visible(rect) {
                    let painter = ui.painter();
                    let (t, m, b) = if active {
                        (STEEL_TOP, STEEL_MID, STEEL_BOT)
                    } else if resp.hovered() {
                        (STEEL_MID, STEEL_BOT, DARK_BEVEL)
                    } else {
                        (STEEL_BOT, DARK_BEVEL, DARK_BEVEL)
                    };
                    theme::paint_metallic_surface(painter, rect, t, m, b, 3);
                    if active {
                        painter.line_segment(
                            [
                                egui::Pos2::new(rect.left() + 10.0, rect.bottom() - 2.0),
                                egui::Pos2::new(rect.right() - 10.0, rect.bottom() - 2.0),
                            ],
                            Stroke::new(1.5_f32, GOLD_RAIL),
                        );
                    }
                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::monospace(8.5),
                        if active { CHROME_TOP } else { TEXT_MUTED },
                    );
                }
            }
        });
    });

    actions
}

fn render_equalizer_tab(
    ui: &mut Ui,
    eq: &mut EqState,
    balance: &mut f32,
    actions: &mut SettingsActions,
) {
    let inner = egui::Frame::new()
        .fill(STEEL_BOT)
        .stroke(Stroke::new(1.0_f32, DARK_BEVEL))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(egui::Margin::same(8));

    inner.show(ui, |ui| {
        ui.horizontal_top(|ui| {
            // Left control column (L-R balance + ON / AUTO / RESET capsules).
            ui.vertical(|ui| {
                ui.set_width(116.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("L").monospace().size(8.5).color(TEXT_MUTED));
                    let bal_resp = theme::draw_winamp_rail_slider(
                        ui,
                        ui.id().with("eq_bal_slider"),
                        balance,
                        -1.0..=1.0,
                        true,
                        78.0,
                    )
                    .on_hover_text("Balance (double-click to center)");
                    if bal_resp.double_clicked() {
                        *balance = 0.0;
                        actions.balance_changed = true;
                        actions.balance_committed = true;
                    } else {
                        if bal_resp.changed() {
                            actions.balance_changed = true;
                        }
                        if bal_resp.drag_stopped() {
                            actions.balance_committed = true;
                        }
                    }
                    ui.label(RichText::new("R").monospace().size(8.5).color(TEXT_MUTED));
                });

                ui.add_space(10.0);
                if theme::draw_chrome_capsule(
                    ui,
                    "ON",
                    eq.enabled,
                    "Enable graphic equalizer preamp",
                )
                .clicked()
                {
                    eq.enabled = !eq.enabled;
                    actions.eq_changed = true;
                }
                ui.add_space(4.0);
                if theme::draw_chrome_capsule(ui, "AUTO", eq.auto, "Toggle auto-EQ").clicked() {
                    eq.auto = !eq.auto;
                    actions.eq_changed = true;
                }
                ui.add_space(4.0);
                if theme::draw_chrome_capsule(ui, "RESET", false, "Reset all EQ bands to 0 dB")
                    .clicked()
                {
                    eq.reset();
                    actions.eq_changed = true;
                }
            });

            ui.add_space(6.0);
            // Preamp column.
            if theme::draw_vertical_eq_slider(
                ui,
                ui.id().with("eq_preamp"),
                &mut eq.preamp_db,
                "PREAMP",
            )
            .changed()
            {
                actions.eq_changed = true;
            }

            ui.add_space(6.0);
            // +12 / 0 / -12 scale labels.
            ui.vertical(|ui| {
                ui.set_width(30.0);
                ui.add_space(4.0);
                ui.label(
                    RichText::new("+12dB")
                        .monospace()
                        .size(7.0)
                        .color(TEXT_MUTED),
                );
                ui.add_space(30.0);
                ui.label(
                    RichText::new(" 0 dB")
                        .monospace()
                        .size(7.0)
                        .color(TEXT_MUTED),
                );
                ui.add_space(30.0);
                ui.label(
                    RichText::new("-12dB")
                        .monospace()
                        .size(7.0)
                        .color(TEXT_MUTED),
                );
            });

            // 10 graphic EQ frequency bands.
            ui.spacing_mut().item_spacing.x = 3.0;
            for (idx, label) in EQ_LABELS.iter().enumerate() {
                if theme::draw_vertical_eq_slider(
                    ui,
                    ui.id().with(("eq_band", idx)),
                    &mut eq.bands_db[idx],
                    label,
                )
                .changed()
                {
                    actions.eq_changed = true;
                }
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn render_spotify_tab(
    ui: &mut Ui,
    settings: &mut AppSettings,
    spotify_state: &SpotifyConnectionState,
    receiver_status: &ReceiverStatus,
    spotify_devices: &[SpotifyDevice],
    selected_spotify_device: &mut Option<String>,
    client_id_input: &mut String,
    actions: &mut SettingsActions,
) {
    let inner = egui::Frame::new()
        .fill(LCD_GLASS)
        .stroke(Stroke::new(1.0_f32, DARK_BEVEL))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(egui::Margin::same(10));

    inner.show(ui, |ui| {
        let (status_text, status_color) = match spotify_state {
            SpotifyConnectionState::Disconnected => ("DISCONNECTED".to_string(), TEXT_MUTED),
            SpotifyConnectionState::Authorizing { .. } => {
                ("WAITING FOR BROWSER AUTHORIZATION...".to_string(), ACCENT_AMBER)
            }
            SpotifyConnectionState::Connected {
                user_name,
                device_name,
            } => {
                let dev = device_name.as_deref().unwrap_or("No active device");
                (format!("CONNECTED: {user_name}  •  {dev}"), LCD_PRIMARY)
            }
            SpotifyConnectionState::Error(err) => (format!("ERROR: {err}"), ACCENT_AMBER),
        };
        ui.label(
            RichText::new(status_text)
                .monospace()
                .size(10.0)
                .color(status_color),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new("Create a free app at developer.spotify.com/dashboard, add the Redirect URI below, and paste your Client ID.")
                .monospace()
                .size(8.5)
                .color(TEXT_MUTED),
        );
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("CLIENT ID")
                    .monospace()
                    .size(9.5)
                    .color(CHROME_TOP),
            );
            let edit = ui.add(
                egui::TextEdit::singleline(client_id_input)
                    .hint_text("Spotify app Client ID")
                    .desired_width((ui.available_width() - 10.0).clamp(180.0, 360.0))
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

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.label(
                RichText::new(format!("Redirect URI: {REDIRECT_URI}"))
                    .monospace()
                    .size(8.5)
                    .color(TEXT_MUTED),
            );
            if theme::draw_chrome_capsule(ui, "COPY URI", false, "Copy Redirect URI").clicked() {
                ui.ctx().copy_text(REDIRECT_URI.to_string());
            }
            if theme::draw_chrome_capsule(ui, "DASHBOARD", false, "Open Spotify Developer Dashboard")
                .clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(
                    "https://developer.spotify.com/dashboard",
                ));
            }
        });

        if let SpotifyConnectionState::Authorizing { auth_url } = spotify_state {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if theme::draw_primary_pill(ui, "COPY URL").clicked() {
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

        ui.add_space(6.0);
        // Companion local headless receiver daemon (`librespot` / `spotifyd`).
        let rx_frame = egui::Frame::new()
            .fill(STEEL_BOT)
            .stroke(Stroke::new(1.0_f32, DARK_BEVEL))
            .corner_radius(CornerRadius::same(3))
            .inner_margin(egui::Margin::same(6));
        rx_frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                match receiver_status {
                    ReceiverStatus::NotInstalled => {
                        ui.label(
                            RichText::new("LOCAL RECEIVER: NOT INSTALLED")
                                .monospace()
                                .size(8.5)
                                .color(ACCENT_AMBER),
                        );
                        if theme::draw_chrome_capsule(
                            ui,
                            "COPY INSTALL",
                            false,
                            "Copy CachyOS/Arch install command",
                        )
                        .clicked()
                        {
                            ui.ctx().copy_text("sudo pacman -S librespot".to_string());
                        }
                        if theme::draw_lcd_pill(ui, "RECHECK", false).clicked() {
                            actions.recheck_receiver = true;
                        }
                    }
                    ReceiverStatus::Stopped => {
                        ui.label(
                            RichText::new("LOCAL RECEIVER: STOPPED")
                                .monospace()
                                .size(8.5)
                                .color(TEXT_MUTED),
                        );
                        if theme::draw_primary_pill(ui, "START RECEIVER").clicked() {
                            actions.start_receiver = true;
                        }
                    }
                    ReceiverStatus::Starting => {
                        ui.label(
                            RichText::new("LOCAL RECEIVER: STARTING...")
                                .monospace()
                                .size(8.5)
                                .color(ACCENT_AMBER),
                        );
                        if theme::draw_chrome_capsule(ui, "STOP", false, "Stop receiver").clicked() {
                            actions.stop_receiver = true;
                        }
                    }
                    ReceiverStatus::NeedsAuth { auth_url } => {
                        ui.label(
                            RichText::new("RECEIVER: FINISH LOGIN IN BROWSER")
                                .monospace()
                                .size(8.5)
                                .color(ACCENT_AMBER),
                        );
                        if let Some(url) = auth_url
                            && theme::draw_primary_pill(ui, "COPY URL").clicked()
                        {
                            ui.ctx().copy_text(url.clone());
                        }
                        if theme::draw_chrome_capsule(ui, "STOP", false, "Stop receiver").clicked() {
                            actions.stop_receiver = true;
                        }
                    }
                    ReceiverStatus::Running { binary } => {
                        ui.label(
                            RichText::new(format!("● RECEIVER ONLINE ({binary} → AmpBear)"))
                                .monospace()
                                .size(8.5)
                                .color(LCD_PRIMARY),
                        );
                        if theme::draw_chrome_capsule(ui, "STOP", false, "Stop local receiver")
                            .clicked()
                        {
                            actions.stop_receiver = true;
                        }
                    }
                    ReceiverStatus::Error(err) => {
                        ui.add(
                            egui::Label::new(
                                RichText::new(err)
                                    .monospace()
                                    .size(8.5)
                                    .color(ACCENT_AMBER),
                            )
                            .wrap(),
                        )
                        .on_hover_text(err.as_str());
                        if theme::draw_primary_pill(ui, "RETRY").clicked() {
                            actions.start_receiver = true;
                        }
                    }
                }
            });
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(
                    RichText::new("BACKEND")
                        .monospace()
                        .size(8.0)
                        .color(CHROME_TOP),
                );
                let backend_label = settings
                    .receiver_backend
                    .as_deref()
                    .unwrap_or("Auto (PulseAudio)");
                egui::ComboBox::from_id_salt("ampbear_receiver_backend")
                    .selected_text(RichText::new(backend_label).monospace().size(8.0))
                    .width(140.0)
                    .show_ui(ui, |ui| {
                        for (val, label) in [
                            (None, "Auto (PulseAudio)"),
                            (Some("pulseaudio"), "pulseaudio"),
                            (Some("rodio"), "rodio"),
                            (Some("alsa"), "alsa"),
                        ] {
                            let selected = settings.receiver_backend.as_deref() == val;
                            if ui.selectable_label(selected, label).clicked() && !selected {
                                settings.receiver_backend = val.map(ToOwned::to_owned);
                                actions.settings_changed = true;
                                actions.settings_committed = true;
                                actions.receiver_backend_changed = true;
                            }
                        }
                    });
                if theme::draw_chrome_capsule(
                    ui,
                    "COPY LOG PATH",
                    false,
                    "Copy librespot.log path to clipboard",
                )
                .clicked()
                    && let Ok(log_path) = receiver::receiver_log_path()
                {
                    ui.ctx().copy_text(log_path.display().to_string());
                }
            });
            if ui
                .checkbox(
                    &mut settings.auto_start_receiver,
                    RichText::new("Auto-start local receiver (plays Spotify directly on this PC)")
                        .monospace()
                        .size(8.0)
                        .color(TEXT_MUTED),
                )
                .changed()
            {
                actions.settings_changed = true;
                actions.settings_committed = true;
            }
        });

        ui.add_space(6.0);
        if spotify_state.is_connected() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("CONNECT DEVICE")
                        .monospace()
                        .size(8.5)
                        .color(CHROME_TOP),
                );
                let current_name = selected_spotify_device
                    .as_deref()
                    .and_then(|id| spotify_devices.iter().find(|d| d.id == id))
                    .map(|d| format!("{} ({})", d.name, d.device_type))
                    .unwrap_or_else(|| "Auto (Active / First Available)".to_string());
                egui::ComboBox::from_id_salt("ampbear_spotify_device")
                    .selected_text(RichText::new(current_name).monospace().size(8.5))
                    .width(230.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                selected_spotify_device.is_none(),
                                "Auto (Active / First Available)",
                            )
                            .clicked()
                        {
                            *selected_spotify_device = None;
                            actions.spotify_device_changed = true;
                        }
                        for dev in spotify_devices {
                            let label = if dev.is_active {
                                format!("● {} ({})", dev.name, dev.device_type)
                            } else {
                                format!("{} ({})", dev.name, dev.device_type)
                            };
                            let selected =
                                selected_spotify_device.as_deref() == Some(dev.id.as_str());
                            if ui.selectable_label(selected, label).clicked() {
                                *selected_spotify_device = Some(dev.id.clone());
                                actions.spotify_device_changed = true;
                            }
                        }
                    });
                if theme::draw_chrome_capsule(
                    ui,
                    "REFRESH",
                    false,
                    "Refresh Spotify Connect devices",
                )
                .clicked()
                {
                    actions.refresh_spotify_devices = true;
                }
            });
            ui.add_space(6.0);
        }

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if spotify_state.is_connected() {
                if theme::draw_primary_pill(ui, "SYNC DEVICE").clicked() {
                    actions.sync_spotify = true;
                }
                if theme::draw_chrome_capsule(ui, "DISCONNECT", false, "Clear cached Spotify token")
                    .clicked()
                {
                    actions.disconnect_spotify = true;
                }
            } else if theme::draw_primary_pill(ui, "CONNECT SPOTIFY").clicked() {
                settings.spotify_client_id = Some(client_id_input.trim().to_string());
                actions.settings_changed = true;
                actions.settings_committed = true;
                actions.connect_spotify = true;
            }
        });
    });
}

fn render_audio_tab(
    ui: &mut Ui,
    settings: &mut AppSettings,
    layout: &mut LayoutState,
    available_devices: &[String],
    new_folder_input: &mut String,
    actions: &mut SettingsActions,
) {
    let inner = egui::Frame::new()
        .fill(LCD_GLASS)
        .stroke(Stroke::new(1.0_f32, DARK_BEVEL))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(egui::Margin::same(8));

    inner.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("DEVICE")
                    .monospace()
                    .size(9.0)
                    .color(CHROME_TOP),
            );
            let current_label = settings
                .audio_output_device
                .as_deref()
                .unwrap_or("System Default");
            egui::ComboBox::from_id_salt("ampbear_audio_device")
                .selected_text(RichText::new(current_label).monospace().size(9.0))
                .width(240.0)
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
            if theme::draw_chrome_capsule(ui, "REFRESH", false, "Rescan audio devices").clicked() {
                actions.refresh_devices = true;
            }
        });

        ui.add_space(5.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            if theme::draw_primary_pill(ui, "BROWSE FOLDER...").clicked() {
                actions.browse_local_folder = true;
            }
            if theme::draw_chrome_capsule(ui, "RESCAN", false, "Rescan configured folders")
                .clicked()
            {
                actions.rescan_local = true;
            }
            ui.add(
                egui::TextEdit::singleline(new_folder_input)
                    .hint_text("Or paste /path/to/music")
                    .desired_width((ui.available_width() - 52.0).clamp(110.0, 220.0))
                    .font(egui::FontId::monospace(9.0)),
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
                if theme::draw_lcd_pill(ui, "×", false).clicked() {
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

        ui.add_space(5.0);
        ui.horizontal(|ui| {
            let label = if layout.docked_mode {
                "DOCKED (WAYLAND-SAFE)"
            } else {
                "FLOATING VIEWPORTS"
            };
            if theme::draw_chrome_capsule(
                ui,
                label,
                layout.docked_mode,
                "Switch between docked drawers and floating OS windows",
            )
            .clicked()
            {
                layout.toggle_docked();
                settings.docked_fallback = layout.docked_mode;
                actions.settings_changed = true;
                actions.settings_committed = true;
            }
            if config::detect_wayland() {
                ui.label(
                    RichText::new("Wayland")
                        .monospace()
                        .size(8.5)
                        .color(TEXT_MUTED),
                );
            }
            ui.label(
                RichText::new("BITRATE")
                    .monospace()
                    .size(8.5)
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

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("CROSSFADE")
                    .monospace()
                    .size(8.5)
                    .color(TEXT_MUTED),
            );
            let mut cf = settings.crossfade_ms as f32;
            let resp = theme::draw_winamp_rail_slider(
                ui,
                ui.id().with("cfg_crossfade"),
                &mut cf,
                0.0..=(MAX_CROSSFADE_MS as f32),
                false,
                140.0,
            );
            if resp.changed() {
                settings.crossfade_ms = cf.round() as u32;
                actions.settings_changed = true;
            }
            if resp.drag_stopped() {
                actions.settings_committed = true;
            }
            ui.label(
                RichText::new(format!("{} ms", settings.crossfade_ms))
                    .monospace()
                    .size(8.5)
                    .color(TEXT_PRIMARY),
            );
            if ui
                .checkbox(
                    &mut settings.gapless_playback,
                    RichText::new("Gapless").monospace().size(8.5),
                )
                .changed()
            {
                actions.settings_changed = true;
                actions.settings_committed = true;
            }
            if ui
                .checkbox(
                    &mut settings.canvas_enabled,
                    RichText::new("Canvas").monospace().size(8.5),
                )
                .changed()
            {
                actions.settings_changed = true;
                actions.settings_committed = true;
            }
        });
    });
}
