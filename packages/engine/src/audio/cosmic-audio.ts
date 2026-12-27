export interface ImpactAudioParams {
  readonly baseFreqHz: number;
  readonly endFreqHz: number;
  readonly gain: number;
  readonly durationSec: number;
}

export interface GwHumParams {
  readonly freqHz: number;
  readonly gain: number;
}

/**
 * Pure parameter mapping for inelastic merger sub-bass impact cues.
 */
export function computeImpactAudioParams(impactEnergy: number): ImpactAudioParams {
  const safeEnergy = Number.isFinite(impactEnergy) && impactEnergy > 0 ? impactEnergy : 0;
  const energyNorm = Math.min(1, Math.sqrt(safeEnergy) * 20);
  return {
    baseFreqHz: 115 + energyNorm * 65,
    endFreqHz: 34 + (1 - energyNorm) * 14,
    gain: Math.min(0.22, 0.08 + energyNorm * 0.14),
    durationSec: 0.45 + energyNorm * 0.55,
  };
}

/**
 * Pure parameter mapping for the subtle quadrupole gravitational-wave hum.
 * Gain is strictly capped at `<= 0.035` so it remains an unobtrusive scientific cue.
 */
export function computeGwHumParams(gwStrainMag: number, speedOfLightScale: number): GwHumParams {
  if (!Number.isFinite(gwStrainMag) || gwStrainMag <= 0) {
    return { freqHz: 52, gain: 0 };
  }
  const safeC = Number.isFinite(speedOfLightScale)
    ? Math.max(0.02, Math.min(1, speedOfLightScale))
    : 1;
  const scaled = Math.min(1, gwStrainMag * 1.5e11);
  const gain = Math.min(0.035, scaled * 0.035);
  const freqHz = 48 + scaled * 76 * (0.65 + 0.35 * Math.sqrt(safeC));
  return { freqHz, gain };
}

/**
 * Procedural Web Audio synthesizer for Gravitation (muted by default).
 * Creates/resumes `AudioContext` strictly after explicit user opt-in via `setEnabled(true)`.
 */
export class CosmicAudio {
  private enabled = false;
  private ctx: AudioContext | null = null;
  private masterGain: GainNode | null = null;
  private gwOsc: OscillatorNode | null = null;
  private gwGain: GainNode | null = null;

  public isEnabled(): boolean {
    return this.enabled;
  }

  public setEnabled(enabled: boolean): void {
    this.enabled = enabled;
    if (!enabled) {
      if (this.gwGain !== null && this.ctx !== null) {
        this.gwGain.gain.setTargetAtTime(0, this.ctx.currentTime, 0.08);
      }
      if (this.masterGain !== null && this.ctx !== null) {
        this.masterGain.gain.setTargetAtTime(0, this.ctx.currentTime, 0.05);
      }
      return;
    }

    const ctx = this.ensureContext();
    if (ctx === null) {
      return;
    }
    if (ctx.state === 'suspended') {
      void ctx.resume();
    }
    if (this.masterGain !== null) {
      this.masterGain.gain.setTargetAtTime(0.65, ctx.currentTime, 0.06);
    }
  }

  private ensureContext(): AudioContext | null {
    if (this.ctx !== null) {
      return this.ctx;
    }
    if (typeof AudioContext === 'undefined') {
      return null;
    }
    try {
      const ctx = new AudioContext();
      const compressor = ctx.createDynamicsCompressor();
      compressor.threshold.value = -16;
      compressor.knee.value = 18;
      compressor.ratio.value = 8;
      compressor.attack.value = 0.005;
      compressor.release.value = 0.12;

      const master = ctx.createGain();
      master.gain.value = 0;

      master.connect(compressor);
      compressor.connect(ctx.destination);

      const gwOsc = ctx.createOscillator();
      gwOsc.type = 'sine';
      gwOsc.frequency.value = 52;

      const gwGain = ctx.createGain();
      gwGain.gain.value = 0;
      gwOsc.connect(gwGain);
      gwGain.connect(master);
      gwOsc.start();

      this.ctx = ctx;
      this.masterGain = master;
      this.gwOsc = gwOsc;
      this.gwGain = gwGain;
      return ctx;
    } catch (err: unknown) {
      console.debug('[CosmicAudio] AudioContext initialization unavailable:', err);
      return null;
    }
  }

  /**
   * Soft glass chime on body placement; adds a harmonic fifth when circular-orbit snap engages.
   */
  public playPlacementChime(snappedToCircular: boolean): void {
    if (!this.enabled || this.ctx === null || this.masterGain === null) {
      return;
    }
    const now = this.ctx.currentTime;
    this.scheduleTone(523.25, 523.25, 0.075, 0.24, now, 'sine');
    if (snappedToCircular) {
      this.scheduleTone(783.99, 783.99, 0.055, 0.3, now + 0.045, 'triangle');
    }
  }

  /**
   * Resonant sub-bass drop + filtered burst on inelastic cosmic merger.
   */
  public playMergerCue(impactEnergy: number): void {
    if (!this.enabled || this.ctx === null || this.masterGain === null) {
      return;
    }
    const params = computeImpactAudioParams(impactEnergy);
    const now = this.ctx.currentTime;
    this.scheduleTone(
      params.baseFreqHz,
      params.endFreqHz,
      params.gain,
      params.durationSec,
      now,
      'sine',
    );
    this.scheduleTone(
      params.baseFreqHz * 2.02,
      params.endFreqHz * 1.4,
      params.gain * 0.35,
      params.durationSec * 0.55,
      now,
      'triangle',
    );
  }

  /**
   * Four staggered soft crystalline pings signaling Roche tidal disruption.
   */
  public playRocheCue(): void {
    if (!this.enabled || this.ctx === null || this.masterGain === null) {
      return;
    }
    const now = this.ctx.currentTime;
    const freqs = [880, 1108.73, 1318.51, 1620];
    for (let i = 0; i < freqs.length; i += 1) {
      const f = freqs[i] ?? 880;
      this.scheduleTone(f, f * 0.96, 0.045, 0.26, now + i * 0.07, 'sine');
    }
  }

  /**
   * Smoothly modulate the subtle continuous quadrupole GW hum.
   */
  public updateGwHum(gwStrainMag: number, speedOfLightScale: number, paused: boolean): void {
    if (this.ctx === null || this.gwOsc === null || this.gwGain === null) {
      return;
    }
    const now = this.ctx.currentTime;
    if (!this.enabled || paused) {
      this.gwGain.gain.setTargetAtTime(0, now, 0.08);
      return;
    }
    const { freqHz, gain } = computeGwHumParams(gwStrainMag, speedOfLightScale);
    this.gwOsc.frequency.setTargetAtTime(freqHz, now, 0.12);
    this.gwGain.gain.setTargetAtTime(gain, now, 0.12);
  }

  private scheduleTone(
    startFreqHz: number,
    endFreqHz: number,
    peakGain: number,
    durationSec: number,
    startTime: number,
    type: OscillatorType,
  ): void {
    if (this.ctx === null || this.masterGain === null) {
      return;
    }
    const osc = this.ctx.createOscillator();
    const gain = this.ctx.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(startFreqHz, startTime);
    if (endFreqHz !== startFreqHz) {
      osc.frequency.exponentialRampToValueAtTime(Math.max(20, endFreqHz), startTime + durationSec);
    }
    gain.gain.setValueAtTime(0.0001, startTime);
    gain.gain.linearRampToValueAtTime(peakGain, startTime + 0.015);
    gain.gain.exponentialRampToValueAtTime(0.0001, startTime + durationSec);

    osc.connect(gain);
    gain.connect(this.masterGain);
    osc.start(startTime);
    osc.stop(startTime + durationSec + 0.02);
  }

  public dispose(): void {
    this.enabled = false;
    try {
      this.gwOsc?.stop();
    } catch {
      // Oscillator may already be stopped.
    }
    this.gwOsc = null;
    this.gwGain = null;
    this.masterGain = null;
    if (this.ctx !== null) {
      void this.ctx.close();
      this.ctx = null;
    }
  }
}
