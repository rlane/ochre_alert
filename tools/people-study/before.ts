// The models of infantry and engineers before this study, to compare with.
import * as THREE from 'three';
import { UNIT_SIZE_SCALE } from '../../web/src/bridge/abi';
import { mergeColoredParts } from '../../web/src/renderer/geometries';

export function buildOldModels(): { infantry: THREE.BufferGeometry; engineer: THREE.BufferGeometry } {
  // 1. Engineer: charcoal boots, team-colored jumpsuit torso, bright yellow hard-hat + visor,
  //    yellow/red tool-pack, heavy steel wrench (+X)
  const engineer = mergeColoredParts([
    { geo: new THREE.BoxGeometry(0.44, 0.28, 0.48), color: 0x262c34, ty: 0.14 },
    { geo: new THREE.BoxGeometry(0.48, 0.52, 0.56), color: 0xffffff, teamMask: 1.0, ty: 0.52 },
    { geo: new THREE.BoxGeometry(0.52, 0.12, 0.58), color: 0x3b424c, ty: 0.34 }, // Tool belt
    { geo: new THREE.BoxGeometry(0.32, 0.46, 0.44), color: 0xf4c430, tx: -0.28, ty: 0.54 },
    { geo: new THREE.BoxGeometry(0.12, 0.24, 0.28), color: 0xd63939, tx: -0.42, ty: 0.56 },
    { geo: new THREE.CylinderGeometry(0.28, 0.32, 0.24, 6), color: 0xffd43b, ty: 0.94 },
    { geo: new THREE.BoxGeometry(0.18, 0.1, 0.36), color: 0x18202a, tx: 0.22, ty: 0.86 },
    { geo: new THREE.BoxGeometry(0.62, 0.12, 0.12), color: 0xcbd5e1, tx: 0.38, ty: 0.52, tz: 0.2 },
    { geo: new THREE.BoxGeometry(0.16, 0.22, 0.2), color: 0x94a3b8, tx: 0.68, ty: 0.52, tz: 0.2 },
  ]);

  // 2. Infantry: neutral dark fatigues/boots & rifle, vivid team armor chest/pauldrons & helmet band
  //    Muzzle tip at local (+0.94, +0.56, +0.22) * UNIT_SIZE_SCALE matches sim `INF_MUZZLE_*` for tracer/bazooka alignment!
  const infantry = mergeColoredParts([
    { geo: new THREE.BoxGeometry(0.44, 0.28, 0.5), color: 0x2a313b, ty: 0.14 }, // Dark boots/legs
    { geo: new THREE.BoxGeometry(0.46, 0.48, 0.54), color: 0x5c6672, ty: 0.51 }, // Neutral battle vest
    { geo: new THREE.BoxGeometry(0.52, 0.26, 0.68), color: 0xffffff, teamMask: 1.0, ty: 0.64 }, // Vivid team shoulder pauldrons & chest
    { geo: new THREE.BoxGeometry(0.26, 0.42, 0.42), color: 0x454e59, tx: -0.28, ty: 0.54 }, // Tactical pack
    { geo: new THREE.CylinderGeometry(0.24, 0.28, 0.28, 6), color: 0xd8e0ea, ty: 0.92 }, // Steel helmet
    { geo: new THREE.CylinderGeometry(0.27, 0.28, 0.09, 6), color: 0xffffff, teamMask: 1.0, ty: 0.96 }, // Team helmet stripe
    { geo: new THREE.BoxGeometry(0.16, 0.1, 0.32), color: 0x161d26, tx: 0.2, ty: 0.88 }, // Dark visor
    { geo: new THREE.BoxGeometry(0.92, 0.15, 0.15), color: 0x242a34, tx: 0.4, ty: 0.56, tz: 0.22 }, // Gunmetal rifle
    { geo: new THREE.BoxGeometry(0.16, 0.17, 0.17), color: 0x94a3b8, tx: 0.86, ty: 0.56, tz: 0.22 }, // Steel muzzle tip (+0.94)
  ]);
  for (const geo of [engineer, infantry]) geo.scale(UNIT_SIZE_SCALE, UNIT_SIZE_SCALE, UNIT_SIZE_SCALE);
  return { infantry, engineer };
}
