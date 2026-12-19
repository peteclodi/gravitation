import { describe, expect, it } from 'vitest';
import { computeGwHumParams, computeImpactAudioParams, CosmicAudio } from './cosmic-audio.js';

describe('CosmicAudio pure parameter mappings', () => {
  it('computes bounded impact audio parameters', () => {
    const gentle = computeImpactAudioParams(1e-6);
    const massive = computeImpactAudioParams(10);

    expect(gentle.gain).toBeGreaterThan(0);
    expect(massive.gain).toBeGreaterThan(gentle.gain);
    expect(massive.gain).toBeLessThanOrEqual(0.22);
    expect(massive.baseFreqHz).toBeGreaterThan(massive.endFreqHz);
    expect(massive.durationSec).toBeGreaterThanOrEqual(gentle.durationSec);
  });

  it('caps quadrupole GW hum gain at <= 0.035 and silences zero strain', () => {
    const silent = computeGwHumParams(0, 1);
    expect(silent.gain).toBe(0);

    const loud = computeGwHumParams(1e-6, 0.05);
    expect(loud.gain).toBeGreaterThan(0);
    expect(loud.gain).toBeLessThanOrEqual(0.035);
    expect(loud.freqHz).toBeGreaterThan(48);
  });

  it('stays muted by default and is safe in Node without AudioContext', () => {
    const audio = new CosmicAudio();
    expect(audio.isEnabled()).toBe(false);
    audio.playPlacementChime(true);
    audio.playMergerCue(0.01);
    audio.playRocheCue();
    audio.updateGwHum(1e-10, 0.5, false);
    audio.setEnabled(true);
    expect(audio.isEnabled()).toBe(true);
    audio.dispose();
    expect(audio.isEnabled()).toBe(false);
  });
});
