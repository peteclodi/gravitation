const SAMPLE_CAPACITY = 30;
const HIGH_FRAME_TIME_MS = 18.5;
const LOW_FRAME_TIME_MS = 12.0;
const MIN_DPR = 0.75;
const DPR_STEP_DOWN = 0.125;
const DPR_STEP_UP = 0.0625;
const ADJUST_COOLDOWN_FRAMES = 45;

/**
 * Zero-allocation frame-time governor that dynamically scales render DPR to hold 60 FPS
 * on legacy GPUs (GTX 650 Ti Boost) and mobile tablets (Amazon Fire HD 10).
 */
export class FrameGovernor {
  private readonly samples = new Float32Array(SAMPLE_CAPACITY);
  private writeIndex = 0;
  private sampleCount = 0;
  private framesSinceAdjust = 0;
  private maxDprValue: number;
  private currentDprValue: number;

  public constructor(maxDpr: number, initialDpr?: number) {
    this.maxDprValue = Math.max(MIN_DPR, maxDpr);
    this.currentDprValue = Math.min(this.maxDprValue, Math.max(MIN_DPR, initialDpr ?? maxDpr));
  }

  public get currentDpr(): number {
    return this.currentDprValue;
  }

  public setMaxDpr(maxDpr: number): void {
    this.maxDprValue = Math.max(MIN_DPR, maxDpr);
    if (this.currentDprValue > this.maxDprValue) {
      this.currentDprValue = this.maxDprValue;
    }
  }

  public get averageFrameTimeMs(): number {
    if (this.sampleCount === 0) {
      return 16.67;
    }
    let sum = 0;
    for (let i = 0; i < this.sampleCount; i += 1) {
      sum += this.samples[i] ?? 16.67;
    }
    return sum / this.sampleCount;
  }

  public get estimatedFps(): number {
    const avg = this.averageFrameTimeMs;
    return avg > 0 ? Math.min(240, 1000 / avg) : 60;
  }

  /**
   * Record one frame duration (ms) and return `true` if `currentDpr` was adjusted.
   */
  public recordFrame(durationMs: number): boolean {
    if (!Number.isFinite(durationMs) || durationMs <= 0) {
      return false;
    }
    const clamped = Math.min(durationMs, 250);
    this.samples[this.writeIndex] = clamped;
    this.writeIndex = (this.writeIndex + 1) % SAMPLE_CAPACITY;
    if (this.sampleCount < SAMPLE_CAPACITY) {
      this.sampleCount += 1;
    }
    this.framesSinceAdjust += 1;

    if (this.sampleCount < SAMPLE_CAPACITY || this.framesSinceAdjust < ADJUST_COOLDOWN_FRAMES) {
      return false;
    }

    const avg = this.averageFrameTimeMs;
    if (avg > HIGH_FRAME_TIME_MS && this.currentDprValue > MIN_DPR) {
      this.currentDprValue = Math.max(MIN_DPR, this.currentDprValue - DPR_STEP_DOWN);
      this.framesSinceAdjust = 0;
      return true;
    }
    if (avg < LOW_FRAME_TIME_MS && this.currentDprValue < this.maxDprValue) {
      this.currentDprValue = Math.min(this.maxDprValue, this.currentDprValue + DPR_STEP_UP);
      this.framesSinceAdjust = 0;
      return true;
    }
    return false;
  }
}
