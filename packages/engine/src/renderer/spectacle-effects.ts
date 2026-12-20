import type { Mesh, Quaternion } from 'three/webgpu';
import { Mesh as ThreeMesh, PlaneGeometry } from 'three/webgpu';
import type { Vec3Data } from '../domain/types.js';
import {
  createFloatUniform,
  createShockwaveMaterial,
  type FloatUniformNode,
} from './tsl-materials.js';

export interface SpectacleSlotState {
  active: boolean;
  isRoche: boolean;
  ageSec: number;
  durationSec: number;
  baseRadiusAu: number;
  maxRadiusAu: number;
  worldX: number;
  worldY: number;
  worldZ: number;
}

/**
 * Pure per-frame slot advancement helper (returns normalized progress in `[0, 1]` or `-1` when expired).
 */
export function advanceSpectacleSlot(slot: SpectacleSlotState, dtSec: number): number {
  if (!slot.active) {
    return -1;
  }
  slot.ageSec += Math.max(0, dtSec);
  if (slot.ageSec >= slot.durationSec) {
    slot.active = false;
    return -1;
  }
  return Math.min(1, Math.max(0, slot.ageSec / slot.durationSec));
}

interface SpectaclePoolItem {
  readonly mesh: Mesh;
  readonly progressUniform: FloatUniformNode;
  readonly isRocheUniform: FloatUniformNode;
  readonly state: SpectacleSlotState;
}

const POOL_SIZE = 24;

/**
 * Pre-allocated additive billboard pool for transient cosmic merger fireballs
 * and Roche tidal disruption pulses (zero runtime allocations or GC spikes).
 */
export class SpectacleEffects {
  private readonly sharedGeo = new PlaneGeometry(1, 1);
  private readonly items: SpectaclePoolItem[] = [];
  private cursor = 0;

  public constructor(sceneAdd: (mesh: Mesh) => void, timeUniform?: FloatUniformNode) {
    for (let i = 0; i < POOL_SIZE; i += 1) {
      const progressUniform = createFloatUniform(0);
      const isRocheUniform = createFloatUniform(0);
      const mat = createShockwaveMaterial(progressUniform, isRocheUniform, timeUniform);
      const mesh = new ThreeMesh(this.sharedGeo, mat);
      mesh.visible = false;
      mesh.frustumCulled = false;
      mesh.renderOrder = 6;
      sceneAdd(mesh);

      this.items.push({
        mesh,
        progressUniform,
        isRocheUniform,
        state: {
          active: false,
          isRoche: false,
          ageSec: 0,
          durationSec: 1.2,
          baseRadiusAu: 0.05,
          maxRadiusAu: 0.4,
          worldX: 0,
          worldY: 0,
          worldZ: 0,
        },
      });
    }
  }

  private nextSlot(): SpectaclePoolItem {
    const slot = this.items[this.cursor] as SpectaclePoolItem;
    this.cursor = (this.cursor + 1) % this.items.length;
    return slot;
  }

  public triggerMergerFlash(worldPos: Vec3Data, impactEnergy: number, displayScale: number): void {
    const slot = this.nextSlot();
    const energyFactor = Math.min(2.2, 1.0 + Math.sqrt(Math.max(0, impactEnergy)) * 12);
    slot.state.active = true;
    slot.state.isRoche = false;
    slot.state.ageSec = 0;
    slot.state.durationSec = 1.85;
    slot.state.baseRadiusAu = Math.max(displayScale * 0.28, 1e-4);
    slot.state.maxRadiusAu = Math.max(displayScale * 3.0 * energyFactor, 2e-3);
    slot.state.worldX = worldPos.x;
    slot.state.worldY = worldPos.y;
    slot.state.worldZ = worldPos.z;
    slot.isRocheUniform.value = 0;
    slot.progressUniform.value = 0;
    slot.mesh.visible = true;
  }

  public triggerRochePulse(worldPos: Vec3Data, rocheRadiusAu: number, displayScale: number): void {
    const slot = this.nextSlot();
    slot.state.active = true;
    slot.state.isRoche = true;
    slot.state.ageSec = 0;
    slot.state.durationSec = 1.2;
    slot.state.baseRadiusAu = Math.max(rocheRadiusAu * 1.1, displayScale * 0.22, 1e-4);
    slot.state.maxRadiusAu = Math.max(rocheRadiusAu * 3.8, displayScale * 1.75, 1e-3);
    slot.state.worldX = worldPos.x;
    slot.state.worldY = worldPos.y;
    slot.state.worldZ = worldPos.z;
    slot.isRocheUniform.value = 1;
    slot.progressUniform.value = 0;
    slot.mesh.visible = true;
  }

  public update(
    dtSec: number,
    focusOriginAu: Vec3Data,
    cameraQuaternion: Quaternion,
    cameraDistanceAu: number,
  ): void {
    const minVisibleDiameter = Math.max(1e-4, cameraDistanceAu * 0.08);
    for (const item of this.items) {
      const progress = advanceSpectacleSlot(item.state, dtSec);
      if (progress < 0) {
        item.mesh.visible = false;
        continue;
      }
      const easeOut = 1 - Math.pow(1 - progress, 2.2);
      const radius =
        item.state.baseRadiusAu + (item.state.maxRadiusAu - item.state.baseRadiusAu) * easeOut;
      const diameter = Math.max(radius * 2, minVisibleDiameter * (0.6 + easeOut * 2.2));
      item.mesh.position.set(
        item.state.worldX - focusOriginAu.x,
        item.state.worldY - focusOriginAu.y,
        item.state.worldZ - focusOriginAu.z,
      );
      item.mesh.scale.setScalar(diameter);
      item.mesh.quaternion.copy(cameraQuaternion);
      item.progressUniform.value = progress;
      item.mesh.visible = true;
    }
  }

  public clear(): void {
    for (const item of this.items) {
      item.state.active = false;
      item.mesh.visible = false;
    }
  }

  public dispose(): void {
    for (const item of this.items) {
      item.mesh.parent?.remove(item.mesh);
      if (Array.isArray(item.mesh.material)) {
        for (const m of item.mesh.material) {
          m.dispose();
        }
      } else {
        item.mesh.material.dispose();
      }
    }
    this.sharedGeo.dispose();
  }
}
