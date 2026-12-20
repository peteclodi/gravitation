//! Pure-Rust zero-unsafe 3D Barnes-Hut `O(N log N)` octree for large-scale
//! galaxy collisions, star clusters, and dense debris fields.

use crate::units::G;
use crate::vec3::Vec3;

const MAX_DEPTH: u32 = 24;

#[derive(Clone, Debug)]
struct OctNode {
    center: Vec3,
    half_size: f64,
    total_mass: f64,
    com_weighted: Vec3,
    com: Vec3,
    body_index: Option<usize>,
    children: [Option<usize>; 8],
    is_leaf: bool,
}

impl OctNode {
    fn new(center: Vec3, half_size: f64) -> Self {
        Self {
            center,
            half_size,
            total_mass: 0.0,
            com_weighted: Vec3::ZERO,
            com: center,
            body_index: None,
            children: [None; 8],
            is_leaf: true,
        }
    }

    #[inline]
    fn octant_for(&self, pos: Vec3) -> usize {
        let mut idx = 0_usize;
        if pos.x >= self.center.x {
            idx |= 1;
        }
        if pos.y >= self.center.y {
            idx |= 2;
        }
        if pos.z >= self.center.z {
            idx |= 4;
        }
        idx
    }

    #[inline]
    fn child_bounds(&self, octant: usize) -> (Vec3, f64) {
        let q = self.half_size * 0.5;
        let cx = self.center.x + if (octant & 1) != 0 { q } else { -q };
        let cy = self.center.y + if (octant & 2) != 0 { q } else { -q };
        let cz = self.center.z + if (octant & 4) != 0 { q } else { -q };
        (Vec3::new(cx, cy, cz), q)
    }
}

/// Arena-backed 3D Barnes-Hut octree for `O(N log N)` Newtonian gravity evaluation.
#[derive(Clone, Debug, Default)]
pub struct BarnesHutTree {
    nodes: Vec<OctNode>,
    positions: Vec<Vec3>,
    masses: Vec<f64>,
    stack: Vec<usize>,
}

impl BarnesHutTree {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Build the octree from parallel slices of positions (AU) and masses (`M_sun`).
    pub fn build(&mut self, positions: &[Vec3], masses: &[f64]) {
        self.nodes.clear();
        self.positions.clear();
        self.masses.clear();
        let n = positions.len().min(masses.len());
        if n == 0 {
            return;
        }

        self.positions.extend_from_slice(&positions[..n]);
        self.masses.extend_from_slice(&masses[..n]);

        let mut min_p = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut max_p = Vec3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        let mut any_massive = false;
        for i in 0..n {
            if self.masses[i] <= 0.0 {
                continue;
            }
            any_massive = true;
            let p = self.positions[i];
            min_p.x = min_p.x.min(p.x);
            min_p.y = min_p.y.min(p.y);
            min_p.z = min_p.z.min(p.z);
            max_p.x = max_p.x.max(p.x);
            max_p.y = max_p.y.max(p.y);
            max_p.z = max_p.z.max(p.z);
        }
        if !any_massive {
            return;
        }

        let center = (min_p + max_p) * 0.5;
        let span = (max_p.x - min_p.x)
            .max(max_p.y - min_p.y)
            .max(max_p.z - min_p.z)
            .max(1e-6);
        let half_size = span * 0.55;

        self.nodes.reserve(n * 2);
        self.nodes.push(OctNode::new(center, half_size));

        for i in 0..n {
            if self.masses[i] > 0.0 {
                self.insert(0, i, 0);
            }
        }

        for node in &mut self.nodes {
            if node.total_mass > 0.0 {
                node.com = node.com_weighted / node.total_mass;
            }
        }
    }

    fn ensure_child(&mut self, node_idx: usize, octant: usize) -> usize {
        if let Some(child_idx) = self.nodes[node_idx].children[octant] {
            return child_idx;
        }
        let (child_center, child_half) = self.nodes[node_idx].child_bounds(octant);
        let child_idx = self.nodes.len();
        self.nodes.push(OctNode::new(child_center, child_half));
        self.nodes[node_idx].children[octant] = Some(child_idx);
        child_idx
    }

    fn insert(&mut self, mut node_idx: usize, body_idx: usize, mut depth: u32) {
        let pos = self.positions[body_idx];
        let mass = self.masses[body_idx];

        loop {
            self.nodes[node_idx].total_mass += mass;
            self.nodes[node_idx].com_weighted += pos * mass;

            if self.nodes[node_idx].is_leaf {
                if let Some(existing_idx) = self.nodes[node_idx].body_index {
                    if depth >= MAX_DEPTH {
                        // Coincident particle fallback: aggregate mass in this leaf.
                        return;
                    }
                    self.nodes[node_idx].is_leaf = false;
                    self.nodes[node_idx].body_index = None;
                    let existing_oct =
                        self.nodes[node_idx].octant_for(self.positions[existing_idx]);
                    let existing_child = self.ensure_child(node_idx, existing_oct);
                    self.insert(existing_child, existing_idx, depth + 1);
                } else {
                    self.nodes[node_idx].body_index = Some(body_idx);
                    return;
                }
            }

            let oct = self.nodes[node_idx].octant_for(pos);
            let next_idx = self.ensure_child(node_idx, oct);
            node_idx = next_idx;
            depth += 1;
        }
    }

    /// Compute gravitational acceleration at `target_pos` (optionally excluding `skip_body_index`).
    pub fn acceleration_at(
        &mut self,
        target_pos: Vec3,
        skip_body_index: Option<usize>,
        theta: f64,
        softening_au: f64,
    ) -> Vec3 {
        if self.nodes.is_empty() {
            return Vec3::ZERO;
        }
        let theta2 = theta * theta;
        let eps2 = softening_au * softening_au;
        let mut acc = Vec3::ZERO;

        self.stack.clear();
        self.stack.push(0);

        while let Some(node_idx) = self.stack.pop() {
            let node = &self.nodes[node_idx];
            if node.total_mass <= 0.0 {
                continue;
            }
            if node.is_leaf {
                if node.body_index == skip_body_index && skip_body_index.is_some() {
                    continue;
                }
                let d = node.com - target_pos;
                let dist2 = d.norm_sq() + eps2;
                let inv_r3 = 1.0 / (dist2 * dist2.sqrt());
                acc += d * (G * node.total_mass * inv_r3);
                continue;
            }

            let d = node.com - target_pos;
            let dist2 = d.norm_sq();
            let s = node.half_size * 2.0;
            if (s * s) < theta2 * dist2 {
                let soft_d2 = dist2 + eps2;
                let inv_r3 = 1.0 / (soft_d2 * soft_d2.sqrt());
                acc += d * (G * node.total_mass * inv_r3);
            } else {
                for child in node.children.iter().flatten() {
                    self.stack.push(*child);
                }
            }
        }

        acc
    }

    /// Compute accelerations for all bodies currently indexed by the tree.
    pub fn compute_accelerations(&mut self, theta: f64, softening_au: f64, out: &mut Vec<Vec3>) {
        let n = self.positions.len();
        out.resize(n, Vec3::ZERO);
        for i in 0..n {
            let pos = self.positions[i];
            out[i] = self.acceleration_at(pos, Some(i), theta, softening_au);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn octree_matches_direct_n2_within_one_percent_and_scales_to_10k() {
        // Deterministic pseudo-random Plummer-like distribution (256 bodies for exact check).
        let mut seed = 0xDEAD_BEEF_1234_5678_u64;
        let mut next_f64 = || -> f64 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            ((seed >> 11) as f64) / ((1_u64 << 53) as f64)
        };

        let n = 256;
        let mut pos = Vec::with_capacity(n);
        let mut mass = Vec::with_capacity(n);
        for _ in 0..n {
            let x = (next_f64() - 0.5) * 20.0;
            let y = (next_f64() - 0.5) * 20.0;
            let z = (next_f64() - 0.5) * 4.0;
            pos.push(Vec3::new(x, y, z));
            mass.push(0.5 + next_f64() * 2.0);
        }

        let eps = 0.05;
        let eps2 = eps * eps;
        let mut direct = vec![Vec3::ZERO; n];
        for i in 0..n {
            let mut a = Vec3::ZERO;
            for j in 0..n {
                if i == j {
                    continue;
                }
                let d = pos[j] - pos[i];
                let r2 = d.norm_sq() + eps2;
                a += d * (G * mass[j] / (r2 * r2.sqrt()));
            }
            direct[i] = a;
        }

        let mut tree = BarnesHutTree::new();
        tree.build(&pos, &mass);
        let mut approx = Vec::new();
        tree.compute_accelerations(0.5, eps, &mut approx);

        let mut err_num = 0.0;
        let mut err_den = 0.0;
        for i in 0..n {
            err_num += (approx[i] - direct[i]).norm();
            err_den += direct[i].norm();
        }
        let rel_err = err_num / err_den;
        assert!(
            rel_err < 0.01,
            "Barnes-Hut theta=0.5 mean relative error expected < 1%, got {:.4}%",
            rel_err * 100.0
        );

        // Scale check: build & query 10,000-body galaxy cloud cleanly with zero panics.
        let n_big = 10_000;
        let mut pos_big = Vec::with_capacity(n_big);
        let mut mass_big = Vec::with_capacity(n_big);
        for i in 0..n_big {
            let r = 0.5 + (i as f64 / n_big as f64) * 30.0;
            let theta = (i as f64) * 2.399_963;
            pos_big.push(Vec3::new(
                r * theta.cos(),
                r * theta.sin(),
                (next_f64() - 0.5) * 0.5,
            ));
            mass_big.push(1.0);
        }
        tree.build(&pos_big, &mass_big);
        let probe_acc = tree.acceleration_at(Vec3::new(15.0, 0.0, 0.0), None, 0.7, 0.1);
        assert!(probe_acc.x.is_finite() && probe_acc.x < 0.0);
    }
}
