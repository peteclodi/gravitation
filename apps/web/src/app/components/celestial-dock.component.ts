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
            <strong>Placing {{ armed.name }}</strong>
            @if (store.telemetry()?.rapidFirePlacement) {
              <span class="preview-pill mono">Rapid-Fire Live — tap to stream!</span>
            } @else {
              <span class="suspended-pill mono">Simulation suspended until placed</span>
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
            <button type="button" class="hud-btn" (click)="store.armPlacement(null)">Cancel</button>
          </div>
        }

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
              ⚡ Rapid-Fire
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
      </div>
    }
  `,
  styles: [
    `
      .dock-wrap {
        position: fixed;
        bottom: max(12px, env(safe-area-inset-bottom));
        left: 50%;
        transform: translateX(-50%);
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 8px;
        max-width: calc(100vw - 20px);
        z-index: 20;
        pointer-events: none;
      }

      .placement-banner {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: center;
        gap: 8px;
        padding: 6px 12px;
        font-size: 12px;
        pointer-events: auto;
      }

      .fact {
        color: var(--text-secondary);
        max-width: 340px;
      }

      .preview-pill {
        border: 1px solid var(--accent-green);
        border-radius: var(--radius-pill);
        padding: 2px 8px;
        font-size: 11px;
        background: rgba(4, 10, 22, 0.8);
      }

      .suspended-pill {
        border: 1px solid rgba(255, 207, 92, 0.55);
        border-radius: var(--radius-pill);
        padding: 2px 8px;
        font-size: 11px;
        color: var(--accent-amber);
        background: rgba(40, 28, 6, 0.72);
      }

      .dock {
        display: flex;
        flex-direction: column;
        gap: 6px;
        padding: 7px 9px;
        max-width: 100%;
        pointer-events: auto;
      }

      .tabs {
        display: flex;
        gap: 6px;
      }

      .tab-btn {
        min-height: 28px;
        font-size: 11px;
        text-transform: uppercase;
        letter-spacing: 0.08em;
      }

      .items {
        display: flex;
        gap: 6px;
        overflow-x: auto;
        padding-bottom: 2px;
      }

      .body-chip {
        min-height: 44px;
        padding: 4px 10px;
      }

      .dot {
        width: 10px;
        height: 10px;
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
        .body-chip {
          min-height: 50px;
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
