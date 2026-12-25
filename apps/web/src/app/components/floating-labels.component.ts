import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { LabelDetailLevel } from '@gravitation/engine';
import { GravitationStore } from '../state/gravitation.store';

@Component({
  selector: 'app-floating-labels',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (store.telemetry(); as t) {
      @if (t.overlays.showFloatingLabels && t.projectedLabels.length > 0) {
        <div class="labels-layer" aria-hidden="true">
          @for (lbl of t.projectedLabels; track lbl.id) {
            <div
              class="body-tag mono"
              [class.minimal]="lbl.detailLevel === detailMinimal"
              [class.habitable]="lbl.habitable && lbl.detailLevel !== detailMinimal"
              [style.transform]="'translate3d(' + lbl.xPx + 'px, ' + lbl.yPx + 'px, 0)'"
            >
              <span class="tag-dot" [style.background]="lbl.accentHex"></span>
              <span class="tag-name">{{ lbl.shortName }}</span>
              @if (lbl.detailLevel !== detailMinimal) {
                <span class="tag-meta">{{ lbl.massLabel }}</span>
                @if (lbl.tempK > 0) {
                  <span class="tag-meta">{{ lbl.tempK.toLocaleString() }} K</span>
                }
                @if (lbl.habitable) {
                  <span class="tag-hab">HZ</span>
                }
              }
            </div>
          }
        </div>
      }
    }
  `,
  styles: [
    `
      .labels-layer {
        position: fixed;
        inset: 0;
        pointer-events: none;
        overflow: hidden;
        z-index: 12;
      }

      .body-tag {
        position: absolute;
        top: 0;
        left: 0;
        margin: 14px 0 0 10px;
        display: inline-flex;
        align-items: center;
        gap: 5px;
        padding: 2px 7px;
        border-radius: 999px;
        border: 1px solid rgba(120, 175, 240, 0.28);
        background: rgba(6, 12, 26, 0.68);
        backdrop-filter: blur(4px);
        font-size: 10px;
        line-height: 1.2;
        white-space: nowrap;
        color: var(--text-primary);
        will-change: transform;
      }

      .body-tag.minimal {
        padding: 1px 6px;
        background: rgba(6, 12, 26, 0.56);
        border-color: rgba(120, 175, 240, 0.22);
      }

      .body-tag.habitable {
        border-color: rgba(77, 255, 158, 0.65);
      }

      .tag-dot {
        width: 6px;
        height: 6px;
        border-radius: 50%;
        flex-shrink: 0;
      }

      .tag-name {
        font-weight: 700;
      }

      .tag-meta {
        color: var(--text-secondary);
      }

      .tag-hab {
        padding: 0 4px;
        border-radius: 999px;
        background: rgba(34, 197, 94, 0.25);
        color: var(--accent-green);
        font-weight: 700;
        font-size: 9px;
      }
    `,
  ],
})
export class FloatingLabelsComponent {
  protected readonly store = inject(GravitationStore);
  protected readonly detailMinimal = LabelDetailLevel.Minimal;
}
