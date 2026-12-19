import * as THREE from 'three';

/**
 * Procedural low-poly 3D geometries in classic Red Alert 2 chunky industrial style.
 *
 * Coordinate convention (matching docs/WASM_BRIDGE_ABI.md):
 *   +X = Forward (so rotation.y = -heading aligns directly with atan2(dz, dx))
 *   +Y = Up (base rests at y = 0)
 *   +Z = Right
 */

interface ColoredPart {
  geo: THREE.BufferGeometry;
  color: number;
  tx?: number;
  ty?: number;
  tz?: number;
  rx?: number;
  ry?: number;
  rz?: number;
}

function mergeColoredParts(parts: ColoredPart[]): THREE.BufferGeometry {
  let totalVerts = 0;
  const prepared: Array<{ g: THREE.BufferGeometry; color: THREE.Color }> = [];

  for (const p of parts) {
    const g = p.geo.index ? p.geo.toNonIndexed() : p.geo.clone();
    if (p.rx || p.ry || p.rz) {
      const m = new THREE.Matrix4().makeRotationFromEuler(
        new THREE.Euler(p.rx ?? 0, p.ry ?? 0, p.rz ?? 0)
      );
      g.applyMatrix4(m);
    }
    if (p.tx || p.ty || p.tz) {
      g.translate(p.tx ?? 0, p.ty ?? 0, p.tz ?? 0);
    }
    g.computeVertexNormals();
    const count = g.attributes.position.count;
    totalVerts += count;
    prepared.push({ g, color: new THREE.Color(p.color) });
    p.geo.dispose();
  }

  const positions = new Float32Array(totalVerts * 3);
  const normals = new Float32Array(totalVerts * 3);
  const colors = new Float32Array(totalVerts * 3);

  let offset = 0;
  for (const { g, color } of prepared) {
    const pos = g.attributes.position as THREE.BufferAttribute;
    const norm = g.attributes.normal as THREE.BufferAttribute;
    const count = pos.count;
    for (let i = 0; i < count; i++) {
      const v = (offset + i) * 3;
      positions[v] = pos.getX(i);
      positions[v + 1] = pos.getY(i);
      positions[v + 2] = pos.getZ(i);
      normals[v] = norm.getX(i);
      normals[v + 1] = norm.getY(i);
      normals[v + 2] = norm.getZ(i);
      colors[v] = color.r;
      colors[v + 1] = color.g;
      colors[v + 2] = color.b;
    }
    offset += count;
    g.dispose();
  }

  const merged = new THREE.BufferGeometry();
  merged.setAttribute('position', new THREE.BufferAttribute(positions, 3));
  merged.setAttribute('normal', new THREE.BufferAttribute(normals, 3));
  merged.setAttribute('color', new THREE.BufferAttribute(colors, 3));
  merged.computeBoundingSphere();
  return merged;
}

export interface LowPolyGeometrySet {
  engineer: THREE.BufferGeometry;
  infantry: THREE.BufferGeometry;
  sandbagRing: THREE.BufferGeometry;
  tankHull: THREE.BufferGeometry;
  tankTurret: THREE.BufferGeometry;
  heliBody: THREE.BufferGeometry;
  heliRotor: THREE.BufferGeometry;
  heliShadow: THREE.BufferGeometry;
  heliAmmoPods: THREE.BufferGeometry;
  heliEmptyBeacon: THREE.BufferGeometry;
  barracks: THREE.BufferGeometry;
  factory: THREE.BufferGeometry;
  helipad: THREE.BufferGeometry;
  civilianSmall: THREE.BufferGeometry;
  civilianLarge: THREE.BufferGeometry;
  garrisonFlag: THREE.BufferGeometry;
  scrap: THREE.BufferGeometry;
  tree: THREE.BufferGeometry;
  bridgeRail: THREE.BufferGeometry;
  selectionRing: THREE.BufferGeometry;
}

export function createLowPolyGeometries(): LowPolyGeometrySet {
  // 1. Engineer: yellow hard-hat, chunky coveralls, yellow tool backpack, wrench (+X)
  const engineer = mergeColoredParts([
    { geo: new THREE.BoxGeometry(0.46, 0.72, 0.54), color: 0xffffff, ty: 0.42 },
    { geo: new THREE.BoxGeometry(0.32, 0.46, 0.44), color: 0xffe066, tx: -0.26, ty: 0.48 },
    { geo: new THREE.CylinderGeometry(0.29, 0.31, 0.24, 6), color: 0xffd43b, ty: 0.94 },
    { geo: new THREE.BoxGeometry(0.58, 0.13, 0.13), color: 0xd8e0ea, tx: 0.35, ty: 0.46 },
  ]);

  // 2. Infantry: armored trooper torso, helmet, dark rifle/bazooka pointing +X
  const infantry = mergeColoredParts([
    { geo: new THREE.BoxGeometry(0.48, 0.7, 0.58), color: 0xffffff, ty: 0.41 },
    { geo: new THREE.BoxGeometry(0.38, 0.34, 0.4), color: 0xe6edf5, ty: 0.9 },
    { geo: new THREE.BoxGeometry(0.88, 0.15, 0.15), color: 0x2e3440, tx: 0.36, ty: 0.54, tz: 0.19 },
  ]);

  // 3. Fortified Sandbag Ring: unmistakable chunky circular tan sandbag wall + dark trench base
  const sandbagParts: ColoredPart[] = [
    { geo: new THREE.CylinderGeometry(0.86, 0.92, 0.08, 10), color: 0x4c4031, ty: 0.04 },
  ];
  const segs = 8;
  for (let i = 0; i < segs; i++) {
    const a = (i / segs) * Math.PI * 2;
    sandbagParts.push({
      geo: new THREE.BoxGeometry(0.36, 0.4, 0.62),
      color: i % 2 === 0 ? 0xe3cb9c : 0xcfb27c,
      tx: Math.cos(a) * 0.76,
      ty: 0.22,
      tz: Math.sin(a) * 0.76,
      ry: -a,
    });
  }
  const sandbagRing = mergeColoredParts(sandbagParts);

  // 4. Tank Hull (+X forward): unmistakable bright front bumper/glacis chevron + headlights vs dark rear engine deck
  const tankHull = mergeColoredParts([
    { geo: new THREE.BoxGeometry(2.2, 0.48, 0.44), color: 0x2b3038, ty: 0.24, tz: -0.7 }, // Left tread
    { geo: new THREE.BoxGeometry(2.2, 0.48, 0.44), color: 0x2b3038, ty: 0.24, tz: 0.7 }, // Right tread
    { geo: new THREE.BoxGeometry(1.9, 0.5, 1.18), color: 0xffffff, ty: 0.5 }, // Main hull (team color)
    { geo: new THREE.BoxGeometry(0.62, 0.36, 1.24), color: 0xf4f7fb, tx: 0.98, ty: 0.46 }, // Bright front glacis (+X nose)
    { geo: new THREE.BoxGeometry(0.18, 0.16, 0.26), color: 0xffe066, tx: 1.24, ty: 0.6, tz: -0.4 }, // Left headlight
    { geo: new THREE.BoxGeometry(0.18, 0.16, 0.26), color: 0xffe066, tx: 1.24, ty: 0.6, tz: 0.4 }, // Right headlight
    { geo: new THREE.BoxGeometry(0.68, 0.28, 1.02), color: 0x252a32, tx: -0.8, ty: 0.7 }, // Dark rear engine deck (-X)
  ]);

  // 5. Tank Turret (+X barrel): dark gunmetal charcoal barrel + bright steel muzzle tip (pops over Red & Blue hulls!)
  const tankTurret = mergeColoredParts([
    { geo: new THREE.BoxGeometry(1.12, 0.46, 1.02), color: 0xffffff, tx: -0.06, ty: 0.96 },
    { geo: new THREE.BoxGeometry(0.44, 0.18, 0.44), color: 0x3b424c, tx: -0.22, ty: 1.24 },
    { geo: new THREE.CylinderGeometry(0.14, 0.16, 1.82, 6), color: 0x2e3540, tx: 1.24, ty: 0.98, rz: Math.PI * 0.5 },
    { geo: new THREE.CylinderGeometry(0.21, 0.21, 0.32, 6), color: 0xf1f5f9, tx: 2.16, ty: 0.98, rz: Math.PI * 0.5 },
  ]);

  // 6. Helicopter Body (+X forward): sleek gunship fuselage, cyan canopy, twin stub wings, tail boom
  const heliBody = mergeColoredParts([
    { geo: new THREE.BoxGeometry(1.98, 0.66, 0.86), color: 0xffffff, ty: 0.46 },
    { geo: new THREE.BoxGeometry(0.78, 0.44, 0.7), color: 0x8be9fd, tx: 1.04, ty: 0.43 },
    { geo: new THREE.BoxGeometry(1.72, 0.24, 0.26), color: 0xe6edf5, tx: -1.62, ty: 0.54 },
    { geo: new THREE.BoxGeometry(0.34, 0.72, 0.16), color: 0xffffff, tx: -2.4, ty: 0.8 },
    { geo: new THREE.BoxGeometry(0.52, 0.16, 2.3), color: 0xd0d9e4, tx: 0.14, ty: 0.36 },
    { geo: new THREE.CylinderGeometry(0.2, 0.2, 0.76, 6), color: 0x3b424c, tx: 0.24, ty: 0.24, tz: -0.98, rz: Math.PI * 0.5 },
    { geo: new THREE.CylinderGeometry(0.2, 0.2, 0.76, 6), color: 0x3b424c, tx: 0.24, ty: 0.24, tz: 0.98, rz: Math.PI * 0.5 },
    { geo: new THREE.CylinderGeometry(0.14, 0.16, 0.36, 6), color: 0x2b303a, ty: 0.9 },
  ]);

  // 7. Helicopter Spinning Rotor
  const heliRotor = mergeColoredParts([
    { geo: new THREE.BoxGeometry(3.6, 0.06, 0.2), color: 0x242933, ty: 1.08 },
    { geo: new THREE.BoxGeometry(0.2, 0.06, 3.6), color: 0x242933, ty: 1.08 },
  ]);

  // 8. Helicopter Ground Shadow
  const heliShadow = new THREE.CircleGeometry(1.4, 14);
  heliShadow.rotateX(-Math.PI * 0.5);

  // 9a. Helicopter Loaded Rocket-Pod Glow Caps (twin bold amber pods visible on wings + overhead bar)
  const heliAmmoPods = mergeColoredParts([
    { geo: new THREE.BoxGeometry(0.62, 0.34, 0.34), color: 0xffd43b, tx: 0.46, ty: 0.28, tz: -0.98 },
    { geo: new THREE.BoxGeometry(0.62, 0.34, 0.34), color: 0xffd43b, tx: 0.46, ty: 0.28, tz: 0.98 },
    { geo: new THREE.BoxGeometry(0.32, 0.26, 1.45), color: 0xffc300, tx: -0.1, ty: 1.55 },
  ]);

  // 9b. Helicopter Empty-Ammo Reload Warning Beacon (high-contrast white/black/amber diamond — pops over Red & Blue!)
  const heliEmptyBeacon = mergeColoredParts([
    { geo: new THREE.OctahedronGeometry(0.62, 0), color: 0x111822, ty: 1.95 },
    { geo: new THREE.OctahedronGeometry(0.46, 0), color: 0xffffff, ty: 1.95 },
    { geo: new THREE.BoxGeometry(0.2, 0.74, 0.2), color: 0xffd43b, ty: 1.95 },
  ]);

  // 10. Barracks (4x4)
  const barracks = mergeColoredParts([
    { geo: new THREE.BoxGeometry(3.8, 0.35, 3.8), color: 0x6c757d, ty: 0.18 },
    { geo: new THREE.BoxGeometry(3.3, 1.65, 2.9), color: 0xd6dce3, ty: 1.15 },
    { geo: new THREE.BoxGeometry(3.4, 0.45, 1.4), color: 0xffffff, ty: 2.15 },
    { geo: new THREE.BoxGeometry(1.2, 1.1, 0.8), color: 0x343a40, tx: 1.35, ty: 0.85 },
    { geo: new THREE.CylinderGeometry(0.08, 0.12, 2.2, 5), color: 0xadb5bd, tx: -1.1, ty: 2.7, tz: -0.9 },
  ]);

  // 11. Factory (5x5)
  const factory = mergeColoredParts([
    { geo: new THREE.BoxGeometry(5.0, 0.35, 5.0), color: 0x5c646d, ty: 0.18 },
    { geo: new THREE.BoxGeometry(4.4, 2.2, 4.1), color: 0xcbd3dc, ty: 1.4 },
    { geo: new THREE.BoxGeometry(4.5, 0.55, 1.6), color: 0xffffff, ty: 2.7, tz: -0.6 },
    { geo: new THREE.BoxGeometry(4.5, 0.55, 1.2), color: 0xffffff, ty: 2.6, tz: 1.0 },
    { geo: new THREE.BoxGeometry(0.7, 1.5, 2.1), color: 0x2b303a, tx: 2.0, ty: 1.05 },
    { geo: new THREE.CylinderGeometry(0.28, 0.36, 2.4, 7), color: 0x495057, tx: -1.5, ty: 3.1, tz: -1.3 },
    { geo: new THREE.CylinderGeometry(0.28, 0.36, 2.0, 7), color: 0x495057, tx: -1.5, ty: 2.9, tz: -0.4 },
  ]);

  // 12. Helipad (4x4)
  const helipad = mergeColoredParts([
    { geo: new THREE.CylinderGeometry(2.15, 2.35, 0.45, 8), color: 0x6c757d, ty: 0.22 },
    { geo: new THREE.CylinderGeometry(1.75, 1.75, 0.08, 8), color: 0x3b424c, ty: 0.48 },
    { geo: new THREE.BoxGeometry(1.4, 0.1, 0.26), color: 0xffd43b, ty: 0.52, tz: -0.55 },
    { geo: new THREE.BoxGeometry(1.4, 0.1, 0.26), color: 0xffd43b, ty: 0.52, tz: 0.55 },
    { geo: new THREE.BoxGeometry(0.26, 0.1, 1.15), color: 0xffd43b, ty: 0.52 },
    { geo: new THREE.BoxGeometry(0.95, 1.1, 1.2), color: 0xffffff, tx: -1.65, ty: 0.85, tz: -1.2 },
  ]);

  // 13. Civilian Small House
  const civilianSmall = mergeColoredParts([
    { geo: new THREE.BoxGeometry(2.4, 1.55, 2.2), color: 0xe9dec9, ty: 0.78 },
    { geo: new THREE.ConeGeometry(1.88, 1.15, 4), color: 0xc95a3d, ty: 2.12, ry: Math.PI * 0.25 },
    { geo: new THREE.BoxGeometry(0.32, 0.75, 0.32), color: 0x8d6e63, tx: -0.65, ty: 2.15, tz: -0.4 },
  ]);

  // 14. Civilian Large Urban Block
  const civilianLarge = mergeColoredParts([
    { geo: new THREE.BoxGeometry(4.2, 2.8, 3.4), color: 0xd5cfc4, ty: 1.4 },
    { geo: new THREE.BoxGeometry(4.4, 0.35, 3.6), color: 0x6d7987, ty: 2.92 },
    { geo: new THREE.BoxGeometry(1.2, 0.65, 1.1), color: 0x8d99ae, tx: -0.9, ty: 3.35, tz: 0.4 },
    { geo: new THREE.BoxGeometry(3.8, 0.42, 3.48), color: 0x3b4856, ty: 1.9 },
    { geo: new THREE.BoxGeometry(3.8, 0.42, 3.48), color: 0x3b4856, ty: 1.0 },
  ]);

  // 14b. Civilian Garrison Rooftop Team Flag (tall dark iron pole + bold unmistakable team-colored banner!)
  const garrisonFlag = mergeColoredParts([
    { geo: new THREE.CylinderGeometry(0.11, 0.12, 3.2, 6), color: 0x1f2733, ty: 1.6 },
    { geo: new THREE.BoxGeometry(2.15, 1.15, 0.22), color: 0xffffff, tx: 1.1, ty: 2.55 },
  ]);

  // 15. Scrap Wreckage Pile
  const scrap = mergeColoredParts([
    { geo: new THREE.BoxGeometry(1.05, 0.34, 0.72), color: 0x9b7236, ty: 0.18, ry: 0.35 },
    { geo: new THREE.BoxGeometry(0.65, 0.28, 0.55), color: 0xd4a346, tx: 0.22, ty: 0.36, rz: 0.25 },
    { geo: new THREE.CylinderGeometry(0.12, 0.12, 0.95, 5), color: 0x5c646d, tx: -0.18, ty: 0.28, rz: 1.1 },
  ]);

  // 16. Stealth Forest Pine Tree
  const tree = mergeColoredParts([
    { geo: new THREE.CylinderGeometry(0.16, 0.24, 0.85, 5), color: 0x6b4c35, ty: 0.42 },
    { geo: new THREE.ConeGeometry(1.15, 1.85, 6), color: 0x2a6f3f, ty: 1.55 },
    { geo: new THREE.ConeGeometry(0.85, 1.55, 6), color: 0x36874e, ty: 2.5 },
  ]);

  // 17. Bridge Concrete Parapet + Steel Guardrail Segment (spans full 1.04-tile edge with corner pillars)
  const bridgeRail = mergeColoredParts([
    { geo: new THREE.BoxGeometry(1.04, 0.28, 0.22), color: 0xa8b1bc, ty: 0.14 },
    { geo: new THREE.BoxGeometry(1.04, 0.09, 0.14), color: 0x3b4450, ty: 0.34 },
    { geo: new THREE.BoxGeometry(0.24, 0.44, 0.26), color: 0x525c68, tx: -0.44, ty: 0.22 },
    { geo: new THREE.BoxGeometry(0.24, 0.44, 0.26), color: 0x525c68, tx: 0.44, ty: 0.22 },
  ]);

  // 18. Selection Ring
  const selectionRing = new THREE.RingGeometry(0.95, 1.22, 16);
  selectionRing.rotateX(-Math.PI * 0.5);

  return {
    engineer,
    infantry,
    sandbagRing,
    tankHull,
    tankTurret,
    heliBody,
    heliRotor,
    heliShadow,
    heliAmmoPods,
    heliEmptyBeacon,
    barracks,
    factory,
    helipad,
    civilianSmall,
    civilianLarge,
    garrisonFlag,
    scrap,
    tree,
    bridgeRail,
    selectionRing,
  };
}
