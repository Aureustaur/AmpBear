use std::time::{Duration, Instant};

use egui::{ViewportBuilder, ViewportId};

use crate::config::{self, AppSettings};
use crate::state::{
    AdvanceOutcome, LayoutState, PlaybackState, PlaybackStatus, PlayerCommand, PlayerEvent,
    SpotifyConnectionState, TrackMetadata, TrackSource,
};
use crate::theme;
use crate::ui::settings;
use crate::ui::transport::{self, DeckActions};
use crate::ui::visualizer::{self, VisualizerState};
use crate::worker::WorkerBridge;

const MARQUEE_SPEED_PX_PER_SEC: f32 = 34.0;
const FRAME_INTERVAL: Duration = Duration::from_millis(33);

pub struct AmpBearApp {
    settings: AppSettings,
    layout: LayoutState,
    playback: PlaybackState,
    worker: WorkerBridge,
    spotify_state: SpotifyConnectionState,
    spotify_client_id_input: String,
    status_notice: Option<String>,
    visualizer: VisualizerState,
    demo_tracks: Vec<TrackMetadata>,
    current_track_idx: usize,
    cached_marquee: String,
    marquee_offset: f32,
    last_frame: Option<Instant>,
    settings_dirty: bool,
}

impl AmpBearApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_winamp_theme(&cc.egui_ctx);

        let settings = config::load().unwrap_or_default();
        let demo_tracks = build_demo_tracks();
        let initial_track = demo_tracks[0].clone();
        let cached_marquee = initial_track.marquee_text();
        let spotify_client_id_input = settings.resolve_spotify_client_id().unwrap_or_default();

        let layout = LayoutState {
            docked_mode: settings.docked_fallback,
            ..LayoutState::default()
        };
        let playback = PlaybackState::new(initial_track, settings.volume, settings.balance);
        let worker = WorkerBridge::spawn(cc.egui_ctx.clone());

        if let Some(client_id) = settings.resolve_spotify_client_id() {
            worker.send(PlayerCommand::RestoreSpotifySession { client_id });
        }

        Self {
            settings,
            layout,
            playback,
            worker,
            spotify_state: SpotifyConnectionState::Disconnected,
            spotify_client_id_input,
            status_notice: None,
            visualizer: VisualizerState::default(),
            demo_tracks,
            current_track_idx: 0,
            cached_marquee,
            marquee_offset: 0.0,
            last_frame: None,
            settings_dirty: false,
        }
    }

    fn drain_worker_events(&mut self) {
        for event in self.worker.drain_events() {
            match event {
                PlayerEvent::SpotifyStateChanged(state) => {
                    self.spotify_state = state;
                }
                PlayerEvent::PlaybackSynced {
                    track,
                    status,
                    position_ms,
                    shuffle,
                    repeat,
                    volume,
                    device_name,
                } => {
                    let changed = self.playback.track != track;
                    if changed {
                        self.cached_marquee = track.marquee_text();
                        self.marquee_offset = 0.0;
                    }
                    self.playback.track = track;
                    self.playback.status = status;
                    self.playback.position_ms = position_ms;
                    self.playback.shuffle = shuffle;
                    self.playback.repeat = repeat;
                    if let Some(vol) = volume {
                        self.playback.volume = vol;
                    }
                    if let SpotifyConnectionState::Connected {
                        device_name: active_device,
                        ..
                    } = &mut self.spotify_state
                        && device_name.is_some()
                    {
                        *active_device = device_name;
                    }
                }
                PlayerEvent::SpotifyNoActivePlayback => {
                    if matches!(self.playback.track.source, TrackSource::Spotify(_)) {
                        self.playback.status = PlaybackStatus::Stopped;
                    }
                }
                PlayerEvent::Notice(msg) => {
                    self.status_notice = Some(msg);
                }
                PlayerEvent::Error(err) => {
                    self.status_notice = Some(err);
                }
            }
        }
    }

    fn switch_demo_track(&mut self, index: usize) {
        let len = self.demo_tracks.len();
        if len == 0 {
            return;
        }
        self.current_track_idx = index % len;
        let next = self.demo_tracks[self.current_track_idx].clone();
        self.cached_marquee = next.marquee_text();
        self.marquee_offset = 0.0;
        self.playback.set_track(next);
    }

    fn next_track(&mut self) {
        if self.spotify_state.is_connected() {
            self.worker.send(PlayerCommand::NextTrack);
            return;
        }
        let next_idx = if self.playback.shuffle && self.demo_tracks.len() > 1 {
            (self.current_track_idx
                + 1
                + (self.playback.position_ms as usize % (self.demo_tracks.len() - 1)))
                % self.demo_tracks.len()
        } else {
            (self.current_track_idx + 1) % self.demo_tracks.len()
        };
        self.switch_demo_track(next_idx);
    }

    fn prev_track(&mut self) {
        if self.spotify_state.is_connected() {
            self.worker.send(PlayerCommand::PreviousTrack);
            return;
        }
        if self.playback.position_ms > 3_000 {
            self.playback.seek_to_ms(0);
            self.marquee_offset = 0.0;
            return;
        }
        let prev_idx =
            (self.current_track_idx + self.demo_tracks.len() - 1) % self.demo_tracks.len();
        self.switch_demo_track(prev_idx);
    }

    fn apply_deck_actions(&mut self, ctx: &egui::Context, actions: DeckActions) {
        if actions.dismiss_notice {
            self.status_notice = None;
        }
        if actions.open_settings {
            self.layout.show_settings = true;
        }
        if actions.prev_track {
            self.prev_track();
        }
        if actions.play {
            if self.spotify_state.is_connected() {
                self.worker.send(PlayerCommand::Play);
            } else {
                self.playback.play();
            }
            self.last_frame = Some(Instant::now());
            ctx.request_repaint_after(FRAME_INTERVAL);
        }
        if actions.pause {
            if self.spotify_state.is_connected() {
                self.worker.send(PlayerCommand::Pause);
            } else {
                self.playback.pause();
            }
        }
        if actions.stop {
            if self.spotify_state.is_connected() {
                self.worker.send(PlayerCommand::Stop);
            } else {
                self.playback.stop();
                self.marquee_offset = 0.0;
            }
        }
        if actions.next_track {
            self.next_track();
        }
        if let Some(frac) = actions.seek_fraction {
            self.playback.seek_fraction(frac);
            if self.spotify_state.is_connected() {
                self.worker
                    .send(PlayerCommand::SeekMs(self.playback.position_ms));
            }
        }
        if actions.toggle_shuffle {
            let next = !self.playback.shuffle;
            self.playback.shuffle = next;
            if self.spotify_state.is_connected() {
                self.worker.send(PlayerCommand::SetShuffle(next));
            }
        }
        if actions.cycle_repeat {
            self.playback.repeat.cycle();
            if self.spotify_state.is_connected() {
                self.worker
                    .send(PlayerCommand::SetRepeat(self.playback.repeat));
            }
        }
        if actions.volume_committed && self.spotify_state.is_connected() {
            self.worker
                .send(PlayerCommand::SetVolume(self.playback.volume));
        }

        self.apply_settings_actions(actions.settings_actions);

        if actions.settings_changed {
            self.settings_dirty = true;
        }
        if actions.settings_committed {
            self.persist_settings_if_dirty();
        }
    }

    fn apply_settings_actions(&mut self, sa: settings::SettingsActions) {
        if sa.settings_changed {
            self.settings_dirty = true;
        }
        if sa.settings_committed {
            self.persist_settings_if_dirty();
        }
        if sa.connect_spotify {
            let client_id = self.spotify_client_id_input.trim().to_string();
            if client_id.is_empty() {
                self.status_notice =
                    Some("Enter a Spotify Developer Client ID before connecting".to_string());
            } else {
                self.settings.spotify_client_id = Some(client_id.clone());
                self.settings_dirty = true;
                self.persist_settings_if_dirty();
                self.worker
                    .send(PlayerCommand::AuthenticateSpotify { client_id });
            }
        }
        if sa.disconnect_spotify {
            self.worker.send(PlayerCommand::DisconnectSpotify);
            self.switch_demo_track(0);
            self.playback.status = PlaybackStatus::Stopped;
        }
        if sa.sync_spotify {
            self.worker.send(PlayerCommand::PollSpotifyNow);
        }
    }

    fn render_floating_viewports(&mut self, ctx: &egui::Context) {
        if self.layout.docked_mode {
            return;
        }

        if self.layout.show_visualizer {
            let id = ViewportId::from_hash_of("ampbear_vis");
            let builder = ViewportBuilder::default()
                .with_title("AmpBear — Spectrum Visualizer")
                .with_inner_size([360.0, 140.0])
                .with_min_inner_size([260.0, 110.0]);
            let vis_label = match self.playback.status {
                PlaybackStatus::Playing => "LIVE 20-BAND",
                PlaybackStatus::Paused => "PAUSED",
                PlaybackStatus::Stopped => "IDLE",
            };
            ctx.show_viewport_immediate(id, builder, |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.layout.show_visualizer = false;
                }
                let frame = egui::Frame::central_panel(&ctx.style())
                    .fill(theme::CHASSIS_BG)
                    .inner_margin(egui::Margin::same(6));
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    visualizer::render(ui, &self.visualizer, vis_label);
                });
            });
        }

        if self.layout.show_settings {
            let id = ViewportId::from_hash_of("ampbear_cfg");
            let builder = ViewportBuilder::default()
                .with_title("AmpBear — Settings & Spotify")
                .with_inner_size([430.0, 300.0])
                .with_min_inner_size([360.0, 260.0]);
            let mut pending = settings::SettingsActions::default();
            ctx.show_viewport_immediate(id, builder, |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.layout.show_settings = false;
                }
                let frame = egui::Frame::central_panel(&ctx.style())
                    .fill(theme::CHASSIS_BG)
                    .inner_margin(egui::Margin::same(6));
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    pending = settings::render(
                        ui,
                        &mut self.settings,
                        &mut self.layout,
                        &self.spotify_state,
                        &mut self.spotify_client_id_input,
                    );
                });
            });
            self.apply_settings_actions(pending);
        }

        if self.layout.show_library {
            let id = ViewportId::from_hash_of("ampbear_lib");
            let builder = ViewportBuilder::default()
                .with_title("AmpBear — Library")
                .with_inner_size([420.0, 240.0])
                .with_min_inner_size([300.0, 140.0]);
            ctx.show_viewport_immediate(id, builder, |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.layout.show_library = false;
                }
                let frame = egui::Frame::central_panel(&ctx.style())
                    .fill(theme::CHASSIS_BG)
                    .inner_margin(egui::Margin::same(6));
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    transport::render_phase4_placeholder(
                        ui,
                        true,
                        "LIBRARY",
                        "Phase 4 — Playlists, Daily Mixes, Radio, and Local tabs",
                    );
                });
            });
        }

        if self.layout.show_art {
            let id = ViewportId::from_hash_of("ampbear_art");
            let builder = ViewportBuilder::default()
                .with_title("AmpBear — Album Art")
                .with_inner_size([280.0, 280.0])
                .with_min_inner_size([180.0, 180.0]);
            ctx.show_viewport_immediate(id, builder, |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.layout.show_art = false;
                }
                let frame = egui::Frame::central_panel(&ctx.style())
                    .fill(theme::CHASSIS_BG)
                    .inner_margin(egui::Margin::same(6));
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    transport::render_phase4_placeholder(
                        ui,
                        true,
                        "ALBUM ART",
                        "Phase 4 — High-res LRU cover cache & optional Canvas feed",
                    );
                });
            });
        }

        if self.layout.mini_mode {
            let id = ViewportId::from_hash_of("ampbear_mini");
            let builder = ViewportBuilder::default()
                .with_title("AmpBear — Mini")
                .with_inner_size([460.0, 44.0])
                .with_min_inner_size([360.0, 40.0]);
            let mut mini_actions = DeckActions::default();
            ctx.show_viewport_immediate(id, builder, |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.layout.mini_mode = false;
                }
                let frame = egui::Frame::central_panel(&ctx.style())
                    .fill(theme::CHASSIS_BG)
                    .inner_margin(egui::Margin::same(4));
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    transport::render_windowshade_bar(
                        ui,
                        &mut self.layout,
                        &self.playback,
                        &self.visualizer,
                        &self.cached_marquee,
                        &mut mini_actions,
                    );
                });
            });
            self.apply_deck_actions(ctx, mini_actions);
        }
    }

    fn persist_settings_if_dirty(&mut self) {
        if !self.settings_dirty {
            return;
        }
        self.settings.volume = self.playback.volume;
        self.settings.balance = self.playback.balance;
        self.settings.docked_fallback = self.layout.docked_mode;
        if config::save(&self.settings).is_ok() {
            self.settings_dirty = false;
        }
    }
}

impl eframe::App for AmpBearApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_worker_events();

        let now = Instant::now();
        let delta = self
            .last_frame
            .map(|prev| now.saturating_duration_since(prev))
            .unwrap_or(Duration::ZERO);
        self.last_frame = Some(now);
        let clamped = delta.min(Duration::from_millis(250));

        let playing = self.playback.status == PlaybackStatus::Playing;
        if playing {
            let delta_ms = clamped.as_millis() as u64;
            if self.playback.advance_ms(delta_ms) == AdvanceOutcome::ReachedEndAdvanceNext
                && !self.spotify_state.is_connected()
            {
                self.next_track();
            }
            self.marquee_offset += clamped.as_secs_f32() * MARQUEE_SPEED_PX_PER_SEC;
        }

        self.visualizer.update(
            clamped.as_secs_f32(),
            playing,
            self.playback.volume,
            self.playback.track.visual_seed(),
        );

        if playing || self.visualizer.is_active() {
            ctx.request_repaint_after(FRAME_INTERVAL);
        }

        let panel_frame = egui::Frame::central_panel(&ctx.style())
            .fill(theme::CHASSIS_BG)
            .inner_margin(egui::Margin::same(8));

        let actions = egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ctx, |ui| {
                transport::render(
                    ui,
                    &mut self.layout,
                    &mut self.playback,
                    &mut self.settings,
                    &self.spotify_state,
                    &mut self.spotify_client_id_input,
                    self.status_notice.as_deref(),
                    &self.visualizer,
                    &self.cached_marquee,
                    self.marquee_offset,
                )
            })
            .inner;

        self.apply_deck_actions(ctx, actions);
        self.render_floating_viewports(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist_settings_if_dirty();
    }
}

fn build_demo_tracks() -> Vec<TrackMetadata> {
    vec![
        TrackMetadata {
            title: "Midnight LCD Overdrive (Modern Classic Extended Mix)".to_string(),
            artist: "AmpBear Demo Deck".to_string(),
            album: "Phase 1 Showcase".to_string(),
            duration_ms: 214_000,
            bitrate_kbps: 320,
            sample_rate_hz: 44_100,
            channels: 2,
            source: TrackSource::Demo,
        },
        TrackMetadata {
            title: "Brushed Metal Pulse".to_string(),
            artist: "K'Tharr Labs".to_string(),
            album: "Bear Built Sessions".to_string(),
            duration_ms: 178_000,
            bitrate_kbps: 960,
            sample_rate_hz: 48_000,
            channels: 2,
            source: TrackSource::Demo,
        },
        TrackMetadata {
            title: "Phosphor Peak Hold".to_string(),
            artist: "Winamp Tribute".to_string(),
            album: "Night Shift".to_string(),
            duration_ms: 145_000,
            bitrate_kbps: 192,
            sample_rate_hz: 44_100,
            channels: 1,
            source: TrackSource::Demo,
        },
    ]
}
