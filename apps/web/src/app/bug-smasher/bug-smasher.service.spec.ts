import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it, vi } from 'vitest';

vi.hoisted(() => {
  if (typeof globalThis.HTMLElement === 'undefined') {
    (globalThis as Record<string, unknown>)['HTMLElement'] = class {};
  }
});

import {
  CaptureTargetKind,
  mountBugSmasherWidget,
  WasmCapture,
  WidgetCorner,
  WidgetTheme,
} from '@bug-smasher/web-sdk';
import {
  BodyKind,
  OrbitClassification,
  RelativityMode,
  ScenarioKind,
  WasmSimulationAdapter,
  type ProjectedBodyBounds,
  type WasmDiagnosticsHandle,
} from '@gravitation/engine';
import {
  createCelestialObjectProvider,
  createGravitationWasmBridge,
  loadWidgetMountFn,
  resolveBugSmasherRuntimeConfig,
  validateSdkBundleUrl,
} from './bug-smasher-bridge';

const MOCK_BODIES: readonly ProjectedBodyBounds[] = [
  {
    id: 1,
    kind: BodyKind.Sun,
    name: 'Sun',
    shortName: 'Sun',
    massSolar: 1.0,
    radiusAu: 0.00465,
    positionAu: { x: 0, y: 0, z: 0 },
    velocityAuDay: { x: 0, y: 0, z: 0 },
    effectiveTempK: 5778,
    properTimeRate: 0.999998,
    orbitClassification: OrbitClassification.FreeSpace,
    canvasX: 400,
    canvasY: 300,
    screenRadiusPx: 32,
  },
  {
    id: 4,
    kind: BodyKind.Earth,
    name: 'Earth',
    shortName: 'Earth',
    massSolar: 3.0034896e-6,
    radiusAu: 4.2635e-5,
    positionAu: { x: 1.0, y: 0.0, z: 0.0 },
    velocityAuDay: { x: 0.0, y: 0.0172, z: 0.0 },
    effectiveTempK: 288,
    properTimeRate: 0.999999,
    orbitClassification: OrbitClassification.StableCircular,
    canvasX: 560,
    canvasY: 300,
    screenRadiusPx: 18,
  },
  {
    id: 6,
    kind: BodyKind.Jupiter,
    name: 'Jupiter',
    shortName: 'Jupiter',
    massSolar: 9.54588e-4,
    radiusAu: 4.7789e-4,
    positionAu: { x: 5.2, y: 0.1, z: 0.0 },
    velocityAuDay: { x: 0.0, y: 0.0075, z: 0.0 },
    effectiveTempK: 165,
    properTimeRate: 0.999999,
    orbitClassification: OrbitClassification.BoundEllipse,
    canvasX: 820,
    canvasY: 420,
    screenRadiusPx: 24,
  },
];

describe('Gravitation Bug Smasher integration', () => {
  it('resolves celestial body single hit-test with viewport bounding box and physics attributes', () => {
    const fakeCanvas = {} as HTMLCanvasElement;
    const provider = createCelestialObjectProvider(fakeCanvas, () => MOCK_BODIES);

    // Miss empty space
    expect(provider.hitTest(50, 50, 70, 90)).toBeNull();

    // Hit Earth with a 20px X / 40px Y canvas-to-viewport offset
    const hit = provider.hitTest(565, 304, 585, 344);
    expect(hit).not.toBeNull();
    expect(hit?.id).toBe('celestial-body-4');
    expect(hit?.kind).toBe(CaptureTargetKind.CanvasObject);
    expect(hit?.label).toBe('Earth');
    expect(hit?.boundingBox).toEqual({
      x: 562,
      y: 322,
      width: 36,
      height: 36,
    });
    expect(hit?.attributes['id']).toBe('4');
    expect(hit?.attributes['kind']).toBe('Earth');
    expect(hit?.attributes['name']).toBe('Earth');
    expect(hit?.attributes['orbitClassification']).toBe('StableCircular');
    expect(hit?.attributes['positionAU']).toBe('[1.0000, 0.0000, 0.0000]');
    expect(hit?.attributes['velocityAUd']).toBe('[0.0000, 0.0172, 0.0000]');
    expect(hit?.attributes['mass']).toContain('M_sun');
    expect(hit?.attributes['radius']).toContain('AU');
  });

  it('queries multiple celestial bodies inside a marquee rectangle', () => {
    const fakeCanvas = {} as HTMLCanvasElement;
    const provider = createCelestialObjectProvider(fakeCanvas, () => MOCK_BODIES);

    // Marquee covering Sun (400,300) and Earth (560,300), excluding Jupiter (820,420)
    const canvasRect = { x: 350, y: 250, width: 250, height: 120 };
    const viewportRect = { x: 360, y: 270, width: 250, height: 120 };
    const selected = provider.queryRect(canvasRect, viewportRect);

    expect(selected).toHaveLength(2);
    expect(selected.map((obj) => obj.label)).toEqual(['Sun', 'Earth']);
    expect(selected[0]?.boundingBox).toEqual({
      x: 378,
      y: 288,
      width: 64,
      height: 64,
    });
  });

  it('extracts live WASM memory stats, simulation state, and drained logs via WasmCapture', () => {
    const wasmPath = resolve(
      import.meta.dirname,
      '../../../../../crates/gravitation-wasm/pkg/gravitation_wasm_bg.wasm',
    );
    const wasmBytes = readFileSync(wasmPath);
    const adapter = WasmSimulationAdapter.createFromBytes(wasmBytes, ScenarioKind.OurSolarSystem);
    adapter.setRelativityMode(RelativityMode.PostNewtonianFull);
    adapter.setCollisionsEnabled(true);
    adapter.step(2.0);
    adapter.installBugSmasherPanicHook();
    adapter.recordBugSmasherLog('warn', 'perihelion precession check');

    const handle: WasmDiagnosticsHandle = {
      moduleName: 'gravitation-wasm',
      memory: adapter.getWasmMemory(),
      installPanicHook: () => adapter.installBugSmasherPanicHook(),
      recordLog: (level, msg) => adapter.recordBugSmasherLog(level, msg),
      drainDiagnosticsJson: () => adapter.drainBugSmasherDiagnosticsJson(),
    };

    const wasmCapture = new WasmCapture();
    wasmCapture.registerWasmBridge(createGravitationWasmBridge(handle, () => null));

    const summary = wasmCapture.captureWasmDiagnostics();
    const logs = wasmCapture.consumeBridgeLogs();

    expect(summary.modules).toHaveLength(1);
    expect(summary.modules[0]?.name).toBe('gravitation-wasm');
    expect(summary.modules[0]?.memoryBytes).toBeGreaterThan(0);
    expect(summary.modules[0]?.memoryPages).toBeGreaterThan(0);
    expect(summary.totalMemoryBytes).toBeGreaterThan(0);
    expect(summary.customState?.['gravitation-wasm.body_count']).toBe(15);
    expect(summary.customState?.['gravitation-wasm.relativity_mode']).toBe('PostNewtonianFull');
    expect(summary.customState?.['gravitation-wasm.collisions_enabled']).toBe(true);
    expect(logs).toHaveLength(1);
    expect(logs[0]?.message).toBe('perihelion precession check');

    adapter.dispose();
  });

  it('stays gracefully dormant when unconfigured, disabled, or offline', async () => {
    const missingFetch = (() =>
      Promise.resolve(new Response(null, { status: 404 }))) as unknown as typeof fetch;
    expect(await resolveBugSmasherRuntimeConfig(missingFetch, undefined)).toBeNull();

    const offlineFetch = (() =>
      Promise.reject(new TypeError('Failed to fetch'))) as unknown as typeof fetch;
    expect(await resolveBugSmasherRuntimeConfig(offlineFetch, undefined)).toBeNull();

    expect(
      await resolveBugSmasherRuntimeConfig(undefined, {
        enabled: false,
        apiUrl: 'http://127.0.0.1:4310',
        ingestKey: 'bsk_test',
      }),
    ).toBeNull();

    expect(
      await resolveBugSmasherRuntimeConfig(undefined, {
        apiUrl: 'http://127.0.0.1:4310',
        ingestKey: '',
      }),
    ).toBeNull();

    const valid = await resolveBugSmasherRuntimeConfig(undefined, {
      endpoint: 'http://127.0.0.1:4310',
      ingestKey: 'bsk_live_test_key',
    });
    expect(valid).toEqual({
      enabled: true,
      endpoint: 'http://127.0.0.1:4310',
      ingestKey: 'bsk_live_test_key',
      environment: 'production',
      appVersion: '0.1.0',
      corner: WidgetCorner.BottomRight,
      theme: WidgetTheme.Dark,
      label: 'Report Bug',
      hotkey: 'Alt+Shift+B',
    });

    const withSdk = await resolveBugSmasherRuntimeConfig(undefined, {
      endpoint: 'http://127.0.0.1:4310',
      ingestKey: 'bsk_live_test_key',
      sdkBundleUrl: 'https://bug-smasher-ce9fb.web.app/sdk/bug-smasher-web-sdk.mjs',
    });
    expect(withSdk?.sdkBundleUrl).toBe(
      'https://bug-smasher-ce9fb.web.app/sdk/bug-smasher-web-sdk.mjs',
    );

    const warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    try {
      const badSdk = await resolveBugSmasherRuntimeConfig(undefined, {
        endpoint: 'http://127.0.0.1:4310',
        ingestKey: 'bsk_live_test_key',
        sdkBundleUrl: 'javascript:alert(1)',
      });
      expect(badSdk?.sdkBundleUrl).toBeUndefined();
      expect(warnSpy).toHaveBeenCalledTimes(1);
    } finally {
      warnSpy.mockRestore();
    }
  });

  it('enforces the sdkBundleUrl allowlist and warns instead of failing silently', async () => {
    expect(validateSdkBundleUrl('/sdk/bug-smasher-web-sdk.mjs')).toBe(
      '/sdk/bug-smasher-web-sdk.mjs',
    );
    expect(
      validateSdkBundleUrl('https://bug-smasher-ce9fb.web.app/sdk/bug-smasher-web-sdk.mjs'),
    ).toBe('https://bug-smasher-ce9fb.web.app/sdk/bug-smasher-web-sdk.mjs');

    const rejectedUrls = [
      'http://bug-smasher-ce9fb.web.app/sdk/bug-smasher-web-sdk.mjs',
      'http://127.0.0.1:4310/sdk/bug-smasher-web-sdk.mjs',
      'https://evil.example/x.mjs',
      'https://bug-smasher-ce9fb.web.app/other.mjs',
      'https://bug-smasher-ce9fb.web.app/sdk/../other.mjs',
      'https://user:pass@bug-smasher-ce9fb.web.app/sdk/bug-smasher-web-sdk.mjs',
      '//evil.example/x.mjs',
      '/\\evil.example/x.mjs',
      'javascript:alert(1)',
      'data:text/javascript,alert(1)',
      'blob:https://gravitation-8f550.web.app/1234',
    ];

    for (const url of rejectedUrls) {
      expect(validateSdkBundleUrl(url), `expected rejection for ${url}`).toBeNull();
    }

    const warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    try {
      for (const url of ['https://evil.example/x.mjs', 'http://127.0.0.1:4310/x.mjs']) {
        const cfg = await resolveBugSmasherRuntimeConfig(undefined, {
          endpoint: 'https://bug-smasher-ce9fb.web.app',
          ingestKey: 'bsk_live_test_key',
          sdkBundleUrl: url,
        });
        expect(cfg?.sdkBundleUrl).toBeUndefined();

        const mountFn = await loadWidgetMountFn(url);
        expect(mountFn).toBe(mountBugSmasherWidget);
      }
      expect(warnSpy).toHaveBeenCalledTimes(4);

      const fallbackMountFn = await loadWidgetMountFn('/nonexistent-sdk/bug-smasher-web-sdk.mjs');
      expect(fallbackMountFn).toBe(mountBugSmasherWidget);
      expect(warnSpy).toHaveBeenCalledTimes(5);
    } finally {
      warnSpy.mockRestore();
    }
  });
});
