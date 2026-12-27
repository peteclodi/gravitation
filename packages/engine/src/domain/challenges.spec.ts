import { describe, expect, it } from 'vitest';
import { ChallengeTracker } from './challenges.js';
import { BodyKind, ChallengeId, GoldilocksZoneState, SimEventKind } from './enums.js';
import type { BodySnapshot, SimEventData } from './types.js';

function makeBody(overrides: Partial<BodySnapshot> & { id: number; kind: BodyKind }): BodySnapshot {
  return {
    position: { x: 0, y: 0, z: 0 },
    velocity: { x: 0, y: 0, z: 0 },
    radiusAu: 1e-4,
    captureRadiusAu: 1e-4,
    massSolar: 1.0,
    effectiveTempK: 288,
    properTimeRate: 1.0,
    properTimeDays: 0,
    luminositySolar: 1.0,
    spinPhaseRad: 0,
    magneticTiltRad: 0,
    ...overrides,
  };
}

describe('ChallengeTracker', () => {
  it('tracks Goldilocks zone classification, 365-day streak, and resets on freeze/boil', () => {
    const tracker = new ChallengeTracker();
    tracker.resetProgress();

    // Too cold Earth.
    tracker.update({
      bodies: [makeBody({ id: 1, kind: BodyKind.Earth, effectiveTempK: 180 })],
      events: [],
      dtDays: 100,
      gwStrain: 0,
      spaceshipActive: false,
      spaceshipPositionAu: { x: 0, y: 0, z: 0 },
    });
    expect(tracker.getSnapshot().goldilocksState).toBe(GoldilocksZoneState.TooCold);
    expect(
      tracker.getSnapshot().items.find((i) => i.id === ChallengeId.GoldilocksArchitect)?.progress,
    ).toBe(0);

    // Just right for 200 days.
    tracker.update({
      bodies: [makeBody({ id: 1, kind: BodyKind.Earth, effectiveTempK: 295 })],
      events: [],
      dtDays: 200,
      gwStrain: 0,
      spaceshipActive: false,
      spaceshipPositionAu: { x: 0, y: 0, z: 0 },
    });
    expect(tracker.getSnapshot().goldilocksState).toBe(GoldilocksZoneState.JustRight);

    // Too hot resets streak.
    tracker.update({
      bodies: [makeBody({ id: 1, kind: BodyKind.Earth, effectiveTempK: 450 })],
      events: [],
      dtDays: 5,
      gwStrain: 0,
      spaceshipActive: false,
      spaceshipPositionAu: { x: 0, y: 0, z: 0 },
    });
    expect(tracker.getSnapshot().goldilocksState).toBe(GoldilocksZoneState.TooHot);
    expect(
      tracker.getSnapshot().items.find((i) => i.id === ChallengeId.GoldilocksArchitect)?.progress,
    ).toBe(0);

    // Full 365 days unlocks.
    const unlocked = tracker.update({
      bodies: [makeBody({ id: 1, kind: BodyKind.Earth, effectiveTempK: 288 })],
      events: [],
      dtDays: 365,
      gwStrain: 0,
      spaceshipActive: false,
      spaceshipPositionAu: { x: 0, y: 0, z: 0 },
    });
    expect(unlocked.some((c) => c.id === ChallengeId.GoldilocksArchitect)).toBe(true);
    expect(tracker.getSnapshot().completedCount).toBe(1);
  });

  it('unlocks Birth a Black Hole via stellar evolution event and via 25 solar mass black hole', () => {
    const tracker = new ChallengeTracker();
    tracker.resetProgress();

    const evolutionEvent: SimEventData = {
      kind: SimEventKind.StellarEvolution,
      id1: 1,
      id2: 0,
      position: { x: 0, y: 0, z: 0 },
      velocity: { x: BodyKind.BlackHole, y: 24, z: 1 },
      value1: BodyKind.BlueGiant,
      value2: 24,
    };
    const unlockedEv = tracker.update({
      bodies: [],
      events: [evolutionEvent],
      dtDays: 0,
      gwStrain: 0,
      spaceshipActive: false,
      spaceshipPositionAu: { x: 0, y: 0, z: 0 },
    });
    expect(unlockedEv.some((c) => c.id === ChallengeId.BirthABlackHole)).toBe(true);

    tracker.resetProgress();
    const unlockedMass = tracker.update({
      bodies: [makeBody({ id: 9, kind: BodyKind.BlackHole, massSolar: 26 })],
      events: [],
      dtDays: 0,
      gwStrain: 0,
      spaceshipActive: false,
      spaceshipPositionAu: { x: 0, y: 0, z: 0 },
    });
    expect(unlockedMass.some((c) => c.id === ChallengeId.BirthABlackHole)).toBe(true);
  });

  it('tracks Binary Dance bound pair, resets on merger or escape, and unlocks at 180 days', () => {
    const tracker = new ChallengeTracker();
    tracker.resetProgress();

    const starA = makeBody({
      id: 1,
      kind: BodyKind.Sun,
      massSolar: 1.0,
      position: { x: -0.5, y: 0, z: 0 },
      velocity: { x: 0, y: 0.008, z: 0 },
    });
    const starB = makeBody({
      id: 2,
      kind: BodyKind.RedDwarf,
      massSolar: 0.5,
      position: { x: 0.5, y: 0, z: 0 },
      velocity: { x: 0, y: -0.008, z: 0 },
    });

    tracker.update({
      bodies: [starA, starB],
      events: [],
      dtDays: 100,
      gwStrain: 0,
      spaceshipActive: false,
      spaceshipPositionAu: { x: 0, y: 0, z: 0 },
    });
    expect(
      tracker.getSnapshot().items.find((i) => i.id === ChallengeId.BinaryDance)?.progress,
    ).toBeCloseTo(100 / 180, 4);

    // Merger resets streak.
    tracker.update({
      bodies: [starA, starB],
      events: [
        {
          kind: SimEventKind.Merger,
          id1: 1,
          id2: 2,
          position: { x: 0, y: 0, z: 0 },
          velocity: { x: 0, y: 0, z: 0 },
          value1: 0.1,
          value2: 0.01,
        },
      ],
      dtDays: 10,
      gwStrain: 0,
      spaceshipActive: false,
      spaceshipPositionAu: { x: 0, y: 0, z: 0 },
    });
    expect(
      tracker.getSnapshot().items.find((i) => i.id === ChallengeId.BinaryDance)?.progress,
    ).toBe(0);

    // Unbound fast pair does not progress.
    const fastB = makeBody({
      id: 2,
      kind: BodyKind.RedDwarf,
      massSolar: 0.5,
      position: { x: 0.5, y: 0, z: 0 },
      velocity: { x: 0, y: 0.5, z: 0 },
    });
    tracker.update({
      bodies: [starA, fastB],
      events: [],
      dtDays: 200,
      gwStrain: 0,
      spaceshipActive: false,
      spaceshipPositionAu: { x: 0, y: 0, z: 0 },
    });
    expect(
      tracker.getSnapshot().items.find((i) => i.id === ChallengeId.BinaryDance)?.completed,
    ).toBe(false);

    // Bound pair for 180 days unlocks.
    const unlocked = tracker.update({
      bodies: [starA, starB],
      events: [],
      dtDays: 180,
      gwStrain: 0,
      spaceshipActive: false,
      spaceshipPositionAu: { x: 0, y: 0, z: 0 },
    });
    expect(unlocked.some((c) => c.id === ChallengeId.BinaryDance)).toBe(true);
  });

  it('unlocks Close Flyby only in Spaceship mode within 1,000,000 km of a planet', () => {
    const tracker = new ChallengeTracker();
    tracker.resetProgress();

    const saturn = makeBody({
      id: 5,
      kind: BodyKind.Saturn,
      massSolar: 0.000285,
      position: { x: 9.5, y: 0, z: 0 },
    });

    // Ignored when not in Spaceship mode.
    tracker.update({
      bodies: [saturn],
      events: [],
      dtDays: 1,
      gwStrain: 0,
      spaceshipActive: false,
      spaceshipPositionAu: { x: 9.501, y: 0, z: 0 },
    });
    expect(
      tracker.getSnapshot().items.find((i) => i.id === ChallengeId.CloseFlyby)?.completed,
    ).toBe(false);

    // Unlocked inside 1,000,000 km (~0.00668 AU).
    const unlocked = tracker.update({
      bodies: [saturn],
      events: [],
      dtDays: 0,
      gwStrain: 0,
      spaceshipActive: true,
      spaceshipPositionAu: { x: 9.505, y: 0, z: 0 },
    });
    expect(unlocked.some((c) => c.id === ChallengeId.CloseFlyby)).toBe(true);
  });

  it('unlocks Einstein Witness via strong time dilation or GW strain and supports reset', () => {
    const tracker = new ChallengeTracker();
    tracker.resetProgress();

    const unlockedDilation = tracker.update({
      bodies: [makeBody({ id: 1, kind: BodyKind.AtomicClockProbe, properTimeRate: 0.985 })],
      events: [],
      dtDays: 0,
      gwStrain: 0,
      spaceshipActive: false,
      spaceshipPositionAu: { x: 0, y: 0, z: 0 },
    });
    expect(unlockedDilation.some((c) => c.id === ChallengeId.EinsteinWitness)).toBe(true);

    tracker.resetProgress();
    expect(tracker.getSnapshot().completedCount).toBe(0);

    const unlockedGw = tracker.update({
      bodies: [],
      events: [],
      dtDays: 0,
      gwStrain: 2e-6,
      spaceshipActive: false,
      spaceshipPositionAu: { x: 0, y: 0, z: 0 },
    });
    expect(unlockedGw.some((c) => c.id === ChallengeId.EinsteinWitness)).toBe(true);
  });

  it('persists progress strictly through an injected ChallengeStoragePort', () => {
    let stored: string | null = null;
    const memoryStorage = {
      load: (): string | null => stored,
      save: (serialized: string): void => {
        stored = serialized;
      },
      clear: (): void => {
        stored = null;
      },
    };

    const first = new ChallengeTracker(memoryStorage);
    first.update({
      bodies: [makeBody({ id: 1, kind: BodyKind.AtomicClockProbe, properTimeRate: 0.95 })],
      events: [],
      dtDays: 0,
      gwStrain: 0,
      spaceshipActive: false,
      spaceshipPositionAu: { x: 0, y: 0, z: 0 },
    });
    expect(stored).not.toBeNull();
    expect(stored).toContain(ChallengeId.EinsteinWitness);

    const reloaded = new ChallengeTracker(memoryStorage);
    expect(reloaded.getSnapshot().completedCount).toBe(1);

    reloaded.resetProgress();
    expect(stored).toBeNull();
    expect(reloaded.getSnapshot().completedCount).toBe(0);
  });
});
