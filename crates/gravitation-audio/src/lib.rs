//! Procedural cosmic audio engine with optional native `cpal` output.
//!
//! Starts muted by default and opens the OS audio stream lazily when unmuted so launch
//! time is zero and headless/muted environments never touch audio hardware.

pub mod synth;

use std::sync::{Arc, Mutex};

use gravitation_sim::gravitation_core::SimEvent;

pub use synth::CosmicSynth;

#[cfg(any(
    target_os = "windows",
    target_os = "android",
    all(target_os = "linux", feature = "linux-audio")
))]
mod backend {
    use std::sync::{Arc, Mutex};

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    use crate::synth::CosmicSynth;

    pub struct NativeAudioStream {
        _stream: cpal::Stream,
    }

    impl std::fmt::Debug for NativeAudioStream {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("NativeAudioStream").finish_non_exhaustive()
        }
    }

    pub fn try_open_stream(synth: Arc<Mutex<CosmicSynth>>) -> Result<NativeAudioStream, String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| "no default audio output device available".to_owned())?;
        let supported = device
            .default_output_config()
            .map_err(|err| format!("failed to query default output config: {err}"))?;
        let channels = usize::from(supported.channels()).max(1);
        #[allow(clippy::cast_precision_loss)]
        let sample_rate = supported.sample_rate() as f32;
        let sample_format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let err_fn = |_err: cpal::Error| {};

        let stream = match sample_format {
            cpal::SampleFormat::F32 => device.build_output_stream(
                config,
                move |data: &mut [f32], _| {
                    fill_interleaved_f32(&synth, data, channels, sample_rate);
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_output_stream(
                config,
                move |data: &mut [i16], _| {
                    let mut tmp = [0.0_f32; 512];
                    let frames_per_chunk = tmp.len() / 2;
                    let mut offset = 0;
                    let total_frames = data.len() / channels;
                    while offset < total_frames {
                        let chunk = (total_frames - offset).min(frames_per_chunk);
                        if let Ok(mut guard) = synth.lock() {
                            guard.render_stereo(&mut tmp[..chunk * 2], sample_rate);
                        } else {
                            tmp[..chunk * 2].fill(0.0);
                        }
                        for f_idx in 0..chunk {
                            let l = tmp[f_idx * 2];
                            let r = tmp[f_idx * 2 + 1];
                            let base = (offset + f_idx) * channels;
                            for ch in 0..channels {
                                let sample = if ch == 0 {
                                    l
                                } else if ch == 1 {
                                    r
                                } else {
                                    0.5 * (l + r)
                                };
                                #[allow(clippy::cast_possible_truncation)]
                                {
                                    data[base + ch] = (sample * f32::from(i16::MAX))
                                        .clamp(f32::from(i16::MIN), f32::from(i16::MAX))
                                        as i16;
                                }
                            }
                        }
                        offset += chunk;
                    }
                },
                err_fn,
                None,
            ),
            _ => {
                return Err(format!(
                    "unsupported audio sample format: {sample_format:?}"
                ))
            }
        }
        .map_err(|err| format!("failed to build output stream: {err}"))?;

        stream
            .play()
            .map_err(|err| format!("failed to start audio stream: {err}"))?;
        Ok(NativeAudioStream { _stream: stream })
    }

    fn fill_interleaved_f32(
        synth: &Arc<Mutex<CosmicSynth>>,
        data: &mut [f32],
        channels: usize,
        sample_rate: f32,
    ) {
        if channels == 2 {
            if let Ok(mut guard) = synth.lock() {
                guard.render_stereo(data, sample_rate);
            } else {
                data.fill(0.0);
            }
            return;
        }
        let mut tmp = [0.0_f32; 512];
        let frames_per_chunk = tmp.len() / 2;
        let total_frames = data.len() / channels;
        let mut offset = 0;
        while offset < total_frames {
            let chunk = (total_frames - offset).min(frames_per_chunk);
            if let Ok(mut guard) = synth.lock() {
                guard.render_stereo(&mut tmp[..chunk * 2], sample_rate);
            } else {
                tmp[..chunk * 2].fill(0.0);
            }
            for f_idx in 0..chunk {
                let l = tmp[f_idx * 2];
                let r = tmp[f_idx * 2 + 1];
                let base = (offset + f_idx) * channels;
                for ch in 0..channels {
                    data[base + ch] = if ch == 0 {
                        l
                    } else if ch == 1 {
                        r
                    } else {
                        0.5 * (l + r)
                    };
                }
            }
            offset += chunk;
        }
    }
}

#[cfg(not(any(
    target_os = "windows",
    target_os = "android",
    all(target_os = "linux", feature = "linux-audio")
)))]
mod backend {
    use std::sync::{Arc, Mutex};

    use crate::synth::CosmicSynth;

    #[derive(Debug)]
    pub struct NativeAudioStream;

    pub fn try_open_stream(_synth: Arc<Mutex<CosmicSynth>>) -> Result<NativeAudioStream, String> {
        Err("native audio backend not enabled for this target".to_owned())
    }
}

/// High-level cosmic audio engine shared across desktop and tablet native shells.
#[derive(Debug)]
pub struct CosmicAudioEngine {
    synth: Arc<Mutex<CosmicSynth>>,
    stream: Option<backend::NativeAudioStream>,
    last_error: Option<String>,
}

impl Default for CosmicAudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl CosmicAudioEngine {
    pub fn new() -> Self {
        Self {
            synth: Arc::new(Mutex::new(CosmicSynth::new())),
            stream: None,
            last_error: None,
        }
    }

    pub fn is_muted(&self) -> bool {
        self.synth.lock().map_or(true, |s| s.is_muted())
    }

    pub fn set_muted(&mut self, muted: bool) {
        if let Ok(mut synth) = self.synth.lock() {
            synth.set_muted(muted);
        }
        if !muted && self.stream.is_none() {
            match backend::try_open_stream(Arc::clone(&self.synth)) {
                Ok(stream) => {
                    self.stream = Some(stream);
                    self.last_error = None;
                }
                Err(err) => {
                    self.last_error = Some(err);
                }
            }
        }
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    pub fn set_master_volume(&self, volume: f32) {
        if let Ok(mut synth) = self.synth.lock() {
            synth.set_master_volume(volume);
        }
    }

    pub fn update_telemetry(
        &self,
        gw_strain: f64,
        ship_active: bool,
        ship_throttle: f32,
        shield_active: bool,
    ) {
        if let Ok(mut synth) = self.synth.lock() {
            synth.update_telemetry(gw_strain, ship_active, ship_throttle, shield_active);
        }
    }

    pub fn trigger_event(&self, event: &SimEvent) {
        if let Ok(mut synth) = self.synth.lock() {
            match event {
                SimEvent::Merger { impact_energy, .. } => synth.trigger_merger(*impact_energy),
                SimEvent::RocheDisruption { .. } => synth.trigger_roche(),
                SimEvent::StellarEvolution {
                    is_supernova,
                    mass_solar,
                    ..
                } => {
                    if *is_supernova {
                        synth.trigger_merger((*mass_solar * 0.01).clamp(0.05, 1.0));
                    } else {
                        synth.trigger_roche();
                    }
                }
            }
        }
    }

    pub fn synth_handle(&self) -> Arc<Mutex<CosmicSynth>> {
        Arc::clone(&self.synth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peak_abs(samples: &[f32]) -> f32 {
        samples.iter().copied().fold(0.0_f32, |m, s| m.max(s.abs()))
    }

    #[test]
    fn default_muted_outputs_silence() {
        let mut synth = CosmicSynth::new();
        assert!(synth.is_muted());
        let mut buf = [1.0_f32; 512];
        synth.render_stereo(&mut buf, 48_000.0);
        assert!(buf.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn unmuted_synthesis_is_bounded_and_responds_to_events() {
        let mut synth = CosmicSynth::new();
        synth.set_muted(false);
        synth.set_master_volume(0.6);

        let mut ambient = vec![0.0_f32; 4_096];
        synth.render_stereo(&mut ambient, 48_000.0);
        let ambient_peak = peak_abs(&ambient);
        assert!(ambient_peak > 0.01 && ambient_peak <= 0.95);

        synth.trigger_merger(0.02);
        let mut merger = vec![0.0_f32; 4_096];
        synth.render_stereo(&mut merger, 48_000.0);
        let merger_peak = peak_abs(&merger);
        assert!(merger_peak > ambient_peak && merger_peak <= 0.95);

        synth.trigger_roche();
        let mut roche = vec![0.0_f32; 4_096];
        synth.render_stereo(&mut roche, 48_000.0);
        let roche_peak = peak_abs(&roche);
        assert!(roche_peak > 0.02 && roche_peak <= 0.95);

        synth.update_telemetry(2e-11, true, 0.85, true);
        let mut shield = vec![0.0_f32; 4_096];
        synth.render_stereo(&mut shield, 48_000.0);
        let shield_peak = peak_abs(&shield);
        assert!(shield_peak > 0.05 && shield_peak <= 0.95);
        assert!(shield.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn engine_stays_muted_by_default_and_handles_events() {
        let engine = CosmicAudioEngine::new();
        assert!(engine.is_muted());
        engine.update_telemetry(1e-12, false, 0.0, false);
        engine.trigger_event(&SimEvent::RocheDisruption {
            primary_id: 1,
            disrupted_id: 2,
            position: gravitation_sim::gravitation_core::Vec3::ZERO,
            velocity: gravitation_sim::gravitation_core::Vec3::ZERO,
            mass: 1e-6,
            roche_radius_au: 0.01,
        });
        assert!(engine.is_muted());
    }
}
