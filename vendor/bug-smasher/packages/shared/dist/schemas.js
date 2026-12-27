import { z } from 'zod';
import { AppCapability, AppParadigm, ArtifactKind, ArtifactMimeType, BugPlatform, BugPriority, BugSeverity, BugStatus, CanvasContextKind, CaptureTargetKind, CommentAuthorType, LogLevel, McpScope, ReportSource, ReportType, WidgetCorner, WidgetTheme, } from './enums.js';
import { ALLOWED_ARTIFACT_MIME_TYPES, MAX_ARTIFACT_BYTES, MAX_BUG_TOTAL_BYTES, MAX_PROJECT_TARGETS, MAX_TARGET_NAME_LENGTH, } from './constants.js';
// Disable Zod v4 eval-based JIT compilation so strict CSP (`script-src 'self'` without `unsafe-eval`) never fires a SecurityPolicyViolationEvent.
z.config({ jitless: true });
export { ALLOWED_ARTIFACT_MIME_TYPES, MAX_ARTIFACT_BYTES, MAX_BUG_TOTAL_BYTES, MAX_PROJECT_TARGETS, MAX_TARGET_NAME_LENGTH, };
export const ReportTargetSchema = z.string().trim().min(1).max(MAX_TARGET_NAME_LENGTH);
export const ProjectTargetsSchema = z
    .array(ReportTargetSchema)
    .max(MAX_PROJECT_TARGETS)
    .refine((items) => new Set(items).size === items.length, {
    message: 'Project targets must be unique',
});
const PrimitiveAttrValueSchema = z.union([z.string(), z.number(), z.boolean(), z.null()]);
export const BoundingBoxSchema = z
    .object({
    x: z.number().finite(),
    y: z.number().finite(),
    width: z.number().finite().nonnegative(),
    height: z.number().finite().nonnegative(),
})
    .strict();
export const WidgetConfigSchema = z
    .object({
    corner: z.enum(WidgetCorner),
    theme: z.enum(WidgetTheme),
    hotkey: z.string().min(1).max(64),
    captureConsole: z.boolean(),
    captureNetwork: z.boolean(),
    captureWasm: z.boolean(),
    maxLogEntries: z.number().int().min(10).max(5000),
    maxNetworkEntries: z.number().int().min(10).max(2000),
    allowedOrigins: z.array(z.string().min(1).max(256)).max(50),
})
    .strict();
export const CanvasSurfaceInfoSchema = z
    .object({
    contextType: z.enum(CanvasContextKind),
    width: z.number().int().nonnegative(),
    height: z.number().int().nonnegative(),
    selector: z.string().max(512).optional(),
    renderer: z.string().max(256).optional(),
    vendor: z.string().max(256).optional(),
    hasObjectProvider: z.boolean(),
})
    .strict();
export const HostAppProfileSchema = z
    .object({
    platform: z.enum(BugPlatform),
    paradigm: z.enum(AppParadigm),
    capabilities: z.array(z.enum(AppCapability)).max(24),
    canvases: z.array(CanvasSurfaceInfoSchema).max(32).optional(),
    touchFriendly: z.boolean(),
    summary: z.string().min(1).max(256),
})
    .strict();
export const EnvironmentInfoSchema = z
    .object({
    platform: z.enum(BugPlatform),
    appVersion: z.string().max(128).optional(),
    userAgent: z.string().max(512).optional(),
    osName: z.string().max(128).optional(),
    osVersion: z.string().max(128).optional(),
    locale: z.string().max(64).optional(),
    timezone: z.string().max(64).optional(),
    url: z.string().max(2048).optional(),
    viewportWidth: z.number().int().nonnegative().optional(),
    viewportHeight: z.number().int().nonnegative().optional(),
    devicePixelRatio: z.number().positive().max(16).optional(),
    gpuRenderer: z.string().max(256).optional(),
    cpuCores: z.number().int().positive().max(1024).optional(),
    memoryMb: z.number().nonnegative().optional(),
    hostProfile: HostAppProfileSchema.optional(),
})
    .strict();
export const WasmModuleInfoSchema = z
    .object({
    name: z.string().min(1).max(128),
    version: z.string().max(64).optional(),
    memoryBytes: z.number().int().nonnegative(),
    memoryPages: z.number().int().nonnegative(),
    tableLength: z.number().int().nonnegative().optional(),
    lastPanicMessage: z.string().max(4096).optional(),
    lastPanicLocation: z.string().max(512).optional(),
})
    .strict();
export const WasmDiagnosticsSummarySchema = z
    .object({
    modules: z.array(WasmModuleInfoSchema).max(32),
    totalMemoryBytes: z.number().int().nonnegative(),
    panicCount: z.number().int().nonnegative(),
    capturedAt: z.string().min(1).max(64),
    customState: z.record(z.string(), PrimitiveAttrValueSchema).optional(),
})
    .strict();
export const CapturedObjectDescriptorSchema = z
    .object({
    id: z.string().min(1).max(128),
    kind: z.enum(CaptureTargetKind),
    label: z.string().max(256).optional(),
    selector: z.string().max(512).optional(),
    tagName: z.string().max(64).optional(),
    boundingBox: BoundingBoxSchema.optional(),
    attributes: z.record(z.string(), z.string().max(1024)),
    computedStyles: z
        .record(z.string().max(64), z.string().max(256))
        .refine((styles) => Object.keys(styles).length <= 64, 'computedStyles supports at most 64 keys')
        .optional(),
    canvasContext: CanvasSurfaceInfoSchema.optional(),
})
    .strict();
export const CaptureTargetSchema = z
    .object({
    kind: z.enum(CaptureTargetKind),
    boundingBox: BoundingBoxSchema.optional(),
    objects: z.array(CapturedObjectDescriptorSchema).max(200),
    note: z.string().max(2048).optional(),
})
    .strict();
export const AppLogEntrySchema = z
    .object({
    timestamp: z.string().min(1).max(64),
    level: z.enum(LogLevel),
    source: z.string().min(1).max(128),
    message: z.string().max(16384),
    stack: z.string().max(32768).optional(),
    attributes: z.record(z.string(), PrimitiveAttrValueSchema).optional(),
})
    .strict();
export const NetworkLogEntrySchema = z
    .object({
    timestamp: z.string().min(1).max(64),
    method: z.string().min(1).max(16),
    url: z.string().min(1).max(2048),
    status: z.number().int().min(0).max(599),
    durationMs: z.number().nonnegative(),
    requestHeaders: z.record(z.string(), z.string().max(4096)).optional(),
    responseHeaders: z.record(z.string(), z.string().max(4096)).optional(),
    errorMessage: z.string().max(2048).optional(),
})
    .strict();
export const ArtifactManifestItemSchema = z
    .object({
    artifactId: z.string().min(1).max(128),
    kind: z.enum(ArtifactKind),
    filename: z
        .string()
        .min(1)
        .max(255)
        .refine((name) => !name.includes('/') && !name.includes('\\') && !name.includes('..'), 'Filename must not contain path traversal characters'),
    mimeType: z.enum(ArtifactMimeType),
    sizeBytes: z.number().int().positive().max(MAX_ARTIFACT_BYTES),
    sha256: z.string().regex(/^[a-fA-F0-9]{64}$/, 'sha256 must be 64 hex characters'),
})
    .strict();
export const ArtifactRefSchema = ArtifactManifestItemSchema.extend({
    gcsPath: z.string().min(1).max(512),
    uploadedAt: z.string().max(64).optional(),
    verified: z.boolean(),
});
export const BugReportSchema = z.object({
    id: z.string().min(1).max(128),
    projectId: z.string().min(1).max(128),
    reportType: z.enum(ReportType).optional(),
    reportSource: z.enum(ReportSource).optional(),
    reportTarget: ReportTargetSchema.optional(),
    title: z.string().min(1).max(256),
    description: z.string().max(32768),
    severity: z.enum(BugSeverity),
    priority: z.enum(BugPriority).optional(),
    status: z.enum(BugStatus),
    platform: z.enum(BugPlatform),
    environment: EnvironmentInfoSchema,
    captureTarget: CaptureTargetSchema.optional(),
    wasmDiagnostics: WasmDiagnosticsSummarySchema.optional(),
    artifacts: z.array(ArtifactRefSchema).max(20),
    tags: z.array(z.string().min(1).max(64)).max(32),
    reporterEmail: z.string().email().max(254).optional(),
    assignee: z.string().max(128).optional(),
    createdAt: z.string().min(1).max(64),
    updatedAt: z.string().min(1).max(64),
    finalizedAt: z.string().max(64).optional(),
    commentCount: z.number().int().nonnegative(),
});
export const BugCommentSchema = z.object({
    id: z.string().min(1).max(128),
    bugId: z.string().min(1).max(128),
    projectId: z.string().min(1).max(128),
    authorId: z.string().min(1).max(128),
    authorName: z.string().min(1).max(128),
    authorType: z.enum(CommentAuthorType),
    body: z.string().min(1).max(16384),
    createdAt: z.string().min(1).max(64),
});
export const McpKeySummarySchema = z.object({
    id: z.string().min(1).max(128),
    projectId: z.string().min(1).max(128),
    projectIds: z.array(z.string().min(1).max(128)).min(1).max(100).nullable().optional(),
    name: z.string().min(1).max(128),
    keyPrefix: z.string().min(1).max(32),
    scopes: z.array(z.enum(McpScope)).min(1),
    createdBy: z.string().min(1).max(128),
    createdAt: z.string().min(1).max(64),
    lastUsedAt: z.string().max(64).optional(),
    revokedAt: z.string().max(64).optional(),
});
export const McpToolInvocationResultSchema = z.object({
    toolName: z.string().min(1).max(128),
    ok: z.boolean(),
    durationMs: z.number().nonnegative(),
    outputSummary: z.string().max(8192),
    errorCode: z.string().max(64).optional(),
});
export const AuditLogEntrySchema = z.object({
    id: z.string().min(1).max(128),
    projectId: z.string().max(128).optional(),
    actorId: z.string().min(1).max(128),
    actorType: z.enum(CommentAuthorType),
    action: z.string().min(1).max(128),
    resourceType: z.string().min(1).max(64),
    resourceId: z.string().min(1).max(128),
    metadata: z.record(z.string(), PrimitiveAttrValueSchema).optional(),
    createdAt: z.string().min(1).max(64),
});
export const IngestBugRequestSchema = z
    .object({
    projectId: z.string().min(1).max(128).optional(),
    reportType: z.enum(ReportType).optional(),
    reportSource: z.enum(ReportSource).optional(),
    reportTarget: ReportTargetSchema.optional(),
    title: z.string().min(1).max(256),
    description: z.string().max(32768),
    severity: z.enum(BugSeverity).optional(),
    priority: z.enum(BugPriority).optional(),
    platform: z.enum(BugPlatform),
    environment: EnvironmentInfoSchema,
    captureTarget: CaptureTargetSchema.optional(),
    wasmDiagnostics: WasmDiagnosticsSummarySchema.optional(),
    appLogs: z.array(AppLogEntrySchema).max(5000).optional(),
    networkLogs: z.array(NetworkLogEntrySchema).max(2000).optional(),
    artifacts: z.array(ArtifactManifestItemSchema).max(20),
    tags: z.array(z.string().min(1).max(64)).max(32).optional(),
    reporterEmail: z.string().email().max(254).optional(),
})
    .strict()
    .refine((req) => req.severity !== undefined || req.priority !== undefined, {
    message: 'Either priority or severity must be provided',
    path: ['priority'],
})
    .refine((req) => {
    const totalBytes = req.artifacts.reduce((sum, item) => sum + item.sizeBytes, 0);
    return totalBytes <= MAX_BUG_TOTAL_BYTES;
}, {
    message: `Total artifact size exceeds maximum allowed (${MAX_BUG_TOTAL_BYTES} bytes)`,
    path: ['artifacts'],
});
export const ArtifactUploadGrantSchema = z.object({
    artifactId: z.string().min(1).max(128),
    uploadUrl: z.string().url().max(4096),
    gcsPath: z.string().min(1).max(512),
    expiresAt: z.string().min(1).max(64),
});
export const IngestBugResponseSchema = z.object({
    bugId: z.string().min(1).max(128),
    status: z.enum(BugStatus),
    uploadGrants: z.array(ArtifactUploadGrantSchema),
    createdAt: z.string().min(1).max(64),
    dashboardUrl: z.string().url().max(2048).optional(),
});
export const AdminCreateReportRequestSchema = z
    .object({
    projectId: z.string().min(1).max(128),
    reportType: z.enum(ReportType).default(ReportType.Bug),
    reportTarget: ReportTargetSchema.optional(),
    title: z.string().trim().min(1).max(256),
    description: z.string().max(32768).default(''),
    priority: z.enum(BugPriority).default(BugPriority.P3),
    platform: z.enum(BugPlatform).optional(),
    tags: z.array(z.string().min(1).max(64)).max(32).optional(),
    artifacts: z.array(ArtifactManifestItemSchema).max(20).default([]),
})
    .strict()
    .refine((req) => {
    const totalBytes = req.artifacts.reduce((sum, item) => sum + item.sizeBytes, 0);
    return totalBytes <= MAX_BUG_TOTAL_BYTES;
}, {
    message: `Total artifact size exceeds maximum allowed (${MAX_BUG_TOTAL_BYTES} bytes)`,
    path: ['artifacts'],
});
export const FinalizeBugRequestSchema = z
    .object({
    bugId: z.string().min(1).max(128),
    uploadedArtifactIds: z.array(z.string().min(1).max(128)).max(20),
})
    .strict();
