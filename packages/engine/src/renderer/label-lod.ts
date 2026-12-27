import { BodyKind, LabelDetailLevel, LabelSignificance } from '../domain/enums.js';

export interface LabelCandidate {
  readonly id: number;
  readonly kind: BodyKind;
  readonly name: string;
  readonly shortName: string;
  readonly massLabel: string;
  readonly tempK: number;
  readonly accentHex: string;
  readonly habitable: boolean;
  readonly rx: number;
  readonly ry: number;
  readonly rz: number;
  readonly massSolar: number;
  readonly camDistAu: number;
  readonly screenX: number;
  readonly screenY: number;
  readonly screenRadiusPx: number;
}

export interface FilteredLabel {
  readonly candidate: LabelCandidate;
  readonly significance: LabelSignificance;
  readonly detailLevel: LabelDetailLevel;
}

export function classifyLabelSignificance(kind: BodyKind): LabelSignificance {
  switch (kind) {
    case BodyKind.Moon:
    case BodyKind.Io:
    case BodyKind.Europa:
    case BodyKind.Ganymede:
    case BodyKind.Callisto:
    case BodyKind.Titan:
      return LabelSignificance.Satellite;
    case BodyKind.Mercury:
    case BodyKind.Venus:
    case BodyKind.Mars:
    case BodyKind.AtomicClockProbe:
    case BodyKind.Custom:
      return LabelSignificance.MinorPlanet;
    default:
      return LabelSignificance.Primary;
  }
}

function isStarKind(kind: BodyKind): boolean {
  return (
    kind === BodyKind.Sun ||
    kind === BodyKind.BlueGiant ||
    kind === BodyKind.RedDwarf ||
    kind === BodyKind.WhiteDwarf ||
    kind === BodyKind.NeutronStar ||
    kind === BodyKind.Pulsar ||
    kind === BodyKind.Magnetar ||
    kind === BodyKind.BlackHole ||
    kind === BodyKind.Protostar
  );
}

function significanceRank(sig: LabelSignificance): number {
  switch (sig) {
    case LabelSignificance.Primary:
      return 3;
    case LabelSignificance.MinorPlanet:
      return 2;
    case LabelSignificance.Satellite:
      return 1;
  }
}

function findNearestHost(
  sat: LabelCandidate,
  candidates: readonly LabelCandidate[],
): LabelCandidate | null {
  let bestHost: LabelCandidate | null = null;
  let bestDistSq = 0.15 * 0.15;
  for (const other of candidates) {
    if (other.id === sat.id || isStarKind(other.kind)) {
      continue;
    }
    if (other.massSolar <= sat.massSolar * 5) {
      continue;
    }
    const dx = other.rx - sat.rx;
    const dy = other.ry - sat.ry;
    const dz = other.rz - sat.rz;
    const d2 = dx * dx + dy * dy + dz * dz;
    if (d2 <= bestDistSq) {
      bestDistSq = d2;
      bestHost = other;
    }
  }
  return bestHost;
}

/**
 * Filter and prioritize floating body labels based on zoom distance, body significance,
 * satellite-host proximity, and screen-space overlap suppression.
 */
export function filterProjectedLabels(
  candidates: readonly LabelCandidate[],
  selectedBodyId: number | null,
  followedBodyId: number | null,
  maxLabels = 16,
): FilteredLabel[] {
  const eligible: Array<{
    readonly candidate: LabelCandidate;
    readonly significance: LabelSignificance;
    readonly detailLevel: LabelDetailLevel;
    readonly pinned: boolean;
    readonly rank: number;
  }> = [];

  for (const c of candidates) {
    const significance = classifyLabelSignificance(c.kind);
    const pinned = c.id === selectedBodyId || c.id === followedBodyId;

    let show: boolean;
    let detailed: boolean;

    if (significance === LabelSignificance.Primary) {
      show = true;
      detailed = pinned || c.screenRadiusPx >= 18 || c.camDistAu <= 2.4;
    } else if (significance === LabelSignificance.MinorPlanet) {
      show = pinned || c.camDistAu <= 12.0 || c.screenRadiusPx >= 6.0;
      detailed = pinned || c.screenRadiusPx >= 16 || c.camDistAu <= 1.8;
    } else {
      const host = findNearestHost(c, candidates);
      if (host !== null) {
        const sepPx = Math.hypot(c.screenX - host.screenX, c.screenY - host.screenY);
        show = pinned || (host.camDistAu <= 2.2 && (host.screenRadiusPx >= 16 || sepPx >= 26));
        detailed = pinned || c.camDistAu <= 0.35 || c.screenRadiusPx >= 14;
      } else {
        show = pinned || c.camDistAu <= 12.0 || c.screenRadiusPx >= 6.0;
        detailed = pinned || c.screenRadiusPx >= 16 || c.camDistAu <= 1.8;
      }
    }

    if (!show) {
      continue;
    }

    eligible.push({
      candidate: c,
      significance,
      detailLevel: detailed ? LabelDetailLevel.Detailed : LabelDetailLevel.Minimal,
      pinned,
      rank: significanceRank(significance),
    });
  }

  eligible.sort((a, b) => {
    if (a.pinned !== b.pinned) {
      return a.pinned ? -1 : 1;
    }
    if (a.rank !== b.rank) {
      return b.rank - a.rank;
    }
    return a.candidate.camDistAu - b.candidate.camDistAu;
  });

  const accepted: FilteredLabel[] = [];
  for (const item of eligible) {
    if (accepted.length >= maxLabels) {
      break;
    }
    const overlaps =
      !item.pinned &&
      accepted.some(
        (existing) =>
          Math.abs(existing.candidate.screenX - item.candidate.screenX) < 42 &&
          Math.abs(existing.candidate.screenY - item.candidate.screenY) < 18,
      );
    if (overlaps) {
      continue;
    }
    accepted.push({
      candidate: item.candidate,
      significance: item.significance,
      detailLevel: item.detailLevel,
    });
  }

  return accepted;
}
