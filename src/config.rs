use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Maximum crossfade duration in milliseconds (12 seconds).
pub const MAX_CROSSFADE_MS: u32 = 12_000;

/// Persistent application settings stored in `settings.toml`.
///
/// Spotify OAuth tokens are never stored here; they live separately in `spotify.token.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppSettings {
    pub bitrate_kbps: u32,
    pub crossfade_ms: u32,
    pub gapless_playback: bool,
    pub audio_output_device: Option<String>,
    pub local_folders: Vec<PathBuf>,
    pub canvas_enabled: bool,
    pub volume: f32,
    pub balance: f32,
    pub docked_fallback: bool,
    pub spotify_client_id: Option<String>,
    pub auto_start_receiver: bool,
    pub receiver_backend: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            bitrate_kbps: 320,
            crossfade_ms: 0,
            gapless_playback: true,
            audio_output_device: None,
            local_folders: Vec::new(),
            canvas_enabled: false,
            volume: 0.75,
            balance: 0.0,
            docked_fallback: true,
            spotify_client_id: None,
            auto_start_receiver: true,
            receiver_backend: None,
        }
    }
}

impl AppSettings {
    /// Clamps numeric fields to safe bounds and trims empty Spotify Client ID strings.
    pub fn sanitize(&mut self) {
        self.crossfade_ms = self.crossfade_ms.min(MAX_CROSSFADE_MS);
        self.volume = if self.volume.is_finite() {
            self.volume.clamp(0.0, 1.0)
        } else {
            0.75
        };
        self.balance = if self.balance.is_finite() {
            self.balance.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self.spotify_client_id = self
            .spotify_client_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        self.receiver_backend = self
            .receiver_backend
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty() && s != "auto");
    }

    /// Resolves the Spotify PKCE public Client ID from config or environment variables.
    pub fn resolve_spotify_client_id(&self) -> Option<String> {
        self.spotify_client_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .or_else(|| env_non_empty("SPOTIFY_CLIENT_ID"))
            .or_else(|| env_non_empty("RSPOTIFY_CLIENT_ID"))
    }
}

/// Returns true when running inside a Wayland session.
pub fn detect_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
}

fn env_non_empty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("could not resolve platform configuration directory for AmpBear")]
    MissingConfigDir,
    #[error("failed to perform config I/O at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse settings TOML at {path}: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
    #[error("failed to serialize settings TOML: {0}")]
    Serialize(#[from] toml::ser::Error),
}

/// Resolves `<config_dir>/settings.toml` via `directories::ProjectDirs`.
pub fn settings_path() -> Result<PathBuf, ConfigError> {
    let dirs =
        ProjectDirs::from("com", "Aureustaur", "AmpBear").ok_or(ConfigError::MissingConfigDir)?;
    Ok(dirs.config_dir().join("settings.toml"))
}

/// Resolves `<config_dir>/spotify.token.json` via `directories::ProjectDirs`.
pub fn token_cache_path() -> Result<PathBuf, ConfigError> {
    let dirs =
        ProjectDirs::from("com", "Aureustaur", "AmpBear").ok_or(ConfigError::MissingConfigDir)?;
    Ok(dirs.config_dir().join("spotify.token.json"))
}

/// Loads and sanitizes settings from `path`, returning defaults when the file does not exist.
pub fn load_from_path(path: &Path) -> Result<AppSettings, ConfigError> {
    if !path.exists() {
        return Ok(AppSettings::default());
    }

    let raw = fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut settings: AppSettings = toml::from_str(&raw).map_err(|source| ConfigError::Parse {
        path: path.to_path_buf(),
        source,
    })?;
    settings.sanitize();
    Ok(settings)
}

/// Atomically persists settings to `path` via write-to-temp + fsync + rename.
pub fn save_to_path(settings: &AppSettings, path: &Path) -> Result<(), ConfigError> {
    let mut sanitized = settings.clone();
    sanitized.sanitize();

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|source| ConfigError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }

    let payload = toml::to_string_pretty(&sanitized)?;
    let tmp_path = temp_path_for(path);

    let mut file = File::create(&tmp_path).map_err(|source| ConfigError::Io {
        path: tmp_path.clone(),
        source,
    })?;
    file.write_all(payload.as_bytes())
        .map_err(|source| ConfigError::Io {
            path: tmp_path.clone(),
            source,
        })?;
    file.sync_all().map_err(|source| ConfigError::Io {
        path: tmp_path.clone(),
        source,
    })?;
    drop(file);

    fs::rename(&tmp_path, path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;

    Ok(())
}

/// Convenience loader using the platform configuration path.
pub fn load() -> Result<AppSettings, ConfigError> {
    let path = settings_path()?;
    load_from_path(&path)
}

/// Convenience atomic saver using the platform configuration path.
pub fn save(settings: &AppSettings) -> Result<(), ConfigError> {
    let path = settings_path()?;
    save_to_path(settings, &path)
}

fn temp_path_for(path: &Path) -> PathBuf {
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".tmp");
    PathBuf::from(tmp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_test_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("ampbear_cfg_{label}_{nanos}"))
    }

    #[test]
    fn defaults_and_sanitize_clamp_bounds() {
        let mut settings = AppSettings {
            crossfade_ms: 99_999,
            volume: 2.5,
            balance: -3.0,
            spotify_client_id: Some("   ".to_string()),
            ..AppSettings::default()
        };
        settings.sanitize();

        assert_eq!(settings.crossfade_ms, MAX_CROSSFADE_MS);
        assert_eq!(settings.volume, 1.0);
        assert_eq!(settings.balance, -1.0);
        assert_eq!(settings.spotify_client_id, None);
    }

    #[test]
    fn resolve_spotify_client_id_prefers_trimmed_config() {
        let settings = AppSettings {
            spotify_client_id: Some("  abc123client  ".to_string()),
            ..AppSettings::default()
        };
        assert_eq!(
            settings.resolve_spotify_client_id(),
            Some("abc123client".to_string())
        );
    }

    #[test]
    fn token_cache_path_uses_expected_filename() {
        let path = token_cache_path().expect("platform config dir");
        assert_eq!(
            path.file_name().and_then(|s| s.to_str()),
            Some("spotify.token.json")
        );
    }

    #[test]
    fn missing_file_returns_defaults() {
        let dir = unique_test_dir("missing");
        let path = dir.join("settings.toml");
        let loaded = load_from_path(&path).expect("defaults on missing file");
        assert_eq!(loaded, AppSettings::default());
    }

    #[test]
    fn atomic_save_and_load_round_trip() {
        let dir = unique_test_dir("roundtrip");
        let path = dir.join("nested").join("settings.toml");
        let tmp = temp_path_for(&path);

        let expected = AppSettings {
            bitrate_kbps: 256,
            crossfade_ms: 4_500,
            gapless_playback: false,
            audio_output_device: Some("default".to_string()),
            local_folders: vec![PathBuf::from("/music")],
            canvas_enabled: true,
            volume: 0.42,
            balance: -0.25,
            docked_fallback: true,
            spotify_client_id: Some("client-id-123".to_string()),
            auto_start_receiver: false,
            receiver_backend: Some("pulseaudio".to_string()),
        };

        save_to_path(&expected, &path).expect("save settings");
        assert!(path.exists());
        assert!(!tmp.exists(), "temporary file must be renamed away");

        let loaded = load_from_path(&path).expect("load saved settings");
        assert_eq!(loaded, expected);

        let _ = fs::remove_dir_all(&dir);
    }
}
