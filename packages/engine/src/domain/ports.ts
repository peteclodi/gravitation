import { BodyKind, RelativityMode, ScenarioKind, VisualScaleMode } from './enums.js';
import {
  AutoOrbitData,
  EngineTelemetry,
  GpuProfile,
  OrbitPreviewData,
  OverlaySettings,
  SimEventData,
  SystemDiagnosticsData,
  Vec3Data,
} from './types.js';

/**
 * Hexagonal port implemented by the Rust/WASM physics adapter.
 */
export interface SimulationPort {
  loadScenario(scenario: ScenarioKind): void;
  loadSolarSystemAtJd(jdUtc: number): void;
  step(dtDays: number): void;
  addPresetBody(kind: BodyKind, position: Vec3Data, velocity: Vec3Data): number;
  addBodyAutoOrbit(
    kind: BodyKind,
    position: Vec3Data,
    retrograde: boolean,
    balanceRecoil: boolean,
  ): number;
  removeBody(id: number): boolean;
  repositionBody(
    id: number,
    position: Vec3Data,
    autoReorbit: boolean,
    retrograde: boolean,
  ): boolean;
  setRelativityMode(mode: RelativityMode): void;
  setSpeedOfLightScale(scale: number): void;
  setCollisionsEnabled(enabled: boolean): void;
  setRocheEnabled(enabled: boolean): void;
  setMaxParticles(maxParticles: number): void;
  zeroBarycenterMomentum(): void;
  bodyCount(): number;
  particleCount(): number;
  timeDays(): number;

  syncRenderBuffers(origin: Vec3Data): void;
  getBodyPosition(id: number): Vec3Data | null;
  getBodyBufferView(): Float32Array;
  getBodyIdsView(): Uint32Array;
  getParticleBufferView(): Float32Array;
  getSpacetimeRippleView(): Float32Array;
  getDiagnostics(): SystemDiagnosticsData;
  drainEvents(): SimEventData[];

  updateSpacetimeGrid(
    center: Vec3Data,
    halfExtentAu: number,
    segments: number,
    gwRippleAmplitude: number,
  ): Float32Array;

  computeAutoOrbit(kind: BodyKind, position: Vec3Data, retrograde: boolean): AutoOrbitData | null;

  predictPlacement(
    kind: BodyKind,
    position: Vec3Data,
    velocity: Vec3Data,
    numSamples: number,
    snappedToCircular: boolean,
  ): OrbitPreviewData;

  installBugSmasherPanicHook(): void;
  recordBugSmasherLog(level: string, message: string): void;
  drainBugSmasherDiagnosticsJson(): string;
  getWasmMemory(): WebAssembly.Memory;

  dispose(): void;
}

export interface RenderFrameInput {
  readonly bodiesBuffer: Float32Array;
  readonly bodyIds: Uint32Array;
  readonly particlesBuffer: Float32Array;
  readonly spacetimeHeights: Float32Array | null;
  readonly spacetimeRipples: Float32Array | null;
  readonly spacetimeSegments: number;
  readonly spacetimeHalfExtentAu: number;
  readonly spacetimeCenterRelative: Vec3Data;
  readonly scaleMode: VisualScaleMode;
  readonly overlays: OverlaySettings;
  readonly speedOfLightScale: number;
  readonly relativityMode: RelativityMode;
  readonly dtDays: number;
  readonly paused: boolean;
  readonly events: readonly SimEventData[];
  readonly timeSeconds: number;
  readonly dpr: number;
  readonly selectedBodyId: number | null;
  readonly previewWorldPoints: Float32Array | null;
  readonly previewColorHex: number;
  readonly placementGhost: { readonly kind: BodyKind; readonly positionAu: Vec3Data } | null;
  readonly focusOriginAu: Vec3Data;
  readonly cameraDistanceAu: number;
  readonly cameraYawRad: number;
  readonly cameraPitchRad: number;
  readonly spaceshipCamera: { readonly yawRad: number; readonly pitchRad: number } | null;
}

/**
 * Hexagonal port implemented by the dual-backend GPU renderer (WebGPU / WebGL2).
 */
export interface RendererPort {
  readonly profile: GpuProfile;
  init(container: HTMLElement): Promise<GpuProfile>;
  resize(width: number, height: number, dpr: number): void;
  render(input: RenderFrameInput): number;
  pickBodyAtScreen(clientX: number, clientY: number): number | null;
  getActiveCanvas(): HTMLCanvasElement | null;
  dispose(): void;
}

/**
 * Hexagonal persistence port for challenge completion progress.
 * Keeps `domain/challenges.ts` pure and decoupled from browser globals.
 */
export interface ChallengeStoragePort {
  load(): string | null;
  save(serialized: string): void;
  clear(): void;
}

export interface GraphicsContextCallbacks {
  readonly onContextLost: (reason: string) => void;
  readonly onContextRestored: () => void;
}

export type TelemetryListener = (telemetry: EngineTelemetry) => void;
