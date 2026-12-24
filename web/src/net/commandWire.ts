import { AREA_SCRAP_RADIUS } from '../bridge/abi';
import { enableCode, formationParams, type GameCommand } from '../bridge/gameCommand';
import { NetCommandOpcode, type BinaryWriter } from './netProtocol';

/**
 * Writes the body of a `PlayerCommand` frame: an opcode and the fields, in the order of the table
 * in `crates/rts-proto/src/command.rs`. `wireGolden.test.ts` compares the two.
 */
type Write = (w: BinaryWriter) => void;

export interface WireCommand {
  opcode: NetCommandOpcode;
  write: Write;
}

/** Returns one frame body or, for `engineerAuto`, two. */
export function toWireCommands(c: GameCommand): WireCommand[] {
  const one = (opcode: NetCommandOpcode, write: Write) => [{ opcode, write }];
  switch (c.type) {
    case 'move':
      return one(NetCommandOpcode.Move, (w) => {
        w.writeU32Vec(c.unitIds);
        w.writeF32(c.x);
        w.writeF32(c.z);
      });
    case 'formationMove':
      return one(NetCommandOpcode.FormationMove, (w) => {
        const { facing, spacing } = formationParams(c);
        w.writeU32Vec(c.unitIds);
        w.writeF32(c.x0);
        w.writeF32(c.z0);
        w.writeF32(facing);
        w.writeF32(spacing);
      });
    case 'attackEntity':
      return one(NetCommandOpcode.AttackEntity, (w) => {
        w.writeU32Vec(c.unitIds);
        w.writeU32(c.targetId);
      });
    case 'stop':
      return one(NetCommandOpcode.Stop, (w) => w.writeU32Vec(c.unitIds));
    case 'fortify':
      return one(NetCommandOpcode.Fortify, (w) => {
        w.writeU32Vec(c.unitIds);
        w.writeU8(enableCode(c.enable));
      });
    case 'holdFire':
      return one(NetCommandOpcode.HoldFire, (w) => {
        w.writeU32Vec(c.unitIds);
        w.writeU8(enableCode(c.enable));
      });
    case 'garrison':
      return one(NetCommandOpcode.Garrison, (w) => {
        w.writeU32Vec(c.unitIds);
        w.writeU32(c.buildingId);
      });
    case 'ungarrison':
      return one(NetCommandOpcode.Ungarrison, (w) => w.writeU32(c.buildingId));
    case 'loadTransport':
      return one(NetCommandOpcode.LoadTransport, (w) => {
        w.writeU32Vec(c.unitIds);
        w.writeU32(c.targetId);
      });
    case 'unloadTransport':
      return one(NetCommandOpcode.UnloadTransport, (w) => {
        w.writeU32Vec(c.unitIds);
        w.writeBool(c.at === undefined);
        w.writeF32(c.at?.x ?? 0);
        w.writeF32(c.at?.z ?? 0);
      });
    case 'repairAtBuilding':
      return one(NetCommandOpcode.RepairAtBuilding, (w) => {
        w.writeU32Vec(c.unitIds);
        w.writeU32(c.buildingId);
      });
    case 'ejectDocked':
      return one(NetCommandOpcode.EjectDocked, (w) => w.writeU32(c.buildingId));
    case 'build':
      return one(NetCommandOpcode.BuildOrder, (w) => {
        w.writeU32(c.engineerId);
        w.writeU8(c.kind);
        w.writeF32(c.x);
        w.writeF32(c.z);
      });
    case 'repairOrAssist':
      return one(NetCommandOpcode.RepairOrAssist, (w) => {
        w.writeU32Vec(c.engineerIds);
        w.writeU32(c.buildingId);
      });
    case 'repairUnit':
      return one(NetCommandOpcode.RepairUnit, (w) => {
        w.writeU32Vec(c.engineerIds);
        w.writeU32(c.unitId);
      });
    case 'collectScrap':
      return one(NetCommandOpcode.CollectScrap, (w) => {
        w.writeU32Vec(c.engineerIds);
        w.writeU32(c.scrapId);
        w.writeF32(c.x);
        w.writeF32(c.z);
      });
    case 'engineerAuto':
      return [
        {
          opcode: NetCommandOpcode.ToggleAutoRepair,
          write: (w) => {
            w.writeU32Vec(c.engineerIds);
            w.writeBool(c.repair);
          },
        },
        {
          opcode: NetCommandOpcode.ToggleAreaCollect,
          write: (w) => {
            w.writeU32Vec(c.engineerIds);
            w.writeBool(c.scrap);
            w.writeF32(c.centerX);
            w.writeF32(c.centerZ);
            w.writeF32(AREA_SCRAP_RADIUS);
          },
        },
      ];
    case 'queueUnit':
      return one(NetCommandOpcode.QueueUnit, (w) => {
        w.writeU32(c.buildingId);
        w.writeU8(c.kind);
        w.writeU8(1); // count
      });
    case 'cancelQueue':
      return one(NetCommandOpcode.CancelQueue, (w) => {
        w.writeU32(c.buildingId);
        w.writeU8(c.slot);
      });
    case 'setRally':
      return one(NetCommandOpcode.SetRally, (w) => {
        w.writeU32(c.buildingId);
        w.writeF32(c.x);
        w.writeF32(c.z);
        w.writeU32(0); // target entity, not used
      });
    case 'artilleryCall':
      return one(NetCommandOpcode.ArtilleryCall, (w) => {
        w.writeF32(c.x);
        w.writeF32(c.z);
      });
    case 'smokeCall':
      return one(NetCommandOpcode.SmokeCall, (w) => {
        w.writeF32(c.x);
        w.writeF32(c.z);
      });
  }
}
