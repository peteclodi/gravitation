import { Subject } from 'rxjs';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  PwaUpdateController,
  PwaUpdateState,
  type SwUpdateLike,
  type SwVersionEventLike,
} from './pwa-update-controller';

class MemoryStorage {
  private readonly map = new Map<string, string>();
  public getItem(key: string): string | null {
    return this.map.get(key) ?? null;
  }
  public setItem(key: string, value: string): void {
    this.map.set(key, value);
  }
  public removeItem(key: string): void {
    this.map.delete(key);
  }
  public clear(): void {
    this.map.clear();
  }
}

interface TestHarness {
  readonly controller: PwaUpdateController;
  readonly versionUpdates$: Subject<SwVersionEventLike>;
  readonly unrecoverable$: Subject<unknown>;
  readonly checkForUpdateMock: ReturnType<typeof vi.fn<() => Promise<boolean>>>;
  readonly activateUpdateMock: ReturnType<typeof vi.fn<() => Promise<boolean>>>;
  readonly reloadSpy: ReturnType<typeof vi.fn<() => void>>;
  readonly states: PwaUpdateState[];
  readonly messages: string[];
}

function createHarness(enabled = true): TestHarness {
  const versionUpdates$ = new Subject<SwVersionEventLike>();
  const unrecoverable$ = new Subject<unknown>();
  const checkForUpdateMock = vi.fn<() => Promise<boolean>>(() => Promise.resolve(false));
  const activateUpdateMock = vi.fn<() => Promise<boolean>>(() => Promise.resolve(true));
  const reloadSpy = vi.fn<() => void>();
  const states: PwaUpdateState[] = [];
  const messages: string[] = [];

  const swUpdate: SwUpdateLike = {
    isEnabled: enabled,
    versionUpdates: versionUpdates$.asObservable(),
    unrecoverable: unrecoverable$.asObservable(),
    checkForUpdate: checkForUpdateMock,
    activateUpdate: activateUpdateMock,
  };

  const controller = new PwaUpdateController(swUpdate, {
    onStateChange: (next, message) => {
      states.push(next);
      messages.push(message);
    },
    reloadPage: reloadSpy,
  });

  return {
    controller,
    versionUpdates$,
    unrecoverable$,
    checkForUpdateMock,
    activateUpdateMock,
    reloadSpy,
    states,
    messages,
  };
}

describe('PwaUpdateController', () => {
  const storage = new MemoryStorage();

  beforeEach(() => {
    storage.clear();
    vi.stubGlobal('sessionStorage', storage);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('checks for updates on init and reports up to date when none available', async () => {
    const h = createHarness(true);
    h.controller.init();
    await Promise.resolve();
    expect(h.checkForUpdateMock).toHaveBeenCalledTimes(1);
    expect(h.controller.getState()).toBe(PwaUpdateState.UpToDate);
    h.controller.dispose();
  });

  it('auto-activates and reloads on VERSION_READY within boot window, guarded against loops', async () => {
    const h = createHarness(true);
    h.controller.init();

    h.versionUpdates$.next({ type: 'VERSION_READY' });
    await new Promise((r) => setTimeout(r, 10));

    expect(h.activateUpdateMock).toHaveBeenCalledTimes(1);
    expect(h.reloadSpy).toHaveBeenCalledTimes(1);

    // Second event inside cooldown must NOT auto-reload again.
    h.versionUpdates$.next({ type: 'VERSION_READY' });
    await new Promise((r) => setTimeout(r, 10));

    expect(h.activateUpdateMock).toHaveBeenCalledTimes(1);
    expect(h.reloadSpy).toHaveBeenCalledTimes(1);
    expect(h.controller.getState()).toBe(PwaUpdateState.Ready);
    h.controller.dispose();
  });

  it('self-heals on unrecoverable state by reloading once and falling back to banner', async () => {
    const h = createHarness(true);
    h.controller.init();

    h.unrecoverable$.next({ type: 'UNRECOVERABLE_STATE', reason: 'hash mismatch' });
    await new Promise((r) => setTimeout(r, 10));
    expect(h.reloadSpy).toHaveBeenCalledTimes(1);

    h.unrecoverable$.next({ type: 'UNRECOVERABLE_STATE', reason: 'hash mismatch' });
    await new Promise((r) => setTimeout(r, 10));
    expect(h.reloadSpy).toHaveBeenCalledTimes(1);
    expect(h.controller.getState()).toBe(PwaUpdateState.Ready);
    h.controller.dispose();
  });

  it('sets Ready state when checkForUpdate finds a new version', async () => {
    const h = createHarness(true);
    h.checkForUpdateMock.mockResolvedValueOnce(true);
    const found = await h.controller.checkForUpdate();
    expect(found).toBe(true);
    expect(h.controller.getState()).toBe(PwaUpdateState.Ready);
    h.controller.dispose();
  });
});
