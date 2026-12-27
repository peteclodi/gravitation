import { LogLevel, redactPii, sanitizeAttributes } from '@bug-smasher/shared/core';
import { RingBuffer } from './ring-buffer.js';
const DEFAULT_MAX_LOG_ENTRIES = 500;
const MAX_MESSAGE_LENGTH = 16000;
const MAX_STACK_LENGTH = 32000;
const CONSOLE_LEVEL_MAP = {
    trace: LogLevel.Trace,
    debug: LogLevel.Debug,
    log: LogLevel.Info,
    info: LogLevel.Info,
    warn: LogLevel.Warn,
    error: LogLevel.Error,
};
function truncate(value, maxLength) {
    if (value.length <= maxLength) {
        return value;
    }
    return `${value.slice(0, maxLength - 3)}...`;
}
function safeFormatArg(arg) {
    if (typeof arg === 'string') {
        return arg;
    }
    if (arg instanceof Error) {
        return arg.message ? `${arg.name}: ${arg.message}` : arg.name;
    }
    if (arg === null) {
        return 'null';
    }
    if (arg === undefined) {
        return 'undefined';
    }
    if (typeof arg === 'number' || typeof arg === 'boolean' || typeof arg === 'bigint') {
        return String(arg);
    }
    if (typeof arg === 'symbol') {
        return arg.toString();
    }
    if (typeof arg === 'function') {
        return `[Function ${arg.name || 'anonymous'}]`;
    }
    try {
        const seen = new WeakSet();
        return JSON.stringify(arg, (_key, value) => {
            if (typeof value === 'object' && value !== null) {
                if (seen.has(value)) {
                    return '[Circular]';
                }
                seen.add(value);
            }
            if (typeof value === 'bigint') {
                return value.toString();
            }
            return value;
        });
    }
    catch {
        return Object.prototype.toString.call(arg);
    }
}
function extractStackFromArgs(args) {
    for (const arg of args) {
        if (arg instanceof Error && typeof arg.stack === 'string' && arg.stack.length > 0) {
            return arg.stack;
        }
    }
    return undefined;
}
export class LogCapture {
    buffer;
    captureConsole;
    captureGlobalErrors;
    onEntry;
    originalConsole = new Map();
    errorListener = null;
    rejectionListener = null;
    installed = false;
    constructor(options = {}) {
        this.buffer = new RingBuffer(options.maxEntries ?? DEFAULT_MAX_LOG_ENTRIES);
        this.captureConsole = options.captureConsole ?? true;
        this.captureGlobalErrors = options.captureGlobalErrors ?? true;
        this.onEntry = options.onEntry;
    }
    install() {
        if (this.installed) {
            return;
        }
        this.installed = true;
        if (this.captureConsole && typeof console !== 'undefined') {
            const methods = [
                'trace',
                'debug',
                'log',
                'info',
                'warn',
                'error',
            ];
            for (const method of methods) {
                const original = console[method];
                if (typeof original === 'function') {
                    const boundOriginal = original.bind(console);
                    this.originalConsole.set(method, original);
                    const level = CONSOLE_LEVEL_MAP[method];
                    console[method] = (...args) => {
                        const message = args.map(safeFormatArg).join(' ');
                        const stack = extractStackFromArgs(args);
                        this.log(level, `console.${method}`, message, undefined, stack);
                        boundOriginal(...args);
                    };
                }
            }
        }
        if (this.captureGlobalErrors && typeof window !== 'undefined') {
            this.errorListener = (event) => {
                const err = event.error instanceof Error ? event.error : undefined;
                const message = event.message || (err ? `${err.name}: ${err.message}` : 'Uncaught window error');
                const attrs = {};
                if (event.filename) {
                    attrs.filename = event.filename;
                }
                if (typeof event.lineno === 'number') {
                    attrs.lineno = event.lineno;
                }
                if (typeof event.colno === 'number') {
                    attrs.colno = event.colno;
                }
                this.log(LogLevel.Error, 'window.onerror', message, Object.keys(attrs).length > 0 ? attrs : undefined, err?.stack);
            };
            window.addEventListener('error', this.errorListener);
            this.rejectionListener = (event) => {
                const reason = event.reason;
                const message = reason instanceof Error
                    ? `${reason.name}: ${reason.message}`
                    : `Unhandled promise rejection: ${safeFormatArg(reason)}`;
                const stack = reason instanceof Error ? reason.stack : undefined;
                this.log(LogLevel.Error, 'window.unhandledrejection', message, undefined, stack);
            };
            window.addEventListener('unhandledrejection', this.rejectionListener);
        }
    }
    log(level, source, message, attributes, stack) {
        const cleanSource = source.trim().length > 0 ? source.trim().slice(0, 128) : 'app';
        const cleanMessage = truncate(redactPii(message), MAX_MESSAGE_LENGTH);
        const entry = {
            timestamp: new Date().toISOString(),
            level,
            source: cleanSource,
            message: cleanMessage,
        };
        if (stack && stack.length > 0) {
            entry.stack = truncate(redactPii(stack), MAX_STACK_LENGTH);
        }
        if (attributes && Object.keys(attributes).length > 0) {
            entry.attributes = sanitizeAttributes(attributes);
        }
        this.buffer.push(entry);
        if (this.onEntry) {
            try {
                this.onEntry(entry);
            }
            catch {
                // Never allow listener errors to disrupt application logging
            }
        }
    }
    emitToOriginalConsole(level, line) {
        if (typeof console === 'undefined') {
            return;
        }
        const method = level === LogLevel.Error || level === LogLevel.Fatal
            ? 'error'
            : level === LogLevel.Warn
                ? 'warn'
                : level === LogLevel.Debug
                    ? 'debug'
                    : level === LogLevel.Trace
                        ? 'trace'
                        : 'info';
        const original = this.originalConsole.get(method);
        if (typeof original === 'function') {
            original.call(console, line);
            return;
        }
        const fallback = console[method];
        if (typeof fallback === 'function') {
            fallback.call(console, line);
        }
    }
    getEntries() {
        return this.buffer.toArray();
    }
    clear() {
        this.buffer.clear();
    }
    dispose() {
        if (!this.installed) {
            return;
        }
        this.installed = false;
        if (typeof console !== 'undefined') {
            for (const [method, original] of this.originalConsole.entries()) {
                console[method] = original;
            }
            this.originalConsole.clear();
        }
        if (typeof window !== 'undefined') {
            if (this.errorListener) {
                window.removeEventListener('error', this.errorListener);
                this.errorListener = null;
            }
            if (this.rejectionListener) {
                window.removeEventListener('unhandledrejection', this.rejectionListener);
                this.rejectionListener = null;
            }
        }
    }
}
