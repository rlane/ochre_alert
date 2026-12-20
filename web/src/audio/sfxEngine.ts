/**
 * Procedural Web Audio tactical SFX synthesizer for Ochre Alert.
 *
 * - Zero external audio assets: synthesizes crisp rifle cracks, punchy tank cannons,
 *   rocket whooshes, layered explosions, building collapse rumbles, Engineer weld ticks,
 *   order confirmations, unit-ready chimes, and team pings directly via Web Audio API.
 * - Spatial distance & zoom-altitude attenuation so tactical combat feels punchy while
 *   full-map 32-player strategic zoom stays clean and ambient.
 * - Strict voice polyphony cap, per-SFX cooldowns, and master compressor prevent clipping.
 * - Lazy gesture unlock and defensive try/catch so headless browsers produce 0 errors.
 */

export type SfxKind =
  | 'rifle'
  | 'tankCannon'
  | 'rocket'
  | 'explosion'
  | 'collapse'
  | 'weld'
  | 'orderConfirm'
  | 'unitReady'
  | 'ping'
  | 'derrickCapture';

const MAX_VOICES = 12;

const SFX_COOLDOWN_MS: Record<SfxKind, number> = {
  rifle: 55,
  tankCannon: 75,
  rocket: 80,
  explosion: 85,
  collapse: 180,
  weld: 260,
  orderConfirm: 60,
  unitReady: 250,
  ping: 150,
  derrickCapture: 250,
};

export class SfxEngine {
  private ctx: AudioContext | null = null;
  private masterGain: GainNode | null = null;
  private noiseBuffer: AudioBuffer | null = null;
  private muted = false;
  private paused = false;
  private tabHidden = false;
  private suppressUntilMs = 0;
  private unlocked = false;

  private camX = 128;
  private camZ = 128;
  private frustumHalfH = 24;

  private readonly voiceEnds = new Float64Array(MAX_VOICES);
  private readonly lastPlayedMs: Record<SfxKind, number> = {
    rifle: 0,
    tankCannon: 0,
    rocket: 0,
    explosion: 0,
    collapse: 0,
    weld: 0,
    orderConfirm: 0,
    unitReady: 0,
    ping: 0,
    derrickCapture: 0,
  };

  private readonly onGesture = (): void => {
    this.unlock();
  };

  constructor() {
    window.addEventListener('pointerdown', this.onGesture, { passive: true });
    window.addEventListener('keydown', this.onGesture, { passive: true });
  }

  public dispose(): void {
    window.removeEventListener('pointerdown', this.onGesture);
    window.removeEventListener('keydown', this.onGesture);
    if (this.ctx) {
      void this.ctx.close().catch(() => {});
      this.ctx = null;
      this.masterGain = null;
      this.noiseBuffer = null;
    }
  }

  public isMuted(): boolean {
    return this.muted;
  }

  public setMuted(muted: boolean): void {
    this.muted = muted;
    if (this.masterGain && this.ctx) {
      try {
        this.masterGain.gain.setTargetAtTime(muted ? 0.0 : 0.34, this.ctx.currentTime, 0.015);
      } catch {
        // Ignore headless audio errors
      }
    }
  }

  public toggleMute(): boolean {
    this.setMuted(!this.muted);
    return this.muted;
  }

  public isPaused(): boolean {
    return this.paused;
  }

  public setPaused(paused: boolean): void {
    if (this.paused === paused) return;
    this.paused = paused;
    this.syncAudioContextState();
  }

  public setTabHidden(hidden: boolean): void {
    if (this.tabHidden === hidden) return;
    this.tabHidden = hidden;
    if (!hidden) {
      // Briefly suppress any queued first-frame audio bursts on tab return
      this.suppressUntilMs = performance.now() + 200;
    }
    this.syncAudioContextState();
  }

  public suppressBriefly(durationMs = 200): void {
    this.suppressUntilMs = Math.max(this.suppressUntilMs, performance.now() + durationMs);
  }

  private syncAudioContextState(): void {
    if (!this.ctx) return;
    try {
      if (this.paused || this.tabHidden) {
        if (this.ctx.state === 'running') {
          void this.ctx.suspend().catch(() => {});
        }
      } else if (this.unlocked && this.ctx.state === 'suspended') {
        void this.ctx.resume().catch(() => {});
      }
    } catch {
      // Ignore headless audio errors
    }
  }

  public updateListener(camX: number, camZ: number, frustumHalfH: number): void {
    this.camX = camX;
    this.camZ = camZ;
    this.frustumHalfH = frustumHalfH;
  }

  private unlock(): void {
    if (this.unlocked) {
      if (!this.paused && this.ctx && this.ctx.state === 'suspended') {
        void this.ctx.resume().catch(() => {});
      }
      return;
    }
    this.unlocked = true;
    try {
      const AudioCtor =
        window.AudioContext ||
        (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
      if (!AudioCtor) return;

      const ctx = new AudioCtor();
      const comp = ctx.createDynamicsCompressor();
      comp.threshold.value = -16;
      comp.knee.value = 18;
      comp.ratio.value = 8;
      comp.attack.value = 0.004;
      comp.release.value = 0.14;

      const master = ctx.createGain();
      master.gain.value = this.muted ? 0.0 : 0.34;
      master.connect(comp);
      comp.connect(ctx.destination);

      // Shared 1.0s white noise buffer allocated once
      const sr = ctx.sampleRate;
      const noiseBuf = ctx.createBuffer(1, sr, sr);
      const data = noiseBuf.getChannelData(0);
      let seed = 0x1337beef;
      for (let i = 0; i < sr; i++) {
        seed = (seed * 1664525 + 1013904223) >>> 0;
        data[i] = (seed / 0xffffffff) * 2 - 1;
      }

      this.ctx = ctx;
      this.masterGain = master;
      this.noiseBuffer = noiseBuf;

      if (this.paused) {
        if (ctx.state === 'running') {
          void ctx.suspend().catch(() => {});
        }
      } else if (ctx.state === 'suspended') {
        void ctx.resume().catch(() => {});
      }
    } catch {
      this.ctx = null;
    }
  }

  private claimVoiceSlot(nowAudioSec: number, durationSec: number): boolean {
    for (let i = 0; i < MAX_VOICES; i++) {
      if (this.voiceEnds[i] <= nowAudioSec) {
        this.voiceEnds[i] = nowAudioSec + durationSec;
        return true;
      }
    }
    return false;
  }

  private computeSpatialGain(wx: number, wz: number): number {
    const dx = wx - this.camX;
    const dz = wz - this.camZ;
    const dist = Math.hypot(dx, dz);
    const refDist = Math.max(18, this.frustumHalfH * 1.45);
    const distAtten = 1 / (1 + (dist / refDist) * (dist / refDist));
    const zoomNorm = Math.max(0, Math.min(1, (this.frustumHalfH - 22) / 110));
    const zoomAtten = 1.0 - zoomNorm * 0.72;
    return distAtten * zoomAtten;
  }

  public playUi(kind: 'orderConfirm' | 'unitReady' | 'ping'): void {
    if (
      this.muted ||
      this.paused ||
      this.tabHidden ||
      !this.ctx ||
      !this.masterGain ||
      this.ctx.state !== 'running'
    ) {
      return;
    }
    const nowMs = performance.now();
    if (nowMs < this.suppressUntilMs) return;
    if (nowMs - this.lastPlayedMs[kind] < SFX_COOLDOWN_MS[kind]) return;
    this.lastPlayedMs[kind] = nowMs;

    const t = this.ctx.currentTime;
    if (!this.claimVoiceSlot(t, 0.2)) return;

    try {
      if (kind === 'orderConfirm') {
        this.playTone(t, 520, 680, 0.065, 0.14, 'triangle');
      } else if (kind === 'unitReady') {
        this.playTone(t, 587, 587, 0.075, 0.16, 'triangle');
        this.playTone(t + 0.075, 880, 880, 0.11, 0.16, 'triangle');
      } else {
        this.playTone(t, 920, 620, 0.16, 0.18, 'sine');
      }
    } catch {
      // ignore
    }
  }

  public playWorld(
    kind:
      | 'rifle'
      | 'tankCannon'
      | 'rocket'
      | 'explosion'
      | 'collapse'
      | 'weld'
      | 'derrickCapture',
    wx: number,
    wz: number,
    intensity = 1.0
  ): void {
    if (
      this.muted ||
      this.paused ||
      this.tabHidden ||
      !this.ctx ||
      !this.masterGain ||
      !this.noiseBuffer
    ) {
      return;
    }
    if (this.ctx.state !== 'running') return;

    const nowMs = performance.now();
    if (nowMs < this.suppressUntilMs) return;
    if (nowMs - this.lastPlayedMs[kind] < SFX_COOLDOWN_MS[kind]) return;

    const gain = this.computeSpatialGain(wx, wz) * Math.max(0.3, Math.min(1.5, intensity));
    if (gain < 0.04) return;

    const t = this.ctx.currentTime;
    const dur =
      kind === 'collapse'
        ? 0.58
        : kind === 'derrickCapture'
          ? 0.46
          : kind === 'explosion'
            ? 0.38
            : kind === 'tankCannon'
              ? 0.24
              : kind === 'rocket'
                ? 0.22
                : kind === 'rifle'
                  ? 0.16
                  : 0.06;
    if (!this.claimVoiceSlot(t, dur)) return;
    this.lastPlayedMs[kind] = nowMs;

    try {
      switch (kind) {
        case 'rifle': {
          // Layered realistic rifle/MG gunshot: supersonic crack + full-bodied blast + low-mid punch + outdoor tail
          const pitchVar = 0.88 + Math.random() * 0.24;
          const decayVar = 0.86 + Math.random() * 0.28;
          this.playNoiseBurst(t, 0.022 * decayVar, 3100 * pitchVar, 'highpass', gain * 0.34);
          this.playNoiseBurst(t, 0.088 * decayVar, 1280 * pitchVar, 'lowpass', gain * 0.44);
          this.playTone(t, 220 * pitchVar, 54, 0.058 * decayVar, gain * 0.3, 'triangle');
          this.playNoiseBurst(t + 0.014, 0.135 * decayVar, 680 * pitchVar, 'bandpass', gain * 0.15);
          break;
        }
        case 'tankCannon':
          this.playTone(t, 145, 34, 0.24, gain * 0.52, 'sine');
          this.playNoiseBurst(t, 0.16, 620, 'lowpass', gain * 0.36);
          break;
        case 'rocket':
          this.playNoiseBurst(t, 0.21, 1450, 'bandpass', gain * 0.26);
          this.playTone(t, 280, 520, 0.14, gain * 0.08, 'sawtooth');
          break;
        case 'explosion':
          this.playTone(t, 110, 26, 0.36, gain * 0.58, 'sine');
          this.playNoiseBurst(t, 0.34, 420, 'lowpass', gain * 0.44);
          break;
        case 'collapse':
          this.playTone(t, 84, 22, 0.56, gain * 0.62, 'sine');
          this.playNoiseBurst(t, 0.52, 320, 'lowpass', gain * 0.48);
          break;
        case 'weld':
          this.playNoiseBurst(t, 0.04, 3800, 'highpass', gain * 0.1);
          this.playTone(t, 1950, 2400, 0.035, gain * 0.05, 'sawtooth');
          break;
        case 'derrickCapture':
          // Crisp mechanical latch lock followed by rising two-tone capture chime
          this.playNoiseBurst(t, 0.055, 2600, 'bandpass', gain * 0.22);
          this.playTone(t, 220, 150, 0.055, gain * 0.24, 'square');
          this.playTone(t + 0.06, 523.25, 523.25, 0.16, gain * 0.24, 'triangle');
          this.playTone(t + 0.19, 783.99, 880.0, 0.26, gain * 0.28, 'sine');
          break;
      }
    } catch {
      // ignore
    }
  }

  private playTone(
    startSec: number,
    freqStart: number,
    freqEnd: number,
    durationSec: number,
    vol: number,
    wave: OscillatorType
  ): void {
    const ctx = this.ctx!;
    const osc = ctx.createOscillator();
    const g = ctx.createGain();
    osc.type = wave;
    osc.frequency.setValueAtTime(freqStart, startSec);
    if (freqEnd !== freqStart) {
      osc.frequency.exponentialRampToValueAtTime(Math.max(20, freqEnd), startSec + durationSec);
    }
    g.gain.setValueAtTime(Math.max(0.0001, vol), startSec);
    g.gain.exponentialRampToValueAtTime(0.0001, startSec + durationSec);
    osc.connect(g);
    g.connect(this.masterGain!);
    osc.start(startSec);
    osc.stop(startSec + durationSec + 0.01);
  }

  private playNoiseBurst(
    startSec: number,
    durationSec: number,
    cutoffHz: number,
    filterType: BiquadFilterType,
    vol: number
  ): void {
    const ctx = this.ctx!;
    const src = ctx.createBufferSource();
    src.buffer = this.noiseBuffer!;

    const filter = ctx.createBiquadFilter();
    filter.type = filterType;
    filter.frequency.setValueAtTime(cutoffHz, startSec);
    filter.Q.value = filterType === 'bandpass' ? 1.4 : 0.8;

    const g = ctx.createGain();
    g.gain.setValueAtTime(Math.max(0.0001, vol), startSec);
    g.gain.exponentialRampToValueAtTime(0.0001, startSec + durationSec);

    src.connect(filter);
    filter.connect(g);
    g.connect(this.masterGain!);
    src.start(startSec, Math.random() * 0.35, durationSec + 0.01);
  }
}
