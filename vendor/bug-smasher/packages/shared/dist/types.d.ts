import type { AppCapability, AppParadigm, ArtifactKind, ArtifactMimeType, BugPlatform, BugPriority, BugSeverity, BugStatus, CanvasContextKind, CaptureTargetKind, CommentAuthorType, LogLevel, McpScope, ReportSource, ReportType, UserRole, UserStatus, WidgetCorner, WidgetTheme } from './enums.js';
export interface BoundingBox {
    x: number;
    y: number;
    width: number;
    height: number;
}
export interface WidgetConfig {
    corner: WidgetCorner;
    theme: WidgetTheme;
    hotkey: string;
    captureConsole: boolean;
    captureNetwork: boolean;
    captureWasm: boolean;
    maxLogEntries: number;
    maxNetworkEntries: number;
    allowedOrigins: string[];
}
export interface Project {
    id: string;
    name: string;
    slug: string;
    platform: BugPlatform;
    createdAt: string;
    updatedAt: string;
    widgetConfig: WidgetConfig;
    ingestKeyPrefix: string;
    targets?: string[];
}
export interface ProjectWithKey extends Project {
    ingestKey: string;
}
export interface CanvasSurfaceInfo {
    contextType: CanvasContextKind;
    width: number;
    height: number;
    selector?: string;
    renderer?: string;
    vendor?: string;
    hasObjectProvider: boolean;
}
export interface HostAppProfile {
    platform: BugPlatform;
    paradigm: AppParadigm;
    capabilities: AppCapability[];
    canvases?: CanvasSurfaceInfo[];
    touchFriendly: boolean;
    summary: string;
}
export interface EnvironmentInfo {
    platform: BugPlatform;
    appVersion?: string;
    userAgent?: string;
    osName?: string;
    osVersion?: string;
    locale?: string;
    timezone?: string;
    url?: string;
    viewportWidth?: number;
    viewportHeight?: number;
    devicePixelRatio?: number;
    gpuRenderer?: string;
    cpuCores?: number;
    memoryMb?: number;
    hostProfile?: HostAppProfile;
}
export interface WasmModuleInfo {
    name: string;
    version?: string;
    memoryBytes: number;
    memoryPages: number;
    tableLength?: number;
    lastPanicMessage?: string;
    lastPanicLocation?: string;
}
export interface WasmDiagnosticsSummary {
    modules: WasmModuleInfo[];
    totalMemoryBytes: number;
    panicCount: number;
    capturedAt: string;
    customState?: Record<string, string | number | boolean | null>;
}
export interface CapturedObjectDescriptor {
    id: string;
    kind: CaptureTargetKind;
    label?: string;
    selector?: string;
    tagName?: string;
    boundingBox?: BoundingBox;
    attributes: Record<string, string>;
    computedStyles?: Record<string, string>;
    canvasContext?: CanvasSurfaceInfo;
}
export interface CaptureTarget {
    kind: CaptureTargetKind;
    boundingBox?: BoundingBox;
    objects: CapturedObjectDescriptor[];
    note?: string;
}
export interface AppLogEntry {
    timestamp: string;
    level: LogLevel;
    source: string;
    message: string;
    stack?: string;
    attributes?: Record<string, string | number | boolean | null>;
}
export interface NetworkLogEntry {
    timestamp: string;
    method: string;
    url: string;
    status: number;
    durationMs: number;
    requestHeaders?: Record<string, string>;
    responseHeaders?: Record<string, string>;
    errorMessage?: string;
}
export interface ArtifactManifestItem {
    artifactId: string;
    kind: ArtifactKind;
    filename: string;
    mimeType: ArtifactMimeType;
    sizeBytes: number;
    sha256: string;
}
export interface ArtifactRef extends ArtifactManifestItem {
    gcsPath: string;
    uploadedAt?: string;
    verified: boolean;
}
export interface BugReport {
    id: string;
    projectId: string;
    reportType?: ReportType;
    reportSource?: ReportSource;
    reportTarget?: string;
    title: string;
    description: string;
    severity: BugSeverity;
    priority?: BugPriority;
    status: BugStatus;
    platform: BugPlatform;
    environment: EnvironmentInfo;
    captureTarget?: CaptureTarget;
    wasmDiagnostics?: WasmDiagnosticsSummary;
    artifacts: ArtifactRef[];
    tags: string[];
    reporterEmail?: string;
    assignee?: string;
    createdAt: string;
    updatedAt: string;
    finalizedAt?: string;
    commentCount: number;
}
export interface BugComment {
    id: string;
    bugId: string;
    projectId: string;
    authorId: string;
    authorName: string;
    authorType: CommentAuthorType;
    body: string;
    createdAt: string;
}
export interface McpKeySummary {
    id: string;
    projectId: string;
    projectIds?: string[] | null;
    name: string;
    keyPrefix: string;
    scopes: McpScope[];
    createdBy: string;
    createdAt: string;
    lastUsedAt?: string;
    revokedAt?: string;
}
export interface McpToolInvocationResult {
    toolName: string;
    ok: boolean;
    durationMs: number;
    outputSummary: string;
    errorCode?: string;
}
export interface AuditLogEntry {
    id: string;
    projectId?: string;
    actorId: string;
    actorType: CommentAuthorType;
    action: string;
    resourceType: string;
    resourceId: string;
    metadata?: Record<string, string | number | boolean | null>;
    createdAt: string;
}
export interface IngestBugRequest {
    projectId?: string;
    reportType?: ReportType;
    reportSource?: ReportSource;
    reportTarget?: string;
    title: string;
    description: string;
    severity?: BugSeverity;
    priority?: BugPriority;
    platform: BugPlatform;
    environment: EnvironmentInfo;
    captureTarget?: CaptureTarget;
    wasmDiagnostics?: WasmDiagnosticsSummary;
    appLogs?: AppLogEntry[];
    networkLogs?: NetworkLogEntry[];
    artifacts: ArtifactManifestItem[];
    tags?: string[];
    reporterEmail?: string;
}
export interface ArtifactUploadGrant {
    artifactId: string;
    uploadUrl: string;
    gcsPath: string;
    expiresAt: string;
}
export interface IngestBugResponse {
    bugId: string;
    status: BugStatus;
    uploadGrants: ArtifactUploadGrant[];
    createdAt: string;
    dashboardUrl?: string;
}
export interface AdminCreateReportRequest {
    projectId: string;
    reportType?: ReportType;
    reportTarget?: string;
    title: string;
    description?: string;
    priority?: BugPriority;
    platform?: BugPlatform;
    tags?: string[];
    artifacts?: ArtifactManifestItem[];
}
export interface FinalizeBugRequest {
    bugId: string;
    uploadedArtifactIds: string[];
}
export interface UserRecord {
    id: string;
    uid: string | null;
    email: string;
    displayName: string;
    role: UserRole;
    status: UserStatus;
    projectIds: string[] | null;
    createdAt: string;
    updatedAt: string;
    requestedAt?: string;
    lastAttemptAt?: string;
    attemptCount?: number;
    lastLoginAt?: string;
    reviewedBy?: string;
    reviewedAt?: string;
    invitedBy?: string;
}
