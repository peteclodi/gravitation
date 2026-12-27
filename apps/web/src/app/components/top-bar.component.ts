import {
  afterNextRender,
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  inject,
  OnDestroy,
  viewChild,
} from '@angular/core';
import { RouterLink } from '@angular/router';
import { FlightMode, PlacementMode, ScenarioKind, VisualScaleMode } from '@gravitation/engine/core';
import { GravitationStore } from '../state/gravitation.store';
import { PwaUpdateService } from '../state/pwa-update.service';
import { SCENARIO_OPTIONS } from '../state/telemetry-format';
import { HelpShortcutsComponent } from './help-shortcuts.component';

@Component({
  selector: 'app-top-bar',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, HelpShortcutsComponent],
  template: `
    @if (store.telemetry(); as t) {
      <div #desktopBar class="top-bar desktop-bar" role="toolbar" aria-label="Simulation controls">
        <div class="hud-panel group">
          <span class="brand">GRAVITATION</span>
          <label class="sr-only" for="scenario-select">Scenario preset</label>
          <select
            id="scenario-select"
            class="scenario-select"
            [value]="t.scenario"
            (change)="onScenarioChange($event)"
          >
            @for (opt of scenarios; track opt.kind) {
              <option [value]="opt.kind">{{ opt.label }}</option>
            }
          </select>
          <button
            type="button"
            class="hud-btn"
            [class.active]="t.paused"
            (click)="store.togglePaused()"
          >
            {{ t.paused ? 'Play' : 'Pause' }}
          </button>
          <button type="button" class="hud-btn" (click)="store.resetScenario()">Reset</button>
        </div>

        <div class="hud-panel group">
          @for (warp of warpPresets; track warp.daysPerSec) {
            <button
              type="button"
              class="hud-btn mono"
              [class.active]="isActiveWarp(t.daysPerSecond, warp.daysPerSec)"
              (click)="store.setDaysPerSecond(warp.daysPerSec)"
            >
              {{ warp.label }}
            </button>
          }
        </div>

        <div class="hud-panel group">
          <button
            type="button"
            class="hud-btn"
            [class.active]="t.placementMode === placementEnum.AutoOrbit"
            (click)="store.togglePlacementMode()"
          >
            {{ placementLabel(t.placementMode) }}
          </button>
          <button
            type="button"
            class="hud-btn"
            [class.active]="t.retrogradePlacement"
            (click)="store.toggleRetrograde()"
          >
            {{ t.retrogradePlacement ? 'Retro' : 'Prograde' }}
          </button>
          <button
            type="button"
            class="hud-btn"
            [class.active]="t.scaleMode === scaleEnum.TrueScale"
            (click)="store.toggleScaleMode()"
          >
            {{ t.scaleMode === scaleEnum.Exhibit ? 'Exhibit Scale' : '1:1 Scale' }}
          </button>
          <button type="button" class="hud-btn" (click)="store.setTopDownView()">2D</button>
          <button type="button" class="hud-btn" (click)="store.setSpacetime3DView()">3D</button>
          <button
            type="button"
            class="hud-btn"
            title="Zoom in (+)"
            aria-label="Zoom in"
            (click)="store.zoomCamera(0.85)"
          >
            +
          </button>
          <button
            type="button"
            class="hud-btn"
            title="Zoom out (-)"
            aria-label="Zoom out"
            (click)="store.zoomCamera(1.18)"
          >
            −
          </button>
          <button
            type="button"
            class="hud-btn"
            title="Center on gravitational center of mass (R / Home)"
            (click)="store.recenterOnCenterOfMass()"
          >
            Recenter
          </button>
          <button
            type="button"
            class="hud-btn"
            [class.active]="t.flightMode === flightEnum.Spaceship"
            [attr.aria-pressed]="t.flightMode === flightEnum.Spaceship"
            (click)="store.toggleFlightMode()"
          >
            {{ t.flightMode === flightEnum.Spaceship ? 'Exit Fly' : 'Fly (V)' }}
          </button>
          <button
            type="button"
            class="hud-btn"
            [class.active]="store.rosterOpen()"
            (click)="store.toggleRoster()"
          >
            Objects ({{ t.bodyCount }})
          </button>
          <button
            type="button"
            class="hud-btn"
            [class.active]="store.labOpen()"
            (click)="store.toggleLab()"
          >
            Lab
          </button>
          <button
            type="button"
            class="hud-btn"
            [class.active]="store.challengesOpen()"
            [attr.aria-pressed]="store.challengesOpen()"
            (click)="store.toggleChallenges()"
          >
            {{ store.challengesBadge() }}
          </button>
          <button
            type="button"
            class="hud-btn"
            [class.active]="t.audioEnabled"
            [attr.aria-pressed]="t.audioEnabled"
            (click)="store.toggleAudio()"
          >
            {{ t.audioEnabled ? 'Audio On' : 'Audio Off' }}
          </button>
          <button
            type="button"
            class="hud-btn"
            [title]="pwaUpdate.releaseTooltip + ' — ' + pwaUpdate.statusMessage()"
            (click)="pwaUpdate.checkForUpdate()"
          >
            Update
          </button>
          <a routerLink="/downloads" class="hud-btn link-btn">Downloads</a>
        </div>

        <div class="hud-panel utility-cluster">
          <button
            type="button"
            class="release-badge mono"
            [title]="pwaUpdate.releaseTooltip + ' (click to check for updates)'"
            (click)="pwaUpdate.checkForUpdate()"
          >
            v{{ pwaUpdate.appVersion }} · {{ pwaUpdate.builtAtLabel }}
          </button>
          <span class="gpu-badge mono" aria-live="polite">{{ store.gpuBadge() }}</span>
          <app-help-shortcuts />
        </div>
      </div>

      <!-- Compact single-row mobile & tablet toolbar -->
      <div
        #mobileBar
        class="mobile-bar hud-panel"
        role="toolbar"
        aria-label="Compact simulation controls"
      >
        <button
          type="button"
          class="hud-btn compact-btn"
          [class.active]="t.paused"
          [attr.aria-label]="t.paused ? 'Play simulation' : 'Pause simulation'"
          (click)="store.togglePaused()"
        >
          {{ t.paused ? '▶' : '⏸' }}
        </button>
        <label class="sr-only" for="scenario-select-mobile">Scenario preset</label>
        <select
          id="scenario-select-mobile"
          class="scenario-select compact-select"
          [value]="t.scenario"
          (change)="onScenarioChange($event)"
        >
          @for (opt of scenarios; track opt.kind) {
            <option [value]="opt.kind">{{ opt.label }}</option>
          }
        </select>
        <button
          type="button"
          class="hud-btn compact-btn"
          [class.active]="t.placementMode === placementEnum.FreeDrop"
          (click)="store.togglePlacementMode()"
        >
          {{ placementShortLabel(t.placementMode) }}
        </button>
        <button
          type="button"
          class="hud-btn compact-btn"
          [class.active]="store.rosterOpen()"
          (click)="store.toggleRoster()"
        >
          Obj ({{ t.bodyCount }})
        </button>
        <button
          type="button"
          class="hud-btn compact-btn"
          [class.active]="store.controlsOpen()"
          [attr.aria-expanded]="store.controlsOpen()"
          aria-label="Open controls menu"
          (click)="store.toggleControls()"
        >
          ⚙
        </button>
        <app-help-shortcuts />
      </div>

      @if (store.controlsOpen()) {
        <section class="hud-panel controls-drawer" aria-label="Controls menu">
          <div class="drawer-head">
            <span class="drawer-title">Controls</span>
            <button
              type="button"
              class="hud-btn close-btn"
              aria-label="Close controls menu"
              (click)="store.closeControls()"
            >
              ✕
            </button>
          </div>

          <div class="ctrl-group">
            <span class="ctrl-label">Simulation &amp; Time Warp</span>
            <div class="ctrl-row">
              <button type="button" class="hud-btn" (click)="store.resetScenario()">Reset</button>
              @for (warp of warpPresets; track warp.daysPerSec) {
                <button
                  type="button"
                  class="hud-btn mono"
                  [class.active]="isActiveWarp(t.daysPerSecond, warp.daysPerSec)"
                  (click)="store.setDaysPerSecond(warp.daysPerSec)"
                >
                  {{ warp.label }}
                </button>
              }
            </div>
          </div>

          <div class="ctrl-group">
            <span class="ctrl-label">Placement Mode</span>
            <div class="ctrl-row">
              <button
                type="button"
                class="hud-btn"
                [class.active]="t.placementMode === placementEnum.AutoOrbit"
                (click)="store.setPlacementMode(placementEnum.AutoOrbit)"
              >
                Auto-Orbit
              </button>
              <button
                type="button"
                class="hud-btn"
                [class.active]="t.placementMode === placementEnum.FreeDrop"
                (click)="store.setPlacementMode(placementEnum.FreeDrop)"
              >
                Drop (Rest)
              </button>
              <button
                type="button"
                class="hud-btn"
                [class.active]="t.placementMode === placementEnum.Slingshot"
                (click)="store.setPlacementMode(placementEnum.Slingshot)"
              >
                Slingshot
              </button>
              <button
                type="button"
                class="hud-btn"
                [class.active]="t.retrogradePlacement"
                (click)="store.toggleRetrograde()"
              >
                {{ t.retrogradePlacement ? 'Retro' : 'Prograde' }}
              </button>
            </div>
          </div>

          <div class="ctrl-group">
            <span class="ctrl-label">Camera &amp; View</span>
            <div class="ctrl-row">
              <button
                type="button"
                class="hud-btn"
                [class.active]="t.scaleMode === scaleEnum.TrueScale"
                (click)="store.toggleScaleMode()"
              >
                {{ t.scaleMode === scaleEnum.Exhibit ? 'Exhibit Scale' : '1:1 Scale' }}
              </button>
              <button type="button" class="hud-btn" (click)="store.setTopDownView()">2D</button>
              <button type="button" class="hud-btn" (click)="store.setSpacetime3DView()">3D</button>
              <button
                type="button"
                class="hud-btn"
                title="Zoom in (+)"
                aria-label="Zoom in"
                (click)="store.zoomCamera(0.85)"
              >
                Zoom +
              </button>
              <button
                type="button"
                class="hud-btn"
                title="Zoom out (-)"
                aria-label="Zoom out"
                (click)="store.zoomCamera(1.18)"
              >
                Zoom −
              </button>
              <button
                type="button"
                class="hud-btn"
                title="Center on gravitational center of mass (R / Home)"
                (click)="store.recenterOnCenterOfMass(); store.closeControls()"
              >
                Recenter
              </button>
              <button
                type="button"
                class="hud-btn"
                [class.active]="t.flightMode === flightEnum.Spaceship"
                (click)="store.toggleFlightMode(); store.closeControls()"
              >
                {{ t.flightMode === flightEnum.Spaceship ? 'Exit Fly' : 'Fly' }}
              </button>
            </div>
          </div>

          <div class="ctrl-group">
            <span class="ctrl-label">Panels &amp; Audio</span>
            <div class="ctrl-row">
              <button
                type="button"
                class="hud-btn"
                [class.active]="store.labOpen()"
                (click)="store.toggleLab()"
              >
                Relativity Lab
              </button>
              <button
                type="button"
                class="hud-btn"
                [class.active]="store.challengesOpen()"
                (click)="store.toggleChallenges()"
              >
                {{ store.challengesBadge() }}
              </button>
              <button
                type="button"
                class="hud-btn"
                [class.active]="t.audioEnabled"
                (click)="store.toggleAudio()"
              >
                {{ t.audioEnabled ? 'Audio On' : 'Audio Off' }}
              </button>
              <a routerLink="/downloads" class="hud-btn link-btn" (click)="store.closeControls()">
                Native Apps
              </a>
            </div>
          </div>

          <div class="ctrl-group">
            <span class="ctrl-label">
              Release v{{ pwaUpdate.appVersion }} · Built {{ pwaUpdate.builtAtLabel }}
            </span>
            <div class="ctrl-row">
              <button type="button" class="hud-btn" (click)="pwaUpdate.checkForUpdate()">
                Check Update
              </button>
              <button type="button" class="hud-btn" (click)="pwaUpdate.forceRefresh()">
                Reload Latest
              </button>
            </div>
            <div class="update-status mono">{{ pwaUpdate.statusMessage() }}</div>
          </div>

          <div class="ctrl-footer mono">{{ store.gpuBadge() }}</div>
        </section>
      }
    }
  `,
  styles: [
    `
      .top-bar {
        position: fixed;
        top: max(10px, env(safe-area-inset-top));
        left: max(10px, env(safe-area-inset-left));
        right: max(10px, env(safe-area-inset-right));
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: space-between;
        gap: 8px;
        pointer-events: none;
        z-index: 20;
      }

      .group {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 6px;
        padding: 5px 8px;
        pointer-events: auto;
      }

      .brand {
        font-size: 12px;
        font-weight: 700;
        letter-spacing: 0.14em;
        color: var(--accent-cyan);
        padding: 0 6px;
      }

      .scenario-select {
        min-height: 34px;
        padding: 0 8px;
        border: 1px solid var(--border-subtle);
        border-radius: var(--radius-sm);
        background: var(--surface-control);
        color: var(--text-primary);
      }

      .utility-cluster {
        display: inline-flex;
        align-items: center;
        gap: 8px;
        padding: 4px 6px 4px 10px;
        pointer-events: auto;
      }

      .gpu-badge {
        font-size: 11px;
        color: var(--text-secondary);
      }

      .release-badge {
        padding: 3px 7px;
        border: 1px solid var(--border-subtle);
        border-radius: var(--radius-sm);
        background: var(--surface-control);
        color: var(--text-secondary);
        font-size: 10.5px;
        cursor: pointer;
        white-space: nowrap;
      }

      .release-badge:hover,
      .release-badge:focus-visible {
        border-color: var(--accent-cyan);
        color: var(--text-primary);
      }

      .link-btn {
        text-decoration: none;
      }

      .mobile-bar {
        display: none;
        position: fixed;
        top: max(8px, env(safe-area-inset-top));
        left: max(8px, env(safe-area-inset-left));
        right: max(8px, env(safe-area-inset-right));
        align-items: center;
        gap: 5px;
        padding: 4px 6px;
        z-index: 28;
      }

      .compact-btn {
        min-height: 34px;
        padding: 0 9px;
        font-size: 12px;
        flex-shrink: 0;
      }

      .compact-select {
        flex: 1;
        min-width: 0;
        min-height: 34px;
        font-size: 12px;
        padding: 0 6px;
      }

      .controls-drawer {
        position: fixed;
        top: var(--hud-top-offset, 56px);
        right: max(8px, env(safe-area-inset-right));
        width: min(320px, calc(100vw - 16px));
        max-height: calc(
          100vh - var(--hud-top-offset, 56px) - var(--hud-bottom-offset, 120px) - 8px
        );
        overflow-y: auto;
        padding: 10px 12px;
        display: flex;
        flex-direction: column;
        gap: 10px;
        z-index: 32;
      }

      .drawer-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
      }

      .drawer-title {
        font-size: 12px;
        font-weight: 700;
        letter-spacing: 0.08em;
        text-transform: uppercase;
        color: var(--accent-cyan);
      }

      .close-btn {
        min-height: 28px;
        padding: 0 8px;
      }

      .ctrl-group {
        display: flex;
        flex-direction: column;
        gap: 5px;
      }

      .ctrl-label {
        font-size: 10px;
        text-transform: uppercase;
        letter-spacing: 0.08em;
        color: var(--text-secondary);
      }

      .ctrl-row {
        display: flex;
        flex-wrap: wrap;
        gap: 5px;
      }

      .ctrl-footer {
        font-size: 10px;
        color: var(--text-secondary);
        padding-top: 4px;
        border-top: 1px solid var(--border-subtle);
        text-align: center;
      }

      .update-status {
        font-size: 10px;
        color: var(--accent-cyan);
      }

      .sr-only {
        position: absolute;
        width: 1px;
        height: 1px;
        overflow: hidden;
        clip-path: inset(50%);
      }

      @media (max-width: 1024px), (max-height: 540px) {
        .desktop-bar {
          display: none;
        }
        .mobile-bar {
          display: flex;
        }
      }
    `,
  ],
})
export class TopBarComponent implements OnDestroy {
  protected readonly store = inject(GravitationStore);
  protected readonly pwaUpdate = inject(PwaUpdateService);
  private readonly desktopBarRef = viewChild<ElementRef<HTMLElement>>('desktopBar');
  private readonly mobileBarRef = viewChild<ElementRef<HTMLElement>>('mobileBar');
  private resizeObserver: ResizeObserver | null = null;
  private readonly handleWindowResize = (): void => {
    this.syncTopOffset();
  };

  public constructor() {
    afterNextRender(() => {
      if (typeof ResizeObserver !== 'undefined') {
        this.resizeObserver = new ResizeObserver(() => this.syncTopOffset());
        const desktop = this.desktopBarRef()?.nativeElement;
        const mobile = this.mobileBarRef()?.nativeElement;
        if (desktop !== undefined) {
          this.resizeObserver.observe(desktop);
        }
        if (mobile !== undefined) {
          this.resizeObserver.observe(mobile);
        }
      }
      window.addEventListener('resize', this.handleWindowResize);
      this.syncTopOffset();
    });
  }

  public ngOnDestroy(): void {
    this.resizeObserver?.disconnect();
    this.resizeObserver = null;
    if (typeof window !== 'undefined') {
      window.removeEventListener('resize', this.handleWindowResize);
    }
  }

  private syncTopOffset(): void {
    if (typeof document === 'undefined') {
      return;
    }
    const desktopRect = this.desktopBarRef()?.nativeElement.getBoundingClientRect();
    const mobileRect = this.mobileBarRef()?.nativeElement.getBoundingClientRect();
    const activeRect =
      desktopRect !== undefined && desktopRect.height > 0
        ? desktopRect
        : mobileRect !== undefined && mobileRect.height > 0
          ? mobileRect
          : null;
    if (activeRect !== null) {
      document.documentElement.style.setProperty(
        '--hud-top-offset',
        `${Math.ceil(activeRect.bottom + 8)}px`,
      );
    }
  }
  protected readonly scenarios = SCENARIO_OPTIONS;
  protected readonly placementEnum = PlacementMode;
  protected readonly scaleEnum = VisualScaleMode;
  protected readonly flightEnum = FlightMode;
  protected readonly warpPresets = [
    { label: '0.01d/s', daysPerSec: 0.01 },
    { label: '5d/s', daysPerSec: 5 },
    { label: '30d/s', daysPerSec: 30 },
    { label: '120d/s', daysPerSec: 120 },
    { label: '1yr/s', daysPerSec: 365.25 },
  ] as const;

  protected isActiveWarp(current: number, target: number): boolean {
    return Math.abs(current - target) < Math.max(0.005, target * 0.05);
  }

  protected placementLabel(mode: PlacementMode): string {
    switch (mode) {
      case PlacementMode.AutoOrbit:
        return 'Auto-Orbit';
      case PlacementMode.FreeDrop:
        return 'Drop (Rest)';
      case PlacementMode.Slingshot:
        return 'Slingshot';
    }
  }

  protected placementShortLabel(mode: PlacementMode): string {
    switch (mode) {
      case PlacementMode.AutoOrbit:
        return 'Orbit';
      case PlacementMode.FreeDrop:
        return 'Drop';
      case PlacementMode.Slingshot:
        return 'Sling';
    }
  }

  protected onScenarioChange(event: Event): void {
    const select = event.target as HTMLSelectElement;
    const kind = Number(select.value) as ScenarioKind;
    this.store.loadScenario(kind);
  }
}
