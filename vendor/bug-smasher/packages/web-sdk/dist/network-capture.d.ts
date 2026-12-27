import type { NetworkLogEntry } from '@bug-smasher/shared/core';
export interface NetworkCaptureOptions {
    maxEntries?: number;
    ignoreUrlPrefixes?: readonly string[];
    capturePerformanceResources?: boolean;
}
export declare class NetworkCapture {
    private readonly buffer;
    private readonly ignoreUrlPrefixes;
    private readonly capturePerformanceResources;
    private originalFetch;
    private originalXhrOpen;
    private originalXhrSend;
    private originalXhrSetRequestHeader;
    private performanceObserver;
    private readonly xhrMetadata;
    private installed;
    constructor(options?: NetworkCaptureOptions);
    addIgnoredUrlPrefix(prefix: string): void;
    private shouldIgnore;
    install(): void;
    private installFetchHook;
    private installXhrHook;
    private installPerformanceObserver;
    record(entry: NetworkLogEntry): void;
    getEntries(): NetworkLogEntry[];
    clear(): void;
    dispose(): void;
}
