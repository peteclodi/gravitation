# ADR 0002: Floating-Origin `f64` to `f32` Precision Boundary

- **Status:** Accepted
- **Date:** 2026-12-27

## Context

Solar-system and relativistic N-body simulations span astronomical scales (`1–100+ AU`, where `1 AU ≈ 1.496e8 km`) while rendering close-up orbital flybys and moons with radii around `1e-5 AU` (e.g., Earth at `4.2635e-5 AU`, Moon at `1.161e-5 AU`). Standard GPU vertex shaders and WebGL2/WebGPU/wgpu pipelines operate in single-precision `f32` (~7 decimal digits, ULP `~1.19e-7` at `1.0`, `~6e-7` at `5.2 AU`). Passing world-space `f64` coordinates directly as `f32` causes severe vertex jitter ("shaking" when zoomed in on a followed body) and orbit-trail tearing.

## Decision

Keep all simulation state in `f64` inside `gravitation-core` / `gravitation-sim`, and subtract a camera-tracked `f64` floating origin **before** narrowing to `f32` for GPU upload:

- **`SimRuntime::sync_render_buffers(origin: Vec3)` (`crates/gravitation-sim/src/runtime.rs`)**: Computes `let rel = b.position - origin;` in `f64` before casting `rel.x as f32`, `rel.y as f32`, `rel.z as f32` into the flat `render_f32` buffer.
- **High-Precision Query Path (`write_body_position_f64`)**: `WasmSimulationAdapter::getBodyPosition` reads exact `f64` body coordinates so the camera follow-origin (`focusOriginAu`) tracks the target body without `f32` quantization error.
- **Shader & Particle Consistency**: `GravitationRenderer` (`packages/engine/src/renderer/gravitation-renderer.ts`) and `GpuParticleCompute` (`packages/engine/src/renderer/gpu-particle-compute.ts`) shift camera and particle buffers relative to the same `focusOriginAu` origin.

## Alternatives Rejected

- **Emulated `df64` (double-float) arithmetic across every GPU shader**: Rejected due to higher ALU cost and WebGL2/Mali-G52 shader complexity for minimal benefit once camera-relative subtraction is applied in `f64`.
- **Scaling world coordinates arbitrarily per zoom level**: Rejected because dynamically rescaling masses, velocities, and radii complicates Post-Newtonian (`c`) physics and depth-buffer tuning.

## Consequences

- **Positive:** Sub-meter visual stability at close planetary/moon zoom levels across WebGPU, WebGL2, and native `wgpu`, with zero `f32` round-trip feedback into the physics integrator.
- **Trade-off:** Every new GPU-rendered geometry stream (bodies, particles, orbit previews, spacetime grid) must subtract the active `f64` origin before writing `f32` buffers.
