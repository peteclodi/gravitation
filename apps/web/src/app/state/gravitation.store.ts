import { computed, Injectable, signal } from '@angular/core';
import type { GravitationEngine } from '@gravitation/engine';
import {
  BodyKind,
  CatalogTab,
  CELESTIAL_CATALOG,
  FlightMode,
  getCatalogEntry,
  GraphicsBackend,
  ParticleComputeMode,
  PlacementMode,
  RelativityMode,
  ScenarioKind,
  VisualScaleMode,
  type BodySnapshot,
  type CatalogEntry,
  type EngineTelemetry,
  type OverlaySettings,
  type ProjectedBodyBounds,
  type WasmDiagnosticsHandle,
} from '@gravitation/engine/core';
import {
  auPerDayToKmPerSec,
  auToKm,
  classifyEarthClimate,
  formatOrbitClassification,
  formatScientific,
  formatSimTime,
  type ClimateStatus,
} from './telemetry-format';
import { WASM_BUILD_HASH } from './wasm-version';

export interface PreviewPillView {
  readonly label: string;
  readonly colorHex: string;
  readonly detail: string;
  readonly snapped: boolean;
}

export interface ConservationView {
  readonly simTime: string;
  readonly energyDrift: string;
  readonly momentumMag: string;
  readonly angularMag: string;
  readonly gwStrain: string;
}

export interface BodyInspectorView {
  readonly body: BodySnapshot;
  readonly entry: CatalogEntry;
  readonly speedKmS: string;
  readonly radiusDisplay: string;
  readonly massDisplay: string;
  readonly tempDisplay: string;
  readonly climate: ClimateStatus | null;
  readonly dilationRate: string;
  readonly properTime: string;
  readonly isFollowed: boolean;
}

export interface ClockComparisonRow {
  readonly id: number;
  readonly label: string;
  readonly rate: string;
  readonly lag: string;
  readonly isProbe: boolean;
}

export interface RosterItemView {
  readonly id: number;
  readonly name: string;
  readonly shortName: string;
  readonly accentHex: string;
  readonly massDisplay: string;
  readonly isSelected: boolean;
  readonly isFollowed: boolean;
}

@Injectable({ providedIn: 'root' })
export class GravitationStore {
  private engine: GravitationEngine | null = null;
  private unsubscribe: (() => void) | null = null;

  public readonly telemetry = signal<EngineTelemetry | null>(null);
  public readonly loading = signal<boolean>(true);
  public readonly errorMessage = signal<string | null>(null);
  public readonly activeTab = signal<CatalogTab>(CatalogTab.StarsAndWorlds);
  public readonly labOpen = signal<boolean>(false);
  public readonly challengesOpen = signal<boolean>(false);
  public readonly controlsOpen = signal<boolean>(false);
  public readonly rosterOpen = signal<boolean>(
    typeof window !== 'undefined' ? window.innerWidth > 1024 && window.innerHeight > 540 : true,
  );
  public readonly dockCollapsed = signal<boolean>(false);

  private isCompactViewport(): boolean {
    return (
      typeof window !== 'undefined' && (window.innerWidth <= 1024 || window.innerHeight <= 540)
    );
  }

  public readonly challengesBadge = computed<string>(() => {
    const c = this.telemetry()?.challenges;
    if (c === undefined) {
      return 'Challenges 0/5';
    }
    return `Challenges ${c.completedCount}/${c.totalCount}`;
  });

  public readonly tabEntries = computed<readonly CatalogEntry[]>(() => {
    const tab = this.activeTab();
    return CELESTIAL_CATALOG.filter((entry) => entry.tab === tab);
  });

  public readonly armedEntry = computed<CatalogEntry | null>(() => {
    const kind = this.telemetry()?.pendingPlaceKind ?? null;
    return kind !== null ? getCatalogEntry(kind) : null;
  });

  public readonly gpuBadge = computed<string>(() => {
    const t = this.telemetry();
    if (t === null) {
      return 'Probing GPU…';
    }
    const backendLabel =
      t.particleComputeMode === ParticleComputeMode.WebGpuCompute
        ? 'WebGPU Compute'
        : t.gpuProfile.backend === GraphicsBackend.WebGPU
          ? 'WebGPU'
          : 'WebGL2';
    return `${backendLabel} · ${t.gpuProfile.budget.label} · ${Math.round(t.fps)} FPS`;
  });

  public readonly rosterItems = computed<readonly RosterItemView[]>(() => {
    const t = this.telemetry();
    if (t === null) {
      return [];
    }
    return t.bodies.map((b) => {
      const entry = getCatalogEntry(b.kind);
      const massDisplay =
        b.massSolar >= 0.01
          ? `${b.massSolar.toFixed(1)} M☉`
          : b.massSolar > 0
            ? `${(b.massSolar / 3.003_489_6e-6).toFixed(1)} M⊕`
            : 'probe';
      return {
        id: b.id,
        name: entry.name,
        shortName: entry.shortName,
        accentHex: entry.accentHex,
        massDisplay,
        isSelected: t.selectedBodyId === b.id,
        isFollowed: t.followedBodyId === b.id,
      };
    });
  });

  public readonly clockComparison = computed<readonly ClockComparisonRow[]>(() => {
    const t = this.telemetry();
    if (t === null || t.bodies.length === 0) {
      return [];
    }
    const simTime = t.diagnostics.timeDays;
    const sorted = [...t.bodies].sort((a, b) => {
      const aProbe = a.kind === BodyKind.AtomicClockProbe ? 0 : 1;
      const bProbe = b.kind === BodyKind.AtomicClockProbe ? 0 : 1;
      if (aProbe !== bProbe) {
        return aProbe - bProbe;
      }
      return a.properTimeRate - b.properTimeRate;
    });
    return sorted.slice(0, 3).map((b) => {
      const entry = getCatalogEntry(b.kind);
      const lagDays = Math.max(0, simTime - b.properTimeDays);
      return {
        id: b.id,
        label: `${entry.shortName} #${b.id}`,
        rate: b.properTimeRate.toFixed(6),
        lag: formatSimTime(lagDays),
        isProbe: b.kind === BodyKind.AtomicClockProbe,
      };
    });
  });

  public readonly previewPill = computed<PreviewPillView | null>(() => {
    const preview = this.telemetry()?.activePreview ?? null;
    if (preview === null) {
      return null;
    }
    const info = formatOrbitClassification(preview.classification);
    const el = preview.elements;
    const detail =
      el !== null
        ? `e=${el.eccentricity.toFixed(2)}${Number.isFinite(el.periodDays) ? ` · T=${formatSimTime(el.periodDays)}` : ''}`
        : '';
    return {
      label: info.label,
      colorHex: info.colorHex,
      detail,
      snapped: el?.snappedToCircular === true,
    };
  });

  public readonly conservationView = computed<ConservationView | null>(() => {
    const d = this.telemetry()?.diagnostics ?? null;
    if (d === null) {
      return null;
    }
    const pMag = Math.hypot(d.linearMomentum.x, d.linearMomentum.y, d.linearMomentum.z);
    const lMag = Math.hypot(d.angularMomentum.x, d.angularMomentum.y, d.angularMomentum.z);
    const gwMag = Math.hypot(d.hPlus, d.hCross);
    return {
      simTime: formatSimTime(d.timeDays),
      energyDrift: formatScientific(d.relativeEnergyDrift, 2),
      momentumMag: formatScientific(pMag, 2),
      angularMag: formatScientific(lMag, 2),
      gwStrain: formatScientific(gwMag, 2),
    };
  });

  public readonly inspectorView = computed<BodyInspectorView | null>(() => {
    const t = this.telemetry();
    if (t === null || t.selectedBodyId === null) {
      return null;
    }
    const body = t.bodies.find((b) => b.id === t.selectedBodyId);
    if (body === undefined) {
      return null;
    }
    const entry = getCatalogEntry(body.kind);
    const speedAuDay = Math.hypot(body.velocity.x, body.velocity.y, body.velocity.z);
    const speedKmS = `${auPerDayToKmPerSec(speedAuDay).toFixed(2)} km/s`;
    const radiusKm = auToKm(body.radiusAu);
    const radiusDisplay =
      radiusKm >= 1000
        ? `${Math.round(radiusKm).toLocaleString()} km`
        : `${radiusKm.toFixed(1)} km`;
    const massDisplay =
      body.massSolar >= 0.01
        ? `${body.massSolar.toFixed(2)} M☉`
        : body.massSolar > 0
          ? `${(body.massSolar / 3.003_489_6e-6).toFixed(3)} M⊕`
          : '≈ 0 (test)';
    const tempDisplay = `${Math.round(body.effectiveTempK).toLocaleString()} K`;
    const climate = body.kind === BodyKind.Earth ? classifyEarthClimate(body.effectiveTempK) : null;

    return {
      body,
      entry,
      speedKmS,
      radiusDisplay,
      massDisplay,
      tempDisplay,
      climate,
      dilationRate: body.properTimeRate.toFixed(9),
      properTime: formatSimTime(body.properTimeDays),
      isFollowed: t.followedBodyId === body.id,
    };
  });

  public async mount(container: HTMLElement): Promise<void> {
    this.dispose();
    this.loading.set(true);
    this.errorMessage.set(null);
    try {
      const wasmUrl = new URL(
        `wasm/gravitation_wasm_bg.wasm?v=${WASM_BUILD_HASH}`,
        document.baseURI,
      );
      const { GravitationEngine: EngineClass } = await import('@gravitation/engine');
      const engine = await EngineClass.mount(container, {
        initialScenario: ScenarioKind.OurSolarSystem,
        wasmUrl,
      });
      this.engine = engine;
      let lastSelectedBodyId: number | null = null;
      this.unsubscribe = engine.subscribeTelemetry((snapshot) => {
        if (snapshot.selectedBodyId !== null && snapshot.selectedBodyId !== lastSelectedBodyId) {
          this.challengesOpen.set(false);
          if (this.isCompactViewport()) {
            this.labOpen.set(false);
            this.controlsOpen.set(false);
            this.rosterOpen.set(false);
          }
        }
        lastSelectedBodyId = snapshot.selectedBodyId;
        this.telemetry.set(snapshot);
      });
      this.loading.set(false);
    } catch (err: unknown) {
      const message =
        err instanceof Error
          ? err.message
          : 'Unable to initialize physics engine or graphics context.';
      this.errorMessage.set(message);
      this.loading.set(false);
    }
  }

  public dispose(): void {
    this.unsubscribe?.();
    this.unsubscribe = null;
    this.engine?.dispose();
    this.engine = null;
  }

  public getActiveCanvas(): HTMLCanvasElement | null {
    return this.engine?.getActiveCanvas() ?? null;
  }

  public getProjectedBodyBounds(): readonly ProjectedBodyBounds[] {
    return this.engine?.getProjectedBodyBounds() ?? [];
  }

  public getWasmDiagnosticsHandle(): WasmDiagnosticsHandle | null {
    return this.engine?.getWasmDiagnosticsHandle() ?? null;
  }

  public setActiveTab(tab: CatalogTab): void {
    this.activeTab.set(tab);
  }

  public toggleLab(): void {
    this.labOpen.update((open) => {
      const next = !open;
      if (next) {
        this.challengesOpen.set(false);
        this.controlsOpen.set(false);
        if (typeof window !== 'undefined' && window.innerWidth < 1200) {
          this.rosterOpen.set(false);
        }
        if (this.isCompactViewport()) {
          this.closeInspector();
        }
      }
      return next;
    });
  }

  public closeLab(): void {
    this.labOpen.set(false);
  }

  public toggleChallenges(): void {
    this.challengesOpen.update((open) => {
      const next = !open;
      if (next) {
        this.labOpen.set(false);
        this.controlsOpen.set(false);
        this.closeInspector();
        if (this.isCompactViewport()) {
          this.rosterOpen.set(false);
        }
      }
      return next;
    });
  }

  public closeChallenges(): void {
    this.challengesOpen.set(false);
  }

  public toggleControls(): void {
    this.controlsOpen.update((open) => {
      const next = !open;
      if (next && this.isCompactViewport()) {
        this.labOpen.set(false);
        this.challengesOpen.set(false);
        this.rosterOpen.set(false);
        this.closeInspector();
      }
      return next;
    });
  }

  public closeControls(): void {
    this.controlsOpen.set(false);
  }

  public toggleRoster(): void {
    this.rosterOpen.update((open) => {
      const next = !open;
      if (next && this.isCompactViewport()) {
        this.labOpen.set(false);
        this.challengesOpen.set(false);
        this.controlsOpen.set(false);
        this.closeInspector();
      }
      return next;
    });
  }

  public closeRoster(): void {
    this.rosterOpen.set(false);
  }

  public toggleDockCollapsed(): void {
    this.dockCollapsed.update((collapsed) => !collapsed);
  }

  public resetChallenges(): void {
    this.engine?.resetChallenges();
  }

  public togglePaused(): void {
    const t = this.telemetry();
    if (t !== null) {
      this.engine?.setPaused(!t.paused);
    }
  }

  public setDaysPerSecond(daysPerSecond: number): void {
    this.engine?.setDaysPerSecond(daysPerSecond);
  }

  public loadScenario(scenario: ScenarioKind): void {
    this.engine?.loadScenario(scenario);
  }

  public resetScenario(): void {
    this.engine?.resetScenario();
  }

  public setRelativityMode(mode: RelativityMode): void {
    this.engine?.setRelativityMode(mode);
  }

  public setSpeedOfLightScale(scale: number): void {
    this.engine?.setSpeedOfLightScale(scale);
  }

  public toggleScaleMode(): void {
    const t = this.telemetry();
    if (t !== null) {
      this.engine?.setScaleMode(
        t.scaleMode === VisualScaleMode.Exhibit
          ? VisualScaleMode.TrueScale
          : VisualScaleMode.Exhibit,
      );
    }
  }

  public setPlacementMode(mode: PlacementMode): void {
    this.engine?.setPlacementMode(mode);
  }

  public togglePlacementMode(): void {
    const t = this.telemetry();
    if (t !== null) {
      const next =
        t.placementMode === PlacementMode.AutoOrbit
          ? PlacementMode.FreeDrop
          : t.placementMode === PlacementMode.FreeDrop
            ? PlacementMode.Slingshot
            : PlacementMode.AutoOrbit;
      this.engine?.setPlacementMode(next);
    }
  }

  public toggleRetrograde(): void {
    const t = this.telemetry();
    if (t !== null) {
      this.engine?.setRetrogradePlacement(!t.retrogradePlacement);
    }
  }

  public armPlacement(kind: BodyKind | null): void {
    const current = this.telemetry()?.pendingPlaceKind ?? null;
    this.engine?.armPlacement(current === kind ? null : kind);
  }

  public toggleOverlay(key: keyof OverlaySettings): void {
    const current = this.engine?.getOverlays();
    if (current === undefined) {
      return;
    }
    const val = current[key];
    if (typeof val === 'boolean') {
      this.engine?.setOverlays({ [key]: !val });
    }
  }

  public setGwRippleAmplitude(amplitude: number): void {
    this.engine?.setOverlays({ gwRippleAmplitude: amplitude });
  }

  public toggleAudio(): void {
    const t = this.telemetry();
    if (t !== null) {
      this.engine?.setAudioEnabled(!t.audioEnabled);
    }
  }

  public zoomToBody(id: number): void {
    this.engine?.focusAndZoomToBody(id, 1_000_000);
    if (this.isCompactViewport()) {
      this.rosterOpen.set(false);
    }
  }

  public zoomSelectedToOneMillionKm(): void {
    const id = this.telemetry()?.selectedBodyId ?? null;
    if (id !== null) {
      this.engine?.focusAndZoomToBody(id, 1_000_000);
    }
  }

  public toggleFlightMode(): void {
    const t = this.telemetry();
    if (t !== null) {
      this.engine?.setFlightMode(
        t.flightMode === FlightMode.Spaceship ? FlightMode.OrbitCamera : FlightMode.Spaceship,
      );
    }
  }

  public setSpaceshipCruiseSpeed(auPerSec: number): void {
    this.engine?.setSpaceshipCruiseSpeed(auPerSec);
  }

  public setSpaceshipThrust(forward: number, strafe: number, vertical: number): void {
    this.engine?.setSpaceshipThrust(forward, strafe, vertical);
  }

  public brakeSpaceship(): void {
    this.engine?.brakeSpaceship();
  }

  public resetPerformanceSettings(): void {
    this.engine?.resetPerformanceSettings();
  }

  public toggleInvertControls(): void {
    const t = this.telemetry();
    if (t !== null) {
      this.engine?.setInvertControls(!t.invertControls);
    }
  }

  public toggleRapidFire(): void {
    const t = this.telemetry();
    if (t !== null) {
      this.engine?.setRapidFirePlacement(!t.rapidFirePlacement);
    }
  }

  public followSelected(): void {
    const t = this.telemetry();
    if (t === null || t.selectedBodyId === null) {
      return;
    }
    const next = t.followedBodyId === t.selectedBodyId ? null : t.selectedBodyId;
    this.engine?.followBody(next);
  }

  public closeInspector(): void {
    this.engine?.selectBody(null);
  }

  public removeSelected(): void {
    this.engine?.removeSelectedBody();
  }

  public setTopDownView(): void {
    this.engine?.setTopDownView();
  }

  public setSpacetime3DView(): void {
    this.engine?.setSpacetime3DView();
  }

  public recenterOnCenterOfMass(): void {
    this.engine?.recenterOnCenterOfMass();
  }

  public syncLiveSolarSystemDate(): void {
    this.engine?.syncLiveSolarSystemDate();
  }

  public setSpacePanActive(active: boolean): boolean {
    return this.engine?.setSpacePanActive(active) ?? false;
  }

  public orbitCamera(deltaYawRad: number, deltaPitchRad: number): void {
    this.engine?.orbitCamera(deltaYawRad, deltaPitchRad);
  }

  public panCamera(dxPx: number, dyPx: number): void {
    this.engine?.panCamera(dxPx, dyPx);
  }

  public zoomCamera(factor: number): void {
    this.engine?.zoomByFactor(factor);
  }
}
