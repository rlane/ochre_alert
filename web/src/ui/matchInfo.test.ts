import { expect, test } from 'vitest';
import { spectatorViewOptions } from './matchInfo';

test('spectators can pick every team in the match', () => {
  const values = [...spectatorViewOptions([2, 0, 3, 1]).matchAll(/value="(\w+)"/g)];
  expect(values.map((m) => m[1])).toEqual(['omniscient', '0', '1', '2', '3']);
});
