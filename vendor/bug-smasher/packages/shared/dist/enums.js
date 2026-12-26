export var BugPlatform;
(function (BugPlatform) {
    BugPlatform["Web"] = "web";
    BugPlatform["Wasm"] = "wasm";
    BugPlatform["Windows"] = "windows";
    BugPlatform["Android"] = "android";
    BugPlatform["Desktop"] = "desktop";
    BugPlatform["Unknown"] = "unknown";
})(BugPlatform || (BugPlatform = {}));
export var BugSeverity;
(function (BugSeverity) {
    BugSeverity["Critical"] = "critical";
    BugSeverity["High"] = "high";
    BugSeverity["Medium"] = "medium";
    BugSeverity["Low"] = "low";
})(BugSeverity || (BugSeverity = {}));
export var BugPriority;
(function (BugPriority) {
    BugPriority["P1"] = "p1";
    BugPriority["P2"] = "p2";
    BugPriority["P3"] = "p3";
    BugPriority["P4"] = "p4";
    BugPriority["P5"] = "p5";
})(BugPriority || (BugPriority = {}));
export var ReportType;
(function (ReportType) {
    ReportType["Bug"] = "bug";
    ReportType["Feature"] = "feature";
})(ReportType || (ReportType = {}));
export var ReportSource;
(function (ReportSource) {
    ReportSource["Widget"] = "widget";
    ReportSource["AdminApp"] = "admin_app";
    ReportSource["NativeSdk"] = "native_sdk";
    ReportSource["Api"] = "api";
})(ReportSource || (ReportSource = {}));
export var PriorityShape;
(function (PriorityShape) {
    PriorityShape["Octagon"] = "octagon";
    PriorityShape["Triangle"] = "triangle";
    PriorityShape["Diamond"] = "diamond";
    PriorityShape["Circle"] = "circle";
    PriorityShape["Square"] = "square";
})(PriorityShape || (PriorityShape = {}));
export var AppCapability;
(function (AppCapability) {
    AppCapability["DomInspection"] = "dom_inspection";
    AppCapability["ComputedCss"] = "computed_css";
    AppCapability["Canvas2d"] = "canvas_2d";
    AppCapability["WebGl"] = "webgl";
    AppCapability["WebGpu"] = "webgpu";
    AppCapability["WasmRuntime"] = "wasm_runtime";
    AppCapability["ConsoleLogs"] = "console_logs";
    AppCapability["NetworkLogs"] = "network_logs";
    AppCapability["NativeFramebuffer"] = "native_framebuffer";
    AppCapability["CrashMinidump"] = "crash_minidump";
    AppCapability["AndroidLogcat"] = "android_logcat";
    AppCapability["TouchInput"] = "touch_input";
})(AppCapability || (AppCapability = {}));
export var AppParadigm;
(function (AppParadigm) {
    AppParadigm["WebDom"] = "web_dom";
    AppParadigm["WebCanvas3dWasm"] = "web_canvas_3d_wasm";
    AppParadigm["WebHybridDataApp"] = "web_hybrid_data_app";
    AppParadigm["NativeWindowsEgui"] = "native_windows_egui";
    AppParadigm["NativeAndroidEgui"] = "native_android_egui";
    AppParadigm["Generic"] = "generic";
})(AppParadigm || (AppParadigm = {}));
export var CanvasContextKind;
(function (CanvasContextKind) {
    CanvasContextKind["Canvas2d"] = "2d";
    CanvasContextKind["WebGl"] = "webgl";
    CanvasContextKind["WebGl2"] = "webgl2";
    CanvasContextKind["WebGpu"] = "webgpu";
    CanvasContextKind["Unknown"] = "unknown";
})(CanvasContextKind || (CanvasContextKind = {}));
export var BugStatus;
(function (BugStatus) {
    BugStatus["Open"] = "open";
    BugStatus["InProgress"] = "in_progress";
    BugStatus["Resolved"] = "resolved";
    BugStatus["Closed"] = "closed";
    BugStatus["WontFix"] = "wont_fix";
})(BugStatus || (BugStatus = {}));
export var ArtifactKind;
(function (ArtifactKind) {
    ArtifactKind["Screenshot"] = "screenshot";
    ArtifactKind["AppLogs"] = "app_logs";
    ArtifactKind["NetworkLogs"] = "network_logs";
    ArtifactKind["WasmDiagnostics"] = "wasm_diagnostics";
    ArtifactKind["MiniDump"] = "minidump";
    ArtifactKind["DomSnapshot"] = "dom_snapshot";
    ArtifactKind["SceneGraph"] = "scene_graph";
    ArtifactKind["Custom"] = "custom";
})(ArtifactKind || (ArtifactKind = {}));
export var CaptureTargetKind;
(function (CaptureTargetKind) {
    CaptureTargetKind["DomElement"] = "dom_element";
    CaptureTargetKind["CanvasObject"] = "canvas_object";
    CaptureTargetKind["MarqueeGroup"] = "marquee_group";
    CaptureTargetKind["FullViewport"] = "full_viewport";
    CaptureTargetKind["NativeWindow"] = "native_window";
})(CaptureTargetKind || (CaptureTargetKind = {}));
export var LogLevel;
(function (LogLevel) {
    LogLevel["Trace"] = "trace";
    LogLevel["Debug"] = "debug";
    LogLevel["Info"] = "info";
    LogLevel["Warn"] = "warn";
    LogLevel["Error"] = "error";
    LogLevel["Fatal"] = "fatal";
})(LogLevel || (LogLevel = {}));
export var McpScope;
(function (McpScope) {
    McpScope["Read"] = "read";
    McpScope["Triage"] = "triage";
    McpScope["Admin"] = "admin";
})(McpScope || (McpScope = {}));
export var McpProjectScopeMode;
(function (McpProjectScopeMode) {
    McpProjectScopeMode["AllProjects"] = "all_projects";
    McpProjectScopeMode["SelectedProjects"] = "selected_projects";
})(McpProjectScopeMode || (McpProjectScopeMode = {}));
export var CommentAuthorType;
(function (CommentAuthorType) {
    CommentAuthorType["User"] = "user";
    CommentAuthorType["Agent"] = "agent";
    CommentAuthorType["System"] = "system";
})(CommentAuthorType || (CommentAuthorType = {}));
export var ArtifactMimeType;
(function (ArtifactMimeType) {
    ArtifactMimeType["Png"] = "image/png";
    ArtifactMimeType["Jpeg"] = "image/jpeg";
    ArtifactMimeType["Webp"] = "image/webp";
    ArtifactMimeType["Json"] = "application/json";
    ArtifactMimeType["TextPlain"] = "text/plain";
    ArtifactMimeType["Gzip"] = "application/gzip";
    ArtifactMimeType["MiniDump"] = "application/x-dmp";
})(ArtifactMimeType || (ArtifactMimeType = {}));
export var WidgetCorner;
(function (WidgetCorner) {
    WidgetCorner["BottomRight"] = "bottom_right";
    WidgetCorner["BottomLeft"] = "bottom_left";
    WidgetCorner["TopRight"] = "top_right";
    WidgetCorner["TopLeft"] = "top_left";
})(WidgetCorner || (WidgetCorner = {}));
export var WidgetTheme;
(function (WidgetTheme) {
    WidgetTheme["Dark"] = "dark";
    WidgetTheme["Light"] = "light";
    WidgetTheme["Auto"] = "auto";
})(WidgetTheme || (WidgetTheme = {}));
export var UserRole;
(function (UserRole) {
    UserRole["Admin"] = "admin";
    UserRole["Triager"] = "triager";
    UserRole["Viewer"] = "viewer";
})(UserRole || (UserRole = {}));
export var UserStatus;
(function (UserStatus) {
    UserStatus["Active"] = "active";
    UserStatus["Pending"] = "pending";
    UserStatus["Suspended"] = "suspended";
    UserStatus["Rejected"] = "rejected";
})(UserStatus || (UserStatus = {}));
export var Permission;
(function (Permission) {
    Permission["BugsRead"] = "bugs:read";
    Permission["BugsCreate"] = "bugs:create";
    Permission["BugsTriage"] = "bugs:triage";
    Permission["BugsComment"] = "bugs:comment";
    Permission["ProjectsRead"] = "projects:read";
    Permission["ProjectsWrite"] = "projects:write";
    Permission["McpKeysRead"] = "mcp_keys:read";
    Permission["McpKeysWrite"] = "mcp_keys:write";
    Permission["McpPlaygroundInvoke"] = "mcp_playground:invoke";
    Permission["UsersRead"] = "users:read";
    Permission["UsersManage"] = "users:manage";
})(Permission || (Permission = {}));
