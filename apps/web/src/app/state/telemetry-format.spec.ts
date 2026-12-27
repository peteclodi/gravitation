import { OrbitClassification } from '@gravitation/engine/core';
import { describe, expect, it } from 'vitest';
import {
  auPerDayToKmPerSec,
  classifyEarthClimate,
  formatOrbitClassification,
  formatScientific,
  formatSimTime,
  SCENARIO_OPTIONS,
} from './telemetry-format.js';

describe('telemetry-format helpers', () => {
  it('lists all 8 built-in scenarios', () => {
    expect(SCENARIO_OPTIONS).toHaveLength(8);
  });

  it('converts AU/day to realistic Earth orbital speed (~29.78 km/s)', () => {
    const earthSpeedAuPerDay = 0.01720209895;
    expect(auPerDayToKmPerSec(earthSpeedAuPerDay)).toBeCloseTo(29.7847, 2);
  });

  it('classifies Earth radiative climates accurately', () => {
    expect(classifyEarthClimate(160).label).toContain('Frozen');
    expect(classifyEarthClimate(288).label).toBe('Habitable');
    expect(classifyEarthClimate(350).label).toContain('Hot');
    expect(classifyEarthClimate(450).label).toContain('Boiling');
  });

  it('formats orbit classifications, scientific notation, and simulation time', () => {
    expect(formatOrbitClassification(OrbitClassification.StableCircular).label).toBe(
      'Stable Circular',
    );
    expect(formatOrbitClassification(OrbitClassification.CollisionCourse).colorHex).toBe('#ff5c5c');
    expect(formatScientific(1.48e-14, 2)).toBe('1.48e-14');
    expect(formatScientific(0)).toBe('0');
    expect(formatSimTime(120)).toBe('120.0 d');
    expect(formatSimTime(730.5)).toBe('2.00 yr');
  });
});
