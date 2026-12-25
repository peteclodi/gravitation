import { ArtifactMimeType } from '@bug-smasher/shared';
// Valid 1x1 transparent PNG (67 bytes, passes PNG magic byte + chunk validation).
const FALLBACK_PNG_BYTES = new Uint8Array([
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d, 0xb4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
    0x42, 0x60, 0x82,
]);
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
        // Fall through to data URL attempt or fallback
    }
    return null;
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
            // Fall through to canvas compositing or fallback PNG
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
        ctx.fillStyle = '#0f172a';
        ctx.fillRect(0, 0, outWidth, outHeight);
        const canvases = Array.from(doc.querySelectorAll('canvas'));
        for (const sourceCanvas of canvases) {
            if (sourceCanvas.getAttribute('data-bug-smasher-ignore') === 'true') {
                continue;
            }
            const rect = sourceCanvas.getBoundingClientRect();
            if (rect.width <= 0 || rect.height <= 0) {
                continue;
            }
            try {
                ctx.drawImage(sourceCanvas, rect.left - offsetX, rect.top - offsetY, rect.width, rect.height);
            }
            catch {
                // Ignore tainted or non-preserved WebGL/WebGPU canvases
            }
        }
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
