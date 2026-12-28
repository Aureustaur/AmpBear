use std::path::PathBuf;
use std::process::Command;

fn default_start_dir() -> String {
    if let Some(home) = std::env::var_os("HOME") {
        let music = PathBuf::from(&home).join("Music");
        if music.exists() {
            return music.display().to_string();
        }
        return PathBuf::from(home).display().to_string();
    }
    ".".to_string()
}

fn command_exists(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Opens a native OS directory chooser (`kdialog` on KDE, fallback `zenity`).
pub fn pick_music_folder() -> Result<Option<PathBuf>, String> {
    let start = default_start_dir();
    if command_exists("kdialog") {
        let out = Command::new("kdialog")
            .args([
                "--getexistingdirectory",
                &start,
                "--title",
                "AmpBear — Select Music Folder",
            ])
            .output()
            .map_err(|e| format!("Failed launching kdialog: {e}"))?;
        return parse_dialog_output(out.status.success(), out.status.code(), &out.stdout);
    }

    if command_exists("zenity") {
        let out = Command::new("zenity")
            .args([
                "--file-selection",
                "--directory",
                "--title=AmpBear — Select Music Folder",
            ])
            .arg(format!("--filename={start}/"))
            .output()
            .map_err(|e| format!("Failed launching zenity: {e}"))?;
        return parse_dialog_output(out.status.success(), out.status.code(), &out.stdout);
    }

    Err("No native file dialog tool found (install kdialog or zenity)".to_string())
}

/// Opens a native OS audio file chooser (`kdialog` on KDE, fallback `zenity`).
pub fn pick_audio_file() -> Result<Option<PathBuf>, String> {
    let start = default_start_dir();
    if command_exists("kdialog") {
        let out = Command::new("kdialog")
            .args([
                "--getopenfilename",
                &start,
                "Audio Files (*.flac *.mp3 *.ogg *.wav *.m4a *.aac *.opus)",
                "--title",
                "AmpBear — Open Audio File",
            ])
            .output()
            .map_err(|e| format!("Failed launching kdialog: {e}"))?;
        return parse_dialog_output(out.status.success(), out.status.code(), &out.stdout);
    }

    if command_exists("zenity") {
        let out = Command::new("zenity")
            .args([
                "--file-selection",
                "--title=AmpBear — Open Audio File",
                "--file-filter=Audio Files | *.flac *.mp3 *.ogg *.wav *.m4a *.aac *.opus",
            ])
            .arg(format!("--filename={start}/"))
            .output()
            .map_err(|e| format!("Failed launching zenity: {e}"))?;
        return parse_dialog_output(out.status.success(), out.status.code(), &out.stdout);
    }

    Err("No native file dialog tool found (install kdialog or zenity)".to_string())
}

fn parse_dialog_output(
    success: bool,
    code: Option<i32>,
    stdout: &[u8],
) -> Result<Option<PathBuf>, String> {
    if success {
        let text = String::from_utf8_lossy(stdout).trim().to_string();
        if text.is_empty() {
            Ok(None)
        } else {
            Ok(Some(PathBuf::from(text)))
        }
    } else if code == Some(1) {
        // Exit code 1 means user cancelled in both kdialog and zenity.
        Ok(None)
    } else {
        Err(format!("File dialog exited with status {code:?}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dialog_selection_and_cancel() {
        assert_eq!(
            parse_dialog_output(true, Some(0), b"/home/user/Music\n").unwrap(),
            Some(PathBuf::from("/home/user/Music"))
        );
        assert_eq!(parse_dialog_output(false, Some(1), b"").unwrap(), None);
        assert!(parse_dialog_output(false, Some(2), b"").is_err());
    }
}
