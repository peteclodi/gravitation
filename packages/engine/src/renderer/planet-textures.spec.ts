import { ClampToEdgeWrapping, RepeatWrapping, SRGBColorSpace } from 'three/webgpu';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { QualityTier } from '../domain/enums.js';
import { disposePlanetTextureSet, loadPlanetTextureSet } from './planet-textures.js';

class MockImage {
  public src = '';
  public crossOrigin: string | null = null;
  public addEventListener = vi.fn();
  public removeEventListener = vi.fn();
}

describe('loadPlanetTextureSet', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('keeps texture version at 0 until ImageLoader onLoad populates image', () => {
    vi.stubGlobal('Image', MockImage);
    vi.stubGlobal('document', {
      createElementNS: () => new MockImage(),
    });

    const set = loadPlanetTextureSet('https://gravitation-8f550.web.app/', QualityTier.High);
    try {
      const keys = ['earth', 'earthClouds', 'jupiter', 'saturn', 'moon', 'mercury', 'sun'] as const;
      for (const key of keys) {
        const tex = set[key];
        expect(tex, `${key} texture should be created`).toBeDefined();
        if (tex !== undefined) {
          // Must remain 0 while image is still null so WebGPURenderer does not crash
          // reading `null.complete` inside Textures.updateTexture().
          expect(tex.version).toBe(0);
          expect(tex.colorSpace).toBe(SRGBColorSpace);
          expect(tex.wrapS).toBe(RepeatWrapping);
          expect(tex.wrapT).toBe(ClampToEdgeWrapping);
        }
      }
    } finally {
      disposePlanetTextureSet(set);
    }
  });
});
