use std::time::{Duration, Instant};

use egui::{ViewportBuilder, ViewportId};

use crate::artwork::ArtCache;
use crate::config::{self, AppSettings};
use crate::local_audio;
use crate::state::{
    ActiveBackend, AdvanceOutcome, LayoutState, LibraryState, LibraryTab, PlaybackState,
    PlaybackStatus, PlayerCommand, PlayerEvent, RepeatMode, SpotifyConnectionState, TrackMetadata,
    TrackSource,
};
use crate::theme;
use crate::ui::art;
use crate::ui::library;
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
    active_backend: ActiveBackend,
    worker: WorkerBridge,
    spotify_state: SpotifyConnectionState,
    spotify_client_id_input: String,
    available_devices: Vec<String>,
    new_folder_input: String,
    library: LibraryState,
    art_cache: ArtCache,
    local_spectrum: Option<[f32; 20]>,
    status_notice: Option<String>,
    visualizer: VisualizerState,
    demo_tracks: Vec<TrackMetadata>,
    current_track_idx: usize,
    current_local_idx: usize,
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
        let available_devices = local_audio::list_output_devices();

        let layout = LayoutState {
            docked_mode: settings.docked_fallback,
            ..LayoutState::default()
        };
        let playback = PlaybackState::new(initial_track, settings.volume, settings.balance);
        let worker = WorkerBridge::spawn(cc.egui_ctx.clone());

        if let Some(client_id) = settings.resolve_spotify_client_id() {
            worker.send(PlayerCommand::RestoreSpotifySession { client_id });
        }

        let mut library = LibraryState::default();
        if !settings.local_folders.is_empty() {
            library.scanning_local = true;
            worker.send(PlayerCommand::ScanLocalFolders(
                settings.local_folders.clone(),
            ));
        }

        Self {
            settings,
            layout,
            playback,
            active_backend: ActiveBackend::Demo,
            worker,
            spotify_state: SpotifyConnectionState::Disconnected,
            spotify_client_id_input,
            available_devices,
            new_folder_input: String::new(),
            library,
            art_cache: ArtCache::default(),
            local_spectrum: None,
            status_notice: None,
            visualizer: VisualizerState::default(),
            demo_tracks,
            current_track_idx: 0,
            current_local_idx: 0,
            cached_marquee,
            marquee_offset: 0.0,
            last_frame: None,
            settings_dirty: false,
        }
    }

    fn request_art_for_current_track(&mut self) {
        if let Some(ref art_key) = self.playback.track.art_key
            && self.art_cache.mark_pending(art_key)
        {
            self.worker.send(PlayerCommand::FetchAlbumArt {
                art_key: art_key.clone(),
            });
        }
    }

    fn drain_worker_events(&mut self, ctx: &egui::Context) {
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
                    if self.active_backend == ActiveBackend::Local {
                        continue;
                    }
                    self.active_backend = ActiveBackend::Spotify;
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
                    if changed {
                        self.request_art_for_current_track();
                    }
                }
                PlayerEvent::SpotifyNoActivePlayback => {
                    if self.active_backend == ActiveBackend::Spotify {
                        self.playback.status = PlaybackStatus::Stopped;
                    }
                }
                PlayerEvent::SpotifyLibraryLoaded {
                    playlists,
                    daily_mixes,
                } => {
                    self.library.loading_spotify_library = false;
                    self.library.playlists = playlists;
                    self.library.daily_mixes = daily_mixes;
                }
                PlayerEvent::PlaylistTracksLoaded {
                    playlist_id,
                    tracks,
                } => {
                    if self.library.selected_playlist_id.as_deref() == Some(playlist_id.as_str()) {
                        self.library.playlist_tracks = tracks;
                    }
                }
                PlayerEvent::RadioTracksLoaded { seed_label, tracks } => {
                    self.library.radio_seed_label = Some(seed_label);
                    self.library.radio_tracks = tracks;
                    self.library.active_tab = LibraryTab::Radio;
                }
                PlayerEvent::TrackLikeUpdated { track_id, liked } => {
                    if liked {
                        self.library.liked_track_ids.insert(track_id);
                        self.status_notice = Some("Saved track to Spotify Likes".to_string());
                    } else {
                        self.library.liked_track_ids.remove(&track_id);
                        self.status_notice = Some("Removed track from Spotify Likes".to_string());
                    }
                }
                PlayerEvent::LocalLibraryScanned { tracks } => {
                    self.library.scanning_local = false;
                    let count = tracks.len();
                    self.library.local_tracks = tracks;
                    self.status_notice = Some(format!("Indexed {count} local audio track(s)"));
                }
                PlayerEvent::LocalPlaybackUpdated {
                    track,
                    status,
                    position_ms,
                } => {
                    self.active_backend = ActiveBackend::Local;
                    let changed = self.playback.track != track;
                    if changed {
                        self.cached_marquee = track.marquee_text();
                        self.marquee_offset = 0.0;
                    }
                    self.playback.track = track;
                    self.playback.status = status;
                    self.playback.position_ms = position_ms;
                    if changed {
                        self.request_art_for_current_track();
                    }
                }
                PlayerEvent::LocalTrackFinished => {
                    self.handle_local_track_finished();
                }
                PlayerEvent::LocalSpectrum(bands) => {
                    self.local_spectrum = Some(bands);
                }
                PlayerEvent::AlbumArtLoaded {
                    art_key,
                    width,
                    height,
                    rgba,
                } => {
                    self.art_cache
                        .insert_rgba(ctx, art_key, width, height, rgba);
                }
                PlayerEvent::AlbumArtFailed { art_key } => {
                    self.art_cache.clear_pending(&art_key);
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

    fn handle_local_track_finished(&mut self) {
        if self.library.local_tracks.is_empty() {
            self.playback.status = PlaybackStatus::Stopped;
            return;
        }
        match self.playback.repeat {
            RepeatMode::One => {
                let track = self.library.local_tracks
                    [self.current_local_idx % self.library.local_tracks.len()]
                .clone();
                self.play_track(track);
            }
            RepeatMode::All => {
                self.next_local_track();
            }
            RepeatMode::Off => {
                if self.current_local_idx + 1 < self.library.local_tracks.len() {
                    self.next_local_track();
                } else {
                    self.playback.status = PlaybackStatus::Stopped;
                }
            }
        }
    }

    fn play_track(&mut self, track: TrackMetadata) {
        match &track.source {
            TrackSource::Spotify(id) => {
                self.active_backend = ActiveBackend::Spotify;
                self.local_spectrum = None;
                self.worker.send(PlayerCommand::PlaySpotifyTrack {
                    track_id: id.clone(),
                });
            }
            TrackSource::Local(path) => {
                if let Some(pos) = self.library.local_tracks.iter().position(|t| t == &track) {
                    self.current_local_idx = pos;
                }
                self.active_backend = ActiveBackend::Local;
                self.cached_marquee = track.marquee_text();
                self.marquee_offset = 0.0;
                self.playback.track = track.clone();
                self.playback.position_ms = 0;
                self.playback.status = PlaybackStatus::Playing;
                self.request_art_for_current_track();
                self.worker.send(PlayerCommand::PlayLocalTrack {
                    path: path.clone(),
                    track: Box::new(track),
                    volume: self.playback.volume,
                    device: self.settings.audio_output_device.clone(),
                });
            }
            TrackSource::Demo => {
                self.active_backend = ActiveBackend::Demo;
                self.local_spectrum = None;
                self.cached_marquee = track.marquee_text();
                self.marquee_offset = 0.0;
                self.playback.set_track(track);
                self.playback.play();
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

    fn next_local_track(&mut self) {
        let len = self.library.local_tracks.len();
        if len == 0 {
            return;
        }
        let next_idx = if self.playback.shuffle && len > 1 {
            (self.current_local_idx + 1 + (self.playback.position_ms as usize % (len - 1))) % len
        } else {
            (self.current_local_idx + 1) % len
        };
        let track = self.library.local_tracks[next_idx].clone();
        self.current_local_idx = next_idx;
        self.play_track(track);
    }

    fn prev_local_track(&mut self) {
        let len = self.library.local_tracks.len();
        if len == 0 {
            return;
        }
        if self.playback.position_ms > 3_000 {
            self.playback.seek_to_ms(0);
            self.worker.send(PlayerCommand::SeekMs(0));
            return;
        }
        let prev_idx = (self.current_local_idx + len - 1) % len;
        let track = self.library.local_tracks[prev_idx].clone();
        self.current_local_idx = prev_idx;
        self.play_track(track);
    }

    fn next_track(&mut self) {
        match self.active_backend {
            ActiveBackend::Spotify if self.spotify_state.is_connected() => {
                self.worker.send(PlayerCommand::NextTrack);
            }
            ActiveBackend::Local => {
                self.next_local_track();
            }
            _ => {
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
        }
    }

    fn prev_track(&mut self) {
        match self.active_backend {
            ActiveBackend::Spotify if self.spotify_state.is_connected() => {
                self.worker.send(PlayerCommand::PreviousTrack);
            }
            ActiveBackend::Local => {
                self.prev_local_track();
            }
            _ => {
                if self.playback.position_ms > 3_000 {
                    self.playback.seek_to_ms(0);
                    self.marquee_offset = 0.0;
                    return;
                }
                let prev_idx =
                    (self.current_track_idx + self.demo_tracks.len() - 1) % self.demo_tracks.len();
                self.switch_demo_track(prev_idx);
            }
        }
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
            match self.active_backend {
                ActiveBackend::Spotify if self.spotify_state.is_connected() => {
                    self.worker.send(PlayerCommand::Play);
                }
                ActiveBackend::Local => {
                    self.worker.send(PlayerCommand::Play);
                    self.playback.play();
                }
                _ => self.playback.play(),
            }
            self.last_frame = Some(Instant::now());
            ctx.request_repaint_after(FRAME_INTERVAL);
        }
        if actions.pause {
            match self.active_backend {
                ActiveBackend::Spotify if self.spotify_state.is_connected() => {
                    self.worker.send(PlayerCommand::Pause);
                }
                ActiveBackend::Local => {
                    self.worker.send(PlayerCommand::Pause);
                    self.playback.pause();
                }
                _ => self.playback.pause(),
            }
        }
        if actions.stop {
            match self.active_backend {
                ActiveBackend::Spotify if self.spotify_state.is_connected() => {
                    self.worker.send(PlayerCommand::Stop);
                }
                ActiveBackend::Local => {
                    self.worker.send(PlayerCommand::Stop);
                    self.playback.stop();
                    self.marquee_offset = 0.0;
                }
                _ => {
                    self.playback.stop();
                    self.marquee_offset = 0.0;
                }
            }
        }
        if actions.next_track {
            self.next_track();
        }
        if let Some(frac) = actions.seek_fraction {
            self.playback.seek_fraction(frac);
            if matches!(
                self.active_backend,
                ActiveBackend::Spotify | ActiveBackend::Local
            ) {
                self.worker
                    .send(PlayerCommand::SeekMs(self.playback.position_ms));
            }
        }
        if actions.toggle_shuffle {
            let next = !self.playback.shuffle;
            self.playback.shuffle = next;
            if self.active_backend == ActiveBackend::Spotify && self.spotify_state.is_connected() {
                self.worker.send(PlayerCommand::SetShuffle(next));
            }
        }
        if actions.cycle_repeat {
            self.playback.repeat.cycle();
            if self.active_backend == ActiveBackend::Spotify && self.spotify_state.is_connected() {
                self.worker
                    .send(PlayerCommand::SetRepeat(self.playback.repeat));
            }
        }
        if actions.volume_committed
            && matches!(
                self.active_backend,
                ActiveBackend::Spotify | ActiveBackend::Local
            )
        {
            self.worker
                .send(PlayerCommand::SetVolume(self.playback.volume));
        }

        self.apply_settings_actions(actions.settings_actions);
        self.apply_library_actions(ctx, actions.library_actions);

        if actions.art_actions.settings_changed {
            self.settings_dirty = true;
        }
        if actions.art_actions.settings_committed {
            self.persist_settings_if_dirty();
        }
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
        if sa.refresh_devices {
            self.available_devices = local_audio::list_output_devices();
        }
        if sa.audio_device_changed {
            self.worker.send(PlayerCommand::SetAudioDevice(
                self.settings.audio_output_device.clone(),
            ));
        }
        if sa.rescan_local {
            self.library.scanning_local = true;
            self.worker.send(PlayerCommand::ScanLocalFolders(
                self.settings.local_folders.clone(),
            ));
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
            if self.active_backend == ActiveBackend::Spotify {
                self.active_backend = ActiveBackend::Demo;
                self.switch_demo_track(0);
                self.playback.status = PlaybackStatus::Stopped;
            }
        }
        if sa.sync_spotify {
            self.worker.send(PlayerCommand::PollSpotifyNow);
        }
    }

    fn apply_library_actions(&mut self, ctx: &egui::Context, la: library::LibraryActions) {
        if la.refresh_spotify {
            self.library.loading_spotify_library = true;
            self.worker.send(PlayerCommand::RefreshSpotifyLibrary);
        }
        if la.rescan_local {
            self.library.scanning_local = true;
            self.worker.send(PlayerCommand::ScanLocalFolders(
                self.settings.local_folders.clone(),
            ));
        }
        if let Some(playlist_id) = la.select_playlist {
            self.library.playlist_tracks.clear();
            self.worker
                .send(PlayerCommand::LoadPlaylistTracks { playlist_id });
        }
        if let Some(track) = la.play_track {
            self.play_track(track);
        }
        if let Some((track_id, liked)) = la.toggle_like {
            self.worker
                .send(PlayerCommand::SetTrackLiked { track_id, liked });
        }
        if let Some((playlist_id, track_id)) = la.add_to_playlist {
            self.worker.send(PlayerCommand::AddTrackToPlaylist {
                playlist_id,
                track_id,
            });
        }
        if let Some((artist_id, seed_label)) = la.start_radio {
            self.worker.send(PlayerCommand::StartRadio {
                artist_id,
                seed_label,
            });
        }
        if let Some(text) = la.copy_text {
            ctx.copy_text(text);
            self.status_notice = Some("Copied link / path to clipboard".to_string());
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
                .with_inner_size([450.0, 400.0])
                .with_min_inner_size([380.0, 320.0]);
            let mut pending = settings::SettingsActions::default();
            ctx.show_viewport_immediate(id, builder, |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.layout.show_settings = false;
                }
                let frame = egui::Frame::central_panel(&ctx.style())
                    .fill(theme::CHASSIS_BG)
                    .inner_margin(egui::Margin::same(6));
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        pending = settings::render(
                            ui,
                            &mut self.settings,
                            &mut self.layout,
                            &self.spotify_state,
                            &mut self.spotify_client_id_input,
                            &self.available_devices,
                            &mut self.new_folder_input,
                        );
                    });
                });
            });
            self.apply_settings_actions(pending);
        }

        if self.layout.show_library {
            let id = ViewportId::from_hash_of("ampbear_lib");
            let builder = ViewportBuilder::default()
                .with_title("AmpBear — Library")
                .with_inner_size([460.0, 340.0])
                .with_min_inner_size([340.0, 220.0]);
            let mut lib_pending = library::LibraryActions::default();
            ctx.show_viewport_immediate(id, builder, |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.layout.show_library = false;
                }
                let frame = egui::Frame::central_panel(&ctx.style())
                    .fill(theme::CHASSIS_BG)
                    .inner_margin(egui::Margin::same(6));
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    lib_pending =
                        library::render(ui, &mut self.library, self.spotify_state.is_connected());
                });
            });
            self.apply_library_actions(ctx, lib_pending);
        }

        if self.layout.show_art {
            let id = ViewportId::from_hash_of("ampbear_art");
            let builder = ViewportBuilder::default()
                .with_title("AmpBear — Album Art")
                .with_inner_size([290.0, 340.0])
                .with_min_inner_size([200.0, 240.0]);
            let mut art_pending = art::ArtActions::default();
            ctx.show_viewport_immediate(id, builder, |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.layout.show_art = false;
                }
                let frame = egui::Frame::central_panel(&ctx.style())
                    .fill(theme::CHASSIS_BG)
                    .inner_margin(egui::Margin::same(6));
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    art_pending = art::render(
                        ui,
                        &self.playback.track,
                        &mut self.art_cache,
                        &mut self.settings,
                    );
                });
            });
            if art_pending.settings_changed {
                self.settings_dirty = true;
            }
            if art_pending.settings_committed {
                self.persist_settings_if_dirty();
            }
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
        self.drain_worker_events(ctx);

        let now = Instant::now();
        let delta = self
            .last_frame
            .map(|prev| now.saturating_duration_since(prev))
            .unwrap_or(Duration::ZERO);
        self.last_frame = Some(now);
        let clamped = delta.min(Duration::from_millis(250));

        let playing = self.playback.status == PlaybackStatus::Playing;
        if playing {
            if self.active_backend == ActiveBackend::Demo {
                let delta_ms = clamped.as_millis() as u64;
                if self.playback.advance_ms(delta_ms) == AdvanceOutcome::ReachedEndAdvanceNext {
                    self.next_track();
                }
            }
            self.marquee_offset += clamped.as_secs_f32() * MARQUEE_SPEED_PX_PER_SEC;
        }

        if self.active_backend == ActiveBackend::Local
            && playing
            && let Some(ref bands) = self.local_spectrum
        {
            self.visualizer
                .update_from_spectrum(clamped.as_secs_f32(), bands);
        } else {
            self.visualizer.update(
                clamped.as_secs_f32(),
                playing,
                self.playback.volume,
                self.playback.track.visual_seed(),
            );
        }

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
                    &mut self.library,
                    &mut self.art_cache,
                    &self.spotify_state,
                    &mut self.spotify_client_id_input,
                    &self.available_devices,
                    &mut self.new_folder_input,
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
            art_key: None,
            external_url: None,
            artist_id: None,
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
            art_key: None,
            external_url: None,
            artist_id: None,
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
            art_key: None,
            external_url: None,
            artist_id: None,
        },
    ]
}
