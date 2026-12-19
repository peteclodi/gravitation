import { describe, expect, it } from 'vitest';
import { GraphicsBackend, QualityOverride, QualityTier } from '../domain/enums.js';
import { classifyHardwareProfile } from './gpu-profiler.js';

describe('classifyHardwareProfile', () => {
  it('routes GTX 1060 3GB with WebGPU to Ultra within 500 MB VRAM budget', () => {
    const profile = classifyHardwareProfile({
      hasWebGpu: true,
      webGpuAdapterName: 'nvidia pascal NVIDIA GeForce GTX 1060 3GB',
      webGpuIsFallbackAdapter: false,
      hasWebGl2: true,
      webGl2Renderer: 'ANGLE (NVIDIA, NVIDIA GeForce GTX 1060 3GB Direct3D11)',
      deviceMemoryGb: 16,
      hardwareConcurrency: 8,
    });
    expect(profile.backend).toBe(GraphicsBackend.WebGPU);
    expect(profile.tier).toBe(QualityTier.Ultra);
    expect(profile.budget.vramBudgetMb).toBeLessThanOrEqual(500);
    expect(profile.budget.maxParticles).toBeGreaterThanOrEqual(30_000);
  });

  it('routes GTX 650 Ti Boost (2 GB) to first-class WebGL2 High within 350 MB VRAM budget', () => {
    const profile = classifyHardwareProfile({
      hasWebGpu: false,
      webGpuAdapterName: '',
      webGpuIsFallbackAdapter: false,
      hasWebGl2: true,
      webGl2Renderer: 'ANGLE (NVIDIA, NVIDIA GeForce GTX 650 Ti BOOST Direct3D11 vs_5_0 ps_5_0)',
      deviceMemoryGb: 8,
      hardwareConcurrency: 4,
    });
    expect(profile.backend).toBe(GraphicsBackend.WebGL2);
    expect(profile.tier).toBe(QualityTier.High);
    expect(profile.budget.vramBudgetMb).toBeLessThanOrEqual(350);
  });

  it('routes Amazon Fire HD 10 (ARM Mali) to WebGL2 Balanced within 200 MB budget', () => {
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
    expect(profile.budget.vramBudgetMb).toBeLessThanOrEqual(200);
  });

  it('routes Apple M-series iPad Pro with WebGPU to Ultra', () => {
    const profile = classifyHardwareProfile({
      hasWebGpu: true,
      webGpuAdapterName: 'apple metal Apple M2',
      webGpuIsFallbackAdapter: false,
      hasWebGl2: true,
      webGl2Renderer: 'Apple GPU',
      deviceMemoryGb: null,
      hardwareConcurrency: 8,
    });
    expect(profile.backend).toBe(GraphicsBackend.WebGPU);
    expect(profile.tier).toBe(QualityTier.Ultra);
  });

  it('rejects SwiftShader software rasterizer even when WebGPU reports true', () => {
    const profile = classifyHardwareProfile({
      hasWebGpu: true,
      webGpuAdapterName: 'Google SwiftShader Subzero',
      webGpuIsFallbackAdapter: true,
      hasWebGl2: true,
      webGl2Renderer: 'ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device))',
      deviceMemoryGb: 16,
      hardwareConcurrency: 8,
    });
    expect(profile.isSoftwareRenderer).toBe(true);
    expect(profile.backend).toBe(GraphicsBackend.WebGL2);
    expect(profile.tier).toBe(QualityTier.Balanced);
  });

  it('respects explicit manual quality overrides', () => {
    const profile = classifyHardwareProfile(
      {
        hasWebGpu: false,
        webGpuAdapterName: '',
        webGpuIsFallbackAdapter: false,
        hasWebGl2: true,
        webGl2Renderer: 'Mali-G52',
        deviceMemoryGb: 3,
        hardwareConcurrency: 4,
      },
      QualityOverride.High,
    );
    expect(profile.tier).toBe(QualityTier.High);
    expect(profile.backend).toBe(GraphicsBackend.WebGL2);
  });
});
