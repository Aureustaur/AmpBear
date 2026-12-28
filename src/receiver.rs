use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::thread;

use directories::ProjectDirs;

use crate::config::ConfigError;
use crate::state::ReceiverStatus;

/// Spotify Connect device name announced by the local companion receiver daemon.
pub const RECEIVER_DEVICE_NAME: &str = "AmpBear";
/// Local OAuth loopback port used by `librespot` 0.8+.
pub const RECEIVER_OAUTH_PORT: u16 = 5588;

/// Supported external headless Spotify Connect receiver binaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReceiverBinary {
    Librespot(PathBuf),
    Spotifyd(PathBuf),
}

impl ReceiverBinary {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Librespot(_) => "librespot",
            Self::Spotifyd(_) => "spotifyd",
        }
    }

    pub fn path(&self) -> &Path {
        match self {
            Self::Librespot(p) | Self::Spotifyd(p) => p,
        }
    }
}

/// Finds `librespot` (preferred) or `spotifyd` on `PATH`.
pub fn detect_binary() -> Option<ReceiverBinary> {
    if let Some(path) = find_on_path("librespot") {
        return Some(ReceiverBinary::Librespot(path));
    }
    if let Some(path) = find_on_path("spotifyd") {
        return Some(ReceiverBinary::Spotifyd(path));
    }
    None
}

fn find_on_path(bin: &str) -> Option<PathBuf> {
    let out = Command::new("which").arg(bin).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(PathBuf::from(text))
    }
}

/// Resolves `<cache_dir>/receiver` for `librespot` OAuth credentials (no audio cached).
pub fn receiver_cache_dir() -> Result<PathBuf, ConfigError> {
    let dirs =
        ProjectDirs::from("com", "Aureustaur", "AmpBear").ok_or(ConfigError::MissingConfigDir)?;
    Ok(dirs.cache_dir().join("receiver"))
}

/// Returns `true` when `librespot` already has saved OAuth credentials in the receiver cache.
pub fn has_cached_credentials() -> bool {
    receiver_cache_dir()
        .map(|d| d.join("credentials.json").exists())
        .unwrap_or(false)
}

/// Maps any bitrate integer to one of Spotify's supported stream tiers (`96`, `160`, `320`).
pub fn normalize_bitrate(kbps: u32) -> &'static str {
    if kbps <= 96 {
        "96"
    } else if kbps <= 160 {
        "160"
    } else {
        "320"
    }
}

/// Builds the CLI arguments for `librespot` 0.8+ with audio caching disabled.
pub fn build_librespot_args(bitrate_kbps: u32, cache_dir: &Path) -> Vec<String> {
    vec![
        "--name".to_string(),
        RECEIVER_DEVICE_NAME.to_string(),
        "--device-type".to_string(),
        "computer".to_string(),
        "--bitrate".to_string(),
        normalize_bitrate(bitrate_kbps).to_string(),
        "--cache".to_string(),
        cache_dir.display().to_string(),
        "--disable-audio-cache".to_string(),
        "--enable-oauth".to_string(),
        "--oauth-port".to_string(),
        RECEIVER_OAUTH_PORT.to_string(),
    ]
}

/// Extracts a Spotify OAuth authorization URL from a `librespot` log line.
pub fn extract_oauth_url(line: &str) -> Option<String> {
    let marker = "https://accounts.spotify.com/authorize";
    let start = line.find(marker)?;
    let rest = &line[start..];
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ')')
        .unwrap_or(rest.len());
    let url = rest[..end].trim_end_matches(['.', ',', ';']);
    if url.len() > marker.len() {
        Some(url.to_string())
    } else {
        None
    }
}

fn line_indicates_ready(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("authenticated as")
        || lower.contains("spirc")
        || lower.contains("country:")
        || lower.contains("connected to spotify")
}

/// Manages a companion headless `librespot` or `spotifyd` child process cleanly.
pub struct ReceiverManager {
    child: Option<Child>,
    binary_name: String,
}

impl Default for ReceiverManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ReceiverManager {
    pub fn new() -> Self {
        Self {
            child: None,
            binary_name: String::new(),
        }
    }

    fn is_child_alive(&mut self) -> bool {
        let Some(child) = self.child.as_mut() else {
            return false;
        };
        match child.try_wait() {
            Ok(None) => true,
            _ => {
                self.child = None;
                false
            }
        }
    }

    /// Probes whether the managed receiver is running, stopped (installed), or missing.
    pub fn probe_initial_status(&mut self) -> ReceiverStatus {
        if self.is_child_alive() {
            return ReceiverStatus::Running {
                binary: self.binary_name.clone(),
            };
        }
        if detect_binary().is_some() {
            ReceiverStatus::Stopped
        } else {
            ReceiverStatus::NotInstalled
        }
    }

    /// Starts the companion receiver daemon and streams OAuth/readiness transitions via `on_status`.
    pub fn start<F>(&mut self, bitrate_kbps: u32, on_status: F) -> ReceiverStatus
    where
        F: Fn(ReceiverStatus) + Send + Sync + 'static,
    {
        if self.is_child_alive() {
            return ReceiverStatus::Running {
                binary: self.binary_name.clone(),
            };
        }

        let Some(bin) = detect_binary() else {
            return ReceiverStatus::NotInstalled;
        };

        let cache_dir = match receiver_cache_dir() {
            Ok(d) => d,
            Err(e) => return ReceiverStatus::Error(e.to_string()),
        };
        if let Err(e) = std::fs::create_dir_all(&cache_dir) {
            return ReceiverStatus::Error(format!("Failed creating receiver cache dir: {e}"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&cache_dir, std::fs::Permissions::from_mode(0o700));
        }

        let bin_name = bin.name().to_string();
        let mut cmd = Command::new(bin.path());
        match bin {
            ReceiverBinary::Librespot(_) => {
                cmd.args(build_librespot_args(bitrate_kbps, &cache_dir));
            }
            ReceiverBinary::Spotifyd(_) => {
                cmd.args([
                    "--no-daemon",
                    "--device-name",
                    RECEIVER_DEVICE_NAME,
                    "--bitrate",
                    normalize_bitrate(bitrate_kbps),
                    "--no-audio-cache",
                ]);
            }
        }
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => return ReceiverStatus::Error(format!("Failed launching {bin_name}: {e}")),
        };

        let callback = Arc::new(on_status);
        if let Some(stderr) = child.stderr.take() {
            spawn_log_watcher(stderr, bin_name.clone(), Arc::clone(&callback));
        }
        if let Some(stdout) = child.stdout.take() {
            spawn_log_watcher(stdout, bin_name.clone(), Arc::clone(&callback));
        }

        self.binary_name = bin_name;
        self.child = Some(child);
        ReceiverStatus::Starting
    }

    /// Terminates the managed receiver child process cleanly.
    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.binary_name.clear();
    }
}

impl Drop for ReceiverManager {
    fn drop(&mut self) {
        self.stop();
    }
}

fn spawn_log_watcher<R, F>(reader: R, binary_name: String, on_status: Arc<F>)
where
    R: std::io::Read + Send + 'static,
    F: Fn(ReceiverStatus) + Send + Sync + 'static,
{
    let _ = thread::Builder::new()
        .name("ampbear-receiver-log".to_string())
        .spawn(move || {
            let buf = BufReader::new(reader);
            let mut opened_url = false;
            let mut marked_ready = false;

            for line in buf.lines().map_while(Result::ok) {
                if !opened_url && let Some(url) = extract_oauth_url(&line) {
                    opened_url = true;
                    let _ = open::that(&url);
                    on_status(ReceiverStatus::NeedsAuth {
                        auth_url: Some(url),
                    });
                } else if !marked_ready && line_indicates_ready(&line) {
                    marked_ready = true;
                    on_status(ReceiverStatus::Running {
                        binary: binary_name.clone(),
                    });
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_bitrate_tiers() {
        assert_eq!(normalize_bitrate(64), "96");
        assert_eq!(normalize_bitrate(96), "96");
        assert_eq!(normalize_bitrate(128), "160");
        assert_eq!(normalize_bitrate(160), "160");
        assert_eq!(normalize_bitrate(320), "320");
    }

    #[test]
    fn builds_librespot_args_without_audio_cache() {
        let args = build_librespot_args(320, Path::new("/tmp/ampbear_rx"));
        assert!(args.contains(&"AmpBear".to_string()));
        assert!(args.contains(&"--disable-audio-cache".to_string()));
        assert!(args.contains(&"--enable-oauth".to_string()));
        assert!(args.contains(&"5588".to_string()));
        assert!(args.contains(&"/tmp/ampbear_rx".to_string()));
    }

    #[test]
    fn extracts_oauth_url_from_log_line() {
        let line = "Browse to: https://accounts.spotify.com/authorize?client_id=abc&response_type=code to sign in";
        assert_eq!(
            extract_oauth_url(line),
            Some("https://accounts.spotify.com/authorize?client_id=abc&response_type=code".into())
        );
        assert_eq!(extract_oauth_url("Starting librespot..."), None);
    }
}
