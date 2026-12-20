import { describe, expect, it, vi } from 'vitest';
import type { CameraState } from '../domain/types.js';
import { CameraController, computeCameraClipPlanes } from './camera-controller.js';

type Listener = (event: unknown) => void;

class MockPointerTarget {
  public readonly style: { touchAction: string } = { touchAction: '' };
  public readonly clientHeight = 800;
  private readonly listeners = new Map<string, Set<Listener>>();

  public addEventListener(type: string, listener: Listener): void {
    let set = this.listeners.get(type);
    if (set === undefined) {
      set = new Set<Listener>();
      this.listeners.set(type, set);
    }
    set.add(listener);
  }

  public removeEventListener(type: string, listener: Listener): void {
    this.listeners.get(type)?.delete(listener);
  }

  public setPointerCapture(_pointerId: number): void {
    // No-op in headless unit test.
  }

  public dispatch(type: string, event: Record<string, unknown>): void {
    const set = this.listeners.get(type);
    if (set === undefined) {
      return;
    }
    for (const listener of set) {
      listener(event);
    }
  }

  public listenerCount(type: string): number {
    return this.listeners.get(type)?.size ?? 0;
  }
}

function makePointer(
  pointerId: number,
  clientX: number,
  clientY: number,
  button = 0,
  pointerType = 'mouse',
  shiftKey = false,
): Record<string, unknown> {
  return { pointerId, clientX, clientY, button, pointerType, shiftKey };
}

describe('CameraController (mouse & multi-touch gestures)', () => {
  it('handles mouse wheel logarithmic zoom with min/max clamping and onWheelZoom hook', () => {
    const target = new MockPointerTarget();
    const onCameraChange = vi.fn<(state: CameraState) => void>();
    const onWheelZoom = vi.fn();
    const controller = new CameraController(target as unknown as HTMLElement, {
      onCameraChange,
      onWheelZoom,
    });

    const initial = controller.getState().distanceAu;
    target.dispatch('wheel', { deltaY: -100, preventDefault: vi.fn() });
    const zoomedIn = controller.getState().distanceAu;
    expect(zoomedIn).toBeLessThan(initial);
    expect(onWheelZoom).toHaveBeenCalledTimes(1);

    for (let i = 0; i < 120; i += 1) {
      target.dispatch('wheel', { deltaY: 120, preventDefault: vi.fn() });
    }
    expect(controller.getState().distanceAu).toBe(180);

    for (let i = 0; i < 200; i += 1) {
      target.dispatch('wheel', { deltaY: -120, preventDefault: vi.fn() });
    }
    expect(controller.getState().distanceAu).toBe(1e-4);
    expect(onCameraChange).toHaveBeenCalled();

    controller.dispose();
  });

  it('orbits with right-drag and pans with Shift+right-drag while clearing followedBodyId', () => {
    const target = new MockPointerTarget();
    const controller = new CameraController(target as unknown as HTMLElement, {});
    controller.followBody(42);

    const start = controller.getState();
    target.dispatch('pointerdown', makePointer(1, 200, 200, 2));
    target.dispatch('pointermove', makePointer(1, 260, 240, 2));
    const orbited = controller.getState();
    expect(orbited.yawRad).toBeLessThan(start.yawRad);
    expect(orbited.pitchRad).toBeLessThan(start.pitchRad);
    expect(orbited.followedBodyId).toBe(42);

    target.dispatch('pointermove', makePointer(1, 310, 280, 2, 'mouse', true));
    const panned = controller.getState();
    expect(panned.focusOriginAu.x).not.toBe(start.focusOriginAu.x);
    expect(panned.followedBodyId).toBeNull();
    target.dispatch('pointerup', makePointer(1, 310, 280, 2));

    controller.dispose();
  });

  it('routes mouse hover and left-drag placement gestures cleanly', () => {
    const target = new MockPointerTarget();
    const onPrimaryHover = vi.fn();
    const onPrimaryDown = vi.fn();
    const onPrimaryMove = vi.fn();
    const onPrimaryUp = vi.fn();
    const controller = new CameraController(target as unknown as HTMLElement, {
      onPrimaryHover,
      onPrimaryDown,
      onPrimaryMove,
      onPrimaryUp,
    });

    target.dispatch('pointermove', makePointer(1, 100, 120, 0, 'mouse'));
    expect(onPrimaryHover).toHaveBeenCalledWith(100, 120);

    target.dispatch('pointerdown', makePointer(1, 100, 120, 0, 'mouse'));
    target.dispatch('pointermove', makePointer(1, 160, 180, 0, 'mouse'));
    target.dispatch('pointerup', makePointer(1, 160, 180, 0, 'mouse'));

    expect(onPrimaryDown).toHaveBeenCalledWith(100, 120, false);
    expect(onPrimaryMove).toHaveBeenCalledWith(160, 180);
    expect(onPrimaryUp).toHaveBeenCalledWith(160, 180);

    controller.dispose();
  });

  it('transitions from 1-finger touch to 2-finger pinch zoom, pan, and tilt', () => {
    const target = new MockPointerTarget();
    const onPrimaryDown = vi.fn();
    const onPrimaryUp = vi.fn();
    const onPrimaryCancel = vi.fn();
    const controller = new CameraController(target as unknown as HTMLElement, {
      onPrimaryDown,
      onPrimaryUp,
      onPrimaryCancel,
    });

    const start = controller.getState();
    target.dispatch('pointerdown', makePointer(10, 100, 200, 0, 'touch'));
    expect(onPrimaryDown).toHaveBeenCalledWith(100, 200, false);

    // Second finger lands -> cancels primary drag cleanly and begins 2-finger gesture.
    target.dispatch('pointerdown', makePointer(11, 200, 200, 0, 'touch'));
    expect(onPrimaryCancel).toHaveBeenCalledTimes(1);
    // Pinch outward (zoom in) + shift right (pan) + drag down (pitch tilt).
    target.dispatch('pointermove', makePointer(11, 320, 260, 0, 'touch'));
    const afterPinch = controller.getState();
    expect(afterPinch.distanceAu).toBeLessThan(start.distanceAu);
    expect(afterPinch.pitchRad).toBeGreaterThan(start.pitchRad);

    target.dispatch('pointerup', makePointer(10, 100, 200, 0, 'touch'));
    target.dispatch('pointerup', makePointer(11, 320, 260, 0, 'touch'));
    expect(onPrimaryUp).not.toHaveBeenCalled();

    controller.dispose();
  });

  it('invokes onPrimaryCancel instead of onPrimaryUp on pointercancel', () => {
    const target = new MockPointerTarget();
    const onPrimaryDown = vi.fn();
    const onPrimaryUp = vi.fn();
    const onPrimaryCancel = vi.fn();
    const controller = new CameraController(target as unknown as HTMLElement, {
      onPrimaryDown,
      onPrimaryUp,
      onPrimaryCancel,
    });

    target.dispatch('pointerdown', makePointer(21, 140, 180, 0, 'touch'));
    target.dispatch('pointercancel', makePointer(21, 140, 180, 0, 'touch'));

    expect(onPrimaryDown).toHaveBeenCalledWith(140, 180, false);
    expect(onPrimaryCancel).toHaveBeenCalledTimes(1);
    expect(onPrimaryUp).not.toHaveBeenCalled();

    controller.dispose();
  });

  it('supports 2D/3D view presets, followBody, and clean listener disposal', () => {
    const target = new MockPointerTarget();
    const controller = new CameraController(target as unknown as HTMLElement, {});

    controller.setTopDownView();
    expect(controller.getState().pitchRad).toBeCloseTo(0.05, 6);
    expect(controller.getState().yawRad).toBe(0);

    controller.setSpacetime3DView();
    expect(controller.getState().pitchRad).toBeCloseTo(0.78, 6);

    controller.followBody(7);
    expect(controller.getState().followedBodyId).toBe(7);

    controller.dispose();
    expect(target.listenerCount('pointerdown')).toBe(0);
    expect(target.listenerCount('pointermove')).toBe(0);
    expect(target.listenerCount('pointerup')).toBe(0);
    expect(target.listenerCount('pointercancel')).toBe(0);
    expect(target.listenerCount('wheel')).toBe(0);
    expect(target.listenerCount('contextmenu')).toBe(0);
  });

  it('reverses vertical pitch direction when invertControls is enabled', () => {
    const target = new MockPointerTarget();
    const controller = new CameraController(target as unknown as HTMLElement, {});
    const startPitch = controller.getState().pitchRad;

    controller.setInvertControls(false);
    target.dispatch('pointerdown', makePointer(1, 200, 200, 2));
    target.dispatch('pointermove', makePointer(1, 200, 240, 2));
    target.dispatch('pointerup', makePointer(1, 200, 240, 2));
    const normalPitch = controller.getState().pitchRad;
    expect(normalPitch).toBeLessThan(startPitch);

    controller.setState({ pitchRad: startPitch });
    controller.setInvertControls(true);
    target.dispatch('pointerdown', makePointer(2, 200, 200, 2));
    target.dispatch('pointermove', makePointer(2, 200, 240, 2));
    target.dispatch('pointerup', makePointer(2, 200, 240, 2));
    const invertedPitch = controller.getState().pitchRad;
    expect(invertedPitch).toBeGreaterThan(startPitch);

    controller.dispose();
  });

  it('computes adaptive clip planes that never clip the camera-centered skybox or lose precision', () => {
    const cases: Array<{ distanceAu: number; isSpaceship: boolean }> = [
      { distanceAu: 1e-4, isSpaceship: false },
      { distanceAu: 0.0067, isSpaceship: false },
      { distanceAu: 22, isSpaceship: false },
      { distanceAu: 180, isSpaceship: false },
      { distanceAu: 22, isSpaceship: true },
    ];

    for (const { distanceAu, isSpaceship } of cases) {
      const clip = computeCameraClipPlanes(distanceAu, isSpaceship);
      expect(clip.near).toBeGreaterThan(0);
      expect(clip.near).toBeLessThan(180);
      expect(clip.far).toBeGreaterThan(320);
    }

    const zoomedOut = computeCameraClipPlanes(180, false);
    expect(zoomedOut.far).toBeGreaterThanOrEqual(3600);
    expect(zoomedOut.far / zoomedOut.near).toBeLessThanOrEqual(25_000);
  });

  it('keeps followedBodyId locked and centered during 2-finger pinch gestures', () => {
    const target = new MockPointerTarget();
    const controller = new CameraController(target as unknown as HTMLElement, {});
    controller.setState({ focusOriginAu: { x: 5.2, y: 1.4, z: -0.3 }, distanceAu: 10 });
    controller.followBody(7);

    target.dispatch('pointerdown', makePointer(10, 400, 300, 0, 'touch'));
    target.dispatch('pointerdown', makePointer(11, 600, 300, 0, 'touch'));
    target.dispatch('pointermove', makePointer(11, 760, 340, 0, 'touch'));

    const state = controller.getState();
    expect(state.followedBodyId).toBe(7);
    expect(state.focusOriginAu).toEqual({ x: 5.2, y: 1.4, z: -0.3 });
    expect(state.distanceAu).toBeLessThan(10);

    controller.dispose();
  });

  it('pans canvas with Space+mouse move without clicking and suppresses placement', () => {
    const target = new MockPointerTarget();
    const onPrimaryDown = vi.fn();
    const controller = new CameraController(target as unknown as HTMLElement, {
      onPrimaryDown,
    });
    controller.followBody(3);
    const startOrigin = controller.getState().focusOriginAu;

    // Seed hover position, then tap Space with no move -> returns false.
    target.dispatch('pointermove', makePointer(1, 400, 300, 0, 'mouse'));
    controller.setSpacePanActive(true);
    expect(controller.setSpacePanActive(false)).toBe(false);

    // Hold Space, move mouse with zero buttons pressed -> pans and clears followedBodyId.
    controller.setSpacePanActive(true);
    target.dispatch('pointerdown', makePointer(1, 400, 300, 0, 'mouse'));
    expect(onPrimaryDown).not.toHaveBeenCalled();
    target.dispatch('pointermove', makePointer(1, 520, 260, 0, 'mouse'));

    const panned = controller.getState();
    expect(panned.followedBodyId).toBeNull();
    expect(panned.focusOriginAu.x).not.toBe(startOrigin.x);
    expect(panned.focusOriginAu.y).not.toBe(startOrigin.y);
    expect(controller.setSpacePanActive(false)).toBe(true);

    controller.dispose();
  });
});
