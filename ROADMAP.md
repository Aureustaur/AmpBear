# AmpBear Roadmap

Baseline: `v0.1.0`

## Phase 1: Core Shell & Retro Theme
- [x] Initialize repository, MIT license, `README.md`, `ROADMAP.md`, `SECURITY.md`, `CHANGELOG.md`, and `Cargo.toml`
- [x] Implement Winamp 5.6 "Modern Classic" custom `egui::Visuals`
- [x] Build Transport Deck: LCD clock, scrolling marquee, bitrate pills, seek bar, 5-button transport, shuffle/repeat, volume/balance
- [x] Wire `LayoutState` module toggles and atomic `settings.toml` persistence

## Phase 2: Async Bridge & Spotify Authentication
- [x] Spawn dedicated `tokio` runtime on worker thread (`PlayerCommand` / `PlayerEvent` channels)
- [x] Implement `rspotify` OAuth PKCE flow with loopback redirect (`http://127.0.0.1:8888/callback`)
- [x] Persist OAuth token cache with silent refresh (`spotify.token.json`, mode `0600` on Unix)
- [x] Poll active Spotify Connect playback state and wire transport commands

## Phase 3: Modular Viewports & Spectrum Visualizer
- [x] Add detachable multi-viewport support (`DCK`/`FLT`) with docked fallback for Wayland
- [x] Build standalone Spectrum Visualizer (20 segmented bars + peak-hold caps)
- [x] Build compact Mini-Player (WindowShade bar with 6-bar mini meter)

## Phase 4: Tabbed Library, Art, Drill-Downs & Context Menus
- [x] Tabbed Library: Playlists, Daily Mixes, Radio, Local with search & sort
- [x] Bounded LRU album art cache (embedded local covers + Spotify CDN + pop-out window)
- [x] Artist/Track drill-down bar & right-click context menus (play, like/unlike, share link, add to playlist, start radio)

## Phase 5: Local Library & Settings Panel
- [x] Recursive directory scanner (`walkdir`), tag/cover extraction (`lofty`), local playback (`symphonia` + `rodio`) with live 20-band spectrum tap
- [x] Full Settings window: Spotify PKCE, audio output device picker, local media folders, bitrate, crossfade, gapless, layout mode, Canvas flag
