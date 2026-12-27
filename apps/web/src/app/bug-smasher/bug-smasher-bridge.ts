import type { BoundingBox, CapturedObjectDescriptor } from '@bug-smasher/shared/core';
import {
  CaptureTargetKind,
  mountBugSmasherWidget,
  rectsIntersect,
  WidgetCorner,
  WidgetTheme,
  type BugSmasherWidgetConfig,
  type CanvasObjectProvider,
  type MountedBugSmasherWidget,
  type WasmBridge,
  type WasmStateRecord,
} from '@bug-smasher/web-sdk';
import {
  BodyKind,
  OrbitClassification,
  ScenarioKind,
  type EngineTelemetry,
  type ProjectedBodyBounds,
  type WasmDiagnosticsHandle,
} from '@gravitation/engine/core';
import { GRAVITATION_APP_VERSION, GRAVITATION_WASM_VERSION } from '../state/wasm-version';

export interface GravitationBugSmasherConfig {
  readonly enabled?: boolean;
  readonly endpoint: string;
  readonly apiUrl?: string;
  readonly ingestKey: string;
  readonly environment?: string;
  readonly appVersion?: string;
  readonly corner?: WidgetCorner;
  readonly theme?: WidgetTheme;
  readonly label?: string;
  readonly hotkey?: string;
  readonly sdkBundleUrl?: string;
}

declare global {
  interface Window {
    __BUG_SMASHER_CONFIG__?: Partial<GravitationBugSmasherConfig>;
  }
}

const DEFAULT_CONFIG_URL = '/bug-smasher-config.json';
const ALLOWED_REMOTE_SDK_ORIGIN = 'https://bug-smasher-ce9fb.web.app';
const ALLOWED_REMOTE_SDK_PATH_PREFIX = '/sdk/';
const SAME_ORIGIN_SENTINEL = 'https://same-origin.invalid';

export type MountWidgetFn = (config: BugSmasherWidgetConfig) => MountedBugSmasherWidget;

interface DynamicSdkModule {
  readonly mountBugSmasherWidget?: unknown;
}

function appendCacheBust(url: string): string {
  const sep = url.includes('?') ? '&' : '?';
  return `${url}${sep}t=${Date.now()}`;
}

export async function loadWidgetMountFn(sdkBundleUrl?: string): Promise<MountWidgetFn> {
  if (sdkBundleUrl === undefined || sdkBundleUrl.trim().length === 0) {
    return mountBugSmasherWidget;
  }
  const validatedUrl = validateSdkBundleUrl(sdkBundleUrl);
  if (validatedUrl === null) {
    console.warn('[BugSmasher] Rejected disallowed sdkBundleUrl; using vendored widget bundle.', {
      sdkBundleUrl,
    });
    return mountBugSmasherWidget;
  }
  try {
    const bustUrl = appendCacheBust(validatedUrl);
    const mod = (await import(/* @vite-ignore */ bustUrl)) as DynamicSdkModule;
    if (typeof mod.mountBugSmasherWidget === 'function') {
      return mod.mountBugSmasherWidget as MountWidgetFn;
    }
    console.warn(
      '[BugSmasher] Remote SDK bundle missing mountBugSmasherWidget export; using vendored widget bundle.',
      { sdkBundleUrl: validatedUrl },
    );
  } catch (err: unknown) {
    console.warn(
      '[BugSmasher] Failed to load remote SDK bundle; falling back to vendored widget bundle.',
      { sdkBundleUrl: validatedUrl, error: err },
    );
  }
  return mountBugSmasherWidget;
}

/**
 * Validates an optional remote/same-origin Bug Smasher SDK bundle URL against an explicit
 * allowlist: same-origin root-relative paths (`/…`, excluding protocol-relative `//…` and `/\…`)
 * or HTTPS bundles strictly under `https://bug-smasher-ce9fb.web.app/sdk/`.
 * Returns the normalized URL when allowed, or `null` when rejected.
 */
export function validateSdkBundleUrl(raw: string): string | null {
  const trimmed = raw.trim();
  if (trimmed.length === 0) {
    return null;
  }
  for (let i = 0; i < trimmed.length; i += 1) {
    const code = trimmed.charCodeAt(i);
    if (code <= 0x1f || code === 0x7f) {
      return null;
    }
  }

  if (trimmed.startsWith('/')) {
    if (trimmed.startsWith('//') || trimmed.startsWith('/\\')) {
      return null;
    }
    try {
      const parsed = new URL(trimmed, SAME_ORIGIN_SENTINEL);
      if (
        parsed.origin !== SAME_ORIGIN_SENTINEL ||
        parsed.username.length > 0 ||
        parsed.password.length > 0 ||
        !parsed.pathname.startsWith('/')
      ) {
        return null;
      }
      return `${parsed.pathname}${parsed.search}${parsed.hash}`;
    } catch {
      // Invalid URL syntax; reject as disallowed.
      return null;
    }
  }

  try {
    const parsed = new URL(trimmed);
    if (
      parsed.protocol !== 'https:' ||
      parsed.origin !== ALLOWED_REMOTE_SDK_ORIGIN ||
      parsed.username.length > 0 ||
      parsed.password.length > 0 ||
      !parsed.pathname.startsWith(ALLOWED_REMOTE_SDK_PATH_PREFIX)
    ) {
      return null;
    }
    return parsed.toString();
  } catch {
    // Invalid URL syntax; reject as disallowed.
    return null;
  }
}

function parseWidgetCorner(raw: unknown): WidgetCorner | undefined {
  switch (raw) {
    case WidgetCorner.BottomRight:
    case WidgetCorner.BottomLeft:
    case WidgetCorner.TopRight:
    case WidgetCorner.TopLeft:
      return raw;
    default:
      return undefined;
  }
}

function parseWidgetTheme(raw: unknown): WidgetTheme | undefined {
  switch (raw) {
    case WidgetTheme.Dark:
    case WidgetTheme.Light:
    case WidgetTheme.Auto:
      return raw;
    default:
      return undefined;
  }
}

function formatVec3(x: number, y: number, z: number): string {
  return `[${x.toFixed(4)}, ${y.toFixed(4)}, ${z.toFixed(4)}]`;
}

function roundPx(value: number): number {
  return Math.round(value * 100) / 100;
}

export function normalizeBugSmasherConfig(raw: unknown): GravitationBugSmasherConfig | null {
  if (typeof raw !== 'object' || raw === null) {
    return null;
  }
  const record = raw as Record<string, unknown>;
  if (record['enabled'] === false) {
    return null;
  }
  const endpointRaw =
    typeof record['endpoint'] === 'string' && record['endpoint'].trim().length > 0
      ? record['endpoint'].trim()
      : typeof record['apiUrl'] === 'string'
        ? record['apiUrl'].trim()
        : '';
  const ingestKey = typeof record['ingestKey'] === 'string' ? record['ingestKey'].trim() : '';
  if (
    endpointRaw.length === 0 ||
    ingestKey.length === 0 ||
    (!endpointRaw.startsWith('http://') && !endpointRaw.startsWith('https://'))
  ) {
    return null;
  }

  const sdkBundleRaw =
    typeof record['sdkBundleUrl'] === 'string' ? record['sdkBundleUrl'].trim() : '';
  let sdkBundleUrl: string | undefined;
  if (sdkBundleRaw.length > 0) {
    const validated = validateSdkBundleUrl(sdkBundleRaw);
    if (validated !== null) {
      sdkBundleUrl = validated;
    } else {
      console.warn(
        '[BugSmasher] Rejected disallowed sdkBundleUrl; falling back to vendored widget bundle.',
        { sdkBundleUrl: sdkBundleRaw },
      );
    }
  }

  return {
    enabled: true,
    endpoint: endpointRaw,
    ingestKey,
    environment:
      typeof record['environment'] === 'string' && record['environment'].trim().length > 0
        ? record['environment'].trim()
        : 'production',
    appVersion:
      typeof record['appVersion'] === 'string' && record['appVersion'].trim().length > 0
        ? record['appVersion'].trim()
        : GRAVITATION_APP_VERSION,
    corner: parseWidgetCorner(record['corner']) ?? WidgetCorner.BottomRight,
    theme: parseWidgetTheme(record['theme']) ?? WidgetTheme.Dark,
    label:
      typeof record['label'] === 'string' && record['label'].trim().length > 0
        ? record['label'].trim()
        : 'Report Bug',
    hotkey:
      typeof record['hotkey'] === 'string' && record['hotkey'].trim().length > 0
        ? record['hotkey'].trim()
        : 'Alt+Shift+B',
    ...(sdkBundleUrl !== undefined ? { sdkBundleUrl } : {}),
  };
}

/**
 * Resolves optional Bug Smasher runtime configuration from `window.__BUG_SMASHER_CONFIG__`
 * or `/bug-smasher-config.json`. Returns `null` silently when unconfigured or offline so
 * offline PWA sessions never throw or spam console errors.
 */
export async function resolveBugSmasherRuntimeConfig(
  fetchImpl: typeof fetch | undefined = typeof fetch === 'function' ? fetch : undefined,
  windowConfig: unknown = typeof window !== 'undefined' ? window.__BUG_SMASHER_CONFIG__ : undefined,
): Promise<GravitationBugSmasherConfig | null> {
  if (windowConfig !== undefined) {
    return normalizeBugSmasherConfig(windowConfig);
  }
  if (fetchImpl === undefined) {
    return null;
  }
  try {
    const response = await fetchImpl(DEFAULT_CONFIG_URL, {
      cache: 'no-store',
      credentials: 'same-origin',
    });
    if (!response.ok) {
      return null;
    }
    const json: unknown = await response.json();
    return normalizeBugSmasherConfig(json);
  } catch (err: unknown) {
    console.debug('[BugSmasher] Runtime config fetch unavailable; widget remains dormant.', err);
    return null;
  }
}

function toBodyDescriptor(
  body: ProjectedBodyBounds,
  offsetX: number,
  offsetY: number,
): CapturedObjectDescriptor {
  const r = body.screenRadiusPx;
  const boundingBox: BoundingBox = {
    x: roundPx(offsetX + body.canvasX - r),
    y: roundPx(offsetY + body.canvasY - r),
    width: roundPx(r * 2),
    height: roundPx(r * 2),
  };

  const kindLabel = BodyKind[body.kind] ?? String(body.kind);
  const orbitLabel =
    OrbitClassification[body.orbitClassification] ?? String(body.orbitClassification);

  return {
    id: `celestial-body-${body.id}`,
    kind: CaptureTargetKind.CanvasObject,
    label: body.name,
    tagName: 'canvas',
    boundingBox,
    attributes: {
      id: String(body.id),
      kind: kindLabel,
      name: body.name,
      mass: `${body.massSolar.toExponential(4)} M_sun`,
      radius: `${body.radiusAu.toExponential(4)} AU`,
      positionAU: formatVec3(body.positionAu.x, body.positionAu.y, body.positionAu.z),
      velocityAUd: formatVec3(body.velocityAuDay.x, body.velocityAuDay.y, body.velocityAuDay.z),
      orbitClassification: orbitLabel,
      effectiveTempK: String(Math.round(body.effectiveTempK)),
      properTimeRate: body.properTimeRate.toFixed(6),
    },
  };
}

/**
 * Creates a `@bug-smasher/web-sdk` `CanvasObjectProvider` backed by live 3D camera
 * projections of celestial bodies, supporting both single click hit-tests and marquee
 * group selection.
 */
export function createCelestialObjectProvider(
  canvas: HTMLCanvasElement,
  getProjectedBodies: () => readonly ProjectedBodyBounds[],
): CanvasObjectProvider {
  return {
    id: 'gravitation-celestial-bodies',
    canvas,
    hitTest: (
      canvasX: number,
      canvasY: number,
      viewportX: number,
      viewportY: number,
    ): CapturedObjectDescriptor | null => {
      const bodies = getProjectedBodies();
      const offsetX = viewportX - canvasX;
      const offsetY = viewportY - canvasY;

      let bestBody: ProjectedBodyBounds | null = null;
      let bestDistSq = Number.POSITIVE_INFINITY;

      for (const body of bodies) {
        const dx = canvasX - body.canvasX;
        const dy = canvasY - body.canvasY;
        const distSq = dx * dx + dy * dy;
        const hitRadius = Math.max(14, body.screenRadiusPx);
        if (distSq <= hitRadius * hitRadius && distSq < bestDistSq) {
          bestDistSq = distSq;
          bestBody = body;
        }
      }

      return bestBody !== null ? toBodyDescriptor(bestBody, offsetX, offsetY) : null;
    },
    queryRect: (canvasRect: BoundingBox, viewportRect: BoundingBox): CapturedObjectDescriptor[] => {
      const bodies = getProjectedBodies();
      const offsetX = viewportRect.x - canvasRect.x;
      const offsetY = viewportRect.y - canvasRect.y;
      const matched: CapturedObjectDescriptor[] = [];

      for (const body of bodies) {
        const r = Math.max(14, body.screenRadiusPx);
        const bodyCanvasBox: BoundingBox = {
          x: body.canvasX - r,
          y: body.canvasY - r,
          width: r * 2,
          height: r * 2,
        };
        if (rectsIntersect(bodyCanvasBox, canvasRect)) {
          matched.push(toBodyDescriptor(body, offsetX, offsetY));
        }
      }

      return matched;
    },
  };
}

/**
 * Creates a `@bug-smasher/web-sdk` `WasmBridge` wired to `WasmSimulationAdapter`
 * linear memory, Rust panic/log diagnostics JSON, and live engine telemetry.
 */
export function createGravitationWasmBridge(
  handle: WasmDiagnosticsHandle,
  getTelemetry: () => EngineTelemetry | null,
): WasmBridge {
  return {
    name: handle.moduleName,
    version: GRAVITATION_WASM_VERSION,
    memory: handle.memory,
    getDiagnostics: (): string => handle.drainDiagnosticsJson(),
    getStateSnapshot: (): WasmStateRecord => {
      const telemetry = getTelemetry();
      if (telemetry === null) {
        return {};
      }
      return {
        fps: Math.round(telemetry.fps),
        paused: telemetry.paused,
        scenario: ScenarioKind[telemetry.scenario] ?? String(telemetry.scenario),
        flightMode: String(telemetry.flightMode),
        gpuBackend: String(telemetry.gpuProfile.backend),
        bodyCount: telemetry.bodyCount,
        particleCount: telemetry.particleCount,
      };
    },
  };
}
