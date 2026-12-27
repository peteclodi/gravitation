import { GraphicsBackend, QualityOverride, QualityTier } from '../domain/enums.js';
import { GpuProfile, HardwareProbeInput, TierBudget } from '../domain/types.js';

/**
 * Memory- and fill-rate-calibrated budgets explicitly tuned for:
 * - Tier 3 (Ultra): GTX 1060 (3 GB VRAM) / modern discrete GPUs / M-series iPad Pro
 * - Tier 2 (High): GTX 650 Ti Boost (2 GB VRAM, WebGL2 ANGLE DX11) / Intel Iris Xe
 * - Tier 1 (Balanced): Amazon Fire HD 10 (ARM Mali, WebGL2 OpenGL ES 3) / older Chromebooks
 */
export const TIER_BUDGETS: Readonly<Record<QualityTier, TierBudget>> = {
  [QualityTier.Balanced]: {
    tier: QualityTier.Balanced,
    label: 'Balanced',
    spacetimeSegments: 64,
    maxDpr: 1.25,
    maxParticles: 2_000,
    starfieldCount: 2_200,
    vramBudgetMb: 200,
    enableLensing: true,
    enableBloom: false,
    enableGwRipples: true,
  },
  [QualityTier.High]: {
    tier: QualityTier.High,
    label: 'High',
    spacetimeSegments: 96,
    maxDpr: 1.5,
    maxParticles: 8_000,
    starfieldCount: 4_500,
    vramBudgetMb: 350,
    enableLensing: true,
    enableBloom: false,
    enableGwRipples: true,
  },
  [QualityTier.Ultra]: {
    tier: QualityTier.Ultra,
    label: 'Ultra',
    spacetimeSegments: 160,
    maxDpr: 2.0,
    maxParticles: 35_000,
    starfieldCount: 9_000,
    vramBudgetMb: 500,
    enableLensing: true,
    enableBloom: true,
    enableGwRipples: true,
  },
};

const SOFTWARE_PATTERNS = [
  'swiftshader',
  'llvmpipe',
  'softpipe',
  'software',
  'microsoft basic render',
  'warp',
];

const LEGACY_DESKTOP_PATTERNS = [
  'gtx 6',
  'gtx 7',
  'gt 6',
  'gt 7',
  'geforce 6',
  'geforce 7',
  'kepler',
  'hd graphics 4',
  'hd graphics 5',
  'hd graphics 6',
  'radeon hd',
];

const MOBILE_LOW_PATTERNS = ['mali-g52', 'mali-g5', 'mali-t', 'mali-4', 'powervr', 'adreno 5'];

const DISCRETE_ULTRA_PATTERNS = [
  'gtx 10',
  'gtx 16',
  'rtx',
  'radeon rx',
  'rx 5',
  'rx 6',
  'rx 7',
  'rx 8',
  'arc a',
  'arc b',
  'apple m',
];

function matchesAny(haystack: string, patterns: readonly string[]): boolean {
  const lower = haystack.toLowerCase();
  return patterns.some((pattern) => lower.includes(pattern));
}

function overrideToTier(override: QualityOverride): QualityTier | null {
  switch (override) {
    case QualityOverride.Balanced:
      return QualityTier.Balanced;
    case QualityOverride.High:
      return QualityTier.High;
    case QualityOverride.Ultra:
      return QualityTier.Ultra;
    case QualityOverride.Auto:
      return null;
  }
}

/**
 * Pure, unit-testable classifier turning raw GPU probe data into an optimal backend and tier.
 */
export function classifyHardwareProfile(
  input: HardwareProbeInput,
  override: QualityOverride = QualityOverride.Auto,
): GpuProfile {
  const combinedName = input.webGpuAdapterName || input.webGl2Renderer || 'Unknown GPU';
  const isSoftware =
    input.webGpuIsFallbackAdapter ||
    matchesAny(input.webGpuAdapterName, SOFTWARE_PATTERNS) ||
    matchesAny(input.webGl2Renderer, SOFTWARE_PATTERNS);

  let backend = input.hasWebGpu && !isSoftware ? GraphicsBackend.WebGPU : GraphicsBackend.WebGL2;
  let tier: QualityTier;
  let reason: string;

  if (isSoftware) {
    backend = GraphicsBackend.WebGL2;
    tier = QualityTier.Balanced;
    reason = 'Software rasterizer detected; forced WebGL2 Balanced tier.';
  } else if (matchesAny(combinedName, MOBILE_LOW_PATTERNS)) {
    backend = GraphicsBackend.WebGL2;
    tier = QualityTier.Balanced;
    reason = 'Mobile GPU detected; selected WebGL2 Balanced tier for 60 FPS headroom.';
  } else if (matchesAny(combinedName, LEGACY_DESKTOP_PATTERNS)) {
    backend = GraphicsBackend.WebGL2;
    tier = QualityTier.High;
    reason = 'Legacy DX11/Kepler-class GPU detected; selected first-class WebGL2 High tier.';
  } else if (
    backend === GraphicsBackend.WebGPU &&
    matchesAny(combinedName, DISCRETE_ULTRA_PATTERNS)
  ) {
    tier = QualityTier.Ultra;
    reason = 'Modern discrete/Apple GPU with WebGPU detected; enabled Ultra tier.';
  } else if (backend === GraphicsBackend.WebGPU) {
    const lowMem = input.deviceMemoryGb !== null && input.deviceMemoryGb <= 4;
    tier = lowMem ? QualityTier.High : QualityTier.Ultra;
    reason = lowMem
      ? 'WebGPU available with <= 4 GB RAM hint; selected High tier.'
      : 'WebGPU available; selected Ultra tier.';
  } else if (input.hasWebGl2) {
    const lowMem = input.deviceMemoryGb !== null && input.deviceMemoryGb <= 3;
    const lowCores = input.hardwareConcurrency !== null && input.hardwareConcurrency <= 4;
    if (lowMem || lowCores) {
      tier = QualityTier.Balanced;
      reason = 'Constrained WebGL2 device detected; selected Balanced tier.';
    } else {
      tier = QualityTier.High;
      reason = 'Hardware WebGL2 available; selected High tier.';
    }
  } else {
    tier = QualityTier.Balanced;
    reason = 'WebGL2 probe unavailable; defaulting to Balanced fallback profile.';
  }

  const forcedTier = overrideToTier(override);
  if (forcedTier !== null) {
    tier = forcedTier;
    reason = `Manual quality override: ${TIER_BUDGETS[forcedTier].label}.`;
  }

  return {
    backend,
    tier,
    adapterName: combinedName,
    isSoftwareRenderer: isSoftware,
    budget: TIER_BUDGETS[tier],
    reason,
  };
}

interface WebGpuAdapterInfoLike {
  readonly vendor?: string;
  readonly architecture?: string;
  readonly device?: string;
  readonly description?: string;
}

interface WebGpuAdapterLike {
  readonly isFallbackAdapter?: boolean;
  readonly info?: WebGpuAdapterInfoLike;
}

interface NavigatorGpuLike {
  requestAdapter(options?: { powerPreference?: string }): Promise<WebGpuAdapterLike | null>;
}

interface NavigatorProbeExtensions {
  readonly gpu?: NavigatorGpuLike;
  readonly deviceMemory?: number;
}

function readWebGl2RendererString(): { hasWebGl2: boolean; renderer: string } {
  if (typeof document === 'undefined') {
    return { hasWebGl2: false, renderer: '' };
  }
  const canvas = document.createElement('canvas');
  const gl = canvas.getContext('webgl2', {
    antialias: false,
    failIfMajorPerformanceCaveat: false,
  });
  if (gl === null) {
    return { hasWebGl2: false, renderer: '' };
  }

  let renderer = String(gl.getParameter(gl.RENDERER) ?? '');
  const debugExt = gl.getExtension('WEBGL_debug_renderer_info');
  if (debugExt !== null) {
    const unmasked: unknown = gl.getParameter(debugExt.UNMASKED_RENDERER_WEBGL);
    if (typeof unmasked === 'string' && unmasked.length > 0) {
      renderer = unmasked;
    }
  }

  // Immediately release disposable probe context so we do not hold extra GPU resources.
  const loseCtx = gl.getExtension('WEBGL_lose_context');
  if (loseCtx !== null) {
    loseCtx.loseContext();
  }

  return { hasWebGl2: true, renderer };
}

/**
 * Probe the host GPU capabilities without touching the main rendering `<canvas>`.
 */
export async function probeHostGpu(
  override: QualityOverride = QualityOverride.Auto,
): Promise<GpuProfile> {
  const nav =
    typeof navigator !== 'undefined' ? (navigator as Navigator & NavigatorProbeExtensions) : null;
  let hasWebGpu = false;
  let webGpuAdapterName = '';
  let webGpuIsFallbackAdapter = false;

  if (nav?.gpu !== undefined) {
    try {
      const adapter = (await nav.gpu.requestAdapter({
        powerPreference: 'high-performance',
      })) as WebGpuAdapterLike | null;
      if (adapter !== null) {
        hasWebGpu = true;
        webGpuIsFallbackAdapter = adapter.isFallbackAdapter === true;
        const info = adapter.info;
        if (info !== undefined) {
          webGpuAdapterName = [info.vendor, info.architecture, info.description || info.device]
            .filter((part): part is string => typeof part === 'string' && part.length > 0)
            .join(' ');
        }
      }
    } catch (err: unknown) {
      console.debug('[GpuProfiler] WebGPU adapter probe failed; falling back to WebGL2.', err);
      hasWebGpu = false;
    }
  }

  const glProbe = readWebGl2RendererString();
  const input: HardwareProbeInput = {
    hasWebGpu,
    webGpuAdapterName,
    webGpuIsFallbackAdapter,
    hasWebGl2: glProbe.hasWebGl2,
    webGl2Renderer: glProbe.renderer,
    deviceMemoryGb: typeof nav?.deviceMemory === 'number' ? nav.deviceMemory : null,
    hardwareConcurrency:
      typeof nav?.hardwareConcurrency === 'number' ? nav.hardwareConcurrency : null,
  };

  return classifyHardwareProfile(input, override);
}
