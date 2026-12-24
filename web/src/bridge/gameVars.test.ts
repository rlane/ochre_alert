import { afterEach, expect, test } from 'vitest';
import { getAction } from '../input/hotkeys';
import { BuildingKind, UnitKind, isCivilian } from './abi';
import {
  buildingCost,
  derrickIncome,
  garrisonCapacity,
  setGameVars,
  unitVars,
  vars,
  weaponRange,
} from './gameVars';

afterEach(() => setGameVars());

test('readers see changed values until the variables are reset', () => {
  const cost = unitVars(UnitKind.Tank).cost;
  const changed = structuredClone(vars);
  changed.units.tank.cost = cost + 1;
  changed.artillery.cost = 1234;
  setGameVars(changed);
  expect(unitVars(UnitKind.Tank).cost).toBe(cost + 1);
  const { help } = getAction('artillery');
  expect(typeof help === 'function' && help()).toContain('$1234');
  setGameVars();
  expect(unitVars(UnitKind.Tank).cost).toBe(cost);
});

test('kinds have the values that apply to them', () => {
  expect(weaponRange(UnitKind.Engineer)).toBe(0);
  expect(weaponRange(UnitKind.Tank)).toBe(vars.weapons.tank_cannon.range);
  expect(buildingCost(BuildingKind.Barracks)).toBeGreaterThan(0);
  expect(buildingCost(BuildingKind.OilDerrick)).toBe(0);
  for (let kind = BuildingKind.Barracks; kind <= BuildingKind.CivilianTower; kind++) {
    expect(garrisonCapacity(kind) > 0).toBe(isCivilian(kind));
  }
});

test('derricks pay less to each player of a larger team', () => {
  const { income_solo, income_small_team, income_large_team } = vars.oil_derrick;
  expect([1, 2, 4, 5].map(derrickIncome)).toEqual([
    income_solo,
    income_small_team,
    income_small_team,
    income_large_team,
  ]);
});
