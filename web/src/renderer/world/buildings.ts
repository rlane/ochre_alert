import * as THREE from 'three';
import {
  BuildingFlags,
  BuildingKind,
  isCivilian,
} from '../../bridge/abi';
import { garrisonCapacity } from '../../bridge/gameVars';
import { designIndexOf, isEndOn } from '../../bridge/looks';
import { BuildingRecord, NOBODY } from '../../bridge/records';
import type { BiomePalette } from '../biomes';
import { ALL_DESIGNS, buildDesign, DESIGNS, type CivilianBiome, type SizeClass } from '../civilian';
import { findRoof } from '../civilian/roof';
import { createCivilianModels, type CivilianModels } from '../civilianModels';
import type { LowPolyGeometrySet } from '../geometries';
import { IconIndex } from '../iconAtlas';
import { InstancedPool } from '../instancing';
import { getIconTeamColor, getTeamColor, getTeamPrimaryHex } from '../palette';
import { placed, placedTilted } from '../transforms';
import { BarStyle } from '../vfx/statusBars';
import { BuildingWatch, type WatchedBuilding } from './buildingWatch';
import { MAX_ZOOM, type WorldContext } from './frame';
import type { WorldMaterials } from './materials';
import type { VisibleSurface } from './surface';
import type { IconLook } from './unitLooks';

const INDUSTRIAL_QUAYS_DESIGN_IDS = new Set([
  'farmland-foursquare',
  'farmland-saltbox',
  'farmland-mobile-home',
  'farmland-schoolhouse',
  'farmland-machine-shed',
  'farmland-storefronts',
  'farmland-gas-station',
  'farmland-diner',
  'farmland-main-street',
  'farmland-garden-flats',
  'farmland-feed-mill',
  'farmland-courthouse',
  'farmland-motel',
  'desert-unfinished-house',
  'desert-corner-shop',
  'desert-walk-up',
  'desert-shophouses',
  'desert-supermarket',
  'desert-slab-flats',
  'desert-court-flats',
  'desert-terrace-flats',
  'desert-arcade-block',
  'desert-deco-flats',
  'desert-mall',
  'desert-twin-towers',
  'desert-stepped-office',
  'desert-round-tower',
  'desert-slab-tower',
  'desert-lattice-office',
  'desert-broadcast-centre',
]);

interface BuildingLook extends IconLook {
  selectionRing: number;
  barWidth: number;
  /** Height of the health bar. */
  barY: number;
  /** Height of the roof, where it burns. */
  roofY: number;
  /** Size of the rubble. */
  ruinSize: number;
  /** Height of the flag of a garrison, and width of the bar above. */
  flagY: number;
  garrisonBarWidth: number;
  /** Where on the roof it burns, and where the flag stands, from the middle of the building. */
  fire: readonly [x: number, z: number];
  flag: readonly [x: number, z: number];
}

/** One of the models that civilian buildings on seeded and standard maps have. */
interface DesignModel {
  pool: InstancedPool;
  look: BuildingLook;
  /** For those that stand a quarter turn round. */
  endOnLook: BuildingLook;
}

const SMALL: Omit<BuildingLook, keyof IconLook> = {
  selectionRing: 2.75,
  barWidth: 3.2,
  barY: 3.8,
  roofY: 2.15,
  ruinSize: 0.92,
  flagY: 2.55,
  garrisonBarWidth: 3.2,
  fire: [0, 0],
  flag: [0.35, -0.25],
};
const LARGE = { ...SMALL, roofY: 2.95, ruinSize: 1.25 };

const LOOKS: Record<BuildingKind, BuildingLook> = {
  [BuildingKind.Barracks]: { ...SMALL, icon: IconIndex.Barracks, size: 1.05 },
  [BuildingKind.Factory]: {
    ...LARGE,
    icon: IconIndex.Factory,
    size: 1.18,
    selectionRing: 3.5,
    barWidth: 4.4,
  },
  [BuildingKind.Helipad]: { ...SMALL, icon: IconIndex.Helipad, size: 1.05 },
  [BuildingKind.CivilianSmall]: { ...SMALL, icon: IconIndex.Civilian, size: 0.72 },
  [BuildingKind.CivilianLarge]: {
    ...LARGE,
    icon: IconIndex.Civilian,
    size: 0.88,
    flagY: 3.05,
    garrisonBarWidth: 4.2,
  },
  [BuildingKind.OilDerrick]: {
    ...SMALL,
    icon: IconIndex.OilDerrick,
    size: 1.14,
    selectionRing: 2.95,
  },
  [BuildingKind.CivilianBlock]: {
    ...LARGE,
    icon: IconIndex.Civilian,
    size: 0.96,
    selectionRing: 4.2,
    barY: 5.9,
    roofY: 4.4,
    ruinSize: 1.75,
    flagY: 4.5,
    garrisonBarWidth: 4.8,
  },
  [BuildingKind.CivilianTower]: {
    ...LARGE,
    icon: IconIndex.Civilian,
    size: 1.05,
    selectionRing: 5.6,
    barY: 9.2,
    roofY: 7.5,
    ruinSize: 2.3,
    flagY: 7.7,
    garrisonBarWidth: 5.6,
  },
  [BuildingKind.Bridge]: {
    ...SMALL,
    icon: IconIndex.Civilian,
    size: 0.85,
    selectionRing: 4.5,
    barWidth: 4.6,
    barY: 2.6,
    roofY: 1.2,
    ruinSize: 0.0,
  },
};

const KIND_OF_SIZE: Record<SizeClass, BuildingKind> = {
  small: BuildingKind.CivilianSmall,
  large: BuildingKind.CivilianLarge,
  block: BuildingKind.CivilianBlock,
  tower: BuildingKind.CivilianTower,
};

const FACTORY_SMOKE = { from: 0.22, to: 0.86, seconds: 1.25, shade: 0.24 };
const FIRST_FIRE_SMOKE_LOW = { from: 0.45, to: 1.35, seconds: 1.45, shade: 0.08 };
const FIRST_FIRE_SMOKE_HIGH = { from: 0.62, to: 1.48, seconds: 1.35, shade: 0.11 };
/** Where the roof burns, in turn. */
const FIRE_OFFSETS = [
  [-0.45, 0.35],
  [0.48, -0.32],
  [0, -0.42],
] as const;

/**
 * How far civilian buildings turn that have a model of their own. Their fronts look along x, so either
 * way the camera sees them.
 */
const END_ON_TURN = -Math.PI / 2;
const DESIGN_CAPACITY = 512;

/** For biomes whose houses have no domes. */
const NO_MODEL = new THREE.BufferGeometry();

const PRODUCTION_BAR_COLOR = 0x38bdf8;
const SERVICE_BAR_COLOR = 0x34d399;
const UNKNOWN_CAPTURE_COLOR = 0x52c4ff;
const THIN_BAR_HEIGHT = 0.32;
/** Buildings are larger than what `WorldFrame.isOnScreen` allows for. */
const SCREEN_MARGIN = 6;
const COLLAPSE_RADIUS = 4.2;

export class BuildingRenderer {
  public readonly group = new THREE.Group();
  public readonly watch = new BuildingWatch();
  public onBridgeState: ((bridgeIndex: number, destroyed: boolean) => void) | null = null;
  private readonly seenBridgeIndices = new Set<number>();
  private resetUnseenBridgesPending = false;
  private civilianModels: CivilianModels;
  private readonly models: Record<BuildingKind, InstancedPool>;
  private readonly domes: InstancedPool;
  private readonly pumpjacks: InstancedPool;
  private readonly ruins: InstancedPool;
  private readonly flags: InstancedPool;
  private readonly pools: readonly InstancedPool[];
  /** By index in `CIVILIAN_DESIGNS`. Only those of the biome. */
  private designs: (DesignModel | undefined)[] = [];
  private designBiome: CivilianBiome | 'industrial_quays' | null = null;
  private readonly derrickOwners = new Map<number, number>();
  private readonly building = new BuildingRecord();
  private readonly color = new THREE.Color();

  constructor(
    private readonly context: WorldContext,
    private readonly surface: VisibleSurface,
    geometries: LowPolyGeometrySet,
    private readonly materials: WorldMaterials,
    palette: BiomePalette
  ) {
    const { team, neutral, civilian } = materials;
    const castShadow = true;
    const receiveShadow = true;
    const options = { colored: true, castShadow, receiveShadow };
    const { small, large, block, tower } = (this.civilianModels = this.createModels(palette));
    this.models = {
      [BuildingKind.Barracks]: new InstancedPool(geometries.barracks, team, 256, options),
      [BuildingKind.Factory]: new InstancedPool(geometries.factory, team, 256, options),
      [BuildingKind.Helipad]: new InstancedPool(geometries.helipad, team, 256, options),
      [BuildingKind.CivilianSmall]: new InstancedPool(small, civilian, 512, options),
      [BuildingKind.CivilianLarge]: new InstancedPool(large, civilian, 512, options),
      [BuildingKind.CivilianBlock]: new InstancedPool(block, civilian, 256, options),
      [BuildingKind.CivilianTower]: new InstancedPool(tower, civilian, 256, options),
      [BuildingKind.OilDerrick]: new InstancedPool(geometries.oilDerrick, team, 64, options),
      [BuildingKind.Bridge]: new InstancedPool(NO_MODEL, neutral, 1, {}),
    };
    this.domes = new InstancedPool(this.civilianModels.dome ?? NO_MODEL, civilian, 512, options);
    this.pumpjacks = new InstancedPool(geometries.oilPumpjackBeam, team, 64, options);
    this.ruins = new InstancedPool(geometries.rubblePile, neutral, 256, {
      castShadow,
      receiveShadow,
    });
    this.flags = new InstancedPool(geometries.garrisonFlag, team, 512, {
      colored: true,
      castShadow,
    });
    this.pools = [...Object.values(this.models), this.domes, this.pumpjacks, this.ruins, this.flags];
    this.group.add(...this.pools.map((pool) => pool.mesh));
    this.loadDesigns(palette);
  }

  /** Call when the map is another one. */
  public clear(palette: BiomePalette): void {
    for (const model of Object.values(this.civilianModels)) model?.dispose();
    this.civilianModels = this.createModels(palette);
    const { small, large, block, tower, dome } = this.civilianModels;
    this.models[BuildingKind.CivilianSmall].mesh.geometry = small;
    this.models[BuildingKind.CivilianLarge].mesh.geometry = large;
    this.models[BuildingKind.CivilianBlock].mesh.geometry = block;
    this.models[BuildingKind.CivilianTower].mesh.geometry = tower;
    // Never a disposed model: even drawing it zero times would upload it again.
    this.domes.mesh.geometry = dome ?? NO_MODEL;
    this.loadDesigns(palette);
    this.watch.forget();
    this.seenBridgeIndices.clear();
    this.resetUnseenBridgesPending = false;
    this.derrickOwners.clear();
  }

  /** Marks previously seen bridges for reset if absent after a view switch or restore. */
  public resetUnseenBridges(): void {
    this.resetUnseenBridgesPending = true;
  }

  /** Re-seeds tracked buildings and derrick owners after save-load or rewind (no false explosions/chimes). */
  public syncAfterRestore(sim: WorldContext['sim'], frameNumber: number): void {
    this.watch.restart(sim, frameNumber);
    this.resetUnseenBridgesPending = true;
    this.derrickOwners.clear();
    const count = sim.getBuildingCount();
    for (let index = 0; index < count; index++) {
      const building = this.building.read(sim.views, index);
      if (!building.has(BuildingFlags.Alive) || building.kind !== BuildingKind.OilDerrick) continue;
      this.derrickOwners.set(building.id, building.team);
    }
  }

  /** Prepares the models of a biome, unless they are there already. */
  private loadDesigns(palette: BiomePalette): void {
    const biome: CivilianBiome | 'industrial_quays' =
      palette.snowCover !== null
        ? 'alpine'
        : palette.name === 'desert' ||
            palette.name === 'badlands' ||
            palette.name === 'tropical_atoll'
          ? 'desert'
          : palette.name === 'industrial_quays'
            ? 'industrial_quays'
            : 'farmland';
    if (biome === this.designBiome) return;
    this.designBiome = biome;
    for (const model of this.designs) {
      if (!model) continue;
      this.group.remove(model.pool.mesh);
      model.pool.mesh.geometry.dispose();
      model.pool.mesh.dispose();
    }
    const allowed = new Set(
      biome === 'industrial_quays'
        ? ALL_DESIGNS.filter((d) => INDUSTRIAL_QUAYS_DESIGN_IDS.has(d.id))
        : DESIGNS[biome]
    );
    const options = { colored: true, castShadow: true, receiveShadow: true };
    this.designs = ALL_DESIGNS.map((design) => {
      if (!allowed.has(design)) return undefined;
      const geometry = buildDesign(design, palette);
      const pool = new InstancedPool(geometry, this.materials.civilian, DESIGN_CAPACITY, options);
      this.group.add(pool.mesh);
      const [sizeX, sizeZ] = design.footprint;
      const roof = findRoof(geometry, sizeX, sizeZ);
      const plain = LOOKS[KIND_OF_SIZE[design.size]];
      const look: BuildingLook = {
        ...plain,
        selectionRing: Math.max(2.75, Math.hypot(sizeX, sizeZ) / 2),
        barY: Math.max(plain.barY, roof.height + 0.95),
        roofY: roof.y - 0.2,
        flagY: roof.y - 0.05,
        ruinSize: Math.max(sizeX, sizeZ) / 3.4,
        fire: [roof.x, roof.z],
        flag: [roof.x, roof.z],
      };
      const turned = [-roof.z, roof.x] as const;
      return { pool, look, endOnLook: { ...look, fire: turned, flag: turned } };
    });
  }

  private designOf({ kind, look }: BuildingRecord): DesignModel | undefined {
    return !isCivilian(kind) || look === 0 ? undefined : this.designs[designIndexOf(look)];
  }

  private lookOf(building: BuildingRecord): BuildingLook {
    const design = this.designOf(building);
    if (!design) return LOOKS[building.kind];
    return isEndOn(building.look) ? design.endOnLook : design.look;
  }

  private createModels(palette: BiomePalette): CivilianModels {
    const { fields } = this.context.sim.getMapFeatures();
    return createCivilianModels(palette, (fields?.length ?? 0) > 0);
  }

  public update(): void {
    const { sim, frame } = this.context;
    for (const pool of this.pools) pool.begin();
    for (const design of this.designs) design?.pool.begin();
    const count = sim.getBuildingCount();
    const prevSeen = this.resetUnseenBridgesPending ? Array.from(this.seenBridgeIndices) : null;
    if (prevSeen) this.seenBridgeIndices.clear();
    for (let index = 0; index < count; index++) {
      const building = this.building.read(sim.views, index);
      const isRuined = building.has(BuildingFlags.Ruined);
      if (!building.has(BuildingFlags.Alive) && !isRuined) continue;
      const { x, z } = building;
      const isVisible = building.team === sim.localTeamId || frame.isVisible(x, z);
      const watched = this.watch.see(building, isVisible, frame.number);
      // Buildings stay on the map once they were seen. Bridges are already span-filtered by the sim.
      if (building.kind !== BuildingKind.Bridge && !isVisible && !frame.isExplored(x, z)) continue;
      if (building.kind === BuildingKind.OilDerrick) this.noticeCapture(building);
      if (building.kind === BuildingKind.Bridge) {
        this.seenBridgeIndices.add(building.look);
        this.onBridgeState?.(building.look, isRuined);
      }
      if (!frame.isOnScreen(x, z, SCREEN_MARGIN)) continue;

      const isSelected =
        sim.selection.hasBuilding(building.id) || building.has(BuildingFlags.Selected);
      if (frame.showWorld) {
        if (building.kind === BuildingKind.Bridge) {
          if (isSelected) {
            const { selectionRing } = this.lookOf(building);
            this.context.rings.addSelection(x, building.y + 0.25, z, selectionRing);
          }
          if (frame.zoom < MAX_ZOOM.statusBars) {
            if (!isRuined) this.burn(building, watched, isVisible, index);
            if (isSelected || building.hpRatio < 0.99 || isRuined) {
              const showRatio = isRuined ? building.progress : building.hpRatio;
              if (isSelected || showRatio > 0.01 || !isRuined) {
                this.context.vfx.bars.addBar(
                  x,
                  building.y + 2.6,
                  z,
                  Math.max(0, Math.min(1, showRatio)),
                  4.6,
                  0.38,
                  isRuined ? BarStyle.Construction : BarStyle.Health
                );
              }
            }
          }
          continue;
        }
        if (isRuined) this.drawRuin(building);
        else this.drawModel(building, isVisible, index);
        if (isSelected) {
          const { selectionRing } = this.lookOf(building);
          this.context.rings.addSelection(x, building.y + 0.18, z, selectionRing);
        }
        if (!isRuined && frame.zoom < MAX_ZOOM.statusBars) {
          if (building.kind === BuildingKind.OilDerrick) {
            this.drawCaptureBar(building, isVisible);
          } else {
            this.burn(building, watched, isVisible, index);
            this.drawBars(building, isVisible, isSelected);
          }
        }
      }
      if (frame.showIcons && !isRuined) this.drawIcon(building, isVisible, isSelected);
    }
    this.group.visible = frame.showWorld;
    if (prevSeen) {
      this.resetUnseenBridgesPending = false;
      for (const idx of prevSeen) {
        if (!this.seenBridgeIndices.has(idx)) {
          this.onBridgeState?.(idx, false);
        }
      }
    }
    for (const pool of this.pools) pool.flush();
    for (const design of this.designs) design?.pool.flush();
    this.watch.takeFallen(frame.number, (fallen) => this.collapse(fallen));
  }

  private noticeCapture({ id, team, x, z }: BuildingRecord): void {
    const previous = this.derrickOwners.get(id);
    if (previous !== undefined && previous !== team && team !== NOBODY) {
      this.context.sfx.playWorld('derrickCapture', x, z, 1.15);
    }
    this.derrickOwners.set(id, team);
  }

  private drawRuin(building: BuildingRecord): void {
    const { id, x, y, z } = building;
    const { ruinSize } = this.lookOf(building);
    this.ruins.add(placed(x, y, z, turnOf(id), ruinSize, ruinSize, ruinSize));
  }

  private drawModel(building: BuildingRecord, isVisible: boolean, index: number): void {
    const { id, kind, team, x, y, z } = building;
    const isUnfinished = building.has(BuildingFlags.UnderConstruction);
    const height = isUnfinished ? Math.max(0.22, building.progress) : 1;
    // Those of the second team look the other way.
    const isFlipped =
      team === 1 && (kind === BuildingKind.Barracks || kind === BuildingKind.Factory);
    const design = this.designOf(building);
    const rotY = design
      ? isEndOn(building.look)
        ? END_ON_TURN
        : 0
      : isCivilian(kind)
        ? turnOf(id)
        : isFlipped
          ? Math.PI
          : 0;
    this.setModelColor(building, isUnfinished, isVisible);
    const pool = design?.pool ?? this.models[kind];
    pool.add(placed(x, y, z, rotY, 1, height, 1), this.color);

    if (!design && kind === BuildingKind.CivilianSmall && this.civilianModels.dome && hasDome(building)) {
      this.domes.add(placed(x, y, z, rotY, 1, height, 1), this.color);
    }
    if (kind === BuildingKind.Factory && !isUnfinished && isVisible) {
      this.smokeFromFactory(building, isFlipped, index);
    }
    if (kind === BuildingKind.OilDerrick) {
      const { seconds } = this.context.frame;
      const tilt = team === NOBODY ? 0.1 : Math.sin(seconds * 2.6 + id * 1.17) * 0.28;
      this.pumpjacks.add(placedTilted(x + 0.68, y + 2.02, z + 0.22, 0, 0, tilt), this.color);
    }
    if (isCivilian(kind) && building.garrison > 0) {
      this.color.setHex(getTeamPrimaryHex(team));
      if (!isVisible) this.color.multiplyScalar(0.55);
      const { flag, flagY } = this.lookOf(building);
      this.flags.add(placed(x + flag[0], y + flagY, z + flag[1], 0.35), this.color);
    }
  }

  private setModelColor(building: BuildingRecord, isUnfinished: boolean, isVisible: boolean): void {
    const { kind, team, owner, hpRatio } = building;
    const { color } = this;
    switch (kind) {
      case BuildingKind.CivilianSmall:
      case BuildingKind.CivilianLarge:
      case BuildingKind.CivilianBlock:
      case BuildingKind.CivilianTower:
        color.setHex(hpRatio < 0.3 ? 0x857c75 : hpRatio < 0.5 ? 0xa39a92 : 0xffffff);
        if (!isVisible) color.multiplyScalar(0.72);
        break;
      case BuildingKind.OilDerrick:
        // Belongs to the whole team, so it has the colour of the team, not of a player.
        color.setHex(team === NOBODY ? 0xdfd6c5 : getTeamPrimaryHex(team));
        if (!isVisible) color.multiplyScalar(0.55);
        break;
      default:
        getTeamColor(team, owner, color);
        if (isUnfinished) color.multiplyScalar(0.75);
        else if (hpRatio < 0.5) color.multiplyScalar(hpRatio < 0.3 ? 0.68 : 0.82);
        if (!isVisible) color.multiplyScalar(0.5);
    }
  }

  private smokeFromFactory({ x, y, z }: BuildingRecord, isFlipped: boolean, index: number): void {
    const { frame, vfx } = this.context;
    if (frame.isPaused || frame.isMuted || frame.zoom >= MAX_ZOOM.workEffects) return;
    if (!frame.isTurnOf(index * 3, 18)) return;
    const side = isFlipped ? -1 : 1;
    vfx.smoke.spawn(x - 1.55 * side, y + 4.8, z - 1.35 * side, FACTORY_SMOKE);
  }

  /** Fire and smoke on a damaged building. */
  private burn(
    building: BuildingRecord,
    watched: WatchedBuilding | undefined,
    isVisible: boolean,
    index: number
  ): void {
    const { hpRatio, flags } = building;
    const { frame, vfx } = this.context;
    if (watched && hpRatio >= 0.52) watched.isBurning = false;
    if (hpRatio >= 0.5 || flags & BuildingFlags.UnderConstruction) return;
    if (!isVisible || frame.isPaused) return;
    const look = this.lookOf(building);
    const x = building.x + look.fire[0];
    const z = building.z + look.fire[1];
    const roofY = building.y + look.roofY;
    const isFierce = hpRatio < 0.3;
    if (watched && !watched.isBurning) {
      watched.isBurning = true;
      vfx.smoke.spawn(x - 0.35, roofY + 0.55, z + 0.2, FIRST_FIRE_SMOKE_LOW);
      vfx.smoke.spawn(x + 0.25, roofY + 1.25, z - 0.25, FIRST_FIRE_SMOKE_HIGH);
      vfx.spawnDamageFire(x, roofY, z, isFierce);
    } else if (frame.isTurnOf(index * 3, isFierce ? 3 : 5)) {
      const [offsetX, offsetZ] = FIRE_OFFSETS[(frame.number + index) % 3];
      vfx.spawnDamageFire(x + offsetX, roofY, z + offsetZ, isFierce);
    }
  }

  /** Derricks can't be damaged, so they have no health bar. */
  private drawCaptureBar(building: BuildingRecord, isVisible: boolean): void {
    if (!isVisible || !building.has(BuildingFlags.Capturing)) return;
    const { x, y, z, progress } = building;
    const { bars } = this.context.vfx;
    bars.addBar(x, y + 5.25, z, progress, 3.8, 0.44, BarStyle.Colored, captureColor(building));
  }

  private drawBars(building: BuildingRecord, isVisible: boolean, isSelected: boolean): void {
    const { vfx, controlGroupOf } = this.context;
    const { bars } = vfx;
    const { kind, team, x, y, z, hpRatio, progress, garrison } = building;
    const look = this.lookOf(building);
    const width = look.barWidth;

    const hasHealthBar = isSelected || hpRatio < 0.98;
    if (hasHealthBar) {
      const height = 0.36;
      bars.addBar(x, y + look.barY, z, hpRatio, width, height, BarStyle.Health);
      const group = isSelected ? controlGroupOf(building.id) : 0;
      if (group > 0) {
        const size = 0.92;
        const right = -width * 0.5 + size * 0.38;
        bars.addBadge(x, y + look.barY, z, right, height * 0.5 + size * 0.44, size, group);
      }
    }

    if (building.has(BuildingFlags.UnderConstruction)) {
      bars.addBar(x, y + look.barY + 0.55, z, progress, width, THIN_BAR_HEIGHT, BarStyle.Construction);
    } else if (isVisible) {
      let barY = y + look.barY + (hasHealthBar ? 0.58 : 0.05);
      const addWorkBar = (ratio: number, color: number) => {
        const shown = Math.max(0.02, Math.min(1, ratio));
        bars.addBar(x, barY, z, shown, width, THIN_BAR_HEIGHT, BarStyle.Colored, color);
        barY += 0.46;
      };
      if (building.has(BuildingFlags.Producing)) {
        addWorkBar(building.productionProgress, PRODUCTION_BAR_COLOR);
      }
      if (building.has(BuildingFlags.RepairingUnit | BuildingFlags.ReloadingHeli)) {
        addWorkBar(progress, SERVICE_BAR_COLOR);
      }
    }

    const capacity = garrisonCapacity(kind);
    if (capacity > 0 && garrison > 0) {
      this.color.setHex(getTeamPrimaryHex(team));
      if (!isVisible) this.color.multiplyScalar(0.62);
      const ratio = Math.min(1, garrison / capacity);
      const barY = y + look.flagY + 3.2;
      const color = this.color.getHex();
      bars.addBar(x, barY, z, ratio, look.garrisonBarWidth, 0.52, capacity, color);
    }
  }

  private drawIcon(building: BuildingRecord, isVisible: boolean, isSelected: boolean): void {
    const { frame, icons } = this.context;
    const { id, kind, team, x, y, z } = building;
    const { color } = this;
    const look = LOOKS[kind];
    const size = frame.iconScale * look.size;
    if (kind === BuildingKind.OilDerrick && team === NOBODY) {
      color.setHex(isVisible ? 0xc6d3e3 : 0x778290);
    } else {
      getIconTeamColor(team, color);
      if (!isVisible) color.multiplyScalar(0.65);
    }
    icons.add(look.icon, x, y + 3.2, z, size, color);
    if (kind === BuildingKind.OilDerrick && isVisible && building.has(BuildingFlags.Capturing)) {
      const pulse = 1.32 + Math.sin(frame.seconds * 7.5 + id) * 0.14;
      icons.addBracket(x, y + 3.4, z, size * pulse, color.setHex(captureColor(building)));
    }
    if (isSelected) icons.addBracket(x, y + 3.4, z, size * 1.35);
  }

  /** Leaves rubble where a building was, unless the event for its collapse already has. */
  private collapse({ kind, x, y, z, sizeX, sizeZ, wasVisible }: WatchedBuilding): void {
    const { frame, vfx, sfx } = this.context;
    if (!frame.isExplored(x, z)) return;
    const isBridge = kind === BuildingKind.Bridge;
    if (!isBridge) {
      if (vfx.decals.hasRubbleNear(x, z, 1.8)) return;
      vfx.decals.addRubble(x, y, z, Math.max(0.92, Math.min(2.35, Math.max(sizeX, sizeZ) / 3.4)));
    }
    // What vanished out of sight fell some time ago.
    if (frame.isMuted || !wasVisible) return;
    const crater = isBridge ? null : this.surface.placeCrater(x, z, COLLAPSE_RADIUS);
    vfx.spawnExplosion(x, y + 0.4, z, COLLAPSE_RADIUS, 0xff4d4d, crater);
    sfx.playWorld('collapse', x, z, 1.15);
  }
}

/** Decided by the position, so that opposite houses of a mirrored map look the same. */
function hasDome({ x, z }: BuildingRecord): boolean {
  const pick = (Math.round(x) * 7 + Math.round(z) * 13) % 5;
  return pick === 1 || pick === 4;
}

/** Civilian buildings face different ways, but always the same one. */
function turnOf(id: number): number {
  return (id % 4) * Math.PI * 0.5;
}

function captureColor({ capturingTeam }: BuildingRecord): number {
  return capturingTeam === NOBODY ? UNKNOWN_CAPTURE_COLOR : getTeamPrimaryHex(capturingTeam);
}
