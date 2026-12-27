import type { AppLogEntry, WasmDiagnosticsSummary } from '@bug-smasher/shared/core';
export type WasmStateValue = string | number | boolean | null;
export type WasmStateRecord = Record<string, WasmStateValue>;
export interface WasmBridgeDiagnostics {
    memoryBytes?: number;
    memoryPages?: number;
    tableLength?: number;
    panicCount?: number;
    lastPanicMessage?: string;
    lastPanicLocation?: string;
    customState?: WasmStateRecord;
    logs?: AppLogEntry[];
}
export interface WasmBridge {
    name: string;
    version?: string;
    memory?: WebAssembly.Memory;
    table?: WebAssembly.Table;
    getDiagnostics?: () => WasmBridgeDiagnostics | string;
    getStateSnapshot?: () => WasmStateRecord;
}
export declare function detectWasmSimdSupport(): boolean;
export declare class WasmCapture {
    private readonly bridges;
    private readonly hookedModules;
    private readonly collectedLogs;
    private originalInstantiate;
    private originalInstantiateStreaming;
    private installed;
    private moduleCounter;
    install(): void;
    private trackInstantiatedModule;
    registerWasmBridge(bridge: WasmBridge): () => void;
    unregisterWasmBridge(name: string): void;
    hasActiveWasm(): boolean;
    consumeBridgeLogs(): AppLogEntry[];
    captureWasmDiagnostics(): WasmDiagnosticsSummary;
    dispose(): void;
}
export declare function installWasmTelemetry(capture?: WasmCapture): {
    capture: WasmCapture;
    dispose: () => void;
};
