import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { GravitationStore } from '../state/gravitation.store';

@Component({
  selector: 'app-object-roster',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (store.rosterItems(); as items) {
      <aside class="hud-panel roster" aria-label="Active celestial objects">
        <div class="roster-head">
          <span class="title">Objects ({{ items.length }})</span>
          <button
            type="button"
            class="hud-btn collapse-btn"
            [attr.aria-expanded]="!collapsed()"
            (click)="toggleCollapsed()"
          >
            {{ collapsed() ? '+' : '−' }}
          </button>
        </div>

        @if (!collapsed()) {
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
        }
      </aside>
    }
  `,
  styles: [
    `
      .roster {
        position: fixed;
        top: 64px;
        left: max(12px, env(safe-area-inset-left));
        width: 222px;
        max-height: calc(100vh - 280px);
        padding: 8px 10px;
        display: flex;
        flex-direction: column;
        gap: 6px;
        z-index: 22;
      }

      @media (max-width: 1460px) {
        .roster {
          top: 110px;
          max-height: calc(100vh - 320px);
        }
      }

      .roster-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 8px;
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

      @media (max-width: 720px) {
        .roster {
          width: 185px;
        }
      }
    `,
  ],
})
export class ObjectRosterComponent {
  protected readonly store = inject(GravitationStore);
  protected readonly collapsed = signal<boolean>(false);

  protected toggleCollapsed(): void {
    this.collapsed.update((value) => !value);
  }
}
