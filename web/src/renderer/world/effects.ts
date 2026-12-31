import type { SfxEngine } from '../../audio/sfxEngine';
import {
  FxEventKind,
  HudWord,
  ProjectileKind,
  UnitKind,
} from '../../bridge/abi';
import { vars } from '../../bridge/gameVars';
import { FxEventRecord, NOBODY } from '../../bridge/records';
import type { SimBridge } from '../../bridge/simBridge';
import { pingCodeToKind } from '../../net/netProtocol';
import type { FowGhostTracker } from '../fowGhosts';
import type { VfxLayer } from '../vfxLayer';
import type { VisibleSurface } from './surface';

const MUZZLE_COLOR = 0xfff3bf;
const CANNON_SMOKE = { from: 0.26, to: 0.78, seconds: 0.48, shade: 0.58 };
const ROCKET_LAUNCH_SMOKE = { from: 0.22, to: 0.68, seconds: 0.5, shade: 0.65 };
const DEATH_SMOKE = { from: 0.22, to: 0.62, seconds: 0.55, shade: 0.35 };

/** How things that happen in the battle look and sound, whether they come from the local
 * simulation or from a server. */
export class BattleEffects {
  /** Called with places that the player may want to jump to. */
  public onAlert: ((x: number, z: number) => void) | null = null;
  private readonly event = new FxEventRecord();
  private lastTick = -1;

  constructor(
    private readonly sim: SimBridge,
    private readonly vfx: VfxLayer,
    private readonly sfx: SfxEngine,
    private readonly surface: VisibleSurface,
    private readonly ghosts: FowGhostTracker
  ) {}

  /** Call when the simulation is another one, whose ticks may start at 0 again. */
  public reset(): void {
    this.lastTick = -1;
  }

  /** Ignores the events of the present tick. */
  public skipTick(): void {
    this.lastTick = this.sim.getTick();
  }

  /** Plays the events of the local simulation's last tick, unless that has been done. */
  public playSimEvents(): void {
    const { sim } = this;
    const tick = sim.getTick();
    if (tick === this.lastTick) return;
    this.lastTick = tick;
    const count = sim.views.hudU32[HudWord.FxEventCount];
    for (let i = 0; i < count; i++) this.playSimEvent(this.event.read(sim.views, i));
  }

  private playSimEvent(event: FxEventRecord): void {
    const { sim, vfx } = this;
    const { kind, subKind, x, y, z, endX, endY, endZ, scale } = event;
    const isForPlayer = event.player === sim.localPlayerId;
    const isForTeam = event.player === NOBODY && event.team === sim.localTeamId;
    switch (kind) {
      case FxEventKind.ShotTracer:
        this.playShot(x, y, z, endX, endY, endZ, subKind, event.team);
        break;
      case FxEventKind.OrdnanceLaunch:
        this.playLaunch(x, y, z, subKind);
        break;
      case FxEventKind.ImpactExplosion:
        this.playImpact(x, y, z, subKind, scale);
        break;
      case FxEventKind.ArtilleryFlare:
        this.playArtilleryFlare(x, y, z, subKind === 1, endY || scale);
        this.onAlert?.(x, z);
        break;
      case FxEventKind.BuildingCollapse:
        this.playBuildingCollapse(x, y, z, scale, endY);
        break;
      case FxEventKind.UnitDeath:
        this.playUnitDeath(x, y, z, subKind);
        break;
      case FxEventKind.CreditPopup: {
        const amount = Math.round(endX || scale);
        if (amount > 0 && (isForPlayer || isForTeam)) vfx.credits.spawn(x, y, z, amount);
        break;
      }
      case FxEventKind.TacticalAlert:
        if (isForTeam || (isForPlayer && event.team === sim.localTeamId)) this.onAlert?.(x, z);
        break;
      case FxEventKind.MapPing:
        if (!isForPlayer) {
          vfx.marks.addPing(x, z, pingCodeToKind(subKind));
          this.sfx.playUi('ping');
          this.onAlert?.(x, z);
        }
        break;
      case FxEventKind.Noise:
        this.playNoise(x, z, subKind);
        break;
      case FxEventKind.BazookaLaser:
        this.playBazookaLaser(x, y, z, endX, endY, endZ, scale);
        break;
    }
  }

  /** HL2-style crimson aiming laser from a bazooka-mode infantry unit to its target. */
  public playBazookaLaser(
    x: number,
    y: number,
    z: number,
    endX: number,
    endY: number,
    endZ: number,
    progress: number
  ): void {
    this.vfx.lasers.spawn(x, y, z, endX, endY, endZ, progress);
  }

  /** Gunfire from somewhere that the player's team can't see. */
  public playNoise(x: number, z: number, kind: ProjectileKind): void {
    this.vfx.noises.spawn(x, z, kind);
    const sound =
      kind === ProjectileKind.TankShell
        ? 'tankCannon'
        : kind === ProjectileKind.Bazooka || kind === ProjectileKind.HeliRocket
          ? 'rocket'
          : 'rifle';
    this.sfx.playWorld(sound, x, z, 0.4);
  }

  /** A bullet from `(x, y, z)` to `(toX, toY, toZ)`. */
  public playShot(
    x: number,
    y: number,
    z: number,
    toX: number,
    toY: number,
    toZ: number,
    kind: ProjectileKind,
    team: number
  ): void {
    const isHeliGun = kind === ProjectileKind.HeliGunTracer;
    if (isHeliGun) y += this.sim.tallBuildings.lift(x, y, z);
    this.vfx.tracers.spawn(x, y, z, toX, toY, toZ, isHeliGun, team);
    this.vfx.flashes.spawn(x, y, z, 0.38, MUZZLE_COLOR);
    this.sfx.playWorld('rifle', x, z, 0.85);
  }

  private playLaunch(x: number, y: number, z: number, kind: ProjectileKind): void {
    const { vfx, sfx } = this;
    if (kind === ProjectileKind.TankShell) {
      vfx.flashes.spawn(x, y, z, 0.96, 0xffd43b);
      vfx.smoke.spawn(x, y, z, CANNON_SMOKE);
      sfx.playWorld('tankCannon', x, z, 1.0);
    } else {
      vfx.flashes.spawn(x, y, z, 0.62, 0xff922b);
      vfx.smoke.spawn(x, y, z, ROCKET_LAUNCH_SMOKE);
      sfx.playWorld('rocket', x, z, 0.95);
    }
  }

  /** `radius` can be 0 if it isn't known. */
  public playImpact(
    x: number,
    y: number,
    z: number,
    kind: ProjectileKind,
    radius: number
  ): void {
    const { vfx, sfx, surface } = this;
    const size = Math.max(1.8, radius || 3.2);
    if (kind === ProjectileKind.ArtilleryShell) {
      const large = Math.max(5.5, size);
      vfx.spawnArtilleryExplosion(x, y, z, large, surface.placeCrater(x, z, large));
      sfx.playWorld('artilleryBoom', x, z, 1.45);
    } else if (kind === ProjectileKind.SmokeShell) {
      vfx.spawnSmokeShellImpact(x, y, z, Math.max(4, radius || vars.smoke.cloud_radius));
      sfx.playWorld('smokePop', x, z, 1.0);
    } else {
      vfx.spawnExplosion(x, y, z, size, 0xff922b, surface.placeCrater(x, z, size));
      sfx.playWorld('explosion', x, z, size / 3.2);
    }
  }

  /** `radius` and `sizeX`, the width in tiles, can be 0 if they aren't known. */
  public playBuildingCollapse(
    x: number,
    y: number,
    z: number,
    radius: number,
    sizeX: number
  ): void {
    const { sim, vfx, sfx, surface } = this;
    const size = Math.max(3.6, radius || 4.8);
    vfx.spawnExplosion(x, y, z, size, 0xff4d4d, surface.placeCrater(x, z, size));
    if (surface.isDryGround(x, z)) {
      const rubbleSize = Math.max(0.85, Math.min(2.35, (sizeX || 3.6) / 3.4));
      vfx.decals.addRubble(x, sim.sampleHeight(x, z), z, rubbleSize);
    }
    sfx.playWorld('collapse', x, z, 1.25);
  }

  public playUnitDeath(x: number, y: number, z: number, kind: UnitKind): void {
    const { vfx, sfx, surface } = this;
    this.ghosts.notifyUnitDeath(x, z, 1.5);
    if (kind === UnitKind.Helicopter) {
      vfx.spawnExplosion(x, y, z, 3.6, 0xff6b35, null);
      sfx.playWorld('explosion', x, z, 1.15);
    } else if (kind === UnitKind.Tank) {
      vfx.spawnExplosion(x, y, z, 3.2, 0xff922b, surface.placeCrater(x, z, 3.2));
      sfx.playWorld('explosion', x, z, 1.05);
    } else {
      vfx.smoke.spawn(x, y + 0.3, z, DEATH_SMOKE);
    }
  }

  /** Marks where artillery or smoke will come down. `seconds` until then can be left out. */
  public playArtilleryFlare(x: number, y: number, z: number, isSmoke: boolean, seconds = 0): void {
    const usual = isSmoke ? vars.smoke.delay : vars.artillery.delay;
    this.vfx.flares.spawn(x, y, z, seconds || usual, isSmoke);
    this.sfx.playWorld(isSmoke ? 'smokeFlare' : 'artilleryFlare', x, z, 1.15);
  }
}
