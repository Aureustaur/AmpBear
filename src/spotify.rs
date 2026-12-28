use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rspotify::model::{
    AdditionalType, FullTrack, LibraryId, PlayableId, PlayableItem, PlaylistId, RepeatState,
    TrackId,
};
use rspotify::prelude::*;
use rspotify::{AuthCodePkceSpotify, Config, Credentials, OAuth};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use url::Url;

use crate::state::{
    PlaybackStatus, PlaylistSummary, RepeatMode, SpotifyDevice, TrackMetadata, TrackSource,
};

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

/// Parses Spotify's `/v1/me/playlists` JSON payload safely across 2025/2026 schema shifts.
pub fn parse_playlists_json(val: &Value) -> Vec<PlaylistSummary> {
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };

    items
        .iter()
        .filter_map(|pl| {
            if pl.is_null() {
                return None;
            }
            let id = pl.get("id").and_then(Value::as_str)?.to_string();
            let name = pl
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Untitled Playlist")
                .to_string();
            let owner = pl
                .get("owner")
                .and_then(|o| {
                    o.get("display_name")
                        .and_then(Value::as_str)
                        .or_else(|| o.get("id").and_then(Value::as_str))
                })
                .unwrap_or("Spotify")
                .to_string();
            // Spotify 2026 returns `items.total`; older responses returned `tracks.total`.
            let track_count = pl
                .get("items")
                .and_then(|x| x.get("total"))
                .and_then(Value::as_u64)
                .or_else(|| {
                    pl.get("tracks")
                        .and_then(|x| x.get("total"))
                        .and_then(Value::as_u64)
                })
                .unwrap_or(0) as u32;
            let image_url = pl
                .get("images")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(|img| img.get("url"))
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            let external_url = pl
                .get("external_urls")
                .and_then(|e| e.get("spotify"))
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);

            Some(PlaylistSummary {
                id,
                name,
                owner,
                track_count,
                image_url,
                external_url,
            })
        })
        .collect()
}

/// Parses a single Spotify track JSON object into [`TrackMetadata`].
pub fn parse_track_object(obj: &Value) -> Option<TrackMetadata> {
    if obj.is_null() {
        return None;
    }
    let title = obj.get("name").and_then(Value::as_str)?.to_string();
    let id = obj
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or(title.as_str())
        .to_string();

    let (artist, artist_id) = match obj.get("artists").and_then(Value::as_array) {
        Some(arr) if !arr.is_empty() => {
            let names = arr
                .iter()
                .filter_map(|a| a.get("name").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join(", ");
            let first_id = arr
                .first()
                .and_then(|a| a.get("id"))
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            (names, first_id)
        }
        _ => ("Unknown Artist".to_string(), None),
    };

    let album = obj
        .get("album")
        .and_then(|a| a.get("name"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let art_key = obj
        .get("album")
        .and_then(|a| a.get("images"))
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|img| img.get("url"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let external_url = obj
        .get("external_urls")
        .and_then(|e| e.get("spotify"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let duration_ms = obj.get("duration_ms").and_then(Value::as_u64).unwrap_or(0);

    Some(TrackMetadata {
        title,
        artist,
        album,
        duration_ms,
        bitrate_kbps: 320,
        sample_rate_hz: 44_100,
        channels: 2,
        source: TrackSource::Spotify(id),
        art_key,
        external_url,
        artist_id,
    })
}

/// Parses Spotify playlist items accepting both `item` (2026) and `track` (legacy) keys.
pub fn parse_playlist_items_json(val: &Value) -> Vec<TrackMetadata> {
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };

    items
        .iter()
        .filter_map(|entry| {
            if entry.is_null() {
                return None;
            }
            let obj = entry
                .get("item")
                .filter(|v| !v.is_null())
                .or_else(|| entry.get("track").filter(|v| !v.is_null()))?;
            parse_track_object(obj)
        })
        .collect()
}

fn parse_tracks_page_json(val: &Value) -> Vec<TrackMetadata> {
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|entry| {
            if entry.is_null() {
                return None;
            }
            // `/me/tracks` & `/me/player/recently-played` wrap inside `track`, while `/me/top/tracks` is flat.
            if let Some(inner) = entry.get("track").filter(|v| v.is_object()) {
                parse_track_object(inner)
            } else if let Some(inner) = entry.get("item").filter(|v| v.is_object()) {
                parse_track_object(inner)
            } else {
                parse_track_object(entry)
            }
        })
        .collect()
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

async fn bearer_token(spotify: &AuthCodePkceSpotify) -> Result<String, String> {
    let token_lock = spotify.get_token();
    let needs_refresh = {
        let guard = token_lock
            .lock()
            .await
            .map_err(|_| "Spotify token mutex poisoned".to_string())?;
        match guard.as_ref() {
            Some(tok) => tok.is_expired(),
            None => return Err("Spotify is not authenticated".to_string()),
        }
    };

    if needs_refresh {
        spotify
            .refresh_token()
            .await
            .map_err(|e| format!("Failed refreshing Spotify token: {e}"))?;
    }

    let guard = token_lock
        .lock()
        .await
        .map_err(|_| "Spotify token mutex poisoned".to_string())?;
    guard
        .as_ref()
        .map(|t| t.access_token.clone())
        .ok_or_else(|| "Spotify access token missing".to_string())
}

async fn extract_api_error(status: reqwest::StatusCode, body: &str) -> String {
    if let Ok(json) = serde_json::from_str::<Value>(body)
        && let Some(msg) = json
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(Value::as_str)
    {
        return format_spotify_error(&format!("HTTP {} — {msg}", status.as_u16()));
    }
    format_spotify_error(&format!("HTTP {} — {body}", status.as_u16()))
}

async fn spotify_get_json(
    http: &reqwest::Client,
    spotify: &AuthCodePkceSpotify,
    url: &str,
) -> Result<(reqwest::StatusCode, Value), String> {
    let mut token = bearer_token(spotify).await?;
    for attempt in 0..2 {
        let resp = http
            .get(url)
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|e| format!("Spotify request failed: {e}"))?;
        let status = resp.status();
        if status == reqwest::StatusCode::UNAUTHORIZED && attempt == 0 {
            spotify
                .refresh_token()
                .await
                .map_err(|e| format!("Failed refreshing Spotify token: {e}"))?;
            token = bearer_token(spotify).await?;
            continue;
        }
        let body = resp
            .text()
            .await
            .map_err(|e| format!("Spotify response read failed: {e}"))?;
        if status.is_success() {
            let parsed = serde_json::from_str(&body)
                .map_err(|e| format!("Invalid JSON from Spotify ({url}): {e}"))?;
            return Ok((status, parsed));
        }
        return Err(extract_api_error(status, &body).await);
    }
    Err("Spotify authentication failed — reconnect in CONFIG → SPOTIFY".to_string())
}

async fn spotify_put_json(
    http: &reqwest::Client,
    spotify: &AuthCodePkceSpotify,
    url: &str,
    body: &Value,
) -> Result<(), String> {
    let mut token = bearer_token(spotify).await?;
    for attempt in 0..2 {
        let resp = http
            .put(url)
            .bearer_auth(&token)
            .json(body)
            .send()
            .await
            .map_err(|e| format!("Spotify playback request failed: {e}"))?;
        let status = resp.status();
        if status == reqwest::StatusCode::UNAUTHORIZED && attempt == 0 {
            spotify
                .refresh_token()
                .await
                .map_err(|e| format!("Failed refreshing Spotify token: {e}"))?;
            token = bearer_token(spotify).await?;
            continue;
        }
        if status.is_success() {
            return Ok(());
        }
        let text = resp.text().await.unwrap_or_default();
        return Err(extract_api_error(status, &text).await);
    }
    Err("Spotify authentication failed — reconnect in CONFIG → SPOTIFY".to_string())
}

fn is_no_active_device_error(raw: &str) -> bool {
    raw.contains("NO_ACTIVE_DEVICE")
        || raw.contains("No active device")
        || raw.contains("status code 404")
        || raw.contains("HTTP 404")
        || raw.contains("404 Not Found")
}

/// Fetches available non-restricted Spotify Connect playback devices.
pub async fn fetch_devices(
    http: &reqwest::Client,
    spotify: &AuthCodePkceSpotify,
) -> Result<Vec<SpotifyDevice>, String> {
    let (_, val) = spotify_get_json(
        http,
        spotify,
        "https://api.spotify.com/v1/me/player/devices",
    )
    .await?;
    let Some(devices) = val.get("devices").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };

    Ok(devices
        .iter()
        .filter_map(|d| {
            if d.get("is_restricted")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                return None;
            }
            let id = d.get("id").and_then(Value::as_str)?.to_string();
            let name = d
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Spotify Device")
                .to_string();
            let device_type = d
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("Device")
                .to_string();
            let is_active = d.get("is_active").and_then(Value::as_bool).unwrap_or(false);
            Some(SpotifyDevice {
                id,
                name,
                device_type,
                is_active,
            })
        })
        .collect())
}

/// Selects the best Spotify Connect device, prioritizing explicit choice, then `"AmpBear"` /
/// `"spotifyd"`, then active device, then `Computer`, then the first available device.
pub fn select_preferred_device(
    devices: &[SpotifyDevice],
    preferred: Option<&str>,
) -> Option<String> {
    if let Some(pref) = preferred
        && devices.iter().any(|d| d.id == pref)
    {
        return Some(pref.to_string());
    }
    devices
        .iter()
        .find(|d| d.name.eq_ignore_ascii_case("AmpBear"))
        .or_else(|| {
            devices
                .iter()
                .find(|d| d.name.eq_ignore_ascii_case("spotifyd"))
        })
        .or_else(|| devices.iter().find(|d| d.is_active))
        .or_else(|| devices.iter().find(|d| d.device_type == "Computer"))
        .or_else(|| devices.first())
        .map(|d| d.id.clone())
}

async fn resolve_device_id(
    http: &reqwest::Client,
    spotify: &AuthCodePkceSpotify,
    preferred: Option<&str>,
) -> Option<String> {
    let devices = fetch_devices(http, spotify).await.ok()?;
    select_preferred_device(&devices, preferred)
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
        return Err("Enter your Spotify Client ID in CONFIG → SPOTIFY first".to_string());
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

#[allow(dead_code)]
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
            album: "Podcast".to_string(),
            duration_ms: ep.duration.num_milliseconds().max(0) as u64,
            bitrate_kbps: 320,
            sample_rate_hz: 44_100,
            channels: 2,
            source: TrackSource::Spotify(ep.id.id().to_string()),
            art_key: ep.images.first().map(|img| img.url.clone()),
            external_url: ep.external_urls.get("spotify").cloned(),
            artist_id: None,
        },
        _ => return Ok(None),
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
    http: &reqwest::Client,
    spotify: &AuthCodePkceSpotify,
) -> Result<Vec<PlaylistSummary>, String> {
    let (_, val) = spotify_get_json(
        http,
        spotify,
        "https://api.spotify.com/v1/me/playlists?limit=50",
    )
    .await?;
    Ok(parse_playlists_json(&val))
}

pub async fn fetch_playlist_tracks(
    http: &reqwest::Client,
    spotify: &AuthCodePkceSpotify,
    playlist_id: &str,
) -> Result<Vec<TrackMetadata>, String> {
    let items_url = format!("https://api.spotify.com/v1/playlists/{playlist_id}/items?limit=100");
    match spotify_get_json(http, spotify, &items_url).await {
        Ok((_, val)) => Ok(parse_playlist_items_json(&val)),
        Err(err) if err.contains("404") || err.contains("Not found") => {
            let legacy_url =
                format!("https://api.spotify.com/v1/playlists/{playlist_id}/tracks?limit=100");
            let (_, val) = spotify_get_json(http, spotify, &legacy_url).await?;
            Ok(parse_playlist_items_json(&val))
        }
        Err(err) => Err(err),
    }
}

/// Builds a Daily Mix-style feed from top, saved, and recently played tracks.
pub async fn fetch_daily_mixes(
    http: &reqwest::Client,
    spotify: &AuthCodePkceSpotify,
) -> Result<Vec<TrackMetadata>, String> {
    let mut seen = HashSet::new();
    let mut tracks = Vec::new();
    let mut any_ok = false;
    let mut last_err = None;

    for url in [
        "https://api.spotify.com/v1/me/top/tracks?limit=25",
        "https://api.spotify.com/v1/me/tracks?limit=25",
        "https://api.spotify.com/v1/me/player/recently-played?limit=25",
    ] {
        match spotify_get_json(http, spotify, url).await {
            Ok((_, val)) => {
                any_ok = true;
                for meta in parse_tracks_page_json(&val) {
                    if let TrackSource::Spotify(ref id) = meta.source
                        && seen.insert(id.clone())
                    {
                        tracks.push(meta);
                    }
                }
            }
            Err(e) => last_err = Some(e),
        }
    }

    if !any_ok && let Some(err) = last_err {
        return Err(err);
    }

    Ok(tracks)
}

/// Builds a track/artist radio queue using the artist's top tracks or user top/recent tracks.
pub async fn fetch_radio_tracks(
    http: &reqwest::Client,
    spotify: &AuthCodePkceSpotify,
    artist_id: Option<&str>,
) -> Result<Vec<TrackMetadata>, String> {
    if let Some(raw_aid) = artist_id {
        let url = format!("https://api.spotify.com/v1/artists/{raw_aid}/top-tracks");
        if let Ok((_, val)) = spotify_get_json(http, spotify, &url).await
            && let Some(arr) = val.get("tracks").and_then(Value::as_array)
        {
            let tracks: Vec<TrackMetadata> = arr.iter().filter_map(parse_track_object).collect();
            if !tracks.is_empty() {
                return Ok(tracks);
            }
        }
    }

    fetch_daily_mixes(http, spotify).await
}

pub async fn play_track(
    http: &reqwest::Client,
    spotify: &AuthCodePkceSpotify,
    track_id: &str,
    context_playlist_id: Option<&str>,
    preferred_device_id: Option<&str>,
) -> Result<(), String> {
    let body = if let Some(pid) = context_playlist_id {
        json!({
            "context_uri": format!("spotify:playlist:{pid}"),
            "offset": { "uri": format!("spotify:track:{track_id}") }
        })
    } else {
        json!({ "uris": [format!("spotify:track:{track_id}")] })
    };

    let effective_device = if let Some(dev) = preferred_device_id {
        Some(dev.to_string())
    } else {
        resolve_device_id(http, spotify, None).await
    };
    let url = if let Some(ref dev) = effective_device {
        format!("https://api.spotify.com/v1/me/player/play?device_id={dev}")
    } else {
        "https://api.spotify.com/v1/me/player/play".to_string()
    };

    match spotify_put_json(http, spotify, &url, &body).await {
        Ok(()) => Ok(()),
        Err(err)
            if is_no_active_device_error(&err) || err.contains("No Spotify Connect device") =>
        {
            if let Some(dev_id) =
                resolve_device_id(http, spotify, effective_device.as_deref()).await
            {
                let retry_url =
                    format!("https://api.spotify.com/v1/me/player/play?device_id={dev_id}");
                spotify_put_json(http, spotify, &retry_url, &body).await
            } else {
                Err(
                    "No Spotify Connect device active — install/start the AmpBear receiver in CONFIG → SPOTIFY or open Spotify"
                        .to_string(),
                )
            }
        }
        Err(err) => Err(err),
    }
}

pub async fn play_playlist(
    http: &reqwest::Client,
    spotify: &AuthCodePkceSpotify,
    playlist_id: &str,
    preferred_device_id: Option<&str>,
) -> Result<(), String> {
    let body = json!({ "context_uri": format!("spotify:playlist:{playlist_id}") });
    let effective_device = if let Some(dev) = preferred_device_id {
        Some(dev.to_string())
    } else {
        resolve_device_id(http, spotify, None).await
    };
    let url = if let Some(ref dev) = effective_device {
        format!("https://api.spotify.com/v1/me/player/play?device_id={dev}")
    } else {
        "https://api.spotify.com/v1/me/player/play".to_string()
    };

    match spotify_put_json(http, spotify, &url, &body).await {
        Ok(()) => Ok(()),
        Err(err)
            if is_no_active_device_error(&err) || err.contains("No Spotify Connect device") =>
        {
            if let Some(dev_id) =
                resolve_device_id(http, spotify, effective_device.as_deref()).await
            {
                let retry_url =
                    format!("https://api.spotify.com/v1/me/player/play?device_id={dev_id}");
                spotify_put_json(http, spotify, &retry_url, &body).await
            } else {
                Err(
                    "No Spotify Connect device active — install/start the AmpBear receiver in CONFIG → SPOTIFY or open Spotify"
                        .to_string(),
                )
            }
        }
        Err(err) => Err(err),
    }
}

pub async fn set_track_liked(
    spotify: &AuthCodePkceSpotify,
    track_id: &str,
    liked: bool,
) -> Result<(), String> {
    let tid = TrackId::from_id_or_uri(track_id).map_err(|e| format!("Invalid track ID: {e}"))?;
    let lid = LibraryId::Track(tid);
    if liked {
        spotify
            .library_add([lid])
            .await
            .map_err(|e| format_spotify_error(&e.to_string()))
    } else {
        spotify
            .library_remove([lid])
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

pub async fn play(
    http: &reqwest::Client,
    spotify: &AuthCodePkceSpotify,
    preferred_device_id: Option<&str>,
) -> Result<(), String> {
    match spotify.resume_playback(preferred_device_id, None).await {
        Ok(()) => Ok(()),
        Err(err) => {
            let formatted = format_spotify_error(&err.to_string());
            if is_no_active_device_error(&err.to_string())
                || formatted.contains("No Spotify Connect device")
            {
                if let Some(dev_id) = resolve_device_id(http, spotify, preferred_device_id).await {
                    return spotify
                        .resume_playback(Some(&dev_id), None)
                        .await
                        .map_err(|e| format_spotify_error(&e.to_string()));
                }
                return Err(
                    "No Spotify Connect device active — open Spotify on your PC, phone, or web player and try again"
                        .to_string(),
                );
            }
            Err(formatted)
        }
    }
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
    if raw.contains("Insufficient client scope") {
        "Spotify permissions need updating — click DISCONNECT then CONNECT SPOTIFY in CONFIG"
            .to_string()
    } else if is_no_active_device_error(raw) {
        "No Spotify Connect device active — open Spotify on your PC, phone, or web player and try again"
            .to_string()
    } else if raw.contains("PREMIUM_REQUIRED") || raw.contains("403") {
        "Spotify Premium or updated app permissions required (check CONFIG → SPOTIFY)".to_string()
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

    #[test]
    fn parses_2026_playlists_with_items_total_and_null_entries() {
        let payload = json!({
            "items": [
                null,
                {
                    "id": "pl_2026",
                    "name": "Late Night Synth",
                    "owner": { "display_name": "Aureus" },
                    "items": { "total": 42 },
                    "images": null,
                    "external_urls": { "spotify": "https://open.spotify.com/playlist/pl_2026" }
                },
                {
                    "id": "pl_legacy",
                    "name": "Classic Mix",
                    "owner": { "id": "user1" },
                    "tracks": { "total": 12 },
                    "images": [{ "url": "https://i.scdn.co/image/abc" }]
                }
            ]
        });

        let parsed = parse_playlists_json(&payload);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].id, "pl_2026");
        assert_eq!(parsed[0].track_count, 42);
        assert_eq!(parsed[0].image_url, None);
        assert_eq!(parsed[1].id, "pl_legacy");
        assert_eq!(parsed[1].track_count, 12);
        assert_eq!(parsed[1].owner, "user1");
    }

    #[test]
    fn parses_playlist_items_with_both_item_and_track_keys() {
        let payload = json!({
            "items": [
                null,
                {
                    "item": {
                        "id": "tr_1",
                        "name": "Modern Track",
                        "duration_ms": 180000,
                        "artists": [{ "id": "ar_1", "name": "Bear" }],
                        "album": { "name": "Deck", "images": [] }
                    }
                },
                {
                    "track": {
                        "id": "tr_2",
                        "name": "Legacy Track",
                        "duration_ms": 210000,
                        "artists": [{ "id": "ar_2", "name": "Llama" }],
                        "album": { "name": "Intro", "images": [{ "url": "https://img/2" }] }
                    }
                }
            ]
        });

        let tracks = parse_playlist_items_json(&payload);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].title, "Modern Track");
        assert_eq!(tracks[0].artist, "Bear");
        assert_eq!(tracks[1].title, "Legacy Track");
        assert_eq!(tracks[1].art_key.as_deref(), Some("https://img/2"));
    }

    #[test]
    fn prefers_ampbear_receiver_then_spotifyd_then_active() {
        let mk = |id: &str, name: &str, dtype: &str, active: bool| SpotifyDevice {
            id: id.to_string(),
            name: name.to_string(),
            device_type: dtype.to_string(),
            is_active: active,
        };

        let list = vec![
            mk("phone", "Phone", "Smartphone", true),
            mk("sp", "spotifyd", "Computer", false),
            mk("ab", "AmpBear", "Computer", false),
        ];

        assert_eq!(
            select_preferred_device(&list, Some("phone")).as_deref(),
            Some("phone")
        );
        assert_eq!(select_preferred_device(&list, None).as_deref(), Some("ab"));

        let no_ampbear = vec![
            mk("phone", "Phone", "Smartphone", true),
            mk("sp", "spotifyd", "Computer", false),
        ];
        assert_eq!(
            select_preferred_device(&no_ampbear, None).as_deref(),
            Some("sp")
        );
    }
}
