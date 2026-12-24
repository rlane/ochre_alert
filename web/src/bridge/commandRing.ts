import {
  AREA_SCRAP_RADIUS,
  COMMAND_RING_CAPACITY,
  COMMAND_STRIDE_WORDS,
  CommandFlags,
  CommandRingHeaderWord,
  CommandType,
  CommandWord,
  packCommandSender,
  type SnapshotViews,
} from './abi';
import { enableCode, formationParams, type GameCommand } from './gameCommand';

/** A command record for the local simulation. What the fields mean depends on the type. */
export interface RingCommand {
  type: CommandType;
  /** `CommandFlags` */
  flags?: number;
  targetId?: number;
  param0?: number;
  /** Up to four numbers. */
  args?: readonly number[];
}

/** Queues a command for the local simulation. Returns `false` if the queue is full. */
export function pushRingCommand(
  views: SnapshotViews,
  playerId: number,
  teamId: number,
  { type, flags = CommandFlags.None, targetId = 0, param0 = 0, args = [] }: RingCommand
): boolean {
  const header = views.cmdHeader;
  const load = (word: CommandRingHeaderWord) =>
    views.isShared ? Atomics.load(header, word) : header[word];
  const capacity = header[CommandRingHeaderWord.Capacity] || COMMAND_RING_CAPACITY;
  const writeIdx = load(CommandRingHeaderWord.WriteIdx);
  const readIdx = load(CommandRingHeaderWord.ReadIdx);
  if ((writeIdx - readIdx) >>> 0 >= capacity - 1) return false;

  const slot = (writeIdx & (capacity - 1)) * COMMAND_STRIDE_WORDS;
  const u32 = views.cmdRingU32;
  const f32 = views.cmdRingF32;
  u32[slot + CommandWord.CmdType] = type;
  u32[slot + CommandWord.SenderFlags] = packCommandSender(playerId, teamId, flags);
  u32[slot + CommandWord.TargetEntityId] = targetId;
  u32[slot + CommandWord.Param0] = param0;
  for (let i = 0; i < 4; i++) f32[slot + CommandWord.Arg0 + i] = args[i] ?? 0;

  // The simulation may read the record as soon as the index moves past it.
  const nextWrite = (writeIdx + 1) >>> 0;
  if (views.isShared) {
    Atomics.store(header, CommandRingHeaderWord.WriteIdx, nextWrite);
  } else {
    header[CommandRingHeaderWord.WriteIdx] = nextWrite;
  }
  return true;
}

/**
 * What to push for a command. The simulation adds its selected units: see
 * `World::to_player_command` in `crates/rts-sim/src/sim/commands/ring.rs`.
 */
export function toRingCommand(c: GameCommand): RingCommand {
  const flags = 'shiftQueue' in c && c.shiftQueue ? CommandFlags.ShiftQueue : CommandFlags.None;
  switch (c.type) {
    case 'move':
      return { type: CommandType.Move, flags, args: [c.x, c.z, 0, 2.4] };
    case 'formationMove': {
      const { facing, spacing } = formationParams(c);
      return {
        type: CommandType.Move,
        flags: flags | CommandFlags.Formation,
        args: [c.x0, c.z0, facing, spacing],
      };
    }
    case 'attackEntity':
      return { type: CommandType.AttackEntity, flags, targetId: c.targetId };
    case 'stop':
      return { type: CommandType.Stop };
    case 'fortify':
      return { type: CommandType.ToggleFortify, param0: enableCode(c.enable) };
    case 'holdFire':
      return { type: CommandType.HoldFire, param0: enableCode(c.enable) };
    case 'garrison':
      return { type: CommandType.Garrison, flags, targetId: c.buildingId };
    case 'ungarrison':
      return { type: CommandType.Ungarrison, targetId: c.buildingId };
    case 'loadTransport':
      return { type: CommandType.LoadTransport, flags, targetId: c.targetId };
    case 'unloadTransport':
      return {
        type: CommandType.UnloadTransport,
        flags,
        param0: c.at ? 0 : 1,
        args: c.at ? [c.at.x, c.at.z] : [],
      };
    case 'repairAtBuilding':
      return { type: CommandType.RepairAtBuilding, flags, targetId: c.buildingId };
    case 'ejectDocked':
      return { type: CommandType.EjectDocked, targetId: c.buildingId };
    case 'build':
      return {
        type: CommandType.BuildStructure,
        flags,
        targetId: c.engineerId,
        param0: c.kind,
        args: [c.x, c.z],
      };
    case 'repairOrAssist':
      return { type: CommandType.RepairOrAssist, flags, targetId: c.buildingId };
    case 'repairUnit':
      return { type: CommandType.RepairUnit, flags, targetId: c.unitId };
    case 'collectScrap':
      return {
        type: CommandType.CollectScrap,
        flags,
        targetId: c.scrapId,
        args: [c.x, c.z, 24],
      };
    case 'engineerAuto':
      return {
        type: CommandType.SetEngineerAuto,
        param0: (c.repair ? 1 : 0) | (c.scrap ? 2 : 0),
        args: [c.centerX, c.centerZ, AREA_SCRAP_RADIUS],
      };
    case 'queueUnit':
      return { type: CommandType.QueueUnit, targetId: c.buildingId, param0: c.kind };
    case 'cancelQueue':
      return { type: CommandType.CancelQueue, targetId: c.buildingId, param0: c.slot };
    case 'setRally':
      return { type: CommandType.SetRally, targetId: c.buildingId, args: [c.x, c.z] };
    case 'artilleryCall':
      return { type: CommandType.ArtilleryCall, args: [c.x, c.z] };
    case 'smokeCall':
      return { type: CommandType.SmokeCall, args: [c.x, c.z] };
  }
}
