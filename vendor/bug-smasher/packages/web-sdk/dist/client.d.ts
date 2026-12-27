import { AppCapability, AppParadigm, ArtifactMimeType, BugPlatform, BugPriority, BugSeverity, BugStatus, LogLevel, ReportSource, ReportType } from '@bug-smasher/shared/core';
import type { AppLogEntry, CaptureTarget, EnvironmentInfo, HostAppProfile, IngestBugResponse, NetworkLogEntry, WasmDiagnosticsSummary } from '@bug-smasher/shared/core';
import { CanvasContextTracker } from './capability-detector.js';
import type { LogAttributes } from './log-capture.js';
import { ObjectPicker } from './object-picker.js';
import type { CanvasObjectProvider } from './object-picker.js';
import type { ScreenshotCaptureOptions, ScreenshotResult } from './screenshot.js';
import type { WasmBridge } from './wasm-capture.js';
export declare enum SubmissionStage {
    Preparing = "preparing",
    Hashing = "hashing",
    Creating = "creating",
    Uploading = "uploading",
    Finalizing = "finalizing",
    Completed = "completed",
    Failed = "failed"
}
export type AllowedAttachmentMimeType = ArtifactMimeType.Png | ArtifactMimeType.Jpeg | ArtifactMimeType.Webp;
export declare const MAX_ATTACHED_IMAGES = 5;
export interface AttachedImageInput {
    filename: string;
    mimeType: AllowedAttachmentMimeType;
    bytes: Uint8Array;
}
export interface AttachedImageValidationResult {
    ok: boolean;
    image?: AttachedImageInput;
    error?: string;
}
export interface ResolvedDashboardLinks {
    detailUrl: string;
    queueUrl: string;
}
export declare function validateAttachedImage(bytes: Uint8Array, rawMimeType?: string, rawFilename?: string, index?: number): AttachedImageValidationResult;
export declare function resolveSafeDashboardUrl(candidate: string | undefined, fallbackEndpoint: string, bugId: string): ResolvedDashboardLinks | null;
export interface BugSmasherClientConfig {
    endpoint: string;
    dashboardUrl?: string;
    ingestKey: string;
    projectId?: string;
    appVersion?: string;
    platform?: BugPlatform;
    appParadigm?: AppParadigm;
    capabilities?: AppCapability[];
    environmentOverrides?: Partial<EnvironmentInfo>;
    captureConsole?: boolean;
    captureNetwork?: boolean;
    captureWasm?: boolean;
    captureComputedCss?: boolean;
    maxLogEntries?: number;
    maxNetworkEntries?: number;
    fetchImpl?: typeof fetch;
    screenshotProvider?: ScreenshotCaptureOptions['customCapture'];
}
export interface SubmitBugInput {
    title: string;
    description: string;
    reportType?: ReportType;
    reportSource?: ReportSource;
    severity?: BugSeverity;
    priority?: BugPriority;
    captureTarget?: CaptureTarget;
    includeScreenshot?: boolean;
    includeAppLogs?: boolean;
    includeNetworkLogs?: boolean;
    includeWasmDiagnostics?: boolean;
    screenshot?: ScreenshotResult;
    attachments?: AttachedImageInput[];
    tags?: string[];
    reporterEmail?: string;
    onProgress?: (stage: SubmissionStage, detail?: string) => void;
}
export interface SubmitBugResult {
    bugId: string;
    status: BugStatus;
    uploadedArtifactIds: string[];
    createdAt: string;
    dashboardUrl?: string;
}
export declare function sha256Hex(bytes: Uint8Array): Promise<string>;
export declare function parseIngestBugResponse(raw: unknown): IngestBugResponse;
export declare class BugSmasherClient {
    private readonly endpoint;
    private readonly dashboardUrl?;
    private readonly ingestKey;
    private readonly projectId?;
    private readonly appVersion?;
    private readonly platformOverride?;
    private readonly appParadigmOverride?;
    private readonly capabilitiesOverride?;
    private readonly captureConsoleEnabled;
    private readonly captureNetworkEnabled;
    private readonly captureWasmEnabled;
    private readonly captureComputedCssEnabled;
    private readonly environmentOverrides?;
    private readonly screenshotProvider?;
    private readonly transportFetch;
    private readonly logCapture;
    private readonly networkCapture;
    private readonly wasmCapture;
    private readonly canvasTracker;
    private readonly objectPicker;
    private destroyed;
    constructor(config: BugSmasherClientConfig);
    registerObjectProvider(provider: CanvasObjectProvider): () => void;
    registerWasmBridge(bridge: WasmBridge): () => void;
    getObjectPicker(): ObjectPicker;
    log(level: LogLevel, source: string, message: string, attributes?: LogAttributes, stack?: string): void;
    getAppLogs(): AppLogEntry[];
    getNetworkLogs(): NetworkLogEntry[];
    getWasmDiagnostics(): WasmDiagnosticsSummary;
    getHostAppProfile(documentRef?: Document): HostAppProfile;
    getCanvasContextTracker(): CanvasContextTracker;
    collectEnvironment(): EnvironmentInfo;
    captureScreenshot(options?: ScreenshotCaptureOptions): Promise<ScreenshotResult>;
    captureAndSubmit(input: SubmitBugInput): Promise<SubmitBugResult>;
    destroy(): void;
}
