# Changelog

All notable changes to AmpBear are documented in this file.

## v0.1.0 — 2026-12-27

### Added
- Initial repository scaffolding with MIT `LICENSE`, Bear Built documentation (`README.md`, `ROADMAP.md`, `SECURITY.md`, `CHANGELOG.md`), and custom AmpBear banner/window icon (`assets/ampbear-logo.jpg`, `assets/ampbear-icon.png`).
- Cargo project (`edition = "2024"`) with `eframe`, `egui`, `tokio`, `rspotify`, `reqwest`, `open`, `chrono`, `url`, `image`, `walkdir`, `lofty`, `symphonia`, `rodio`, `serde`, `serde_json`, `toml`, `directories`, and `thiserror`.
- Winamp 5.6 "Modern Classic" `egui::Visuals` theme (`#2A2D34` chassis, `#181A1F` bevels, `#050705` LCD, `#00FF41` lime text/bars, `#FFB800` amber pills).
- Transport Deck UI with top module toggle bar (`VIS`, `LIB`, `ART`, `CFG`, `DCK`/`FLT`, WindowShade `_`), digital LCD clock, clipped scrolling track marquee, bitrate/sample-rate/channel/source pills, interactive seek bar, 5-button transport cluster (`|<`, `>`, `||`, `[]`, `>|`), shuffle/repeat toggles, volume/balance sliders, and clickable Spotify status strip.
- Dedicated `tokio` async worker thread (`ampbear-worker`) communicating over non-blocking `PlayerCommand` / `PlayerEvent` channels.
- Spotify OAuth PKCE authentication (`http://127.0.0.1:8888/callback`), local token cache persistence (`spotify.token.json` with `0600` permissions on Unix) and silent refresh, Connect playback polling, transport controls, playlists, Daily Mixes, Track/Artist Radio, like/unlike, and add-to-playlist APIs.
- Tabbed Library panel (`Playlists`, `Mixes`, `Radio`, `Local`) with live search, column sorting (`TIT`/`ART`/`LEN`), Artist/Track drill-down bar, and right-click context menus.
- Bounded 48-entry LRU album art cache (`src/artwork.rs`) decoding remote Spotify covers and embedded local artwork with a pop-out/docked Album Art panel (`ART`) and Canvas flag toggle.
- Local audio engine (`src/local_audio.rs`) using `walkdir` recursive scanning, `lofty` tag/cover extraction, `symphonia` decoding (`FLAC`, `MP3`, `OGG`, `WAV`, `M4A`, `AAC`, `OPUS`), `rodio` playback with device selection, and a live 20-band `SpectrumTapSource` feeding the visualizer.
- Detachable multi-viewport modules (`show_viewport_immediate`) for Visualizer, Settings/Spotify, Library, Art, and WindowShade Mini-Player, with Wayland-safe docked fallback.
- Settings panel (`CFG`) covering Spotify PKCE Client ID & controls, OS audio output device picker, local music folder management (`ADD`/`RESCAN`/remove), layout mode (`DCK`/`FLT`), bitrate, crossfade (`0..=12_000 ms`), gapless playback, and Canvas flag.
- Atomic `settings.toml` persistence (`write-to-temp` + `rename`) plus local desktop install (`scripts/install-local.sh`) and repo-local auto-sync git hooks (`scripts/install-git-hooks.sh`).
- CLI flags `--help` / `-h` and `--version` / `-V`.
- Unit tests across theme, config, state, OAuth callback parsing, worker disconnect messaging, visualizer dynamics, LRU art cache, local audio scanner, library filtering/sorting, and embedded window icon loading.
