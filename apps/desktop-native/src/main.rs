#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(err) = gravitation_desktop::run_desktop_app() {
        eprintln!("Gravitation failed to start: {err}");
        std::process::exit(1);
    }
}
