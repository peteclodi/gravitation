import {
  abs,
  add,
  atan,
  attribute,
  clamp,
  cos,
  div,
  dot,
  exp,
  float,
  length,
  max,
  mix,
  mul,
  normalView,
  positionLocal,
  positionViewDirection,
  pow,
  sin,
  smoothstep,
  sub,
  texture,
  uniform,
  uv,
  vec2,
  vec3,
} from 'three/tsl';
import {
  AdditiveBlending,
  BackSide,
  BufferAttribute,
  BufferGeometry,
  Color,
  DoubleSide,
  MeshBasicNodeMaterial,
  MeshStandardNodeMaterial,
  NormalBlending,
  Points,
  PointsMaterial,
  type Material,
} from 'three/webgpu';
import { BodyKind } from '../domain/enums.js';
import type { PlanetTextureSet } from './planet-textures.js';

export type FloatUniformNode = ReturnType<typeof uniform<'float'>>;

export function createFloatUniform(initial: number): FloatUniformNode {
  return uniform(initial, 'float');
}

const _ZERO_VEC3 = vec3(0, 0, 0);
type RgbNode = typeof _ZERO_VEC3;

function rgb(hex: string): RgbNode {
  const c = new Color(hex);
  return vec3(c.r, c.g, c.b);
}

/**
 * Create a unified TSL node material for any celestial body.
 * Automatically compiles to both WGSL (WebGPU) and GLSL ES 3.00 (WebGL2).
 */
export function createBodyMaterial(
  kind: BodyKind,
  timeUniform: FloatUniformNode,
  tempUniform: FloatUniformNode,
  properTimeRateUniform?: FloatUniformNode,
  textures?: PlanetTextureSet,
): Material {
  const nDotV = clamp(abs(dot(normalView, positionViewDirection)), float(0.0), float(1.0));
  const fresnel = pow(sub(float(1.0), nDotV), float(2.6));
  const p = positionLocal;

  switch (kind) {
    case BodyKind.BlueGiant:
    case BodyKind.Sun:
    case BodyKind.RedDwarf:
    case BodyKind.WhiteDwarf: {
      const mat = new MeshBasicNodeMaterial();
      const baseColor =
        kind === BodyKind.BlueGiant
          ? rgb('#6ebaff')
          : kind === BodyKind.Sun
            ? rgb('#ff9f26')
            : kind === BodyKind.RedDwarf
              ? rgb('#d6381f')
              : rgb('#dcedff');
      const hotColor =
        kind === BodyKind.BlueGiant
          ? rgb('#ffffff')
          : kind === BodyKind.Sun
            ? rgb('#fff6d1')
            : kind === BodyKind.RedDwarf
              ? rgb('#ff9d5c')
              : rgb('#ffffff');
      const spotColor =
        kind === BodyKind.BlueGiant
          ? rgb('#2b6ed9')
          : kind === BodyKind.Sun
            ? rgb('#b5420b')
            : kind === BodyKind.RedDwarf
              ? rgb('#6e1008')
              : rgb('#a2ccff');
      const rimColor =
        kind === BodyKind.BlueGiant
          ? rgb('#42a0ff')
          : kind === BodyKind.Sun
            ? rgb('#ff6600')
            : kind === BodyKind.RedDwarf
              ? rgb('#ff4124')
              : rgb('#80d4ff');

      const speed = kind === BodyKind.WhiteDwarf ? float(0.85) : float(0.28);
      const t = mul(timeUniform, speed);

      if (kind === BodyKind.Sun) {
        // Physically calibrated 5,778 K G2V solar photosphere:
        // Fine convective granulation + subtle SDO filament texture + rare tiny sunspots
        // + authentic Eddington center-to-limb darkening (warm white-gold core -> amber -> fiery limb).
        const f1 = sin(add(mul(p.x, float(22.0)), add(mul(p.y, float(13.0)), t)));
        const f2 = cos(add(mul(p.y, float(29.0)), add(mul(p.z, float(19.0)), mul(t, float(-0.7)))));
        const f3 = sin(
          add(mul(p.z, float(37.0)), add(mul(p.x, float(-23.0)), mul(t, float(0.55)))),
        );
        const f4 = cos(add(mul(add(p.x, p.y), float(49.0)), mul(t, float(-0.9))));
        const f5 = sin(add(mul(sub(p.z, p.x), float(54.0)), mul(t, float(0.6))));
        const grain = clamp(
          add(
            float(0.5),
            mul(add(add(f1, f2), add(f3, mul(add(f4, f5), float(0.6)))), float(0.085)),
          ),
          float(0.0),
          float(1.0),
        );

        // Rare localized magnetic sunspot groups (< 2% disk area) instead of broad dark blotches.
        const spotField = add(
          mul(sin(add(mul(p.x, float(5.8)), float(1.1))), cos(mul(p.y, float(6.3)))),
          mul(sin(add(mul(p.z, float(7.1)), float(-0.8))), float(0.6)),
        );
        const spotMask = smoothstep(float(1.42), float(1.56), spotField);

        const texFactor =
          textures?.sun !== undefined
            ? add(
                float(0.84),
                mul(
                  dot(
                    texture(
                      textures.sun,
                      vec2(add(uv().x, mul(timeUniform, float(0.0018))), uv().y),
                    ).rgb,
                    vec3(0.299, 0.587, 0.114),
                  ),
                  float(0.28),
                ),
              )
            : float(1.0);

        // Authentic Eddington center-to-limb darkening.
        const mu = pow(max(nDotV, float(0.02)), float(0.55));
        const limb = add(float(0.46), mul(mu, float(0.54)));
        const innerDisk = mix(
          rgb('#e6520a'),
          rgb('#ffae24'),
          smoothstep(float(0.08), float(0.46), mu),
        );
        const photosphereColor = mix(
          innerDisk,
          mix(rgb('#ffeaa6'), rgb('#fffbe6'), smoothstep(float(0.62), float(0.95), grain)),
          smoothstep(float(0.36), float(0.82), mu),
        );
        const granulated = mul(
          photosphereColor,
          mul(add(float(0.88), mul(grain, float(0.24))), texFactor),
        );
        const withSpots = mix(granulated, rgb('#4a1404'), mul(spotMask, float(0.78)));
        mat.colorNode = add(mul(withSpots, limb), mul(rgb('#ff7b1c'), mul(fresnel, float(0.72))));
        return mat;
      }

      // Multi-octave convective granulation cells + cooler magnetic starspots for other stars.
      const g1 = sin(add(mul(p.x, float(8.5)), t));
      const g2 = cos(add(mul(p.y, float(10.5)), mul(t, float(-0.65))));
      const g3 = sin(add(mul(p.z, float(12.0)), mul(t, float(0.5))));
      const f1 = sin(add(mul(p.x, float(19.0)), mul(p.y, float(17.0))));
      const f2 = cos(add(mul(p.z, float(23.0)), mul(t, float(1.1))));
      const f3 = sin(add(mul(add(p.x, p.z), float(34.0)), mul(t, float(-0.85))));

      const coarse = mul(add(add(g1, g2), g3), float(0.18));
      const fine = mul(add(add(f1, f2), f3), float(0.09));
      const gran = clamp(add(float(0.52), add(coarse, fine)), float(0.0), float(1.0));
      const spotMask = smoothstep(float(0.18), float(0.38), gran);
      const limbDark = pow(max(nDotV, float(0.02)), float(0.55));
      const photosphere = mix(spotColor, mix(baseColor, hotColor, gran), spotMask);
      mat.colorNode = add(
        mul(photosphere, add(float(0.32), mul(limbDark, float(0.84)))),
        mul(rimColor, mul(fresnel, float(1.45))),
      );
      return mat;
    }

    case BodyKind.Earth: {
      const mat = new MeshStandardNodeMaterial();
      mat.roughness = 0.56;
      mat.metalness = 0.1;

      // Live radiative climate shift from Stefan-Boltzmann temperature uniform.
      const freezeFactor = sub(float(1.0), smoothstep(float(235.0), float(273.0), tempUniform));
      const boilFactor = smoothstep(float(355.0), float(430.0), tempUniform);

      // Animated molten lava fissure veins visible when Earth overheats (> 373 K).
      const crackA = abs(
        sin(
          add(
            mul(p.x, float(13.0)),
            mul(sin(add(mul(p.y, float(9.0)), mul(timeUniform, float(0.18)))), float(1.4)),
          ),
        ),
      );
      const crackB = abs(
        cos(add(mul(p.z, float(15.0)), mul(cos(mul(p.x, float(11.0))), float(1.2)))),
      );
      const lavaVein = smoothstep(float(0.08), float(0.0), mul(crackA, crackB));
      const lavaEmit = mul(
        mix(rgb('#ff550d'), rgb('#ffd066'), smoothstep(float(0.3), float(0.95), lavaVein)),
        mul(lavaVein, mul(boilFactor, float(2.1))),
      );

      if (textures?.earth !== undefined) {
        const earthRgb = texture(textures.earth, uv()).rgb;
        const oceanMask = smoothstep(
          float(0.02),
          float(0.14),
          sub(earthRgb.b, max(mul(earthRgb.r, float(1.08)), mul(earthRgb.g, float(0.92)))),
        );
        const baseClimate = mix(
          mix(earthRgb, rgb('#dceeff'), mul(freezeFactor, float(0.84))),
          rgb('#2a1410'),
          mul(boilFactor, float(0.88)),
        );
        if (textures.earthClouds !== undefined) {
          // Subtract time offset so cloud features advance toward increasing u (west -> east).
          const cloudUv = vec2(sub(uv().x, mul(timeUniform, float(0.008))), uv().y);
          const cloudAmt = texture(textures.earthClouds, cloudUv).r;
          mat.colorNode = mix(
            baseClimate,
            rgb('#f7fbff'),
            mul(cloudAmt, mul(sub(float(1.0), boilFactor), float(0.78))),
          );
          mat.roughnessNode = clamp(
            mix(float(0.82), float(0.24), mul(oceanMask, sub(float(1.0), cloudAmt))),
            float(0.2),
            float(0.95),
          );
        } else {
          mat.colorNode = baseClimate;
          mat.roughnessNode = mix(float(0.82), float(0.24), oceanMask);
        }
        const atmoColor = mix(rgb('#4ca8ff'), rgb('#a8e8ff'), freezeFactor);
        const terminatorGlow = mul(rgb('#ff6a28'), mul(pow(fresnel, float(1.6)), float(0.26)));
        mat.emissiveNode = add(
          mul(
            add(atmoColor, terminatorGlow),
            mul(fresnel, mul(sub(float(1.0), boilFactor), float(1.18))),
          ),
          add(lavaEmit, mul(rgb('#ff4d12'), mul(boilFactor, float(0.32)))),
        );
        return mat;
      }

      // Procedural fallback when textures are unavailable (e.g., headless tests).
      const c1 = sin(add(mul(p.x, float(4.8)), float(0.5)));
      const c2 = cos(add(mul(p.y, float(3.9)), mul(p.z, float(4.7))));
      const c3 = mul(sin(add(mul(p.x, float(11.3)), mul(p.y, float(9.7)))), float(0.38));
      const c4 = mul(cos(add(mul(p.z, float(13.1)), mul(p.x, float(-8.4)))), float(0.24));
      const height = add(mul(add(c1, c2), float(0.45)), add(c3, c4));

      const coastMask = smoothstep(float(-0.04), float(0.08), height);
      const landMask = smoothstep(float(0.06), float(0.2), height);
      const aridNoise = smoothstep(float(0.15), float(0.65), sub(float(1.0), abs(p.z)));
      const desertMask = mul(aridNoise, smoothstep(float(0.18), float(0.45), abs(c3)));
      const polar = smoothstep(float(0.74), float(0.92), abs(p.z));

      const cloudT = mul(timeUniform, float(0.14));
      const cloudBase = add(
        sin(sub(mul(p.x, float(7.5)), cloudT)),
        cos(add(mul(p.y, float(8.5)), mul(p.z, float(6.2)))),
      );
      const cloudFine = mul(sin(add(mul(p.x, float(15.0)), mul(cloudT, float(-1.6)))), float(0.5));
      const clouds = smoothstep(float(0.45), float(1.15), add(cloudBase, cloudFine));

      const deepOcean = rgb('#0c2f66');
      const shelfOcean = rgb('#1d7da8');
      const oceanBase = mix(deepOcean, shelfOcean, coastMask);
      const oceanColor = mix(oceanBase, rgb('#dceeff'), freezeFactor);

      const lushLand = rgb('#266e3d');
      const desertLand = rgb('#b5945b');
      const biomeLand = mix(lushLand, desertLand, desertMask);
      const landColor = mix(
        mix(biomeLand, rgb('#eef5ff'), freezeFactor),
        rgb('#8f3415'),
        boilFactor,
      );

      const surface = mix(oceanColor, landColor, landMask);
      const withIce = mix(surface, rgb('#f0f7ff'), polar);
      const withClouds = mix(
        withIce,
        rgb('#f5f9ff'),
        mul(clouds, mul(sub(float(1.0), boilFactor), float(0.72))),
      );
      const withHeat = mix(withClouds, rgb('#2a1410'), mul(boilFactor, float(0.88)));

      mat.colorNode = withHeat;
      const procAtmo = mix(rgb('#4ca8ff'), rgb('#a8e8ff'), freezeFactor);
      mat.emissiveNode = add(
        mul(procAtmo, mul(fresnel, mul(sub(float(1.0), boilFactor), float(1.15)))),
        add(lavaEmit, mul(rgb('#ff4d12'), mul(boilFactor, float(0.32)))),
      );
      return mat;
    }

    case BodyKind.Jupiter:
    case BodyKind.Saturn: {
      const mat = new MeshStandardNodeMaterial();
      mat.roughness = kind === BodyKind.Jupiter ? 0.74 : 0.8;
      mat.metalness = 0.02;

      if (kind === BodyKind.Jupiter && textures?.jupiter !== undefined) {
        mat.colorNode = texture(textures.jupiter, uv()).rgb;
        mat.emissiveNode = mul(rgb('#c8a27a'), mul(fresnel, float(0.18)));
        return mat;
      }
      if (kind === BodyKind.Saturn && textures?.saturn !== undefined) {
        mat.colorNode = texture(textures.saturn, uv()).rgb;
        mat.emissiveNode = mul(rgb('#e6d3a3'), mul(fresnel, float(0.16)));
        return mat;
      }

      const bandFreq = kind === BodyKind.Jupiter ? float(15.5) : float(20.0);
      const eddy = mul(
        add(
          sin(add(mul(p.x, float(7.5)), mul(timeUniform, float(0.24)))),
          mul(cos(add(mul(p.y, float(13.0)), mul(p.z, float(9.0)))), float(0.45)),
        ),
        float(0.14),
      );
      const lat = add(p.z, eddy);
      const bands = add(float(0.5), mul(sin(mul(lat, bandFreq)), float(0.5)));
      const fineBands = add(float(0.5), mul(sin(mul(lat, mul(bandFreq, float(2.3)))), float(0.5)));

      if (kind === BodyKind.Jupiter) {
        const belt = mix(rgb('#b56c3b'), rgb('#e8d5bb'), bands);
        const detail = mix(belt, rgb('#7a4326'), mul(fineBands, float(0.28)));
        const sdx = sub(p.x, float(0.55));
        const sdz = mul(sub(p.z, float(-0.32)), float(2.2));
        const spotDist = pow(add(mul(sdx, sdx), mul(sdz, sdz)), float(0.5));
        const spotMask = sub(float(1.0), smoothstep(float(0.08), float(0.21), spotDist));
        mat.colorNode = mix(detail, rgb('#c94d2e'), mul(spotMask, float(0.75)));
        mat.emissiveNode = mul(rgb('#c8a27a'), mul(fresnel, float(0.18)));
      } else {
        const satBase = mix(rgb('#c9b078'), rgb('#f5e8c6'), bands);
        mat.colorNode = mix(satBase, rgb('#a88d58'), mul(fineBands, float(0.2)));
        mat.emissiveNode = mul(rgb('#e6d3a3'), mul(fresnel, float(0.16)));
      }
      return mat;
    }

    case BodyKind.Moon:
    case BodyKind.Mercury: {
      const mat = new MeshStandardNodeMaterial();
      mat.roughness = kind === BodyKind.Moon ? 0.95 : 0.94;
      mat.metalness = 0.0;
      if (kind === BodyKind.Moon && textures?.moon !== undefined) {
        mat.colorNode = texture(textures.moon, uv()).rgb;
        return mat;
      }
      if (kind === BodyKind.Mercury && textures?.mercury !== undefined) {
        mat.colorNode = texture(textures.mercury, uv()).rgb;
        return mat;
      }
      const maria = smoothstep(
        float(-0.2),
        float(0.35),
        add(sin(mul(p.x, float(4.2))), cos(mul(p.z, float(4.8)))),
      );
      const craters = clamp(
        add(
          float(0.5),
          mul(
            add(
              sin(add(mul(p.x, float(18.0)), mul(p.z, float(11.0)))),
              cos(add(mul(p.y, float(21.0)), mul(p.x, float(-13.0)))),
            ),
            float(0.25),
          ),
        ),
        float(0.0),
        float(1.0),
      );
      const dark = kind === BodyKind.Moon ? rgb('#525864') : rgb('#594f47');
      const light = kind === BodyKind.Moon ? rgb('#cdd3dc') : rgb('#baa697');
      const mid = kind === BodyKind.Moon ? rgb('#8d94a0') : rgb('#87776b');
      mat.colorNode = mix(dark, mix(mid, light, craters), maria);
      return mat;
    }

    case BodyKind.Venus: {
      const mat = new MeshStandardNodeMaterial();
      mat.roughness = 0.78;
      mat.metalness = 0.02;
      if (textures?.venus !== undefined) {
        mat.colorNode = texture(textures.venus, uv()).rgb;
      } else {
        const swirl = add(
          float(0.5),
          mul(sin(add(mul(p.z, float(8.5)), mul(p.x, float(3.2)))), float(0.28)),
        );
        mat.colorNode = mix(rgb('#c89c58'), rgb('#f2dfb6'), swirl);
      }
      mat.emissiveNode = mul(rgb('#f0cb84'), mul(fresnel, float(0.32)));
      return mat;
    }

    case BodyKind.Mars: {
      const mat = new MeshStandardNodeMaterial();
      mat.roughness = 0.9;
      mat.metalness = 0.0;
      if (textures?.mars !== undefined) {
        mat.colorNode = texture(textures.mars, uv()).rgb;
      } else {
        const dust = add(
          float(0.5),
          mul(sin(add(mul(p.x, float(5.5)), mul(p.z, float(6.2)))), float(0.3)),
        );
        mat.colorNode = mix(rgb('#8c3d23'), rgb('#d97a4e'), dust);
      }
      mat.emissiveNode = mul(rgb('#e08a5a'), mul(fresnel, float(0.18)));
      return mat;
    }

    case BodyKind.Uranus: {
      const mat = new MeshStandardNodeMaterial();
      mat.roughness = 0.72;
      mat.metalness = 0.02;
      if (textures?.uranus !== undefined) {
        mat.colorNode = texture(textures.uranus, uv()).rgb;
      } else {
        const haze = add(float(0.5), mul(sin(mul(p.z, float(5.0))), float(0.15)));
        mat.colorNode = mix(rgb('#74cfd9'), rgb('#bceef2'), haze);
      }
      mat.emissiveNode = mul(rgb('#9cecf2'), mul(fresnel, float(0.28)));
      return mat;
    }

    case BodyKind.Neptune: {
      const mat = new MeshStandardNodeMaterial();
      mat.roughness = 0.7;
      mat.metalness = 0.03;
      if (textures?.neptune !== undefined) {
        mat.colorNode = texture(textures.neptune, uv()).rgb;
      } else {
        const band = add(float(0.5), mul(sin(mul(p.z, float(10.0))), float(0.22)));
        mat.colorNode = mix(rgb('#1d44a8'), rgb('#4c85ff'), band);
      }
      mat.emissiveNode = mul(rgb('#6da2ff'), mul(fresnel, float(0.34)));
      return mat;
    }

    case BodyKind.NeutronStar:
    case BodyKind.Pulsar: {
      const mat = new MeshBasicNodeMaterial();
      const poles = pow(abs(p.z), float(4.0));
      const core = kind === BodyKind.Pulsar ? rgb('#d8faff') : rgb('#bde9ff');
      const rim = kind === BodyKind.Pulsar ? rgb('#2ee2ff') : rgb('#4cb0ff');
      mat.colorNode = add(
        add(core, mul(rgb('#ffffff'), mul(poles, float(1.4)))),
        mul(rim, mul(fresnel, float(2.4))),
      );
      return mat;
    }

    case BodyKind.Magnetar: {
      const mat = new MeshBasicNodeMaterial();
      const poles = pow(abs(p.z), float(3.2));
      const flare = pow(
        add(float(0.5), mul(sin(mul(timeUniform, float(5.0))), float(0.5))),
        float(6.0),
      );
      const bands = abs(sin(add(mul(p.x, float(9.0)), mul(p.z, float(6.0)))));
      const base = mix(
        rgb('#d946ef'),
        rgb('#f5d0fe'),
        clamp(add(poles, mul(bands, float(0.35))), float(0.0), float(1.0)),
      );
      mat.colorNode = add(
        mul(base, add(float(1.1), mul(flare, float(1.4)))),
        mul(rgb('#c026d3'), mul(fresnel, float(2.8))),
      );
      return mat;
    }

    case BodyKind.BlackHole: {
      const mat = new MeshBasicNodeMaterial();
      // Pitch-black event horizon with Doppler-brightened asymmetric 1.5 r_s photon ring.
      const ring = pow(sub(float(1.0), nDotV), float(5.5));
      const doppler = add(float(0.75), mul(p.x, float(0.45)));
      mat.colorNode = add(rgb('#000000'), mul(rgb('#ff9e44'), mul(ring, mul(doppler, float(3.4)))));
      return mat;
    }

    case BodyKind.AtomicClockProbe: {
      const mat = new MeshStandardNodeMaterial();
      const rateNode = properTimeRateUniform ?? createFloatUniform(1.0);
      const pulse = add(
        float(0.5),
        mul(sin(mul(timeUniform, mul(rateNode, float(8.0)))), float(0.5)),
      );
      const dilation = clamp(
        sub(float(1.0), smoothstep(float(0.55), float(0.995), rateNode)),
        float(0.0),
        float(1.0),
      );
      const clockColor = mix(rgb('#55ffa8'), rgb('#ff6b3d'), dilation);
      mat.colorNode = clockColor;
      mat.emissiveNode = mul(clockColor, add(float(0.45), mul(pulse, float(0.95))));
      mat.roughness = 0.25;
      mat.metalness = 0.8;
      return mat;
    }

    case BodyKind.Io: {
      const mat = new MeshStandardNodeMaterial();
      mat.roughness = 0.88;
      mat.metalness = 0.0;
      const n1 = add(
        float(0.5),
        mul(sin(add(mul(p.x, float(6.5)), mul(p.y, float(5.2)))), float(0.35)),
      );
      const n2 = add(
        float(0.5),
        mul(cos(add(mul(p.z, float(9.5)), mul(p.x, float(8.2)))), float(0.35)),
      );
      const sulfur = mix(rgb('#c7a829'), rgb('#f5e056'), n1);
      const caldera = smoothstep(float(0.74), float(0.88), mul(n1, n2));
      mat.colorNode = mix(
        mix(sulfur, rgb('#bd5c1f'), smoothstep(float(0.55), float(0.82), n2)),
        rgb('#1a120d'),
        caldera,
      );
      mat.emissiveNode = mul(rgb('#ff550d'), mul(caldera, float(0.65)));
      return mat;
    }

    case BodyKind.Europa: {
      const mat = new MeshStandardNodeMaterial();
      mat.roughness = 0.36;
      mat.metalness = 0.05;
      const lineA = abs(sin(add(mul(p.x, float(18.0)), mul(p.y, float(9.0)))));
      const lineB = abs(cos(add(mul(p.z, float(16.0)), mul(p.x, float(-11.0)))));
      const crack = clamp(
        add(smoothstep(float(0.14), float(0.0), lineA), smoothstep(float(0.12), float(0.0), lineB)),
        float(0.0),
        float(0.8),
      );
      mat.colorNode = mix(rgb('#e8e3da'), rgb('#8a5738'), mul(crack, float(0.62)));
      return mat;
    }

    case BodyKind.Ganymede: {
      const mat = new MeshStandardNodeMaterial();
      mat.roughness = 0.78;
      mat.metalness = 0.0;
      const regio = smoothstep(
        float(-0.15),
        float(0.32),
        add(sin(mul(p.x, float(5.2))), cos(mul(p.z, float(4.6)))),
      );
      const grooves = add(
        float(0.5),
        mul(sin(add(mul(p.y, float(19.0)), mul(p.x, float(7.0)))), float(0.28)),
      );
      mat.colorNode = mix(rgb('#52473d'), mix(rgb('#9e968a'), rgb('#ccc2b3'), grooves), regio);
      return mat;
    }

    case BodyKind.Callisto: {
      const mat = new MeshStandardNodeMaterial();
      mat.roughness = 0.92;
      mat.metalness = 0.0;
      const baseN = add(
        float(0.5),
        mul(sin(add(mul(p.x, float(6.0)), mul(p.z, float(5.0)))), float(0.3)),
      );
      const rays = smoothstep(
        float(0.76),
        float(0.92),
        abs(sin(add(mul(p.x, float(22.0)), mul(p.y, float(18.0))))),
      );
      mat.colorNode = mix(
        mix(rgb('#38332e'), rgb('#61574d'), baseN),
        rgb('#d1ccc2'),
        mul(rays, float(0.72)),
      );
      return mat;
    }

    case BodyKind.Titan: {
      const mat = new MeshStandardNodeMaterial();
      mat.roughness = 0.76;
      mat.metalness = 0.02;
      const haze = add(
        float(0.5),
        mul(sin(add(mul(p.z, float(8.0)), mul(p.x, float(2.5)))), float(0.22)),
      );
      mat.colorNode = mix(rgb('#c28033'), rgb('#e6ad57'), haze);
      mat.emissiveNode = mul(rgb('#f59e38'), mul(fresnel, float(0.78)));
      return mat;
    }

    case BodyKind.Nebula: {
      const mat = new MeshBasicNodeMaterial();
      mat.transparent = true;
      mat.depthWrite = false;
      mat.blending = AdditiveBlending;
      mat.side = DoubleSide;

      const t = mul(timeUniform, float(0.18));
      const w1 = sin(add(mul(p.x, float(4.2)), add(mul(p.y, float(3.1)), t)));
      const w2 = cos(add(mul(p.z, float(5.4)), add(mul(p.x, float(-3.8)), mul(t, float(-0.7)))));
      const w3 = sin(add(mul(add(p.y, p.z), float(8.6)), mul(t, float(0.55))));
      const wisps = clamp(
        add(float(0.52), mul(add(add(w1, w2), mul(w3, float(0.65))), float(0.24))),
        float(0.0),
        float(1.0),
      );
      const ionMix = clamp(
        add(float(0.5), mul(sin(add(mul(p.y, float(3.7)), mul(p.z, float(-4.1)))), float(0.5))),
        float(0.0),
        float(1.0),
      );
      const hAlpha = rgb('#ff5ea8');
      const oIII = rgb('#4cf2ff');
      const violet = rgb('#5e38ff');
      const cloudCol = mix(violet, mix(hAlpha, oIII, ionMix), wisps);
      const softCore = pow(nDotV, float(1.35));
      mat.colorNode = mul(cloudCol, add(float(0.55), mul(wisps, float(0.95))));
      mat.opacityNode = clamp(
        mul(softCore, mul(add(float(0.35), mul(wisps, float(0.58))), float(0.88))),
        float(0.0),
        float(0.92),
      );
      return mat;
    }

    case BodyKind.Protostar: {
      const mat = new MeshBasicNodeMaterial();
      const t = mul(timeUniform, float(0.55));
      const g1 = sin(add(mul(p.x, float(9.5)), t));
      const g2 = cos(add(mul(p.y, float(11.0)), mul(t, float(-0.8))));
      const g3 = sin(add(mul(p.z, float(14.0)), mul(t, float(0.65))));
      const turb = clamp(
        add(float(0.52), mul(add(add(g1, g2), g3), float(0.22))),
        float(0.0),
        float(1.0),
      );
      const core = mix(rgb('#c83b1b'), mix(rgb('#ff9e47'), rgb('#fff2c4'), turb), turb);
      const limbDark = pow(max(nDotV, float(0.02)), float(0.5));
      const dustRim = mul(rgb('#ff6a5c'), mul(fresnel, float(1.55)));
      mat.colorNode = add(mul(core, add(float(0.38), mul(limbDark, float(0.82)))), dustRim);
      return mat;
    }

    case BodyKind.Custom: {
      const mat = new MeshStandardNodeMaterial();
      mat.colorNode = rgb('#d0d8ff');
      mat.roughness = 0.5;
      mat.metalness = 0.2;
      return mat;
    }
  }
}

/**
 * Additive translucent relativistic jet cones swept by rapidly spinning pulsars.
 */
export function createPulsarBeamMaterial(timeUniform: FloatUniformNode): MeshBasicNodeMaterial {
  const mat = new MeshBasicNodeMaterial();
  mat.transparent = true;
  mat.depthWrite = false;
  mat.blending = AdditiveBlending;
  mat.side = DoubleSide;

  const coord = uv();
  const fadeAlong = pow(sub(float(1.0), coord.y), float(1.8));
  const shimmer = add(
    float(0.75),
    mul(sin(add(mul(coord.y, float(22.0)), mul(timeUniform, float(18.0)))), float(0.25)),
  );
  mat.colorNode = mul(rgb('#66f2ff'), mul(fadeAlong, shimmer));
  mat.opacityNode = mul(fadeAlong, float(0.55));
  return mat;
}

/**
 * Additive violet-magenta dipole flare cones pulsing on Magnetars.
 */
export function createMagnetarBeamMaterial(timeUniform: FloatUniformNode): MeshBasicNodeMaterial {
  const mat = new MeshBasicNodeMaterial();
  mat.transparent = true;
  mat.depthWrite = false;
  mat.blending = AdditiveBlending;
  mat.side = DoubleSide;

  const coord = uv();
  const fadeAlong = pow(sub(float(1.0), coord.y), float(1.5));
  const quake = add(
    float(0.65),
    mul(
      pow(add(float(0.5), mul(sin(mul(timeUniform, float(5.5))), float(0.5))), float(4.0)),
      float(0.85),
    ),
  );
  const pulse = add(
    float(0.78),
    mul(sin(sub(mul(coord.y, float(20.0)), mul(timeUniform, float(16.0)))), float(0.22)),
  );
  mat.colorNode = mul(rgb('#e879f9'), mul(fadeAlong, mul(quake, pulse)));
  mat.opacityNode = clamp(mul(fadeAlong, mul(quake, float(0.62))), float(0.0), float(0.92));
  return mat;
}

/**
 * Single-pass analytic Einstein-ring / corona billboard surrounding stars and compact objects.
 * Zero extra post-processing framebuffer bandwidth — safe for GTX 650 Ti Boost & Fire HD 10.
 */
export function createLensHaloMaterial(
  hexColor: string,
  isBlackHole: boolean,
  lensingBoostUniform?: FloatUniformNode,
): MeshBasicNodeMaterial {
  const mat = new MeshBasicNodeMaterial();
  mat.transparent = true;
  mat.depthWrite = false;
  mat.blending = AdditiveBlending;
  mat.side = DoubleSide;

  const centered = sub(uv(), float(0.5));
  const dist = mul(
    pow(add(mul(centered.x, centered.x), mul(centered.y, centered.y)), float(0.5)),
    float(2.0),
  );

  if (isBlackHole) {
    const boost = lensingBoostUniform ?? createFloatUniform(1.0);
    // Sharp golden Einstein ring framing the event horizon shadow + deep sapphire-indigo outer corona.
    const ringBand = pow(
      clamp(sub(float(1.0), mul(abs(sub(dist, float(0.28))), float(7.5))), float(0.0), float(1.0)),
      float(2.0),
    );
    const innerBlue = mul(
      pow(clamp(sub(float(1.0), mul(dist, float(1.2))), float(0.0), float(1.0)), float(2.2)),
      float(0.62),
    );
    const outerIndigo = mul(
      pow(clamp(sub(float(1.0), dist), float(0.0), float(1.0)), float(2.4)),
      float(0.52),
    );
    const corona = add(mul(rgb('#ffd89a'), ringBand), mul(rgb('#1d5eff'), innerBlue));
    mat.colorNode = mul(add(corona, mul(rgb('#0c28a8'), outerIndigo)), boost);
    mat.opacityNode = clamp(
      mul(add(add(ringBand, innerBlue), outerIndigo), boost),
      float(0.0),
      float(0.95),
    );
  } else {
    const glow = pow(clamp(sub(float(1.0), dist), float(0.0), float(1.0)), float(2.8));
    mat.colorNode = mul(rgb(hexColor), mul(glow, float(0.85)));
    mat.opacityNode = mul(glow, float(0.6));
  }
  return mat;
}

/**
 * Curvature-shaded wireframe spacetime embedding fabric reacting to both gravity wells
 * and retarded-time quadrupole GW wave crests (`aRipple` vertex attribute).
 */
export function createSpacetimeFabricMaterial(): MeshBasicNodeMaterial {
  const mat = new MeshBasicNodeMaterial();
  mat.wireframe = true;
  mat.transparent = true;
  mat.depthWrite = false;

  const depthNorm = clamp(
    mul(sub(float(0.0), positionLocal.z), float(0.18)),
    float(0.0),
    float(1.0),
  );
  const ripple = attribute('aRipple', 'float');
  const crest = clamp(ripple, float(0.0), float(1.0));
  const trough = clamp(sub(float(0.0), ripple), float(0.0), float(1.0));
  const rippleEnergy = clamp(add(crest, trough), float(0.0), float(1.0));

  const wellColor = mix(rgb('#1f4e8c'), rgb('#38e8ff'), depthNorm);
  const withTrough = mix(wellColor, rgb('#6d4aff'), mul(trough, float(0.75)));
  mat.colorNode = mix(withTrough, rgb('#78ffff'), mul(crest, float(0.9)));
  mat.opacityNode = clamp(
    add(add(float(0.18), mul(depthNorm, float(0.5))), mul(rippleEnergy, float(0.45))),
    float(0.12),
    float(0.92),
  );
  return mat;
}

/**
 * Swirling relativistic Kerr Black Hole accretion disk with Keplerian differential shear,
 * multi-band turbulent plasma filaments, and Doppler beaming on the approaching limb.
 */
export function createBlackHoleDiskMaterial(
  timeUniform: FloatUniformNode,
  intensityUniform: FloatUniformNode,
): MeshBasicNodeMaterial {
  const mat = new MeshBasicNodeMaterial();
  mat.transparent = true;
  mat.depthWrite = false;
  mat.blending = AdditiveBlending;
  mat.side = DoubleSide;

  const centered = mul(sub(uv(), float(0.5)), float(2.0));
  const r = pow(add(mul(centered.x, centered.x), mul(centered.y, centered.y)), float(0.5));
  const theta = atan(centered.y, centered.x);

  const innerEdge = smoothstep(float(0.14), float(0.24), r);
  const outerEdge = pow(clamp(sub(float(1.0), r), float(0.0), float(1.0)), float(1.35));
  const envelope = mul(innerEdge, outerEdge);

  // Differential Keplerian shear: inner plasma whips around much faster than outer wisps.
  const omega = div(float(2.2), pow(max(r, float(0.16)), float(1.1)));
  const twist = mul(div(float(1.0), add(r, float(0.18))), float(3.2));
  const phi = sub(add(theta, twist), mul(timeUniform, omega));

  const w1 = sin(add(mul(phi, float(3.0)), mul(r, float(10.0))));
  const w2 = cos(sub(mul(phi, float(7.0)), mul(r, float(20.0))));
  const w3 = sin(
    add(mul(phi, float(11.0)), sub(mul(r, float(28.0)), mul(timeUniform, float(2.4)))),
  );
  const filament = clamp(
    add(
      float(0.68),
      mul(add(add(mul(w1, float(0.45)), mul(w2, float(0.35))), mul(w3, float(0.28))), float(0.62)),
    ),
    float(0.25),
    float(1.35),
  );

  // Relativistic Doppler beaming brightens the approaching (+x) limb + lensing arch boost.
  const doppler = clamp(
    add(float(0.92), mul(div(centered.x, max(r, float(0.12))), float(0.62))),
    float(0.36),
    float(1.75),
  );
  const photonArch = mul(exp(mul(pow(sub(r, float(0.22)), float(2.0)), float(-48.0))), float(0.85));

  const heat = clamp(
    add(
      mul(sub(float(1.0), smoothstep(float(0.16), float(0.78), r)), float(0.92)),
      add(mul(filament, float(0.38)), photonArch),
    ),
    float(0.0),
    float(1.0),
  );
  const outerCrimson = mix(
    rgb('#8f1206'),
    rgb('#ff5a0e'),
    smoothstep(float(0.05), float(0.42), heat),
  );
  const midGold = mix(outerCrimson, rgb('#ffab2e'), smoothstep(float(0.38), float(0.72), heat));
  const diskColor = mix(midGold, rgb('#fff8e6'), smoothstep(float(0.72), float(0.98), heat));

  const brightness = mul(
    add(mul(envelope, filament), mul(photonArch, float(0.55))),
    mul(doppler, intensityUniform),
  );
  mat.colorNode = mul(diskColor, mul(brightness, float(1.85)));
  mat.opacityNode = clamp(mul(brightness, float(1.08)), float(0.0), float(0.96));
  return mat;
}

/**
 * Analytical translucent planetary ring sheet material for Saturn (Cassini/Encke/F ringlets)
 * and Uranus (narrow slate-cyan alpha..epsilon bands).
 * Mesh uses RingGeometry(innerRatio, outerRatio, 96) with UV derived from local XY position.
 */
export function createPlanetaryRingMaterial(
  kind: BodyKind.Saturn | BodyKind.Uranus,
): MeshBasicNodeMaterial {
  const mat = new MeshBasicNodeMaterial();
  mat.transparent = true;
  mat.depthWrite = false;
  mat.blending = NormalBlending;
  mat.side = DoubleSide;

  const r = length(positionLocal.xy);

  if (kind === BodyKind.Saturn) {
    const fineA = add(float(0.5), mul(sin(mul(r, float(210.0))), float(0.5)));
    const fineB = add(float(0.5), mul(sin(add(mul(r, float(490.0)), float(1.4))), float(0.5)));
    const ringlets = clamp(
      add(float(0.64), add(mul(fineA, float(0.24)), mul(fineB, float(0.12)))),
      float(0.4),
      float(1.0),
    );

    const cBand = mul(
      smoothstep(float(1.22), float(1.28), r),
      sub(float(1.0), smoothstep(float(1.49), float(1.53), r)),
    );
    const bBand = mul(
      smoothstep(float(1.52), float(1.55), r),
      sub(float(1.0), smoothstep(float(1.925), float(1.942), r)),
    );
    const aBand = mul(
      smoothstep(float(2.058), float(2.075), r),
      sub(float(1.0), smoothstep(float(2.3), float(2.315), r)),
    );
    const enckeGap = mul(
      smoothstep(float(2.218), float(2.225), r),
      sub(float(1.0), smoothstep(float(2.25), float(2.258), r)),
    );
    const fRing = mul(exp(mul(pow(sub(r, float(2.35)), float(2.0)), float(-15000.0))), float(0.28));

    const aMasked = mul(aBand, sub(float(1.0), enckeGap));
    const alpha = clamp(
      add(
        add(mul(cBand, mul(ringlets, float(0.2))), mul(bBand, mul(ringlets, float(0.9)))),
        add(mul(aMasked, mul(ringlets, float(0.62))), fRing),
      ),
      float(0.0),
      float(0.94),
    );
    const colC = rgb('#948a7a');
    const colB = mix(rgb('#bfa37a'), rgb('#f5ead0'), ringlets);
    const colA = mix(rgb('#a8a092'), rgb('#dad2c0'), ringlets);
    const col = mix(
      mix(colC, colB, smoothstep(float(1.48), float(1.55), r)),
      colA,
      smoothstep(float(1.98), float(2.07), r),
    );
    mat.colorNode = col;
    mat.opacityNode = alpha;
  } else {
    const b1 = mul(exp(mul(pow(sub(r, float(1.62)), float(2.0)), float(-8000.0))), float(0.32));
    const b2 = mul(exp(mul(pow(sub(r, float(1.75)), float(2.0)), float(-9000.0))), float(0.26));
    const b3 = mul(exp(mul(pow(sub(r, float(1.88)), float(2.0)), float(-8000.0))), float(0.34));
    const eps = mul(exp(mul(pow(sub(r, float(1.98)), float(2.0)), float(-2200.0))), float(0.62));
    const veil = mul(
      mul(
        smoothstep(float(1.55), float(1.62), r),
        sub(float(1.0), smoothstep(float(1.98), float(2.06), r)),
      ),
      float(0.05),
    );
    const alpha = clamp(add(add(b1, b2), add(b3, add(eps, veil))), float(0.0), float(0.76));
    mat.colorNode = mix(rgb('#6b8fa3'), rgb('#b3e0f5'), smoothstep(float(0.15), float(0.6), alpha));
    mat.opacityNode = alpha;
  }
  return mat;
}

/**
 * Twin electric-cyan relativistic polar jets launched along a Kerr Black Hole's spin axis.
 */
export function createBlackHoleJetMaterial(
  timeUniform: FloatUniformNode,
  intensityUniform: FloatUniformNode,
): MeshBasicNodeMaterial {
  const mat = new MeshBasicNodeMaterial();
  mat.transparent = true;
  mat.depthWrite = false;
  mat.blending = AdditiveBlending;
  mat.side = DoubleSide;

  const coord = uv();
  const baseFade = smoothstep(float(0.0), float(0.06), coord.y);
  const tipFade = pow(clamp(sub(float(1.0), coord.y), float(0.0), float(1.0)), float(1.35));
  const axial = mul(baseFade, tipFade);

  // Streaming outward relativistic plasma knots.
  const pulse = add(
    float(0.75),
    mul(sin(sub(mul(coord.y, float(26.0)), mul(timeUniform, float(14.0)))), float(0.25)),
  );
  const coreMix = smoothstep(float(0.0), float(0.38), sub(float(1.0), coord.y));
  const jetBase = mix(rgb('#0e6bff'), rgb('#28dcff'), coreMix);
  const jetCol = mix(jetBase, rgb('#e8ffff'), mul(coreMix, float(0.55)));

  const alpha = mul(mul(axial, pulse), intensityUniform);
  mat.colorNode = mul(jetCol, mul(alpha, float(1.85)));
  mat.opacityNode = clamp(mul(alpha, float(0.88)), float(0.0), float(0.95));
  return mat;
}

/**
 * Single-pass additive billboard material for multi-stage merger fireballs, shockwaves,
 * and Roche tidal disruption pulses.
 */
export function createShockwaveMaterial(
  progressUniform: FloatUniformNode,
  isRocheUniform: FloatUniformNode,
  timeUniform?: FloatUniformNode,
): MeshBasicNodeMaterial {
  const mat = new MeshBasicNodeMaterial();
  mat.transparent = true;
  mat.depthWrite = false;
  mat.blending = AdditiveBlending;
  mat.side = DoubleSide;

  const tNode = timeUniform ?? createFloatUniform(0);
  const centered = mul(sub(uv(), float(0.5)), float(2.0));
  const dist = pow(add(mul(centered.x, centered.x), mul(centered.y, centered.y)), float(0.5));
  const ang = atan(centered.y, centered.x);

  // Stage 1: blinding white-hot ignition core flash (0..0.35).
  const flashFade = pow(
    clamp(sub(float(1.0), mul(progressUniform, float(2.6))), float(0.0), float(1.0)),
    float(1.8),
  );
  const coreFlash = mul(
    pow(clamp(sub(float(1.0), dist), float(0.0), float(1.0)), float(2.8)),
    flashFade,
  );

  // Stage 2: turbulent billowing orange-gold plasma fireball (0..0.92).
  const lobe = add(
    mul(sin(add(mul(ang, float(7.0)), mul(tNode, float(3.0)))), float(0.09)),
    mul(cos(sub(mul(ang, float(11.0)), mul(dist, float(14.0)))), float(0.07)),
  );
  const fbRadius = add(float(0.15), mul(progressUniform, float(0.57)));
  const fbEdge = sub(fbRadius, add(dist, lobe));
  const fbMask = smoothstep(float(-0.18), float(0.22), fbEdge);
  const fbHeat = clamp(div(fbEdge, max(fbRadius, float(0.12))), float(0.0), float(1.0));
  const fbFade = pow(
    clamp(sub(float(1.0), div(progressUniform, float(0.92))), float(0.0), float(1.0)),
    float(1.25),
  );
  const fbColorBase = mix(
    rgb('#c22408'),
    rgb('#ff8a1f'),
    smoothstep(float(0.08), float(0.55), fbHeat),
  );
  const fbColor = mix(fbColorBase, rgb('#fff4c4'), smoothstep(float(0.58), float(0.95), fbHeat));

  // Stage 3: crisp expanding outer blast shockwave ring (0.18..0.96).
  const ringFade = pow(clamp(sub(float(1.0), progressUniform), float(0.0), float(1.0)), float(1.5));
  const ringPos = add(float(0.18), mul(progressUniform, float(0.78)));
  const ring = pow(
    clamp(sub(float(1.0), mul(abs(sub(dist, ringPos)), float(8.0))), float(0.0), float(1.0)),
    float(2.0),
  );

  const mergerColor = add(
    add(
      mul(rgb('#ffffff'), mul(coreFlash, float(2.2))),
      mul(fbColor, mul(fbMask, mul(fbFade, float(1.95)))),
    ),
    mul(rgb('#ff8433'), mul(ring, mul(ringFade, float(1.5)))),
  );
  const rocheColor = add(
    mul(rgb('#9ef9ff'), mul(coreFlash, float(1.8))),
    mul(rgb('#ffbe55'), mul(ring, mul(ringFade, float(1.4)))),
  );
  const mergerAlpha = add(add(coreFlash, mul(fbMask, fbFade)), mul(ring, ringFade));
  const rocheAlpha = add(coreFlash, mul(ring, ringFade));

  mat.colorNode = mix(mergerColor, rocheColor, isRocheUniform);
  mat.opacityNode = clamp(mix(mergerAlpha, rocheAlpha, isRocheUniform), float(0.0), float(0.96));
  return mat;
}

/**
 * Deterministic multi-spectral Milky Way starfield rendered in a single draw call.
 */
export function createStarfield(starCount: number, radiusAu: number): Points {
  const positions = new Float32Array(starCount * 3);
  const colors = new Float32Array(starCount * 3);

  let seed = 0x1337_cafe;
  const nextRand = (): number => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return seed / 4294967296;
  };

  for (let i = 0; i < starCount; i += 1) {
    const u = nextRand();
    const v = nextRand();
    const theta = 2 * Math.PI * u;
    const inBand = i < starCount * 0.45;
    const rawZ = inBand ? (v - 0.5) * 0.28 : 2 * v - 1;
    const sinPhi = Math.sqrt(Math.max(0, 1 - rawZ * rawZ));
    const r = radiusAu * (0.75 + 0.25 * nextRand());

    const x = r * sinPhi * Math.cos(theta);
    const y = r * sinPhi * Math.sin(theta);
    const z = r * rawZ;

    const tilt = 0.48;
    const cosT = Math.cos(tilt);
    const sinT = Math.sin(tilt);
    positions[i * 3] = x;
    positions[i * 3 + 1] = y * cosT - z * sinT;
    positions[i * 3 + 2] = y * sinT + z * cosT;

    const tint = nextRand();
    const brightness = (0.45 + 0.55 * nextRand()) * 0.9;
    if (tint < 0.25) {
      colors[i * 3] = 0.72 * brightness;
      colors[i * 3 + 1] = 0.86 * brightness;
      colors[i * 3 + 2] = 1.0 * brightness;
    } else if (tint < 0.82) {
      colors[i * 3] = 0.96 * brightness;
      colors[i * 3 + 1] = 0.96 * brightness;
      colors[i * 3 + 2] = 1.0 * brightness;
    } else {
      colors[i * 3] = 1.0 * brightness;
      colors[i * 3 + 1] = 0.82 * brightness;
      colors[i * 3 + 2] = 0.62 * brightness;
    }
  }

  const geometry = new BufferGeometry();
  geometry.setAttribute('position', new BufferAttribute(positions, 3));
  geometry.setAttribute('color', new BufferAttribute(colors, 3));

  const material = new PointsMaterial({
    size: 1.6,
    sizeAttenuation: false,
    vertexColors: true,
    transparent: false,
    depthTest: false,
    depthWrite: false,
  });

  const points = new Points(geometry, material);
  points.frustumCulled = false;
  return points;
}

/**
 * Translucent emerald Habitable Zone ("Goldilocks") annulus around luminous stars.
 * Normalized outer radius 1.0 corresponds to `1.37 * sqrt(L)` AU; inner edge 0.693 = `0.95 * sqrt(L)` AU.
 */
export function createHabitableZoneMaterial(): MeshBasicNodeMaterial {
  const mat = new MeshBasicNodeMaterial();
  mat.transparent = true;
  mat.depthWrite = false;
  mat.blending = AdditiveBlending;
  mat.side = DoubleSide;

  const centered = mul(sub(uv(), float(0.5)), float(2.0));
  const r = pow(add(mul(centered.x, centered.x), mul(centered.y, centered.y)), float(0.5));
  const innerFade = smoothstep(float(0.66), float(0.71), r);
  const outerFade = sub(float(1.0), smoothstep(float(0.96), float(1.0), r));
  const band = mul(innerFade, outerFade);

  const innerEdge = pow(
    clamp(sub(float(1.0), mul(abs(sub(r, float(0.693))), float(26.0))), float(0.0), float(1.0)),
    float(2.0),
  );
  const outerEdge = pow(
    clamp(sub(float(1.0), mul(abs(sub(r, float(0.985))), float(26.0))), float(0.0), float(1.0)),
    float(2.0),
  );
  const rims = add(innerEdge, outerEdge);

  mat.colorNode = add(
    mul(rgb('#1ee880'), mul(band, float(0.32))),
    mul(rgb('#62ffaa'), mul(rims, float(0.55))),
  );
  mat.opacityNode = clamp(
    add(mul(band, float(0.18)), mul(rims, float(0.38))),
    float(0.0),
    float(0.55),
  );
  return mat;
}

/**
 * Procedural deep sapphire-indigo Milky Way nebula dome giving the Web cosmos depth
 * matching the native `skybox.wgsl` backdrop.
 */
export function createNebulaBackdropMaterial(): MeshBasicNodeMaterial {
  const mat = new MeshBasicNodeMaterial();
  mat.side = BackSide;
  mat.depthTest = false;
  mat.depthWrite = false;

  const dir = positionLocal;
  const band = pow(
    clamp(
      sub(float(1.0), abs(mul(add(dir.y, mul(dir.z, float(0.55))), float(0.005)))),
      float(0.0),
      float(1.0),
    ),
    float(3.2),
  );
  const dust = add(
    float(0.5),
    mul(add(sin(mul(dir.x, float(0.015))), cos(mul(add(dir.y, dir.z), float(0.018)))), float(0.25)),
  );
  const deepSpace = rgb('#040816');
  const indigoBand = mul(rgb('#112255'), mul(band, add(float(0.55), mul(dust, float(0.5)))));
  const warmCore = mul(rgb('#26181e'), mul(pow(band, float(2.2)), float(0.38)));
  mat.colorNode = add(add(deepSpace, indigoBand), warmCore);
  return mat;
}

/**
 * Helper returning a clean translucent trail material.
 */
export function makeTrailMaterial(hexColor: string, opacity: number): MeshBasicNodeMaterial {
  const mat = new MeshBasicNodeMaterial();
  mat.colorNode = rgb(hexColor);
  mat.transparent = true;
  mat.opacity = opacity;
  return mat;
}
