mod app;
mod config;
mod state;
mod theme;
mod ui;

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

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AmpBear")
            .with_inner_size([460.0, 210.0])
            .with_min_inner_size([420.0, 170.0]),
        ..Default::default()
    };

    eframe::run_native(
        "AmpBear",
        native_options,
        Box::new(|cc| Ok(Box::new(AmpBearApp::new(cc)))),
    )
}
