import * as THREE from 'three';
import type { LowPolyGeometrySet } from './geometries';
import { ArtilleryFlares } from './vfx/artilleryFlares';
import { ArtilleryReticle, type ArtilleryTargetState } from './vfx/artilleryReticle';
import { Blasts } from './vfx/blasts';
import { CreditPopups } from './vfx/creditPopups';
import { Decals, type CraterPlacement } from './vfx/decals';
import { Flashes } from './vfx/flashes';
import { LaserBeams } from './vfx/laserBeams';
import { NoisePulses } from './vfx/noisePulses';
import { OrderRipples } from './vfx/orderRipples';
import {
  BuildGhost,
  RallyLine,
  type BuildGhostState,
  type RallyLineState,
} from './vfx/placementOverlays';
import { jitter, random } from './vfx/random';
import { SmokeClouds } from './vfx/smokeClouds';
import { SmokePuffs } from './vfx/smokePuffs';
import { StatusBars } from './vfx/statusBars';
import { TeamMarks } from './vfx/teamMarks';
import { Tracers } from './vfx/tracers';
import { WeldSparks } from './vfx/weldSparks';

const FIRE_SMOKE = { from: 0.34, to: 1.22, seconds: 1.4, shade: 0.09 };
const THICK_FIRE_SMOKE = { from: 0.44, to: 1.52, seconds: 1.7, shade: 0.05 };
const SMOKE_SHELL_COLORS: readonly number[] = [0xdbe5ef, 0xc8d5e2, 0xe8eff6];

/** What the overlays need to know every frame. */
export interface VfxFrame {
  /** 0 while paused. */
  dt: number;
  frustumHalfH: number;
  /** 0 when zoomed in, 1 when zoomed so far out that icons replace the world. */
  iconBlend: number;
  sampleHeight: (x: number, z: number) => number;
  buildGhost: BuildGhostState;
  rallyLine: RallyLineState;
  artilleryTarget?: ArtilleryTargetState;
  /** Called when the guns of a barrage are heard from afar. */
  onDistantThump: (x: number, z: number, isSmoke: boolean) => void;
}

/** All effects and overlays, and those that combine several of them, such as explosions. */
export class VfxLayer {
  public readonly group = new THREE.Group();

  public readonly bars: StatusBars;
  private readonly blasts: Blasts;
  public readonly flashes: Flashes;
  public readonly smoke: SmokePuffs;
  public readonly sparks: WeldSparks;
  public readonly tracers: Tracers;
  public readonly lasers: LaserBeams;
  public readonly decals: Decals;
  public readonly noises: NoisePulses;
  public readonly ripples: OrderRipples;
  public readonly credits: CreditPopups;
  private readonly buildGhost: BuildGhost;
  private readonly rallyLine: RallyLine;
  public readonly marks: TeamMarks;
  public readonly flares: ArtilleryFlares;
  public readonly smokeClouds: SmokeClouds;
  private readonly reticle: ArtilleryReticle;

  constructor(geometries: LowPolyGeometrySet, craterTexture: THREE.Texture) {
    // Objects with the same `renderOrder` are drawn in the order in which they are created here.
    this.bars = new StatusBars();
    this.blasts = new Blasts();
    this.flashes = new Flashes();
    this.smoke = new SmokePuffs();
    this.sparks = new WeldSparks();
    this.tracers = new Tracers(geometries.bulletBolt);
    this.lasers = new LaserBeams();
    this.decals = new Decals(geometries, craterTexture);
    this.noises = new NoisePulses();
    this.ripples = new OrderRipples();
    this.credits = new CreditPopups();
    this.buildGhost = new BuildGhost(geometries);
    this.rallyLine = new RallyLine();
    this.marks = new TeamMarks();
    this.flares = new ArtilleryFlares(this.smoke);
    this.smokeClouds = new SmokeClouds();
    this.reticle = new ArtilleryReticle();
    this.group.add(
      ...this.bars.meshes,
      ...this.blasts.meshes,
      this.flashes.mesh,
      this.smoke.mesh,
      this.sparks.mesh,
      this.tracers.mesh,
      ...this.lasers.meshes,
      ...this.decals.meshes,
      ...this.noises.meshes,
      this.ripples.mesh,
      ...this.credits.meshes,
      this.buildGhost.mesh,
      ...this.rallyLine.meshes,
      ...this.marks.meshes,
      ...this.flares.meshes,
      ...this.smokeClouds.meshes,
      this.reticle.mesh
    );
  }

  public update(frame: VfxFrame): void {
    const { dt, frustumHalfH, sampleHeight } = frame;
    this.decals.flush();
    this.blasts.update(dt);
    this.flashes.update(dt);
    this.smoke.update(dt);
    this.sparks.update(dt);
    this.tracers.update(dt);
    this.lasers.update(dt);
    this.noises.update(dt, frustumHalfH, sampleHeight);
    this.ripples.update(dt, frustumHalfH, sampleHeight);
    this.credits.update(dt, frustumHalfH);
    this.buildGhost.update(frame.buildGhost, sampleHeight);
    this.rallyLine.update(frame.rallyLine, frustumHalfH);
    this.marks.update(dt, frustumHalfH, sampleHeight);
    this.flares.update(dt, 1 - frame.iconBlend, sampleHeight, frame.onDistantThump);
    this.reticle.update(frame.artilleryTarget, frustumHalfH, sampleHeight);
  }

  /** Ends all effects that would end by themselves. Marks of the team stay, and traces of war. */
  public clearTransientVfx(clearFlares = true): void {
    this.blasts.clear();
    this.flashes.clear();
    this.smoke.clear();
    this.sparks.clear();
    this.tracers.clear();
    this.lasers.clear();
    this.noises.clear();
    this.ripples.clear();
    this.credits.clear();
    if (clearFlares) {
      this.flares.clear();
      this.smokeClouds.clear();
    }
  }

  /** Removes everything that belongs to a match. */
  public clearAll(): void {
    this.clearTransientVfx();
    this.decals.clear();
    this.marks.clear();
  }

  /** `crater` says where the crater goes, or is null if there is none, such as over water. */
  public spawnExplosion(
    x: number,
    y: number,
    z: number,
    radius: number,
    color: number,
    crater: CraterPlacement | null
  ): void {
    this.blasts.spawn(
      x,
      crater ? crater.y : Math.max(0.32, y),
      z,
      radius,
      color,
      radius > 4 ? 0.58 : 0.36
    );
    const puffs = radius >= 3.5 ? 4 : 3;
    for (let p = 0; p < puffs; p++) {
      this.smoke.spawn(x, y + 0.3 + p * 0.2, z, {
        from: 0.34 + radius * 0.09,
        to: 1.05 + radius * 0.28,
        seconds: 0.85 + p * 0.2,
        shade: p === 0 ? 0.16 : 0.24 + p * 0.04,
      });
    }
    this.flashes.spawn(x, y + 0.45, z, Math.min(1.8, radius * 0.42), 0xfff3bf);
    // Explosions high above the ground leave no crater.
    if (crater && y - crater.y < 2.8) {
      const { nx, ny, nz } = crater;
      this.decals.addCrater(x, crater.y, z, crater.radius ?? radius, nx, ny, nz);
    }
  }

  public spawnArtilleryExplosion(
    x: number,
    y: number,
    z: number,
    radius: number,
    crater: CraterPlacement | null
  ): void {
    this.spawnExplosion(x, y, z, radius, 0xff5a1f, crater);
    const groundY = crater ? crater.y : Math.max(0.32, y);
    this.blasts.spawn(x, groundY + 0.08, z, radius * 1.28, 0xffd166, 0.78);
    this.flashes.spawn(x, y + 0.9, z, 2.35, 0xfffce8, 0.24);
    this.flashes.spawn(x, y + 1.5, z, 1.85, 0xff6b1a, 0.38);
    for (let p = 0; p < 7; p++) {
      this.smoke.spawn(x + jitter(p * 0.28), y + 0.5 + p * 0.65, z + jitter(p * 0.28), {
        from: 0.55 + p * 0.14,
        to: 1.85 + p * 0.32,
        seconds: 1.35 + p * 0.18,
        shade: p < 2 ? 0.14 : 0.22 + p * 0.03,
      });
    }
  }

  /** A smoke shell pops, and white puffs spread from it. */
  public spawnSmokeShellImpact(x: number, y: number, z: number, radius: number): void {
    const PUFFS = 10;
    for (let i = 0; i < PUFFS; i++) {
      const angle = (i / PUFFS) * Math.PI * 2 + random() * 0.4;
      const distance = 0.4 + random() * Math.min(2.6, radius * 0.35);
      this.smoke.spawn(
        x + Math.cos(angle) * distance,
        Math.max(0.32, y) + 0.25 + random() * 0.45,
        z + Math.sin(angle) * distance,
        {
          from: 0.75,
          to: 2.35,
          seconds: 1.75 + random() * 0.4,
          shade: 0.82,
          color: SMOKE_SHELL_COLORS[i % SMOKE_SHELL_COLORS.length],
          rise: 1.15 + random() * 0.85,
          drag: 0.95,
          spread: 0.8,
          windX: Math.cos(angle) * 2.4,
          windZ: Math.sin(angle) * 2.4,
        }
      );
    }
  }

  /** A burst of fire and smoke on a damaged building. */
  public spawnDamageFire(x: number, y: number, z: number, isIntense: boolean): void {
    this.smoke.spawn(x, y + 0.15, z, isIntense ? THICK_FIRE_SMOKE : FIRE_SMOKE);
    this.flashes.spawn(
      x + jitter(0.75),
      y + 0.2,
      z + jitter(0.75),
      isIntense ? 0.76 : 0.52,
      isIntense ? 0xff5a1f : 0xff8c24,
      isIntense ? 0.36 : 0.28
    );
    if (isIntense) {
      this.flashes.spawn(x + jitter(1.15), y + 0.38, z + jitter(1.15), 0.5, 0xffb703, 0.26);
    }
  }
}
