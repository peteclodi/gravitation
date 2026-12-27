import { LogLevel, redactPii, redactUrl, sanitizeAttributes } from '@bug-smasher/shared/core';
const WASM_PAGE_BYTES = 65536;
// Minimal valid WebAssembly module containing a v128.const SIMD instruction.
const WASM_SIMD_PROBE_BYTES = new Uint8Array([
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, 0x01, 0x05, 0x01, 0x60, 0x00, 0x01, 0x7b, 0x03,
    0x02, 0x01, 0x00, 0x0a, 0x0a, 0x01, 0x08, 0x00, 0x41, 0x00, 0xfd, 0x0f, 0x00, 0x00, 0x0b,
]);
export function detectWasmSimdSupport() {
    if (typeof WebAssembly === 'undefined' || typeof WebAssembly.validate !== 'function') {
        return false;
    }
    try {
        return WebAssembly.validate(WASM_SIMD_PROBE_BYTES);
    }
    catch {
        return false;
    }
}
function readMemoryStats(memory) {
    if (!memory) {
        return { memoryBytes: 0, memoryPages: 0 };
    }
    try {
        const byteLength = memory.buffer.byteLength;
        return {
            memoryBytes: byteLength,
            memoryPages: Math.floor(byteLength / WASM_PAGE_BYTES),
        };
    }
    catch {
        return { memoryBytes: 0, memoryPages: 0 };
    }
}
function readTableLength(table) {
    if (!table) {
        return undefined;
    }
    try {
        return typeof table.length === 'number' ? table.length : undefined;
    }
    catch {
        return undefined;
    }
}
function extractExportsResources(instance) {
    let memory;
    let table;
    const exportsObj = instance.exports;
    for (const value of Object.values(exportsObj)) {
        if (!memory &&
            typeof WebAssembly.Memory !== 'undefined' &&
            value instanceof WebAssembly.Memory) {
            memory = value;
        }
        if (!table && typeof WebAssembly.Table !== 'undefined' && value instanceof WebAssembly.Table) {
            table = value;
        }
    }
    return { memory, table };
}
function deriveModuleNameFromUrl(url, fallbackIndex) {
    try {
        const parsed = new URL(url, 'https://placeholder.invalid');
        const segments = parsed.pathname.split('/').filter((segment) => segment.length > 0);
        const lastSegment = segments[segments.length - 1];
        if (lastSegment) {
            return lastSegment.slice(0, 128);
        }
    }
    catch {
        // Fall through to default name
    }
    return `wasm-module-${fallbackIndex}`;
}
function isPrimitiveStateValue(value) {
    return (typeof value === 'string' ||
        typeof value === 'number' ||
        typeof value === 'boolean' ||
        value === null);
}
function parseLogLevel(raw) {
    if (typeof raw !== 'string') {
        return LogLevel.Info;
    }
    switch (raw.toLowerCase()) {
        case LogLevel.Trace:
            return LogLevel.Trace;
        case LogLevel.Debug:
            return LogLevel.Debug;
        case LogLevel.Info:
            return LogLevel.Info;
        case LogLevel.Warn:
        case 'warning':
            return LogLevel.Warn;
        case LogLevel.Error:
            return LogLevel.Error;
        case LogLevel.Fatal:
            return LogLevel.Fatal;
        default:
            return LogLevel.Info;
    }
}
function parseDiagnosticsJson(raw) {
    try {
        const parsed = JSON.parse(raw);
        if (typeof parsed !== 'object' || parsed === null) {
            return {};
        }
        const obj = parsed;
        const result = {};
        // Support both flat WasmBridgeDiagnostics and full WasmDiagnosticsSummary-compatible JSON
        if (Array.isArray(obj.modules) && obj.modules.length > 0) {
            const firstMod = obj.modules[0];
            if (typeof firstMod === 'object' && firstMod !== null) {
                const modRec = firstMod;
                if (typeof modRec.memoryBytes === 'number') {
                    result.memoryBytes = modRec.memoryBytes;
                }
                if (typeof modRec.memoryPages === 'number') {
                    result.memoryPages = modRec.memoryPages;
                }
                if (typeof modRec.tableLength === 'number') {
                    result.tableLength = modRec.tableLength;
                }
                if (typeof modRec.lastPanicMessage === 'string') {
                    result.lastPanicMessage = modRec.lastPanicMessage;
                }
                if (typeof modRec.lastPanicLocation === 'string') {
                    result.lastPanicLocation = modRec.lastPanicLocation;
                }
            }
        }
        if (typeof obj.memoryBytes === 'number') {
            result.memoryBytes = obj.memoryBytes;
        }
        else if (typeof obj.totalMemoryBytes === 'number' && result.memoryBytes === undefined) {
            result.memoryBytes = obj.totalMemoryBytes;
        }
        if (typeof obj.memoryPages === 'number') {
            result.memoryPages = obj.memoryPages;
        }
        if (typeof obj.tableLength === 'number') {
            result.tableLength = obj.tableLength;
        }
        if (typeof obj.panicCount === 'number') {
            result.panicCount = obj.panicCount;
        }
        if (typeof obj.lastPanicMessage === 'string') {
            result.lastPanicMessage = obj.lastPanicMessage;
        }
        if (typeof obj.lastPanicLocation === 'string') {
            result.lastPanicLocation = obj.lastPanicLocation;
        }
        if (typeof obj.customState === 'object' && obj.customState !== null) {
            const state = {};
            for (const [k, v] of Object.entries(obj.customState)) {
                if (isPrimitiveStateValue(v)) {
                    state[k] = v;
                }
            }
            if (Object.keys(state).length > 0) {
                result.customState = state;
            }
        }
        if (Array.isArray(obj.logs)) {
            const logs = [];
            for (const item of obj.logs) {
                if (typeof item !== 'object' || item === null) {
                    continue;
                }
                const entry = item;
                const message = typeof entry.message === 'string' ? redactPii(entry.message) : '';
                if (message.length === 0) {
                    continue;
                }
                const source = typeof entry.source === 'string' && entry.source.length > 0 ? entry.source : 'wasm';
                const timestamp = typeof entry.timestamp === 'string' && entry.timestamp.length > 0
                    ? entry.timestamp
                    : new Date().toISOString();
                logs.push({
                    timestamp,
                    level: parseLogLevel(entry.level),
                    source: source.slice(0, 128),
                    message: message.slice(0, 16000),
                });
            }
            if (logs.length > 0) {
                result.logs = logs;
            }
        }
        return result;
    }
    catch {
        return {};
    }
}
export class WasmCapture {
    bridges = new Map();
    hookedModules = [];
    collectedLogs = [];
    originalInstantiate = null;
    originalInstantiateStreaming = null;
    installed = false;
    moduleCounter = 0;
    install() {
        if (this.installed || typeof WebAssembly === 'undefined') {
            return;
        }
        this.installed = true;
        if (typeof WebAssembly.instantiate === 'function') {
            const original = WebAssembly.instantiate.bind(WebAssembly);
            this.originalInstantiate = WebAssembly.instantiate;
            const wrappedInstantiate = ((bytesOrModule, importObject) => {
                const promise = bytesOrModule instanceof WebAssembly.Module
                    ? original(bytesOrModule, importObject)
                    : original(bytesOrModule, importObject);
                return promise.then((result) => {
                    const instance = 'instance' in result ? result.instance : result;
                    this.trackInstantiatedModule(instance, undefined);
                    return result;
                });
            });
            WebAssembly.instantiate = wrappedInstantiate;
        }
        if (typeof WebAssembly.instantiateStreaming === 'function') {
            const originalStreaming = WebAssembly.instantiateStreaming.bind(WebAssembly);
            this.originalInstantiateStreaming = WebAssembly.instantiateStreaming;
            const wrappedStreaming = async (source, importObject) => {
                const resolvedSource = await source;
                const sourceUrl = typeof resolvedSource.url === 'string' && resolvedSource.url.length > 0
                    ? redactUrl(resolvedSource.url)
                    : undefined;
                const result = await originalStreaming(resolvedSource, importObject);
                this.trackInstantiatedModule(result.instance, sourceUrl);
                return result;
            };
            WebAssembly.instantiateStreaming = wrappedStreaming;
        }
    }
    trackInstantiatedModule(instance, sourceUrl) {
        this.moduleCounter += 1;
        const { memory, table } = extractExportsResources(instance);
        const name = sourceUrl
            ? deriveModuleNameFromUrl(sourceUrl, this.moduleCounter)
            : `wasm-module-${this.moduleCounter}`;
        this.hookedModules.push({
            name,
            url: sourceUrl,
            memory,
            table,
        });
        if (this.hookedModules.length > 32) {
            this.hookedModules.shift();
        }
    }
    registerWasmBridge(bridge) {
        const key = bridge.name.trim();
        if (key.length === 0) {
            throw new Error('WASM bridge name must not be empty');
        }
        this.bridges.set(key, bridge);
        return () => {
            if (this.bridges.get(key) === bridge) {
                this.bridges.delete(key);
            }
        };
    }
    unregisterWasmBridge(name) {
        this.bridges.delete(name);
    }
    hasActiveWasm() {
        return this.bridges.size > 0 || this.hookedModules.length > 0;
    }
    consumeBridgeLogs() {
        if (this.collectedLogs.length === 0) {
            return [];
        }
        return this.collectedLogs.splice(0, this.collectedLogs.length);
    }
    captureWasmDiagnostics() {
        const modules = [];
        const mergedState = {
            wasmSimdSupported: detectWasmSimdSupport(),
        };
        let totalMemoryBytes = 0;
        let totalPanicCount = 0;
        const seenNames = new Set();
        for (const bridge of this.bridges.values()) {
            const memStats = readMemoryStats(bridge.memory);
            let memoryBytes = memStats.memoryBytes;
            let memoryPages = memStats.memoryPages;
            let tableLength = readTableLength(bridge.table);
            let lastPanicMessage;
            let lastPanicLocation;
            if (typeof bridge.getDiagnostics === 'function') {
                try {
                    const rawDiag = bridge.getDiagnostics();
                    const diag = typeof rawDiag === 'string' ? parseDiagnosticsJson(rawDiag) : rawDiag;
                    if (typeof diag.memoryBytes === 'number' && diag.memoryBytes >= 0) {
                        memoryBytes = Math.trunc(diag.memoryBytes);
                    }
                    if (typeof diag.memoryPages === 'number' && diag.memoryPages >= 0) {
                        memoryPages = Math.trunc(diag.memoryPages);
                    }
                    else if (memoryPages === 0 && memoryBytes > 0) {
                        memoryPages = Math.floor(memoryBytes / WASM_PAGE_BYTES);
                    }
                    if (typeof diag.tableLength === 'number' && diag.tableLength >= 0) {
                        tableLength = Math.trunc(diag.tableLength);
                    }
                    if (typeof diag.panicCount === 'number' && diag.panicCount > 0) {
                        totalPanicCount += Math.trunc(diag.panicCount);
                    }
                    if (typeof diag.lastPanicMessage === 'string' && diag.lastPanicMessage.length > 0) {
                        lastPanicMessage = redactPii(diag.lastPanicMessage).slice(0, 4096);
                    }
                    if (typeof diag.lastPanicLocation === 'string' && diag.lastPanicLocation.length > 0) {
                        lastPanicLocation = diag.lastPanicLocation.slice(0, 512);
                    }
                    if (diag.customState) {
                        for (const [k, v] of Object.entries(diag.customState)) {
                            if (isPrimitiveStateValue(v)) {
                                mergedState[`${bridge.name}.${k}`] = v;
                            }
                        }
                    }
                    if (diag.logs && diag.logs.length > 0) {
                        this.collectedLogs.push(...diag.logs);
                    }
                }
                catch {
                    // Do not allow a faulty bridge diagnostics hook to abort bug submission
                }
            }
            if (typeof bridge.getStateSnapshot === 'function') {
                try {
                    const snapshot = bridge.getStateSnapshot();
                    for (const [k, v] of Object.entries(snapshot)) {
                        if (isPrimitiveStateValue(v)) {
                            mergedState[`${bridge.name}.${k}`] = v;
                        }
                    }
                }
                catch {
                    // Ignore faulty bridge state snapshot hook
                }
            }
            const info = {
                name: bridge.name.slice(0, 128),
                memoryBytes,
                memoryPages,
            };
            if (bridge.version) {
                info.version = bridge.version.slice(0, 64);
            }
            if (tableLength !== undefined) {
                info.tableLength = tableLength;
            }
            if (lastPanicMessage) {
                info.lastPanicMessage = lastPanicMessage;
            }
            if (lastPanicLocation) {
                info.lastPanicLocation = lastPanicLocation;
            }
            modules.push(info);
            seenNames.add(bridge.name);
            totalMemoryBytes += memoryBytes;
        }
        for (const tracked of this.hookedModules) {
            if (seenNames.has(tracked.name) || modules.length >= 32) {
                continue;
            }
            const memStats = readMemoryStats(tracked.memory);
            const tableLength = readTableLength(tracked.table);
            const info = {
                name: tracked.name.slice(0, 128),
                memoryBytes: memStats.memoryBytes,
                memoryPages: memStats.memoryPages,
            };
            if (tableLength !== undefined) {
                info.tableLength = tableLength;
            }
            modules.push(info);
            totalMemoryBytes += memStats.memoryBytes;
        }
        return {
            modules,
            totalMemoryBytes,
            panicCount: totalPanicCount,
            capturedAt: new Date().toISOString(),
            customState: sanitizeAttributes(mergedState),
        };
    }
    dispose() {
        if (!this.installed || typeof WebAssembly === 'undefined') {
            return;
        }
        this.installed = false;
        if (this.originalInstantiate !== null) {
            WebAssembly.instantiate = this.originalInstantiate;
            this.originalInstantiate = null;
        }
        if (this.originalInstantiateStreaming !== null) {
            WebAssembly.instantiateStreaming = this.originalInstantiateStreaming;
            this.originalInstantiateStreaming = null;
        }
    }
}
export function installWasmTelemetry(capture) {
    const instance = capture ?? new WasmCapture();
    instance.install();
    return {
        capture: instance,
        dispose: () => instance.dispose(),
    };
}
