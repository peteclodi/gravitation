import {
  afterNextRender,
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  inject,
  OnDestroy,
  viewChild,
} from '@angular/core';
import { BodyKind, CatalogTab, FlightMode } from '@gravitation/engine/core';
import { GravitationStore } from '../state/gravitation.store';

@Component({
  selector: 'app-celestial-dock',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (store.telemetry()?.flightMode !== flightEnum.Spaceship) {
      <div #dockWrap class="dock-wrap">
        @if (store.armedEntry(); as armed) {
          <div class="hud-panel placement-banner" role="status" aria-live="polite">
            <span
              class="body-thumb banner-thumb"
              [class]="'body-thumb banner-thumb ' + thumbClass(armed.kind)"
              [style.--accent]="armed.accentHex"
              aria-hidden="true"
            ></span>
            <strong>{{ armed.name }}</strong>
            @if (store.telemetry()?.rapidFirePlacement) {
              <span class="preview-pill mono">Rapid-Fire</span>
            } @else {
              <span class="suspended-pill mono">Paused until placed</span>
            }
            <span class="fact">{{ armed.factCard }}</span>
            @if (store.previewPill(); as pill) {
              <span
                class="preview-pill mono"
                [style.border-color]="pill.colorHex"
                [style.color]="pill.colorHex"
              >
                {{ pill.label }}
                @if (pill.snapped) {
                  · Snapped
                }
                @if (pill.detail) {
                  · {{ pill.detail }}
                }
              </span>
            }
            <button type="button" class="hud-btn cancel-btn" (click)="store.armPlacement(null)">
              Cancel
            </button>
          </div>
        }

        @if (store.dockCollapsed()) {
          <button
            type="button"
            class="hud-panel hud-btn show-dock-btn"
            (click)="store.toggleDockCollapsed()"
          >
            + Add Objects
          </button>
        } @else {
          <nav class="hud-panel dock" aria-label="Celestial objects dock">
            <div class="tabs-row">
              <div class="tabs" role="tablist">
                <button
                  type="button"
                  role="tab"
                  class="hud-btn tab-btn"
                  [class.active]="store.activeTab() === tabEnum.StarsAndWorlds"
                  [attr.aria-selected]="store.activeTab() === tabEnum.StarsAndWorlds"
                  (click)="store.setActiveTab(tabEnum.StarsAndWorlds)"
                >
                  Stars &amp; Worlds
                </button>
                <button
                  type="button"
                  role="tab"
                  class="hud-btn tab-btn"
                  [class.active]="store.activeTab() === tabEnum.CompactAndRelativistic"
                  [attr.aria-selected]="store.activeTab() === tabEnum.CompactAndRelativistic"
                  (click)="store.setActiveTab(tabEnum.CompactAndRelativistic)"
                >
                  Compact &amp; Relativistic
                </button>
              </div>
              <div class="tabs-actions">
                <button
                  type="button"
                  class="hud-btn tab-btn"
                  [class.active]="store.telemetry()?.rapidFirePlacement"
                  [attr.aria-pressed]="store.telemetry()?.rapidFirePlacement"
                  title="Keep body armed and simulation live while clicking (or hold Shift)"
                  (click)="store.toggleRapidFire()"
                >
                  ⚡ Rapid
                </button>
                <button
                  type="button"
                  class="hud-btn tab-btn hide-btn"
                  aria-label="Hide dock"
                  title="Hide dock"
                  (click)="store.toggleDockCollapsed()"
                >
                  ▾
                </button>
              </div>
            </div>

            <div class="items">
              @for (entry of store.tabEntries(); track entry.kind) {
                <button
                  type="button"
                  class="hud-btn body-chip"
                  [class.active]="store.telemetry()?.pendingPlaceKind === entry.kind"
                  [attr.title]="entry.factCard"
                  (click)="store.armPlacement(entry.kind)"
                >
                  <span
                    class="body-thumb"
                    [class]="'body-thumb ' + thumbClass(entry.kind)"
                    [style.--accent]="entry.accentHex"
                    aria-hidden="true"
                  ></span>
                  <span class="chip-text">
                    <span class="chip-name">{{ entry.name }}</span>
                    <span class="chip-mass mono">{{ entry.massLabel }}</span>
                  </span>
                  @if (entry.shortcutKey) {
                    <span class="kbd mono">{{ entry.shortcutKey }}</span>
                  }
                </button>
              }
            </div>
          </nav>
        }
      </div>
    }
  `,
  styles: [
    `
      .dock-wrap {
        position: fixed;
        bottom: max(10px, env(safe-area-inset-bottom));
        left: 50%;
        transform: translateX(-50%);
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 6px;
        max-width: calc(100vw - 16px);
        z-index: 20;
        pointer-events: none;
      }

      .show-dock-btn {
        pointer-events: auto;
        min-height: 36px;
        padding: 0 14px;
        font-size: 12px;
        font-weight: 600;
        color: var(--accent-cyan);
      }

      .placement-banner {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: center;
        gap: 6px;
        padding: 5px 10px;
        font-size: 11px;
        pointer-events: auto;
      }

      .cancel-btn {
        min-height: 26px;
        padding: 0 8px;
        font-size: 11px;
      }

      .fact {
        color: var(--text-secondary);
        max-width: 340px;
      }

      .preview-pill {
        border: 1px solid var(--accent-green);
        border-radius: var(--radius-pill);
        padding: 2px 8px;
        font-size: 10px;
        background: var(--surface-inset);
      }

      .suspended-pill {
        border: 1px solid color-mix(in srgb, var(--accent-amber) 55%, transparent);
        border-radius: var(--radius-pill);
        padding: 2px 8px;
        font-size: 10px;
        color: var(--accent-amber-text);
        background: var(--accent-amber-soft);
      }

      .dock {
        display: flex;
        flex-direction: column;
        gap: 5px;
        padding: 6px 8px;
        max-width: 100%;
        pointer-events: auto;
      }

      .tabs-row {
        display: flex;
        flex-wrap: nowrap;
        align-items: center;
        gap: 5px;
        overflow-x: auto;
        scrollbar-width: none;
      }

      .tabs-row::-webkit-scrollbar {
        display: none;
      }

      .tabs,
      .tabs-actions {
        display: flex;
        flex-wrap: nowrap;
        align-items: center;
        gap: 5px;
      }

      .tabs-actions {
        margin-left: auto;
      }

      .tab-btn {
        min-height: 28px;
        padding: 0 9px;
        font-size: 10px;
        text-transform: uppercase;
        letter-spacing: 0.06em;
        flex-shrink: 0;
      }

      .hide-btn {
        margin-left: auto;
        padding: 0 8px;
      }

      .items {
        display: flex;
        gap: 6px;
        overflow-x: auto;
        padding-bottom: 2px;
        scrollbar-width: none;
      }

      .items::-webkit-scrollbar {
        display: none;
      }

      .body-chip {
        min-height: 44px;
        padding: 4px 10px 4px 7px;
        gap: 8px;
        flex-shrink: 0;
      }

      .body-thumb {
        position: relative;
        display: inline-block;
        width: 28px;
        height: 28px;
        border-radius: 50%;
        flex-shrink: 0;
        background-color: #0b1428;
        background-size: 165% 115%;
        background-position: 38% 50%;
        background-repeat: no-repeat;
        box-shadow:
          inset -6px -4px 10px rgba(2, 4, 12, 0.78),
          inset 4px 3px 6px rgba(255, 255, 255, 0.18),
          0 0 8px color-mix(in srgb, var(--accent, #56d4ff) 40%, transparent);
      }

      .body-thumb.banner-thumb {
        width: 20px;
        height: 20px;
      }

      /* NASA-textured worlds & Sun */
      .thumb-sun {
        background-image: url('/textures/sun.jpg');
        box-shadow:
          inset -2px -2px 6px rgba(255, 130, 20, 0.45),
          0 0 10px rgba(255, 195, 70, 0.85),
          0 0 18px rgba(255, 130, 25, 0.45);
      }
      .thumb-mercury {
        background-image: url('/textures/mercury.jpg');
      }
      .thumb-venus {
        background-image: url('/textures/venus.jpg');
        box-shadow:
          inset -6px -4px 10px rgba(20, 12, 4, 0.72),
          inset 3px 2px 6px rgba(255, 232, 175, 0.35),
          0 0 7px rgba(235, 195, 120, 0.38);
      }
      .thumb-earth {
        background-image: url('/textures/earth.jpg');
        box-shadow:
          inset -6px -4px 10px rgba(2, 6, 18, 0.76),
          inset 3px 2px 6px rgba(135, 210, 255, 0.45),
          0 0 8px rgba(78, 168, 255, 0.55);
      }
      .thumb-moon {
        background-image: url('/textures/moon.jpg');
      }
      .thumb-mars {
        background-image: url('/textures/mars.jpg');
        box-shadow:
          inset -6px -4px 10px rgba(18, 6, 4, 0.78),
          inset 3px 2px 5px rgba(255, 155, 108, 0.3),
          0 0 6px rgba(224, 111, 71, 0.38);
      }
      .thumb-jupiter {
        background-image: url('/textures/jupiter.jpg');
        background-position: 48% 50%;
      }
      .thumb-neptune {
        background-image: url('/textures/neptune.jpg');
        box-shadow:
          inset -6px -4px 10px rgba(2, 6, 20, 0.78),
          inset 3px 2px 6px rgba(110, 170, 255, 0.45),
          0 0 8px rgba(71, 126, 255, 0.5);
      }
      .thumb-io {
        background: radial-gradient(circle at 35% 35%, #fff275 0%, #d4a62a 55%, #7a4112 100%);
      }
      .thumb-europa {
        background: radial-gradient(circle at 35% 35%, #f5f0e8 0%, #d4c6b4 60%, #8f6347 100%);
      }
      .thumb-ganymede {
        background: radial-gradient(circle at 35% 35%, #c9bfb0 0%, #8c8276 58%, #4a4038 100%);
      }
      .thumb-callisto {
        background: radial-gradient(circle at 35% 35%, #7d7368 0%, #4d463f 62%, #292420 100%);
      }
      .thumb-titan {
        background: radial-gradient(circle at 35% 35%, #f5c66e 0%, #c98532 62%, #7d4a14 100%);
        box-shadow: 0 0 6px rgba(245, 168, 66, 0.55);
      }

      /* Saturn with tilted golden Cassini ring */
      .thumb-saturn {
        width: 22px;
        height: 22px;
        margin: 3px 6px;
        background-image: url('/textures/saturn.jpg');
        background-size: 165% 115%;
      }
      .thumb-saturn::before {
        content: '';
        position: absolute;
        left: 50%;
        top: 50%;
        width: 36px;
        height: 11px;
        border-radius: 50%;
        transform: translate(-50%, -50%) rotate(-18deg);
        border: 3px solid rgba(235, 212, 158, 0.85);
        box-shadow:
          0 0 0 1px rgba(18, 16, 12, 0.75) inset,
          0 0 4px rgba(235, 212, 158, 0.35);
        pointer-events: none;
      }

      /* Uranus with vertical pole-to-pole cyan ring */
      .thumb-uranus {
        width: 22px;
        height: 22px;
        margin: 3px 4px;
        background-image: url('/textures/uranus.jpg');
      }
      .thumb-uranus::before {
        content: '';
        position: absolute;
        left: 50%;
        top: 50%;
        width: 30px;
        height: 9px;
        border-radius: 50%;
        transform: translate(-50%, -50%) rotate(80deg);
        border: 1.5px solid rgba(173, 232, 246, 0.75);
        pointer-events: none;
      }

      /* Procedural stars, compact remnants & probe */
      .thumb-blue-giant {
        background: radial-gradient(
          circle at 38% 36%,
          #ffffff 0%,
          #9ad4ff 32%,
          #2c80ff 68%,
          #0c35a8 100%
        );
        box-shadow:
          0 0 10px rgba(80, 175, 255, 0.9),
          0 0 18px rgba(42, 118, 255, 0.5);
      }
      .thumb-red-dwarf {
        background: radial-gradient(
          circle at 38% 38%,
          #ffd19e 0%,
          #ff6438 38%,
          #b81d18 76%,
          #4c0a0a 100%
        );
        box-shadow:
          0 0 9px rgba(255, 86, 56, 0.75),
          0 0 16px rgba(190, 32, 22, 0.4);
      }
      .thumb-white-dwarf {
        background: radial-gradient(
          circle,
          #ffffff 0%,
          #dff2ff 24%,
          rgba(160, 215, 255, 0.35) 54%,
          transparent 76%
        );
        box-shadow: 0 0 10px rgba(210, 236, 255, 0.85);
      }
      .thumb-white-dwarf::before,
      .thumb-white-dwarf::after {
        content: '';
        position: absolute;
        left: 50%;
        top: 50%;
        background: linear-gradient(90deg, transparent, #e8f5ff, transparent);
        transform: translate(-50%, -50%);
        pointer-events: none;
      }
      .thumb-white-dwarf::before {
        width: 28px;
        height: 1.5px;
      }
      .thumb-white-dwarf::after {
        width: 28px;
        height: 1.5px;
        transform: translate(-50%, -50%) rotate(90deg);
      }
      .thumb-neutron-star {
        background: radial-gradient(
          circle,
          #ffffff 0%,
          #7ee8ff 24%,
          rgba(35, 195, 255, 0.38) 54%,
          transparent 78%
        );
        box-shadow:
          0 0 9px rgba(96, 225, 255, 0.85),
          inset 0 0 0 1px rgba(110, 232, 255, 0.35);
      }
      .thumb-pulsar {
        background: radial-gradient(
          circle,
          #ffffff 0%,
          #7ef5ff 22%,
          rgba(32, 210, 255, 0.25) 56%,
          transparent 78%
        );
        box-shadow: 0 0 10px rgba(96, 240, 255, 0.85);
      }
      .thumb-pulsar::before {
        content: '';
        position: absolute;
        left: 50%;
        top: 50%;
        width: 32px;
        height: 4px;
        border-radius: 50%;
        transform: translate(-50%, -50%) rotate(-36deg);
        background: linear-gradient(
          90deg,
          transparent 0%,
          rgba(80, 240, 255, 0.92) 45%,
          #ffffff 50%,
          rgba(80, 240, 255, 0.92) 55%,
          transparent 100%
        );
        box-shadow: 0 0 6px rgba(90, 240, 255, 0.9);
        pointer-events: none;
      }
      .thumb-magnetar {
        background: radial-gradient(
          circle,
          #fff0ff 0%,
          #e04cff 26%,
          rgba(168, 42, 220, 0.36) 58%,
          transparent 80%
        );
        box-shadow:
          0 0 9px rgba(217, 70, 239, 0.85),
          inset 0 0 0 1.5px rgba(255, 165, 92, 0.45);
      }
      .thumb-black-hole {
        background: radial-gradient(
          circle,
          #010104 0%,
          #010104 31%,
          #ffe89e 35%,
          #ff8d2e 43%,
          rgba(195, 65, 12, 0.28) 62%,
          transparent 78%
        );
        box-shadow: 0 0 8px rgba(255, 145, 58, 0.65);
      }
      .thumb-black-hole::before {
        content: '';
        position: absolute;
        left: 50%;
        top: 50%;
        width: 32px;
        height: 7px;
        border-radius: 50%;
        transform: translate(-50%, -50%) rotate(-18deg);
        border: 2px solid rgba(255, 185, 82, 0.92);
        box-shadow: 0 0 5px rgba(255, 130, 38, 0.85);
        pointer-events: none;
      }
      .thumb-black-hole::after {
        content: '';
        position: absolute;
        left: 50%;
        top: 50%;
        width: 2.5px;
        height: 28px;
        border-radius: 2px;
        transform: translate(-50%, -50%) rotate(-18deg);
        background: linear-gradient(
          180deg,
          transparent 0%,
          rgba(56, 226, 255, 0.9) 24%,
          transparent 44%,
          transparent 56%,
          rgba(56, 226, 255, 0.9) 76%,
          transparent 100%
        );
        pointer-events: none;
      }
      .thumb-clock-probe {
        background: radial-gradient(circle, #7dffbe 0%, #34d399 24%, #1e3a5f 36%, transparent 64%);
        box-shadow:
          inset 0 0 0 1.5px rgba(128, 255, 186, 0.65),
          0 0 7px rgba(100, 255, 180, 0.55);
      }
      .thumb-clock-probe::before {
        content: '';
        position: absolute;
        left: 50%;
        top: 50%;
        width: 26px;
        height: 5px;
        border-radius: 1px;
        transform: translate(-50%, -50%);
        background: linear-gradient(
          90deg,
          #2b86f5 0%,
          #2b86f5 32%,
          #c4d6eb 36%,
          #c4d6eb 64%,
          #2b86f5 68%,
          #2b86f5 100%
        );
        pointer-events: none;
      }

      .thumb-nebula {
        background: radial-gradient(
          circle at 38% 42%,
          rgba(255, 224, 245, 0.96) 0%,
          rgba(255, 94, 168, 0.85) 28%,
          rgba(76, 242, 255, 0.58) 54%,
          rgba(94, 56, 255, 0.34) 76%,
          transparent 92%
        );
        box-shadow:
          0 0 10px rgba(255, 94, 168, 0.55),
          0 0 16px rgba(76, 242, 255, 0.35);
      }
      .thumb-protostar {
        background: radial-gradient(
          circle at 46% 46%,
          #fff5d1 0%,
          #ffb347 26%,
          #e85a2a 54%,
          rgba(165, 42, 62, 0.38) 76%,
          transparent 92%
        );
        box-shadow:
          0 0 10px rgba(255, 138, 60, 0.72),
          inset 0 0 0 1.5px rgba(255, 180, 110, 0.4);
      }

      .chip-text {
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        line-height: 1.15;
      }

      .chip-name {
        font-size: 12px;
        font-weight: 600;
      }

      .chip-mass {
        font-size: 10px;
        color: var(--text-secondary);
      }

      .kbd {
        font-size: 10px;
        color: var(--text-secondary);
        border: 1px solid var(--border-subtle);
        border-radius: 4px;
        padding: 1px 4px;
      }

      @media (pointer: coarse) {
        .kbd {
          display: none;
        }
      }

      @media (max-width: 1024px), (max-height: 540px) {
        .fact {
          display: none;
        }
        .dock {
          padding: 4px 6px;
          gap: 4px;
        }
        .tab-btn {
          min-height: 26px;
          padding: 0 7px;
          font-size: 10px;
        }
        .body-chip {
          min-height: 36px;
          padding: 3px 7px;
          gap: 6px;
        }
        .body-thumb {
          width: 22px;
          height: 22px;
        }
        .thumb-saturn,
        .thumb-uranus {
          width: 18px;
          height: 18px;
          margin: 2px 5px;
        }
        .thumb-saturn::before {
          width: 28px;
          height: 9px;
          border-width: 2px;
        }
        .thumb-uranus::before {
          width: 24px;
          height: 7px;
        }
        .chip-name {
          font-size: 11px;
        }
        .chip-mass {
          font-size: 9px;
        }
      }
    `,
  ],
})
export class CelestialDockComponent implements OnDestroy {
  protected readonly store = inject(GravitationStore);
  protected readonly tabEnum = CatalogTab;
  protected readonly flightEnum = FlightMode;
  private readonly dockWrapRef = viewChild<ElementRef<HTMLElement>>('dockWrap');
  private resizeObserver: ResizeObserver | null = null;
  private readonly handleWindowResize = (): void => {
    this.syncBottomOffset();
  };

  public constructor() {
    afterNextRender(() => {
      if (typeof ResizeObserver !== 'undefined') {
        this.resizeObserver = new ResizeObserver(() => this.syncBottomOffset());
        const el = this.dockWrapRef()?.nativeElement;
        if (el !== undefined) {
          this.resizeObserver.observe(el);
        }
      }
      window.addEventListener('resize', this.handleWindowResize);
      this.syncBottomOffset();
    });
  }

  public ngOnDestroy(): void {
    this.resizeObserver?.disconnect();
    this.resizeObserver = null;
    if (typeof window !== 'undefined') {
      window.removeEventListener('resize', this.handleWindowResize);
    }
  }

  private syncBottomOffset(): void {
    if (typeof document === 'undefined') {
      return;
    }
    const el = this.dockWrapRef()?.nativeElement;
    if (el === undefined) {
      document.documentElement.style.setProperty('--hud-bottom-offset', '16px');
      return;
    }
    const rect = el.getBoundingClientRect();
    const offsetPx = rect.height > 0 ? Math.ceil(rect.height + 16) : 16;
    document.documentElement.style.setProperty('--hud-bottom-offset', `${offsetPx}px`);
  }

  protected thumbClass(kind: BodyKind): string {
    switch (kind) {
      case BodyKind.BlueGiant:
        return 'thumb-blue-giant';
      case BodyKind.Sun:
        return 'thumb-sun';
      case BodyKind.RedDwarf:
        return 'thumb-red-dwarf';
      case BodyKind.WhiteDwarf:
        return 'thumb-white-dwarf';
      case BodyKind.Jupiter:
        return 'thumb-jupiter';
      case BodyKind.Earth:
        return 'thumb-earth';
      case BodyKind.Moon:
        return 'thumb-moon';
      case BodyKind.NeutronStar:
        return 'thumb-neutron-star';
      case BodyKind.Pulsar:
        return 'thumb-pulsar';
      case BodyKind.BlackHole:
        return 'thumb-black-hole';
      case BodyKind.Mercury:
        return 'thumb-mercury';
      case BodyKind.Saturn:
        return 'thumb-saturn';
      case BodyKind.AtomicClockProbe:
        return 'thumb-clock-probe';
      case BodyKind.Magnetar:
        return 'thumb-magnetar';
      case BodyKind.Venus:
        return 'thumb-venus';
      case BodyKind.Mars:
        return 'thumb-mars';
      case BodyKind.Uranus:
        return 'thumb-uranus';
      case BodyKind.Neptune:
        return 'thumb-neptune';
      case BodyKind.Io:
        return 'thumb-io';
      case BodyKind.Europa:
        return 'thumb-europa';
      case BodyKind.Ganymede:
        return 'thumb-ganymede';
      case BodyKind.Callisto:
        return 'thumb-callisto';
      case BodyKind.Titan:
        return 'thumb-titan';
      case BodyKind.Nebula:
        return 'thumb-nebula';
      case BodyKind.Protostar:
        return 'thumb-protostar';
      case BodyKind.Custom:
        return 'thumb-moon';
    }
  }
}
