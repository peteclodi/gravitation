import { computed, Injectable, OnDestroy, signal } from '@angular/core';
import {
  formatWebBuildDate,
  PwaUpdateController,
  PwaUpdateState,
  type WebVersionManifest,
} from './pwa-update-controller';

export { PwaUpdateState } from './pwa-update-controller';

@Injectable({ providedIn: 'root' })
export class PwaUpdateService implements OnDestroy {
  private readonly controller: PwaUpdateController;

  public readonly appVersion: string;
  public readonly buildHash: string;
  public readonly commitSha: string;
  public readonly shortSha: string;
  public readonly builtAt: string;
  public readonly builtAtLabel: string;
  public readonly releaseTooltip: string;
  public readonly state = signal<PwaUpdateState>(PwaUpdateState.Idle);
  public readonly statusMessage = signal<string>('');
  public readonly remoteVersion = signal<WebVersionManifest | null>(null);
  public readonly updateReady = computed<boolean>(() => this.state() === PwaUpdateState.Ready);
  public readonly remoteVersionLabel = computed<string | null>(() => {
    const remote = this.remoteVersion();
    if (remote === null) {
      return null;
    }
    return `v${remote.appVersion} · ${formatWebBuildDate(remote.builtAt)}`;
  });

  public constructor() {
    this.controller = new PwaUpdateController({
      onStateChange: (next, message) => {
        this.state.set(next);
        this.statusMessage.set(message);
      },
      onRemoteVersion: (remote) => {
        this.remoteVersion.set(remote);
      },
    });
    this.appVersion = this.controller.appVersion;
    this.buildHash = this.controller.buildHash;
    this.commitSha = this.controller.commitSha;
    this.shortSha = this.controller.shortSha;
    this.builtAt = this.controller.builtAt;
    this.builtAtLabel = formatWebBuildDate(this.builtAt);
    this.releaseTooltip = `Gravitation v${this.appVersion} (${this.shortSha}) · Built ${this.builtAt}`;
    this.statusMessage.set(`v${this.appVersion} · ${this.builtAtLabel}`);
  }

  public init(): void {
    this.controller.init();
  }

  public async checkForUpdate(): Promise<boolean> {
    return this.controller.checkForUpdate();
  }

  public async applyUpdateNow(): Promise<void> {
    return this.controller.applyUpdateNow();
  }

  public async forceRefresh(): Promise<void> {
    return this.controller.forceRefresh();
  }

  public ngOnDestroy(): void {
    this.controller.dispose();
  }
}
