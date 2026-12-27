import { AppCapability, AppParadigm, BugPlatform, CanvasContextKind, type CanvasSurfaceInfo, type HostAppProfile } from '@bug-smasher/shared/core';
import type { CanvasObjectProvider } from './object-picker.js';
interface TrackedCanvasMeta {
    contextType: CanvasContextKind;
    renderer?: string;
    vendor?: string;
}
/**
 * Non-invasively observes `HTMLCanvasElement.prototype.getContext` calls so Bug Smasher
 * knows whether existing host canvases are 2D (e.g. Chart.js), WebGL, WebGL2, or WebGPU
 * WITHOUT calling `getContext()` on host canvases (which could lock their context type).
 */
export declare class CanvasContextTracker {
    private readonly tracked;
    private originalGetContext;
    private installed;
    install(): void;
    recordCanvasContext(canvas: HTMLCanvasElement, contextType: CanvasContextKind, renderer?: string, vendor?: string): void;
    getCanvasMeta(canvas: HTMLCanvasElement): TrackedCanvasMeta | undefined;
    describeCanvas(canvas: HTMLCanvasElement, hasObjectProvider: boolean): CanvasSurfaceInfo;
    dispose(): void;
}
export declare function probeWebGlRenderer(doc?: Document | undefined): {
    renderer?: string;
    vendor?: string;
};
export interface HostAppDetectionOptions {
    documentRef?: Document;
    platformOverride?: BugPlatform;
    appParadigmOverride?: AppParadigm;
    capabilitiesOverride?: readonly AppCapability[];
    captureConsole?: boolean;
    captureNetwork?: boolean;
    captureWasm?: boolean;
    captureComputedCss?: boolean;
    hasActiveWasm: boolean;
    canvasProviders: readonly CanvasObjectProvider[];
    canvasTracker?: CanvasContextTracker;
}
export declare function detectHostAppProfile(options: HostAppDetectionOptions): HostAppProfile;
export {};
