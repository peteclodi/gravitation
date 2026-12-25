import { LogLevel } from '@bug-smasher/shared';
import type { AppLogEntry } from '@bug-smasher/shared';
export type LogAttributeValue = string | number | boolean | null;
export type LogAttributes = Record<string, LogAttributeValue>;
export interface LogCaptureOptions {
    maxEntries?: number;
    captureConsole?: boolean;
    captureGlobalErrors?: boolean;
}
export declare class LogCapture {
    private readonly buffer;
    private readonly captureConsole;
    private readonly captureGlobalErrors;
    private readonly originalConsole;
    private errorListener;
    private rejectionListener;
    private installed;
    constructor(options?: LogCaptureOptions);
    install(): void;
    log(level: LogLevel, source: string, message: string, attributes?: LogAttributes, stack?: string): void;
    getEntries(): AppLogEntry[];
    clear(): void;
    dispose(): void;
}
