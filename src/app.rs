use std::time::{Duration, Instant};

use crate::config::{self, AppSettings};
use crate::state::{
    AdvanceOutcome, LayoutState, PlaybackState, PlaybackStatus, TrackMetadata, TrackSource,
};
use crate::theme;
use crate::ui::transport;

const MARQUEE_SPEED_PX_PER_SEC: f32 = 34.0;
const FRAME_INTERVAL: Duration = Duration::from_millis(33);

pub struct AmpBearApp {
    settings: AppSettings,
    layout: LayoutState,
    playback: PlaybackState,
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
        let layout = LayoutState {
            docked_mode: settings.docked_fallback,
            ..LayoutState::default()
        };
        let playback = PlaybackState::new(initial_track, settings.volume, settings.balance);

        Self {
            settings,
            layout,
            playback,
            demo_tracks,
            current_track_idx: 0,
            cached_marquee,
            marquee_offset: 0.0,
            last_frame: None,
            settings_dirty: false,
        }
    }

    fn switch_track(&mut self, index: usize) {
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
        let next_idx = if self.playback.shuffle && self.demo_tracks.len() > 1 {
            (self.current_track_idx
                + 1
                + (self.playback.position_ms as usize % (self.demo_tracks.len() - 1)))
                % self.demo_tracks.len()
        } else {
            (self.current_track_idx + 1) % self.demo_tracks.len()
        };
        self.switch_track(next_idx);
    }

    fn prev_track(&mut self) {
        if self.playback.position_ms > 3_000 {
            self.playback.seek_to_ms(0);
            self.marquee_offset = 0.0;
            return;
        }
        let prev_idx =
            (self.current_track_idx + self.demo_tracks.len() - 1) % self.demo_tracks.len();
        self.switch_track(prev_idx);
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
        let now = Instant::now();
        let delta = self
            .last_frame
            .map(|prev| now.saturating_duration_since(prev))
            .unwrap_or(Duration::ZERO);
        self.last_frame = Some(now);

        if self.playback.status == PlaybackStatus::Playing {
            let clamped = delta.min(Duration::from_millis(250));
            let delta_ms = clamped.as_millis() as u64;
            if self.playback.advance_ms(delta_ms) == AdvanceOutcome::ReachedEndAdvanceNext {
                self.next_track();
            }
            self.marquee_offset += clamped.as_secs_f32() * MARQUEE_SPEED_PX_PER_SEC;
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
                    &self.cached_marquee,
                    self.marquee_offset,
                )
            })
            .inner;

        if actions.prev_track {
            self.prev_track();
        }
        if actions.play {
            self.playback.play();
            self.last_frame = Some(Instant::now());
            ctx.request_repaint_after(FRAME_INTERVAL);
        }
        if actions.pause {
            self.playback.pause();
        }
        if actions.stop {
            self.playback.stop();
            self.marquee_offset = 0.0;
        }
        if actions.next_track {
            self.next_track();
        }
        if let Some(frac) = actions.seek_fraction {
            self.playback.seek_fraction(frac);
        }
        if actions.settings_changed {
            self.settings_dirty = true;
        }
        if actions.settings_committed {
            self.persist_settings_if_dirty();
        }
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
