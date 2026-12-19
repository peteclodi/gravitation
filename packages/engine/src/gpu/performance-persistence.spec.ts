import { afterEach, describe, expect, it, vi } from 'vitest';
import { QualityTier } from '../domain/enums.js';
import type { PersistedPerformanceSettings } from '../domain/types.js';
import {
  clearPersistedPerformanceSettings,
  loadPersistedPerformanceSettings,
  parsePersistedPerformanceSettings,
  PERF_STORAGE_KEY,
  savePersistedPerformanceSettings,
} from './performance-persistence.js';

const SAMPLE_SETTINGS: PersistedPerformanceSettings = {
  version: 1,
  tier: QualityTier.High,
  maxDpr: 1.0,
  spacetimeSegments: 64,
  maxParticles: 2_000,
  starfieldCount: 4_500,
  enableLensing: true,
  enableSpacetimeGrid: true,
  autoAdjusted: true,
  adjustmentCount: 2,
  lastReason: 'Reduced spacetime grid to 64×64 to maintain ≥ 30 FPS.',
  updatedAtMs: 1_700_000_000_000,
};

describe('performance-persistence', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('validates schema strictly and rejects malformed entries', () => {
    expect(parsePersistedPerformanceSettings(SAMPLE_SETTINGS)).toEqual(SAMPLE_SETTINGS);
    expect(parsePersistedPerformanceSettings(null)).toBeNull();
    expect(parsePersistedPerformanceSettings({ ...SAMPLE_SETTINGS, version: 2 })).toBeNull();
    expect(parsePersistedPerformanceSettings({ ...SAMPLE_SETTINGS, maxDpr: 99 })).toBeNull();
    expect(parsePersistedPerformanceSettings({ ...SAMPLE_SETTINGS, tier: 9 })).toBeNull();
  });

  it('saves, loads, handles corrupt JSON, and clears localStorage cleanly', () => {
    const store = new Map<string, string>();
    vi.stubGlobal('localStorage', {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => {
        store.set(k, v);
      },
      removeItem: (k: string) => {
        store.delete(k);
      },
    });

    savePersistedPerformanceSettings(SAMPLE_SETTINGS);
    expect(loadPersistedPerformanceSettings()).toEqual(SAMPLE_SETTINGS);

    store.set(PERF_STORAGE_KEY, '{corrupt json');
    expect(loadPersistedPerformanceSettings()).toBeNull();

    savePersistedPerformanceSettings(SAMPLE_SETTINGS);
    clearPersistedPerformanceSettings();
    expect(loadPersistedPerformanceSettings()).toBeNull();
  });
});
