import { LogLevel } from '@bug-smasher/shared/core';
import type { AppLogEntry } from '@bug-smasher/shared/core';
export type LogAttributeValue = string | number | boolean | null;
export type LogAttributes = Record<string, LogAttributeValue>;
export interface LogCaptureOptions {
    maxEntries?: number;
    captureConsole?: boolean;
    captureGlobalErrors?: boolean;
    onEntry?: (entry: AppLogEntry) => void;
}
export declare class LogCapture {
    private readonly buffer;
    private readonly captureConsole;
    private readonly captureGlobalErrors;
    private readonly onEntry?;
    private readonly originalConsole;
    private errorListener;
    private rejectionListener;
    private installed;
    constructor(options?: LogCaptureOptions);
    install(): void;
    log(level: LogLevel, source: string, message: string, attributes?: LogAttributes, stack?: string): void;
    emitToOriginalConsole(level: LogLevel, line: string): void;
    getEntries(): AppLogEntry[];
    clear(): void;
    dispose(): void;
}
