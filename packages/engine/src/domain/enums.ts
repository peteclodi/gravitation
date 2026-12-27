/**
 * Astrophysical catalog types matching `gravitation-core::BodyKind` numeric IDs.
 */
export enum BodyKind {
  BlueGiant = 0,
  Sun = 1,
  RedDwarf = 2,
  WhiteDwarf = 3,
  Jupiter = 4,
  Earth = 5,
  Moon = 6,
  NeutronStar = 7,
  Pulsar = 8,
  BlackHole = 9,
  Mercury = 10,
  Saturn = 11,
  AtomicClockProbe = 12,
  Custom = 13,
  Magnetar = 14,
  Venus = 15,
  Mars = 16,
  Uranus = 17,
  Neptune = 18,
  Io = 19,
  Europa = 20,
  Ganymede = 21,
  Callisto = 22,
  Titan = 23,
  Nebula = 24,
  Protostar = 25,
}

/**
 * Celestial dock tab categorization.
 */
export enum CatalogTab {
  StarsAndWorlds = 'stars',
  CompactAndRelativistic = 'compact',
}

/**
 * Active gravitational theory matching `gravitation-core::RelativityMode`.
 */
export enum RelativityMode {
  NewtonianOnly = 0,
  PostNewtonian1PN = 1,
  PostNewtonianFull = 2,
}

/**
 * Built-in scenario presets matching `gravitation-core::ScenarioKind`.
 */
export enum ScenarioKind {
  BlankCosmos = 0,
  OurSolarSystem = 1,
  MassiveVsCompact = 2,
  BinaryPulsarInspiral = 3,
  JupiterGravityAssist = 4,
  EinsteinsRelativityLab = 5,
  RocheTidalShredding = 6,
  CollidingGalaxies = 7,
}

/**
 * Qualitative trajectory classification matching `gravitation-core::OrbitClassification`.
 */
export enum OrbitClassification {
  StableCircular = 0,
  BoundEllipse = 1,
  UnstableOutsideHillSphere = 2,
  EscapeTrajectory = 3,
  CollisionCourse = 4,
  FreeSpace = 5,
}

/**
 * Discrete simulation event types emitted by the Rust physics core.
 */
export enum SimEventKind {
  Merger = 1,
  RocheDisruption = 2,
  StellarEvolution = 3,
}

/**
 * Active GPU rendering backend selected by `GpuProfiler`.
 */
export enum GraphicsBackend {
  WebGPU = 'webgpu',
  WebGL2 = 'webgl2',
}

/**
 * Hardware-calibrated quality tier.
 */
export enum QualityTier {
  Balanced = 1,
  High = 2,
  Ultra = 3,
}

/**
 * User-selectable quality override mode.
 */
export enum QualityOverride {
  Auto = 'auto',
  Balanced = 'balanced',
  High = 'high',
  Ultra = 'ultra',
}

/**
 * Body visual radius scaling mode (physics always uses exact real radii).
 */
export enum VisualScaleMode {
  Exhibit = 'exhibit',
  TrueScale = 'true',
}

/**
 * Body placement interaction mode.
 */
export enum PlacementMode {
  AutoOrbit = 'auto-orbit',
  FreeDrop = 'free-drop',
  Slingshot = 'slingshot',
}

/**
 * Active particle simulation backend.
 */
export enum ParticleComputeMode {
  CpuWasmSimd = 'cpu-wasm-simd',
  WebGpuCompute = 'webgpu-compute',
}

/**
 * Active camera/navigation mode.
 */
export enum FlightMode {
  OrbitCamera = 'orbit',
  Spaceship = 'spaceship',
}

/**
 * Interactive cosmic challenge identifiers shared across Web and Native.
 */
export enum ChallengeId {
  GoldilocksArchitect = 'goldilocks-architect',
  BirthABlackHole = 'birth-a-black-hole',
  BinaryDance = 'binary-dance',
  CloseFlyby = 'close-flyby',
  EinsteinWitness = 'einstein-witness',
}

/**
 * Live habitability band for the Goldilocks Architect climate meter.
 */
export enum GoldilocksZoneState {
  None = 'none',
  TooCold = 'too-cold',
  JustRight = 'just-right',
  TooHot = 'too-hot',
}

/**
 * Label hierarchy tier for zoom-aware floating body labels.
 */
export enum LabelSignificance {
  Primary = 'primary',
  MinorPlanet = 'minor-planet',
  Satellite = 'satellite',
}

/**
 * Information density shown inside a floating body label.
 */
export enum LabelDetailLevel {
  Minimal = 'minimal',
  Detailed = 'detailed',
}
