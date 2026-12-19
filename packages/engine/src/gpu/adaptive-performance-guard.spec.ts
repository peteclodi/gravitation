import { describe, expect, it } from 'vitest';
import { QualityTier } from '../domain/enums.js';
import { AdaptivePerformanceGuard } from './adaptive-performance-guard.js';
import { TIER_BUDGETS } from './gpu-profiler.js';

describe('AdaptivePerformanceGuard', () => {
  it('leaves settings untouched when running smoothly at >= 45 FPS', () => {
    const guard = new AdaptivePerformanceGuard(TIER_BUDGETS[QualityTier.Ultra]);
    let anyAdjusted = false;
    for (let i = 0; i < 180; i += 1) {
      if (guard.recordFrame(18).adjusted) {
        anyAdjusted = true;
      }
    }
    expect(anyAdjusted).toBe(false);
    expect(guard.getSettings().autoAdjusted).toBe(false);
    expect(guard.getSettings().maxParticles).toBe(35_000);
  });

  it('progressively steps down DPR, spacetime grid, particles, lensing, and mesh below 30 FPS', () => {
    const guard = new AdaptivePerformanceGuard(TIER_BUDGETS[QualityTier.Ultra]);
    const reasons: string[] = [];
    for (let i = 0; i < 600; i += 1) {
      const res = guard.recordFrame(42); // ~23.8 FPS
      if (res.adjusted && res.reason !== null) {
        reasons.push(res.reason);
      }
    }
    const final = guard.getSettings();
    expect(reasons.length).toBeGreaterThanOrEqual(7);
    expect(final.autoAdjusted).toBe(true);
    expect(final.maxDpr).toBe(0.75);
    expect(final.spacetimeSegments).toBe(32);
    expect(final.maxParticles).toBe(500);
    expect(final.tier).toBe(QualityTier.Balanced);
    expect(final.enableLensing).toBe(false);
    expect(final.enableSpacetimeGrid).toBe(false);
  });
});
