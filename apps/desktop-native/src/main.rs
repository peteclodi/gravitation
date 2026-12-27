#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gravitation_desktop::diag;

fn main() {
    let config = diag::LaunchConfig::parse_from_args(std::env::args());
    let _log_path = diag::init_logging(&config);
    if let Some(helper_mode) = config.update_helper_mode.as_ref() {
        let code = match gravitation_desktop::updater::run_update_helper(helper_mode) {
            Ok(()) => 0,
            Err(err) => {
                diag::log_error(&format!("Update helper failed: {err}"));
                1
            }
        };
        std::process::exit(code);
    }
    gravitation_desktop::updater::cleanup_stale_update_artifacts();
    let dump_dir = config
        .dump_dir
        .clone()
        .unwrap_or_else(diag::default_dump_dir);
    let interactive_dialogs =
        config.smoke_test_frames.is_none() && config.write_diagnostic_dump.is_none();
    diag::install_crash_handlers(dump_dir, interactive_dialogs);

    if let Some(dump_path) = config.write_diagnostic_dump {
        match diag::write_minidump_file(&dump_path) {
            Ok(()) => {
                diag::log_info(&format!(
                    "Diagnostic minidump written to {}",
                    dump_path.display()
                ));
                std::process::exit(0);
            }
            Err(err) => {
                diag::log_error(&format!("Failed to write diagnostic minidump: {err}"));
                std::process::exit(1);
            }
        }
    }

    if let Err(err) = gravitation_desktop::run_desktop_app_with_config(config) {
        diag::show_fatal_error(
            "Gravitation failed to start",
            &format!("{err}\n\nLog file: {}", diag::default_log_path().display()),
            interactive_dialogs,
        );
        std::process::exit(1);
    }
}
