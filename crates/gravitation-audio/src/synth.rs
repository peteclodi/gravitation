//! Zero-allocation procedural stereo synthesizer for cosmic ambience, GW chirps,
//! merger ringdowns, Roche disruptions, and spaceship cockpit telemetry audio.

use std::f32::consts::TAU;

/// Stateful stereo DSP synthesizer driven from simulation telemetry.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct CosmicSynth {
    muted: bool,
    target_volume: f32,
    current_gain: f32,

    drone_phase_a: f32,
    drone_phase_b: f32,
    lfo_phase: f32,
    gw_phase: f32,
    merger_phase: f32,
    sub_phase: f32,
    roche_phase_a: f32,
    roche_phase_b: f32,
    roche_phase_c: f32,
    ship_phase: f32,
    shield_phase: f32,
    shield_lfo_phase: f32,

    gw_strain: f32,
    merger_env: f32,
    merger_intensity: f32,
    roche_env: f32,
    ship_active: bool,
    ship_throttle: f32,
    shield_active: bool,
}

impl Default for CosmicSynth {
    fn default() -> Self {
        Self::new()
    }
}

impl CosmicSynth {
    /// Creates a new synthesizer muted by default.
    pub fn new() -> Self {
        Self {
            muted: true,
            target_volume: 0.35,
            current_gain: 0.0,
            drone_phase_a: 0.0,
            drone_phase_b: 0.0,
            lfo_phase: 0.0,
            gw_phase: 0.0,
            merger_phase: 0.0,
            sub_phase: 0.0,
            roche_phase_a: 0.0,
            roche_phase_b: 0.0,
            roche_phase_c: 0.0,
            ship_phase: 0.0,
            shield_phase: 0.0,
            shield_lfo_phase: 0.0,
            gw_strain: 0.0,
            merger_env: 0.0,
            merger_intensity: 0.5,
            roche_env: 0.0,
            ship_active: false,
            ship_throttle: 0.0,
            shield_active: false,
        }
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    pub fn master_volume(&self) -> f32 {
        self.target_volume
    }

    pub fn set_master_volume(&mut self, volume: f32) {
        if volume.is_finite() {
            self.target_volume = volume.clamp(0.0, 1.0);
        }
    }

    pub fn update_telemetry(
        &mut self,
        gw_strain: f64,
        ship_active: bool,
        ship_throttle: f32,
        shield_active: bool,
    ) {
        let scaled = (gw_strain.abs() * 1.0e11).min(1.0);
        #[allow(clippy::cast_possible_truncation)]
        {
            self.gw_strain = scaled as f32;
        }
        self.ship_active = ship_active;
        self.ship_throttle = if ship_throttle.is_finite() {
            ship_throttle.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.shield_active = shield_active;
    }

    pub fn trigger_merger(&mut self, impact_energy: f64) {
        let clamped = (impact_energy.abs().sqrt() * 20.0).clamp(0.25, 1.0);
        #[allow(clippy::cast_possible_truncation)]
        {
            self.merger_intensity = clamped as f32;
        }
        self.merger_env = 1.0;
    }

    pub fn trigger_roche(&mut self) {
        self.roche_env = 1.0;
    }

    /// Renders interleaved stereo samples (`[L, R, L, R, ...]`) without allocating.
    pub fn render_stereo(&mut self, out: &mut [f32], sample_rate: f32) {
        let sr = sample_rate.max(8_000.0);
        let inv_sr = 1.0 / sr;
        let goal_gain = if self.muted { 0.0 } else { self.target_volume };
        let gain_step = 1.0 - (-inv_sr * 40.0).exp();
        let merger_decay = (-inv_sr * 1.35).exp();
        let roche_decay = (-inv_sr * 0.95).exp();

        for frame in out.as_chunks_mut::<2>().0 {
            self.current_gain += (goal_gain - self.current_gain) * gain_step;

            // If fully muted and gain has settled to silence, emit zeros cleanly.
            if self.muted && self.current_gain < 1.0e-5 {
                self.current_gain = 0.0;
                frame[0] = 0.0;
                frame[1] = 0.0;
                continue;
            }

            // Ambient cosmic fifth drone (55 Hz + 82.5 Hz) with slow LFO stereo drift.
            let lfo = self.lfo_phase.sin();
            self.lfo_phase = advance_phase(self.lfo_phase, 0.17, inv_sr);

            let drone_a = self.drone_phase_a.sin();
            let drone_b = self.drone_phase_b.sin();
            self.drone_phase_a = advance_phase(self.drone_phase_a, 55.0 + lfo * 0.45, inv_sr);
            self.drone_phase_b = advance_phase(self.drone_phase_b, 82.5 - lfo * 0.35, inv_sr);

            let pan = 0.5 + 0.18 * lfo;
            let mut left = drone_a * 0.16 + drone_b * 0.10 * (1.0 - pan);
            let mut right = drone_a * 0.16 + drone_b * 0.10 * pan;

            // Quadrupole GW chirp/overtone modulation.
            if self.gw_strain > 1.0e-4 {
                let gw_freq = 110.0 + self.gw_strain * 190.0;
                let gw_sig = self.gw_phase.sin() * self.gw_strain * 0.18;
                self.gw_phase = advance_phase(self.gw_phase, gw_freq, inv_sr);
                left += gw_sig * (0.8 + 0.2 * lfo);
                right += gw_sig * (0.8 - 0.2 * lfo);
            }

            // Merger ringdown: damped 196 Hz -> 98 Hz bell + 55 Hz sub thump.
            if self.merger_env > 1.0e-4 {
                let bell_freq = 98.0 + 98.0 * self.merger_env;
                let bell = self.merger_phase.sin() * self.merger_env * 0.34;
                let sub = self.sub_phase.sin() * self.merger_env * self.merger_env * 0.42;
                self.merger_phase = advance_phase(self.merger_phase, bell_freq, inv_sr);
                self.sub_phase = advance_phase(self.sub_phase, 55.0, inv_sr);
                let burst = (bell + sub) * self.merger_intensity;
                left += burst;
                right += burst;
                self.merger_env *= merger_decay;
            } else {
                self.merger_env = 0.0;
            }

            // Roche disruption shimmer: crystalline 528 + 660 + 880 Hz chord.
            if self.roche_env > 1.0e-4 {
                let s_a = self.roche_phase_a.sin();
                let s_b = self.roche_phase_b.sin();
                let s_c = self.roche_phase_c.sin();
                self.roche_phase_a = advance_phase(self.roche_phase_a, 528.0, inv_sr);
                self.roche_phase_b = advance_phase(self.roche_phase_b, 660.0, inv_sr);
                self.roche_phase_c = advance_phase(self.roche_phase_c, 880.0, inv_sr);
                let shimmer_l = (s_a * 0.14 + s_b * 0.10 + s_c * 0.06) * self.roche_env;
                let shimmer_r = (s_a * 0.12 + s_b * 0.12 + s_c * 0.09) * self.roche_env;
                left += shimmer_l;
                right += shimmer_r;
                self.roche_env *= roche_decay;
            } else {
                self.roche_env = 0.0;
            }

            // Spaceship cockpit ion-drive hum & collision-shield warning pulse.
            if self.ship_active {
                let drive_freq = 64.0 + self.ship_throttle * 92.0;
                let drive_amp = 0.06 + self.ship_throttle * 0.14;
                let drive = (self.ship_phase.sin() + 0.35 * (self.ship_phase * 2.0).sin())
                    * drive_amp
                    * 0.7;
                self.ship_phase = advance_phase(self.ship_phase, drive_freq, inv_sr);
                left += drive;
                right += drive;

                if self.shield_active {
                    let pulse_wave = self.shield_lfo_phase.sin();
                    self.shield_lfo_phase = advance_phase(self.shield_lfo_phase, 6.0, inv_sr);
                    let gate = if pulse_wave >= 0.0 { 1.0 } else { 0.15 };
                    let warn_freq = if pulse_wave >= 0.0 { 587.0 } else { 440.0 };
                    let warn = self.shield_phase.sin() * 0.24 * gate;
                    self.shield_phase = advance_phase(self.shield_phase, warn_freq, inv_sr);
                    left += warn;
                    right += warn;
                }
            }

            let out_l = (left * self.current_gain).tanh().clamp(-0.95, 0.95);
            let out_r = (right * self.current_gain).tanh().clamp(-0.95, 0.95);
            frame[0] = out_l;
            frame[1] = out_r;
        }
    }
}

#[inline]
fn advance_phase(phase: f32, freq_hz: f32, inv_sr: f32) -> f32 {
    let next = phase + TAU * freq_hz * inv_sr;
    if next >= TAU {
        next - TAU
    } else {
        next
    }
}
