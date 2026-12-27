import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { RouterOutlet } from '@angular/router';
import { PwaUpdateService } from './state/pwa-update.service';

@Component({
  selector: 'app-root',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterOutlet],
  template: `
    @if (pwaUpdate.updateReady()) {
      <button
        type="button"
        class="pwa-update-banner"
        role="status"
        aria-live="polite"
        (click)="pwaUpdate.applyUpdateNow()"
      >
        @if (pwaUpdate.remoteVersionLabel(); as remoteLabel) {
          New Gravitation update ({{ remoteLabel }}) — Tap to refresh
        } @else {
          New Gravitation update ready — Tap to refresh
        }
      </button>
    }
    <router-outlet />
  `,
  styles: [
    `
      .pwa-update-banner {
        position: fixed;
        top: max(12px, env(safe-area-inset-top));
        left: 50%;
        transform: translateX(-50%);
        z-index: 60;
        padding: 10px 18px;
        border: 1px solid rgba(86, 240, 255, 0.72);
        border-radius: 999px;
        background: rgba(8, 22, 44, 0.96);
        color: #7df5ff;
        font-size: 13px;
        font-weight: 700;
        letter-spacing: 0.02em;
        box-shadow: 0 8px 28px rgba(0, 0, 0, 0.55);
        cursor: pointer;
        white-space: nowrap;
      }

      .pwa-update-banner:hover,
      .pwa-update-banner:focus-visible {
        background: rgba(16, 40, 74, 0.98);
        outline: 2px solid #56f0ff;
        outline-offset: 2px;
      }
    `,
  ],
})
export class AppComponent {
  protected readonly pwaUpdate = inject(PwaUpdateService);

  public constructor() {
    this.pwaUpdate.init();
  }
}
