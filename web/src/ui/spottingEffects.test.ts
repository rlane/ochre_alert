import { expect, test } from 'vitest';
import {
  HeaderWord,
  SMOKE_CLOUD_STRIDE_WORDS,
  SmokeCloudWord,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
} from '../bridge/abi';
import { SimBridge } from '../bridge/simBridge';
import type { SelectedSpottingInfo } from '../bridge/spottingInfo';
import { formatSelectionEffectText } from './selectionEffects';
import { collectSpottingEffects } from './spottingEffects';

interface UnitSpec {
  id: number;
  kind: UnitKind;
  x?: number;
  y?: number;
  z?: number;
  flags?: number;
}

function makeSim(
  units: UnitSpec[],
  smoke: Array<{ x: number; z: number; radius: number }> = []
): SimBridge {
  const sim = new SimBridge();
  const { headerU32, unitsU32, unitsF32, smokeClouds } = sim.views;
  headerU32[HeaderWord.MapWidth] = 64;
  headerU32[HeaderWord.MapHeight] = 64;
  headerU32[HeaderWord.UnitCount] = units.length;
  sim.telemetry.smokeCloudCount = smoke.length;
  smoke.forEach((c, i) => {
    const b = i * SMOKE_CLOUD_STRIDE_WORDS;
    smokeClouds[b + SmokeCloudWord.PosX] = c.x;
    smokeClouds[b + SmokeCloudWord.PosZ] = c.z;
    smokeClouds[b + SmokeCloudWord.Radius] = c.radius;
    smokeClouds[b + SmokeCloudWord.RemainingSec] = 10;
  });
  units.forEach((u, i) => {
    const b = i * UNIT_STRIDE_WORDS;
    unitsF32[b + UnitWord.PosX] = u.x ?? 10;
    unitsF32[b + UnitWord.PosY] = u.y ?? 1.0;
    unitsF32[b + UnitWord.PosZ] = u.z ?? 10;
    unitsU32[b + UnitWord.EntityId] = u.id;
    unitsU32[b + UnitWord.MetaPacked] = u.kind;
    unitsU32[b + UnitWord.Flags] = UnitFlags.Alive | (u.flags ?? 0);
  });
  sim.selection.selectUnits(units.map((u) => u.id));
  return sim;
}

test('single bracketed triangulated shooter and saturated spotter', () => {
  const sim = makeSim([
    { id: 1, kind: UnitKind.Tank },
    { id: 2, kind: UnitKind.Infantry, flags: UnitFlags.Fortified },
  ]);
  const info: SelectedSpottingInfo = {
    tick: 0,
    shooters: [
      {
        unit_id: 1,
        kind: UnitKind.Tank,
        x: 10,
        z: 10,
        target_id: 99,
        aim_x: 50,
        aim_z: 10,
        error_radius: 1.2,
        initial_error_radius: 2.8,
        bracket_steps: 2,
        bracket_max_steps: 4,
        primary_spotter_id: 2,
        primary_spotter_x: 42,
        primary_spotter_z: 10,
        bracket_spotter_id: 2,
        spotter_count: 2,
        report_age_sec: 0.8,
        pending_call_in: false,
        in_smoke: true,
      },
    ],
    spotters: [
      {
        entity_id: 2,
        is_building: false,
        kind: UnitKind.Infantry,
        x: 42,
        z: 10,
        used_targets: 3,
        target_cap: 3,
        used_brackets: 2,
        bracket_cap: 2,
        primary_targets: 2,
        supported_shooters: 3,
        suppressed: 0.6,
        moving: false,
        fortified_or_garrisoned: true,
        error_mult: 1.16,
        latency_mult: 1.16,
      },
    ],
    radio_links: [],
    packets: [],
  };
  const lines = collectSpottingEffects(sim, info).map((l) => formatSelectionEffectText(l, 2));
  expect(lines).toEqual([
    '1x Spotted Fire (Bracketed 2/4): ±1.2t error, 0.8s lag, 2 spotters (triangulated), from smoke',
    '1x Spotter (Fortified): 3/3 targets (FULL), 2/2 brackets (FULL), supporting 3 shooters, suppressed +45% err',
  ]);
});

test('multi-tank mixed bracketed, unbracketed, and acquiring summary', () => {
  const sim = makeSim([
    { id: 1, kind: UnitKind.Tank },
    { id: 2, kind: UnitKind.Tank },
    { id: 3, kind: UnitKind.Tank },
    { id: 4, kind: UnitKind.Tank },
  ]);
  const base = {
    kind: UnitKind.Tank,
    x: 10,
    z: 10,
    target_id: 99,
    aim_x: 50,
    aim_z: 10,
    initial_error_radius: 3.0,
    bracket_max_steps: 4,
    primary_spotter_id: 10,
    primary_spotter_x: 40,
    primary_spotter_z: 10,
    spotter_count: 1,
    report_age_sec: 1.0,
    in_smoke: false,
  };
  const info: SelectedSpottingInfo = {
    tick: 0,
    shooters: [
      { ...base, unit_id: 1, error_radius: 1.0, bracket_steps: 3, bracket_spotter_id: 10, pending_call_in: false },
      { ...base, unit_id: 2, error_radius: 1.6, bracket_steps: 1, bracket_spotter_id: 10, pending_call_in: false },
      { ...base, unit_id: 3, error_radius: 3.0, bracket_steps: 0, bracket_spotter_id: 0, pending_call_in: false },
      { ...base, unit_id: 4, error_radius: 3.0, bracket_steps: 0, bracket_spotter_id: 0, pending_call_in: true },
    ],
    spotters: [],
    radio_links: [],
    packets: [],
  };
  const lines = collectSpottingEffects(sim, info).map((l) => formatSelectionEffectText(l, 4));
  expect(lines).toEqual([
    '2x Spotted Fire (Bracketed): avg ±1.3t error, steps 1–3/4',
    '1x Spotted Fire (Unbracketed): ±3t error, 1s lag — no spotter bracket slot',
    '1x Spotted Fire (Acquiring): awaiting spotter report',
  ]);
});

test('idle spotter capacity, building spotter, and tank indirect range hint in smoke', () => {
  const sim = makeSim(
    [{ id: 1, kind: UnitKind.Tank, x: 10, y: 1.0, z: 10 }],
    [{ x: 10, z: 10, radius: 7 }]
  );
  const info: SelectedSpottingInfo = {
    tick: 0,
    shooters: [],
    spotters: [
      {
        entity_id: 1,
        is_building: false,
        kind: UnitKind.Tank,
        x: 10,
        z: 10,
        used_targets: 0,
        target_cap: 1,
        used_brackets: 0,
        bracket_cap: 1,
        primary_targets: 0,
        supported_shooters: 0,
        suppressed: 0,
        moving: false,
        fortified_or_garrisoned: false,
        error_mult: 1.2,
        latency_mult: 1.2,
      },
    ],
    radio_links: [],
    packets: [],
  };
  const lines = collectSpottingEffects(sim, info).map((l) => formatSelectionEffectText(l, 1));
  expect(lines).toEqual([
    'Indirect Range: 3.5t direct sight / 48t max (spotters required past 3.5t)',
  ]);

  // Single idle Infantry (dedicated spotter) shows capacity summary.
  const infSim = makeSim([{ id: 7, kind: UnitKind.Infantry, flags: UnitFlags.Fortified }]);
  const infInfo: SelectedSpottingInfo = {
    tick: 0,
    shooters: [],
    spotters: [
      {
        entity_id: 7,
        is_building: false,
        kind: UnitKind.Infantry,
        x: 10,
        z: 10,
        used_targets: 0,
        target_cap: 3,
        used_brackets: 0,
        bracket_cap: 2,
        primary_targets: 0,
        supported_shooters: 0,
        suppressed: 0,
        moving: false,
        fortified_or_garrisoned: true,
        error_mult: 0.8,
        latency_mult: 0.85,
      },
    ],
    radio_links: [],
    packets: [],
  };
  expect(collectSpottingEffects(infSim, infInfo).map((l) => formatSelectionEffectText(l, 1))).toEqual(
    ['Spotter Capacity (Fortified): 0/3 targets, 0/2 brackets, -20% error']
  );

  // Building spotter with 0 bracket slots.
  const bSim = new SimBridge();
  const bInfo: SelectedSpottingInfo = {
    tick: 0,
    shooters: [],
    spotters: [
      {
        entity_id: 50,
        is_building: true,
        kind: 0,
        x: 20,
        z: 20,
        used_targets: 1,
        target_cap: 1,
        used_brackets: 0,
        bracket_cap: 0,
        primary_targets: 1,
        supported_shooters: 2,
        suppressed: 0,
        moving: false,
        fortified_or_garrisoned: false,
        error_mult: 1.3,
        latency_mult: 1.3,
      },
    ],
    radio_links: [],
    packets: [],
  };
  const bLines = collectSpottingEffects(bSim, bInfo).map((l) => formatSelectionEffectText(l, 1));
  expect(bLines).toEqual([
    'Spotter (Building): 1/1 targets (FULL), no bracket slots, supporting 2 shooters',
  ]);
});
