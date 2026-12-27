import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { GravitationStore } from '../state/gravitation.store';

@Component({
  selector: 'app-body-inspector',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (store.inspectorView(); as view) {
      <aside class="hud-panel inspector" aria-label="Selected body inspector">
        <div class="header">
          <div class="title-row">
            <span class="dot" [style.background]="view.entry.accentHex"></span>
            <h2>{{ view.entry.name }}</h2>
          </div>
          <button
            type="button"
            class="hud-btn close-btn"
            aria-label="Close inspector"
            (click)="store.closeInspector()"
          >
            ✕
          </button>
        </div>

        <p class="fact">{{ view.entry.factCard }}</p>

        <dl class="metrics mono">
          <dt>Mass</dt>
          <dd>{{ view.massDisplay }}</dd>
          <dt>Radius</dt>
          <dd>{{ view.radiusDisplay }}</dd>
          <dt>Speed</dt>
          <dd>{{ view.speedKmS }}</dd>
          <dt>Surface Temp</dt>
          <dd>{{ view.tempDisplay }}</dd>
          @if (view.climate; as climate) {
            <dt>Climate</dt>
            <dd [style.color]="climate.toneHex">{{ climate.label }}</dd>
          }
          <dt>Proper Time Rate</dt>
          <dd>{{ view.dilationRate }} dτ/dt</dd>
          <dt>Proper Time τ</dt>
          <dd>{{ view.properTime }}</dd>
        </dl>

        <div class="actions">
          <button
            type="button"
            class="hud-btn"
            title="Zoom to within 1,000,000 km"
            (click)="store.zoomSelectedToOneMillionKm()"
          >
            1M km
          </button>
          <button
            type="button"
            class="hud-btn"
            [class.active]="view.isFollowed"
            (click)="store.followSelected()"
          >
            {{ view.isFollowed ? 'Following' : 'Follow (F)' }}
          </button>
          <button type="button" class="hud-btn danger" (click)="store.removeSelected()">
            Remove
          </button>
        </div>
      </aside>
    }
  `,
  styles: [
    `
      .inspector {
        position: fixed;
        top: var(--hud-top-offset, 64px);
        right: max(12px, env(safe-area-inset-right));
        width: min(290px, calc(100vw - 24px));
        max-height: calc(
          100vh - var(--hud-top-offset, 64px) - var(--hud-bottom-offset, 140px) - 8px
        );
        overflow-y: auto;
        padding: 12px 14px;
        z-index: 25;
      }

      @media (max-width: 1024px), (max-height: 540px) {
        .inspector {
          top: var(--hud-top-offset, 56px);
          right: max(8px, env(safe-area-inset-right));
          max-height: calc(
            100vh - var(--hud-top-offset, 56px) - var(--hud-bottom-offset, 120px) - 8px
          );
          overflow-y: auto;
          z-index: 30;
        }
      }

      .header {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 8px;
      }

      .title-row {
        display: flex;
        align-items: center;
        gap: 8px;
      }

      h2 {
        margin: 0;
        font-size: 15px;
      }

      .dot {
        width: 11px;
        height: 11px;
        border-radius: 50%;
      }

      .close-btn {
        min-height: 28px;
        padding: 0 8px;
      }

      .fact {
        margin: 6px 0 10px;
        color: var(--text-secondary);
        font-size: 12px;
      }

      .metrics {
        display: grid;
        grid-template-columns: auto 1fr;
        gap: 5px 12px;
        margin: 0 0 12px;
        font-size: 12px;
      }

      dt {
        color: var(--text-secondary);
        font-family: var(--font-sans);
      }

      dd {
        margin: 0;
        text-align: right;
      }

      .actions {
        display: flex;
        gap: 8px;
      }

      .actions .hud-btn {
        flex: 1;
      }
    `,
  ],
})
export class BodyInspectorComponent {
  protected readonly store = inject(GravitationStore);
}
