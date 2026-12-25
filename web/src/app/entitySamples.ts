import {
  BUILDING_STRIDE_WORDS,
  BuildingWord,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
  UNIT_SIZE_SCALE,
} from '../bridge/abi';
import { heliPassengers, heliRockets } from '../bridge/records';
import type { SimBridge } from '../bridge/simBridge';
import type { Game } from './game';

export interface VisibleEntitySample {
  units: Array<{
    entityId: number;
    kind: number;
    team: number;
    owner: number;
    x: number;
    y: number;
    z: number;
    sx: number;
    sy: number;
    flags: number;
    rockets: number;
    passengers: number;
    hpRatio: number;
  }>;
  buildings: Array<{
    entityId: number;
    kind: number;
    team: number;
    owner: number;
    x: number;
    y: number;
    z: number;
    sx: number;
    sy: number;
    hpRatio: number;
    buildProgress: number;
    garrison: number;
    flags: number;
  }>;
}

export function getOwnedUnits(sim: SimBridge) {
  const out: Array<{
    entityId: number;
    kind: number;
    team: number;
    owner: number;
    x: number;
    z: number;
    flags: number;
  }> = [];
  const count = sim.getUnitCount();
  const f32 = sim.views.unitsF32;
  const u32 = sim.views.unitsU32;
  for (let i = 0; i < count; i++) {
    const base = i * UNIT_STRIDE_WORDS;
    const flags = u32[base + UnitWord.Flags];
    if ((flags & UnitFlags.Alive) === 0) continue;
    const meta = u32[base + UnitWord.MetaPacked];
    const owner = (meta >>> 16) & 0xff;
    if (owner === sim.localPlayerId) {
      out.push({
        entityId: u32[base + UnitWord.EntityId],
        kind: meta & 0xff,
        team: (meta >>> 8) & 0xff,
        owner,
        x: f32[base + UnitWord.PosX],
        z: f32[base + UnitWord.PosZ],
        flags,
      });
    }
  }
  return out;
}

export function getOwnedBuildings(sim: SimBridge) {
  const out: Array<{
    entityId: number;
    kind: number;
    team: number;
    owner: number;
    x: number;
    z: number;
    buildProgress: number;
    flags: number;
  }> = [];
  const count = sim.getBuildingCount();
  const f32 = sim.views.buildingsF32;
  const u32 = sim.views.buildingsU32;
  for (let i = 0; i < count; i++) {
    const b = i * BUILDING_STRIDE_WORDS;
    const meta = u32[b + BuildingWord.MetaPacked];
    const owner = (meta >>> 16) & 0xff;
    if (owner === sim.localPlayerId) {
      out.push({
        entityId: u32[b + BuildingWord.EntityId],
        kind: meta & 0xff,
        team: (meta >>> 8) & 0xff,
        owner,
        x: f32[b + BuildingWord.PosX],
        z: f32[b + BuildingWord.PosZ],
        buildProgress: f32[b + BuildingWord.BuildProgress],
        flags: u32[b + BuildingWord.FlagsSize] & 0xffff,
      });
    }
  }
  return out;
}

/** The entities on the screen, at most `limit` of each sort, and where they are drawn. */
export function getVisibleEntitiesSample(game: Game, limit = 64): VisibleEntitySample {
  const { sim, sceneRenderer } = game;
  const screenScratch = { x: 0, y: 0 };
  const units: VisibleEntitySample['units'] = [];
  const buildings: VisibleEntitySample['buildings'] = [];
  const rect = game.dom.canvas.getBoundingClientRect();

  const uCount = sim.getUnitCount();
  const uf32 = sim.views.unitsF32;
  const uu32 = sim.views.unitsU32;
  const extrapDt = sim.interpolationDeltaSec;
  for (let i = 0; i < uCount && units.length < limit; i++) {
    const base = i * UNIT_STRIDE_WORDS;
    const flags = uu32[base + UnitWord.Flags];
    if (
      (flags & UnitFlags.Alive) === 0 ||
      (flags & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0
    ) {
      continue;
    }
    const meta = uu32[base + UnitWord.MetaPacked];
    const kind = (meta & 0xff) as UnitKind;
    const x = uf32[base + UnitWord.PosX] + uf32[base + UnitWord.VelX] * extrapDt;
    const y = uf32[base + UnitWord.PosY];
    const z = uf32[base + UnitWord.PosZ] + uf32[base + UnitWord.VelZ] * extrapDt;
    const centerY =
      y +
      (kind === UnitKind.Tank ? 0.78 : kind === UnitKind.Helicopter ? 0.55 : 0.52) * UNIT_SIZE_SCALE;
    sceneRenderer.isoCamera.worldToScreen(x, centerY, z, rect, screenScratch);
    if (
      screenScratch.x >= rect.left &&
      screenScratch.x <= rect.right &&
      screenScratch.y >= rect.top &&
      screenScratch.y <= rect.bottom
    ) {
      units.push({
        entityId: uu32[base + UnitWord.EntityId],
        kind,
        team: (meta >>> 8) & 0xff,
        owner: (meta >>> 16) & 0xff,
        x,
        y,
        z,
        sx: screenScratch.x,
        sy: screenScratch.y,
        flags,
        rockets: heliRockets(meta >>> 24),
        passengers: heliPassengers(meta >>> 24),
        hpRatio: uf32[base + UnitWord.HpRatio],
      });
    }
  }

  const bCount = sim.getBuildingCount();
  const bf32 = sim.views.buildingsF32;
  const bu32 = sim.views.buildingsU32;
  for (let i = 0; i < bCount && buildings.length < limit; i++) {
    const b = i * BUILDING_STRIDE_WORDS;
    const x = bf32[b + BuildingWord.PosX];
    const y = bf32[b + BuildingWord.PosY];
    const z = bf32[b + BuildingWord.PosZ];
    sceneRenderer.isoCamera.worldToScreen(x, y + 1.2, z, rect, screenScratch);
    if (
      screenScratch.x >= rect.left &&
      screenScratch.x <= rect.right &&
      screenScratch.y >= rect.top &&
      screenScratch.y <= rect.bottom
    ) {
      const meta = bu32[b + BuildingWord.MetaPacked];
      buildings.push({
        entityId: bu32[b + BuildingWord.EntityId],
        kind: meta & 0xff,
        team: (meta >>> 8) & 0xff,
        owner: (meta >>> 16) & 0xff,
        x,
        y,
        z,
        sx: screenScratch.x,
        sy: screenScratch.y,
        hpRatio: bf32[b + BuildingWord.HpRatio],
        buildProgress: bf32[b + BuildingWord.BuildProgress],
        garrison: (meta >>> 24) & 0xff,
        flags: bu32[b + BuildingWord.FlagsSize] & 0xffff,
      });
    }
  }

  return { units, buildings };
}
