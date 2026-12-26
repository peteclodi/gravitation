export declare enum BugPlatform {
    Web = "web",
    Wasm = "wasm",
    Windows = "windows",
    Android = "android",
    Desktop = "desktop",
    Unknown = "unknown"
}
export declare enum BugSeverity {
    Critical = "critical",
    High = "high",
    Medium = "medium",
    Low = "low"
}
export declare enum BugPriority {
    P1 = "p1",
    P2 = "p2",
    P3 = "p3",
    P4 = "p4",
    P5 = "p5"
}
export declare enum ReportType {
    Bug = "bug",
    Feature = "feature"
}
export declare enum ReportSource {
    Widget = "widget",
    AdminApp = "admin_app",
    NativeSdk = "native_sdk",
    Api = "api"
}
export declare enum PriorityShape {
    Octagon = "octagon",
    Triangle = "triangle",
    Diamond = "diamond",
    Circle = "circle",
    Square = "square"
}
export declare enum AppCapability {
    DomInspection = "dom_inspection",
    ComputedCss = "computed_css",
    Canvas2d = "canvas_2d",
    WebGl = "webgl",
    WebGpu = "webgpu",
    WasmRuntime = "wasm_runtime",
    ConsoleLogs = "console_logs",
    NetworkLogs = "network_logs",
    NativeFramebuffer = "native_framebuffer",
    CrashMinidump = "crash_minidump",
    AndroidLogcat = "android_logcat",
    TouchInput = "touch_input"
}
export declare enum AppParadigm {
    WebDom = "web_dom",
    WebCanvas3dWasm = "web_canvas_3d_wasm",
    WebHybridDataApp = "web_hybrid_data_app",
    NativeWindowsEgui = "native_windows_egui",
    NativeAndroidEgui = "native_android_egui",
    Generic = "generic"
}
export declare enum CanvasContextKind {
    Canvas2d = "2d",
    WebGl = "webgl",
    WebGl2 = "webgl2",
    WebGpu = "webgpu",
    Unknown = "unknown"
}
export declare enum BugStatus {
    Open = "open",
    InProgress = "in_progress",
    Resolved = "resolved",
    Closed = "closed",
    WontFix = "wont_fix"
}
export declare enum ArtifactKind {
    Screenshot = "screenshot",
    AppLogs = "app_logs",
    NetworkLogs = "network_logs",
    WasmDiagnostics = "wasm_diagnostics",
    MiniDump = "minidump",
    DomSnapshot = "dom_snapshot",
    SceneGraph = "scene_graph",
    Custom = "custom"
}
export declare enum CaptureTargetKind {
    DomElement = "dom_element",
    CanvasObject = "canvas_object",
    MarqueeGroup = "marquee_group",
    FullViewport = "full_viewport",
    NativeWindow = "native_window"
}
export declare enum LogLevel {
    Trace = "trace",
    Debug = "debug",
    Info = "info",
    Warn = "warn",
    Error = "error",
    Fatal = "fatal"
}
export declare enum McpScope {
    Read = "read",
    Triage = "triage",
    Admin = "admin"
}
export declare enum McpProjectScopeMode {
    AllProjects = "all_projects",
    SelectedProjects = "selected_projects"
}
export declare enum CommentAuthorType {
    User = "user",
    Agent = "agent",
    System = "system"
}
export declare enum ArtifactMimeType {
    Png = "image/png",
    Jpeg = "image/jpeg",
    Webp = "image/webp",
    Json = "application/json",
    TextPlain = "text/plain",
    Gzip = "application/gzip",
    MiniDump = "application/x-dmp"
}
export declare enum WidgetCorner {
    BottomRight = "bottom_right",
    BottomLeft = "bottom_left",
    TopRight = "top_right",
    TopLeft = "top_left"
}
export declare enum WidgetTheme {
    Dark = "dark",
    Light = "light",
    Auto = "auto"
}
export declare enum UserRole {
    Admin = "admin",
    Triager = "triager",
    Viewer = "viewer"
}
export declare enum UserStatus {
    Active = "active",
    Pending = "pending",
    Suspended = "suspended",
    Rejected = "rejected"
}
export declare enum Permission {
    BugsRead = "bugs:read",
    BugsCreate = "bugs:create",
    BugsTriage = "bugs:triage",
    BugsComment = "bugs:comment",
    ProjectsRead = "projects:read",
    ProjectsWrite = "projects:write",
    McpKeysRead = "mcp_keys:read",
    McpKeysWrite = "mcp_keys:write",
    McpPlaygroundInvoke = "mcp_playground:invoke",
    UsersRead = "users:read",
    UsersManage = "users:manage"
}
