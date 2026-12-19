use gravitation_core::{PhysicsConfig, ScenarioKind, Simulation};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct NativeRuntimeInfo {
    pub os: &'static str,
    pub arch: &'static str,
    pub cpu_threads: usize,
    pub core_version: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct NativeSelfCheckResult {
    pub body_count: usize,
    pub time_days: f64,
    pub relative_energy_drift: f64,
}

#[tauri::command]
fn get_native_runtime_info() -> NativeRuntimeInfo {
    let cpu_threads = std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1);
    NativeRuntimeInfo {
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        cpu_threads,
        core_version: env!("CARGO_PKG_VERSION"),
    }
}

#[tauri::command]
fn run_native_physics_self_check() -> NativeSelfCheckResult {
    let mut sim = Simulation::from_scenario(ScenarioKind::OurSolarSystem, PhysicsConfig::default());
    sim.step(10.0);
    let diag = sim.diagnostics();
    NativeSelfCheckResult {
        body_count: sim.bodies().len(),
        time_days: diag.time_days,
        relative_energy_drift: diag.relative_energy_drift,
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_native_runtime_info,
            run_native_physics_self_check
        ])
        .run(tauri::generate_context!())
        .expect("error while running Gravitation desktop application");
}
