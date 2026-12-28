use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::{Decoder, OutputStream, Sink, Source};
use walkdir::WalkDir;

use crate::state::{TrackMetadata, TrackSource};

const SUPPORTED_EXTENSIONS: &[&str] = &["flac", "mp3", "ogg", "wav", "m4a", "aac", "opus"];

/// Returns `true` if `path` has a supported local audio extension.
pub fn is_supported_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| SUPPORTED_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Lists available OS audio output devices via `rodio`/`cpal`.
pub fn list_output_devices() -> Vec<String> {
    let host = rodio::cpal::default_host();
    let Ok(devices) = host.output_devices() else {
        return Vec::new();
    };
    devices.filter_map(|d| d.name().ok()).collect()
}

/// Recursively scans `folders` for supported local audio files and extracts metadata tags.
pub fn scan_folders(folders: &[PathBuf]) -> Vec<TrackMetadata> {
    let mut tracks = Vec::new();

    for folder in folders {
        if !folder.exists() {
            continue;
        }
        for entry in WalkDir::new(folder)
            .follow_links(false)
            .into_iter()
            .flatten()
        {
            let path = entry.path();
            if !path.is_file() || !is_supported_audio(path) {
                continue;
            }
            tracks.push(read_track_metadata(path));
        }
    }

    tracks.sort_by(|a, b| {
        a.artist
            .to_lowercase()
            .cmp(&b.artist.to_lowercase())
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    tracks
}

/// Reads metadata tags and audio properties for a single local file.
pub fn read_single_track(path: &Path) -> TrackMetadata {
    read_track_metadata(path)
}

fn read_track_metadata(path: &Path) -> TrackMetadata {
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .to_string();

    let mut title = fallback_title;
    let mut artist = "Unknown Artist".to_string();
    let mut album = String::new();
    let mut duration_ms = 0_u64;
    let mut bitrate_kbps = 0_u32;
    let mut sample_rate_hz = 44_100_u32;
    let mut channels = 2_u8;

    if let Ok(tagged) = Probe::open(path).and_then(|p| p.read()) {
        let props = tagged.properties();
        duration_ms = props.duration().as_millis() as u64;
        if let Some(br) = props.audio_bitrate() {
            bitrate_kbps = br;
        }
        if let Some(sr) = props.sample_rate() {
            sample_rate_hz = sr;
        }
        if let Some(ch) = props.channels() {
            channels = ch.max(1);
        }

        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(t) = tag.title()
                && !t.trim().is_empty()
            {
                title = t.into_owned();
            }
            if let Some(a) = tag.artist()
                && !a.trim().is_empty()
            {
                artist = a.into_owned();
            }
            if let Some(al) = tag.album()
                && !al.trim().is_empty()
            {
                album = al.into_owned();
            }
        }
    }

    TrackMetadata {
        title,
        artist,
        album,
        duration_ms,
        bitrate_kbps,
        sample_rate_hz,
        channels,
        source: TrackSource::Local(path.to_path_buf()),
        art_key: Some(format!("local:{}", path.display())),
        external_url: Some(path.display().to_string()),
        artist_id: None,
    }
}

/// Extracts the first embedded cover art image bytes from a local audio file.
pub fn extract_embedded_cover(path: &Path) -> Option<Vec<u8>> {
    let tagged = Probe::open(path).ok()?.read().ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let pic = tag.pictures().first()?;
    Some(pic.data().to_vec())
}

/// Shared snapshot polled by the async worker for local playback progress & spectrum.
#[derive(Debug, Clone, Default)]
pub struct LocalPlaybackSnapshot {
    pub position_ms: u64,
    pub is_playing: bool,
    pub is_paused: bool,
    pub finished: bool,
    pub spectrum: [f32; 20],
    pub last_error: Option<String>,
}

enum AudioCmd {
    PlayFile {
        path: PathBuf,
        volume: f32,
        device: Option<String>,
    },
    Play,
    Pause,
    Stop,
    Seek(Duration),
    SetVolume(f32),
    SetDevice(Option<String>),
}

/// Dedicated-thread local audio engine backed by `symphonia` decoding + `rodio` output.
pub struct LocalAudioEngine {
    cmd_tx: mpsc::Sender<AudioCmd>,
    snapshot: Arc<Mutex<LocalPlaybackSnapshot>>,
}

impl Default for LocalAudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalAudioEngine {
    pub fn new() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(LocalPlaybackSnapshot::default()));
        let snapshot_bg = Arc::clone(&snapshot);

        let _ = thread::Builder::new()
            .name("ampbear-audio".to_string())
            .spawn(move || audio_thread_loop(cmd_rx, snapshot_bg));

        Self { cmd_tx, snapshot }
    }

    pub fn play_file(&self, path: PathBuf, volume: f32, device: Option<String>) {
        let _ = self.cmd_tx.send(AudioCmd::PlayFile {
            path,
            volume,
            device,
        });
    }

    pub fn play(&self) {
        let _ = self.cmd_tx.send(AudioCmd::Play);
    }

    pub fn pause(&self) {
        let _ = self.cmd_tx.send(AudioCmd::Pause);
    }

    pub fn stop(&self) {
        let _ = self.cmd_tx.send(AudioCmd::Stop);
    }

    pub fn seek_ms(&self, pos_ms: u64) {
        let _ = self
            .cmd_tx
            .send(AudioCmd::Seek(Duration::from_millis(pos_ms)));
    }

    pub fn set_volume(&self, volume: f32) {
        let _ = self
            .cmd_tx
            .send(AudioCmd::SetVolume(volume.clamp(0.0, 1.0)));
    }

    pub fn set_device(&self, device: Option<String>) {
        let _ = self.cmd_tx.send(AudioCmd::SetDevice(device));
    }

    pub fn snapshot(&self) -> LocalPlaybackSnapshot {
        self.snapshot.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn take_finished(&self) -> bool {
        if let Ok(mut s) = self.snapshot.lock() {
            let was = s.finished;
            s.finished = false;
            was
        } else {
            false
        }
    }

    pub fn take_error(&self) -> Option<String> {
        self.snapshot.lock().ok()?.last_error.take()
    }
}

fn set_snapshot_error(snapshot: &Arc<Mutex<LocalPlaybackSnapshot>>, msg: String) {
    if let Ok(mut s) = snapshot.lock() {
        s.is_playing = false;
        s.is_paused = false;
        s.last_error = Some(msg);
    }
}

fn open_output_stream(
    device_name: Option<&str>,
) -> Option<(OutputStream, rodio::OutputStreamHandle)> {
    if let Some(target_name) = device_name {
        let host = rodio::cpal::default_host();
        if let Ok(devices) = host.output_devices() {
            for dev in devices {
                if dev.name().ok().as_deref() == Some(target_name)
                    && let Ok(pair) = OutputStream::try_from_device(&dev)
                {
                    return Some(pair);
                }
            }
        }
    }
    OutputStream::try_default().ok()
}

fn audio_thread_loop(
    cmd_rx: mpsc::Receiver<AudioCmd>,
    snapshot: Arc<Mutex<LocalPlaybackSnapshot>>,
) {
    let mut active_device: Option<String> = None;
    let mut stream: Option<(OutputStream, rodio::OutputStreamHandle)> = None;
    let mut sink: Option<Sink> = None;
    let mut has_loaded_track = false;
    let spectrum_buf = Arc::new(Mutex::new([0.0_f32; 20]));

    loop {
        match cmd_rx.recv_timeout(Duration::from_millis(40)) {
            Ok(AudioCmd::PlayFile {
                path,
                volume,
                device,
            }) => {
                if device != active_device || stream.is_none() {
                    active_device = device;
                    sink = None;
                    stream = open_output_stream(active_device.as_deref());
                }
                let Some((_, ref handle)) = stream else {
                    set_snapshot_error(
                        &snapshot,
                        "No audio output device available — check CFG → Device".to_string(),
                    );
                    continue;
                };
                if let Some(old) = sink.take() {
                    old.stop();
                }
                let file = match File::open(&path) {
                    Ok(f) => f,
                    Err(e) => {
                        set_snapshot_error(
                            &snapshot,
                            format!("Cannot open {}: {e}", path.display()),
                        );
                        continue;
                    }
                };
                let decoder = match Decoder::new(BufReader::new(file)) {
                    Ok(d) => d,
                    Err(e) => {
                        set_snapshot_error(
                            &snapshot,
                            format!("Cannot decode {}: {e}", path.display()),
                        );
                        continue;
                    }
                };
                let new_sink = match Sink::try_new(handle) {
                    Ok(s) => s,
                    Err(e) => {
                        set_snapshot_error(&snapshot, format!("Cannot open audio sink: {e}"));
                        continue;
                    }
                };
                let source = SpectrumTapSource::new(
                    decoder.convert_samples::<f32>(),
                    Arc::clone(&spectrum_buf),
                );
                new_sink.set_volume(volume.clamp(0.0, 1.0));
                new_sink.append(source);
                new_sink.play();
                sink = Some(new_sink);
                has_loaded_track = true;
                if let Ok(mut s) = snapshot.lock() {
                    s.position_ms = 0;
                    s.is_playing = true;
                    s.is_paused = false;
                    s.finished = false;
                }
            }
            Ok(AudioCmd::Play) => {
                if let Some(ref s) = sink {
                    s.play();
                }
            }
            Ok(AudioCmd::Pause) => {
                if let Some(ref s) = sink {
                    s.pause();
                }
            }
            Ok(AudioCmd::Stop) => {
                if let Some(s) = sink.take() {
                    s.stop();
                }
                has_loaded_track = false;
                if let Ok(mut sp) = spectrum_buf.lock() {
                    *sp = [0.0; 20];
                }
                if let Ok(mut snap) = snapshot.lock() {
                    snap.position_ms = 0;
                    snap.is_playing = false;
                    snap.is_paused = false;
                    snap.finished = false;
                    snap.spectrum = [0.0; 20];
                }
            }
            Ok(AudioCmd::Seek(pos)) => {
                if let Some(ref s) = sink
                    && let Err(e) = s.try_seek(pos)
                {
                    set_snapshot_error(
                        &snapshot,
                        format!("Seek not supported for this stream: {e}"),
                    );
                }
            }
            Ok(AudioCmd::SetVolume(vol)) => {
                if let Some(ref s) = sink {
                    s.set_volume(vol);
                }
            }
            Ok(AudioCmd::SetDevice(device)) => {
                active_device = device;
                if let Some(old) = sink.take() {
                    old.stop();
                }
                stream = open_output_stream(active_device.as_deref());
                has_loaded_track = false;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        if let Some(ref active_sink) = sink {
            let empty = active_sink.empty();
            let paused = active_sink.is_paused();
            let pos_ms = active_sink.get_pos().as_millis() as u64;
            let bands = spectrum_buf.lock().map(|b| *b).unwrap_or([0.0; 20]);

            if let Ok(mut snap) = snapshot.lock() {
                snap.position_ms = pos_ms;
                snap.is_paused = paused && !empty;
                snap.is_playing = !paused && !empty;
                snap.spectrum = if snap.is_playing { bands } else { [0.0; 20] };
                if empty && has_loaded_track {
                    snap.finished = true;
                    has_loaded_track = false;
                }
            }
        }
    }
}

/// Lightweight sample-tap wrapper feeding 20 energy bands into the Winamp visualizer.
struct SpectrumTapSource<S>
where
    S: Source<Item = f32>,
{
    inner: S,
    spectrum: Arc<Mutex<[f32; 20]>>,
    accum: [f32; 20],
    counts: [u32; 20],
    sample_idx: usize,
    prev_sample: f32,
}

impl<S> SpectrumTapSource<S>
where
    S: Source<Item = f32>,
{
    fn new(inner: S, spectrum: Arc<Mutex<[f32; 20]>>) -> Self {
        Self {
            inner,
            spectrum,
            accum: [0.0; 20],
            counts: [0; 20],
            sample_idx: 0,
            prev_sample: 0.0,
        }
    }
}

impl<S> Iterator for SpectrumTapSource<S>
where
    S: Source<Item = f32>,
{
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        let sample = self.inner.next()?;
        let abs = sample.abs().min(1.0);
        // Simple high-frequency emphasis proxy via sample delta, mapped across 20 bands.
        let delta = (sample - self.prev_sample).abs().min(1.0);
        self.prev_sample = sample;

        let band = (self.sample_idx / 4) % 20;
        let weight = band as f32 / 19.0;
        let energy = abs * (1.0 - weight * 0.65) + delta * (0.25 + weight * 0.95);
        self.accum[band] += energy;
        self.counts[band] += 1;
        self.sample_idx += 1;

        if self.sample_idx >= 1024 {
            if let Ok(mut out) = self.spectrum.lock() {
                for i in 0..20 {
                    let avg = if self.counts[i] > 0 {
                        (self.accum[i] / self.counts[i] as f32 * 2.8).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    out[i] = avg;
                    self.accum[i] = 0.0;
                    self.counts[i] = 0;
                }
            }
            self.sample_idx = 0;
        }

        Some(sample)
    }
}

impl<S> Source for SpectrumTapSource<S>
where
    S: Source<Item = f32>,
{
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.current_frame_len()
    }

    fn channels(&self) -> u16 {
        self.inner.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.inner.try_seek(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn recognizes_supported_extensions_case_insensitively() {
        for name in [
            "a.flac", "b.MP3", "c.ogg", "d.wav", "e.m4a", "f.aac", "g.OPUS",
        ] {
            assert!(
                is_supported_audio(Path::new(name)),
                "expected {name} supported"
            );
        }
        for bad in ["cover.png", "notes.txt", "archive.zip"] {
            assert!(
                !is_supported_audio(Path::new(bad)),
                "expected {bad} rejected"
            );
        }
    }

    #[test]
    fn scans_minimal_wav_in_temp_directory() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ampbear_scan_{nanos}"));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let wav_path = dir.join("test_tone.wav");

        // Minimal valid 44-byte PCM WAV header + 16 silent 16-bit mono samples.
        let sample_rate: u32 = 44_100;
        let data_len: u32 = 32;
        let mut bytes = Vec::with_capacity(44 + data_len as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&1_u16.to_le_bytes()); // mono
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        bytes.extend_from_slice(&2_u16.to_le_bytes());
        bytes.extend_from_slice(&16_u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        bytes.resize(44 + data_len as usize, 0);

        File::create(&wav_path)
            .expect("create wav")
            .write_all(&bytes)
            .expect("write wav");

        let tracks = scan_folders(std::slice::from_ref(&dir));
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].title, "test_tone");
        assert!(matches!(tracks[0].source, TrackSource::Local(ref p) if p == &wav_path));
        assert!(
            tracks[0]
                .art_key
                .as_deref()
                .unwrap_or("")
                .starts_with("local:")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
