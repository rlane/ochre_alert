import {
  AREA_SCRAP_RADIUS,
  BuildingKind,
  CommandFlags,
  CommandType,
  FowState,
  UNIT_COSTS,
  UnitFlags,
  UnitKind,
  UnitWord,
} from './abi';
import { buildingCanProduceUnit, type ProductionQueueItem } from './production';
import type { SimBridge } from './simBridge';

/** Where commands go in a multiplayer match. */
export interface ExternalCommandSink {
  sendMove(unitIds: number[], x: number, z: number, shiftQueue: boolean): void;
  sendFormationMove(unitIds: number[], x0: number, z0: number, x1: number, z1: number, shiftQueue: boolean): void;
  sendAttackEntity(unitIds: number[], targetEntityId: number, shiftQueue: boolean): void;
  sendStop(unitIds: number[]): void;
  sendFortify(unitIds: number[], mode: number): void;
  sendGarrison(unitIds: number[], buildingId: number, shiftQueue: boolean): void;
  sendUngarrison(buildingId: number): void;
  sendBuildOrder(engineerId: number, kind: BuildingKind, x: number, z: number, shiftQueue: boolean): void;
  sendRepairOrAssist(engineerIds: number[], buildingId: number, shiftQueue: boolean): void;
  sendCollectScrap(engineerIds: number[], scrapId: number, x: number, z: number, shiftQueue: boolean): void;
  sendEngineerAutoMode(engineerIds: number[], autoRepair: boolean, autoReclaim: boolean, cx: number, cz: number): void;
  sendQueueUnit(buildingId: number, unitKind: UnitKind): void;
  sendCancelQueue(buildingId: number, slot: number): void;
  sendSetRally(buildingId: number, x: number, z: number): void;
  sendHoldFire(unitIds: number[], mode: number): void;
  sendRepairUnit(engineerIds: number[], targetUnitId: number, shiftQueue: boolean): void;
  sendRepairAtBuilding(unitIds: number[], buildingId: number, shiftQueue: boolean): void;
  sendEjectDocked(buildingId: number): void;
  sendArtilleryCall(x: number, z: number): void;
  sendSmokeCall(x: number, z: number): void;
}

/** A shorter line, in tiles, is a plain move. */
const MIN_FORMATION_LINE = 1.5;
const MAX_QUEUE = 8;

function queueFlag(shiftQueue: boolean): CommandFlags {
  return shiftQueue ? CommandFlags.ShiftQueue : CommandFlags.None;
}

/**
 * What the player can order. Commands go to the server in a multiplayer match, and to the local
 * simulation otherwise. Those for units go to the selected ones that can carry them out.
 */
export class Commands {
  private queueRoundRobin = 0;

  constructor(private readonly sim: SimBridge) {}

  private get server(): ExternalCommandSink | null {
    return this.sim.commandSink;
  }

  // --- Units ---

  public move(x: number, z: number, shiftQueue = false): void {
    const { selection, orders } = this.sim;
    if (selection.count === 0) return;
    const unitIds = selection.unitIds();
    orders.add(unitIds, x, z, shiftQueue, 'move');
    if (this.server) {
      this.server.sendMove(unitIds, x, z, shiftQueue);
      return;
    }
    this.sim.pushLocalCommand({
      type: CommandType.Move,
      flags: queueFlag(shiftQueue),
      args: [x, z, 0, 2.4],
    });
  }

  /** Lines the units up from `(x0, z0)`, facing along the line. */
  public formationLine(x0: number, z0: number, x1: number, z1: number, shiftQueue = false): void {
    const { selection, orders } = this.sim;
    if (selection.count === 0) return;
    const dx = x1 - x0;
    const dz = z1 - z0;
    const length = Math.hypot(dx, dz);
    if (length < MIN_FORMATION_LINE) {
      this.move(x0, z0, shiftQueue);
      return;
    }
    const unitIds = selection.unitIds();
    const slots = this.sim.formationPreview.latest;
    unitIds.forEach((id, i) => {
      const hasSlot = slots !== null && slots.length >= unitIds.length * 2;
      const x = hasSlot ? slots[i * 2] : x0;
      const z = hasSlot ? slots[i * 2 + 1] : z0;
      orders.add([id], x, z, shiftQueue, 'formation');
    });
    if (this.server) {
      this.server.sendFormationMove(unitIds, x0, z0, x1, z1, shiftQueue);
      return;
    }
    // A negative spacing means the length of the line: see
    // `rts-sim::drag_line_to_formation_params`.
    this.sim.pushLocalCommand({
      type: CommandType.Move,
      flags: CommandFlags.Formation | queueFlag(shiftQueue),
      args: [x0, z0, Math.atan2(dz, dx), -Math.max(0.1, length)],
    });
  }

  /** `(x, z)` is where the target is now. */
  public attackEntity(targetId: number, x: number, z: number, shiftQueue = false): void {
    const { selection, orders } = this.sim;
    if (selection.count === 0) return;
    const unitIds = selection.unitIds();
    orders.add(unitIds, x, z, shiftQueue, 'attack');
    if (this.server) {
      this.server.sendAttackEntity(unitIds, targetId, shiftQueue);
      return;
    }
    this.sim.pushLocalCommand({
      type: CommandType.AttackEntity,
      flags: queueFlag(shiftQueue),
      targetId,
      args: [x, z],
    });
  }

  public stop(): void {
    const { selection, orders } = this.sim;
    if (selection.count === 0) return;
    const unitIds = selection.unitIds();
    orders.drop(unitIds);
    if (this.server) {
      this.server.sendStop(unitIds);
      return;
    }
    this.sim.pushLocalCommand({ type: CommandType.Stop });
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
    if (this.server) {
      this.server.sendRepairAtBuilding(unitIds, buildingId, shiftQueue);
      return true;
    }
    return this.sim.pushLocalCommand({
      type: CommandType.RepairAtBuilding,
      flags: queueFlag(shiftQueue),
      targetId: buildingId,
      args: [tx, tz],
    });
  }

  // --- Infantry ---

  public fortify(enable: boolean): void {
    const infantry = this.sim.selection.unitIdsOfKind(UnitKind.Infantry);
    if (infantry.length === 0) return;
    const mode = enable ? 1 : 2;
    if (enable) this.sim.orders.drop(infantry);
    if (this.server) {
      this.server.sendFortify(infantry, mode);
      return;
    }
    this.sim.pushLocalCommand({ type: CommandType.ToggleFortify, param0: mode });
  }

  public holdFire(mode: 'toggle' | 'on' | 'off' = 'toggle'): void {
    const { selection } = this.sim;
    const infantry = selection.unitIdsOfKind(UnitKind.Infantry);
    const building = this.sim.findBuildingById(selection.buildingId);
    const isCivilian =
      building?.kind === BuildingKind.CivilianSmall || building?.kind === BuildingKind.CivilianLarge;
    if (infantry.length === 0 && !isCivilian) return;

    const { all } = selection.countMode(UnitKind.Infantry, UnitFlags.HoldFire);
    const enable = mode === 'on' || (mode === 'toggle' && !all);
    this.showMode(UnitKind.Infantry, UnitFlags.HoldFire, enable);

    const modeCode = mode === 'on' ? 1 : mode === 'off' ? 2 : 0;
    if (this.server) {
      this.server.sendHoldFire(infantry, modeCode);
      return;
    }
    this.sim.pushLocalCommand({ type: CommandType.HoldFire, param0: modeCode });
  }

  public garrison(buildingId: number, x: number, z: number, shiftQueue = false): boolean {
    const infantry = this.sim.selection.unitIdsOfKind(UnitKind.Infantry);
    if (infantry.length === 0) return false;
    this.sim.orders.add(infantry, x, z, shiftQueue, 'garrison');
    if (this.server) {
      this.server.sendGarrison(infantry, buildingId, shiftQueue);
      return true;
    }
    return this.sim.pushLocalCommand({
      type: CommandType.Garrison,
      flags: queueFlag(shiftQueue),
      targetId: buildingId,
      args: [x, z],
    });
  }

  // --- Engineers ---

  /** Orders the first selected engineer to build. `(x, z)` is the center of the site. */
  public build(kind: BuildingKind, x: number, z: number, shiftQueue = false): boolean {
    const [engineer] = this.sim.selection.unitIdsOfKind(UnitKind.Engineer);
    if (engineer === undefined) return false;
    this.sim.orders.add([engineer], x, z, shiftQueue, 'build');
    if (this.server) {
      this.server.sendBuildOrder(engineer, kind, x, z, shiftQueue);
      return true;
    }
    return this.sim.pushLocalCommand({
      type: CommandType.BuildStructure,
      flags: queueFlag(shiftQueue),
      targetId: engineer,
      param0: kind,
      args: [x, z],
    });
  }

  /** Repairs a building, or helps to construct it. */
  public repairOrAssist(buildingId: number, x: number, z: number, shiftQueue = false): boolean {
    const engineers = this.sim.selection.unitIdsOfKind(UnitKind.Engineer);
    if (engineers.length === 0) return false;
    this.sim.orders.add(engineers, x, z, shiftQueue, 'repair');
    if (this.server) {
      this.server.sendRepairOrAssist(engineers, buildingId, shiftQueue);
      return true;
    }
    return this.sim.pushLocalCommand({
      type: CommandType.RepairOrAssist,
      flags: queueFlag(shiftQueue),
      targetId: buildingId,
      args: [x, z],
    });
  }

  public repairUnit(unitId: number, x: number, z: number, shiftQueue = false): boolean {
    const engineers = this.sim.selection.unitIdsOfKind(UnitKind.Engineer);
    if (engineers.length === 0 || unitId <= 0) return false;
    this.sim.orders.add(engineers, x, z, shiftQueue, 'repair');
    if (this.server) {
      this.server.sendRepairUnit(engineers, unitId, shiftQueue);
      return true;
    }
    return this.sim.pushLocalCommand({
      type: CommandType.RepairUnit,
      flags: queueFlag(shiftQueue),
      targetId: unitId,
      args: [x, z],
    });
  }

  public collectScrap(scrapId: number, x: number, z: number, shiftQueue = false): boolean {
    const engineers = this.sim.selection.unitIdsOfKind(UnitKind.Engineer);
    if (engineers.length === 0) return false;
    this.sim.orders.add(engineers, x, z, shiftQueue, 'scrap');
    if (this.server) {
      this.server.sendCollectScrap(engineers, scrapId, x, z, shiftQueue);
      return true;
    }
    return this.sim.pushLocalCommand({
      type: CommandType.CollectScrap,
      flags: queueFlag(shiftQueue),
      targetId: scrapId,
      args: [x, z, 24],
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
    const centerX = mean(UnitWord.PosX);
    const centerZ = mean(UnitWord.PosZ);

    if (this.server) {
      const engineers = selection.unitIdsOfKind(UnitKind.Engineer);
      this.server.sendEngineerAutoMode(engineers, nextRepair, nextScrap, centerX, centerZ);
      return;
    }
    this.sim.pushLocalCommand({
      type: CommandType.SetEngineerAuto,
      param0: (nextRepair ? 1 : 0) | (nextScrap ? 2 : 0),
      args: [centerX, centerZ, AREA_SCRAP_RADIUS],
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
    if (this.server) {
      this.server.sendUngarrison(buildingId);
      return;
    }
    this.sim.pushLocalCommand({ type: CommandType.Ungarrison, targetId: buildingId });
  }

  public ejectDocked(buildingId: number): void {
    if (this.server) {
      this.server.sendEjectDocked(buildingId);
      return;
    }
    this.sim.pushLocalCommand({ type: CommandType.EjectDocked, targetId: buildingId });
  }

  private queueOf(buildingId: number): ProductionQueueItem[] {
    return this.sim.buildingQueues.get(buildingId) ?? [];
  }

  public queueUnit(buildingId: number, unitKind: UnitKind): boolean {
    if (buildingId === 0) return false;
    if (this.server) {
      this.server.sendQueueUnit(buildingId, unitKind);
      return true;
    }
    // Shows the unit in the queue at once, if the player can afford it.
    const cost = UNIT_COSTS[unitKind];
    if (this.sim.telemetry.credits >= cost) {
      this.sim.telemetry.credits -= cost;
      const queue = this.queueOf(buildingId);
      if (queue.length < MAX_QUEUE) {
        queue.push({ unitKind, progress: 0 });
        this.sim.buildingQueues.set(buildingId, queue);
      }
    }
    return this.sim.pushLocalCommand({
      type: CommandType.QueueUnit,
      targetId: buildingId,
      param0: unitKind,
    });
  }

  /** Queues a unit in the selected building with the shortest queue; ties take turns. */
  public queueUnitInSelected(unitKind: UnitKind): boolean {
    const buildings = this.sim.selection
      .productionBuildings()
      .filter((b) => buildingCanProduceUnit(b.kind, unitKind));
    if (buildings.length === 0) return false;
    const start = this.queueRoundRobin++ % buildings.length;
    const inTurn = [...buildings.slice(start), ...buildings.slice(0, start)];
    const best = inTurn.reduce((a, b) =>
      this.queueOf(b.entityId).length < this.queueOf(a.entityId).length ? b : a
    );
    return this.queueUnit(best.entityId, unitKind);
  }

  public cancelQueue(buildingId: number, slot: number): void {
    if (this.server) {
      this.server.sendCancelQueue(buildingId, slot);
      return;
    }
    this.sim.pushLocalCommand({
      type: CommandType.CancelQueue,
      targetId: buildingId,
      param0: slot,
    });
    if (slot >= 0) this.queueOf(buildingId).splice(slot, 1);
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
    if (this.server) {
      this.server.sendSetRally(buildingId, x, z);
      return;
    }
    this.sim.pushLocalCommand({
      type: CommandType.SetRally,
      targetId: buildingId,
      args: [x, z],
    });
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
    if (this.server) {
      this.server.sendArtilleryCall(x, z);
      return true;
    }
    return this.sim.pushLocalCommand({ type: CommandType.ArtilleryCall, args: [x, z] });
  }

  public callSmoke(x: number, z: number): boolean {
    const cost = this.sim.getSmokeCost();
    if (!this.canCallSupport(cost, this.sim.getSmokeCooldownSec(), x, z)) return false;
    if (this.server) {
      this.server.sendSmokeCall(x, z);
      return true;
    }
    return this.sim.pushLocalCommand({ type: CommandType.SmokeCall, args: [x, z] });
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
    if (!this.sim.isPlaying || this.server) return false;
    return this.sim.pushLocalCommand({
      type: CommandType.MapPing,
      param0: pingCode & 0xff,
      args: [x, z],
    });
  }
}
