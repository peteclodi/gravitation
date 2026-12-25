import { AppCapability, AppParadigm, BUG_PRIORITY_META, BUG_PRIORITY_ORDER, BugPriority, CaptureTargetKind, PriorityShape, WidgetCorner, WidgetTheme, priorityToSeverity, } from '@bug-smasher/shared';
import { BugSmasherClient, SubmissionStage } from './client.js';
import { PickerMode } from './object-picker.js';
export const BUG_SMASHER_WIDGET_TAG = 'bug-smasher-widget';
export var WidgetCaptureMode;
(function (WidgetCaptureMode) {
    WidgetCaptureMode["FullViewport"] = "full_viewport";
    WidgetCaptureMode["PickObject"] = "pick_object";
    WidgetCaptureMode["GroupMarquee"] = "group_marquee";
})(WidgetCaptureMode || (WidgetCaptureMode = {}));
const SVG_NS = 'http://www.w3.org/2000/svg';
function createPriorityShapeSvg(doc, shape, size = 14) {
    const svg = createSvgElement(doc, size, 2);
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
function getModeHintForProfile(mode, profile) {
    const hasWebGl = profile?.capabilities.includes(AppCapability.WebGl) ||
        profile?.capabilities.includes(AppCapability.WebGpu);
    const hasCanvas2d = profile?.capabilities.includes(AppCapability.Canvas2d);
    const hasWasm = profile?.capabilities.includes(AppCapability.WasmRuntime);
    if (mode === WidgetCaptureMode.FullViewport) {
        const parts = ['screenshot'];
        if (profile?.capabilities.includes(AppCapability.ConsoleLogs) !== false) {
            parts.push('console logs');
        }
        if (profile?.capabilities.includes(AppCapability.NetworkLogs) !== false) {
            parts.push('network spans');
        }
        if (hasWasm) {
            parts.push('WASM diagnostics');
        }
        return `Captures the visible viewport alongside ${parts.join(', ')}.`;
    }
    if (mode === WidgetCaptureMode.PickObject) {
        if (hasWebGl) {
            return 'Click any HUD DOM element (with computed CSS) or 3D WebGL/WebGPU scene object.';
        }
        if (hasCanvas2d) {
            return 'Click any DOM element (with computed CSS) or 2D chart canvas to inspect its metadata.';
        }
        return 'Click any UI element to capture its DOM selector, attributes, and computed CSS.';
    }
    if (hasWebGl) {
        return 'Drag a selection box across multiple DOM controls or 3D scene objects to group them.';
    }
    return 'Drag a selection box across multiple UI elements to capture them together with CSS.';
}
function getSubtitleForProfile(profile) {
    if (!profile) {
        return 'Live screenshot, logs & diagnostics snapshot';
    }
    switch (profile.paradigm) {
        case AppParadigm.WebCanvas3dWasm:
            return 'Screenshot, 3D WebGL/WebGPU, CSS & WASM snapshot';
        case AppParadigm.WebHybridDataApp:
            return profile.capabilities.includes(AppCapability.WasmRuntime)
                ? 'Screenshot, DOM + CSS, Canvas & WASM snapshot'
                : 'Screenshot, DOM + CSS & 2D Canvas snapshot';
        case AppParadigm.WebDom:
        default:
            return 'Screenshot, DOM + computed CSS & network logs';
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
const MODE_HINTS = {
    [WidgetCaptureMode.FullViewport]: 'Captures the visible viewport alongside console logs and network spans.',
    [WidgetCaptureMode.PickObject]: 'Click any UI element to inspect and attach its DOM and computed CSS metadata.',
    [WidgetCaptureMode.GroupMarquee]: 'Drag a selection box across multiple UI elements to group them.',
};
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
function createCloseSvgIcon(doc) {
    const svg = createSvgElement(doc, 16);
    appendPath(doc, svg, 'M18 6 6 18');
    appendPath(doc, svg, 'm6 6 12 12');
    return svg;
}
function createRefreshSvgIcon(doc) {
    const svg = createSvgElement(doc, 13);
    appendPath(doc, svg, 'M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8');
    appendPath(doc, svg, 'M21 3v5h-5');
    appendPath(doc, svg, 'M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16');
    appendPath(doc, svg, 'M8 16H3v5');
    return svg;
}
function createSendSvgIcon(doc) {
    const svg = createSvgElement(doc, 15);
    appendPath(doc, svg, 'M22 2 11 13');
    appendPath(doc, svg, 'M22 2 15 22 11 13 2 9Z');
    return svg;
}
function createCheckSvgIcon(doc) {
    const svg = createSvgElement(doc, 16);
    const circle = doc.createElementNS(SVG_NS, 'circle');
    circle.setAttribute('cx', '12');
    circle.setAttribute('cy', '12');
    circle.setAttribute('r', '10');
    svg.appendChild(circle);
    appendPath(doc, svg, 'm9 12 2 2 4-4');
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
const WIDGET_STYLES = `
:host {
  all: initial;
  font-family: 'Inter', ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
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
  --bs-danger-border: rgba(220, 38, 38, 0.28);
  --bs-warn: #d97706;
  --bs-info: #2563eb;
  --bs-success: #047857;
  --bs-success-bg: rgba(4, 120, 87, 0.08);
  --bs-success-border: rgba(4, 120, 87, 0.28);
  --bs-shadow-panel: -16px 0 48px rgba(15, 23, 42, 0.16);
  --bs-shadow-trigger: -4px 8px 24px rgba(15, 23, 42, 0.14);
  --bs-backdrop: rgba(15, 23, 42, 0.38);
  --bs-trigger-bg: rgba(255, 255, 255, 0.9);
  --bs-grid-dot: rgba(100, 116, 139, 0.24);
  --bs-header-bg: rgba(255, 255, 255, 0.94);
  --bs-footer-bg: rgba(248, 250, 252, 0.96);
}

:host([data-theme="dark"]) {
  --bs-bg: #0b0f19;
  --bs-bg-elevated: #111827;
  --bs-surface: #162033;
  --bs-surface-hover: #1e293b;
  --bs-border: rgba(148, 163, 184, 0.16);
  --bs-border-strong: rgba(148, 163, 184, 0.28);
  --bs-text: #f8fafc;
  --bs-text-secondary: #cbd5e1;
  --bs-muted: #94a3b8;
  --bs-accent: #14b8a6;
  --bs-accent-hover: #2dd4bf;
  --bs-accent-soft: rgba(20, 184, 166, 0.14);
  --bs-accent-border: rgba(45, 212, 191, 0.4);
  --bs-accent-text: #042f2e;
  --bs-ring: rgba(20, 184, 166, 0.32);
  --bs-danger: #f87171;
  --bs-danger-bg: rgba(248, 113, 113, 0.12);
  --bs-danger-border: rgba(248, 113, 113, 0.34);
  --bs-warn: #fbbf24;
  --bs-info: #60a5fa;
  --bs-success: #34d399;
  --bs-success-bg: rgba(52, 211, 153, 0.12);
  --bs-success-border: rgba(52, 211, 153, 0.32);
  --bs-shadow-panel: -18px 0 56px rgba(2, 6, 23, 0.62);
  --bs-shadow-trigger: -6px 10px 28px rgba(2, 6, 23, 0.5);
  --bs-backdrop: rgba(2, 6, 23, 0.52);
  --bs-trigger-bg: rgba(15, 23, 42, 0.88);
  --bs-grid-dot: rgba(148, 163, 184, 0.2);
  --bs-header-bg: rgba(11, 15, 25, 0.94);
  --bs-footer-bg: rgba(15, 23, 42, 0.94);
}

@media (prefers-color-scheme: dark) {
  :host([data-theme="auto"]) {
    --bs-bg: #0b0f19;
    --bs-bg-elevated: #111827;
    --bs-surface: #162033;
    --bs-surface-hover: #1e293b;
    --bs-border: rgba(148, 163, 184, 0.16);
    --bs-border-strong: rgba(148, 163, 184, 0.28);
    --bs-text: #f8fafc;
    --bs-text-secondary: #cbd5e1;
    --bs-muted: #94a3b8;
    --bs-accent: #14b8a6;
    --bs-accent-hover: #2dd4bf;
    --bs-accent-soft: rgba(20, 184, 166, 0.14);
    --bs-accent-border: rgba(45, 212, 191, 0.4);
    --bs-accent-text: #042f2e;
    --bs-ring: rgba(20, 184, 166, 0.32);
    --bs-danger: #f87171;
    --bs-danger-bg: rgba(248, 113, 113, 0.12);
    --bs-danger-border: rgba(248, 113, 113, 0.34);
    --bs-warn: #fbbf24;
    --bs-info: #60a5fa;
    --bs-success: #34d399;
    --bs-success-bg: rgba(52, 211, 153, 0.12);
    --bs-success-border: rgba(52, 211, 153, 0.32);
    --bs-shadow-panel: -18px 0 56px rgba(2, 6, 23, 0.62);
    --bs-shadow-trigger: -6px 10px 28px rgba(2, 6, 23, 0.5);
    --bs-backdrop: rgba(2, 6, 23, 0.52);
    --bs-trigger-bg: rgba(15, 23, 42, 0.88);
    --bs-grid-dot: rgba(148, 163, 184, 0.2);
    --bs-header-bg: rgba(11, 15, 25, 0.94);
    --bs-footer-bg: rgba(15, 23, 42, 0.94);
  }
}

*, *::before, *::after {
  box-sizing: border-box;
}

/* Right-Docked Edge Trigger Handle */
.bs-trigger {
  position: fixed;
  z-index: 2147483645;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 8px 14px 8px 10px;
  border: 1px solid var(--bs-accent-border);
  border-inline-end: none;
  border-radius: 12px 0 0 12px;
  background: var(--bs-trigger-bg);
  backdrop-filter: blur(12px);
  color: var(--bs-text);
  font-family: inherit;
  font-size: 13px;
  font-weight: 600;
  letter-spacing: -0.01em;
  cursor: pointer;
  box-shadow: var(--bs-shadow-trigger);
  right: 0;
  bottom: max(20px, env(safe-area-inset-bottom, 0px));
}

.bs-trigger-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border-radius: 7px;
  background: linear-gradient(135deg, var(--bs-accent), #3b82f6);
  color: #ffffff;
  flex-shrink: 0;
}

.bs-trigger[data-corner="bottom_right"] { right: 0; bottom: max(20px, env(safe-area-inset-bottom, 0px)); left: auto; top: auto; }
.bs-trigger[data-corner="top_right"] { right: 0; top: max(20px, env(safe-area-inset-top, 0px)); left: auto; bottom: auto; }
.bs-trigger[data-corner="bottom_left"] {
  left: 0;
  bottom: max(20px, env(safe-area-inset-bottom, 0px));
  right: auto;
  top: auto;
  border-inline-end: 1px solid var(--bs-accent-border);
  border-inline-start: none;
  border-radius: 0 12px 12px 0;
  padding: 8px 10px 8px 14px;
}
.bs-trigger[data-corner="top_left"] {
  left: 0;
  top: max(20px, env(safe-area-inset-top, 0px));
  right: auto;
  bottom: auto;
  border-inline-end: 1px solid var(--bs-accent-border);
  border-inline-start: none;
  border-radius: 0 12px 12px 0;
  padding: 8px 10px 8px 14px;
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
.bs-mode-btn:focus-visible,
.bs-close-btn:focus-visible,
.bs-retake-btn:focus-visible,
.bs-input:focus-visible,
.bs-textarea:focus-visible,
.bs-select:focus-visible,
.bs-toggle input:focus-visible {
  outline: none;
  box-shadow: 0 0 0 3px var(--bs-ring);
}

/* Right-Docked Sidepanel (<dialog>) with Modern Top-Layer Animation */
dialog.bs-dialog {
  position: fixed;
  inset-block: 0;
  inset-inline-start: auto;
  inset-inline-end: 0;
  margin: 0;
  margin-inline-start: auto;
  width: min(440px, 100vw);
  max-width: 100vw;
  height: 100dvh;
  max-height: 100dvh;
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
  gap: 12px;
  padding: max(14px, env(safe-area-inset-top, 0px)) 20px 14px;
  border-bottom: 1px solid var(--bs-border);
  background: var(--bs-header-bg);
  flex-shrink: 0;
}

.bs-brand {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}

.bs-brand-mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 34px;
  border-radius: 10px;
  background: linear-gradient(135deg, var(--bs-accent), #3b82f6);
  color: #ffffff;
  flex-shrink: 0;
  box-shadow: 0 4px 12px rgba(20, 184, 166, 0.28);
}

.bs-title {
  margin: 0;
  font-size: 16px;
  font-weight: 700;
  letter-spacing: -0.02em;
  line-height: 1.2;
}

.bs-subtitle {
  margin: 2px 0 0;
  font-size: 12px;
  color: var(--bs-muted);
  line-height: 1.3;
}

.bs-close-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  border: 1px solid var(--bs-border);
  border-radius: 8px;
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
  scrollbar-width: thin;
  padding: 18px 20px;
  display: flex;
  flex-direction: column;
  gap: 16px;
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

/* Segmented Capture Control */
.bs-modes {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 4px;
  padding: 4px;
  border: 1px solid var(--bs-border);
  border-radius: 10px;
  background: var(--bs-bg-elevated);
}

.bs-mode-btn {
  display: inline-flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 8px 6px;
  border: 1px solid transparent;
  border-radius: 7px;
  background: transparent;
  color: var(--bs-text-secondary);
  font-family: inherit;
  font-size: 11.5px;
  font-weight: 600;
  cursor: pointer;
  transition: background-color 0.14s ease, color 0.14s ease, border-color 0.14s ease;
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
  font-size: 12px;
  color: var(--bs-muted);
  line-height: 1.4;
}

/* Screenshot Preview Card */
.bs-preview {
  position: relative;
  min-height: 148px;
  max-height: 210px;
  border: 1px solid var(--bs-border);
  border-radius: 12px;
  background-color: var(--bs-bg-elevated);
  background-image: radial-gradient(var(--bs-grid-dot) 1px, transparent 1px);
  background-size: 14px 14px;
  overflow: hidden;
  display: flex;
  align-items: center;
  justify-content: center;
}

.bs-preview-img {
  width: 100%;
  max-height: 210px;
  object-fit: contain;
  display: block;
}

.bs-preview-placeholder {
  font-size: 12px;
  color: var(--bs-muted);
  padding: 16px;
  text-align: center;
}

.bs-retake-btn {
  position: absolute;
  top: 8px;
  right: 8px;
  z-index: 2;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 5px 10px;
  border: 1px solid var(--bs-border-strong);
  border-radius: 8px;
  background: var(--bs-header-bg);
  backdrop-filter: blur(8px);
  color: var(--bs-text);
  font-family: inherit;
  font-size: 11.5px;
  font-weight: 600;
  cursor: pointer;
  transition: border-color 0.14s ease, background-color 0.14s ease;
}

.bs-retake-btn:hover {
  border-color: var(--bs-accent);
  background: var(--bs-surface);
}

.bs-overlay-layer {
  position: absolute;
  inset: 0;
  pointer-events: none;
}

.bs-overlay-marker {
  position: absolute;
  border: 2px solid #f59e0b;
  border-radius: 3px;
  background: rgba(245, 158, 11, 0.18);
  box-shadow: 0 0 0 2px rgba(245, 158, 11, 0.25);
}

/* Telemetry Summary Badges */
.bs-badges {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.bs-badge {
  flex: 1 1 auto;
  min-width: 72px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 6px 8px;
  border-radius: 8px;
  border: 1px solid var(--bs-border);
  background: var(--bs-bg-elevated);
  color: var(--bs-text-secondary);
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

.bs-badge[hidden],
.bs-toggle[hidden] {
  display: none;
}

.bs-badge[data-active="true"] {
  background: var(--bs-accent-soft);
  border-color: var(--bs-accent-border);
  color: var(--bs-accent);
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

/* Form Inputs */
.bs-fields {
  display: flex;
  flex-direction: column;
  gap: 12px;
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
.bs-textarea,
.bs-select {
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
.bs-textarea:focus,
.bs-select:focus {
  border-color: var(--bs-accent);
}

.bs-textarea {
  min-height: 88px;
  resize: vertical;
}

/* Accessible P1–P5 Priority Radiogroup (WCAG AA + non-color cues) */
.bs-priority-group {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  gap: 5px;
}

.bs-priority-btn {
  display: inline-flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
  padding: 7px 4px;
  border: 1.5px solid var(--bs-border-strong);
  border-radius: 9px;
  background: var(--bs-bg-elevated);
  color: var(--bs-text-secondary);
  font-family: inherit;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
  line-height: 1.15;
  transition: border-color 0.14s ease, background-color 0.14s ease, color 0.14s ease;
}

.bs-priority-code {
  font-size: 12px;
  font-weight: 800;
  letter-spacing: -0.01em;
}

.bs-priority-name {
  font-size: 10px;
  font-weight: 600;
}

.bs-priority-btn:focus-visible {
  outline: 2px solid var(--bs-accent);
  outline-offset: 2px;
}

.bs-priority-btn[data-priority="p1"][aria-checked="true"],
.bs-priority-desc[data-priority="p1"] {
  background: #fef2f2;
  border-color: #b91c1c;
  color: #7f1d1d;
}
.bs-priority-btn[data-priority="p2"][aria-checked="true"],
.bs-priority-desc[data-priority="p2"] {
  background: #fff7ed;
  border-color: #c2410c;
  color: #7c2d12;
}
.bs-priority-btn[data-priority="p3"][aria-checked="true"],
.bs-priority-desc[data-priority="p3"] {
  background: #fefce8;
  border-color: #a16207;
  color: #713f12;
}
.bs-priority-btn[data-priority="p4"][aria-checked="true"],
.bs-priority-desc[data-priority="p4"] {
  background: #eff6ff;
  border-color: #1d4ed8;
  color: #1e3a8a;
}
.bs-priority-btn[data-priority="p5"][aria-checked="true"],
.bs-priority-desc[data-priority="p5"] {
  background: #f1f5f9;
  border-color: #475569;
  color: #1e293b;
}

:host([data-theme="dark"]) .bs-priority-btn[data-priority="p1"][aria-checked="true"],
:host([data-theme="dark"]) .bs-priority-desc[data-priority="p1"] {
  background: rgba(185, 28, 28, 0.24);
  border-color: #f87171;
  color: #fecaca;
}
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p2"][aria-checked="true"],
:host([data-theme="dark"]) .bs-priority-desc[data-priority="p2"] {
  background: rgba(194, 65, 12, 0.24);
  border-color: #fb923c;
  color: #fed7aa;
}
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p3"][aria-checked="true"],
:host([data-theme="dark"]) .bs-priority-desc[data-priority="p3"] {
  background: rgba(161, 98, 7, 0.24);
  border-color: #facc15;
  color: #fef08a;
}
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p4"][aria-checked="true"],
:host([data-theme="dark"]) .bs-priority-desc[data-priority="p4"] {
  background: rgba(29, 78, 216, 0.26);
  border-color: #60a5fa;
  color: #bfdbfe;
}
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p5"][aria-checked="true"],
:host([data-theme="dark"]) .bs-priority-desc[data-priority="p5"] {
  background: rgba(71, 85, 105, 0.34);
  border-color: #94a3b8;
  color: #e2e8f0;
}

@media (prefers-color-scheme: dark) {
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p1"][aria-checked="true"],
  :host([data-theme="auto"]) .bs-priority-desc[data-priority="p1"] {
    background: rgba(185, 28, 28, 0.24);
    border-color: #f87171;
    color: #fecaca;
  }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p2"][aria-checked="true"],
  :host([data-theme="auto"]) .bs-priority-desc[data-priority="p2"] {
    background: rgba(194, 65, 12, 0.24);
    border-color: #fb923c;
    color: #fed7aa;
  }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p3"][aria-checked="true"],
  :host([data-theme="auto"]) .bs-priority-desc[data-priority="p3"] {
    background: rgba(161, 98, 7, 0.24);
    border-color: #facc15;
    color: #fef08a;
  }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p4"][aria-checked="true"],
  :host([data-theme="auto"]) .bs-priority-desc[data-priority="p4"] {
    background: rgba(29, 78, 216, 0.26);
    border-color: #60a5fa;
    color: #bfdbfe;
  }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p5"][aria-checked="true"],
  :host([data-theme="auto"]) .bs-priority-desc[data-priority="p5"] {
    background: rgba(71, 85, 105, 0.34);
    border-color: #94a3b8;
    color: #e2e8f0;
  }
}

.bs-priority-desc {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 8px 10px;
  border: 1px solid var(--bs-border-strong);
  border-radius: 9px;
  font-size: 12px;
  line-height: 1.35;
}

.bs-priority-desc strong {
  font-weight: 700;
}

@media (forced-colors: active) {
  .bs-priority-btn[aria-checked="true"] {
    outline: 2px solid Highlight;
    outline-offset: -2px;
  }
  .bs-priority-desc {
    border: 2px solid CanvasText;
  }
}

.bs-priority-btn:hover {
  border-color: var(--bs-accent);
}

/* Diagnostics Card Toggles */
.bs-toggles {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.bs-toggle {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 9px 11px;
  border: 1px solid var(--bs-border);
  border-radius: 9px;
  background: var(--bs-bg-elevated);
  font-size: 12.5px;
  font-weight: 500;
  color: var(--bs-text-secondary);
  cursor: pointer;
  user-select: none;
  transition: border-color 0.14s ease, background-color 0.14s ease, color 0.14s ease;
}

.bs-toggle:hover {
  border-color: var(--bs-border-strong);
  color: var(--bs-text);
}

.bs-toggle:has(input:checked) {
  border-color: var(--bs-accent-border);
  background: var(--bs-accent-soft);
  color: var(--bs-text);
}

.bs-toggle input {
  width: 15px;
  height: 15px;
  margin: 0;
  accent-color: var(--bs-accent);
  cursor: pointer;
  flex-shrink: 0;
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
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 20px max(14px, env(safe-area-inset-bottom, 0px));
  border-top: 1px solid var(--bs-border);
  background: var(--bs-footer-bg);
  flex-shrink: 0;
}

.bs-footer-hint {
  font-size: 11.5px;
  color: var(--bs-muted);
}

.bs-footer-actions {
  display: inline-flex;
  align-items: center;
  gap: 8px;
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

/* Floating Confirmation Toast */
.bs-toast {
  position: fixed;
  right: 16px;
  bottom: calc(68px + env(safe-area-inset-bottom, 0px));
  z-index: 2147483646;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  max-width: min(360px, calc(100vw - 32px));
  padding: 10px 14px;
  border-radius: 10px;
  border: 1px solid var(--bs-success-border);
  background: var(--bs-trigger-bg);
  backdrop-filter: blur(12px);
  color: var(--bs-text);
  font-size: 13px;
  font-weight: 600;
  box-shadow: var(--bs-shadow-trigger);
  pointer-events: auto;
}

.bs-toast[hidden] {
  display: none;
}

.bs-toast-icon {
  color: var(--bs-success);
  display: inline-flex;
  align-items: center;
  flex-shrink: 0;
}

@media (pointer: coarse) {
  .bs-trigger,
  .bs-close-btn,
  .bs-btn,
  .bs-mode-btn,
  .bs-priority-btn,
  .bs-retake-btn,
  .bs-toggle,
  .bs-input,
  .bs-select {
    min-height: 44px;
  }
  .bs-close-btn {
    min-width: 44px;
  }
}

@media (max-width: 640px) {
  .bs-header,
  .bs-body,
  .bs-footer {
    padding-inline: 14px;
  }
  .bs-input,
  .bs-textarea,
  .bs-select {
    font-size: 16px;
  }
  .bs-priority-name {
    display: none;
  }
  .bs-footer {
    justify-content: flex-end;
  }
  .bs-footer-hint {
    display: none;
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
    corner = WidgetCorner.BottomRight;
    theme = WidgetTheme.Auto;
    triggerLabel = 'Report Bug';
    parsedHotkey = parseHotkey('Ctrl+Shift+B');
    captureMode = WidgetCaptureMode.FullViewport;
    selectedPriority = BugPriority.P3;
    hostProfile = null;
    captureTarget;
    previewScreenshot;
    previewObjectUrl = null;
    submitting = false;
    triggerBtn;
    triggerTextSpan;
    dialogEl;
    subtitleEl;
    profileStripEl;
    profileSummaryEl;
    profileChipsEl;
    modeButtons = new Map();
    modeHint;
    previewImg;
    previewPlaceholder;
    overlayLayer;
    objectsBadge;
    logsBadge;
    networkBadge;
    canvasBadge;
    wasmBadge;
    formEl;
    titleInput;
    descriptionInput;
    priorityButtons = new Map();
    priorityDescEl;
    includeScreenshotCheckbox;
    includeCssLabel;
    includeCssCheckbox;
    includeLogsCheckbox;
    includeNetworkCheckbox;
    includeWasmLabel;
    includeWasmCheckbox;
    statusRegion;
    submitBtn;
    toastEl;
    toastTextSpan;
    toastTimer = null;
    handleGlobalKeydown = (event) => {
        if (matchesHotkey(event, this.parsedHotkey)) {
            event.preventDefault();
            if (this.isDialogOpen()) {
                this.close();
            }
            else {
                void this.open();
            }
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
        this.revokePreviewUrl();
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
        this.corner = config.corner ?? WidgetCorner.BottomRight;
        this.theme = config.theme ?? WidgetTheme.Auto;
        this.triggerLabel = config.label ?? 'Report Bug';
        this.parsedHotkey = parseHotkey(config.hotkey ?? 'Ctrl+Shift+B');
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
    setPriority(priority) {
        this.selectedPriority = priority;
        const meta = BUG_PRIORITY_META[priority];
        for (const [btnPriority, btn] of this.priorityButtons.entries()) {
            const checked = btnPriority === priority;
            btn.setAttribute('aria-checked', checked ? 'true' : 'false');
            btn.setAttribute('tabindex', checked ? '0' : '-1');
        }
        this.priorityDescEl.setAttribute('data-priority', priority);
        const doc = this.ownerDocument;
        this.priorityDescEl.replaceChildren();
        const icon = createPriorityShapeSvg(doc, meta.shape, 15);
        icon.style.flexShrink = '0';
        icon.style.marginTop = '1px';
        const textWrap = doc.createElement('span');
        const strong = doc.createElement('strong');
        strong.textContent = `${meta.code} · ${meta.label}: `;
        const desc = doc.createTextNode(meta.description);
        textWrap.append(strong, desc);
        this.priorityDescEl.append(icon, textWrap);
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
        this.renderOverlayMarkers();
        this.refreshBadges();
    }
    setCaptureMode(mode) {
        this.captureMode = mode;
        for (const [buttonMode, button] of this.modeButtons.entries()) {
            button.setAttribute('aria-pressed', buttonMode === mode ? 'true' : 'false');
        }
        this.modeHint.textContent = getModeHintForProfile(mode, this.hostProfile) || MODE_HINTS[mode];
        if (mode === WidgetCaptureMode.FullViewport) {
            this.captureTarget = {
                kind: CaptureTargetKind.FullViewport,
                objects: [],
            };
            this.renderOverlayMarkers();
            this.refreshBadges();
        }
    }
    isDialogOpen() {
        return this.dialogEl.open || this.dialogEl.hasAttribute('open');
    }
    async open() {
        this.clearToast();
        this.setStatus('', 'progress');
        this.refreshHostProfile();
        if (typeof this.dialogEl.showModal === 'function') {
            if (!this.dialogEl.open) {
                this.dialogEl.showModal();
            }
        }
        else {
            this.dialogEl.setAttribute('open', '');
        }
        this.refreshBadges();
        await this.refreshPreview();
    }
    close() {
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
        this.revokePreviewUrl();
        if (this.ownsClient && this.client) {
            this.client.destroy();
        }
        this.client = null;
        this.ownsClient = false;
        this.remove();
    }
    revokePreviewUrl() {
        if (this.previewObjectUrl &&
            typeof URL !== 'undefined' &&
            typeof URL.revokeObjectURL === 'function') {
            URL.revokeObjectURL(this.previewObjectUrl);
        }
        this.previewObjectUrl = null;
    }
    setStatus(message, kind) {
        this.statusRegion.textContent = message;
        this.statusRegion.setAttribute('data-kind', kind);
    }
    showToast(message) {
        this.clearToast();
        this.toastTextSpan.textContent = message;
        this.toastEl.hidden = false;
        this.toastTimer = setTimeout(() => {
            this.toastEl.hidden = true;
            this.toastTimer = null;
        }, 4500);
    }
    clearToast() {
        if (this.toastTimer !== null) {
            clearTimeout(this.toastTimer);
            this.toastTimer = null;
        }
        if (this.toastEl) {
            this.toastEl.hidden = true;
        }
    }
    refreshHostProfile() {
        if (!this.client) {
            this.hostProfile = null;
            return;
        }
        const profile = this.client.getHostAppProfile(this.ownerDocument);
        this.hostProfile = profile;
        this.subtitleEl.textContent = getSubtitleForProfile(profile);
        this.profileSummaryEl.textContent = profile.summary;
        const doc = this.ownerDocument;
        this.profileChipsEl.replaceChildren();
        for (const chipLabel of getCapabilityChips(profile)) {
            const chip = doc.createElement('span');
            chip.className = 'bs-cap-chip';
            chip.textContent = chipLabel;
            this.profileChipsEl.appendChild(chip);
        }
        const hasCss = profile.capabilities.includes(AppCapability.ComputedCss);
        const hasWasm = profile.capabilities.includes(AppCapability.WasmRuntime);
        const canvasCount = profile.canvases?.length ?? 0;
        this.includeCssLabel.hidden = !hasCss;
        if (!hasCss) {
            this.includeCssCheckbox.checked = false;
        }
        this.includeWasmLabel.hidden = !hasWasm;
        this.wasmBadge.hidden = !hasWasm;
        if (!hasWasm) {
            this.includeWasmCheckbox.checked = false;
        }
        else if (hasWasm && !this.includeWasmCheckbox.dataset['userToggled']) {
            this.includeWasmCheckbox.checked = true;
        }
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
        const objectCount = this.captureTarget?.objects.length ?? 0;
        const logCount = this.client?.getAppLogs().length ?? 0;
        const netCount = this.client?.getNetworkLogs().length ?? 0;
        const hasWasm = this.hostProfile?.capabilities.includes(AppCapability.WasmRuntime) ?? false;
        const wasmCount = hasWasm ? (this.client?.getWasmDiagnostics().modules.length ?? 0) : 0;
        this.objectsBadge.textContent = `Objects: ${objectCount}`;
        this.objectsBadge.setAttribute('data-active', objectCount > 0 ? 'true' : 'false');
        this.logsBadge.textContent = `Logs: ${logCount}`;
        this.logsBadge.setAttribute('data-active', logCount > 0 ? 'true' : 'false');
        this.networkBadge.textContent = `Network: ${netCount}`;
        this.networkBadge.setAttribute('data-active', netCount > 0 ? 'true' : 'false');
        this.wasmBadge.hidden = !hasWasm;
        if (hasWasm) {
            this.wasmBadge.textContent = `WASM: ${wasmCount}`;
            this.wasmBadge.setAttribute('data-active', wasmCount > 0 ? 'true' : 'false');
        }
    }
    async refreshPreview() {
        if (!this.client) {
            return;
        }
        try {
            const shot = await this.client.captureScreenshot({
                crop: this.captureTarget?.boundingBox,
            });
            this.previewScreenshot = shot;
            this.revokePreviewUrl();
            if (typeof URL !== 'undefined' && typeof URL.createObjectURL === 'function') {
                this.previewObjectUrl = URL.createObjectURL(shot.blob);
                this.previewImg.src = this.previewObjectUrl;
                this.previewImg.hidden = false;
                this.previewPlaceholder.hidden = true;
            }
            this.renderOverlayMarkers();
        }
        catch {
            this.previewImg.hidden = true;
            this.previewPlaceholder.hidden = false;
        }
    }
    renderOverlayMarkers() {
        const doc = this.ownerDocument;
        this.overlayLayer.replaceChildren();
        const objects = this.captureTarget?.objects ?? [];
        if (objects.length === 0) {
            return;
        }
        const viewportWidth = typeof window !== 'undefined' && window.innerWidth > 0 ? window.innerWidth : 1280;
        const viewportHeight = typeof window !== 'undefined' && window.innerHeight > 0 ? window.innerHeight : 720;
        for (const obj of objects) {
            const box = obj.boundingBox;
            if (!box) {
                continue;
            }
            const marker = doc.createElement('div');
            marker.className = 'bs-overlay-marker';
            marker.title = obj.label ?? obj.selector ?? obj.id;
            marker.style.left = `${Math.max(0, Math.min(100, (box.x / viewportWidth) * 100))}%`;
            marker.style.top = `${Math.max(0, Math.min(100, (box.y / viewportHeight) * 100))}%`;
            marker.style.width = `${Math.max(1, Math.min(100, (box.width / viewportWidth) * 100))}%`;
            marker.style.height = `${Math.max(1, Math.min(100, (box.height / viewportHeight) * 100))}%`;
            this.overlayLayer.appendChild(marker);
        }
    }
    async triggerInteractivePick(mode) {
        this.setCaptureMode(mode);
        if (!this.client || mode === WidgetCaptureMode.FullViewport) {
            return;
        }
        this.close();
        const pickerMode = mode === WidgetCaptureMode.GroupMarquee ? PickerMode.Marquee : PickerMode.Single;
        const includeCss = !this.includeCssLabel.hidden && this.includeCssCheckbox.checked;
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
            this.setStatus('Please enter a short bug title before submitting.', 'error');
            this.titleInput.focus();
            return;
        }
        const priority = this.selectedPriority;
        const severity = priorityToSeverity(priority);
        const hasWasm = this.hostProfile?.capabilities.includes(AppCapability.WasmRuntime) ?? false;
        this.submitting = true;
        this.submitBtn.disabled = true;
        try {
            const result = await this.client.captureAndSubmit({
                title,
                description,
                priority,
                severity,
                captureTarget: this.captureTarget,
                includeScreenshot: this.includeScreenshotCheckbox.checked,
                includeAppLogs: this.includeLogsCheckbox.checked,
                includeNetworkLogs: this.includeNetworkCheckbox.checked,
                includeWasmDiagnostics: hasWasm && this.includeWasmCheckbox.checked,
                screenshot: this.previewScreenshot,
                onProgress: (stage, detail) => {
                    if (stage === SubmissionStage.Failed) {
                        this.setStatus(detail ?? 'Submission failed.', 'error');
                    }
                    else if (stage === SubmissionStage.Completed) {
                        this.setStatus(`Submitted! Bug ID: ${detail ?? ''}`, 'success');
                    }
                    else {
                        this.setStatus(detail ?? `Status: ${stage}`, 'progress');
                    }
                },
            });
            this.setStatus(`Submitted! Bug ID: ${result.bugId}`, 'success');
            this.titleInput.value = '';
            this.descriptionInput.value = '';
            this.setPriority(BugPriority.P3);
            this.setCaptureMode(WidgetCaptureMode.FullViewport);
            this.onSubmitted?.(result);
            this.close();
            this.showToast(`Submitted! Bug ID: ${result.bugId}`);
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
        // Header
        const header = doc.createElement('header');
        header.className = 'bs-header';
        const brand = doc.createElement('div');
        brand.className = 'bs-brand';
        const brandMark = doc.createElement('span');
        brandMark.className = 'bs-brand-mark';
        brandMark.appendChild(createBugSvgIcon(doc, 18));
        const titleWrap = doc.createElement('div');
        const heading = doc.createElement('h1');
        heading.id = 'bs-dialog-title';
        heading.className = 'bs-title';
        heading.textContent = 'Report a Bug';
        this.subtitleEl = doc.createElement('p');
        this.subtitleEl.className = 'bs-subtitle';
        this.subtitleEl.textContent = 'Live screenshot, logs & diagnostics snapshot';
        titleWrap.append(heading, this.subtitleEl);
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
        const body = doc.createElement('div');
        body.className = 'bs-body';
        // 0. Detected App Capability Profile Strip
        this.profileStripEl = doc.createElement('div');
        this.profileStripEl.className = 'bs-profile-strip';
        this.profileStripEl.setAttribute('data-testid', 'bs-profile-strip');
        this.profileSummaryEl = doc.createElement('span');
        this.profileSummaryEl.className = 'bs-profile-label';
        this.profileSummaryEl.textContent = 'Web · Detecting capabilities...';
        this.profileChipsEl = doc.createElement('div');
        this.profileChipsEl.style.display = 'flex';
        this.profileChipsEl.style.flexWrap = 'wrap';
        this.profileChipsEl.style.gap = '4px';
        this.profileStripEl.append(this.profileSummaryEl, this.profileChipsEl);
        // 1. Capture Mode Section
        const captureSection = doc.createElement('div');
        captureSection.className = 'bs-section';
        const captureLabel = doc.createElement('span');
        captureLabel.className = 'bs-section-label';
        captureLabel.textContent = 'Capture Scope';
        const modeBar = doc.createElement('div');
        modeBar.className = 'bs-modes';
        modeBar.setAttribute('role', 'group');
        modeBar.setAttribute('aria-label', 'Capture mode');
        const modeDefinitions = [
            [WidgetCaptureMode.FullViewport, 'Viewport'],
            [WidgetCaptureMode.PickObject, 'Pick Object'],
            [WidgetCaptureMode.GroupMarquee, 'Group'],
        ];
        for (const [mode, label] of modeDefinitions) {
            const btn = doc.createElement('button');
            btn.type = 'button';
            btn.className = 'bs-mode-btn';
            btn.setAttribute('data-mode', mode);
            btn.setAttribute('aria-pressed', mode === this.captureMode ? 'true' : 'false');
            btn.appendChild(createModeSvgIcon(doc, mode));
            const text = doc.createElement('span');
            text.textContent = label;
            btn.appendChild(text);
            btn.addEventListener('click', () => {
                void this.triggerInteractivePick(mode);
            });
            this.modeButtons.set(mode, btn);
            modeBar.appendChild(btn);
        }
        this.modeHint = doc.createElement('p');
        this.modeHint.className = 'bs-mode-hint';
        this.modeHint.textContent = MODE_HINTS[this.captureMode];
        captureSection.append(captureLabel, modeBar, this.modeHint);
        // 2. Screenshot Preview Card
        const previewBox = doc.createElement('div');
        previewBox.className = 'bs-preview';
        this.previewImg = doc.createElement('img');
        this.previewImg.className = 'bs-preview-img';
        this.previewImg.alt = 'Captured screenshot preview';
        this.previewImg.hidden = true;
        this.previewPlaceholder = doc.createElement('span');
        this.previewPlaceholder.className = 'bs-preview-placeholder';
        this.previewPlaceholder.textContent = 'Screenshot preview ready on capture';
        this.overlayLayer = doc.createElement('div');
        this.overlayLayer.className = 'bs-overlay-layer';
        const retakeBtn = doc.createElement('button');
        retakeBtn.type = 'button';
        retakeBtn.className = 'bs-retake-btn';
        retakeBtn.title = 'Refresh screenshot preview';
        retakeBtn.appendChild(createRefreshSvgIcon(doc));
        const retakeLabel = doc.createElement('span');
        retakeLabel.textContent = 'Retake';
        retakeBtn.appendChild(retakeLabel);
        retakeBtn.addEventListener('click', () => {
            void this.refreshPreview();
        });
        previewBox.append(this.previewImg, this.previewPlaceholder, this.overlayLayer, retakeBtn);
        // 3. Telemetry Summary Bar
        const badgesRow = doc.createElement('div');
        badgesRow.className = 'bs-badges';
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
        badgesRow.append(this.objectsBadge, this.logsBadge, this.networkBadge, this.canvasBadge, this.wasmBadge);
        // 4. Report Fields
        const fields = doc.createElement('div');
        fields.className = 'bs-fields';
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
        this.titleInput.placeholder = 'Briefly summarize the issue';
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
        const priorityField = doc.createElement('div');
        priorityField.className = 'bs-field';
        const priorityLabel = doc.createElement('span');
        priorityLabel.id = 'bs-priority-label';
        priorityLabel.className = 'bs-label';
        priorityLabel.textContent = 'Priority (P1 Critical – P5 Trivial)';
        const priorityGroup = doc.createElement('div');
        priorityGroup.className = 'bs-priority-group';
        priorityGroup.setAttribute('role', 'radiogroup');
        priorityGroup.setAttribute('aria-labelledby', 'bs-priority-label');
        for (const prio of BUG_PRIORITY_ORDER) {
            const meta = BUG_PRIORITY_META[prio];
            const btn = doc.createElement('button');
            btn.type = 'button';
            btn.className = 'bs-priority-btn';
            btn.setAttribute('role', 'radio');
            btn.setAttribute('data-priority', prio);
            btn.setAttribute('aria-label', `${meta.code} ${meta.label}: ${meta.description}`);
            btn.setAttribute('aria-checked', prio === this.selectedPriority ? 'true' : 'false');
            btn.setAttribute('tabindex', prio === this.selectedPriority ? '0' : '-1');
            btn.appendChild(createPriorityShapeSvg(doc, meta.shape, 14));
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
        priorityField.append(priorityLabel, priorityGroup, this.priorityDescEl);
        fields.append(titleField, descField, priorityField);
        // 5. Diagnostic Attachments Section
        const diagSection = doc.createElement('div');
        diagSection.className = 'bs-section';
        const diagLabel = doc.createElement('span');
        diagLabel.className = 'bs-section-label';
        diagLabel.textContent = 'Include Diagnostics';
        const togglesGrid = doc.createElement('div');
        togglesGrid.className = 'bs-toggles';
        const makeToggle = (id, labelText) => {
            const wrapper = doc.createElement('label');
            wrapper.className = 'bs-toggle';
            const checkbox = doc.createElement('input');
            checkbox.id = id;
            checkbox.type = 'checkbox';
            checkbox.checked = true;
            const span = doc.createElement('span');
            span.textContent = labelText;
            wrapper.append(checkbox, span);
            togglesGrid.appendChild(wrapper);
            return { wrapper, checkbox };
        };
        this.includeScreenshotCheckbox = makeToggle('bs-attach-screenshot', 'Screenshot').checkbox;
        const cssToggle = makeToggle('bs-attach-css', 'Computed CSS');
        this.includeCssLabel = cssToggle.wrapper;
        this.includeCssCheckbox = cssToggle.checkbox;
        this.includeLogsCheckbox = makeToggle('bs-attach-logs', 'App Logs').checkbox;
        this.includeNetworkCheckbox = makeToggle('bs-attach-network', 'Network Logs').checkbox;
        const wasmToggle = makeToggle('bs-attach-wasm', 'WASM Diagnostics');
        this.includeWasmLabel = wasmToggle.wrapper;
        this.includeWasmCheckbox = wasmToggle.checkbox;
        this.includeWasmCheckbox.addEventListener('change', () => {
            this.includeWasmCheckbox.dataset['userToggled'] = 'true';
        });
        this.includeWasmLabel.hidden = true;
        this.includeWasmCheckbox.checked = false;
        diagSection.append(diagLabel, togglesGrid);
        this.statusRegion = doc.createElement('div');
        this.statusRegion.className = 'bs-status';
        this.statusRegion.setAttribute('role', 'status');
        this.statusRegion.setAttribute('aria-live', 'polite');
        body.append(this.profileStripEl, captureSection, previewBox, badgesRow, fields, diagSection, this.statusRegion);
        // Sticky Footer
        const footer = doc.createElement('footer');
        footer.className = 'bs-footer';
        const footerHint = doc.createElement('span');
        footerHint.className = 'bs-footer-hint';
        footerHint.textContent = 'Esc to close';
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
        const submitText = doc.createElement('span');
        submitText.textContent = 'Submit Bug';
        this.submitBtn.appendChild(submitText);
        footerActions.append(cancelBtn, this.submitBtn);
        footer.append(footerHint, footerActions);
        this.formEl.append(body, footer);
        this.dialogEl.append(header, this.formEl);
        this.toastEl = doc.createElement('div');
        this.toastEl.className = 'bs-toast';
        this.toastEl.setAttribute('role', 'status');
        this.toastEl.setAttribute('aria-live', 'polite');
        this.toastEl.hidden = true;
        const toastIcon = doc.createElement('span');
        toastIcon.className = 'bs-toast-icon';
        toastIcon.appendChild(createCheckSvgIcon(doc));
        this.toastTextSpan = doc.createElement('span');
        this.toastEl.append(toastIcon, this.toastTextSpan);
        if (fallbackStyleEl) {
            this.shadow.replaceChildren(fallbackStyleEl, this.triggerBtn, this.dialogEl, this.toastEl);
        }
        else {
            this.shadow.replaceChildren(this.triggerBtn, this.dialogEl, this.toastEl);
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
