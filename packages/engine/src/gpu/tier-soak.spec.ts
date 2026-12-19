import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { performance } from 'node:perf_hooks';
import { describe, expect, it } from 'vitest';
import { WasmSimulationAdapter } from '../adapters/wasm-simulation-adapter.js';
import { GraphicsBackend, QualityTier, ScenarioKind } from '../domain/enums.js';
import { fillRingParticleChunk } from '../renderer/gpu-particle-compute.js';
import { FrameGovernor } from './frame-governor.js';
import { classifyHardwareProfile } from './gpu-profiler.js';

const WASM_PATH = resolve(
  import.meta.dirname,
  '../../../../crates/gravitation-wasm/pkg/gravitation_wasm_bg.wasm',
);

function loadWasmBytes(): BufferSource {
  return readFileSync(WASM_PATH);
}

describe('Cross-tier performance soak suite', () => {
  it('Tier 1 — Balanced (Fire HD 10 ARM Mali): holds particle cap, energy conservation, and frame budget', () => {
    const profile = classifyHardwareProfile({
      hasWebGpu: false,
      webGpuAdapterName: '',
      webGpuIsFallbackAdapter: false,
      hasWebGl2: true,
      webGl2Renderer: 'Mali-G52 MC2',
      deviceMemoryGb: 3,
      hardwareConcurrency: 8,
    });

    expect(profile.backend).toBe(GraphicsBackend.WebGL2);
    expect(profile.tier).toBe(QualityTier.Balanced);
    expect(profile.budget.maxParticles).toBe(2_000);
    expect(profile.budget.spacetimeSegments).toBe(64);
    expect(profile.budget.vramBudgetMb).toBe(200);

    const adapter = WasmSimulationAdapter.createFromBytes(
      loadWasmBytes(),
      ScenarioKind.OurSolarSystem,
    );
    try {
      adapter.setMaxParticles(profile.budget.maxParticles);
      const t0 = performance.now();
      for (let i = 0; i < 90; i += 1) {
        adapter.step(0.5);
        adapter.syncRenderBuffers({ x: 0, y: 0, z: 0 });
        const grid = adapter.updateSpacetimeGrid(
          { x: 0, y: 0, z: 0 },
          18.0,
          profile.budget.spacetimeSegments,
          1.0,
        );
        expect(grid.length).toBe(65 * 65);
        expect(Number.isFinite(grid[0] ?? Number.NaN)).toBe(true);
        expect(adapter.particleCount()).toBeLessThanOrEqual(profile.budget.maxParticles);
      }
      const solarMsPerFrame = (performance.now() - t0) / 90;
      expect(adapter.getDiagnostics().relativeEnergyDrift).toBeLessThan(1e-9);
      expect(solarMsPerFrame).toBeLessThan(12);

      adapter.loadScenario(ScenarioKind.RocheTidalShredding);
      adapter.setCollisionsEnabled(false);
      for (let i = 0; i < 40; i += 1) {
        adapter.step(0.005);
        adapter.syncRenderBuffers({ x: 0, y: 0, z: 0 });
        expect(adapter.particleCount()).toBeLessThanOrEqual(profile.budget.maxParticles);
      }
      const bodies = adapter.getBodyBufferView();
      for (const v of bodies) {
        expect(Number.isFinite(v)).toBe(true);
      }
    } finally {
      adapter.dispose();
    }
  });

  it('Tier 2 — High (GTX 650 Ti Boost 2 GB WebGL2): emits finite GW ripples within budget and governs DPR', () => {
    const profile = classifyHardwareProfile({
      hasWebGpu: false,
      webGpuAdapterName: '',
      webGpuIsFallbackAdapter: false,
      hasWebGl2: true,
      webGl2Renderer: 'ANGLE (NVIDIA, NVIDIA GeForce GTX 650 Ti BOOST Direct3D11 vs_5_0 ps_5_0)',
      deviceMemoryGb: 8,
      hardwareConcurrency: 8,
    });

    expect(profile.backend).toBe(GraphicsBackend.WebGL2);
    expect(profile.tier).toBe(QualityTier.High);
    expect(profile.budget.maxParticles).toBe(8_000);
    expect(profile.budget.spacetimeSegments).toBe(96);
    expect(profile.budget.vramBudgetMb).toBe(350);

    const adapter = WasmSimulationAdapter.createFromBytes(
      loadWasmBytes(),
      ScenarioKind.BinaryPulsarInspiral,
    );
    const governor = new FrameGovernor(profile.budget.maxDpr);
    try {
      adapter.setMaxParticles(profile.budget.maxParticles);
      adapter.setSpeedOfLightScale(0.1);
      const t0 = performance.now();
      let maxRipple = 0;
      for (let i = 0; i < 90; i += 1) {
        adapter.step(0.0005);
        adapter.syncRenderBuffers({ x: 0, y: 0, z: 0 });
        const grid = adapter.updateSpacetimeGrid(
          { x: 0, y: 0, z: 0 },
          0.006,
          profile.budget.spacetimeSegments,
          1.5,
        );
        expect(grid.length).toBe(97 * 97);
        const ripples = adapter.getSpacetimeRippleView();
        for (let k = 0; k < ripples.length; k += 16) {
          const r = ripples[k] ?? 0;
          expect(Number.isFinite(r)).toBe(true);
          maxRipple = Math.max(maxRipple, Math.abs(r));
        }
      }
      const msPerFrame = (performance.now() - t0) / 90;
      expect(maxRipple).toBeGreaterThan(1e-4);
      expect(msPerFrame).toBeLessThan(14);

      for (let i = 0; i < 30; i += 1) {
        governor.recordFrame(15.5);
      }
      expect(governor.currentDpr).toBe(1.5);

      let steppedDown = false;
      for (let i = 0; i < 60; i += 1) {
        if (governor.recordFrame(24.0)) {
          steppedDown = true;
        }
      }
      expect(steppedDown).toBe(true);
      expect(governor.currentDpr).toBeLessThan(1.5);
    } finally {
      adapter.dispose();
    }
  });

  it('Tier 3 — Ultra (GTX 1060 3 GB WebGPU): handles 160x160 spacetime mesh and 35k GPU particle buffers', () => {
    const profile = classifyHardwareProfile({
      hasWebGpu: true,
      webGpuAdapterName: 'NVIDIA GeForce GTX 1060 3GB',
      webGpuIsFallbackAdapter: false,
      hasWebGl2: true,
      webGl2Renderer: 'ANGLE (NVIDIA GeForce GTX 1060)',
      deviceMemoryGb: 8,
      hardwareConcurrency: 8,
    });

    expect(profile.backend).toBe(GraphicsBackend.WebGPU);
    expect(profile.tier).toBe(QualityTier.Ultra);
    expect(profile.budget.maxParticles).toBe(35_000);
    expect(profile.budget.spacetimeSegments).toBe(160);
    expect(profile.budget.vramBudgetMb).toBe(500);

    const adapter = WasmSimulationAdapter.createFromBytes(
      loadWasmBytes(),
      ScenarioKind.EinsteinsRelativityLab,
    );
    try {
      const t0 = performance.now();
      for (let i = 0; i < 45; i += 1) {
        adapter.step(0.01);
        adapter.syncRenderBuffers({ x: 0, y: 0, z: 0 });
        const grid = adapter.updateSpacetimeGrid(
          { x: 0, y: 0, z: 0 },
          0.25,
          profile.budget.spacetimeSegments,
          1.0,
        );
        expect(grid.length).toBe(161 * 161);
        expect(Number.isFinite(grid[0] ?? Number.NaN)).toBe(true);
      }
      const msPerFrame = (performance.now() - t0) / 45;
      expect(msPerFrame).toBeLessThan(18);

      const posTemp = new Float32Array(profile.budget.maxParticles * 4);
      const velActive = new Float32Array(profile.budget.maxParticles * 4);
      const cursor = fillRingParticleChunk(
        posTemp,
        velActive,
        0,
        profile.budget.maxParticles,
        { x: 0, y: 0, z: 0 },
        { x: 0, y: 0, z: 0 },
        1.0,
        0.02,
        0.1,
        profile.budget.maxParticles,
        0.2,
        0x2026_1219,
      );
      expect(cursor).toBe(0);
      for (let i = 0; i < posTemp.length; i += 256) {
        expect(Number.isFinite(posTemp[i] ?? Number.NaN)).toBe(true);
        expect(Number.isFinite(velActive[i] ?? Number.NaN)).toBe(true);
      }
    } finally {
      adapter.dispose();
    }
  });
});
