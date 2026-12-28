use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use directories::ProjectDirs;

use crate::config::ConfigError;
use crate::state::ReceiverStatus;

/// Spotify Connect device name announced by the local companion receiver daemon.
pub const RECEIVER_DEVICE_NAME: &str = "AmpBear";
/// Local OAuth loopback port used by `librespot` 0.8+.
pub const RECEIVER_OAUTH_PORT: u16 = 5588;

/// Event emitted from the managed receiver log watcher threads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReceiverUpdate {
    Status(ReceiverStatus),
    LogError(String),
}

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

/// Resolves `<cache_dir>/receiver/librespot.log` for receiver diagnostics.
pub fn receiver_log_path() -> Result<PathBuf, ConfigError> {
    Ok(receiver_cache_dir()?.join("librespot.log"))
}

/// Resolves `<cache_dir>/receiver/librespot.pid` for orphan cleanup.
pub fn receiver_pid_path() -> Result<PathBuf, ConfigError> {
    Ok(receiver_cache_dir()?.join("librespot.pid"))
}

/// Returns `true` when `librespot` already has saved OAuth credentials in the receiver cache.
pub fn has_cached_credentials() -> bool {
    receiver_cache_dir()
        .map(|d| d.join("credentials.json").exists())
        .unwrap_or(false)
}

/// Returns `true` when a PulseAudio or PipeWire-Pulse server is reachable.
pub fn pulseaudio_available() -> bool {
    if std::env::var("PULSE_SERVER")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
    {
        return true;
    }
    if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR") {
        let trimmed = runtime_dir.trim();
        if !trimmed.is_empty() && Path::new(trimmed).join("pulse").join("native").exists() {
            return true;
        }
    }
    false
}

/// Queries `<bin> --backend ?` and returns the list of compiled-in backend names.
pub fn supported_backends(bin: &Path) -> Vec<String> {
    let Ok(out) = Command::new(bin).args(["--backend", "?"]).output() else {
        return Vec::new();
    };
    let mut backends = Vec::new();
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    for line in combined.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("- ") {
            let name = rest
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            if !name.is_empty() && !backends.contains(&name) {
                backends.push(name);
            }
        }
    }
    backends
}

/// Selects the optimal `librespot` audio backend.
pub fn resolve_librespot_backend(
    preferred: Option<&str>,
    supported: &[String],
    has_pulse: bool,
) -> Option<String> {
    if let Some(pref) = preferred {
        let normalized = pref.trim().to_ascii_lowercase();
        if !normalized.is_empty() && normalized != "auto" {
            return Some(normalized);
        }
    }
    if has_pulse && supported.iter().any(|b| b == "pulseaudio") {
        Some("pulseaudio".to_string())
    } else if supported.iter().any(|b| b == "rodio") {
        Some("rodio".to_string())
    } else {
        None
    }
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
pub fn build_librespot_args(
    bitrate_kbps: u32,
    cache_dir: &Path,
    backend: Option<&str>,
    initial_volume_pct: u8,
) -> Vec<String> {
    let mut args = vec![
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
    ];
    if let Some(b) = backend {
        let trimmed = b.trim();
        if !trimmed.is_empty() {
            args.push("--backend".to_string());
            args.push(trimmed.to_string());
        }
    }
    args.push("--initial-volume".to_string());
    args.push(initial_volume_pct.clamp(10, 100).to_string());
    args.push("--volume-ctrl".to_string());
    args.push("cubic".to_string());
    args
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

/// Classifies actionable error lines emitted by `librespot` / `spotifyd`.
pub fn classify_log_error(line: &str) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    if lower.contains("audio key") || lower.contains("unable to load key") {
        return Some(
            "Spotify blocked librespot audio decryption key — check librespot.log or select the official Spotify app in Connect Device"
                .to_string(),
        );
    }
    if lower.contains("address already in use") {
        return Some(
            "Receiver OAuth port 5588 already in use — stop other librespot processes and retry"
                .to_string(),
        );
    }
    if line.contains("ERROR ")
        || lower.contains("unable to read audio file")
        || lower.contains("unable to open")
        || lower.contains("symphonia decoder error")
        || lower.contains("sink error")
        || lower.contains("authentication failed")
    {
        let detail = strip_log_prefix(line);
        return Some(format!("Receiver error: {detail}"));
    }
    None
}

fn strip_log_prefix(line: &str) -> &str {
    let trimmed = line.trim();
    if trimmed.starts_with('[')
        && let Some(idx) = trimmed.find(']')
    {
        let after = trimmed[idx + 1..].trim();
        if !after.is_empty() {
            return after;
        }
    }
    trimmed
}

fn line_indicates_ready(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("authenticated as")
        || lower.contains("spirc")
        || lower.contains("country:")
        || lower.contains("connected to spotify")
}

#[cfg(unix)]
fn cleanup_stale_receiver(cache_dir: &Path) {
    let pid_path = cache_dir.join("librespot.pid");
    let Ok(raw) = fs::read_to_string(&pid_path) else {
        return;
    };
    if let Ok(pid) = raw.trim().parse::<u32>() {
        let cmdline_path = format!("/proc/{pid}/cmdline");
        if let Ok(bytes) = fs::read(&cmdline_path) {
            let cmdline = String::from_utf8_lossy(&bytes);
            if cmdline.contains("librespot") && cmdline.contains(RECEIVER_DEVICE_NAME) {
                let _ = Command::new("kill")
                    .args(["-TERM", &pid.to_string()])
                    .status();
                let mut waited = 0_u32;
                while waited < 200 && Path::new(&cmdline_path).exists() {
                    thread::sleep(std::time::Duration::from_millis(20));
                    waited += 20;
                }
            }
        }
    }
    let _ = fs::remove_file(&pid_path);
}

#[cfg(not(unix))]
fn cleanup_stale_receiver(cache_dir: &Path) {
    let _ = fs::remove_file(cache_dir.join("librespot.pid"));
}

fn remove_pid_file() {
    if let Ok(pid_path) = receiver_pid_path() {
        let _ = fs::remove_file(pid_path);
    }
}

/// Manages a companion headless `librespot` or `spotifyd` child process cleanly.
pub struct ReceiverManager {
    child: Option<Child>,
    binary_name: String,
    active_backend: Option<String>,
    active_pid: Arc<Mutex<Option<u32>>>,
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
            active_backend: None,
            active_pid: Arc::new(Mutex::new(None)),
        }
    }

    /// Returns a shared handle holding the currently running receiver PID, if any.
    pub fn pid_handle(&self) -> Arc<Mutex<Option<u32>>> {
        Arc::clone(&self.active_pid)
    }

    fn display_name(&self) -> String {
        match &self.active_backend {
            Some(b) => format!("{}/{b}", self.binary_name),
            None => self.binary_name.clone(),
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
                self.active_backend = None;
                if let Ok(mut pid) = self.active_pid.lock() {
                    *pid = None;
                }
                remove_pid_file();
                false
            }
        }
    }

    /// Checks whether a previously running child exited unexpectedly.
    pub fn check_unexpected_exit(&mut self) -> Option<String> {
        let child = self.child.as_mut()?;
        match child.try_wait() {
            Ok(Some(status)) => {
                let name = self.display_name();
                self.child = None;
                self.binary_name.clear();
                self.active_backend = None;
                if let Ok(mut pid) = self.active_pid.lock() {
                    *pid = None;
                }
                remove_pid_file();
                Some(format!("{name} exited ({status}) — check librespot.log"))
            }
            Ok(None) => None,
            Err(err) => {
                let name = self.display_name();
                self.child = None;
                self.binary_name.clear();
                self.active_backend = None;
                if let Ok(mut pid) = self.active_pid.lock() {
                    *pid = None;
                }
                remove_pid_file();
                Some(format!(
                    "{name} status check failed ({err}) — check librespot.log"
                ))
            }
        }
    }

    /// Probes whether the managed receiver is running, stopped (installed), or missing.
    pub fn probe_initial_status(&mut self) -> ReceiverStatus {
        if self.is_child_alive() {
            return ReceiverStatus::Running {
                binary: self.display_name(),
            };
        }
        if detect_binary().is_some() {
            ReceiverStatus::Stopped
        } else {
            ReceiverStatus::NotInstalled
        }
    }

    /// Starts the companion receiver daemon and streams status/error updates via `on_update`.
    pub fn start<F>(
        &mut self,
        bitrate_kbps: u32,
        preferred_backend: Option<&str>,
        initial_volume_pct: u8,
        on_update: F,
    ) -> ReceiverStatus
    where
        F: Fn(ReceiverUpdate) + Send + Sync + 'static,
    {
        if self.is_child_alive() {
            self.stop();
        }

        let Some(bin) = detect_binary() else {
            return ReceiverStatus::NotInstalled;
        };

        let cache_dir = match receiver_cache_dir() {
            Ok(d) => d,
            Err(e) => return ReceiverStatus::Error(e.to_string()),
        };
        if let Err(e) = fs::create_dir_all(&cache_dir) {
            return ReceiverStatus::Error(format!("Failed creating receiver cache dir: {e}"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&cache_dir, fs::Permissions::from_mode(0o700));
        }

        cleanup_stale_receiver(&cache_dir);

        let log_path = cache_dir.join("librespot.log");
        let log_file = File::create(&log_path).ok().inspect(|f| {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = f.set_permissions(fs::Permissions::from_mode(0o600));
            }
        });
        let log_handle = Arc::new(Mutex::new(log_file));

        let bin_name = bin.name().to_string();
        let mut cmd = Command::new(bin.path());
        let resolved_backend = match &bin {
            ReceiverBinary::Librespot(path) => {
                let supported = supported_backends(path);
                let backend = resolve_librespot_backend(
                    preferred_backend,
                    &supported,
                    pulseaudio_available(),
                );
                cmd.args(build_librespot_args(
                    bitrate_kbps,
                    &cache_dir,
                    backend.as_deref(),
                    initial_volume_pct,
                ));
                backend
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
                None
            }
        };
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

        let display_name = match &resolved_backend {
            Some(b) => format!("{bin_name}/{b}"),
            None => bin_name.clone(),
        };

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => return ReceiverStatus::Error(format!("Failed launching {bin_name}: {e}")),
        };

        let pid = child.id();
        if let Ok(mut slot) = self.active_pid.lock() {
            *slot = Some(pid);
        }
        let _ = fs::write(cache_dir.join("librespot.pid"), pid.to_string());

        let callback = Arc::new(on_update);
        if let Some(stderr) = child.stderr.take() {
            spawn_log_watcher(
                stderr,
                display_name.clone(),
                Arc::clone(&log_handle),
                Arc::clone(&callback),
            );
        }
        if let Some(stdout) = child.stdout.take() {
            spawn_log_watcher(stdout, display_name, log_handle, callback);
        }

        self.binary_name = bin_name;
        self.active_backend = resolved_backend;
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
        self.active_backend = None;
        if let Ok(mut pid) = self.active_pid.lock() {
            *pid = None;
        }
        remove_pid_file();
    }
}

impl Drop for ReceiverManager {
    fn drop(&mut self) {
        self.stop();
    }
}

fn spawn_log_watcher<R, F>(
    reader: R,
    display_name: String,
    log_handle: Arc<Mutex<Option<File>>>,
    on_update: Arc<F>,
) where
    R: std::io::Read + Send + 'static,
    F: Fn(ReceiverUpdate) + Send + Sync + 'static,
{
    let _ = thread::Builder::new()
        .name("ampbear-receiver-log".to_string())
        .spawn(move || {
            let buf = BufReader::new(reader);
            let mut opened_url = false;
            let mut marked_ready = false;
            let mut last_error: Option<String> = None;

            for line in buf.lines().map_while(Result::ok) {
                if let Ok(mut guard) = log_handle.lock()
                    && let Some(ref mut file) = *guard
                {
                    let _ = writeln!(file, "{line}");
                    let _ = file.flush();
                }

                if !opened_url && let Some(url) = extract_oauth_url(&line) {
                    opened_url = true;
                    let _ = open::that(&url);
                    on_update(ReceiverUpdate::Status(ReceiverStatus::NeedsAuth {
                        auth_url: Some(url),
                    }));
                } else if !marked_ready && line_indicates_ready(&line) {
                    marked_ready = true;
                    on_update(ReceiverUpdate::Status(ReceiverStatus::Running {
                        binary: display_name.clone(),
                    }));
                } else if let Some(err_msg) = classify_log_error(&line)
                    && last_error.as_deref() != Some(err_msg.as_str())
                {
                    last_error = Some(err_msg.clone());
                    on_update(ReceiverUpdate::LogError(err_msg));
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
    fn resolves_preferred_and_auto_librespot_backends() {
        let supported = vec![
            "rodio".to_string(),
            "alsa".to_string(),
            "pulseaudio".to_string(),
        ];
        assert_eq!(
            resolve_librespot_backend(None, &supported, true).as_deref(),
            Some("pulseaudio")
        );
        assert_eq!(
            resolve_librespot_backend(None, &supported, false).as_deref(),
            Some("rodio")
        );
        assert_eq!(
            resolve_librespot_backend(Some("alsa"), &supported, true).as_deref(),
            Some("alsa")
        );
        assert_eq!(
            resolve_librespot_backend(Some("auto"), &supported, true).as_deref(),
            Some("pulseaudio")
        );
    }

    #[test]
    fn builds_librespot_args_without_audio_cache_and_with_backend() {
        let args = build_librespot_args(320, Path::new("/tmp/ampbear_rx"), Some("pulseaudio"), 85);
        assert!(args.contains(&"AmpBear".to_string()));
        assert!(args.contains(&"--disable-audio-cache".to_string()));
        assert!(args.contains(&"--enable-oauth".to_string()));
        assert!(args.contains(&"5588".to_string()));
        assert!(args.contains(&"/tmp/ampbear_rx".to_string()));
        assert!(args.contains(&"--backend".to_string()));
        assert!(args.contains(&"pulseaudio".to_string()));
        assert!(args.contains(&"--initial-volume".to_string()));
        assert!(args.contains(&"85".to_string()));
        assert!(args.contains(&"--volume-ctrl".to_string()));
        assert!(args.contains(&"cubic".to_string()));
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

    #[test]
    fn classifies_receiver_log_errors() {
        let audio_key = classify_log_error(
            "[2026-12-28T07:01:00Z ERROR librespot_core::audio_key] error audio key 0 1",
        );
        assert!(audio_key.unwrap().contains("audio decryption key"));

        let port_busy = classify_log_error("Failed to bind server: Address already in use");
        assert!(port_busy.unwrap().contains("5588"));

        let generic = classify_log_error(
            "[2026-12-28T07:01:00Z ERROR librespot_playback::player] Symphonia Decoder Error: end of stream",
        );
        assert!(generic.unwrap().starts_with("Receiver error:"));

        assert_eq!(
            classify_log_error("[2026-12-28T07:01:00Z INFO librespot] librespot 0.8.0"),
            None
        );
    }
}
