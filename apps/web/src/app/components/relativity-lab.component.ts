import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { RelativityMode } from '@gravitation/engine/core';
import { GravitationStore } from '../state/gravitation.store';

@Component({
  selector: 'app-relativity-lab',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (store.labOpen() && store.telemetry(); as t) {
      <section
        class="hud-panel lab"
        [class.with-roster]="store.rosterOpen()"
        aria-label="Relativity Lab and Overlays"
      >
        <div class="lab-head">
          <h2>Relativity Lab &amp; Overlays</h2>
          <button
            type="button"
            class="hud-btn close-btn"
            aria-label="Close Relativity Lab"
            (click)="store.closeLab()"
          >
            ✕
          </button>
        </div>

        <div class="section">
          <div class="label">Gravity Model</div>
          <div class="btn-row">
            <button
              type="button"
              class="hud-btn"
              [class.active]="t.relativityMode === modeEnum.NewtonianOnly"
              (click)="store.setRelativityMode(modeEnum.NewtonianOnly)"
            >
              Newton
            </button>
            <button
              type="button"
              class="hud-btn"
              [class.active]="t.relativityMode === modeEnum.PostNewtonian1PN"
              (click)="store.setRelativityMode(modeEnum.PostNewtonian1PN)"
            >
              1PN EIH
            </button>
            <button
              type="button"
              class="hud-btn"
              [class.active]="t.relativityMode === modeEnum.PostNewtonianFull"
              (click)="store.setRelativityMode(modeEnum.PostNewtonianFull)"
            >
              1PN + 2.5PN
            </button>
          </div>
        </div>

        <div class="section">
          <div class="label-row">
            <label for="c-scale">Speed of Light Scale (Magnifier)</label>
            <span class="mono badge">
              {{ t.speedOfLightScale === 1 ? 'Real c' : t.speedOfLightScale.toFixed(2) + '× c' }}
            </span>
          </div>
          <input
            id="c-scale"
            type="range"
            min="0.02"
            max="1"
            step="0.02"
            [value]="t.speedOfLightScale"
            (input)="onCScaleInput($event)"
          />
          <div class="btn-row preset-row">
            @for (preset of cPresets; track preset.value) {
              <button
                type="button"
                class="hud-btn mono mini-btn"
                [class.active]="isPresetC(t.speedOfLightScale, preset.value)"
                (click)="store.setSpeedOfLightScale(preset.value)"
              >
                {{ preset.label }}
              </button>
            }
          </div>
          @if (t.speedOfLightScale < 0.99) {
            <div class="callout">
              Relativistic magnification active: precession, lensing &amp; time dilation amplified.
            </div>
          }
        </div>

        <div class="section">
          <div class="label-row">
            <label for="gw-amp">Gravitational Wave Ripples</label>
            <span class="mono badge" [class.silent]="!isGwEmitting(t.relativityMode)">
              {{ isGwEmitting(t.relativityMode) ? 'Emitting (2.5PN)' : 'Silent (Newton/1PN)' }}
            </span>
          </div>
          <div class="label-row">
            <span class="sub-label">Ripple Amplitude</span>
            <span class="mono badge">{{ t.overlays.gwRippleAmplitude.toFixed(1) }}×</span>
          </div>
          <input
            id="gw-amp"
            type="range"
            min="0"
            max="3"
            step="0.1"
            [value]="t.overlays.gwRippleAmplitude"
            (input)="onGwInput($event)"
          />
        </div>

        @if (store.clockComparison().length > 0) {
          <div class="section">
            <div class="label">Time Dilation Monitor (dτ/dt)</div>
            <div class="clock-list mono">
              @for (row of store.clockComparison(); track row.id) {
                <div class="clock-row" [class.probe]="row.isProbe">
                  <span class="clock-name">{{ row.label }}</span>
                  <span class="clock-rate">{{ row.rate }}</span>
                  <span class="clock-lag">Δτ {{ row.lag }}</span>
                </div>
              }
            </div>
          </div>
        }

        @if (t.performanceAutoAdjusted) {
          <div class="section">
            <div class="label-row">
              <span class="sub-label">Performance Guard (≥ 30 FPS)</span>
              <span class="mono badge">Auto-Tuned</span>
            </div>
            @if (t.performanceGuardReason; as reason) {
              <div class="callout">{{ reason }}</div>
            }
            <button
              type="button"
              class="hud-btn span-2 full-btn"
              (click)="store.resetPerformanceSettings()"
            >
              Reset Auto-Tuned Settings
            </button>
          </div>
        }

        <div class="section">
          <div class="label">Visual &amp; Audio Controls</div>
          <div class="btn-grid">
            <button
              type="button"
              class="hud-btn"
              [class.active]="t.overlays.showSpacetimeGrid"
              (click)="store.toggleOverlay('showSpacetimeGrid')"
            >
              Spacetime Grid (G)
            </button>
            <button
              type="button"
              class="hud-btn"
              [class.active]="t.overlays.showLensing"
              (click)="store.toggleOverlay('showLensing')"
            >
              Lensing (L)
            </button>
            <button
              type="button"
              class="hud-btn"
              [class.active]="t.overlays.showTrails"
              (click)="store.toggleOverlay('showTrails')"
            >
              Trails
            </button>
            <button
              type="button"
              class="hud-btn"
              [class.active]="t.overlays.showHabitableZone"
              (click)="store.toggleOverlay('showHabitableZone')"
            >
              Habitable Zone (H)
            </button>
            <button
              type="button"
              class="hud-btn"
              [class.active]="t.overlays.showFloatingLabels"
              (click)="store.toggleOverlay('showFloatingLabels')"
            >
              Labels (T)
            </button>
            <button
              type="button"
              class="hud-btn"
              [class.active]="t.overlays.showConservationHud"
              (click)="store.toggleOverlay('showConservationHud')"
            >
              Conservation HUD
            </button>
            <button
              type="button"
              class="hud-btn span-2"
              [class.active]="t.audioEnabled"
              [attr.aria-pressed]="t.audioEnabled"
              (click)="store.toggleAudio()"
            >
              {{ t.audioEnabled ? 'Audio Cues: On (M)' : 'Audio Cues: Off (M)' }}
            </button>
            <button
              type="button"
              class="hud-btn span-2"
              [class.active]="t.invertControls"
              [attr.aria-pressed]="t.invertControls"
              (click)="store.toggleInvertControls()"
            >
              {{ t.invertControls ? 'Invert Controls (Y): On' : 'Invert Controls (Y): Off' }}
            </button>
          </div>
        </div>
      </section>
    }
  `,
  styles: [
    `
      .lab {
        position: fixed;
        top: var(--hud-top-offset, 64px);
        left: max(12px, env(safe-area-inset-left));
        width: min(300px, calc(100vw - 24px));
        max-height: calc(
          100vh - var(--hud-top-offset, 64px) - var(--hud-bottom-offset, 140px) - 8px
        );
        overflow-y: auto;
        padding: 12px 14px;
        z-index: 25;
      }

      .lab.with-roster {
        left: max(246px, calc(env(safe-area-inset-left) + 234px));
        width: min(300px, calc(100vw - 260px));
      }

      @media (max-width: 1024px), (max-height: 540px) {
        .lab,
        .lab.with-roster {
          top: var(--hud-top-offset, 56px);
          left: auto;
          right: max(8px, env(safe-area-inset-right));
          width: min(320px, calc(100vw - 16px));
          max-height: calc(
            100vh - var(--hud-top-offset, 56px) - var(--hud-bottom-offset, 120px) - 8px
          );
          overflow-y: auto;
          z-index: 30;
        }
      }

      .lab-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        margin-bottom: 10px;
      }

      h2 {
        margin: 0;
        font-size: 14px;
      }

      .close-btn {
        min-height: 28px;
        padding: 0 8px;
      }

      .section {
        margin-bottom: 12px;
      }

      .section:last-child {
        margin-bottom: 0;
      }

      .label,
      .label-row {
        font-size: 11px;
        color: var(--text-secondary);
        margin-bottom: 6px;
        display: flex;
        justify-content: space-between;
        align-items: center;
      }

      .badge {
        color: var(--accent-cyan);
      }

      .badge.silent {
        color: var(--text-secondary);
      }

      .sub-label {
        font-size: 10px;
        color: var(--text-secondary);
      }

      .preset-row {
        margin-top: 6px;
      }

      .mini-btn {
        min-height: 26px;
        font-size: 10px;
      }

      .callout {
        margin-top: 6px;
        font-size: 10px;
        line-height: 1.35;
        padding: 5px 8px;
        border-radius: var(--radius-sm);
        border: 1px solid color-mix(in srgb, var(--accent-amber) 45%, transparent);
        background: var(--accent-amber-soft);
        color: var(--accent-amber-text);
      }

      .clock-list {
        display: flex;
        flex-direction: column;
        gap: 4px;
        font-size: 10px;
      }

      .clock-row {
        display: grid;
        grid-template-columns: 1fr auto auto;
        gap: 8px;
        padding: 4px 6px;
        border-radius: var(--radius-sm);
        background: var(--surface-subtle);
      }

      .clock-row.probe {
        border-left: 2px solid var(--accent-green);
      }

      .clock-name {
        color: var(--text-primary);
      }

      .clock-rate {
        color: var(--accent-cyan);
      }

      .clock-lag {
        color: var(--text-secondary);
      }

      .btn-row {
        display: flex;
        gap: 6px;
      }

      .btn-row .hud-btn {
        flex: 1;
        font-size: 11px;
        padding: 0 6px;
      }

      .btn-grid {
        display: grid;
        grid-template-columns: 1fr 1fr;
        gap: 6px;
      }

      .span-2 {
        grid-column: span 2;
      }

      .full-btn {
        width: 100%;
        margin-top: 6px;
      }

      input[type='range'] {
        width: 100%;
        accent-color: var(--accent-cyan);
      }
    `,
  ],
})
export class RelativityLabComponent {
  protected readonly store = inject(GravitationStore);
  protected readonly modeEnum = RelativityMode;
  protected readonly cPresets = [
    { label: 'Real c', value: 1.0 },
    { label: '0.25×', value: 0.25 },
    { label: '0.10×', value: 0.1 },
    { label: '0.04×', value: 0.04 },
  ] as const;

  protected isPresetC(current: number, target: number): boolean {
    return Math.abs(current - target) < 0.015;
  }

  protected isGwEmitting(mode: RelativityMode): boolean {
    return mode === RelativityMode.PostNewtonianFull;
  }

  protected onCScaleInput(event: Event): void {
    const input = event.target as HTMLInputElement;
    this.store.setSpeedOfLightScale(Number(input.value));
  }

  protected onGwInput(event: Event): void {
    const input = event.target as HTMLInputElement;
    this.store.setGwRippleAmplitude(Number(input.value));
  }
}
