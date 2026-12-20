import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { CatalogTab, FlightMode } from '@gravitation/engine';
import { GravitationStore } from '../state/gravitation.store';

@Component({
  selector: 'app-celestial-dock',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (store.telemetry()?.flightMode !== flightEnum.Spaceship) {
      <div class="dock-wrap">
        @if (store.armedEntry(); as armed) {
          <div class="hud-panel placement-banner" role="status" aria-live="polite">
            <span class="dot" [style.background]="armed.accentHex"></span>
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

            <div class="items">
              @for (entry of store.tabEntries(); track entry.kind) {
                <button
                  type="button"
                  class="hud-btn body-chip"
                  [class.active]="store.telemetry()?.pendingPlaceKind === entry.kind"
                  [attr.title]="entry.factCard"
                  (click)="store.armPlacement(entry.kind)"
                >
                  <span class="dot" [style.background]="entry.accentHex"></span>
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
        background: rgba(4, 10, 22, 0.8);
      }

      .suspended-pill {
        border: 1px solid rgba(255, 207, 92, 0.55);
        border-radius: var(--radius-pill);
        padding: 2px 8px;
        font-size: 10px;
        color: var(--accent-amber);
        background: rgba(40, 28, 6, 0.72);
      }

      .dock {
        display: flex;
        flex-direction: column;
        gap: 5px;
        padding: 6px 8px;
        max-width: 100%;
        pointer-events: auto;
      }

      .tabs {
        display: flex;
        flex-wrap: nowrap;
        align-items: center;
        gap: 5px;
        overflow-x: auto;
        scrollbar-width: none;
      }

      .tabs::-webkit-scrollbar {
        display: none;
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
        min-height: 42px;
        padding: 4px 9px;
        flex-shrink: 0;
      }

      .dot {
        width: 9px;
        height: 9px;
        border-radius: 50%;
        flex-shrink: 0;
        box-shadow: 0 0 8px currentColor;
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
export class CelestialDockComponent {
  protected readonly store = inject(GravitationStore);
  protected readonly tabEnum = CatalogTab;
  protected readonly flightEnum = FlightMode;
}
