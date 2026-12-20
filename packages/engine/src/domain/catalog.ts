import { BodyKind, CatalogTab, VisualScaleMode } from './enums.js';
import { CatalogEntry } from './types.js';

/**
 * Authoritative metadata for all 13 astrophysical catalog presets.
 */
export const CELESTIAL_CATALOG: readonly CatalogEntry[] = [
  {
    kind: BodyKind.BlueGiant,
    tab: CatalogTab.StarsAndWorlds,
    name: 'Blue Giant',
    shortName: 'Blue',
    massLabel: '12 M☉',
    radiusLabel: '5.5 R☉',
    factCard: 'Luminous B-type main-sequence star dominating local spacetime curvature.',
    accentHex: '#63b3ff',
    shortcutKey: '1',
    exhibitRadiusAu: 0.24,
  },
  {
    kind: BodyKind.Sun,
    tab: CatalogTab.StarsAndWorlds,
    name: 'Our Sun',
    shortName: 'Sun',
    massLabel: '1.0 M☉',
    radiusLabel: '695,700 km',
    factCard: 'G2V main-sequence star powering Earth with 3.83 × 10²⁶ W of radiative flux.',
    accentHex: '#ffcf5c',
    shortcutKey: '2',
    exhibitRadiusAu: 0.14,
  },
  {
    kind: BodyKind.RedDwarf,
    tab: CatalogTab.StarsAndWorlds,
    name: 'Red Dwarf',
    shortName: 'Red',
    massLabel: '0.25 M☉',
    radiusLabel: '0.27 R☉',
    factCard: 'Cool convective M-type star that burns hydrogen for trillions of years.',
    accentHex: '#ff6b4a',
    shortcutKey: '3',
    exhibitRadiusAu: 0.085,
  },
  {
    kind: BodyKind.WhiteDwarf,
    tab: CatalogTab.StarsAndWorlds,
    name: 'White Dwarf',
    shortName: 'White',
    massLabel: '0.8 M☉',
    radiusLabel: '7,000 km',
    factCard: 'Nearly a solar mass crushed into an Earth-sized carbon-oxygen degenerate core.',
    accentHex: '#dceeff',
    shortcutKey: '4',
    exhibitRadiusAu: 0.055,
  },
  {
    kind: BodyKind.Jupiter,
    tab: CatalogTab.StarsAndWorlds,
    name: 'Jupiter',
    shortName: 'Jupiter',
    massLabel: '317.8 M⊕',
    radiusLabel: '69,911 km',
    factCard: 'Gas giant capable of dramatic slingshot gravity assists and sculpting orbits.',
    accentHex: '#e2a970',
    shortcutKey: '5',
    exhibitRadiusAu: 0.072,
  },
  {
    kind: BodyKind.Earth,
    tab: CatalogTab.StarsAndWorlds,
    name: 'Earth',
    shortName: 'Earth',
    massLabel: '1.0 M⊕',
    radiusLabel: '6,371 km',
    factCard: 'Live Stefan–Boltzmann climate: freezes past ~1.7 AU, boils close to hot stars.',
    accentHex: '#4ea8ff',
    shortcutKey: '6',
    exhibitRadiusAu: 0.036,
  },
  {
    kind: BodyKind.Moon,
    tab: CatalogTab.StarsAndWorlds,
    name: 'The Moon',
    shortName: 'Moon',
    massLabel: '0.0123 M⊕',
    radiusLabel: '1,737 km',
    factCard: 'Drops cleanly into Earth’s Hill sphere using co-moving hierarchical auto-orbit.',
    accentHex: '#c8ced8',
    shortcutKey: '7',
    exhibitRadiusAu: 0.018,
  },
  {
    kind: BodyKind.NeutronStar,
    tab: CatalogTab.CompactAndRelativistic,
    name: 'Neutron Star',
    shortName: 'Neutron',
    massLabel: '1.4 M☉',
    radiusLabel: '12 km',
    factCard: 'Ultra-dense remnant producing steep spacetime wells and strong time dilation.',
    accentHex: '#8fe6ff',
    shortcutKey: '',
    exhibitRadiusAu: 0.04,
  },
  {
    kind: BodyKind.Pulsar,
    tab: CatalogTab.CompactAndRelativistic,
    name: 'Pulsar',
    shortName: 'Pulsar',
    massLabel: '1.6 M☉',
    radiusLabel: '12 km',
    factCard: 'Rapidly spinning magnetized neutron star sweeping twin synchrotron beams.',
    accentHex: '#7cf7ff',
    shortcutKey: '',
    exhibitRadiusAu: 0.042,
  },
  {
    kind: BodyKind.BlackHole,
    tab: CatalogTab.CompactAndRelativistic,
    name: 'Black Hole',
    shortName: 'BH',
    massLabel: '10 M☉',
    radiusLabel: '29.5 km rₛ',
    factCard: 'Event horizon shadow, 1.5 rₛ photon ring, Einstein lensing, and strong GW chirps.',
    accentHex: '#ff9d5c',
    shortcutKey: '',
    exhibitRadiusAu: 0.068,
  },
  {
    kind: BodyKind.Mercury,
    tab: CatalogTab.CompactAndRelativistic,
    name: 'Mercury',
    shortName: 'Mercury',
    massLabel: '0.055 M⊕',
    radiusLabel: '2,440 km',
    factCard: 'Classic testbed of Einstein’s 42.98″/century 1PN perihelion precession.',
    accentHex: '#b8a99a',
    shortcutKey: '',
    exhibitRadiusAu: 0.022,
  },
  {
    kind: BodyKind.Saturn,
    tab: CatalogTab.CompactAndRelativistic,
    name: 'Saturn',
    shortName: 'Saturn',
    massLabel: '95.2 M⊕',
    radiusLabel: '58,232 km',
    factCard: 'Ringed gas giant accompanied by live gravitationally perturbed particle rings.',
    accentHex: '#e8d094',
    shortcutKey: '',
    exhibitRadiusAu: 0.064,
  },
  {
    kind: BodyKind.AtomicClockProbe,
    tab: CatalogTab.CompactAndRelativistic,
    name: 'Atomic Clock',
    shortName: 'Clock',
    massLabel: '≈ 0 (test)',
    radiusLabel: 'Probe',
    factCard: 'Massless probe comparing proper time τ against coordinate time t.',
    accentHex: '#80ffba',
    shortcutKey: '',
    exhibitRadiusAu: 0.015,
  },
  {
    kind: BodyKind.Magnetar,
    tab: CatalogTab.CompactAndRelativistic,
    name: 'Magnetar',
    shortName: 'Magnetar',
    massLabel: '1.8 M☉',
    radiusLabel: '12 km',
    factCard:
      'Ultra-magnetized neutron star with 10¹⁵ G twisted dipole fields and starquake flares.',
    accentHex: '#d946ef',
    shortcutKey: '',
    exhibitRadiusAu: 0.036,
  },
];

const CATALOG_BY_KIND = new Map<BodyKind, CatalogEntry>(
  CELESTIAL_CATALOG.map((entry) => [entry.kind, entry]),
);

export function getCatalogEntry(kind: BodyKind): CatalogEntry {
  const entry = CATALOG_BY_KIND.get(kind);
  if (entry !== undefined) {
    return entry;
  }
  return {
    kind: BodyKind.Custom,
    tab: CatalogTab.StarsAndWorlds,
    name: 'Custom Body',
    shortName: 'Custom',
    massLabel: 'Custom',
    radiusLabel: 'Custom',
    factCard: 'User-defined celestial body.',
    accentHex: '#ffffff',
    shortcutKey: '',
    exhibitRadiusAu: 0.03,
  };
}

/**
 * Compute rendered sphere radius in AU without altering underlying physics.
 * Exhibit mode keeps every body clearly visible while preserving hierarchy.
 */
export function computeDisplayRadiusAu(
  kind: BodyKind,
  physicalRadiusAu: number,
  scaleMode: VisualScaleMode,
  cameraDistanceAu: number,
): number {
  if (scaleMode === VisualScaleMode.TrueScale) {
    return Math.max(physicalRadiusAu, 1e-9);
  }
  const entry = getCatalogEntry(kind);
  const scaleWithZoom = Math.max(cameraDistanceAu / 14.0, 1e-5);
  const minVisual = Math.min(
    entry.exhibitRadiusAu * Math.min(scaleWithZoom, 3.0),
    cameraDistanceAu * 0.14,
  );
  return Math.max(physicalRadiusAu, minVisual);
}
