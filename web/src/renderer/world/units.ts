import * as THREE from 'three';
import {
  AREA_SCRAP_RADIUS,
  BuildingFlags,
  SMOKE_CLOUD_STRIDE_WORDS,
  SmokeCloudWord,
  TerrainKind,
  UnitFlags,
  UnitKind,
  UNIT_SIZE_SCALE,
} from '../../bridge/abi';
import {
  directVisionRange,
  highGroundRangeMult,
  unitWeaponRange,
  vars,
} from '../../bridge/gameVars';
import { BuildingRecord, NOBODY, UnitRecord } from '../../bridge/records';
import type { SimBridge } from '../../bridge/simBridge';
import type { LowPolyGeometrySet } from '../geometries';
import { InstancedPool } from '../instancing';
import { getIconTeamColor, getTeamColor, getTeamPrimaryHex } from '../palette';
import { FOREMAN, TANK_HUNTER, TANK_HUNTER_BAZOOKA } from '../people';
import { placed, placedTilted } from '../transforms';
import { BADGE_HOLD_FIRE, BADGE_LOF_BLOCKED, BADGE_SUPPRESSED } from '../vfx/badgeAtlas';
import { BarStyle } from '../vfx/statusBars';
import { MAX_ZOOM, tileIndex, type WorldContext } from './frame';
import type { WorldMaterials } from './materials';
import { PeoplePool } from './people';
import { FORTIFIED_DEPTH, UNIT_ICON_Y, UNIT_LOOKS, unitIcon } from './unitLooks';

const DIGGING_DUST = { from: 0.14, to: 0.42, seconds: 0.44, shade: 0.56 };
const AUTO_REPAIR_COLOR = new THREE.Color(0x2dd4bf);
const AUTO_SCRAP_COLOR = new THREE.Color(0xf0b429);
const AMMO_COLOR = 0xffd43b;
const PASSENGER_COLOR = 0x4dabf7;
const BAR_HEIGHT = 0.24;
/** Rings are at least this high, so that water doesn't cover them. */
const MIN_RING_Y = 0.35;
/** Of the engineer's model before scaling: forward, up and right. */
const WRENCH_TIP = [0.65, 0.41, 0.31] as const;
/** Radians per second. */
const ROTOR_SPEED = 19;

export class UnitRenderer {
  public readonly group = new THREE.Group();
  private readonly engineers: PeoplePool;
  private readonly infantry: PeoplePool;
  private readonly bazookaInfantry: PeoplePool;
  private readonly sandbags: InstancedPool;
  private readonly tankHulls: InstancedPool;
  private readonly tankTurrets: InstancedPool;
  private readonly heliBodies: InstancedPool;
  private readonly heliRotors: InstancedPool;
  private readonly heliTailRotors: InstancedPool;
  private readonly pools: readonly (InstancedPool | PeoplePool)[];
  private readonly recoil = new TankRecoil();
  private readonly unit = new UnitRecord();
  private readonly color = new THREE.Color();
  /** Whether to mark which units are the player's own, because allies have the same colours. */
  private marksOwnUnits = false;

  constructor(
    private readonly context: WorldContext,
    geometries: LowPolyGeometrySet,
    materials: WorldMaterials,
    /** Called in every frame for each tank that the player sees, also outside of the view. */
    private readonly onTank: (x: number, z: number, heading: number) => void
  ) {
    const { team, neutral } = materials;
    const colored = true;
    const castShadow = true;
    const receiveShadow = true;
    const tanks = { colored, castShadow, receiveShadow };
    this.engineers = new PeoplePool(geometries.engineer, FOREMAN, materials, 1024);
    this.infantry = new PeoplePool(geometries.infantry, TANK_HUNTER, materials, 2500);
    this.bazookaInfantry = new PeoplePool(
      geometries.infantryBazooka,
      TANK_HUNTER_BAZOOKA,
      materials,
      2500
    );
    this.sandbags = new InstancedPool(geometries.sandbagRing, neutral, 2500, {
      castShadow,
      receiveShadow,
    });
    this.tankHulls = new InstancedPool(geometries.tankHull, team, 1600, tanks);
    this.tankTurrets = new InstancedPool(geometries.tankTurret, team, 1600, tanks);
    this.heliBodies = new InstancedPool(geometries.heliBody, team, 1024, { colored, castShadow });
    this.heliRotors = new InstancedPool(geometries.heliRotor, neutral, 1024, { castShadow });
    this.heliTailRotors = new InstancedPool(geometries.heliTailRotor, neutral, 1024);
    this.pools = [
      this.engineers,
      this.infantry,
      this.bazookaInfantry,
      this.sandbags,
      this.tankHulls,
      this.tankTurrets,
      this.heliBodies,
      this.heliRotors,
      this.heliTailRotors,
    ];
    this.group.add(...this.pools.map((pool) => pool.mesh));
  }

  /** Forgets animations in progress. */
  public clear(): void {
    this.recoil.clear();
    this.engineers.clear();
    this.infantry.clear();
    this.bazookaInfantry.clear();
  }

  public update(): void {
    const { sim, frame } = this.context;
    for (const pool of this.pools) pool.begin();
    this.marksOwnUnits = hasAlliedPlayers(sim);
    const secondsSinceTick = frame.isPaused ? 0 : sim.interpolationDeltaSec;
    const count = sim.getUnitCount();
    for (let index = 0; index < count; index++) {
      const unit = this.unit.read(sim.views, index);
      if (!unit.has(UnitFlags.Alive) || unit.has(UnitFlags.Garrisoned | UnitFlags.Docked)) continue;
      unit.x += unit.velX * secondsSinceTick;
      unit.z += unit.velZ * secondsSinceTick;
      if (unit.kind !== UnitKind.Helicopter) {
        // Not only the terrain's height: on a bridge, the unit is higher.
        unit.y = Math.max(unit.y, sim.sampleHeight(unit.x, unit.z));
      } else {
        unit.y += sim.tallBuildings.lift(unit.x, unit.y, unit.z);
      }
      if (this.isHidden(unit)) continue;
      if (unit.kind === UnitKind.Tank && !frame.isPaused) this.onTank(unit.x, unit.z, unit.hullHeading);
      // The range can reach into the view when the unit is outside.
      this.drawWeaponRange(unit);
      if (!frame.isOnScreen(unit.x, unit.z)) continue;
      if (frame.showWorld) {
        this.drawModel(unit, index);
        this.drawRings(unit);
        this.drawStatus(unit);
      }
      if (frame.showIcons) this.drawIcon(unit);
    }
    this.group.visible = frame.showWorld;
    for (const pool of this.pools) pool.flush();
  }

  /** Whether the unit at this index is in the snapshot, but not shown to the user. */
  public isHiddenAt(index: number): boolean {
    return this.isHidden(scratchUnit.read(this.context.sim.views, index));
  }

  /** A server only sends what the player may see, but the local simulation has everything. */
  private isHidden(unit: UnitRecord): boolean {
    const { sim, frame } = this.context;
    if (unit.team === sim.localTeamId || frame.isOmniscient) return false;
    if (!frame.isVisible(unit.x, unit.z)) return true;
    return unit.has(UnitFlags.Stealth) && !unit.has(UnitFlags.Revealed);
  }

  /** Whether to show what only a unit's own team may know; those who only watch may know it all. */
  private showsDetails(unit: UnitRecord): boolean {
    const { sim } = this.context;
    return unit.team === sim.localTeamId || !sim.isPlaying;
  }

  private isOwn(unit: UnitRecord): boolean {
    const { sim } = this.context;
    return unit.team === sim.localTeamId && unit.owner === sim.localPlayerId;
  }

  private drawModel(unit: UnitRecord, index: number): void {
    getTeamColor(unit.team, unit.owner, this.color);
    switch (unit.kind) {
      case UnitKind.Engineer:
        return this.drawEngineer(unit, index);
      case UnitKind.Infantry:
        return this.drawInfantry(unit, index);
      case UnitKind.Tank:
        return this.drawTank(unit, index);
      case UnitKind.Helicopter:
        return this.drawHelicopter(unit, index);
    }
  }

  private drawEngineer(unit: UnitRecord, index: number): void {
    const { frame, vfx, sfx } = this.context;
    const { x, y, z, hullHeading } = unit;
    this.engineers.add(unit, placed(x, y, z, -hullHeading), this.color, frame);
    if (
      unit.has(UnitFlags.Working) &&
      !frame.isPaused &&
      frame.zoom < MAX_ZOOM.workEffects &&
      frame.isTurnOf(index, 4)
    ) {
      const [forward, up, right] = WRENCH_TIP.map((v) => v * UNIT_SIZE_SCALE);
      const toolX = x + Math.cos(hullHeading) * forward - Math.sin(hullHeading) * right;
      const toolZ = z + Math.sin(hullHeading) * forward + Math.cos(hullHeading) * right;
      vfx.sparks.spawn(toolX, y + up, toolZ);
      sfx.playWorld('weld', toolX, toolZ, 0.75);
    }
  }

  private drawInfantry(unit: UnitRecord, index: number): void {
    const { frame, vfx } = this.context;
    const { x, y, z, team } = unit;
    if (unit.has(UnitFlags.Stealth)) {
      this.color.multiplyScalar(0.76);
      if (this.showsDetails(unit) && frame.zoom < MAX_ZOOM.unselectedUnitBars) {
        // Shows above the trees that hide the unit.
        vfx.bars.addBar(x, y + 3.1, z, 1, 0.62, 0.36, 2, getTeamPrimaryHex(team));
      }
    }

    const isFortifying = unit.has(UnitFlags.Fortifying);
    const isFortified = unit.has(UnitFlags.Fortified);
    let progress = unit.fortifyProgress;
    if (progress <= 0.004) progress = isFortified ? 1 : isFortifying ? 0.15 : 0;
    let bodyY = y;
    if (isFortifying) {
      const bob = Math.sin(frame.seconds * 14 + index) * 0.06;
      bodyY = y + (bob - 0.12 * progress) * UNIT_SIZE_SCALE;
      if (!frame.isPaused && frame.zoom < MAX_ZOOM.diggingDust && frame.isTurnOf(index, 8)) {
        vfx.smoke.spawn(x, y + 0.18, z, DIGGING_DUST);
      }
    } else if (isFortified) {
      bodyY = y - FORTIFIED_DEPTH;
    }
    const infPool = unit.has(UnitFlags.BazookaMode) ? this.bazookaInfantry : this.infantry;
    infPool.add(unit, placed(x, bodyY, z, -unit.hullHeading), this.color, frame);
    if (progress > 0.02) {
      const width = 0.55 + 0.45 * progress;
      this.sandbags.add(placed(x, y, z, 0, width, Math.max(0.08, progress), width));
    }
  }

  private drawTank(unit: UnitRecord, index: number): void {
    const { sim, frame, vfx } = this.context;
    const { x, y, z, turretHeading } = unit;
    if (!frame.isPaused) this.recoil.advance(unit.id, unit.has(UnitFlags.Shooting), frame.dt);
    const kick = this.recoil.get(unit.id) * 0.24 * UNIT_SIZE_SCALE;
    const turretX = x - Math.cos(turretHeading) * kick;
    const turretZ = z - Math.sin(turretHeading) * kick;
    this.tankHulls.add(placed(x, y, z, -unit.hullHeading), this.color);
    this.tankTurrets.add(placed(turretX, y, turretZ, -turretHeading), this.color);
    const ground = sim.views.terrainTypes[tileIndex(sim, x, z)] as TerrainKind;
    if (
      unit.has(UnitFlags.Moving) &&
      !frame.isPaused &&
      frame.zoom < MAX_ZOOM.treadTracks &&
      frame.isTurnOf(index, 8) &&
      (ground === TerrainKind.Open ||
        ground === TerrainKind.Crops ||
        ground === TerrainKind.FlattenedCrops)
    ) {
      vfx.decals.addTreadTrack(x, y, z, -unit.hullHeading);
    }
  }

  private drawHelicopter(unit: UnitRecord, index: number): void {
    const { frame, vfx } = this.context;
    const { x, y, z, hullHeading, rockets } = unit;
    const forwardX = Math.cos(hullHeading);
    const forwardZ = Math.sin(hullHeading);
    const rightX = -forwardZ;
    const rightZ = forwardX;
    // It leans into its movement.
    const forwardSpeed = unit.velX * forwardX + unit.velZ * forwardZ;
    const sideSpeed = unit.velX * rightX + unit.velZ * rightZ;
    const pitch = -Math.max(-0.1, Math.min(0.18, forwardSpeed * 0.016));
    const roll = Math.max(-0.2, Math.min(0.2, sideSpeed * 0.028));
    const spin = frame.seconds * ROTOR_SPEED;
    this.heliBodies.add(placedTilted(x, y, z, roll, -hullHeading, pitch), this.color);
    this.heliRotors.add(placedTilted(x, y, z, roll * 0.5, spin + index * 0.7, pitch * 0.5));
    this.heliTailRotors.add(
      placedTilted(
        x + (rightX * 0.16 - forwardX * 2.44) * UNIT_SIZE_SCALE,
        y + (0.84 - Math.sin(pitch) * 2.2) * UNIT_SIZE_SCALE,
        z + (rightZ * 0.16 - forwardZ * 2.44) * UNIT_SIZE_SCALE,
        0,
        -hullHeading,
        spin * 1.45 + index
      )
    );
    if (frame.zoom < MAX_ZOOM.statusBars) {
      const barY = y - 0.95 * UNIT_SIZE_SCALE;
      const barWidth = 2.2 * UNIT_SIZE_SCALE;
      if (rockets > 0) {
        const { max_rockets } = vars.helicopter;
        vfx.bars.addBar(x, barY, z, rockets / max_rockets, barWidth, 0.32, max_rockets, AMMO_COLOR);
      } else {
        vfx.bars.addBar(x, barY, z, 1, barWidth, 0.36, BarStyle.EmptyAmmo, AMMO_COLOR);
      }
      if (unit.passengers > 0 && this.showsDetails(unit)) {
        const seats = vars.helicopter.passengers;
        const filled = unit.passengers / seats;
        vfx.bars.addBar(x, barY - 0.5, z, filled, barWidth, 0.32, seats, PASSENGER_COLOR);
      }
    }
  }

  private drawWeaponRange(unit: UnitRecord): void {
    const { sim, frame, rings } = this.context;
    const isBazooka = unit.kind === UnitKind.Infantry && unit.has(UnitFlags.BazookaMode);
    const range = unitWeaponRange(unit.kind, isBazooka) * highGroundRangeMult(unit.kind, unit.y);
    if (range <= 0 || !unit.has(UnitFlags.Selected) || !sim.canSelect(unit.owner)) return;
    const y = Math.max(MIN_RING_Y, sim.sampleHeight(unit.x, unit.z)) + 0.24;
    const border = Math.max(0.28, Math.min(0.85, frame.zoom * 0.0115));
    rings.addWeaponRange(unit.x, y, unit.z, range, border);

    if (unit.kind === UnitKind.Tank || isBazooka) {
      let directSight = directVisionRange(unit.kind, unit.y);
      const smokeCount = sim.getSmokeCloudCount();
      if (smokeCount > 0) {
        const clouds = sim.smokeClouds;
        for (let i = 0; i < smokeCount; i++) {
          const b = i * SMOKE_CLOUD_STRIDE_WORDS;
          if (clouds[b + SmokeCloudWord.RemainingSec] <= 0) continue;
          const dx = unit.x - clouds[b + SmokeCloudWord.PosX];
          const dz = unit.z - clouds[b + SmokeCloudWord.PosZ];
          const r = clouds[b + SmokeCloudWord.Radius];
          if (dx * dx + dz * dz <= r * r) {
            directSight = Math.min(directSight, vars.smoke.vision);
            break;
          }
        }
      }
      if (directSight < range - 0.5) {
        rings.addDirectSightRange(unit.x, y + 0.02, unit.z, directSight, border * 0.85);
      }
    }
  }

  private drawRings(unit: UnitRecord): void {
    const { sim, rings } = this.context;
    const { x, y, z } = unit;
    const look = UNIT_LOOKS[unit.kind];
    const isHelicopter = unit.kind === UnitKind.Helicopter;
    if (!unit.has(UnitFlags.Selected)) {
      if (this.marksOwnUnits && this.isOwn(unit)) {
        const ringY = isHelicopter
          ? Math.max(MIN_RING_Y, sim.sampleHeight(x, z) + 0.16)
          : y + 0.15;
        rings.addOwnUnit(x, ringY, z, look.ownUnitRing);
      }
      return;
    }
    const ringY = isHelicopter ? Math.max(MIN_RING_Y, sim.sampleHeight(x, z) + 0.18) : y + 0.17;
    rings.addSelection(x, ringY, z, look.selectionRing);
    if (unit.kind === UnitKind.Engineer) {
      const areaY = Math.max(MIN_RING_Y, y) + 0.22;
      if (unit.has(UnitFlags.AutoRepair)) {
        rings.addWorkArea(x, areaY, z, vars.engineer.auto_repair_radius, AUTO_REPAIR_COLOR);
      }
      if (unit.has(UnitFlags.AutoScrap)) {
        rings.addWorkArea(x, areaY + 0.02, z, AREA_SCRAP_RADIUS, AUTO_SCRAP_COLOR);
      }
    }
  }

  /** The health bar, and badges around it, or in its place if it isn't shown. */
  private drawStatus(unit: UnitRecord): void {
    const { frame, controlGroupOf, vfx } = this.context;
    const { bars } = vfx;
    const { x, z } = unit;
    const { barWidth, barY, badgeSize } = UNIT_LOOKS[unit.kind];
    const y = unit.y + barY;
    if (frame.zoom >= MAX_ZOOM.statusBars) return;

    const isSelected = unit.has(UnitFlags.Selected);
    const hasBar =
      isSelected || (unit.hpRatio < 0.85 && frame.zoom < MAX_ZOOM.unselectedUnitBars);
    if (hasBar) {
      const style = this.marksOwnUnits && this.isOwn(unit) ? BarStyle.OwnHealth : BarStyle.Health;
      bars.addBar(x, y, z, unit.hpRatio, barWidth, BAR_HEIGHT, style);
    }
    const group = isSelected ? controlGroupOf(unit.id) : 0;
    if (group > 0) {
      const right = -barWidth * 0.5 + badgeSize * 0.36;
      bars.addBadge(x, y, z, right, BAR_HEIGHT * 0.5 + badgeSize * 0.44, badgeSize, group);
    }

    const showsDetails = this.showsDetails(unit);
    const holdsFire =
      unit.kind === UnitKind.Infantry && showsDetails && unit.has(UnitFlags.HoldFire);
    const sideUp = hasBar ? 0 : 0.04;
    if (holdsFire) {
      const size = 0.56;
      const right = hasBar ? barWidth * 0.5 + size * 0.6 : 0;
      bars.addBadge(x, y, z, right, sideUp, size, BADGE_HOLD_FIRE);
    }
    if (unit.has(UnitFlags.Suppressed)) {
      // On the other side if the badge for holding fire is there already.
      const size = 0.54;
      let right = hasBar ? barWidth * 0.5 + size * 0.6 : 0;
      if (holdsFire) right = hasBar ? -right : -size * 0.62;
      bars.addBadge(x, y, z, right, sideUp, size, BADGE_SUPPRESSED);
    }
    if (showsDetails && unit.has(UnitFlags.LofBlocked)) {
      const up = hasBar ? BAR_HEIGHT * 0.5 + badgeSize * 0.58 : 0.46;
      bars.addBadge(x, y, z, 0, up, badgeSize, BADGE_LOF_BLOCKED);
    }
  }

  private drawIcon(unit: UnitRecord): void {
    const { frame, icons } = this.context;
    const { x, y, z } = unit;
    const look = unitIcon(unit.kind, unit.flags, unit.rockets);
    const size = frame.iconScale * look.size;
    getIconTeamColor(unit.team, this.color);
    icons.add(look.icon, x, y + UNIT_ICON_Y, z, size, this.color);
    if (unit.has(UnitFlags.Selected)) {
      icons.addBracket(x, y + UNIT_ICON_Y + 0.2, z, size * 1.45);
    }
  }
}

/** How far each tank's gun is pushed back after a shot, from 1 to 0. */
class TankRecoil {
  private static readonly SLOTS = 8192;
  private readonly amount = new Float32Array(TankRecoil.SLOTS);
  private readonly wasShooting = new Uint8Array(TankRecoil.SLOTS);

  public get(unitId: number): number {
    return this.amount[unitId % TankRecoil.SLOTS];
  }

  public advance(unitId: number, isShooting: boolean, dt: number): void {
    const slot = unitId % TankRecoil.SLOTS;
    if (isShooting && !this.wasShooting[slot]) this.amount[slot] = 1;
    this.wasShooting[slot] = isShooting ? 1 : 0;
    this.amount[slot] = Math.max(0, this.amount[slot] - dt * 4.5);
  }

  public clear(): void {
    this.amount.fill(0);
    this.wasShooting.fill(0);
  }
}

const scratchUnit = new UnitRecord();
const scratchBuilding = new BuildingRecord();

/** Whether another player on the local player's team has something. */
function hasAlliedPlayers(sim: SimBridge): boolean {
  if (sim.localPlayerId === NOBODY) return false;
  const isAllied = ({ team, owner }: { team: number; owner: number }) =>
    team === sim.localTeamId && owner !== sim.localPlayerId && owner !== NOBODY;
  const unitCount = sim.getUnitCount();
  for (let i = 0; i < unitCount; i++) {
    const unit = scratchUnit.read(sim.views, i);
    if (unit.has(UnitFlags.Alive) && isAllied(unit)) return true;
  }
  const buildingCount = sim.getBuildingCount();
  for (let i = 0; i < buildingCount; i++) {
    const building = scratchBuilding.read(sim.views, i);
    if (building.has(BuildingFlags.Alive) && isAllied(building)) return true;
  }
  return false;
}
