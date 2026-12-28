<div align="center">
  <a id="readme-top"></a>
  <h1>
    <img src="assets/ampbear-logo.svg" alt="AmpBear" width="440" />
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

AmpBear (`v0.1.0`) is a lightweight, native Rust audio player combining the **Winamp 5.6 "Modern Classic"** modular aesthetic with planned **Spotify Connect** streaming control and **local music library** playback. Built with `eframe`/`egui` (`edition = "2024"`), it targets Linux, macOS, and Windows without Electron RAM or CPU overhead.

The shipped binary runs locally with zero telemetry, zero embedded AI/ML runtime, and atomic TOML configuration persistence under your OS config directory. For release notes, upcoming phases, and security guarantees, see [CHANGELOG.md](CHANGELOG.md), [ROADMAP.md](ROADMAP.md), and [SECURITY.md](SECURITY.md).

## Highlights

- **Winamp 5.6 Modern Classic Theme:** Dark brushed-metal chassis (`#2A2D34`), recessed bevels (`#181A1F`), black LCD display (`#050705`), lime-green readouts (`#00FF41`), and amber status pills (`#FFB800`).
- **Tactile Transport Deck:** Digital `MM:SS` LCD clock, clipped scrolling track marquee, bitrate/sample-rate/channel/source pills, interactive seek bar, 5-button transport cluster (`|<`, `>`, `||`, `[]`, `>|`), shuffle/repeat toggles, and volume/balance sliders.
- **Modular Layout Toggles:** Top bar switches (`VIS`, `LIB`, `ART`, `CFG`, and WindowShade `_`) drive `LayoutState` with docked Wayland-safe fallback panels ready for upcoming visualizer, library, art, and settings phases.
- **Idle-Friendly Rendering:** Repaint ticks run only during active playback so paused or stopped decks consume near-zero CPU.
- **Atomic Config Persistence:** Saves `settings.toml` via write-to-temp plus rename under `directories::ProjectDirs::from("com", "Aureustaur", "AmpBear")`, clamping `crossfade_ms` (`0..=12_000`), `volume`, and `balance`.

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
- **Modular by design:** Toggle or collapse modules (`VIS`, `LIB`, `ART`, `CFG`, WindowShade mini-mode) with docked fallbacks for Wayland compositors.
- **Respects your music and privacy:** Planned Spotify integration uses OAuth PKCE and Connect playback control only—never stream downloading or decryption.
- **Local-first foundation:** Atomic TOML settings and upcoming `walkdir` + `lofty` + `symphonia` + `rodio` local audio support live cleanly behind `TrackSource`.

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

## Architecture

```mermaid
flowchart TD
    Main["main.rs (CLI + eframe)"] --> App["app.rs (AmpBearApp)"]
    App --> Theme["theme.rs (Winamp 5.6 Visuals)"]
    App --> Config["config.rs (Atomic settings.toml)"]
    App --> State["state.rs (LayoutState + PlaybackState)"]
    App --> UI["ui/transport.rs (Deck + Docked Modules)"]
    State -. "Phase 2 channels" .-> Worker["tokio Worker (Planned)"]
```

| Path | Responsibility |
| :--- | :--- |
| `src/main.rs` | CLI flag handling (`--help`, `--version`) and `eframe::run_native` bootstrap |
| `src/app.rs` | Main `AmpBearApp` state loop, demo track deck, repaint scheduling, and exit save |
| `src/theme.rs` | Exact Winamp 5.6 Modern Classic palette, `egui::Visuals`, and retro draw helpers |
| `src/config.rs` | `AppSettings` schema, validation clamping, and atomic `settings.toml` I/O |
| `src/state.rs` | `TrackSource`, `RepeatMode`, `PlaybackState`, `LayoutState`, and Phase 2 channel stubs |
| `src/ui/transport.rs` | Transport Deck, LCD clock, scrolling marquee, pills, seek/vol/bal, and docked slots |

<details>
<summary><strong>Module Map & Planned Phases</strong></summary>

- **Current (`v0.1.0` — Phase 1):** Native `eframe`/`egui` shell, Winamp 5.6 theme, interactive Transport Deck with built-in demo tracks, `LayoutState` docked previews, WindowShade mini strip, and atomic `settings.toml` persistence.
- **Planned (Phases 2–5):** Dedicated `tokio` worker thread communicating via `PlayerCommand` / `PlayerEvent` channels, `rspotify` OAuth PKCE + Connect polling, detachable multi-viewports, 16–24 band FFT spectrum visualizer, tabbed library (`Playlists`, `Daily Mixes`, `Radio`, `Local`), LRU album art cache, local audio engine (`walkdir`, `lofty`, `symphonia`, `rodio`), and full Settings UI.

</details>

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

## Build from Source

Prerequisites: Rust toolchain supporting `edition = "2024"` plus native windowing libraries (`x11` or `wayland` dev headers on Linux).

```bash
cargo build --release --locked
cargo run --release --locked
```

Run checks and unit tests:

```bash
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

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
| **Phase 2** | Dedicated `tokio` worker, `rspotify` OAuth PKCE, Spotify Connect control | Planned |
| **Phase 3** | Detachable multi-viewports, Wayland fallback, Spectrum Visualizer, WindowShade | Planned |
| **Phase 4** | Tabbed library, LRU album art cache, drill-downs, context menus | Planned |
| **Phase 5** | Local library scanner/decoder (`walkdir`, `lofty`, `symphonia`, `rodio`) & Settings UI | Planned |

See [ROADMAP.md](ROADMAP.md) for checklist details and [CHANGELOG.md](CHANGELOG.md) for version history.

<div align="right"><a href="#readme-top">↑ Back to top</a></div>

## FAQ

<details>
<summary><strong>Does AmpBear play real audio yet in v0.1.0?</strong></summary>

Not yet. `v0.1.0` completes Phase 1: the native shell, retro theme, interactive Transport Deck with demo tracks, `LayoutState` module toggles, and atomic `settings.toml` persistence. Spotify Connect control lands in Phase 2, and local FLAC/MP3/OGG/WAV/M4A/Opus playback lands in Phase 5.

</details>

<details>
<summary><strong>Will AmpBear download or cache encrypted Spotify audio?</strong></summary>

No. Planned Spotify integration is strictly streaming control via OAuth PKCE and Spotify Connect Web API.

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
- **AI Model Collaborators:** Used during development assistance; the shipped AmpBear application runs deterministically offline with zero bundled AI or ML models.
- **Core Stack:** Rust (`edition = "2024"`), `eframe`, `egui`, `serde`, `toml`, `directories`, and `thiserror`.
- **Reference Dev Machine:** `"Frank"`

</details>

<div align="center">
  <br />
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/bear-built-logo-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="assets/bear-built-logo-light.svg" />
    <img src="assets/bear-built-logo-dark.svg" alt="Bear Built" width="180" />
  </picture>
  <p><strong>Created and Engineered by Aureus K'Tharr</strong></p>
  <p><a href="#readme-top">↑ Back to top</a></p>
</div>
