/** Models of infantry and engineers, and how they walk. `tools/people-study` has other designs. */

import type * as THREE from 'three';
import type { PersonDesign } from './designs';
import { Figure } from './figure';

export { FOREMAN } from './engineers';
export { TANK_HUNTER, TANK_HUNTER_BAZOOKA } from './infantry';
export type { PersonDesign } from './designs';
export { createWalkMaterials, GAIT_ATTRIBUTE, type Gait } from './walk';

export function buildPerson(design: PersonDesign): THREE.BufferGeometry {
  const figure = new Figure(design.rig);
  design.draw(figure);
  return figure.build();
}
