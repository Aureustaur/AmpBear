# Changelog

All notable changes to AmpBear are documented in this file.

## v0.1.0 — 2026-12-27

### Added
- Initial repository scaffolding with MIT `LICENSE`, Bear Built documentation (`README.md`, `ROADMAP.md`, `SECURITY.md`, `CHANGELOG.md`), and custom AmpBear banner/window icon (`assets/ampbear-logo.jpg`, `assets/ampbear-icon.png`).
- Cargo project (`edition = "2024"`) with `eframe`, `egui`, `tokio`, `rspotify`, `reqwest`, `open`, `chrono`, `url`, `serde`, `serde_json`, `toml`, `directories`, and `thiserror`.
- Winamp 5.6 "Modern Classic" `egui::Visuals` theme (`#2A2D34` chassis, `#181A1F` bevels, `#050705` LCD, `#00FF41` lime text/bars, `#FFB800` amber pills).
- Transport Deck UI with top module toggle bar (`VIS`, `LIB`, `ART`, `CFG`, `DCK`/`FLT`, WindowShade `_`), digital LCD clock, clipped scrolling track marquee, bitrate/sample-rate/channel/source pills, interactive seek bar, 5-button transport cluster (`|<`, `>`, `||`, `[]`, `>|`), shuffle/repeat toggles, volume/balance sliders, and clickable Spotify status strip.
- Dedicated `tokio` async worker thread (`ampbear-worker`) communicating over non-blocking `PlayerCommand` / `PlayerEvent` channels.
- Spotify OAuth PKCE authentication (`http://127.0.0.1:8888/callback`), local token cache persistence (`spotify.token.json` with `0600` permissions on Unix) and silent refresh, plus active Spotify Connect state polling and transport controls.
- Detachable multi-viewport modules (`show_viewport_immediate`) for Visualizer, Settings/Spotify, Library, Art, and WindowShade Mini-Player, with Wayland-safe docked fallback.
- Standalone 20-band segmented Spectrum Visualizer (`14` rows per bar, lime/amber/red tiers, peak-hold caps) plus a 6-bar mini meter for WindowShade mode and a Phase 5-ready `update_from_spectrum` entry point.
- Settings & Spotify Connect panel (`CFG`) covering Client ID input, `CONNECT`/`SYNC`/`DISCONNECT`, authorize URL copy, layout mode (`DCK`/`FLT`), bitrate, crossfade (`0..=12_000 ms`), gapless playback, and Canvas flags.
- Atomic `settings.toml` persistence (`write-to-temp` + `rename`) via `directories::ProjectDirs::from("com", "Aureustaur", "AmpBear")`.
- CLI flags `--help` / `-h` and `--version` / `-V`.
- Unit tests for theme constants, config clamping/atomic persistence, layout toggles, playback state transitions, OAuth callback parsing, worker disconnect messaging, visualizer dynamics, and embedded window icon loading.
