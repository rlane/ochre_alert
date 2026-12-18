import * as THREE from 'three';

/**
 * Procedural low-poly 3D geometries in classic Red Alert 2 chunky industrial style.
 *
 * Coordinate convention (matching docs/WASM_BRIDGE_ABI.md):
 *   +X = Forward (so rotation.y = -heading aligns directly with atan2(dz, dx))
 *   +Y = Up (base rests at y = 0)
 *   +Z = Right
 *
 * Each geometry has baked vertex colors (neutral shading/accent tint) so Three.js
 * InstancedMesh instanceColor multiplies cleanly to show bold team colors!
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
  heliAmmoPip: THREE.BufferGeometry;
  barracks: THREE.BufferGeometry;
  factory: THREE.BufferGeometry;
  helipad: THREE.BufferGeometry;
  civilianSmall: THREE.BufferGeometry;
  civilianLarge: THREE.BufferGeometry;
  scrap: THREE.BufferGeometry;
  tree: THREE.BufferGeometry;
  selectionRing: THREE.BufferGeometry;
}

export function createLowPolyGeometries(): LowPolyGeometrySet {
  // 1. Engineer: bright hard-hat, chunky coveralls, backpack, carried wrench
  const engineer = mergeColoredParts([
    { geo: new THREE.BoxGeometry(0.45, 0.72, 0.52), color: 0xffffff, ty: 0.42 }, // Torso (takes team color)
    { geo: new THREE.BoxGeometry(0.32, 0.45, 0.44), color: 0xffe066, tx: -0.26, ty: 0.48 }, // Tool backpack
    { geo: new THREE.CylinderGeometry(0.28, 0.3, 0.22, 6), color: 0xffd43b, ty: 0.92 }, // Yellow hard hat
    { geo: new THREE.BoxGeometry(0.55, 0.12, 0.12), color: 0xd0d7de, tx: 0.34, ty: 0.45 }, // Wrench forward (+X)
  ]);

  // 2. Infantry: chunky armored trooper with helmet and weapon pointing +X
  const infantry = mergeColoredParts([
    { geo: new THREE.BoxGeometry(0.46, 0.68, 0.56), color: 0xffffff, ty: 0.4 }, // Armored vest (team color)
    { geo: new THREE.BoxGeometry(0.36, 0.32, 0.38), color: 0xdfe6ee, ty: 0.88 }, // Helmet
    { geo: new THREE.BoxGeometry(0.85, 0.14, 0.14), color: 0x3b4252, tx: 0.35, ty: 0.52, tz: 0.18 }, // Rifle/Bazooka
  ]);

  // 3. Fortified Sandbag Ring (entrenchment ring around fortified infantry)
  const sandbagParts: ColoredPart[] = [];
  const segs = 8;
  for (let i = 0; i < segs; i++) {
    const a = (i / segs) * Math.PI * 2;
    sandbagParts.push({
      geo: new THREE.BoxGeometry(0.32, 0.34, 0.58),
      color: i % 2 === 0 ? 0xd8c196 : 0xc4aa78,
      tx: Math.cos(a) * 0.72,
      ty: 0.17,
      tz: Math.sin(a) * 0.72,
      ry: -a,
    });
  }
  const sandbagRing = mergeColoredParts(sandbagParts);

  // 4. Tank Hull: wide chunky treads + sloped RA2 main chassis (+X forward)
  const tankHull = mergeColoredParts([
    { geo: new THREE.BoxGeometry(2.15, 0.46, 0.42), color: 0x3b4048, ty: 0.24, tz: -0.68 }, // Left tread
    { geo: new THREE.BoxGeometry(2.15, 0.46, 0.42), color: 0x3b4048, ty: 0.24, tz: 0.68 }, // Right tread
    { geo: new THREE.BoxGeometry(1.9, 0.48, 1.15), color: 0xffffff, ty: 0.48 }, // Main hull (team color)
    { geo: new THREE.BoxGeometry(0.48, 0.32, 1.05), color: 0xd8e0ea, tx: 0.9, ty: 0.42 }, // Front glacis
    { geo: new THREE.BoxGeometry(0.45, 0.24, 0.9), color: 0x6c757d, tx: -0.78, ty: 0.68 }, // Rear engine deck
  ]);

  // 5. Tank Turret: independent rotating turret + heavy cannon barrel pointing +X
  const tankTurret = mergeColoredParts([
    { geo: new THREE.BoxGeometry(1.08, 0.44, 0.98), color: 0xffffff, tx: -0.05, ty: 0.94 }, // Turret block (team color)
    { geo: new THREE.BoxGeometry(0.42, 0.16, 0.42), color: 0xced4da, tx: -0.2, ty: 1.2 }, // Commander cupola
    { geo: new THREE.CylinderGeometry(0.11, 0.13, 1.55, 6), color: 0xc2cbd4, tx: 1.12, ty: 0.96, rz: Math.PI * 0.5 }, // Main barrel (+X)
    { geo: new THREE.CylinderGeometry(0.16, 0.16, 0.24, 6), color: 0x495057, tx: 1.88, ty: 0.96, rz: Math.PI * 0.5 }, // Muzzle brake
  ]);

  // 6. Helicopter Body: sleek gunship fuselage, glass canopy, stub wings w/ rocket pods, tail boom (+X forward)
  const heliBody = mergeColoredParts([
    { geo: new THREE.BoxGeometry(1.95, 0.64, 0.84), color: 0xffffff, ty: 0.45 }, // Fuselage (team color)
    { geo: new THREE.BoxGeometry(0.75, 0.42, 0.68), color: 0x80d8ff, tx: 1.02, ty: 0.42 }, // Tinted cockpit canopy
    { geo: new THREE.BoxGeometry(1.7, 0.24, 0.26), color: 0xe6edf5, tx: -1.6, ty: 0.52 }, // Tail boom
    { geo: new THREE.BoxGeometry(0.32, 0.68, 0.16), color: 0xffffff, tx: -2.38, ty: 0.78 }, // Tail fin
    { geo: new THREE.BoxGeometry(0.48, 0.14, 2.2), color: 0xd0d9e4, tx: 0.12, ty: 0.36 }, // Stub weapon wings
    { geo: new THREE.CylinderGeometry(0.18, 0.18, 0.72, 6), color: 0x495057, tx: 0.22, ty: 0.24, tz: -0.92, rz: Math.PI * 0.5 }, // Left rocket pod
    { geo: new THREE.CylinderGeometry(0.18, 0.18, 0.72, 6), color: 0x495057, tx: 0.22, ty: 0.24, tz: 0.92, rz: Math.PI * 0.5 }, // Right rocket pod
    { geo: new THREE.CylinderGeometry(0.14, 0.16, 0.36, 6), color: 0x343a40, ty: 0.88 }, // Rotor mast
  ]);

  // 7. Helicopter Spinning Rotor
  const heliRotor = mergeColoredParts([
    { geo: new THREE.BoxGeometry(3.5, 0.06, 0.18), color: 0x2b303a, ty: 1.06 },
    { geo: new THREE.BoxGeometry(0.18, 0.06, 3.5), color: 0x2b303a, ty: 1.06 },
  ]);

  // 8. Helicopter Ground Shadow (flat dark disc rendered on ground beneath aircraft)
  const heliShadow = new THREE.CircleGeometry(1.35, 12);
  heliShadow.rotateX(-Math.PI * 0.5);

  // 9. Helicopter Rocket-Pod Ammo Indicator Bar (rendered above/behind rotor mast)
  const heliAmmoPip = new THREE.BoxGeometry(0.28, 0.22, 1.35);

  // 10. Barracks (4x4): fortified concrete infantry hub + team roof stripe + comms antenna
  const barracks = mergeColoredParts([
    { geo: new THREE.BoxGeometry(3.8, 0.35, 3.8), color: 0x6c757d, ty: 0.18 }, // Foundation pad
    { geo: new THREE.BoxGeometry(3.3, 1.65, 2.9), color: 0xd6dce3, ty: 1.15 }, // Main concrete hall
    { geo: new THREE.BoxGeometry(3.4, 0.45, 1.4), color: 0xffffff, ty: 2.15 }, // Bold team-colored roof crest
    { geo: new THREE.BoxGeometry(1.2, 1.1, 0.8), color: 0x343a40, tx: 1.35, ty: 0.85 }, // Deployment doorway
    { geo: new THREE.CylinderGeometry(0.08, 0.12, 2.2, 5), color: 0xadb5bd, tx: -1.1, ty: 2.7, tz: -0.9 }, // Comms mast
  ]);

  // 11. Factory (5x5): heavy War Factory with bay doors, sawtooth roof, twin smokestacks
  const factory = mergeColoredParts([
    { geo: new THREE.BoxGeometry(5.0, 0.35, 5.0), color: 0x5c646d, ty: 0.18 }, // Concrete apron
    { geo: new THREE.BoxGeometry(4.4, 2.2, 4.1), color: 0xcbd3dc, ty: 1.4 }, // Main assembly hall
    { geo: new THREE.BoxGeometry(4.5, 0.55, 1.6), color: 0xffffff, ty: 2.7, tz: -0.6 }, // Team roof gantry 1
    { geo: new THREE.BoxGeometry(4.5, 0.55, 1.2), color: 0xffffff, ty: 2.6, tz: 1.0 }, // Team roof gantry 2
    { geo: new THREE.BoxGeometry(0.7, 1.5, 2.1), color: 0x2b303a, tx: 2.0, ty: 1.05 }, // Tank egress bay
    { geo: new THREE.CylinderGeometry(0.28, 0.36, 2.4, 7), color: 0x495057, tx: -1.5, ty: 3.1, tz: -1.3 }, // Smokestack 1
    { geo: new THREE.CylinderGeometry(0.28, 0.36, 2.0, 7), color: 0x495057, tx: -1.5, ty: 2.9, tz: -0.4 }, // Smokestack 2
  ]);

  // 12. Helipad (4x4): octagonal raised landing deck + yellow H marking + control shack
  const helipad = mergeColoredParts([
    { geo: new THREE.CylinderGeometry(2.15, 2.35, 0.45, 8), color: 0x6c757d, ty: 0.22 }, // Octagon deck
    { geo: new THREE.CylinderGeometry(1.75, 1.75, 0.08, 8), color: 0x3b424c, ty: 0.48 }, // Tarmac pad
    { geo: new THREE.BoxGeometry(1.4, 0.1, 0.26), color: 0xffd43b, ty: 0.52, tz: -0.55 }, // H left bar
    { geo: new THREE.BoxGeometry(1.4, 0.1, 0.26), color: 0xffd43b, ty: 0.52, tz: 0.55 }, // H right bar
    { geo: new THREE.BoxGeometry(0.26, 0.1, 1.15), color: 0xffd43b, ty: 0.52 }, // H crossbar
    { geo: new THREE.BoxGeometry(0.95, 1.1, 1.2), color: 0xffffff, tx: -1.65, ty: 0.85, tz: -1.2 }, // Team control booth
  ]);

  // 13. Civilian Small House (European town house w/ terracotta pitched roof)
  const civilianSmall = mergeColoredParts([
    { geo: new THREE.BoxGeometry(2.4, 1.55, 2.2), color: 0xe9dec9, ty: 0.78 }, // Warm stucco walls
    { geo: new THREE.ConeGeometry(1.88, 1.15, 4), color: 0xc95a3d, ty: 2.12, ry: Math.PI * 0.25 }, // Terracotta roof
    { geo: new THREE.BoxGeometry(0.32, 0.75, 0.32), color: 0x8d6e63, tx: -0.65, ty: 2.15, tz: -0.4 }, // Chimney
  ]);

  // 14. Civilian Large Urban Block (multi-story town hall / warehouse)
  const civilianLarge = mergeColoredParts([
    { geo: new THREE.BoxGeometry(4.2, 2.8, 3.4), color: 0xd5cfc4, ty: 1.4 }, // Main building block
    { geo: new THREE.BoxGeometry(4.4, 0.35, 3.6), color: 0x6d7987, ty: 2.92 }, // Slate cornice/roof
    { geo: new THREE.BoxGeometry(1.2, 0.65, 1.1), color: 0x8d99ae, tx: -0.9, ty: 3.35, tz: 0.4 }, // Roof HVAC
    { geo: new THREE.BoxGeometry(3.8, 0.42, 3.48), color: 0x3b4856, ty: 1.9 }, // Window band upper
    { geo: new THREE.BoxGeometry(3.8, 0.42, 3.48), color: 0x3b4856, ty: 1.0 }, // Window band lower
  ]);

  // 15. Scrap Wreckage Pile
  const scrap = mergeColoredParts([
    { geo: new THREE.BoxGeometry(1.05, 0.34, 0.72), color: 0x9b7236, ty: 0.18, ry: 0.35 },
    { geo: new THREE.BoxGeometry(0.65, 0.28, 0.55), color: 0xd4a346, tx: 0.22, ty: 0.36, rz: 0.25 },
    { geo: new THREE.CylinderGeometry(0.12, 0.12, 0.95, 5), color: 0x5c646d, tx: -0.18, ty: 0.28, rz: 1.1 },
  ]);

  // 16. Stealth Forest Pine Tree (chunky stacked conifer)
  const tree = mergeColoredParts([
    { geo: new THREE.CylinderGeometry(0.16, 0.24, 0.85, 5), color: 0x6b4c35, ty: 0.42 },
    { geo: new THREE.ConeGeometry(1.15, 1.85, 6), color: 0x2a6f3f, ty: 1.55 },
    { geo: new THREE.ConeGeometry(0.85, 1.55, 6), color: 0x36874e, ty: 2.5 },
  ]);

  // 17. Selection Ring (crisp flat ring on ground plane)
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
    heliAmmoPip,
    barracks,
    factory,
    helipad,
    civilianSmall,
    civilianLarge,
    scrap,
    tree,
    selectionRing,
  };
}
