let state = 0x9e3779b9;

/** Chance for effects: 0 to 1. Always the same sequence, so that a replay looks the same. */
export function random(): number {
  let x = state | 0;
  x ^= x << 13;
  x ^= x >>> 17;
  x ^= x << 5;
  state = x;
  return ((x >>> 0) % 10000) * 0.0001;
}

/** A random offset, at most half of `range` in both directions. */
export function jitter(range: number): number {
  return (random() - 0.5) * range;
}
