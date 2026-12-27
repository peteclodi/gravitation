import { redactHeaders, redactPii, redactUrl } from '@bug-smasher/shared/core';
import { RingBuffer } from './ring-buffer.js';
const DEFAULT_MAX_NETWORK_ENTRIES = 200;
function nowMs() {
    if (typeof performance !== 'undefined' && typeof performance.now === 'function') {
        return performance.now();
    }
    return Date.now();
}
function normalizeHeaders(headers) {
    if (!headers) {
        return undefined;
    }
    const out = {};
    if (typeof Headers !== 'undefined' && headers instanceof Headers) {
        headers.forEach((value, key) => {
            out[key] = value;
        });
    }
    else if (Array.isArray(headers)) {
        for (const pair of headers) {
            const key = pair[0];
            const value = pair[1];
            if (typeof key === 'string' && typeof value === 'string') {
                out[key] = value;
            }
        }
    }
    else {
        for (const [key, value] of Object.entries(headers)) {
            if (typeof value === 'string') {
                out[key] = value;
            }
        }
    }
    return Object.keys(out).length > 0 ? redactHeaders(out) : undefined;
}
function parseRawResponseHeaders(raw) {
    if (!raw || raw.trim().length === 0) {
        return undefined;
    }
    const out = {};
    for (const line of raw.split(/\r?\n/)) {
        const colonIndex = line.indexOf(':');
        if (colonIndex > 0) {
            const key = line.slice(0, colonIndex).trim();
            const value = line.slice(colonIndex + 1).trim();
            if (key.length > 0) {
                out[key] = value;
            }
        }
    }
    return Object.keys(out).length > 0 ? redactHeaders(out) : undefined;
}
function resolveFetchUrl(input) {
    if (typeof input === 'string') {
        return input;
    }
    if (input instanceof URL) {
        return input.toString();
    }
    return input.url;
}
function resolveFetchMethod(input, init) {
    if (init?.method) {
        return init.method.toUpperCase();
    }
    if (typeof Request !== 'undefined' && input instanceof Request && input.method) {
        return input.method.toUpperCase();
    }
    return 'GET';
}
export class NetworkCapture {
    buffer;
    ignoreUrlPrefixes;
    capturePerformanceResources;
    originalFetch = null;
    originalXhrOpen = null;
    originalXhrSend = null;
    originalXhrSetRequestHeader = null;
    performanceObserver = null;
    xhrMetadata = new WeakMap();
    installed = false;
    constructor(options = {}) {
        this.buffer = new RingBuffer(options.maxEntries ?? DEFAULT_MAX_NETWORK_ENTRIES);
        this.ignoreUrlPrefixes = [...(options.ignoreUrlPrefixes ?? [])];
        this.capturePerformanceResources = options.capturePerformanceResources ?? false;
    }
    addIgnoredUrlPrefix(prefix) {
        if (prefix.length > 0 && !this.ignoreUrlPrefixes.includes(prefix)) {
            this.ignoreUrlPrefixes.push(prefix);
        }
    }
    shouldIgnore(rawUrl) {
        return this.ignoreUrlPrefixes.some((prefix) => prefix.length > 0 && rawUrl.startsWith(prefix));
    }
    install() {
        if (this.installed) {
            return;
        }
        this.installed = true;
        this.installFetchHook();
        this.installXhrHook();
        if (this.capturePerformanceResources) {
            this.installPerformanceObserver();
        }
    }
    installFetchHook() {
        if (typeof globalThis.fetch !== 'function') {
            return;
        }
        const originalFetch = globalThis.fetch.bind(globalThis);
        this.originalFetch = globalThis.fetch;
        const wrappedFetch = async (input, init) => {
            const rawUrl = resolveFetchUrl(input);
            if (this.shouldIgnore(rawUrl)) {
                return originalFetch(input, init);
            }
            const method = resolveFetchMethod(input, init);
            const requestHeaders = normalizeHeaders(init?.headers) ??
                (typeof Request !== 'undefined' && input instanceof Request
                    ? normalizeHeaders(input.headers)
                    : undefined);
            const startedAt = nowMs();
            try {
                const response = await originalFetch(input, init);
                const durationMs = Math.max(0, Math.round((nowMs() - startedAt) * 100) / 100);
                const responseHeaders = response.headers && typeof response.headers.forEach === 'function'
                    ? normalizeHeaders(response.headers)
                    : undefined;
                this.record({
                    timestamp: new Date().toISOString(),
                    method,
                    url: rawUrl,
                    status: typeof response.status === 'number' ? response.status : 0,
                    durationMs,
                    requestHeaders,
                    responseHeaders,
                });
                return response;
            }
            catch (error) {
                const durationMs = Math.max(0, Math.round((nowMs() - startedAt) * 100) / 100);
                const errorMessage = error instanceof Error ? error.message : String(error);
                this.record({
                    timestamp: new Date().toISOString(),
                    method,
                    url: rawUrl,
                    status: 0,
                    durationMs,
                    requestHeaders,
                    errorMessage,
                });
                throw error;
            }
        };
        globalThis.fetch = wrappedFetch;
    }
    installXhrHook() {
        if (typeof XMLHttpRequest === 'undefined') {
            return;
        }
        const proto = XMLHttpRequest.prototype;
        this.originalXhrOpen = proto.open;
        this.originalXhrSend = proto.send;
        this.originalXhrSetRequestHeader = proto.setRequestHeader;
        const xhrMetadata = this.xhrMetadata;
        const shouldIgnore = (rawUrl) => this.shouldIgnore(rawUrl);
        const recordEntry = (entry) => this.record(entry);
        const origOpen = this.originalXhrOpen;
        const origSend = this.originalXhrSend;
        const origSetHeader = this.originalXhrSetRequestHeader;
        proto.open = function wrappedOpen(method, url, async, username, password) {
            xhrMetadata.set(this, {
                method: method.toUpperCase(),
                url: typeof url === 'string' ? url : url.toString(),
                requestHeaders: {},
                startedAt: nowMs(),
            });
            if (async === undefined) {
                origOpen.call(this, method, url, true);
            }
            else {
                origOpen.call(this, method, url, async, username ?? null, password ?? null);
            }
        };
        proto.setRequestHeader = function wrappedSetRequestHeader(name, value) {
            const meta = xhrMetadata.get(this);
            if (meta) {
                meta.requestHeaders[name] = value;
            }
            origSetHeader.call(this, name, value);
        };
        proto.send = function wrappedSend(body) {
            const meta = xhrMetadata.get(this);
            if (meta && !shouldIgnore(meta.url)) {
                meta.startedAt = nowMs();
                const finalize = (errorMessage) => {
                    const durationMs = Math.max(0, Math.round((nowMs() - meta.startedAt) * 100) / 100);
                    let responseHeaders;
                    try {
                        responseHeaders = parseRawResponseHeaders(this.getAllResponseHeaders());
                    }
                    catch {
                        responseHeaders = undefined;
                    }
                    recordEntry({
                        timestamp: new Date().toISOString(),
                        method: meta.method,
                        url: meta.url,
                        status: typeof this.status === 'number' ? this.status : 0,
                        durationMs,
                        requestHeaders: Object.keys(meta.requestHeaders).length > 0
                            ? redactHeaders(meta.requestHeaders)
                            : undefined,
                        responseHeaders,
                        errorMessage,
                    });
                };
                this.addEventListener('load', () => finalize(), { once: true });
                this.addEventListener('error', () => finalize('XMLHttpRequest network error'), {
                    once: true,
                });
                this.addEventListener('abort', () => finalize('XMLHttpRequest aborted'), { once: true });
                this.addEventListener('timeout', () => finalize('XMLHttpRequest timed out'), {
                    once: true,
                });
            }
            origSend.call(this, body ?? null);
        };
    }
    installPerformanceObserver() {
        if (typeof PerformanceObserver === 'undefined') {
            return;
        }
        try {
            const observer = new PerformanceObserver((list) => {
                for (const entry of list.getEntries()) {
                    if (entry.entryType !== 'resource') {
                        continue;
                    }
                    const resource = entry;
                    if (resource.initiatorType === 'fetch' ||
                        resource.initiatorType === 'xmlhttprequest' ||
                        this.shouldIgnore(resource.name)) {
                        continue;
                    }
                    const status = 'responseStatus' in resource && typeof resource.responseStatus === 'number'
                        ? resource.responseStatus
                        : 200;
                    this.record({
                        timestamp: new Date().toISOString(),
                        method: 'GET',
                        url: resource.name,
                        status,
                        durationMs: Math.max(0, Math.round(resource.duration * 100) / 100),
                    });
                }
            });
            observer.observe({ type: 'resource', buffered: false });
            this.performanceObserver = observer;
        }
        catch {
            this.performanceObserver = null;
        }
    }
    record(entry) {
        const cleanUrl = redactUrl(entry.url).slice(0, 2048);
        const sanitized = {
            timestamp: entry.timestamp,
            method: entry.method.toUpperCase().slice(0, 16) || 'GET',
            url: cleanUrl || '/',
            status: Math.min(599, Math.max(0, Math.trunc(entry.status))),
            durationMs: Math.max(0, entry.durationMs),
        };
        if (entry.requestHeaders && Object.keys(entry.requestHeaders).length > 0) {
            sanitized.requestHeaders = redactHeaders(entry.requestHeaders);
        }
        if (entry.responseHeaders && Object.keys(entry.responseHeaders).length > 0) {
            sanitized.responseHeaders = redactHeaders(entry.responseHeaders);
        }
        if (entry.errorMessage && entry.errorMessage.length > 0) {
            sanitized.errorMessage = redactPii(entry.errorMessage).slice(0, 2048);
        }
        this.buffer.push(sanitized);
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
        if (this.originalFetch !== null) {
            globalThis.fetch = this.originalFetch;
            this.originalFetch = null;
        }
        if (typeof XMLHttpRequest !== 'undefined') {
            const proto = XMLHttpRequest.prototype;
            if (this.originalXhrOpen !== null) {
                proto.open = this.originalXhrOpen;
                this.originalXhrOpen = null;
            }
            if (this.originalXhrSend !== null) {
                proto.send = this.originalXhrSend;
                this.originalXhrSend = null;
            }
            if (this.originalXhrSetRequestHeader !== null) {
                proto.setRequestHeader = this.originalXhrSetRequestHeader;
                this.originalXhrSetRequestHeader = null;
            }
        }
        if (this.performanceObserver !== null) {
            this.performanceObserver.disconnect();
            this.performanceObserver = null;
        }
    }
}
