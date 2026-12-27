import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { FlightMode, type SpaceshipRadarContact } from '@gravitation/engine/core';
import { GravitationStore } from '../state/gravitation.store';

interface RadarBlip {
  readonly id: number;
  readonly x: number;
  readonly y: number;
  readonly color: string;
  readonly label: string;
}

@Component({
  selector: 'app-spaceship-hud',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (store.telemetry(); as t) {
      @if (t.flightMode === flightEnum.Spaceship) {
        <div class="cockpit-overlay" aria-label="First-person spaceship cockpit">
          @if (showCanopy()) {
            <svg
              class="canopy-svg"
              viewBox="0 0 1280 720"
              preserveAspectRatio="none"
              aria-hidden="true"
            >
              <defs>
                <linearGradient id="strutGrad" x1="0" y1="0" x2="1" y2="0">
                  <stop offset="0%" style="stop-color: var(--cockpit-edge)" />
                  <stop offset="50%" style="stop-color: var(--cockpit-mid)" />
                  <stop offset="100%" style="stop-color: var(--cockpit-edge)" />
                </linearGradient>
                <linearGradient id="dashGrad" x1="0" y1="0" x2="0" y2="1">
                  <stop
                    offset="0%"
                    style="stop-color: var(--cockpit-dash-top)"
                    stop-opacity="0.92"
                  />
                  <stop
                    offset="100%"
                    style="stop-color: var(--cockpit-dash-bot)"
                    stop-opacity="0.98"
                  />
                </linearGradient>
              </defs>
              <!-- Upper canopy brow & angled A-pillars -->
              <path
                d="M0 0 L1280 0 L1280 42 L1060 72 L220 72 L0 42 Z"
                fill="url(#strutGrad)"
                opacity="0.6"
              />
              <path d="M0 36 L145 0 L185 0 L0 125 Z" fill="url(#strutGrad)" opacity="0.72" />
              <path
                d="M1280 36 L1135 0 L1095 0 L1280 125 Z"
                fill="url(#strutGrad)"
                opacity="0.72"
              />
              <path
                d="M0 720 L0 540 L210 618 L1070 618 L1280 540 L1280 720 Z"
                fill="url(#dashGrad)"
              />
              <path
                d="M0 540 L210 618 L1070 618 L1280 540"
                fill="none"
                stroke="rgba(86,240,255,0.4)"
                stroke-width="2"
              />
              <!-- Side framing struts -->
              <line
                x1="0"
                y1="125"
                x2="210"
                y2="618"
                stroke="url(#strutGrad)"
                stroke-width="18"
                opacity="0.62"
              />
              <line
                x1="1280"
                y1="125"
                x2="1070"
                y2="618"
                stroke="url(#strutGrad)"
                stroke-width="18"
                opacity="0.62"
              />
              <line
                x1="0"
                y1="125"
                x2="210"
                y2="618"
                stroke="rgba(86,240,255,0.2)"
                stroke-width="1.5"
              />
              <line
                x1="1280"
                y1="125"
                x2="1070"
                y2="618"
                stroke="rgba(86,240,255,0.2)"
                stroke-width="1.5"
              />
            </svg>
          }

          <!-- Holographic center gunsight HUD -->
          <div class="holo-hud" aria-hidden="true">
            <div class="heading-tape mono">
              <span>HDG {{ formatHeading(t.spaceship.yawDeg) }}°</span>
              <span class="pipe">|</span>
              <span
                >PITCH {{ t.spaceship.pitchDeg >= 0 ? '+' : ''
                }}{{ t.spaceship.pitchDeg.toFixed(1) }}°</span
              >
            </div>

            <svg class="reticle-svg" viewBox="0 0 260 220">
              <g
                class="pitch-ladder"
                [attr.transform]="'translate(0, ' + (-t.spaceship.pitchDeg * 1.4).toFixed(1) + ')'"
              >
                <line x1="58" y1="70" x2="88" y2="70" />
                <line x1="172" y1="70" x2="202" y2="70" />
                <line x1="58" y1="110" x2="96" y2="110" />
                <line x1="164" y1="110" x2="202" y2="110" />
                <line x1="58" y1="150" x2="88" y2="150" />
                <line x1="172" y1="150" x2="202" y2="150" />
              </g>
              <!-- Center boresight -->
              <circle cx="130" cy="110" r="18" class="reticle-ring" />
              <circle cx="130" cy="110" r="2.2" class="reticle-dot" />
              <line x1="100" y1="110" x2="116" y2="110" />
              <line x1="144" y1="110" x2="160" y2="110" />
              <line x1="130" y1="84" x2="130" y2="96" />
              <line x1="130" y1="124" x2="130" y2="136" />
            </svg>

            @if (t.spaceship.collisionShieldActive) {
              <div class="shield-banner mono" role="status" aria-live="polite">
                SHIELD DEFLECTING · {{ t.spaceship.shieldedBodyName }}
              </div>
            }
          </div>

          <!-- Lower Cockpit Console (Left MFD · Center Flight Bar · Right MFD) -->
          <section class="console-grid">
            <!-- Left MFD: Proximity Radar -->
            <div class="mfd left-mfd">
              <div class="mfd-head mono">
                <span>PROX RADAR</span>
                <span class="cyan">{{ formatRadarRange(t.spaceship.radarContacts) }}</span>
              </div>
              <div class="radar-body">
                <svg class="radar-svg" viewBox="-56 -56 112 112" aria-label="Proximity radar">
                  <circle cx="0" cy="0" r="50" class="radar-ring" />
                  <circle cx="0" cy="0" r="33" class="radar-ring" />
                  <circle cx="0" cy="0" r="16" class="radar-ring" />
                  <line x1="-50" y1="0" x2="50" y2="0" class="radar-axis" />
                  <line x1="0" y1="-50" x2="0" y2="50" class="radar-axis" />
                  <polygon points="0,-6 -4,5 0,2 4,5" class="ship-arrow" />
                  @for (blip of buildRadarBlips(t.spaceship.radarContacts); track blip.id) {
                    <circle
                      [attr.cx]="blip.x"
                      [attr.cy]="blip.y"
                      r="3.4"
                      [attr.fill]="blip.color"
                    />
                  }
                </svg>
                <div class="nearest-meta mono">
                  <span class="k">NEAREST</span>
                  <span class="v">{{ t.spaceship.nearestBodyName ?? '—' }}</span>
                  <span class="cyan">{{ formatDistance(t.spaceship.nearestDistanceKm ?? 0) }}</span>
                </div>
              </div>
            </div>

            <!-- Center Flight Controls Deck -->
            <div class="center-deck">
              <div class="telemetry-strip mono">
                <div class="stat">
                  <span class="k">VEL</span>
                  <span class="v">{{ t.spaceship.speedAuPerSec.toFixed(3) }} AU/s</span>
                </div>
                <div class="stat">
                  <span class="k">SPEED</span>
                  <span class="v">{{ formatSpeed(t.spaceship.speedKmS) }}</span>
                </div>
                <div class="stat">
                  <span class="k">CLOCK</span>
                  <span class="v">{{ t.spaceship.localTimeDilation.toFixed(6) }}</span>
                </div>
                <div class="stat">
                  <span class="k">SHIELD</span>
                  <span
                    class="v"
                    [class.warn]="t.spaceship.collisionShieldActive"
                    [class.ok]="!t.spaceship.collisionShieldActive"
                  >
                    {{ t.spaceship.collisionShieldActive ? 'ACTIVE' : 'STBY' }}
                  </span>
                </div>
              </div>

              <div class="control-row">
                <button
                  type="button"
                  class="hud-btn"
                  (pointerdown)="store.setSpaceshipThrust(1, 0, 0)"
                  (pointerup)="store.setSpaceshipThrust(0, 0, 0)"
                  (pointerleave)="store.setSpaceshipThrust(0, 0, 0)"
                  (pointercancel)="store.setSpaceshipThrust(0, 0, 0)"
                  (keydown)="onThrustKeyDown($event, 1)"
                  (keyup)="onThrustKeyUp($event)"
                  (blur)="store.setSpaceshipThrust(0, 0, 0)"
                >
                  Fwd (W)
                </button>
                <button
                  type="button"
                  class="hud-btn"
                  (pointerdown)="store.setSpaceshipThrust(-1, 0, 0)"
                  (pointerup)="store.setSpaceshipThrust(0, 0, 0)"
                  (pointerleave)="store.setSpaceshipThrust(0, 0, 0)"
                  (pointercancel)="store.setSpaceshipThrust(0, 0, 0)"
                  (keydown)="onThrustKeyDown($event, -1)"
                  (keyup)="onThrustKeyUp($event)"
                  (blur)="store.setSpaceshipThrust(0, 0, 0)"
                >
                  Rev (S)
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
                  {{ t.invertControls ? 'Inv Y: On' : 'Inv Y: Off' }}
                </button>
                <button
                  type="button"
                  class="hud-btn"
                  [class.active]="showCanopy()"
                  (click)="toggleCanopy()"
                >
                  Canopy
                </button>
                <button type="button" class="hud-btn danger" (click)="store.toggleFlightMode()">
                  Exit (V)
                </button>
              </div>
              <div class="hint mono">
                Drag steer · WASD fly · Q/E vert · Shift ×4 boost · Wheel throttle · G grid
              </div>
            </div>

            <!-- Right MFD: Throttle & Presets -->
            <div class="mfd right-mfd">
              <div class="mfd-head mono">
                <span>THROTTLE</span>
                <span class="cyan">{{ formatCruise(t.spaceship.cruiseSpeedAuPerSec) }}</span>
              </div>
              <input
                id="cruise-speed"
                type="range"
                min="-4"
                max="0.7"
                step="0.05"
                aria-label="Cruise speed throttle"
                [value]="toLogSpeed(t.spaceship.cruiseSpeedAuPerSec)"
                (input)="onCruiseInput($event)"
              />
              <div class="preset-grid">
                @for (p of speedPresets; track p.value) {
                  <button
                    type="button"
                    class="hud-btn mini mono"
                    [class.active]="isNearPreset(t.spaceship.cruiseSpeedAuPerSec, p.value)"
                    (click)="store.setSpaceshipCruiseSpeed(p.value)"
                  >
                    {{ p.label }}
                  </button>
                }
              </div>
            </div>
          </section>
        </div>
      }
    }
  `,
  styles: [
    `
      .cockpit-overlay {
        position: fixed;
        inset: 0;
        z-index: 24;
        pointer-events: none;
      }

      .canopy-svg {
        position: absolute;
        inset: 0;
        width: 100%;
        height: 100%;
        pointer-events: none;
      }

      .holo-hud {
        position: absolute;
        inset: 0;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        pointer-events: none;
      }

      .heading-tape {
        position: absolute;
        top: max(76px, calc(env(safe-area-inset-top) + 64px));
        padding: 4px 12px;
        border: 1px solid rgba(86, 240, 255, 0.45);
        border-radius: 6px;
        background: rgba(6, 18, 30, 0.55);
        color: var(--hud-readout);
        font-size: 11px;
        letter-spacing: 0.1em;
        display: flex;
        gap: 8px;
      }

      .pipe {
        opacity: 0.4;
      }

      .reticle-svg {
        width: 240px;
        height: 200px;
        stroke: rgba(96, 245, 255, 0.65);
        stroke-width: 1.5;
        fill: none;
      }

      .reticle-ring {
        stroke-dasharray: 8 6;
      }

      .reticle-dot {
        fill: var(--hud-readout);
        stroke: none;
      }

      .pitch-ladder line {
        stroke: rgba(96, 245, 255, 0.35);
      }

      .shield-banner {
        position: absolute;
        top: 62%;
        padding: 5px 14px;
        border: 1px solid rgba(255, 196, 86, 0.7);
        border-radius: 6px;
        background: var(--hud-shield-bg);
        color: var(--hud-shield-fg);
        font-size: 11px;
        letter-spacing: 0.08em;
      }

      .console-grid {
        position: fixed;
        left: 50%;
        bottom: max(10px, env(safe-area-inset-bottom));
        transform: translateX(-50%);
        width: min(980px, calc(100vw - 24px));
        display: grid;
        grid-template-columns: 200px 1fr 200px;
        gap: 10px;
        align-items: end;
        pointer-events: auto;
      }

      .mfd,
      .center-deck {
        background: var(--hud-panel-bg);
        border: 1px solid rgba(86, 240, 255, 0.35);
        border-radius: 10px;
        padding: 8px 10px;
        backdrop-filter: blur(10px);
      }

      .mfd-head {
        display: flex;
        justify-content: space-between;
        font-size: 10px;
        color: var(--text-secondary);
        margin-bottom: 6px;
      }

      .cyan {
        color: var(--accent-cyan);
      }

      .radar-body {
        display: flex;
        align-items: center;
        gap: 8px;
      }

      .radar-svg {
        width: 82px;
        height: 82px;
        flex-shrink: 0;
        background: rgba(4, 14, 22, 0.85);
        border-radius: 50%;
        border: 1px solid rgba(86, 240, 255, 0.35);
      }

      .radar-ring {
        fill: none;
        stroke: rgba(86, 240, 255, 0.18);
        stroke-width: 1;
      }

      .radar-axis {
        stroke: rgba(86, 240, 255, 0.14);
        stroke-width: 1;
      }

      .ship-arrow {
        fill: var(--hud-readout);
      }

      .nearest-meta {
        display: flex;
        flex-direction: column;
        font-size: 10px;
        min-width: 0;
        gap: 2px;
      }

      .telemetry-strip {
        display: grid;
        grid-template-columns: repeat(4, 1fr);
        gap: 6px;
        margin-bottom: 8px;
      }

      .stat {
        background: rgba(255, 255, 255, 0.04);
        border-radius: 6px;
        padding: 4px 6px;
        display: flex;
        flex-direction: column;
        align-items: center;
      }

      .k {
        font-size: 9px;
        color: var(--text-secondary);
      }

      .v {
        font-size: 11px;
        color: var(--text-primary);
      }

      .v.ok {
        color: var(--accent-green);
      }

      .v.warn {
        color: var(--hud-warning);
      }

      .control-row {
        display: flex;
        gap: 6px;
        flex-wrap: wrap;
      }

      .control-row .hud-btn {
        flex: 1;
        min-height: 30px;
        font-size: 11px;
        padding: 0 6px;
      }

      .hint {
        margin-top: 5px;
        text-align: center;
        font-size: 9px;
        color: var(--text-secondary);
      }

      input[type='range'] {
        width: 100%;
        accent-color: var(--accent-cyan);
        margin: 4px 0 8px;
      }

      .preset-grid {
        display: grid;
        grid-template-columns: 1fr 1fr;
        gap: 4px;
      }

      .mini {
        min-height: 24px;
        font-size: 10px;
        padding: 0 4px;
      }

      @media (max-width: 860px) {
        .console-grid {
          grid-template-columns: 1fr;
        }
        .mfd {
          display: none;
        }
      }
    `,
  ],
})
export class SpaceshipHudComponent {
  protected readonly store = inject(GravitationStore);
  protected readonly flightEnum = FlightMode;
  protected readonly showCanopy = signal<boolean>(true);
  protected readonly speedPresets = [
    { label: '0.05', value: 0.05 },
    { label: '0.5', value: 0.5 },
    { label: '1.5', value: 1.5 },
    { label: '4.0', value: 4.0 },
  ] as const;

  protected toggleCanopy(): void {
    this.showCanopy.update((v) => !v);
  }

  protected onThrustKeyDown(event: KeyboardEvent, forward: number): void {
    if (event.key === 'Enter' || event.code === 'Space') {
      event.preventDefault();
      this.store.setSpaceshipThrust(forward, 0, 0);
    }
  }

  protected onThrustKeyUp(event: KeyboardEvent): void {
    if (event.key === 'Enter' || event.code === 'Space') {
      event.preventDefault();
      this.store.setSpaceshipThrust(0, 0, 0);
    }
  }

  protected toLogSpeed(auPerSec: number): number {
    return Math.log10(Math.max(1e-4, auPerSec));
  }

  protected onCruiseInput(event: Event): void {
    const input = event.target as HTMLInputElement;
    this.store.setSpaceshipCruiseSpeed(Math.pow(10, Number(input.value)));
  }

  protected isNearPreset(current: number, target: number): boolean {
    return Math.abs(current - target) < Math.max(0.01, target * 0.12);
  }

  protected formatHeading(deg: number): string {
    return String(Math.round(deg)).padStart(3, '0');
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

  private getRadarScaleAu(contacts: readonly SpaceshipRadarContact[]): number {
    let maxDist = 1;
    for (const c of contacts) {
      if (c.distAu > maxDist) {
        maxDist = c.distAu;
      }
    }
    return Math.max(0.05, Math.min(30, maxDist * 1.1));
  }

  protected formatRadarRange(contacts: readonly SpaceshipRadarContact[]): string {
    return `${this.getRadarScaleAu(contacts).toFixed(1)} AU`;
  }

  protected buildRadarBlips(contacts: readonly SpaceshipRadarContact[]): RadarBlip[] {
    const range = this.getRadarScaleAu(contacts);
    return contacts.map((c) => {
      const nx = Math.max(-1, Math.min(1, c.relRight / range));
      const ny = Math.max(-1, Math.min(1, c.relForward / range));
      const r = Math.hypot(nx, ny);
      const clampScale = r > 0.92 ? 0.92 / r : 1;
      return {
        id: c.id,
        x: nx * clampScale * 48,
        y: -ny * clampScale * 48,
        color: c.accentHex,
        label: c.shortName,
      };
    });
  }
}
