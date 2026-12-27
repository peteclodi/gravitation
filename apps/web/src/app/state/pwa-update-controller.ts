import {
  GRAVITATION_APP_VERSION,
  GRAVITATION_BUILT_AT,
  GRAVITATION_COMMIT_SHA,
  WASM_BUILD_HASH,
} from './wasm-version';

export enum PwaUpdateState {
  Idle = 'idle',
  Checking = 'checking',
  UpToDate = 'up_to_date',
  Ready = 'ready',
  Updating = 'updating',
  Error = 'error',
}

export interface WebVersionManifest {
  readonly schemaVersion: number;
  readonly appVersion: string;
  readonly buildHash: string;
  readonly commitSha: string;
  readonly shortSha: string;
  readonly builtAt: string;
}

export interface LocalWebVersionInfo {
  readonly appVersion: string;
  readonly buildHash: string;
  readonly commitSha: string;
  readonly builtAt: string;
}

export interface PwaUpdateCallbacks {
  readonly onStateChange: (state: PwaUpdateState, message: string) => void;
  readonly onRemoteVersion?: (remote: WebVersionManifest) => void;
  readonly reloadPage?: () => void;
  readonly forceNavigate?: (url: string) => void;
  readonly fetchImpl?: typeof fetch;
  readonly nowMs?: () => number;
  readonly localVersion?: LocalWebVersionInfo;
}

const CHECK_INTERVAL_MS = 5 * 60 * 1000;
const VERSION_ENDPOINT = '/version.json';

export function formatWebBuildDate(isoString: string): string {
  const trimmed = isoString.trim();
  if (trimmed.length === 0) {
    return 'local dev';
  }
  const parsed = new Date(trimmed);
  if (Number.isNaN(parsed.getTime())) {
    return trimmed;
  }
  return parsed.toLocaleString('en-US', {
    month: 'short',
    day: 'numeric',
    year: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  });
}

function parseSemverTuple(raw: string): readonly [number, number, number] | null {
  const clean = raw.trim().replace(/^v/i, '');
  const parts = clean.split('.');
  if (parts.length < 3) {
    return null;
  }
  const major = Number.parseInt(parts[0] ?? '', 10);
  const minor = Number.parseInt(parts[1] ?? '', 10);
  const patch = Number.parseInt((parts[2] ?? '').split('-')[0] ?? '', 10);
  if (!Number.isFinite(major) || !Number.isFinite(minor) || !Number.isFinite(patch)) {
    return null;
  }
  return [major, minor, patch];
}

export function parseWebVersionManifest(raw: unknown): WebVersionManifest | null {
  if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) {
    return null;
  }
  const rec = raw as Record<string, unknown>;
  const { schemaVersion, appVersion, buildHash, commitSha, shortSha, builtAt } = rec;
  if (
    schemaVersion !== 1 ||
    typeof appVersion !== 'string' ||
    appVersion.trim().length === 0 ||
    typeof buildHash !== 'string' ||
    buildHash.trim().length === 0 ||
    typeof builtAt !== 'string' ||
    builtAt.trim().length === 0
  ) {
    return null;
  }
  const safeCommit = typeof commitSha === 'string' && commitSha.trim().length > 0 ? commitSha : '';
  const safeShort =
    typeof shortSha === 'string' && shortSha.trim().length > 0
      ? shortSha
      : safeCommit.slice(0, 7) || 'dev';
  return {
    schemaVersion: 1,
    appVersion: appVersion.trim(),
    buildHash: buildHash.trim(),
    commitSha: safeCommit,
    shortSha: safeShort,
    builtAt: builtAt.trim(),
  };
}

export function isRemoteWebVersionNewer(
  local: LocalWebVersionInfo,
  remote: WebVersionManifest,
): boolean {
  const lv = parseSemverTuple(local.appVersion);
  const rv = parseSemverTuple(remote.appVersion);
  if (lv !== null && rv !== null) {
    for (const i of [0, 1, 2] as const) {
      if (rv[i] > lv[i]) {
        return true;
      }
      if (rv[i] < lv[i]) {
        return false;
      }
    }
  } else if (remote.appVersion !== local.appVersion) {
    return true;
  }

  const localMs = Date.parse(local.builtAt);
  const remoteMs = Date.parse(remote.builtAt);
  if (!Number.isNaN(localMs) && !Number.isNaN(remoteMs)) {
    if (remoteMs > localMs) {
      return true;
    }
    if (remoteMs < localMs) {
      return false;
    }
  } else if (remote.builtAt !== local.builtAt) {
    return true;
  }

  return remote.buildHash !== local.buildHash;
}

export async function cleanupLegacyServiceWorkers(): Promise<number> {
  let removed = 0;
  try {
    if (typeof navigator !== 'undefined' && 'serviceWorker' in navigator) {
      const registrations = await navigator.serviceWorker.getRegistrations();
      for (const reg of registrations) {
        const scriptUrl =
          reg.active?.scriptURL ?? reg.waiting?.scriptURL ?? reg.installing?.scriptURL ?? '';
        if (scriptUrl.includes('ngsw-worker.js') || scriptUrl.length > 0) {
          const ok = await reg.unregister();
          if (ok) {
            removed += 1;
          }
        }
      }
    }
  } catch (err: unknown) {
    console.debug('[WebUpdate] Service worker cleanup skipped:', err);
  }

  try {
    if (typeof caches !== 'undefined') {
      const keys = await caches.keys();
      const targets = keys.filter((key) => key.startsWith('ngsw:'));
      await Promise.all(targets.map((key) => caches.delete(key)));
    }
  } catch (err: unknown) {
    console.debug('[WebUpdate] CacheStorage cleanup skipped:', err);
  }
  return removed;
}

export class PwaUpdateController {
  private readonly callbacks: PwaUpdateCallbacks;
  private readonly nowMs: () => number;
  private readonly fetchImpl: typeof fetch | null;
  private readonly localVersion: LocalWebVersionInfo;
  private state: PwaUpdateState = PwaUpdateState.Idle;
  private intervalId: ReturnType<typeof setInterval> | null = null;
  private initialized = false;

  public readonly appVersion: string;
  public readonly buildHash: string;
  public readonly commitSha: string;
  public readonly shortSha: string;
  public readonly builtAt: string;

  private readonly onVisibilityChange = (): void => {
    if (typeof document !== 'undefined' && document.visibilityState === 'visible') {
      void this.checkForUpdate();
    }
  };

  private readonly onOnline = (): void => {
    void this.checkForUpdate();
  };

  public constructor(callbacks: PwaUpdateCallbacks) {
    this.callbacks = callbacks;
    this.nowMs = callbacks.nowMs ?? (() => Date.now());
    this.fetchImpl =
      callbacks.fetchImpl ?? (typeof fetch !== 'undefined' ? fetch.bind(globalThis) : null);
    this.localVersion = callbacks.localVersion ?? {
      appVersion: GRAVITATION_APP_VERSION,
      buildHash: WASM_BUILD_HASH,
      commitSha: GRAVITATION_COMMIT_SHA,
      builtAt: GRAVITATION_BUILT_AT,
    };
    this.appVersion = this.localVersion.appVersion;
    this.buildHash = this.localVersion.buildHash;
    this.commitSha = this.localVersion.commitSha;
    this.shortSha = this.localVersion.commitSha.slice(0, 7) || 'dev';
    this.builtAt = this.localVersion.builtAt;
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

    this.setState(PwaUpdateState.Idle, `v${this.appVersion} · ${formatWebBuildDate(this.builtAt)}`);

    void cleanupLegacyServiceWorkers();
    void this.checkForUpdate();
    this.intervalId = setInterval(() => {
      void this.checkForUpdate();
    }, CHECK_INTERVAL_MS);
  }

  public async checkForUpdate(): Promise<boolean> {
    if (this.state === PwaUpdateState.Ready || this.state === PwaUpdateState.Updating) {
      return this.state === PwaUpdateState.Ready;
    }
    if (this.fetchImpl === null) {
      this.setState(PwaUpdateState.UpToDate, `v${this.appVersion} (${this.shortSha})`);
      return false;
    }

    this.setState(PwaUpdateState.Checking, 'Checking…');
    try {
      const response = await this.fetchImpl(`${VERSION_ENDPOINT}?t=${this.nowMs()}`, {
        cache: 'no-store',
        credentials: 'same-origin',
      });
      if (!response.ok) {
        this.setState(PwaUpdateState.Error, `Check failed (HTTP ${response.status})`);
        return false;
      }
      const raw: unknown = await response.json();
      const remote = parseWebVersionManifest(raw);
      if (remote === null) {
        this.setState(PwaUpdateState.Error, 'Invalid version manifest');
        return false;
      }
      this.callbacks.onRemoteVersion?.(remote);
      if (isRemoteWebVersionNewer(this.localVersion, remote)) {
        this.setState(
          PwaUpdateState.Ready,
          `Update v${remote.appVersion} (${formatWebBuildDate(remote.builtAt)}) ready`,
        );
        return true;
      }
      this.setState(PwaUpdateState.UpToDate, `Up to date (v${this.appVersion} · ${this.shortSha})`);
      return false;
    } catch (err: unknown) {
      console.warn('[WebUpdate] Version check failed:', err);
      this.setState(PwaUpdateState.Error, 'Check failed');
      return false;
    }
  }

  public async applyUpdateNow(): Promise<void> {
    this.setState(PwaUpdateState.Updating, 'Reloading latest…');
    await cleanupLegacyServiceWorkers();
    this.reloadPage();
  }

  public async forceRefresh(): Promise<void> {
    this.setState(PwaUpdateState.Updating, 'Clearing cache & reloading…');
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
      console.debug('[WebUpdate] Cache cleanup during force refresh failed:', err);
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

  private reloadPage(): void {
    if (this.callbacks.reloadPage !== undefined) {
      this.callbacks.reloadPage();
    } else if (typeof window !== 'undefined') {
      window.location.reload();
    }
  }

  public dispose(): void {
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
