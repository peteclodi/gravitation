import { describe, expect, it } from 'vitest';
import { advanceSpectacleSlot, type SpectacleSlotState } from './spectacle-effects.js';

describe('advanceSpectacleSlot', () => {
  it('advances normalized progress and deactivates upon expiry', () => {
    const slot: SpectacleSlotState = {
      active: true,
      isRoche: false,
      ageSec: 0,
      durationSec: 1.5,
      baseRadiusAu: 0.1,
      maxRadiusAu: 1.0,
      worldX: 0,
      worldY: 0,
      worldZ: 0,
    };

    const p1 = advanceSpectacleSlot(slot, 0.75);
    expect(p1).toBeCloseTo(0.5, 6);
    expect(slot.active).toBe(true);

    const p2 = advanceSpectacleSlot(slot, 0.8);
    expect(p2).toBe(-1);
    expect(slot.active).toBe(false);
    expect(advanceSpectacleSlot(slot, 0.1)).toBe(-1);
  });
});
