import { z } from 'zod';
import { AppCapability, AppParadigm, ArtifactKind, ArtifactMimeType, BugPlatform, BugPriority, BugSeverity, BugStatus, CanvasContextKind, CaptureTargetKind, CommentAuthorType, LogLevel, McpScope, ReportSource, ReportType, WidgetCorner, WidgetTheme } from './enums.js';
import { ALLOWED_ARTIFACT_MIME_TYPES, MAX_ARTIFACT_BYTES, MAX_BUG_TOTAL_BYTES, MAX_PROJECT_TARGETS, MAX_TARGET_NAME_LENGTH } from './constants.js';
export { ALLOWED_ARTIFACT_MIME_TYPES, MAX_ARTIFACT_BYTES, MAX_BUG_TOTAL_BYTES, MAX_PROJECT_TARGETS, MAX_TARGET_NAME_LENGTH, };
export declare const ReportTargetSchema: z.ZodString;
export declare const ProjectTargetsSchema: z.ZodArray<z.ZodString>;
export declare const BoundingBoxSchema: z.ZodObject<{
    x: z.ZodNumber;
    y: z.ZodNumber;
    width: z.ZodNumber;
    height: z.ZodNumber;
}, z.core.$strict>;
export declare const WidgetConfigSchema: z.ZodObject<{
    corner: z.ZodEnum<typeof WidgetCorner>;
    theme: z.ZodEnum<typeof WidgetTheme>;
    hotkey: z.ZodString;
    captureConsole: z.ZodBoolean;
    captureNetwork: z.ZodBoolean;
    captureWasm: z.ZodBoolean;
    maxLogEntries: z.ZodNumber;
    maxNetworkEntries: z.ZodNumber;
    allowedOrigins: z.ZodArray<z.ZodString>;
}, z.core.$strict>;
export declare const CanvasSurfaceInfoSchema: z.ZodObject<{
    contextType: z.ZodEnum<typeof CanvasContextKind>;
    width: z.ZodNumber;
    height: z.ZodNumber;
    selector: z.ZodOptional<z.ZodString>;
    renderer: z.ZodOptional<z.ZodString>;
    vendor: z.ZodOptional<z.ZodString>;
    hasObjectProvider: z.ZodBoolean;
}, z.core.$strict>;
export declare const HostAppProfileSchema: z.ZodObject<{
    platform: z.ZodEnum<typeof BugPlatform>;
    paradigm: z.ZodEnum<typeof AppParadigm>;
    capabilities: z.ZodArray<z.ZodEnum<typeof AppCapability>>;
    canvases: z.ZodOptional<z.ZodArray<z.ZodObject<{
        contextType: z.ZodEnum<typeof CanvasContextKind>;
        width: z.ZodNumber;
        height: z.ZodNumber;
        selector: z.ZodOptional<z.ZodString>;
        renderer: z.ZodOptional<z.ZodString>;
        vendor: z.ZodOptional<z.ZodString>;
        hasObjectProvider: z.ZodBoolean;
    }, z.core.$strict>>>;
    touchFriendly: z.ZodBoolean;
    summary: z.ZodString;
}, z.core.$strict>;
export declare const EnvironmentInfoSchema: z.ZodObject<{
    platform: z.ZodEnum<typeof BugPlatform>;
    appVersion: z.ZodOptional<z.ZodString>;
    userAgent: z.ZodOptional<z.ZodString>;
    osName: z.ZodOptional<z.ZodString>;
    osVersion: z.ZodOptional<z.ZodString>;
    locale: z.ZodOptional<z.ZodString>;
    timezone: z.ZodOptional<z.ZodString>;
    url: z.ZodOptional<z.ZodString>;
    viewportWidth: z.ZodOptional<z.ZodNumber>;
    viewportHeight: z.ZodOptional<z.ZodNumber>;
    devicePixelRatio: z.ZodOptional<z.ZodNumber>;
    gpuRenderer: z.ZodOptional<z.ZodString>;
    cpuCores: z.ZodOptional<z.ZodNumber>;
    memoryMb: z.ZodOptional<z.ZodNumber>;
    hostProfile: z.ZodOptional<z.ZodObject<{
        platform: z.ZodEnum<typeof BugPlatform>;
        paradigm: z.ZodEnum<typeof AppParadigm>;
        capabilities: z.ZodArray<z.ZodEnum<typeof AppCapability>>;
        canvases: z.ZodOptional<z.ZodArray<z.ZodObject<{
            contextType: z.ZodEnum<typeof CanvasContextKind>;
            width: z.ZodNumber;
            height: z.ZodNumber;
            selector: z.ZodOptional<z.ZodString>;
            renderer: z.ZodOptional<z.ZodString>;
            vendor: z.ZodOptional<z.ZodString>;
            hasObjectProvider: z.ZodBoolean;
        }, z.core.$strict>>>;
        touchFriendly: z.ZodBoolean;
        summary: z.ZodString;
    }, z.core.$strict>>;
}, z.core.$strict>;
export declare const WasmModuleInfoSchema: z.ZodObject<{
    name: z.ZodString;
    version: z.ZodOptional<z.ZodString>;
    memoryBytes: z.ZodNumber;
    memoryPages: z.ZodNumber;
    tableLength: z.ZodOptional<z.ZodNumber>;
    lastPanicMessage: z.ZodOptional<z.ZodString>;
    lastPanicLocation: z.ZodOptional<z.ZodString>;
}, z.core.$strict>;
export declare const WasmDiagnosticsSummarySchema: z.ZodObject<{
    modules: z.ZodArray<z.ZodObject<{
        name: z.ZodString;
        version: z.ZodOptional<z.ZodString>;
        memoryBytes: z.ZodNumber;
        memoryPages: z.ZodNumber;
        tableLength: z.ZodOptional<z.ZodNumber>;
        lastPanicMessage: z.ZodOptional<z.ZodString>;
        lastPanicLocation: z.ZodOptional<z.ZodString>;
    }, z.core.$strict>>;
    totalMemoryBytes: z.ZodNumber;
    panicCount: z.ZodNumber;
    capturedAt: z.ZodString;
    customState: z.ZodOptional<z.ZodRecord<z.ZodString, z.ZodUnion<readonly [z.ZodString, z.ZodNumber, z.ZodBoolean, z.ZodNull]>>>;
}, z.core.$strict>;
export declare const CapturedObjectDescriptorSchema: z.ZodObject<{
    id: z.ZodString;
    kind: z.ZodEnum<typeof CaptureTargetKind>;
    label: z.ZodOptional<z.ZodString>;
    selector: z.ZodOptional<z.ZodString>;
    tagName: z.ZodOptional<z.ZodString>;
    boundingBox: z.ZodOptional<z.ZodObject<{
        x: z.ZodNumber;
        y: z.ZodNumber;
        width: z.ZodNumber;
        height: z.ZodNumber;
    }, z.core.$strict>>;
    attributes: z.ZodRecord<z.ZodString, z.ZodString>;
    computedStyles: z.ZodOptional<z.ZodRecord<z.ZodString, z.ZodString>>;
    canvasContext: z.ZodOptional<z.ZodObject<{
        contextType: z.ZodEnum<typeof CanvasContextKind>;
        width: z.ZodNumber;
        height: z.ZodNumber;
        selector: z.ZodOptional<z.ZodString>;
        renderer: z.ZodOptional<z.ZodString>;
        vendor: z.ZodOptional<z.ZodString>;
        hasObjectProvider: z.ZodBoolean;
    }, z.core.$strict>>;
}, z.core.$strict>;
export declare const CaptureTargetSchema: z.ZodObject<{
    kind: z.ZodEnum<typeof CaptureTargetKind>;
    boundingBox: z.ZodOptional<z.ZodObject<{
        x: z.ZodNumber;
        y: z.ZodNumber;
        width: z.ZodNumber;
        height: z.ZodNumber;
    }, z.core.$strict>>;
    objects: z.ZodArray<z.ZodObject<{
        id: z.ZodString;
        kind: z.ZodEnum<typeof CaptureTargetKind>;
        label: z.ZodOptional<z.ZodString>;
        selector: z.ZodOptional<z.ZodString>;
        tagName: z.ZodOptional<z.ZodString>;
        boundingBox: z.ZodOptional<z.ZodObject<{
            x: z.ZodNumber;
            y: z.ZodNumber;
            width: z.ZodNumber;
            height: z.ZodNumber;
        }, z.core.$strict>>;
        attributes: z.ZodRecord<z.ZodString, z.ZodString>;
        computedStyles: z.ZodOptional<z.ZodRecord<z.ZodString, z.ZodString>>;
        canvasContext: z.ZodOptional<z.ZodObject<{
            contextType: z.ZodEnum<typeof CanvasContextKind>;
            width: z.ZodNumber;
            height: z.ZodNumber;
            selector: z.ZodOptional<z.ZodString>;
            renderer: z.ZodOptional<z.ZodString>;
            vendor: z.ZodOptional<z.ZodString>;
            hasObjectProvider: z.ZodBoolean;
        }, z.core.$strict>>;
    }, z.core.$strict>>;
    note: z.ZodOptional<z.ZodString>;
}, z.core.$strict>;
export declare const AppLogEntrySchema: z.ZodObject<{
    timestamp: z.ZodString;
    level: z.ZodEnum<typeof LogLevel>;
    source: z.ZodString;
    message: z.ZodString;
    stack: z.ZodOptional<z.ZodString>;
    attributes: z.ZodOptional<z.ZodRecord<z.ZodString, z.ZodUnion<readonly [z.ZodString, z.ZodNumber, z.ZodBoolean, z.ZodNull]>>>;
}, z.core.$strict>;
export declare const NetworkLogEntrySchema: z.ZodObject<{
    timestamp: z.ZodString;
    method: z.ZodString;
    url: z.ZodString;
    status: z.ZodNumber;
    durationMs: z.ZodNumber;
    requestHeaders: z.ZodOptional<z.ZodRecord<z.ZodString, z.ZodString>>;
    responseHeaders: z.ZodOptional<z.ZodRecord<z.ZodString, z.ZodString>>;
    errorMessage: z.ZodOptional<z.ZodString>;
}, z.core.$strict>;
export declare const ArtifactManifestItemSchema: z.ZodObject<{
    artifactId: z.ZodString;
    kind: z.ZodEnum<typeof ArtifactKind>;
    filename: z.ZodString;
    mimeType: z.ZodEnum<typeof ArtifactMimeType>;
    sizeBytes: z.ZodNumber;
    sha256: z.ZodString;
}, z.core.$strict>;
export declare const ArtifactRefSchema: z.ZodObject<{
    artifactId: z.ZodString;
    kind: z.ZodEnum<typeof ArtifactKind>;
    filename: z.ZodString;
    mimeType: z.ZodEnum<typeof ArtifactMimeType>;
    sizeBytes: z.ZodNumber;
    sha256: z.ZodString;
    gcsPath: z.ZodString;
    uploadedAt: z.ZodOptional<z.ZodString>;
    verified: z.ZodBoolean;
}, z.core.$strict>;
export declare const BugReportSchema: z.ZodObject<{
    id: z.ZodString;
    projectId: z.ZodString;
    reportType: z.ZodOptional<z.ZodEnum<typeof ReportType>>;
    reportSource: z.ZodOptional<z.ZodEnum<typeof ReportSource>>;
    reportTarget: z.ZodOptional<z.ZodString>;
    title: z.ZodString;
    description: z.ZodString;
    severity: z.ZodEnum<typeof BugSeverity>;
    priority: z.ZodOptional<z.ZodEnum<typeof BugPriority>>;
    status: z.ZodEnum<typeof BugStatus>;
    platform: z.ZodEnum<typeof BugPlatform>;
    environment: z.ZodObject<{
        platform: z.ZodEnum<typeof BugPlatform>;
        appVersion: z.ZodOptional<z.ZodString>;
        userAgent: z.ZodOptional<z.ZodString>;
        osName: z.ZodOptional<z.ZodString>;
        osVersion: z.ZodOptional<z.ZodString>;
        locale: z.ZodOptional<z.ZodString>;
        timezone: z.ZodOptional<z.ZodString>;
        url: z.ZodOptional<z.ZodString>;
        viewportWidth: z.ZodOptional<z.ZodNumber>;
        viewportHeight: z.ZodOptional<z.ZodNumber>;
        devicePixelRatio: z.ZodOptional<z.ZodNumber>;
        gpuRenderer: z.ZodOptional<z.ZodString>;
        cpuCores: z.ZodOptional<z.ZodNumber>;
        memoryMb: z.ZodOptional<z.ZodNumber>;
        hostProfile: z.ZodOptional<z.ZodObject<{
            platform: z.ZodEnum<typeof BugPlatform>;
            paradigm: z.ZodEnum<typeof AppParadigm>;
            capabilities: z.ZodArray<z.ZodEnum<typeof AppCapability>>;
            canvases: z.ZodOptional<z.ZodArray<z.ZodObject<{
                contextType: z.ZodEnum<typeof CanvasContextKind>;
                width: z.ZodNumber;
                height: z.ZodNumber;
                selector: z.ZodOptional<z.ZodString>;
                renderer: z.ZodOptional<z.ZodString>;
                vendor: z.ZodOptional<z.ZodString>;
                hasObjectProvider: z.ZodBoolean;
            }, z.core.$strict>>>;
            touchFriendly: z.ZodBoolean;
            summary: z.ZodString;
        }, z.core.$strict>>;
    }, z.core.$strict>;
    captureTarget: z.ZodOptional<z.ZodObject<{
        kind: z.ZodEnum<typeof CaptureTargetKind>;
        boundingBox: z.ZodOptional<z.ZodObject<{
            x: z.ZodNumber;
            y: z.ZodNumber;
            width: z.ZodNumber;
            height: z.ZodNumber;
        }, z.core.$strict>>;
        objects: z.ZodArray<z.ZodObject<{
            id: z.ZodString;
            kind: z.ZodEnum<typeof CaptureTargetKind>;
            label: z.ZodOptional<z.ZodString>;
            selector: z.ZodOptional<z.ZodString>;
            tagName: z.ZodOptional<z.ZodString>;
            boundingBox: z.ZodOptional<z.ZodObject<{
                x: z.ZodNumber;
                y: z.ZodNumber;
                width: z.ZodNumber;
                height: z.ZodNumber;
            }, z.core.$strict>>;
            attributes: z.ZodRecord<z.ZodString, z.ZodString>;
            computedStyles: z.ZodOptional<z.ZodRecord<z.ZodString, z.ZodString>>;
            canvasContext: z.ZodOptional<z.ZodObject<{
                contextType: z.ZodEnum<typeof CanvasContextKind>;
                width: z.ZodNumber;
                height: z.ZodNumber;
                selector: z.ZodOptional<z.ZodString>;
                renderer: z.ZodOptional<z.ZodString>;
                vendor: z.ZodOptional<z.ZodString>;
                hasObjectProvider: z.ZodBoolean;
            }, z.core.$strict>>;
        }, z.core.$strict>>;
        note: z.ZodOptional<z.ZodString>;
    }, z.core.$strict>>;
    wasmDiagnostics: z.ZodOptional<z.ZodObject<{
        modules: z.ZodArray<z.ZodObject<{
            name: z.ZodString;
            version: z.ZodOptional<z.ZodString>;
            memoryBytes: z.ZodNumber;
            memoryPages: z.ZodNumber;
            tableLength: z.ZodOptional<z.ZodNumber>;
            lastPanicMessage: z.ZodOptional<z.ZodString>;
            lastPanicLocation: z.ZodOptional<z.ZodString>;
        }, z.core.$strict>>;
        totalMemoryBytes: z.ZodNumber;
        panicCount: z.ZodNumber;
        capturedAt: z.ZodString;
        customState: z.ZodOptional<z.ZodRecord<z.ZodString, z.ZodUnion<readonly [z.ZodString, z.ZodNumber, z.ZodBoolean, z.ZodNull]>>>;
    }, z.core.$strict>>;
    artifacts: z.ZodArray<z.ZodObject<{
        artifactId: z.ZodString;
        kind: z.ZodEnum<typeof ArtifactKind>;
        filename: z.ZodString;
        mimeType: z.ZodEnum<typeof ArtifactMimeType>;
        sizeBytes: z.ZodNumber;
        sha256: z.ZodString;
        gcsPath: z.ZodString;
        uploadedAt: z.ZodOptional<z.ZodString>;
        verified: z.ZodBoolean;
    }, z.core.$strict>>;
    tags: z.ZodArray<z.ZodString>;
    reporterEmail: z.ZodOptional<z.ZodString>;
    assignee: z.ZodOptional<z.ZodString>;
    createdAt: z.ZodString;
    updatedAt: z.ZodString;
    finalizedAt: z.ZodOptional<z.ZodString>;
    commentCount: z.ZodNumber;
}, z.core.$strip>;
export declare const BugCommentSchema: z.ZodObject<{
    id: z.ZodString;
    bugId: z.ZodString;
    projectId: z.ZodString;
    authorId: z.ZodString;
    authorName: z.ZodString;
    authorType: z.ZodEnum<typeof CommentAuthorType>;
    body: z.ZodString;
    createdAt: z.ZodString;
}, z.core.$strip>;
export declare const McpKeySummarySchema: z.ZodObject<{
    id: z.ZodString;
    projectId: z.ZodString;
    projectIds: z.ZodOptional<z.ZodNullable<z.ZodArray<z.ZodString>>>;
    name: z.ZodString;
    keyPrefix: z.ZodString;
    scopes: z.ZodArray<z.ZodEnum<typeof McpScope>>;
    createdBy: z.ZodString;
    createdAt: z.ZodString;
    lastUsedAt: z.ZodOptional<z.ZodString>;
    revokedAt: z.ZodOptional<z.ZodString>;
}, z.core.$strip>;
export declare const McpToolInvocationResultSchema: z.ZodObject<{
    toolName: z.ZodString;
    ok: z.ZodBoolean;
    durationMs: z.ZodNumber;
    outputSummary: z.ZodString;
    errorCode: z.ZodOptional<z.ZodString>;
}, z.core.$strip>;
export declare const AuditLogEntrySchema: z.ZodObject<{
    id: z.ZodString;
    projectId: z.ZodOptional<z.ZodString>;
    actorId: z.ZodString;
    actorType: z.ZodEnum<typeof CommentAuthorType>;
    action: z.ZodString;
    resourceType: z.ZodString;
    resourceId: z.ZodString;
    metadata: z.ZodOptional<z.ZodRecord<z.ZodString, z.ZodUnion<readonly [z.ZodString, z.ZodNumber, z.ZodBoolean, z.ZodNull]>>>;
    createdAt: z.ZodString;
}, z.core.$strip>;
export declare const IngestBugRequestSchema: z.ZodObject<{
    projectId: z.ZodOptional<z.ZodString>;
    reportType: z.ZodOptional<z.ZodEnum<typeof ReportType>>;
    reportSource: z.ZodOptional<z.ZodEnum<typeof ReportSource>>;
    reportTarget: z.ZodOptional<z.ZodString>;
    title: z.ZodString;
    description: z.ZodString;
    severity: z.ZodOptional<z.ZodEnum<typeof BugSeverity>>;
    priority: z.ZodOptional<z.ZodEnum<typeof BugPriority>>;
    platform: z.ZodEnum<typeof BugPlatform>;
    environment: z.ZodObject<{
        platform: z.ZodEnum<typeof BugPlatform>;
        appVersion: z.ZodOptional<z.ZodString>;
        userAgent: z.ZodOptional<z.ZodString>;
        osName: z.ZodOptional<z.ZodString>;
        osVersion: z.ZodOptional<z.ZodString>;
        locale: z.ZodOptional<z.ZodString>;
        timezone: z.ZodOptional<z.ZodString>;
        url: z.ZodOptional<z.ZodString>;
        viewportWidth: z.ZodOptional<z.ZodNumber>;
        viewportHeight: z.ZodOptional<z.ZodNumber>;
        devicePixelRatio: z.ZodOptional<z.ZodNumber>;
        gpuRenderer: z.ZodOptional<z.ZodString>;
        cpuCores: z.ZodOptional<z.ZodNumber>;
        memoryMb: z.ZodOptional<z.ZodNumber>;
        hostProfile: z.ZodOptional<z.ZodObject<{
            platform: z.ZodEnum<typeof BugPlatform>;
            paradigm: z.ZodEnum<typeof AppParadigm>;
            capabilities: z.ZodArray<z.ZodEnum<typeof AppCapability>>;
            canvases: z.ZodOptional<z.ZodArray<z.ZodObject<{
                contextType: z.ZodEnum<typeof CanvasContextKind>;
                width: z.ZodNumber;
                height: z.ZodNumber;
                selector: z.ZodOptional<z.ZodString>;
                renderer: z.ZodOptional<z.ZodString>;
                vendor: z.ZodOptional<z.ZodString>;
                hasObjectProvider: z.ZodBoolean;
            }, z.core.$strict>>>;
            touchFriendly: z.ZodBoolean;
            summary: z.ZodString;
        }, z.core.$strict>>;
    }, z.core.$strict>;
    captureTarget: z.ZodOptional<z.ZodObject<{
        kind: z.ZodEnum<typeof CaptureTargetKind>;
        boundingBox: z.ZodOptional<z.ZodObject<{
            x: z.ZodNumber;
            y: z.ZodNumber;
            width: z.ZodNumber;
            height: z.ZodNumber;
        }, z.core.$strict>>;
        objects: z.ZodArray<z.ZodObject<{
            id: z.ZodString;
            kind: z.ZodEnum<typeof CaptureTargetKind>;
            label: z.ZodOptional<z.ZodString>;
            selector: z.ZodOptional<z.ZodString>;
            tagName: z.ZodOptional<z.ZodString>;
            boundingBox: z.ZodOptional<z.ZodObject<{
                x: z.ZodNumber;
                y: z.ZodNumber;
                width: z.ZodNumber;
                height: z.ZodNumber;
            }, z.core.$strict>>;
            attributes: z.ZodRecord<z.ZodString, z.ZodString>;
            computedStyles: z.ZodOptional<z.ZodRecord<z.ZodString, z.ZodString>>;
            canvasContext: z.ZodOptional<z.ZodObject<{
                contextType: z.ZodEnum<typeof CanvasContextKind>;
                width: z.ZodNumber;
                height: z.ZodNumber;
                selector: z.ZodOptional<z.ZodString>;
                renderer: z.ZodOptional<z.ZodString>;
                vendor: z.ZodOptional<z.ZodString>;
                hasObjectProvider: z.ZodBoolean;
            }, z.core.$strict>>;
        }, z.core.$strict>>;
        note: z.ZodOptional<z.ZodString>;
    }, z.core.$strict>>;
    wasmDiagnostics: z.ZodOptional<z.ZodObject<{
        modules: z.ZodArray<z.ZodObject<{
            name: z.ZodString;
            version: z.ZodOptional<z.ZodString>;
            memoryBytes: z.ZodNumber;
            memoryPages: z.ZodNumber;
            tableLength: z.ZodOptional<z.ZodNumber>;
            lastPanicMessage: z.ZodOptional<z.ZodString>;
            lastPanicLocation: z.ZodOptional<z.ZodString>;
        }, z.core.$strict>>;
        totalMemoryBytes: z.ZodNumber;
        panicCount: z.ZodNumber;
        capturedAt: z.ZodString;
        customState: z.ZodOptional<z.ZodRecord<z.ZodString, z.ZodUnion<readonly [z.ZodString, z.ZodNumber, z.ZodBoolean, z.ZodNull]>>>;
    }, z.core.$strict>>;
    appLogs: z.ZodOptional<z.ZodArray<z.ZodObject<{
        timestamp: z.ZodString;
        level: z.ZodEnum<typeof LogLevel>;
        source: z.ZodString;
        message: z.ZodString;
        stack: z.ZodOptional<z.ZodString>;
        attributes: z.ZodOptional<z.ZodRecord<z.ZodString, z.ZodUnion<readonly [z.ZodString, z.ZodNumber, z.ZodBoolean, z.ZodNull]>>>;
    }, z.core.$strict>>>;
    networkLogs: z.ZodOptional<z.ZodArray<z.ZodObject<{
        timestamp: z.ZodString;
        method: z.ZodString;
        url: z.ZodString;
        status: z.ZodNumber;
        durationMs: z.ZodNumber;
        requestHeaders: z.ZodOptional<z.ZodRecord<z.ZodString, z.ZodString>>;
        responseHeaders: z.ZodOptional<z.ZodRecord<z.ZodString, z.ZodString>>;
        errorMessage: z.ZodOptional<z.ZodString>;
    }, z.core.$strict>>>;
    artifacts: z.ZodArray<z.ZodObject<{
        artifactId: z.ZodString;
        kind: z.ZodEnum<typeof ArtifactKind>;
        filename: z.ZodString;
        mimeType: z.ZodEnum<typeof ArtifactMimeType>;
        sizeBytes: z.ZodNumber;
        sha256: z.ZodString;
    }, z.core.$strict>>;
    tags: z.ZodOptional<z.ZodArray<z.ZodString>>;
    reporterEmail: z.ZodOptional<z.ZodString>;
}, z.core.$strict>;
export declare const ArtifactUploadGrantSchema: z.ZodObject<{
    artifactId: z.ZodString;
    uploadUrl: z.ZodString;
    gcsPath: z.ZodString;
    expiresAt: z.ZodString;
}, z.core.$strip>;
export declare const IngestBugResponseSchema: z.ZodObject<{
    bugId: z.ZodString;
    status: z.ZodEnum<typeof BugStatus>;
    uploadGrants: z.ZodArray<z.ZodObject<{
        artifactId: z.ZodString;
        uploadUrl: z.ZodString;
        gcsPath: z.ZodString;
        expiresAt: z.ZodString;
    }, z.core.$strip>>;
    createdAt: z.ZodString;
    dashboardUrl: z.ZodOptional<z.ZodString>;
}, z.core.$strip>;
export declare const AdminCreateReportRequestSchema: z.ZodObject<{
    projectId: z.ZodString;
    reportType: z.ZodDefault<z.ZodEnum<typeof ReportType>>;
    reportTarget: z.ZodOptional<z.ZodString>;
    title: z.ZodString;
    description: z.ZodDefault<z.ZodString>;
    priority: z.ZodDefault<z.ZodEnum<typeof BugPriority>>;
    platform: z.ZodOptional<z.ZodEnum<typeof BugPlatform>>;
    tags: z.ZodOptional<z.ZodArray<z.ZodString>>;
    artifacts: z.ZodDefault<z.ZodArray<z.ZodObject<{
        artifactId: z.ZodString;
        kind: z.ZodEnum<typeof ArtifactKind>;
        filename: z.ZodString;
        mimeType: z.ZodEnum<typeof ArtifactMimeType>;
        sizeBytes: z.ZodNumber;
        sha256: z.ZodString;
    }, z.core.$strict>>>;
}, z.core.$strict>;
export declare const FinalizeBugRequestSchema: z.ZodObject<{
    bugId: z.ZodString;
    uploadedArtifactIds: z.ZodArray<z.ZodString>;
}, z.core.$strict>;
