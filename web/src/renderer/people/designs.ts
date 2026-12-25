import type { Figure, Rig } from './figure';
import type { Gait } from './walk';

/** One model of an infantryman or engineer. */
export interface PersonDesign {
  id: string;
  name: string;
  /** What sets it apart, in a sentence. */
  note: string;
  /** How it walks, in a few words. */
  walk: string;
  rig: Rig;
  gait: Gait;
  draw(figure: Figure): void;
}

export const RIG: Rig = { hipZ: 0.115, hip: 0.42, knee: 0.24, ankle: 0.08 };
/** An easy run with the weapon held still. */
export const RUN: Gait = {
  cycle: 1.35, swing: 0.72, knee: 1.15, hop: 0.045, sway: 0.012, lean: 0.14, twist: 0.13, arms: 0.75,
};
