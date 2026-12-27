import {
  afterNextRender,
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  inject,
  OnDestroy,
  viewChild,
} from '@angular/core';
import { BodyKind, FlightMode } from '@gravitation/engine/core';
import { GravitationBugSmasherService } from '../bug-smasher/bug-smasher.service';
import { BodyInspectorComponent } from '../components/body-inspector.component';
import { CelestialDockComponent } from '../components/celestial-dock.component';
import { ChallengesDrawerComponent } from '../components/challenges-drawer.component';
import { ConservationHudComponent } from '../components/conservation-hud.component';
import { FloatingLabelsComponent } from '../components/floating-labels.component';
import { ObjectRosterComponent } from '../components/object-roster.component';
import { RelativityLabComponent } from '../components/relativity-lab.component';
import { SpaceshipHudComponent } from '../components/spaceship-hud.component';
import { TopBarComponent } from '../components/top-bar.component';
import { GravitationStore } from '../state/gravitation.store';

const SHORTCUT_KINDS: Readonly<Record<string, BodyKind>> = {
  '1': BodyKind.BlueGiant,
  '2': BodyKind.Sun,
  '3': BodyKind.RedDwarf,
  '4': BodyKind.WhiteDwarf,
  '5': BodyKind.Jupiter,
  '6': BodyKind.Earth,
  '7': BodyKind.Moon,
};

@Component({
  selector: 'app-simulator-page',
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    '(window:keydown)': 'onKeyDown($event)',
    '(window:keyup)': 'onKeyUp($event)',
    '(window:blur)': 'onWindowBlur()',
  },
  imports: [
    TopBarComponent,
    ObjectRosterComponent,
    SpaceshipHudComponent,
    CelestialDockComponent,
    BodyInspectorComponent,
    ChallengesDrawerComponent,
    RelativityLabComponent,
    ConservationHudComponent,
    FloatingLabelsComponent,
  ],
  template: `
    <main class="shell">
      <div #viewport class="cosmos-viewport"></div>

      @if (store.loading()) {
        <div class="overlay-status" role="status" aria-live="polite">
          <div class="hud-panel status-card">
            <h1>GRAVITATION</h1>
            <p>Initializing Rust/WASM physics core &amp; probing host GPU…</p>
          </div>
        </div>
      }

      @if (store.errorMessage(); as error) {
        <div class="overlay-status" role="alert">
          <div class="hud-panel status-card error">
            <h1>Unable to Start Simulation</h1>
            <p>{{ error }}</p>
            <button type="button" class="hud-btn retry-btn" (click)="reloadSimulator()">
              Reload Simulator
            </button>
          </div>
        </div>
      }

      @if (store.telemetry()?.graphicsContextLost) {
        <div class="overlay-status" role="alert" aria-live="assertive">
          <div class="hud-panel status-card error">
            <h1>Graphics Context Lost</h1>
            <p>
              {{
                store.telemetry()?.graphicsContextMessage ??
                  'Your GPU reset the graphics context. Reload to resume rendering.'
              }}
            </p>
            <button type="button" class="hud-btn retry-btn" (click)="reloadSimulator()">
              Reload Simulator
            </button>
          </div>
        </div>
      }

      @if (!store.loading() && store.errorMessage() === null) {
        <app-top-bar />
        <app-floating-labels />
        @if (store.telemetry()?.recentEvent; as ev) {
          <div class="hud-panel event-toast" role="status" aria-live="polite">
            <span class="event-title">{{ ev.title }}</span>
            <span class="event-detail">{{ ev.detail }}</span>
          </div>
        }
        <app-object-roster />
        <app-relativity-lab />
        <app-challenges-drawer />
        <app-body-inspector />
        <app-spaceship-hud />
        <app-conservation-hud />
        <app-celestial-dock />
      }
    </main>
  `,
  styles: [
    `
      .shell {
        position: fixed;
        inset: 0;
        overflow: hidden;
        background: var(--bg-cosmos);
        -webkit-user-select: none;
        user-select: none;
      }

      .cosmos-viewport {
        width: 100%;
        height: 100%;
      }

      .overlay-status {
        position: fixed;
        inset: 0;
        display: flex;
        align-items: center;
        justify-content: center;
        background: var(--backdrop-overlay);
        z-index: 40;
      }

      .retry-btn {
        margin-top: 14px;
      }

      .status-card {
        padding: 24px 32px;
        text-align: center;
      }

      .status-card h1 {
        margin: 0 0 8px;
        font-size: 18px;
        letter-spacing: 0.16em;
        color: var(--accent-cyan);
      }

      .status-card p {
        margin: 0;
        color: var(--text-secondary);
      }

      .status-card.error h1 {
        color: var(--accent-red);
      }

      .event-toast {
        position: fixed;
        top: 64px;
        left: 50%;
        transform: translateX(-50%);
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 2px;
        padding: 8px 16px;
        border-color: var(--border-active);
        background: var(--surface-glass-strong);
        z-index: 28;
        pointer-events: none;
        animation: toast-in 180ms ease-out;
      }

      @media (max-width: 1460px) {
        .event-toast {
          top: 110px;
        }
      }

      .event-title {
        font-size: 12px;
        font-weight: 700;
        letter-spacing: 0.08em;
        text-transform: uppercase;
        color: var(--accent-cyan);
      }

      .event-detail {
        font-size: 11px;
        color: var(--text-secondary);
      }

      @keyframes toast-in {
        from {
          opacity: 0;
          transform: translate(-50%, -6px);
        }
        to {
          opacity: 1;
          transform: translate(-50%, 0);
        }
      }

      @media (prefers-reduced-motion: reduce) {
        .event-toast {
          animation: none;
        }
      }
    `,
  ],
})
export class SimulatorPageComponent implements OnDestroy {
  protected readonly store = inject(GravitationStore);
  private readonly bugSmasher = inject(GravitationBugSmasherService);
  private readonly viewportRef = viewChild.required<ElementRef<HTMLElement>>('viewport');
  private spacePanHeld = false;

  public constructor() {
    afterNextRender(() => {
      void this.initializeSimulator();
    });
  }

  private async initializeSimulator(): Promise<void> {
    await this.store.mount(this.viewportRef().nativeElement);
    await this.bugSmasher.initialize();
  }

  public ngOnDestroy(): void {
    this.bugSmasher.dispose();
    this.store.dispose();
  }

  protected onKeyDown(event: KeyboardEvent): void {
    const target = event.target as HTMLElement | null;
    if (
      target !== null &&
      (target.tagName === 'INPUT' ||
        target.tagName === 'SELECT' ||
        target.tagName === 'TEXTAREA' ||
        target.tagName === 'BUG-SMASHER-WIDGET')
    ) {
      return;
    }

    const inFlight = this.store.telemetry()?.flightMode === FlightMode.Spaceship;
    if (event.key.toLowerCase() === 'v') {
      this.store.toggleFlightMode();
      return;
    }

    if (inFlight && event.code === 'Space') {
      return;
    }

    if (event.code === 'Space') {
      event.preventDefault();
      if (!event.repeat) {
        this.spacePanHeld = true;
        this.store.setSpacePanActive(true);
      }
      return;
    }

    const shortcutKind = SHORTCUT_KINDS[event.key];
    if (shortcutKind !== undefined) {
      this.store.armPlacement(shortcutKind);
      return;
    }

    if (!inFlight && !event.ctrlKey && !event.metaKey && !event.altKey) {
      const orbitStepRad = 0.08;
      const panStepPx = 48;
      switch (event.key) {
        case 'ArrowLeft':
          event.preventDefault();
          if (event.shiftKey) {
            this.store.panCamera(panStepPx, 0);
          } else {
            this.store.orbitCamera(orbitStepRad, 0);
          }
          return;
        case 'ArrowRight':
          event.preventDefault();
          if (event.shiftKey) {
            this.store.panCamera(-panStepPx, 0);
          } else {
            this.store.orbitCamera(-orbitStepRad, 0);
          }
          return;
        case 'ArrowUp':
          event.preventDefault();
          if (event.shiftKey) {
            this.store.panCamera(0, panStepPx);
          } else {
            this.store.orbitCamera(0, -orbitStepRad);
          }
          return;
        case 'ArrowDown':
          event.preventDefault();
          if (event.shiftKey) {
            this.store.panCamera(0, -panStepPx);
          } else {
            this.store.orbitCamera(0, orbitStepRad);
          }
          return;
        case '+':
        case '=':
          event.preventDefault();
          this.store.zoomCamera(0.85);
          return;
        case '-':
        case '_':
          event.preventDefault();
          this.store.zoomCamera(1.18);
          return;
        default:
          break;
      }
    }

    switch (event.key.toLowerCase()) {
      case 'o':
        this.store.togglePlacementMode();
        break;
      case 'g':
        this.store.toggleOverlay('showSpacetimeGrid');
        break;
      case 'l':
        this.store.toggleOverlay('showLensing');
        break;
      case 'h':
        this.store.toggleOverlay('showHabitableZone');
        break;
      case 't':
        this.store.toggleOverlay('showFloatingLabels');
        break;
      case 'f':
        this.store.followSelected();
        break;
      case 'm':
        this.store.toggleAudio();
        break;
      case 'y':
        this.store.toggleInvertControls();
        break;
      case 'home':
        this.store.recenterOnCenterOfMass();
        break;
      case 'r':
        if (event.shiftKey) {
          this.store.resetScenario();
        } else {
          this.store.recenterOnCenterOfMass();
        }
        break;
      case 'escape':
        this.store.armPlacement(null);
        this.store.closeLab();
        this.store.closeChallenges();
        this.store.closeControls();
        this.store.closeRoster();
        this.store.closeInspector();
        break;
      default:
        break;
    }
  }

  protected onKeyUp(event: KeyboardEvent): void {
    if (event.code === 'Space' && this.spacePanHeld) {
      this.spacePanHeld = false;
      const panned = this.store.setSpacePanActive(false);
      if (!panned) {
        this.store.togglePaused();
      }
    }
  }

  protected reloadSimulator(): void {
    void this.store.mount(this.viewportRef().nativeElement);
  }

  protected onWindowBlur(): void {
    if (this.spacePanHeld) {
      this.spacePanHeld = false;
      this.store.setSpacePanActive(false);
    }
  }
}
