import { describe, expect, it } from 'vitest';
import { FrameGovernor } from './frame-governor.js';

describe('FrameGovernor', () => {
  it('scales DPR down under sustained frame times > 18.5 ms', () => {
    const governor = new FrameGovernor(1.5);
    let adjusted = false;
    for (let i = 0; i < 60; i += 1) {
      if (governor.recordFrame(24.0)) {
        adjusted = true;
      }
    }
    expect(adjusted).toBe(true);
    expect(governor.currentDpr).toBeLessThan(1.5);
    expect(governor.currentDpr).toBeGreaterThanOrEqual(0.75);
  });

  it('recovers DPR back toward max when frame times stay under 12 ms', () => {
    const governor = new FrameGovernor(1.5, 1.0);
    for (let i = 0; i < 60; i += 1) {
      governor.recordFrame(8.0);
    }
    expect(governor.currentDpr).toBeGreaterThan(1.0);
    expect(governor.currentDpr).toBeLessThanOrEqual(1.5);
  });
});
