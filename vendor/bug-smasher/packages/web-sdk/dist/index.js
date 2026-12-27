function readEnvBuildSha() {
    const maybeProcess = globalThis
        .process;
    return maybeProcess?.env?.['BUG_SMASHER_BUILD_SHA'] || maybeProcess?.env?.['GITHUB_SHA'] || 'dev';
}
export const WIDGET_SDK_VERSION = typeof __BUG_SMASHER_WIDGET_VERSION__ === 'string' && __BUG_SMASHER_WIDGET_VERSION__.length > 0
    ? __BUG_SMASHER_WIDGET_VERSION__
    : '0.1.0';
export const BUILD_SHA = typeof __BUG_SMASHER_BUILD_SHA__ === 'string' && __BUG_SMASHER_BUILD_SHA__.length > 0
    ? __BUG_SMASHER_BUILD_SHA__
    : readEnvBuildSha();
export { AppCapability, AppParadigm, ArtifactKind, ArtifactMimeType, BUG_PRIORITY_META, BUG_PRIORITY_ORDER, BugPlatform, BugPriority, BugSeverity, BugStatus, CanvasContextKind, CaptureTargetKind, LogLevel, PriorityShape, WidgetCorner, WidgetTheme, getBugPriorityMeta, priorityToSeverity, resolveBugPriority, severityToPriority, } from '@bug-smasher/shared/core';
export { CanvasContextTracker, detectHostAppProfile, probeWebGlRenderer, } from './capability-detector.js';
export { RingBuffer } from './ring-buffer.js';
export { LogCapture } from './log-capture.js';
export { NetworkCapture } from './network-capture.js';
export { WasmCapture, detectWasmSimdSupport, installWasmTelemetry } from './wasm-capture.js';
export { ObjectPicker, PickerMode, buildSafeCssSelector, computeUnionBoundingBox, describeDomElement, extractComputedStyles, rectsIntersect, } from './object-picker.js';
export { captureScreenshot, createFallbackPngBytes, paintDomIntoCanvas } from './screenshot.js';
export { BugSmasherClient, MAX_ATTACHED_IMAGES, SubmissionStage, resolveSafeDashboardUrl, sha256Hex, validateAttachedImage, } from './client.js';
export { BUG_SMASHER_WIDGET_TAG, BugSmasherWidgetElement, DEFAULT_TOAST_DURATION_MS, WidgetCaptureMode, getCaptureModeSpecs, mountBugSmasherWidget, registerBugSmasherWidgetElement, } from './widget.js';
