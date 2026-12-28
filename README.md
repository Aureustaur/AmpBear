<div align="center">
  <a id="readme-top"></a>
  <h1>
    <img src="assets/ampbear-logo.jpg" alt="AmpBear" width="440" />
  </h1>

  **Winamp 5.6 Modern Classic meets Spotify Connect and local audio. No account bloat, no AI, no nonsense.**

  [![Version: v0.1.0](https://img.shields.io/badge/Version-v0.1.0-success.svg)](https://github.com/Aureustaur/AmpBear/releases)
  [![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
  [![Platform: Linux | macOS | Windows](https://img.shields.io/badge/Platform-Linux_%7C_macOS_%7C_Windows-orange.svg)](#build-from-source)
  [![Stack: Rust | egui](https://img.shields.io/badge/Stack-Rust_%7C_egui-red.svg)](#architecture)
  [![Local: No AI | No Telemetry](https://img.shields.io/badge/Local-No_AI_%7C_No_Telemetry-success.svg)](#why-ampbear)

  [**Releases**](https://github.com/Aureustaur/AmpBear/releases) · [**Report Bug**](https://github.com/Aureustaur/AmpBear/issues) · [**Request Feature**](https://github.com/Aureustaur/AmpBear/issues) · [**Security**](SECURITY.md)

  ---

  [Highlights](#highlights) · [Why AmpBear](#why-ampbear) · [Ecosystem](#bear-built-ecosystem) · [Architecture](#architecture) · [Build](#build-from-source) · [CLI](#command-line) · [Roadmap](#roadmap) · [FAQ](#faq) · [License](#license--acknowledgements)
</div>

---

AmpBear (`v0.1.0`) is a lightweight, native Rust audio player combining the **Winamp 5.6 "Modern Classic"** modular aesthetic with **Spotify Connect** streaming control and **local music library** playback. Built with `eframe`/`egui` (`edition = "2024"`), a dedicated `tokio` worker, and a `symphonia` + `rodio` local audio engine, it targets Linux, macOS, and Windows without Electron overhead.

The shipped binary runs with zero telemetry, zero embedded AI/ML runtime, and atomic TOML configuration persistence under your OS config directory. For release notes, phase status, and security guarantees, see [CHANGELOG.md](CHANGELOG.md), [ROADMAP.md](ROADMAP.md), and [SECURITY.md](SECURITY.md).

## Highlights

- **Winamp 5.6 Modern Classic Theme:** Dark brushed-metal chassis (`#2A2D34`), recessed bevels (`#181A1F`), black LCD display (`#050705`), lime-green readouts (`#00FF41`), and amber status pills (`#FFB800`).
- **Tactile Transport Deck:** Digital `MM:SS` LCD clock, clipped scrolling marquee, bitrate/sample-rate/channel/source pills, interactive seek bar, 5-button transport cluster (`|<`, `>`, `||`, `[]`, `>|`), shuffle/repeat toggles, and volume/balance sliders.
- **Spotify OAuth PKCE & Connect Control:** Browser PKCE login (`http://127.0.0.1:8888/callback`), local token cache (`spotify.token.json`), silent refresh, Connect playback polling, playlists, Daily Mixes, Track/Artist Radio, like/unlike, and add-to-playlist actions.
- **Local Audio Library Engine:** Recursive `walkdir` scanning, `lofty` tag & embedded cover extraction, `symphonia` decoding (`FLAC`, `MP3`, `OGG`, `WAV`, `M4A`, `AAC`, `OPUS`), `rodio` playback with device selection, and live 20-band spectrum tapping.
- **Tabbed Library, Drill-Downs & Album Art:** `Playlists`, `Mixes`, `Radio`, and `Local` tabs with search/sort, Artist/Track drill-down bar, right-click context menus, and a bounded 48-entry LRU cover-art cache (`ART`).
- **Modular Viewports & Visualizer:** Detachable OS windows (`FLT`) or Wayland-safe docked panels (`DCK`), 20-band segmented spectrum analyzer with peak-hold caps, and compact WindowShade mini-player with a 6-bar meter.

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

## Bear Built Ecosystem

| Application | Focus | Repository |
| :--- | :--- | :--- |
| **AmpBear** | Native Rust audio player pairing the Winamp 5.6 Modern Classic aesthetic with Spotify Connect control and local library playback | **This repository** |
| **[SliceBear](https://github.com/Aureustaur/SliceBear)** | Deterministic Rust 3D slicer: TOML machine profiles, Klipper/Marlin G-code, delta, Cartesian, and CoreXY envelopes | `Aureustaur/SliceBear` |
| **[BenchBear](https://github.com/Aureustaur/BenchBear)** | Hardware project wiki, parts inventory, BOMs, driverless thermal barcode labels, and the **3D Printing Bench** with spool sync | `Aureustaur/BenchBear` |
| **[ImageBear](https://github.com/Aureustaur/ImageBear)** | Raster and vector image editing, text, layer styles, and animation (`editor-core`) | `Aureustaur/ImageBear` |
| **[InkBear](https://github.com/Aureustaur/InkBear)** | Layer-based painting and illustration studio built on `editor-core` | `Aureustaur/InkBear` |
| **[CutBear](https://github.com/Aureustaur/CutBear)** | Sign-vinyl cutting, nesting, preflight, and HP-GL / GP-GL / DMPL plotter output | `Aureustaur/CutBear` |
| **[Kodiak](https://github.com/Aureustaur/Kodiak)** | Local-first desktop coding orchestrator with grant matrix and hard deny-list | `Aureustaur/Kodiak` |
| **[SyncBear](https://github.com/Aureustaur/SyncBear)** | Strictly RAM-capped multi-provider and local/NAS file sync engine | `Aureustaur/SyncBear` |

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

## Why AmpBear?

> **Core Philosophy:** Looks like Winamp, acts like Spotify, uses native Rust resources instead of a bundled browser engine.

- **Zero Electron bloat:** Immediate-mode `egui` renders directly via native windowing and GPU backends.
- **Unified backends:** Stream via Spotify Connect or play local FLAC/MP3/OGG/WAV/M4A/AAC/Opus files seamlessly behind `TrackSource`.
- **Modular by design:** Detach modules into OS windows (`FLT`) or keep them docked (`DCK`) on Wayland compositors.
- **Privacy first:** Streaming-only Spotify control (never stream downloading/decryption), zero telemetry, and atomic `settings.toml` saves.

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

## Architecture

```mermaid
flowchart TD
    Main["main.rs (CLI + Icon + eframe)"] --> App["app.rs (AmpBearApp)"]
    App --> Theme["theme.rs (Winamp 5.6 Visuals)"]
    App --> Config["config.rs (Atomic settings.toml)"]
    App --> Art["artwork.rs (LRU Texture Cache)"]
    App --> UI["ui/ (transport, visualizer, library, art, settings)"]
    App <--> Worker["worker.rs (tokio WorkerBridge)"]
    Worker --> Spotify["spotify.rs (OAuth PKCE + Connect)"]
    Worker --> Local["local_audio.rs (walkdir + lofty + symphonia + rodio)"]
```

| Path | Responsibility |
| :--- | :--- |
| `src/main.rs` | CLI flag handling (`--help`, `--version`), embedded PNG window icon, and `eframe::run_native` |
| `src/app.rs` | Main `AmpBearApp` loop, worker event drain, backend routing, and detachable viewports |
| `src/worker.rs` | Dedicated `tokio` background runtime thread with non-blocking `PlayerCommand` / `PlayerEvent` channels |
| `src/spotify.rs` | `rspotify` OAuth PKCE loopback flow, token cache/refresh, Connect control, library & radio APIs |
| `src/local_audio.rs` | Recursive folder scanner (`walkdir`), tags/covers (`lofty`), `symphonia` + `rodio` engine, spectrum tap |
| `src/artwork.rs` | Bounded 48-entry LRU texture cache and image thumbnail decoder |
| `src/theme.rs` | Exact Winamp 5.6 Modern Classic palette, `egui::Visuals`, and retro draw helpers |
| `src/config.rs` | `AppSettings` schema, validation clamping, token path lookup, and atomic `settings.toml` I/O |
| `src/state.rs` | `TrackSource`, `ActiveBackend`, `LibraryState`, `PlaybackState`, `LayoutState`, and channel enums |
| `src/ui/` | `transport.rs`, `visualizer.rs`, `library.rs`, `art.rs`, and `settings.rs` panels |

<details>
<summary><strong>Module Map & Phases</strong></summary>

All 5 roadmap phases are implemented in `v0.1.0`:
- **Phase 1:** Core shell, Winamp 5.6 theme, Transport Deck, `LayoutState`, atomic config persistence.
- **Phase 2:** Dedicated `tokio` worker, `rspotify` OAuth PKCE, token cache/refresh, Spotify Connect control.
- **Phase 3:** Detachable multi-viewports (`DCK`/`FLT`), 20-band Spectrum Visualizer, WindowShade mini-player.
- **Phase 4:** Tabbed Library (`Playlists`, `Mixes`, `Radio`, `Local`), search/sort, drill-downs, context menus, LRU album art cache.
- **Phase 5:** Recursive local scanner, tag/cover extraction, `symphonia` + `rodio` playback with device picker & live spectrum tap, full Settings UI.

</details>

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

## Build from Source

Prerequisites: Rust toolchain supporting `edition = "2024"` plus native windowing and audio dev libraries (`alsa`, `x11` or `wayland` on Linux).

```bash
cargo build --release --locked
cargo run --release --locked
```

Install locally (binary, 256×256 icon, and `.desktop` launcher under `~/.local`) and keep the local install synced automatically on every commit or merge:

```bash
bash scripts/install-local.sh
bash scripts/install-git-hooks.sh
```

Set `AMPBEAR_SKIP_LOCAL_SYNC=1` for a single commit/merge if you want to skip the automatic local reinstall.

Run checks and unit tests:

```bash
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

To connect Spotify, create an app in the Spotify Developer Dashboard with redirect URI `http://127.0.0.1:8888/callback`, paste its public Client ID into `CFG` (Settings) or export `SPOTIFY_CLIENT_ID`, and click **CONNECT**.

To play Spotify directly on this PC without opening the official Spotify app, install the tiny headless companion receiver (`librespot` or `spotifyd`):

```bash
sudo pacman -S librespot   # Arch / CachyOS
```

AmpBear detects it automatically under **CONFIG → SPOTIFY**, disables audio caching (`--disable-audio-cache`), and auto-targets the **`AmpBear`** Connect device. For an always-on user daemon, run `bash scripts/setup-receiver.sh`.

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

## Command Line

<details>
<summary><strong>CLI Reference (<code>ampbear --help</code>)</strong></summary>

```text
ampbear 0.1.0
Native Rust audio player with a Winamp 5.6 Modern Classic UI

USAGE:
    ampbear [OPTIONS]

OPTIONS:
    -h, --help       Print help information
    -V, --version    Print version information
```

</details>

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

## Roadmap

| Phase | Scope | Status |
| :--- | :--- | :--- |
| **Phase 1** | Core shell, Winamp 5.6 theme, Transport Deck, `LayoutState`, atomic config | Complete (`v0.1.0`) |
| **Phase 2** | Dedicated `tokio` worker, `rspotify` OAuth PKCE, Spotify Connect control | Complete (`v0.1.0`) |
| **Phase 3** | Detachable multi-viewports, Wayland fallback, Spectrum Visualizer, WindowShade | Complete (`v0.1.0`) |
| **Phase 4** | Tabbed library, LRU album art cache, drill-downs, context menus | Complete (`v0.1.0`) |
| **Phase 5** | Local library scanner/decoder (`walkdir`, `lofty`, `symphonia`, `rodio`) & Settings UI | Complete (`v0.1.0`) |

See [ROADMAP.md](ROADMAP.md) for checklist details and [CHANGELOG.md](CHANGELOG.md) for version history.

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

## FAQ

<details>
<summary><strong>Do I need Spotify Premium to control playback?</strong></summary>

Yes. Spotify's Web API requires Premium for remote Spotify Connect playback control. Local audio playback (`FLAC`, `MP3`, `OGG`, `WAV`, `M4A`, `AAC`, `OPUS`) and the demo deck require no Spotify account.

</details>

<details>
<summary><strong>Does AmpBear download or cache encrypted Spotify audio?</strong></summary>

No. Spotify integration is strictly streaming control via OAuth PKCE and Spotify Connect Web API.

</details>

<details>
<summary><strong>How many tools are in the Bear Built Ecosystem?</strong></summary>

There are 8 repositories listed in the Bear Built Ecosystem table above: AmpBear, SliceBear, BenchBear, ImageBear, InkBear, CutBear, Kodiak, and SyncBear.

</details>

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

## Contributing

Contributions are welcome. Before opening a pull request, ensure:

- `cargo test --locked` passes
- `cargo clippy --locked --all-targets -- -D warnings` passes
- `cargo fmt --all --check` passes
- No `.env`, `*.token`, or `*.token.json` files are staged

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

## Security and Privacy

AmpBear ships with zero telemetry and zero embedded AI runtimes. Report vulnerabilities privately via GitHub Security Advisories as described in [SECURITY.md](SECURITY.md).

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

## License & Acknowledgements

Copyright (c) 2026 **Aureus K'Tharr**. Licensed under the [MIT License](LICENSE).

<details>
<summary><strong>Acknowledgements & Environment</strong></summary>

- **Primary Authors:** **Morgan Lowe** & **Aureus K'Tharr**
- **AI Model Collaborators:** Used during development assistance; the shipped AmpBear application runs deterministically with zero bundled AI or ML models.
- **Core Stack:** Rust (`edition = "2024"`), `eframe`, `egui`, `tokio`, `rspotify`, `reqwest`, `open`, `chrono`, `url`, `image`, `walkdir`, `lofty`, `symphonia`, `rodio`, `serde`, `serde_json`, `toml`, `directories`, and `thiserror`.
- **Reference Dev Machine:** `"Frank"`

</details>

<div align="center">
  <br />
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/bear-built-logo-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="assets/bear-built-logo-light.png" />
    <img src="assets/bear-built-logo-dark.png" alt="Bear Built" width="180" />
  </picture>
  <p><strong>Created and Engineered by Aureus K'Tharr</strong></p>
  <p><a href="#readme-top">↑ Back to top</a></p>
</div>
