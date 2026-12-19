//! Embeds the Windows `.ico` resource into `gravitation.exe` when building for Windows.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/icon.ico");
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
            res.compile()
                .expect("failed to compile Windows icon resource");
        }
    }
}
