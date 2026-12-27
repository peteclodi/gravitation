import initWasm, {
  initSync,
  type InitOutput,
  WasmSimulation,
} from '../../../../crates/gravitation-wasm/pkg/gravitation_wasm.js';
import {
  BodyKind,
  OrbitClassification,
  RelativityMode,
  ScenarioKind,
  SimEventKind,
} from '../domain/enums.js';
import type { SimulationPort } from '../domain/ports.js';
import {
  EVENT_BUFFER_STRIDE,
  type AutoOrbitData,
  type OrbitPreviewData,
  type SimEventData,
  type SystemDiagnosticsData,
  type Vec3Data,
} from '../domain/types.js';

/** Minimal valid WASM binary containing one `v128` SIMD instruction for feature detection. */
const SIMD_PROBE_BYTES = new Uint8Array([
  0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 10, 1, 8, 0, 65, 0, 253, 15,
  253, 98, 11,
]);

export function supportsWasmSimd(): boolean {
  try {
    return typeof WebAssembly !== 'undefined' && WebAssembly.validate(SIMD_PROBE_BYTES);
  } catch {
    // WebAssembly SIMD validation unsupported on this runtime.
    return false;
  }
}

function asOrbitClassification(code: number): OrbitClassification {
  switch (code) {
    case 0:
      return OrbitClassification.StableCircular;
    case 1:
      return OrbitClassification.BoundEllipse;
    case 2:
      return OrbitClassification.UnstableOutsideHillSphere;
    case 3:
      return OrbitClassification.EscapeTrajectory;
    case 4:
      return OrbitClassification.CollisionCourse;
    default:
      return OrbitClassification.FreeSpace;
  }
}

/**
 * Zero-copy WebAssembly adapter implementing `SimulationPort`.
 * Automatically refreshes typed-array views whenever WASM linear memory grows.
 */
export class WasmSimulationAdapter implements SimulationPort {
  private readonly sim: WasmSimulation;
  private readonly memory: WebAssembly.Memory;

  private constructor(sim: WasmSimulation, memory: WebAssembly.Memory) {
    this.sim = sim;
    this.memory = memory;
  }

  /**
   * Async browser/PWA initializer.
   */
  public static async create(
    scenario: ScenarioKind = ScenarioKind.OurSolarSystem,
    wasmUrl?: URL | string,
  ): Promise<WasmSimulationAdapter> {
    const output: InitOutput =
      wasmUrl !== undefined ? await initWasm({ module_or_path: wasmUrl }) : await initWasm();
    const sim = new WasmSimulation(scenario);
    return new WasmSimulationAdapter(sim, output.memory);
  }

  /**
   * Synchronous initializer from raw WASM bytes (ideal for Node/Vitest tests).
   */
  public static createFromBytes(
    wasmBytes: BufferSource,
    scenario: ScenarioKind = ScenarioKind.OurSolarSystem,
  ): WasmSimulationAdapter {
    const output = initSync({ module: wasmBytes });
    const sim = new WasmSimulation(scenario);
    return new WasmSimulationAdapter(sim, output.memory);
  }

  private f32View(ptr: number, len: number): Float32Array {
    return new Float32Array(this.memory.buffer, ptr, len);
  }

  private f64View(ptr: number, len: number): Float64Array {
    return new Float64Array(this.memory.buffer, ptr, len);
  }

  private u32View(ptr: number, len: number): Uint32Array {
    return new Uint32Array(this.memory.buffer, ptr, len);
  }

  public loadScenario(scenario: ScenarioKind): void {
    this.sim.load_scenario(scenario);
  }

  public loadSolarSystemAtJd(jdUtc: number): void {
    this.sim.load_solar_system_at_jd(jdUtc);
  }

  public step(dtDays: number): void {
    this.sim.step(dtDays);
  }

  public addPresetBody(kind: BodyKind, position: Vec3Data, velocity: Vec3Data): number {
    return this.sim.add_preset_body(
      kind,
      position.x,
      position.y,
      position.z,
      velocity.x,
      velocity.y,
      velocity.z,
    );
  }

  public addBodyAutoOrbit(
    kind: BodyKind,
    position: Vec3Data,
    retrograde: boolean,
    balanceRecoil: boolean,
  ): number {
    return this.sim.add_body_auto_orbit(
      kind,
      position.x,
      position.y,
      position.z,
      retrograde,
      balanceRecoil,
    );
  }

  public removeBody(id: number): boolean {
    return this.sim.remove_body(id);
  }

  public repositionBody(
    id: number,
    position: Vec3Data,
    autoReorbit: boolean,
    retrograde: boolean,
  ): boolean {
    return this.sim.reposition_body(
      id,
      position.x,
      position.y,
      position.z,
      autoReorbit,
      retrograde,
    );
  }

  public setRelativityMode(mode: RelativityMode): void {
    this.sim.set_relativity_mode(mode);
  }

  public setSpeedOfLightScale(scale: number): void {
    this.sim.set_speed_of_light_scale(scale);
  }

  public setCollisionsEnabled(enabled: boolean): void {
    this.sim.set_collisions_enabled(enabled);
  }

  public setRocheEnabled(enabled: boolean): void {
    this.sim.set_roche_enabled(enabled);
  }

  public setMaxParticles(maxParticles: number): void {
    this.sim.set_max_particles(Math.max(0, Math.floor(maxParticles)));
  }

  public zeroBarycenterMomentum(): void {
    this.sim.zero_barycenter_momentum();
  }

  public bodyCount(): number {
    return this.sim.body_count();
  }

  public particleCount(): number {
    return this.sim.particle_count();
  }

  public timeDays(): number {
    return this.sim.time_days();
  }

  public syncRenderBuffers(origin: Vec3Data): void {
    this.sim.sync_render_buffers(origin.x, origin.y, origin.z);
  }

  public getBodyPosition(id: number): Vec3Data | null {
    if (!this.sim.write_body_position_f64(id)) {
      return null;
    }
    const view = this.f64View(this.sim.body_pos_f64_ptr(), 3);
    return { x: view[0] ?? 0, y: view[1] ?? 0, z: view[2] ?? 0 };
  }

  public getBodyBufferView(): Float32Array {
    return this.f32View(this.sim.render_buffer_ptr(), this.sim.render_buffer_len());
  }

  public getBodyIdsView(): Uint32Array {
    return this.u32View(this.sim.body_ids_ptr(), this.sim.body_ids_len());
  }

  public getParticleBufferView(): Float32Array {
    return this.f32View(this.sim.particles_buffer_ptr(), this.sim.particles_buffer_len());
  }

  public getSpacetimeRippleView(): Float32Array {
    return this.f32View(this.sim.spacetime_ripple_ptr(), this.sim.spacetime_ripple_len());
  }

  public getDiagnostics(): SystemDiagnosticsData {
    const view = this.f64View(this.sim.diagnostics_ptr(), 17);
    return {
      timeDays: view[0] ?? 0,
      kineticEnergy: view[1] ?? 0,
      potentialEnergy: view[2] ?? 0,
      totalEnergy: view[3] ?? 0,
      linearMomentum: { x: view[4] ?? 0, y: view[5] ?? 0, z: view[6] ?? 0 },
      angularMomentum: { x: view[7] ?? 0, y: view[8] ?? 0, z: view[9] ?? 0 },
      barycenter: { x: view[10] ?? 0, y: view[11] ?? 0, z: view[12] ?? 0 },
      totalMass: view[13] ?? 0,
      relativeEnergyDrift: view[14] ?? 0,
      hPlus: view[15] ?? 0,
      hCross: view[16] ?? 0,
    };
  }

  public drainEvents(): SimEventData[] {
    const len = this.sim.events_len();
    if (len < EVENT_BUFFER_STRIDE) {
      return [];
    }
    const view = this.f64View(this.sim.events_ptr(), len);
    const events: SimEventData[] = [];
    for (let i = 0; i + EVENT_BUFFER_STRIDE <= len; i += EVENT_BUFFER_STRIDE) {
      const kindCode = view[i] ?? 0;
      const kind =
        kindCode === 2
          ? SimEventKind.RocheDisruption
          : kindCode === 3
            ? SimEventKind.StellarEvolution
            : SimEventKind.Merger;
      events.push({
        kind,
        id1: view[i + 1] ?? 0,
        id2: view[i + 2] ?? 0,
        position: { x: view[i + 3] ?? 0, y: view[i + 4] ?? 0, z: view[i + 5] ?? 0 },
        velocity: { x: view[i + 6] ?? 0, y: view[i + 7] ?? 0, z: view[i + 8] ?? 0 },
        value1: view[i + 9] ?? 0,
        value2: view[i + 10] ?? 0,
      });
    }
    this.sim.clear_events();
    return events;
  }

  public updateSpacetimeGrid(
    center: Vec3Data,
    halfExtentAu: number,
    segments: number,
    gwRippleAmplitude: number,
  ): Float32Array {
    this.sim.update_spacetime_grid(
      center.x,
      center.y,
      center.z,
      halfExtentAu,
      segments,
      gwRippleAmplitude,
    );
    return this.f32View(this.sim.spacetime_grid_ptr(), this.sim.spacetime_grid_len());
  }

  public computeAutoOrbit(
    kind: BodyKind,
    position: Vec3Data,
    retrograde: boolean,
  ): AutoOrbitData | null {
    const found = this.sim.compute_auto_orbit_into_scratch(
      kind,
      position.x,
      position.y,
      position.z,
      retrograde,
    );
    if (!found) {
      return null;
    }
    const view = this.f64View(this.sim.auto_orbit_ptr(), 8);
    return {
      parentId: view[0] ?? 0,
      velocity: { x: view[1] ?? 0, y: view[2] ?? 0, z: view[3] ?? 0 },
      circularSpeed: view[4] ?? 0,
      parentRecoilDeltaV: { x: view[5] ?? 0, y: view[6] ?? 0, z: view[7] ?? 0 },
    };
  }

  public predictPlacement(
    kind: BodyKind,
    position: Vec3Data,
    velocity: Vec3Data,
    numSamples: number,
    snappedToCircular: boolean,
  ): OrbitPreviewData {
    const classCode = this.sim.predict_placement(
      kind,
      position.x,
      position.y,
      position.z,
      velocity.x,
      velocity.y,
      velocity.z,
      numSamples,
      snappedToCircular,
    );
    const classification = asOrbitClassification(classCode);
    const comovingView = this.f32View(
      this.sim.preview_comoving_ptr(),
      this.sim.preview_comoving_len(),
    );
    const worldView = this.f32View(this.sim.preview_world_ptr(), this.sim.preview_world_len());

    // Copy preview points into compact standalone Float32Arrays since preview scratch mutates on next aim move.
    const comovingPoints = new Float32Array(comovingView);
    const worldPoints = new Float32Array(worldView);

    if (classification === OrbitClassification.FreeSpace) {
      return { classification, elements: null, comovingPoints, worldPoints };
    }

    const elem = this.f64View(this.sim.preview_elements_ptr(), 9);
    const hillRaw = elem[7] ?? -1;
    return {
      classification,
      elements: {
        parentId: elem[0] ?? 0,
        semiMajorAxisAu: elem[1] ?? Number.POSITIVE_INFINITY,
        eccentricity: elem[2] ?? 0,
        periodDays: elem[3] ?? Number.POSITIVE_INFINITY,
        periapsisAu: elem[4] ?? 0,
        apoapsisAu: elem[5] ?? Number.POSITIVE_INFINITY,
        specificEnergy: elem[6] ?? 0,
        hillRadiusAu: hillRaw > 0 ? hillRaw : null,
        snappedToCircular: (elem[8] ?? 0) > 0.5,
      },
      comovingPoints,
      worldPoints,
    };
  }

  public installBugSmasherPanicHook(): void {
    this.sim.install_bug_smasher_panic_hook();
  }

  public recordBugSmasherLog(level: string, message: string): void {
    this.sim.record_bug_smasher_log(level, message);
  }

  public drainBugSmasherDiagnosticsJson(): string {
    return this.sim.drain_bug_smasher_diagnostics_json();
  }

  public getWasmMemory(): WebAssembly.Memory {
    return this.memory;
  }

  public dispose(): void {
    this.sim.free();
  }
}
