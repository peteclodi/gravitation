import {
  ClampToEdgeWrapping,
  RepeatWrapping,
  SRGBColorSpace,
  TextureLoader,
  type Texture,
} from 'three/webgpu';
import { QualityTier } from '../domain/enums.js';

export interface PlanetTextureSet {
  readonly earth?: Texture;
  readonly earthClouds?: Texture;
  readonly jupiter?: Texture;
  readonly saturn?: Texture;
  readonly moon?: Texture;
  readonly mercury?: Texture;
  readonly venus?: Texture;
  readonly mars?: Texture;
  readonly uranus?: Texture;
  readonly neptune?: Texture;
  readonly sun?: Texture;
}

const TEXTURE_FILES: Readonly<Record<keyof PlanetTextureSet, string>> = {
  earth: 'textures/earth.jpg',
  earthClouds: 'textures/earth_clouds.jpg',
  jupiter: 'textures/jupiter.jpg',
  saturn: 'textures/saturn.jpg',
  moon: 'textures/moon.jpg',
  mercury: 'textures/mercury.jpg',
  venus: 'textures/venus.jpg',
  mars: 'textures/mars.jpg',
  uranus: 'textures/uranus.jpg',
  neptune: 'textures/neptune.jpg',
  sun: 'textures/sun.jpg',
};

function configureTexture(tex: Texture, anisotropy: number): Texture {
  tex.colorSpace = SRGBColorSpace;
  tex.wrapS = RepeatWrapping;
  tex.wrapT = ClampToEdgeWrapping;
  tex.anisotropy = anisotropy;
  // Do NOT set tex.needsUpdate = true here: TextureLoader returns a Texture with
  // image === null and version === 0 while the fetch is in flight, and sets
  // texture.needsUpdate = true in its onLoad callback once texture.image is populated.
  // Bumping version while image is null crashes WebGPURenderer's Textures.updateTexture().
  return tex;
}

/**
 * Load NASA/ESA-derived equirectangular planetary maps in browser runtimes.
 * Returns an empty set safely in headless Node tests (procedural TSL fallback remains active).
 */
export function loadPlanetTextureSet(baseUrl: string, tier: QualityTier): PlanetTextureSet {
  if (typeof Image === 'undefined') {
    return {};
  }
  const loader = new TextureLoader();
  const anisotropy = tier === QualityTier.Balanced ? 1 : 4;
  const load = (relativePath: string): Texture => {
    const resolved = new URL(relativePath, baseUrl).toString();
    return configureTexture(loader.load(resolved), anisotropy);
  };

  return {
    earth: load(TEXTURE_FILES.earth),
    earthClouds: load(TEXTURE_FILES.earthClouds),
    jupiter: load(TEXTURE_FILES.jupiter),
    saturn: load(TEXTURE_FILES.saturn),
    moon: load(TEXTURE_FILES.moon),
    mercury: load(TEXTURE_FILES.mercury),
    venus: load(TEXTURE_FILES.venus),
    mars: load(TEXTURE_FILES.mars),
    uranus: load(TEXTURE_FILES.uranus),
    neptune: load(TEXTURE_FILES.neptune),
    sun: load(TEXTURE_FILES.sun),
  };
}

export function disposePlanetTextureSet(set: PlanetTextureSet): void {
  const entries = Object.values(set) as Array<Texture | undefined>;
  for (const tex of entries) {
    tex?.dispose();
  }
}
