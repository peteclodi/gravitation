import { ChangeDetectionStrategy, Component, ElementRef, inject, viewChild } from '@angular/core';
import { RouterLink } from '@angular/router';
import { PwaUpdateService } from '../state/pwa-update.service';

@Component({
  selector: 'app-help-shortcuts',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink],
  template: `
    <div class="help-utility-group">
      <button
        type="button"
        class="hud-btn help-btn"
        aria-label="Help and keyboard shortcuts"
        title="Help & Keyboard Shortcuts"
        (click)="openDialog()"
      >
        ?
      </button>
    </div>

    <dialog
      #helpDialog
      class="hud-panel help-dialog"
      aria-labelledby="help-dialog-title"
      (click)="onBackdropClick($event)"
    >
      <div class="dialog-head">
        <h2 id="help-dialog-title">Help &amp; Keyboard Shortcuts</h2>
        <button
          type="button"
          class="hud-btn close-btn"
          aria-label="Close help dialog"
          (click)="closeDialog()"
        >
          ✕
        </button>
      </div>

      <section class="help-section" aria-label="Camera and simulation shortcuts">
        <h3>Simulator Controls</h3>
        <dl class="shortcut-list">
          <div>
            <dt><kbd>Space</kbd></dt>
            <dd>Play / pause (or hold + drag to pan)</dd>
          </div>
          <div>
            <dt><kbd>Arrows</kbd></dt>
            <dd>Orbit camera (hold <kbd>Shift</kbd> to pan)</dd>
          </div>
          <div>
            <dt><kbd>+</kbd> / <kbd>−</kbd></dt>
            <dd>Zoom in / out</dd>
          </div>
          <div>
            <dt><kbd>R</kbd> / <kbd>Home</kbd></dt>
            <dd>Recenter on barycenter (<kbd>Shift+R</kbd> resets)</dd>
          </div>
          <div>
            <dt><kbd>1</kbd>–<kbd>7</kbd></dt>
            <dd>Arm celestial body placement</dd>
          </div>
          <div>
            <dt><kbd>O</kbd></dt>
            <dd>Cycle Auto-Orbit / Free Drop / Slingshot</dd>
          </div>
          <div>
            <dt><kbd>V</kbd></dt>
            <dd>Toggle Spaceship Cockpit mode</dd>
          </div>
          <div>
            <dt><kbd>Y</kbd></dt>
            <dd>Invert camera/cockpit look controls</dd>
          </div>
          <div>
            <dt><kbd>G</kbd> / <kbd>L</kbd> / <kbd>H</kbd> / <kbd>T</kbd></dt>
            <dd>Toggle Grid / Lensing / Habitable Zone / Labels</dd>
          </div>
          <div>
            <dt><kbd>F</kbd> / <kbd>M</kbd> / <kbd>Esc</kbd></dt>
            <dd>Follow selected / Mute audio / Close panels</dd>
          </div>
        </dl>
      </section>

      <footer class="help-footer">
        <span class="release-meta mono" [title]="pwaUpdate.releaseTooltip">
          v{{ pwaUpdate.appVersion }} ({{ pwaUpdate.shortSha }}) · Built
          {{ pwaUpdate.builtAtLabel }}
        </span>
        <div class="footer-links">
          <a routerLink="/" class="hud-btn nav-link" (click)="closeDialog()">Simulator</a>
          <a routerLink="/downloads" class="hud-btn nav-link" (click)="closeDialog()">Downloads</a>
        </div>
      </footer>
    </dialog>
  `,
  styles: [
    `
      .help-utility-group {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        pointer-events: auto;
      }

      .help-btn {
        min-width: 34px;
        min-height: 34px;
        padding: 0 9px;
        font-weight: 700;
      }

      .help-dialog {
        width: min(440px, calc(100vw - 24px));
        max-height: min(85vh, 680px);
        overflow-y: auto;
        padding: 18px;
        color: var(--text-primary);
        background: var(--surface-glass-strong);
        border: 1px solid var(--border-active);
      }

      .help-dialog::backdrop {
        background: var(--backdrop-overlay);
        backdrop-filter: blur(4px);
      }

      .dialog-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        margin-bottom: 14px;
      }

      .dialog-head h2 {
        margin: 0;
        font-size: 16px;
        color: var(--accent-cyan);
      }

      .close-btn {
        min-height: 32px;
        min-width: 32px;
        padding: 0;
      }

      .help-section {
        margin-bottom: 14px;
      }

      .help-section h3 {
        margin: 0 0 8px;
        font-size: 11px;
        text-transform: uppercase;
        letter-spacing: 0.08em;
        color: var(--text-secondary);
      }

      .shortcut-list {
        margin: 0;
        display: flex;
        flex-direction: column;
        gap: 6px;
      }

      .shortcut-list > div {
        display: grid;
        grid-template-columns: 128px 1fr;
        gap: 8px;
        align-items: baseline;
        font-size: 12px;
      }

      .shortcut-list dt {
        color: var(--text-primary);
      }

      .shortcut-list dd {
        margin: 0;
        color: var(--text-secondary);
      }

      kbd {
        font-family: var(--font-mono);
        font-size: 10.5px;
        padding: 1px 5px;
        border-radius: 4px;
        border: 1px solid var(--border-subtle);
        background: var(--surface-control);
        color: var(--text-primary);
      }

      .help-footer {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
        align-items: center;
        justify-content: space-between;
        padding-top: 10px;
        border-top: 1px solid var(--border-subtle);
      }

      .footer-links {
        display: inline-flex;
        gap: 8px;
      }

      .release-meta {
        font-size: 10.5px;
        color: var(--text-secondary);
      }

      .nav-link {
        text-decoration: none;
      }
    `,
  ],
})
export class HelpShortcutsComponent {
  protected readonly pwaUpdate = inject(PwaUpdateService);
  private readonly dialogRef = viewChild.required<ElementRef<HTMLDialogElement>>('helpDialog');

  protected openDialog(): void {
    const dialog = this.dialogRef().nativeElement;
    if (!dialog.open) {
      dialog.showModal();
    }
  }

  protected closeDialog(): void {
    const dialog = this.dialogRef().nativeElement;
    if (dialog.open) {
      dialog.close();
    }
  }

  protected onBackdropClick(event: MouseEvent): void {
    const dialog = this.dialogRef().nativeElement;
    if (event.target === dialog) {
      this.closeDialog();
    }
  }
}
