mod app;
mod artwork;
mod config;
mod file_dialog;
mod local_audio;
mod receiver;
mod spotify;
mod state;
mod theme;
mod ui;
mod worker;

use app::AmpBearApp;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn print_help() {
    println!(
        "ampbear {VERSION}\n\
Native Rust audio player with a Winamp 5.6 Modern Classic UI\n\
\n\
USAGE:\n\
    ampbear [OPTIONS]\n\
\n\
OPTIONS:\n\
    -h, --help       Print help information\n\
    -V, --version    Print version information"
    );
}

fn load_window_icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/ampbear-icon.png")).ok()
}

fn main() -> eframe::Result<()> {
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            "-V" | "--version" => {
                println!("ampbear {VERSION}");
                return Ok(());
            }
            _ => {}
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("AmpBear")
        .with_app_id("ampbear")
        .with_inner_size([620.0, 469.0])
        .with_min_inner_size([580.0, 40.0]);
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "AmpBear",
        native_options,
        Box::new(|cc| Ok(Box::new(AmpBearApp::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_window_icon_loads_256x256() {
        let icon = load_window_icon().expect("embedded PNG icon must decode");
        assert_eq!(icon.width, 256);
        assert_eq!(icon.height, 256);
    }
}
