import { QualityTier } from '../domain/enums.js';
import type { PersistedPerformanceSettings } from '../domain/types.js';

export const PERF_STORAGE_KEY = 'gravitation.perf.settings.v1';
const IDB_NAME = 'gravitation-perf-db';
const IDB_STORE = 'settings';
const IDB_KEY = 'active';

function isValidTier(value: unknown): value is QualityTier {
  return (
    value === QualityTier.Balanced || value === QualityTier.High || value === QualityTier.Ultra
  );
}

/**
 * Strictly validate deserialized settings so corrupted storage entries never break startup.
 */
export function parsePersistedPerformanceSettings(
  raw: unknown,
): PersistedPerformanceSettings | null {
  if (typeof raw !== 'object' || raw === null) {
    return null;
  }
  const obj = raw as Record<string, unknown>;
  if (obj['version'] !== 1 || !isValidTier(obj['tier'])) {
    return null;
  }
  const maxDpr = obj['maxDpr'];
  const spacetimeSegments = obj['spacetimeSegments'];
  const maxParticles = obj['maxParticles'];
  const starfieldCount = obj['starfieldCount'];
  const enableLensing = obj['enableLensing'];
  const enableSpacetimeGrid = obj['enableSpacetimeGrid'];
  const autoAdjusted = obj['autoAdjusted'];
  const adjustmentCount = obj['adjustmentCount'];
  const lastReason = obj['lastReason'];
  const updatedAtMs = obj['updatedAtMs'];

  if (
    typeof maxDpr !== 'number' ||
    !Number.isFinite(maxDpr) ||
    maxDpr < 0.75 ||
    maxDpr > 3.0 ||
    typeof spacetimeSegments !== 'number' ||
    !Number.isFinite(spacetimeSegments) ||
    spacetimeSegments < 16 ||
    spacetimeSegments > 256 ||
    typeof maxParticles !== 'number' ||
    !Number.isFinite(maxParticles) ||
    maxParticles < 0 ||
    maxParticles > 100_000 ||
    typeof starfieldCount !== 'number' ||
    !Number.isFinite(starfieldCount) ||
    starfieldCount < 0 ||
    typeof enableLensing !== 'boolean' ||
    typeof enableSpacetimeGrid !== 'boolean' ||
    typeof autoAdjusted !== 'boolean' ||
    typeof adjustmentCount !== 'number' ||
    !Number.isFinite(adjustmentCount) ||
    typeof lastReason !== 'string' ||
    typeof updatedAtMs !== 'number' ||
    !Number.isFinite(updatedAtMs)
  ) {
    return null;
  }

  return {
    version: 1,
    tier: obj['tier'],
    maxDpr,
    spacetimeSegments,
    maxParticles,
    starfieldCount,
    enableLensing,
    enableSpacetimeGrid,
    autoAdjusted,
    adjustmentCount,
    lastReason,
    updatedAtMs,
  };
}

/**
 * Synchronous load from `localStorage` (safe no-op if unavailable or corrupt).
 */
export function loadPersistedPerformanceSettings(): PersistedPerformanceSettings | null {
  try {
    if (typeof localStorage === 'undefined') {
      return null;
    }
    const raw = localStorage.getItem(PERF_STORAGE_KEY);
    if (raw === null) {
      return null;
    }
    return parsePersistedPerformanceSettings(JSON.parse(raw) as unknown);
  } catch {
    // Storage may be disabled in strict privacy modes or hold malformed JSON.
    return null;
  }
}

function openIdb(): Promise<IDBDatabase | null> {
  return new Promise((resolve) => {
    try {
      if (typeof indexedDB === 'undefined') {
        resolve(null);
        return;
      }
      const req = indexedDB.open(IDB_NAME, 1);
      req.onupgradeneeded = () => {
        const db = req.result;
        if (!db.objectStoreNames.contains(IDB_STORE)) {
          db.createObjectStore(IDB_STORE);
        }
      };
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => resolve(null);
    } catch {
      // IndexedDB may be unavailable in private browsing or Node test environments.
      resolve(null);
    }
  });
}

/**
 * Persist settings synchronously to `localStorage` and mirror asynchronously to `IndexedDB`.
 */
export function savePersistedPerformanceSettings(settings: PersistedPerformanceSettings): void {
  try {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(PERF_STORAGE_KEY, JSON.stringify(settings));
    }
  } catch {
    // Ignore storage quota or private-mode errors.
  }

  void openIdb().then((db) => {
    if (db === null) {
      return;
    }
    try {
      const tx = db.transaction(IDB_STORE, 'readwrite');
      tx.objectStore(IDB_STORE).put(settings, IDB_KEY);
      tx.oncomplete = () => db.close();
      tx.onerror = () => db.close();
    } catch {
      // IndexedDB write transaction aborted or blocked; close handle safely.
      db.close();
    }
  });
}

/**
 * Async fallback read from `IndexedDB` when `localStorage` is empty or cleared.
 */
export async function loadPersistedPerformanceSettingsFromIdb(): Promise<PersistedPerformanceSettings | null> {
  const db = await openIdb();
  if (db === null) {
    return null;
  }
  return new Promise((resolve) => {
    try {
      const tx = db.transaction(IDB_STORE, 'readonly');
      const req = tx.objectStore(IDB_STORE).get(IDB_KEY);
      req.onsuccess = () => {
        db.close();
        resolve(parsePersistedPerformanceSettings(req.result as unknown));
      };
      req.onerror = () => {
        db.close();
        resolve(null);
      };
    } catch {
      // IndexedDB read transaction aborted or blocked; close handle safely.
      db.close();
      resolve(null);
    }
  });
}

/**
 * Clear persisted adaptive performance settings from both `localStorage` and `IndexedDB`.
 */
export function clearPersistedPerformanceSettings(): void {
  try {
    if (typeof localStorage !== 'undefined') {
      localStorage.removeItem(PERF_STORAGE_KEY);
    }
  } catch {
    // Ignore unavailable storage.
  }

  void openIdb().then((db) => {
    if (db === null) {
      return;
    }
    try {
      const tx = db.transaction(IDB_STORE, 'readwrite');
      tx.objectStore(IDB_STORE).delete(IDB_KEY);
      tx.oncomplete = () => db.close();
      tx.onerror = () => db.close();
    } catch {
      // IndexedDB delete transaction aborted or blocked; close handle safely.
      db.close();
    }
  });
}
