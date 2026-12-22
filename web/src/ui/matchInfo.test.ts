import { expect, test } from 'vitest';
import { derrickIncomePerPlayer, spectatorViewOptions } from './matchInfo';

test('derrick income matches the simulation for each team size', () => {
  expect([1, 2, 4, 5, 16].map(derrickIncomePerPlayer)).toEqual([3, 2, 2, 1, 1]);
});

test('spectators can pick every team in the match', () => {
  const values = [...spectatorViewOptions([2, 0, 3, 1]).matchAll(/value="(\w+)"/g)];
  expect(values.map((m) => m[1])).toEqual(['omniscient', '0', '1', '2', '3']);
});
