use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rspotify::model::{
    AdditionalType, ArtistId, FullTrack, PlayableId, PlayableItem, PlaylistId, RepeatState, TrackId,
};
use rspotify::prelude::*;
use rspotify::{AuthCodePkceSpotify, Config, Credentials, OAuth};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use url::Url;

use crate::state::{PlaybackStatus, PlaylistSummary, RepeatMode, TrackMetadata, TrackSource};

/// Loopback OAuth redirect URI required in the Spotify Developer Dashboard.
pub const REDIRECT_URI: &str = "http://127.0.0.1:8888/callback";
/// Socket bind address matching [`REDIRECT_URI`].
pub const CALLBACK_BIND_ADDR: &str = "127.0.0.1:8888";

const CALLBACK_TIMEOUT: Duration = Duration::from_secs(180);

/// Playback snapshot retrieved from Spotify Connect.
#[derive(Debug, Clone)]
pub struct SyncedPlayback {
    pub track: TrackMetadata,
    pub status: PlaybackStatus,
    pub position_ms: u64,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub volume: Option<f32>,
    pub device_name: Option<String>,
}

/// Spotify Web API scopes required for Connect control and library features.
pub fn required_scopes() -> HashSet<String> {
    [
        "user-read-playback-state",
        "user-modify-playback-state",
        "user-read-currently-playing",
        "playlist-read-private",
        "playlist-read-collaborative",
        "playlist-modify-public",
        "playlist-modify-private",
        "user-library-read",
        "user-library-modify",
        "user-top-read",
        "user-read-recently-played",
    ]
    .into_iter()
    .map(ToOwned::to_owned)
    .collect()
}

/// Parses an HTTP callback request line (`GET /callback?code=...&state=... HTTP/1.1`).
pub fn parse_oauth_callback_request(
    request_line: &str,
    expected_state: Option<&str>,
) -> Result<String, String> {
    let target = request_line
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| "Malformed OAuth callback HTTP request".to_string())?;

    let full_url = format!("http://127.0.0.1:8888{target}");
    let parsed = Url::parse(&full_url).map_err(|e| format!("Invalid callback URL: {e}"))?;

    if parsed.path() != "/callback" {
        return Err(format!("Unexpected callback path: {}", parsed.path()));
    }

    let mut code: Option<String> = None;
    let mut state: Option<String> = None;
    let mut oauth_error: Option<String> = None;

    for (key, value) in parsed.query_pairs() {
        match key.as_ref() {
            "code" => code = Some(value.into_owned()),
            "state" => state = Some(value.into_owned()),
            "error" => oauth_error = Some(value.into_owned()),
            _ => {}
        }
    }

    if let Some(err) = oauth_error {
        return Err(format!("Spotify authorization denied: {err}"));
    }

    if let Some(expected) = expected_state
        && !expected.is_empty()
        && state.as_deref() != Some(expected)
    {
        return Err("Spotify OAuth state mismatch — please try connecting again".to_string());
    }

    match code {
        Some(c) if !c.trim().is_empty() => Ok(c),
        _ => Err("Spotify callback did not contain an authorization code".to_string()),
    }
}

fn build_client(client_id: &str, cache_path: PathBuf) -> AuthCodePkceSpotify {
    let creds = Credentials::new_pkce(client_id.trim());
    let oauth = OAuth {
        redirect_uri: REDIRECT_URI.to_string(),
        scopes: required_scopes(),
        ..Default::default()
    };
    let config = Config {
        token_cached: true,
        token_refreshing: true,
        cache_path,
        ..Default::default()
    };
    AuthCodePkceSpotify::with_config(creds, oauth, config)
}

#[cfg(unix)]
fn restrict_token_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if path.exists() {
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
}

#[cfg(not(unix))]
fn restrict_token_permissions(_path: &Path) {}

/// Removes the persisted OAuth token cache file if present.
pub fn clear_token_cache(cache_path: &Path) -> Result<(), std::io::Error> {
    if cache_path.exists() {
        std::fs::remove_file(cache_path)?;
    }
    Ok(())
}

/// Attempts to restore a previously cached PKCE token and refresh it silently if expired.
pub async fn try_restore_session(
    client_id: &str,
    cache_path: PathBuf,
) -> Result<Option<(AuthCodePkceSpotify, String)>, String> {
    if !cache_path.exists() {
        return Ok(None);
    }

    let spotify = build_client(client_id, cache_path.clone());
    let cached = spotify
        .read_token_cache(true)
        .await
        .map_err(|e| format!("Failed reading Spotify token cache: {e}"))?;

    let Some(token) = cached else {
        return Ok(None);
    };

    let needs_refresh = token.is_expired();
    *spotify.get_token().lock().await.expect("token lock") = Some(token);

    if needs_refresh {
        spotify
            .refresh_token()
            .await
            .map_err(|e| format!("Failed refreshing Spotify token: {e}"))?;
        restrict_token_permissions(&cache_path);
    }

    let user = spotify
        .current_user()
        .await
        .map_err(|e| format!("Cached Spotify session invalid: {e}"))?;
    let user_name = user.display_name.unwrap_or_else(|| user.id.to_string());
    Ok(Some((spotify, user_name)))
}

/// Runs the Spotify OAuth PKCE flow with a local loopback callback listener.
pub async fn authenticate_pkce<F>(
    client_id: &str,
    cache_path: PathBuf,
    on_auth_url: F,
) -> Result<(AuthCodePkceSpotify, String), String>
where
    F: FnOnce(String),
{
    let trimmed_id = client_id.trim();
    if trimmed_id.is_empty() {
        return Err("Enter your Spotify Client ID in Settings (CFG) first".to_string());
    }

    if let Some(parent) = cache_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating config dir for token cache: {e}"))?;
    }

    let listener = TcpListener::bind(CALLBACK_BIND_ADDR)
        .await
        .map_err(|e| format!("Could not bind OAuth callback on {CALLBACK_BIND_ADDR}: {e}"))?;

    let mut spotify = build_client(trimmed_id, cache_path.clone());
    let auth_url = spotify
        .get_authorize_url(None)
        .map_err(|e| format!("Failed generating Spotify authorize URL: {e}"))?;
    let expected_state = spotify.oauth.state.clone();

    on_auth_url(auth_url.clone());
    let _ = open::that(&auth_url);

    let (mut stream, _) = tokio::time::timeout(CALLBACK_TIMEOUT, listener.accept())
        .await
        .map_err(|_| "Timed out waiting for Spotify browser authorization (180s)".to_string())?
        .map_err(|e| format!("Callback listener error: {e}"))?;

    let mut buf = [0_u8; 4096];
    let n = stream
        .read(&mut buf)
        .await
        .map_err(|e| format!("Failed reading OAuth callback request: {e}"))?;
    let request = String::from_utf8_lossy(&buf[..n]);
    let first_line = request.lines().next().unwrap_or_default();

    let code_result = parse_oauth_callback_request(first_line, Some(&expected_state));

    let err_html;
    let (status_line, body) = match &code_result {
        Ok(_) => (
            "HTTP/1.1 200 OK",
            "<html><body style='background:#050705;color:#00FF41;font-family:monospace;padding:24px;'>\
             <h2>AmpBear Connected</h2><p>Spotify authorization succeeded. You can close this tab.</p>\
             </body></html>",
        ),
        Err(err) => {
            err_html = format!(
                "<html><body style='background:#050705;color:#FFB800;font-family:monospace;padding:24px;'>\
                 <h2>Authorization Failed</h2><p>{err}</p></body></html>"
            );
            ("HTTP/1.1 400 Bad Request", err_html.as_str())
        }
    };

    let response = format!(
        "{status_line}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.flush().await;
    drop(stream);

    let code = code_result?;
    spotify
        .request_token(&code)
        .await
        .map_err(|e| format!("Failed exchanging Spotify authorization code: {e}"))?;
    restrict_token_permissions(&cache_path);

    let user = spotify
        .current_user()
        .await
        .map_err(|e| format!("Connected but failed fetching profile: {e}"))?;
    let user_name = user.display_name.unwrap_or_else(|| user.id.to_string());
    Ok((spotify, user_name))
}

fn full_track_to_metadata(track: FullTrack) -> TrackMetadata {
    let artists = track
        .artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let artist_id = track
        .artists
        .first()
        .and_then(|a| a.id.as_ref().map(|id| id.id().to_string()));
    let id = track
        .id
        .map(|tid| tid.id().to_string())
        .unwrap_or_else(|| track.name.clone());
    let art_key = track.album.images.first().map(|img| img.url.clone());
    let external_url = track.external_urls.get("spotify").cloned();

    TrackMetadata {
        title: track.name,
        artist: artists,
        album: track.album.name,
        duration_ms: track.duration.num_milliseconds().max(0) as u64,
        bitrate_kbps: 320,
        sample_rate_hz: 44_100,
        channels: 2,
        source: TrackSource::Spotify(id),
        art_key,
        external_url,
        artist_id,
    }
}

/// Polls the currently active Spotify Connect playback state.
pub async fn poll_playback(
    spotify: &AuthCodePkceSpotify,
) -> Result<Option<SyncedPlayback>, String> {
    let additional = [AdditionalType::Track, AdditionalType::Episode];
    let context = spotify
        .current_playback(None, Some(&additional))
        .await
        .map_err(|e| format_spotify_error(&e.to_string()))?;

    let Some(ctx) = context else {
        return Ok(None);
    };
    let Some(item) = ctx.item else {
        return Ok(None);
    };

    let track = match item {
        PlayableItem::Track(t) => full_track_to_metadata(t),
        PlayableItem::Episode(ep) => TrackMetadata {
            title: ep.name,
            artist: ep.show.name,
            album: ep.show.publisher,
            duration_ms: ep.duration.num_milliseconds().max(0) as u64,
            bitrate_kbps: 320,
            sample_rate_hz: 44_100,
            channels: 2,
            source: TrackSource::Spotify(ep.id.id().to_string()),
            art_key: ep.images.first().map(|img| img.url.clone()),
            external_url: ep.external_urls.get("spotify").cloned(),
            artist_id: None,
        },
    };

    let status = if ctx.is_playing {
        PlaybackStatus::Playing
    } else {
        PlaybackStatus::Paused
    };

    let repeat = match ctx.repeat_state {
        RepeatState::Off => RepeatMode::Off,
        RepeatState::Context => RepeatMode::All,
        RepeatState::Track => RepeatMode::One,
    };

    let position_ms = ctx
        .progress
        .map(|d| d.num_milliseconds().max(0) as u64)
        .unwrap_or(0);

    let volume = ctx
        .device
        .volume_percent
        .map(|v| (v as f32 / 100.0).clamp(0.0, 1.0));
    let device_name = Some(ctx.device.name);

    Ok(Some(SyncedPlayback {
        track,
        status,
        position_ms,
        shuffle: ctx.shuffle_state,
        repeat,
        volume,
        device_name,
    }))
}

pub async fn fetch_user_playlists(
    spotify: &AuthCodePkceSpotify,
) -> Result<Vec<PlaylistSummary>, String> {
    let page = spotify
        .current_user_playlists_manual(Some(50), None)
        .await
        .map_err(|e| format_spotify_error(&e.to_string()))?;

    Ok(page
        .items
        .into_iter()
        .map(|pl| PlaylistSummary {
            id: pl.id.id().to_string(),
            name: pl.name,
            owner: pl
                .owner
                .display_name
                .unwrap_or_else(|| pl.owner.id.to_string()),
            track_count: pl.tracks.total,
            image_url: pl.images.first().map(|img| img.url.clone()),
            external_url: pl.external_urls.get("spotify").cloned(),
        })
        .collect())
}

pub async fn fetch_playlist_tracks(
    spotify: &AuthCodePkceSpotify,
    playlist_id: &str,
) -> Result<Vec<TrackMetadata>, String> {
    let pid =
        PlaylistId::from_id_or_uri(playlist_id).map_err(|e| format!("Invalid playlist ID: {e}"))?;
    let page = spotify
        .playlist_items_manual(pid, None, None, Some(100), None)
        .await
        .map_err(|e| format_spotify_error(&e.to_string()))?;

    Ok(page
        .items
        .into_iter()
        .filter_map(|item| match item.track {
            Some(PlayableItem::Track(t)) => Some(full_track_to_metadata(t)),
            _ => None,
        })
        .collect())
}

/// Builds a Daily Mix-style feed from the user's top and recently saved tracks.
pub async fn fetch_daily_mixes(
    spotify: &AuthCodePkceSpotify,
) -> Result<Vec<TrackMetadata>, String> {
    let mut seen = HashSet::new();
    let mut tracks = Vec::new();

    if let Ok(top) = spotify
        .current_user_top_tracks_manual(None, Some(25), None)
        .await
    {
        for t in top.items {
            let meta = full_track_to_metadata(t);
            if let TrackSource::Spotify(ref id) = meta.source
                && seen.insert(id.clone())
            {
                tracks.push(meta);
            }
        }
    }

    if let Ok(saved) = spotify
        .current_user_saved_tracks_manual(None, Some(25), None)
        .await
    {
        for s in saved.items {
            let meta = full_track_to_metadata(s.track);
            if let TrackSource::Spotify(ref id) = meta.source
                && seen.insert(id.clone())
            {
                tracks.push(meta);
            }
        }
    }

    Ok(tracks)
}

/// Builds a track/artist radio queue using the artist's top tracks or user top tracks.
pub async fn fetch_radio_tracks(
    spotify: &AuthCodePkceSpotify,
    artist_id: Option<&str>,
) -> Result<Vec<TrackMetadata>, String> {
    if let Some(raw_aid) = artist_id
        && let Ok(aid) = ArtistId::from_id_or_uri(raw_aid)
        && let Ok(top) = spotify.artist_top_tracks(aid, None).await
    {
        return Ok(top.into_iter().map(full_track_to_metadata).collect());
    }

    let fallback = spotify
        .current_user_top_tracks_manual(None, Some(25), None)
        .await
        .map_err(|e| format_spotify_error(&e.to_string()))?;
    Ok(fallback
        .items
        .into_iter()
        .map(full_track_to_metadata)
        .collect())
}

pub async fn play_track(spotify: &AuthCodePkceSpotify, track_id: &str) -> Result<(), String> {
    let tid = TrackId::from_id_or_uri(track_id).map_err(|e| format!("Invalid track ID: {e}"))?;
    spotify
        .start_uris_playback([PlayableId::Track(tid)], None, None, None)
        .await
        .map_err(|e| format_spotify_error(&e.to_string()))
}

pub async fn set_track_liked(
    spotify: &AuthCodePkceSpotify,
    track_id: &str,
    liked: bool,
) -> Result<(), String> {
    let tid = TrackId::from_id_or_uri(track_id).map_err(|e| format!("Invalid track ID: {e}"))?;
    if liked {
        spotify
            .current_user_saved_tracks_add([tid])
            .await
            .map_err(|e| format_spotify_error(&e.to_string()))
    } else {
        spotify
            .current_user_saved_tracks_delete([tid])
            .await
            .map_err(|e| format_spotify_error(&e.to_string()))
    }
}

pub async fn add_track_to_playlist(
    spotify: &AuthCodePkceSpotify,
    playlist_id: &str,
    track_id: &str,
) -> Result<(), String> {
    let pid =
        PlaylistId::from_id_or_uri(playlist_id).map_err(|e| format!("Invalid playlist ID: {e}"))?;
    let tid = TrackId::from_id_or_uri(track_id).map_err(|e| format!("Invalid track ID: {e}"))?;
    spotify
        .playlist_add_items(pid, [PlayableId::Track(tid)], None)
        .await
        .map(|_| ())
        .map_err(|e| format_spotify_error(&e.to_string()))
}

pub async fn fetch_image_bytes(http: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let resp = http
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Cover download failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Cover download HTTP {}", resp.status()));
    }
    resp.bytes()
        .await
        .map(|b| b.to_vec())
        .map_err(|e| format!("Cover body read failed: {e}"))
}

pub async fn play(spotify: &AuthCodePkceSpotify) -> Result<(), String> {
    spotify
        .resume_playback(None, None)
        .await
        .map_err(|e| format_spotify_error(&e.to_string()))
}

pub async fn pause(spotify: &AuthCodePkceSpotify) -> Result<(), String> {
    spotify
        .pause_playback(None)
        .await
        .map_err(|e| format_spotify_error(&e.to_string()))
}

pub async fn stop(spotify: &AuthCodePkceSpotify) -> Result<(), String> {
    pause(spotify).await?;
    seek_ms(spotify, 0).await
}

pub async fn next_track(spotify: &AuthCodePkceSpotify) -> Result<(), String> {
    spotify
        .next_track(None)
        .await
        .map_err(|e| format_spotify_error(&e.to_string()))
}

pub async fn previous_track(spotify: &AuthCodePkceSpotify) -> Result<(), String> {
    spotify
        .previous_track(None)
        .await
        .map_err(|e| format_spotify_error(&e.to_string()))
}

pub async fn seek_ms(spotify: &AuthCodePkceSpotify, pos_ms: u64) -> Result<(), String> {
    let clamped = pos_ms.min(i64::MAX as u64) as i64;
    let position = chrono::Duration::milliseconds(clamped);
    spotify
        .seek_track(position, None)
        .await
        .map_err(|e| format_spotify_error(&e.to_string()))
}

pub async fn set_volume(spotify: &AuthCodePkceSpotify, volume: f32) -> Result<(), String> {
    let pct = (volume.clamp(0.0, 1.0) * 100.0).round() as u8;
    spotify
        .volume(pct, None)
        .await
        .map_err(|e| format_spotify_error(&e.to_string()))
}

pub async fn set_shuffle(spotify: &AuthCodePkceSpotify, shuffle: bool) -> Result<(), String> {
    spotify
        .shuffle(shuffle, None)
        .await
        .map_err(|e| format_spotify_error(&e.to_string()))
}

pub async fn set_repeat(spotify: &AuthCodePkceSpotify, repeat: RepeatMode) -> Result<(), String> {
    let state = match repeat {
        RepeatMode::Off => RepeatState::Off,
        RepeatMode::All => RepeatState::Context,
        RepeatMode::One => RepeatState::Track,
    };
    spotify
        .repeat(state, None)
        .await
        .map_err(|e| format_spotify_error(&e.to_string()))
}

fn format_spotify_error(raw: &str) -> String {
    if raw.contains("NO_ACTIVE_DEVICE") || raw.contains("404") {
        "No active Spotify Connect device — open Spotify on any device to control playback"
            .to_string()
    } else if raw.contains("PREMIUM_REQUIRED") || raw.contains("403") {
        "Spotify Premium is required for remote playback control".to_string()
    } else {
        format!("Spotify API error: {raw}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_callback_with_matching_state() {
        let line = "GET /callback?code=AUTH123&state=XYZ789 HTTP/1.1";
        let code = parse_oauth_callback_request(line, Some("XYZ789")).expect("valid callback");
        assert_eq!(code, "AUTH123");
    }

    #[test]
    fn rejects_state_mismatch() {
        let line = "GET /callback?code=AUTH123&state=WRONG HTTP/1.1";
        let err = parse_oauth_callback_request(line, Some("EXPECTED")).unwrap_err();
        assert!(err.contains("state mismatch"));
    }

    #[test]
    fn rejects_oauth_error_param() {
        let line = "GET /callback?error=access_denied&state=XYZ HTTP/1.1";
        let err = parse_oauth_callback_request(line, Some("XYZ")).unwrap_err();
        assert!(err.contains("access_denied"));
    }

    #[test]
    fn rejects_missing_code_or_wrong_path() {
        let missing = parse_oauth_callback_request("GET /callback?state=XYZ HTTP/1.1", Some("XYZ"))
            .unwrap_err();
        assert!(missing.contains("authorization code"));

        let wrong_path =
            parse_oauth_callback_request("GET /other?code=AUTH123 HTTP/1.1", None).unwrap_err();
        assert!(wrong_path.contains("Unexpected callback path"));
    }
}
