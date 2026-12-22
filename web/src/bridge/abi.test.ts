import { expect, test, vi } from 'vitest';
import { ABI_VERSION, checkAbiVersion } from './abi';

test('a WASM module with another ABI version is rejected with an error', () => {
  const log = vi.spyOn(console, 'error').mockImplementation(() => {});
  checkAbiVersion(ABI_VERSION);
  expect(log).not.toHaveBeenCalled();
  expect(() => checkAbiVersion(ABI_VERSION + 1)).toThrow(/ABI version/);
  expect(log).toHaveBeenCalledOnce();
  log.mockRestore();
});
