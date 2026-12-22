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
  | 'artilleryFlare'
  | 'artilleryThump'
  | 'artilleryBoom'
  | 'smokeFlare'
  | 'smokeThump'
  | 'smokePop'
  | 'collapse'
  | 'weld'
  | 'orderConfirm'
  | 'unitReady'
  | 'ping'
  | 'derrickCapture';

const MAX_VOICES = 14;

const SFX_COOLDOWN_MS: Record<SfxKind, number> = {
  rifle: 55,
  tankCannon: 75,
  rocket: 80,
  explosion: 85,
  artilleryFlare: 250,
  artilleryThump: 120,
  artilleryBoom: 110,
  smokeFlare: 250,
  smokeThump: 120,
  smokePop: 90,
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
  private camWorldX = 128;
  private camWorldY = 34;
  private camWorldZ = 128;

  private readonly voiceEnds = new Float64Array(MAX_VOICES);
  private readonly lastPlayedMs: Record<SfxKind, number> = {
    rifle: 0,
    tankCannon: 0,
    rocket: 0,
    explosion: 0,
    artilleryFlare: 0,
    artilleryThump: 0,
    artilleryBoom: 0,
    smokeFlare: 0,
    smokeThump: 0,
    smokePop: 0,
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

  public updateListener(
    camX: number,
    camZ: number,
    frustumHalfH: number,
    camWorldX?: number,
    camWorldY?: number,
    camWorldZ?: number
  ): void {
    this.camX = camX;
    this.camZ = camZ;
    this.frustumHalfH = frustumHalfH;
    this.camWorldX = camWorldX ?? camX;
    this.camWorldY = camWorldY ?? Math.max(10, frustumHalfH * 1.45);
    this.camWorldZ = camWorldZ ?? camZ;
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

  /**
   * Computes camera-distance lowpass muffling cutoff (Hz) combining horizontal world distance
   * from the shooter `(wx, wz)` AND effective camera zoom height (`frustumHalfH * 1.45`):
   * close-up tactical combat stays punchy (~3600 Hz) and smoothly rolls down to ~500 Hz
   * when far off-center or zoomed out toward strategic altitude.
   */
  private computeDistanceMuffleHz(wx: number, wz: number): number {
    const dx = wx - this.camX;
    const dz = wz - this.camZ;
    const zoomHeight = Math.max(8, this.frustumHalfH * 1.45);
    // Blend effective camera altitude with slight 3D camera world bias so both pan & zoom muffle cleanly
    const camAlt = Math.min(220, Math.max(zoomHeight, this.camWorldY * 0.12 + zoomHeight * 0.88));
    const worldDx = wx - (this.camX * 0.85 + this.camWorldX * 0.15);
    const worldDz = wz - (this.camZ * 0.85 + this.camWorldZ * 0.15);
    const horiz = Math.hypot(dx, dz) * 0.85 + Math.hypot(worldDx, worldDz) * 0.15;
    const dist3D = Math.hypot(horiz, camAlt);
    const t = Math.max(0, Math.min(1, (dist3D - 14) / 122));
    return 3600 * Math.pow(500 / 3600, t);
  }

  private createDistanceMuffleNode(startSec: number, wx: number, wz: number): BiquadFilterNode {
    const ctx = this.ctx!;
    const lp = ctx.createBiquadFilter();
    lp.type = 'lowpass';
    lp.frequency.setValueAtTime(this.computeDistanceMuffleHz(wx, wz), startSec);
    lp.Q.value = 0.72;
    lp.connect(this.masterGain!);
    return lp;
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
      | 'artilleryFlare'
      | 'artilleryThump'
      | 'artilleryBoom'
      | 'smokeFlare'
      | 'smokeThump'
      | 'smokePop'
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

    // Artillery flares, distant off-map battery thumps, and heavy barrages carry further across the theater
    const rawGain = this.computeSpatialGain(wx, wz) * Math.max(0.3, Math.min(1.6, intensity));
    const gain =
      kind === 'artilleryFlare'
        ? Math.max(0.16, rawGain)
        : kind === 'artilleryThump'
          ? Math.max(0.2, rawGain * 0.9)
          : kind === 'artilleryBoom'
            ? Math.max(0.08, rawGain * 1.15)
            : kind === 'smokeFlare'
              ? Math.max(0.14, rawGain * 0.85)
              : kind === 'smokeThump'
                ? Math.max(0.13, rawGain * 0.72)
                : kind === 'smokePop'
                  ? Math.max(0.06, rawGain * 0.95)
                  : rawGain;
    if (gain < 0.04) return;

    const t = this.ctx.currentTime;
    const dur =
      kind === 'artilleryBoom'
        ? 0.78
        : kind === 'artilleryFlare'
          ? 0.85
          : kind === 'artilleryThump'
            ? 0.62
            : kind === 'smokeFlare'
              ? 0.62
              : kind === 'smokePop'
                ? 0.65
                : kind === 'smokeThump'
                  ? 0.34
                  : kind === 'collapse'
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
          // Lower-frequency, deep punchy rifle/MG report routed through camera-distance lowpass muffling
          const pitchVar = 0.88 + Math.random() * 0.24;
          const decayVar = 0.86 + Math.random() * 0.28;
          const muffle = this.createDistanceMuffleNode(t, wx, wz);
          // Lower crack formant (warm mid-band snap instead of harsh tinny highpass)
          this.playNoiseBurst(t, 0.021 * decayVar, 1320 * pitchVar, 'bandpass', gain * 0.28, muffle);
          // Full-bodied low-mid muzzle blast
          this.playNoiseBurst(t, 0.095 * decayVar, 760 * pitchVar, 'lowpass', gain * 0.5, muffle);
          // Deep chesty low-mid punch
          this.playTone(t, 152 * pitchVar, 40, 0.068 * decayVar, gain * 0.38, 'triangle', muffle);
          // Warm outdoor low-mid echo tail
          this.playNoiseBurst(
            t + 0.015,
            0.142 * decayVar,
            440 * pitchVar,
            'bandpass',
            gain * 0.18,
            muffle
          );
          break;
        }
        case 'tankCannon': {
          const muffle = this.createDistanceMuffleNode(t, wx, wz);
          this.playTone(t, 138, 32, 0.24, gain * 0.54, 'sine', muffle);
          this.playNoiseBurst(t, 0.17, 560, 'lowpass', gain * 0.38, muffle);
          break;
        }
        case 'rocket': {
          const muffle = this.createDistanceMuffleNode(t, wx, wz);
          this.playNoiseBurst(t, 0.21, 1280, 'bandpass', gain * 0.26, muffle);
          this.playTone(t, 260, 480, 0.14, gain * 0.08, 'sawtooth', muffle);
          break;
        }
        case 'explosion': {
          const muffle = this.createDistanceMuffleNode(t, wx, wz);
          this.playTone(t, 110, 26, 0.36, gain * 0.58, 'sine', muffle);
          this.playNoiseBurst(t, 0.34, 420, 'lowpass', gain * 0.44, muffle);
          break;
        }
        case 'artilleryFlare': {
          // Subtler incoming artillery radio cue + sizzling signal smoke canister hiss
          this.playTone(t, 820, 820, 0.075, gain * 0.22, 'triangle');
          this.playTone(t + 0.1, 1080, 1080, 0.09, gain * 0.24, 'triangle');
          const muffle = this.createDistanceMuffleNode(t, wx, wz);
          this.playNoiseBurst(t + 0.04, 0.72, 2050, 'bandpass', gain * 0.2, muffle);
          break;
        }
        case 'artilleryThump': {
          // Heavy, muffled, atmospheric distant howitzer battery firing thump (45-85 Hz sub-bass + rumble)
          const pitchVar = 0.92 + Math.random() * 0.16;
          const lp = this.ctx!.createBiquadFilter();
          lp.type = 'lowpass';
          lp.frequency.setValueAtTime(210, t);
          lp.Q.value = 0.85;
          lp.connect(this.masterGain!);
          this.playTone(t, 78 * pitchVar, 42, 0.44, gain * 0.74, 'sine', lp);
          this.playTone(t + 0.015, 54 * pitchVar, 32, 0.56, gain * 0.56, 'triangle', lp);
          this.playNoiseBurst(t, 0.54, 165 * pitchVar, 'lowpass', gain * 0.58, lp);
          break;
        }
        case 'smokeFlare': {
          // Clean tactical smoke call chirp + soft signal smoke canister hiss
          this.playTone(t, 720, 720, 0.065, gain * 0.18, 'triangle');
          const muffle = this.createDistanceMuffleNode(t, wx, wz);
          this.playNoiseBurst(t + 0.03, 0.55, 1850, 'bandpass', gain * 0.22, muffle);
          break;
        }
        case 'smokeThump': {
          // Softer distant mortar / smoke-launcher tube thump
          const pitchVar = 0.92 + Math.random() * 0.16;
          const lp = this.ctx!.createBiquadFilter();
          lp.type = 'lowpass';
          lp.frequency.setValueAtTime(270, t);
          lp.Q.value = 0.75;
          lp.connect(this.masterGain!);
          this.playTone(t, 96 * pitchVar, 48, 0.26, gain * 0.48, 'sine', lp);
          this.playNoiseBurst(t, 0.25, 220 * pitchVar, 'lowpass', gain * 0.34, lp);
          break;
        }
        case 'smokePop': {
          // Muffled smoke canister pop + pressurized billowing smoke release hiss (zero fireball crack)
          const pitchVar = 0.9 + Math.random() * 0.2;
          const muffle = this.createDistanceMuffleNode(t, wx, wz);
          this.playTone(t, 152 * pitchVar, 52, 0.15, gain * 0.34, 'triangle', muffle);
          this.playNoiseBurst(t, 0.3, 380 * pitchVar, 'lowpass', gain * 0.24, muffle);
          this.playNoiseBurst(t + 0.02, 0.62, 1080 * pitchVar, 'bandpass', gain * 0.36, muffle);
          break;
        }
        case 'artilleryBoom': {
          // Deep, heavy, chest-thumping artillery barrage detonation (distance-muffled)
          const pitchVar = 0.9 + Math.random() * 0.2;
          const muffle = this.createDistanceMuffleNode(t, wx, wz);
          // Sub-bass shockwave punch
          this.playTone(t, 76 * pitchVar, 19, 0.68, gain * 0.72, 'sine', muffle);
          // Heavy low-mid detonation blast
          this.playTone(t, 132 * pitchVar, 34, 0.34, gain * 0.44, 'triangle', muffle);
          // Thunderous rolling explosion roar
          this.playNoiseBurst(t, 0.64, 340 * pitchVar, 'lowpass', gain * 0.62, muffle);
          // Sharp initial concussive crack + debris rumble tail
          this.playNoiseBurst(t, 0.11, 980 * pitchVar, 'bandpass', gain * 0.34, muffle);
          this.playNoiseBurst(t + 0.14, 0.62, 240, 'lowpass', gain * 0.32, muffle);
          break;
        }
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
    wave: OscillatorType,
    dest: AudioNode = this.masterGain!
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
    g.connect(dest);
    osc.start(startSec);
    osc.stop(startSec + durationSec + 0.01);
  }

  private playNoiseBurst(
    startSec: number,
    durationSec: number,
    cutoffHz: number,
    filterType: BiquadFilterType,
    vol: number,
    dest: AudioNode = this.masterGain!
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
    g.connect(dest);
    src.start(startSec, Math.random() * 0.35, durationSec + 0.01);
  }
}
