# AmpBear Roadmap

Baseline: `v0.1.0`

## Phase 1: Core Shell & Retro Theme
- [x] Initialize repository, MIT license, `README.md`, `ROADMAP.md`, `SECURITY.md`, `CHANGELOG.md`, and `Cargo.toml`
- [x] Implement Winamp 5.6 "Modern Classic" custom `egui::Visuals`
- [x] Build Transport Deck: LCD clock, scrolling marquee, bitrate pills, seek bar, 5-button transport, shuffle/repeat, volume/balance
- [x] Wire `LayoutState` module toggles and atomic `settings.toml` persistence

## Phase 2: Async Bridge & Spotify Authentication
- [ ] Spawn dedicated `tokio` runtime on worker thread (`PlayerCommand` / `PlayerEvent` channels)
- [ ] Implement `rspotify` OAuth PKCE flow with loopback redirect (`http://127.0.0.1:8888/callback`)
- [ ] Persist OAuth token cache with silent refresh
- [ ] Poll active Spotify Connect playback state and wire transport commands

## Phase 3: Modular Viewports & Spectrum Visualizer
- [ ] Add detachable multi-viewport support with docked fallback for Wayland
- [ ] Build standalone Spectrum Visualizer (16-24 bars + peak caps)
- [ ] Build standalone compact Mini-Player (WindowShade viewport)

## Phase 4: Tabbed Library, Art, Drill-Downs & Context Menus
- [ ] Tabbed Library: Playlists, Daily Mixes, Radio, Local
- [ ] LRU album art cache (embedded + pop-out window)
- [ ] Artist/Track drill-down panel & right-click context menu

## Phase 5: Local Library & Settings Panel
- [ ] Recursive directory scanner (`walkdir`), tag extraction (`lofty`), local playback (`symphonia` + `rodio`)
- [ ] Settings window: bitrate, crossfade, gapless, audio device, local folders, Canvas flags
