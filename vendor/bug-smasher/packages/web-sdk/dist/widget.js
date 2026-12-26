import { AppCapability, AppParadigm, BUG_PRIORITY_ORDER, BugPriority, CaptureTargetKind, getPriorityMeta, PriorityShape, ReportSource, ReportType, WidgetCorner, WidgetTheme, priorityToSeverity, } from '@bug-smasher/shared';
import { BugSmasherClient, MAX_ATTACHED_IMAGES, SubmissionStage, resolveSafeDashboardUrl, validateAttachedImage, } from './client.js';
import { PickerMode } from './object-picker.js';
export const BUG_SMASHER_WIDGET_TAG = 'bug-smasher-widget';
export const DEFAULT_TOAST_DURATION_MS = 8000;
export var WidgetCaptureMode;
(function (WidgetCaptureMode) {
    WidgetCaptureMode["FullViewport"] = "full_viewport";
    WidgetCaptureMode["PickObject"] = "pick_object";
    WidgetCaptureMode["GroupMarquee"] = "group_marquee";
})(WidgetCaptureMode || (WidgetCaptureMode = {}));
const SVG_NS = 'http://www.w3.org/2000/svg';
function createSvgElement(doc, size, strokeWidth = 2) {
    const svg = doc.createElementNS(SVG_NS, 'svg');
    svg.setAttribute('viewBox', '0 0 24 24');
    svg.setAttribute('width', String(size));
    svg.setAttribute('height', String(size));
    svg.setAttribute('aria-hidden', 'true');
    svg.setAttribute('fill', 'none');
    svg.setAttribute('stroke', 'currentColor');
    svg.setAttribute('stroke-width', String(strokeWidth));
    svg.setAttribute('stroke-linecap', 'round');
    svg.setAttribute('stroke-linejoin', 'round');
    return svg;
}
function appendPath(doc, svg, d) {
    const path = doc.createElementNS(SVG_NS, 'path');
    path.setAttribute('d', d);
    svg.appendChild(path);
}
function createPriorityShapeSvg(doc, shape, size = 15) {
    const svg = createSvgElement(doc, size, 2.25);
    switch (shape) {
        case PriorityShape.Octagon: {
            const poly = doc.createElementNS(SVG_NS, 'polygon');
            poly.setAttribute('points', '7.86 2 16.14 2 22 7.86 22 16.14 16.14 22 7.86 22 2 16.14 2 7.86');
            svg.appendChild(poly);
            appendPath(doc, svg, 'M12 8v4');
            appendPath(doc, svg, 'M12 16h.01');
            break;
        }
        case PriorityShape.Triangle: {
            const poly = doc.createElementNS(SVG_NS, 'polygon');
            poly.setAttribute('points', '12 3 22 20 2 20');
            svg.appendChild(poly);
            appendPath(doc, svg, 'M12 9v4');
            appendPath(doc, svg, 'M12 17h.01');
            break;
        }
        case PriorityShape.Diamond: {
            const poly = doc.createElementNS(SVG_NS, 'polygon');
            poly.setAttribute('points', '12 2 22 12 12 22 2 12');
            svg.appendChild(poly);
            appendPath(doc, svg, 'M8 12h8');
            break;
        }
        case PriorityShape.Circle: {
            const circle = doc.createElementNS(SVG_NS, 'circle');
            circle.setAttribute('cx', '12');
            circle.setAttribute('cy', '12');
            circle.setAttribute('r', '9');
            svg.appendChild(circle);
            appendPath(doc, svg, 'm8.5 11.5 3.5 3.5 3.5-3.5');
            break;
        }
        case PriorityShape.Square: {
            const rect = doc.createElementNS(SVG_NS, 'rect');
            rect.setAttribute('x', '4');
            rect.setAttribute('y', '4');
            rect.setAttribute('width', '16');
            rect.setAttribute('height', '16');
            rect.setAttribute('rx', '2');
            svg.appendChild(rect);
            appendPath(doc, svg, 'M12 9v6');
            appendPath(doc, svg, 'M9 12h6');
            break;
        }
    }
    return svg;
}
function createBugSvgIcon(doc, size = 16) {
    const svg = createSvgElement(doc, size);
    const body = doc.createElementNS(SVG_NS, 'rect');
    body.setAttribute('x', '7');
    body.setAttribute('y', '7');
    body.setAttribute('width', '10');
    body.setAttribute('height', '12');
    body.setAttribute('rx', '5');
    svg.appendChild(body);
    const lines = [
        ['9', '4', '10', '7'],
        ['15', '4', '14', '7'],
        ['4', '11', '7', '11'],
        ['17', '11', '20', '11'],
        ['4', '15', '7', '15'],
        ['17', '15', '20', '15'],
    ];
    for (const [x1, y1, x2, y2] of lines) {
        const line = doc.createElementNS(SVG_NS, 'line');
        line.setAttribute('x1', x1);
        line.setAttribute('y1', y1);
        line.setAttribute('x2', x2);
        line.setAttribute('y2', y2);
        svg.appendChild(line);
    }
    return svg;
}
function createCloseSvgIcon(doc, size = 16) {
    const svg = createSvgElement(doc, size);
    appendPath(doc, svg, 'M18 6 6 18');
    appendPath(doc, svg, 'm6 6 12 12');
    return svg;
}
function createSendSvgIcon(doc) {
    const svg = createSvgElement(doc, 15);
    appendPath(doc, svg, 'M22 2 11 13');
    appendPath(doc, svg, 'M22 2 15 22 11 13 2 9Z');
    return svg;
}
function createCheckSvgIcon(doc) {
    const svg = createSvgElement(doc, 17);
    const circle = doc.createElementNS(SVG_NS, 'circle');
    circle.setAttribute('cx', '12');
    circle.setAttribute('cy', '12');
    circle.setAttribute('r', '10');
    svg.appendChild(circle);
    appendPath(doc, svg, 'm9 12 2 2 4-4');
    return svg;
}
function createUploadImageSvgIcon(doc) {
    const svg = createSvgElement(doc, 18);
    const rect = doc.createElementNS(SVG_NS, 'rect');
    rect.setAttribute('x', '3');
    rect.setAttribute('y', '4');
    rect.setAttribute('width', '18');
    rect.setAttribute('height', '16');
    rect.setAttribute('rx', '2');
    svg.appendChild(rect);
    const circle = doc.createElementNS(SVG_NS, 'circle');
    circle.setAttribute('cx', '8.5');
    circle.setAttribute('cy', '9');
    circle.setAttribute('r', '1.5');
    svg.appendChild(circle);
    appendPath(doc, svg, 'm21 15-5-5L5 20');
    return svg;
}
function createModeSvgIcon(doc, mode) {
    const svg = createSvgElement(doc, 14);
    if (mode === WidgetCaptureMode.FullViewport) {
        const rect = doc.createElementNS(SVG_NS, 'rect');
        rect.setAttribute('x', '3');
        rect.setAttribute('y', '4');
        rect.setAttribute('width', '18');
        rect.setAttribute('height', '16');
        rect.setAttribute('rx', '2');
        svg.appendChild(rect);
        appendPath(doc, svg, 'M3 9h18');
    }
    else if (mode === WidgetCaptureMode.PickObject) {
        appendPath(doc, svg, 'm4 4 7 16 2.5-6.5L20 11Z');
        appendPath(doc, svg, 'm13.5 13.5 5 5');
    }
    else {
        const rect = doc.createElementNS(SVG_NS, 'rect');
        rect.setAttribute('x', '4');
        rect.setAttribute('y', '4');
        rect.setAttribute('width', '16');
        rect.setAttribute('height', '16');
        rect.setAttribute('rx', '2');
        rect.setAttribute('stroke-dasharray', '3 3');
        svg.appendChild(rect);
        appendPath(doc, svg, 'M9 12h6');
        appendPath(doc, svg, 'M12 9v6');
    }
    return svg;
}
export function getCaptureModeSpecs(profile) {
    const touch = profile?.touchFriendly === true;
    if (!profile) {
        return [
            {
                mode: WidgetCaptureMode.FullViewport,
                label: 'Full Page',
                ariaLabel: 'Capture the full visible page',
                visible: true,
            },
            {
                mode: WidgetCaptureMode.PickObject,
                label: 'Pick Element',
                ariaLabel: 'Pick a single DOM element',
                visible: true,
            },
            {
                mode: WidgetCaptureMode.GroupMarquee,
                label: 'Select Region',
                ariaLabel: 'Select a region of multiple elements',
                visible: true,
            },
        ];
    }
    switch (profile.paradigm) {
        case AppParadigm.WebCanvas3dWasm:
            return [
                {
                    mode: WidgetCaptureMode.FullViewport,
                    label: 'Full Frame',
                    ariaLabel: 'Capture the full 3D canvas and HUD frame',
                    visible: true,
                },
                {
                    mode: WidgetCaptureMode.PickObject,
                    label: touch ? 'Tap 3D / HUD' : 'Pick 3D / HUD',
                    ariaLabel: 'Pick a 3D scene object or HUD element',
                    visible: true,
                },
                {
                    mode: WidgetCaptureMode.GroupMarquee,
                    label: touch ? 'Drag Box' : 'Box Select',
                    ariaLabel: 'Drag a box across multiple 3D objects or HUD controls',
                    visible: true,
                },
            ];
        case AppParadigm.WebHybridDataApp:
            return [
                {
                    mode: WidgetCaptureMode.FullViewport,
                    label: 'Full View',
                    ariaLabel: 'Capture the full view including UI and canvases',
                    visible: true,
                },
                {
                    mode: WidgetCaptureMode.PickObject,
                    label: touch ? 'Tap UI / Chart' : 'Pick UI / Chart',
                    ariaLabel: 'Pick a DOM element or 2D chart canvas',
                    visible: true,
                },
                {
                    mode: WidgetCaptureMode.GroupMarquee,
                    label: touch ? 'Drag Region' : 'Group Region',
                    ariaLabel: 'Group multiple UI elements and charts in a region',
                    visible: true,
                },
            ];
        case AppParadigm.NativeWindowsEgui:
            return [
                {
                    mode: WidgetCaptureMode.FullViewport,
                    label: 'Full Window',
                    ariaLabel: 'Capture the full native window',
                    visible: true,
                },
                {
                    mode: WidgetCaptureMode.PickObject,
                    label: 'Pick Element',
                    ariaLabel: 'Pick an element (unavailable on native window)',
                    visible: false,
                },
                {
                    mode: WidgetCaptureMode.GroupMarquee,
                    label: 'Select Region',
                    ariaLabel: 'Select region (unavailable on native window)',
                    visible: false,
                },
            ];
        case AppParadigm.NativeAndroidEgui:
            return [
                {
                    mode: WidgetCaptureMode.FullViewport,
                    label: 'Full Screen',
                    ariaLabel: 'Capture the full Android screen',
                    visible: true,
                },
                {
                    mode: WidgetCaptureMode.PickObject,
                    label: 'Tap Element',
                    ariaLabel: 'Tap an element (unavailable on Android native)',
                    visible: false,
                },
                {
                    mode: WidgetCaptureMode.GroupMarquee,
                    label: 'Drag Region',
                    ariaLabel: 'Drag region (unavailable on Android native)',
                    visible: false,
                },
            ];
        case AppParadigm.WebDom:
        case AppParadigm.Generic:
        default: {
            const hasDomOrCanvas = profile.capabilities.includes(AppCapability.DomInspection) ||
                profile.capabilities.includes(AppCapability.WebGl) ||
                profile.capabilities.includes(AppCapability.WebGpu) ||
                profile.capabilities.includes(AppCapability.Canvas2d);
            return [
                {
                    mode: WidgetCaptureMode.FullViewport,
                    label: 'Full Page',
                    ariaLabel: 'Capture the full visible page',
                    visible: true,
                },
                {
                    mode: WidgetCaptureMode.PickObject,
                    label: touch ? 'Tap Element' : 'Pick Element',
                    ariaLabel: 'Pick a single DOM element with computed CSS',
                    visible: hasDomOrCanvas,
                },
                {
                    mode: WidgetCaptureMode.GroupMarquee,
                    label: touch ? 'Drag Area' : 'Select Region',
                    ariaLabel: 'Drag across multiple DOM elements to group them',
                    visible: hasDomOrCanvas,
                },
            ];
        }
    }
}
function getModeHintForProfile(mode, profile) {
    const hasWebGl = profile?.capabilities.includes(AppCapability.WebGl) ||
        profile?.capabilities.includes(AppCapability.WebGpu);
    const hasCanvas2d = profile?.capabilities.includes(AppCapability.Canvas2d);
    const hasWasm = profile?.capabilities.includes(AppCapability.WasmRuntime);
    if (mode === WidgetCaptureMode.FullViewport) {
        const parts = ['full-frame screenshot'];
        if (profile?.capabilities.includes(AppCapability.ConsoleLogs) !== false) {
            parts.push('app logs');
        }
        if (profile?.capabilities.includes(AppCapability.NetworkLogs) !== false) {
            parts.push('network spans');
        }
        if (hasWasm) {
            parts.push('WASM diagnostics');
        }
        return `Automatically attaches ${parts.join(', ')} — visible in the dashboard.`;
    }
    if (mode === WidgetCaptureMode.PickObject) {
        if (hasWebGl) {
            return 'Click any HUD DOM element (with computed CSS) or 3D WebGL/WebGPU scene object.';
        }
        if (hasCanvas2d) {
            return 'Click any DOM element (with computed CSS) or 2D chart canvas to capture its metadata.';
        }
        return 'Click any UI element to capture its DOM selector, attributes, and computed CSS.';
    }
    if (hasWebGl) {
        return 'Drag a selection box across multiple DOM controls or 3D scene objects to group them.';
    }
    return 'Drag a selection box across multiple UI elements to capture them together with CSS.';
}
async function readFileBytes(file) {
    if (typeof file.arrayBuffer === 'function') {
        return new Uint8Array(await file.arrayBuffer());
    }
    return new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => {
            if (reader.result instanceof ArrayBuffer) {
                resolve(new Uint8Array(reader.result));
            }
            else {
                reject(new Error('Failed to read file bytes'));
            }
        };
        reader.onerror = () => {
            reject(reader.error ?? new Error('FileReader error'));
        };
        reader.readAsArrayBuffer(file);
    });
}
function getSubtitleForProfile(profile) {
    if (!profile) {
        return 'Auto-captures screenshot, logs & diagnostics';
    }
    switch (profile.paradigm) {
        case AppParadigm.WebCanvas3dWasm:
            return 'Auto-captures 3D frame, WebGL/WebGPU, CSS & WASM';
        case AppParadigm.WebHybridDataApp:
            return profile.capabilities.includes(AppCapability.WasmRuntime)
                ? 'Auto-captures view, DOM + CSS, Canvas & WASM'
                : 'Auto-captures view, DOM + CSS & 2D Canvas';
        case AppParadigm.NativeWindowsEgui:
            return 'Auto-captures window, logs & crash diagnostics';
        case AppParadigm.NativeAndroidEgui:
            return 'Auto-captures screen, logcat & diagnostics';
        case AppParadigm.WebDom:
        default:
            return 'Auto-captures page, DOM + CSS & network logs';
    }
}
function getCapabilityChips(profile) {
    if (!profile) {
        return [];
    }
    const chips = [];
    if (profile.capabilities.includes(AppCapability.DomInspection)) {
        chips.push(profile.capabilities.includes(AppCapability.ComputedCss) ? 'DOM + CSS' : 'DOM');
    }
    if (profile.capabilities.includes(AppCapability.WebGpu)) {
        chips.push('WebGPU');
    }
    else if (profile.capabilities.includes(AppCapability.WebGl)) {
        chips.push('WebGL 3D');
    }
    if (profile.capabilities.includes(AppCapability.Canvas2d)) {
        chips.push('2D Canvas');
    }
    if (profile.capabilities.includes(AppCapability.WasmRuntime)) {
        chips.push('WASM');
    }
    if (profile.touchFriendly) {
        chips.push('Touch UI');
    }
    return chips;
}
function formatByteSize(bytes) {
    if (bytes < 1024) {
        return `${bytes} B`;
    }
    if (bytes < 1024 * 1024) {
        return `${(bytes / 1024).toFixed(1)} KB`;
    }
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}
function parseHotkey(raw) {
    const parts = raw
        .split('+')
        .map((part) => part.trim().toLowerCase())
        .filter((part) => part.length > 0);
    const key = parts[parts.length - 1] ?? 'b';
    return {
        ctrl: parts.includes('ctrl') || parts.includes('control'),
        shift: parts.includes('shift'),
        alt: parts.includes('alt'),
        meta: parts.includes('meta') || parts.includes('cmd') || parts.includes('command'),
        key,
    };
}
function matchesHotkey(event, hotkey) {
    return (event.ctrlKey === hotkey.ctrl &&
        event.shiftKey === hotkey.shift &&
        event.altKey === hotkey.alt &&
        event.metaKey === hotkey.meta &&
        event.key.toLowerCase() === hotkey.key);
}
const WIDGET_STYLES = `
:host {
  all: initial;
  font-family: 'Inter', ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
  font-size: 1rem;
  line-height: 1.45;
  color-scheme: light dark;
  --bs-bg: #ffffff;
  --bs-bg-elevated: #f8fafc;
  --bs-surface: #f1f5f9;
  --bs-surface-hover: #e2e8f0;
  --bs-border: #e2e8f0;
  --bs-border-strong: #cbd5e1;
  --bs-text: #0f172a;
  --bs-text-secondary: #334155;
  --bs-muted: #64748b;
  --bs-accent: #0f766e;
  --bs-accent-hover: #115e59;
  --bs-accent-soft: rgba(15, 118, 110, 0.1);
  --bs-accent-border: rgba(15, 118, 110, 0.35);
  --bs-accent-text: #ffffff;
  --bs-ring: rgba(15, 118, 110, 0.28);
  --bs-danger: #dc2626;
  --bs-danger-bg: rgba(220, 38, 38, 0.08);
  --bs-danger-border: rgba(220, 38, 38, 0.32);
  --bs-success: #047857;
  --bs-success-bg: rgba(4, 120, 87, 0.09);
  --bs-success-border: rgba(4, 120, 87, 0.36);
  --bs-shadow-panel: -16px 0 48px rgba(15, 23, 42, 0.16);
  --bs-shadow-trigger: -4px 8px 24px rgba(15, 23, 42, 0.14);
  --bs-shadow-toast: 0 14px 36px rgba(15, 23, 42, 0.22);
  --bs-backdrop: rgba(15, 23, 42, 0.38);
  --bs-trigger-bg: rgba(255, 255, 255, 0.94);
  --bs-header-bg: rgba(255, 255, 255, 0.96);
  --bs-footer-bg: rgba(248, 250, 252, 0.96);
}

:host([data-theme="dark"]) {
  --bs-bg: #0b0f19;
  --bs-bg-elevated: #111827;
  --bs-surface: #162033;
  --bs-surface-hover: #1e293b;
  --bs-border: rgba(148, 163, 184, 0.18);
  --bs-border-strong: rgba(148, 163, 184, 0.32);
  --bs-text: #f8fafc;
  --bs-text-secondary: #cbd5e1;
  --bs-muted: #94a3b8;
  --bs-accent: #14b8a6;
  --bs-accent-hover: #2dd4bf;
  --bs-accent-soft: rgba(20, 184, 166, 0.15);
  --bs-accent-border: rgba(45, 212, 191, 0.42);
  --bs-accent-text: #042f2e;
  --bs-ring: rgba(20, 184, 166, 0.35);
  --bs-danger: #f87171;
  --bs-danger-bg: rgba(248, 113, 113, 0.14);
  --bs-danger-border: rgba(248, 113, 113, 0.36);
  --bs-success: #34d399;
  --bs-success-bg: rgba(52, 211, 153, 0.14);
  --bs-success-border: rgba(52, 211, 153, 0.36);
  --bs-shadow-panel: -18px 0 56px rgba(2, 6, 23, 0.62);
  --bs-shadow-trigger: -6px 10px 28px rgba(2, 6, 23, 0.5);
  --bs-shadow-toast: 0 18px 44px rgba(2, 6, 23, 0.68);
  --bs-backdrop: rgba(2, 6, 23, 0.52);
  --bs-trigger-bg: rgba(15, 23, 42, 0.92);
  --bs-header-bg: rgba(11, 15, 25, 0.96);
  --bs-footer-bg: rgba(15, 23, 42, 0.96);
}

@media (prefers-color-scheme: dark) {
  :host([data-theme="auto"]) {
    --bs-bg: #0b0f19;
    --bs-bg-elevated: #111827;
    --bs-surface: #162033;
    --bs-surface-hover: #1e293b;
    --bs-border: rgba(148, 163, 184, 0.18);
    --bs-border-strong: rgba(148, 163, 184, 0.32);
    --bs-text: #f8fafc;
    --bs-text-secondary: #cbd5e1;
    --bs-muted: #94a3b8;
    --bs-accent: #14b8a6;
    --bs-accent-hover: #2dd4bf;
    --bs-accent-soft: rgba(20, 184, 166, 0.15);
    --bs-accent-border: rgba(45, 212, 191, 0.42);
    --bs-accent-text: #042f2e;
    --bs-ring: rgba(20, 184, 166, 0.35);
    --bs-danger: #f87171;
    --bs-danger-bg: rgba(248, 113, 113, 0.14);
    --bs-danger-border: rgba(248, 113, 113, 0.36);
    --bs-success: #34d399;
    --bs-success-bg: rgba(52, 211, 153, 0.14);
    --bs-success-border: rgba(52, 211, 153, 0.36);
    --bs-shadow-panel: -18px 0 56px rgba(2, 6, 23, 0.62);
    --bs-shadow-trigger: -6px 10px 28px rgba(2, 6, 23, 0.5);
    --bs-shadow-toast: 0 18px 44px rgba(2, 6, 23, 0.68);
    --bs-backdrop: rgba(2, 6, 23, 0.52);
    --bs-trigger-bg: rgba(15, 23, 42, 0.92);
    --bs-header-bg: rgba(11, 15, 25, 0.96);
    --bs-footer-bg: rgba(15, 23, 42, 0.96);
  }
}

*, *::before, *::after {
  box-sizing: border-box;
}

.bs-sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
  border: 0;
}

/* Right-Docked Edge Trigger Handle */
.bs-trigger {
  position: fixed;
  z-index: 2147483645;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 0.5rem;
  min-block-size: 2.5rem;
  min-inline-size: 2.5rem;
  padding: 0.5rem max(0.875rem, env(safe-area-inset-right, 0px)) 0.5rem 0.625rem;
  border: 1px solid var(--bs-accent-border);
  border-inline-end: none;
  border-radius: 0.75rem 0 0 0.75rem;
  background: var(--bs-trigger-bg);
  backdrop-filter: blur(12px);
  color: var(--bs-text);
  font-family: inherit;
  font-size: 0.8125rem;
  font-weight: 600;
  letter-spacing: -0.01em;
  cursor: pointer;
  box-shadow: var(--bs-shadow-trigger);
  right: 0;
  bottom: max(1.25rem, env(safe-area-inset-bottom, 0px));
}

.bs-trigger-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 1.5rem;
  height: 1.5rem;
  border-radius: 0.4375rem;
  background: linear-gradient(135deg, var(--bs-accent), #3b82f6);
  color: #ffffff;
  flex-shrink: 0;
}

.bs-trigger[data-corner="bottom_right"] { right: 0; bottom: max(1.25rem, env(safe-area-inset-bottom, 0px)); left: auto; top: auto; }
.bs-trigger[data-corner="top_right"] { right: 0; top: max(1.25rem, env(safe-area-inset-top, 0px)); left: auto; bottom: auto; }
.bs-trigger[data-corner="bottom_left"] {
  left: 0;
  bottom: max(1.25rem, env(safe-area-inset-bottom, 0px));
  right: auto;
  top: auto;
  border-inline-end: 1px solid var(--bs-accent-border);
  border-inline-start: none;
  border-radius: 0 0.75rem 0.75rem 0;
  padding: 0.5rem 0.625rem 0.5rem max(0.875rem, env(safe-area-inset-left, 0px));
}
.bs-trigger[data-corner="top_left"] {
  left: 0;
  top: max(1.25rem, env(safe-area-inset-top, 0px));
  right: auto;
  bottom: auto;
  border-inline-end: 1px solid var(--bs-accent-border);
  border-inline-start: none;
  border-radius: 0 0.75rem 0.75rem 0;
  padding: 0.5rem 0.625rem 0.5rem max(0.875rem, env(safe-area-inset-left, 0px));
}

@media (max-width: 30em) {
  .bs-trigger {
    padding: 0.45rem max(0.65rem, env(safe-area-inset-right, 0px)) 0.45rem 0.5rem;
    gap: 0.4rem;
    font-size: 0.75rem;
  }
  .bs-trigger[data-corner="bottom_left"],
  .bs-trigger[data-corner="top_left"] {
    padding: 0.45rem 0.5rem 0.45rem max(0.65rem, env(safe-area-inset-left, 0px));
  }
}

@media (max-width: 23em) {
  .bs-trigger {
    min-inline-size: 2.75rem;
    min-block-size: 2.75rem;
    padding-inline: 0.55rem;
    gap: 0;
  }
  .bs-trigger-label {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
    border: 0;
  }
}

.bs-trigger:hover {
  border-color: var(--bs-accent);
  background: var(--bs-bg-elevated);
}

@media (prefers-reduced-motion: no-preference) {
  .bs-trigger {
    transition: transform 0.18s cubic-bezier(0.16, 1, 0.3, 1), border-color 0.15s ease, background-color 0.15s ease;
  }
  .bs-trigger[data-corner="bottom_right"]:hover,
  .bs-trigger[data-corner="top_right"]:hover {
    transform: translateX(-3px);
  }
  .bs-trigger[data-corner="bottom_left"]:hover,
  .bs-trigger[data-corner="top_left"]:hover {
    transform: translateX(3px);
  }
}

.bs-trigger:focus-visible,
.bs-btn:focus-visible,
.bs-type-btn:focus-visible,
.bs-mode-btn:focus-visible,
.bs-close-btn:focus-visible,
.bs-dropzone-btn:focus-visible,
.bs-chip-remove:focus-visible,
.bs-input:focus-visible,
.bs-textarea:focus-visible,
.bs-toast-link:focus-visible,
.bs-toast-close:focus-visible {
  outline: 2px solid var(--bs-accent);
  outline-offset: 2px;
}

/* Responsive Panel (<dialog>): Right-Docked Sidepanel on Tablet/Desktop, Bottom Sheet on Mobile */
.bs-sheet-handle {
  display: none;
  width: 2.5rem;
  height: 0.25rem;
  border-radius: 999px;
  background: var(--bs-border-strong);
  margin: 0.5rem auto 0;
  flex-shrink: 0;
}

dialog.bs-dialog {
  container: bs-panel / inline-size;
  position: fixed;
  inset-block: 0;
  inset-inline-start: auto;
  inset-inline-end: 0;
  margin: 0;
  margin-inline-start: auto;
  inline-size: clamp(22rem, 34dvw, 31rem);
  max-inline-size: 100dvw;
  block-size: 100dvh;
  max-block-size: 100dvh;
  padding: 0;
  border: none;
  border-inline-start: 1px solid var(--bs-border);
  border-radius: 0;
  background: var(--bs-bg);
  color: var(--bs-text);
  box-shadow: var(--bs-shadow-panel);
  overflow: hidden;
  opacity: 0;
  transition-property: opacity, transform, display, overlay;
  transition-duration: 0.24s;
  transition-timing-function: cubic-bezier(0.16, 1, 0.3, 1);
  transition-behavior: allow-discrete;
}

@media (prefers-reduced-motion: no-preference) {
  dialog.bs-dialog {
    transform: translateX(100%);
  }
}

dialog.bs-dialog[open] {
  display: flex;
  flex-direction: column;
  opacity: 1;
}

@starting-style {
  dialog.bs-dialog[open] {
    opacity: 0;
  }
}

@media (prefers-reduced-motion: no-preference) {
  dialog.bs-dialog[open] {
    transform: translateX(0);
  }
  @starting-style {
    dialog.bs-dialog[open] {
      transform: translateX(100%);
    }
  }
}

/* Mobile Portrait Bottom Sheet (< 640px) */
@media (max-width: 39.99em) {
  .bs-sheet-handle {
    display: block;
  }

  dialog.bs-dialog {
    inset-inline: 0;
    inset-block-start: auto;
    inset-block-end: 0;
    margin: 0;
    inline-size: 100dvw;
    max-inline-size: 100dvw;
    block-size: min(92dvh, 100dvh);
    max-block-size: 100dvh;
    border-inline-start: none;
    border-block-start: 1px solid var(--bs-border);
    border-radius: 1rem 1rem 0 0;
    box-shadow: 0 -16px 48px rgba(2, 6, 23, 0.42);
  }

  @media (prefers-reduced-motion: no-preference) {
    dialog.bs-dialog {
      transform: translateY(100%);
    }
    dialog.bs-dialog[open] {
      transform: translateY(0);
    }
    @starting-style {
      dialog.bs-dialog[open] {
        transform: translateY(100%);
      }
    }
  }
}

/* Ultra-compact phones & short screens: maximize usable height */
@media (max-width: 23em), (max-height: 35em) {
  .bs-sheet-handle {
    display: none;
  }

  dialog.bs-dialog {
    block-size: 100dvh;
    border-radius: 0;
    border-block-start: none;
  }
}

@media (max-height: 32.5em) and (min-width: 40em) {
  dialog.bs-dialog {
    inline-size: min(36rem, 100dvw);
  }
}

dialog.bs-dialog:modal {
  overscroll-behavior: contain;
}

dialog.bs-dialog::backdrop {
  background-color: transparent;
  backdrop-filter: blur(0px);
  overflow: hidden;
  overscroll-behavior: contain;
  transition-property: background-color, backdrop-filter, display, overlay;
  transition-duration: 0.24s;
  transition-timing-function: ease-out;
  transition-behavior: allow-discrete;
}

dialog.bs-dialog[open]::backdrop {
  background-color: var(--bs-backdrop);
  backdrop-filter: blur(3px);
}

@starting-style {
  dialog.bs-dialog[open]::backdrop {
    background-color: transparent;
    backdrop-filter: blur(0px);
  }
}

@media (prefers-reduced-motion: reduce) {
  dialog.bs-dialog,
  dialog.bs-dialog::backdrop {
    transition-duration: 0.1s;
  }
}

/* Header */
.bs-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
  padding: max(0.75rem, env(safe-area-inset-top, 0px)) max(1.25rem, env(safe-area-inset-right, 0px))
    0.75rem max(1.25rem, env(safe-area-inset-left, 0px));
  border-bottom: 1px solid var(--bs-border);
  background: var(--bs-header-bg);
  flex-shrink: 0;
}

.bs-brand {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  min-width: 0;
}

.bs-brand-mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 2.125rem;
  height: 2.125rem;
  border-radius: 0.625rem;
  background: linear-gradient(135deg, var(--bs-accent), #3b82f6);
  color: #ffffff;
  flex-shrink: 0;
  box-shadow: 0 4px 12px rgba(20, 184, 166, 0.28);
}

.bs-title {
  margin: 0;
  font-size: clamp(0.95rem, 0.9rem + 0.35vw, 1.05rem);
  font-weight: 700;
  letter-spacing: -0.02em;
  line-height: 1.2;
  text-wrap: balance;
  overflow-wrap: break-word;
}

.bs-subtitle {
  margin: 0.125rem 0 0;
  font-size: 0.75rem;
  color: var(--bs-muted);
  line-height: 1.3;
  text-wrap: pretty;
  overflow-wrap: break-word;
}

.bs-close-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 2rem;
  min-height: 2rem;
  border: 1px solid var(--bs-border);
  border-radius: 0.5rem;
  background: var(--bs-bg-elevated);
  color: var(--bs-text-secondary);
  cursor: pointer;
  flex-shrink: 0;
  transition: background-color 0.14s ease, border-color 0.14s ease, color 0.14s ease;
}

.bs-close-btn:hover {
  background: var(--bs-surface-hover);
  border-color: var(--bs-border-strong);
  color: var(--bs-text);
}

/* Form & Scrollable Body */
.bs-form {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-height: 0;
  margin: 0;
}

.bs-body {
  flex: 1;
  overflow-y: auto;
  overscroll-behavior: contain;
  scroll-padding-block: 1rem;
  scrollbar-width: thin;
  padding: 1rem max(1.25rem, env(safe-area-inset-right, 0px)) 1rem
    max(1.25rem, env(safe-area-inset-left, 0px));
  display: flex;
  flex-direction: column;
  gap: 1rem;
}

.bs-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.bs-section-label {
  font-size: 11px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--bs-muted);
}

/* Detected Host App Profile Strip */
.bs-profile-strip {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  padding: 8px 10px;
  border: 1px solid var(--bs-border);
  border-radius: 10px;
  background: var(--bs-bg-elevated);
}

.bs-profile-label {
  font-size: 11px;
  font-weight: 700;
  color: var(--bs-text);
  margin-inline-end: auto;
}

.bs-profile-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.bs-cap-chip {
  display: inline-flex;
  align-items: center;
  padding: 2px 7px;
  border-radius: 999px;
  border: 1px solid var(--bs-accent-border);
  background: var(--bs-accent-soft);
  color: var(--bs-accent);
  font-size: 10.5px;
  font-weight: 700;
  white-space: nowrap;
}

/* Report Type Segmented Toggle (Bug | Feature) */
.bs-type-toggle {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 3px;
  padding: 3px;
  border: 1px solid var(--bs-border-strong);
  border-radius: 9px;
  background: var(--bs-bg-elevated);
}

.bs-type-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  min-height: 30px;
  padding: 4px 10px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--bs-text-secondary);
  font-family: inherit;
  font-size: 12px;
  font-weight: 700;
  cursor: pointer;
  transition: background-color 0.14s ease, color 0.14s ease, border-color 0.14s ease;
}

.bs-type-btn:hover {
  color: var(--bs-text);
  background: var(--bs-surface);
}

.bs-type-btn[aria-checked="true"][data-type="bug"] {
  background: var(--bs-danger-bg);
  border-color: var(--bs-danger-border);
  color: var(--bs-danger);
}

.bs-type-btn[aria-checked="true"][data-type="feature"] {
  background: var(--bs-accent-soft);
  border-color: var(--bs-accent-border);
  color: var(--bs-accent);
}

/* Compact Project-Type-Aware Capture Pickers (kept slim so P*, Title & Description dominate) */
.bs-picker-row {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.bs-modes {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  padding: 3px;
  border: 1px solid var(--bs-border);
  border-radius: 8px;
  background: var(--bs-bg-elevated);
}

.bs-mode-btn {
  flex: 1 1 auto;
  display: inline-flex;
  flex-direction: row;
  align-items: center;
  justify-content: center;
  gap: 4px;
  min-height: 28px;
  padding: 4px 8px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--bs-text-secondary);
  font-family: inherit;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition: background-color 0.14s ease, color 0.14s ease, border-color 0.14s ease;
}

.bs-mode-btn[hidden] {
  display: none;
}

.bs-mode-btn:hover {
  color: var(--bs-text);
  background: var(--bs-surface);
}

.bs-mode-btn[aria-pressed="true"] {
  background: var(--bs-accent-soft);
  color: var(--bs-accent);
  border-color: var(--bs-accent-border);
}

.bs-mode-hint {
  margin: 0;
  font-size: 0.7rem;
  color: var(--bs-muted);
  line-height: 1.35;
  text-wrap: pretty;
  overflow-wrap: break-word;
}

/* Auto-Captured Telemetry Summary Badges */
.bs-badges {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}

.bs-badge {
  flex: 0 1 auto;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 3px 7px;
  border-radius: 999px;
  border: 1px solid var(--bs-border);
  background: var(--bs-bg-elevated);
  color: var(--bs-text-secondary);
  font-size: 10.5px;
  font-weight: 600;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

.bs-badge[hidden] {
  display: none;
}

.bs-badge[data-active="true"] {
  background: var(--bs-accent-soft);
  border-color: var(--bs-accent-border);
  color: var(--bs-accent);
}

.bs-badge[data-badge="feature_scope"] {
  background: var(--bs-accent-soft);
  border-color: var(--bs-accent-border);
  color: var(--bs-accent);
}

/* Form Inputs */
.bs-fields {
  display: flex;
  flex-direction: column;
  gap: 13px;
}

.bs-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.bs-label {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--bs-text-secondary);
}

.bs-input,
.bs-textarea {
  width: 100%;
  padding: 9px 12px;
  border: 1px solid var(--bs-border-strong);
  border-radius: 9px;
  background: var(--bs-bg-elevated);
  color: var(--bs-text);
  font: inherit;
  font-size: 13.5px;
  line-height: 1.4;
  transition: border-color 0.14s ease, box-shadow 0.14s ease, background-color 0.14s ease;
}

.bs-input::placeholder,
.bs-textarea::placeholder {
  color: var(--bs-muted);
}

.bs-input:focus,
.bs-textarea:focus {
  border-color: var(--bs-accent);
}

.bs-textarea {
  min-height: 112px;
  resize: vertical;
}

#bs-title-input {
  font-size: 14px;
  font-weight: 500;
  padding: 10px 12px;
}

/* Bold, WCAG-AA/AAA-Verified P1–P5 Priority Radiogroup (above Title) */
.bs-priority-group {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  gap: 6px;
}

.bs-priority-btn {
  display: inline-flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
  padding: 8px 4px;
  border: 2px solid var(--bs-border-strong);
  border-radius: 10px;
  font-family: inherit;
  font-size: 11px;
  font-weight: 700;
  cursor: pointer;
  line-height: 1.15;
  transition: transform 0.12s ease, box-shadow 0.14s ease, background-color 0.14s ease, border-color 0.14s ease, color 0.14s ease;
}

.bs-priority-code {
  font-size: 12.5px;
  font-weight: 800;
  letter-spacing: -0.01em;
}

.bs-priority-name {
  font-size: 10px;
  font-weight: 700;
}

.bs-priority-btn:focus-visible {
  outline: 2px solid var(--bs-text);
  outline-offset: 2px;
}

/* Light Mode: vivid tinted unselected + bold saturated solid selected */
.bs-priority-btn[data-priority="p1"] { background: #fee2e2; border-color: #dc2626; color: #991b1b; }
.bs-priority-btn[data-priority="p2"] { background: #ffedd5; border-color: #ea580c; color: #9a3412; }
.bs-priority-btn[data-priority="p3"] { background: #fef3c7; border-color: #d97706; color: #78350f; }
.bs-priority-btn[data-priority="p4"] { background: #dbeafe; border-color: #2563eb; color: #1e40af; }
.bs-priority-btn[data-priority="p5"] { background: #e2e8f0; border-color: #475569; color: #1e293b; }

.bs-priority-btn[data-priority="p1"][aria-checked="true"] {
  background: #b91c1c;
  border-color: #7f1d1d;
  color: #ffffff;
  box-shadow: 0 3px 10px rgba(185, 28, 28, 0.36);
}
.bs-priority-btn[data-priority="p2"][aria-checked="true"] {
  background: #c2410c;
  border-color: #7c2d12;
  color: #ffffff;
  box-shadow: 0 3px 10px rgba(194, 65, 12, 0.36);
}
.bs-priority-btn[data-priority="p3"][aria-checked="true"] {
  background: #f59e0b;
  border-color: #b45309;
  color: #0f172a;
  box-shadow: 0 3px 10px rgba(217, 119, 6, 0.34);
}
.bs-priority-btn[data-priority="p4"][aria-checked="true"] {
  background: #1d4ed8;
  border-color: #1e3a8a;
  color: #ffffff;
  box-shadow: 0 3px 10px rgba(29, 78, 216, 0.34);
}
.bs-priority-btn[data-priority="p5"][aria-checked="true"] {
  background: #475569;
  border-color: #1e293b;
  color: #ffffff;
  box-shadow: 0 3px 10px rgba(71, 85, 105, 0.3);
}

.bs-priority-desc[data-priority="p1"] { background: #fee2e2; border-color: #dc2626; border-inline-start-width: 4px; color: #7f1d1d; }
.bs-priority-desc[data-priority="p2"] { background: #ffedd5; border-color: #ea580c; border-inline-start-width: 4px; color: #7c2d12; }
.bs-priority-desc[data-priority="p3"] { background: #fef3c7; border-color: #d97706; border-inline-start-width: 4px; color: #78350f; }
.bs-priority-desc[data-priority="p4"] { background: #dbeafe; border-color: #2563eb; border-inline-start-width: 4px; color: #1e3a8a; }
.bs-priority-desc[data-priority="p5"] { background: #e2e8f0; border-color: #475569; border-inline-start-width: 4px; color: #1e293b; }

/* Dark Mode: vivid tinted unselected + bold saturated solid selected */
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p1"] { background: #3b1219; border-color: #ef4444; color: #fca5a5; }
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p2"] { background: #3d1d0c; border-color: #f97316; color: #fdba74; }
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p3"] { background: #3b2c08; border-color: #eab308; color: #fde047; }
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p4"] { background: #10244d; border-color: #3b82f6; color: #93c5fd; }
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p5"] { background: #1e293b; border-color: #64748b; color: #cbd5e1; }

:host([data-theme="dark"]) .bs-priority-btn[data-priority="p1"][aria-checked="true"] {
  background: #dc2626;
  border-color: #fca5a5;
  color: #ffffff;
  box-shadow: 0 3px 12px rgba(220, 38, 38, 0.45);
}
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p2"][aria-checked="true"] {
  background: #f97316;
  border-color: #fed7aa;
  color: #090b10;
  box-shadow: 0 3px 12px rgba(249, 115, 22, 0.42);
}
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p3"][aria-checked="true"] {
  background: #eab308;
  border-color: #fef08a;
  color: #090b10;
  box-shadow: 0 3px 12px rgba(234, 179, 8, 0.4);
}
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p4"][aria-checked="true"] {
  background: #2563eb;
  border-color: #93c5fd;
  color: #ffffff;
  box-shadow: 0 3px 12px rgba(37, 99, 235, 0.42);
}
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p5"][aria-checked="true"] {
  background: #64748b;
  border-color: #cbd5e1;
  color: #ffffff;
  box-shadow: 0 3px 10px rgba(100, 116, 139, 0.35);
}

:host([data-theme="dark"]) .bs-priority-desc[data-priority="p1"] { background: #3b1219; border-color: #ef4444; color: #fecaca; }
:host([data-theme="dark"]) .bs-priority-desc[data-priority="p2"] { background: #3d1d0c; border-color: #f97316; color: #fed7aa; }
:host([data-theme="dark"]) .bs-priority-desc[data-priority="p3"] { background: #3b2c08; border-color: #eab308; color: #fef08a; }
:host([data-theme="dark"]) .bs-priority-desc[data-priority="p4"] { background: #10244d; border-color: #3b82f6; color: #bfdbfe; }
:host([data-theme="dark"]) .bs-priority-desc[data-priority="p5"] { background: #1e293b; border-color: #64748b; color: #e2e8f0; }

@media (prefers-color-scheme: dark) {
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p1"] { background: #3b1219; border-color: #ef4444; color: #fca5a5; }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p2"] { background: #3d1d0c; border-color: #f97316; color: #fdba74; }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p3"] { background: #3b2c08; border-color: #eab308; color: #fde047; }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p4"] { background: #10244d; border-color: #3b82f6; color: #93c5fd; }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p5"] { background: #1e293b; border-color: #64748b; color: #cbd5e1; }

  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p1"][aria-checked="true"] {
    background: #dc2626;
    border-color: #fca5a5;
    color: #ffffff;
    box-shadow: 0 3px 12px rgba(220, 38, 38, 0.45);
  }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p2"][aria-checked="true"] {
    background: #f97316;
    border-color: #fed7aa;
    color: #090b10;
    box-shadow: 0 3px 12px rgba(249, 115, 22, 0.42);
  }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p3"][aria-checked="true"] {
    background: #eab308;
    border-color: #fef08a;
    color: #090b10;
    box-shadow: 0 3px 12px rgba(234, 179, 8, 0.4);
  }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p4"][aria-checked="true"] {
    background: #2563eb;
    border-color: #93c5fd;
    color: #ffffff;
    box-shadow: 0 3px 12px rgba(37, 99, 235, 0.42);
  }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p5"][aria-checked="true"] {
    background: #64748b;
    border-color: #cbd5e1;
    color: #ffffff;
    box-shadow: 0 3px 10px rgba(100, 116, 139, 0.35);
  }

  :host([data-theme="auto"]) .bs-priority-desc[data-priority="p1"] { background: #3b1219; border-color: #ef4444; color: #fecaca; }
  :host([data-theme="auto"]) .bs-priority-desc[data-priority="p2"] { background: #3d1d0c; border-color: #f97316; color: #fed7aa; }
  :host([data-theme="auto"]) .bs-priority-desc[data-priority="p3"] { background: #3b2c08; border-color: #eab308; color: #fef08a; }
  :host([data-theme="auto"]) .bs-priority-desc[data-priority="p4"] { background: #10244d; border-color: #3b82f6; color: #bfdbfe; }
  :host([data-theme="auto"]) .bs-priority-desc[data-priority="p5"] { background: #1e293b; border-color: #64748b; color: #e2e8f0; }
}

.bs-priority-desc {
  display: flex;
  align-items: flex-start;
  gap: 0.5rem;
  padding: 0.5rem 0.625rem;
  border: 1.5px solid var(--bs-border-strong);
  border-radius: 0.5625rem;
  font-size: 0.75rem;
  font-weight: 500;
  line-height: 1.35;
  text-wrap: pretty;
  overflow-wrap: break-word;
}

.bs-priority-desc-icon {
  flex-shrink: 0;
  margin-top: 1px;
}

.bs-priority-desc strong {
  font-weight: 800;
}

@media (prefers-reduced-motion: no-preference) {
  .bs-priority-btn:hover {
    transform: translateY(-1px);
  }
}

@media (forced-colors: active) {
  .bs-priority-btn[aria-checked="true"] {
    outline: 3px solid Highlight;
    outline-offset: -3px;
  }
  .bs-priority-desc {
    border: 2px solid CanvasText;
  }
}

/* Compact Paste / Drag-and-Drop Bar + Unified Selected Objects & Attached Images List */
.bs-dropzone {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.bs-dropzone-btn {
  width: 100%;
  display: flex;
  flex-direction: row;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 30px;
  padding: 5px 10px;
  border: 1px dashed var(--bs-border-strong);
  border-radius: 8px;
  background: var(--bs-bg-elevated);
  color: var(--bs-text-secondary);
  font-family: inherit;
  font-size: 11.5px;
  font-weight: 600;
  text-align: center;
  cursor: pointer;
  transition: border-color 0.14s ease, background-color 0.14s ease, color 0.14s ease;
}

.bs-dropzone-btn:hover,
.bs-dropzone-btn[data-drag-active="true"] {
  border-color: var(--bs-accent);
  background: var(--bs-accent-soft);
  color: var(--bs-text);
}

.bs-dropzone-sub {
  font-size: 10.5px;
  font-weight: 500;
  color: var(--bs-muted);
}

.bs-file-input {
  display: none;
}

.bs-captured-items {
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.bs-captured-items[hidden] {
  display: none;
}

.bs-item-chip {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 5px 6px 5px 9px;
  border: 1px solid var(--bs-border-strong);
  border-radius: 8px;
  background: var(--bs-bg-elevated);
  color: var(--bs-text);
  font-size: 11.5px;
}

.bs-item-chip[data-kind="object"] {
  border-color: var(--bs-accent-border);
  background: var(--bs-accent-soft);
}

.bs-item-chip[data-kind="image"] {
  border-color: var(--bs-border-strong);
  background: var(--bs-surface);
}

.bs-item-kind-pill {
  font-size: 10px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  padding: 1px 5px;
  border-radius: 4px;
  background: var(--bs-bg);
  border: 1px solid var(--bs-border);
  color: var(--bs-text-secondary);
  flex-shrink: 0;
}

.bs-attachment-meta {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  flex: 1;
}

.bs-attachment-name {
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.bs-attachment-size {
  font-size: 10.5px;
  color: var(--bs-muted);
  white-space: nowrap;
  flex-shrink: 0;
}

.bs-chip-remove {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--bs-text-secondary);
  cursor: pointer;
  flex-shrink: 0;
}

.bs-chip-remove:hover {
  background: var(--bs-danger-bg);
  color: var(--bs-danger);
  border-color: var(--bs-danger-border);
}

.bs-attachment-error {
  margin: 0;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--bs-danger);
}

.bs-attachment-error:empty {
  display: none;
}

/* Status Banner */
.bs-status {
  padding: 10px 12px;
  border-radius: 9px;
  border: 1px solid var(--bs-border);
  background: var(--bs-bg-elevated);
  font-size: 12.5px;
  font-weight: 500;
  line-height: 1.4;
  word-break: break-word;
}

.bs-status:empty {
  display: none;
}

.bs-status[data-kind="error"] {
  color: var(--bs-danger);
  background: var(--bs-danger-bg);
  border-color: var(--bs-danger-border);
}

.bs-status[data-kind="success"] {
  color: var(--bs-success);
  background: var(--bs-success-bg);
  border-color: var(--bs-success-border);
}

.bs-status[data-kind="progress"] {
  color: var(--bs-muted);
}

/* Sticky Action Footer */
.bs-footer {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.625rem;
  padding: 0.75rem max(1.25rem, env(safe-area-inset-right, 0px))
    max(0.75rem, env(safe-area-inset-bottom, 0px)) max(1.25rem, env(safe-area-inset-left, 0px));
  border-top: 1px solid var(--bs-border);
  background: var(--bs-footer-bg);
  flex-shrink: 0;
}

.bs-footer-hint {
  font-size: 0.71875rem;
  color: var(--bs-muted);
}

.bs-footer-actions {
  display: inline-flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.5rem;
}

.bs-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 9px 14px;
  border-radius: 9px;
  border: 1px solid var(--bs-border-strong);
  background: var(--bs-bg-elevated);
  color: var(--bs-text);
  font-family: inherit;
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  transition: background-color 0.14s ease, border-color 0.14s ease;
}

.bs-btn:hover:not(:disabled) {
  background: var(--bs-surface-hover);
}

.bs-btn-primary {
  background: var(--bs-accent);
  border-color: var(--bs-accent);
  color: var(--bs-accent-text);
}

.bs-btn-primary:hover:not(:disabled) {
  background: var(--bs-accent-hover);
  border-color: var(--bs-accent-hover);
}

.bs-btn:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}

/* Bottom-Center Host Toast Notification (popover="manual" + fallback) */
.bs-toast-region {
  position: fixed;
  inset-inline: 0;
  bottom: max(1rem, env(safe-area-inset-bottom, 0px));
  z-index: 2147483646;
  display: flex;
  flex-direction: column;
  align-items: center;
  padding-inline: max(0.75rem, env(safe-area-inset-left, 0px))
    max(0.75rem, env(safe-area-inset-right, 0px));
  pointer-events: none;
}

.bs-toast {
  inset: auto;
  margin: 0;
  position: relative;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.625rem;
  inline-size: max-content;
  max-inline-size: min(
    35rem,
    calc(100dvw - 1.5rem - env(safe-area-inset-left, 0px) - env(safe-area-inset-right, 0px))
  );
  padding: 0.6875rem 0.875rem;
  border-radius: 0.75rem;
  border: 1.5px solid var(--bs-success-border);
  background: var(--bs-trigger-bg);
  backdrop-filter: blur(14px);
  color: var(--bs-text);
  font-size: 0.8125rem;
  font-weight: 600;
  line-height: 1.35;
  overflow-wrap: break-word;
  box-shadow: var(--bs-shadow-toast);
  pointer-events: auto;
  opacity: 0;
  transition-property: opacity, transform, display, overlay;
  transition-duration: 0.22s;
  transition-timing-function: cubic-bezier(0.16, 1, 0.3, 1);
  transition-behavior: allow-discrete;
}

.bs-toast[popover] {
  position: fixed;
  left: 50%;
  bottom: max(1rem, env(safe-area-inset-bottom, 0px));
  transform: translate(-50%, 10px);
}

.bs-toast:is(:popover-open, .bs-toast-visible) {
  display: flex;
  opacity: 1;
}

.bs-toast[popover]:is(:popover-open, .bs-toast-visible) {
  transform: translate(-50%, 0);
}

@starting-style {
  .bs-toast:is(:popover-open, .bs-toast-visible) {
    opacity: 0;
  }
  .bs-toast[popover]:is(:popover-open, .bs-toast-visible) {
    transform: translate(-50%, 10px);
  }
}

.bs-toast[hidden] {
  display: none;
}

@media (prefers-reduced-motion: reduce) {
  .bs-toast {
    transition-duration: 0.08s;
  }
  .bs-toast[popover],
  .bs-toast[popover]:is(:popover-open, .bs-toast-visible) {
    transform: translateX(-50%);
  }
}

.bs-toast-icon {
  color: var(--bs-success);
  display: inline-flex;
  align-items: center;
  flex-shrink: 0;
}

.bs-toast-text {
  font-variant-numeric: tabular-nums;
}

.bs-toast-actions {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  margin-inline-start: 2px;
}

.bs-toast-link {
  display: inline-flex;
  align-items: center;
  padding: 4px 10px;
  border-radius: 7px;
  border: 1px solid var(--bs-accent-border);
  background: var(--bs-accent-soft);
  color: var(--bs-accent);
  font-size: 12px;
  font-weight: 700;
  text-decoration: none;
  white-space: nowrap;
}

.bs-toast-link:hover {
  background: var(--bs-accent);
  border-color: var(--bs-accent);
  color: var(--bs-accent-text);
}

.bs-toast-close {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border: 1px solid var(--bs-border);
  border-radius: 7px;
  background: var(--bs-bg-elevated);
  color: var(--bs-text-secondary);
  cursor: pointer;
  flex-shrink: 0;
}

.bs-toast-close:hover {
  background: var(--bs-surface-hover);
  color: var(--bs-text);
}

@media (forced-colors: active) {
  .bs-toast {
    border: 2px solid CanvasText;
  }
}

@media (pointer: coarse) {
  .bs-trigger,
  .bs-close-btn,
  .bs-btn,
  .bs-type-btn,
  .bs-mode-btn,
  .bs-priority-btn,
  .bs-dropzone-btn,
  .bs-input,
  .bs-toast-link,
  .bs-toast-close {
    min-height: 44px;
  }
  .bs-close-btn,
  .bs-toast-close,
  .bs-chip-remove {
    min-width: 44px;
    min-height: 44px;
  }
}

/* Prevent iOS Safari auto-zoom on focus */
@media (pointer: coarse), (max-width: 40em) {
  .bs-input,
  .bs-textarea {
    font-size: max(1rem, 16px);
  }
}

/* Container-Driven Internal Adaptation (works at any viewport width & 200% zoom) */
@container bs-panel (inline-size < 24rem) {
  .bs-header,
  .bs-body,
  .bs-footer {
    padding-inline: max(0.875rem, env(safe-area-inset-left, 0px))
      max(0.875rem, env(safe-area-inset-right, 0px));
  }
  .bs-modes {
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 5.5rem), 1fr));
  }
  .bs-mode-btn {
    text-align: center;
    padding-inline: 0.25rem;
  }
  .bs-priority-name {
    display: none;
  }
  .bs-footer {
    justify-content: stretch;
  }
  .bs-footer-hint {
    display: none;
  }
  .bs-footer-actions {
    flex: 1 1 100%;
  }
  .bs-footer-actions .bs-btn {
    flex: 1 1 0;
  }
}

@container bs-panel (inline-size < 19.5rem) {
  .bs-priority-group {
    grid-template-columns: repeat(auto-fit, minmax(3.25rem, 1fr));
  }
}

@container bs-panel (inline-size >= 31rem) {
  .bs-dropzone-btn {
    flex-direction: row;
    text-align: start;
    gap: 0.75rem;
    padding: 0.75rem 1rem;
  }
}

/* Short Landscape Viewports (e.g. Pixel 8a landscape 915x412, iPhone landscape 667x375) */
@media (max-height: 32.5em) {
  .bs-header {
    padding-block: max(0.45rem, env(safe-area-inset-top, 0px)) 0.45rem;
  }
  .bs-subtitle {
    display: none;
  }
  .bs-brand-mark {
    width: 1.75rem;
    height: 1.75rem;
  }
  .bs-body {
    padding-block: 0.625rem;
    gap: 0.625rem;
  }
  .bs-fields {
    gap: 0.625rem;
  }
  .bs-textarea {
    min-height: 3.5rem;
  }
  .bs-dropzone-btn {
    padding: 0.5rem 0.75rem;
    flex-direction: row;
    gap: 0.5rem;
  }
  .bs-footer {
    padding-block: 0.45rem max(0.45rem, env(safe-area-inset-bottom, 0px));
  }
}

/* Mobile Toast Wrapping (<= 512px) */
@media (max-width: 32em) {
  .bs-toast {
    inline-size: calc(
      100dvw - 1.5rem - env(safe-area-inset-left, 0px) - env(safe-area-inset-right, 0px)
    );
    justify-content: space-between;
  }
  .bs-toast-text {
    flex: 1 1 auto;
    min-inline-size: 0;
  }
  .bs-toast-actions {
    flex: 1 1 auto;
    flex-wrap: wrap;
    margin-inline-start: 0;
  }
}
`;
const BaseHtmlElement = typeof HTMLElement !== 'undefined' ? HTMLElement : class {
};
export class BugSmasherWidgetElement extends BaseHtmlElement {
    shadow;
    client = null;
    ownsClient = false;
    onSubmitted;
    endpointUrl = '';
    dashboardUrlOverride;
    corner = WidgetCorner.BottomRight;
    theme = WidgetTheme.Auto;
    triggerLabel = 'Report Bug';
    parsedHotkey = parseHotkey('Ctrl+Shift+B');
    toastDurationMs = DEFAULT_TOAST_DURATION_MS;
    reportType = ReportType.Bug;
    captureMode = WidgetCaptureMode.FullViewport;
    selectedPriority = BugPriority.P3;
    hostProfile = null;
    captureTarget;
    capturedScreenshot;
    screenshotCapturePromise = null;
    attachedImages = [];
    submitting = false;
    dragDepth = 0;
    triggerBtn;
    triggerTextSpan;
    dialogEl;
    headingEl;
    subtitleEl;
    profileStripEl;
    profileSummaryEl;
    profileChipsEl;
    typeButtons = new Map();
    modeButtons = new Map();
    modeHint;
    objectsBadge;
    logsBadge;
    networkBadge;
    canvasBadge;
    wasmBadge;
    imagesBadge;
    featureScopeBadge;
    formEl;
    priorityButtons = new Map();
    priorityDescEl;
    titleInput;
    descriptionInput;
    dropzoneBtn;
    fileInput;
    capturedItemsEl;
    attachmentErrorEl;
    statusRegion;
    submitBtn;
    submitTextEl;
    toastRegionEl;
    toastEl;
    toastTextSpan;
    toastDetailLink;
    toastQueueLink;
    toastLiveRegionEl;
    toastTimer = null;
    toastRemainingMs = DEFAULT_TOAST_DURATION_MS;
    toastStartedAt = 0;
    toastHovered = false;
    toastFocused = false;
    lastFocusedBeforeToast = null;
    handleGlobalKeydown = (event) => {
        if (matchesHotkey(event, this.parsedHotkey)) {
            event.preventDefault();
            if (this.isDialogOpen()) {
                this.close();
            }
            else {
                void this.open();
            }
            return;
        }
        if (event.key === 'Escape' &&
            !event.isComposing &&
            !event.ctrlKey &&
            !event.metaKey &&
            !event.altKey &&
            !this.isDialogOpen() &&
            this.toastEl &&
            !this.toastEl.hidden) {
            this.clearToast(true);
        }
    };
    constructor() {
        super();
        this.shadow = this.attachShadow({ mode: 'open', delegatesFocus: true });
        this.buildDom();
    }
    connectedCallback() {
        this.setAttribute('data-bug-smasher-ignore', 'true');
        this.setAttribute('data-theme', this.theme);
        if (typeof window !== 'undefined') {
            window.addEventListener('keydown', this.handleGlobalKeydown);
        }
    }
    disconnectedCallback() {
        if (typeof window !== 'undefined') {
            window.removeEventListener('keydown', this.handleGlobalKeydown);
        }
        this.clearToast();
    }
    configure(config) {
        if (this.ownsClient && this.client) {
            this.client.destroy();
        }
        if (config.client) {
            this.client = config.client;
            this.ownsClient = false;
        }
        else {
            this.client = new BugSmasherClient(config);
            this.ownsClient = true;
        }
        this.endpointUrl = config.endpoint;
        this.dashboardUrlOverride = config.dashboardUrl?.trim().replace(/\/+$/, '') || undefined;
        this.corner = config.corner ?? WidgetCorner.BottomRight;
        this.theme = config.theme ?? WidgetTheme.Auto;
        this.triggerLabel = config.label ?? 'Report Bug';
        this.parsedHotkey = parseHotkey(config.hotkey ?? 'Ctrl+Shift+B');
        this.toastDurationMs = config.toastDurationMs ?? DEFAULT_TOAST_DURATION_MS;
        this.onSubmitted = config.onSubmitted;
        this.triggerBtn.setAttribute('data-corner', this.corner);
        this.triggerTextSpan.textContent = this.triggerLabel;
        this.setAttribute('data-theme', this.theme);
        this.refreshHostProfile();
        this.refreshBadges();
    }
    getHostAppProfile() {
        return this.hostProfile;
    }
    getPriority() {
        return this.selectedPriority;
    }
    getReportType() {
        return this.reportType;
    }
    setReportType(type) {
        this.reportType = type;
        const isFeature = type === ReportType.Feature;
        for (const [btnType, btn] of this.typeButtons.entries()) {
            const checked = btnType === type;
            btn.setAttribute('aria-checked', checked ? 'true' : 'false');
            btn.setAttribute('tabindex', checked ? '0' : '-1');
        }
        this.headingEl.textContent = isFeature ? 'Request a Feature' : 'Report a Bug';
        this.subtitleEl.textContent = isFeature
            ? 'Visual context & reference items only (no logs or crash dumps)'
            : getSubtitleForProfile(this.hostProfile);
        this.titleInput.placeholder = isFeature
            ? 'Summarize the feature or improvement'
            : 'Briefly summarize the issue';
        this.descriptionInput.placeholder = isFeature
            ? 'Why is this valuable? Describe desired behavior or workflow'
            : 'Steps to reproduce, expected vs actual behavior';
        this.submitTextEl.textContent = isFeature ? 'Submit Feature' : 'Submit Bug';
        // Update all priority button labels & aria-labels to match Bug vs Feature
        for (const prio of BUG_PRIORITY_ORDER) {
            const btn = this.priorityButtons.get(prio);
            if (!btn) {
                continue;
            }
            const meta = getPriorityMeta(prio, type);
            btn.setAttribute('aria-label', `${meta.code} ${meta.label}: ${meta.description}`);
            const nameSpan = btn.querySelector('.bs-priority-name');
            if (nameSpan) {
                nameSpan.textContent = meta.shortLabel;
            }
        }
        this.setPriority(this.selectedPriority);
        this.refreshBadges();
    }
    removeCapturedObject(objectId) {
        if (!this.captureTarget) {
            return;
        }
        const remaining = this.captureTarget.objects.filter((obj) => obj.id !== objectId);
        if (remaining.length === 0) {
            this.captureTarget = {
                kind: CaptureTargetKind.FullViewport,
                objects: [],
            };
            this.setCaptureMode(WidgetCaptureMode.FullViewport);
        }
        else {
            this.captureTarget = {
                ...this.captureTarget,
                objects: remaining,
            };
        }
        this.renderCapturedItems();
        this.refreshBadges();
    }
    setPriority(priority) {
        this.selectedPriority = priority;
        const meta = getPriorityMeta(priority, this.reportType);
        for (const [btnPriority, btn] of this.priorityButtons.entries()) {
            const checked = btnPriority === priority;
            btn.setAttribute('aria-checked', checked ? 'true' : 'false');
            btn.setAttribute('tabindex', checked ? '0' : '-1');
        }
        this.priorityDescEl.setAttribute('data-priority', priority);
        const doc = this.ownerDocument;
        this.priorityDescEl.replaceChildren();
        const icon = createPriorityShapeSvg(doc, meta.shape, 15);
        icon.classList.add('bs-priority-desc-icon');
        const textWrap = doc.createElement('span');
        const strong = doc.createElement('strong');
        strong.textContent = `${meta.code} · ${meta.label}: `;
        const desc = doc.createTextNode(meta.description);
        textWrap.append(strong, desc);
        this.priorityDescEl.append(icon, textWrap);
    }
    getAttachedImages() {
        return [...this.attachedImages];
    }
    getClient() {
        return this.client;
    }
    getCaptureMode() {
        return this.captureMode;
    }
    setTheme(theme) {
        this.theme = theme;
        this.setAttribute('data-theme', theme);
    }
    getCaptureTarget() {
        return this.captureTarget;
    }
    setCaptureTarget(target) {
        this.captureTarget = target;
        this.renderCapturedItems();
        this.refreshBadges();
    }
    setCaptureMode(mode) {
        this.captureMode = mode;
        for (const [buttonMode, button] of this.modeButtons.entries()) {
            button.setAttribute('aria-pressed', buttonMode === mode ? 'true' : 'false');
        }
        this.modeHint.textContent = getModeHintForProfile(mode, this.hostProfile);
        if (mode === WidgetCaptureMode.FullViewport) {
            this.captureTarget = {
                kind: CaptureTargetKind.FullViewport,
                objects: [],
            };
            this.renderCapturedItems();
            this.refreshBadges();
        }
    }
    isDialogOpen() {
        return this.dialogEl.open || this.dialogEl.hasAttribute('open');
    }
    async open() {
        this.clearToast();
        this.setStatus('', 'progress');
        this.setAttachmentError('');
        this.refreshHostProfile();
        // Capture full-viewport screenshot BEFORE opening the sidepanel so the widget never covers host content.
        await this.captureBackgroundScreenshot();
        if (typeof this.dialogEl.showModal === 'function') {
            if (!this.dialogEl.open) {
                this.dialogEl.showModal();
            }
        }
        else {
            this.dialogEl.setAttribute('open', '');
        }
        this.refreshBadges();
    }
    close() {
        this.dragDepth = 0;
        this.dropzoneBtn.setAttribute('data-drag-active', 'false');
        if (typeof this.dialogEl.close === 'function' && this.dialogEl.open) {
            this.dialogEl.close();
        }
        else {
            this.dialogEl.removeAttribute('open');
        }
    }
    destroy() {
        this.close();
        this.clearToast();
        if (this.ownsClient && this.client) {
            this.client.destroy();
        }
        this.client = null;
        this.ownsClient = false;
        this.remove();
    }
    setStatus(message, kind) {
        this.statusRegion.textContent = message;
        this.statusRegion.setAttribute('data-kind', kind);
    }
    setAttachmentError(message) {
        this.attachmentErrorEl.textContent = message;
    }
    announceToast(message) {
        const win = this.ownerDocument.defaultView;
        const host = this.ownerDocument;
        if (typeof host.ariaNotify === 'function') {
            host.ariaNotify(message);
            return;
        }
        if (win && typeof win.ariaNotify === 'function') {
            win.ariaNotify(message);
            return;
        }
        this.toastLiveRegionEl.textContent = '';
        this.toastLiveRegionEl.textContent = message;
    }
    showToast(bugId, links) {
        this.clearToast();
        this.lastFocusedBeforeToast =
            this.ownerDocument.activeElement instanceof HTMLElement
                ? this.ownerDocument.activeElement
                : null;
        const message = `Submitted! Bug ID: ${bugId}`;
        this.toastTextSpan.textContent = message;
        const configureLink = (anchor, url) => {
            if (!url) {
                anchor.hidden = true;
                anchor.removeAttribute('href');
                anchor.removeAttribute('target');
                anchor.removeAttribute('rel');
                return;
            }
            anchor.hidden = false;
            anchor.setAttribute('href', url);
            const isCrossOrigin = (() => {
                if (typeof window === 'undefined' || !window.location?.origin) {
                    return true;
                }
                try {
                    return new URL(url).origin !== window.location.origin;
                }
                catch {
                    return true;
                }
            })();
            if (isCrossOrigin) {
                anchor.setAttribute('target', '_blank');
                anchor.setAttribute('rel', 'noopener noreferrer');
            }
            else {
                anchor.removeAttribute('target');
                anchor.removeAttribute('rel');
            }
        };
        configureLink(this.toastDetailLink, links?.detailUrl);
        configureLink(this.toastQueueLink, links?.queueUrl);
        this.toastEl.hidden = false;
        this.toastEl.classList.add('bs-toast-visible');
        if (typeof this.toastEl.showPopover === 'function') {
            try {
                if (!this.toastEl.matches(':popover-open')) {
                    this.toastEl.showPopover();
                }
            }
            catch {
                // Fallback relies on hidden=false + .bs-toast-visible
            }
        }
        this.announceToast(links ? `${message}. Actions available.` : message);
        this.toastHovered = false;
        this.toastFocused = false;
        this.toastRemainingMs = this.toastDurationMs;
        this.startToastTimer();
    }
    startToastTimer() {
        if (this.toastTimer !== null) {
            clearTimeout(this.toastTimer);
            this.toastTimer = null;
        }
        if (this.toastHovered || this.toastFocused || this.toastRemainingMs <= 0) {
            return;
        }
        this.toastStartedAt = Date.now();
        this.toastTimer = setTimeout(() => {
            this.clearToast();
        }, this.toastRemainingMs);
    }
    pauseToastTimer() {
        if (this.toastTimer === null) {
            return;
        }
        clearTimeout(this.toastTimer);
        this.toastTimer = null;
        const elapsed = Date.now() - this.toastStartedAt;
        this.toastRemainingMs = Math.max(0, this.toastRemainingMs - elapsed);
    }
    clearToast(restoreFocus = false) {
        if (this.toastTimer !== null) {
            clearTimeout(this.toastTimer);
            this.toastTimer = null;
        }
        if (!this.toastEl) {
            return;
        }
        const hadFocusInside = this.shadow.activeElement !== null && this.toastEl.contains(this.shadow.activeElement);
        if (typeof this.toastEl.hidePopover === 'function') {
            try {
                if (this.toastEl.matches(':popover-open')) {
                    this.toastEl.hidePopover();
                }
            }
            catch {
                // Ignore popover close errors in partial environments
            }
        }
        this.toastEl.classList.remove('bs-toast-visible');
        this.toastEl.hidden = true;
        this.toastHovered = false;
        this.toastFocused = false;
        if (restoreFocus && hadFocusInside && this.lastFocusedBeforeToast) {
            this.lastFocusedBeforeToast.focus();
        }
        this.lastFocusedBeforeToast = null;
    }
    captureBackgroundScreenshot() {
        if (!this.client) {
            return Promise.resolve();
        }
        const task = this.client
            .captureScreenshot({ documentRef: this.ownerDocument })
            .then((shot) => {
            this.capturedScreenshot = shot;
        })
            .catch(() => {
            this.capturedScreenshot = undefined;
        })
            .finally(() => {
            if (this.screenshotCapturePromise === task) {
                this.screenshotCapturePromise = null;
            }
        });
        this.screenshotCapturePromise = task;
        return task;
    }
    refreshHostProfile() {
        if (!this.client) {
            this.hostProfile = null;
            return;
        }
        const profile = this.client.getHostAppProfile(this.ownerDocument);
        this.hostProfile = profile;
        this.subtitleEl.textContent =
            this.reportType === ReportType.Feature
                ? 'Visual context & reference items only (no logs or crash dumps)'
                : getSubtitleForProfile(profile);
        this.profileSummaryEl.textContent = profile.summary;
        const doc = this.ownerDocument;
        this.profileChipsEl.replaceChildren();
        for (const chipLabel of getCapabilityChips(profile)) {
            const chip = doc.createElement('span');
            chip.className = 'bs-cap-chip';
            chip.textContent = chipLabel;
            this.profileChipsEl.appendChild(chip);
        }
        const modeSpecs = getCaptureModeSpecs(profile);
        let activeModeVisible = true;
        for (const spec of modeSpecs) {
            const btn = this.modeButtons.get(spec.mode);
            if (!btn) {
                continue;
            }
            btn.hidden = !spec.visible;
            btn.setAttribute('aria-label', spec.ariaLabel);
            const labelSpan = btn.querySelector('span');
            if (labelSpan) {
                labelSpan.textContent = spec.label;
            }
            if (spec.mode === this.captureMode && !spec.visible) {
                activeModeVisible = false;
            }
        }
        if (!activeModeVisible) {
            this.setCaptureMode(WidgetCaptureMode.FullViewport);
        }
        const hasWasm = profile.capabilities.includes(AppCapability.WasmRuntime);
        const canvasCount = profile.canvases?.length ?? 0;
        this.wasmBadge.hidden = !hasWasm;
        this.canvasBadge.hidden = canvasCount === 0;
        if (canvasCount > 0) {
            const hasWebGl = profile.capabilities.includes(AppCapability.WebGl);
            const hasWebGpu = profile.capabilities.includes(AppCapability.WebGpu);
            const label = hasWebGpu ? 'WebGPU' : hasWebGl ? 'WebGL' : 'Canvas';
            this.canvasBadge.textContent = `${label}: ${canvasCount}`;
            this.canvasBadge.setAttribute('data-active', 'true');
        }
        this.modeHint.textContent = getModeHintForProfile(this.captureMode, profile);
    }
    refreshBadges() {
        const isFeature = this.reportType === ReportType.Feature;
        const objectCount = this.captureTarget?.objects.length ?? 0;
        const logCount = this.client?.getAppLogs().length ?? 0;
        const netCount = this.client?.getNetworkLogs().length ?? 0;
        const hasWasm = !isFeature && (this.hostProfile?.capabilities.includes(AppCapability.WasmRuntime) ?? false);
        const wasmCount = hasWasm ? (this.client?.getWasmDiagnostics().modules.length ?? 0) : 0;
        const imgCount = this.attachedImages.length;
        this.featureScopeBadge.hidden = !isFeature;
        this.objectsBadge.textContent = `Objects: ${objectCount}`;
        this.objectsBadge.setAttribute('data-active', objectCount > 0 ? 'true' : 'false');
        this.logsBadge.hidden = isFeature;
        this.logsBadge.textContent = `Logs: ${logCount}`;
        this.logsBadge.setAttribute('data-active', logCount > 0 ? 'true' : 'false');
        this.networkBadge.hidden = isFeature;
        this.networkBadge.textContent = `Network: ${netCount}`;
        this.networkBadge.setAttribute('data-active', netCount > 0 ? 'true' : 'false');
        this.imagesBadge.hidden = imgCount === 0;
        this.imagesBadge.textContent = `Images: ${imgCount}`;
        this.imagesBadge.setAttribute('data-active', imgCount > 0 ? 'true' : 'false');
        this.wasmBadge.hidden = !hasWasm;
        if (hasWasm) {
            this.wasmBadge.textContent = `WASM: ${wasmCount}`;
            this.wasmBadge.setAttribute('data-active', wasmCount > 0 ? 'true' : 'false');
        }
        this.renderCapturedItems();
    }
    renderCapturedItems() {
        if (!this.capturedItemsEl) {
            return;
        }
        const doc = this.ownerDocument;
        const objects = this.captureTarget?.objects ?? [];
        this.capturedItemsEl.replaceChildren();
        this.capturedItemsEl.hidden = objects.length === 0 && this.attachedImages.length === 0;
        for (const obj of objects) {
            const chip = doc.createElement('div');
            chip.className = 'bs-item-chip';
            chip.setAttribute('data-kind', 'object');
            chip.setAttribute('data-testid', 'bs-selected-object-chip');
            const meta = doc.createElement('span');
            meta.className = 'bs-attachment-meta';
            const kindPill = doc.createElement('span');
            kindPill.className = 'bs-item-kind-pill';
            kindPill.textContent = obj.tagName || obj.kind.replace(/_/g, ' ');
            const name = doc.createElement('span');
            name.className = 'bs-attachment-name';
            const displayLabel = obj.label || obj.selector || obj.id;
            name.textContent = displayLabel;
            meta.append(kindPill, name);
            const removeBtn = doc.createElement('button');
            removeBtn.type = 'button';
            removeBtn.className = 'bs-chip-remove';
            removeBtn.setAttribute('data-testid', 'bs-remove-object-btn');
            removeBtn.setAttribute('aria-label', `Remove selected item ${displayLabel}`);
            removeBtn.appendChild(createCloseSvgIcon(doc, 13));
            removeBtn.addEventListener('click', () => {
                this.removeCapturedObject(obj.id);
            });
            chip.append(meta, removeBtn);
            this.capturedItemsEl.appendChild(chip);
        }
        this.attachedImages.forEach((img, index) => {
            const chip = doc.createElement('div');
            chip.className = 'bs-item-chip';
            chip.setAttribute('data-kind', 'image');
            chip.setAttribute('data-testid', 'bs-attachment-chip');
            const meta = doc.createElement('span');
            meta.className = 'bs-attachment-meta';
            const kindPill = doc.createElement('span');
            kindPill.className = 'bs-item-kind-pill';
            kindPill.textContent = 'IMG';
            const name = doc.createElement('span');
            name.className = 'bs-attachment-name';
            name.textContent = img.filename;
            const size = doc.createElement('span');
            size.className = 'bs-attachment-size';
            size.textContent = formatByteSize(img.bytes.byteLength);
            meta.append(kindPill, name, size);
            const removeBtn = doc.createElement('button');
            removeBtn.type = 'button';
            removeBtn.className = 'bs-chip-remove';
            removeBtn.setAttribute('aria-label', `Remove attached image ${img.filename}`);
            removeBtn.appendChild(createCloseSvgIcon(doc, 13));
            removeBtn.addEventListener('click', () => {
                this.attachedImages.splice(index, 1);
                this.refreshBadges();
            });
            chip.append(meta, removeBtn);
            this.capturedItemsEl.appendChild(chip);
        });
    }
    async ingestImageFiles(files) {
        if (files.length === 0) {
            return;
        }
        this.setAttachmentError('');
        const errors = [];
        for (const file of files) {
            if (this.attachedImages.length >= MAX_ATTACHED_IMAGES) {
                errors.push(`Maximum of ${MAX_ATTACHED_IMAGES} extra images allowed.`);
                break;
            }
            try {
                const bytes = await readFileBytes(file);
                const result = validateAttachedImage(bytes, file.type || undefined, file.name || undefined, this.attachedImages.length + 1);
                if (!result.ok || !result.image) {
                    errors.push(result.error ?? 'Unsupported image file.');
                    continue;
                }
                this.attachedImages.push(result.image);
            }
            catch {
                errors.push(`Could not read ${file.name || 'image file'}.`);
            }
        }
        if (errors.length > 0) {
            this.setAttachmentError(errors[0] ?? 'Some images could not be attached.');
        }
        this.refreshBadges();
    }
    extractFilesFromClipboard(event) {
        const dt = event.clipboardData;
        if (!dt) {
            return [];
        }
        const found = [];
        if (dt.items && dt.items.length > 0) {
            for (const item of Array.from(dt.items)) {
                if (item.kind === 'file' && item.type.startsWith('image/')) {
                    const f = item.getAsFile();
                    if (f) {
                        found.push(f);
                    }
                }
            }
        }
        if (found.length === 0 && dt.files && dt.files.length > 0) {
            for (const file of Array.from(dt.files)) {
                if (file.type.startsWith('image/') || !file.type) {
                    found.push(file);
                }
            }
        }
        return found;
    }
    async triggerInteractivePick(mode) {
        this.setCaptureMode(mode);
        if (!this.client || mode === WidgetCaptureMode.FullViewport) {
            return;
        }
        this.close();
        const pickerMode = mode === WidgetCaptureMode.GroupMarquee ? PickerMode.Marquee : PickerMode.Single;
        const includeCss = this.hostProfile?.capabilities.includes(AppCapability.ComputedCss) ?? true;
        const target = await this.client.getObjectPicker().start(pickerMode, {
            documentRef: this.ownerDocument,
            includeComputedStyles: includeCss,
        });
        if (target) {
            this.captureTarget = target;
        }
        await new Promise((resolve) => {
            setTimeout(resolve, 0);
        });
        await this.open();
    }
    async handleSubmit(event) {
        event.preventDefault();
        if (this.submitting) {
            return;
        }
        if (!this.client) {
            this.setStatus('Bug Smasher client is not configured.', 'error');
            return;
        }
        const title = this.titleInput.value.trim();
        const description = this.descriptionInput.value.trim();
        if (title.length === 0) {
            this.titleInput.setAttribute('aria-invalid', 'true');
            this.setStatus('Please enter a short bug title before submitting.', 'error');
            this.titleInput.focus();
            return;
        }
        this.titleInput.removeAttribute('aria-invalid');
        const reportType = this.reportType;
        const isFeature = reportType === ReportType.Feature;
        const priority = this.selectedPriority;
        const severity = priorityToSeverity(priority);
        const hasWasm = !isFeature && (this.hostProfile?.capabilities.includes(AppCapability.WasmRuntime) ?? false);
        this.submitting = true;
        this.submitBtn.disabled = true;
        try {
            if (this.screenshotCapturePromise) {
                await this.screenshotCapturePromise;
            }
            const result = await this.client.captureAndSubmit({
                title,
                description,
                reportType,
                reportSource: ReportSource.Widget,
                priority,
                severity,
                captureTarget: this.captureTarget,
                includeScreenshot: true,
                includeAppLogs: !isFeature,
                includeNetworkLogs: !isFeature,
                includeWasmDiagnostics: hasWasm,
                screenshot: this.capturedScreenshot,
                attachments: this.attachedImages.length > 0 ? this.attachedImages : undefined,
                onProgress: (stage, detail) => {
                    if (stage === SubmissionStage.Failed) {
                        this.setStatus(detail ?? 'Submission failed.', 'error');
                    }
                    else if (stage === SubmissionStage.Completed) {
                        this.setStatus(`Submitted! ${isFeature ? 'Feature' : 'Bug'} ID: ${detail ?? ''}`, 'success');
                    }
                    else {
                        this.setStatus(detail ?? `Status: ${stage}`, 'progress');
                    }
                },
            });
            const resolvedLinks = resolveSafeDashboardUrl(this.dashboardUrlOverride ?? result.dashboardUrl, this.endpointUrl, result.bugId);
            this.setStatus(`Submitted! ${isFeature ? 'Feature' : 'Bug'} ID: ${result.bugId}`, 'success');
            this.titleInput.value = '';
            this.descriptionInput.value = '';
            this.attachedImages = [];
            this.setAttachmentError('');
            this.capturedScreenshot = undefined;
            this.setPriority(BugPriority.P3);
            this.setReportType(ReportType.Bug);
            this.setCaptureMode(WidgetCaptureMode.FullViewport);
            this.onSubmitted?.(result);
            this.close();
            this.showToast(result.bugId, resolvedLinks);
        }
        catch (error) {
            const msg = error instanceof Error ? error.message : 'Unable to submit bug report.';
            this.setStatus(msg, 'error');
        }
        finally {
            this.submitting = false;
            this.submitBtn.disabled = false;
            this.refreshBadges();
        }
    }
    buildDom() {
        const doc = this.ownerDocument;
        let fallbackStyleEl = null;
        if ('adoptedStyleSheets' in this.shadow &&
            typeof CSSStyleSheet !== 'undefined' &&
            typeof CSSStyleSheet.prototype.replaceSync === 'function') {
            const sheet = new CSSStyleSheet();
            sheet.replaceSync(WIDGET_STYLES);
            this.shadow.adoptedStyleSheets = [sheet];
        }
        else {
            fallbackStyleEl = doc.createElement('style');
            fallbackStyleEl.textContent = WIDGET_STYLES;
        }
        // Right-docked edge tab trigger
        this.triggerBtn = doc.createElement('button');
        this.triggerBtn.type = 'button';
        this.triggerBtn.className = 'bs-trigger';
        this.triggerBtn.setAttribute('data-corner', this.corner);
        this.triggerBtn.setAttribute('aria-label', 'Open Bug Smasher report panel');
        const triggerIcon = doc.createElement('span');
        triggerIcon.className = 'bs-trigger-icon';
        triggerIcon.appendChild(createBugSvgIcon(doc, 14));
        this.triggerTextSpan = doc.createElement('span');
        this.triggerTextSpan.className = 'bs-trigger-label';
        this.triggerTextSpan.textContent = this.triggerLabel;
        this.triggerBtn.append(triggerIcon, this.triggerTextSpan);
        this.triggerBtn.addEventListener('click', () => {
            void this.open();
        });
        // Right-docked native modal <dialog> sidepanel
        this.dialogEl = doc.createElement('dialog');
        this.dialogEl.className = 'bs-dialog';
        this.dialogEl.setAttribute('closedby', 'any');
        this.dialogEl.setAttribute('aria-labelledby', 'bs-dialog-title');
        this.dialogEl.addEventListener('close', () => {
            this.dialogEl.returnValue = '';
        });
        // Paste images anywhere inside the open widget dialog
        this.dialogEl.addEventListener('paste', (event) => {
            const files = this.extractFilesFromClipboard(event);
            if (files.length > 0) {
                event.preventDefault();
                void this.ingestImageFiles(files);
            }
        });
        // Drag-and-drop images anywhere onto the open widget dialog
        this.dialogEl.addEventListener('dragenter', (event) => {
            if (!event.dataTransfer?.types?.includes('Files')) {
                return;
            }
            event.preventDefault();
            this.dragDepth += 1;
            this.dropzoneBtn.setAttribute('data-drag-active', 'true');
        });
        this.dialogEl.addEventListener('dragover', (event) => {
            if (!event.dataTransfer?.types?.includes('Files')) {
                return;
            }
            event.preventDefault();
            event.dataTransfer.dropEffect = 'copy';
            this.dropzoneBtn.setAttribute('data-drag-active', 'true');
        });
        this.dialogEl.addEventListener('dragleave', () => {
            this.dragDepth = Math.max(0, this.dragDepth - 1);
            if (this.dragDepth === 0) {
                this.dropzoneBtn.setAttribute('data-drag-active', 'false');
            }
        });
        this.dialogEl.addEventListener('drop', (event) => {
            if (!event.dataTransfer?.files || event.dataTransfer.files.length === 0) {
                return;
            }
            event.preventDefault();
            this.dragDepth = 0;
            this.dropzoneBtn.setAttribute('data-drag-active', 'false');
            void this.ingestImageFiles(Array.from(event.dataTransfer.files));
        });
        // Light-dismiss fallback when browser does not yet support closedby="any".
        if (typeof HTMLDialogElement !== 'undefined' && !('closedBy' in HTMLDialogElement.prototype)) {
            let pressedOutside = false;
            const isOutside = (e) => {
                const r = this.dialogEl.getBoundingClientRect();
                return (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom);
            };
            this.dialogEl.addEventListener('pointerdown', (e) => {
                pressedOutside = isOutside(e);
            });
            this.dialogEl.addEventListener('pointerup', (e) => {
                if (pressedOutside && isOutside(e)) {
                    this.close();
                }
            });
        }
        // Scroll focused form inputs clear of mobile virtual keyboards
        this.dialogEl.addEventListener('focusin', (event) => {
            const target = event.target;
            if (target instanceof HTMLInputElement ||
                target instanceof HTMLTextAreaElement ||
                target instanceof HTMLButtonElement) {
                if (typeof target.scrollIntoView === 'function') {
                    target.scrollIntoView({ block: 'nearest' });
                }
            }
        });
        // Drag handle (visible on mobile portrait bottom sheet)
        const sheetHandle = doc.createElement('div');
        sheetHandle.className = 'bs-sheet-handle';
        sheetHandle.setAttribute('aria-hidden', 'true');
        // Header
        const header = doc.createElement('header');
        header.className = 'bs-header';
        const brand = doc.createElement('div');
        brand.className = 'bs-brand';
        const brandMark = doc.createElement('span');
        brandMark.className = 'bs-brand-mark';
        brandMark.appendChild(createBugSvgIcon(doc, 18));
        const titleWrap = doc.createElement('div');
        this.headingEl = doc.createElement('h1');
        this.headingEl.id = 'bs-dialog-title';
        this.headingEl.className = 'bs-title';
        this.headingEl.textContent = 'Report a Bug';
        this.subtitleEl = doc.createElement('p');
        this.subtitleEl.className = 'bs-subtitle';
        this.subtitleEl.textContent = 'Auto-captures screenshot, logs & diagnostics';
        titleWrap.append(this.headingEl, this.subtitleEl);
        brand.append(brandMark, titleWrap);
        const closeBtn = doc.createElement('button');
        closeBtn.type = 'button';
        closeBtn.className = 'bs-close-btn';
        closeBtn.setAttribute('aria-label', 'Close bug report panel');
        closeBtn.title = 'Close (Esc)';
        closeBtn.appendChild(createCloseSvgIcon(doc));
        closeBtn.addEventListener('click', () => this.close());
        header.append(brand, closeBtn);
        // Form wrapper spanning scrollable body + sticky footer
        this.formEl = doc.createElement('form');
        this.formEl.className = 'bs-form';
        this.formEl.noValidate = true;
        this.formEl.addEventListener('submit', (event) => {
            void this.handleSubmit(event);
        });
        this.formEl.addEventListener('keydown', (event) => {
            if (!event.isComposing &&
                (event.ctrlKey || event.metaKey) &&
                !event.altKey &&
                event.key === 'Enter') {
                event.preventDefault();
                if (typeof this.formEl.requestSubmit === 'function') {
                    this.formEl.requestSubmit();
                }
                else {
                    this.formEl.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
                }
            }
        });
        const body = doc.createElement('div');
        body.className = 'bs-body';
        // 0. Report Type Segmented Control (Bug | Feature)
        const typeToggle = doc.createElement('div');
        typeToggle.className = 'bs-type-toggle';
        typeToggle.setAttribute('role', 'radiogroup');
        typeToggle.setAttribute('aria-label', 'Report type');
        const typeSpecs = [
            { type: ReportType.Bug, label: 'Bug Report' },
            { type: ReportType.Feature, label: 'Feature Request' },
        ];
        for (const spec of typeSpecs) {
            const btn = doc.createElement('button');
            btn.type = 'button';
            btn.className = 'bs-type-btn';
            btn.setAttribute('role', 'radio');
            btn.setAttribute('data-type', spec.type);
            btn.setAttribute('data-testid', `bs-type-${spec.type}`);
            btn.setAttribute('aria-checked', spec.type === this.reportType ? 'true' : 'false');
            btn.setAttribute('tabindex', spec.type === this.reportType ? '0' : '-1');
            btn.textContent = spec.label;
            btn.addEventListener('click', () => {
                this.setReportType(spec.type);
            });
            btn.addEventListener('keydown', (event) => {
                if (event.key === 'ArrowRight' ||
                    event.key === 'ArrowLeft' ||
                    event.key === 'ArrowUp' ||
                    event.key === 'ArrowDown') {
                    event.preventDefault();
                    const next = spec.type === ReportType.Bug ? ReportType.Feature : ReportType.Bug;
                    this.setReportType(next);
                    this.typeButtons.get(next)?.focus();
                }
            });
            this.typeButtons.set(spec.type, btn);
            typeToggle.appendChild(btn);
        }
        // 1. Detected App Capability Profile Strip
        this.profileStripEl = doc.createElement('div');
        this.profileStripEl.className = 'bs-profile-strip';
        this.profileStripEl.setAttribute('data-testid', 'bs-profile-strip');
        this.profileSummaryEl = doc.createElement('span');
        this.profileSummaryEl.className = 'bs-profile-label';
        this.profileSummaryEl.textContent = 'Web · Detecting capabilities...';
        this.profileChipsEl = doc.createElement('div');
        this.profileChipsEl.className = 'bs-profile-chips';
        this.profileStripEl.append(this.profileSummaryEl, this.profileChipsEl);
        // 2. Compact Pickers (Capture Modes + Attach Image) + Unified Selected Items & Images List
        const captureSection = doc.createElement('div');
        captureSection.className = 'bs-picker-row';
        const modeBar = doc.createElement('div');
        modeBar.className = 'bs-modes';
        modeBar.setAttribute('role', 'group');
        modeBar.setAttribute('aria-label', 'Capture mode');
        for (const spec of getCaptureModeSpecs(null)) {
            const btn = doc.createElement('button');
            btn.type = 'button';
            btn.className = 'bs-mode-btn';
            btn.setAttribute('data-mode', spec.mode);
            btn.setAttribute('aria-label', spec.ariaLabel);
            btn.setAttribute('aria-pressed', spec.mode === this.captureMode ? 'true' : 'false');
            btn.appendChild(createModeSvgIcon(doc, spec.mode));
            const text = doc.createElement('span');
            text.textContent = spec.label;
            btn.appendChild(text);
            btn.addEventListener('click', () => {
                void this.triggerInteractivePick(spec.mode);
            });
            this.modeButtons.set(spec.mode, btn);
            modeBar.appendChild(btn);
        }
        this.modeHint = doc.createElement('p');
        this.modeHint.className = 'bs-mode-hint';
        this.modeHint.textContent = getModeHintForProfile(this.captureMode, null);
        // Compact image dropzone directly beneath capture mode buttons
        const dropzoneSection = doc.createElement('div');
        dropzoneSection.className = 'bs-dropzone';
        this.dropzoneBtn = doc.createElement('button');
        this.dropzoneBtn.type = 'button';
        this.dropzoneBtn.className = 'bs-dropzone-btn';
        this.dropzoneBtn.setAttribute('data-testid', 'bs-image-dropzone');
        this.dropzoneBtn.setAttribute('data-drag-active', 'false');
        this.dropzoneBtn.appendChild(createUploadImageSvgIcon(doc));
        const dzText = doc.createElement('span');
        dzText.textContent = `Add image (paste, drop, or browse · max ${MAX_ATTACHED_IMAGES})`;
        this.dropzoneBtn.appendChild(dzText);
        this.dropzoneBtn.addEventListener('click', () => {
            this.fileInput.click();
        });
        this.fileInput = doc.createElement('input');
        this.fileInput.type = 'file';
        this.fileInput.className = 'bs-file-input';
        this.fileInput.accept = 'image/png,image/jpeg,image/webp';
        this.fileInput.multiple = true;
        this.fileInput.tabIndex = -1;
        this.fileInput.setAttribute('aria-hidden', 'true');
        this.fileInput.setAttribute('data-testid', 'bs-image-file-input');
        this.fileInput.addEventListener('change', () => {
            const files = this.fileInput.files ? Array.from(this.fileInput.files) : [];
            this.fileInput.value = '';
            void this.ingestImageFiles(files);
        });
        this.attachmentErrorEl = doc.createElement('p');
        this.attachmentErrorEl.className = 'bs-attachment-error';
        this.attachmentErrorEl.setAttribute('role', 'alert');
        dropzoneSection.append(this.dropzoneBtn, this.fileInput, this.attachmentErrorEl);
        // Unified Selected Objects + Additional Images List directly below pickers
        this.capturedItemsEl = doc.createElement('div');
        this.capturedItemsEl.className = 'bs-captured-items';
        this.capturedItemsEl.setAttribute('data-testid', 'bs-captured-items');
        this.capturedItemsEl.setAttribute('role', 'list');
        this.capturedItemsEl.setAttribute('aria-label', 'Selected items and attached images');
        this.capturedItemsEl.hidden = true;
        // Auto-Captured Telemetry Summary Bar
        const badgesRow = doc.createElement('div');
        badgesRow.className = 'bs-badges';
        this.featureScopeBadge = doc.createElement('span');
        this.featureScopeBadge.className = 'bs-badge';
        this.featureScopeBadge.setAttribute('data-badge', 'feature_scope');
        this.featureScopeBadge.textContent = 'Visual context only';
        this.featureScopeBadge.hidden = true;
        this.objectsBadge = doc.createElement('span');
        this.objectsBadge.className = 'bs-badge';
        this.objectsBadge.setAttribute('data-badge', 'objects');
        this.objectsBadge.textContent = 'Objects: 0';
        this.logsBadge = doc.createElement('span');
        this.logsBadge.className = 'bs-badge';
        this.logsBadge.setAttribute('data-badge', 'logs');
        this.logsBadge.textContent = 'Logs: 0';
        this.networkBadge = doc.createElement('span');
        this.networkBadge.className = 'bs-badge';
        this.networkBadge.setAttribute('data-badge', 'network');
        this.networkBadge.textContent = 'Network: 0';
        this.canvasBadge = doc.createElement('span');
        this.canvasBadge.className = 'bs-badge';
        this.canvasBadge.setAttribute('data-badge', 'canvas');
        this.canvasBadge.textContent = 'Canvas: 0';
        this.canvasBadge.hidden = true;
        this.wasmBadge = doc.createElement('span');
        this.wasmBadge.className = 'bs-badge';
        this.wasmBadge.setAttribute('data-badge', 'wasm');
        this.wasmBadge.textContent = 'WASM: 0';
        this.wasmBadge.hidden = true;
        this.imagesBadge = doc.createElement('span');
        this.imagesBadge.className = 'bs-badge';
        this.imagesBadge.setAttribute('data-badge', 'images');
        this.imagesBadge.textContent = 'Images: 0';
        this.imagesBadge.hidden = true;
        badgesRow.append(this.featureScopeBadge, this.objectsBadge, this.logsBadge, this.networkBadge, this.canvasBadge, this.wasmBadge, this.imagesBadge);
        captureSection.append(modeBar, dropzoneSection, this.capturedItemsEl, badgesRow, this.modeHint);
        // 3. Prominent Primary Authoring Area: P1–P5 (no visible heading!) + Title + Description
        const fields = doc.createElement('div');
        fields.className = 'bs-fields';
        const priorityField = doc.createElement('div');
        priorityField.className = 'bs-field';
        const priorityGroup = doc.createElement('div');
        priorityGroup.className = 'bs-priority-group';
        priorityGroup.setAttribute('role', 'radiogroup');
        priorityGroup.setAttribute('aria-label', 'Priority level');
        for (const prio of BUG_PRIORITY_ORDER) {
            const meta = getPriorityMeta(prio, this.reportType);
            const btn = doc.createElement('button');
            btn.type = 'button';
            btn.className = 'bs-priority-btn';
            btn.setAttribute('role', 'radio');
            btn.setAttribute('data-priority', prio);
            btn.setAttribute('aria-label', `${meta.code} ${meta.label}: ${meta.description}`);
            btn.setAttribute('aria-checked', prio === this.selectedPriority ? 'true' : 'false');
            btn.setAttribute('tabindex', prio === this.selectedPriority ? '0' : '-1');
            btn.appendChild(createPriorityShapeSvg(doc, meta.shape, 15));
            const codeSpan = doc.createElement('span');
            codeSpan.className = 'bs-priority-code';
            codeSpan.textContent = meta.code;
            const nameSpan = doc.createElement('span');
            nameSpan.className = 'bs-priority-name';
            nameSpan.textContent = meta.shortLabel;
            btn.append(codeSpan, nameSpan);
            btn.addEventListener('click', () => {
                this.setPriority(prio);
            });
            btn.addEventListener('keydown', (event) => {
                const idx = BUG_PRIORITY_ORDER.indexOf(prio);
                let nextIdx = -1;
                if (event.key === 'ArrowRight' || event.key === 'ArrowDown') {
                    nextIdx = (idx + 1) % BUG_PRIORITY_ORDER.length;
                }
                else if (event.key === 'ArrowLeft' || event.key === 'ArrowUp') {
                    nextIdx = (idx - 1 + BUG_PRIORITY_ORDER.length) % BUG_PRIORITY_ORDER.length;
                }
                else if (event.key === 'Home') {
                    nextIdx = 0;
                }
                else if (event.key === 'End') {
                    nextIdx = BUG_PRIORITY_ORDER.length - 1;
                }
                if (nextIdx >= 0) {
                    event.preventDefault();
                    const nextPriority = BUG_PRIORITY_ORDER[nextIdx];
                    if (nextPriority) {
                        this.setPriority(nextPriority);
                        this.priorityButtons.get(nextPriority)?.focus();
                    }
                }
            });
            this.priorityButtons.set(prio, btn);
            priorityGroup.appendChild(btn);
        }
        this.priorityDescEl = doc.createElement('div');
        this.priorityDescEl.className = 'bs-priority-desc';
        this.priorityDescEl.setAttribute('role', 'note');
        this.priorityDescEl.setAttribute('aria-live', 'polite');
        this.setPriority(this.selectedPriority);
        priorityField.append(priorityGroup, this.priorityDescEl);
        const titleField = doc.createElement('div');
        titleField.className = 'bs-field';
        const titleLabel = doc.createElement('label');
        titleLabel.className = 'bs-label';
        titleLabel.htmlFor = 'bs-title-input';
        titleLabel.textContent = 'Title';
        this.titleInput = doc.createElement('input');
        this.titleInput.id = 'bs-title-input';
        this.titleInput.name = 'title';
        this.titleInput.type = 'text';
        this.titleInput.className = 'bs-input';
        this.titleInput.required = true;
        this.titleInput.autofocus = true;
        this.titleInput.autocomplete = 'off';
        this.titleInput.enterKeyHint = 'next';
        this.titleInput.placeholder = 'Briefly summarize the issue';
        this.titleInput.addEventListener('input', () => {
            if (this.titleInput.value.trim().length > 0) {
                this.titleInput.removeAttribute('aria-invalid');
            }
        });
        // Safeguard: plain Enter inside Title must do nothing; only Ctrl/Cmd+Enter submits.
        this.titleInput.addEventListener('keydown', (event) => {
            if (!event.isComposing && event.key === 'Enter' && !event.ctrlKey && !event.metaKey) {
                event.preventDefault();
            }
        });
        titleField.append(titleLabel, this.titleInput);
        const descField = doc.createElement('div');
        descField.className = 'bs-field';
        const descLabel = doc.createElement('label');
        descLabel.className = 'bs-label';
        descLabel.htmlFor = 'bs-description-input';
        descLabel.textContent = 'Description';
        this.descriptionInput = doc.createElement('textarea');
        this.descriptionInput.id = 'bs-description-input';
        this.descriptionInput.name = 'description';
        this.descriptionInput.className = 'bs-textarea';
        this.descriptionInput.placeholder = 'Steps to reproduce, expected vs actual behavior';
        descField.append(descLabel, this.descriptionInput);
        fields.append(priorityField, titleField, descField);
        this.statusRegion = doc.createElement('div');
        this.statusRegion.className = 'bs-status';
        this.statusRegion.setAttribute('role', 'status');
        this.statusRegion.setAttribute('aria-live', 'polite');
        body.append(typeToggle, fields, captureSection, this.profileStripEl, this.statusRegion);
        // Sticky Footer
        const footer = doc.createElement('footer');
        footer.className = 'bs-footer';
        const footerHint = doc.createElement('span');
        footerHint.className = 'bs-footer-hint';
        footerHint.textContent = 'Ctrl+Enter to submit · Esc to close';
        const footerActions = doc.createElement('div');
        footerActions.className = 'bs-footer-actions';
        const cancelBtn = doc.createElement('button');
        cancelBtn.type = 'button';
        cancelBtn.className = 'bs-btn';
        cancelBtn.textContent = 'Cancel';
        cancelBtn.addEventListener('click', () => this.close());
        this.submitBtn = doc.createElement('button');
        this.submitBtn.type = 'submit';
        this.submitBtn.className = 'bs-btn bs-btn-primary';
        this.submitBtn.appendChild(createSendSvgIcon(doc));
        this.submitTextEl = doc.createElement('span');
        this.submitTextEl.textContent = 'Submit Bug';
        this.submitBtn.appendChild(this.submitTextEl);
        footerActions.append(cancelBtn, this.submitBtn);
        footer.append(footerHint, footerActions);
        this.formEl.append(body, footer);
        this.dialogEl.append(sheetHandle, header, this.formEl);
        // Accessible Bottom-Center Host Toast Region (popover="manual" + fallback)
        this.toastRegionEl = doc.createElement('div');
        this.toastRegionEl.className = 'bs-toast-region';
        this.toastRegionEl.setAttribute('role', 'region');
        this.toastRegionEl.setAttribute('aria-label', 'Bug Smasher notifications');
        this.toastLiveRegionEl = doc.createElement('div');
        this.toastLiveRegionEl.className = 'bs-sr-only';
        this.toastLiveRegionEl.setAttribute('aria-live', 'polite');
        this.toastLiveRegionEl.setAttribute('aria-atomic', 'true');
        this.toastEl = doc.createElement('div');
        this.toastEl.id = 'bs-submit-toast';
        this.toastEl.className = 'bs-toast';
        this.toastEl.setAttribute('popover', 'manual');
        this.toastEl.setAttribute('role', 'status');
        this.toastEl.hidden = true;
        this.toastEl.addEventListener('pointerenter', () => {
            this.toastHovered = true;
            this.pauseToastTimer();
        });
        this.toastEl.addEventListener('pointerleave', () => {
            this.toastHovered = false;
            this.startToastTimer();
        });
        this.toastEl.addEventListener('focusin', () => {
            this.toastFocused = true;
            this.pauseToastTimer();
        });
        this.toastEl.addEventListener('focusout', (event) => {
            const next = event.relatedTarget;
            if (!next || !this.toastEl.contains(next)) {
                this.toastFocused = false;
                this.startToastTimer();
            }
        });
        const toastIcon = doc.createElement('span');
        toastIcon.className = 'bs-toast-icon';
        toastIcon.appendChild(createCheckSvgIcon(doc));
        this.toastTextSpan = doc.createElement('span');
        this.toastTextSpan.className = 'bs-toast-text';
        const toastActions = doc.createElement('div');
        toastActions.className = 'bs-toast-actions';
        this.toastDetailLink = doc.createElement('a');
        this.toastDetailLink.className = 'bs-toast-link';
        this.toastDetailLink.setAttribute('data-testid', 'bs-toast-detail-link');
        this.toastDetailLink.textContent = 'View Bug';
        this.toastDetailLink.hidden = true;
        this.toastQueueLink = doc.createElement('a');
        this.toastQueueLink.className = 'bs-toast-link';
        this.toastQueueLink.setAttribute('data-testid', 'bs-toast-queue-link');
        this.toastQueueLink.textContent = 'Dashboard';
        this.toastQueueLink.hidden = true;
        toastActions.append(this.toastDetailLink, this.toastQueueLink);
        const toastCloseBtn = doc.createElement('button');
        toastCloseBtn.type = 'button';
        toastCloseBtn.className = 'bs-toast-close';
        toastCloseBtn.setAttribute('data-testid', 'bs-toast-close');
        toastCloseBtn.setAttribute('popovertarget', 'bs-submit-toast');
        toastCloseBtn.setAttribute('popovertargetaction', 'hide');
        toastCloseBtn.setAttribute('aria-label', 'Dismiss notification');
        toastCloseBtn.appendChild(createCloseSvgIcon(doc, 14));
        toastCloseBtn.addEventListener('click', () => {
            this.clearToast(true);
        });
        this.toastEl.append(toastIcon, this.toastTextSpan, toastActions, toastCloseBtn);
        this.toastRegionEl.append(this.toastLiveRegionEl, this.toastEl);
        if (fallbackStyleEl) {
            this.shadow.replaceChildren(fallbackStyleEl, this.triggerBtn, this.dialogEl, this.toastRegionEl);
        }
        else {
            this.shadow.replaceChildren(this.triggerBtn, this.dialogEl, this.toastRegionEl);
        }
    }
}
export function registerBugSmasherWidgetElement() {
    if (typeof customElements !== 'undefined' && !customElements.get(BUG_SMASHER_WIDGET_TAG)) {
        customElements.define(BUG_SMASHER_WIDGET_TAG, BugSmasherWidgetElement);
    }
}
export function mountBugSmasherWidget(config) {
    registerBugSmasherWidgetElement();
    const client = config.client ?? new BugSmasherClient(config);
    const ownsClient = !config.client;
    const element = document.createElement(BUG_SMASHER_WIDGET_TAG);
    element.configure({
        ...config,
        client,
    });
    const target = config.mountTarget ?? document.body ?? document.documentElement;
    target.appendChild(element);
    return {
        client,
        element,
        destroy: () => {
            element.destroy();
            if (ownsClient) {
                client.destroy();
            }
        },
    };
}
