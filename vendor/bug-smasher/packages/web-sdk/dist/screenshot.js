import { ArtifactMimeType, redactPii } from '@bug-smasher/shared/core';
// Valid 1x1 transparent PNG (67 bytes, passes PNG magic byte + chunk validation).
const FALLBACK_PNG_BYTES = new Uint8Array([
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d, 0xb4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
    0x42, 0x60, 0x82,
]);
const SKIPPED_TAGS = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'TEMPLATE', 'HEAD', 'META', 'LINK']);
const MAX_PAINTED_NODES = 2500;
function toArrayBuffer(bytes) {
    const buffer = new ArrayBuffer(bytes.byteLength);
    new Uint8Array(buffer).set(bytes);
    return buffer;
}
export function createFallbackPngBytes() {
    return new Uint8Array(FALLBACK_PNG_BYTES);
}
function createFallbackScreenshot() {
    const bytes = createFallbackPngBytes();
    const blob = new Blob([toArrayBuffer(bytes)], { type: ArtifactMimeType.Png });
    return {
        blob,
        bytes,
        mimeType: ArtifactMimeType.Png,
        width: 1,
        height: 1,
        usedFallback: true,
    };
}
async function blobToUint8Array(blob) {
    if (typeof blob.arrayBuffer === 'function') {
        return new Uint8Array(await blob.arrayBuffer());
    }
    return new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => {
            if (reader.result instanceof ArrayBuffer) {
                resolve(new Uint8Array(reader.result));
            }
            else {
                reject(new Error('Failed to convert Blob to Uint8Array'));
            }
        };
        reader.onerror = () => {
            reject(reader.error ?? new Error('FileReader error'));
        };
        reader.readAsArrayBuffer(blob);
    });
}
async function canvasToPngResult(canvas) {
    try {
        if (typeof canvas.toBlob === 'function') {
            const blob = await new Promise((resolve) => {
                canvas.toBlob((result) => resolve(result), ArtifactMimeType.Png);
            });
            if (blob && blob.size > 0) {
                const bytes = await blobToUint8Array(blob);
                if (bytes.length >= 8 && bytes[0] === 0x89 && bytes[1] === 0x50) {
                    return {
                        blob,
                        bytes,
                        mimeType: ArtifactMimeType.Png,
                        width: canvas.width,
                        height: canvas.height,
                        usedFallback: false,
                    };
                }
            }
        }
    }
    catch {
        // Fall through to fallback PNG
    }
    return null;
}
function isTransparentColor(color) {
    if (!color) {
        return true;
    }
    const normalized = color.trim().toLowerCase();
    if (normalized === 'transparent' || normalized === 'none') {
        return true;
    }
    const rgbaMatch = normalized.match(/^rgba?\(([^)]+)\)$/);
    if (rgbaMatch && rgbaMatch[1]) {
        const parts = rgbaMatch[1].split(/[,\s/]+/).filter((p) => p.length > 0);
        if (parts.length >= 4) {
            const alpha = Number.parseFloat(parts[3] ?? '1');
            if (Number.isFinite(alpha) && alpha <= 0.001) {
                return true;
            }
        }
    }
    return false;
}
function parsePx(value) {
    if (!value) {
        return 0;
    }
    const num = Number.parseFloat(value);
    return Number.isFinite(num) && num > 0 ? num : 0;
}
function buildFontString(style) {
    const fontStyle = style.fontStyle && style.fontStyle !== 'normal' ? `${style.fontStyle} ` : '';
    const fontWeight = style.fontWeight || '400';
    const fontSize = style.fontSize || '14px';
    const fontFamily = style.fontFamily || 'sans-serif';
    return `${fontStyle}${fontWeight} ${fontSize} ${fontFamily}`;
}
function traceRoundedRect(ctx, x, y, w, h, radius) {
    const r = Math.min(radius, w / 2, h / 2);
    ctx.beginPath();
    if (typeof ctx.roundRect === 'function' && r > 0) {
        ctx.roundRect(x, y, w, h, r);
    }
    else if (r > 0) {
        ctx.moveTo(x + r, y);
        ctx.arcTo(x + w, y, x + w, y + h, r);
        ctx.arcTo(x + w, y + h, x, y + h, r);
        ctx.arcTo(x, y + h, x, y, r);
        ctx.arcTo(x, y, x + w, y, r);
        ctx.closePath();
    }
    else {
        ctx.rect(x, y, w, h);
    }
}
function isSafeImageForCanvas(img, doc) {
    if (!img.complete || img.naturalWidth === 0 || img.naturalHeight === 0) {
        return false;
    }
    const src = img.currentSrc || img.getAttribute('src') || '';
    if (!src) {
        return false;
    }
    if (src.startsWith('data:') || src.startsWith('blob:')) {
        return true;
    }
    if (img.crossOrigin && img.crossOrigin.toLowerCase() === 'anonymous') {
        return true;
    }
    const baseHref = doc.location?.href ?? (typeof window !== 'undefined' ? window.location?.href : '');
    if (!baseHref) {
        return false;
    }
    try {
        const imgUrl = new URL(src, baseHref);
        const baseUrl = new URL(baseHref);
        return imgUrl.origin === baseUrl.origin;
    }
    catch {
        return false;
    }
}
function drawClippedTextLine(ctx, text, x, y, maxWidth, lineHeight, fontSize) {
    const cleaned = text.replace(/\s+/g, ' ').trim();
    if (!cleaned || maxWidth <= 2) {
        return;
    }
    const redacted = redactPii(cleaned);
    if (!redacted) {
        return;
    }
    ctx.textBaseline = 'middle';
    const centerY = y + (lineHeight > 0 ? lineHeight : fontSize * 1.2) / 2;
    ctx.save();
    ctx.beginPath();
    ctx.rect(x - 1, y - 2, maxWidth + 4, Math.max(lineHeight, fontSize * 1.4) + 4);
    ctx.clip();
    ctx.fillText(redacted, x, centerY, maxWidth);
    ctx.restore();
}
function drawMultilineText(ctx, text, x, y, maxWidth, maxHeight, lineHeight, fontSize) {
    if (!text || maxWidth <= 2 || maxHeight <= 2) {
        return;
    }
    const effectiveLineHeight = lineHeight > 0 ? lineHeight : fontSize * 1.35;
    const lines = text.split(/\r?\n/);
    ctx.textBaseline = 'top';
    ctx.save();
    ctx.beginPath();
    ctx.rect(x - 1, y - 1, maxWidth + 2, maxHeight + 2);
    ctx.clip();
    let curY = y;
    for (const rawLine of lines) {
        if (curY >= y + maxHeight) {
            break;
        }
        const line = rawLine.replace(/\s+$/g, '');
        if (line.length > 0) {
            const redacted = redactPii(line);
            if (redacted) {
                ctx.fillText(redacted, x, curY, maxWidth);
            }
        }
        curY += effectiveLineHeight;
    }
    ctx.restore();
}
function isPreformattedWhiteSpace(whiteSpace) {
    if (!whiteSpace) {
        return false;
    }
    const normalized = whiteSpace.trim().toLowerCase();
    return normalized === 'pre' || normalized === 'pre-wrap' || normalized === 'break-spaces';
}
export function paintDomIntoCanvas(ctx, doc, viewportWidth, viewportHeight, offsetX = 0, offsetY = 0) {
    const win = doc.defaultView ?? (typeof window !== 'undefined' ? window : null);
    const getStyle = win && typeof win.getComputedStyle === 'function'
        ? (el) => win.getComputedStyle(el)
        : null;
    const htmlBg = getStyle && doc.documentElement ? getStyle(doc.documentElement).backgroundColor : '';
    const bodyBg = getStyle && doc.body ? getStyle(doc.body).backgroundColor : '';
    const rootBg = !isTransparentColor(bodyBg)
        ? bodyBg
        : !isTransparentColor(htmlBg)
            ? htmlBg
            : '#0f172a';
    ctx.fillStyle = rootBg;
    ctx.fillRect(0, 0, viewportWidth, viewportHeight);
    const root = doc.body;
    if (!root || !getStyle) {
        return 0;
    }
    let paintedNodes = 0;
    const paintElement = (el, inheritedAlpha) => {
        if (paintedNodes >= MAX_PAINTED_NODES) {
            return;
        }
        if (SKIPPED_TAGS.has(el.tagName)) {
            return;
        }
        if (el.getAttribute('data-bug-smasher-ignore') === 'true') {
            return;
        }
        const style = getStyle(el);
        if (style.display === 'none' || style.visibility === 'hidden') {
            return;
        }
        const localOpacity = Number.parseFloat(style.opacity || '1');
        const alpha = inheritedAlpha * (Number.isFinite(localOpacity) ? localOpacity : 1);
        if (alpha <= 0.01) {
            return;
        }
        const rect = typeof el.getBoundingClientRect === 'function' ? el.getBoundingClientRect() : null;
        if (!rect) {
            return;
        }
        const drawX = rect.left - offsetX;
        const drawY = rect.top - offsetY;
        const drawW = rect.width;
        const drawH = rect.height;
        const inViewport = drawW > 0 &&
            drawH > 0 &&
            drawX + drawW > 0 &&
            drawY + drawH > 0 &&
            drawX < viewportWidth &&
            drawY < viewportHeight;
        const shouldClip = style.overflow === 'hidden' ||
            style.overflow === 'clip' ||
            style.overflowX === 'hidden' ||
            style.overflowY === 'hidden';
        if (inViewport) {
            paintedNodes += 1;
            const radius = parsePx(style.borderTopLeftRadius);
            const isRootBody = el === root;
            if (!isRootBody && !isTransparentColor(style.backgroundColor)) {
                ctx.save();
                ctx.globalAlpha = alpha;
                ctx.fillStyle = style.backgroundColor;
                traceRoundedRect(ctx, drawX, drawY, drawW, drawH, radius);
                ctx.fill();
                ctx.restore();
            }
            const bt = parsePx(style.borderTopWidth);
            const br = parsePx(style.borderRightWidth);
            const bb = parsePx(style.borderBottomWidth);
            const bl = parsePx(style.borderLeftWidth);
            if (bt > 0 || br > 0 || bb > 0 || bl > 0) {
                ctx.save();
                ctx.globalAlpha = alpha;
                if (bt > 0 &&
                    bt === br &&
                    br === bb &&
                    bb === bl &&
                    !isTransparentColor(style.borderTopColor)) {
                    ctx.strokeStyle = style.borderTopColor;
                    ctx.lineWidth = bt;
                    traceRoundedRect(ctx, drawX + bt / 2, drawY + bt / 2, Math.max(0, drawW - bt), Math.max(0, drawH - bt), radius);
                    ctx.stroke();
                }
                else {
                    if (bt > 0 && !isTransparentColor(style.borderTopColor)) {
                        ctx.fillStyle = style.borderTopColor;
                        ctx.fillRect(drawX, drawY, drawW, bt);
                    }
                    if (bb > 0 && !isTransparentColor(style.borderBottomColor)) {
                        ctx.fillStyle = style.borderBottomColor;
                        ctx.fillRect(drawX, drawY + drawH - bb, drawW, bb);
                    }
                    if (bl > 0 && !isTransparentColor(style.borderLeftColor)) {
                        ctx.fillStyle = style.borderLeftColor;
                        ctx.fillRect(drawX, drawY, bl, drawH);
                    }
                    if (br > 0 && !isTransparentColor(style.borderRightColor)) {
                        ctx.fillStyle = style.borderRightColor;
                        ctx.fillRect(drawX + drawW - br, drawY, br, drawH);
                    }
                }
                ctx.restore();
            }
            const tag = el.tagName;
            if (tag === 'CANVAS') {
                try {
                    ctx.save();
                    ctx.globalAlpha = alpha;
                    ctx.drawImage(el, drawX, drawY, drawW, drawH);
                    ctx.restore();
                }
                catch {
                    // Ignore tainted or non-preserved WebGL/WebGPU canvases
                }
                return;
            }
            if (tag === 'IMG') {
                const img = el;
                if (isSafeImageForCanvas(img, doc)) {
                    try {
                        ctx.save();
                        ctx.globalAlpha = alpha;
                        ctx.drawImage(img, drawX, drawY, drawW, drawH);
                        ctx.restore();
                    }
                    catch {
                        // Ignore cross-origin or broken image draws
                    }
                }
                return;
            }
            if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') {
                const inputType = tag === 'INPUT' ? (el.type || 'text').toLowerCase() : '';
                if (inputType === 'checkbox' || inputType === 'radio') {
                    const checked = el.checked;
                    if (checked) {
                        ctx.save();
                        ctx.globalAlpha = alpha;
                        ctx.fillStyle = !isTransparentColor(style.accentColor) ? style.accentColor : '#0f766e';
                        traceRoundedRect(ctx, drawX + 2, drawY + 2, Math.max(0, drawW - 4), Math.max(0, drawH - 4), 3);
                        ctx.fill();
                        ctx.restore();
                    }
                    return;
                }
                let value;
                if (tag === 'SELECT') {
                    const select = el;
                    value = select.selectedOptions?.[0]?.text ?? select.value ?? '';
                }
                else if (inputType === 'password') {
                    const rawLen = (el.value ?? '').length;
                    value = rawLen > 0 ? '•'.repeat(Math.min(12, rawLen)) : '';
                }
                else {
                    const field = el;
                    value = field.value || field.placeholder || '';
                }
                if (value) {
                    const padL = parsePx(style.paddingLeft) || 6;
                    const padR = parsePx(style.paddingRight) || 6;
                    const padT = parsePx(style.paddingTop) || 6;
                    const padB = parsePx(style.paddingBottom) || 6;
                    const fontSize = parsePx(style.fontSize) || 13;
                    const lineHeight = parsePx(style.lineHeight) || fontSize * 1.35;
                    ctx.save();
                    ctx.globalAlpha = alpha;
                    ctx.font = buildFontString(style);
                    ctx.fillStyle =
                        tag !== 'SELECT' && !el.value
                            ? '#64748b'
                            : style.color || '#0f172a';
                    if (tag === 'TEXTAREA') {
                        drawMultilineText(ctx, value, drawX + padL, drawY + padT, Math.max(0, drawW - padL - padR), Math.max(0, drawH - padT - padB), lineHeight, fontSize);
                    }
                    else {
                        drawClippedTextLine(ctx, value, drawX + padL, drawY, Math.max(0, drawW - padL - padR), drawH, fontSize);
                    }
                    ctx.restore();
                }
                return;
            }
        }
        if (shouldClip && inViewport) {
            ctx.save();
            ctx.beginPath();
            ctx.rect(drawX, drawY, drawW, drawH);
            ctx.clip();
        }
        const fontSize = parsePx(style.fontSize) || 14;
        const lineHeight = parsePx(style.lineHeight) || fontSize * 1.3;
        const fontString = buildFontString(style);
        const textColor = style.color || '#0f172a';
        for (const child of Array.from(el.childNodes)) {
            if (paintedNodes >= MAX_PAINTED_NODES) {
                break;
            }
            if (child.nodeType === 1) {
                paintElement(child, alpha);
            }
            else if (child.nodeType === 3) {
                const rawText = child.textContent ?? '';
                const trimmed = rawText.trim();
                if (!trimmed || !inViewport || isTransparentColor(textColor)) {
                    continue;
                }
                if (isPreformattedWhiteSpace(style.whiteSpace) && rawText.includes('\n')) {
                    const padL = parsePx(style.paddingLeft);
                    const padT = parsePx(style.paddingTop);
                    const padR = parsePx(style.paddingRight);
                    const padB = parsePx(style.paddingBottom);
                    const contentX = drawX + padL;
                    const contentY = drawY + padT;
                    const contentW = Math.max(0, drawW - padL - padR);
                    const contentH = Math.max(0, drawH - padT - padB);
                    ctx.save();
                    ctx.globalAlpha = alpha;
                    ctx.font = fontString;
                    ctx.fillStyle = textColor;
                    drawMultilineText(ctx, rawText.replace(/^\r?\n/, ''), contentX, contentY, contentW > 2 ? contentW : viewportWidth - contentX, contentH > 2 ? contentH : viewportHeight - contentY, lineHeight, fontSize);
                    ctx.restore();
                    continue;
                }
                let paintedViaRange = false;
                if (typeof doc.createRange === 'function') {
                    try {
                        const range = doc.createRange();
                        range.selectNodeContents(child);
                        const rects = typeof range.getClientRects === 'function' ? Array.from(range.getClientRects()) : [];
                        if (rects.length > 0) {
                            paintedViaRange = true;
                            ctx.save();
                            ctx.globalAlpha = alpha;
                            ctx.font = fontString;
                            ctx.fillStyle = textColor;
                            if (rects.length === 1) {
                                const r = rects[0];
                                drawClippedTextLine(ctx, trimmed, r.left - offsetX, r.top - offsetY, Math.max(r.width, viewportWidth - (r.left - offsetX)), r.height || lineHeight, fontSize);
                            }
                            else {
                                const r = rects[0];
                                drawClippedTextLine(ctx, trimmed, r.left - offsetX, r.top - offsetY, Math.max(drawW - parsePx(style.paddingLeft) - parsePx(style.paddingRight), r.width), r.height || lineHeight, fontSize);
                            }
                            ctx.restore();
                        }
                    }
                    catch {
                        // Fall back to parent-box text rendering
                    }
                }
                if (!paintedViaRange) {
                    const padL = parsePx(style.paddingLeft);
                    const padT = parsePx(style.paddingTop);
                    const padR = parsePx(style.paddingRight);
                    ctx.save();
                    ctx.globalAlpha = alpha;
                    ctx.font = fontString;
                    ctx.fillStyle = textColor;
                    drawClippedTextLine(ctx, trimmed, drawX + padL, drawY + padT, Math.max(0, drawW - padL - padR), Math.min(drawH, lineHeight), fontSize);
                    ctx.restore();
                }
            }
        }
        if (shouldClip && inViewport) {
            ctx.restore();
        }
    };
    paintElement(root, 1);
    return paintedNodes;
}
async function captureViaDisplayMedia(doc, crop) {
    if (typeof navigator === 'undefined' ||
        !navigator.mediaDevices ||
        typeof navigator.mediaDevices.getDisplayMedia !== 'function') {
        return null;
    }
    let stream = null;
    try {
        stream = await navigator.mediaDevices.getDisplayMedia({
            video: true,
            audio: false,
        });
        const video = doc.createElement('video');
        video.srcObject = stream;
        video.muted = true;
        await video.play();
        const width = video.videoWidth || Math.max(1, window.innerWidth || 1);
        const height = video.videoHeight || Math.max(1, window.innerHeight || 1);
        const targetWidth = crop && crop.width > 0 ? Math.max(1, Math.round(crop.width)) : width;
        const targetHeight = crop && crop.height > 0 ? Math.max(1, Math.round(crop.height)) : height;
        const canvas = doc.createElement('canvas');
        canvas.width = targetWidth;
        canvas.height = targetHeight;
        const ctx = canvas.getContext('2d');
        if (!ctx) {
            return null;
        }
        if (crop && crop.width > 0 && crop.height > 0) {
            ctx.drawImage(video, crop.x, crop.y, crop.width, crop.height, 0, 0, targetWidth, targetHeight);
        }
        else {
            ctx.drawImage(video, 0, 0, targetWidth, targetHeight);
        }
        return await canvasToPngResult(canvas);
    }
    catch {
        return null;
    }
    finally {
        if (stream) {
            for (const track of stream.getTracks()) {
                track.stop();
            }
        }
    }
}
export async function captureScreenshot(options = {}) {
    if (typeof options.customCapture === 'function') {
        try {
            const provided = await options.customCapture({ crop: options.crop });
            if (provided instanceof Uint8Array && provided.length > 0) {
                const copy = new Uint8Array(provided);
                return {
                    blob: new Blob([toArrayBuffer(copy)], { type: ArtifactMimeType.Png }),
                    bytes: copy,
                    mimeType: ArtifactMimeType.Png,
                    width: Math.max(1, Math.round(options.crop?.width ?? 1)),
                    height: Math.max(1, Math.round(options.crop?.height ?? 1)),
                    usedFallback: false,
                };
            }
            if (provided instanceof Blob && provided.size > 0) {
                const bytes = await blobToUint8Array(provided);
                return {
                    blob: provided,
                    bytes,
                    mimeType: ArtifactMimeType.Png,
                    width: Math.max(1, Math.round(options.crop?.width ?? 1)),
                    height: Math.max(1, Math.round(options.crop?.height ?? 1)),
                    usedFallback: false,
                };
            }
        }
        catch {
            // Fall through to DOM + canvas compositing or fallback PNG
        }
    }
    const doc = options.documentRef ?? (typeof document !== 'undefined' ? document : undefined);
    if (!doc) {
        return createFallbackScreenshot();
    }
    if (options.useDisplayMedia) {
        const displayResult = await captureViaDisplayMedia(doc, options.crop);
        if (displayResult) {
            return displayResult;
        }
    }
    try {
        if (typeof navigator !== 'undefined' && /jsdom/i.test(navigator.userAgent)) {
            return createFallbackScreenshot();
        }
        const viewportWidth = typeof window !== 'undefined' && window.innerWidth > 0 ? window.innerWidth : 1280;
        const viewportHeight = typeof window !== 'undefined' && window.innerHeight > 0 ? window.innerHeight : 720;
        const crop = options.crop;
        const offsetX = crop ? crop.x : 0;
        const offsetY = crop ? crop.y : 0;
        const outWidth = Math.max(1, Math.round(crop && crop.width > 0 ? crop.width : viewportWidth));
        const outHeight = Math.max(1, Math.round(crop && crop.height > 0 ? crop.height : viewportHeight));
        const composite = doc.createElement('canvas');
        composite.width = outWidth;
        composite.height = outHeight;
        const ctx = composite.getContext('2d');
        if (!ctx) {
            return createFallbackScreenshot();
        }
        paintDomIntoCanvas(ctx, doc, outWidth, outHeight, offsetX, offsetY);
        const result = await canvasToPngResult(composite);
        if (result) {
            return result;
        }
    }
    catch {
        // Graceful fallback in restricted or headless jsdom environments
    }
    return createFallbackScreenshot();
}
