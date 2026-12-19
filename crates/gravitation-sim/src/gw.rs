//! Retarded-time quadrupole gravitational-wave history ring buffer.

/// Fixed capacity of retarded-time quadrupole samples stored for outgoing GW ripples.
pub const GW_HISTORY_CAPACITY: usize = 256;

/// One retarded-time sample of the system quadrupole strain and barycenter position.
#[derive(Copy, Clone, Debug)]
pub struct GwSample {
    pub time_days: f64,
    pub h_plus: f64,
    pub h_cross: f64,
    pub cx: f64,
    pub cy: f64,
}

/// Fixed-capacity history of quadrupole strain values for causal outgoing GW ripples.
#[derive(Debug)]
pub struct GwHistoryRing {
    samples: Vec<GwSample>,
    capacity: usize,
}

impl GwHistoryRing {
    pub fn new(capacity: usize) -> Self {
        Self {
            samples: Vec::with_capacity(capacity),
            capacity: capacity.max(2),
        }
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }

    pub fn push(&mut self, sample: GwSample) {
        if self.samples.len() >= self.capacity {
            self.samples.remove(0);
        }
        self.samples.push(sample);
    }

    pub fn newest(&self) -> Option<GwSample> {
        self.samples.last().copied()
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn span_days(&self) -> f64 {
        match (self.samples.first(), self.samples.last()) {
            (Some(oldest), Some(newest)) => (newest.time_days - oldest.time_days).max(0.0),
            _ => 0.0,
        }
    }

    /// Linearly interpolate `(h_plus, h_cross)` at retarded time `t_ret`.
    pub fn sample_at(&self, t_ret: f64) -> (f64, f64) {
        if self.samples.is_empty() {
            return (0.0, 0.0);
        }
        if self.samples.len() == 1 || t_ret <= self.samples[0].time_days {
            return (self.samples[0].h_plus, self.samples[0].h_cross);
        }
        let last_idx = self.samples.len() - 1;
        if t_ret >= self.samples[last_idx].time_days {
            return (
                self.samples[last_idx].h_plus,
                self.samples[last_idx].h_cross,
            );
        }

        let pos = self.samples.partition_point(|s| s.time_days < t_ret);
        let hi = self.samples[pos];
        let lo = self.samples[pos.saturating_sub(1)];
        let dt = hi.time_days - lo.time_days;
        if dt <= 0.0 {
            return (hi.h_plus, hi.h_cross);
        }
        let alpha = ((t_ret - lo.time_days) / dt).clamp(0.0, 1.0);
        (
            lo.h_plus + (hi.h_plus - lo.h_plus) * alpha,
            lo.h_cross + (hi.h_cross - lo.h_cross) * alpha,
        )
    }
}
