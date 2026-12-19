import { afterEach, describe, expect, it, vi } from 'vitest';
import { resolveSpaceshipCollision, SpaceshipController } from './spaceship-controller.js';

describe('SpaceshipController & collision prevention', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });
  it('pushes ship outside safety shell and cancels inward radial velocity while preserving tangential glide', () => {
    const res = resolveSpaceshipCollision({ x: 0.005, y: 0, z: 0 }, { x: -0.02, y: 0.015, z: 0 }, [
      { id: 1, name: 'Sun', position: { x: 0, y: 0, z: 0 }, safeRadiusAu: 0.02 },
    ]);

    expect(res.collisionShieldActive).toBe(true);
    expect(res.shieldedBodyName).toBe('Sun');
    expect(res.position.x).toBeCloseTo(0.02, 9);
    expect(res.velocity.x).toBeCloseTo(0, 9);
    expect(res.velocity.y).toBeCloseTo(0.015, 9);
  });

  it('defaults to 0.5 AU/s, flies under thrust, clamps cruise speed, and brakes cleanly', () => {
    const ship = new SpaceshipController();
    expect(ship.getCruiseSpeedAuPerSec()).toBe(0.5);
    ship.enterFromOrbitCamera({ x: 0, y: 0, z: 0 }, 10, 0, 0.2);
    expect(ship.getCruiseSpeedAuPerSec()).toBe(0.5);
    ship.setCruiseSpeedAuPerSec(999);
    expect(ship.getCruiseSpeedAuPerSec()).toBe(5.0);

    ship.setCruiseSpeedAuPerSec(0.5);
    ship.setVirtualThrust(1, 0, 0);
    const startPos = ship.getPosition();
    const t = ship.step(0.5, [
      { id: 1, name: 'Earth', position: { x: 0, y: 0, z: 0 }, safeRadiusAu: 0.01 },
    ]);

    expect(t.active).toBe(true);
    expect(t.speedKmS).toBeGreaterThan(0);
    expect(ship.getPosition().y).toBeGreaterThan(startPos.y);

    ship.brake();
    ship.setVirtualThrust(0, 0, 0);
    const stopped = ship.step(0.01, []);
    expect(stopped.speedKmS).toBeCloseTo(0, 6);
  });

  it('inverts pointer-look pitch delta when invertControls is enabled', () => {
    vi.stubGlobal('window', {
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    });
    const handlers = new Map<string, (ev: unknown) => void>();
    const mockEl = {
      addEventListener: (type: string, fn: (ev: unknown) => void) => handlers.set(type, fn),
      removeEventListener: (type: string) => handlers.delete(type),
    } as unknown as HTMLElement;

    const ship = new SpaceshipController();
    ship.enterFromOrbitCamera({ x: 0, y: 0, z: 0 }, 10, 0, 0);
    ship.bind(mockEl);

    const startPitch = ship.getCameraOrientation().pitchRad;
    handlers.get('pointerdown')?.({ pointerId: 1, clientX: 100, clientY: 100 });
    handlers.get('pointermove')?.({ pointerId: 1, clientX: 100, clientY: 150 });
    handlers.get('pointerup')?.({ pointerId: 1 });
    expect(ship.getCameraOrientation().pitchRad).toBeLessThan(startPitch);

    ship.enterFromOrbitCamera({ x: 0, y: 0, z: 0 }, 10, 0, 0);
    const resetPitch = ship.getCameraOrientation().pitchRad;
    ship.setInvertControls(true);
    expect(ship.isInvertControls()).toBe(true);
    handlers.get('pointerdown')?.({ pointerId: 2, clientX: 100, clientY: 100 });
    handlers.get('pointermove')?.({ pointerId: 2, clientX: 100, clientY: 150 });
    handlers.get('pointerup')?.({ pointerId: 2 });
    expect(ship.getCameraOrientation().pitchRad).toBeGreaterThan(resetPitch);

    ship.unbind();
  });
});
