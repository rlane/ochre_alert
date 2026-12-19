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
  heliTailRotor: THREE.BufferGeometry;
  heliShadow: THREE.BufferGeometry;
  heliAmmoPods: THREE.BufferGeometry;
  heliEmptyBeacon: THREE.BufferGeometry;
  barracks: THREE.BufferGeometry;
  factory: THREE.BufferGeometry;
  helipad: THREE.BufferGeometry;
  civilianSmall: THREE.BufferGeometry;
  civilianLarge: THREE.BufferGeometry;
  rubblePile: THREE.BufferGeometry;
  scorchCrater: THREE.BufferGeometry;
  garrisonFlag: THREE.BufferGeometry;
  scrap: THREE.BufferGeometry;
  tree: THREE.BufferGeometry;
  bridgeRail: THREE.BufferGeometry;
  selectionRing: THREE.BufferGeometry;
}

export function createLowPolyGeometries(): LowPolyGeometrySet {
  // 1. Engineer: bright yellow hard-hat + dark visor, team coveralls, yellow tool-pack, heavy steel wrench (+X)
  const engineer = mergeColoredParts([
    { geo: new THREE.BoxGeometry(0.44, 0.28, 0.48), color: 0x2f3640, ty: 0.14 }, // Boots/legs
    { geo: new THREE.BoxGeometry(0.48, 0.52, 0.56), color: 0xffffff, ty: 0.52 }, // Team coveralls torso
    { geo: new THREE.BoxGeometry(0.32, 0.46, 0.44), color: 0xffe066, tx: -0.28, ty: 0.54 }, // Yellow tool backpack
    { geo: new THREE.BoxGeometry(0.12, 0.24, 0.28), color: 0xe63946, tx: -0.42, ty: 0.56 }, // Toolbox stripe
    { geo: new THREE.CylinderGeometry(0.28, 0.32, 0.24, 6), color: 0xffd43b, ty: 0.94 }, // Hard-hat dome
    { geo: new THREE.BoxGeometry(0.18, 0.1, 0.36), color: 0x1c2530, tx: 0.22, ty: 0.86 }, // Dark visor
    { geo: new THREE.BoxGeometry(0.62, 0.12, 0.12), color: 0xd8e0ea, tx: 0.38, ty: 0.52, tz: 0.2 }, // Wrench shaft
    { geo: new THREE.BoxGeometry(0.16, 0.22, 0.2), color: 0xadb5bd, tx: 0.68, ty: 0.52, tz: 0.2 }, // Wrench jaw
  ]);

  // 2. Infantry: readable helmet/visor, broad armored shoulders + pack, dark gunmetal rifle/launcher (+X)
  const infantry = mergeColoredParts([
    { geo: new THREE.BoxGeometry(0.44, 0.28, 0.5), color: 0x2b323c, ty: 0.14 }, // Boots/legs
    { geo: new THREE.BoxGeometry(0.5, 0.5, 0.62), color: 0xffffff, ty: 0.52 }, // Armored torso + shoulders
    { geo: new THREE.BoxGeometry(0.26, 0.42, 0.42), color: 0x4b5563, tx: -0.28, ty: 0.54 }, // Tactical pack
    { geo: new THREE.CylinderGeometry(0.24, 0.28, 0.28, 6), color: 0xe6edf5, ty: 0.92 }, // Combat helmet
    { geo: new THREE.BoxGeometry(0.16, 0.1, 0.32), color: 0x18202a, tx: 0.2, ty: 0.88 }, // Helmet visor
    { geo: new THREE.BoxGeometry(0.92, 0.15, 0.15), color: 0x262c36, tx: 0.4, ty: 0.56, tz: 0.22 }, // Gunmetal rifle
    { geo: new THREE.BoxGeometry(0.16, 0.17, 0.17), color: 0x9aa4b0, tx: 0.86, ty: 0.56, tz: 0.22 }, // Muzzle tip
  ]);

  // 3. Fortified Sandbag Parapet: trench base + chunky stacked tan sandbags + dark wooden corner stakes
  const sandbagParts: ColoredPart[] = [
    { geo: new THREE.CylinderGeometry(0.88, 0.94, 0.08, 10), color: 0x4c4031, ty: 0.04 },
  ];
  const segs = 8;
  for (let i = 0; i < segs; i++) {
    const a = (i / segs) * Math.PI * 2;
    sandbagParts.push({
      geo: new THREE.BoxGeometry(0.36, 0.42, 0.62),
      color: i % 2 === 0 ? 0xe3cb9c : 0xcfb27c,
      tx: Math.cos(a) * 0.78,
      ty: 0.22,
      tz: Math.sin(a) * 0.78,
      ry: -a,
    });
    if (i % 2 === 0) {
      sandbagParts.push({
        geo: new THREE.CylinderGeometry(0.05, 0.06, 0.54, 5),
        color: 0x5c4028,
        tx: Math.cos(a + 0.39) * 0.84,
        ty: 0.27,
        tz: Math.sin(a + 0.39) * 0.84,
      });
    }
  }
  const sandbagRing = mergeColoredParts(sandbagParts);

  // 4. Tank Hull (+X forward): sloped bright front glacis + headlights, armored track side-skirts, dark rear engine deck
  const tankHull = mergeColoredParts([
    { geo: new THREE.BoxGeometry(2.3, 0.46, 0.44), color: 0x232830, ty: 0.23, tz: -0.74 }, // Left tread
    { geo: new THREE.BoxGeometry(2.3, 0.46, 0.44), color: 0x232830, ty: 0.23, tz: 0.74 }, // Right tread
    { geo: new THREE.BoxGeometry(2.15, 0.26, 0.14), color: 0xffffff, ty: 0.42, tz: -0.94 }, // Left armored skirt
    { geo: new THREE.BoxGeometry(2.15, 0.26, 0.14), color: 0xffffff, ty: 0.42, tz: 0.94 }, // Right armored skirt
    { geo: new THREE.BoxGeometry(1.94, 0.52, 1.24), color: 0xffffff, ty: 0.52 }, // Main armored hull
    { geo: new THREE.BoxGeometry(0.68, 0.34, 1.26), color: 0xf4f7fb, tx: 1.0, ty: 0.46, rz: -0.34 }, // Sloped bright glacis
    { geo: new THREE.BoxGeometry(0.18, 0.16, 0.24), color: 0xffe066, tx: 1.28, ty: 0.56, tz: -0.44 }, // Left headlight
    { geo: new THREE.BoxGeometry(0.18, 0.16, 0.24), color: 0xffe066, tx: 1.28, ty: 0.56, tz: 0.44 }, // Right headlight
    { geo: new THREE.BoxGeometry(0.72, 0.28, 1.06), color: 0x252a32, tx: -0.82, ty: 0.72 }, // Dark rear engine deck
    { geo: new THREE.BoxGeometry(0.24, 0.16, 0.82), color: 0x495057, tx: -1.06, ty: 0.84 }, // Rear exhaust grille
  ]);

  // 5. Tank Turret (+X barrel): armored turret, rear bustle, commander cupola, dark gunmetal barrel + muzzle brake
  const tankTurret = mergeColoredParts([
    { geo: new THREE.BoxGeometry(1.16, 0.46, 1.06), color: 0xffffff, tx: -0.02, ty: 0.98 }, // Turret body
    { geo: new THREE.BoxGeometry(0.46, 0.34, 0.82), color: 0xdbe3ec, tx: -0.74, ty: 1.0 }, // Rear bustle rack
    { geo: new THREE.CylinderGeometry(0.26, 0.28, 0.2, 6), color: 0x3b424c, tx: -0.18, ty: 1.28, tz: -0.2 }, // Cupola
    { geo: new THREE.BoxGeometry(0.32, 0.3, 0.46), color: 0x3b424c, tx: 0.58, ty: 0.98 }, // Gun mantlet
    { geo: new THREE.CylinderGeometry(0.13, 0.16, 1.76, 6), color: 0x2b323d, tx: 1.32, ty: 1.0, rz: Math.PI * 0.5 }, // Barrel
    { geo: new THREE.CylinderGeometry(0.22, 0.22, 0.34, 6), color: 0xf1f5f9, tx: 2.22, ty: 1.0, rz: Math.PI * 0.5 }, // Muzzle brake
  ]);

  // 6. Helicopter Body (+X forward): twin-turbine gunship, angled canopy, landing skids, twin stub wings, tail boom
  const heliBody = mergeColoredParts([
    { geo: new THREE.BoxGeometry(2.04, 0.64, 0.88), color: 0xffffff, ty: 0.5 }, // Main fuselage
    { geo: new THREE.BoxGeometry(0.84, 0.42, 0.72), color: 0x8be9fd, tx: 1.06, ty: 0.46, rz: -0.18 }, // Angled canopy
    { geo: new THREE.BoxGeometry(0.36, 0.24, 0.36), color: 0x2b303a, tx: 1.24, ty: 0.2 }, // Chin gun turret
    { geo: new THREE.CylinderGeometry(0.18, 0.2, 1.1, 6), color: 0xd0d9e4, tx: -0.1, ty: 0.82, tz: -0.34, rz: Math.PI * 0.5 }, // Left turbine
    { geo: new THREE.CylinderGeometry(0.18, 0.2, 1.1, 6), color: 0xd0d9e4, tx: -0.1, ty: 0.82, tz: 0.34, rz: Math.PI * 0.5 }, // Right turbine
    { geo: new THREE.BoxGeometry(1.78, 0.24, 0.24), color: 0xe6edf5, tx: -1.66, ty: 0.58 }, // Tapered tail boom
    { geo: new THREE.BoxGeometry(0.36, 0.78, 0.16), color: 0xffffff, tx: -2.44, ty: 0.84 }, // Tail fin
    { geo: new THREE.BoxGeometry(0.54, 0.14, 2.38), color: 0xd0d9e4, tx: 0.16, ty: 0.38 }, // Stub wings
    { geo: new THREE.CylinderGeometry(0.2, 0.2, 0.78, 6), color: 0x3b424c, tx: 0.26, ty: 0.24, tz: -1.0, rz: Math.PI * 0.5 }, // Left pod
    { geo: new THREE.CylinderGeometry(0.2, 0.2, 0.78, 6), color: 0x3b424c, tx: 0.26, ty: 0.24, tz: 1.0, rz: Math.PI * 0.5 }, // Right pod
    { geo: new THREE.BoxGeometry(1.65, 0.08, 0.1), color: 0x2b303a, tx: 0.1, ty: 0.04, tz: -0.48 }, // Left landing skid
    { geo: new THREE.BoxGeometry(1.65, 0.08, 0.1), color: 0x2b303a, tx: 0.1, ty: 0.04, tz: 0.48 }, // Right landing skid
    { geo: new THREE.CylinderGeometry(0.13, 0.16, 0.38, 6), color: 0x2b303a, ty: 0.96 }, // Main rotor mast
  ]);

  // 7a. Helicopter Main Spinning Rotor
  const heliRotor = mergeColoredParts([
    { geo: new THREE.BoxGeometry(3.7, 0.06, 0.2), color: 0x242933, ty: 1.14 },
    { geo: new THREE.BoxGeometry(0.2, 0.06, 3.7), color: 0x242933, ty: 1.14 },
  ]);

  // 7b. Helicopter Spinning Tail Rotor (local origin at tail hub, spins around Z)
  const heliTailRotor = mergeColoredParts([
    { geo: new THREE.BoxGeometry(0.92, 0.12, 0.06), color: 0x242933 },
    { geo: new THREE.BoxGeometry(0.12, 0.92, 0.06), color: 0x242933 },
  ]);

  // 8. Helicopter Ground Shadow
  const heliShadow = new THREE.CircleGeometry(1.42, 14);
  heliShadow.rotateX(-Math.PI * 0.5);

  // 9a. Helicopter Loaded Rocket-Pod Glow Caps (twin bold amber pods + dorsal status bar)
  const heliAmmoPods = mergeColoredParts([
    { geo: new THREE.BoxGeometry(0.62, 0.34, 0.34), color: 0xffd43b, tx: 0.48, ty: 0.28, tz: -1.0 },
    { geo: new THREE.BoxGeometry(0.62, 0.34, 0.34), color: 0xffd43b, tx: 0.48, ty: 0.28, tz: 1.0 },
    { geo: new THREE.BoxGeometry(0.32, 0.26, 1.45), color: 0xffc300, tx: -0.1, ty: 1.6 },
  ]);

  // 9b. Helicopter Empty-Ammo Reload Warning Beacon (high-contrast white/black/amber diamond)
  const heliEmptyBeacon = mergeColoredParts([
    { geo: new THREE.OctahedronGeometry(0.62, 0), color: 0x111822, ty: 2.0 },
    { geo: new THREE.OctahedronGeometry(0.46, 0), color: 0xffffff, ty: 2.0 },
    { geo: new THREE.BoxGeometry(0.2, 0.74, 0.2), color: 0xffd43b, ty: 2.0 },
  ]);

  // 10. Barracks (4x4): Red Alert 2 arched Quonset roof, recessed entrance, sandbag sentry box, radio mast
  const barracks = mergeColoredParts([
    { geo: new THREE.BoxGeometry(3.85, 0.34, 3.85), color: 0x5c6570, ty: 0.17 }, // Concrete foundation
    { geo: new THREE.BoxGeometry(3.3, 1.1, 2.85), color: 0xd0d8e2, ty: 0.88 }, // Lower walls
    {
      geo: new THREE.CylinderGeometry(1.42, 1.42, 3.32, 8, 1, false, 0, Math.PI),
      color: 0xb8c3cf,
      ty: 1.4,
      rx: -Math.PI * 0.5,
      rz: Math.PI * 0.5,
    }, // Arched Quonset barrel roof
    { geo: new THREE.BoxGeometry(3.38, 0.42, 1.12), color: 0xffffff, ty: 2.66 }, // Team-colored roof crest
    { geo: new THREE.BoxGeometry(0.9, 1.05, 1.05), color: 0x262c35, tx: 1.48, ty: 0.82 }, // Recessed entrance
    { geo: new THREE.BoxGeometry(0.45, 0.42, 1.45), color: 0xd4ba8a, tx: 1.72, ty: 0.48 }, // Entrance sandbags
    { geo: new THREE.CylinderGeometry(0.07, 0.11, 2.5, 5), color: 0xadb5bd, tx: -1.15, ty: 2.9, tz: -1.1 }, // Radio mast
    { geo: new THREE.BoxGeometry(0.24, 0.24, 0.24), color: 0xff595e, tx: -1.15, ty: 4.18, tz: -1.1 }, // Beacon tip
  ]);

  // 11. War Factory (5x5): sawtooth industrial roof, twin smokestacks, recessed vehicle bay with hazard trim
  const factory = mergeColoredParts([
    { geo: new THREE.BoxGeometry(5.0, 0.35, 5.0), color: 0x545d68, ty: 0.18 }, // Heavy foundation
    { geo: new THREE.BoxGeometry(4.45, 2.1, 4.15), color: 0xc5ced8, ty: 1.38 }, // Main hall
    { geo: new THREE.BoxGeometry(4.5, 0.52, 1.15), color: 0xffffff, ty: 2.68, tz: -1.25, rx: 0.22 }, // Sawtooth bay 1
    { geo: new THREE.BoxGeometry(4.5, 0.52, 1.15), color: 0xffffff, ty: 2.68, tz: 0.0, rx: 0.22 }, // Sawtooth bay 2
    { geo: new THREE.BoxGeometry(4.5, 0.52, 1.15), color: 0xffffff, ty: 2.68, tz: 1.25, rx: 0.22 }, // Sawtooth bay 3
    { geo: new THREE.BoxGeometry(0.75, 1.55, 2.2), color: 0x1f242c, tx: 2.02, ty: 1.08 }, // Vehicle bay interior
    { geo: new THREE.BoxGeometry(0.24, 0.22, 2.38), color: 0xffd43b, tx: 2.28, ty: 1.92 }, // Hazard header bar
    { geo: new THREE.CylinderGeometry(0.28, 0.36, 2.6, 7), color: 0x495057, tx: -1.55, ty: 3.25, tz: -1.35 }, // Smokestack 1
    { geo: new THREE.CylinderGeometry(0.28, 0.36, 2.15, 7), color: 0x495057, tx: -1.55, ty: 3.02, tz: -0.45 }, // Smokestack 2
    { geo: new THREE.CylinderGeometry(0.32, 0.32, 0.22, 7), color: 0x1f242c, tx: -1.55, ty: 4.56, tz: -1.35 }, // Soot rim 1
    { geo: new THREE.CylinderGeometry(0.32, 0.32, 0.22, 7), color: 0x1f242c, tx: -1.55, ty: 4.1, tz: -0.45 }, // Soot rim 2
  ]);

  // 12. Helipad (4x4): octagonal concrete pad, crisp H marking, corner beacon posts, control booth + radar mast
  const helipad = mergeColoredParts([
    { geo: new THREE.CylinderGeometry(2.18, 2.38, 0.45, 8), color: 0x6c757d, ty: 0.22 }, // Octagonal pad
    { geo: new THREE.CylinderGeometry(1.78, 1.78, 0.08, 8), color: 0x353c45, ty: 0.48 }, // Landing surface
    { geo: new THREE.BoxGeometry(1.4, 0.1, 0.26), color: 0xffd43b, ty: 0.52, tz: -0.55 }, // H left bar
    { geo: new THREE.BoxGeometry(1.4, 0.1, 0.26), color: 0xffd43b, ty: 0.52, tz: 0.55 }, // H right bar
    { geo: new THREE.BoxGeometry(0.26, 0.1, 1.15), color: 0xffd43b, ty: 0.52 }, // H crossbar
    { geo: new THREE.BoxGeometry(0.98, 1.15, 1.24), color: 0xffffff, tx: -1.65, ty: 0.88, tz: -1.18 }, // Control booth
    { geo: new THREE.CylinderGeometry(0.08, 0.1, 1.2, 5), color: 0xadb5bd, tx: -1.65, ty: 1.98, tz: -1.18 }, // Radar mast
    { geo: new THREE.BoxGeometry(0.7, 0.28, 0.12), color: 0xe6edf5, tx: -1.65, ty: 2.55, tz: -1.18, ry: 0.4 }, // Radar dish
    { geo: new THREE.CylinderGeometry(0.1, 0.12, 0.45, 5), color: 0xffb703, tx: 1.65, ty: 0.65, tz: 1.15 }, // Corner beacon 1
    { geo: new THREE.CylinderGeometry(0.1, 0.12, 0.45, 5), color: 0xffb703, tx: 1.65, ty: 0.65, tz: -1.15 }, // Corner beacon 2
    { geo: new THREE.CylinderGeometry(0.1, 0.12, 0.45, 5), color: 0xffb703, tx: -1.65, ty: 0.65, tz: 1.15 }, // Corner beacon 3
  ]);

  // 13. Civilian Small House: warm stucco cottage, terracotta pitched roof, chimney, recessed door & windows
  const civilianSmall = mergeColoredParts([
    { geo: new THREE.BoxGeometry(2.45, 1.55, 2.25), color: 0xe9dec9, ty: 0.78 }, // Stucco walls
    { geo: new THREE.ConeGeometry(1.92, 1.18, 4), color: 0xc95a3d, ty: 2.14, ry: Math.PI * 0.25 }, // Pitched roof
    { geo: new THREE.BoxGeometry(0.32, 0.78, 0.32), color: 0x8d6e63, tx: -0.65, ty: 2.18, tz: -0.4 }, // Chimney
    { geo: new THREE.BoxGeometry(0.16, 0.74, 0.46), color: 0x4a3b32, tx: 1.2, ty: 0.38 }, // Front door
    { geo: new THREE.BoxGeometry(2.52, 0.34, 0.48), color: 0x364352, ty: 0.98, tz: -0.58 }, // Side windows
    { geo: new THREE.BoxGeometry(2.52, 0.34, 0.48), color: 0x364352, ty: 0.98, tz: 0.58 }, // Side windows
    { geo: new THREE.BoxGeometry(0.48, 0.34, 2.32), color: 0x364352, tx: -0.45, ty: 0.98 }, // Cross windows
  ]);

  // 14. Civilian Large Urban Block: multi-story concrete apartment block with cornice, HVAC & crisp window bands
  const civilianLarge = mergeColoredParts([
    { geo: new THREE.BoxGeometry(4.2, 2.8, 3.4), color: 0xd5cfc4, ty: 1.4 },
    { geo: new THREE.BoxGeometry(4.42, 0.34, 3.62), color: 0x6d7987, ty: 2.94 },
    { geo: new THREE.BoxGeometry(1.25, 0.65, 1.12), color: 0x8d99ae, tx: -0.9, ty: 3.35, tz: 0.4 },
    { geo: new THREE.BoxGeometry(0.75, 0.42, 0.75), color: 0x5c6773, tx: 0.95, ty: 3.24, tz: -0.55 },
    { geo: new THREE.BoxGeometry(3.85, 0.4, 3.48), color: 0x364352, ty: 2.0 },
    { geo: new THREE.BoxGeometry(3.85, 0.4, 3.48), color: 0x364352, ty: 1.15 },
    { geo: new THREE.BoxGeometry(4.28, 0.4, 2.9), color: 0x364352, ty: 2.0 },
    { geo: new THREE.BoxGeometry(4.28, 0.4, 2.9), color: 0x364352, ty: 1.15 },
    { geo: new THREE.BoxGeometry(0.22, 0.75, 0.85), color: 0x262d36, tx: 2.08, ty: 0.38 },
  ]);

  // 14b. Persistent Building Collapse Rubble Pile (chunky low-poly broken concrete slabs + charred timber + ash base)
  const rubblePile = mergeColoredParts([
    { geo: new THREE.CylinderGeometry(1.85, 2.15, 0.16, 8), color: 0x2d2a27, ty: 0.08 },
    { geo: new THREE.BoxGeometry(1.55, 0.55, 1.15), color: 0x7b756d, tx: -0.52, ty: 0.34, tz: 0.35, rx: 0.28, ry: 0.42, rz: -0.22 },
    { geo: new THREE.BoxGeometry(1.35, 0.46, 0.95), color: 0x918a80, tx: 0.62, ty: 0.32, tz: -0.4, rx: -0.24, ry: -0.55, rz: 0.18 },
    { geo: new THREE.BoxGeometry(1.1, 0.62, 0.82), color: 0x635d56, tx: 0.08, ty: 0.42, tz: 0.55, rx: 0.15, ry: 0.9, rz: 0.32 },
    { geo: new THREE.BoxGeometry(1.45, 0.18, 0.22), color: 0x4f3829, tx: -0.15, ty: 0.68, tz: -0.1, ry: 0.65, rz: 0.26 },
    { geo: new THREE.BoxGeometry(0.95, 0.24, 0.68), color: 0xa6634b, tx: 0.42, ty: 0.48, tz: 0.18, rx: -0.35, ry: 0.2 },
  ]);

  // 14c. Persistent Ground Scorch Crater (dark charred blast pit + ash ring)
  const scorchCrater = mergeColoredParts([
    { geo: new THREE.CylinderGeometry(1.0, 1.05, 0.04, 10), color: 0x2a2723, ty: 0.02 },
    { geo: new THREE.CylinderGeometry(0.62, 0.68, 0.05, 9), color: 0x151311, ty: 0.03 },
  ]);

  // 14d. Civilian Garrison Rooftop Team Flag (tall dark iron pole + bold unmistakable team-colored banner!)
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
    heliTailRotor,
    heliShadow,
    heliAmmoPods,
    heliEmptyBeacon,
    barracks,
    factory,
    helipad,
    civilianSmall,
    civilianLarge,
    rubblePile,
    scorchCrater,
    garrisonFlag,
    scrap,
    tree,
    bridgeRail,
    selectionRing,
  };
}
