import {
  BuildingKind,
  CommandType,
  FowState,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
  isCivilian,
} from './abi';
import { unitVars } from './gameVars';
import { dragLenToSpacingMult } from './gameCommand';
import { FormationMemory, selectedFormationBounds } from './formationMemory';
import { buildingCanProduceUnit, type ProductionQueueItem } from './production';
import type { SimBridge } from './simBridge';

/** A shorter line, in tiles, is a plain move. */
const MIN_FORMATION_LINE = 1.5;
const MAX_QUEUE = 20;

/**
 * What the player can order. Commands go to the server in a multiplayer match, and to the local
 * simulation otherwise. Those for units go to the selected ones that can carry them out.
 */
export class Commands {
  private queueRoundRobin = 0;
  public readonly formationMemory = new FormationMemory();

  constructor(private readonly sim: SimBridge) {}

  public resetRoundRobin(): void {
    this.queueRoundRobin = 0;
  }

  // --- Units ---

  public move(x: number, z: number, shiftQueue = false): void {
    const { selection, orders } = this.sim;
    if (selection.count === 0) return;
    const unitIds = selection.unitIds();
    if (unitIds.length <= 1) {
      orders.add(unitIds, x, z, shiftQueue, 'move');
      this.formationMemory.recordDestination(unitIds, x, z);
      this.sim.issue({ type: 'move', unitIds, x, z, shiftQueue });
      return;
    }

    const remembered = this.formationMemory.lookup(unitIds);
    const bounds = selectedFormationBounds(this.sim);
    const origin = shiftQueue
      ? (this.formationMemory.lookupQueuedOrigin(unitIds) ?? this.selectedCentroid())
      : this.selectedCentroid();
    const dx = x - origin.x;
    const dz = z - origin.z;
    const facing = Math.hypot(dx, dz) > 0.1 ? Math.atan2(dz, dx) : (remembered?.facingRad ?? 0);

    let depth = 0;
    let spacingMult = 1.0;
    if (remembered) {
      depth = Math.max(1, Math.min(bounds.maxGroup, remembered.depth));
      spacingMult = remembered.spacingMult;
      remembered.facingRad = facing;
    }

    const x1 = x + Math.cos(facing);
    const z1 = z + Math.sin(facing);
    orders.add(unitIds, x, z, shiftQueue, 'move');
    this.formationMemory.recordDestination(unitIds, x, z);
    this.sim.issue({
      type: 'formationMove',
      unitIds,
      x0: x,
      z0: z,
      x1,
      z1,
      depth,
      spacingMult,
      centered: true,
      shiftQueue,
    });
  }

  private selectedCentroid(): { x: number; z: number } {
    const { selection, views } = this.sim;
    const f32 = views.unitsF32;
    let sumX = 0;
    let sumZ = 0;
    const n = selection.count;
    for (let i = 0; i < n; i++) {
      const base = selection.indices[i] * UNIT_STRIDE_WORDS;
      sumX += f32[base + UnitWord.PosX];
      sumZ += f32[base + UnitWord.PosZ];
    }
    return n > 0 ? { x: sumX / n, z: sumZ / n } : { x: 0, z: 0 };
  }

  /** Lines the units up from `(x0, z0)`, facing along the line. */
  public formationLine(
    x0: number,
    z0: number,
    x1: number,
    z1: number,
    shiftQueue = false,
    depth = 0
  ): void {
    const { selection, orders } = this.sim;
    if (selection.count === 0) return;
    const len = Math.hypot(x1 - x0, z1 - z0);
    if (len < MIN_FORMATION_LINE) {
      this.move(x0, z0, shiftQueue);
      return;
    }
    const unitIds = selection.unitIds();
    const bounds = selectedFormationBounds(this.sim);
    const resolvedDepth = depth > 0 ? Math.max(1, Math.min(bounds.maxGroup, depth)) : bounds.defaultDepth;
    const spacingMult = dragLenToSpacingMult(len);
    const facing = Math.atan2(z1 - z0, x1 - x0);
    this.formationMemory.record(unitIds, resolvedDepth, spacingMult, facing);
    this.formationMemory.recordDestination(unitIds, x0, z0);

    const slots = this.sim.formationPreview.latest;
    unitIds.forEach((id, i) => {
      const hasSlot = slots !== null && slots.length >= unitIds.length * 2;
      const x = hasSlot ? slots[i * 2] : x0;
      const z = hasSlot ? slots[i * 2 + 1] : z0;
      orders.add([id], x, z, shiftQueue, 'formation');
    });
    this.sim.issue({
      type: 'formationMove',
      unitIds,
      x0,
      z0,
      x1,
      z1,
      depth: depth > 0 ? resolvedDepth : undefined,
      shiftQueue,
    });
  }

  /** `(x, z)` is where the target is now. */
  public attackEntity(targetId: number, x: number, z: number, shiftQueue = false): void {
    const { selection, orders } = this.sim;
    if (selection.count === 0) return;
    const unitIds = selection.unitIds();
    orders.add(unitIds, x, z, shiftQueue, 'attack');
    this.sim.issue({ type: 'attackEntity', unitIds, targetId, shiftQueue });
  }

  public stop(): void {
    const { selection, orders } = this.sim;
    if (selection.count === 0) return;
    const unitIds = selection.unitIds();
    orders.drop(unitIds);
    this.formationMemory.clearDestinations(unitIds);
    this.sim.issue({ type: 'stop', unitIds });
  }

  public repairAtBuilding(buildingId: number, x = 0, z = 0, shiftQueue = false): boolean {
    const { selection, orders } = this.sim;
    const building = this.sim.findBuildingById(buildingId);
    const unitIds: number[] = [];
    if (building?.kind !== BuildingKind.Helipad) {
      unitIds.push(...selection.unitIdsOfKind(UnitKind.Tank));
    }
    if (building?.kind !== BuildingKind.Factory) {
      unitIds.push(...selection.unitIdsOfKind(UnitKind.Helicopter));
    }
    if (unitIds.length === 0) return false;
    const tx = building ? building.x : x;
    const tz = building ? building.z : z;
    // Without a building, the simulation picks the nearest, and there is no place to show.
    if (building || tx !== 0 || tz !== 0) orders.add(unitIds, tx, tz, shiftQueue, 'repair');
    return this.sim.issue({ type: 'repairAtBuilding', unitIds, buildingId, shiftQueue });
  }

  // --- Infantry ---

  public fortify(enable: boolean): void {
    const infantry = this.sim.selection.unitIdsOfKind(UnitKind.Infantry);
    if (infantry.length === 0) return;
    if (enable) this.sim.orders.drop(infantry);
    this.sim.issue({ type: 'fortify', unitIds: infantry, enable });
  }

  /** Without selected infantry, this is for the garrison of the selected building. */
  public toggleHoldFire(): void {
    const { selection } = this.sim;
    const unitIds = selection.unitIdsOfKind(UnitKind.Infantry);
    const building = this.sim.findBuildingById(selection.buildingId);
    if (unitIds.length === 0 && !(building && isCivilian(building.kind))) return;

    const { all } = selection.countMode(UnitKind.Infantry, UnitFlags.HoldFire);
    this.showMode(UnitKind.Infantry, UnitFlags.HoldFire, !all);
    this.sim.issue({ type: 'holdFire', unitIds, enable: undefined });
  }

  /** Sends the infantry and engineers inside. */
  public garrison(buildingId: number, x: number, z: number, shiftQueue = false): boolean {
    const { selection, orders } = this.sim;
    const unitIds = [
      ...selection.unitIdsOfKind(UnitKind.Infantry),
      ...selection.unitIdsOfKind(UnitKind.Engineer),
    ];
    if (unitIds.length === 0) return false;
    orders.add(unitIds, x, z, shiftQueue, 'garrison');
    return this.sim.issue({ type: 'garrison', unitIds, buildingId, shiftQueue });
  }

  // --- Helicopters ---

  /**
   * The selected infantry and engineers board the selected helicopters. `targetId` is one more
   * unit that takes part; if it is a helicopter, everyone boards that one.
   */
  public loadTransport(targetId = 0, shiftQueue = false): boolean {
    const { selection, orders } = this.sim;
    const helis = selection.basesOfKind(UnitKind.Helicopter);
    const people = [
      ...selection.basesOfKind(UnitKind.Infantry),
      ...selection.basesOfKind(UnitKind.Engineer),
    ];
    const { unitsF32: f32, unitsU32: u32 } = this.sim.views;
    for (let i = 0; targetId !== 0 && i < this.sim.getUnitCount(); i++) {
      const base = i * UNIT_STRIDE_WORDS;
      if (u32[base + UnitWord.EntityId] !== targetId) continue;
      const isHeli = (u32[base + UnitWord.MetaPacked] & 0xff) === UnitKind.Helicopter;
      if (isHeli) helis.splice(0, helis.length, base);
      else if (!people.includes(base)) people.push(base);
      break;
    }
    if (helis.length === 0 || people.length === 0) return false;

    // The helicopters land in the middle of the passengers.
    const mean = (word: UnitWord) =>
      people.reduce((sum, base) => sum + f32[base + word], 0) / people.length;
    const unitIds = [...helis, ...people].map((base) => u32[base + UnitWord.EntityId]);
    orders.add(unitIds, mean(UnitWord.PosX), mean(UnitWord.PosZ), shiftQueue, 'load');
    return this.sim.issue({ type: 'loadTransport', unitIds, targetId, shiftQueue });
  }

  /** Lets the passengers of the selected helicopters out at `at`, or else right here. */
  public unloadTransport(at?: { x: number; z: number }, shiftQueue = false): boolean {
    const unitIds = this.sim.selection.unitIdsOfKind(UnitKind.Helicopter);
    if (unitIds.length === 0) return false;
    if (at) this.sim.orders.add(unitIds, at.x, at.z, shiftQueue, 'unload');
    return this.sim.issue({ type: 'unloadTransport', unitIds, at, shiftQueue });
  }

  // --- Engineers ---

  /** Orders the first selected engineer to build. `(x, z)` is the center of the site. */
  public build(kind: BuildingKind, x: number, z: number, shiftQueue = false): boolean {
    const [engineer] = this.sim.selection.unitIdsOfKind(UnitKind.Engineer);
    if (engineer === undefined) return false;
    this.sim.orders.add([engineer], x, z, shiftQueue, 'build');
    return this.sim.issue({ type: 'build', engineerId: engineer, kind, x, z, shiftQueue });
  }

  /** Repairs a building, or helps to construct it. */
  public repairOrAssist(buildingId: number, x: number, z: number, shiftQueue = false): boolean {
    const engineers = this.sim.selection.unitIdsOfKind(UnitKind.Engineer);
    if (engineers.length === 0) return false;
    this.sim.orders.add(engineers, x, z, shiftQueue, 'repair');
    return this.sim.issue({
      type: 'repairOrAssist',
      engineerIds: engineers,
      buildingId,
      shiftQueue,
    });
  }

  public repairUnit(unitId: number, x: number, z: number, shiftQueue = false): boolean {
    const engineers = this.sim.selection.unitIdsOfKind(UnitKind.Engineer);
    if (engineers.length === 0 || unitId <= 0) return false;
    this.sim.orders.add(engineers, x, z, shiftQueue, 'repair');
    return this.sim.issue({ type: 'repairUnit', engineerIds: engineers, unitId, shiftQueue });
  }

  public collectScrap(scrapId: number, x: number, z: number, shiftQueue = false): boolean {
    const engineers = this.sim.selection.unitIdsOfKind(UnitKind.Engineer);
    if (engineers.length === 0) return false;
    this.sim.orders.add(engineers, x, z, shiftQueue, 'scrap');
    return this.sim.issue({
      type: 'collectScrap',
      engineerIds: engineers,
      scrapId,
      x,
      z,
      shiftQueue,
    });
  }

  /** Turns a mode on for all selected engineers, or off if they all have it on. */
  public toggleEngineerAuto(mode: 'repair' | 'reclaim'): void {
    const { selection } = this.sim;
    const repair = selection.countMode(UnitKind.Engineer, UnitFlags.AutoRepair);
    const scrap = selection.countMode(UnitKind.Engineer, UnitFlags.AutoScrap);
    if (repair.count === 0) return;
    const nextRepair = mode === 'repair' ? !repair.all : repair.any;
    const nextScrap = mode === 'reclaim' ? !scrap.all : scrap.any;
    this.showMode(UnitKind.Engineer, UnitFlags.AutoRepair, nextRepair);
    this.showMode(UnitKind.Engineer, UnitFlags.AutoScrap, nextScrap);

    const f32 = this.sim.views.unitsF32;
    const bases = selection.basesOfKind(UnitKind.Engineer);
    const mean = (word: UnitWord) =>
      bases.reduce((sum, base) => sum + f32[base + word], 0) / bases.length;
    this.sim.issue({
      type: 'engineerAuto',
      engineerIds: selection.unitIdsOfKind(UnitKind.Engineer),
      repair: nextRepair,
      scrap: nextScrap,
      centerX: mean(UnitWord.PosX),
      centerZ: mean(UnitWord.PosZ),
    });
  }

  /** Shows a mode in the current snapshot already, so that the buttons react at once. */
  private showMode(kind: UnitKind, flag: UnitFlags, enable: boolean): void {
    const u32 = this.sim.views.unitsU32;
    for (const base of this.sim.selection.basesOfKind(kind)) {
      if (enable) {
        u32[base + UnitWord.Flags] |= flag;
      } else {
        u32[base + UnitWord.Flags] &= ~flag;
      }
    }
  }

  // --- Buildings ---

  public ungarrison(buildingId: number): void {
    this.sim.issue({ type: 'ungarrison', buildingId });
  }

  public ejectDocked(buildingId: number): void {
    this.sim.issue({ type: 'ejectDocked', buildingId });
  }

  private queueOf(buildingId: number): ProductionQueueItem[] {
    return this.sim.buildingQueues.get(buildingId) ?? [];
  }

  public queueUnit(buildingId: number, unitKind: UnitKind): boolean {
    if (buildingId === 0) return false;
    // The server reports the queues and credits itself.
    if (!this.sim.commandSink) this.showQueued(buildingId, unitKind);
    return this.sim.issue({ type: 'queueUnit', buildingId, kind: unitKind });
  }

  /** Shows the unit in the queue at once, if the player can afford it. */
  private showQueued(buildingId: number, unitKind: UnitKind): void {
    const { cost, supply } = unitVars(unitKind);
    const queue = this.queueOf(buildingId);
    if (
      this.sim.telemetry.credits < cost ||
      this.sim.telemetry.unitCapUsed + supply > this.sim.telemetry.unitCapMax ||
      queue.length >= MAX_QUEUE
    ) {
      return;
    }
    this.sim.telemetry.credits -= cost;
    this.sim.telemetry.unitCapUsed += supply;
    queue.push({ unitKind, progress: 0 });
    this.sim.buildingQueues.set(buildingId, queue);
  }

  /**
   * Queues up to `count` units in the selected buildings with the shortest queues; ties take turns.
   * Stops early when credits, supply cap, or every selected building's queue limit is reached.
   */
  public queueUnitInSelected(unitKind: UnitKind, count = 1): boolean {
    const buildings = this.sim.selection
      .productionBuildings()
      .filter((b) => buildingCanProduceUnit(b.kind, unitKind));
    if (buildings.length === 0 || count <= 0) return false;

    const { cost, supply } = unitVars(unitKind);
    let creditsLeft = this.sim.telemetry.credits;
    let supplyUsed = this.sim.telemetry.unitCapUsed;
    const supplyMax = this.sim.telemetry.unitCapMax;
    const pendingLengths = new Map<number, number>(
      buildings.map((b) => [b.entityId, this.queueOf(b.entityId).length])
    );

    let queuedAny = false;
    for (let i = 0; i < count; i++) {
      if (creditsLeft < cost || supplyUsed + supply > supplyMax) break;
      const start = this.queueRoundRobin % buildings.length;
      const inTurn = [...buildings.slice(start), ...buildings.slice(0, start)];
      let best = inTurn[0];
      let bestLen = pendingLengths.get(best.entityId) ?? 0;
      for (let j = 1; j < inTurn.length; j++) {
        const len = pendingLengths.get(inTurn[j].entityId) ?? 0;
        if (len < bestLen) {
          best = inTurn[j];
          bestLen = len;
        }
      }
      if (bestLen >= MAX_QUEUE) break;
      this.queueRoundRobin++;
      if (!this.queueUnit(best.entityId, unitKind)) break;
      pendingLengths.set(best.entityId, bestLen + 1);
      creditsLeft -= cost;
      supplyUsed += supply;
      queuedAny = true;
    }
    return queuedAny;
  }

  public cancelQueue(buildingId: number, slot: number): void {
    this.sim.issue({ type: 'cancelQueue', buildingId, slot });
    if (!this.sim.commandSink) this.queueOf(buildingId).splice(slot, 1);
  }

  /** Cancels the last unit in the longest queue of the selected buildings. */
  public cancelQueueInSelected(): boolean {
    let longestId = 0;
    let longest = 0;
    for (const { entityId } of this.sim.selection.productionBuildings()) {
      const { length } = this.queueOf(entityId);
      if (length > longest) {
        longest = length;
        longestId = entityId;
      }
    }
    if (longest === 0) return false;
    this.cancelQueue(longestId, longest - 1);
    return true;
  }

  public setRally(buildingId: number, x: number, z: number): void {
    if (buildingId === 0) return;
    this.sim.buildingRallyPoints.set(buildingId, { x, z });
    this.sim.issue({ type: 'setRally', buildingId, x, z });
  }

  /** Returns for how many buildings. */
  public setRallyForSelected(x: number, z: number): number {
    const buildings = this.sim.selection.productionBuildings();
    for (const { entityId } of buildings) this.setRally(entityId, x, z);
    return buildings.length;
  }

  // --- Support ---

  public callArtillery(x: number, z: number): boolean {
    const cost = this.sim.getArtilleryCost();
    if (!this.canCallSupport(cost, this.sim.getArtilleryCooldownSec(), x, z)) return false;
    return this.sim.issue({ type: 'artilleryCall', x, z });
  }

  public callSmoke(x: number, z: number): boolean {
    const cost = this.sim.getSmokeCost();
    if (!this.canCallSupport(cost, this.sim.getSmokeCooldownSec(), x, z)) return false;
    return this.sim.issue({ type: 'smokeCall', x, z });
  }

  private canCallSupport(cost: number, cooldownSec: number, x: number, z: number): boolean {
    return (
      this.sim.isPlaying &&
      this.sim.telemetry.winnerTeam === null &&
      this.sim.telemetry.credits >= cost &&
      cooldownSec <= 0 &&
      this.sim.getFowStateAt(x, z) !== FowState.Unexplored
    );
  }

  /** Offline only: `NetClient` has its own pings for multiplayer. */
  public mapPing(pingCode: number, x: number, z: number): boolean {
    if (!this.sim.isPlaying) return false;
    return this.sim.pushLocalCommand({
      type: CommandType.MapPing,
      param0: pingCode & 0xff,
      args: [x, z],
    });
  }
}
