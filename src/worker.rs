use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use rspotify::AuthCodePkceSpotify;
use tokio::sync::mpsc as tokio_mpsc;

use crate::config;
use crate::spotify;
use crate::state::{PlayerCommand, PlayerEvent, SpotifyConnectionState};

const POLL_INTERVAL: Duration = Duration::from_millis(1500);
const POST_COMMAND_POLL_DELAY: Duration = Duration::from_millis(220);

/// Non-blocking bridge between the `egui` UI thread and the dedicated `tokio` worker.
pub struct WorkerBridge {
    cmd_tx: tokio_mpsc::UnboundedSender<PlayerCommand>,
    evt_rx: Receiver<PlayerEvent>,
}

impl WorkerBridge {
    /// Spawns the background `tokio` runtime thread (`ampbear-worker`).
    pub fn spawn(egui_ctx: egui::Context) -> Self {
        let (cmd_tx, cmd_rx) = tokio_mpsc::unbounded_channel();
        let (evt_tx, evt_rx) = mpsc::channel();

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

                runtime.block_on(worker_loop(cmd_rx, evt_tx, egui_ctx));
            });

        Self { cmd_tx, evt_rx }
    }

    /// Sends a command to the background worker without blocking the UI thread.
    pub fn send(&self, cmd: PlayerCommand) {
        let _ = self.cmd_tx.send(cmd);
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

async fn worker_loop(
    mut cmd_rx: tokio_mpsc::UnboundedReceiver<PlayerCommand>,
    evt_tx: Sender<PlayerEvent>,
    egui_ctx: egui::Context,
) {
    let mut spotify_client: Option<AuthCodePkceSpotify> = None;
    let mut user_name = String::new();
    let mut last_device: Option<String> = None;
    let mut poll_interval = tokio::time::interval(POLL_INTERVAL);
    poll_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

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
                    PlayerCommand::Play
                    | PlayerCommand::Pause
                    | PlayerCommand::Stop
                    | PlayerCommand::NextTrack
                    | PlayerCommand::PreviousTrack
                    | PlayerCommand::SeekMs(_)
                    | PlayerCommand::SetVolume(_)
                    | PlayerCommand::SetShuffle(_)
                    | PlayerCommand::SetRepeat(_) => {
                        let Some(ref client) = spotify_client else {
                            continue;
                        };
                        let result = match cmd {
                            PlayerCommand::Play => spotify::play(client).await,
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
                            Err(err) => {
                                emit(&evt_tx, &egui_ctx, PlayerEvent::Error(err));
                            }
                        }
                    }
                    PlayerCommand::ScanLocalFolders(_) | PlayerCommand::LoadTrack(_) => {
                        // Wired in Phase 5 (local audio library engine).
                    }
                }
            }
            _ = poll_interval.tick(), if spotify_client.is_some() => {
                if let Some(ref client) = spotify_client {
                    poll_and_emit(client, &user_name, &mut last_device, &evt_tx, &egui_ctx).await;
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
