import { inject, Injectable } from '@angular/core';
import {
  mountBugSmasherWidget,
  type BugSmasherWidgetConfig,
  type MountedBugSmasherWidget,
} from '@bug-smasher/web-sdk';
import { GravitationStore } from '../state/gravitation.store';
import {
  createCelestialObjectProvider,
  createGravitationWasmBridge,
  normalizeBugSmasherConfig,
  resolveBugSmasherRuntimeConfig,
  type GravitationBugSmasherConfig,
} from './bug-smasher-bridge';

export {
  createCelestialObjectProvider,
  createGravitationWasmBridge,
  normalizeBugSmasherConfig,
  resolveBugSmasherRuntimeConfig,
  type GravitationBugSmasherConfig,
} from './bug-smasher-bridge';

type MountWidgetFn = (config: BugSmasherWidgetConfig) => MountedBugSmasherWidget;

interface DynamicSdkModule {
  readonly mountBugSmasherWidget?: unknown;
}

function appendCacheBust(url: string): string {
  const sep = url.includes('?') ? '&' : '?';
  return `${url}${sep}t=${Date.now()}`;
}

export async function loadWidgetMountFn(sdkBundleUrl?: string): Promise<MountWidgetFn> {
  if (sdkBundleUrl === undefined || sdkBundleUrl.length === 0) {
    return mountBugSmasherWidget;
  }
  try {
    const bustUrl = appendCacheBust(sdkBundleUrl);
    const mod = (await import(/* @vite-ignore */ bustUrl)) as DynamicSdkModule;
    if (typeof mod.mountBugSmasherWidget === 'function') {
      return mod.mountBugSmasherWidget as MountWidgetFn;
    }
  } catch {
    // Fall back silently to vendored widget bundle when offline or unreachable.
  }
  return mountBugSmasherWidget;
}

@Injectable({ providedIn: 'root' })
export class GravitationBugSmasherService {
  private readonly store = inject(GravitationStore);
  private mountedWidget: MountedBugSmasherWidget | null = null;
  private unregisterProvider: (() => void) | null = null;
  private unregisterWasmBridge: (() => void) | null = null;
  private lastOverrideConfig: Partial<GravitationBugSmasherConfig> | null | undefined = undefined;
  private disposed = false;

  public isActive(): boolean {
    return this.mountedWidget !== null;
  }

  public async reloadWidget(): Promise<boolean> {
    return this.initialize(this.lastOverrideConfig);
  }

  public async initialize(
    overrideConfig?: Partial<GravitationBugSmasherConfig> | null,
  ): Promise<boolean> {
    this.lastOverrideConfig = overrideConfig;
    this.dispose();
    this.disposed = false;

    const config =
      overrideConfig !== undefined
        ? normalizeBugSmasherConfig(overrideConfig)
        : await resolveBugSmasherRuntimeConfig();

    if (config === null || this.disposed) {
      return false;
    }

    const mountFn = await loadWidgetMountFn(config.sdkBundleUrl);
    if (this.disposed) {
      return false;
    }

    const mounted = mountFn({
      endpoint: config.endpoint,
      ingestKey: config.ingestKey,
      appVersion: config.appVersion,
      captureWasm: true,
      corner: config.corner,
      theme: config.theme,
      label: config.label,
      hotkey: config.hotkey,
    });
    this.mountedWidget = mounted;

    const wasmHandle = this.store.getWasmDiagnosticsHandle();
    if (wasmHandle !== null) {
      wasmHandle.installPanicHook();
      wasmHandle.recordLog('info', 'Bug Smasher WASM collector bridge attached');
      this.unregisterWasmBridge = mounted.client.registerWasmBridge(
        createGravitationWasmBridge(wasmHandle, () => this.store.telemetry()),
      );
    }

    const canvas = this.store.getActiveCanvas();
    if (canvas !== null) {
      this.unregisterProvider = mounted.client.registerObjectProvider(
        createCelestialObjectProvider(canvas, () => this.store.getProjectedBodyBounds()),
      );
    }

    return true;
  }

  public dispose(): void {
    this.disposed = true;
    this.unregisterProvider?.();
    this.unregisterProvider = null;
    this.unregisterWasmBridge?.();
    this.unregisterWasmBridge = null;
    this.mountedWidget?.destroy();
    this.mountedWidget = null;
  }
}
