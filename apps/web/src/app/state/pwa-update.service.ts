import { computed, inject, Injectable, OnDestroy, signal } from '@angular/core';
import { SwUpdate } from '@angular/service-worker';
import { PwaUpdateController, PwaUpdateState } from './pwa-update-controller';
import { WASM_BUILD_HASH } from './wasm-version';

export { PwaUpdateState } from './pwa-update-controller';

@Injectable({ providedIn: 'root' })
export class PwaUpdateService implements OnDestroy {
  private readonly swUpdate = inject(SwUpdate, { optional: true });
  private readonly controller: PwaUpdateController;

  public readonly buildHash = WASM_BUILD_HASH;
  public readonly state = signal<PwaUpdateState>(PwaUpdateState.Idle);
  public readonly statusMessage = signal<string>(`Build ${WASM_BUILD_HASH}`);
  public readonly updateReady = computed<boolean>(() => this.state() === PwaUpdateState.Ready);

  public constructor() {
    this.controller = new PwaUpdateController(this.swUpdate, {
      onStateChange: (next, message) => {
        this.state.set(next);
        this.statusMessage.set(message);
      },
    });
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
