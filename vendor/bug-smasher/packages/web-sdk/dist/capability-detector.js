import { AppCapability, AppParadigm, BugPlatform, CanvasContextKind, } from '@bug-smasher/shared/core';
import { buildSafeCssSelector } from './object-picker.js';
function normalizeCanvasContextKind(rawContextId) {
    switch (rawContextId.toLowerCase()) {
        case '2d':
            return CanvasContextKind.Canvas2d;
        case 'webgl':
        case 'experimental-webgl':
            return CanvasContextKind.WebGl;
        case 'webgl2':
            return CanvasContextKind.WebGl2;
        case 'webgpu':
            return CanvasContextKind.WebGpu;
        default:
            return CanvasContextKind.Unknown;
    }
}
function readWebGlDebugStrings(ctx) {
    if (!ctx || typeof ctx !== 'object') {
        return {};
    }
    const gl = ctx;
    if (typeof gl.getParameter !== 'function') {
        return {};
    }
    let renderer;
    let vendor;
    try {
        const ext = gl.getExtension?.('WEBGL_debug_renderer_info');
        if (ext?.UNMASKED_RENDERER_WEBGL) {
            const val = gl.getParameter(ext.UNMASKED_RENDERER_WEBGL);
            if (typeof val === 'string' && val.trim().length > 0) {
                renderer = val.trim().slice(0, 256);
            }
        }
        if (ext?.UNMASKED_VENDOR_WEBGL) {
            const val = gl.getParameter(ext.UNMASKED_VENDOR_WEBGL);
            if (typeof val === 'string' && val.trim().length > 0) {
                vendor = val.trim().slice(0, 256);
            }
        }
        if (!renderer && typeof gl.RENDERER === 'number') {
            const val = gl.getParameter(gl.RENDERER);
            if (typeof val === 'string' && val.trim().length > 0) {
                renderer = val.trim().slice(0, 256);
            }
        }
        if (!vendor && typeof gl.VENDOR === 'number') {
            const val = gl.getParameter(gl.VENDOR);
            if (typeof val === 'string' && val.trim().length > 0) {
                vendor = val.trim().slice(0, 256);
            }
        }
    }
    catch {
        // Ignore restricted debug renderer queries
    }
    return { renderer, vendor };
}
/**
 * Non-invasively observes `HTMLCanvasElement.prototype.getContext` calls so Bug Smasher
 * knows whether existing host canvases are 2D (e.g. Chart.js), WebGL, WebGL2, or WebGPU
 * WITHOUT calling `getContext()` on host canvases (which could lock their context type).
 */
export class CanvasContextTracker {
    tracked = new WeakMap();
    originalGetContext = null;
    installed = false;
    install() {
        if (this.installed ||
            typeof HTMLCanvasElement === 'undefined' ||
            typeof HTMLCanvasElement.prototype.getContext !== 'function') {
            return;
        }
        this.installed = true;
        const orig = HTMLCanvasElement.prototype.getContext;
        this.originalGetContext = orig;
        const trackedMap = this.tracked;
        const wrapped = function (contextId, options) {
            const result = Reflect.apply(orig, this, [contextId, options]);
            if (result) {
                const kind = normalizeCanvasContextKind(contextId);
                const existing = trackedMap.get(this);
                if (!existing || existing.contextType === CanvasContextKind.Unknown) {
                    const isGl = kind === CanvasContextKind.WebGl || kind === CanvasContextKind.WebGl2;
                    const debug = isGl ? readWebGlDebugStrings(result) : {};
                    trackedMap.set(this, {
                        contextType: kind,
                        ...(debug.renderer ? { renderer: debug.renderer } : {}),
                        ...(debug.vendor ? { vendor: debug.vendor } : {}),
                    });
                }
            }
            return result;
        };
        HTMLCanvasElement.prototype.getContext = wrapped;
    }
    recordCanvasContext(canvas, contextType, renderer, vendor) {
        this.tracked.set(canvas, {
            contextType,
            ...(renderer ? { renderer: renderer.slice(0, 256) } : {}),
            ...(vendor ? { vendor: vendor.slice(0, 256) } : {}),
        });
    }
    getCanvasMeta(canvas) {
        return this.tracked.get(canvas);
    }
    describeCanvas(canvas, hasObjectProvider) {
        const meta = this.tracked.get(canvas);
        const rect = typeof canvas.getBoundingClientRect === 'function' ? canvas.getBoundingClientRect() : null;
        const width = Math.max(0, Math.round(canvas.width || rect?.width || 0));
        const height = Math.max(0, Math.round(canvas.height || rect?.height || 0));
        let contextType = meta?.contextType ?? CanvasContextKind.Unknown;
        if (contextType === CanvasContextKind.Unknown) {
            const dataHint = (canvas.getAttribute('data-engine') ??
                canvas.getAttribute('data-context') ??
                canvas.getAttribute('data-chartjs') ??
                '').toLowerCase();
            if (dataHint.includes('webgpu')) {
                contextType = CanvasContextKind.WebGpu;
            }
            else if (dataHint.includes('webgl2')) {
                contextType = CanvasContextKind.WebGl2;
            }
            else if (dataHint.includes('webgl') || hasObjectProvider) {
                contextType = CanvasContextKind.WebGl;
            }
            else if (dataHint.includes('2d') || dataHint.includes('chart')) {
                contextType = CanvasContextKind.Canvas2d;
            }
        }
        const selector = buildSafeCssSelector(canvas);
        const info = {
            contextType,
            width,
            height,
            hasObjectProvider,
        };
        if (selector.length > 0) {
            info.selector = selector;
        }
        if (meta?.renderer) {
            info.renderer = meta.renderer;
        }
        if (meta?.vendor) {
            info.vendor = meta.vendor;
        }
        return info;
    }
    dispose() {
        if (!this.installed || typeof HTMLCanvasElement === 'undefined') {
            return;
        }
        this.installed = false;
        if (this.originalGetContext) {
            HTMLCanvasElement.prototype.getContext = this.originalGetContext;
            this.originalGetContext = null;
        }
    }
}
export function probeWebGlRenderer(doc = undefined) {
    const targetDoc = doc ?? (typeof document !== 'undefined' ? document : undefined);
    if (!targetDoc || typeof targetDoc.createElement !== 'function') {
        return {};
    }
    try {
        const temp = targetDoc.createElement('canvas');
        temp.width = 1;
        temp.height = 1;
        const gl = temp.getContext('webgl2') ?? temp.getContext('webgl');
        if (!gl) {
            return {};
        }
        const info = readWebGlDebugStrings(gl);
        const loseExt = gl.getExtension('WEBGL_lose_context');
        loseExt?.loseContext();
        return info;
    }
    catch {
        return {};
    }
}
function detectTouchFriendly() {
    if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
        try {
            if (window.matchMedia('(pointer: coarse)').matches) {
                return true;
            }
        }
        catch {
            // Ignore matchMedia failures in minimal DOM environments
        }
    }
    if (typeof navigator !== 'undefined' && navigator.maxTouchPoints > 0) {
        return /android|iphone|ipad|mobile/i.test(navigator.userAgent ?? '');
    }
    return false;
}
function formatSummary(paradigm, capabilities, canvases) {
    const parts = [];
    if (capabilities.has(AppCapability.DomInspection)) {
        parts.push(capabilities.has(AppCapability.ComputedCss) ? 'DOM + CSS' : 'DOM');
    }
    const hasWebGpu = capabilities.has(AppCapability.WebGpu);
    const hasWebGl2 = canvases.some((c) => c.contextType === CanvasContextKind.WebGl2);
    const hasWebGl = capabilities.has(AppCapability.WebGl);
    const hasCanvas2d = capabilities.has(AppCapability.Canvas2d);
    if (hasWebGpu) {
        parts.push('WebGPU 3D');
    }
    else if (hasWebGl2) {
        parts.push('WebGL2 3D');
    }
    else if (hasWebGl) {
        parts.push('WebGL 3D');
    }
    if (hasCanvas2d) {
        parts.push('2D Canvas');
    }
    if (capabilities.has(AppCapability.WasmRuntime)) {
        parts.push('WASM');
    }
    if (capabilities.has(AppCapability.TouchInput)) {
        parts.push('Touch');
    }
    const prefix = paradigm === AppParadigm.NativeWindowsEgui
        ? 'Windows Native'
        : paradigm === AppParadigm.NativeAndroidEgui
            ? 'Android Native'
            : 'Web';
    if (parts.length === 0) {
        return prefix;
    }
    return `${prefix} · ${parts.join(' + ')}`;
}
export function detectHostAppProfile(options) {
    const doc = options.documentRef ?? (typeof document !== 'undefined' ? document : undefined);
    const providerCanvases = new Set(options.canvasProviders.map((p) => p.canvas));
    const canvases = [];
    if (doc && typeof doc.querySelectorAll === 'function') {
        const domCanvases = Array.from(doc.querySelectorAll('canvas'));
        for (const canvas of domCanvases.slice(0, 32)) {
            if (canvas.closest?.('[data-bug-smasher-ignore="true"]')) {
                continue;
            }
            const hasProvider = providerCanvases.has(canvas);
            const info = options.canvasTracker
                ? options.canvasTracker.describeCanvas(canvas, hasProvider)
                : {
                    contextType: hasProvider ? CanvasContextKind.WebGl : CanvasContextKind.Canvas2d,
                    width: Math.max(0, Math.round(canvas.width || 0)),
                    height: Math.max(0, Math.round(canvas.height || 0)),
                    selector: buildSafeCssSelector(canvas) || undefined,
                    hasObjectProvider: hasProvider,
                };
            canvases.push(info);
        }
    }
    // Ensure registered provider canvases not currently attached to DOM are still represented
    const seenSelectors = new Set(canvases.map((c) => c.selector));
    for (const provider of options.canvasProviders) {
        const selector = buildSafeCssSelector(provider.canvas) || undefined;
        if (selector && seenSelectors.has(selector)) {
            continue;
        }
        const info = options.canvasTracker
            ? options.canvasTracker.describeCanvas(provider.canvas, true)
            : {
                contextType: CanvasContextKind.WebGl,
                width: Math.max(0, Math.round(provider.canvas.width || 0)),
                height: Math.max(0, Math.round(provider.canvas.height || 0)),
                selector,
                hasObjectProvider: true,
            };
        canvases.push(info);
    }
    const hasWebGlCanvas = canvases.some((c) => c.contextType === CanvasContextKind.WebGl ||
        c.contextType === CanvasContextKind.WebGl2 ||
        c.hasObjectProvider);
    const hasWebGpuCanvas = canvases.some((c) => c.contextType === CanvasContextKind.WebGpu);
    const has2dCanvas = canvases.some((c) => c.contextType === CanvasContextKind.Canvas2d);
    const hasUnknownCanvas = canvases.some((c) => c.contextType === CanvasContextKind.Unknown);
    if ((hasWebGlCanvas || hasWebGpuCanvas) && doc) {
        const missingRenderer = canvases.some((c) => (c.contextType === CanvasContextKind.WebGl || c.contextType === CanvasContextKind.WebGl2) &&
            !c.renderer);
        if (missingRenderer) {
            const probed = probeWebGlRenderer(doc);
            if (probed.renderer || probed.vendor) {
                for (const c of canvases) {
                    if ((c.contextType === CanvasContextKind.WebGl ||
                        c.contextType === CanvasContextKind.WebGl2) &&
                        !c.renderer) {
                        if (probed.renderer) {
                            c.renderer = probed.renderer;
                        }
                        if (probed.vendor) {
                            c.vendor = probed.vendor;
                        }
                    }
                }
            }
        }
    }
    const touchFriendly = detectTouchFriendly();
    const capabilities = new Set();
    if (options.capabilitiesOverride && options.capabilitiesOverride.length > 0) {
        for (const cap of options.capabilitiesOverride) {
            capabilities.add(cap);
        }
    }
    else {
        if (doc) {
            capabilities.add(AppCapability.DomInspection);
            const canReadCss = typeof window !== 'undefined' && typeof window.getComputedStyle === 'function';
            if (canReadCss && (options.captureComputedCss ?? true)) {
                capabilities.add(AppCapability.ComputedCss);
            }
        }
        if (has2dCanvas || (hasUnknownCanvas && !hasWebGlCanvas && !hasWebGpuCanvas)) {
            capabilities.add(AppCapability.Canvas2d);
        }
        if (hasWebGlCanvas) {
            capabilities.add(AppCapability.WebGl);
        }
        if (hasWebGpuCanvas) {
            capabilities.add(AppCapability.WebGpu);
        }
        if (options.captureWasm !== false && options.hasActiveWasm) {
            capabilities.add(AppCapability.WasmRuntime);
        }
        if (options.captureConsole !== false) {
            capabilities.add(AppCapability.ConsoleLogs);
        }
        if (options.captureNetwork !== false) {
            capabilities.add(AppCapability.NetworkLogs);
        }
        if (touchFriendly) {
            capabilities.add(AppCapability.TouchInput);
        }
    }
    const paradigm = options.appParadigmOverride ??
        (capabilities.has(AppCapability.WebGl) || capabilities.has(AppCapability.WebGpu)
            ? AppParadigm.WebCanvas3dWasm
            : capabilities.has(AppCapability.Canvas2d) || capabilities.has(AppCapability.WasmRuntime)
                ? AppParadigm.WebHybridDataApp
                : AppParadigm.WebDom);
    const platform = options.platformOverride ??
        (capabilities.has(AppCapability.WasmRuntime) && paradigm === AppParadigm.WebCanvas3dWasm
            ? BugPlatform.Wasm
            : BugPlatform.Web);
    return {
        platform,
        paradigm,
        capabilities: Array.from(capabilities),
        ...(canvases.length > 0 ? { canvases } : {}),
        touchFriendly,
        summary: formatSummary(paradigm, capabilities, canvases),
    };
}
