import { expect, test } from 'vitest';
import {
  HeaderWord,
  SMOKE_CLOUD_STRIDE_WORDS,
  SmokeCloudWord,
  TerrainKind,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
} from '../bridge/abi';
import { SimBridge } from '../bridge/simBridge';
import { collectSelectionEffects, formatSelectionEffectText } from './selectionEffects';

interface UnitSpec {
  id: number;
  kind: UnitKind;
  x?: number;
  y?: number;
  z?: number;
  flags?: number;
  aux?: number;
}

function makeSim(
  units: UnitSpec[],
  opts: {
    terrain?: Array<{ x: number; z: number; kind: TerrainKind }>;
    smoke?: Array<{ x: number; z: number; radius: number; rem?: number }>;
  } = {}
): SimBridge {
  const sim = new SimBridge();
  const mapW = 32;
  const mapH = 32;
  const { headerU32, unitsU32, unitsF32, terrainTypes, smokeClouds } = sim.views;
  headerU32[HeaderWord.MapWidth] = mapW;
  headerU32[HeaderWord.MapHeight] = mapH;
  headerU32[HeaderWord.UnitCount] = units.length;
  terrainTypes.fill(TerrainKind.Open, 0, mapW * mapH);
  for (const t of opts.terrain ?? []) {
    terrainTypes[t.z * mapW + t.x] = t.kind;
  }

  const clouds = opts.smoke ?? [];
  sim.telemetry.smokeCloudCount = clouds.length;
  clouds.forEach((c, i) => {
    const b = i * SMOKE_CLOUD_STRIDE_WORDS;
    smokeClouds[b + SmokeCloudWord.PosX] = c.x;
    smokeClouds[b + SmokeCloudWord.PosZ] = c.z;
    smokeClouds[b + SmokeCloudWord.Radius] = c.radius;
    smokeClouds[b + SmokeCloudWord.RemainingSec] = c.rem ?? 10;
  });

  units.forEach((u, i) => {
    const b = i * UNIT_STRIDE_WORDS;
    unitsF32[b + UnitWord.PosX] = u.x ?? 10;
    unitsF32[b + UnitWord.PosY] = u.y ?? 1.0;
    unitsF32[b + UnitWord.PosZ] = u.z ?? 10;
    unitsU32[b + UnitWord.EntityId] = u.id;
    unitsU32[b + UnitWord.MetaPacked] = u.kind | ((u.aux ?? 0) << 24);
    unitsU32[b + UnitWord.Flags] = UnitFlags.Alive | (u.flags ?? 0);
  });
  sim.selection.selectUnits(units.map((u) => u.id));
  return sim;
}

test('single unit effects omit count prefix and show exact details', () => {
  const sim = makeSim(
    [
      {
        id: 1,
        kind: UnitKind.Infantry,
        x: 5,
        y: 3.0,
        z: 5,
        flags: UnitFlags.Fortified | UnitFlags.Suppressed | UnitFlags.Revealed | UnitFlags.HoldFire,
      },
    ],
    {
      terrain: [{ x: 5, z: 5, kind: TerrainKind.Forest }],
      smoke: [{ x: 5, z: 5, radius: 6 }],
    }
  );
  const lines = collectSelectionEffects(sim).map((l) => formatSelectionEffectText(l, 1));
  expect(lines).toEqual([
    'Fortified: 66% damage reduction, -28% spread, -50% suppression',
    'Forest Cover: 40% damage reduction, stealthed, -15% move speed',
    'In Smoke: concealed, vision reduced to 3.5 tiles',
    'High Ground: +10% weapon range, +4 vision',
    'Suppressed: +30% spread, -20% move speed',
    'Revealed: stealth broken (firing or enemy nearby)',
    'Hold Fire: ambush mode (no auto-fire)',
  ]);
});

test('multiple units show per-effect counts and cover fields, roads, fortifying, LOF, rockets', () => {
  const sim = makeSim(
    [
      {
        id: 1,
        kind: UnitKind.Infantry,
        x: 4,
        y: 1.0,
        z: 4,
        flags: UnitFlags.Fortified | UnitFlags.Fortifying, // unfortifying
      },
      {
        id: 2,
        kind: UnitKind.Infantry,
        x: 6,
        y: 1.0,
        z: 6,
        flags: UnitFlags.Fortifying | UnitFlags.LofBlocked, // fortifying
      },
      {
        id: 3,
        kind: UnitKind.Tank,
        x: 8,
        y: 2.0,
        z: 8,
        flags: UnitFlags.Suppressed,
      },
      {
        id: 4,
        kind: UnitKind.Tank,
        x: 9,
        y: 4.0,
        z: 8,
        flags: 0,
      },
      {
        id: 5,
        kind: UnitKind.Engineer,
        x: 10,
        y: 1.0,
        z: 10,
        flags: 0,
      },
      {
        id: 6,
        kind: UnitKind.Helicopter,
        x: 12,
        y: 5.0, // helicopters do not get high-ground bonus
        z: 12,
        aux: 0, // 0 rockets
      },
    ],
    {
      terrain: [
        { x: 6, z: 6, kind: TerrainKind.Crops },
        { x: 8, z: 8, kind: TerrainKind.Road },
        { x: 9, z: 8, kind: TerrainKind.Bridge },
        { x: 10, z: 10, kind: TerrainKind.Forest },
      ],
    }
  );
  const lines = collectSelectionEffects(sim).map((l) => formatSelectionEffectText(l, 6));
  expect(lines).toEqual([
    '1x Fortified: 66% damage reduction, -28% spread, -50% suppression',
    '1x Fortifying: digging in sandbags (immobile, cannot fire)',
    '1x Unfortifying: packing up sandbags (immobile, cannot fire)',
    '1x Fields Cover: 20% damage reduction, light stealth',
    '2x High Ground: +5–15% weapon range, +2–6 vision',
    '2x On Road: +28% move speed',
    '1x In Forest: -15% move speed',
    '1x Suppressed: +30% spread, +25% reload time',
    '1x Line of Fire Blocked: allies in firing lane',
    '1x Out of Rockets: return to Helipad to rearm',
  ]);
});

test('selection.filterByKind selects only one unit type or excludes it with shift', () => {
  const sim = makeSim([
    { id: 1, kind: UnitKind.Infantry },
    { id: 2, kind: UnitKind.Infantry },
    { id: 3, kind: UnitKind.Tank },
    { id: 4, kind: UnitKind.Engineer },
  ]);
  // Shift-click Engineer -> removes Engineer, keeps Infantry + Tank
  sim.selection.filterByKind(UnitKind.Engineer, true);
  expect(sim.selection.unitIds()).toEqual([1, 2, 3]);

  // Click Infantry -> selects only Infantry
  sim.selection.filterByKind(UnitKind.Infantry, false);
  expect(sim.selection.unitIds()).toEqual([1, 2]);

  // Shift-click Infantry (last remaining type) -> clears selection
  sim.selection.filterByKind(UnitKind.Infantry, true);
  expect(sim.selection.count).toBe(0);
});
