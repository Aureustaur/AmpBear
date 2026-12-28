use std::collections::HashSet;
use std::path::PathBuf;

/// Unified backing source for any track playable in AmpBear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackSource {
    Spotify(String),
    Local(PathBuf),
    Demo,
}

impl TrackSource {
    pub fn pill_label(&self) -> &'static str {
        match self {
            Self::Spotify(_) => "SPOTIFY",
            Self::Local(_) => "LOCAL",
            Self::Demo => "READY",
        }
    }
}

/// Active audio playback backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveBackend {
    #[default]
    Demo,
    Spotify,
    Local,
}

/// Repeat mode cycling order: Off -> All -> One -> Off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn cycle(&mut self) {
        *self = match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        };
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "REP",
            Self::All => "REP",
            Self::One => "REP1",
        }
    }

    pub fn is_active(self) -> bool {
        self != Self::Off
    }
}

/// Current transport state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaybackStatus {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// Connection state for Spotify OAuth PKCE & Connect control.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SpotifyConnectionState {
    #[default]
    Disconnected,
    Authorizing {
        auth_url: String,
    },
    Connected {
        user_name: String,
        device_name: Option<String>,
    },
    Error(String),
}

impl SpotifyConnectionState {
    pub fn is_connected(&self) -> bool {
        matches!(self, Self::Connected { .. })
    }
}

/// Status of the local companion Spotify Connect receiver daemon (`librespot` / `spotifyd`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ReceiverStatus {
    #[default]
    NotInstalled,
    Stopped,
    Starting,
    NeedsAuth {
        auth_url: Option<String>,
    },
    Running {
        binary: String,
    },
    Error(String),
}

/// Display metadata for the active track or a library row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackMetadata {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub bitrate_kbps: u32,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub source: TrackSource,
    pub art_key: Option<String>,
    pub external_url: Option<String>,
    pub artist_id: Option<String>,
}

impl TrackMetadata {
    /// Pre-formats the scrolling marquee line for the LCD display.
    pub fn marquee_text(&self) -> String {
        if self.album.is_empty() {
            format!("{} — {}", self.artist, self.title)
        } else {
            format!("{} — {} [{}]", self.artist, self.title, self.album)
        }
    }

    pub fn channel_label(&self) -> &'static str {
        if self.channels == 1 { "MONO" } else { "STEREO" }
    }

    pub fn sample_rate_label(&self) -> String {
        let khz = self.sample_rate_hz as f32 / 1000.0;
        if (khz - khz.round()).abs() < 0.05 {
            format!("{:.0} kHz", khz.round())
        } else {
            format!("{khz:.1} kHz")
        }
    }

    pub fn bitrate_label(&self) -> String {
        format!("{} kbps", self.bitrate_kbps)
    }

    /// Produces a stable lightweight seed for the fallback visualizer animation.
    pub fn visual_seed(&self) -> u64 {
        self.title
            .bytes()
            .chain(self.artist.bytes())
            .fold(0xCBF2_9CE4_8422_2325_u64, |acc, b| {
                (acc ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3)
            })
    }
}

/// Summary row for a Spotify playlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistSummary {
    pub id: String,
    pub name: String,
    pub owner: String,
    pub track_count: u32,
    pub image_url: Option<String>,
    pub external_url: Option<String>,
}

/// Discovered Spotify Connect playback device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpotifyDevice {
    pub id: String,
    pub name: String,
    pub device_type: String,
    pub is_active: bool,
}

/// Active tab inside the Winamp Modern lower `CONFIG` drawer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConfigTab {
    #[default]
    Spotify,
    Audio,
    Equalizer,
}

/// 10-band graphic equalizer state for the Winamp Modern drawer.
#[derive(Debug, Clone)]
pub struct EqState {
    pub enabled: bool,
    pub auto: bool,
    pub preamp_db: f32,
    pub bands_db: [f32; 10],
}

impl Default for EqState {
    fn default() -> Self {
        Self {
            enabled: false,
            auto: false,
            preamp_db: 0.0,
            bands_db: [0.0; 10],
        }
    }
}

impl EqState {
    pub fn reset(&mut self) {
        self.preamp_db = 0.0;
        self.bands_db = [0.0; 10];
    }

    /// Converts the active preamp dB setting to a linear gain multiplier.
    pub fn preamp_gain(&self) -> f32 {
        if !self.enabled {
            return 1.0;
        }
        10.0_f32.powf(self.preamp_db.clamp(-12.0, 12.0) / 20.0)
    }
}

/// Active tab inside the tabbed Library module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibraryTab {
    #[default]
    Playlists,
    DailyMixes,
    Radio,
    Local,
}

/// Sort column for Library track lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibrarySort {
    #[default]
    Title,
    Artist,
    Duration,
}

/// Client-side state for the tabbed Library browser and drill-down bar.
#[derive(Debug, Clone)]
pub struct LibraryState {
    pub active_tab: LibraryTab,
    pub search_query: String,
    pub sort_by: LibrarySort,
    pub sort_ascending: bool,
    pub playlists: Vec<PlaylistSummary>,
    pub selected_playlist_id: Option<String>,
    pub playlist_tracks: Vec<TrackMetadata>,
    pub daily_mixes: Vec<TrackMetadata>,
    pub radio_tracks: Vec<TrackMetadata>,
    pub radio_seed_label: Option<String>,
    pub local_tracks: Vec<TrackMetadata>,
    pub liked_track_ids: HashSet<String>,
    pub selected_track: Option<TrackMetadata>,
    pub scanning_local: bool,
    pub loading_spotify_library: bool,
}

impl Default for LibraryState {
    fn default() -> Self {
        Self {
            active_tab: LibraryTab::Playlists,
            search_query: String::new(),
            sort_by: LibrarySort::Title,
            sort_ascending: true,
            playlists: Vec::new(),
            selected_playlist_id: None,
            playlist_tracks: Vec::new(),
            daily_mixes: Vec::new(),
            radio_tracks: Vec::new(),
            radio_seed_label: None,
            local_tracks: Vec::new(),
            liked_track_ids: HashSet::new(),
            selected_track: None,
            scanning_local: false,
            loading_spotify_library: false,
        }
    }
}

/// Visibility and layout toggles for AmpBear's modular panels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutState {
    pub show_visualizer: bool,
    pub show_library: bool,
    pub show_art: bool,
    pub show_settings: bool,
    pub mini_mode: bool,
    pub docked_mode: bool,
}

impl Default for LayoutState {
    fn default() -> Self {
        Self {
            show_visualizer: false,
            show_library: false,
            show_art: false,
            show_settings: false,
            mini_mode: false,
            docked_mode: true,
        }
    }
}

impl LayoutState {
    pub fn toggle_vis(&mut self) {
        self.show_visualizer = !self.show_visualizer;
    }

    pub fn toggle_lib(&mut self) {
        self.show_library = !self.show_library;
    }

    pub fn toggle_art(&mut self) {
        self.show_art = !self.show_art;
    }

    pub fn toggle_cfg(&mut self) {
        self.show_settings = !self.show_settings;
    }

    pub fn toggle_mini(&mut self) {
        self.mini_mode = !self.mini_mode;
    }

    pub fn toggle_docked(&mut self) {
        self.docked_mode = !self.docked_mode;
    }

    pub fn any_docked_module_open(&self) -> bool {
        self.show_visualizer || self.show_library || self.show_art || self.show_settings
    }
}

/// Result of advancing playback time.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvanceOutcome {
    Continue,
    ReachedEndAdvanceNext,
}

/// Current transport deck playback state.
#[derive(Debug, Clone)]
pub struct PlaybackState {
    pub status: PlaybackStatus,
    pub track: TrackMetadata,
    pub position_ms: u64,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub volume: f32,
    pub balance: f32,
}

impl PlaybackState {
    pub fn new(track: TrackMetadata, volume: f32, balance: f32) -> Self {
        Self {
            status: PlaybackStatus::Stopped,
            track,
            position_ms: 0,
            shuffle: false,
            repeat: RepeatMode::Off,
            volume: volume.clamp(0.0, 1.0),
            balance: balance.clamp(-1.0, 1.0),
        }
    }

    pub fn play(&mut self) {
        self.status = PlaybackStatus::Playing;
    }

    pub fn pause(&mut self) {
        if self.status == PlaybackStatus::Playing {
            self.status = PlaybackStatus::Paused;
        }
    }

    pub fn stop(&mut self) {
        self.status = PlaybackStatus::Stopped;
        self.position_ms = 0;
    }

    pub fn seek_to_ms(&mut self, pos_ms: u64) {
        self.position_ms = pos_ms.min(self.track.duration_ms);
    }

    pub fn seek_fraction(&mut self, fraction: f32) {
        let clamped = fraction.clamp(0.0, 1.0);
        let target = (self.track.duration_ms as f64 * clamped as f64).round() as u64;
        self.seek_to_ms(target);
    }

    pub fn progress_fraction(&self) -> f32 {
        if self.track.duration_ms == 0 {
            return 0.0;
        }
        (self.position_ms as f32 / self.track.duration_ms as f32).clamp(0.0, 1.0)
    }

    /// Advances playback position while playing, respecting `RepeatMode`.
    #[cfg(test)]
    pub fn advance_ms(&mut self, delta_ms: u64) -> AdvanceOutcome {
        if self.status != PlaybackStatus::Playing {
            return AdvanceOutcome::Continue;
        }

        let next = self.position_ms.saturating_add(delta_ms);
        if self.track.duration_ms == 0 || next < self.track.duration_ms {
            self.position_ms = next;
            return AdvanceOutcome::Continue;
        }

        match self.repeat {
            RepeatMode::One => {
                self.position_ms = next % self.track.duration_ms.max(1);
                AdvanceOutcome::Continue
            }
            RepeatMode::All => {
                self.position_ms = 0;
                AdvanceOutcome::ReachedEndAdvanceNext
            }
            RepeatMode::Off => {
                self.position_ms = self.track.duration_ms;
                self.status = PlaybackStatus::Stopped;
                AdvanceOutcome::Continue
            }
        }
    }

    pub fn set_track(&mut self, track: TrackMetadata) {
        self.track = track;
        self.position_ms = 0;
    }

    pub fn formatted_elapsed(&self) -> String {
        format_mm_ss(self.position_ms)
    }

    pub fn formatted_duration(&self) -> String {
        format_mm_ss(self.track.duration_ms)
    }
}

/// Formats milliseconds as `MM:SS`.
pub fn format_mm_ss(ms: u64) -> String {
    let total_seconds = ms / 1000;
    let minutes = total_seconds / 60;
    let seconds = total_seconds % 60;
    format!("{minutes:02}:{seconds:02}")
}

/// UI → Worker command channel message.
#[derive(Debug, Clone)]
pub enum PlayerCommand {
    RestoreSpotifySession {
        client_id: String,
    },
    AuthenticateSpotify {
        client_id: String,
    },
    DisconnectSpotify,
    PollSpotifyNow,
    RefreshSpotifyDevices,
    SelectSpotifyDevice(Option<String>),
    CheckReceiverStatus,
    StartReceiver {
        bitrate_kbps: u32,
        backend: Option<String>,
        initial_volume_pct: u8,
    },
    StopReceiver,
    RefreshSpotifyLibrary,
    LoadPlaylistTracks {
        playlist_id: String,
    },
    PlaySpotifyTrack {
        track_id: String,
        context_playlist_id: Option<String>,
    },
    PlaySpotifyPlaylist {
        playlist_id: String,
    },
    SetTrackLiked {
        track_id: String,
        liked: bool,
    },
    AddTrackToPlaylist {
        playlist_id: String,
        track_id: String,
    },
    StartRadio {
        artist_id: Option<String>,
        seed_label: String,
    },
    FetchAlbumArt {
        art_key: String,
    },
    Play,
    Pause,
    Stop,
    NextTrack,
    PreviousTrack,
    SeekMs(u64),
    SetVolume(f32),
    SetShuffle(bool),
    SetRepeat(RepeatMode),
    ScanLocalFolders(Vec<PathBuf>),
    BrowseLocalFolder,
    BrowseLocalAudioFile,
    PlayLocalTrack {
        path: PathBuf,
        track: Box<TrackMetadata>,
        volume: f32,
        device: Option<String>,
    },
    SetAudioDevice(Option<String>),
}

/// Worker → UI event channel message.
#[derive(Debug, Clone)]
pub enum PlayerEvent {
    SpotifyStateChanged(SpotifyConnectionState),
    SpotifyDevicesLoaded(Vec<SpotifyDevice>),
    ReceiverStatusChanged(ReceiverStatus),
    PlaybackSynced {
        track: TrackMetadata,
        status: PlaybackStatus,
        position_ms: u64,
        shuffle: bool,
        repeat: RepeatMode,
        volume: Option<f32>,
        device_name: Option<String>,
    },
    SpotifyNoActivePlayback,
    SpotifyLibraryLoaded {
        playlists: Vec<PlaylistSummary>,
        daily_mixes: Vec<TrackMetadata>,
    },
    PlaylistTracksLoaded {
        playlist_id: String,
        tracks: Vec<TrackMetadata>,
    },
    RadioTracksLoaded {
        seed_label: String,
        tracks: Vec<TrackMetadata>,
    },
    TrackLikeUpdated {
        track_id: String,
        liked: bool,
    },
    LocalLibraryScanned {
        tracks: Vec<TrackMetadata>,
    },
    FolderPicked(PathBuf),
    FilePicked(Box<TrackMetadata>),
    LocalPlaybackUpdated {
        track: TrackMetadata,
        status: PlaybackStatus,
        position_ms: u64,
    },
    LocalTrackFinished,
    LocalSpectrum([f32; 20]),
    AlbumArtLoaded {
        art_key: String,
        width: usize,
        height: usize,
        rgba: Vec<u8>,
    },
    AlbumArtFailed {
        art_key: String,
    },
    Notice(String),
    Error(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_track() -> TrackMetadata {
        TrackMetadata {
            title: "Midnight Signal".to_string(),
            artist: "Bear Synth".to_string(),
            album: "Neon Deck".to_string(),
            duration_ms: 10_000,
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
    fn layout_toggles_flip_flags() {
        let mut layout = LayoutState::default();
        assert!(!layout.any_docked_module_open());
        assert!(layout.docked_mode);
        layout.toggle_vis();
        assert!(layout.show_visualizer);
        assert!(layout.any_docked_module_open());
        layout.toggle_lib();
        layout.toggle_art();
        layout.toggle_cfg();
        layout.toggle_mini();
        layout.toggle_docked();
        assert!(layout.show_library);
        assert!(layout.show_art);
        assert!(layout.show_settings);
        assert!(layout.mini_mode);
        assert!(!layout.docked_mode);
        layout.toggle_vis();
        assert!(!layout.show_visualizer);
    }

    #[test]
    fn repeat_mode_cycles_in_order() {
        let mut mode = RepeatMode::Off;
        mode.cycle();
        assert_eq!(mode, RepeatMode::All);
        assert!(mode.is_active());
        mode.cycle();
        assert_eq!(mode, RepeatMode::One);
        assert_eq!(mode.label(), "REP1");
        mode.cycle();
        assert_eq!(mode, RepeatMode::Off);
        assert!(!mode.is_active());
    }

    #[test]
    fn playback_transport_seek_and_repeat_behavior() {
        let mut state = PlaybackState::new(sample_track(), 0.5, 0.0);
        assert_eq!(state.formatted_elapsed(), "00:00");
        assert_eq!(state.formatted_duration(), "00:10");

        state.play();
        assert_eq!(state.advance_ms(4_500), AdvanceOutcome::Continue);
        assert_eq!(state.position_ms, 4_500);

        state.pause();
        assert_eq!(state.advance_ms(2_000), AdvanceOutcome::Continue);
        assert_eq!(state.position_ms, 4_500);

        state.seek_fraction(1.5);
        assert_eq!(state.position_ms, 10_000);

        state.stop();
        assert_eq!(state.status, PlaybackStatus::Stopped);
        assert_eq!(state.position_ms, 0);

        state.repeat = RepeatMode::One;
        state.play();
        assert_eq!(state.advance_ms(12_300), AdvanceOutcome::Continue);
        assert_eq!(state.position_ms, 2_300);

        state.repeat = RepeatMode::All;
        assert_eq!(
            state.advance_ms(9_000),
            AdvanceOutcome::ReachedEndAdvanceNext
        );
        assert_eq!(state.position_ms, 0);

        state.repeat = RepeatMode::Off;
        assert_eq!(state.advance_ms(15_000), AdvanceOutcome::Continue);
        assert_eq!(state.position_ms, 10_000);
        assert_eq!(state.status, PlaybackStatus::Stopped);
    }

    #[test]
    fn format_mm_ss_pads_correctly() {
        assert_eq!(format_mm_ss(0), "00:00");
        assert_eq!(format_mm_ss(65_000), "01:05");
        assert_eq!(format_mm_ss(600_999), "10:00");
    }

    #[test]
    fn eq_state_reset_and_gain() {
        let mut eq = EqState {
            enabled: true,
            auto: true,
            preamp_db: 6.0,
            bands_db: [3.0; 10],
        };
        assert!(eq.preamp_gain() > 1.5);
        eq.reset();
        assert_eq!(eq.preamp_db, 0.0);
        assert!(eq.bands_db.iter().all(|&b| b == 0.0));
        assert!((eq.preamp_gain() - 1.0).abs() < 0.001);
    }
}
