import {
  BodyKind,
  CatalogTab,
  ChallengeId,
  FlightMode,
  GoldilocksZoneState,
  GraphicsBackend,
  LabelDetailLevel,
  LabelSignificance,
  OrbitClassification,
  ParticleComputeMode,
  PlacementMode,
  QualityTier,
  RelativityMode,
  ScenarioKind,
  SimEventKind,
  VisualScaleMode,
} from './enums.js';

/** Stride in `f32` elements for the zero-copy body render buffer from WASM. */
export const BODY_BUFFER_STRIDE = 16;

/** Stride in `f32` elements for the zero-copy particle buffer from WASM. */
export const PARTICLE_BUFFER_STRIDE = 4;

/** Stride in `f64` elements for discrete event records from WASM. */
export const EVENT_BUFFER_STRIDE = 11;

export interface Vec3Data {
  readonly x: number;
  readonly y: number;
  readonly z: number;
}

export interface CatalogEntry {
  readonly kind: BodyKind;
  readonly tab: CatalogTab;
  readonly name: string;
  readonly shortName: string;
  readonly massLabel: string;
  readonly radiusLabel: string;
  readonly factCard: string;
  readonly accentHex: string;
  readonly shortcutKey: string;
  readonly exhibitRadiusAu: number;
  readonly axialTiltRad: number;
  readonly precessionRateRadPerDay: number;
  readonly spinPeriodDays: number;
}

export interface BodySnapshot {
  readonly id: number;
  readonly kind: BodyKind;
  readonly position: Vec3Data;
  readonly velocity: Vec3Data;
  readonly radiusAu: number;
  readonly captureRadiusAu: number;
  readonly massSolar: number;
  readonly effectiveTempK: number;
  readonly properTimeRate: number;
  readonly properTimeDays: number;
  readonly luminositySolar: number;
  readonly spinPhaseRad: number;
  readonly magneticTiltRad: number;
}

export interface SystemDiagnosticsData {
  readonly timeDays: number;
  readonly kineticEnergy: number;
  readonly potentialEnergy: number;
  readonly totalEnergy: number;
  readonly linearMomentum: Vec3Data;
  readonly angularMomentum: Vec3Data;
  readonly barycenter: Vec3Data;
  readonly totalMass: number;
  readonly relativeEnergyDrift: number;
  readonly hPlus: number;
  readonly hCross: number;
}

export interface SimEventData {
  readonly kind: SimEventKind;
  readonly id1: number;
  readonly id2: number;
  readonly position: Vec3Data;
  readonly velocity: Vec3Data;
  readonly value1: number;
  readonly value2: number;
}

export interface AutoOrbitData {
  readonly parentId: number;
  readonly velocity: Vec3Data;
  readonly circularSpeed: number;
  readonly parentRecoilDeltaV: Vec3Data;
}

export interface OrbitalElementsData {
  readonly parentId: number;
  readonly semiMajorAxisAu: number;
  readonly eccentricity: number;
  readonly periodDays: number;
  readonly periapsisAu: number;
  readonly apoapsisAu: number;
  readonly specificEnergy: number;
  readonly hillRadiusAu: number | null;
  readonly snappedToCircular: boolean;
}

export interface OrbitPreviewData {
  readonly classification: OrbitClassification;
  readonly elements: OrbitalElementsData | null;
  readonly comovingPoints: Float32Array;
  readonly worldPoints: Float32Array;
}

export interface TierBudget {
  readonly tier: QualityTier;
  readonly label: string;
  readonly spacetimeSegments: number;
  readonly maxDpr: number;
  readonly maxParticles: number;
  readonly starfieldCount: number;
  readonly vramBudgetMb: number;
  readonly enableLensing: boolean;
  readonly enableBloom: boolean;
  readonly enableGwRipples: boolean;
}

export interface HardwareProbeInput {
  readonly hasWebGpu: boolean;
  readonly webGpuAdapterName: string;
  readonly webGpuIsFallbackAdapter: boolean;
  readonly hasWebGl2: boolean;
  readonly webGl2Renderer: string;
  readonly deviceMemoryGb: number | null;
  readonly hardwareConcurrency: number | null;
}

export interface GpuProfile {
  readonly backend: GraphicsBackend;
  readonly tier: QualityTier;
  readonly adapterName: string;
  readonly isSoftwareRenderer: boolean;
  readonly budget: TierBudget;
  readonly reason: string;
}

export interface OverlaySettings {
  readonly showSpacetimeGrid: boolean;
  readonly showLensing: boolean;
  readonly showTrails: boolean;
  readonly showVectors: boolean;
  readonly showConservationHud: boolean;
  readonly showHabitableZone: boolean;
  readonly showFloatingLabels: boolean;
  readonly gwRippleAmplitude: number;
}

export interface ProjectedBodyLabel {
  readonly id: number;
  readonly name: string;
  readonly shortName: string;
  readonly massLabel: string;
  readonly tempK: number;
  readonly accentHex: string;
  readonly habitable: boolean;
  readonly detailLevel: LabelDetailLevel;
  readonly significance: LabelSignificance;
  readonly xPx: number;
  readonly yPx: number;
}

export interface ProjectedBodyBounds {
  readonly id: number;
  readonly kind: BodyKind;
  readonly name: string;
  readonly shortName: string;
  readonly massSolar: number;
  readonly radiusAu: number;
  readonly positionAu: Vec3Data;
  readonly velocityAuDay: Vec3Data;
  readonly effectiveTempK: number;
  readonly properTimeRate: number;
  readonly orbitClassification: OrbitClassification;
  readonly canvasX: number;
  readonly canvasY: number;
  readonly screenRadiusPx: number;
}

export interface WasmDiagnosticsHandle {
  readonly moduleName: string;
  readonly memory: WebAssembly.Memory;
  installPanicHook(): void;
  recordLog(level: string, message: string): void;
  drainDiagnosticsJson(): string;
}

export interface CameraState {
  readonly focusOriginAu: Vec3Data;
  readonly distanceAu: number;
  readonly yawRad: number;
  readonly pitchRad: number;
  readonly followedBodyId: number | null;
}

export interface RecentEventBanner {
  readonly id: number;
  readonly kind: SimEventKind;
  readonly title: string;
  readonly detail: string;
  readonly timestampMs: number;
}

export interface SpaceshipRadarContact {
  readonly id: number;
  readonly shortName: string;
  readonly accentHex: string;
  readonly relRight: number;
  readonly relForward: number;
  readonly distAu: number;
}

export interface SpaceshipTelemetry {
  readonly active: boolean;
  readonly speedKmS: number;
  readonly speedAuPerSec: number;
  readonly cruiseSpeedAuPerSec: number;
  readonly yawDeg: number;
  readonly pitchDeg: number;
  readonly localTimeDilation: number;
  readonly nearestBodyName: string | null;
  readonly nearestDistanceKm: number | null;
  readonly collisionShieldActive: boolean;
  readonly shieldedBodyName: string | null;
  readonly radarContacts: readonly SpaceshipRadarContact[];
}

export interface PersistedPerformanceSettings {
  readonly version: 1;
  readonly tier: QualityTier;
  readonly maxDpr: number;
  readonly spacetimeSegments: number;
  readonly maxParticles: number;
  readonly starfieldCount: number;
  readonly enableLensing: boolean;
  readonly enableSpacetimeGrid: boolean;
  readonly autoAdjusted: boolean;
  readonly adjustmentCount: number;
  readonly lastReason: string;
  readonly updatedAtMs: number;
}

export interface ChallengeProgressItem {
  readonly id: ChallengeId;
  readonly title: string;
  readonly description: string;
  readonly completed: boolean;
  readonly progress: number;
  readonly statusText: string;
}

export interface ChallengeSnapshot {
  readonly items: readonly ChallengeProgressItem[];
  readonly completedCount: number;
  readonly totalCount: number;
  readonly earthTempK: number | null;
  readonly goldilocksState: GoldilocksZoneState;
}

export interface EngineTelemetry {
  readonly fps: number;
  readonly frameTimeMs: number;
  readonly currentDpr: number;
  readonly drawCalls: number;
  readonly bodyCount: number;
  readonly particleCount: number;
  readonly paused: boolean;
  readonly daysPerSecond: number;
  readonly scenario: ScenarioKind;
  readonly relativityMode: RelativityMode;
  readonly speedOfLightScale: number;
  readonly scaleMode: VisualScaleMode;
  readonly placementMode: PlacementMode;
  readonly gpuProfile: GpuProfile;
  readonly diagnostics: SystemDiagnosticsData;
  readonly bodies: readonly BodySnapshot[];
  readonly selectedBodyId: number | null;
  readonly pendingPlaceKind: BodyKind | null;
  readonly retrogradePlacement: boolean;
  readonly balanceRecoil: boolean;
  readonly activePreview: OrbitPreviewData | null;
  readonly overlays: OverlaySettings;
  readonly followedBodyId: number | null;
  readonly audioEnabled: boolean;
  readonly particleComputeMode: ParticleComputeMode;
  readonly recentEvent: RecentEventBanner | null;
  readonly flightMode: FlightMode;
  readonly spaceship: SpaceshipTelemetry;
  readonly performanceAutoAdjusted: boolean;
  readonly performanceGuardReason: string | null;
  readonly invertControls: boolean;
  readonly rapidFirePlacement: boolean;
  readonly projectedLabels: readonly ProjectedBodyLabel[];
  readonly challenges: ChallengeSnapshot;
  readonly graphicsContextLost: boolean;
  readonly graphicsContextMessage: string | null;
}
