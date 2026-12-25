import { describe, expect, it } from 'vitest';
import { BodyKind, LabelDetailLevel, LabelSignificance } from '../domain/enums.js';
import {
  classifyLabelSignificance,
  filterProjectedLabels,
  type LabelCandidate,
} from './label-lod.js';

function makeCandidate(
  overrides: Partial<LabelCandidate> & { id: number; kind: BodyKind },
): LabelCandidate {
  return {
    name: `Body ${overrides.id}`,
    shortName: `B${overrides.id}`,
    massLabel: '1.0 M⊕',
    tempK: 288,
    accentHex: '#ffffff',
    habitable: false,
    rx: 0,
    ry: 0,
    rz: 0,
    massSolar: 3e-6,
    camDistAu: 20,
    screenX: 400,
    screenY: 300,
    screenRadiusPx: 8,
    ...overrides,
  };
}

describe('label LOD filtering', () => {
  it('classifies stars, large planets, minor planets, and moons accurately', () => {
    expect(classifyLabelSignificance(BodyKind.Sun)).toBe(LabelSignificance.Primary);
    expect(classifyLabelSignificance(BodyKind.Jupiter)).toBe(LabelSignificance.Primary);
    expect(classifyLabelSignificance(BodyKind.Earth)).toBe(LabelSignificance.Primary);
    expect(classifyLabelSignificance(BodyKind.Mercury)).toBe(LabelSignificance.MinorPlanet);
    expect(classifyLabelSignificance(BodyKind.Mars)).toBe(LabelSignificance.MinorPlanet);
    expect(classifyLabelSignificance(BodyKind.Moon)).toBe(LabelSignificance.Satellite);
    expect(classifyLabelSignificance(BodyKind.Titan)).toBe(LabelSignificance.Satellite);
  });

  it('shows minimal labels for primary bodies and hides moons & distant minor planets when zoomed out', () => {
    const candidates = [
      makeCandidate({
        id: 1,
        kind: BodyKind.Sun,
        massSolar: 1.0,
        camDistAu: 22,
        screenX: 200,
        screenY: 200,
      }),
      makeCandidate({
        id: 2,
        kind: BodyKind.Earth,
        massSolar: 3e-6,
        rx: 1.0,
        camDistAu: 22,
        screenX: 400,
        screenY: 200,
      }),
      makeCandidate({
        id: 3,
        kind: BodyKind.Moon,
        massSolar: 3.7e-8,
        rx: 1.0025,
        camDistAu: 22,
        screenX: 404,
        screenY: 202,
      }),
      makeCandidate({
        id: 4,
        kind: BodyKind.Mercury,
        massSolar: 1.6e-7,
        rx: 0.39,
        camDistAu: 22,
        screenX: 260,
        screenY: 200,
        screenRadiusPx: 3,
      }),
      makeCandidate({
        id: 5,
        kind: BodyKind.Jupiter,
        massSolar: 9.5e-4,
        rx: 5.2,
        camDistAu: 22,
        screenX: 650,
        screenY: 200,
      }),
    ];

    const out = filterProjectedLabels(candidates, null, null);
    const ids = out.map((l) => l.candidate.id);
    expect(ids).toEqual([1, 2, 5]);
    expect(out.every((l) => l.detailLevel === LabelDetailLevel.Minimal)).toBe(true);
  });

  it('reveals satellites and detailed info when zoomed into the host planet', () => {
    const candidates = [
      makeCandidate({
        id: 2,
        kind: BodyKind.Earth,
        massSolar: 3e-6,
        rx: 1.0,
        camDistAu: 0.8,
        screenX: 500,
        screenY: 360,
        screenRadiusPx: 42,
      }),
      makeCandidate({
        id: 3,
        kind: BodyKind.Moon,
        massSolar: 3.7e-8,
        rx: 1.0025,
        camDistAu: 0.8,
        screenX: 580,
        screenY: 365,
        screenRadiusPx: 8,
      }),
    ];

    const out = filterProjectedLabels(candidates, null, null);
    const earth = out.find((l) => l.candidate.id === 2);
    const moon = out.find((l) => l.candidate.id === 3);
    expect(earth?.detailLevel).toBe(LabelDetailLevel.Detailed);
    expect(moon?.detailLevel).toBe(LabelDetailLevel.Minimal);
  });

  it('always shows detailed label for selected/followed body and suppresses overlapping clutter', () => {
    const candidates = [
      makeCandidate({
        id: 1,
        kind: BodyKind.Sun,
        massSolar: 1.0,
        camDistAu: 20,
        screenX: 500,
        screenY: 300,
      }),
      makeCandidate({
        id: 2,
        kind: BodyKind.Jupiter,
        massSolar: 9.5e-4,
        rx: 5.0,
        camDistAu: 25,
        screenX: 515,
        screenY: 305,
      }),
      makeCandidate({
        id: 3,
        kind: BodyKind.Moon,
        massSolar: 3.7e-8,
        rx: 0.01,
        camDistAu: 20,
        screenX: 505,
        screenY: 302,
      }),
    ];

    const out = filterProjectedLabels(candidates, 3, null);
    expect(
      out.some((l) => l.candidate.id === 3 && l.detailLevel === LabelDetailLevel.Detailed),
    ).toBe(true);
    // Primary Sun & Jupiter overlapping each other: only higher-priority Sun kept besides pinned Moon.
    expect(out.some((l) => l.candidate.id === 2)).toBe(false);
  });
});
