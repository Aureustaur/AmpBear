use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use rspotify::AuthCodePkceSpotify;
use tokio::sync::mpsc as tokio_mpsc;

use crate::artwork;
use crate::config;
use crate::file_dialog;
use crate::local_audio::{self, LocalAudioEngine};
use crate::receiver::{ReceiverManager, ReceiverUpdate};
use crate::spotify;
use crate::state::{
    ActiveBackend, PlaybackStatus, PlayerCommand, PlayerEvent, ReceiverStatus,
    SpotifyConnectionState, TrackMetadata,
};

const POLL_INTERVAL: Duration = Duration::from_millis(1500);
const RECEIVER_HEALTH_INTERVAL: Duration = Duration::from_millis(1500);
const LOCAL_TICK_INTERVAL: Duration = Duration::from_millis(100);
const POST_COMMAND_POLL_DELAY: Duration = Duration::from_millis(220);

/// Non-blocking bridge between the `egui` UI thread and the dedicated `tokio` worker.
pub struct WorkerBridge {
    cmd_tx: tokio_mpsc::UnboundedSender<PlayerCommand>,
    evt_rx: Receiver<PlayerEvent>,
    receiver_pid: Arc<Mutex<Option<u32>>>,
}

impl WorkerBridge {
    /// Spawns the background `tokio` runtime thread (`ampbear-worker`).
    pub fn spawn(egui_ctx: egui::Context) -> Self {
        let (cmd_tx, cmd_rx) = tokio_mpsc::unbounded_channel();
        let (evt_tx, evt_rx) = mpsc::channel();
        let receiver_pid = Arc::new(Mutex::new(None));
        let worker_pid = Arc::clone(&receiver_pid);

        let _ = thread::Builder::new()
            .name("ampbear-worker".to_string())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(err) => {
                        let _ = evt_tx.send(PlayerEvent::Error(format!(
                            "Failed starting async worker runtime: {err}"
                        )));
                        egui_ctx.request_repaint();
                        return;
                    }
                };

                runtime.block_on(worker_loop(cmd_rx, evt_tx, egui_ctx, worker_pid));
            });

        Self {
            cmd_tx,
            evt_rx,
            receiver_pid,
        }
    }

    /// Sends a command to the background worker without blocking the UI thread.
    pub fn send(&self, cmd: PlayerCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    /// Gracefully stops the managed receiver daemon so closing AmpBear never leaves an orphan.
    pub fn shutdown(&self) {
        let _ = self.cmd_tx.send(PlayerCommand::StopReceiver);
        for _ in 0..10 {
            let alive = self
                .receiver_pid
                .lock()
                .map(|g| g.is_some())
                .unwrap_or(false);
            if !alive {
                return;
            }
            thread::sleep(Duration::from_millis(15));
        }
        #[cfg(unix)]
        if let Ok(guard) = self.receiver_pid.lock()
            && let Some(pid) = *guard
        {
            let _ = std::process::Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .status();
        }
    }

    /// Drains all pending events emitted by the worker since the last frame.
    pub fn drain_events(&self) -> Vec<PlayerEvent> {
        let mut events = Vec::new();
        while let Ok(evt) = self.evt_rx.try_recv() {
            events.push(evt);
        }
        events
    }
}

fn emit(evt_tx: &Sender<PlayerEvent>, egui_ctx: &egui::Context, event: PlayerEvent) {
    let _ = evt_tx.send(event);
    egui_ctx.request_repaint();
}

async fn poll_and_emit(
    spotify_client: &AuthCodePkceSpotify,
    user_name: &str,
    last_device: &mut Option<String>,
    evt_tx: &Sender<PlayerEvent>,
    egui_ctx: &egui::Context,
) {
    match spotify::poll_playback(spotify_client).await {
        Ok(Some(synced)) => {
            if synced.device_name != *last_device {
                *last_device = synced.device_name.clone();
                emit(
                    evt_tx,
                    egui_ctx,
                    PlayerEvent::SpotifyStateChanged(SpotifyConnectionState::Connected {
                        user_name: user_name.to_string(),
                        device_name: last_device.clone(),
                    }),
                );
            }
            emit(
                evt_tx,
                egui_ctx,
                PlayerEvent::PlaybackSynced {
                    track: synced.track,
                    status: synced.status,
                    position_ms: synced.position_ms,
                    shuffle: synced.shuffle,
                    repeat: synced.repeat,
                    volume: synced.volume,
                    device_name: synced.device_name,
                },
            );
        }
        Ok(None) => {
            if last_device.is_some() {
                *last_device = None;
                emit(
                    evt_tx,
                    egui_ctx,
                    PlayerEvent::SpotifyStateChanged(SpotifyConnectionState::Connected {
                        user_name: user_name.to_string(),
                        device_name: None,
                    }),
                );
            }
            emit(evt_tx, egui_ctx, PlayerEvent::SpotifyNoActivePlayback);
        }
        Err(err) => emit(evt_tx, egui_ctx, PlayerEvent::Notice(err)),
    }
}

async fn refresh_spotify_library(
    http: &reqwest::Client,
    spotify_client: &AuthCodePkceSpotify,
    evt_tx: &Sender<PlayerEvent>,
    egui_ctx: &egui::Context,
) {
    let mut emitted_error = false;
    let playlists = match spotify::fetch_user_playlists(http, spotify_client).await {
        Ok(list) => list,
        Err(err) => {
            emitted_error = true;
            emit(evt_tx, egui_ctx, PlayerEvent::Error(err));
            Vec::new()
        }
    };
    let daily_mixes = match spotify::fetch_daily_mixes(http, spotify_client).await {
        Ok(list) => list,
        Err(err) => {
            if !emitted_error {
                emit(evt_tx, egui_ctx, PlayerEvent::Error(err));
            }
            Vec::new()
        }
    };
    emit(
        evt_tx,
        egui_ctx,
        PlayerEvent::SpotifyLibraryLoaded {
            playlists,
            daily_mixes,
        },
    );
}

async fn worker_loop(
    mut cmd_rx: tokio_mpsc::UnboundedReceiver<PlayerCommand>,
    evt_tx: Sender<PlayerEvent>,
    egui_ctx: egui::Context,
    shared_receiver_pid: Arc<Mutex<Option<u32>>>,
) {
    let mut spotify_client: Option<AuthCodePkceSpotify> = None;
    let mut user_name = String::new();
    let mut last_device: Option<String> = None;
    let mut selected_device_id: Option<String> = None;
    let mut active_backend = ActiveBackend::Demo;
    let mut current_local_track: Option<TrackMetadata> = None;
    let local_engine = LocalAudioEngine::new();
    let mut receiver_mgr = ReceiverManager::new();
    let rx_pid_handle = receiver_mgr.pid_handle();
    let http = reqwest::Client::new();

    let mut poll_interval = tokio::time::interval(POLL_INTERVAL);
    poll_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut receiver_tick = tokio::time::interval(RECEIVER_HEALTH_INTERVAL);
    receiver_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut local_tick = tokio::time::interval(LOCAL_TICK_INTERVAL);
    local_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            maybe_cmd = cmd_rx.recv() => {
                let Some(cmd) = maybe_cmd else {
                    break;
                };
                match cmd {
                    PlayerCommand::RestoreSpotifySession { client_id } => {
                        let cache_path = match config::token_cache_path() {
                            Ok(p) => p,
                            Err(e) => {
                                emit(&evt_tx, &egui_ctx, PlayerEvent::Error(e.to_string()));
                                continue;
                            }
                        };
                        match spotify::try_restore_session(&client_id, cache_path).await {
                            Ok(Some((client, name))) => {
                                user_name = name.clone();
                                last_device = None;
                                if active_backend == ActiveBackend::Demo {
                                    active_backend = ActiveBackend::Spotify;
                                }
                                emit(
                                    &evt_tx,
                                    &egui_ctx,
                                    PlayerEvent::SpotifyStateChanged(
                                        SpotifyConnectionState::Connected {
                                            user_name: name,
                                            device_name: None,
                                        },
                                    ),
                                );
                                poll_and_emit(&client, &user_name, &mut last_device, &evt_tx, &egui_ctx).await;
                                if let Ok(devices) = spotify::fetch_devices(&http, &client).await {
                                    emit(&evt_tx, &egui_ctx, PlayerEvent::SpotifyDevicesLoaded(devices));
                                }
                                refresh_spotify_library(&http, &client, &evt_tx, &egui_ctx).await;
                                spotify_client = Some(client);
                            }
                            Ok(None) => {}
                            Err(err) => {
                                emit(&evt_tx, &egui_ctx, PlayerEvent::Notice(err));
                            }
                        }
                    }
                    PlayerCommand::AuthenticateSpotify { client_id } => {
                        let cache_path = match config::token_cache_path() {
                            Ok(p) => p,
                            Err(e) => {
                                emit(&evt_tx, &egui_ctx, PlayerEvent::Error(e.to_string()));
                                continue;
                            }
                        };
                        let evt_tx_url = evt_tx.clone();
                        let ctx_url = egui_ctx.clone();
                        match spotify::authenticate_pkce(&client_id, cache_path, |auth_url| {
                            emit(
                                &evt_tx_url,
                                &ctx_url,
                                PlayerEvent::SpotifyStateChanged(
                                    SpotifyConnectionState::Authorizing { auth_url },
                                ),
                            );
                        })
                        .await
                        {
                            Ok((client, name)) => {
                                user_name = name.clone();
                                last_device = None;
                                active_backend = ActiveBackend::Spotify;
                                emit(
                                    &evt_tx,
                                    &egui_ctx,
                                    PlayerEvent::SpotifyStateChanged(
                                        SpotifyConnectionState::Connected {
                                            user_name: name,
                                            device_name: None,
                                        },
                                    ),
                                );
                                emit(
                                    &evt_tx,
                                    &egui_ctx,
                                    PlayerEvent::Notice(format!("Connected to Spotify as {user_name}")),
                                );
                                poll_and_emit(&client, &user_name, &mut last_device, &evt_tx, &egui_ctx).await;
                                if let Ok(devices) = spotify::fetch_devices(&http, &client).await {
                                    emit(&evt_tx, &egui_ctx, PlayerEvent::SpotifyDevicesLoaded(devices));
                                }
                                refresh_spotify_library(&http, &client, &evt_tx, &egui_ctx).await;
                                spotify_client = Some(client);
                            }
                            Err(err) => {
                                emit(
                                    &evt_tx,
                                    &egui_ctx,
                                    PlayerEvent::SpotifyStateChanged(
                                        SpotifyConnectionState::Error(err.clone()),
                                    ),
                                );
                                emit(&evt_tx, &egui_ctx, PlayerEvent::Error(err));
                            }
                        }
                    }
                    PlayerCommand::DisconnectSpotify => {
                        spotify_client = None;
                        user_name.clear();
                        last_device = None;
                        if active_backend == ActiveBackend::Spotify {
                            active_backend = ActiveBackend::Demo;
                        }
                        if let Ok(cache_path) = config::token_cache_path() {
                            let _ = spotify::clear_token_cache(&cache_path);
                        }
                        emit(
                            &evt_tx,
                            &egui_ctx,
                            PlayerEvent::SpotifyStateChanged(SpotifyConnectionState::Disconnected),
                        );
                        emit(
                            &evt_tx,
                            &egui_ctx,
                            PlayerEvent::Notice("Disconnected from Spotify".to_string()),
                        );
                    }
                    PlayerCommand::PollSpotifyNow => {
                        if let Some(ref client) = spotify_client {
                            poll_and_emit(client, &user_name, &mut last_device, &evt_tx, &egui_ctx).await;
                        }
                    }
                    PlayerCommand::RefreshSpotifyDevices => {
                        if let Some(ref client) = spotify_client {
                            match spotify::fetch_devices(&http, client).await {
                                Ok(devices) => emit(
                                    &evt_tx,
                                    &egui_ctx,
                                    PlayerEvent::SpotifyDevicesLoaded(devices),
                                ),
                                Err(err) => emit(&evt_tx, &egui_ctx, PlayerEvent::Error(err)),
                            }
                        }
                    }
                    PlayerCommand::SelectSpotifyDevice(dev_id) => {
                        selected_device_id = dev_id;
                    }
                    PlayerCommand::CheckReceiverStatus => {
                        let status = receiver_mgr.probe_initial_status();
                        emit(&evt_tx, &egui_ctx, PlayerEvent::ReceiverStatusChanged(status));
                    }
                    PlayerCommand::StartReceiver {
                        bitrate_kbps,
                        backend,
                        initial_volume_pct,
                    } => {
                        let evt_tx_rx = evt_tx.clone();
                        let ctx_rx = egui_ctx.clone();
                        let status = receiver_mgr.start(
                            bitrate_kbps,
                            backend.as_deref(),
                            initial_volume_pct,
                            move |update| match update {
                                ReceiverUpdate::Status(next) => emit(
                                    &evt_tx_rx,
                                    &ctx_rx,
                                    PlayerEvent::ReceiverStatusChanged(next),
                                ),
                                ReceiverUpdate::LogError(msg) => {
                                    emit(&evt_tx_rx, &ctx_rx, PlayerEvent::Error(msg));
                                }
                            },
                        );
                        if let (Ok(mut shared), Ok(local)) =
                            (shared_receiver_pid.lock(), rx_pid_handle.lock())
                        {
                            *shared = *local;
                        }
                        emit(&evt_tx, &egui_ctx, PlayerEvent::ReceiverStatusChanged(status));
                    }
                    PlayerCommand::StopReceiver => {
                        receiver_mgr.stop();
                        if let Ok(mut shared) = shared_receiver_pid.lock() {
                            *shared = None;
                        }
                        let status = receiver_mgr.probe_initial_status();
                        emit(&evt_tx, &egui_ctx, PlayerEvent::ReceiverStatusChanged(status));
                    }
                    PlayerCommand::RefreshSpotifyLibrary => {
                        if let Some(ref client) = spotify_client {
                            refresh_spotify_library(&http, client, &evt_tx, &egui_ctx).await;
                        }
                    }
                    PlayerCommand::LoadPlaylistTracks { playlist_id } => {
                        if let Some(ref client) = spotify_client {
                            match spotify::fetch_playlist_tracks(&http, client, &playlist_id).await {
                                Ok(tracks) => emit(
                                    &evt_tx,
                                    &egui_ctx,
                                    PlayerEvent::PlaylistTracksLoaded { playlist_id, tracks },
                                ),
                                Err(err) => emit(&evt_tx, &egui_ctx, PlayerEvent::Error(err)),
                            }
                        }
                    }
                    PlayerCommand::PlaySpotifyTrack {
                        track_id,
                        context_playlist_id,
                    } => {
                        if let Some(ref client) = spotify_client {
                            local_engine.stop();
                            current_local_track = None;
                            active_backend = ActiveBackend::Spotify;
                            match spotify::play_track(
                                &http,
                                client,
                                &track_id,
                                context_playlist_id.as_deref(),
                                selected_device_id.as_deref(),
                            )
                            .await
                            {
                                Ok(()) => {
                                    tokio::time::sleep(POST_COMMAND_POLL_DELAY).await;
                                    poll_and_emit(client, &user_name, &mut last_device, &evt_tx, &egui_ctx).await;
                                }
                                Err(err) => emit(&evt_tx, &egui_ctx, PlayerEvent::Error(err)),
                            }
                        }
                    }
                    PlayerCommand::PlaySpotifyPlaylist { playlist_id } => {
                        if let Some(ref client) = spotify_client {
                            local_engine.stop();
                            current_local_track = None;
                            active_backend = ActiveBackend::Spotify;
                            match spotify::play_playlist(
                                &http,
                                client,
                                &playlist_id,
                                selected_device_id.as_deref(),
                            )
                            .await {
                                Ok(()) => {
                                    tokio::time::sleep(POST_COMMAND_POLL_DELAY).await;
                                    poll_and_emit(client, &user_name, &mut last_device, &evt_tx, &egui_ctx).await;
                                }
                                Err(err) => emit(&evt_tx, &egui_ctx, PlayerEvent::Error(err)),
                            }
                        }
                    }
                    PlayerCommand::SetTrackLiked { track_id, liked } => {
                        if let Some(ref client) = spotify_client {
                            match spotify::set_track_liked(client, &track_id, liked).await {
                                Ok(()) => emit(
                                    &evt_tx,
                                    &egui_ctx,
                                    PlayerEvent::TrackLikeUpdated { track_id, liked },
                                ),
                                Err(err) => emit(&evt_tx, &egui_ctx, PlayerEvent::Error(err)),
                            }
                        }
                    }
                    PlayerCommand::AddTrackToPlaylist { playlist_id, track_id } => {
                        if let Some(ref client) = spotify_client {
                            match spotify::add_track_to_playlist(client, &playlist_id, &track_id).await {
                                Ok(()) => emit(
                                    &evt_tx,
                                    &egui_ctx,
                                    PlayerEvent::Notice("Added track to playlist".to_string()),
                                ),
                                Err(err) => emit(&evt_tx, &egui_ctx, PlayerEvent::Error(err)),
                            }
                        }
                    }
                    PlayerCommand::StartRadio { artist_id, seed_label } => {
                        if let Some(ref client) = spotify_client {
                            match spotify::fetch_radio_tracks(&http, client, artist_id.as_deref()).await {
                                Ok(tracks) => emit(
                                    &evt_tx,
                                    &egui_ctx,
                                    PlayerEvent::RadioTracksLoaded { seed_label, tracks },
                                ),
                                Err(err) => emit(&evt_tx, &egui_ctx, PlayerEvent::Error(err)),
                            }
                        }
                    }
                    PlayerCommand::FetchAlbumArt { art_key } => {
                        let evt_tx_art = evt_tx.clone();
                        let ctx_art = egui_ctx.clone();
                        let http_art = http.clone();
                        tokio::spawn(async move {
                            let bytes_res = if let Some(path_str) = art_key.strip_prefix("local:") {
                                let p = PathBuf::from(path_str);
                                tokio::task::spawn_blocking(move || local_audio::extract_embedded_cover(&p))
                                    .await
                                    .ok()
                                    .flatten()
                                    .ok_or_else(|| "No embedded artwork".to_string())
                            } else {
                                spotify::fetch_image_bytes(&http_art, &art_key).await
                            };

                            let decoded = match bytes_res {
                                Ok(bytes) => tokio::task::spawn_blocking(move || {
                                    artwork::decode_image_to_rgba(&bytes, 512)
                                })
                                .await
                                .map_err(|e| e.to_string())
                                .and_then(|r| r),
                                Err(e) => Err(e),
                            };

                            match decoded {
                                Ok((width, height, rgba)) => emit(
                                    &evt_tx_art,
                                    &ctx_art,
                                    PlayerEvent::AlbumArtLoaded {
                                        art_key,
                                        width,
                                        height,
                                        rgba,
                                    },
                                ),
                                Err(_) => emit(
                                    &evt_tx_art,
                                    &ctx_art,
                                    PlayerEvent::AlbumArtFailed { art_key },
                                ),
                            }
                        });
                    }
                    PlayerCommand::ScanLocalFolders(folders) => {
                        let evt_tx_scan = evt_tx.clone();
                        let ctx_scan = egui_ctx.clone();
                        tokio::spawn(async move {
                            let tracks = tokio::task::spawn_blocking(move || {
                                local_audio::scan_folders(&folders)
                            })
                            .await
                            .unwrap_or_default();
                            emit(
                                &evt_tx_scan,
                                &ctx_scan,
                                PlayerEvent::LocalLibraryScanned { tracks },
                            );
                        });
                    }
                    PlayerCommand::BrowseLocalFolder => {
                        let evt_tx_dlg = evt_tx.clone();
                        let ctx_dlg = egui_ctx.clone();
                        tokio::spawn(async move {
                            match tokio::task::spawn_blocking(file_dialog::pick_music_folder).await {
                                Ok(Ok(Some(folder))) => emit(
                                    &evt_tx_dlg,
                                    &ctx_dlg,
                                    PlayerEvent::FolderPicked(folder),
                                ),
                                Ok(Ok(None)) => {}
                                Ok(Err(err)) => {
                                    emit(&evt_tx_dlg, &ctx_dlg, PlayerEvent::Error(err))
                                }
                                Err(err) => emit(
                                    &evt_tx_dlg,
                                    &ctx_dlg,
                                    PlayerEvent::Error(format!("Folder dialog failed: {err}")),
                                ),
                            }
                        });
                    }
                    PlayerCommand::BrowseLocalAudioFile => {
                        let evt_tx_dlg = evt_tx.clone();
                        let ctx_dlg = egui_ctx.clone();
                        tokio::spawn(async move {
                            match tokio::task::spawn_blocking(file_dialog::pick_audio_file).await {
                                Ok(Ok(Some(path))) => {
                                    let track = tokio::task::spawn_blocking(move || {
                                        local_audio::read_single_track(&path)
                                    })
                                    .await;
                                    match track {
                                        Ok(meta) => emit(
                                            &evt_tx_dlg,
                                            &ctx_dlg,
                                            PlayerEvent::FilePicked(Box::new(meta)),
                                        ),
                                        Err(err) => emit(
                                            &evt_tx_dlg,
                                            &ctx_dlg,
                                            PlayerEvent::Error(format!("Failed reading file: {err}")),
                                        ),
                                    }
                                }
                                Ok(Ok(None)) => {}
                                Ok(Err(err)) => {
                                    emit(&evt_tx_dlg, &ctx_dlg, PlayerEvent::Error(err))
                                }
                                Err(err) => emit(
                                    &evt_tx_dlg,
                                    &ctx_dlg,
                                    PlayerEvent::Error(format!("File dialog failed: {err}")),
                                ),
                            }
                        });
                    }
                    PlayerCommand::PlayLocalTrack {
                        path,
                        track,
                        volume,
                        device,
                    } => {
                        if let Some(ref client) = spotify_client {
                            let _ = spotify::pause(client).await;
                        }
                        active_backend = ActiveBackend::Local;
                        let track = *track;
                        current_local_track = Some(track.clone());
                        local_engine.play_file(path, volume, device);
                        emit(
                            &evt_tx,
                            &egui_ctx,
                            PlayerEvent::LocalPlaybackUpdated {
                                track,
                                status: PlaybackStatus::Playing,
                                position_ms: 0,
                            },
                        );
                    }
                    PlayerCommand::SetAudioDevice(device) => {
                        local_engine.set_device(device);
                    }
                    PlayerCommand::Play
                    | PlayerCommand::Pause
                    | PlayerCommand::Stop
                    | PlayerCommand::NextTrack
                    | PlayerCommand::PreviousTrack
                    | PlayerCommand::SeekMs(_)
                    | PlayerCommand::SetVolume(_)
                    | PlayerCommand::SetShuffle(_)
                    | PlayerCommand::SetRepeat(_) => {
                        if active_backend == ActiveBackend::Local {
                            match cmd {
                                PlayerCommand::Play => local_engine.play(),
                                PlayerCommand::Pause => local_engine.pause(),
                                PlayerCommand::Stop => local_engine.stop(),
                                PlayerCommand::SeekMs(ms) => local_engine.seek_ms(ms),
                                PlayerCommand::SetVolume(vol) => local_engine.set_volume(vol),
                                _ => {}
                            }
                            continue;
                        }

                        let Some(ref client) = spotify_client else {
                            continue;
                        };
                        let result = match cmd {
                            PlayerCommand::Play => {
                                spotify::play(&http, client, selected_device_id.as_deref()).await
                            }
                            PlayerCommand::Pause => spotify::pause(client).await,
                            PlayerCommand::Stop => spotify::stop(client).await,
                            PlayerCommand::NextTrack => spotify::next_track(client).await,
                            PlayerCommand::PreviousTrack => spotify::previous_track(client).await,
                            PlayerCommand::SeekMs(ms) => spotify::seek_ms(client, ms).await,
                            PlayerCommand::SetVolume(vol) => spotify::set_volume(client, vol).await,
                            PlayerCommand::SetShuffle(shf) => spotify::set_shuffle(client, shf).await,
                            PlayerCommand::SetRepeat(rep) => spotify::set_repeat(client, rep).await,
                            _ => Ok(()),
                        };
                        match result {
                            Ok(()) => {
                                tokio::time::sleep(POST_COMMAND_POLL_DELAY).await;
                                poll_and_emit(client, &user_name, &mut last_device, &evt_tx, &egui_ctx).await;
                            }
                            Err(err) => emit(&evt_tx, &egui_ctx, PlayerEvent::Error(err)),
                        }
                    }
                }
            }
            _ = receiver_tick.tick() => {
                if let Some(err) = receiver_mgr.check_unexpected_exit() {
                    if let Ok(mut shared) = shared_receiver_pid.lock() {
                        *shared = None;
                    }
                    emit(
                        &evt_tx,
                        &egui_ctx,
                        PlayerEvent::ReceiverStatusChanged(ReceiverStatus::Error(err.clone())),
                    );
                    emit(&evt_tx, &egui_ctx, PlayerEvent::Error(err));
                }
            }
            _ = poll_interval.tick(), if spotify_client.is_some() && active_backend == ActiveBackend::Spotify => {
                if let Some(ref client) = spotify_client {
                    poll_and_emit(client, &user_name, &mut last_device, &evt_tx, &egui_ctx).await;
                }
            }
            _ = local_tick.tick(), if active_backend == ActiveBackend::Local => {
                if let Some(err) = local_engine.take_error() {
                    emit(&evt_tx, &egui_ctx, PlayerEvent::Error(err));
                }
                let snap = local_engine.snapshot();
                if let Some(ref track) = current_local_track {
                    let status = if snap.is_playing {
                        PlaybackStatus::Playing
                    } else if snap.is_paused {
                        PlaybackStatus::Paused
                    } else {
                        PlaybackStatus::Stopped
                    };
                    emit(
                        &evt_tx,
                        &egui_ctx,
                        PlayerEvent::LocalPlaybackUpdated {
                            track: track.clone(),
                            status,
                            position_ms: snap.position_ms,
                        },
                    );
                }
                emit(&evt_tx, &egui_ctx, PlayerEvent::LocalSpectrum(snap.spectrum));
                if local_engine.take_finished() {
                    emit(&evt_tx, &egui_ctx, PlayerEvent::LocalTrackFinished);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_disconnect_emits_disconnected_state() {
        let ctx = egui::Context::default();
        let bridge = WorkerBridge::spawn(ctx);
        bridge.send(PlayerCommand::DisconnectSpotify);

        let mut saw_disconnected = false;
        for _ in 0..50 {
            for evt in bridge.drain_events() {
                if matches!(
                    evt,
                    PlayerEvent::SpotifyStateChanged(SpotifyConnectionState::Disconnected)
                ) {
                    saw_disconnected = true;
                }
            }
            if saw_disconnected {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }

        assert!(saw_disconnected);
    }
}
