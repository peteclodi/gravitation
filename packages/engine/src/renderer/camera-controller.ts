import type { CameraState, Vec3Data } from '../domain/types.js';

export interface PointerGestureHandlers {
  readonly onPrimaryDown?: (clientX: number, clientY: number, shiftKey: boolean) => void;
  readonly onPrimaryMove?: (clientX: number, clientY: number) => void;
  readonly onPrimaryUp?: (clientX: number, clientY: number) => void;
  readonly onPrimaryCancel?: () => void;
  readonly onPrimaryHover?: (clientX: number, clientY: number) => void;
  readonly onWheelZoom?: () => void;
  readonly onCameraChange?: (state: CameraState) => void;
}

interface ActivePointer {
  readonly id: number;
  x: number;
  y: number;
  readonly button: number;
  readonly pointerType: string;
}

const MIN_DISTANCE_AU = 1e-4;
const MAX_DISTANCE_AU = 180.0;
const MIN_PITCH_RAD = 0.05;
const MAX_PITCH_RAD = Math.PI * 0.495;

export interface CameraClipPlanes {
  readonly near: number;
  readonly far: number;
}

/**
 * Computes adaptive perspective near/far clip planes so the camera-centered
 * skybox (180..320 AU) never clips and mobile depth precision stays clean.
 */
export function computeCameraClipPlanes(
  cameraDistanceAu: number,
  isSpaceship: boolean,
): CameraClipPlanes {
  if (isSpaceship) {
    return { near: 1e-4, far: 2000 };
  }
  const safeDist = Math.max(MIN_DISTANCE_AU, cameraDistanceAu);
  const near = Math.max(1e-5, Math.min(0.25, safeDist * 1e-3));
  const far = Math.max(1000, safeDist * 20);
  return { near, far };
}

/**
 * Unified Mouse & Multi-Touch camera controller built on browser Pointer Events.
 * - Mouse: wheel logarithmic zoom, right/middle drag orbit, Shift+right drag pan, left drag passed to placement.
 * - Touch: 1-finger passed to placement, 2-finger pinch zoom + drag pan + vertical tilt (2D <-> 3D spacetime view).
 */
export class CameraController {
  private readonly element: HTMLElement;
  private readonly handlers: PointerGestureHandlers;
  private readonly pointers = new Map<number, ActivePointer>();
  private lastPinchDistance = 0;
  private lastTwoFingerMidX = 0;
  private lastTwoFingerMidY = 0;
  private primaryPointerId: number | null = null;
  private orbitPointerId: number | null = null;

  private focusOriginAu: Vec3Data = { x: 0, y: 0, z: 0 };
  private distanceAu = 16.0;
  private yawRad = 0.0;
  private pitchRad = 0.72;
  private followedBodyId: number | null = null;
  private enabled = true;
  private invertControls = false;
  private spacePanActive = false;
  private spacePanMoved = false;
  private lastMouseX: number | null = null;
  private lastMouseY: number | null = null;

  public constructor(element: HTMLElement, handlers: PointerGestureHandlers) {
    this.element = element;
    this.handlers = handlers;
    this.bind();
  }

  public setInvertControls(invert: boolean): void {
    this.invertControls = invert;
  }

  public setEnabled(enabled: boolean): void {
    this.enabled = enabled;
    if (!enabled) {
      this.pointers.clear();
      this.primaryPointerId = null;
      this.orbitPointerId = null;
      this.spacePanActive = false;
      this.spacePanMoved = false;
      this.element.style.cursor = '';
    }
  }

  /**
   * Toggle Space+mouse-move canvas panning. Returns whether the pointer actually panned
   * when transitioning back to `false` so a quick Space tap can still toggle pause.
   */
  public setSpacePanActive(active: boolean): boolean {
    if (active) {
      this.spacePanActive = true;
      this.spacePanMoved = false;
      this.element.style.cursor = 'grab';
      return false;
    }
    const moved = this.spacePanMoved;
    this.spacePanActive = false;
    this.spacePanMoved = false;
    this.element.style.cursor = '';
    return moved;
  }

  public getState(): CameraState {
    return {
      focusOriginAu: { ...this.focusOriginAu },
      distanceAu: this.distanceAu,
      yawRad: this.yawRad,
      pitchRad: this.pitchRad,
      followedBodyId: this.followedBodyId,
    };
  }

  public setState(next: Partial<CameraState>): void {
    if (next.focusOriginAu !== undefined) {
      this.focusOriginAu = { ...next.focusOriginAu };
    }
    if (next.distanceAu !== undefined) {
      this.distanceAu = Math.min(MAX_DISTANCE_AU, Math.max(MIN_DISTANCE_AU, next.distanceAu));
    }
    if (next.yawRad !== undefined) {
      this.yawRad = next.yawRad;
    }
    if (next.pitchRad !== undefined) {
      this.pitchRad = Math.min(MAX_PITCH_RAD, Math.max(MIN_PITCH_RAD, next.pitchRad));
    }
    if (next.followedBodyId !== undefined) {
      this.followedBodyId = next.followedBodyId;
    }
  }

  public followBody(bodyId: number | null): void {
    this.followedBodyId = bodyId;
    this.emit();
  }

  public setTopDownView(): void {
    this.pitchRad = MIN_PITCH_RAD;
    this.yawRad = 0;
    this.emit();
  }

  public setSpacetime3DView(): void {
    this.pitchRad = 0.78;
    this.emit();
  }

  public zoomByFactor(factor: number): void {
    this.distanceAu = Math.min(
      MAX_DISTANCE_AU,
      Math.max(MIN_DISTANCE_AU, this.distanceAu * factor),
    );
    this.emit();
  }

  public orbitBy(deltaYawRad: number, deltaPitchRad: number): void {
    this.yawRad += deltaYawRad;
    this.pitchRad = Math.min(MAX_PITCH_RAD, Math.max(MIN_PITCH_RAD, this.pitchRad + deltaPitchRad));
    this.emit();
  }

  public panByScreenPixels(dx: number, dy: number): void {
    this.panByPixels(dx, dy);
    this.emit();
  }

  private emit(): void {
    this.handlers.onCameraChange?.(this.getState());
  }

  private panByPixels(dx: number, dy: number): void {
    const height = Math.max(1, this.element.clientHeight);
    const unitsPerPixel = (this.distanceAu * 1.15) / height;
    const cosY = Math.cos(this.yawRad);
    const sinY = Math.sin(this.yawRad);
    const rightX = cosY;
    const rightY = sinY;
    const fwdX = -sinY;
    const fwdY = cosY;
    this.focusOriginAu = {
      x: this.focusOriginAu.x - (rightX * dx - fwdX * dy) * unitsPerPixel,
      y: this.focusOriginAu.y - (rightY * dx - fwdY * dy) * unitsPerPixel,
      z: this.focusOriginAu.z,
    };
    this.followedBodyId = null;
  }

  private readonly handlePointerDown = (event: PointerEvent): void => {
    if (!this.enabled) {
      return;
    }
    if (event.pointerType === 'mouse') {
      this.lastMouseX = event.clientX;
      this.lastMouseY = event.clientY;
      if (this.spacePanActive) {
        return;
      }
    }
    this.element.setPointerCapture(event.pointerId);
    const entry: ActivePointer = {
      id: event.pointerId,
      x: event.clientX,
      y: event.clientY,
      button: event.button,
      pointerType: event.pointerType,
    };
    this.pointers.set(event.pointerId, entry);

    if (this.pointers.size === 2) {
      // Transition cleanly from single-touch to 2-finger pinch/pan/tilt.
      if (this.primaryPointerId !== null) {
        this.primaryPointerId = null;
        this.handlers.onPrimaryCancel?.();
      }
      const [a, b] = Array.from(this.pointers.values());
      if (a !== undefined && b !== undefined) {
        this.lastPinchDistance = Math.hypot(b.x - a.x, b.y - a.y);
        this.lastTwoFingerMidX = (a.x + b.x) * 0.5;
        this.lastTwoFingerMidY = (a.y + b.y) * 0.5;
      }
      return;
    }

    if (event.button === 2 || event.button === 1) {
      this.orbitPointerId = event.pointerId;
      return;
    }

    if (this.pointers.size === 1) {
      this.primaryPointerId = event.pointerId;
      this.handlers.onPrimaryDown?.(event.clientX, event.clientY, event.shiftKey);
    }
  };

  private readonly handlePointerMove = (event: PointerEvent): void => {
    if (!this.enabled) {
      return;
    }
    const active = this.pointers.get(event.pointerId);
    if (this.spacePanActive && event.pointerType === 'mouse') {
      if (this.lastMouseX !== null && this.lastMouseY !== null) {
        const moveDx = event.clientX - this.lastMouseX;
        const moveDy = event.clientY - this.lastMouseY;
        if (moveDx !== 0 || moveDy !== 0) {
          this.panByPixels(moveDx, moveDy);
          this.spacePanMoved = true;
          this.emit();
        }
      }
      this.lastMouseX = event.clientX;
      this.lastMouseY = event.clientY;
      if (active !== undefined) {
        active.x = event.clientX;
        active.y = event.clientY;
      }
      return;
    }
    if (active === undefined) {
      if (event.pointerType === 'mouse') {
        this.lastMouseX = event.clientX;
        this.lastMouseY = event.clientY;
        this.handlers.onPrimaryHover?.(event.clientX, event.clientY);
      }
      return;
    }

    const dx = event.clientX - active.x;
    const dy = event.clientY - active.y;
    active.x = event.clientX;
    active.y = event.clientY;

    if (this.pointers.size >= 2) {
      const [a, b] = Array.from(this.pointers.values());
      if (a !== undefined && b !== undefined) {
        const dist = Math.hypot(b.x - a.x, b.y - a.y);
        const midX = (a.x + b.x) * 0.5;
        const midY = (a.y + b.y) * 0.5;
        const dMidX = midX - this.lastTwoFingerMidX;
        const dMidY = midY - this.lastTwoFingerMidY;

        if (this.lastPinchDistance > 10 && dist > 10) {
          this.zoomByFactor(this.lastPinchDistance / dist);
        }
        // Subtle 2-finger pan + vertical tilt (keep locked/centered when following a body).
        const ySign = this.invertControls ? -1 : 1;
        if (this.followedBodyId === null) {
          this.panByPixels(dMidX * 0.85, 0);
        }
        this.pitchRad = Math.min(
          MAX_PITCH_RAD,
          Math.max(MIN_PITCH_RAD, this.pitchRad + ySign * dMidY * 0.0045),
        );
        this.lastPinchDistance = dist;
        this.lastTwoFingerMidX = midX;
        this.lastTwoFingerMidY = midY;
        this.emit();
      }
      return;
    }

    if (this.orbitPointerId === event.pointerId) {
      if (event.shiftKey || active.button === 1) {
        this.panByPixels(dx, dy);
      } else {
        const ySign = this.invertControls ? -1 : 1;
        this.yawRad -= dx * 0.0065;
        this.pitchRad = Math.min(
          MAX_PITCH_RAD,
          Math.max(MIN_PITCH_RAD, this.pitchRad - ySign * dy * 0.0065),
        );
      }
      this.emit();
      return;
    }

    if (this.primaryPointerId === event.pointerId) {
      this.handlers.onPrimaryMove?.(event.clientX, event.clientY);
    }
  };

  private readonly handlePointerUp = (event: PointerEvent): void => {
    if (!this.enabled) {
      return;
    }
    this.pointers.delete(event.pointerId);
    if (this.orbitPointerId === event.pointerId) {
      this.orbitPointerId = null;
    }
    if (this.primaryPointerId === event.pointerId) {
      this.primaryPointerId = null;
      this.handlers.onPrimaryUp?.(event.clientX, event.clientY);
    }
  };

  private readonly handlePointerCancel = (event: PointerEvent): void => {
    if (!this.enabled) {
      return;
    }
    this.pointers.delete(event.pointerId);
    if (this.orbitPointerId === event.pointerId) {
      this.orbitPointerId = null;
    }
    if (this.primaryPointerId === event.pointerId) {
      this.primaryPointerId = null;
      this.handlers.onPrimaryCancel?.();
    }
  };

  private readonly handleWheel = (event: WheelEvent): void => {
    if (!this.enabled) {
      return;
    }
    event.preventDefault();
    this.handlers.onWheelZoom?.();
    const scale = Math.exp(
      Math.sign(event.deltaY) * Math.min(Math.abs(event.deltaY), 120) * 0.0022,
    );
    this.zoomByFactor(scale);
  };

  private readonly handleContextMenu = (event: MouseEvent): void => {
    event.preventDefault();
  };

  private bind(): void {
    this.element.style.touchAction = 'none';
    this.element.addEventListener('pointerdown', this.handlePointerDown);
    this.element.addEventListener('pointermove', this.handlePointerMove);
    this.element.addEventListener('pointerup', this.handlePointerUp);
    this.element.addEventListener('pointercancel', this.handlePointerCancel);
    this.element.addEventListener('wheel', this.handleWheel, { passive: false });
    this.element.addEventListener('contextmenu', this.handleContextMenu);
  }

  public dispose(): void {
    this.element.removeEventListener('pointerdown', this.handlePointerDown);
    this.element.removeEventListener('pointermove', this.handlePointerMove);
    this.element.removeEventListener('pointerup', this.handlePointerUp);
    this.element.removeEventListener('pointercancel', this.handlePointerCancel);
    this.element.removeEventListener('wheel', this.handleWheel);
    this.element.removeEventListener('contextmenu', this.handleContextMenu);
    this.pointers.clear();
    this.spacePanActive = false;
    this.spacePanMoved = false;
    this.element.style.cursor = '';
  }
}
