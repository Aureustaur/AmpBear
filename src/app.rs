use std::time::{Duration, Instant};

use egui::{Vec2, ViewportBuilder, ViewportCommand, ViewportId};

use crate::artwork::{self, ArtCache};
use crate::config::{self, AppSettings};
use crate::local_audio;
use crate::receiver;
use crate::state::{
    ActiveBackend, ConfigTab, EqState, LayoutState, LibraryState, LibraryTab, PlaybackState,
    PlaybackStatus, PlayerCommand, PlayerEvent, ReceiverStatus, RepeatMode, SpotifyConnectionState,
    SpotifyDevice, TrackMetadata, TrackSource,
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

const WINDOW_MIN_WIDTH: f32 = 580.0;
const WINDOW_DEFAULT_WIDTH: f32 = 620.0;
const DECK_BASE_HEIGHT: f32 = 184.0;
const MINI_HEIGHT: f32 = 42.0;
const MAX_WINDOW_HEIGHT: f32 = 780.0;

/// Computes the target OS window inner height for the currently open docked modules.
pub fn desired_docked_height(layout: &LayoutState, has_notice: bool) -> f32 {
    if layout.mini_mode && layout.docked_mode {
        return MINI_HEIGHT;
    }

    let mut height = DECK_BASE_HEIGHT;
    if has_notice {
        height += 22.0;
    }

    if layout.docked_mode {
        if layout.show_settings {
            height += 320.0;
        }
        if layout.show_visualizer {
            height += 120.0;
        }
        if layout.show_library && layout.show_art {
            height += 295.0;
        } else {
            if layout.show_library {
                height += 285.0;
            }
            if layout.show_art {
                height += 265.0;
            }
        }
    }

    height.min(MAX_WINDOW_HEIGHT)
}

pub struct AmpBearApp {
    settings: AppSettings,
    layout: LayoutState,
    config_tab: ConfigTab,
    eq: EqState,
    playback: PlaybackState,
    muted: bool,
    pre_mute_volume: f32,
    active_backend: ActiveBackend,
    worker: WorkerBridge,
    brand_icon: Option<egui::TextureHandle>,
    spotify_state: SpotifyConnectionState,
    receiver_status: ReceiverStatus,
    spotify_devices: Vec<SpotifyDevice>,
    selected_spotify_device: Option<String>,
    spotify_client_id_input: String,
    available_devices: Vec<String>,
    new_folder_input: String,
    library: LibraryState,
    art_cache: ArtCache,
    local_spectrum: Option<[f32; 20]>,
    status_notice: Option<String>,
    visualizer: VisualizerState,
    current_local_idx: usize,
    cached_marquee: String,
    marquee_offset: f32,
    last_frame: Option<Instant>,
    last_applied_height: f32,
    settings_dirty: bool,
}

impl AmpBearApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_winamp_theme(&cc.egui_ctx);

        let settings = config::load().unwrap_or_default();
        let initial_track = ready_track();
        let cached_marquee = initial_track.marquee_text();
        let spotify_client_id_input = settings.resolve_spotify_client_id().unwrap_or_default();
        let available_devices = local_audio::list_output_devices();

        // Start with the Winamp Modern deck + Playlist/Library drawer open (LCD already has live VIS + BEAT).
        let layout = LayoutState {
            show_visualizer: false,
            show_library: true,
            show_settings: false,
            show_art: false,
            docked_mode: settings.docked_fallback,
            ..LayoutState::default()
        };
        let initial_height = desired_docked_height(&layout, false);
        let playback = PlaybackState::new(initial_track, settings.volume, settings.balance);
        let pre_mute_volume = settings.volume.max(0.25);
        let worker = WorkerBridge::spawn(cc.egui_ctx.clone());
        let brand_icon =
            artwork::decode_image_to_rgba(include_bytes!("../assets/ampbear-icon.png"), 128)
                .ok()
                .map(|(w, h, rgba)| {
                    cc.egui_ctx.load_texture(
                        "ampbear_brand_icon",
                        egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba),
                        egui::TextureOptions::LINEAR,
                    )
                });

        if let Some(client_id) = settings.resolve_spotify_client_id() {
            worker.send(PlayerCommand::RestoreSpotifySession { client_id });
        }
        worker.send(PlayerCommand::CheckReceiverStatus);
        if settings.auto_start_receiver
            && receiver::detect_binary().is_some()
            && receiver::has_cached_credentials()
        {
            worker.send(PlayerCommand::StartReceiver {
                bitrate_kbps: settings.bitrate_kbps,
                backend: settings.receiver_backend.clone(),
                initial_volume_pct: (settings.volume * 100.0).round().clamp(10.0, 100.0) as u8,
            });
        }

        let mut library = LibraryState::default();
        if !settings.local_folders.is_empty() {
            library.active_tab = LibraryTab::Local;
            library.scanning_local = true;
            worker.send(PlayerCommand::ScanLocalFolders(
                settings.local_folders.clone(),
            ));
        }

        Self {
            settings,
            layout,
            config_tab: ConfigTab::Spotify,
            eq: EqState::default(),
            playback,
            muted: false,
            pre_mute_volume,
            active_backend: ActiveBackend::Demo,
            worker,
            brand_icon,
            spotify_state: SpotifyConnectionState::Disconnected,
            receiver_status: ReceiverStatus::NotInstalled,
            spotify_devices: Vec::new(),
            selected_spotify_device: None,
            spotify_client_id_input,
            available_devices,
            new_folder_input: String::new(),
            library,
            art_cache: ArtCache::default(),
            local_spectrum: None,
            status_notice: None,
            visualizer: VisualizerState::default(),
            current_local_idx: 0,
            cached_marquee,
            marquee_offset: 0.0,
            last_frame: None,
            last_applied_height: initial_height,
            settings_dirty: false,
        }
    }

    fn effective_local_volume(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            (self.playback.volume * self.eq.preamp_gain()).clamp(0.0, 1.0)
        }
    }

    fn sync_window_height(&mut self, ctx: &egui::Context) {
        let target_h = desired_docked_height(&self.layout, self.status_notice.is_some());
        if (target_h - self.last_applied_height).abs() > 1.0 {
            let current_w = ctx
                .input(|i| i.screen_rect().width())
                .clamp(WINDOW_MIN_WIDTH, 1400.0);
            let width = if current_w.is_finite() && current_w >= WINDOW_MIN_WIDTH {
                current_w
            } else {
                WINDOW_DEFAULT_WIDTH
            };
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(width, target_h)));
            self.last_applied_height = target_h;
            ctx.request_repaint();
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

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if dropped.is_empty() {
            return;
        }

        let mut added_folder = false;
        let mut first_track: Option<TrackMetadata> = None;

        for file in dropped {
            let Some(path) = file.path else {
                continue;
            };
            if path.is_dir() {
                if !self.settings.local_folders.contains(&path) {
                    self.settings.local_folders.push(path);
                    self.settings_dirty = true;
                    added_folder = true;
                }
            } else if path.is_file() && local_audio::is_supported_audio(&path) {
                let track = local_audio::read_single_track(&path);
                if !self.library.local_tracks.iter().any(|t| t == &track) {
                    self.library.local_tracks.push(track.clone());
                }
                if first_track.is_none() {
                    first_track = Some(track);
                }
            }
        }

        if added_folder {
            self.persist_settings_if_dirty();
            self.layout.show_library = true;
            self.library.active_tab = LibraryTab::Local;
            self.library.scanning_local = true;
            self.worker.send(PlayerCommand::ScanLocalFolders(
                self.settings.local_folders.clone(),
            ));
        }
        if let Some(track) = first_track {
            self.layout.show_library = true;
            self.library.active_tab = LibraryTab::Local;
            self.play_track(track);
        }
    }

    fn drain_worker_events(&mut self, ctx: &egui::Context) {
        for event in self.worker.drain_events() {
            match event {
                PlayerEvent::SpotifyStateChanged(state) => {
                    if state.is_connected()
                        && matches!(self.playback.track.source, TrackSource::Demo)
                        && self.playback.status == PlaybackStatus::Stopped
                    {
                        self.playback.track.artist = "SPOTIFY CONNECTED".to_string();
                        self.playback.track.title =
                            "Click a playlist or track below to play".to_string();
                        self.cached_marquee = self.playback.track.marquee_text();
                    }
                    self.spotify_state = state;
                }
                PlayerEvent::SpotifyDevicesLoaded(devices) => {
                    self.spotify_devices = devices;
                }
                PlayerEvent::ReceiverStatusChanged(status) => {
                    let became_running = matches!(status, ReceiverStatus::Running { .. })
                        && !matches!(self.receiver_status, ReceiverStatus::Running { .. });
                    let running_label = match &status {
                        ReceiverStatus::Running { binary } => Some(binary.clone()),
                        _ => None,
                    };
                    self.receiver_status = status;
                    if became_running {
                        self.worker.send(PlayerCommand::RefreshSpotifyDevices);
                        let label = running_label.as_deref().unwrap_or("librespot");
                        self.status_notice =
                            Some(format!("AmpBear local Spotify receiver online ({label})"));
                    }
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
                PlayerEvent::FolderPicked(folder) => {
                    if !self.settings.local_folders.contains(&folder) {
                        self.settings.local_folders.push(folder);
                        self.settings_dirty = true;
                        self.persist_settings_if_dirty();
                    }
                    self.layout.show_library = true;
                    self.library.active_tab = LibraryTab::Local;
                    self.library.scanning_local = true;
                    self.worker.send(PlayerCommand::ScanLocalFolders(
                        self.settings.local_folders.clone(),
                    ));
                }
                PlayerEvent::FilePicked(boxed_track) => {
                    let track = *boxed_track;
                    if !self.library.local_tracks.iter().any(|t| t == &track) {
                        self.library.local_tracks.push(track.clone());
                    }
                    self.layout.show_library = true;
                    self.library.active_tab = LibraryTab::Local;
                    self.play_track(track);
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
            RepeatMode::All => self.next_local_track(),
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
                let context_playlist_id = if self.library.active_tab == LibraryTab::Playlists {
                    self.library.selected_playlist_id.clone()
                } else {
                    None
                };
                self.worker.send(PlayerCommand::PlaySpotifyTrack {
                    track_id: id.clone(),
                    context_playlist_id,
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
                    volume: self.effective_local_volume(),
                    device: self.settings.audio_output_device.clone(),
                });
            }
            TrackSource::Demo => self.reset_to_ready(),
        }
    }

    fn reset_to_ready(&mut self) {
        let ready = ready_track();
        self.cached_marquee = ready.marquee_text();
        self.marquee_offset = 0.0;
        self.local_spectrum = None;
        self.playback.set_track(ready);
        self.playback.status = PlaybackStatus::Stopped;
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
            ActiveBackend::Local => self.next_local_track(),
            _ => {
                if !self.library.local_tracks.is_empty() {
                    self.next_local_track();
                } else {
                    self.status_notice =
                        Some("Open an audio file (⏏) or Connect Spotify first".to_string());
                }
            }
        }
    }

    fn prev_track(&mut self) {
        match self.active_backend {
            ActiveBackend::Spotify if self.spotify_state.is_connected() => {
                self.worker.send(PlayerCommand::PreviousTrack);
            }
            ActiveBackend::Local => self.prev_local_track(),
            _ => {
                if !self.library.local_tracks.is_empty() {
                    self.prev_local_track();
                }
            }
        }
    }

    fn start_spotify_connect(&mut self) {
        let client_id = self.spotify_client_id_input.trim().to_string();
        if client_id.is_empty() {
            self.config_tab = ConfigTab::Spotify;
            self.layout.show_settings = true;
            self.status_notice =
                Some("Paste your Spotify Developer Client ID and click CONNECT".to_string());
        } else {
            self.settings.spotify_client_id = Some(client_id.clone());
            self.settings_dirty = true;
            self.persist_settings_if_dirty();
            self.worker
                .send(PlayerCommand::AuthenticateSpotify { client_id });
        }
    }

    fn apply_deck_actions(&mut self, ctx: &egui::Context, actions: DeckActions) {
        if actions.quit {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if actions.dismiss_notice {
            self.status_notice = None;
        }
        if let Some(tab) = actions.open_config_tab {
            self.config_tab = tab;
            self.layout.show_settings = true;
        }
        if actions.sync_spotify {
            self.worker.send(PlayerCommand::PollSpotifyNow);
        }
        if let Some(url) = actions.copy_auth_url {
            ctx.copy_text(url);
            self.status_notice = Some("Copied Spotify authorization URL".to_string());
        }
        if actions.open_file {
            self.worker.send(PlayerCommand::BrowseLocalAudioFile);
        }
        if actions.browse_folder {
            self.worker.send(PlayerCommand::BrowseLocalFolder);
        }
        if actions.rescan_local {
            self.library.scanning_local = true;
            self.worker.send(PlayerCommand::ScanLocalFolders(
                self.settings.local_folders.clone(),
            ));
        }
        if actions.toggle_mini {
            self.layout.toggle_mini();
        }
        if actions.toggle_mute {
            if self.muted {
                self.muted = false;
                self.playback.volume = self.pre_mute_volume;
            } else {
                self.pre_mute_volume = self.playback.volume.max(0.05);
                self.muted = true;
                self.playback.volume = 0.0;
            }
            match self.active_backend {
                ActiveBackend::Local => {
                    self.worker
                        .send(PlayerCommand::SetVolume(self.effective_local_volume()));
                }
                ActiveBackend::Spotify if self.spotify_state.is_connected() => {
                    self.worker
                        .send(PlayerCommand::SetVolume(self.playback.volume));
                }
                _ => {}
            }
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
                _ => {
                    if let Some(first) = self.library.local_tracks.first().cloned() {
                        self.play_track(first);
                    } else {
                        self.worker.send(PlayerCommand::BrowseLocalAudioFile);
                    }
                }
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
        if let Some(frac) = actions.seek_fraction
            && self.playback.track.duration_ms > 0
        {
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
        if actions.volume_changed {
            self.muted = self.playback.volume <= 0.001;
            if self.active_backend == ActiveBackend::Local {
                self.worker
                    .send(PlayerCommand::SetVolume(self.effective_local_volume()));
            }
        }
        if actions.volume_committed && self.active_backend == ActiveBackend::Spotify {
            self.worker
                .send(PlayerCommand::SetVolume(self.playback.volume));
        }

        self.apply_settings_actions(actions.settings_actions);
        self.apply_library_actions(ctx, actions.library_actions);

        if actions.art_actions.settings_changed || actions.settings_changed {
            self.settings_dirty = true;
        }
        if actions.art_actions.settings_committed || actions.settings_committed {
            self.persist_settings_if_dirty();
        }
    }

    fn apply_settings_actions(&mut self, sa: settings::SettingsActions) {
        if sa.settings_changed || sa.balance_changed {
            self.settings_dirty = true;
        }
        if sa.settings_committed || sa.balance_committed {
            self.persist_settings_if_dirty();
        }
        if sa.eq_changed && self.active_backend == ActiveBackend::Local {
            self.worker
                .send(PlayerCommand::SetVolume(self.effective_local_volume()));
        }
        if sa.refresh_devices {
            self.available_devices = local_audio::list_output_devices();
        }
        if sa.audio_device_changed {
            self.worker.send(PlayerCommand::SetAudioDevice(
                self.settings.audio_output_device.clone(),
            ));
        }
        if sa.browse_local_folder {
            self.worker.send(PlayerCommand::BrowseLocalFolder);
        }
        if sa.rescan_local {
            self.library.scanning_local = true;
            self.worker.send(PlayerCommand::ScanLocalFolders(
                self.settings.local_folders.clone(),
            ));
        }
        if sa.connect_spotify {
            self.start_spotify_connect();
        }
        if sa.disconnect_spotify {
            self.worker.send(PlayerCommand::DisconnectSpotify);
            if self.active_backend == ActiveBackend::Spotify {
                self.active_backend = ActiveBackend::Demo;
                self.reset_to_ready();
            }
        }
        if sa.sync_spotify {
            self.worker.send(PlayerCommand::PollSpotifyNow);
            self.worker.send(PlayerCommand::RefreshSpotifyDevices);
        }
        if sa.refresh_spotify_devices {
            self.worker.send(PlayerCommand::RefreshSpotifyDevices);
        }
        if sa.spotify_device_changed {
            self.worker.send(PlayerCommand::SelectSpotifyDevice(
                self.selected_spotify_device.clone(),
            ));
        }
        if sa.start_receiver
            || (sa.receiver_backend_changed
                && matches!(
                    self.receiver_status,
                    ReceiverStatus::Starting
                        | ReceiverStatus::Running { .. }
                        | ReceiverStatus::NeedsAuth { .. }
                ))
        {
            self.worker.send(PlayerCommand::StartReceiver {
                bitrate_kbps: self.settings.bitrate_kbps,
                backend: self.settings.receiver_backend.clone(),
                initial_volume_pct: (self.playback.volume * 100.0).round().clamp(10.0, 100.0) as u8,
            });
        }
        if sa.stop_receiver {
            self.worker.send(PlayerCommand::StopReceiver);
        }
        if sa.recheck_receiver {
            self.worker.send(PlayerCommand::CheckReceiverStatus);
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
        if la.browse_local_folder {
            self.worker.send(PlayerCommand::BrowseLocalFolder);
        }
        if la.browse_local_file {
            self.worker.send(PlayerCommand::BrowseLocalAudioFile);
        }
        if la.connect_spotify {
            self.start_spotify_connect();
        }
        if let Some(playlist_id) = la.select_playlist {
            self.library.playlist_tracks.clear();
            self.worker
                .send(PlayerCommand::LoadPlaylistTracks { playlist_id });
        }
        if let Some(playlist_id) = la.play_playlist {
            self.active_backend = ActiveBackend::Spotify;
            self.local_spectrum = None;
            self.worker
                .send(PlayerCommand::PlaySpotifyPlaylist { playlist_id });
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
            self.status_notice = Some("Copied to clipboard".to_string());
        }
    }

    fn render_floating_viewports(&mut self, ctx: &egui::Context) {
        if self.layout.docked_mode {
            return;
        }

        if self.layout.show_visualizer {
            let id = ViewportId::from_hash_of("ampbear_vis");
            let builder = ViewportBuilder::default()
                .with_title("AmpBear — Spectrum Analyzer")
                .with_app_id("ampbear")
                .with_inner_size([380.0, 140.0])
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
                    .fill(theme::DRAWER_BG)
                    .inner_margin(egui::Margin::same(6));
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    visualizer::render(ui, &self.visualizer, vis_label);
                });
            });
        }

        if self.layout.show_settings {
            let id = ViewportId::from_hash_of("ampbear_cfg");
            let builder = ViewportBuilder::default()
                .with_title("AmpBear — Config / EQ / Spotify")
                .with_app_id("ampbear")
                .with_inner_size([560.0, 260.0])
                .with_min_inner_size([480.0, 220.0]);
            let mut pending = settings::SettingsActions::default();
            ctx.show_viewport_immediate(id, builder, |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.layout.show_settings = false;
                }
                let frame = egui::Frame::central_panel(&ctx.style())
                    .fill(theme::DRAWER_BG)
                    .inner_margin(egui::Margin::same(6));
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    pending = settings::render(
                        ui,
                        &mut self.config_tab,
                        &mut self.eq,
                        &mut self.playback.balance,
                        &mut self.settings,
                        &mut self.layout,
                        &self.spotify_state,
                        &self.receiver_status,
                        &self.spotify_devices,
                        &mut self.selected_spotify_device,
                        &mut self.spotify_client_id_input,
                        &self.available_devices,
                        &mut self.new_folder_input,
                    );
                });
            });
            self.apply_settings_actions(pending);
        }

        if self.layout.show_library {
            let id = ViewportId::from_hash_of("ampbear_lib");
            let builder = ViewportBuilder::default()
                .with_title("AmpBear — Playlist & Library")
                .with_app_id("ampbear")
                .with_inner_size([520.0, 340.0])
                .with_min_inner_size([360.0, 220.0]);
            let mut lib_pending = library::LibraryActions::default();
            ctx.show_viewport_immediate(id, builder, |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.layout.show_library = false;
                }
                let frame = egui::Frame::central_panel(&ctx.style())
                    .fill(theme::DRAWER_BG)
                    .inner_margin(egui::Margin::same(6));
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    lib_pending = library::render(
                        ui,
                        &mut self.library,
                        self.spotify_state.is_connected(),
                        &mut self.spotify_client_id_input,
                    );
                });
            });
            self.apply_library_actions(ctx, lib_pending);
        }

        if self.layout.show_art {
            let id = ViewportId::from_hash_of("ampbear_art");
            let builder = ViewportBuilder::default()
                .with_title("AmpBear — Album Art")
                .with_app_id("ampbear")
                .with_inner_size([290.0, 340.0])
                .with_min_inner_size([200.0, 240.0]);
            let mut art_pending = art::ArtActions::default();
            ctx.show_viewport_immediate(id, builder, |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.layout.show_art = false;
                }
                let frame = egui::Frame::central_panel(&ctx.style())
                    .fill(theme::DRAWER_BG)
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
                .with_app_id("ampbear")
                .with_inner_size([560.0, 42.0])
                .with_min_inner_size([380.0, 40.0]);
            let mut mini_actions = DeckActions::default();
            ctx.show_viewport_immediate(id, builder, |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.layout.mini_mode = false;
                }
                let frame = egui::Frame::central_panel(&ctx.style())
                    .fill(theme::STEEL_MID)
                    .inner_margin(egui::Margin::same(4));
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    transport::render_windowshade_bar(
                        ui,
                        self.brand_icon.as_ref(),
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
        self.handle_dropped_files(ctx);

        let now = Instant::now();
        let delta = self
            .last_frame
            .map(|prev| now.saturating_duration_since(prev))
            .unwrap_or(Duration::ZERO);
        self.last_frame = Some(now);
        let clamped = delta.min(Duration::from_millis(250));

        let playing = self.playback.status == PlaybackStatus::Playing;
        if playing {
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

        let deck_frame = egui::Frame::new()
            .fill(theme::STEEL_BOT)
            .inner_margin(egui::Margin::same(4));
        let mut actions = egui::TopBottomPanel::top("ampbear_deck")
            .frame(deck_frame)
            .show_separator_line(false)
            .show(ctx, |ui| {
                transport::render_deck_header(
                    ui,
                    self.brand_icon.as_ref(),
                    &mut self.layout,
                    &mut self.playback,
                    self.muted,
                    &self.spotify_state,
                    self.status_notice.as_deref(),
                    &self.visualizer,
                    &self.cached_marquee,
                    self.marquee_offset,
                )
            })
            .inner;

        let dock_frame = egui::Frame::central_panel(&ctx.style())
            .fill(theme::STEEL_BOT)
            .inner_margin(egui::Margin {
                left: 8,
                right: 8,
                top: 0,
                bottom: 6,
            });
        egui::CentralPanel::default()
            .frame(dock_frame)
            .show(ctx, |ui| {
                transport::render_docked_modules(
                    ui,
                    &mut self.layout,
                    &mut self.config_tab,
                    &mut self.eq,
                    &mut self.playback,
                    &mut self.settings,
                    &mut self.library,
                    &mut self.art_cache,
                    &self.spotify_state,
                    &self.receiver_status,
                    &self.spotify_devices,
                    &mut self.selected_spotify_device,
                    &mut self.spotify_client_id_input,
                    &self.available_devices,
                    &mut self.new_folder_input,
                    &self.visualizer,
                    &mut actions,
                );
            });

        self.apply_deck_actions(ctx, actions);
        self.render_floating_viewports(ctx);
        self.sync_window_height(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist_settings_if_dirty();
        self.worker.shutdown();
    }
}

fn ready_track() -> TrackMetadata {
    TrackMetadata {
        title: "Open File, Drop Audio, or Connect Spotify".to_string(),
        artist: "AMPBEAR READY".to_string(),
        album: String::new(),
        duration_ms: 0,
        bitrate_kbps: 0,
        sample_rate_hz: 44_100,
        channels: 2,
        source: TrackSource::Demo,
        art_key: None,
        external_url: None,
        artist_id: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desired_docked_height_tracks_open_modules() {
        let mut layout = LayoutState::default();
        assert_eq!(desired_docked_height(&layout, false), DECK_BASE_HEIGHT);
        assert_eq!(
            desired_docked_height(&layout, true),
            DECK_BASE_HEIGHT + 22.0
        );

        layout.show_settings = true;
        assert!(desired_docked_height(&layout, false) > DECK_BASE_HEIGHT);

        layout.show_library = true;
        layout.show_art = true;
        layout.show_visualizer = true;
        assert!(desired_docked_height(&layout, true) <= MAX_WINDOW_HEIGHT);

        layout.mini_mode = true;
        assert_eq!(desired_docked_height(&layout, false), MINI_HEIGHT);
    }
}
