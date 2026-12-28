# Changelog

All notable changes to AmpBear are documented in this file.

## v0.1.0 — 2026-12-27

### Added
- Initial repository scaffolding with MIT `LICENSE`, Bear Built documentation (`README.md`, `ROADMAP.md`, `SECURITY.md`, `CHANGELOG.md`), and vector branding assets (`assets/`).
- Cargo project (`edition = "2024"`) with `eframe`, `egui`, `serde`, `toml`, `directories`, and `thiserror`.
- Winamp 5.6 "Modern Classic" `egui::Visuals` theme (`#2A2D34` chassis, `#181A1F` bevels, `#050705` LCD, `#00FF41` lime text/bars, `#FFB800` amber pills).
- Transport Deck UI with top module toggle bar (`VIS`, `LIB`, `ART`, `CFG`, WindowShade `_`), digital LCD clock, clipped scrolling track marquee, bitrate/sample-rate/channel/source pills, interactive seek bar, 5-button transport cluster (`|<`, `>`, `||`, `[]`, `>|`), shuffle/repeat toggles, and volume/balance sliders.
- `LayoutState` docked fallback preview panels and compact WindowShade mini-player strip.
- Atomic `settings.toml` persistence (`write-to-temp` + `rename`) via `directories::ProjectDirs::from("com", "Aureustaur", "AmpBear")` with clamping for `crossfade_ms` (`0..=12_000`), `volume`, and `balance`.
- CLI flags `--help` / `-h` and `--version` / `-V`.
- Unit tests for theme constants, config clamping/atomic persistence, layout toggles, and playback state transitions.
