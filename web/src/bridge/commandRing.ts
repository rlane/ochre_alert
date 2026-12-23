import {
  COMMAND_RING_CAPACITY,
  COMMAND_STRIDE_WORDS,
  CommandFlags,
  CommandRingHeaderWord,
  CommandWord,
  packCommandSender,
  type CommandType,
  type SnapshotViews,
} from './abi';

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
