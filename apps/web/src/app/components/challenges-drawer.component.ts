import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { ChallengeId, GoldilocksZoneState } from '@gravitation/engine/core';
import { GravitationStore } from '../state/gravitation.store';

@Component({
  selector: 'app-challenges-drawer',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (store.challengesOpen() && store.telemetry()?.challenges; as snap) {
      <section class="hud-panel drawer" aria-label="Cosmic Challenges">
        <div class="drawer-head">
          <div class="head-title">
            <h2>Cosmic Challenges</h2>
            <span class="counter mono">{{ snap.completedCount }} / {{ snap.totalCount }}</span>
          </div>
          <div class="head-actions">
            <button
              type="button"
              class="hud-btn mini-btn"
              (click)="store.resetChallenges()"
              aria-label="Reset challenge progress"
            >
              Reset
            </button>
            <button
              type="button"
              class="hud-btn close-btn"
              aria-label="Close Challenges"
              (click)="store.closeChallenges()"
            >
              ✕
            </button>
          </div>
        </div>

        <div class="card-list">
          @for (item of snap.items; track item.id) {
            <article class="challenge-card" [class.completed]="item.completed">
              <div class="card-top">
                <div class="card-title-row">
                  <span
                    class="badge-icon"
                    [class.done]="item.completed"
                    [attr.aria-label]="item.completed ? 'Completed' : 'In progress'"
                  >
                    {{ item.completed ? '✓' : '○' }}
                  </span>
                  <span class="card-title">{{ item.title }}</span>
                </div>
                <span class="status-text mono">{{ item.statusText }}</span>
              </div>

              <p class="card-desc">{{ item.description }}</p>

              @if (item.id === challengeEnum.GoldilocksArchitect) {
                <div class="goldilocks-meter" aria-label="Earth climate zone">
                  <div class="meter-row">
                    <span
                      class="zone-pill cold"
                      [class.active]="snap.goldilocksState === zoneEnum.TooCold"
                    >
                      Too Cold
                    </span>
                    <span
                      class="zone-pill right"
                      [class.active]="snap.goldilocksState === zoneEnum.JustRight"
                    >
                      Just Right
                    </span>
                    <span
                      class="zone-pill hot"
                      [class.active]="snap.goldilocksState === zoneEnum.TooHot"
                    >
                      Too Hot
                    </span>
                  </div>
                  <div class="earth-temp mono">
                    @if (snap.earthTempK !== null) {
                      Earth: {{ snap.earthTempK.toFixed(0) }} K (target 273–373 K)
                    } @else {
                      Add an Earth to measure climate
                    }
                  </div>
                </div>
              }

              <div
                class="progress-track"
                role="progressbar"
                [attr.aria-valuenow]="percent(item.progress)"
                aria-valuemin="0"
                aria-valuemax="100"
              >
                <div class="progress-fill" [style.width.%]="percent(item.progress)"></div>
              </div>
            </article>
          }
        </div>
      </section>
    }
  `,
  styles: [
    `
      .drawer {
        position: fixed;
        top: var(--hud-top-offset, 64px);
        right: max(12px, env(safe-area-inset-right));
        width: min(336px, calc(100vw - 24px));
        max-height: calc(
          100vh - var(--hud-top-offset, 64px) - var(--hud-bottom-offset, 140px) - 8px
        );
        overflow-y: auto;
        padding: 12px 14px;
        z-index: 26;
      }

      @media (max-width: 1024px), (max-height: 540px) {
        .drawer {
          top: var(--hud-top-offset, 56px);
          right: max(8px, env(safe-area-inset-right));
          width: min(320px, calc(100vw - 16px));
          max-height: calc(
            100vh - var(--hud-top-offset, 56px) - var(--hud-bottom-offset, 120px) - 8px
          );
          z-index: 30;
        }
      }

      .drawer-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 8px;
        margin-bottom: 10px;
      }

      .head-title {
        display: flex;
        align-items: center;
        gap: 8px;
      }

      h2 {
        margin: 0;
        font-size: 14px;
        letter-spacing: 0.04em;
      }

      .counter {
        font-size: 11px;
        padding: 2px 7px;
        border-radius: 999px;
        border: 1px solid color-mix(in srgb, var(--accent-green) 45%, transparent);
        background: var(--accent-green-soft);
        color: var(--accent-green-text);
      }

      .head-actions {
        display: flex;
        align-items: center;
        gap: 6px;
      }

      .mini-btn,
      .close-btn {
        min-height: 26px;
        padding: 0 8px;
        font-size: 11px;
      }

      .card-list {
        display: flex;
        flex-direction: column;
        gap: 8px;
      }

      .challenge-card {
        padding: 9px 10px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-subtle);
        background: var(--surface-card);
      }

      .challenge-card.completed {
        border-color: color-mix(in srgb, var(--accent-green) 55%, transparent);
        background: var(--surface-card-done);
      }

      .card-top {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 8px;
        margin-bottom: 4px;
      }

      .card-title-row {
        display: flex;
        align-items: center;
        gap: 6px;
        min-width: 0;
      }

      .badge-icon {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        width: 18px;
        height: 18px;
        border-radius: 50%;
        font-size: 11px;
        font-weight: 700;
        border: 1px solid rgba(160, 195, 240, 0.4);
        color: var(--text-secondary);
        flex-shrink: 0;
      }

      .badge-icon.done {
        border-color: var(--accent-green);
        background: var(--accent-green-soft);
        color: var(--accent-green);
      }

      .card-title {
        font-size: 12px;
        font-weight: 600;
        color: var(--text-primary);
      }

      .status-text {
        font-size: 10px;
        color: var(--accent-cyan);
        white-space: nowrap;
      }

      .challenge-card.completed .status-text {
        color: var(--accent-green);
      }

      .card-desc {
        margin: 0 0 7px;
        font-size: 11px;
        line-height: 1.35;
        color: var(--text-secondary);
      }

      .goldilocks-meter {
        margin-bottom: 7px;
        padding: 6px 7px;
        border-radius: var(--radius-sm);
        background: var(--surface-inset);
        border: 1px solid var(--border-subtle);
      }

      .meter-row {
        display: grid;
        grid-template-columns: 1fr 1fr 1fr;
        gap: 4px;
        margin-bottom: 4px;
      }

      .zone-pill {
        text-align: center;
        font-size: 10px;
        font-weight: 600;
        padding: 2px 4px;
        border-radius: 4px;
        border: 1px solid var(--zone-pill-border);
        background: var(--zone-pill-bg);
        color: var(--zone-pill-fg);
      }

      .zone-pill.cold.active {
        color: var(--accent-cyan-text);
        border-color: var(--accent-cyan-border);
        background: var(--accent-cyan-soft);
      }

      .zone-pill.right.active {
        color: var(--accent-green-text);
        border-color: var(--accent-green);
        background: var(--accent-green-soft);
      }

      .zone-pill.hot.active {
        color: var(--accent-red-text);
        border-color: var(--accent-red-border);
        background: var(--accent-red-soft);
      }

      .earth-temp {
        font-size: 10px;
        color: var(--text-secondary);
        text-align: center;
      }

      .progress-track {
        height: 4px;
        width: 100%;
        border-radius: 999px;
        background: var(--surface-track);
        overflow: hidden;
      }

      .progress-fill {
        height: 100%;
        border-radius: 999px;
        background: linear-gradient(
          90deg,
          var(--accent-progress-start),
          var(--accent-progress-end)
        );
        transition: width 180ms ease-out;
      }

      @media (prefers-reduced-motion: reduce) {
        .progress-fill {
          transition: none;
        }
      }
    `,
  ],
})
export class ChallengesDrawerComponent {
  protected readonly store = inject(GravitationStore);
  protected readonly challengeEnum = ChallengeId;
  protected readonly zoneEnum = GoldilocksZoneState;

  protected percent(progress: number): number {
    return Math.round(Math.max(0, Math.min(1, progress)) * 100);
  }
}
