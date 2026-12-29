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
  | 'derrickCapture'
  | 'rewind';

export type SfxPriority = 0 | 1 | 2;

export const SFX_PRIORITY: Readonly<Record<SfxKind, SfxPriority>> = {
  // Priority 2 (High — Artillery & Heavy Structural): never dropped, preempts lower-priority voices
  artilleryThump: 2,
  smokeThump: 2,
  artilleryBoom: 2,
  artilleryFlare: 2,
  collapse: 2,
  // Priority 1 (Normal): standard combat, cues & alerts
  tankCannon: 1,
  rocket: 1,
  explosion: 1,
  smokeFlare: 1,
  ping: 1,
  derrickCapture: 1,
  unitReady: 1,
  orderConfirm: 1,
  rewind: 2,
  // Priority 0 (Low): dense ambient / rapid-fire chatter
  rifle: 0,
  weld: 0,
  smokePop: 0,
};

const MAX_VOICES = 14;
const PRIORITY_HEADROOM_VOICES = 4;
const TOTAL_VOICES = MAX_VOICES + PRIORITY_HEADROOM_VOICES;

const COMBAT_DUCK_GAIN = 0.55;
const COMBAT_DUCK_ATTACK_SEC = 0.015;
const COMBAT_DUCK_HOLD_SEC = 0.14;
const COMBAT_DUCK_DURATION_SEC = 0.28;

const SFX_COOLDOWN_MS: Record<SfxKind, number> = {
  rifle: 55,
  tankCannon: 75,
  rocket: 80,
  explosion: 85,
  artilleryFlare: 220,
  artilleryThump: 80,
  artilleryBoom: 95,
  smokeFlare: 220,
  smokeThump: 80,
  smokePop: 90,
  collapse: 180,
  weld: 260,
  orderConfirm: 60,
  unitReady: 250,
  ping: 150,
  derrickCapture: 250,
  rewind: 80,
};

function isCombatDuckableKind(kind: SfxKind): boolean {
  return (
    kind === 'rifle' ||
    kind === 'tankCannon' ||
    kind === 'rocket' ||
    kind === 'explosion' ||
    kind === 'weld'
  );
}

export class SfxEngine {
  private ctx: AudioContext | null = null;
  private masterGain: GainNode | null = null;
  private combatBus: GainNode | null = null;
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

  private readonly voiceEnds = new Float64Array(TOTAL_VOICES);
  private readonly voicePrios = new Uint8Array(TOTAL_VOICES);
  private readonly voiceGains: Array<GainNode | null> = new Array(TOTAL_VOICES).fill(null);
  private priorityDuckCount = 0;
  private priorityPreemptCount = 0;
  private combatDuckUntilAudioSec = 0;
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
    rewind: 0,
  };
  private rewindCueUntilMs = 0;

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
      this.combatBus = null;
      this.noiseBuffer = null;
      this.voiceGains.fill(null);
      this.voiceEnds.fill(0);
      this.voicePrios.fill(0);
    }
  }

  public get artilleryPriority(): SfxPriority {
    return SFX_PRIORITY.artilleryThump;
  }

  public getAudioTelemetry(): {
    maxVoices: number;
    priorityHeadroomVoices: number;
    artilleryPriority: SfxPriority;
    priorityDuckCount: number;
    priorityPreemptCount: number;
    combatDuckActive: boolean;
  } {
    const nowAudio = this.ctx ? this.ctx.currentTime : 0;
    return {
      maxVoices: MAX_VOICES,
      priorityHeadroomVoices: PRIORITY_HEADROOM_VOICES,
      artilleryPriority: SFX_PRIORITY.artilleryThump,
      priorityDuckCount: this.priorityDuckCount,
      priorityPreemptCount: this.priorityPreemptCount,
      combatDuckActive: this.ctx !== null && nowAudio < this.combatDuckUntilAudioSec,
    };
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

  /** Smoothly ramps down all currently playing world/combat voices (used on rewind / load). */
  public stopWorldVoices(): void {
    if (!this.ctx) return;
    const now = this.ctx.currentTime;
    for (let i = 0; i < TOTAL_VOICES; i++) {
      const g = this.voiceGains[i];
      if (!g || this.voiceEnds[i] <= now) continue;
      try {
        g.gain.cancelScheduledValues(now);
        g.gain.setValueAtTime(Math.max(0.0001, g.gain.value), now);
        g.gain.exponentialRampToValueAtTime(0.0001, now + 0.02);
      } catch {
        // ignore
      }
      this.voiceEnds[i] = now + 0.02;
    }
    this.combatDuckUntilAudioSec = now;
  }

  private syncAudioContextState(): void {
    if (!this.ctx) return;
    try {
      const playingRewindCue = performance.now() < this.rewindCueUntilMs;
      if ((this.paused && !playingRewindCue) || this.tabHidden) {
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

      // Dedicated bus for non-artillery combat sounds so artillery thumps/booms can cleanly duck them
      const combatBus = ctx.createGain();
      combatBus.gain.value = 1.0;
      combatBus.connect(master);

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
      this.combatBus = combatBus;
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

  private claimVoiceSlot(
    nowAudioSec: number,
    durationSec: number,
    priority: SfxPriority,
    destination: AudioNode
  ): GainNode | null {
    const ctx = this.ctx!;
    let slot = -1;

    // 1. Prefer an expired slot in the primary voice pool
    for (let i = 0; i < MAX_VOICES; i++) {
      if (this.voiceEnds[i] <= nowAudioSec) {
        slot = i;
        break;
      }
    }

    // 2. If saturated, higher-priority sounds preempt the oldest strictly lower-priority active voice
    if (slot === -1 && priority > 0) {
      let lowestPrio: number = priority;
      let earliestEnd = Infinity;
      for (let i = 0; i < MAX_VOICES; i++) {
        const vp = this.voicePrios[i];
        if (vp < priority) {
          if (vp < lowestPrio || (vp === lowestPrio && this.voiceEnds[i] < earliestEnd)) {
            lowestPrio = vp;
            earliestEnd = this.voiceEnds[i];
            slot = i;
          }
        }
      }
      if (slot !== -1) {
        this.priorityPreemptCount++;
      }
    }

    // 3. Dedicated priority headroom guarantees Priority 2 artillery sounds are NEVER dropped
    if (slot === -1 && priority >= 2) {
      let earliestHeadroom = Infinity;
      let fallbackSlot = MAX_VOICES;
      for (let i = MAX_VOICES; i < TOTAL_VOICES; i++) {
        if (this.voiceEnds[i] <= nowAudioSec) {
          slot = i;
          break;
        }
        if (this.voiceEnds[i] < earliestHeadroom) {
          earliestHeadroom = this.voiceEnds[i];
          fallbackSlot = i;
        }
      }
      if (slot === -1) {
        slot = fallbackSlot;
        this.priorityPreemptCount++;
      }
    }

    if (slot === -1) {
      return null;
    }

    // Cleanly fade out any preempted voice's gain node (prevents clicks/pops)
    const prevGain = this.voiceGains[slot];
    if (prevGain && this.voiceEnds[slot] > nowAudioSec) {
      try {
        prevGain.gain.cancelScheduledValues(nowAudioSec);
        prevGain.gain.setValueAtTime(Math.max(0.0001, prevGain.gain.value), nowAudioSec);
        prevGain.gain.exponentialRampToValueAtTime(0.0001, nowAudioSec + 0.012);
      } catch {
        // ignore
      }
    }

    const voiceGain = ctx.createGain();
    voiceGain.gain.setValueAtTime(1.0, nowAudioSec);
    voiceGain.connect(destination);

    this.voiceEnds[slot] = nowAudioSec + durationSec;
    this.voicePrios[slot] = priority;
    this.voiceGains[slot] = voiceGain;
    return voiceGain;
  }

  private triggerCombatDuck(startSec: number): void {
    const bus = this.combatBus;
    if (!bus) return;
    try {
      const g = bus.gain;
      const curVal = Math.max(COMBAT_DUCK_GAIN, Math.min(1.0, g.value));
      g.cancelScheduledValues(startSec);
      g.setValueAtTime(curVal, startSec);
      g.linearRampToValueAtTime(COMBAT_DUCK_GAIN, startSec + COMBAT_DUCK_ATTACK_SEC);
      g.setValueAtTime(COMBAT_DUCK_GAIN, startSec + COMBAT_DUCK_HOLD_SEC);
      g.linearRampToValueAtTime(1.0, startSec + COMBAT_DUCK_DURATION_SEC);
      this.combatDuckUntilAudioSec = Math.max(
        this.combatDuckUntilAudioSec,
        startSec + COMBAT_DUCK_DURATION_SEC
      );
      this.priorityDuckCount++;
    } catch {
      // ignore
    }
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

  private createDistanceMuffleNode(
    startSec: number,
    wx: number,
    wz: number,
    dest: AudioNode = this.masterGain!,
    minCutoffHz = 500
  ): BiquadFilterNode {
    const ctx = this.ctx!;
    const lp = ctx.createBiquadFilter();
    lp.type = 'lowpass';
    lp.frequency.setValueAtTime(
      Math.max(minCutoffHz, this.computeDistanceMuffleHz(wx, wz)),
      startSec
    );
    lp.Q.value = 0.72;
    lp.connect(dest);
    return lp;
  }

  public playUi(kind: 'orderConfirm' | 'unitReady' | 'ping' | 'rewind'): void {
    if (this.muted || this.tabHidden || !this.ctx || !this.masterGain) {
      return;
    }
    if (kind === 'rewind' && this.paused) {
      if (!this.unlocked) return;
      this.rewindCueUntilMs = performance.now() + 260;
      if (this.ctx.state === 'suspended') {
        void this.ctx.resume().catch(() => {});
      }
      window.setTimeout(() => this.syncAudioContextState(), 270);
    } else if (this.paused || this.ctx.state !== 'running') {
      return;
    }
    const nowMs = performance.now();
    if (kind !== 'rewind' && nowMs < this.suppressUntilMs) return;
    if (nowMs - this.lastPlayedMs[kind] < SFX_COOLDOWN_MS[kind]) return;

    const t = this.ctx.currentTime;
    const voice = this.claimVoiceSlot(t, 0.24, SFX_PRIORITY[kind], this.masterGain);
    if (!voice) return;
    this.lastPlayedMs[kind] = nowMs;

    try {
      if (kind === 'orderConfirm') {
        this.playTone(t, 520, 680, 0.065, 0.14, 'triangle', voice);
      } else if (kind === 'unitReady') {
        this.playTone(t, 587, 587, 0.075, 0.16, 'triangle', voice);
        this.playTone(t + 0.075, 880, 880, 0.11, 0.16, 'triangle', voice);
      } else if (kind === 'rewind') {
        this.playTone(t, 660, 440, 0.09, 0.16, 'triangle', voice);
        this.playTone(t + 0.06, 440, 294, 0.14, 0.14, 'sine', voice);
      } else {
        this.playTone(t, 920, 620, 0.16, 0.18, 'sine', voice);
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

    // Artillery flares, distant off-map battery thumps, and heavy barrages carry cleanly across the entire map
    const rawGain = this.computeSpatialGain(wx, wz) * Math.max(0.3, Math.min(1.6, intensity));
    const gain =
      kind === 'artilleryFlare'
        ? Math.min(1.25, Math.max(0.28, rawGain * 1.15))
        : kind === 'artilleryThump'
          ? Math.min(1.45, Math.max(0.62, rawGain * 1.45))
          : kind === 'artilleryBoom'
            ? Math.min(1.5, Math.max(0.32, rawGain * 1.4))
            : kind === 'smokeFlare'
              ? Math.min(1.1, Math.max(0.18, rawGain * 0.92))
              : kind === 'smokeThump'
                ? Math.min(1.25, Math.max(0.38, rawGain * 1.15))
                : kind === 'smokePop'
                  ? Math.max(0.08, rawGain * 0.95)
                  : rawGain;
    if (gain < 0.04) return;

    const t = this.ctx.currentTime;
    const dur =
      kind === 'artilleryBoom'
        ? 0.92
        : kind === 'artilleryFlare'
          ? 0.88
          : kind === 'artilleryThump'
            ? 0.86
            : kind === 'smokeFlare'
              ? 0.64
              : kind === 'smokePop'
                ? 0.65
                : kind === 'smokeThump'
                  ? 0.48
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

    const priority = SFX_PRIORITY[kind];
    const targetBus =
      isCombatDuckableKind(kind) && this.combatBus ? this.combatBus : this.masterGain;
    const voice = this.claimVoiceSlot(t, dur, priority, targetBus);
    if (!voice) return;
    this.lastPlayedMs[kind] = nowMs;

    // Temporarily duck non-artillery combat bus so artillery firing booms & impacts cut unmistakably through
    if (kind === 'artilleryThump' || kind === 'artilleryBoom') {
      this.triggerCombatDuck(t);
    }

    try {
      switch (kind) {
        case 'rifle': {
          // Lower-frequency, deep punchy rifle/MG report routed through camera-distance lowpass muffling
          const pitchVar = 0.88 + Math.random() * 0.24;
          const decayVar = 0.86 + Math.random() * 0.28;
          const muffle = this.createDistanceMuffleNode(t, wx, wz, voice);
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
          const muffle = this.createDistanceMuffleNode(t, wx, wz, voice);
          this.playTone(t, 138, 32, 0.24, gain * 0.54, 'sine', muffle);
          this.playNoiseBurst(t, 0.17, 560, 'lowpass', gain * 0.38, muffle);
          break;
        }
        case 'rocket': {
          const muffle = this.createDistanceMuffleNode(t, wx, wz, voice);
          this.playNoiseBurst(t, 0.21, 1280, 'bandpass', gain * 0.26, muffle);
          this.playTone(t, 260, 480, 0.14, gain * 0.08, 'sawtooth', muffle);
          break;
        }
        case 'explosion': {
          const muffle = this.createDistanceMuffleNode(t, wx, wz, voice);
          this.playTone(t, 110, 26, 0.36, gain * 0.58, 'sine', muffle);
          this.playNoiseBurst(t, 0.34, 420, 'lowpass', gain * 0.44, muffle);
          break;
        }
        case 'artilleryFlare': {
          // Crisp incoming artillery radio cue + sizzling signal smoke canister hiss
          this.playTone(t, 840, 840, 0.08, gain * 0.3, 'triangle', voice);
          this.playTone(t + 0.1, 1100, 1100, 0.095, gain * 0.34, 'triangle', voice);
          const muffle = this.createDistanceMuffleNode(t, wx, wz, voice, 900);
          this.playNoiseBurst(t + 0.04, 0.78, 2100, 'bandpass', gain * 0.28, muffle);
          break;
        }
        case 'artilleryThump': {
          // Loud, punchy, resonant distant heavy howitzer battery firing boom
          // (low-mid breech transient + deep sub-bass body + rolling valley echo tail)
          const pitchVar = 0.92 + Math.random() * 0.16;
          const lp = this.ctx.createBiquadFilter();
          lp.type = 'lowpass';
          lp.frequency.setValueAtTime(380, t);
          lp.Q.value = 0.9;
          lp.connect(voice);
          // Strong low-mid cannon breech transient punch (cuts cleanly on all speakers)
          this.playTone(t, 148 * pitchVar, 46, 0.22, gain * 0.92, 'triangle', lp);
          this.playNoiseBurst(t, 0.068, 520 * pitchVar, 'bandpass', gain * 0.62, voice);
          // Deep chesty sub-bass howitzer body
          this.playTone(t, 84 * pitchVar, 34, 0.58, gain * 1.05, 'sine', lp);
          this.playTone(t + 0.012, 58 * pitchVar, 26, 0.68, gain * 0.78, 'triangle', lp);
          // Resonant atmospheric boom + distant rolling echo tail
          this.playNoiseBurst(t, 0.78, 240 * pitchVar, 'lowpass', gain * 0.78, lp);
          this.playNoiseBurst(t + 0.085, 0.72, 160 * pitchVar, 'lowpass', gain * 0.5, lp);
          break;
        }
        case 'smokeFlare': {
          // Clean tactical smoke call chirp + soft signal smoke canister hiss
          this.playTone(t, 720, 720, 0.065, gain * 0.22, 'triangle', voice);
          const muffle = this.createDistanceMuffleNode(t, wx, wz, voice, 800);
          this.playNoiseBurst(t + 0.03, 0.58, 1850, 'bandpass', gain * 0.24, muffle);
          break;
        }
        case 'smokeThump': {
          // Punchy resonant distant mortar / smoke-launcher battery firing thump
          const pitchVar = 0.92 + Math.random() * 0.16;
          const lp = this.ctx.createBiquadFilter();
          lp.type = 'lowpass';
          lp.frequency.setValueAtTime(440, t);
          lp.Q.value = 0.85;
          lp.connect(voice);
          this.playTone(t, 134 * pitchVar, 52, 0.16, gain * 0.68, 'triangle', lp);
          this.playTone(t, 92 * pitchVar, 42, 0.36, gain * 0.74, 'sine', lp);
          this.playNoiseBurst(t, 0.38, 290 * pitchVar, 'lowpass', gain * 0.56, lp);
          break;
        }
        case 'smokePop': {
          // Muffled smoke canister pop + pressurized billowing smoke release hiss (zero fireball crack)
          const pitchVar = 0.9 + Math.random() * 0.2;
          const muffle = this.createDistanceMuffleNode(t, wx, wz, voice);
          this.playTone(t, 152 * pitchVar, 52, 0.15, gain * 0.34, 'triangle', muffle);
          this.playNoiseBurst(t, 0.3, 380 * pitchVar, 'lowpass', gain * 0.24, muffle);
          this.playNoiseBurst(t + 0.02, 0.62, 1080 * pitchVar, 'bandpass', gain * 0.36, muffle);
          break;
        }
        case 'artilleryBoom': {
          // Deep, heavy, authoritative artillery barrage detonation (with resonant floor across map)
          const pitchVar = 0.9 + Math.random() * 0.2;
          const muffle = this.createDistanceMuffleNode(t, wx, wz, voice, 950);
          // Sub-bass shockwave punch
          this.playTone(t, 82 * pitchVar, 18, 0.82, gain * 0.95, 'sine', muffle);
          // Heavy low-mid detonation blast
          this.playTone(t, 146 * pitchVar, 34, 0.42, gain * 0.64, 'triangle', muffle);
          // Thunderous rolling explosion roar
          this.playNoiseBurst(t, 0.74, 380 * pitchVar, 'lowpass', gain * 0.78, muffle);
          // Sharp initial concussive crack + resonant debris rumble tail
          this.playNoiseBurst(t, 0.13, 1050 * pitchVar, 'bandpass', gain * 0.48, muffle);
          this.playNoiseBurst(t + 0.14, 0.74, 250, 'lowpass', gain * 0.48, muffle);
          break;
        }
        case 'collapse':
          this.playTone(t, 84, 22, 0.56, gain * 0.66, 'sine', voice);
          this.playNoiseBurst(t, 0.52, 320, 'lowpass', gain * 0.52, voice);
          break;
        case 'weld':
          this.playNoiseBurst(t, 0.04, 3800, 'highpass', gain * 0.1, voice);
          this.playTone(t, 1950, 2400, 0.035, gain * 0.05, 'sawtooth', voice);
          break;
        case 'derrickCapture':
          // Crisp mechanical latch lock followed by rising two-tone capture chime
          this.playNoiseBurst(t, 0.055, 2600, 'bandpass', gain * 0.22, voice);
          this.playTone(t, 220, 150, 0.055, gain * 0.24, 'square', voice);
          this.playTone(t + 0.06, 523.25, 523.25, 0.16, gain * 0.24, 'triangle', voice);
          this.playTone(t + 0.19, 783.99, 880.0, 0.26, gain * 0.28, 'sine', voice);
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
