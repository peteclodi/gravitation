import type { BoundingBox, CanvasSurfaceInfo, CapturedObjectDescriptor, CaptureTarget } from '@bug-smasher/shared';
export declare enum PickerMode {
    Single = "single",
    Group = "group",
    Marquee = "marquee"
}
export interface CanvasObjectProvider {
    id: string;
    canvas: HTMLCanvasElement;
    hitTest: (canvasX: number, canvasY: number, viewportX: number, viewportY: number) => CapturedObjectDescriptor | null;
    queryRect: (canvasRect: BoundingBox, viewportRect: BoundingBox) => CapturedObjectDescriptor[];
}
export interface ObjectPickerStartOptions {
    documentRef?: Document;
    includeComputedStyles?: boolean;
    onSelectionChange?: (selected: readonly CapturedObjectDescriptor[]) => void;
}
export interface DescribeDomOptions {
    customId?: string;
    includeComputedStyles?: boolean;
    canvasContextLookup?: (canvas: HTMLCanvasElement) => CanvasSurfaceInfo | undefined;
}
export declare function extractComputedStyles(element: Element): Record<string, string> | undefined;
export declare function rectsIntersect(a: BoundingBox, b: BoundingBox): boolean;
export declare function computeUnionBoundingBox(boxes: readonly BoundingBox[]): BoundingBox | undefined;
export declare function buildSafeCssSelector(element: Element): string;
export declare function describeDomElement(element: Element, customIdOrOptions?: string | DescribeDomOptions): CapturedObjectDescriptor;
export declare class ObjectPicker {
    private readonly providers;
    private canvasContextLookup?;
    private activeCleanup;
    private activeResolve;
    setCanvasContextLookup(lookup: ((canvas: HTMLCanvasElement) => CanvasSurfaceInfo | undefined) | undefined): void;
    getProviders(): CanvasObjectProvider[];
    registerObjectProvider(provider: CanvasObjectProvider): () => void;
    unregisterObjectProvider(id: string): void;
    getProviderCount(): number;
    queryPoint(viewportX: number, viewportY: number, documentRef?: Document, includeComputedStyles?: boolean): CapturedObjectDescriptor[];
    queryMarqueeRect(viewportRect: BoundingBox, documentRef?: Document, includeComputedStyles?: boolean): CapturedObjectDescriptor[];
    pickSingle(options?: ObjectPickerStartOptions): Promise<CaptureTarget | null>;
    pickGroup(options?: ObjectPickerStartOptions): Promise<CaptureTarget | null>;
    pickMarquee(options?: ObjectPickerStartOptions): Promise<CaptureTarget | null>;
    cancel(): void;
    start(mode: PickerMode, options?: ObjectPickerStartOptions): Promise<CaptureTarget | null>;
}
