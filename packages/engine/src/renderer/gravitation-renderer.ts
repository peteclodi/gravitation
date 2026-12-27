import {
  AdditiveBlending,
  AmbientLight,
  BufferAttribute,
  BufferGeometry,
  Color,
  ConeGeometry,
  CylinderGeometry,
  DirectionalLight,
  Group,
  Line,
  LineBasicMaterial,
  Mesh,
  MeshBasicMaterial,
  PerspectiveCamera,
  PlaneGeometry,
  PointLight,
  Points,
  PointsMaterial,
  Quaternion,
  RingGeometry,
  Scene,
  SphereGeometry,
  Vector3,
  WebGPURenderer,
  type Material,
} from 'three/webgpu';
import { computeDisplayRadiusAu, getCatalogEntry } from '../domain/catalog.js';
import {
  BodyKind,
  GraphicsBackend,
  OrbitClassification,
  ParticleComputeMode,
  QualityTier,
  RelativityMode,
  SimEventKind,
  VisualScaleMode,
} from '../domain/enums.js';
import { filterProjectedLabels, type LabelCandidate } from './label-lod.js';
import type { GraphicsContextCallbacks, RendererPort, RenderFrameInput } from '../domain/ports.js';
import {
  BODY_BUFFER_STRIDE,
  PARTICLE_BUFFER_STRIDE,
  type GpuProfile,
  type ProjectedBodyBounds,
  type ProjectedBodyLabel,
  type SimEventData,
  type Vec3Data,
} from '../domain/types.js';
import { TIER_BUDGETS } from '../gpu/gpu-profiler.js';
import { computeCameraClipPlanes } from './camera-controller.js';
import {
  attachWebGlContextListeners,
  watchWebGpuDeviceLost,
  type WebGpuDeviceLike,
} from './context-loss.js';
import { GpuParticleCompute } from './gpu-particle-compute.js';
import {
  disposePlanetTextureSet,
  loadPlanetTextureSet,
  type PlanetTextureSet,
} from './planet-textures.js';
import { SpectacleEffects } from './spectacle-effects.js';
import {
  createBlackHoleDiskMaterial,
  createBlackHoleJetMaterial,
  createBodyMaterial,
  createFloatUniform,
  createHabitableZoneMaterial,
  createLensHaloMaterial,
  createMagnetarBeamMaterial,
  createNebulaBackdropMaterial,
  createPlanetaryRingMaterial,
  createPulsarBeamMaterial,
  createSpacetimeFabricMaterial,
  createStarfield,
  type FloatUniformNode,
} from './tsl-materials.js';

const TRAIL_CAPACITY = 160;

interface BodyVisual {
  readonly id: number;
  readonly kind: BodyKind;
  readonly group: Group;
  readonly sphere: Mesh;
  readonly material: Material;
  readonly tempUniform: FloatUniformNode;
  readonly properTimeRateUniform: FloatUniformNode;
  readonly lensingBoostUniform: FloatUniformNode;
  readonly lensHalo: Mesh | null;
  readonly pulsarRig: Group | null;
  readonly bhRig: Group | null;
  readonly bhIntensityUniform: FloatUniformNode | null;
  readonly habitableRing: Mesh | null;
  readonly planetaryRing: Mesh | null;
  readonly starLight: PointLight | null;
  readonly trailLine: Line;
  readonly trailRingPositions: Float32Array;
  readonly trailOrderedPositions: Float32Array;
  readonly trailOrderedColors: Float32Array;
  readonly trailColorRgb: readonly [number, number, number];
  trailHead: number;
  trailCount: number;
  visualSpinRad: number;
  precessionRad: number;
}

/**
 * Dual-backend Three.js `WebGPURenderer` with unified TSL shaders.
 * Automatically renders via WebGPU (DX12 / Metal / Vulkan) or first-class WebGL2
 * (ANGLE DX11 on GTX 650 Ti Boost, OpenGL ES 3 on Amazon Fire HD 10).
 */
export class GravitationRenderer implements RendererPort {
  public profile: GpuProfile;
  private container: HTMLElement | null = null;
  private canvas: HTMLCanvasElement | null = null;
  private renderer: WebGPURenderer | null = null;
  private scene = new Scene();
  private camera = new PerspectiveCamera(46, 16 / 9, 0.01, 1000);
  private timeUniform: FloatUniformNode = createFloatUniform(0);

  private sharedSphereGeo = new SphereGeometry(1, 32, 24);
  private sharedHaloGeo = new PlaneGeometry(1, 1);
  private sharedBeamGeo = new ConeGeometry(0.18, 1.0, 20, 1, true);
  private sharedDiskGeo = new PlaneGeometry(1, 1);
  private sharedJetGeo = new CylinderGeometry(0.08, 0.22, 1.0, 16, 1, true);
  private sharedSelectionGeo = new RingGeometry(1.18, 1.32, 48);
  private sharedSaturnRingGeo = new RingGeometry(1.16, 2.4, 96);
  private sharedUranusRingGeo = new RingGeometry(1.54, 2.08, 96);
  private selectionRing: Mesh;

  private starfield: Points | null = null;
  private nebulaBackdrop: Mesh | null = null;
  private spacetimeMesh: Mesh | null = null;
  private spacetimeGeometry: PlaneGeometry | null = null;
  private spacetimeRippleAttr: BufferAttribute | null = null;
  private spacetimeSegments = 0;

  private particlePoints: Points | null = null;
  private particlePositions: Float32Array = new Float32Array(0);
  private particleColors: Float32Array = new Float32Array(0);
  private particleGeometry: BufferGeometry | null = null;

  private gpuParticles: GpuParticleCompute | null = null;
  private particleComputeMode: ParticleComputeMode = ParticleComputeMode.CpuWasmSimd;
  private spectacles: SpectacleEffects | null = null;
  private planetTextures: PlanetTextureSet = {};
  private lastTimeSeconds = 0;

  private previewLine: Line;
  private previewGeometry: BufferGeometry;
  private previewMaterial: LineBasicMaterial;
  private ghostMaterial: MeshBasicMaterial;
  private ghostMesh: Mesh;

  private readonly bodyVisuals = new Map<number, BodyVisual>();
  private readonly trailGroup = new Group();
  private readonly tempVec = new Vector3();
  private readonly axisX = new Vector3(1, 0, 0);
  private readonly axisZ = new Vector3(0, 0, 1);
  private readonly qPrecess = new Quaternion();
  private readonly qTilt = new Quaternion();
  private readonly qSpin = new Quaternion();

  private width = 1280;
  private height = 720;
  private fallbackActivated = false;
  private contextLost = false;
  private disposed = false;
  private detachContextListeners: (() => void) | null = null;
  private contextCallbacks: GraphicsContextCallbacks | null = null;

  public constructor(initialProfile: GpuProfile) {
    this.profile = initialProfile;
    this.camera.up.set(0, 0, 1);
    const widthSeg =
      initialProfile.tier === QualityTier.Ultra
        ? 48
        : initialProfile.tier === QualityTier.High
          ? 32
          : 20;
    const heightSeg =
      initialProfile.tier === QualityTier.Ultra
        ? 36
        : initialProfile.tier === QualityTier.High
          ? 24
          : 16;
    this.sharedSphereGeo.dispose();
    this.sharedSphereGeo = new SphereGeometry(1, widthSeg, heightSeg);
    // Align equirectangular North/South poles with +Z/-Z so spin rotates around true polar axis.
    this.sharedSphereGeo.rotateX(Math.PI / 2);

    // Move cone apex to origin so twin pulsar beams radiate cleanly outward from poles.
    this.sharedBeamGeo.translate(0, 0.5, 0);
    // Move cylinder base to origin so twin Black Hole jets radiate outward from poles.
    this.sharedJetGeo.translate(0, 0.5, 0);

    const selMat = new LineBasicMaterial({ color: 0x56f0ff });
    this.selectionRing = new Mesh(this.sharedSelectionGeo, selMat);
    this.selectionRing.visible = false;
    this.scene.add(this.selectionRing);
    this.scene.add(this.trailGroup);

    const ambient = new AmbientLight(0x4a5e82, 0.95);
    this.scene.add(ambient);
    const keyLight = new DirectionalLight(0xeef4ff, 0.9);
    keyLight.position.set(14, -18, 20);
    this.scene.add(keyLight);

    this.previewGeometry = new BufferGeometry();
    this.previewMaterial = new LineBasicMaterial({
      color: 0x4dff9e,
      transparent: true,
      opacity: 0.9,
    });
    this.previewLine = new Line(this.previewGeometry, this.previewMaterial);
    this.previewLine.visible = false;
    this.previewLine.frustumCulled = false;
    this.scene.add(this.previewLine);

    this.ghostMaterial = new MeshBasicMaterial({
      color: 0x56f0ff,
      transparent: true,
      opacity: 0.45,
      depthWrite: false,
    });
    this.ghostMesh = new Mesh(this.sharedSphereGeo, this.ghostMaterial);
    this.ghostMesh.visible = false;
    this.scene.add(this.ghostMesh);
  }

  public async init(container: HTMLElement): Promise<GpuProfile> {
    this.container = container;
    this.width = Math.max(1, container.clientWidth);
    this.height = Math.max(1, container.clientHeight);
    this.camera.aspect = this.width / this.height;
    this.camera.updateProjectionMatrix();

    const forceWebGL = this.profile.backend === GraphicsBackend.WebGL2;
    const initialized = await this.createRendererOnFreshCanvas(container, forceWebGL);
    if (!initialized && !forceWebGL) {
      this.profile = {
        ...this.profile,
        backend: GraphicsBackend.WebGL2,
        budget: TIER_BUDGETS[this.profile.tier],
        reason: 'WebGPU initialization failed; fell back to fresh WebGL2 canvas.',
      };
      const fallbackOk = await this.createRendererOnFreshCanvas(container, true);
      if (!fallbackOk) {
        throw new Error('Unable to initialize WebGPU or WebGL2 graphics context on this device.');
      }
    } else if (!initialized) {
      throw new Error('Unable to initialize WebGPU or WebGL2 graphics context on this device.');
    }

    if (this.renderer === null) {
      throw new Error('Unable to initialize WebGPU or WebGL2 graphics context on this device.');
    }

    this.nebulaBackdrop = new Mesh(new SphereGeometry(320, 32, 20), createNebulaBackdropMaterial());
    this.nebulaBackdrop.frustumCulled = false;
    this.nebulaBackdrop.renderOrder = -100;
    this.scene.add(this.nebulaBackdrop);
    this.starfield = createStarfield(this.profile.budget.starfieldCount, 240);
    this.starfield.renderOrder = -90;
    this.scene.add(this.starfield);
    const baseUrl = typeof document !== 'undefined' ? document.baseURI : 'http://localhost/';
    this.planetTextures = loadPlanetTextureSet(baseUrl, this.profile.tier);
    this.initParticleBatch(this.profile.budget.maxParticles);
    this.spectacles = new SpectacleEffects((mesh) => this.scene.add(mesh), this.timeUniform);

    if (
      this.profile.backend === GraphicsBackend.WebGPU &&
      this.profile.tier === QualityTier.Ultra
    ) {
      try {
        const gpuBatch = new GpuParticleCompute(this.profile.budget.maxParticles);
        this.scene.add(gpuBatch.sprite);
        this.gpuParticles = gpuBatch;
        this.particleComputeMode = ParticleComputeMode.WebGpuCompute;
        if (this.particlePoints !== null) {
          this.particlePoints.visible = false;
        }
      } catch (err: unknown) {
        console.warn(
          '[GravitationRenderer] WebGPU compute initialization failed; falling back to CPU WASM SIMD particles.',
          err,
        );
        this.gpuParticles = null;
        this.particleComputeMode = ParticleComputeMode.CpuWasmSimd;
      }
    }
    return this.profile;
  }

  public setContextCallbacks(callbacks: GraphicsContextCallbacks | null): void {
    this.contextCallbacks = callbacks;
  }

  public isContextLost(): boolean {
    return this.contextLost;
  }

  public getParticleComputeMode(): ParticleComputeMode {
    return this.particleComputeMode;
  }

  public getActiveParticleCount(): number {
    if (
      this.particleComputeMode === ParticleComputeMode.WebGpuCompute &&
      this.gpuParticles !== null
    ) {
      return this.gpuParticles.getActiveCount();
    }
    return this.particleGeometry?.drawRange.count ?? 0;
  }

  public clearBodyTrail(id: number): void {
    const visual = this.bodyVisuals.get(id);
    if (visual === undefined) {
      return;
    }
    visual.trailHead = 0;
    visual.trailCount = 0;
    visual.trailLine.geometry.setDrawRange(0, 0);
  }

  public resetSpectacles(): void {
    this.spectacles?.clear();
    this.gpuParticles?.clear();
  }

  public seedGpuSaturnRing(centerPos: Vec3Data, centerVel: Vec3Data, parentMass: number): void {
    if (
      this.particleComputeMode === ParticleComputeMode.WebGpuCompute &&
      this.gpuParticles !== null
    ) {
      this.gpuParticles.spawnSaturnRing(centerPos, centerVel, parentMass);
    }
  }

  private async createRendererOnFreshCanvas(
    container: HTMLElement,
    forceWebGL: boolean,
  ): Promise<boolean> {
    // Per Modern Web Guidance: always create a fresh <canvas> when falling back from WebGPU to WebGL2.
    this.detachContextListeners?.();
    this.detachContextListeners = null;
    if (this.canvas !== null && this.canvas.parentElement === container) {
      container.removeChild(this.canvas);
    }
    const canvas = document.createElement('canvas');
    canvas.setAttribute('role', 'img');
    canvas.setAttribute(
      'aria-label',
      'Interactive 3D relativistic gravity simulation of stars, planets, moons, and spacetime curvature',
    );
    canvas.style.width = '100%';
    canvas.style.height = '100%';
    canvas.style.display = 'block';
    container.appendChild(canvas);

    try {
      const renderer = new WebGPURenderer({
        canvas,
        antialias: this.profile.tier !== QualityTier.Balanced,
        forceWebGL,
        powerPreference: 'high-performance',
      });
      renderer.setPixelRatio(this.profile.budget.maxDpr);
      renderer.setSize(this.width, this.height, false);
      renderer.setClearColor(0x03050c, 1);
      await renderer.init();

      this.canvas = canvas;
      this.renderer = renderer;

      const backendObj = renderer.backend as {
        isWebGPUBackend?: boolean;
        device?: WebGpuDeviceLike;
      } | null;
      const actualBackend =
        backendObj?.isWebGPUBackend === true ? GraphicsBackend.WebGPU : GraphicsBackend.WebGL2;
      this.profile = { ...this.profile, backend: actualBackend };

      const contextHandlers: GraphicsContextCallbacks = {
        onContextLost: (reason) => {
          this.contextLost = true;
          this.contextCallbacks?.onContextLost(reason);
        },
        onContextRestored: () => {
          this.contextLost = false;
          this.contextCallbacks?.onContextRestored();
        },
      };
      this.detachContextListeners = attachWebGlContextListeners(canvas, contextHandlers);
      if (actualBackend === GraphicsBackend.WebGPU) {
        watchWebGpuDeviceLost(backendObj?.device, contextHandlers, () => this.disposed);
      }

      return true;
    } catch (err: unknown) {
      console.warn('GravitationRenderer initialization attempt failed:', err);
      if (canvas.parentElement === container) {
        container.removeChild(canvas);
      }
      if (!forceWebGL && !this.fallbackActivated) {
        this.fallbackActivated = true;
      }
      return false;
    }
  }

  private initParticleBatch(maxParticles: number): void {
    this.particlePositions = new Float32Array(maxParticles * 3);
    this.particleColors = new Float32Array(maxParticles * 3);
    const geo = new BufferGeometry();
    const posAttr = new BufferAttribute(this.particlePositions, 3);
    const colAttr = new BufferAttribute(this.particleColors, 3);
    geo.setAttribute('position', posAttr);
    geo.setAttribute('color', colAttr);
    geo.setDrawRange(0, 0);

    const mat = new PointsMaterial({
      size: 1.5,
      sizeAttenuation: false,
      vertexColors: true,
      transparent: true,
      opacity: 0.86,
      depthWrite: false,
    });
    const points = new Points(geo, mat);
    points.frustumCulled = false;
    this.particleGeometry = geo;
    this.particlePoints = points;
    this.scene.add(points);
  }

  public resize(width: number, height: number, dpr: number): void {
    this.width = Math.max(1, width);
    this.height = Math.max(1, height);
    this.camera.aspect = this.width / this.height;
    this.camera.updateProjectionMatrix();
    if (this.renderer !== null) {
      this.renderer.setPixelRatio(dpr);
      this.renderer.setSize(this.width, this.height, false);
    }
  }

  public getActiveCanvas(): HTMLCanvasElement | null {
    return this.canvas;
  }

  /**
   * Project screen coordinates onto the orbital plane (`z = 0` relative to focus origin).
   */
  public screenToOrbitalPlane(
    clientX: number,
    clientY: number,
    focusOriginAu: Vec3Data,
  ): Vec3Data | null {
    if (this.canvas === null) {
      return null;
    }
    const rect = this.canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) {
      return null;
    }
    const ndcX = ((clientX - rect.left) / rect.width) * 2 - 1;
    const ndcY = -((clientY - rect.top) / rect.height) * 2 + 1;

    this.tempVec.set(ndcX, ndcY, 0.5).unproject(this.camera);
    const dir = this.tempVec.sub(this.camera.position).normalize();
    if (Math.abs(dir.z) < 1e-6) {
      return null;
    }
    const t = -this.camera.position.z / dir.z;
    if (t <= 0) {
      return null;
    }
    return {
      x: focusOriginAu.x + this.camera.position.x + dir.x * t,
      y: focusOriginAu.y + this.camera.position.y + dir.y * t,
      z: focusOriginAu.z,
    };
  }

  public pickBodyAtScreen(clientX: number, clientY: number): number | null {
    if (this.canvas === null) {
      return null;
    }
    const rect = this.canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) {
      return null;
    }

    let bestId: number | null = null;
    let bestDistPx = 32;
    for (const visual of this.bodyVisuals.values()) {
      this.tempVec.copy(visual.group.position).project(this.camera);
      if (this.tempVec.z < -1 || this.tempVec.z > 1) {
        continue;
      }
      const sx = rect.left + (this.tempVec.x * 0.5 + 0.5) * rect.width;
      const sy = rect.top + (-this.tempVec.y * 0.5 + 0.5) * rect.height;
      const dist = Math.hypot(clientX - sx, clientY - sy);
      if (dist < bestDistPx) {
        bestDistPx = dist;
        bestId = visual.id;
      }
    }
    return bestId;
  }

  private getOrCreateVisual(id: number, kind: BodyKind): BodyVisual {
    const existing = this.bodyVisuals.get(id);
    if (existing !== undefined && existing.kind === kind) {
      return existing;
    }
    if (existing !== undefined) {
      this.disposeVisual(existing);
      this.bodyVisuals.delete(id);
    }

    const entry = getCatalogEntry(kind);
    const tempUniform = createFloatUniform(5778);
    const properTimeRateUniform = createFloatUniform(1.0);
    const lensingBoostUniform = createFloatUniform(1.0);
    const material = createBodyMaterial(
      kind,
      this.timeUniform,
      tempUniform,
      properTimeRateUniform,
      this.planetTextures,
    );
    const group = new Group();
    const sphere = new Mesh(this.sharedSphereGeo, material);
    group.add(sphere);

    const needsLens =
      kind === BodyKind.BlueGiant ||
      kind === BodyKind.Sun ||
      kind === BodyKind.RedDwarf ||
      kind === BodyKind.WhiteDwarf ||
      kind === BodyKind.NeutronStar ||
      kind === BodyKind.Pulsar ||
      kind === BodyKind.Magnetar ||
      kind === BodyKind.BlackHole ||
      kind === BodyKind.Nebula ||
      kind === BodyKind.Protostar;

    let lensHalo: Mesh | null = null;
    if (needsLens) {
      const haloMat = createLensHaloMaterial(
        entry.accentHex,
        kind === BodyKind.BlackHole,
        lensingBoostUniform,
      );
      lensHalo = new Mesh(this.sharedHaloGeo, haloMat);
      lensHalo.renderOrder = 2;
      group.add(lensHalo);
    }

    let pulsarRig: Group | null = null;
    if (kind === BodyKind.Pulsar || kind === BodyKind.Magnetar) {
      pulsarRig = new Group();
      const beamMat =
        kind === BodyKind.Magnetar
          ? createMagnetarBeamMaterial(this.timeUniform)
          : createPulsarBeamMaterial(this.timeUniform);
      const beamNorth = new Mesh(this.sharedBeamGeo, beamMat);
      const beamSouth = new Mesh(this.sharedBeamGeo, beamMat);
      beamSouth.rotation.x = Math.PI;
      pulsarRig.add(beamNorth);
      pulsarRig.add(beamSouth);
      group.add(pulsarRig);
    }

    let bhRig: Group | null = null;
    let bhIntensityUniform: FloatUniformNode | null = null;
    if (kind === BodyKind.BlackHole) {
      bhRig = new Group();
      bhRig.rotation.set(0.46, 0.28, 0.0);
      bhIntensityUniform = createFloatUniform(1.0);

      const diskMat = createBlackHoleDiskMaterial(this.timeUniform, bhIntensityUniform);
      const diskMesh = new Mesh(this.sharedDiskGeo, diskMat);
      diskMesh.scale.setScalar(13.5);
      diskMesh.renderOrder = 3;
      bhRig.add(diskMesh);

      const jetMat = createBlackHoleJetMaterial(this.timeUniform, bhIntensityUniform);
      const jetNorth = new Mesh(this.sharedJetGeo, jetMat);
      jetNorth.rotation.x = Math.PI / 2;
      jetNorth.scale.set(0.9, 20.0, 0.9);
      jetNorth.renderOrder = 4;

      const jetSouth = new Mesh(this.sharedJetGeo, jetMat);
      jetSouth.rotation.x = -Math.PI / 2;
      jetSouth.scale.set(0.9, 20.0, 0.9);
      jetSouth.renderOrder = 4;

      const jetNorthCore = new Mesh(this.sharedJetGeo, jetMat);
      jetNorthCore.rotation.x = Math.PI / 2;
      jetNorthCore.scale.set(0.36, 22.0, 0.36);
      jetNorthCore.renderOrder = 4;

      const jetSouthCore = new Mesh(this.sharedJetGeo, jetMat);
      jetSouthCore.rotation.x = -Math.PI / 2;
      jetSouthCore.scale.set(0.36, 22.0, 0.36);
      jetSouthCore.renderOrder = 4;

      bhRig.add(jetNorth, jetSouth, jetNorthCore, jetSouthCore);
      group.add(bhRig);
    }

    let planetaryRing: Mesh | null = null;
    if (kind === BodyKind.Saturn || kind === BodyKind.Uranus) {
      const ringGeo =
        kind === BodyKind.Saturn ? this.sharedSaturnRingGeo : this.sharedUranusRingGeo;
      planetaryRing = new Mesh(ringGeo, createPlanetaryRingMaterial(kind));
      planetaryRing.renderOrder = 2;
      group.add(planetaryRing);
    }

    let habitableRing: Mesh | null = null;
    let starLight: PointLight | null = null;
    if (
      kind === BodyKind.BlueGiant ||
      kind === BodyKind.Sun ||
      kind === BodyKind.RedDwarf ||
      kind === BodyKind.Protostar
    ) {
      const intensity =
        kind === BodyKind.BlueGiant
          ? 28
          : kind === BodyKind.Sun
            ? 14
            : kind === BodyKind.RedDwarf
              ? 6
              : 4;
      starLight = new PointLight(entry.accentHex, intensity, 0, 1.5);
      group.add(starLight);
      habitableRing = new Mesh(this.sharedDiskGeo, createHabitableZoneMaterial());
      habitableRing.renderOrder = 1;
      habitableRing.visible = false;
      group.add(habitableRing);
    }

    const trailRingPositions = new Float32Array(TRAIL_CAPACITY * 3);
    const trailOrderedPositions = new Float32Array(TRAIL_CAPACITY * 3);
    const trailOrderedColors = new Float32Array(TRAIL_CAPACITY * 3);
    const accent = new Color(entry.accentHex);
    const trailColorRgb: readonly [number, number, number] = [accent.r, accent.g, accent.b];
    const trailGeo = new BufferGeometry();
    trailGeo.setAttribute('position', new BufferAttribute(trailOrderedPositions, 3));
    trailGeo.setAttribute('color', new BufferAttribute(trailOrderedColors, 3));
    trailGeo.setDrawRange(0, 0);
    const trailMat = new LineBasicMaterial({
      vertexColors: true,
      transparent: true,
      opacity: 0.85,
      blending: AdditiveBlending,
      depthWrite: false,
    });
    const trailLine = new Line(trailGeo, trailMat);
    trailLine.frustumCulled = false;

    this.scene.add(group);
    this.trailGroup.add(trailLine);

    const visual: BodyVisual = {
      id,
      kind,
      group,
      sphere,
      material,
      tempUniform,
      properTimeRateUniform,
      lensingBoostUniform,
      lensHalo,
      pulsarRig,
      bhRig,
      bhIntensityUniform,
      habitableRing,
      planetaryRing,
      starLight,
      trailLine,
      trailRingPositions,
      trailOrderedPositions,
      trailOrderedColors,
      trailColorRgb,
      trailHead: 0,
      trailCount: 0,
      visualSpinRad: 0,
      precessionRad: 0,
    };
    this.bodyVisuals.set(id, visual);
    return visual;
  }

  private disposeVisual(visual: BodyVisual): void {
    this.scene.remove(visual.group);
    this.trailGroup.remove(visual.trailLine);
    visual.material.dispose();
    if (visual.lensHalo !== null) {
      (visual.lensHalo.material as Material).dispose();
    }
    if (visual.habitableRing !== null) {
      (visual.habitableRing.material as Material).dispose();
    }
    if (visual.planetaryRing !== null) {
      (visual.planetaryRing.material as Material).dispose();
    }
    const extraMaterials = new Set<Material>();
    for (const rig of [visual.pulsarRig, visual.bhRig]) {
      if (rig === null) {
        continue;
      }
      for (const child of rig.children) {
        const mat = (child as Mesh).material;
        if (mat !== undefined && !Array.isArray(mat)) {
          extraMaterials.add(mat);
        }
      }
    }
    for (const mat of extraMaterials) {
      mat.dispose();
    }
    visual.trailLine.geometry.dispose();
    (visual.trailLine.material as Material).dispose();
  }

  private syncSpacetimeMesh(
    heights: Float32Array | null,
    ripples: Float32Array | null,
    segments: number,
    halfExtentAu: number,
    centerRel: Vec3Data,
    visible: boolean,
  ): void {
    if (!visible || heights === null || segments < 2) {
      if (this.spacetimeMesh !== null) {
        this.spacetimeMesh.visible = false;
      }
      return;
    }

    if (this.spacetimeMesh === null || this.spacetimeSegments !== segments) {
      if (this.spacetimeMesh !== null) {
        this.scene.remove(this.spacetimeMesh);
        this.spacetimeGeometry?.dispose();
      }
      const geo = new PlaneGeometry(1, 1, segments, segments);
      const rippleBuf = new Float32Array((segments + 1) * (segments + 1));
      const rippleAttr = new BufferAttribute(rippleBuf, 1);
      geo.setAttribute('aRipple', rippleAttr);
      const mat = createSpacetimeFabricMaterial();
      const mesh = new Mesh(geo, mat);
      mesh.frustumCulled = false;
      this.spacetimeGeometry = geo;
      this.spacetimeRippleAttr = rippleAttr;
      this.spacetimeMesh = mesh;
      this.spacetimeSegments = segments;
      this.scene.add(mesh);
    }

    const geo = this.spacetimeGeometry;
    if (geo === null) {
      return;
    }
    const posAttr = geo.getAttribute('position') as BufferAttribute;
    const arr = posAttr.array as Float32Array;
    const rippleArr = (this.spacetimeRippleAttr?.array as Float32Array | undefined) ?? null;
    const side = segments + 1;
    const span = halfExtentAu * 2;
    const step = span / segments;

    for (let iy = 0; iy < side; iy += 1) {
      const y = centerRel.y - halfExtentAu + iy * step;
      for (let ix = 0; ix < side; ix += 1) {
        const x = centerRel.x - halfExtentAu + ix * step;
        const vIdx = iy * side + ix;
        const z = heights[vIdx] ?? 0;
        arr[vIdx * 3] = x;
        arr[vIdx * 3 + 1] = y;
        arr[vIdx * 3 + 2] = z - 0.12;
        if (rippleArr !== null) {
          rippleArr[vIdx] = ripples?.[vIdx] ?? 0;
        }
      }
    }
    posAttr.needsUpdate = true;
    if (this.spacetimeRippleAttr !== null) {
      this.spacetimeRippleAttr.needsUpdate = true;
    }
    this.spacetimeMesh.visible = true;
  }

  private processEvents(
    events: readonly SimEventData[],
    bodiesBuffer: Float32Array,
    bodyIds: Uint32Array,
    focusOriginAu: Vec3Data,
    cameraDistanceAu: number,
  ): void {
    if (events.length === 0) {
      return;
    }
    const displayScale = Math.max(0.002, cameraDistanceAu * 0.08);
    const bodyCount = Math.floor(bodiesBuffer.length / BODY_BUFFER_STRIDE);

    for (const ev of events) {
      if (ev.kind === SimEventKind.Merger) {
        this.spectacles?.triggerMergerFlash(ev.position, ev.value1, displayScale);
      } else if (ev.kind === SimEventKind.StellarEvolution) {
        if (ev.velocity.z > 0.5) {
          this.spectacles?.triggerMergerFlash(ev.position, 0.14, displayScale * 2.0);
        }
      } else {
        this.spectacles?.triggerRochePulse(ev.position, ev.value2, displayScale);
        if (
          this.particleComputeMode === ParticleComputeMode.WebGpuCompute &&
          this.gpuParticles !== null
        ) {
          for (let i = 0; i < bodyCount; i += 1) {
            if (bodyIds[i] === ev.id1) {
              const base = i * BODY_BUFFER_STRIDE;
              this.gpuParticles.spawnTidalStream(
                {
                  x: focusOriginAu.x + (bodiesBuffer[base] ?? 0),
                  y: focusOriginAu.y + (bodiesBuffer[base + 1] ?? 0),
                  z: focusOriginAu.z + (bodiesBuffer[base + 2] ?? 0),
                },
                {
                  x: bodiesBuffer[base + 4] ?? 0,
                  y: bodiesBuffer[base + 5] ?? 0,
                  z: bodiesBuffer[base + 6] ?? 0,
                },
                bodiesBuffer[base + 7] ?? 0,
                ev.position,
                ev.velocity,
                ev.value2,
              );
              break;
            }
          }
        }
      }
    }
  }

  private syncParticles(rawParticles: Float32Array): void {
    if (this.particlePoints === null || this.particleGeometry === null) {
      return;
    }
    const maxCount = Math.floor(this.particlePositions.length / 3);
    const count = Math.min(maxCount, Math.floor(rawParticles.length / PARTICLE_BUFFER_STRIDE));
    for (let i = 0; i < count; i += 1) {
      const src = i * PARTICLE_BUFFER_STRIDE;
      const dst = i * 3;
      const temp = rawParticles[src + 3] ?? 0.2;
      this.particlePositions[dst] = rawParticles[src] ?? 0;
      this.particlePositions[dst + 1] = rawParticles[src + 1] ?? 0;
      this.particlePositions[dst + 2] = rawParticles[src + 2] ?? 0;

      // Ultra-cool Uranus rings (< 0.08) -> pale cyan-silver; Saturn ice -> warm ivory; ejecta -> ember.
      if (temp < 0.075) {
        this.particleColors[dst] = 0.56;
        this.particleColors[dst + 1] = 0.72;
        this.particleColors[dst + 2] = 0.82;
      } else {
        this.particleColors[dst] = 0.78 + temp * 0.22;
        this.particleColors[dst + 1] = 0.84 - temp * 0.34;
        this.particleColors[dst + 2] = 0.94 - temp * 0.7;
      }
    }
    (this.particleGeometry.getAttribute('position') as BufferAttribute).needsUpdate = true;
    (this.particleGeometry.getAttribute('color') as BufferAttribute).needsUpdate = true;
    this.particleGeometry.setDrawRange(0, count);
  }

  public render(input: RenderFrameInput): number {
    if (this.renderer === null || this.contextLost) {
      return 0;
    }
    const dtSec = Math.max(0, Math.min(0.1, input.timeSeconds - this.lastTimeSeconds));
    this.lastTimeSeconds = input.timeSeconds;
    this.timeUniform.value = input.timeSeconds;

    const lensingBoost =
      input.relativityMode === RelativityMode.NewtonianOnly
        ? 0.55
        : Math.min(2.0, 1.0 / Math.sqrt(Math.max(0.08, input.speedOfLightScale)));

    if (input.spaceshipCamera !== null) {
      // Floating origin sits directly at the spaceship cockpit for jitter-free close flybys.
      const cosP = Math.cos(input.spaceshipCamera.pitchRad);
      const sinP = Math.sin(input.spaceshipCamera.pitchRad);
      const dirX = cosP * Math.sin(input.spaceshipCamera.yawRad);
      const dirY = cosP * Math.cos(input.spaceshipCamera.yawRad);
      const dirZ = sinP;
      this.camera.position.set(0, 0, 0);
      this.camera.lookAt(dirX, dirY, dirZ);
    } else {
      // Position orbiting camera relative to floating origin (0, 0, 0).
      const cosP = Math.cos(input.cameraPitchRad);
      const sinP = Math.sin(input.cameraPitchRad);
      const camX = input.cameraDistanceAu * cosP * Math.sin(input.cameraYawRad);
      const camY = -input.cameraDistanceAu * cosP * Math.cos(input.cameraYawRad);
      const camZ = input.cameraDistanceAu * sinP;
      this.camera.position.set(camX, camY, camZ);
      this.camera.lookAt(0, 0, 0);
    }

    const clip = computeCameraClipPlanes(input.cameraDistanceAu, input.spaceshipCamera !== null);
    if (
      Math.abs(clip.near - this.camera.near) / Math.max(1e-7, this.camera.near) > 0.02 ||
      Math.abs(clip.far - this.camera.far) / Math.max(1, this.camera.far) > 0.02
    ) {
      this.camera.near = clip.near;
      this.camera.far = clip.far;
      this.camera.updateProjectionMatrix();
    }
    this.nebulaBackdrop?.position.copy(this.camera.position);
    this.starfield?.position.copy(this.camera.position);

    // Sync active bodies.
    const bodyCount = Math.floor(input.bodiesBuffer.length / BODY_BUFFER_STRIDE);
    const aliveIds = new Set<number>();
    this.selectionRing.visible = false;

    for (let i = 0; i < bodyCount; i += 1) {
      const id = input.bodyIds[i] ?? i;
      const base = i * BODY_BUFFER_STRIDE;
      const rx = input.bodiesBuffer[base] ?? 0;
      const ry = input.bodiesBuffer[base + 1] ?? 0;
      const rz = input.bodiesBuffer[base + 2] ?? 0;
      const physRadius = input.bodiesBuffer[base + 3] ?? 0.01;
      const massSolar = input.bodiesBuffer[base + 7] ?? 1.0;
      const tempK = input.bodiesBuffer[base + 8] ?? 288;
      const properTimeRate = input.bodiesBuffer[base + 9] ?? 1.0;
      const luminositySolar = input.bodiesBuffer[base + 10] ?? 0;
      const kind = Math.round(input.bodiesBuffer[base + 11] ?? 13) as BodyKind;
      const spinPhase = input.bodiesBuffer[base + 12] ?? 0;
      const magTilt = input.bodiesBuffer[base + 13] ?? 0;

      aliveIds.add(id);
      const visual = this.getOrCreateVisual(id, kind);
      const displayR = computeDisplayRadiusAu(
        kind,
        physRadius,
        input.scaleMode,
        input.cameraDistanceAu,
      );

      const bhMassScale =
        kind === BodyKind.BlackHole
          ? Math.min(2.6, Math.max(0.75, Math.pow(Math.max(massSolar, 1.0) / 10.0, 0.32)))
          : 1.0;

      const entry = getCatalogEntry(kind);
      if (Math.abs(entry.spinPeriodDays) > 1e-6 && !input.paused && input.dtDays > 0) {
        const rawOmega = Math.PI * 2 * (input.dtDays / entry.spinPeriodDays);
        const maxDTheta = 0.6 * dtSec;
        const damped = maxDTheta > 0 ? rawOmega / (1 + Math.abs(rawOmega) / maxDTheta) : 0;
        visual.visualSpinRad = (visual.visualSpinRad + damped) % (Math.PI * 2);
        visual.precessionRad =
          (visual.precessionRad + entry.precessionRateRadPerDay * input.dtDays) % (Math.PI * 2);
      }

      visual.group.position.set(rx, ry, rz);
      visual.sphere.scale.setScalar(displayR);
      this.qPrecess.setFromAxisAngle(this.axisZ, visual.precessionRad);
      this.qTilt.setFromAxisAngle(this.axisX, entry.axialTiltRad);
      this.qSpin.setFromAxisAngle(this.axisZ, visual.visualSpinRad);
      visual.sphere.quaternion.copy(this.qPrecess).multiply(this.qTilt).multiply(this.qSpin);
      if (visual.planetaryRing !== null) {
        visual.planetaryRing.scale.setScalar(displayR);
        visual.planetaryRing.quaternion.copy(this.qPrecess).multiply(this.qTilt);
      }
      visual.tempUniform.value = tempK;
      visual.properTimeRateUniform.value = properTimeRate;
      visual.lensingBoostUniform.value = lensingBoost;

      if (visual.lensHalo !== null) {
        visual.lensHalo.visible = input.overlays.showLensing;
        const haloScale =
          kind === BodyKind.BlackHole
            ? displayR * 10.5 * bhMassScale
            : kind === BodyKind.Nebula
              ? displayR * 5.2
              : displayR * 4.4;
        visual.lensHalo.scale.setScalar(haloScale);
        visual.lensHalo.quaternion.copy(this.camera.quaternion);
      }

      if (visual.pulsarRig !== null) {
        visual.pulsarRig.rotation.set(magTilt, 0, spinPhase);
        visual.pulsarRig.scale.setScalar(displayR * 11.0);
      }

      if (visual.bhRig !== null && visual.bhIntensityUniform !== null) {
        visual.bhRig.scale.setScalar(displayR * bhMassScale);
        visual.bhIntensityUniform.value = Math.min(
          2.2,
          0.95 + Math.log10(Math.max(1.0, massSolar)) * 0.45,
        );
      }

      if (visual.habitableRing !== null) {
        const showHz = input.overlays.showHabitableZone && luminositySolar > 1e-4;
        visual.habitableRing.visible = showHz;
        if (showHz) {
          const rOuterAu = 1.37 * Math.sqrt(luminositySolar);
          visual.habitableRing.scale.setScalar(rOuterAu * 2.0);
        }
      }

      // Append trail point into ring buffer, then emit ordered oldest -> newest with tapered glow.
      const idx = visual.trailHead;
      visual.trailRingPositions[idx * 3] = rx;
      visual.trailRingPositions[idx * 3 + 1] = ry;
      visual.trailRingPositions[idx * 3 + 2] = rz;
      visual.trailHead = (idx + 1) % TRAIL_CAPACITY;
      if (visual.trailCount < TRAIL_CAPACITY) {
        visual.trailCount += 1;
      }
      const count = visual.trailCount;
      const oldest = (visual.trailHead - count + TRAIL_CAPACITY) % TRAIL_CAPACITY;
      const denom = Math.max(1, count - 1);
      const [cr, cg, cb] = visual.trailColorRgb;
      for (let k = 0; k < count; k += 1) {
        const src = ((oldest + k) % TRAIL_CAPACITY) * 3;
        const dst = k * 3;
        visual.trailOrderedPositions[dst] = visual.trailRingPositions[src] ?? 0;
        visual.trailOrderedPositions[dst + 1] = visual.trailRingPositions[src + 1] ?? 0;
        visual.trailOrderedPositions[dst + 2] = visual.trailRingPositions[src + 2] ?? 0;
        const fade = Math.pow(k / denom, 1.45);
        visual.trailOrderedColors[dst] = cr * fade;
        visual.trailOrderedColors[dst + 1] = cg * fade;
        visual.trailOrderedColors[dst + 2] = cb * fade;
      }
      const trailAttr = visual.trailLine.geometry.getAttribute('position') as BufferAttribute;
      const trailColorAttr = visual.trailLine.geometry.getAttribute('color') as BufferAttribute;
      trailAttr.needsUpdate = true;
      trailColorAttr.needsUpdate = true;
      visual.trailLine.geometry.setDrawRange(0, count);
      visual.trailLine.visible = input.overlays.showTrails;

      if (input.selectedBodyId === id) {
        this.selectionRing.visible = true;
        this.selectionRing.position.set(rx, ry, rz);
        this.selectionRing.scale.setScalar(displayR);
        this.selectionRing.quaternion.copy(this.camera.quaternion);
      }
    }

    for (const [id, visual] of this.bodyVisuals.entries()) {
      if (!aliveIds.has(id)) {
        this.disposeVisual(visual);
        this.bodyVisuals.delete(id);
      }
    }

    this.syncSpacetimeMesh(
      input.spacetimeHeights,
      input.spacetimeRipples,
      input.spacetimeSegments,
      input.spacetimeHalfExtentAu,
      input.spacetimeCenterRelative,
      input.overlays.showSpacetimeGrid,
    );

    this.processEvents(
      input.events,
      input.bodiesBuffer,
      input.bodyIds,
      input.focusOriginAu,
      input.cameraDistanceAu,
    );
    this.spectacles?.update(
      dtSec,
      input.focusOriginAu,
      this.camera.quaternion,
      input.cameraDistanceAu,
    );

    if (
      this.particleComputeMode === ParticleComputeMode.WebGpuCompute &&
      this.gpuParticles !== null
    ) {
      const ok = this.gpuParticles.syncBodiesAndStep(
        this.renderer,
        input.bodiesBuffer,
        input.focusOriginAu,
        input.dtDays,
        input.paused,
        input.cameraDistanceAu,
      );
      if (!ok) {
        this.particleComputeMode = ParticleComputeMode.CpuWasmSimd;
        if (this.particlePoints !== null) {
          this.particlePoints.visible = true;
        }
        this.syncParticles(input.particlesBuffer);
      }
    } else {
      if (this.particlePoints !== null) {
        this.particlePoints.visible = true;
      }
      this.syncParticles(input.particlesBuffer);
    }

    if (input.previewWorldPoints !== null && input.previewWorldPoints.length >= 6) {
      const count = Math.floor(input.previewWorldPoints.length / 3);
      const rel = new Float32Array(count * 3);
      for (let i = 0; i < count; i += 1) {
        rel[i * 3] = (input.previewWorldPoints[i * 3] ?? 0) - input.focusOriginAu.x;
        rel[i * 3 + 1] = (input.previewWorldPoints[i * 3 + 1] ?? 0) - input.focusOriginAu.y;
        rel[i * 3 + 2] = (input.previewWorldPoints[i * 3 + 2] ?? 0) - input.focusOriginAu.z;
      }
      this.previewGeometry.setAttribute('position', new BufferAttribute(rel, 3));
      this.previewMaterial.color.setHex(input.previewColorHex);
      this.previewLine.visible = true;
    } else {
      this.previewLine.visible = false;
    }

    if (input.placementGhost !== null) {
      const entry = getCatalogEntry(input.placementGhost.kind);
      const ghostPos = input.placementGhost.positionAu;
      this.ghostMesh.position.set(
        ghostPos.x - input.focusOriginAu.x,
        ghostPos.y - input.focusOriginAu.y,
        ghostPos.z - input.focusOriginAu.z,
      );
      this.ghostMaterial.color.set(entry.accentHex);
      const displayR = computeDisplayRadiusAu(
        input.placementGhost.kind,
        entry.exhibitRadiusAu * 0.1,
        input.scaleMode,
        input.cameraDistanceAu,
      );
      this.ghostMesh.scale.setScalar(displayR);
      this.ghostMesh.visible = true;
    } else {
      this.ghostMesh.visible = false;
    }

    void this.renderer.render(this.scene, this.camera);
    return this.renderer.info.render.calls;
  }

  public projectBodyLabels(
    bodiesBuffer: Float32Array,
    bodyIds: Uint32Array,
    scaleMode: VisualScaleMode = VisualScaleMode.Exhibit,
    selectedBodyId: number | null = null,
    followedBodyId: number | null = null,
  ): ProjectedBodyLabel[] {
    if (this.canvas === null) {
      return [];
    }
    const w = this.width;
    const h = this.height;
    if (w <= 0 || h <= 0) {
      return [];
    }
    const bodyCount = Math.floor(bodiesBuffer.length / BODY_BUFFER_STRIDE);
    const halfFovRad = (this.camera.fov * Math.PI) / 360;
    const focalPx = h / (2 * Math.tan(Math.max(0.05, halfFovRad)));
    const candidates: LabelCandidate[] = [];

    for (let i = 0; i < bodyCount; i += 1) {
      const base = i * BODY_BUFFER_STRIDE;
      const rx = bodiesBuffer[base] ?? 0;
      const ry = bodiesBuffer[base + 1] ?? 0;
      const rz = bodiesBuffer[base + 2] ?? 0;
      const radiusAu = bodiesBuffer[base + 3] ?? 0;
      const massSolar = bodiesBuffer[base + 7] ?? 0;
      const tempK = bodiesBuffer[base + 8] ?? 0;
      const kind = Math.round(bodiesBuffer[base + 11] ?? 13) as BodyKind;

      this.tempVec.set(rx, ry, rz);
      const camDistAu = Math.sqrt(
        Math.max(this.tempVec.distanceToSquared(this.camera.position), 1e-12),
      );
      this.tempVec.project(this.camera);
      if (this.tempVec.z < -1 || this.tempVec.z > 1) {
        continue;
      }
      const screenX = (this.tempVec.x * 0.5 + 0.5) * w;
      const screenY = (-this.tempVec.y * 0.5 + 0.5) * h;
      if (screenX < 24 || screenX > w - 24 || screenY < 56 || screenY > h - 96) {
        continue;
      }
      const displayRadiusAu = computeDisplayRadiusAu(kind, radiusAu, scaleMode, camDistAu);
      const screenRadiusPx = (displayRadiusAu / camDistAu) * focalPx;
      const entry = getCatalogEntry(kind);
      const massLabel =
        massSolar >= 0.01
          ? `${massSolar.toFixed(1)} M☉`
          : massSolar > 0
            ? `${(massSolar / 3.003_489_6e-6).toFixed(1)} M⊕`
            : 'probe';
      candidates.push({
        id: bodyIds[i] ?? i,
        kind,
        name: entry.name,
        shortName: entry.shortName,
        massLabel,
        tempK: Math.round(tempK),
        accentHex: entry.accentHex,
        habitable: kind === BodyKind.Earth && tempK >= 273 && tempK <= 373,
        rx,
        ry,
        rz,
        massSolar,
        camDistAu,
        screenX,
        screenY,
        screenRadiusPx,
      });
    }

    return filterProjectedLabels(candidates, selectedBodyId, followedBodyId, 16).map((item) => ({
      id: item.candidate.id,
      name: item.candidate.name,
      shortName: item.candidate.shortName,
      massLabel: item.candidate.massLabel,
      tempK: item.candidate.tempK,
      accentHex: item.candidate.accentHex,
      habitable: item.candidate.habitable,
      detailLevel: item.detailLevel,
      significance: item.significance,
      xPx: item.candidate.screenX,
      yPx: item.candidate.screenY,
    }));
  }

  /**
   * Projects all visible celestial bodies into canvas-relative CSS pixel coordinates and
   * screen-space radii for object picking and Bug Smasher visual/marquee capture.
   */
  public projectBodiesToScreen(
    bodiesBuffer: Float32Array,
    bodyIds: Uint32Array,
    focusOriginAu: Vec3Data,
    scaleMode: VisualScaleMode,
  ): ProjectedBodyBounds[] {
    if (this.canvas === null) {
      return [];
    }
    const w = this.width;
    const h = this.height;
    if (w <= 0 || h <= 0) {
      return [];
    }
    const bodyCount = Math.floor(bodiesBuffer.length / BODY_BUFFER_STRIDE);
    if (bodyCount === 0) {
      return [];
    }

    // Identify dominant attractor (highest mass) for instantaneous Keplerian orbit classification.
    let dominantIdx = -1;
    let dominantMass = -1;
    for (let i = 0; i < bodyCount; i += 1) {
      const mass = bodiesBuffer[i * BODY_BUFFER_STRIDE + 7] ?? 0;
      if (mass > dominantMass) {
        dominantMass = mass;
        dominantIdx = i;
      }
    }

    const domBase = dominantIdx >= 0 ? dominantIdx * BODY_BUFFER_STRIDE : 0;
    const domRx = dominantIdx >= 0 ? (bodiesBuffer[domBase] ?? 0) : 0;
    const domRy = dominantIdx >= 0 ? (bodiesBuffer[domBase + 1] ?? 0) : 0;
    const domRz = dominantIdx >= 0 ? (bodiesBuffer[domBase + 2] ?? 0) : 0;
    const domVx = dominantIdx >= 0 ? (bodiesBuffer[domBase + 4] ?? 0) : 0;
    const domVy = dominantIdx >= 0 ? (bodiesBuffer[domBase + 5] ?? 0) : 0;
    const domVz = dominantIdx >= 0 ? (bodiesBuffer[domBase + 6] ?? 0) : 0;

    const G_AU = 2.959_122_082_855_911e-4;
    const halfFovRad = (this.camera.fov * Math.PI) / 360;
    const focalPx = h / (2 * Math.tan(Math.max(0.05, halfFovRad)));

    const items: Array<{ distSq: number; body: ProjectedBodyBounds }> = [];

    for (let i = 0; i < bodyCount; i += 1) {
      const base = i * BODY_BUFFER_STRIDE;
      const rx = bodiesBuffer[base] ?? 0;
      const ry = bodiesBuffer[base + 1] ?? 0;
      const rz = bodiesBuffer[base + 2] ?? 0;
      const radiusAu = bodiesBuffer[base + 3] ?? 0;
      const vx = bodiesBuffer[base + 4] ?? 0;
      const vy = bodiesBuffer[base + 5] ?? 0;
      const vz = bodiesBuffer[base + 6] ?? 0;
      const massSolar = bodiesBuffer[base + 7] ?? 0;
      const effectiveTempK = bodiesBuffer[base + 8] ?? 0;
      const properTimeRate = bodiesBuffer[base + 9] ?? 1;
      const kind = Math.round(bodiesBuffer[base + 11] ?? 13) as BodyKind;

      this.tempVec.set(rx, ry, rz);
      const distSq = this.tempVec.distanceToSquared(this.camera.position);
      const camDist = Math.sqrt(Math.max(distSq, 1e-12));
      this.tempVec.project(this.camera);
      if (this.tempVec.z < -1 || this.tempVec.z > 1) {
        continue;
      }

      const canvasX = (this.tempVec.x * 0.5 + 0.5) * w;
      const canvasY = (-this.tempVec.y * 0.5 + 0.5) * h;
      const displayRadiusAu = computeDisplayRadiusAu(kind, radiusAu, scaleMode, camDist);
      const rawRadiusPx = (displayRadiusAu / camDist) * focalPx;
      const screenRadiusPx = Math.max(14, Math.min(96, rawRadiusPx));

      if (
        canvasX + screenRadiusPx < 0 ||
        canvasX - screenRadiusPx > w ||
        canvasY + screenRadiusPx < 0 ||
        canvasY - screenRadiusPx > h
      ) {
        continue;
      }

      let orbitClassification = OrbitClassification.FreeSpace;
      if (i !== dominantIdx && dominantMass > 0) {
        const dx = rx - domRx;
        const dy = ry - domRy;
        const dz = rz - domRz;
        const r = Math.hypot(dx, dy, dz);
        if (r > 1e-9) {
          const dvx = vx - domVx;
          const dvy = vy - domVy;
          const dvz = vz - domVz;
          const vSq = dvx * dvx + dvy * dvy + dvz * dvz;
          const mu = G_AU * (dominantMass + massSolar);
          const specificEnergy = 0.5 * vSq - mu / r;
          if (specificEnergy >= 0) {
            orbitClassification = OrbitClassification.EscapeTrajectory;
          } else {
            const rDotV = dx * dvx + dy * dvy + dz * dvz;
            const c1 = vSq - mu / r;
            const ex = (c1 * dx - rDotV * dvx) / mu;
            const ey = (c1 * dy - rDotV * dvy) / mu;
            const ez = (c1 * dz - rDotV * dvz) / mu;
            const ecc = Math.hypot(ex, ey, ez);
            orbitClassification =
              ecc < 0.08 ? OrbitClassification.StableCircular : OrbitClassification.BoundEllipse;
          }
        }
      }

      const entry = getCatalogEntry(kind);
      items.push({
        distSq,
        body: {
          id: bodyIds[i] ?? i,
          kind,
          name: entry.name,
          shortName: entry.shortName,
          massSolar,
          radiusAu,
          positionAu: {
            x: rx + focusOriginAu.x,
            y: ry + focusOriginAu.y,
            z: rz + focusOriginAu.z,
          },
          velocityAuDay: { x: vx, y: vy, z: vz },
          effectiveTempK,
          properTimeRate,
          orbitClassification,
          canvasX,
          canvasY,
          screenRadiusPx,
        },
      });
    }

    items.sort((a, b) => a.distSq - b.distSq);
    return items.map((item) => item.body);
  }

  public dispose(): void {
    this.disposed = true;
    this.detachContextListeners?.();
    this.detachContextListeners = null;
    this.contextCallbacks = null;
    for (const visual of this.bodyVisuals.values()) {
      this.disposeVisual(visual);
    }
    this.bodyVisuals.clear();
    this.sharedSphereGeo.dispose();
    this.sharedHaloGeo.dispose();
    this.sharedBeamGeo.dispose();
    this.sharedDiskGeo.dispose();
    this.sharedJetGeo.dispose();
    this.sharedSelectionGeo.dispose();
    this.sharedSaturnRingGeo.dispose();
    this.sharedUranusRingGeo.dispose();
    this.previewGeometry.dispose();
    this.previewMaterial.dispose();
    this.ghostMaterial.dispose();
    this.spacetimeGeometry?.dispose();
    this.spacetimeRippleAttr = null;
    this.particleGeometry?.dispose();
    this.gpuParticles?.dispose();
    this.gpuParticles = null;
    this.spectacles?.dispose();
    this.spectacles = null;
    disposePlanetTextureSet(this.planetTextures);
    this.planetTextures = {};
    if (this.starfield !== null) {
      this.starfield.geometry.dispose();
      (this.starfield.material as Material).dispose();
      this.starfield = null;
    }
    if (this.nebulaBackdrop !== null) {
      this.nebulaBackdrop.geometry.dispose();
      (this.nebulaBackdrop.material as Material).dispose();
      this.nebulaBackdrop = null;
    }
    void this.renderer?.dispose();
    if (
      this.canvas !== null &&
      this.container !== null &&
      this.canvas.parentElement === this.container
    ) {
      this.container.removeChild(this.canvas);
    }
    this.canvas = null;
    this.renderer = null;
  }
}
