import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { FlightMode, PlacementMode, ScenarioKind, VisualScaleMode } from '@gravitation/engine';
import { GravitationStore } from '../state/gravitation.store';
import { SCENARIO_OPTIONS } from '../state/telemetry-format';

@Component({
  selector: 'app-top-bar',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (store.telemetry(); as t) {
      <header class="top-bar" role="toolbar" aria-label="Simulation controls">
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
            {{ t.placementMode === placementEnum.AutoOrbit ? 'Auto-Orbit' : 'Slingshot' }}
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
            [class.active]="t.flightMode === flightEnum.Spaceship"
            [attr.aria-pressed]="t.flightMode === flightEnum.Spaceship"
            (click)="store.toggleFlightMode()"
          >
            {{ t.flightMode === flightEnum.Spaceship ? 'Exit Fly' : 'Fly (V)' }}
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
        </div>

        <div class="hud-panel gpu-badge mono" aria-live="polite">
          {{ store.gpuBadge() }}
        </div>
      </header>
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
        background: rgba(14, 22, 40, 0.85);
        color: var(--text-primary);
      }

      .gpu-badge {
        padding: 6px 10px;
        font-size: 11px;
        color: var(--text-secondary);
        pointer-events: auto;
      }

      .sr-only {
        position: absolute;
        width: 1px;
        height: 1px;
        overflow: hidden;
        clip-path: inset(50%);
      }

      @media (pointer: coarse) {
        .scenario-select {
          min-height: 46px;
          font-size: 14px;
        }
      }
    `,
  ],
})
export class TopBarComponent {
  protected readonly store = inject(GravitationStore);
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

  protected onScenarioChange(event: Event): void {
    const select = event.target as HTMLSelectElement;
    const kind = Number(select.value) as ScenarioKind;
    this.store.loadScenario(kind);
  }
}
