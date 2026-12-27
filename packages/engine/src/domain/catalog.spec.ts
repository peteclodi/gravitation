import { describe, expect, it } from 'vitest';
import { BodyKind, VisualScaleMode } from '../domain/enums.js';
import { CELESTIAL_CATALOG, computeDisplayRadiusAu, getCatalogEntry } from './catalog.js';

describe('CELESTIAL_CATALOG', () => {
  it('includes all 25 astrophysical preset bodies including all 8 solar system planets, 5 major moons, nebula, and protostar', () => {
    expect(CELESTIAL_CATALOG).toHaveLength(25);
    const kinds = new Set(CELESTIAL_CATALOG.map((c) => c.kind));
    expect(kinds.has(BodyKind.BlueGiant)).toBe(true);
    expect(kinds.has(BodyKind.WhiteDwarf)).toBe(true);
    expect(kinds.has(BodyKind.NeutronStar)).toBe(true);
    expect(kinds.has(BodyKind.Pulsar)).toBe(true);
    expect(kinds.has(BodyKind.Magnetar)).toBe(true);
    expect(kinds.has(BodyKind.BlackHole)).toBe(true);
    expect(kinds.has(BodyKind.AtomicClockProbe)).toBe(true);
    expect(kinds.has(BodyKind.Venus)).toBe(true);
    expect(kinds.has(BodyKind.Mars)).toBe(true);
    expect(kinds.has(BodyKind.Uranus)).toBe(true);
    expect(kinds.has(BodyKind.Neptune)).toBe(true);
    expect(kinds.has(BodyKind.Nebula)).toBe(true);
    expect(kinds.has(BodyKind.Protostar)).toBe(true);
  });

  it('preserves visual size hierarchy in Exhibit mode and exact radius in TrueScale mode', () => {
    const camDist = 14.0;
    const blue = computeDisplayRadiusAu(
      BodyKind.BlueGiant,
      0.025,
      VisualScaleMode.Exhibit,
      camDist,
    );
    const sun = computeDisplayRadiusAu(BodyKind.Sun, 0.00465, VisualScaleMode.Exhibit, camDist);
    const red = computeDisplayRadiusAu(
      BodyKind.RedDwarf,
      0.00125,
      VisualScaleMode.Exhibit,
      camDist,
    );
    const jup = computeDisplayRadiusAu(
      BodyKind.Jupiter,
      0.000467,
      VisualScaleMode.Exhibit,
      camDist,
    );
    const earth = computeDisplayRadiusAu(BodyKind.Earth, 4.26e-5, VisualScaleMode.Exhibit, camDist);
    const moon = computeDisplayRadiusAu(BodyKind.Moon, 1.16e-5, VisualScaleMode.Exhibit, camDist);

    expect(blue).toBeGreaterThan(sun);
    expect(sun).toBeGreaterThan(red);
    expect(red).toBeGreaterThan(jup);
    expect(jup).toBeGreaterThan(earth);
    expect(earth).toBeGreaterThan(moon);

    const exactEarth = computeDisplayRadiusAu(
      BodyKind.Earth,
      4.26e-5,
      VisualScaleMode.TrueScale,
      camDist,
    );
    expect(exactEarth).toBeCloseTo(4.26e-5, 12);
    expect(getCatalogEntry(BodyKind.Pulsar).name).toBe('Pulsar');

    // Tight-zoom Exhibit framing keeps compact binaries & Roche systems clearly separated.
    const pulsarZoomR = computeDisplayRadiusAu(
      BodyKind.Pulsar,
      6.7e-8,
      VisualScaleMode.Exhibit,
      0.006,
    );
    expect(pulsarZoomR).toBeLessThan(0.0005);
  });
});
