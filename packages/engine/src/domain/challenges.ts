import { BodyKind, ChallengeId, GoldilocksZoneState, SimEventKind } from './enums.js';
import type {
  BodySnapshot,
  ChallengeProgressItem,
  ChallengeSnapshot,
  SimEventData,
  Vec3Data,
} from './types.js';

const STORAGE_KEY = 'gravitation.challenges.v1';
const G_AU3_SOLAR_DAY2 = 2.959_122_082_855_911e-4;
const AU_KM = 149_597_870.7;

const GOLDILOCKS_MIN_K = 273.0;
const GOLDILOCKS_MAX_K = 373.0;
const GOLDILOCKS_TARGET_DAYS = 365.0;
const BLACK_HOLE_MASS_TARGET_SOLAR = 25.0;
const BINARY_DANCE_TARGET_DAYS = 180.0;
const CLOSE_FLYBY_TARGET_KM = 1_000_000.0;
const DILATION_THRESHOLD = 0.99;
const GW_STRAIN_THRESHOLD = 1e-6;

interface ChallengeDefinition {
  readonly id: ChallengeId;
  readonly title: string;
  readonly description: string;
}

const CHALLENGE_DEFINITIONS: readonly ChallengeDefinition[] = [
  {
    id: ChallengeId.GoldilocksArchitect,
    title: 'Goldilocks Architect',
    description:
      'Keep an Earth-like world in the liquid-water zone (273–373 K) for 1 full year (365 days).',
  },
  {
    id: ChallengeId.BirthABlackHole,
    title: 'Birth a Black Hole',
    description: 'Trigger stellar collapse into a Black Hole or grow one past 25 M☉.',
  },
  {
    id: ChallengeId.BinaryDance,
    title: 'Binary Dance',
    description:
      'Keep two stars in a mutually bound orbit for 180 simulated days without colliding.',
  },
  {
    id: ChallengeId.CloseFlyby,
    title: 'Close Flyby',
    description: 'Pilot Spaceship Cockpit mode within 1,000,000 km of Saturn or any planet.',
  },
  {
    id: ChallengeId.EinsteinWitness,
    title: 'Einstein Witness',
    description: 'Observe strong relativity: proper-time rate < 0.99 or GW strain > 1e-6.',
  },
];

const ALL_CHALLENGE_IDS = new Set<string>(CHALLENGE_DEFINITIONS.map((d) => d.id));

export interface ChallengeUpdateInput {
  readonly bodies: readonly BodySnapshot[];
  readonly events: readonly SimEventData[];
  readonly dtDays: number;
  readonly gwStrain: number;
  readonly spaceshipActive: boolean;
  readonly spaceshipPositionAu: Vec3Data;
}

function isStarKind(kind: BodyKind): boolean {
  return (
    kind === BodyKind.BlueGiant ||
    kind === BodyKind.Sun ||
    kind === BodyKind.RedDwarf ||
    kind === BodyKind.WhiteDwarf ||
    kind === BodyKind.NeutronStar ||
    kind === BodyKind.Pulsar ||
    kind === BodyKind.Magnetar ||
    kind === BodyKind.BlackHole
  );
}

function isPlanetKind(kind: BodyKind): boolean {
  return (
    kind === BodyKind.Mercury ||
    kind === BodyKind.Venus ||
    kind === BodyKind.Earth ||
    kind === BodyKind.Moon ||
    kind === BodyKind.Mars ||
    kind === BodyKind.Jupiter ||
    kind === BodyKind.Saturn ||
    kind === BodyKind.Uranus ||
    kind === BodyKind.Neptune
  );
}

function clamp01(value: number): number {
  if (!Number.isFinite(value)) {
    return 0;
  }
  return Math.max(0, Math.min(1, value));
}

function classifyGoldilocks(tempK: number): GoldilocksZoneState {
  if (tempK < GOLDILOCKS_MIN_K) {
    return GoldilocksZoneState.TooCold;
  }
  if (tempK <= GOLDILOCKS_MAX_K) {
    return GoldilocksZoneState.JustRight;
  }
  return GoldilocksZoneState.TooHot;
}

function distanceToHabitableBand(tempK: number): number {
  if (tempK < GOLDILOCKS_MIN_K) {
    return GOLDILOCKS_MIN_K - tempK;
  }
  if (tempK > GOLDILOCKS_MAX_K) {
    return tempK - GOLDILOCKS_MAX_K;
  }
  return 0;
}

function hasBoundStellarPair(bodies: readonly BodySnapshot[]): boolean {
  const stars = bodies.filter((b) => isStarKind(b.kind));
  if (stars.length < 2) {
    return false;
  }
  for (let i = 0; i < stars.length; i += 1) {
    const a = stars[i];
    if (a === undefined) {
      continue;
    }
    for (let j = i + 1; j < stars.length; j += 1) {
      const b = stars[j];
      if (b === undefined) {
        continue;
      }
      const dx = a.position.x - b.position.x;
      const dy = a.position.y - b.position.y;
      const dz = a.position.z - b.position.z;
      const dist = Math.hypot(dx, dy, dz);
      if (dist <= 1e-12) {
        continue;
      }
      const dvx = a.velocity.x - b.velocity.x;
      const dvy = a.velocity.y - b.velocity.y;
      const dvz = a.velocity.z - b.velocity.z;
      const relSpeedSq = dvx * dvx + dvy * dvy + dvz * dvz;
      const specificEnergy =
        0.5 * relSpeedSq - (G_AU3_SOLAR_DAY2 * (a.massSolar + b.massSolar)) / dist;
      if (specificEnergy < 0) {
        return true;
      }
    }
  }
  return false;
}

function loadPersistedChallenges(): Set<ChallengeId> {
  const loaded = new Set<ChallengeId>();
  try {
    if (typeof localStorage === 'undefined') {
      return loaded;
    }
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw === null) {
      return loaded;
    }
    const parsed: unknown = JSON.parse(raw);
    if (Array.isArray(parsed)) {
      for (const item of parsed) {
        if (typeof item === 'string' && ALL_CHALLENGE_IDS.has(item)) {
          loaded.add(item as ChallengeId);
        }
      }
    }
  } catch {
    // Ignore storage access or malformed JSON errors.
  }
  return loaded;
}

function savePersistedChallenges(completed: ReadonlySet<ChallengeId>): void {
  try {
    if (typeof localStorage === 'undefined') {
      return;
    }
    localStorage.setItem(STORAGE_KEY, JSON.stringify([...completed]));
  } catch {
    // Ignore storage quota or private-mode errors.
  }
}

/**
 * Tracks interactive cosmic challenge progress, streaks, and live Goldilocks zone metrics.
 */
export class ChallengeTracker {
  private readonly completed: Set<ChallengeId>;
  private goldilocksDays = 0;
  private binaryDanceDays = 0;
  private maxBlackHoleMassSolar = 0;
  private nearestPlanetFlybyKm: number | null = null;
  private minProperTimeRate = 1.0;
  private maxGwStrain = 0;
  private earthTempK: number | null = null;
  private goldilocksState: GoldilocksZoneState = GoldilocksZoneState.None;

  public constructor() {
    this.completed = loadPersistedChallenges();
  }

  public onScenarioReset(): void {
    this.goldilocksDays = 0;
    this.binaryDanceDays = 0;
    this.maxBlackHoleMassSolar = 0;
    this.nearestPlanetFlybyKm = null;
    this.minProperTimeRate = 1.0;
    this.maxGwStrain = 0;
    this.earthTempK = null;
    this.goldilocksState = GoldilocksZoneState.None;
  }

  public resetProgress(): void {
    this.completed.clear();
    this.onScenarioReset();
    try {
      if (typeof localStorage !== 'undefined') {
        localStorage.removeItem(STORAGE_KEY);
      }
    } catch {
      // Ignore storage errors.
    }
  }

  public update(input: ChallengeUpdateInput): readonly ChallengeProgressItem[] {
    const newlyCompletedIds: ChallengeId[] = [];
    const safeDtDays = Number.isFinite(input.dtDays) && input.dtDays > 0 ? input.dtDays : 0;

    // 1. Goldilocks Architect + live Earth climate gauge.
    let bestEarthTemp: number | null = null;
    let bestBandDist = Number.POSITIVE_INFINITY;
    let anyEarthHabitable = false;
    for (const body of input.bodies) {
      if (body.kind !== BodyKind.Earth) {
        continue;
      }
      const temp = body.effectiveTempK;
      if (!Number.isFinite(temp)) {
        continue;
      }
      const dist = distanceToHabitableBand(temp);
      if (dist < bestBandDist) {
        bestBandDist = dist;
        bestEarthTemp = temp;
      }
      if (dist === 0) {
        anyEarthHabitable = true;
      }
    }
    this.earthTempK = bestEarthTemp;
    this.goldilocksState =
      bestEarthTemp !== null ? classifyGoldilocks(bestEarthTemp) : GoldilocksZoneState.None;

    if (!this.completed.has(ChallengeId.GoldilocksArchitect)) {
      if (anyEarthHabitable) {
        this.goldilocksDays += safeDtDays;
        if (this.goldilocksDays >= GOLDILOCKS_TARGET_DAYS) {
          this.completed.add(ChallengeId.GoldilocksArchitect);
          newlyCompletedIds.push(ChallengeId.GoldilocksArchitect);
        }
      } else {
        this.goldilocksDays = 0;
      }
    }

    // 2. Birth a Black Hole.
    let bhMassNow = 0;
    for (const body of input.bodies) {
      if (body.kind === BodyKind.BlackHole && body.massSolar > bhMassNow) {
        bhMassNow = body.massSolar;
      }
    }
    this.maxBlackHoleMassSolar = Math.max(this.maxBlackHoleMassSolar, bhMassNow);
    const evolvedToBlackHole = input.events.some(
      (ev) =>
        ev.kind === SimEventKind.StellarEvolution &&
        (Math.round(ev.velocity.x) as BodyKind) === BodyKind.BlackHole,
    );
    if (
      !this.completed.has(ChallengeId.BirthABlackHole) &&
      (evolvedToBlackHole || this.maxBlackHoleMassSolar >= BLACK_HOLE_MASS_TARGET_SOLAR)
    ) {
      this.completed.add(ChallengeId.BirthABlackHole);
      newlyCompletedIds.push(ChallengeId.BirthABlackHole);
    }

    // 3. Binary Dance.
    const hadMerger = input.events.some((ev) => ev.kind === SimEventKind.Merger);
    if (!this.completed.has(ChallengeId.BinaryDance)) {
      if (!hadMerger && hasBoundStellarPair(input.bodies)) {
        this.binaryDanceDays += safeDtDays;
        if (this.binaryDanceDays >= BINARY_DANCE_TARGET_DAYS) {
          this.completed.add(ChallengeId.BinaryDance);
          newlyCompletedIds.push(ChallengeId.BinaryDance);
        }
      } else {
        this.binaryDanceDays = 0;
      }
    }

    // 4. Close Flyby (Spaceship Cockpit mode).
    if (input.spaceshipActive) {
      let minPlanetKm: number | null = null;
      for (const body of input.bodies) {
        if (!isPlanetKind(body.kind)) {
          continue;
        }
        const distAu = Math.hypot(
          body.position.x - input.spaceshipPositionAu.x,
          body.position.y - input.spaceshipPositionAu.y,
          body.position.z - input.spaceshipPositionAu.z,
        );
        const distKm = distAu * AU_KM;
        if (minPlanetKm === null || distKm < minPlanetKm) {
          minPlanetKm = distKm;
        }
      }
      if (minPlanetKm !== null) {
        this.nearestPlanetFlybyKm =
          this.nearestPlanetFlybyKm === null
            ? minPlanetKm
            : Math.min(this.nearestPlanetFlybyKm, minPlanetKm);
        if (!this.completed.has(ChallengeId.CloseFlyby) && minPlanetKm <= CLOSE_FLYBY_TARGET_KM) {
          this.completed.add(ChallengeId.CloseFlyby);
          newlyCompletedIds.push(ChallengeId.CloseFlyby);
        }
      }
    }

    // 5. Einstein Witness.
    let lowestRateNow = 1.0;
    for (const body of input.bodies) {
      if (Number.isFinite(body.properTimeRate) && body.properTimeRate < lowestRateNow) {
        lowestRateNow = body.properTimeRate;
      }
    }
    this.minProperTimeRate = Math.min(this.minProperTimeRate, lowestRateNow);
    const safeGw = Number.isFinite(input.gwStrain) ? Math.max(0, input.gwStrain) : 0;
    this.maxGwStrain = Math.max(this.maxGwStrain, safeGw);
    if (
      !this.completed.has(ChallengeId.EinsteinWitness) &&
      (lowestRateNow < DILATION_THRESHOLD || safeGw > GW_STRAIN_THRESHOLD)
    ) {
      this.completed.add(ChallengeId.EinsteinWitness);
      newlyCompletedIds.push(ChallengeId.EinsteinWitness);
    }

    if (newlyCompletedIds.length === 0) {
      return [];
    }
    savePersistedChallenges(this.completed);
    const snapshot = this.getSnapshot();
    return snapshot.items.filter((item) => newlyCompletedIds.includes(item.id));
  }

  public getSnapshot(): ChallengeSnapshot {
    const items: ChallengeProgressItem[] = CHALLENGE_DEFINITIONS.map((def) => {
      const done = this.completed.has(def.id);
      if (done) {
        return {
          id: def.id,
          title: def.title,
          description: def.description,
          completed: true,
          progress: 1,
          statusText: 'Completed',
        };
      }
      switch (def.id) {
        case ChallengeId.GoldilocksArchitect: {
          const days = Math.min(GOLDILOCKS_TARGET_DAYS, this.goldilocksDays);
          return {
            id: def.id,
            title: def.title,
            description: def.description,
            completed: false,
            progress: clamp01(days / GOLDILOCKS_TARGET_DAYS),
            statusText: `${Math.floor(days)} / ${GOLDILOCKS_TARGET_DAYS} d`,
          };
        }
        case ChallengeId.BirthABlackHole: {
          const mass = Math.min(BLACK_HOLE_MASS_TARGET_SOLAR, this.maxBlackHoleMassSolar);
          return {
            id: def.id,
            title: def.title,
            description: def.description,
            completed: false,
            progress: clamp01(mass / BLACK_HOLE_MASS_TARGET_SOLAR),
            statusText:
              mass > 0
                ? `${mass.toFixed(1)} / ${BLACK_HOLE_MASS_TARGET_SOLAR.toFixed(0)} M☉`
                : 'No black hole yet',
          };
        }
        case ChallengeId.BinaryDance: {
          const days = Math.min(BINARY_DANCE_TARGET_DAYS, this.binaryDanceDays);
          return {
            id: def.id,
            title: def.title,
            description: def.description,
            completed: false,
            progress: clamp01(days / BINARY_DANCE_TARGET_DAYS),
            statusText: `${Math.floor(days)} / ${BINARY_DANCE_TARGET_DAYS} d`,
          };
        }
        case ChallengeId.CloseFlyby: {
          if (this.nearestPlanetFlybyKm === null) {
            return {
              id: def.id,
              title: def.title,
              description: def.description,
              completed: false,
              progress: 0,
              statusText: 'Enter Fly mode (V)',
            };
          }
          const progress = clamp01(CLOSE_FLYBY_TARGET_KM / Math.max(this.nearestPlanetFlybyKm, 1));
          return {
            id: def.id,
            title: def.title,
            description: def.description,
            completed: false,
            progress,
            statusText: `Closest: ${(this.nearestPlanetFlybyKm / 1e6).toFixed(2)}M km`,
          };
        }
        case ChallengeId.EinsteinWitness: {
          const dilationProgress = clamp01((1.0 - this.minProperTimeRate) / 0.01);
          const gwProgress = clamp01(this.maxGwStrain / GW_STRAIN_THRESHOLD);
          const progress = Math.max(dilationProgress, gwProgress);
          return {
            id: def.id,
            title: def.title,
            description: def.description,
            completed: false,
            progress,
            statusText: `dτ/dt ${this.minProperTimeRate.toFixed(4)} · h ${this.maxGwStrain.toExponential(1)}`,
          };
        }
      }
    });

    return {
      items,
      completedCount: this.completed.size,
      totalCount: CHALLENGE_DEFINITIONS.length,
      earthTempK: this.earthTempK,
      goldilocksState: this.goldilocksState,
    };
  }
}
