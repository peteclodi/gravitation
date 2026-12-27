import type { Observable, Subscription } from 'rxjs';
import { WASM_BUILD_HASH } from './wasm-version';

export enum PwaUpdateState {
  Idle = 'idle',
  Checking = 'checking',
  UpToDate = 'up_to_date',
  Ready = 'ready',
  Updating = 'updating',
  Error = 'error',
}

export interface SwVersionEventLike {
  readonly type: string;
}

export interface SwUpdateLike {
  readonly isEnabled: boolean;
  readonly versionUpdates: Observable<SwVersionEventLike>;
  readonly unrecoverable: Observable<unknown>;
  checkForUpdate(): Promise<boolean>;
  activateUpdate(): Promise<boolean>;
}

export interface PwaUpdateCallbacks {
  readonly onStateChange: (state: PwaUpdateState, message: string) => void;
  readonly reloadPage?: () => void;
  readonly forceNavigate?: (url: string) => void;
  readonly nowMs?: () => number;
}

const BOOT_AUTO_UPDATE_WINDOW_MS = 15_000;
const CHECK_INTERVAL_MS = 10 * 60 * 1000;
const RELOAD_GUARD_KEY = 'gravitation.pwa.auto_reload_at';
const RELOAD_GUARD_COOLDOWN_MS = 60_000;

export class PwaUpdateController {
  private readonly swUpdate: SwUpdateLike | null;
  private readonly callbacks: PwaUpdateCallbacks;
  private readonly nowMs: () => number;
  private readonly bootTimeMs: number;
  private state: PwaUpdateState = PwaUpdateState.Idle;
  private versionSub: Subscription | null = null;
  private unrecoverableSub: Subscription | null = null;
  private intervalId: ReturnType<typeof setInterval> | null = null;
  private initialized = false;

  public readonly buildHash = WASM_BUILD_HASH;

  private readonly onVisibilityChange = (): void => {
    if (typeof document !== 'undefined' && document.visibilityState === 'visible') {
      void this.checkForUpdate();
    }
  };

  private readonly onOnline = (): void => {
    void this.checkForUpdate();
  };

  public constructor(swUpdate: SwUpdateLike | null, callbacks: PwaUpdateCallbacks) {
    this.swUpdate = swUpdate;
    this.callbacks = callbacks;
    this.nowMs = callbacks.nowMs ?? (() => Date.now());
    this.bootTimeMs = this.nowMs();
  }

  public getState(): PwaUpdateState {
    return this.state;
  }

  private setState(next: PwaUpdateState, message: string): void {
    this.state = next;
    this.callbacks.onStateChange(next, message);
  }

  public init(): void {
    if (this.initialized) {
      return;
    }
    this.initialized = true;

    if (typeof document !== 'undefined') {
      document.addEventListener('visibilitychange', this.onVisibilityChange);
    }
    if (typeof window !== 'undefined') {
      window.addEventListener('online', this.onOnline);
    }

    if (this.swUpdate === null || !this.swUpdate.isEnabled) {
      this.setState(PwaUpdateState.Idle, `Build ${this.buildHash}`);
      return;
    }

    this.versionSub = this.swUpdate.versionUpdates.subscribe((event) => {
      if (event.type === 'VERSION_READY') {
        void this.handleVersionReady();
      }
    });

    this.unrecoverableSub = this.swUpdate.unrecoverable.subscribe(() => {
      void this.handleUnrecoverable();
    });

    void this.checkForUpdate();
    this.intervalId = setInterval(() => {
      void this.checkForUpdate();
    }, CHECK_INTERVAL_MS);
  }

  public async checkForUpdate(): Promise<boolean> {
    if (this.swUpdate === null || !this.swUpdate.isEnabled) {
      this.setState(PwaUpdateState.UpToDate, `Latest (${this.buildHash})`);
      return false;
    }
    if (this.state === PwaUpdateState.Ready || this.state === PwaUpdateState.Updating) {
      return this.state === PwaUpdateState.Ready;
    }
    this.setState(PwaUpdateState.Checking, 'Checking…');
    try {
      const found = await this.swUpdate.checkForUpdate();
      if (found) {
        this.setState(PwaUpdateState.Ready, 'Update ready!');
        return true;
      }
      if (this.state === PwaUpdateState.Checking) {
        this.setState(PwaUpdateState.UpToDate, `Up to date (${this.buildHash})`);
      }
      return false;
    } catch (err: unknown) {
      console.warn('[PWA] Update check failed:', err);
      this.setState(PwaUpdateState.Error, 'Check failed');
      return false;
    }
  }

  public async applyUpdateNow(): Promise<void> {
    this.setState(PwaUpdateState.Updating, 'Updating…');
    try {
      if (this.swUpdate !== null && this.swUpdate.isEnabled) {
        await this.swUpdate.activateUpdate();
      }
    } catch (err: unknown) {
      console.warn('[PWA] Service worker activation failed; reloading to fetch latest:', err);
    }
    this.reloadPage();
  }

  public async forceRefresh(): Promise<void> {
    this.setState(PwaUpdateState.Updating, 'Refreshing cache…');
    try {
      if (typeof navigator !== 'undefined' && 'serviceWorker' in navigator) {
        const registrations = await navigator.serviceWorker.getRegistrations();
        await Promise.all(registrations.map((reg) => reg.unregister()));
      }
      if (typeof caches !== 'undefined') {
        const keys = await caches.keys();
        await Promise.all(keys.map((key) => caches.delete(key)));
      }
    } catch (err: unknown) {
      console.debug('[PWA] Cache cleanup during force refresh failed:', err);
    }
    if (typeof window !== 'undefined') {
      const url = new URL(window.location.href);
      url.searchParams.set('v', String(this.nowMs()));
      if (this.callbacks.forceNavigate !== undefined) {
        this.callbacks.forceNavigate(url.toString());
      } else {
        window.location.replace(url.toString());
      }
    }
  }

  private canAutoReload(): boolean {
    if (typeof sessionStorage === 'undefined') {
      return false;
    }
    try {
      const now = this.nowMs();
      const lastRaw = sessionStorage.getItem(RELOAD_GUARD_KEY);
      if (lastRaw !== null) {
        const lastMs = Number(lastRaw);
        if (Number.isFinite(lastMs) && now - lastMs < RELOAD_GUARD_COOLDOWN_MS) {
          return false;
        }
      }
      sessionStorage.setItem(RELOAD_GUARD_KEY, String(now));
      return true;
    } catch {
      // Ignore sessionStorage access errors in strict privacy modes.
      return false;
    }
  }

  private reloadPage(): void {
    if (this.callbacks.reloadPage !== undefined) {
      this.callbacks.reloadPage();
    } else if (typeof window !== 'undefined') {
      window.location.reload();
    }
  }

  private async handleVersionReady(): Promise<void> {
    this.setState(PwaUpdateState.Ready, 'Update ready!');
    const withinBootWindow = this.nowMs() - this.bootTimeMs <= BOOT_AUTO_UPDATE_WINDOW_MS;
    if (withinBootWindow && this.canAutoReload()) {
      await this.applyUpdateNow();
    }
  }

  private async handleUnrecoverable(): Promise<void> {
    this.setState(PwaUpdateState.Updating, 'Recovering cache…');
    try {
      if (typeof caches !== 'undefined') {
        const keys = await caches.keys();
        await Promise.all(keys.map((key) => caches.delete(key)));
      }
    } catch (err: unknown) {
      console.warn('[PWA] Unrecoverable cache recovery cleanup failed:', err);
    }
    if (this.canAutoReload()) {
      this.reloadPage();
    } else {
      this.setState(PwaUpdateState.Ready, 'Tap to refresh');
    }
  }

  public dispose(): void {
    this.versionSub?.unsubscribe();
    this.versionSub = null;
    this.unrecoverableSub?.unsubscribe();
    this.unrecoverableSub = null;
    if (this.intervalId !== null) {
      clearInterval(this.intervalId);
      this.intervalId = null;
    }
    if (typeof document !== 'undefined') {
      document.removeEventListener('visibilitychange', this.onVisibilityChange);
    }
    if (typeof window !== 'undefined') {
      window.removeEventListener('online', this.onOnline);
    }
  }
}
