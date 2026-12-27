import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  cleanupLegacyServiceWorkers,
  formatWebBuildDate,
  isRemoteWebVersionNewer,
  parseWebVersionManifest,
  PwaUpdateController,
  PwaUpdateState,
  type LocalWebVersionInfo,
  type WebVersionManifest,
} from './pwa-update-controller';

const LOCAL_VERSION: LocalWebVersionInfo = {
  appVersion: '2.0.48',
  buildHash: 'aaaaaaaaaaaa',
  commitSha: 'abcdef0123456789',
  builtAt: '2026-12-27T18:00:00Z',
};

function makeRemote(overrides: Partial<WebVersionManifest> = {}): WebVersionManifest {
  return {
    schemaVersion: 1,
    appVersion: '2.0.48',
    buildHash: 'aaaaaaaaaaaa',
    commitSha: 'abcdef0123456789',
    shortSha: 'abcdef0',
    builtAt: '2026-12-27T18:00:00Z',
    ...overrides,
  };
}

function makeFetchResponse(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json' },
  });
}

describe('PwaUpdateController (network-first /version.json)', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('parses valid version manifests and rejects malformed payloads', () => {
    expect(parseWebVersionManifest(makeRemote())?.appVersion).toBe('2.0.48');
    expect(parseWebVersionManifest({ schemaVersion: 2 })).toBeNull();
    expect(parseWebVersionManifest({ schemaVersion: 1, appVersion: '2.0.48' })).toBeNull();
  });

  it('compares semver, builtAt, and buildHash accurately', () => {
    expect(isRemoteWebVersionNewer(LOCAL_VERSION, makeRemote())).toBe(false);
    expect(isRemoteWebVersionNewer(LOCAL_VERSION, makeRemote({ appVersion: '2.0.49' }))).toBe(true);
    expect(
      isRemoteWebVersionNewer(
        LOCAL_VERSION,
        makeRemote({ appVersion: '2.0.47', builtAt: '2026-12-27T20:00:00Z' }),
      ),
    ).toBe(false);
    expect(
      isRemoteWebVersionNewer(LOCAL_VERSION, makeRemote({ builtAt: '2026-12-27T19:00:00Z' })),
    ).toBe(true);
    expect(isRemoteWebVersionNewer(LOCAL_VERSION, makeRemote({ buildHash: 'bbbbbbbbbbbb' }))).toBe(
      true,
    );
  });

  it('formats ISO build dates readably and handles empty/invalid inputs', () => {
    expect(formatWebBuildDate('')).toBe('local dev');
    expect(formatWebBuildDate('not-a-date')).toBe('not-a-date');
    const formatted = formatWebBuildDate('2026-12-27T18:00:00Z');
    expect(formatted).toContain('2026');
    expect(formatted).toContain(':');
  });

  it('unregisters legacy ngsw-worker.js registrations and deletes ngsw:* caches', async () => {
    const unregisterNgsw = vi.fn(() => Promise.resolve(true));
    const deleteCache = vi.fn(() => Promise.resolve(true));
    vi.stubGlobal('navigator', {
      serviceWorker: {
        getRegistrations: () =>
          Promise.resolve([
            {
              active: { scriptURL: 'https://example.com/ngsw-worker.js' },
              unregister: unregisterNgsw,
            },
          ]),
      },
    });
    vi.stubGlobal('caches', {
      keys: () => Promise.resolve(['ngsw:db:control', 'ngsw:/:1:assets', 'user-data']),
      delete: deleteCache,
    });

    const removed = await cleanupLegacyServiceWorkers();
    expect(removed).toBe(1);
    expect(unregisterNgsw).toHaveBeenCalledTimes(1);
    expect(deleteCache).toHaveBeenCalledWith('ngsw:db:control');
    expect(deleteCache).toHaveBeenCalledWith('ngsw:/:1:assets');
    expect(deleteCache).not.toHaveBeenCalledWith('user-data');
  });

  it('checks /version.json with cache: no-store and detects UpToDate and Ready states', async () => {
    const fetchSpy = vi
      .fn<typeof fetch>()
      .mockResolvedValueOnce(makeFetchResponse(200, makeRemote()))
      .mockResolvedValueOnce(makeFetchResponse(200, makeRemote({ appVersion: '2.0.50' })));
    const states: PwaUpdateState[] = [];
    const remotes: WebVersionManifest[] = [];

    const controller = new PwaUpdateController({
      localVersion: LOCAL_VERSION,
      fetchImpl: fetchSpy,
      nowMs: () => 123456,
      onStateChange: (next) => states.push(next),
      onRemoteVersion: (remote) => remotes.push(remote),
    });

    const first = await controller.checkForUpdate();
    expect(first).toBe(false);
    expect(controller.getState()).toBe(PwaUpdateState.UpToDate);
    expect(fetchSpy).toHaveBeenCalledWith('/version.json?t=123456', {
      cache: 'no-store',
      credentials: 'same-origin',
    });

    const second = await controller.checkForUpdate();
    expect(second).toBe(true);
    expect(controller.getState()).toBe(PwaUpdateState.Ready);
    expect(remotes[1]?.appVersion).toBe('2.0.50');
    controller.dispose();
  });

  it('handles HTTP failures gracefully and supports applyUpdateNow and forceRefresh', async () => {
    const fetchSpy = vi.fn<typeof fetch>().mockResolvedValueOnce(makeFetchResponse(500, {}));
    const reloadSpy = vi.fn<() => void>();
    const navigateSpy = vi.fn<(url: string) => void>();
    vi.stubGlobal('window', {
      location: { href: 'https://gravitation-8f550.web.app/' },
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    });

    const controller = new PwaUpdateController({
      localVersion: LOCAL_VERSION,
      fetchImpl: fetchSpy,
      nowMs: () => 999,
      onStateChange: () => {},
      reloadPage: reloadSpy,
      forceNavigate: navigateSpy,
    });

    expect(await controller.checkForUpdate()).toBe(false);
    expect(controller.getState()).toBe(PwaUpdateState.Error);

    await controller.applyUpdateNow();
    expect(reloadSpy).toHaveBeenCalledTimes(1);

    await controller.forceRefresh();
    expect(navigateSpy).toHaveBeenCalledWith('https://gravitation-8f550.web.app/?v=999');
    controller.dispose();
  });
});
