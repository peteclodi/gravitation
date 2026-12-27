import {
  ChangeDetectionStrategy,
  Component,
  computed,
  inject,
  resource,
  signal,
} from '@angular/core';
import { RouterLink } from '@angular/router';
import { HelpShortcutsComponent } from '../components/help-shortcuts.component';
import { PwaUpdateService } from '../state/pwa-update.service';
import {
  ArtifactFormat,
  DetectedDevice,
  detectUserDevice,
  DownloadArtifact,
  DownloadPlatform,
  DownloadsManifest,
  FALLBACK_DOWNLOAD_URLS,
  formatBuildDate,
  formatBytes,
  parseDownloadsManifest,
  recommendedPlatformForDevice,
} from '../downloads/downloads.model';

interface PlatformMeta {
  readonly platform: DownloadPlatform;
  readonly label: string;
  readonly ctaLabel: string;
  readonly primaryFormat: ArtifactFormat | null;
}

const DEFAULT_DEB_FILENAME = 'gravitation_2.0.0_amd64.deb';

@Component({
  selector: 'app-downloads-page',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, HelpShortcutsComponent],
  template: `
    <div class="dl-page">
      <div class="dl-backdrop" aria-hidden="true"></div>

      <header class="dl-nav">
        <a routerLink="/" class="dl-brand">
          <img src="icons/gravitation.svg" alt="" width="28" height="28" />
          <span>GRAVITATION</span>
        </a>

        <div class="dl-nav-actions">
          @if (manifest(); as m) {
            <span class="release-pill mono" [title]="'Built ' + m.builtAt">
              v{{ m.appVersion }} · {{ m.shortSha }} · Built {{ formatDate(m.builtAt) }}
            </span>
          }
          <button
            type="button"
            class="hud-btn refresh-btn"
            [disabled]="manifestResource.isLoading()"
            title="Check for newer release"
            aria-label="Refresh release manifest"
            (click)="refreshManifest()"
          >
            ↻
          </button>
          <a routerLink="/" class="hud-btn nav-cta">← Launch Web Simulator</a>
          <app-help-shortcuts />
        </div>
      </header>

      <main class="dl-container">
        <section class="dl-hero hud-panel">
          <div class="hero-copy">
            <span class="eyebrow">Native Rust · Direct GPU Acceleration · Zero WebView</span>
            <h1>Install Gravitation on Any Device</h1>
            <p class="hero-desc">
              Run the exact same high-precision IAS15 &amp; Post-Newtonian physics engine natively
              on Windows, Amazon Fire HD 10, and Intel Chromebooks—or play instantly in your browser
              on iPad, iPhone, and desktop.
            </p>
          </div>

          <div class="hero-cta">
            <span class="detect-label">{{ detectedDeviceLabel() }}</span>
            @if (recommendedPlatform() === platformEnum.WebPwa) {
              <a routerLink="/" class="dl-btn primary large">Launch Web Simulator →</a>
            } @else {
              <a [href]="recommendedUrl()" class="dl-btn primary large" download>
                {{ recommendedCtaLabel() }}
                @if (recommendedSize(); as size) {
                  <span class="btn-size mono">{{ size }}</span>
                }
              </a>
            }
            @if (manifest()?.runUrl; as runUrl) {
              <a [href]="runUrl" target="_blank" rel="noopener noreferrer" class="ci-link mono">
                View release on GitHub →
              </a>
            } @else if (manifestResource.isLoading()) {
              <span class="ci-link mono">Checking latest release manifest…</span>
            }
          </div>
        </section>

        @if (manifestResource.error()) {
          <div class="hud-panel dl-notice" role="status">
            Showing direct fallback links—could not load release metadata manifest right now.
          </div>
        }

        <section class="dl-grid" aria-label="Platform installers">
          <!-- Windows Card -->
          <article
            class="dl-card hud-panel"
            [class.is-recommended]="recommendedPlatform() === platformEnum.Windows"
          >
            <header class="card-head">
              <div class="card-title-row">
                <h2>Windows 10 / 11</h2>
                @if (recommendedPlatform() === platformEnum.Windows) {
                  <span class="rec-badge">Recommended</span>
                }
              </div>
              <p class="card-sub mono">x86_64 · DirectX 12 / Vulkan / OpenGL</p>
            </header>

            <div class="card-body">
              <p>
                Native desktop build with full multi-tier GPU probing—tuned for GTX 650 Ti Boost (2
                GB), GTX 1060 (3 GB+), and modern laptops with zero browser overhead.
              </p>
              <div class="chip-row">
                <span class="spec-chip">~18 MB Native</span>
                <span class="spec-chip">Zero WebView</span>
                <span class="spec-chip">Mouse + Keyboard</span>
              </div>
            </div>

            <footer class="card-footer">
              <div class="cta-stack">
                <a [href]="artifactUrl(formatEnum.Msi)" class="dl-btn primary" download>
                  <span>Download Installer (.msi)</span>
                  <span class="btn-size mono">{{ artifactSize(formatEnum.Msi) }}</span>
                </a>
                <a [href]="artifactUrl(formatEnum.Exe)" class="dl-btn secondary" download>
                  <span>Portable Standalone (.exe)</span>
                  <span class="btn-size mono">{{ artifactSize(formatEnum.Exe) }}</span>
                </a>
              </div>

              <details class="install-guide">
                <summary>Windows install guide &amp; SmartScreen tip</summary>
                <ol class="guide-steps">
                  <li>
                    Run <code>Gravitation-Windows-x86_64.msi</code> (recommended) to add a Start
                    Menu shortcut, or open the portable <code>.exe</code> directly without
                    installing.
                  </li>
                  <li>
                    If Windows Defender SmartScreen appears (since indie CI builds are not
                    EV-signed), click <strong>More info</strong> → <strong>Run anyway</strong>.
                  </li>
                  <li>
                    Requires an up-to-date GPU driver with DirectX 12, Vulkan, or OpenGL 3.3+
                    support.
                  </li>
                </ol>
              </details>
            </footer>
          </article>

          <!-- Fire HD 10 & Android Card -->
          <article
            class="dl-card hud-panel"
            [class.is-recommended]="recommendedPlatform() === platformEnum.FireAndroid"
          >
            <header class="card-head">
              <div class="card-title-row">
                <h2>Fire HD 10 &amp; Android</h2>
                @if (recommendedPlatform() === platformEnum.FireAndroid) {
                  <span class="rec-badge">Recommended</span>
                }
              </div>
              <p class="card-sub mono">arm64-v8a · armeabi-v7a · x86_64</p>
            </header>

            <div class="card-body">
              <p>
                Single universal native APK built for Amazon Fire HD 10 tablets, Android phones, and
                ChromeOS Android runtime—complete with full multi-touch orbit, pinch-zoom, and
                cockpit controls.
              </p>
              <div class="chip-row">
                <span class="spec-chip">Universal Multi-ABI</span>
                <span class="spec-chip">Vulkan / OpenGL ES</span>
                <span class="spec-chip">Touch Controls</span>
              </div>
            </div>

            <footer class="card-footer">
              <div class="cta-stack">
                <a [href]="artifactUrl(formatEnum.Apk)" class="dl-btn primary" download>
                  <span>Download Native APK</span>
                  <span class="btn-size mono">{{ artifactSize(formatEnum.Apk) }}</span>
                </a>
              </div>

              <details class="install-guide">
                <summary>Fire HD 10 &amp; Android sideload steps</summary>
                <ol class="guide-steps">
                  <li>Tap <strong>Download Native APK</strong> on your tablet or phone.</li>
                  <li>
                    Open <strong>Settings</strong> → <strong>Security &amp; Privacy</strong> →
                    <strong>Install Unknown Apps</strong> and allow your browser (Silk or Chrome) or
                    <strong>Files</strong> app.
                  </li>
                  <li>
                    Tap the downloaded <code>.apk</code> notification (or find it in
                    <strong>Downloads</strong>) and press <strong>Install</strong>.
                  </li>
                  <li>
                    On Android 14+, if Play Protect asks, choose <strong>More details</strong> →
                    <strong>Install anyway</strong>.
                  </li>
                </ol>
              </details>
            </footer>
          </article>

          <!-- Intel Chromebook Card -->
          <article
            class="dl-card hud-panel"
            [class.is-recommended]="recommendedPlatform() === platformEnum.ChromebookLinux"
          >
            <header class="card-head">
              <div class="card-title-row">
                <h2>Intel Chromebook</h2>
                @if (recommendedPlatform() === platformEnum.ChromebookLinux) {
                  <span class="rec-badge">Recommended</span>
                }
              </div>
              <p class="card-sub mono">ChromeOS Linux (Crostini) amd64 · + Android APK</p>
            </header>

            <div class="card-body">
              <p>
                Native Linux desktop package with ALSA audio for Intel Chromebooks running the Linux
                Development Environment—plus the universal APK if you prefer Android mode.
              </p>
              <div class="cmd-box">
                <code class="mono" tabindex="0">{{ debCommand() }}</code>
                <button
                  type="button"
                  class="copy-btn"
                  [attr.aria-label]="'Copy install command'"
                  (click)="copyText(debCommand(), 'deb-cmd')"
                >
                  {{ copiedKey() === 'deb-cmd' ? 'Copied!' : 'Copy' }}
                </button>
              </div>
            </div>

            <footer class="card-footer">
              <div class="cta-stack">
                <a [href]="artifactUrl(formatEnum.Deb)" class="dl-btn primary" download>
                  <span>Download Linux (.deb)</span>
                  <span class="btn-size mono">{{ artifactSize(formatEnum.Deb) }}</span>
                </a>
                <a [href]="artifactUrl(formatEnum.Apk)" class="dl-btn secondary" download>
                  <span>Android Runtime APK</span>
                  <span class="btn-size mono">{{ artifactSize(formatEnum.Apk) }}</span>
                </a>
              </div>

              <details class="install-guide">
                <summary>Chromebook install steps</summary>
                <ol class="guide-steps">
                  <li>
                    Enable Linux once via <strong>Settings</strong> →
                    <strong>About ChromeOS</strong> → <strong>Developers</strong> →
                    <strong>Turn on Linux development environment</strong>.
                  </li>
                  <li>
                    Download <code>{{ debFilename() }}</code>, open the <strong>Files</strong> app,
                    right-click it, and pick <strong>Install with Linux</strong> (or run the command
                    above inside Terminal).
                  </li>
                  <li>
                    Prefer not to enable Linux? Use the <strong>Android Runtime APK</strong> button
                    instead.
                  </li>
                </ol>
              </details>
            </footer>
          </article>

          <!-- Web App / PWA Card -->
          <article
            class="dl-card hud-panel"
            [class.is-recommended]="recommendedPlatform() === platformEnum.WebPwa"
          >
            <header class="card-head">
              <div class="card-title-row">
                <h2>Web App (PWA)</h2>
                @if (recommendedPlatform() === platformEnum.WebPwa) {
                  <span class="rec-badge">Recommended</span>
                }
              </div>
              <p class="card-sub mono">iPad · iPhone · macOS · Any Modern Browser</p>
            </header>

            <div class="card-body">
              <p>
                Nothing to install! Powered by Rust/WASM SIMD128 and WebGPU / WebGL2 with instant
                refresh updates and full 2K NASA planetary textures.
              </p>
              <div class="chip-row">
                <span class="spec-chip">WASM SIMD128</span>
                <span class="spec-chip">WebGPU / WebGL2</span>
                <span class="spec-chip mono">
                  v{{ pwaUpdate.appVersion }} · {{ pwaUpdate.builtAtLabel }}
                </span>
              </div>
            </div>

            <footer class="card-footer">
              <div class="cta-stack">
                <a routerLink="/" class="dl-btn primary">Launch Web Simulator →</a>
              </div>

              <details class="install-guide">
                <summary>Add to Home Screen (iPad, iPhone &amp; Desktop)</summary>
                <ol class="guide-steps">
                  <li>
                    <strong>iPad / iPhone (Safari):</strong> Tap <strong>Share</strong> →
                    <strong>Add to Home Screen</strong> to launch full-screen like a native app.
                  </li>
                  <li>
                    <strong>Chrome / Edge (Desktop &amp; Chromebook):</strong> Click the
                    <strong>Install</strong> icon inside the address bar.
                  </li>
                  <li>
                    <strong>Android:</strong> Tap the browser menu (⋮) →
                    <strong>Add to Home screen</strong> / <strong>Install app</strong>.
                  </li>
                </ol>
              </details>
            </footer>
          </article>
        </section>

        @if (manifest(); as m) {
          <section class="dl-checksums hud-panel" aria-label="Build checksums and verification">
            <details>
              <summary>Verify download integrity (SHA-256 checksums)</summary>
              <div class="checksum-list">
                @for (item of m.artifacts; track item.id) {
                  <div class="checksum-row">
                    <div class="checksum-meta">
                      <span class="checksum-file">{{ item.filename }}</span>
                      <span class="checksum-size mono">{{ formatBytes(item.sizeBytes) }}</span>
                    </div>
                    <div class="checksum-hash-wrap">
                      <code class="mono checksum-hash" tabindex="0">{{ item.sha256 }}</code>
                      <button
                        type="button"
                        class="copy-btn"
                        [attr.aria-label]="'Copy SHA-256 for ' + item.filename"
                        (click)="copyText(item.sha256, item.id)"
                      >
                        {{ copiedKey() === item.id ? 'Copied!' : 'Copy' }}
                      </button>
                    </div>
                  </div>
                }
              </div>
            </details>
          </section>
        }

        <footer class="dl-footer">
          <span>Gravitation — True Native &amp; Web Relativistic N-Body Simulator</span>
          <a routerLink="/" class="footer-link">Back to Simulator</a>
        </footer>
      </main>
    </div>
  `,
  styles: [
    `
      .dl-page {
        position: fixed;
        inset: 0;
        overflow-y: auto;
        overflow-x: hidden;
        background: var(--bg-cosmos);
        color: var(--text-primary);
        -webkit-user-select: text;
        user-select: text;
      }

      .dl-backdrop {
        position: fixed;
        inset: 0;
        pointer-events: none;
        background:
          radial-gradient(ellipse 75% 55% at 15% 10%, rgba(44, 108, 220, 0.22), transparent 65%),
          radial-gradient(ellipse 65% 50% at 85% 20%, rgba(86, 212, 255, 0.14), transparent 60%),
          radial-gradient(ellipse 60% 45% at 50% 95%, rgba(77, 255, 158, 0.08), transparent 65%);
      }

      .dl-nav {
        position: sticky;
        top: 0;
        z-index: 10;
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        padding: max(12px, env(safe-area-inset-top)) max(18px, env(safe-area-inset-right)) 12px
          max(18px, env(safe-area-inset-left));
        background: var(--surface-nav);
        border-bottom: 1px solid var(--border-subtle);
        backdrop-filter: blur(14px);
        -webkit-backdrop-filter: blur(14px);
      }

      .dl-brand {
        display: inline-flex;
        align-items: center;
        gap: 10px;
        color: var(--accent-cyan);
        font-size: 14px;
        font-weight: 700;
        letter-spacing: 0.16em;
        text-decoration: none;
      }

      .dl-nav-actions {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 10px;
      }

      .release-pill {
        font-size: 11px;
        padding: 5px 10px;
        border-radius: var(--radius-pill);
        background: var(--surface-control);
        border: 1px solid var(--border-subtle);
        color: var(--text-secondary);
      }

      .refresh-btn {
        min-width: 34px;
        padding: 5px 9px;
        font-size: 14px;
        line-height: 1;
      }

      .refresh-btn:disabled {
        opacity: 0.5;
        cursor: wait;
      }

      .nav-cta {
        text-decoration: none;
      }

      .dl-container {
        position: relative;
        z-index: 1;
        max-width: 1160px;
        margin: 0 auto;
        padding: 28px max(16px, env(safe-area-inset-right)) max(40px, env(safe-area-inset-bottom))
          max(16px, env(safe-area-inset-left));
        display: flex;
        flex-direction: column;
        gap: 22px;
      }

      .dl-hero {
        padding: 28px;
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: space-between;
        gap: 24px;
        border-color: rgba(86, 212, 255, 0.34);
      }

      .hero-copy {
        flex: 1 1 360px;
        max-width: 640px;
      }

      .eyebrow {
        display: inline-block;
        font-size: 11px;
        font-weight: 600;
        letter-spacing: 0.12em;
        text-transform: uppercase;
        color: var(--accent-cyan);
        margin-bottom: 10px;
      }

      .hero-copy h1 {
        margin: 0 0 10px;
        font-size: clamp(26px, 4vw, 38px);
        line-height: 1.15;
        letter-spacing: -0.02em;
      }

      .hero-desc {
        margin: 0;
        color: var(--text-secondary);
        font-size: 15px;
        line-height: 1.55;
      }

      .hero-cta {
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        gap: 8px;
        min-width: min(100%, 260px);
      }

      .detect-label {
        font-size: 11px;
        font-weight: 600;
        letter-spacing: 0.06em;
        text-transform: uppercase;
        color: var(--accent-green);
      }

      .ci-link {
        font-size: 11px;
        color: var(--text-secondary);
        text-decoration: none;
      }

      .ci-link:hover {
        color: var(--accent-cyan);
        text-decoration: underline;
      }

      .dl-notice {
        padding: 10px 14px;
        font-size: 12px;
        color: var(--accent-amber);
        border-color: rgba(255, 207, 92, 0.35);
      }

      .dl-grid {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(min(100%, 460px), 1fr));
        gap: 18px;
      }

      .dl-card {
        container-type: inline-size;
        display: grid;
        grid-template-rows: auto 1fr auto;
        gap: 16px;
        min-width: 0;
        padding: 22px;
        border: 1px solid var(--border-subtle);
        transition:
          border-color 160ms ease,
          box-shadow 160ms ease;
      }

      .dl-card.is-recommended {
        border-color: var(--border-active);
        box-shadow: var(--shadow-recommended);
      }

      .card-head {
        display: flex;
        flex-direction: column;
        gap: 4px;
        min-width: 0;
      }

      .card-title-row {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 10px;
      }

      .card-head h2 {
        margin: 0;
        font-size: 19px;
      }

      .card-sub {
        margin: 0;
        font-size: 11px;
        color: var(--accent-cyan);
      }

      .rec-badge {
        padding: 3px 9px;
        border-radius: var(--radius-pill);
        font-size: 10px;
        font-weight: 700;
        text-transform: uppercase;
        letter-spacing: 0.08em;
        color: var(--text-on-accent);
        background: var(--accent-green);
      }

      .card-body {
        display: flex;
        flex-direction: column;
        gap: 12px;
        min-width: 0;
      }

      .card-body p {
        margin: 0;
        font-size: 13.5px;
        line-height: 1.5;
        color: var(--text-secondary);
      }

      .chip-row {
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
      }

      .spec-chip {
        font-size: 11px;
        padding: 3px 8px;
        border-radius: var(--radius-sm);
        background: var(--accent-cyan-soft);
        border: 1px solid color-mix(in srgb, var(--accent-cyan) 28%, transparent);
        color: var(--text-primary);
      }

      .cmd-box {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 8px;
        min-width: 0;
        max-width: 100%;
        padding: 8px 10px;
        border-radius: var(--radius-sm);
        background: var(--surface-code);
        border: 1px solid var(--border-subtle);
      }

      .cmd-box code {
        flex: 1;
        min-width: 0;
        font-size: 11.5px;
        color: var(--accent-green);
        overflow-x: auto;
        white-space: nowrap;
      }

      .card-footer {
        display: flex;
        flex-direction: column;
        gap: 12px;
        min-width: 0;
      }

      .cta-stack {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
      }

      @container (min-width: 440px) {
        .cta-stack .dl-btn {
          flex: 1 1 200px;
        }
      }

      .dl-btn {
        display: inline-flex;
        align-items: center;
        justify-content: space-between;
        gap: 10px;
        width: 100%;
        min-height: 44px;
        padding: 10px 14px;
        border-radius: var(--radius-sm);
        font-size: 13px;
        font-weight: 600;
        text-decoration: none;
        cursor: pointer;
        border: 1px solid transparent;
        transition:
          background-color 140ms ease,
          border-color 140ms ease,
          transform 100ms ease;
      }

      .dl-btn:focus-visible,
      .copy-btn:focus-visible,
      summary:focus-visible {
        outline: 2px solid var(--accent-cyan);
        outline-offset: 2px;
      }

      .dl-btn.primary {
        background: linear-gradient(135deg, var(--btn-primary-start), var(--btn-primary-end));
        border-color: color-mix(in srgb, var(--accent-cyan) 60%, transparent);
        color: var(--text-on-primary);
      }

      .dl-btn.primary:hover {
        background: linear-gradient(
          135deg,
          var(--btn-primary-hover-start),
          var(--btn-primary-hover-end)
        );
      }

      .dl-btn.secondary {
        background: var(--surface-control);
        border-color: var(--border-subtle);
        color: var(--text-primary);
      }

      .dl-btn.secondary:hover {
        background: var(--surface-control-hover);
        border-color: var(--border-hover);
      }

      .dl-btn.large {
        min-height: 48px;
        padding: 12px 18px;
        font-size: 14px;
      }

      .btn-size {
        font-size: 11px;
        font-weight: 500;
        opacity: 0.9;
        white-space: nowrap;
      }

      .copy-btn {
        min-height: 28px;
        padding: 0 9px;
        border-radius: 6px;
        border: 1px solid var(--border-subtle);
        background: rgba(32, 50, 82, 0.8);
        color: var(--text-primary);
        font-size: 11px;
        cursor: pointer;
        flex-shrink: 0;
      }

      .copy-btn:hover {
        border-color: var(--accent-cyan);
      }

      details {
        border-top: 1px solid rgba(120, 165, 220, 0.16);
        padding-top: 10px;
      }

      summary {
        list-style: none;
        display: flex;
        align-items: center;
        gap: 8px;
        cursor: pointer;
        font-size: 12.5px;
        font-weight: 600;
        color: var(--text-primary);
      }

      summary::-webkit-details-marker {
        display: none;
      }

      summary::before {
        content: '▸';
        display: inline-block;
        color: var(--accent-cyan);
        transition: transform 160ms ease;
      }

      details[open] > summary::before {
        transform: rotate(90deg);
      }

      .guide-steps {
        margin: 10px 0 0;
        padding-left: 20px;
        display: flex;
        flex-direction: column;
        gap: 6px;
        font-size: 12.5px;
        line-height: 1.5;
        color: var(--text-secondary);
      }

      .guide-steps code {
        color: var(--text-primary);
        background: rgba(255, 255, 255, 0.06);
        padding: 1px 4px;
        border-radius: 4px;
        font-size: 11.5px;
      }

      .dl-checksums {
        padding: 16px 22px;
      }

      .dl-checksums details {
        border-top: none;
        padding-top: 0;
      }

      .checksum-list {
        margin-top: 12px;
        display: flex;
        flex-direction: column;
        gap: 10px;
      }

      .checksum-row {
        padding: 10px 12px;
        border-radius: var(--radius-sm);
        background: rgba(3, 6, 15, 0.65);
        border: 1px solid rgba(120, 165, 220, 0.14);
        display: flex;
        flex-direction: column;
        gap: 6px;
      }

      .checksum-meta {
        display: flex;
        justify-content: space-between;
        gap: 12px;
        font-size: 12px;
      }

      .checksum-file {
        font-weight: 600;
        word-break: break-all;
      }

      .checksum-size {
        color: var(--text-secondary);
        white-space: nowrap;
      }

      .checksum-hash-wrap {
        display: flex;
        align-items: center;
        gap: 8px;
      }

      .checksum-hash {
        flex: 1;
        min-width: 0;
        font-size: 11px;
        color: var(--accent-cyan);
        overflow-x: auto;
        white-space: nowrap;
      }

      .dl-footer {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        padding-top: 8px;
        font-size: 12px;
        color: var(--text-secondary);
      }

      .footer-link {
        color: var(--accent-cyan);
        text-decoration: none;
      }

      .footer-link:hover {
        text-decoration: underline;
      }

      @media (max-width: 640px) {
        .dl-hero {
          padding: 20px;
        }
        .dl-card {
          padding: 18px;
        }
        .release-pill {
          font-size: 10px;
          padding: 4px 8px;
        }
      }
    `,
  ],
})
export class DownloadsPageComponent {
  protected readonly pwaUpdate = inject(PwaUpdateService);
  protected readonly platformEnum = DownloadPlatform;
  protected readonly formatEnum = ArtifactFormat;
  protected readonly formatBytes = formatBytes;
  protected readonly formatDate = formatBuildDate;
  protected readonly copiedKey = signal<string | null>(null);
  protected readonly refreshTick = signal<number>(0);

  protected readonly manifestResource = resource<DownloadsManifest | null, number>({
    params: () => this.refreshTick(),
    loader: async () => {
      const ts = Date.now();
      const urls = [
        `https://gravitation-8f550-downloads.web.app/manifest.json?ts=${ts}`,
        `/downloads/manifest.json?ts=${ts}`,
      ];
      let lastError: unknown = new Error('Manifest request failed');
      for (const url of urls) {
        try {
          const response = await fetch(url, {
            cache: 'no-store',
            credentials: 'omit',
          });
          if (!response.ok) {
            lastError = new Error(`Manifest request failed with status ${response.status}`);
            continue;
          }
          const raw: unknown = await response.json();
          const parsed = parseDownloadsManifest(raw);
          if (parsed === null) {
            lastError = new Error('Invalid downloads manifest format');
            continue;
          }
          return parsed;
        } catch (err: unknown) {
          lastError = err;
        }
      }
      throw lastError instanceof Error ? lastError : new Error('Manifest request failed');
    },
  });

  protected refreshManifest(): void {
    this.refreshTick.update((n) => n + 1);
  }

  protected readonly manifest = computed<DownloadsManifest | null>(() =>
    this.manifestResource.hasValue() ? (this.manifestResource.value() ?? null) : null,
  );

  private readonly artifactsByFormat = computed<Map<ArtifactFormat, DownloadArtifact>>(() => {
    const map = new Map<ArtifactFormat, DownloadArtifact>();
    for (const item of this.manifest()?.artifacts ?? []) {
      map.set(item.format, item);
    }
    return map;
  });

  protected readonly debFilename = computed<string>(
    () => this.artifactsByFormat().get(ArtifactFormat.Deb)?.filename ?? DEFAULT_DEB_FILENAME,
  );

  protected readonly debCommand = computed<string>(
    () => `sudo apt install ./${this.debFilename()}`,
  );

  private readonly detectedDevice: DetectedDevice =
    typeof navigator !== 'undefined'
      ? detectUserDevice(navigator.userAgent, navigator.platform)
      : DetectedDevice.Unknown;

  protected readonly recommendedPlatform = computed<DownloadPlatform>(() =>
    recommendedPlatformForDevice(this.detectedDevice),
  );

  private readonly platformMetaMap: Readonly<Record<DownloadPlatform, PlatformMeta>> = {
    [DownloadPlatform.Windows]: {
      platform: DownloadPlatform.Windows,
      label: 'Detected: Windows',
      ctaLabel: 'Download for Windows (.msi)',
      primaryFormat: ArtifactFormat.Msi,
    },
    [DownloadPlatform.FireAndroid]: {
      platform: DownloadPlatform.FireAndroid,
      label:
        this.detectedDevice === DetectedDevice.FireTablet
          ? 'Detected: Fire Tablet'
          : 'Detected: Android',
      ctaLabel: 'Download Native APK',
      primaryFormat: ArtifactFormat.Apk,
    },
    [DownloadPlatform.ChromebookLinux]: {
      platform: DownloadPlatform.ChromebookLinux,
      label:
        this.detectedDevice === DetectedDevice.ChromeOs
          ? 'Detected: Chromebook'
          : 'Detected: Linux',
      ctaLabel: 'Download Linux (.deb)',
      primaryFormat: ArtifactFormat.Deb,
    },
    [DownloadPlatform.WebPwa]: {
      platform: DownloadPlatform.WebPwa,
      label:
        this.detectedDevice === DetectedDevice.Apple ? 'Detected: Apple Device' : 'Instant Play',
      ctaLabel: 'Launch Web Simulator',
      primaryFormat: null,
    },
  };

  protected readonly detectedDeviceLabel = computed<string>(
    () => this.platformMetaMap[this.recommendedPlatform()].label,
  );

  protected readonly recommendedCtaLabel = computed<string>(
    () => this.platformMetaMap[this.recommendedPlatform()].ctaLabel,
  );

  protected readonly recommendedUrl = computed<string>(() => {
    const format = this.platformMetaMap[this.recommendedPlatform()].primaryFormat;
    return format !== null ? this.artifactUrl(format) : '/';
  });

  protected readonly recommendedSize = computed<string | null>(() => {
    const format = this.platformMetaMap[this.recommendedPlatform()].primaryFormat;
    if (format === null) {
      return null;
    }
    const bytes = this.artifactsByFormat().get(format)?.sizeBytes;
    return bytes !== undefined ? formatBytes(bytes) : null;
  });

  protected artifactUrl(format: ArtifactFormat): string {
    return this.artifactsByFormat().get(format)?.url ?? FALLBACK_DOWNLOAD_URLS[format];
  }

  protected artifactSize(format: ArtifactFormat): string {
    const bytes = this.artifactsByFormat().get(format)?.sizeBytes;
    return bytes !== undefined ? formatBytes(bytes) : 'Latest';
  }

  protected async copyText(value: string, key: string): Promise<void> {
    if (typeof navigator === 'undefined' || navigator.clipboard === undefined) {
      return;
    }
    try {
      await navigator.clipboard.writeText(value);
      this.copiedKey.set(key);
      window.setTimeout(() => {
        if (this.copiedKey() === key) {
          this.copiedKey.set(null);
        }
      }, 1800);
    } catch {
      // Clipboard API may be denied by browser policy; leave copy button ready.
    }
  }
}
