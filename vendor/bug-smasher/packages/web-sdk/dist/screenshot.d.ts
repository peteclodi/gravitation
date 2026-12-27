import { ArtifactMimeType } from '@bug-smasher/shared/core';
import type { BoundingBox } from '@bug-smasher/shared/core';
export interface ScreenshotCaptureOptions {
    crop?: BoundingBox;
    customCapture?: (options?: {
        crop?: BoundingBox;
    }) => Promise<Blob | Uint8Array | null> | Blob | Uint8Array | null;
    useDisplayMedia?: boolean;
    documentRef?: Document;
}
export interface ScreenshotResult {
    blob: Blob;
    bytes: Uint8Array;
    mimeType: ArtifactMimeType.Png;
    width: number;
    height: number;
    usedFallback: boolean;
}
export declare function createFallbackPngBytes(): Uint8Array;
export declare function paintDomIntoCanvas(ctx: CanvasRenderingContext2D, doc: Document, viewportWidth: number, viewportHeight: number, offsetX?: number, offsetY?: number): number;
export declare function captureScreenshot(options?: ScreenshotCaptureOptions): Promise<ScreenshotResult>;
