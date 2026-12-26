import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { BodyKind, OrbitClassification, ScenarioKind, SimEventKind } from '../domain/enums.js';
import { BODY_BUFFER_STRIDE, PARTICLE_BUFFER_STRIDE } from '../domain/types.js';
import { WasmSimulationAdapter } from './wasm-simulation-adapter.js';

const WASM_PATH = resolve(
  import.meta.dirname,
  '../../../../crates/gravitation-wasm/pkg/gravitation_wasm_bg.wasm',
);

describe('WasmSimulationAdapter (real compiled Rust WASM binary)', () => {
  it('loads OurSolarSystem, packs floating-origin buffers, rings, and spacetime grid', () => {
    const bytes = readFileSync(WASM_PATH);
    const adapter = WasmSimulationAdapter.createFromBytes(bytes, ScenarioKind.OurSolarSystem);

    try {
      expect(adapter.bodyCount()).toBe(15);
      expect(adapter.particleCount()).toBe(2_820);

      adapter.syncRenderBuffers({ x: 0, y: 0, z: 0 });
      const bodies = adapter.getBodyBufferView();
      const ids = adapter.getBodyIdsView();
      const particles = adapter.getParticleBufferView();

      expect(bodies.length).toBe(15 * BODY_BUFFER_STRIDE);
      expect(ids.length).toBe(15);
      expect(particles.length).toBe(2_820 * PARTICLE_BUFFER_STRIDE);

      adapter.step(1.0);
      adapter.syncRenderBuffers({ x: 0, y: 0, z: 0 });
      const diag = adapter.getDiagnostics();
      expect(diag.timeDays).toBeCloseTo(1.0, 9);
      expect(Number.isFinite(diag.totalEnergy)).toBe(true);
      expect(diag.relativeEnergyDrift).toBeLessThan(1e-9);

      const grid = adapter.updateSpacetimeGrid({ x: 0, y: 0, z: 0 }, 12.0, 24, 1.0);
      expect(grid.length).toBe(25 * 25);
      for (const h of grid) {
        expect(Number.isFinite(h)).toBe(true);
      }
      const ripples = adapter.getSpacetimeRippleView();
      expect(ripples.length).toBe(25 * 25);
      for (const r of ripples) {
        expect(Number.isFinite(r)).toBe(true);
      }
    } finally {
      adapter.dispose();
    }
  });

  it('computes hierarchical auto-orbit and geodesic preview across WASM boundary', () => {
    const bytes = readFileSync(WASM_PATH);
    const adapter = WasmSimulationAdapter.createFromBytes(bytes, ScenarioKind.BlankCosmos);

    try {
      adapter.addPresetBody(BodyKind.Sun, { x: 0, y: 0, z: 0 }, { x: 0, y: 0, z: 0 });
      const auto = adapter.computeAutoOrbit(BodyKind.Earth, { x: 1.0, y: 0, z: 0 }, false);
      expect(auto).not.toBeNull();
      expect(auto?.parentId).toBe(1);
      expect(auto?.velocity.y ?? 0).toBeGreaterThan(0.01);

      const preview = adapter.predictPlacement(
        BodyKind.Earth,
        { x: 1.0, y: 0, z: 0 },
        auto?.velocity ?? { x: 0, y: 0, z: 0 },
        48,
        true,
      );
      expect(preview.classification).toBe(OrbitClassification.StableCircular);
      expect(preview.comovingPoints.length).toBe(48 * 3);
      expect(preview.elements?.eccentricity ?? 1).toBeLessThan(1e-3);
    } finally {
      adapter.dispose();
    }
  });

  it('emits Roche disruption event and spawns debris ring particles', () => {
    const bytes = readFileSync(WASM_PATH);
    const adapter = WasmSimulationAdapter.createFromBytes(bytes, ScenarioKind.RocheTidalShredding);

    try {
      adapter.setCollisionsEnabled(false);
      let disrupted = false;
      for (let i = 0; i < 40; i += 1) {
        adapter.step(0.005);
        const events = adapter.drainEvents();
        if (events.some((ev) => ev.kind === SimEventKind.RocheDisruption)) {
          disrupted = true;
          break;
        }
      }
      expect(disrupted).toBe(true);
      expect(adapter.particleCount()).toBeGreaterThan(0);
    } finally {
      adapter.dispose();
    }
  });

  it('repositions an existing body and updates its circular auto-orbit velocity', () => {
    const bytes = readFileSync(WASM_PATH);
    const adapter = WasmSimulationAdapter.createFromBytes(bytes, ScenarioKind.BlankCosmos);

    try {
      adapter.addPresetBody(BodyKind.Sun, { x: 0, y: 0, z: 0 }, { x: 0, y: 0, z: 0 });
      const earthId = adapter.addBodyAutoOrbit(
        BodyKind.Earth,
        { x: 1.0, y: 0, z: 0 },
        false,
        false,
      );
      expect(adapter.repositionBody(earthId, { x: 2.0, y: 0, z: 0 }, true, false)).toBe(true);

      adapter.syncRenderBuffers({ x: 0, y: 0, z: 0 });
      const buf = adapter.getBodyBufferView();
      expect(buf[BODY_BUFFER_STRIDE]).toBeCloseTo(2.0, 4);
      expect(buf[BODY_BUFFER_STRIDE + 5] ?? 0).toBeGreaterThan(0.01);
    } finally {
      adapter.dispose();
    }
  });

  it('getBodyPosition returns exact f64 floating origin with zero f32 shake on Uranus and Neptune', () => {
    const bytes = readFileSync(WASM_PATH);
    const adapter = WasmSimulationAdapter.createFromBytes(bytes, ScenarioKind.OurSolarSystem);

    try {
      expect(adapter.getBodyPosition(999_999)).toBeNull();

      for (let frame = 0; frame < 10; frame += 1) {
        adapter.step(0.5);
        for (const targetId of [9, 10]) {
          const origin = adapter.getBodyPosition(targetId);
          expect(origin).not.toBeNull();
          if (origin === null) {
            throw new Error(`Expected exact f64 position for body ${targetId}`);
          }
          adapter.syncRenderBuffers(origin);
          const ids = adapter.getBodyIdsView();
          const buf = adapter.getBodyBufferView();
          const idx = ids.indexOf(targetId);
          expect(idx).toBeGreaterThanOrEqual(0);
          const base = idx * BODY_BUFFER_STRIDE;
          const distFromOrigin = Math.hypot(buf[base] ?? 1, buf[base + 1] ?? 1, buf[base + 2] ?? 1);
          expect(distFromOrigin).toBe(0);
        }
      }
    } finally {
      adapter.dispose();
    }
  });
});
