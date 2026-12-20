//! Embeds build metadata and the Windows `.ico` / version resource into `gravitation.exe`.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/icon.ico");
    println!("cargo:rerun-if-env-changed=GRAVITATION_APP_VERSION");
    println!("cargo:rerun-if-env-changed=GRAVITATION_BUILD_SHA");
    println!("cargo:rerun-if-env-changed=GRAVITATION_RUN_ID");
    println!("cargo:rerun-if-env-changed=GRAVITATION_BUILT_AT");

    let app_version = std::env::var("GRAVITATION_APP_VERSION")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "2.0.0-dev".to_owned());
    let build_sha = std::env::var("GRAVITATION_BUILD_SHA")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "dev".to_owned());
    let run_id = std::env::var("GRAVITATION_RUN_ID").unwrap_or_default();
    let built_at = std::env::var("GRAVITATION_BUILT_AT").unwrap_or_default();

    println!("cargo:rustc-env=GRAVITATION_APP_VERSION={app_version}");
    println!("cargo:rustc-env=GRAVITATION_BUILD_SHA={build_sha}");
    println!("cargo:rustc-env=GRAVITATION_RUN_ID={run_id}");
    println!("cargo:rustc-env=GRAVITATION_BUILT_AT={built_at}");

    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("../../assets/icons/icon.ico");
            res.set("ProductName", "Gravitation");
            res.set(
                "FileDescription",
                "Gravitation — Relativistic N-Body Simulator",
            );
            if let Some((major, minor, patch)) = parse_semver_triple(&app_version) {
                let win_ver = format!("{major}.{minor}.{patch}.0");
                res.set("ProductVersion", &win_ver);
                res.set("FileVersion", &win_ver);
            }
            res.compile()
                .expect("failed to compile Windows icon resource");
        }
    }
}

#[cfg(windows)]
fn parse_semver_triple(raw: &str) -> Option<(u64, u64, u64)> {
    let stripped = raw.trim().trim_start_matches('v');
    let mut parts = stripped.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch_part = parts.next()?.split('-').next()?;
    let patch = patch_part.parse::<u64>().ok()?;
    Some((major, minor, patch))
}
