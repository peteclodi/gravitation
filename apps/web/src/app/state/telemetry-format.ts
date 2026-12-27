import { OrbitClassification, ScenarioKind } from '@gravitation/engine/core';

export interface ScenarioOption {
  readonly kind: ScenarioKind;
  readonly label: string;
}

export const SCENARIO_OPTIONS: readonly ScenarioOption[] = [
  { kind: ScenarioKind.OurSolarSystem, label: 'Our Solar System' },
  { kind: ScenarioKind.MassiveVsCompact, label: 'Massive vs. Compact' },
  { kind: ScenarioKind.BinaryPulsarInspiral, label: 'Binary Pulsar Inspiral' },
  { kind: ScenarioKind.JupiterGravityAssist, label: 'Jupiter Gravity Assist' },
  { kind: ScenarioKind.EinsteinsRelativityLab, label: "Einstein's Relativity Lab" },
  { kind: ScenarioKind.RocheTidalShredding, label: 'Roche Tidal Shredding' },
  { kind: ScenarioKind.CollidingGalaxies, label: 'Colliding Galaxies' },
  { kind: ScenarioKind.BlankCosmos, label: 'Blank Cosmos' },
];

export interface ClimateStatus {
  readonly label: string;
  readonly toneHex: string;
}

const AU_METERS = 1.495_978_707e11;
const DAY_SECONDS = 86_400;

export function auPerDayToKmPerSec(speedAuPerDay: number): number {
  return (speedAuPerDay * AU_METERS) / (DAY_SECONDS * 1000);
}

export function auToKm(au: number): number {
  return (au * AU_METERS) / 1000;
}

export function formatOrbitClassification(classification: OrbitClassification): {
  label: string;
  colorHex: string;
} {
  switch (classification) {
    case OrbitClassification.StableCircular:
      return { label: 'Stable Circular', colorHex: '#4dff9e' };
    case OrbitClassification.BoundEllipse:
      return { label: 'Bound Ellipse', colorHex: '#5cc8ff' };
    case OrbitClassification.UnstableOutsideHillSphere:
      return { label: 'Outside Hill Sphere', colorHex: '#ffd166' };
    case OrbitClassification.EscapeTrajectory:
      return { label: 'Escape Trajectory', colorHex: '#ff9f43' };
    case OrbitClassification.CollisionCourse:
      return { label: 'Collision Course', colorHex: '#ff5c5c' };
    case OrbitClassification.FreeSpace:
      return { label: 'Free Space', colorHex: '#c8d4e8' };
  }
}

export function classifyEarthClimate(tempK: number): ClimateStatus {
  if (tempK < 258) {
    return { label: 'Frozen (Snowball)', toneHex: '#8ad4ff' };
  }
  if (tempK <= 325) {
    return { label: 'Habitable', toneHex: '#4dff9e' };
  }
  if (tempK <= 373) {
    return { label: 'Greenhouse Hot', toneHex: '#ffd166' };
  }
  return { label: 'Scorched / Boiling', toneHex: '#ff6b4a' };
}

export function formatScientific(value: number, digits = 2): string {
  if (!Number.isFinite(value)) {
    return '—';
  }
  if (Math.abs(value) === 0) {
    return '0';
  }
  if (Math.abs(value) >= 1e-3 && Math.abs(value) < 1e4) {
    return value.toFixed(digits);
  }
  return value.toExponential(digits);
}

export function formatSimTime(days: number): string {
  if (Math.abs(days) < 365.25) {
    return `${days.toFixed(1)} d`;
  }
  return `${(days / 365.25).toFixed(2)} yr`;
}
