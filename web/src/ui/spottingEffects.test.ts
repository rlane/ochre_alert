import { expect, test } from 'vitest';
import { UnitKind } from '../bridge/abi';
import type { SelectedSpottingInfo } from '../bridge/spottingInfo';
import { formatSelectionEffectText } from './selectionEffects';
import { collectSpottingEffects } from './spottingEffects';

test('single bracketing shooter and saturated spotter', () => {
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
  };
  const effects = collectSpottingEffects(info);
  expect(effects.map((l) => l.tone)).toEqual(['neutral', 'debuff']);
  expect(effects.map((l) => formatSelectionEffectText(l, 2))).toEqual([
    '1x Indirect Fire: bracketing, ±1.2t error',
    '1x Spotter: 3/3 targets, 2/2 brackets',
  ]);
});

test('multi-tank selection across bracketed, bracketing, unbracketed, and acquiring', () => {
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
      {
        ...base,
        unit_id: 1,
        error_radius: 0.6,
        bracket_steps: 4,
        bracket_spotter_id: 10,
        pending_call_in: false,
      },
      {
        ...base,
        unit_id: 2,
        error_radius: 1.6,
        bracket_steps: 1,
        bracket_spotter_id: 10,
        pending_call_in: false,
      },
      {
        ...base,
        unit_id: 3,
        error_radius: 3.0,
        bracket_steps: 0,
        bracket_spotter_id: 0,
        pending_call_in: false,
      },
      {
        ...base,
        unit_id: 4,
        error_radius: 3.0,
        bracket_steps: 0,
        bracket_spotter_id: 0,
        pending_call_in: true,
      },
    ],
    spotters: [],
    radio_links: [],
  };
  const effects = collectSpottingEffects(info);
  expect(effects.map((l) => l.tone)).toEqual(['buff', 'neutral', 'debuff', 'neutral']);
  expect(effects.map((l) => formatSelectionEffectText(l, 4))).toEqual([
    '1x Indirect Fire: bracketed, ±0.6t error',
    '1x Indirect Fire: bracketing, ±1.6t error',
    '1x Indirect Fire: unbracketed, ±3t error',
    '1x Indirect Fire: acquiring',
  ]);
});

test('multiple active spotters aggregate targets and brackets', () => {
  const info: SelectedSpottingInfo = {
    tick: 0,
    shooters: [],
    spotters: [
      {
        entity_id: 2,
        is_building: false,
        kind: UnitKind.Infantry,
        x: 42,
        z: 10,
        used_targets: 2,
        target_cap: 3,
        used_brackets: 1,
        bracket_cap: 2,
        primary_targets: 1,
        supported_shooters: 1,
        suppressed: 0,
        moving: false,
        fortified_or_garrisoned: true,
        error_mult: 0.8,
        latency_mult: 0.85,
      },
      {
        entity_id: 3,
        is_building: false,
        kind: UnitKind.Helicopter,
        x: 45,
        z: 12,
        used_targets: 1,
        target_cap: 2,
        used_brackets: 1,
        bracket_cap: 1,
        primary_targets: 1,
        supported_shooters: 1,
        suppressed: 0,
        moving: false,
        fortified_or_garrisoned: false,
        error_mult: 1.05,
        latency_mult: 1.0,
      },
    ],
    radio_links: [],
  };
  const effects = collectSpottingEffects(info);
  expect(effects.map((l) => l.tone)).toEqual(['buff']);
  expect(effects.map((l) => formatSelectionEffectText(l, 2))).toEqual([
    '2x Spotter: 3/5 targets, 2/3 brackets',
  ]);
});

test('single idle spotter shows capacity while idle tanks and multiple idle spotters emit nothing', () => {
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
  };
  const infEffects = collectSpottingEffects(infInfo);
  expect(infEffects.map((l) => l.tone)).toEqual(['neutral']);
  expect(infEffects.map((l) => formatSelectionEffectText(l, 1))).toEqual([
    'Spotter: 0/3 targets, 0/2 brackets',
  ]);

  const multiIdleInfo: SelectedSpottingInfo = {
    tick: 0,
    shooters: [],
    spotters: [
      { ...infInfo.spotters[0], entity_id: 7 },
      { ...infInfo.spotters[0], entity_id: 8 },
    ],
    radio_links: [],
  };
  expect(collectSpottingEffects(multiIdleInfo)).toEqual([]);

  const tankInfo: SelectedSpottingInfo = {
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
  };
  expect(collectSpottingEffects(tankInfo)).toEqual([]);
});
