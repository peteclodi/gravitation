import { BugPriority, WidgetCorner, WidgetTheme } from '@bug-smasher/shared';
import type { CaptureTarget, HostAppProfile } from '@bug-smasher/shared';
import { BugSmasherClient } from './client.js';
import type { BugSmasherClientConfig, SubmitBugResult } from './client.js';
export declare const BUG_SMASHER_WIDGET_TAG = "bug-smasher-widget";
export declare enum WidgetCaptureMode {
    FullViewport = "full_viewport",
    PickObject = "pick_object",
    GroupMarquee = "group_marquee"
}
export interface BugSmasherWidgetConfig extends BugSmasherClientConfig {
    corner?: WidgetCorner;
    theme?: WidgetTheme;
    label?: string;
    hotkey?: string;
    mountTarget?: HTMLElement;
    client?: BugSmasherClient;
    onSubmitted?: (result: SubmitBugResult) => void;
}
export interface MountedBugSmasherWidget {
    client: BugSmasherClient;
    element: BugSmasherWidgetElement;
    destroy: () => void;
}
declare const BaseHtmlElement: typeof HTMLElement;
export declare class BugSmasherWidgetElement extends BaseHtmlElement {
    private readonly shadow;
    private client;
    private ownsClient;
    private onSubmitted?;
    private corner;
    private theme;
    private triggerLabel;
    private parsedHotkey;
    private captureMode;
    private selectedPriority;
    private hostProfile;
    private captureTarget;
    private previewScreenshot;
    private previewObjectUrl;
    private submitting;
    private triggerBtn;
    private triggerTextSpan;
    private dialogEl;
    private subtitleEl;
    private profileStripEl;
    private profileSummaryEl;
    private profileChipsEl;
    private modeButtons;
    private modeHint;
    private previewImg;
    private previewPlaceholder;
    private overlayLayer;
    private objectsBadge;
    private logsBadge;
    private networkBadge;
    private canvasBadge;
    private wasmBadge;
    private formEl;
    private titleInput;
    private descriptionInput;
    private priorityButtons;
    private priorityDescEl;
    private includeScreenshotCheckbox;
    private includeCssLabel;
    private includeCssCheckbox;
    private includeLogsCheckbox;
    private includeNetworkCheckbox;
    private includeWasmLabel;
    private includeWasmCheckbox;
    private statusRegion;
    private submitBtn;
    private toastEl;
    private toastTextSpan;
    private toastTimer;
    private readonly handleGlobalKeydown;
    constructor();
    connectedCallback(): void;
    disconnectedCallback(): void;
    configure(config: BugSmasherWidgetConfig): void;
    getHostAppProfile(): HostAppProfile | null;
    getPriority(): BugPriority;
    setPriority(priority: BugPriority): void;
    getClient(): BugSmasherClient | null;
    getCaptureMode(): WidgetCaptureMode;
    setTheme(theme: WidgetTheme): void;
    getCaptureTarget(): CaptureTarget | undefined;
    setCaptureTarget(target: CaptureTarget | undefined): void;
    setCaptureMode(mode: WidgetCaptureMode): void;
    isDialogOpen(): boolean;
    open(): Promise<void>;
    close(): void;
    destroy(): void;
    private revokePreviewUrl;
    private setStatus;
    private showToast;
    private clearToast;
    private refreshHostProfile;
    private refreshBadges;
    private refreshPreview;
    private renderOverlayMarkers;
    private triggerInteractivePick;
    private handleSubmit;
    private buildDom;
}
export declare function registerBugSmasherWidgetElement(): void;
export declare function mountBugSmasherWidget(config: BugSmasherWidgetConfig): MountedBugSmasherWidget;
export {};
