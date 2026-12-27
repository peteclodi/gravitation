import { BrowserChallengeStorage } from './adapters/browser-challenge-storage.js';
import { WasmSimulationAdapter } from './adapters/wasm-simulation-adapter.js';
import { CosmicAudio } from './audio/cosmic-audio.js';
import { computeDisplayRadiusAu, getCatalogEntry } from './domain/catalog.js';
import { ChallengeTracker } from './domain/challenges.js';
import {
  BodyKind,
  FlightMode,
  OrbitClassification,
  ParticleComputeMode,
  PlacementMode,
  QualityOverride,
  RelativityMode,
  ScenarioKind,
  SimEventKind,
  VisualScaleMode,
} from './domain/enums.js';
import type { SimulationPort, TelemetryListener } from './domain/ports.js';
import {
  BODY_BUFFER_STRIDE,
  type AutoOrbitData,
  type BodySnapshot,
  type CameraState,
  type EngineTelemetry,
  type GpuProfile,
  type OrbitPreviewData,
  type OverlaySettings,
  type PersistedPerformanceSettings,
  type ProjectedBodyBounds,
  type RecentEventBanner,
  type SimEventData,
  type SpaceshipTelemetry,
  type TierBudget,
  type Vec3Data,
  type WasmDiagnosticsHandle,
} from './domain/types.js';
import { AdaptivePerformanceGuard } from './gpu/adaptive-performance-guard.js';
import { FrameGovernor } from './gpu/frame-governor.js';
import { probeHostGpu, TIER_BUDGETS } from './gpu/gpu-profiler.js';
import {
  clearPersistedPerformanceSettings,
  loadPersistedPerformanceSettings,
  loadPersistedPerformanceSettingsFromIdb,
  savePersistedPerformanceSettings,
} from './gpu/performance-persistence.js';
import { CameraController } from './renderer/camera-controller.js';
import { GravitationRenderer } from './renderer/gravitation-renderer.js';
import { SpaceshipController, type SpaceshipObstacle } from './renderer/spaceship-controller.js';

const TELEMETRY_INTERVAL_MS = 66; // ~15 Hz snapshot updates to thin Angular 22 HUD
const PREVIEW_INTERVAL_MS = 28; // ~35 Hz geodesic preview updates while dragging/hovering
const SLINGSHOT_SNAP_FRACTION = 0.14; // Magnetic detent within 14% of circular speed
const AU_KM = 149_597_870.7;
const ONE_MILLION_KM_AU = 1_000_000 / AU_KM;

function previewColorForClassification(classification: OrbitClassification): number {
  switch (classification) {
    case OrbitClassification.StableCircular:
      return 0x4dff9e;
    case OrbitClassification.BoundEllipse:
      return 0x5cc8ff;
    case OrbitClassification.UnstableOutsideHillSphere:
      return 0xffd166;
    case OrbitClassification.EscapeTrajectory:
      return 0xff9f43;
    case OrbitClassification.CollisionCourse:
      return 0xff4d4d;
    case OrbitClassification.FreeSpace:
      return 0xc8d4e8;
  }
}

export interface MountOptions {
  readonly initialScenario?: ScenarioKind;
  readonly qualityOverride?: QualityOverride;
  readonly wasmUrl?: URL | string;
}

/**
 * Framework-agnostic orchestration engine driving the Rust/WASM `f64` physics core,
 * `GpuProfiler` + `FrameGovernor`, `WebGPURenderer` (TSL), and unified Touch/Mouse controls.
 */
export class GravitationEngine {
  private readonly sim: SimulationPort;
  private readonly renderer: GravitationRenderer;
  private readonly camera: CameraController;
  private readonly spaceship = new SpaceshipController();
  private readonly governor: FrameGovernor;
  private readonly perfGuard: AdaptivePerformanceGuard;
  private readonly challenges = new ChallengeTracker(new BrowserChallengeStorage());
  private graphicsContextLost = false;
  private graphicsContextMessage: string | null = null;
  private readonly baseBudget: TierBudget;
  private readonly audio = new CosmicAudio();
  private readonly container: HTMLElement;
  private readonly listeners = new Set<TelemetryListener>();
  private readonly resizeObserver: ResizeObserver;

  private flightMode: FlightMode = FlightMode.OrbitCamera;
  private lastSpaceshipTelemetry: SpaceshipTelemetry = {
    active: false,
    speedKmS: 0,
    speedAuPerSec: 0,
    cruiseSpeedAuPerSec: 0.5,
    yawDeg: 0,
    pitchDeg: 0,
    localTimeDilation: 1,
    nearestBodyName: null,
    nearestDistanceKm: null,
    collisionShieldActive: false,
    shieldedBodyName: null,
    radarContacts: [],
  };
  private zoomTargetDistanceAu: number | null = null;
  private performanceAutoAdjusted = false;
  private performanceGuardReason: string | null = null;
  private invertControls = false;

  private recentEvent: RecentEventBanner | null = null;
  private nextEventBannerId = 1;

  private gpuProfile: GpuProfile;
  private rafId: number | null = null;
  private lastFrameMs = 0;
  private lastTelemetryMs = 0;
  private lastPreviewMs = 0;
  private elapsedSeconds = 0;
  private drawCalls = 0;

  private paused = false;
  private daysPerSecond = 30.0;
  private scenario: ScenarioKind = ScenarioKind.OurSolarSystem;
  private relativityMode: RelativityMode = RelativityMode.PostNewtonianFull;
  private speedOfLightScale = 1.0;
  private scaleMode: VisualScaleMode = VisualScaleMode.Exhibit;
  private placementMode: PlacementMode = PlacementMode.AutoOrbit;
  private retrogradePlacement = false;
  private balanceRecoil = true;
  private rapidFirePlacement = false;
  private selectedBodyId: number | null = null;
  private pendingPlaceKind: BodyKind | null = null;
  private activePreview: OrbitPreviewData | null = null;

  private autoOrbitAnchorAu: Vec3Data | null = null;
  private hoverPreviewPosAu: Vec3Data | null = null;
  private slingshotAnchorAu: Vec3Data | null = null;
  private slingshotVelocity: Vec3Data = { x: 0, y: 0, z: 0 };
  private slingshotSnapped = false;
  private slingshotAutoOrbit: AutoOrbitData | null = null;

  private draggingBodyId: number | null = null;
  private dragStartX = 0;
  private dragStartY = 0;
  private dragActive = false;

  private overlays: OverlaySettings = {
    showSpacetimeGrid: false,
    showLensing: true,
    showTrails: true,
    showVectors: false,
    showConservationHud: true,
    showHabitableZone: true,
    showFloatingLabels: true,
    gwRippleAmplitude: 1.0,
  };

  private constructor(
    container: HTMLElement,
    sim: SimulationPort,
    renderer: GravitationRenderer,
    profile: GpuProfile,
    baseBudget: TierBudget,
    persisted: PersistedPerformanceSettings | null,
  ) {
    this.container = container;
    this.sim = sim;
    this.renderer = renderer;
    this.gpuProfile = profile;
    this.baseBudget = baseBudget;
    this.perfGuard = new AdaptivePerformanceGuard(baseBudget, persisted);
    this.governor = new FrameGovernor(profile.budget.maxDpr);
    if (persisted !== null && persisted.autoAdjusted) {
      this.performanceAutoAdjusted = true;
      this.performanceGuardReason = persisted.lastReason || null;
      this.overlays = {
        ...this.overlays,
        showLensing: persisted.enableLensing,
        showSpacetimeGrid: this.overlays.showSpacetimeGrid && persisted.enableSpacetimeGrid,
      };
    }

    this.camera = new CameraController(container, {
      onPrimaryHover: (x, y) => this.handlePrimaryHover(x, y),
      onPrimaryDown: (x, y, shift) => this.handlePrimaryDown(x, y, shift),
      onPrimaryMove: (x, y) => this.handlePrimaryMove(x, y),
      onPrimaryUp: (x, y) => this.handlePrimaryUp(x, y),
      onPrimaryCancel: () => this.handlePrimaryCancel(),
      onWheelZoom: () => {
        this.zoomTargetDistanceAu = null;
        if (this.selectedBodyId !== null && !this.dragActive) {
          this.camera.followBody(this.selectedBodyId);
          this.updateFollowedOrigin();
        }
      },
    });

    try {
      this.invertControls =
        typeof localStorage !== 'undefined' &&
        localStorage.getItem('gravitation.controls.invert.v1') === '1';
    } catch {
      // Storage may be disabled in strict privacy modes; default to non-inverted controls.
      this.invertControls = false;
    }
    this.camera.setInvertControls(this.invertControls);
    this.spaceship.setInvertControls(this.invertControls);

    this.resizeObserver = new ResizeObserver((entries) => {
      const entry = entries[0];
      if (entry !== undefined) {
        this.renderer.resize(
          entry.contentRect.width,
          entry.contentRect.height,
          this.governor.currentDpr,
        );
      }
    });
    this.resizeObserver.observe(container);

    this.renderer.setContextCallbacks({
      onContextLost: (reason) => {
        this.graphicsContextLost = true;
        this.graphicsContextMessage = reason;
        this.paused = true;
        this.emitTelemetry(true);
      },
      onContextRestored: () => {
        this.graphicsContextLost = false;
        this.graphicsContextMessage = null;
        this.emitTelemetry(true);
      },
    });

    document.addEventListener('visibilitychange', this.handleVisibilityChange);
  }

  public static async mount(
    container: HTMLElement,
    options: MountOptions = {},
  ): Promise<GravitationEngine> {
    const initialScenario = options.initialScenario ?? ScenarioKind.OurSolarSystem;
    const qualityOverride = options.qualityOverride ?? QualityOverride.Auto;
    const probedProfile = await probeHostGpu(qualityOverride);
    const baseBudget = probedProfile.budget;
    const persisted =
      qualityOverride === QualityOverride.Auto ? loadPersistedPerformanceSettings() : null;

    const effectiveProfile: GpuProfile =
      persisted !== null && persisted.autoAdjusted
        ? {
            ...probedProfile,
            tier: persisted.tier,
            budget: {
              ...baseBudget,
              tier: persisted.tier,
              label: TIER_BUDGETS[persisted.tier].label,
              maxDpr: persisted.maxDpr,
              spacetimeSegments: persisted.spacetimeSegments,
              maxParticles: persisted.maxParticles,
              starfieldCount: persisted.starfieldCount,
              enableLensing: persisted.enableLensing,
            },
          }
        : probedProfile;

    const sim = await WasmSimulationAdapter.create(initialScenario, options.wasmUrl);
    sim.setMaxParticles(effectiveProfile.budget.maxParticles);

    const renderer = new GravitationRenderer(effectiveProfile);
    const finalProfile = await renderer.init(container);
    sim.setMaxParticles(finalProfile.budget.maxParticles);

    const engine = new GravitationEngine(
      container,
      sim,
      renderer,
      finalProfile,
      baseBudget,
      persisted,
    );
    engine.scenario = initialScenario;
    engine.seedGpuScenarioParticles(initialScenario);

    // Async IndexedDB fallback if localStorage had no saved tuning.
    if (persisted === null && qualityOverride === QualityOverride.Auto) {
      void loadPersistedPerformanceSettingsFromIdb().then((idbSettings) => {
        if (idbSettings !== null && idbSettings.autoAdjusted) {
          engine.applyPerformanceSettings(idbSettings, false);
        }
      });
    }

    engine.start();
    return engine;
  }

  private applyPerformanceSettings(
    settings: PersistedPerformanceSettings,
    notifyBanner: boolean,
  ): void {
    this.perfGuard.applySettings(settings);
    this.gpuProfile = {
      ...this.gpuProfile,
      tier: settings.tier,
      budget: {
        ...this.gpuProfile.budget,
        tier: settings.tier,
        label: TIER_BUDGETS[settings.tier].label,
        maxDpr: settings.maxDpr,
        spacetimeSegments: settings.spacetimeSegments,
        maxParticles: settings.maxParticles,
        starfieldCount: settings.starfieldCount,
        enableLensing: settings.enableLensing,
      },
    };
    this.governor.setMaxDpr(settings.maxDpr);
    this.sim.setMaxParticles(settings.maxParticles);
    this.overlays = {
      ...this.overlays,
      showLensing: settings.enableLensing,
      showSpacetimeGrid: this.overlays.showSpacetimeGrid && settings.enableSpacetimeGrid,
    };
    this.performanceAutoAdjusted = settings.autoAdjusted;
    this.performanceGuardReason = settings.autoAdjusted ? settings.lastReason : null;
    this.renderer.resize(
      this.container.clientWidth,
      this.container.clientHeight,
      this.governor.currentDpr,
    );

    if (notifyBanner && settings.lastReason.length > 0) {
      this.recentEvent = {
        id: this.nextEventBannerId,
        kind: SimEventKind.RocheDisruption,
        title: 'Performance Guard (≥ 30 FPS)',
        detail: settings.lastReason,
        timestampMs: performance.now(),
      };
      this.nextEventBannerId += 1;
    }
    this.emitTelemetry(true);
  }

  private seedGpuScenarioParticles(scenario: ScenarioKind): void {
    if (this.renderer.getParticleComputeMode() !== ParticleComputeMode.WebGpuCompute) {
      return;
    }
    this.renderer.resetSpectacles();
    if (scenario === ScenarioKind.OurSolarSystem) {
      this.sim.syncRenderBuffers({ x: 0, y: 0, z: 0 });
      const buf = this.sim.getBodyBufferView();
      const count = Math.floor(buf.length / BODY_BUFFER_STRIDE);
      for (let i = 0; i < count; i += 1) {
        const base = i * BODY_BUFFER_STRIDE;
        if ((Math.round(buf[base + 11] ?? 13) as BodyKind) === BodyKind.Saturn) {
          this.renderer.seedGpuSaturnRing(
            { x: buf[base] ?? 0, y: buf[base + 1] ?? 0, z: buf[base + 2] ?? 0 },
            { x: buf[base + 4] ?? 0, y: buf[base + 5] ?? 0, z: buf[base + 6] ?? 0 },
            buf[base + 7] ?? 0,
          );
          break;
        }
      }
    }
  }

  private readonly handleVisibilityChange = (): void => {
    if (document.hidden) {
      this.stopLoop();
    } else {
      this.lastFrameMs = performance.now();
      this.startLoop();
    }
  };

  private updateAutoOrbitPreview(clientX: number, clientY: number, force: boolean): void {
    if (
      this.pendingPlaceKind === null ||
      (this.placementMode !== PlacementMode.AutoOrbit &&
        this.placementMode !== PlacementMode.FreeDrop)
    ) {
      return;
    }
    const now = performance.now();
    if (!force && now - this.lastPreviewMs < PREVIEW_INTERVAL_MS) {
      return;
    }
    this.lastPreviewMs = now;
    const camState = this.camera.getState();
    const worldPos = this.renderer.screenToOrbitalPlane(clientX, clientY, camState.focusOriginAu);
    if (worldPos === null) {
      return;
    }
    this.hoverPreviewPosAu = worldPos;
    if (this.placementMode === PlacementMode.FreeDrop) {
      this.activePreview = this.sim.predictPlacement(
        this.pendingPlaceKind,
        worldPos,
        { x: 0, y: 0, z: 0 },
        64,
        false,
      );
      this.emitTelemetry(true);
      return;
    }
    const auto = this.sim.computeAutoOrbit(
      this.pendingPlaceKind,
      worldPos,
      this.retrogradePlacement,
    );
    const vel = auto?.velocity ?? { x: 0, y: 0, z: 0 };
    this.activePreview = this.sim.predictPlacement(
      this.pendingPlaceKind,
      worldPos,
      vel,
      64,
      auto !== null,
    );
    this.emitTelemetry(true);
  }

  private handlePrimaryHover(clientX: number, clientY: number): void {
    this.updateAutoOrbitPreview(clientX, clientY, false);
  }

  private handlePrimaryDown(clientX: number, clientY: number, shiftKey = false): void {
    const camState = this.camera.getState();
    if (this.pendingPlaceKind !== null) {
      const worldPos = this.renderer.screenToOrbitalPlane(clientX, clientY, camState.focusOriginAu);
      if (worldPos === null) {
        return;
      }

      if (this.rapidFirePlacement || shiftKey) {
        this.selectedBodyId =
          this.placementMode === PlacementMode.FreeDrop
            ? this.sim.addPresetBody(this.pendingPlaceKind, worldPos, { x: 0, y: 0, z: 0 })
            : this.sim.addBodyAutoOrbit(
                this.pendingPlaceKind,
                worldPos,
                this.retrogradePlacement,
                this.balanceRecoil,
              );
        if (this.pendingPlaceKind === BodyKind.Saturn) {
          this.seedGpuSaturnForId(this.selectedBodyId);
        }
        this.audio.playPlacementChime(this.placementMode === PlacementMode.AutoOrbit);
        this.emitTelemetry(true);
        return;
      }

      if (
        this.placementMode === PlacementMode.AutoOrbit ||
        this.placementMode === PlacementMode.FreeDrop
      ) {
        // Defer adding the body (and its gravity/recoil) until pointer release.
        this.autoOrbitAnchorAu = worldPos;
        this.hoverPreviewPosAu = worldPos;
        if (this.placementMode === PlacementMode.FreeDrop) {
          this.activePreview = this.sim.predictPlacement(
            this.pendingPlaceKind,
            worldPos,
            { x: 0, y: 0, z: 0 },
            64,
            false,
          );
        } else {
          const auto = this.sim.computeAutoOrbit(
            this.pendingPlaceKind,
            worldPos,
            this.retrogradePlacement,
          );
          const vel = auto?.velocity ?? { x: 0, y: 0, z: 0 };
          this.activePreview = this.sim.predictPlacement(
            this.pendingPlaceKind,
            worldPos,
            vel,
            64,
            auto !== null,
          );
        }
        this.emitTelemetry(true);
        return;
      }

      // Slingshot mode: anchor placement point and begin dragging aim vector.
      this.slingshotAnchorAu = worldPos;
      this.hoverPreviewPosAu = worldPos;
      this.slingshotAutoOrbit = this.sim.computeAutoOrbit(
        this.pendingPlaceKind,
        worldPos,
        this.retrogradePlacement,
      );
      this.slingshotVelocity = { x: 0, y: 0, z: 0 };
      this.slingshotSnapped = false;
      this.activePreview = this.sim.predictPlacement(
        this.pendingPlaceKind,
        worldPos,
        this.slingshotVelocity,
        64,
        false,
      );
      this.emitTelemetry(true);
      return;
    }

    const picked = this.renderer.pickBodyAtScreen(clientX, clientY);
    this.selectedBodyId = picked;
    if (picked !== null) {
      this.camera.followBody(picked);
      this.updateFollowedOrigin();
      this.draggingBodyId = picked;
      this.dragStartX = clientX;
      this.dragStartY = clientY;
      this.dragActive = false;
    } else {
      this.camera.followBody(null);
      this.draggingBodyId = null;
      this.dragActive = false;
    }
    this.emitTelemetry(true);
  }

  private handlePrimaryMove(clientX: number, clientY: number): void {
    if (this.draggingBodyId !== null) {
      if (!this.dragActive) {
        if (Math.hypot(clientX - this.dragStartX, clientY - this.dragStartY) < 6) {
          return;
        }
        this.dragActive = true;
        this.camera.followBody(null);
      }

      const camState = this.camera.getState();
      const worldPos = this.renderer.screenToOrbitalPlane(clientX, clientY, camState.focusOriginAu);
      if (worldPos !== null) {
        this.sim.repositionBody(
          this.draggingBodyId,
          worldPos,
          this.placementMode === PlacementMode.AutoOrbit,
          this.retrogradePlacement,
        );
        this.renderer.clearBodyTrail(this.draggingBodyId);
        this.emitTelemetry(false);
      }
      return;
    }

    if (
      this.pendingPlaceKind !== null &&
      (this.placementMode === PlacementMode.AutoOrbit ||
        this.placementMode === PlacementMode.FreeDrop) &&
      this.autoOrbitAnchorAu !== null
    ) {
      const now = performance.now();
      if (now - this.lastPreviewMs < PREVIEW_INTERVAL_MS) {
        return;
      }
      this.lastPreviewMs = now;
      const camState = this.camera.getState();
      const worldPos = this.renderer.screenToOrbitalPlane(clientX, clientY, camState.focusOriginAu);
      if (worldPos === null) {
        return;
      }
      this.autoOrbitAnchorAu = worldPos;
      this.hoverPreviewPosAu = worldPos;
      if (this.placementMode === PlacementMode.FreeDrop) {
        this.activePreview = this.sim.predictPlacement(
          this.pendingPlaceKind,
          worldPos,
          { x: 0, y: 0, z: 0 },
          64,
          false,
        );
      } else {
        const auto = this.sim.computeAutoOrbit(
          this.pendingPlaceKind,
          worldPos,
          this.retrogradePlacement,
        );
        const vel = auto?.velocity ?? { x: 0, y: 0, z: 0 };
        this.activePreview = this.sim.predictPlacement(
          this.pendingPlaceKind,
          worldPos,
          vel,
          64,
          auto !== null,
        );
      }
      this.emitTelemetry(true);
      return;
    }

    if (
      this.pendingPlaceKind === null ||
      this.placementMode !== PlacementMode.Slingshot ||
      this.slingshotAnchorAu === null
    ) {
      return;
    }
    const now = performance.now();
    if (now - this.lastPreviewMs < PREVIEW_INTERVAL_MS) {
      return;
    }
    this.lastPreviewMs = now;

    const camState = this.camera.getState();
    const cursorPos = this.renderer.screenToOrbitalPlane(clientX, clientY, camState.focusOriginAu);
    if (cursorPos === null) {
      return;
    }

    // Scale pull-back vector comfortably relative to local circular speed or camera distance.
    const refSpeed = this.slingshotAutoOrbit?.circularSpeed ?? 0.017;
    const pullScale = (refSpeed * 2.2) / Math.max(0.25, camState.distanceAu * 0.28);
    let vx = (this.slingshotAnchorAu.x - cursorPos.x) * pullScale;
    let vy = (this.slingshotAnchorAu.y - cursorPos.y) * pullScale;
    let snapped = false;

    if (this.slingshotAutoOrbit !== null) {
      const av = this.slingshotAutoOrbit.velocity;
      const dist = Math.hypot(vx - av.x, vy - av.y);
      const threshold = this.slingshotAutoOrbit.circularSpeed * SLINGSHOT_SNAP_FRACTION;
      if (dist <= threshold) {
        vx = av.x;
        vy = av.y;
        snapped = true;
      }
    }

    this.slingshotVelocity = { x: vx, y: vy, z: 0 };
    this.slingshotSnapped = snapped;
    this.activePreview = this.sim.predictPlacement(
      this.pendingPlaceKind,
      this.slingshotAnchorAu,
      this.slingshotVelocity,
      64,
      snapped,
    );
    this.emitTelemetry(true);
  }

  private handlePrimaryUp(clientX?: number, clientY?: number): void {
    if (this.draggingBodyId !== null) {
      const droppedId = this.draggingBodyId;
      const wasDragging = this.dragActive;
      this.draggingBodyId = null;
      this.dragActive = false;
      if (wasDragging) {
        this.camera.followBody(droppedId);
        this.updateFollowedOrigin();
        this.audio.playPlacementChime(this.placementMode === PlacementMode.AutoOrbit);
        this.emitTelemetry(true);
      }
      return;
    }

    if (
      this.pendingPlaceKind !== null &&
      (this.placementMode === PlacementMode.AutoOrbit ||
        this.placementMode === PlacementMode.FreeDrop) &&
      this.autoOrbitAnchorAu !== null
    ) {
      let finalPos = this.autoOrbitAnchorAu;
      if (clientX !== undefined && clientY !== undefined) {
        const camState = this.camera.getState();
        const hit = this.renderer.screenToOrbitalPlane(clientX, clientY, camState.focusOriginAu);
        if (hit !== null) {
          finalPos = hit;
        }
      }
      this.selectedBodyId =
        this.placementMode === PlacementMode.FreeDrop
          ? this.sim.addPresetBody(this.pendingPlaceKind, finalPos, { x: 0, y: 0, z: 0 })
          : this.sim.addBodyAutoOrbit(
              this.pendingPlaceKind,
              finalPos,
              this.retrogradePlacement,
              this.balanceRecoil,
            );
      if (this.pendingPlaceKind === BodyKind.Saturn) {
        this.seedGpuSaturnForId(this.selectedBodyId);
      }
      this.audio.playPlacementChime(this.placementMode === PlacementMode.AutoOrbit);
      this.autoOrbitAnchorAu = null;
      this.hoverPreviewPosAu = null;
      this.pendingPlaceKind = null;
      this.activePreview = null;
      this.emitTelemetry(true);
      return;
    }

    if (
      this.pendingPlaceKind === null ||
      this.placementMode !== PlacementMode.Slingshot ||
      this.slingshotAnchorAu === null
    ) {
      return;
    }
    if (this.slingshotSnapped) {
      this.selectedBodyId = this.sim.addBodyAutoOrbit(
        this.pendingPlaceKind,
        this.slingshotAnchorAu,
        this.retrogradePlacement,
        this.balanceRecoil,
      );
    } else {
      this.selectedBodyId = this.sim.addPresetBody(
        this.pendingPlaceKind,
        this.slingshotAnchorAu,
        this.slingshotVelocity,
      );
    }
    if (this.pendingPlaceKind === BodyKind.Saturn && this.selectedBodyId !== null) {
      this.seedGpuSaturnForId(this.selectedBodyId);
    }
    this.audio.playPlacementChime(this.slingshotSnapped);
    this.autoOrbitAnchorAu = null;
    this.hoverPreviewPosAu = null;
    this.slingshotAnchorAu = null;
    this.slingshotAutoOrbit = null;
    this.slingshotSnapped = false;
    this.pendingPlaceKind = null;
    this.activePreview = null;
    this.emitTelemetry(true);
  }

  private handlePrimaryCancel(): void {
    this.autoOrbitAnchorAu = null;
    this.hoverPreviewPosAu = null;
    this.slingshotAnchorAu = null;
    this.slingshotAutoOrbit = null;
    this.slingshotSnapped = false;
    this.activePreview = null;
    this.draggingBodyId = null;
    this.dragActive = false;
    this.emitTelemetry(true);
  }

  private seedGpuSaturnForId(bodyId: number): void {
    if (this.renderer.getParticleComputeMode() !== ParticleComputeMode.WebGpuCompute) {
      return;
    }
    this.sim.syncRenderBuffers({ x: 0, y: 0, z: 0 });
    const ids = this.sim.getBodyIdsView();
    const buf = this.sim.getBodyBufferView();
    for (let i = 0; i < ids.length; i += 1) {
      if (ids[i] === bodyId) {
        const base = i * BODY_BUFFER_STRIDE;
        this.renderer.seedGpuSaturnRing(
          { x: buf[base] ?? 0, y: buf[base + 1] ?? 0, z: buf[base + 2] ?? 0 },
          { x: buf[base + 4] ?? 0, y: buf[base + 5] ?? 0, z: buf[base + 6] ?? 0 },
          buf[base + 7] ?? 0,
        );
        break;
      }
    }
  }

  public start(): void {
    this.lastFrameMs = performance.now();
    this.startLoop();
  }

  private startLoop(): void {
    if (this.rafId !== null) {
      return;
    }
    this.rafId = requestAnimationFrame(this.tick);
  }

  private stopLoop(): void {
    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
  }

  private updateFollowedOrigin(): void {
    const camState = this.camera.getState();
    const followedId = camState.followedBodyId;
    if (followedId === null) {
      return;
    }
    const pos = this.sim.getBodyPosition(followedId);
    if (pos !== null) {
      this.camera.setState({ focusOriginAu: pos });
      return;
    }
    this.camera.followBody(null);
  }

  private readonly tick = (nowMs: number): void => {
    this.rafId = requestAnimationFrame(this.tick);
    const frameMs = Math.min(100, Math.max(1, nowMs - this.lastFrameMs));
    this.lastFrameMs = nowMs;
    const dtSec = frameMs / 1000;
    this.elapsedSeconds += dtSec;

    if (this.governor.recordFrame(frameMs)) {
      this.renderer.resize(
        this.container.clientWidth,
        this.container.clientHeight,
        this.governor.currentDpr,
      );
    }

    const guardStep = this.perfGuard.recordFrame(frameMs);
    if (guardStep.adjusted) {
      savePersistedPerformanceSettings(guardStep.settings);
      this.applyPerformanceSettings(guardStep.settings, true);
    }

    const simSuspended =
      this.paused ||
      this.dragActive ||
      (this.pendingPlaceKind !== null && !this.rapidFirePlacement);
    const dtDays = simSuspended ? 0 : dtSec * this.daysPerSecond;
    let events: SimEventData[] = [];
    if (!simSuspended) {
      this.sim.step(dtDays);
      events = this.sim.drainEvents();
    }

    if (events.length > 0) {
      for (const ev of events) {
        if (ev.kind === SimEventKind.Merger) {
          this.audio.playMergerCue(ev.value1);
          this.recentEvent = {
            id: this.nextEventBannerId,
            kind: ev.kind,
            title: 'Cosmic Merger',
            detail:
              'Massive collision conserved momentum & birthed interactive nebulae & protostars.',
            timestampMs: nowMs,
          };
          this.nextEventBannerId += 1;
        } else if (ev.kind === SimEventKind.StellarEvolution) {
          const toKind = Math.round(ev.velocity.x) as BodyKind;
          const massSolar = ev.velocity.y;
          const isSupernova = ev.velocity.z > 0.5;
          const entry = getCatalogEntry(toKind);
          if (isSupernova) {
            this.audio.playMergerCue(Math.min(1, massSolar * 0.01));
          } else {
            this.audio.playPlacementChime(true);
          }
          this.recentEvent = {
            id: this.nextEventBannerId,
            kind: ev.kind,
            title: isSupernova ? 'Supernova Core Collapse!' : 'Stellar Ignition!',
            detail: `Evolved into ${entry.name} (${massSolar.toFixed(1)} M☉).`,
            timestampMs: nowMs,
          };
          this.nextEventBannerId += 1;
        } else {
          this.audio.playRocheCue();
          this.recentEvent = {
            id: this.nextEventBannerId,
            kind: ev.kind,
            title: 'Roche Tidal Disruption',
            detail: 'Tidal gravity sheared the satellite into an orbiting debris stream.',
            timestampMs: nowMs,
          };
          this.nextEventBannerId += 1;
        }
      }
    } else if (this.recentEvent !== null && nowMs - this.recentEvent.timestampMs > 4500) {
      this.recentEvent = null;
      this.emitTelemetry(true);
    }

    // Smooth orbit camera auto-zoom glide (cancelled immediately on manual wheel/pinch).
    if (this.flightMode === FlightMode.OrbitCamera && this.zoomTargetDistanceAu !== null) {
      const currentDist = this.camera.getState().distanceAu;
      const ratio = this.zoomTargetDistanceAu / Math.max(currentDist, 1e-8);
      if (Math.abs(Math.log(ratio)) < 0.015) {
        this.camera.setState({ distanceAu: this.zoomTargetDistanceAu });
        this.zoomTargetDistanceAu = null;
      } else {
        const lerpAlpha = Math.min(1, dtSec * 6.5);
        this.camera.setState({
          distanceAu: Math.exp(
            Math.log(currentDist) +
              (Math.log(this.zoomTargetDistanceAu) - Math.log(currentDist)) * lerpAlpha,
          ),
        });
      }
    }

    let renderOriginAu: Vec3Data;
    let spaceshipCamera: { readonly yawRad: number; readonly pitchRad: number } | null = null;
    if (this.flightMode === FlightMode.Spaceship) {
      const shipPos = this.spaceship.getPosition();
      this.sim.syncRenderBuffers(shipPos);
      const worldBodies = this.sim.getBodyBufferView();
      const worldIds = this.sim.getBodyIdsView();
      const bCount = Math.floor(worldBodies.length / BODY_BUFFER_STRIDE);
      const obstacles: SpaceshipObstacle[] = [];
      for (let i = 0; i < bCount; i += 1) {
        const base = i * BODY_BUFFER_STRIDE;
        const kind = Math.round(worldBodies[base + 11] ?? 13) as BodyKind;
        const physR = worldBodies[base + 3] ?? 1e-4;
        const visualR = computeDisplayRadiusAu(
          kind,
          physR,
          this.scaleMode,
          Math.max(0.01, this.camera.getState().distanceAu),
        );
        const safeRadiusAu = Math.max(physR * 2.2, visualR * 1.45, 5e-4);
        const entry = getCatalogEntry(kind);
        obstacles.push({
          id: worldIds[i] ?? i,
          name: entry.name,
          shortName: entry.shortName,
          accentHex: entry.accentHex,
          massSolar: worldBodies[base + 7] ?? 0,
          position: {
            x: shipPos.x + (worldBodies[base] ?? 0),
            y: shipPos.y + (worldBodies[base + 1] ?? 0),
            z: shipPos.z + (worldBodies[base + 2] ?? 0),
          },
          safeRadiusAu,
        });
      }
      this.lastSpaceshipTelemetry = this.spaceship.step(dtSec, obstacles);
      renderOriginAu = this.spaceship.getPosition();
      spaceshipCamera = this.spaceship.getCameraOrientation();
    } else {
      this.updateFollowedOrigin();
      renderOriginAu = this.camera.getState().focusOriginAu;
    }

    const camState = this.camera.getState();
    this.sim.syncRenderBuffers(renderOriginAu);
    const bodiesBuffer = this.sim.getBodyBufferView();
    const bodyIds = this.sim.getBodyIdsView();
    const particlesBuffer = this.sim.getParticleBufferView();

    const diag = this.sim.getDiagnostics();
    const gwMag =
      this.relativityMode === RelativityMode.PostNewtonianFull
        ? Math.hypot(diag.hPlus, diag.hCross)
        : 0;
    this.audio.updateGwHum(gwMag, this.speedOfLightScale, simSuspended);

    const worldBodiesForChallenges = this.buildBodySnapshots(bodiesBuffer, bodyIds, renderOriginAu);
    const newlyUnlocked = this.challenges.update({
      bodies: worldBodiesForChallenges,
      events,
      dtDays,
      gwStrain: gwMag,
      spaceshipActive: this.flightMode === FlightMode.Spaceship,
      spaceshipPositionAu: this.spaceship.getPosition(),
    });
    if (newlyUnlocked.length > 0) {
      const unlocked = newlyUnlocked[0];
      if (unlocked !== undefined) {
        this.audio.playPlacementChime(true);
        this.recentEvent = {
          id: this.nextEventBannerId,
          kind: SimEventKind.StellarEvolution,
          title: 'Challenge Unlocked!',
          detail: unlocked.title,
          timestampMs: nowMs,
        };
        this.nextEventBannerId += 1;
      }
    }

    const halfExtent = Math.max(1.5, camState.distanceAu * 0.95);
    const spacetimeHeights = this.overlays.showSpacetimeGrid
      ? this.sim.updateSpacetimeGrid(
          renderOriginAu,
          halfExtent,
          this.gpuProfile.budget.spacetimeSegments,
          this.overlays.gwRippleAmplitude,
        )
      : null;
    const spacetimeRipples = this.overlays.showSpacetimeGrid
      ? this.sim.getSpacetimeRippleView()
      : null;

    const ghostPositionAu =
      this.pendingPlaceKind !== null
        ? (this.slingshotAnchorAu ?? this.autoOrbitAnchorAu ?? this.hoverPreviewPosAu)
        : null;
    const placementGhost =
      this.pendingPlaceKind !== null && ghostPositionAu !== null
        ? { kind: this.pendingPlaceKind, positionAu: ghostPositionAu }
        : null;

    this.drawCalls = this.renderer.render({
      bodiesBuffer,
      bodyIds,
      particlesBuffer,
      spacetimeHeights,
      spacetimeRipples,
      spacetimeSegments: this.gpuProfile.budget.spacetimeSegments,
      spacetimeHalfExtentAu: halfExtent,
      spacetimeCenterRelative: { x: 0, y: 0, z: 0 },
      scaleMode: this.scaleMode,
      overlays: this.overlays,
      speedOfLightScale: this.speedOfLightScale,
      relativityMode: this.relativityMode,
      dtDays,
      paused: simSuspended,
      events,
      timeSeconds: this.elapsedSeconds,
      dpr: this.governor.currentDpr,
      selectedBodyId: this.selectedBodyId,
      previewWorldPoints: this.activePreview?.worldPoints ?? null,
      previewColorHex:
        this.activePreview !== null
          ? previewColorForClassification(this.activePreview.classification)
          : 0x4dff9e,
      placementGhost,
      focusOriginAu: renderOriginAu,
      cameraDistanceAu: camState.distanceAu,
      cameraYawRad: camState.yawRad,
      cameraPitchRad: camState.pitchRad,
      spaceshipCamera,
    });

    if (
      events.length > 0 ||
      newlyUnlocked.length > 0 ||
      nowMs - this.lastTelemetryMs >= TELEMETRY_INTERVAL_MS
    ) {
      this.lastTelemetryMs = nowMs;
      this.emitTelemetry(events.length > 0 || newlyUnlocked.length > 0);
    }
  };

  private buildBodySnapshots(
    buffer: Float32Array,
    ids: Uint32Array,
    origin: Vec3Data,
  ): BodySnapshot[] {
    const count = Math.floor(buffer.length / BODY_BUFFER_STRIDE);
    const result: BodySnapshot[] = [];
    for (let i = 0; i < count; i += 1) {
      const base = i * BODY_BUFFER_STRIDE;
      result.push({
        id: ids[i] ?? i,
        kind: Math.round(buffer[base + 11] ?? 13),
        position: {
          x: origin.x + (buffer[base] ?? 0),
          y: origin.y + (buffer[base + 1] ?? 0),
          z: origin.z + (buffer[base + 2] ?? 0),
        },
        velocity: {
          x: buffer[base + 4] ?? 0,
          y: buffer[base + 5] ?? 0,
          z: buffer[base + 6] ?? 0,
        },
        radiusAu: buffer[base + 3] ?? 0,
        captureRadiusAu: buffer[base + 14] ?? 0,
        massSolar: buffer[base + 7] ?? 0,
        effectiveTempK: buffer[base + 8] ?? 0,
        properTimeRate: buffer[base + 9] ?? 1,
        properTimeDays: buffer[base + 15] ?? 0,
        luminositySolar: buffer[base + 10] ?? 0,
        spinPhaseRad: buffer[base + 12] ?? 0,
        magneticTiltRad: buffer[base + 13] ?? 0,
      });
    }
    return result;
  }

  private emitTelemetry(force: boolean): void {
    if (this.listeners.size === 0 && !force) {
      return;
    }
    const cam = this.camera.getState();
    const snapshot: EngineTelemetry = {
      fps: this.governor.estimatedFps,
      frameTimeMs: this.governor.averageFrameTimeMs,
      currentDpr: this.governor.currentDpr,
      drawCalls: this.drawCalls,
      bodyCount: this.sim.bodyCount(),
      particleCount:
        this.renderer.getParticleComputeMode() === ParticleComputeMode.WebGpuCompute
          ? this.renderer.getActiveParticleCount()
          : this.sim.particleCount(),
      paused: this.paused,
      daysPerSecond: this.daysPerSecond,
      scenario: this.scenario,
      relativityMode: this.relativityMode,
      speedOfLightScale: this.speedOfLightScale,
      scaleMode: this.scaleMode,
      placementMode: this.placementMode,
      gpuProfile: this.gpuProfile,
      diagnostics: this.sim.getDiagnostics(),
      bodies: this.buildBodySnapshots(
        this.sim.getBodyBufferView(),
        this.sim.getBodyIdsView(),
        this.flightMode === FlightMode.Spaceship ? this.spaceship.getPosition() : cam.focusOriginAu,
      ),
      selectedBodyId: this.selectedBodyId,
      pendingPlaceKind: this.pendingPlaceKind,
      retrogradePlacement: this.retrogradePlacement,
      balanceRecoil: this.balanceRecoil,
      activePreview: this.activePreview,
      overlays: { ...this.overlays },
      followedBodyId: cam.followedBodyId,
      audioEnabled: this.audio.isEnabled(),
      particleComputeMode: this.renderer.getParticleComputeMode(),
      recentEvent: this.recentEvent,
      flightMode: this.flightMode,
      spaceship: { ...this.lastSpaceshipTelemetry },
      performanceAutoAdjusted: this.performanceAutoAdjusted,
      performanceGuardReason: this.performanceGuardReason,
      invertControls: this.invertControls,
      rapidFirePlacement: this.rapidFirePlacement,
      projectedLabels:
        this.overlays.showFloatingLabels && this.flightMode !== FlightMode.Spaceship
          ? this.renderer.projectBodyLabels(
              this.sim.getBodyBufferView(),
              this.sim.getBodyIdsView(),
              this.scaleMode,
              this.selectedBodyId,
              cam.followedBodyId,
            )
          : [],
      challenges: this.challenges.getSnapshot(),
      graphicsContextLost: this.graphicsContextLost,
      graphicsContextMessage: this.graphicsContextMessage,
    };
    for (const listener of this.listeners) {
      listener(snapshot);
    }
  }

  public subscribeTelemetry(listener: TelemetryListener): () => void {
    this.listeners.add(listener);
    this.emitTelemetry(true);
    return () => {
      this.listeners.delete(listener);
    };
  }

  public getActiveCanvas(): HTMLCanvasElement | null {
    return this.renderer.getActiveCanvas();
  }

  public getProjectedBodyBounds(): readonly ProjectedBodyBounds[] {
    const cam = this.camera.getState();
    const origin =
      this.flightMode === FlightMode.Spaceship ? this.spaceship.getPosition() : cam.focusOriginAu;
    return this.renderer.projectBodiesToScreen(
      this.sim.getBodyBufferView(),
      this.sim.getBodyIdsView(),
      origin,
      this.scaleMode,
    );
  }

  public getWasmDiagnosticsHandle(): WasmDiagnosticsHandle {
    return {
      moduleName: 'gravitation-wasm',
      memory: this.sim.getWasmMemory(),
      installPanicHook: () => {
        this.sim.installBugSmasherPanicHook();
      },
      recordLog: (level: string, message: string) => {
        this.sim.recordBugSmasherLog(level, message);
      },
      drainDiagnosticsJson: () => this.sim.drainBugSmasherDiagnosticsJson(),
    };
  }

  public setPaused(paused: boolean): void {
    this.paused = paused;
    this.emitTelemetry(true);
  }

  public setDaysPerSecond(daysPerSecond: number): void {
    this.daysPerSecond = Math.max(0.0001, Math.min(2000, daysPerSecond));
    this.emitTelemetry(true);
  }

  public loadScenario(scenario: ScenarioKind): void {
    this.scenario = scenario;
    const maxP = this.renderer.profile.budget.maxParticles;
    const budget = scenario === ScenarioKind.CollidingGalaxies ? Math.min(30_000, maxP) : maxP;
    this.sim.setMaxParticles(budget);
    this.sim.loadScenario(scenario);
    this.selectedBodyId = null;
    this.pendingPlaceKind = null;
    this.activePreview = null;
    this.autoOrbitAnchorAu = null;
    this.hoverPreviewPosAu = null;
    this.slingshotAnchorAu = null;
    this.draggingBodyId = null;
    this.dragActive = false;
    this.recentEvent = null;
    this.challenges.onScenarioReset();
    this.seedGpuScenarioParticles(scenario);
    this.camera.setState({ focusOriginAu: { x: 0, y: 0, z: 0 }, followedBodyId: null });
    // Frame each scenario at a comfortable viewing radius.
    const camDistance =
      scenario === ScenarioKind.BinaryPulsarInspiral
        ? 0.006
        : scenario === ScenarioKind.RocheTidalShredding
          ? 0.006
          : scenario === ScenarioKind.EinsteinsRelativityLab
            ? 0.25
            : scenario === ScenarioKind.MassiveVsCompact
              ? 8.0
              : scenario === ScenarioKind.CollidingGalaxies
                ? 34.0
                : 22.0;
    this.camera.setState({ distanceAu: camDistance });
    this.zoomTargetDistanceAu = null;
    if (this.flightMode === FlightMode.Spaceship) {
      this.spaceship.enterFromOrbitCamera({ x: 0, y: 0, z: 0 }, camDistance, 0, 0.5);
    }
    this.emitTelemetry(true);
  }

  public resetScenario(): void {
    this.loadScenario(this.scenario);
  }

  public syncLiveSolarSystemDate(): void {
    const jdUtc = 2_440_587.5 + Date.now() / 86_400_000;
    this.scenario = ScenarioKind.OurSolarSystem;
    this.sim.setMaxParticles(this.renderer.profile.budget.maxParticles);
    this.sim.loadSolarSystemAtJd(jdUtc);
    this.selectedBodyId = null;
    this.pendingPlaceKind = null;
    this.activePreview = null;
    this.autoOrbitAnchorAu = null;
    this.hoverPreviewPosAu = null;
    this.slingshotAnchorAu = null;
    this.draggingBodyId = null;
    this.dragActive = false;
    this.recentEvent = null;
    this.seedGpuScenarioParticles(ScenarioKind.OurSolarSystem);
    this.camera.setState({
      focusOriginAu: { x: 0, y: 0, z: 0 },
      followedBodyId: null,
      distanceAu: 22.0,
    });
    this.zoomTargetDistanceAu = null;
    this.emitTelemetry(true);
  }

  public setRelativityMode(mode: RelativityMode): void {
    this.relativityMode = mode;
    this.sim.setRelativityMode(mode);
    this.emitTelemetry(true);
  }

  public setSpeedOfLightScale(scale: number): void {
    this.speedOfLightScale = scale;
    this.sim.setSpeedOfLightScale(scale);
    this.emitTelemetry(true);
  }

  public setScaleMode(mode: VisualScaleMode): void {
    this.scaleMode = mode;
    this.emitTelemetry(true);
  }

  public setPlacementMode(mode: PlacementMode): void {
    this.placementMode = mode;
    this.autoOrbitAnchorAu = null;
    this.hoverPreviewPosAu = null;
    this.slingshotAnchorAu = null;
    this.activePreview = null;
    this.emitTelemetry(true);
  }

  public setRetrogradePlacement(retrograde: boolean): void {
    this.retrogradePlacement = retrograde;
    this.emitTelemetry(true);
  }

  public setBalanceRecoil(balance: boolean): void {
    this.balanceRecoil = balance;
    this.emitTelemetry(true);
  }

  public setRapidFirePlacement(enabled: boolean): void {
    this.rapidFirePlacement = enabled;
    this.emitTelemetry(true);
  }

  public armPlacement(kind: BodyKind | null): void {
    this.pendingPlaceKind = kind;
    this.activePreview = null;
    this.autoOrbitAnchorAu = null;
    this.hoverPreviewPosAu = null;
    this.slingshotAnchorAu = null;
    this.emitTelemetry(true);
  }

  public selectBody(id: number | null): void {
    this.selectedBodyId = id;
    if (id !== null) {
      this.camera.followBody(id);
      this.updateFollowedOrigin();
    }
    this.emitTelemetry(true);
  }

  /**
   * Select a body and smoothly zoom to within `targetDistanceKm` (default `1,000,000 km`).
   */
  public focusAndZoomToBody(id: number, targetDistanceKm = 1_000_000): void {
    this.selectedBodyId = id;
    const targetPos = this.sim.getBodyPosition(id);
    if (targetPos === null) {
      return;
    }
    this.sim.syncRenderBuffers(targetPos);
    const ids = this.sim.getBodyIdsView();
    const buf = this.sim.getBodyBufferView();
    let physRadiusAu = 0;

    for (let i = 0; i < ids.length; i += 1) {
      if (ids[i] === id) {
        const base = i * BODY_BUFFER_STRIDE;
        physRadiusAu = buf[base + 3] ?? 0;
        break;
      }
    }

    const targetDistAu = Math.max(
      ONE_MILLION_KM_AU * 0.25,
      physRadiusAu + Math.max(0, targetDistanceKm) / AU_KM,
    );

    if (this.flightMode === FlightMode.Spaceship) {
      this.spaceship.warpNearTarget(targetPos, targetDistAu);
    } else {
      this.camera.followBody(id);
      this.camera.setState({ focusOriginAu: targetPos });
      this.zoomTargetDistanceAu = targetDistAu;
    }
    this.emitTelemetry(true);
  }

  public setFlightMode(mode: FlightMode): void {
    if (this.flightMode === mode) {
      return;
    }
    this.flightMode = mode;
    this.zoomTargetDistanceAu = null;
    if (mode === FlightMode.Spaceship) {
      this.pendingPlaceKind = null;
      this.activePreview = null;
      this.autoOrbitAnchorAu = null;
      this.hoverPreviewPosAu = null;
      this.slingshotAnchorAu = null;
      this.draggingBodyId = null;
      this.dragActive = false;
      const cam = this.camera.getState();
      this.camera.setEnabled(false);
      this.spaceship.enterFromOrbitCamera(
        cam.focusOriginAu,
        cam.distanceAu,
        cam.yawRad,
        cam.pitchRad,
      );
      this.spaceship.bind(this.container);
    } else {
      const shipPos = this.spaceship.getPosition();
      this.spaceship.unbind();
      this.spaceship.exit();
      this.camera.setEnabled(true);
      this.camera.setState({
        focusOriginAu: shipPos,
        distanceAu: Math.max(0.02, this.camera.getState().distanceAu * 0.6),
      });
    }
    this.emitTelemetry(true);
  }

  public setSpaceshipCruiseSpeed(auPerSec: number): void {
    this.spaceship.setCruiseSpeedAuPerSec(auPerSec);
    this.emitTelemetry(true);
  }

  public setSpaceshipThrust(forward: number, strafe: number, vertical: number): void {
    this.spaceship.setVirtualThrust(forward, strafe, vertical);
  }

  public brakeSpaceship(): void {
    this.spaceship.brake();
  }

  public resetPerformanceSettings(): void {
    clearPersistedPerformanceSettings();
    const defaults = this.perfGuard.reset(this.baseBudget);
    this.applyPerformanceSettings(defaults, false);
  }

  public resetChallenges(): void {
    this.challenges.resetProgress();
    this.emitTelemetry(true);
  }

  public setInvertControls(invert: boolean): void {
    this.invertControls = invert;
    this.camera.setInvertControls(invert);
    this.spaceship.setInvertControls(invert);
    try {
      if (typeof localStorage !== 'undefined') {
        localStorage.setItem('gravitation.controls.invert.v1', invert ? '1' : '0');
      }
    } catch {
      // Ignore storage quota or private-mode errors.
    }
    this.emitTelemetry(true);
  }

  public removeSelectedBody(): void {
    if (this.selectedBodyId === null) {
      return;
    }
    const id = this.selectedBodyId;
    if (this.draggingBodyId === id) {
      this.draggingBodyId = null;
      this.dragActive = false;
    }
    if (this.camera.getState().followedBodyId === id) {
      this.camera.followBody(null);
    }
    this.sim.removeBody(id);
    this.selectedBodyId = null;
    this.emitTelemetry(true);
  }

  public followBody(id: number | null): void {
    this.camera.followBody(id);
    this.updateFollowedOrigin();
    this.emitTelemetry(true);
  }

  /**
   * Recenter the orbit camera onto the mass-weighted gravitational center of mass
   * (barycenter) of all bodies currently in the simulation.
   */
  public recenterOnCenterOfMass(): void {
    const diag = this.sim.getDiagnostics();
    let centerOfMass: Vec3Data;
    if (diag.totalMass > 0) {
      centerOfMass = { ...diag.barycenter };
      this.sim.syncRenderBuffers(centerOfMass);
    } else {
      this.sim.syncRenderBuffers({ x: 0, y: 0, z: 0 });
      const rawBuf = this.sim.getBodyBufferView();
      const rawCount = Math.floor(rawBuf.length / BODY_BUFFER_STRIDE);
      let cx = 0;
      let cy = 0;
      let cz = 0;
      for (let i = 0; i < rawCount; i += 1) {
        const base = i * BODY_BUFFER_STRIDE;
        cx += rawBuf[base] ?? 0;
        cy += rawBuf[base + 1] ?? 0;
        cz += rawBuf[base + 2] ?? 0;
      }
      centerOfMass =
        rawCount === 0
          ? { x: 0, y: 0, z: 0 }
          : { x: cx / rawCount, y: cy / rawCount, z: cz / rawCount };
      this.sim.syncRenderBuffers(centerOfMass);
    }

    const buf = this.sim.getBodyBufferView();
    const count = Math.floor(buf.length / BODY_BUFFER_STRIDE);
    let minSafeDist = 0;
    for (let i = 0; i < count; i += 1) {
      const base = i * BODY_BUFFER_STRIDE;
      const dx = buf[base] ?? 0;
      const dy = buf[base + 1] ?? 0;
      const dz = buf[base + 2] ?? 0;
      const radius = buf[base + 3] ?? 0;
      if (Math.hypot(dx, dy, dz) < radius * 3.0) {
        minSafeDist = Math.max(minSafeDist, radius * 4.0);
      }
    }

    this.zoomTargetDistanceAu = null;
    this.camera.followBody(null);
    const currentDist = this.camera.getState().distanceAu;
    this.camera.setState({
      focusOriginAu: centerOfMass,
      ...(currentDist < minSafeDist ? { distanceAu: minSafeDist } : {}),
    });
    this.emitTelemetry(true);
  }

  public setSpacePanActive(active: boolean): boolean {
    if (this.flightMode === FlightMode.Spaceship) {
      this.camera.setSpacePanActive(false);
      return false;
    }
    return this.camera.setSpacePanActive(active);
  }

  public getOverlays(): OverlaySettings {
    return { ...this.overlays };
  }

  public setOverlays(next: Partial<OverlaySettings>): void {
    this.overlays = { ...this.overlays, ...next };
    this.emitTelemetry(true);
  }

  public setCameraView(state: Partial<CameraState>): void {
    this.camera.setState(state);
    this.emitTelemetry(true);
  }

  public setTopDownView(): void {
    this.camera.setTopDownView();
  }

  public setSpacetime3DView(): void {
    this.camera.setSpacetime3DView();
  }

  public zoomByFactor(factor: number): void {
    this.camera.zoomByFactor(factor);
  }

  public orbitCamera(deltaYawRad: number, deltaPitchRad: number): void {
    this.camera.orbitBy(deltaYawRad, deltaPitchRad);
  }

  public panCamera(dxPx: number, dyPx: number): void {
    this.camera.panByScreenPixels(dxPx, dyPx);
  }

  public setAudioEnabled(enabled: boolean): void {
    this.audio.setEnabled(enabled);
    this.emitTelemetry(true);
  }

  public isAudioEnabled(): boolean {
    return this.audio.isEnabled();
  }

  public dispose(): void {
    this.stopLoop();
    this.resizeObserver.disconnect();
    document.removeEventListener('visibilitychange', this.handleVisibilityChange);
    this.audio.dispose();
    this.spaceship.unbind();
    this.camera.dispose();
    this.renderer.dispose();
    this.sim.dispose();
    this.listeners.clear();
  }
}
