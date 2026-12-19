import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { GravitationStore } from '../state/gravitation.store';

@Component({
  selector: 'app-conservation-hud',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (store.telemetry()?.overlays?.showConservationHud && store.conservationView(); as c) {
      <aside class="hud-panel readout mono" aria-label="Conservation laws readout">
        <div class="row">
          <span class="k">t</span>
          <span class="v">{{ c.simTime }}</span>
        </div>
        <div class="row">
          <span class="k">|ΔE/E₀|</span>
          <span class="v ok">{{ c.energyDrift }}</span>
        </div>
        <div class="row">
          <span class="k">|P|</span>
          <span class="v">{{ c.momentumMag }}</span>
        </div>
        <div class="row">
          <span class="k">|L|</span>
          <span class="v">{{ c.angularMag }}</span>
        </div>
        <div class="row">
          <span class="k">|h| GW</span>
          <span class="v">{{ c.gwStrain }}</span>
        </div>
      </aside>
    }
  `,
  styles: [
    `
      .readout {
        position: fixed;
        bottom: max(12px, env(safe-area-inset-bottom));
        left: max(12px, env(safe-area-inset-left));
        padding: 7px 10px;
        font-size: 11px;
        min-width: 140px;
        z-index: 15;
        pointer-events: none;
      }

      .row {
        display: flex;
        justify-content: space-between;
        gap: 12px;
      }

      .k {
        color: var(--text-secondary);
      }

      .ok {
        color: var(--accent-green);
      }

      @media (max-width: 960px) {
        .readout {
          display: none;
        }
      }
    `,
  ],
})
export class ConservationHudComponent {
  protected readonly store = inject(GravitationStore);
}
