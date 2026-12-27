import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { GravitationStore } from '../state/gravitation.store';

@Component({
  selector: 'app-object-roster',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (store.rosterOpen() && store.rosterItems(); as items) {
      <aside class="hud-panel roster" aria-label="Active celestial objects">
        <div class="roster-head">
          <span class="title">Objects ({{ items.length }})</span>
          <div class="head-actions">
            <button
              type="button"
              class="hud-btn jpl-btn"
              title="Sync Solar System planets & major moons to today's real NASA JPL ephemeris"
              (click)="store.syncLiveSolarSystemDate()"
            >
              Today (JPL)
            </button>
            <button
              type="button"
              class="hud-btn collapse-btn"
              aria-label="Close objects list"
              (click)="store.closeRoster()"
            >
              ✕
            </button>
          </div>
        </div>

        @if (items.length === 0) {
          <p class="empty">Empty cosmos. Add objects below.</p>
        } @else {
          <ul class="list" role="list">
            @for (item of items; track item.id) {
              <li>
                <button
                  type="button"
                  class="item-btn"
                  [class.selected]="item.isSelected"
                  [title]="'Select & zoom within 1,000,000 km of ' + item.name"
                  (click)="store.zoomToBody(item.id)"
                >
                  <span class="dot" [style.background]="item.accentHex"></span>
                  <span class="meta">
                    <span class="name">{{ item.shortName }} #{{ item.id }}</span>
                    <span class="mass mono">{{ item.massDisplay }}</span>
                  </span>
                  <span class="zoom-tag mono">1M km</span>
                </button>
              </li>
            }
          </ul>
        }
      </aside>
    }
  `,
  styles: [
    `
      .roster {
        position: fixed;
        top: var(--hud-top-offset, 64px);
        left: max(12px, env(safe-area-inset-left));
        width: 222px;
        max-height: calc(
          100vh - var(--hud-top-offset, 64px) - max(var(--hud-bottom-offset, 140px), 124px) - 8px
        );
        padding: 8px 10px;
        display: flex;
        flex-direction: column;
        gap: 6px;
        z-index: 22;
      }

      .roster-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 6px;
      }

      .head-actions {
        display: flex;
        align-items: center;
        gap: 4px;
      }

      .jpl-btn {
        min-height: 24px;
        padding: 0 6px;
        font-size: 10px;
        color: var(--accent-cyan);
      }

      .title {
        font-size: 11px;
        font-weight: 700;
        letter-spacing: 0.08em;
        text-transform: uppercase;
        color: var(--accent-cyan);
      }

      .collapse-btn {
        min-height: 24px;
        min-width: 26px;
        padding: 0 6px;
        font-size: 13px;
      }

      .empty {
        margin: 4px 0;
        font-size: 11px;
        color: var(--text-secondary);
      }

      .list {
        list-style: none;
        margin: 0;
        padding: 0;
        display: flex;
        flex-direction: column;
        gap: 4px;
        overflow-y: auto;
      }

      .item-btn {
        width: 100%;
        display: grid;
        grid-template-columns: 10px 1fr auto;
        align-items: center;
        gap: 8px;
        padding: 6px 8px;
        border: 1px solid var(--border-subtle);
        border-radius: var(--radius-sm);
        background: rgba(14, 22, 40, 0.72);
        color: var(--text-primary);
        cursor: pointer;
        text-align: left;
      }

      .item-btn:hover {
        border-color: rgba(86, 240, 255, 0.5);
        background: rgba(24, 38, 68, 0.85);
      }

      .item-btn.selected {
        border-color: var(--accent-cyan);
        background: rgba(40, 120, 165, 0.28);
      }

      .dot {
        width: 9px;
        height: 9px;
        border-radius: 50%;
      }

      .meta {
        display: flex;
        flex-direction: column;
        min-width: 0;
      }

      .name {
        font-size: 12px;
        font-weight: 600;
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
      }

      .mass {
        font-size: 10px;
        color: var(--text-secondary);
      }

      .zoom-tag {
        font-size: 9px;
        color: var(--accent-cyan);
        padding: 2px 5px;
        border: 1px solid rgba(86, 240, 255, 0.3);
        border-radius: 4px;
      }

      @media (max-width: 1024px), (max-height: 540px) {
        .roster {
          top: var(--hud-top-offset, 56px);
          left: max(8px, env(safe-area-inset-left));
          width: min(240px, calc(100vw - 16px));
          max-height: calc(
            100vh - var(--hud-top-offset, 56px) - var(--hud-bottom-offset, 120px) - 8px
          );
          z-index: 30;
        }
      }
    `,
  ],
})
export class ObjectRosterComponent {
  protected readonly store = inject(GravitationStore);
}
