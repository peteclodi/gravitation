import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { FlightMode } from '@gravitation/engine';
import { GravitationStore } from '../state/gravitation.store';

@Component({
  selector: 'app-spaceship-hud',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (store.telemetry(); as t) {
      @if (t.flightMode === flightEnum.Spaceship) {
        <section class="hud-panel cockpit" aria-label="Spaceship flight controls">
          <div class="row head">
            <span class="badge">SPACESHIP FLIGHT</span>
            <button type="button" class="hud-btn exit-btn" (click)="store.toggleFlightMode()">
              Exit (V)
            </button>
          </div>

          <div class="metrics mono">
            <span>Speed: {{ formatSpeed(t.spaceship.speedKmS) }}</span>
            @if (t.spaceship.nearestBodyName; as name) {
              <span>
                Nearest: {{ name }} ({{ formatDistance(t.spaceship.nearestDistanceKm ?? 0) }})
              </span>
            }
          </div>

          @if (t.spaceship.collisionShieldActive) {
            <div class="shield" role="status" aria-live="polite">
              Collision Shield Active — deflecting around {{ t.spaceship.shieldedBodyName }}
            </div>
          }

          <div class="slider-row">
            <label for="cruise-speed">Cruise Speed</label>
            <input
              id="cruise-speed"
              type="range"
              min="-4"
              max="0.7"
              step="0.05"
              [value]="toLogSpeed(t.spaceship.cruiseSpeedAuPerSec)"
              (input)="onCruiseInput($event)"
            />
            <span class="mono val">{{ formatCruise(t.spaceship.cruiseSpeedAuPerSec) }}</span>
          </div>

          <div class="controls">
            <button
              type="button"
              class="hud-btn"
              (pointerdown)="store.setSpaceshipThrust(1, 0, 0)"
              (pointerup)="store.setSpaceshipThrust(0, 0, 0)"
              (pointerleave)="store.setSpaceshipThrust(0, 0, 0)"
              (pointercancel)="store.setSpaceshipThrust(0, 0, 0)"
            >
              Forward (W)
            </button>
            <button
              type="button"
              class="hud-btn"
              (pointerdown)="store.setSpaceshipThrust(-1, 0, 0)"
              (pointerup)="store.setSpaceshipThrust(0, 0, 0)"
              (pointerleave)="store.setSpaceshipThrust(0, 0, 0)"
              (pointercancel)="store.setSpaceshipThrust(0, 0, 0)"
            >
              Back (S)
            </button>
            <button type="button" class="hud-btn" (click)="store.brakeSpaceship()">
              Brake (X)
            </button>
            <button
              type="button"
              class="hud-btn"
              [class.active]="t.invertControls"
              [attr.aria-pressed]="t.invertControls"
              (click)="store.toggleInvertControls()"
            >
              {{ t.invertControls ? 'Invert Y: On' : 'Invert Y: Off' }}
            </button>
          </div>
          <p class="hint">
            Drag to steer · W/A/S/D move · Q/E down/up · Shift boost · Scroll throttle
          </p>
        </section>
      }
    }
  `,
  styles: [
    `
      .cockpit {
        position: fixed;
        bottom: max(108px, calc(env(safe-area-inset-bottom) + 96px));
        left: 50%;
        transform: translateX(-50%);
        width: min(460px, calc(100vw - 24px));
        padding: 10px 14px;
        display: flex;
        flex-direction: column;
        gap: 6px;
        z-index: 26;
        border-color: rgba(86, 240, 255, 0.45);
      }

      .row.head {
        display: flex;
        align-items: center;
        justify-content: space-between;
      }

      .badge {
        font-size: 11px;
        font-weight: 700;
        letter-spacing: 0.12em;
        color: var(--accent-cyan);
      }

      .exit-btn {
        min-height: 26px;
        padding: 0 10px;
        font-size: 11px;
      }

      .metrics {
        display: flex;
        justify-content: space-between;
        gap: 10px;
        font-size: 11px;
        color: var(--text-primary);
        flex-wrap: wrap;
      }

      .shield {
        font-size: 11px;
        padding: 4px 8px;
        border-radius: var(--radius-sm);
        border: 1px solid rgba(255, 196, 86, 0.5);
        background: rgba(255, 174, 66, 0.14);
        color: #ffd993;
        text-align: center;
      }

      .slider-row {
        display: grid;
        grid-template-columns: auto 1fr auto;
        align-items: center;
        gap: 8px;
        font-size: 11px;
        color: var(--text-secondary);
      }

      input[type='range'] {
        width: 100%;
        accent-color: var(--accent-cyan);
      }

      .val {
        color: var(--accent-cyan);
        font-size: 10px;
        min-width: 66px;
        text-align: right;
      }

      .controls {
        display: flex;
        gap: 6px;
      }

      .controls .hud-btn {
        flex: 1;
        min-height: 30px;
        font-size: 11px;
      }

      .hint {
        margin: 0;
        font-size: 10px;
        color: var(--text-secondary);
        text-align: center;
      }
    `,
  ],
})
export class SpaceshipHudComponent {
  protected readonly store = inject(GravitationStore);
  protected readonly flightEnum = FlightMode;

  protected toLogSpeed(auPerSec: number): number {
    return Math.log10(Math.max(1e-4, auPerSec));
  }

  protected onCruiseInput(event: Event): void {
    const input = event.target as HTMLInputElement;
    const speed = Math.pow(10, Number(input.value));
    this.store.setSpaceshipCruiseSpeed(speed);
  }

  protected formatSpeed(kmPerSec: number): string {
    if (kmPerSec >= 30_000) {
      return `${(kmPerSec / 299_792.458).toFixed(2)} c`;
    }
    return `${Math.round(kmPerSec).toLocaleString()} km/s`;
  }

  protected formatDistance(km: number): string {
    if (km >= 50_000_000) {
      return `${(km / 149_597_870.7).toFixed(2)} AU`;
    }
    if (km >= 1_000_000) {
      return `${(km / 1_000_000).toFixed(2)}M km`;
    }
    return `${Math.round(km).toLocaleString()} km`;
  }

  protected formatCruise(auPerSec: number): string {
    return `${auPerSec.toFixed(auPerSec < 0.01 ? 4 : 2)} AU/s`;
  }
}
