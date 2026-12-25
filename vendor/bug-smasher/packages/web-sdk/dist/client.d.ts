import { AppCapability, AppParadigm, BugPlatform, BugPriority, BugSeverity, BugStatus, LogLevel } from '@bug-smasher/shared';
import type { AppLogEntry, CaptureTarget, EnvironmentInfo, HostAppProfile, NetworkLogEntry, WasmDiagnosticsSummary } from '@bug-smasher/shared';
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
export interface BugSmasherClientConfig {
    endpoint: string;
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
    severity?: BugSeverity;
    priority?: BugPriority;
    captureTarget?: CaptureTarget;
    includeScreenshot?: boolean;
    includeAppLogs?: boolean;
    includeNetworkLogs?: boolean;
    includeWasmDiagnostics?: boolean;
    screenshot?: ScreenshotResult;
    tags?: string[];
    reporterEmail?: string;
    onProgress?: (stage: SubmissionStage, detail?: string) => void;
}
export interface SubmitBugResult {
    bugId: string;
    status: BugStatus;
    uploadedArtifactIds: string[];
    createdAt: string;
}
export declare function sha256Hex(bytes: Uint8Array): Promise<string>;
export declare class BugSmasherClient {
    private readonly endpoint;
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
