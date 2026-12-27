import {
  add,
  clamp,
  compute,
  cos,
  float,
  Fn,
  If,
  instanceIndex,
  Loop,
  max,
  mix,
  mul,
  pow,
  sin,
  sqrt,
  storage,
  sub,
  uniform,
  uv,
  vec3,
  vec4,
} from 'three/tsl';
import {
  AdditiveBlending,
  Color,
  Sprite,
  SpriteNodeMaterial,
  StorageBufferAttribute,
  Vector3,
  type WebGPURenderer,
} from 'three/webgpu';
import { BodyKind } from '../domain/enums.js';
import { BODY_BUFFER_STRIDE, type Vec3Data } from '../domain/types.js';

const G_AU_MSUN_DAY = 2.959_122_082_855_911e-4;
const MAX_GPU_BODIES = 64;
const WORKGROUP_SIZE = 128;
const SATURN_AXIAL_TILT_RAD = 0.466;

function nextRng(state: { value: number }): number {
  let x = state.value | 0;
  x ^= x << 13;
  x ^= x >>> 17;
  x ^= x << 5;
  state.value = x;
  return ((x >>> 0) & 0x0fffffff) / 0x10000000;
}

/**
 * Pure deterministic generator populating an orbiting circular annulus of particles.
 * Returns the wrapped write cursor for ring-buffer reuse.
 */
export function fillRingParticleChunk(
  posTempOut: Float32Array,
  velActiveOut: Float32Array,
  startIndex: number,
  maxParticles: number,
  centerPos: Vec3Data,
  centerVel: Vec3Data,
  parentMass: number,
  innerR: number,
  outerR: number,
  count: number,
  temp: number,
  seed: number,
): number {
  if (maxParticles <= 0 || parentMass <= 0 || innerR <= 0 || outerR <= innerR || count <= 0) {
    return startIndex % Math.max(1, maxParticles);
  }
  const rng = { value: seed === 0 ? 0x5a70_9001 : seed };
  const mu = G_AU_MSUN_DAY * parentMass;
  const twoPi = Math.PI * 2;
  let cursor = startIndex % maxParticles;

  for (let i = 0; i < count; i += 1) {
    const u = nextRng(rng);
    const r = Math.sqrt(innerR * innerR + u * (outerR * outerR - innerR * innerR));
    const theta = nextRng(rng) * twoPi;
    const sinT = Math.sin(theta);
    const cosT = Math.cos(theta);
    const zJitter = (nextRng(rng) - 0.5) * innerR * 0.015;
    const vCirc = Math.sqrt(mu / r);

    const base = cursor * 4;
    posTempOut[base] = centerPos.x + r * cosT;
    posTempOut[base + 1] = centerPos.y + r * sinT;
    posTempOut[base + 2] = centerPos.z + zJitter;
    posTempOut[base + 3] = Math.max(0, Math.min(1, temp));

    velActiveOut[base] = centerVel.x - vCirc * sinT;
    velActiveOut[base + 1] = centerVel.y + vCirc * cosT;
    velActiveOut[base + 2] = centerVel.z;
    velActiveOut[base + 3] = 1;

    cursor = (cursor + 1) % maxParticles;
  }
  return cursor;
}

/**
 * Pure deterministic generator populating a tidally elongated Roche debris stream
 * with differential Keplerian shear velocities.
 */
export function fillTidalStreamParticleChunk(
  posTempOut: Float32Array,
  velActiveOut: Float32Array,
  startIndex: number,
  maxParticles: number,
  primaryPos: Vec3Data,
  primaryVel: Vec3Data,
  primaryMass: number,
  satPos: Vec3Data,
  satVel: Vec3Data,
  rocheRadiusAu: number,
  count: number,
  seed: number,
): number {
  if (maxParticles <= 0 || primaryMass <= 0 || rocheRadiusAu <= 0 || count <= 0) {
    return startIndex % Math.max(1, maxParticles);
  }
  const rng = { value: seed === 0 ? 0x71da_1234 : seed };
  const relX = satPos.x - primaryPos.x;
  const relY = satPos.y - primaryPos.y;
  const relZ = satPos.z - primaryPos.z;
  const relLen = Math.hypot(relX, relY, relZ);
  const rSat = Math.max(relLen, rocheRadiusAu * 0.25);
  const radX = relLen > 1e-12 ? relX / relLen : 1;
  const radY = relLen > 1e-12 ? relY / relLen : 0;

  let tanX = -radY;
  let tanY = radX;
  const relVx = satVel.x - primaryVel.x;
  const relVy = satVel.y - primaryVel.y;
  if (tanX * relVx + tanY * relVy < 0) {
    tanX = -tanX;
    tanY = -tanY;
  }

  const mu = G_AU_MSUN_DAY * primaryMass;
  const vCircSat = Math.sqrt(mu / rSat);
  const halfRad = rocheRadiusAu * 0.28;
  const halfTan = rocheRadiusAu * 0.55;
  const halfZ = rocheRadiusAu * 0.04;
  let cursor = startIndex % maxParticles;

  for (let i = 0; i < count; i += 1) {
    const dr = (nextRng(rng) * 2 - 1) * halfRad;
    const dt = (nextRng(rng) * 2 - 1) * halfTan;
    const dz = (nextRng(rng) - 0.5) * halfZ;

    const px = satPos.x + radX * dr + tanX * dt;
    const py = satPos.y + radY * dr + tanY * dt;
    const pz = satPos.z + dz;

    const pRelX = px - primaryPos.x;
    const pRelY = py - primaryPos.y;
    const pR = Math.max(Math.hypot(pRelX, pRelY, pz - primaryPos.z), rocheRadiusAu * 0.2);
    const pRadX = pRelX / pR;
    const pRadY = pRelY / pR;
    let pTanX = -pRadY;
    let pTanY = pRadX;
    if (pTanX * relVx + pTanY * relVy < 0) {
      pTanX = -pTanX;
      pTanY = -pTanY;
    }

    const shear = Math.sqrt(mu / pR) - vCircSat;
    const jitter = vCircSat * 0.045;
    const vTanDelta = shear + (nextRng(rng) - 0.5) * jitter;
    const vRadDelta = (nextRng(rng) - 0.5) * jitter * 0.8;

    const base = cursor * 4;
    posTempOut[base] = px;
    posTempOut[base + 1] = py;
    posTempOut[base + 2] = pz;
    posTempOut[base + 3] = 0.35 + 0.37 * nextRng(rng);

    velActiveOut[base] = satVel.x + pTanX * vTanDelta + pRadX * vRadDelta;
    velActiveOut[base + 1] = satVel.y + pTanY * vTanDelta + pRadY * vRadDelta;
    velActiveOut[base + 2] = satVel.z;
    velActiveOut[base + 3] = 1;

    cursor = (cursor + 1) % maxParticles;
  }
  return cursor;
}

/**
 * Pure deterministic generator populating incandescent isotropic ejecta from an inelastic merger.
 */
export function fillEjectaParticleChunk(
  posTempOut: Float32Array,
  velActiveOut: Float32Array,
  startIndex: number,
  maxParticles: number,
  centerPos: Vec3Data,
  centerVel: Vec3Data,
  spreadSpeed: number,
  count: number,
  seed: number,
): number {
  if (maxParticles <= 0 || count <= 0) {
    return startIndex % Math.max(1, maxParticles);
  }
  const rng = { value: seed === 0 ? 0xe7ec_7a01 : seed };
  const twoPi = Math.PI * 2;
  let cursor = startIndex % maxParticles;

  for (let i = 0; i < count; i += 1) {
    const phi = nextRng(rng) * twoPi;
    const cosTheta = nextRng(rng) * 2 - 1;
    const sinTheta = Math.sqrt(Math.max(0, 1 - cosTheta * cosTheta));
    const dx = sinTheta * Math.cos(phi);
    const dy = sinTheta * Math.sin(phi);
    const dz = cosTheta;
    const offset = 1.5e-5 * nextRng(rng);
    const speed = spreadSpeed * (0.25 + 0.75 * nextRng(rng));

    const base = cursor * 4;
    posTempOut[base] = centerPos.x + dx * offset;
    posTempOut[base + 1] = centerPos.y + dy * offset;
    posTempOut[base + 2] = centerPos.z + dz * offset;
    posTempOut[base + 3] = 0.75 + 0.25 * nextRng(rng);

    velActiveOut[base] = centerVel.x + dx * speed;
    velActiveOut[base + 1] = centerVel.y + dy * speed;
    velActiveOut[base + 2] = centerVel.z + dz * speed;
    velActiveOut[base + 3] = 1;

    cursor = (cursor + 1) % maxParticles;
  }
  return cursor;
}

/**
 * Tier-3 WebGPU compute shader particle system (`35,000` massless ring/tidal/ejecta particles
 * integrated in parallel directly on the GPU in a single draw call).
 */
export class GpuParticleCompute {
  public readonly sprite: Sprite;
  private readonly maxParticles: number;
  private readonly posTempData: Float32Array;
  private readonly velActiveData: Float32Array;
  private readonly ringMetaData: Float32Array;
  private readonly bodyPosMassData = new Float32Array(MAX_GPU_BODIES * 4);
  private readonly bodySoftData = new Float32Array(MAX_GPU_BODIES * 4);

  private readonly posTempAttr: StorageBufferAttribute;
  private readonly velActiveAttr: StorageBufferAttribute;
  private readonly ringMetaAttr: StorageBufferAttribute;
  private readonly bodyPosMassAttr: StorageBufferAttribute;
  private readonly bodySoftAttr: StorageBufferAttribute;

  private readonly dtUniform = uniform(0, 'float');
  private readonly bodyCountUniform = uniform(0, 'int');
  private readonly saturnBodyIdxUniform = uniform(-1, 'int');
  private readonly ringTiltUniform = uniform(SATURN_AXIAL_TILT_RAD, 'float');
  private readonly coolFactorUniform = uniform(1, 'float');
  private readonly focusOriginUniform = uniform(new Vector3(0, 0, 0), 'vec3');
  private readonly cameraScaleUniform = uniform(0.05, 'float');

  private readonly computeNode: ReturnType<typeof compute>;
  private readonly material: SpriteNodeMaterial;

  private writeCursor = 0;
  private activeCount = 0;
  private seedCounter = 0x5a70_1234;
  private disabled = false;

  public constructor(maxParticles: number) {
    this.maxParticles = Math.max(1, Math.floor(maxParticles));
    this.posTempData = new Float32Array(this.maxParticles * 4);
    this.velActiveData = new Float32Array(this.maxParticles * 4);
    this.ringMetaData = new Float32Array(this.maxParticles * 4);

    this.posTempAttr = new StorageBufferAttribute(this.posTempData, 4);
    this.velActiveAttr = new StorageBufferAttribute(this.velActiveData, 4);
    this.ringMetaAttr = new StorageBufferAttribute(this.ringMetaData, 4);
    this.bodyPosMassAttr = new StorageBufferAttribute(this.bodyPosMassData, 4);
    this.bodySoftAttr = new StorageBufferAttribute(this.bodySoftData, 4);

    const posStorage = storage(this.posTempAttr, 'vec4', this.maxParticles);
    const velStorage = storage(this.velActiveAttr, 'vec4', this.maxParticles);
    const ringMetaStorage = storage(this.ringMetaAttr, 'vec4', this.maxParticles);
    const bodiesPosMass = storage(this.bodyPosMassAttr, 'vec4', MAX_GPU_BODIES).toReadOnly();
    const bodiesSoft = storage(this.bodySoftAttr, 'vec4', MAX_GPU_BODIES).toReadOnly();

    const gConst = float(G_AU_MSUN_DAY);
    const dtNode = this.dtUniform;
    const bodyCountNode = this.bodyCountUniform;
    const saturnIdxNode = this.saturnBodyIdxUniform;
    const ringTiltNode = this.ringTiltUniform;
    const coolNode = this.coolFactorUniform;

    // Dual-mode GPU kernel:
    // - vel.w > 1.5: Saturn-bound tilted ring particle (unconditionally stable analytic orbit)
    // - 0.5 < vel.w <= 1.5: free N-body debris / Roche stream / merger ejecta.
    const kernel = Fn(() => {
      const idx = instanceIndex;
      const pv = velStorage.element(idx);
      const isActive = pv.w;

      If(isActive.greaterThan(float(1.5)), () => {
        If(saturnIdxNode.greaterThanEqual(0), () => {
          const rm = ringMetaStorage.element(idx);
          const nextTheta = rm.y.add(rm.w.mul(dtNode));
          const r = rm.x;
          const zLoc = rm.z;
          const cosT = cos(nextTheta);
          const sinT = sin(nextTheta);
          const cosTilt = cos(ringTiltNode);
          const sinTilt = sin(ringTiltNode);
          const lx = r.mul(cosT);
          const ly = r.mul(sinT);
          const host = bodiesPosMass.element(saturnIdxNode).xyz;
          const rx = host.x.add(lx);
          const ry = host.y.add(ly.mul(cosTilt).sub(zLoc.mul(sinTilt)));
          const rz = host.z.add(ly.mul(sinTilt).add(zLoc.mul(cosTilt)));
          const tempKeep = posStorage.element(idx).w;
          ringMetaStorage.element(idx).assign(vec4(r, nextTheta, zLoc, rm.w));
          posStorage.element(idx).assign(vec4(rx, ry, rz, tempKeep));
        });
      }).ElseIf(isActive.greaterThan(float(0.5)), () => {
        const pt = posStorage.element(idx);
        const pos = pt.xyz.toVar();
        const vel = pv.xyz.toVar();
        const acc = vec3(0, 0, 0).toVar();

        Loop({ start: 0, end: bodyCountNode, type: 'int', condition: '<' }, ({ i }) => {
          const bm = bodiesPosMass.element(i);
          const bs = bodiesSoft.element(i);
          const diff = pos.sub(bm.xyz);
          const soft = bs.x;
          const distSq = diff.x
            .mul(diff.x)
            .add(diff.y.mul(diff.y))
            .add(diff.z.mul(diff.z))
            .add(soft.mul(soft));
          const invDist = float(1.0).div(sqrt(distSq));
          const invDist3 = invDist.mul(invDist).mul(invDist);
          const factor = gConst.negate().mul(bm.w).mul(invDist3);
          acc.addAssign(diff.mul(factor));
        });

        vel.addAssign(acc.mul(dtNode));
        pos.addAssign(vel.mul(dtNode));
        const cooledTemp = max(float(0.16), float(0.16).add(pt.w.sub(float(0.16)).mul(coolNode)));

        velStorage.element(idx).assign(vec4(vel, isActive));
        posStorage.element(idx).assign(vec4(pos, cooledTemp));
      });
    });

    this.computeNode = compute(kernel(), this.maxParticles, [WORKGROUP_SIZE]);

    // Single-draw-call instanced soft radial glow sprites reading directly from GPU storage buffer.
    const mat = new SpriteNodeMaterial();
    mat.transparent = true;
    mat.depthWrite = false;
    mat.blending = AdditiveBlending;

    const ptRead = posStorage.element(instanceIndex);
    const velRead = velStorage.element(instanceIndex);
    const temp = clamp(ptRead.w, float(0), float(1));

    const activeMask = clamp(velRead.w, float(0), float(1));
    mat.positionNode = ptRead.xyz.sub(this.focusOriginUniform);
    mat.scaleNode = mul(
      activeMask,
      mul(this.cameraScaleUniform, mix(float(1.0), float(1.85), temp)),
    );

    const centered = sub(uv(), float(0.5));
    const r = mul(sqrt(add(mul(centered.x, centered.x), mul(centered.y, centered.y))), float(2.0));
    const disc = pow(clamp(sub(float(1.0), r), float(0.0), float(1.0)), float(1.8));

    const icy = new Color('#c8dcff');
    const warm = new Color('#ffbd59');
    const hot = new Color('#ff6e2b');
    const colorLow = mix(
      vec3(icy.r, icy.g, icy.b),
      vec3(warm.r, warm.g, warm.b),
      clamp(mul(temp, float(1.6)), float(0), float(1)),
    );
    const finalColor = mix(
      colorLow,
      vec3(hot.r, hot.g, hot.b),
      clamp(mul(sub(temp, float(0.55)), float(2.2)), float(0), float(1)),
    );

    mat.colorNode = mul(finalColor, mul(disc, mix(float(0.85), float(1.6), temp)));
    mat.opacityNode = mul(disc, mul(activeMask, mix(float(0.58), float(0.95), temp)));

    this.material = mat;
    this.sprite = new Sprite(mat);
    this.sprite.count = this.maxParticles;
    this.sprite.frustumCulled = false;
  }

  public getActiveCount(): number {
    return this.activeCount;
  }

  public clear(): void {
    this.posTempData.fill(0);
    this.velActiveData.fill(0);
    this.ringMetaData.fill(0);
    this.writeCursor = 0;
    this.activeCount = 0;
    this.posTempAttr.needsUpdate = true;
    this.velActiveAttr.needsUpdate = true;
    this.ringMetaAttr.needsUpdate = true;
  }

  private bumpSeed(): number {
    this.seedCounter = (this.seedCounter + 0x9e37_79b9) | 0;
    return this.seedCounter;
  }

  public spawnSaturnRing(centerPos: Vec3Data, centerVel: Vec3Data, parentMass: number): void {
    const saturnRadiusAu = 60_268 / 149_597_870.7;
    const innerR = saturnRadiusAu * 1.4;
    const outerR = saturnRadiusAu * 2.45;
    const cassiniLo = saturnRadiusAu * 1.95;
    const cassiniHi = saturnRadiusAu * 2.04;
    const count = Math.min(12_000, this.maxParticles);
    const rng = { value: this.bumpSeed() };
    const mu = G_AU_MSUN_DAY * parentMass;
    const cosTilt = Math.cos(SATURN_AXIAL_TILT_RAD);
    const sinTilt = Math.sin(SATURN_AXIAL_TILT_RAD);
    const twoPi = Math.PI * 2;
    let cursor = this.writeCursor % this.maxParticles;

    for (let i = 0; i < count; i += 1) {
      let r = innerR;
      for (let attempt = 0; attempt < 6; attempt += 1) {
        const u = nextRng(rng);
        const candidate = Math.sqrt(innerR * innerR + u * (outerR * outerR - innerR * innerR));
        if (candidate < cassiniLo || candidate > cassiniHi || nextRng(rng) < 0.1) {
          r = candidate;
          break;
        }
        r = candidate;
      }
      const theta = nextRng(rng) * twoPi;
      const cosT = Math.cos(theta);
      const sinT = Math.sin(theta);
      const zLoc = (nextRng(rng) - 0.5) * innerR * 0.008;
      const omega = Math.sqrt(mu / (r * r * r));
      const lx = r * cosT;
      const ly = r * sinT;
      const base = cursor * 4;

      this.posTempData[base] = centerPos.x + lx;
      this.posTempData[base + 1] = centerPos.y + (ly * cosTilt - zLoc * sinTilt);
      this.posTempData[base + 2] = centerPos.z + (ly * sinTilt + zLoc * cosTilt);
      this.posTempData[base + 3] =
        r < cassiniLo && r > saturnRadiusAu * 1.55
          ? 0.11 + nextRng(rng) * 0.05
          : 0.18 + nextRng(rng) * 0.06;

      this.velActiveData[base] = centerVel.x - r * omega * sinT;
      this.velActiveData[base + 1] = centerVel.y + r * omega * cosT * cosTilt;
      this.velActiveData[base + 2] = centerVel.z + r * omega * cosT * sinTilt;
      this.velActiveData[base + 3] = 2.0; // Host-bound Saturn ring marker

      this.ringMetaData[base] = r;
      this.ringMetaData[base + 1] = theta;
      this.ringMetaData[base + 2] = zLoc;
      this.ringMetaData[base + 3] = omega;
      cursor = (cursor + 1) % this.maxParticles;
    }

    this.writeCursor = cursor;
    this.activeCount = Math.min(this.maxParticles, this.activeCount + count);
    this.posTempAttr.needsUpdate = true;
    this.velActiveAttr.needsUpdate = true;
    this.ringMetaAttr.needsUpdate = true;
  }

  public spawnTidalStream(
    primaryPos: Vec3Data,
    primaryVel: Vec3Data,
    primaryMass: number,
    satPos: Vec3Data,
    satVel: Vec3Data,
    rocheRadiusAu: number,
  ): void {
    const count = Math.min(6_000, Math.max(1_200, Math.floor(this.maxParticles * 0.18)));
    this.writeCursor = fillTidalStreamParticleChunk(
      this.posTempData,
      this.velActiveData,
      this.writeCursor,
      this.maxParticles,
      primaryPos,
      primaryVel,
      primaryMass,
      satPos,
      satVel,
      rocheRadiusAu,
      count,
      this.bumpSeed(),
    );
    this.activeCount = Math.min(this.maxParticles, this.activeCount + count);
    this.posTempAttr.needsUpdate = true;
    this.velActiveAttr.needsUpdate = true;
  }

  public spawnEjectaBurst(centerPos: Vec3Data, centerVel: Vec3Data, impactEnergy: number): void {
    const spreadSpeed = Math.max(
      0.004,
      Math.min(0.06, Math.sqrt(Math.max(0, impactEnergy)) * 0.25),
    );
    const count = Math.min(3_500, Math.max(800, Math.floor(this.maxParticles * 0.1)));
    this.writeCursor = fillEjectaParticleChunk(
      this.posTempData,
      this.velActiveData,
      this.writeCursor,
      this.maxParticles,
      centerPos,
      centerVel,
      spreadSpeed,
      count,
      this.bumpSeed(),
    );
    this.activeCount = Math.min(this.maxParticles, this.activeCount + count);
    this.posTempAttr.needsUpdate = true;
    this.velActiveAttr.needsUpdate = true;
  }

  /**
   * Upload active massive bodies and dispatch the WebGPU compute kernel.
   * Returns `false` if compute execution failed and the caller should fall back to CPU WASM particles.
   */
  public syncBodiesAndStep(
    renderer: WebGPURenderer,
    bodiesBuffer: Float32Array,
    focusOriginAu: Vec3Data,
    dtDays: number,
    paused: boolean,
    cameraDistanceAu: number,
  ): boolean {
    if (this.disabled) {
      return false;
    }

    const totalBodies = Math.min(
      MAX_GPU_BODIES,
      Math.floor(bodiesBuffer.length / BODY_BUFFER_STRIDE),
    );
    let bodyOutCount = 0;
    let saturnOutIdx = -1;
    for (let i = 0; i < totalBodies; i += 1) {
      const base = i * BODY_BUFFER_STRIDE;
      const mass = bodiesBuffer[base + 7] ?? 0;
      if (mass <= 0) {
        continue;
      }
      const kind = Math.round(bodiesBuffer[base + 11] ?? 13) as BodyKind;
      if (kind === BodyKind.Saturn && saturnOutIdx < 0) {
        saturnOutIdx = bodyOutCount;
      }
      const dst = bodyOutCount * 4;
      this.bodyPosMassData[dst] = focusOriginAu.x + (bodiesBuffer[base] ?? 0);
      this.bodyPosMassData[dst + 1] = focusOriginAu.y + (bodiesBuffer[base + 1] ?? 0);
      this.bodyPosMassData[dst + 2] = focusOriginAu.z + (bodiesBuffer[base + 2] ?? 0);
      this.bodyPosMassData[dst + 3] = mass;
      this.bodySoftData[dst] = Math.max(1e-7, (bodiesBuffer[base + 3] ?? 1e-5) * 0.05);
      bodyOutCount += 1;
    }

    this.bodyPosMassAttr.needsUpdate = true;
    this.bodySoftAttr.needsUpdate = true;
    this.bodyCountUniform.value = bodyOutCount;
    this.saturnBodyIdxUniform.value = saturnOutIdx;
    this.focusOriginUniform.value.set(focusOriginAu.x, focusOriginAu.y, focusOriginAu.z);
    this.cameraScaleUniform.value = Math.max(1.5e-5, cameraDistanceAu * 0.0045);

    if (!paused && dtDays > 0 && this.activeCount > 0 && bodyOutCount > 0) {
      this.dtUniform.value = dtDays;
      this.coolFactorUniform.value = Math.exp(-Math.abs(dtDays) * 0.035);
      try {
        void renderer.compute(this.computeNode);
      } catch (err: unknown) {
        console.warn('[GpuParticleCompute] Compute pass failed; disabling GPU particles.', err);
        this.disabled = true;
        this.sprite.visible = false;
        return false;
      }
    }

    this.sprite.visible = this.activeCount > 0;
    return true;
  }

  public dispose(): void {
    this.sprite.parent?.remove(this.sprite);
    this.material.dispose();
  }
}
