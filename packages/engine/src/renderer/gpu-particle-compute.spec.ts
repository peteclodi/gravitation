import { describe, expect, it } from 'vitest';
import {
  fillEjectaParticleChunk,
  fillRingParticleChunk,
  fillTidalStreamParticleChunk,
} from './gpu-particle-compute.js';

describe('GPU particle deterministic chunk generators', () => {
  it('fills an orbiting circular ring and wraps ring-buffer cursor cleanly', () => {
    const maxParticles = 100;
    const posTemp = new Float32Array(maxParticles * 4);
    const velActive = new Float32Array(maxParticles * 4);

    const next = fillRingParticleChunk(
      posTemp,
      velActive,
      90,
      maxParticles,
      { x: 1, y: 0, z: 0 },
      { x: 0, y: 0.017, z: 0 },
      0.000285,
      0.0005,
      0.001,
      20,
      0.16,
      42,
    );
    expect(next).toBe(10);
    for (let i = 0; i < 10; i += 1) {
      expect(velActive[i * 4 + 3]).toBe(1);
      expect(posTemp[i * 4 + 3]).toBeCloseTo(0.16, 4);
      expect(Number.isFinite(posTemp[i * 4])).toBe(true);
    }
  });

  it('generates sheared Roche tidal stream particles with warm temperatures', () => {
    const maxParticles = 64;
    const posTemp = new Float32Array(maxParticles * 4);
    const velActive = new Float32Array(maxParticles * 4);

    const next = fillTidalStreamParticleChunk(
      posTemp,
      velActive,
      0,
      maxParticles,
      { x: 0, y: 0, z: 0 },
      { x: 0, y: 0, z: 0 },
      0.001,
      { x: 0.001, y: 0, z: 0 },
      { x: 0, y: 0.01, z: 0 },
      0.0008,
      32,
      777,
    );
    expect(next).toBe(32);
    for (let i = 0; i < 32; i += 1) {
      expect(velActive[i * 4 + 3]).toBe(1);
      const temp = posTemp[i * 4 + 3] ?? 0;
      expect(temp).toBeGreaterThanOrEqual(0.34);
      expect(temp).toBeLessThanOrEqual(0.73);
    }
  });

  it('generates hot isotropic ejecta centered on post-merger survivor velocity', () => {
    const maxParticles = 40;
    const posTemp = new Float32Array(maxParticles * 4);
    const velActive = new Float32Array(maxParticles * 4);

    fillEjectaParticleChunk(
      posTemp,
      velActive,
      0,
      maxParticles,
      { x: 2, y: -1, z: 0 },
      { x: 0.02, y: 0.0, z: 0 },
      0.01,
      20,
      999,
    );
    let meanVx = 0;
    for (let i = 0; i < 20; i += 1) {
      meanVx += velActive[i * 4] ?? 0;
      expect(posTemp[i * 4 + 3] ?? 0).toBeGreaterThanOrEqual(0.75);
    }
    meanVx /= 20;
    expect(meanVx).toBeCloseTo(0.02, 2);
  });
});
