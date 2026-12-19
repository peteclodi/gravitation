import type { SpaceshipRadarContact, SpaceshipTelemetry, Vec3Data } from '../domain/types.js';

const AU_KM = 149_597_870.7;
const G_AU_MSUN_DAY = 2.959_122_082_855_911e-4;
const C_AU_PER_DAY = 173.144_632_684_669_3;
const DEFAULT_CRUISE_AU_S = 0.5;
const MIN_CRUISE_AU_S = 1e-4;
const MAX_CRUISE_AU_S = 5.0;
const MIN_PITCH_RAD = -1.48;
const MAX_PITCH_RAD = 1.48;

export interface SpaceshipObstacle {
  readonly id: number;
  readonly name: string;
  readonly shortName?: string;
  readonly accentHex?: string;
  readonly massSolar?: number;
  readonly position: Vec3Data;
  readonly safeRadiusAu: number;
}

export interface SpaceshipCollisionResult {
  readonly position: Vec3Data;
  readonly velocity: Vec3Data;
  readonly collisionShieldActive: boolean;
  readonly shieldedBodyName: string | null;
  readonly nearestBodyName: string | null;
  readonly nearestDistanceAu: number | null;
}

/**
 * Pure collision-prevention solver that keeps the spaceship strictly outside every celestial
 * body's safety shell while preserving smooth tangential glide around objects.
 */
export function resolveSpaceshipCollision(
  position: Vec3Data,
  velocity: Vec3Data,
  obstacles: readonly SpaceshipObstacle[],
): SpaceshipCollisionResult {
  let px = position.x;
  let py = position.y;
  let pz = position.z;
  let vx = velocity.x;
  let vy = velocity.y;
  let vz = velocity.z;

  let collisionShieldActive = false;
  let shieldedBodyName: string | null = null;
  let nearestBodyName: string | null = null;
  let nearestDistanceAu: number | null = null;

  for (const obs of obstacles) {
    let dx = px - obs.position.x;
    let dy = py - obs.position.y;
    let dz = pz - obs.position.z;
    let dist = Math.hypot(dx, dy, dz);

    if (nearestDistanceAu === null || dist < nearestDistanceAu) {
      nearestDistanceAu = dist;
      nearestBodyName = obs.name;
    }

    if (dist < obs.safeRadiusAu) {
      if (dist < 1e-12) {
        dx = 0;
        dy = -1;
        dz = 0;
        dist = 1;
      }
      const nx = dx / dist;
      const ny = dy / dist;
      const nz = dz / dist;

      // Push ship cleanly onto the safety shell surface.
      px = obs.position.x + nx * obs.safeRadiusAu;
      py = obs.position.y + ny * obs.safeRadiusAu;
      pz = obs.position.z + nz * obs.safeRadiusAu;

      // Strip inward radial velocity so the ship glides tangentially without penetrating.
      const vDotN = vx * nx + vy * ny + vz * nz;
      if (vDotN < 0) {
        vx -= vDotN * nx;
        vy -= vDotN * ny;
        vz -= vDotN * nz;
      }

      collisionShieldActive = true;
      shieldedBodyName = obs.name;
      nearestDistanceAu = obs.safeRadiusAu;
      nearestBodyName = obs.name;
    }
  }

  return {
    position: { x: px, y: py, z: pz },
    velocity: { x: vx, y: vy, z: vz },
    collisionShieldActive,
    shieldedBodyName,
    nearestBodyName,
    nearestDistanceAu,
  };
}

/**
 * First-person spaceship flight controller with collision prevention shields,
 * keyboard (`WASD` + `Q/E` + `Space` + `Shift` + `X` brake), pointer look, and touch thrust.
 */
export class SpaceshipController {
  private position: Vec3Data = { x: 0, y: -12, z: 6 };
  private velocity: Vec3Data = { x: 0, y: 0, z: 0 };
  private yawRad = 0;
  private pitchRad = -0.35;
  private cruiseSpeedAuPerSec = DEFAULT_CRUISE_AU_S;
  private active = false;

  private readonly keys = new Set<string>();
  private virtualForward = 0;
  private virtualStrafe = 0;
  private virtualVertical = 0;

  private lookPointerId: number | null = null;
  private lastLookX = 0;
  private lastLookY = 0;
  private invertControls = false;
  private boundElement: HTMLElement | null = null;

  public isInvertControls(): boolean {
    return this.invertControls;
  }

  public setInvertControls(invert: boolean): void {
    this.invertControls = invert;
  }

  public isActive(): boolean {
    return this.active;
  }

  public getPosition(): Vec3Data {
    return { ...this.position };
  }

  public getCameraOrientation(): { readonly yawRad: number; readonly pitchRad: number } {
    return { yawRad: this.yawRad, pitchRad: this.pitchRad };
  }

  public getCruiseSpeedAuPerSec(): number {
    return this.cruiseSpeedAuPerSec;
  }

  public setCruiseSpeedAuPerSec(speed: number): void {
    if (!Number.isFinite(speed)) {
      return;
    }
    this.cruiseSpeedAuPerSec = Math.min(MAX_CRUISE_AU_S, Math.max(MIN_CRUISE_AU_S, speed));
  }

  public setVirtualThrust(forward: number, strafe: number, vertical: number): void {
    this.virtualForward = Math.max(-1, Math.min(1, forward));
    this.virtualStrafe = Math.max(-1, Math.min(1, strafe));
    this.virtualVertical = Math.max(-1, Math.min(1, vertical));
  }

  public brake(): void {
    this.velocity = { x: 0, y: 0, z: 0 };
  }

  public enterFromOrbitCamera(
    focusOriginAu: Vec3Data,
    distanceAu: number,
    yawRad: number,
    pitchRad: number,
  ): void {
    const cosP = Math.cos(pitchRad);
    const sinP = Math.sin(pitchRad);
    const camX = focusOriginAu.x + distanceAu * cosP * Math.sin(yawRad);
    const camY = focusOriginAu.y - distanceAu * cosP * Math.cos(yawRad);
    const camZ = focusOriginAu.z + distanceAu * sinP;
    this.position = { x: camX, y: camY, z: camZ };
    this.velocity = { x: 0, y: 0, z: 0 };
    this.facePoint(focusOriginAu);
    this.active = true;
  }

  public exit(): void {
    this.active = false;
    this.keys.clear();
    this.virtualForward = 0;
    this.virtualStrafe = 0;
    this.virtualVertical = 0;
    this.velocity = { x: 0, y: 0, z: 0 };
    this.lookPointerId = null;
  }

  public facePoint(target: Vec3Data): void {
    const dx = target.x - this.position.x;
    const dy = target.y - this.position.y;
    const dz = target.z - this.position.z;
    const horiz = Math.hypot(dx, dy);
    if (horiz < 1e-12 && Math.abs(dz) < 1e-12) {
      return;
    }
    this.yawRad = Math.atan2(dx, dy);
    this.pitchRad = Math.min(MAX_PITCH_RAD, Math.max(MIN_PITCH_RAD, Math.atan2(dz, horiz)));
  }

  public warpNearTarget(targetPos: Vec3Data, standoffAu: number): void {
    const dx = this.position.x - targetPos.x;
    const dy = this.position.y - targetPos.y;
    const dz = this.position.z - targetPos.z;
    const len = Math.hypot(dx, dy, dz);
    const nx = len > 1e-9 ? dx / len : 0;
    const ny = len > 1e-9 ? dy / len : -1;
    const nz = len > 1e-9 ? dz / len : 0.25;
    const nLen = Math.hypot(nx, ny, nz);
    this.position = {
      x: targetPos.x + (nx / nLen) * standoffAu,
      y: targetPos.y + (ny / nLen) * standoffAu,
      z: targetPos.z + (nz / nLen) * standoffAu,
    };
    this.velocity = { x: 0, y: 0, z: 0 };
    this.facePoint(targetPos);
  }

  public bind(element: HTMLElement): void {
    this.unbind();
    this.boundElement = element;
    element.addEventListener('pointerdown', this.handlePointerDown);
    element.addEventListener('pointermove', this.handlePointerMove);
    element.addEventListener('pointerup', this.handlePointerUp);
    element.addEventListener('pointercancel', this.handlePointerUp);
    element.addEventListener('wheel', this.handleWheel, { passive: false });
    window.addEventListener('keydown', this.handleKeyDown);
    window.addEventListener('keyup', this.handleKeyUp);
  }

  public unbind(): void {
    if (this.boundElement !== null) {
      this.boundElement.removeEventListener('pointerdown', this.handlePointerDown);
      this.boundElement.removeEventListener('pointermove', this.handlePointerMove);
      this.boundElement.removeEventListener('pointerup', this.handlePointerUp);
      this.boundElement.removeEventListener('pointercancel', this.handlePointerUp);
      this.boundElement.removeEventListener('wheel', this.handleWheel);
      this.boundElement = null;
    }
    window.removeEventListener('keydown', this.handleKeyDown);
    window.removeEventListener('keyup', this.handleKeyUp);
    this.keys.clear();
  }

  private readonly handleKeyDown = (event: KeyboardEvent): void => {
    if (!this.active) {
      return;
    }
    const target = event.target as HTMLElement | null;
    if (
      target !== null &&
      (target.tagName === 'INPUT' || target.tagName === 'SELECT' || target.tagName === 'TEXTAREA')
    ) {
      return;
    }
    if (event.code === 'KeyX') {
      this.brake();
      return;
    }
    if (event.code === 'Space') {
      event.preventDefault();
    }
    this.keys.add(event.code);
  };

  private readonly handleKeyUp = (event: KeyboardEvent): void => {
    this.keys.delete(event.code);
  };

  private readonly handlePointerDown = (event: PointerEvent): void => {
    if (!this.active) {
      return;
    }
    this.lookPointerId = event.pointerId;
    this.lastLookX = event.clientX;
    this.lastLookY = event.clientY;
  };

  private readonly handlePointerMove = (event: PointerEvent): void => {
    if (!this.active || this.lookPointerId !== event.pointerId) {
      return;
    }
    const dx = event.clientX - this.lastLookX;
    const dy = event.clientY - this.lastLookY;
    this.lastLookX = event.clientX;
    this.lastLookY = event.clientY;
    this.yawRad += dx * 0.0045;
    const pitchDelta = (this.invertControls ? 1 : -1) * dy * 0.0045;
    this.pitchRad = Math.min(MAX_PITCH_RAD, Math.max(MIN_PITCH_RAD, this.pitchRad + pitchDelta));
  };

  private readonly handlePointerUp = (event: PointerEvent): void => {
    if (this.lookPointerId === event.pointerId) {
      this.lookPointerId = null;
    }
  };

  private readonly handleWheel = (event: WheelEvent): void => {
    if (!this.active) {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    const factor = Math.exp(-Math.sign(event.deltaY) * 0.16);
    this.setCruiseSpeedAuPerSec(this.cruiseSpeedAuPerSec * factor);
  };

  public step(dtSec: number, obstacles: readonly SpaceshipObstacle[]): SpaceshipTelemetry {
    const yawDeg = ((((this.yawRad * 180) / Math.PI) % 360) + 360) % 360;
    const pitchDeg = (this.pitchRad * 180) / Math.PI;
    if (!this.active) {
      return {
        active: false,
        speedKmS: 0,
        speedAuPerSec: 0,
        cruiseSpeedAuPerSec: this.cruiseSpeedAuPerSec,
        yawDeg,
        pitchDeg,
        localTimeDilation: 1,
        nearestBodyName: null,
        nearestDistanceKm: null,
        collisionShieldActive: false,
        shieldedBodyName: null,
        radarContacts: [],
      };
    }

    const fwdInput =
      (this.keys.has('KeyW') || this.keys.has('ArrowUp') ? 1 : 0) -
      (this.keys.has('KeyS') || this.keys.has('ArrowDown') ? 1 : 0) +
      this.virtualForward;
    const strafeInput =
      (this.keys.has('KeyD') || this.keys.has('ArrowRight') ? 1 : 0) -
      (this.keys.has('KeyA') || this.keys.has('ArrowLeft') ? 1 : 0) +
      this.virtualStrafe;
    const vertInput =
      (this.keys.has('KeyE') || this.keys.has('Space') ? 1 : 0) -
      (this.keys.has('KeyQ') ? 1 : 0) +
      this.virtualVertical;

    const boost = this.keys.has('ShiftLeft') || this.keys.has('ShiftRight') ? 4.0 : 1.0;
    const targetSpeed = this.cruiseSpeedAuPerSec * boost;

    const cosP = Math.cos(this.pitchRad);
    const sinP = Math.sin(this.pitchRad);
    const fwdX = cosP * Math.sin(this.yawRad);
    const fwdY = cosP * Math.cos(this.yawRad);
    const fwdZ = sinP;
    const rightX = Math.cos(this.yawRad);
    const rightY = -Math.sin(this.yawRad);

    const desiredVx = (fwdX * fwdInput + rightX * strafeInput) * targetSpeed;
    const desiredVy = (fwdY * fwdInput + rightY * strafeInput) * targetSpeed;
    const desiredVz = (fwdZ * fwdInput + vertInput) * targetSpeed;

    const blend = Math.min(1, dtSec * 5.0);
    const nextVel: Vec3Data = {
      x: this.velocity.x + (desiredVx - this.velocity.x) * blend,
      y: this.velocity.y + (desiredVy - this.velocity.y) * blend,
      z: this.velocity.z + (desiredVz - this.velocity.z) * blend,
    };
    const nextPos: Vec3Data = {
      x: this.position.x + nextVel.x * dtSec,
      y: this.position.y + nextVel.y * dtSec,
      z: this.position.z + nextVel.z * dtSec,
    };

    const resolved = resolveSpaceshipCollision(nextPos, nextVel, obstacles);
    this.position = resolved.position;
    this.velocity = resolved.velocity;

    const speedAuS = Math.hypot(this.velocity.x, this.velocity.y, this.velocity.z);
    // Build horizontal radar contacts + local Schwarzschild gravitational time dilation.
    const c2 = C_AU_PER_DAY * C_AU_PER_DAY;
    let gravPotSum = 0;
    const rawContacts: SpaceshipRadarContact[] = [];
    for (const obs of obstacles) {
      const dx = obs.position.x - this.position.x;
      const dy = obs.position.y - this.position.y;
      const dz = obs.position.z - this.position.z;
      const distAu = Math.hypot(dx, dy, dz);
      if (obs.massSolar !== undefined && obs.massSolar > 0 && distAu > 1e-9) {
        gravPotSum += (2 * G_AU_MSUN_DAY * obs.massSolar) / (c2 * distAu);
      }
      rawContacts.push({
        id: obs.id,
        shortName: obs.shortName ?? obs.name,
        accentHex: obs.accentHex ?? '#56f0ff',
        relRight: dx * rightX + dy * rightY,
        relForward: dx * Math.sin(this.yawRad) + dy * Math.cos(this.yawRad),
        distAu,
      });
    }
    rawContacts.sort((a, b) => a.distAu - b.distAu);
    const localTimeDilation = Math.sqrt(Math.max(0.01, 1 - gravPotSum));

    return {
      active: true,
      speedKmS: speedAuS * AU_KM,
      speedAuPerSec: speedAuS,
      cruiseSpeedAuPerSec: this.cruiseSpeedAuPerSec,
      yawDeg,
      pitchDeg,
      localTimeDilation,
      nearestBodyName: resolved.nearestBodyName,
      nearestDistanceKm:
        resolved.nearestDistanceAu !== null ? resolved.nearestDistanceAu * AU_KM : null,
      collisionShieldActive: resolved.collisionShieldActive,
      shieldedBodyName: resolved.shieldedBodyName,
      radarContacts: rawContacts.slice(0, 12),
    };
  }
}
