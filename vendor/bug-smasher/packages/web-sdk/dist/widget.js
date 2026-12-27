import { WIDGET_STYLES } from './widget-styles.js';
import { AppCapability, AppParadigm, BUG_PRIORITY_ORDER, BugPriority, CaptureTargetKind, getPriorityMeta, PriorityShape, ReportSource, ReportType, WidgetCorner, WidgetTheme, priorityToSeverity, } from '@bug-smasher/shared/core';
import { BugSmasherClient, MAX_ATTACHED_IMAGES, SubmissionStage, resolveSafeDashboardUrl, validateAttachedImage, } from './client.js';
import { FULL_PAGE_OBJECT_ID, PickerMode, computeUnionBoundingBox, describeFullPageElement, } from './object-picker.js';
export const BUG_SMASHER_WIDGET_TAG = 'bug-smasher-widget';
export const DEFAULT_TOAST_DURATION_MS = 8000;
export var WidgetCaptureMode;
(function (WidgetCaptureMode) {
    WidgetCaptureMode["FullViewport"] = "full_viewport";
    WidgetCaptureMode["PickObject"] = "pick_object";
    WidgetCaptureMode["GroupMarquee"] = "group_marquee";
})(WidgetCaptureMode || (WidgetCaptureMode = {}));
const MAX_WIDGET_CAPTURE_OBJECTS = 200;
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
    const isNative = profile?.paradigm === AppParadigm.NativeWindowsEgui ||
        profile?.paradigm === AppParadigm.NativeAndroidEgui;
    if (mode === null) {
        if (isNative) {
            return 'Optional: capture the full window context, or submit directly with screenshot & logs.';
        }
        if (hasWebGl) {
            return 'Optional: select Full Frame, pick multiple 3D/HUD items, or drag multiple regions.';
        }
        return 'Optional: select Full Page, pick multiple elements, or drag multiple regions.';
    }
    if (mode === WidgetCaptureMode.FullViewport) {
        if (isNative) {
            return 'Attaches full-frame capture context alongside screenshot and diagnostics.';
        }
        return 'Captures <html> DOM selector, attributes & computed CSS (at most one Full Page entry).';
    }
    if (mode === WidgetCaptureMode.PickObject) {
        if (hasWebGl) {
            return 'Pick one or more HUD DOM elements (with computed CSS) or 3D WebGL/WebGPU scene objects.';
        }
        if (hasCanvas2d) {
            return 'Pick one or more DOM elements (with computed CSS) or 2D chart canvases.';
        }
        return 'Pick one or more UI elements to capture their DOM selector, attributes, and computed CSS.';
    }
    if (hasWebGl) {
        return 'Drag one or more selection boxes across DOM controls or 3D scene objects.';
    }
    return 'Drag one or more selection boxes across UI elements to capture them together with CSS.';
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
function formatTriggerAriaLabel(visibleLabel) {
    const trimmed = visibleLabel.trim();
    if (!trimmed) {
        return 'Open Bug Smasher report panel';
    }
    return `${trimmed} — open Bug Smasher report panel`;
}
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
    captureMode = null;
    selectedFullPage = false;
    fullPageDescriptor = null;
    selectedElements = [];
    selectedRegions = [];
    regionCounter = 0;
    highlightTimer = null;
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
        this.clearHighlightTimer();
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
        this.triggerBtn.setAttribute('aria-label', formatTriggerAriaLabel(this.triggerLabel));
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
        let changed = false;
        if (this.selectedFullPage && this.fullPageDescriptor?.id === objectId) {
            this.selectedFullPage = false;
            this.fullPageDescriptor = null;
            changed = true;
        }
        const nextElements = this.selectedElements.filter((obj) => obj.id !== objectId);
        if (nextElements.length !== this.selectedElements.length) {
            this.selectedElements = nextElements;
            changed = true;
        }
        const nextRegions = this.selectedRegions.filter((region) => region.id !== objectId);
        if (nextRegions.length !== this.selectedRegions.length) {
            this.selectedRegions = nextRegions;
            changed = true;
        }
        else {
            for (const region of this.selectedRegions) {
                const filtered = region.objects.filter((obj) => obj.id !== objectId);
                if (filtered.length !== region.objects.length) {
                    region.objects = filtered;
                    changed = true;
                }
            }
        }
        if (!changed) {
            return;
        }
        if ((this.captureMode === WidgetCaptureMode.FullViewport && !this.selectedFullPage) ||
            (this.captureMode === WidgetCaptureMode.PickObject && this.selectedElements.length === 0) ||
            (this.captureMode === WidgetCaptureMode.GroupMarquee && this.selectedRegions.length === 0)) {
            if (this.selectedElements.length > 0) {
                this.captureMode = WidgetCaptureMode.PickObject;
            }
            else if (this.selectedRegions.length > 0) {
                this.captureMode = WidgetCaptureMode.GroupMarquee;
            }
            else if (this.selectedFullPage) {
                this.captureMode = WidgetCaptureMode.FullViewport;
            }
            else {
                this.captureMode = null;
            }
        }
        this.rebuildCaptureTarget();
        this.syncModeButtons();
        this.refreshBadges();
    }
    clearSelections() {
        this.selectedFullPage = false;
        this.fullPageDescriptor = null;
        this.selectedElements = [];
        this.selectedRegions = [];
        this.regionCounter = 0;
        this.captureMode = null;
        this.captureTarget = undefined;
        this.clearHighlightTimer();
        this.syncModeButtons();
        this.refreshBadges();
    }
    isFullPageSelected() {
        return this.selectedFullPage;
    }
    getSelectedRegions() {
        return this.selectedRegions.map((region) => ({
            ...region,
            objects: [...region.objects],
        }));
    }
    selectFullPage() {
        const specs = getCaptureModeSpecs(this.hostProfile);
        const fullSpec = specs.find((spec) => spec.mode === WidgetCaptureMode.FullViewport);
        const fullLabel = fullSpec?.label ?? 'Full Page';
        const includeCss = this.hostProfile?.capabilities.includes(AppCapability.ComputedCss) ?? true;
        const isNative = this.hostProfile?.paradigm === AppParadigm.NativeWindowsEgui ||
            this.hostProfile?.paradigm === AppParadigm.NativeAndroidEgui;
        const captured = isNative
            ? null
            : this.client
                ? this.client.getObjectPicker().captureFullPage(this.ownerDocument, includeCss, fullLabel)
                : describeFullPageElement(this.ownerDocument, {
                    includeComputedStyles: includeCss,
                    label: fullLabel,
                });
        const descriptor = captured ?? {
            id: FULL_PAGE_OBJECT_ID,
            kind: CaptureTargetKind.FullViewport,
            label: fullLabel,
            attributes: {},
        };
        const wasAlreadySelected = this.selectedFullPage;
        this.selectedFullPage = true;
        this.fullPageDescriptor = descriptor;
        this.captureMode = WidgetCaptureMode.FullViewport;
        this.rebuildCaptureTarget();
        this.syncModeButtons();
        this.refreshBadges();
        if (wasAlreadySelected) {
            this.focusFullPageChip();
        }
        return descriptor;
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
        this.selectedRegions = [];
        this.regionCounter = 0;
        if (!target || target.objects.length === 0) {
            this.selectedFullPage = false;
            this.fullPageDescriptor = null;
            this.selectedElements = [];
            this.captureTarget = target;
        }
        else {
            let fullPage = null;
            const elements = [];
            for (const obj of target.objects) {
                if (obj.kind === CaptureTargetKind.FullViewport) {
                    if (!fullPage) {
                        fullPage = obj;
                    }
                }
                else {
                    elements.push(obj);
                }
            }
            this.selectedFullPage = fullPage !== null;
            this.fullPageDescriptor = fullPage;
            this.selectedElements = elements;
            this.captureTarget = target;
        }
        this.syncModeButtons();
        this.refreshBadges();
    }
    setCaptureMode(mode) {
        if (mode === WidgetCaptureMode.FullViewport) {
            this.selectFullPage();
            return;
        }
        this.captureMode = mode;
        this.syncModeButtons();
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
        this.clearHighlightTimer();
        this.clearToast();
        if (this.ownsClient && this.client) {
            this.client.destroy();
        }
        this.client = null;
        this.ownsClient = false;
        this.remove();
    }
    clearHighlightTimer() {
        if (this.highlightTimer !== null) {
            clearTimeout(this.highlightTimer);
            this.highlightTimer = null;
        }
    }
    focusFullPageChip() {
        const chip = this.capturedItemsEl?.querySelector('[data-selection-kind="full_page"]');
        if (!chip) {
            return;
        }
        this.clearHighlightTimer();
        chip.setAttribute('data-highlighted', 'true');
        if (typeof chip.scrollIntoView === 'function') {
            chip.scrollIntoView({ block: 'nearest' });
        }
        chip.focus();
        this.highlightTimer = setTimeout(() => {
            chip.removeAttribute('data-highlighted');
            this.highlightTimer = null;
        }, 900);
    }
    syncModeButtons() {
        for (const [buttonMode, button] of this.modeButtons.entries()) {
            let pressed = false;
            if (buttonMode === WidgetCaptureMode.FullViewport) {
                pressed = this.selectedFullPage;
            }
            else if (buttonMode === WidgetCaptureMode.PickObject) {
                pressed =
                    this.selectedElements.length > 0 || this.captureMode === WidgetCaptureMode.PickObject;
            }
            else if (buttonMode === WidgetCaptureMode.GroupMarquee) {
                pressed =
                    this.selectedRegions.length > 0 || this.captureMode === WidgetCaptureMode.GroupMarquee;
            }
            button.setAttribute('aria-pressed', pressed ? 'true' : 'false');
        }
        if (this.modeHint) {
            this.modeHint.textContent = getModeHintForProfile(this.captureMode, this.hostProfile);
        }
    }
    rebuildCaptureTarget() {
        const hasAny = this.selectedFullPage || this.selectedElements.length > 0 || this.selectedRegions.length > 0;
        if (!hasAny) {
            this.captureTarget = undefined;
            return;
        }
        const objects = [];
        const seenIds = new Set();
        const pushUnique = (descriptor) => {
            if (objects.length >= MAX_WIDGET_CAPTURE_OBJECTS || seenIds.has(descriptor.id)) {
                return;
            }
            seenIds.add(descriptor.id);
            objects.push(descriptor);
        };
        if (this.selectedFullPage && this.fullPageDescriptor) {
            pushUnique(this.fullPageDescriptor);
        }
        for (const element of this.selectedElements) {
            pushUnique(element);
        }
        for (const region of this.selectedRegions) {
            if (region.objects.length > 0) {
                for (const obj of region.objects) {
                    pushUnique(obj);
                }
            }
            else {
                pushUnique({
                    id: region.id,
                    kind: CaptureTargetKind.MarqueeGroup,
                    label: region.label,
                    boundingBox: region.boundingBox,
                    attributes: {
                        regionWidth: String(Math.round(region.boundingBox.width)),
                        regionHeight: String(Math.round(region.boundingBox.height)),
                    },
                });
            }
        }
        if (this.selectedFullPage &&
            this.selectedElements.length === 0 &&
            this.selectedRegions.length === 0) {
            this.captureTarget = {
                kind: CaptureTargetKind.FullViewport,
                ...(this.fullPageDescriptor?.boundingBox
                    ? { boundingBox: this.fullPageDescriptor.boundingBox }
                    : {}),
                objects,
            };
            return;
        }
        if (!this.selectedFullPage &&
            this.selectedElements.length === 1 &&
            this.selectedRegions.length === 0) {
            const only = this.selectedElements[0];
            if (only) {
                this.captureTarget = {
                    kind: only.kind,
                    ...(only.boundingBox ? { boundingBox: only.boundingBox } : {}),
                    objects,
                };
                return;
            }
        }
        const boxes = [];
        for (const region of this.selectedRegions) {
            boxes.push(region.boundingBox);
        }
        for (const element of this.selectedElements) {
            if (element.boundingBox) {
                boxes.push(element.boundingBox);
            }
        }
        if (this.selectedFullPage && this.fullPageDescriptor?.boundingBox) {
            boxes.push(this.fullPageDescriptor.boundingBox);
        }
        const unionBox = computeUnionBoundingBox(boxes);
        this.captureTarget = {
            kind: CaptureTargetKind.MarqueeGroup,
            ...(unionBox ? { boundingBox: unionBox } : {}),
            objects,
        };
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
            this.captureMode = null;
            this.syncModeButtons();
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
        this.capturedItemsEl.replaceChildren();
        const hasSelections = (this.selectedFullPage && this.fullPageDescriptor !== null) ||
            this.selectedElements.length > 0 ||
            this.selectedRegions.length > 0;
        this.capturedItemsEl.hidden = !hasSelections && this.attachedImages.length === 0;
        if (this.selectedFullPage && this.fullPageDescriptor) {
            const fullObj = this.fullPageDescriptor;
            const chip = doc.createElement('div');
            chip.className = 'bs-item-chip';
            chip.setAttribute('role', 'listitem');
            chip.setAttribute('tabindex', '-1');
            chip.setAttribute('data-kind', 'object');
            chip.setAttribute('data-selection-kind', 'full_page');
            chip.setAttribute('data-item-id', fullObj.id);
            chip.setAttribute('data-testid', 'bs-selected-object-chip');
            const meta = doc.createElement('span');
            meta.className = 'bs-attachment-meta';
            const kindPill = doc.createElement('span');
            kindPill.className = 'bs-item-kind-pill';
            kindPill.textContent = 'Full Page';
            const name = doc.createElement('span');
            name.className = 'bs-attachment-name';
            const displayLabel = fullObj.label || 'Full Page';
            const strippedLabel = displayLabel.replace(/^(?:Full Page|Full Frame|Full View|Full Window|Full Screen)\s*·\s*/i, '');
            name.textContent = strippedLabel || displayLabel;
            meta.append(kindPill, name);
            if (fullObj.tagName) {
                const tagMeta = doc.createElement('span');
                tagMeta.className = 'bs-attachment-size';
                tagMeta.textContent = `<${fullObj.tagName}>`;
                meta.appendChild(tagMeta);
            }
            const removeBtn = doc.createElement('button');
            removeBtn.type = 'button';
            removeBtn.className = 'bs-chip-remove';
            removeBtn.setAttribute('data-testid', 'bs-remove-object-btn');
            removeBtn.setAttribute('aria-label', `Remove selected item ${displayLabel}`);
            removeBtn.appendChild(createCloseSvgIcon(doc, 13));
            removeBtn.addEventListener('click', () => {
                this.removeCapturedObject(fullObj.id);
            });
            chip.append(meta, removeBtn);
            this.capturedItemsEl.appendChild(chip);
        }
        for (const obj of this.selectedElements) {
            const chip = doc.createElement('div');
            chip.className = 'bs-item-chip';
            chip.setAttribute('role', 'listitem');
            chip.setAttribute('data-kind', 'object');
            chip.setAttribute('data-selection-kind', 'element');
            chip.setAttribute('data-item-id', obj.id);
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
        for (const region of this.selectedRegions) {
            const chip = doc.createElement('div');
            chip.className = 'bs-item-chip';
            chip.setAttribute('role', 'listitem');
            chip.setAttribute('data-kind', 'object');
            chip.setAttribute('data-selection-kind', 'region');
            chip.setAttribute('data-item-id', region.id);
            chip.setAttribute('data-testid', 'bs-selected-object-chip');
            const meta = doc.createElement('span');
            meta.className = 'bs-attachment-meta';
            const kindPill = doc.createElement('span');
            kindPill.className = 'bs-item-kind-pill';
            kindPill.textContent = 'Region';
            const name = doc.createElement('span');
            name.className = 'bs-attachment-name';
            name.textContent = region.label;
            meta.append(kindPill, name);
            const removeBtn = doc.createElement('button');
            removeBtn.type = 'button';
            removeBtn.className = 'bs-chip-remove';
            removeBtn.setAttribute('data-testid', 'bs-remove-object-btn');
            removeBtn.setAttribute('aria-label', `Remove selected region ${region.label}`);
            removeBtn.appendChild(createCloseSvgIcon(doc, 13));
            removeBtn.addEventListener('click', () => {
                this.removeCapturedObject(region.id);
            });
            chip.append(meta, removeBtn);
            this.capturedItemsEl.appendChild(chip);
        }
        this.attachedImages.forEach((img, index) => {
            const chip = doc.createElement('div');
            chip.className = 'bs-item-chip';
            chip.setAttribute('role', 'listitem');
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
        if (mode === WidgetCaptureMode.FullViewport) {
            this.selectFullPage();
            return;
        }
        if (!this.client) {
            this.setCaptureMode(mode);
            return;
        }
        const previousMode = this.captureMode;
        this.close();
        const pickerMode = mode === WidgetCaptureMode.GroupMarquee ? PickerMode.Marquee : PickerMode.Single;
        const includeCss = this.hostProfile?.capabilities.includes(AppCapability.ComputedCss) ?? true;
        const target = await this.client.getObjectPicker().start(pickerMode, {
            documentRef: this.ownerDocument,
            includeComputedStyles: includeCss,
        });
        if (target) {
            if (mode === WidgetCaptureMode.GroupMarquee) {
                const box = target.boundingBox ??
                    computeUnionBoundingBox(target.objects
                        .map((obj) => obj.boundingBox)
                        .filter((item) => item !== undefined)) ?? { x: 0, y: 0, width: 0, height: 0 };
                this.regionCounter += 1;
                const width = Math.round(box.width);
                const height = Math.round(box.height);
                const countSuffix = target.objects.length > 0
                    ? ` (${target.objects.length} ${target.objects.length === 1 ? 'item' : 'items'})`
                    : '';
                this.selectedRegions.push({
                    id: `region:${this.regionCounter}`,
                    label: `Region #${this.regionCounter} · ${width}×${height}${countSuffix}`,
                    boundingBox: box,
                    objects: target.objects,
                });
                this.captureMode = WidgetCaptureMode.GroupMarquee;
                this.rebuildCaptureTarget();
            }
            else if (target.objects.length > 0) {
                for (const obj of target.objects) {
                    const existingIndex = this.selectedElements.findIndex((item) => item.id === obj.id);
                    if (existingIndex >= 0) {
                        this.selectedElements[existingIndex] = obj;
                    }
                    else if (this.selectedElements.length < MAX_WIDGET_CAPTURE_OBJECTS) {
                        this.selectedElements.push(obj);
                    }
                }
                this.captureMode = WidgetCaptureMode.PickObject;
                this.rebuildCaptureTarget();
            }
        }
        else {
            this.captureMode = previousMode;
        }
        this.syncModeButtons();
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
            this.clearSelections();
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
        this.triggerBtn.setAttribute('aria-label', formatTriggerAriaLabel(this.triggerLabel));
        const triggerIcon = doc.createElement('span');
        triggerIcon.className = 'bs-trigger-icon';
        triggerIcon.setAttribute('aria-hidden', 'true');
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
            btn.setAttribute('aria-pressed', 'false');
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
        this.modeHint.textContent = getModeHintForProfile(null, null);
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
        captureSection.append(modeBar, dropzoneSection, this.capturedItemsEl, this.modeHint);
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
        body.append(this.profileStripEl, typeToggle, captureSection, fields, badgesRow, this.statusRegion);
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
