//! Zoom-aware floating label hierarchy, host-satellite gating, and overlap suppression.

use gravitation_core::BodyKind;

/// Label priority tier shared across native desktop, Linux/Crostini, and Android HUDs.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum LabelSignificance {
    Primary,
    MinorPlanet,
    Satellite,
}

/// Information density rendered inside a floating body pill.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum LabelDetailLevel {
    Minimal,
    Detailed,
}

/// Projected screen-space body metadata evaluated by [`filter_projected_labels`].
#[derive(Debug, Copy, Clone)]
pub struct LabelCandidate {
    pub id: u64,
    pub kind: BodyKind,
    pub rel_pos: [f64; 3],
    pub mass_solar: f64,
    pub cam_dist_au: f64,
    pub screen_x: f32,
    pub screen_y: f32,
    pub screen_radius_px: f32,
}

/// Output entry selecting a candidate index and its resolved detail level.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct FilteredLabelRef {
    pub candidate_index: usize,
    pub significance: LabelSignificance,
    pub detail_level: LabelDetailLevel,
}

pub fn classify_label_significance(kind: BodyKind) -> LabelSignificance {
    match kind {
        BodyKind::Moon
        | BodyKind::Io
        | BodyKind::Europa
        | BodyKind::Ganymede
        | BodyKind::Callisto
        | BodyKind::Titan => LabelSignificance::Satellite,
        BodyKind::Mercury
        | BodyKind::Venus
        | BodyKind::Mars
        | BodyKind::AtomicClockProbe
        | BodyKind::Custom => LabelSignificance::MinorPlanet,
        _ => LabelSignificance::Primary,
    }
}

fn is_star_kind(kind: BodyKind) -> bool {
    matches!(
        kind,
        BodyKind::Sun
            | BodyKind::BlueGiant
            | BodyKind::RedDwarf
            | BodyKind::WhiteDwarf
            | BodyKind::NeutronStar
            | BodyKind::Pulsar
            | BodyKind::Magnetar
            | BodyKind::BlackHole
            | BodyKind::Protostar
    )
}

fn significance_rank(sig: LabelSignificance) -> u8 {
    match sig {
        LabelSignificance::Primary => 3,
        LabelSignificance::MinorPlanet => 2,
        LabelSignificance::Satellite => 1,
    }
}

fn find_nearest_host(
    sat: &LabelCandidate,
    candidates: &[LabelCandidate],
) -> Option<LabelCandidate> {
    let mut best: Option<LabelCandidate> = None;
    let mut best_d2 = 0.15_f64 * 0.15_f64;
    for other in candidates {
        if other.id == sat.id
            || is_star_kind(other.kind)
            || other.mass_solar <= sat.mass_solar * 5.0
        {
            continue;
        }
        let dx = other.rel_pos[0] - sat.rel_pos[0];
        let dy = other.rel_pos[1] - sat.rel_pos[1];
        let dz = other.rel_pos[2] - sat.rel_pos[2];
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 <= best_d2 {
            best_d2 = d2;
            best = Some(*other);
        }
    }
    best
}

/// Filter, rank, and declutter projected body labels using identical thresholds to the Web PWA.
pub fn filter_projected_labels(
    candidates: &[LabelCandidate],
    selected_body_id: Option<u64>,
    followed_body_id: Option<u64>,
    max_labels: usize,
) -> Vec<FilteredLabelRef> {
    #[derive(Copy, Clone)]
    struct Ranked {
        idx: usize,
        sig: LabelSignificance,
        detail: LabelDetailLevel,
        pinned: bool,
        rank: u8,
        cam_dist: f64,
        sx: f32,
        sy: f32,
    }

    let mut ranked = Vec::with_capacity(candidates.len());
    for (idx, c) in candidates.iter().enumerate() {
        let sig = classify_label_significance(c.kind);
        let pinned = selected_body_id == Some(c.id) || followed_body_id == Some(c.id);

        let (show, detailed) = match sig {
            LabelSignificance::Primary => (
                true,
                pinned || c.screen_radius_px >= 18.0 || c.cam_dist_au <= 2.4,
            ),
            LabelSignificance::MinorPlanet => (
                pinned || c.cam_dist_au <= 12.0 || c.screen_radius_px >= 6.0,
                pinned || c.screen_radius_px >= 16.0 || c.cam_dist_au <= 1.8,
            ),
            LabelSignificance::Satellite => {
                if let Some(host) = find_nearest_host(c, candidates) {
                    let sep_px = (c.screen_x - host.screen_x).hypot(c.screen_y - host.screen_y);
                    (
                        pinned
                            || (host.cam_dist_au <= 2.2
                                && (host.screen_radius_px >= 16.0 || sep_px >= 26.0)),
                        pinned || c.cam_dist_au <= 0.35 || c.screen_radius_px >= 14.0,
                    )
                } else {
                    (
                        pinned || c.cam_dist_au <= 12.0 || c.screen_radius_px >= 6.0,
                        pinned || c.screen_radius_px >= 16.0 || c.cam_dist_au <= 1.8,
                    )
                }
            }
        };

        if show {
            ranked.push(Ranked {
                idx,
                sig,
                detail: if detailed {
                    LabelDetailLevel::Detailed
                } else {
                    LabelDetailLevel::Minimal
                },
                pinned,
                rank: significance_rank(sig),
                cam_dist: c.cam_dist_au,
                sx: c.screen_x,
                sy: c.screen_y,
            });
        }
    }

    ranked.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.rank.cmp(&a.rank))
            .then_with(|| a.cam_dist.total_cmp(&b.cam_dist))
    });

    let mut accepted: Vec<Ranked> = Vec::with_capacity(max_labels.min(ranked.len()));
    for item in ranked {
        if accepted.len() >= max_labels {
            break;
        }
        let overlaps = !item.pinned
            && accepted
                .iter()
                .any(|ex| (ex.sx - item.sx).abs() < 42.0 && (ex.sy - item.sy).abs() < 18.0);
        if overlaps {
            continue;
        }
        accepted.push(item);
    }

    accepted
        .into_iter()
        .map(|item| FilteredLabelRef {
            candidate_index: item.idx,
            significance: item.sig,
            detail_level: item.detail,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::too_many_arguments)]
    fn cand(
        id: u64,
        kind: BodyKind,
        rx: f64,
        mass: f64,
        dist: f64,
        sx: f32,
        sy: f32,
        r_px: f32,
    ) -> LabelCandidate {
        LabelCandidate {
            id,
            kind,
            rel_pos: [rx, 0.0, 0.0],
            mass_solar: mass,
            cam_dist_au: dist,
            screen_x: sx,
            screen_y: sy,
            screen_radius_px: r_px,
        }
    }

    #[test]
    fn hides_moons_and_distant_minor_planets_until_zoomed() {
        let items = [
            cand(1, BodyKind::Sun, 0.0, 1.0, 22.0, 200.0, 200.0, 12.0),
            cand(2, BodyKind::Earth, 1.0, 3e-6, 22.0, 400.0, 200.0, 6.0),
            cand(3, BodyKind::Moon, 1.0025, 3.7e-8, 22.0, 404.0, 202.0, 2.0),
            cand(4, BodyKind::Mercury, 0.39, 1.6e-7, 22.0, 260.0, 200.0, 3.0),
        ];
        let out = filter_projected_labels(&items, None, None, 16);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].candidate_index, 0);
        assert_eq!(out[0].detail_level, LabelDetailLevel::Minimal);
        assert_eq!(out[1].candidate_index, 1);
        assert_eq!(out[1].detail_level, LabelDetailLevel::Minimal);

        let zoomed = [
            cand(2, BodyKind::Earth, 1.0, 3e-6, 0.8, 500.0, 360.0, 42.0),
            cand(3, BodyKind::Moon, 1.0025, 3.7e-8, 0.8, 580.0, 365.0, 8.0),
        ];
        let zout = filter_projected_labels(&zoomed, None, None, 16);
        assert_eq!(zout.len(), 2);
        assert_eq!(zout[0].detail_level, LabelDetailLevel::Detailed);
        assert_eq!(zout[1].detail_level, LabelDetailLevel::Minimal);
    }

    #[test]
    fn pinned_body_always_detailed_and_overlap_suppressed() {
        let items = [
            cand(1, BodyKind::Sun, 0.0, 1.0, 20.0, 500.0, 300.0, 10.0),
            cand(2, BodyKind::Jupiter, 5.0, 9.5e-4, 25.0, 515.0, 305.0, 8.0),
            cand(3, BodyKind::Moon, 0.01, 3.7e-8, 20.0, 505.0, 302.0, 2.0),
        ];
        let out = filter_projected_labels(&items, Some(3), None, 16);
        assert!(out
            .iter()
            .any(|l| l.candidate_index == 2 && l.detail_level == LabelDetailLevel::Detailed));
        assert!(!out.iter().any(|l| l.candidate_index == 1));
    }
}
