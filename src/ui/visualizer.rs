use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Ui, Vec2};

use crate::theme::{self, ACCENT_AMBER, LCD_BG, LCD_PRIMARY, TEXT_MUTED};

/// Number of spectrum frequency bars in the standalone Winamp visualizer.
pub const BAND_COUNT: usize = 20;
/// Number of vertical LED segments per bar.
pub const SEGMENTS_PER_BAR: usize = 14;

const UNLIT_SEGMENT: Color32 = Color32::from_rgb(0x08, 0x1C, 0x0D);
const CLIP_RED: Color32 = Color32::from_rgb(0xFF, 0x3B, 0x30);
const PEAK_HOLD_DURATION_SEC: f32 = 0.28;
const PEAK_GRAVITY_PER_SEC: f32 = 0.72;
const BAR_FALL_PER_SEC: f32 = 2.6;

/// Real-time segmented spectrum visualizer state with peak-hold caps.
#[derive(Debug, Clone)]
pub struct VisualizerState {
    pub bands: [f32; BAND_COUNT],
    pub peaks: [f32; BAND_COUNT],
    peak_hold_timers: [f32; BAND_COUNT],
    phase: f32,
}

impl Default for VisualizerState {
    fn default() -> Self {
        Self {
            bands: [0.0; BAND_COUNT],
            peaks: [0.0; BAND_COUNT],
            peak_hold_timers: [0.0; BAND_COUNT],
            phase: 0.0,
        }
    }
}

impl VisualizerState {
    /// Updates bar levels and peak-hold caps from synthetic playback dynamics
    /// (used for Demo and remote Spotify Connect playback).
    pub fn update(&mut self, dt_sec: f32, playing: bool, volume: f32, track_seed: u64) {
        let dt = dt_sec.clamp(0.0, 0.25);
        if !playing {
            self.decay_all(dt);
            return;
        }

        self.phase += dt;
        let gain = volume.clamp(0.0, 1.0).max(0.18);
        let seed_f = (track_seed % 997) as f32 * 0.017;

        let mut targets = [0.0_f32; BAND_COUNT];
        for (i, target) in targets.iter_mut().enumerate() {
            let fi = i as f32;
            let norm = fi / (BAND_COUNT.saturating_sub(1).max(1) as f32);
            let tilt = 1.0 - norm * 0.36;
            let slow = (self.phase * (2.6 + norm * 3.1) + fi * 0.55 + seed_f).sin() * 0.5 + 0.5;
            let fast = (self.phase * (7.2 + fi * 0.43) + seed_f * 2.1).cos() * 0.5 + 0.5;
            let punch = ((self.phase * 3.9 + seed_f).sin().powi(6)) * (1.0 - norm * 0.65);
            let raw = (slow * 0.52 + fast * 0.33 + punch * 0.45) * tilt * gain;
            *target = raw.clamp(0.04, 1.0);
        }

        self.apply_targets(dt, &targets);
    }

    /// Updates bars directly from normalized FFT magnitudes (`0.0..=1.0`).
    /// Entry point ready for Phase 5 real local-audio FFT output.
    #[allow(dead_code)]
    pub fn update_from_spectrum(&mut self, dt_sec: f32, magnitudes: &[f32]) {
        let dt = dt_sec.clamp(0.0, 0.25);
        let mut targets = [0.0_f32; BAND_COUNT];
        if !magnitudes.is_empty() {
            for (i, target) in targets.iter_mut().enumerate() {
                let src_idx = (i * magnitudes.len()) / BAND_COUNT;
                *target = magnitudes[src_idx].clamp(0.0, 1.0);
            }
        }
        self.apply_targets(dt, &targets);
    }

    /// True while any bar or peak cap has not settled to zero.
    pub fn is_active(&self) -> bool {
        self.bands.iter().any(|&v| v > 0.005) || self.peaks.iter().any(|&v| v > 0.005)
    }

    fn apply_targets(&mut self, dt: f32, targets: &[f32; BAND_COUNT]) {
        for i in 0..BAND_COUNT {
            let target = targets[i];
            if target >= self.bands[i] {
                // Snappy attack.
                self.bands[i] = (self.bands[i] + (target - self.bands[i]) * (dt * 22.0).min(1.0))
                    .clamp(0.0, 1.0);
            } else {
                self.bands[i] = (self.bands[i] - BAR_FALL_PER_SEC * dt).max(target).max(0.0);
            }

            if self.bands[i] >= self.peaks[i] {
                self.peaks[i] = self.bands[i];
                self.peak_hold_timers[i] = PEAK_HOLD_DURATION_SEC;
            } else if self.peak_hold_timers[i] > 0.0 {
                self.peak_hold_timers[i] = (self.peak_hold_timers[i] - dt).max(0.0);
            } else {
                self.peaks[i] = (self.peaks[i] - PEAK_GRAVITY_PER_SEC * dt)
                    .max(self.bands[i])
                    .max(0.0);
            }
        }
    }

    fn decay_all(&mut self, dt: f32) {
        let targets = [0.0_f32; BAND_COUNT];
        self.apply_targets(dt, &targets);
    }
}

/// Renders the full 20-band segmented Winamp spectrum visualizer with peak-hold caps.
pub fn render(ui: &mut Ui, state: &VisualizerState, status_label: &str) {
    let available = Vec2::new(
        ui.available_width(),
        ui.available_height().clamp(84.0, 140.0),
    );
    let (rect, _) = ui.allocate_exact_size(available, Sense::hover());

    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter();
    theme::paint_beveled_rect(painter, rect, LCD_BG, true);

    painter.text(
        Pos2::new(rect.left() + 8.0, rect.top() + 10.0),
        Align2::LEFT_CENTER,
        "SPECTRUM ANALYZER",
        FontId::monospace(8.5),
        ACCENT_AMBER,
    );
    painter.text(
        Pos2::new(rect.right() - 8.0, rect.top() + 10.0),
        Align2::RIGHT_CENTER,
        status_label,
        FontId::monospace(8.5),
        TEXT_MUTED,
    );

    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + 8.0, rect.top() + 19.0),
        Pos2::new(rect.right() - 8.0, rect.bottom() - 6.0),
    );
    if plot.width() < 20.0 || plot.height() < 16.0 {
        return;
    }

    let col_gap = 2.0_f32;
    let row_gap = 1.5_f32;
    let bar_w = ((plot.width() - col_gap * (BAND_COUNT.saturating_sub(1) as f32))
        / BAND_COUNT as f32)
        .max(2.0);
    let seg_h = ((plot.height() - row_gap * (SEGMENTS_PER_BAR.saturating_sub(1) as f32))
        / SEGMENTS_PER_BAR as f32)
        .max(1.5);

    for i in 0..BAND_COUNT {
        let x = plot.left() + i as f32 * (bar_w + col_gap);
        let lit_count = (state.bands[i] * SEGMENTS_PER_BAR as f32).round() as usize;
        let peak_row = if state.peaks[i] > 0.02 {
            Some(
                ((state.peaks[i] * SEGMENTS_PER_BAR as f32).ceil() as usize)
                    .saturating_sub(1)
                    .min(SEGMENTS_PER_BAR - 1),
            )
        } else {
            None
        };

        for row in 0..SEGMENTS_PER_BAR {
            let y_bottom = plot.bottom() - row as f32 * (seg_h + row_gap);
            let seg_rect = Rect::from_min_max(
                Pos2::new(x, y_bottom - seg_h),
                Pos2::new(x + bar_w, y_bottom),
            );

            let ratio = row as f32 / (SEGMENTS_PER_BAR.saturating_sub(1) as f32);
            let color = if peak_row == Some(row) && lit_count <= row {
                ACCENT_AMBER
            } else if row < lit_count {
                if ratio >= 0.88 {
                    CLIP_RED
                } else if ratio >= 0.68 {
                    ACCENT_AMBER
                } else {
                    LCD_PRIMARY
                }
            } else {
                UNLIT_SEGMENT
            };

            painter.rect_filled(seg_rect, CornerRadius::same(1), color);
        }
    }
}

/// Renders a compact 6-bar mini meter for the WindowShade bar.
pub fn render_mini_meter(ui: &mut Ui, state: &VisualizerState) {
    let bars = 6_usize;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(34.0, 16.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(1), LCD_BG);
    let inner = rect.shrink(2.0);
    let gap = 1.5_f32;
    let w = (inner.width() - gap * (bars - 1) as f32) / bars as f32;

    for i in 0..bars {
        let src = (i * BAND_COUNT) / bars;
        let level = state.bands[src].clamp(0.0, 1.0);
        let h = (inner.height() * level).max(1.0);
        let x = inner.left() + i as f32 * (w + gap);
        let bar_rect = Rect::from_min_max(
            Pos2::new(x, inner.bottom() - h),
            Pos2::new(x + w, inner.bottom()),
        );
        let color = if level > 0.78 {
            ACCENT_AMBER
        } else {
            LCD_PRIMARY
        };
        painter.rect_filled(bar_rect, CornerRadius::same(0), color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visualizer_rises_when_playing_and_settles_when_stopped() {
        let mut vis = VisualizerState::default();
        assert!(!vis.is_active());

        for _ in 0..10 {
            vis.update(0.033, true, 0.85, 42);
        }
        assert!(vis.is_active());
        assert!(vis.bands.iter().any(|&b| b > 0.1));
        assert!(vis.peaks.iter().zip(vis.bands.iter()).all(|(p, b)| p >= b));

        for _ in 0..120 {
            vis.update(0.033, false, 0.85, 42);
        }
        assert!(!vis.is_active());
    }

    #[test]
    fn update_from_spectrum_clamps_input() {
        let mut vis = VisualizerState::default();
        let input = [-0.5_f32, 0.5, 2.0, 0.2];
        for _ in 0..20 {
            vis.update_from_spectrum(0.05, &input);
        }
        assert!(vis.bands.iter().all(|&b| (0.0..=1.0).contains(&b)));
        assert!(vis.peaks.iter().all(|&p| (0.0..=1.0).contains(&p)));
    }
}
