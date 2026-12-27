import { CaptureTargetKind, redactPii, sanitizeAttributes } from '@bug-smasher/shared/core';
export var PickerMode;
(function (PickerMode) {
    PickerMode["Single"] = "single";
    PickerMode["Group"] = "group";
    PickerMode["Marquee"] = "marquee";
})(PickerMode || (PickerMode = {}));
export const FULL_PAGE_OBJECT_ID = 'full_page:document';
const COMPUTED_STYLE_PROPS = [
    'display',
    'position',
    'box-sizing',
    'width',
    'height',
    'margin',
    'padding',
    'color',
    'background-color',
    'font-family',
    'font-size',
    'font-weight',
    'line-height',
    'border-radius',
    'opacity',
    'visibility',
    'overflow',
    'z-index',
    'flex-direction',
    'justify-content',
    'align-items',
    'grid-template-columns',
    'transform',
];
export function extractComputedStyles(element) {
    if (typeof window === 'undefined' || typeof window.getComputedStyle !== 'function') {
        return undefined;
    }
    try {
        const computed = window.getComputedStyle(element);
        const raw = {};
        for (const prop of COMPUTED_STYLE_PROPS) {
            const value = computed.getPropertyValue(prop).trim();
            if (value.length > 0 && value !== 'none' && value !== 'normal' && value !== 'auto') {
                raw[prop] = value.slice(0, 256);
            }
        }
        if (Object.keys(raw).length === 0) {
            return undefined;
        }
        const sanitized = sanitizeAttributes(raw);
        const styles = {};
        for (const [key, val] of Object.entries(sanitized)) {
            if (typeof val === 'string' && val.length > 0) {
                styles[key.slice(0, 64)] = val.slice(0, 256);
            }
        }
        return Object.keys(styles).length > 0 ? styles : undefined;
    }
    catch {
        return undefined;
    }
}
const IGNORE_ATTR = 'data-bug-smasher-ignore';
const WIDGET_TAG_NAME = 'BUG-SMASHER-WIDGET';
const MAX_CAPTURE_OBJECTS = 200;
const SENSITIVE_DATA_ATTR_SUFFIXES = new Set([
    'token',
    'apitoken',
    'api_token',
    'key',
    'apikey',
    'api_key',
    'secret',
    'password',
    'passwd',
    'auth',
    'authorization',
    'session',
    'cookie',
]);
function isSensitiveDataAttrName(attrName) {
    if (!attrName.startsWith('data-')) {
        return false;
    }
    const suffix = attrName.slice(5).toLowerCase();
    return (SENSITIVE_DATA_ATTR_SUFFIXES.has(suffix) ||
        SENSITIVE_DATA_ATTR_SUFFIXES.has(suffix.replace(/-/g, '_')) ||
        SENSITIVE_DATA_ATTR_SUFFIXES.has(suffix.replace(/-/g, '')));
}
export function rectsIntersect(a, b) {
    if (a.width <= 0 || a.height <= 0 || b.width <= 0 || b.height <= 0) {
        return false;
    }
    return !(a.x + a.width <= b.x ||
        b.x + b.width <= a.x ||
        a.y + a.height <= b.y ||
        b.y + b.height <= a.y);
}
export function computeUnionBoundingBox(boxes) {
    if (boxes.length === 0) {
        return undefined;
    }
    let minX = Number.POSITIVE_INFINITY;
    let minY = Number.POSITIVE_INFINITY;
    let maxX = Number.NEGATIVE_INFINITY;
    let maxY = Number.NEGATIVE_INFINITY;
    for (const box of boxes) {
        if (!Number.isFinite(box.x) || !Number.isFinite(box.y)) {
            continue;
        }
        const width = Math.max(0, box.width);
        const height = Math.max(0, box.height);
        minX = Math.min(minX, box.x);
        minY = Math.min(minY, box.y);
        maxX = Math.max(maxX, box.x + width);
        maxY = Math.max(maxY, box.y + height);
    }
    if (!Number.isFinite(minX) || !Number.isFinite(minY)) {
        return undefined;
    }
    return {
        x: Math.round(minX * 100) / 100,
        y: Math.round(minY * 100) / 100,
        width: Math.max(0, Math.round((maxX - minX) * 100) / 100),
        height: Math.max(0, Math.round((maxY - minY) * 100) / 100),
    };
}
function escapeCssIdent(ident) {
    if (typeof CSS !== 'undefined' && typeof CSS.escape === 'function') {
        return CSS.escape(ident);
    }
    return ident.replace(/([^\w-])/g, '\\$1');
}
export function buildSafeCssSelector(element) {
    const segments = [];
    let current = element;
    let depth = 0;
    while (current && depth < 6) {
        const tag = current.tagName.toLowerCase();
        if (current.id) {
            segments.unshift(`${tag}#${escapeCssIdent(current.id)}`);
            break;
        }
        let segment = tag;
        const classNames = Array.from(current.classList)
            .filter((name) => name.length > 0 && name.length <= 48)
            .slice(0, 2);
        if (classNames.length > 0) {
            segment += classNames.map((name) => `.${escapeCssIdent(name)}`).join('');
        }
        const parent = current.parentElement;
        if (parent) {
            const sameTagSiblings = Array.from(parent.children).filter((child) => child.tagName === current?.tagName);
            if (sameTagSiblings.length > 1) {
                const index = sameTagSiblings.indexOf(current) + 1;
                segment += `:nth-of-type(${index})`;
            }
        }
        segments.unshift(segment);
        if (tag === 'body' || tag === 'html') {
            break;
        }
        current = parent;
        depth += 1;
    }
    return segments.join(' > ').slice(0, 512);
}
function isIgnoredElement(element) {
    let current = element;
    while (current) {
        if (current.tagName === WIDGET_TAG_NAME || current.getAttribute(IGNORE_ATTR) === 'true') {
            return true;
        }
        current = current.parentElement;
    }
    return false;
}
function toBoundingBox(rect) {
    return {
        x: Math.round(rect.left * 100) / 100,
        y: Math.round(rect.top * 100) / 100,
        width: Math.max(0, Math.round(rect.width * 100) / 100),
        height: Math.max(0, Math.round(rect.height * 100) / 100),
    };
}
export function describeDomElement(element, customIdOrOptions) {
    const options = typeof customIdOrOptions === 'string'
        ? { customId: customIdOrOptions }
        : (customIdOrOptions ?? {});
    const rawAttrs = {};
    for (const attr of Array.from(element.attributes)) {
        const name = attr.name.toLowerCase();
        const keep = name === 'id' ||
            name === 'class' ||
            name === 'role' ||
            name === 'name' ||
            name === 'type' ||
            name === 'lang' ||
            name === 'dir' ||
            name.startsWith('aria-') ||
            name.startsWith('data-');
        if (keep && attr.value.length > 0) {
            rawAttrs[name] = isSensitiveDataAttrName(name) ? '[REDACTED]' : attr.value.slice(0, 1024);
        }
    }
    const sanitizedRaw = sanitizeAttributes(rawAttrs);
    const attributes = {};
    for (const [k, v] of Object.entries(sanitizedRaw)) {
        if (typeof v === 'string') {
            attributes[k] = v.slice(0, 1024);
        }
        else if (v !== null) {
            attributes[k] = String(v).slice(0, 1024);
        }
    }
    const selector = buildSafeCssSelector(element);
    const tagName = element.tagName.toLowerCase().slice(0, 64);
    const ariaLabel = attributes['aria-label'];
    const textSnippet = (element.textContent ?? '').trim().replace(/\s+/g, ' ').slice(0, 64);
    const label = (ariaLabel || element.id || textSnippet || tagName).slice(0, 256);
    const rect = element.getBoundingClientRect();
    const computedStyles = options.includeComputedStyles !== false ? extractComputedStyles(element) : undefined;
    const isCanvas = typeof HTMLCanvasElement !== 'undefined' && element instanceof HTMLCanvasElement;
    const canvasContext = isCanvas && options.canvasContextLookup ? options.canvasContextLookup(element) : undefined;
    return {
        id: (options.customId ?? `dom:${selector}`).slice(0, 128),
        kind: CaptureTargetKind.DomElement,
        label,
        selector,
        tagName,
        boundingBox: toBoundingBox(rect),
        attributes,
        ...(computedStyles ? { computedStyles } : {}),
        ...(canvasContext ? { canvasContext } : {}),
    };
}
export function describeFullPageElement(documentRef = document, options = {}) {
    const root = documentRef.documentElement ?? documentRef.body;
    if (!root) {
        return null;
    }
    const domDescriptor = describeDomElement(root, {
        customId: options.customId ?? FULL_PAGE_OBJECT_ID,
        includeComputedStyles: options.includeComputedStyles ?? true,
        canvasContextLookup: options.canvasContextLookup,
    });
    const win = documentRef.defaultView;
    const rectBox = domDescriptor.boundingBox ?? { x: 0, y: 0, width: 0, height: 0 };
    const fallbackWidth = Math.max(0, Math.round((root.scrollWidth || win?.innerWidth || 0) * 100) / 100);
    const fallbackHeight = Math.max(0, Math.round((root.scrollHeight || win?.innerHeight || 0) * 100) / 100);
    const boundingBox = {
        x: rectBox.x,
        y: rectBox.y,
        width: rectBox.width > 0 ? rectBox.width : fallbackWidth,
        height: rectBox.height > 0 ? rectBox.height : fallbackHeight,
    };
    const baseLabel = (options.label ?? 'Full Page').trim() || 'Full Page';
    const rawTitle = (documentRef.title ?? '').trim().replace(/\s+/g, ' ');
    const safeTitle = rawTitle ? redactPii(rawTitle).slice(0, 120) : '';
    const label = (safeTitle ? `${baseLabel} · ${safeTitle}` : baseLabel).slice(0, 256);
    return {
        ...domDescriptor,
        id: (options.customId ?? FULL_PAGE_OBJECT_ID).slice(0, 128),
        kind: CaptureTargetKind.FullViewport,
        label,
        boundingBox,
    };
}
function sanitizeCanvasDescriptor(descriptor) {
    const sanitized = sanitizeAttributes(descriptor.attributes);
    const attributes = {};
    for (const [k, v] of Object.entries(sanitized)) {
        if (typeof v === 'string') {
            attributes[k] = v.slice(0, 1024);
        }
        else if (v !== null) {
            attributes[k] = String(v).slice(0, 1024);
        }
    }
    return {
        ...descriptor,
        id: descriptor.id.slice(0, 128),
        kind: descriptor.kind ?? CaptureTargetKind.CanvasObject,
        label: descriptor.label?.slice(0, 256),
        selector: descriptor.selector?.slice(0, 512),
        tagName: descriptor.tagName?.slice(0, 64),
        attributes,
    };
}
function normalizeRect(x1, y1, x2, y2) {
    const left = Math.min(x1, x2);
    const top = Math.min(y1, y2);
    const width = Math.abs(x2 - x1);
    const height = Math.abs(y2 - y1);
    return { x: left, y: top, width, height };
}
export class ObjectPicker {
    providers = new Map();
    canvasContextLookup;
    activeCleanup = null;
    activeResolve = null;
    setCanvasContextLookup(lookup) {
        this.canvasContextLookup = lookup;
    }
    getProviders() {
        return Array.from(this.providers.values());
    }
    registerObjectProvider(provider) {
        const key = provider.id.trim();
        if (key.length === 0) {
            throw new Error('CanvasObjectProvider id must not be empty');
        }
        this.providers.set(key, provider);
        return () => {
            if (this.providers.get(key) === provider) {
                this.providers.delete(key);
            }
        };
    }
    unregisterObjectProvider(id) {
        this.providers.delete(id);
    }
    getProviderCount() {
        return this.providers.size;
    }
    queryPoint(viewportX, viewportY, documentRef = document, includeComputedStyles = true) {
        const results = [];
        for (const provider of this.providers.values()) {
            const canvasRect = provider.canvas.getBoundingClientRect();
            if (viewportX >= canvasRect.left &&
                viewportX <= canvasRect.right &&
                viewportY >= canvasRect.top &&
                viewportY <= canvasRect.bottom) {
                const hit = provider.hitTest(viewportX - canvasRect.left, viewportY - canvasRect.top, viewportX, viewportY);
                if (hit) {
                    results.push(sanitizeCanvasDescriptor(hit));
                }
            }
        }
        if (results.length > 0) {
            return results;
        }
        if (typeof documentRef.elementFromPoint === 'function') {
            const target = documentRef.elementFromPoint(viewportX, viewportY);
            if (target && !isIgnoredElement(target)) {
                results.push(describeDomElement(target, {
                    includeComputedStyles,
                    canvasContextLookup: this.canvasContextLookup,
                }));
            }
        }
        return results;
    }
    queryMarqueeRect(viewportRect, documentRef = document, includeComputedStyles = true) {
        const results = [];
        const seenIds = new Set();
        const root = documentRef.body ?? documentRef.documentElement;
        if (root) {
            const elements = root.querySelectorAll('*');
            for (const element of Array.from(elements)) {
                if (results.length >= MAX_CAPTURE_OBJECTS) {
                    break;
                }
                if (isIgnoredElement(element)) {
                    continue;
                }
                const tag = element.tagName.toUpperCase();
                if (tag === 'SCRIPT' || tag === 'STYLE' || tag === 'LINK' || tag === 'META') {
                    continue;
                }
                const box = toBoundingBox(element.getBoundingClientRect());
                if (box.width <= 0 || box.height <= 0) {
                    continue;
                }
                if (rectsIntersect(viewportRect, box)) {
                    const descriptor = describeDomElement(element, {
                        includeComputedStyles,
                        canvasContextLookup: this.canvasContextLookup,
                    });
                    if (!seenIds.has(descriptor.id)) {
                        seenIds.add(descriptor.id);
                        results.push(descriptor);
                    }
                }
            }
        }
        for (const provider of this.providers.values()) {
            if (results.length >= MAX_CAPTURE_OBJECTS) {
                break;
            }
            const canvasDomRect = provider.canvas.getBoundingClientRect();
            const canvasBox = toBoundingBox(canvasDomRect);
            if (!rectsIntersect(viewportRect, canvasBox)) {
                continue;
            }
            const relX = Math.max(0, viewportRect.x - canvasBox.x);
            const relY = Math.max(0, viewportRect.y - canvasBox.y);
            const relRight = Math.min(canvasBox.width, viewportRect.x + viewportRect.width - canvasBox.x);
            const relBottom = Math.min(canvasBox.height, viewportRect.y + viewportRect.height - canvasBox.y);
            const canvasRect = {
                x: relX,
                y: relY,
                width: Math.max(0, relRight - relX),
                height: Math.max(0, relBottom - relY),
            };
            const canvasObjects = provider.queryRect(canvasRect, viewportRect);
            for (const obj of canvasObjects) {
                if (results.length >= MAX_CAPTURE_OBJECTS) {
                    break;
                }
                const clean = sanitizeCanvasDescriptor(obj);
                if (!seenIds.has(clean.id)) {
                    seenIds.add(clean.id);
                    results.push(clean);
                }
            }
        }
        return results;
    }
    pickSingle(options) {
        return this.start(PickerMode.Single, options);
    }
    pickGroup(options) {
        return this.start(PickerMode.Group, options);
    }
    pickMarquee(options) {
        return this.start(PickerMode.Marquee, options);
    }
    captureFullPage(documentRef = document, includeComputedStyles = true, label) {
        return describeFullPageElement(documentRef, {
            includeComputedStyles,
            canvasContextLookup: this.canvasContextLookup,
            label,
        });
    }
    cancel() {
        const cleanup = this.activeCleanup;
        const resolve = this.activeResolve;
        this.activeCleanup = null;
        this.activeResolve = null;
        if (cleanup) {
            cleanup();
        }
        if (resolve) {
            resolve(null);
        }
    }
    start(mode, options = {}) {
        this.cancel();
        const doc = options.documentRef ?? document;
        const mountParent = doc.body ?? doc.documentElement;
        if (!mountParent) {
            return Promise.resolve(null);
        }
        return new Promise((resolve) => {
            this.activeResolve = resolve;
            const selectedMap = new Map();
            const overlayRoot = doc.createElement('div');
            overlayRoot.setAttribute(IGNORE_ATTR, 'true');
            overlayRoot.style.position = 'fixed';
            overlayRoot.style.inset = '0';
            overlayRoot.style.zIndex = '2147483646';
            overlayRoot.style.pointerEvents = mode === PickerMode.Marquee ? 'auto' : 'none';
            if (mode === PickerMode.Marquee) {
                overlayRoot.style.touchAction = 'none';
            }
            const hoverBox = doc.createElement('div');
            hoverBox.setAttribute(IGNORE_ATTR, 'true');
            hoverBox.style.position = 'fixed';
            hoverBox.style.border = '2px solid #2563eb';
            hoverBox.style.background = 'rgba(37, 99, 235, 0.12)';
            hoverBox.style.borderRadius = '4px';
            hoverBox.style.pointerEvents = 'none';
            hoverBox.style.display = 'none';
            overlayRoot.appendChild(hoverBox);
            const marqueeBox = doc.createElement('div');
            marqueeBox.setAttribute(IGNORE_ATTR, 'true');
            marqueeBox.style.position = 'fixed';
            marqueeBox.style.border = '2px dashed #0ea5e9';
            marqueeBox.style.background = 'rgba(14, 165, 233, 0.14)';
            marqueeBox.style.pointerEvents = 'none';
            marqueeBox.style.display = 'none';
            overlayRoot.appendChild(marqueeBox);
            const isCoarsePointer = typeof window !== 'undefined' &&
                typeof window.matchMedia === 'function' &&
                window.matchMedia('(pointer: coarse)').matches;
            const banner = doc.createElement('div');
            banner.setAttribute(IGNORE_ATTR, 'true');
            banner.style.position = 'fixed';
            banner.style.top = 'max(12px, env(safe-area-inset-top, 0px))';
            banner.style.left = '50%';
            banner.style.transform = 'translateX(-50%)';
            banner.style.maxWidth =
                'calc(100dvw - 24px - env(safe-area-inset-left, 0px) - env(safe-area-inset-right, 0px))';
            banner.style.padding = '8px 14px';
            banner.style.borderRadius = '16px';
            banner.style.background = '#0f172a';
            banner.style.color = '#f8fafc';
            banner.style.fontFamily = 'system-ui, sans-serif';
            banner.style.fontSize = '13px';
            banner.style.display = 'flex';
            banner.style.flexWrap = 'wrap';
            banner.style.justifyContent = 'center';
            banner.style.alignItems = 'center';
            banner.style.gap = '10px';
            banner.style.pointerEvents = 'auto';
            banner.style.boxShadow = '0 6px 20px rgba(0, 0, 0, 0.28)';
            const hintText = doc.createElement('span');
            hintText.setAttribute(IGNORE_ATTR, 'true');
            hintText.textContent =
                mode === PickerMode.Marquee
                    ? 'Drag to select region (Esc to cancel)'
                    : mode === PickerMode.Group
                        ? isCoarsePointer
                            ? 'Tap elements to toggle selection, then Done'
                            : 'Shift+Click to toggle multiple elements, Click or Enter to finish (Esc to cancel)'
                        : isCoarsePointer
                            ? 'Tap an element to capture'
                            : 'Click an element to capture, or Shift+Click to add multiple (Esc to cancel)';
            banner.appendChild(hintText);
            const minBtnDim = isCoarsePointer ? '44px' : '36px';
            const doneBtn = doc.createElement('button');
            doneBtn.type = 'button';
            doneBtn.setAttribute(IGNORE_ATTR, 'true');
            doneBtn.textContent = 'Done (0)';
            doneBtn.style.border = 'none';
            doneBtn.style.borderRadius = '999px';
            doneBtn.style.padding = '6px 12px';
            doneBtn.style.minHeight = minBtnDim;
            doneBtn.style.minWidth = minBtnDim;
            doneBtn.style.background = '#2563eb';
            doneBtn.style.color = '#ffffff';
            doneBtn.style.cursor = 'pointer';
            doneBtn.style.fontSize = '12px';
            doneBtn.style.display = mode === PickerMode.Group ? 'inline-block' : 'none';
            banner.appendChild(doneBtn);
            const cancelBtn = doc.createElement('button');
            cancelBtn.type = 'button';
            cancelBtn.setAttribute(IGNORE_ATTR, 'true');
            cancelBtn.textContent = 'Cancel';
            cancelBtn.style.border = '1px solid rgba(255, 255, 255, 0.35)';
            cancelBtn.style.borderRadius = '999px';
            cancelBtn.style.padding = '6px 12px';
            cancelBtn.style.minHeight = minBtnDim;
            cancelBtn.style.minWidth = minBtnDim;
            cancelBtn.style.background = 'transparent';
            cancelBtn.style.color = '#f8fafc';
            cancelBtn.style.cursor = 'pointer';
            cancelBtn.style.fontSize = '12px';
            banner.appendChild(cancelBtn);
            overlayRoot.appendChild(banner);
            mountParent.appendChild(overlayRoot);
            const updateSelectedHighlights = () => {
                doneBtn.textContent = `Done (${selectedMap.size})`;
                if (selectedMap.size > 0) {
                    doneBtn.style.display = 'inline-block';
                }
                options.onSelectionChange?.(Array.from(selectedMap.values()));
            };
            const finish = (target) => {
                const cleanup = this.activeCleanup;
                this.activeCleanup = null;
                this.activeResolve = null;
                if (cleanup) {
                    cleanup();
                }
                resolve(target);
            };
            const buildTargetFromSelected = (objects, explicitKind, explicitBox) => {
                const boxes = objects
                    .map((item) => item.boundingBox)
                    .filter((box) => box !== undefined);
                const boundingBox = explicitBox ?? computeUnionBoundingBox(boxes);
                let kind;
                if (explicitKind) {
                    kind = explicitKind;
                }
                else if (objects.length > 1) {
                    kind = CaptureTargetKind.MarqueeGroup;
                }
                else if (objects.length === 1) {
                    kind = objects[0]?.kind ?? CaptureTargetKind.DomElement;
                }
                else {
                    kind = CaptureTargetKind.FullViewport;
                }
                return {
                    kind,
                    boundingBox,
                    objects,
                };
            };
            const includeComputedStyles = options.includeComputedStyles ?? true;
            const resolveEventDescriptor = (event) => {
                const canvasHits = this.queryPoint(event.clientX, event.clientY, doc, includeComputedStyles).filter((item) => item.kind === CaptureTargetKind.CanvasObject);
                if (canvasHits.length > 0 && canvasHits[0]) {
                    return canvasHits[0];
                }
                const target = event.target;
                if (target instanceof Element && !isIgnoredElement(target)) {
                    return describeDomElement(target, {
                        includeComputedStyles,
                        canvasContextLookup: this.canvasContextLookup,
                    });
                }
                const pointHits = this.queryPoint(event.clientX, event.clientY, doc, includeComputedStyles);
                return pointHits[0] ?? null;
            };
            let dragOrigin = null;
            const isBannerControl = (target) => target instanceof Element && (banner === target || banner.contains(target));
            const swallowTrailingClick = () => {
                const handler = (clickEvent) => {
                    clickEvent.preventDefault();
                    clickEvent.stopPropagation();
                    doc.removeEventListener('click', handler, true);
                };
                doc.addEventListener('click', handler, true);
                setTimeout(() => {
                    doc.removeEventListener('click', handler, true);
                }, 0);
            };
            const updateMarqueeRect = (x, y) => {
                if (!dragOrigin) {
                    return;
                }
                const rect = normalizeRect(dragOrigin.x, dragOrigin.y, x, y);
                marqueeBox.style.display = 'block';
                marqueeBox.style.left = `${rect.x}px`;
                marqueeBox.style.top = `${rect.y}px`;
                marqueeBox.style.width = `${rect.width}px`;
                marqueeBox.style.height = `${rect.height}px`;
            };
            const beginMarquee = (x, y) => {
                dragOrigin = { x, y };
                marqueeBox.style.display = 'block';
                marqueeBox.style.left = `${x}px`;
                marqueeBox.style.top = `${y}px`;
                marqueeBox.style.width = '0px';
                marqueeBox.style.height = '0px';
            };
            const endMarquee = (x, y) => {
                if (!dragOrigin) {
                    return;
                }
                const rect = normalizeRect(dragOrigin.x, dragOrigin.y, x, y);
                dragOrigin = null;
                // Suppress the browser's synthesized trailing click event from light-dismissing reopened <dialog>
                swallowTrailingClick();
                const objects = this.queryMarqueeRect(rect, doc, includeComputedStyles);
                finish(buildTargetFromSelected(objects, CaptureTargetKind.MarqueeGroup, rect));
            };
            const onMouseMove = (event) => {
                if (mode === PickerMode.Marquee) {
                    updateMarqueeRect(event.clientX, event.clientY);
                    return;
                }
                const target = event.target;
                if (target instanceof Element && !isIgnoredElement(target)) {
                    const rect = target.getBoundingClientRect();
                    hoverBox.style.display = 'block';
                    hoverBox.style.left = `${rect.left}px`;
                    hoverBox.style.top = `${rect.top}px`;
                    hoverBox.style.width = `${rect.width}px`;
                    hoverBox.style.height = `${rect.height}px`;
                }
                else {
                    hoverBox.style.display = 'none';
                }
            };
            const onMouseDown = (event) => {
                if (mode !== PickerMode.Marquee) {
                    if (event.target instanceof Element && isIgnoredElement(event.target)) {
                        return;
                    }
                    return;
                }
                if (isBannerControl(event.target)) {
                    return;
                }
                if (event.target !== overlayRoot &&
                    event.target instanceof Element &&
                    isIgnoredElement(event.target)) {
                    return;
                }
                event.preventDefault();
                event.stopPropagation();
                beginMarquee(event.clientX, event.clientY);
            };
            const onMouseUp = (event) => {
                if (mode !== PickerMode.Marquee || !dragOrigin) {
                    return;
                }
                event.preventDefault();
                event.stopPropagation();
                endMarquee(event.clientX, event.clientY);
            };
            const onTouchStart = (event) => {
                if (mode !== PickerMode.Marquee) {
                    return;
                }
                if (isBannerControl(event.target)) {
                    return;
                }
                const touch = event.touches[0];
                if (!touch) {
                    return;
                }
                if (event.cancelable) {
                    event.preventDefault();
                }
                event.stopPropagation();
                beginMarquee(touch.clientX, touch.clientY);
            };
            const onTouchMove = (event) => {
                if (mode !== PickerMode.Marquee || !dragOrigin) {
                    return;
                }
                const touch = event.touches[0];
                if (!touch) {
                    return;
                }
                if (event.cancelable) {
                    event.preventDefault();
                }
                event.stopPropagation();
                updateMarqueeRect(touch.clientX, touch.clientY);
            };
            const onTouchEnd = (event) => {
                if (mode !== PickerMode.Marquee || !dragOrigin) {
                    return;
                }
                const touch = event.changedTouches[0];
                if (!touch) {
                    dragOrigin = null;
                    marqueeBox.style.display = 'none';
                    return;
                }
                if (event.cancelable) {
                    event.preventDefault();
                }
                event.stopPropagation();
                endMarquee(touch.clientX, touch.clientY);
            };
            const onTouchCancel = () => {
                if (mode !== PickerMode.Marquee) {
                    return;
                }
                dragOrigin = null;
                marqueeBox.style.display = 'none';
            };
            const onClick = (event) => {
                if (event.target instanceof Element && isIgnoredElement(event.target)) {
                    return;
                }
                if (mode === PickerMode.Marquee) {
                    return;
                }
                event.preventDefault();
                event.stopPropagation();
                const descriptor = resolveEventDescriptor(event);
                if (!descriptor) {
                    return;
                }
                if (event.shiftKey) {
                    if (selectedMap.has(descriptor.id)) {
                        selectedMap.delete(descriptor.id);
                    }
                    else if (selectedMap.size < MAX_CAPTURE_OBJECTS) {
                        selectedMap.set(descriptor.id, descriptor);
                    }
                    updateSelectedHighlights();
                    return;
                }
                if (selectedMap.size > 0) {
                    if (!selectedMap.has(descriptor.id) && selectedMap.size < MAX_CAPTURE_OBJECTS) {
                        selectedMap.set(descriptor.id, descriptor);
                    }
                    finish(buildTargetFromSelected(Array.from(selectedMap.values())));
                    return;
                }
                finish(buildTargetFromSelected([descriptor], descriptor.kind, descriptor.boundingBox));
            };
            const onKeyDown = (event) => {
                if (event.key === 'Escape') {
                    event.preventDefault();
                    finish(null);
                }
                else if (event.key === 'Enter' &&
                    !event.isComposing &&
                    event.keyCode !== 229 &&
                    selectedMap.size > 0) {
                    event.preventDefault();
                    finish(buildTargetFromSelected(Array.from(selectedMap.values())));
                }
            };
            const onDoneClick = () => {
                finish(buildTargetFromSelected(Array.from(selectedMap.values())));
            };
            const onCancelClick = () => {
                finish(null);
            };
            doneBtn.addEventListener('click', onDoneClick);
            cancelBtn.addEventListener('click', onCancelClick);
            doc.addEventListener('mousemove', onMouseMove, true);
            doc.addEventListener('mousedown', onMouseDown, true);
            doc.addEventListener('mouseup', onMouseUp, true);
            doc.addEventListener('touchstart', onTouchStart, { capture: true, passive: false });
            doc.addEventListener('touchmove', onTouchMove, { capture: true, passive: false });
            doc.addEventListener('touchend', onTouchEnd, { capture: true, passive: false });
            doc.addEventListener('touchcancel', onTouchCancel, true);
            doc.addEventListener('click', onClick, true);
            doc.addEventListener('keydown', onKeyDown, true);
            this.activeCleanup = () => {
                doneBtn.removeEventListener('click', onDoneClick);
                cancelBtn.removeEventListener('click', onCancelClick);
                doc.removeEventListener('mousemove', onMouseMove, true);
                doc.removeEventListener('mousedown', onMouseDown, true);
                doc.removeEventListener('mouseup', onMouseUp, true);
                doc.removeEventListener('touchstart', onTouchStart, { capture: true });
                doc.removeEventListener('touchmove', onTouchMove, { capture: true });
                doc.removeEventListener('touchend', onTouchEnd, { capture: true });
                doc.removeEventListener('touchcancel', onTouchCancel, true);
                doc.removeEventListener('click', onClick, true);
                doc.removeEventListener('keydown', onKeyDown, true);
                overlayRoot.remove();
            };
        });
    }
}
