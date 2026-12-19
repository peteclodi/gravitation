import { QualityTier } from '../domain/enums.js';
import type { PersistedPerformanceSettings, TierBudget } from '../domain/types.js';

const WINDOW_FRAMES = 45;
const COOLDOWN_FRAMES = 45;
const MIN_FRAME_MS_FOR_30FPS = 1000 / 30; // 33.33 ms

export interface GuardStepResult {
  readonly adjusted: boolean;
  readonly settings: PersistedPerformanceSettings;
  readonly reason: string | null;
}

export function budgetToPersistedSettings(budget: TierBudget): PersistedPerformanceSettings {
  return {
    version: 1,
    tier: budget.tier,
    maxDpr: budget.maxDpr,
    spacetimeSegments: budget.spacetimeSegments,
    maxParticles: budget.maxParticles,
    starfieldCount: budget.starfieldCount,
    enableLensing: budget.enableLensing,
    enableSpacetimeGrid: true,
    autoAdjusted: false,
    adjustmentCount: 0,
    lastReason: '',
    updatedAtMs: Date.now(),
  };
}

/**
 * Progressive `< 30 FPS` performance guard that automatically steps down visual cost
 * (DPR -> spacetime mesh -> particle budget -> lensing -> spacetime grid) while
 * keeping Rust physics precision completely untouched.
 */
export class AdaptivePerformanceGuard {
  private readonly samples = new Float32Array(WINDOW_FRAMES);
  private writeIndex = 0;
  private sampleCount = 0;
  private framesSinceAdjust = 0;
  private settings: PersistedPerformanceSettings;

  public constructor(baseBudget: TierBudget, persisted?: PersistedPerformanceSettings | null) {
    this.settings = persisted ?? budgetToPersistedSettings(baseBudget);
  }

  public getSettings(): PersistedPerformanceSettings {
    return { ...this.settings };
  }

  public applySettings(next: PersistedPerformanceSettings): void {
    this.settings = { ...next };
    this.sampleCount = 0;
    this.writeIndex = 0;
    this.framesSinceAdjust = 0;
  }

  public reset(baseBudget: TierBudget): PersistedPerformanceSettings {
    this.settings = budgetToPersistedSettings(baseBudget);
    this.sampleCount = 0;
    this.writeIndex = 0;
    this.framesSinceAdjust = 0;
    return this.getSettings();
  }

  private getAverageFrameMs(): number {
    if (this.sampleCount === 0) {
      return 16.67;
    }
    let sum = 0;
    for (let i = 0; i < this.sampleCount; i += 1) {
      sum += this.samples[i] ?? 16.67;
    }
    return sum / this.sampleCount;
  }

  private nextDowngrade(): {
    readonly next: PersistedPerformanceSettings;
    readonly reason: string;
  } | null {
    const s = this.settings;
    const bump = (
      patch: Partial<PersistedPerformanceSettings>,
      reason: string,
    ): { readonly next: PersistedPerformanceSettings; readonly reason: string } => ({
      next: {
        ...s,
        ...patch,
        autoAdjusted: true,
        adjustmentCount: s.adjustmentCount + 1,
        lastReason: reason,
        updatedAtMs: Date.now(),
      },
      reason,
    });

    if (s.maxDpr > 1.0) {
      return bump({ maxDpr: 1.0 }, 'Auto-tuned render scale to 1.0× DPR to hold ≥ 30 FPS.');
    }
    if (s.maxDpr > 0.75) {
      return bump({ maxDpr: 0.75 }, 'Auto-tuned render scale to 0.75× DPR to hold ≥ 30 FPS.');
    }
    if (s.spacetimeSegments > 96) {
      return bump(
        { spacetimeSegments: 96 },
        'Reduced spacetime grid to 96×96 to maintain ≥ 30 FPS.',
      );
    }
    if (s.spacetimeSegments > 64) {
      return bump(
        { spacetimeSegments: 64 },
        'Reduced spacetime grid to 64×64 to maintain ≥ 30 FPS.',
      );
    }
    if (s.spacetimeSegments > 32) {
      return bump(
        { spacetimeSegments: 32 },
        'Reduced spacetime grid to 32×32 to maintain ≥ 30 FPS.',
      );
    }
    if (s.maxParticles > 8_000) {
      return bump(
        { maxParticles: 8_000, tier: QualityTier.High },
        'Lowered particle budget to 8,000 (High tier) to maintain ≥ 30 FPS.',
      );
    }
    if (s.maxParticles > 2_000) {
      return bump(
        { maxParticles: 2_000, tier: QualityTier.Balanced },
        'Lowered particle budget to 2,000 (Balanced tier) to maintain ≥ 30 FPS.',
      );
    }
    if (s.maxParticles > 500) {
      return bump(
        { maxParticles: 500, tier: QualityTier.Balanced },
        'Lowered particle budget to 500 to maintain ≥ 30 FPS.',
      );
    }
    if (s.enableLensing) {
      return bump({ enableLensing: false }, 'Disabled lensing halos to maintain ≥ 30 FPS.');
    }
    if (s.enableSpacetimeGrid) {
      return bump(
        { enableSpacetimeGrid: false },
        'Disabled spacetime mesh overlay to maintain ≥ 30 FPS.',
      );
    }
    return null;
  }

  public recordFrame(durationMs: number): GuardStepResult {
    if (!Number.isFinite(durationMs) || durationMs <= 0) {
      return { adjusted: false, settings: this.getSettings(), reason: null };
    }
    this.samples[this.writeIndex] = Math.min(durationMs, 250);
    this.writeIndex = (this.writeIndex + 1) % WINDOW_FRAMES;
    if (this.sampleCount < WINDOW_FRAMES) {
      this.sampleCount += 1;
    }
    this.framesSinceAdjust += 1;

    if (this.sampleCount < WINDOW_FRAMES || this.framesSinceAdjust < COOLDOWN_FRAMES) {
      return { adjusted: false, settings: this.getSettings(), reason: null };
    }

    if (this.getAverageFrameMs() <= MIN_FRAME_MS_FOR_30FPS) {
      return { adjusted: false, settings: this.getSettings(), reason: null };
    }

    const downgrade = this.nextDowngrade();
    if (downgrade === null) {
      return { adjusted: false, settings: this.getSettings(), reason: null };
    }
    this.settings = downgrade.next;
    this.framesSinceAdjust = 0;
    return { adjusted: true, settings: this.getSettings(), reason: downgrade.reason };
  }
}
