import * as THREE from 'three';

/**
 * Procedural low-poly 3D geometries crafted to the Red Alert 2 Visual Bar (`docs/RA2_VISUAL_BAR.md`):
 * - 75/25 Team-Color Masking via per-vertex `aTeamMask` attribute:
 *   ~75% neutral industrial steel, concrete, dark charcoal treads/vents, glass, hazard yellow;
 *   ~25% crisp team-colored armor/roof trim bands for bold 4-team readability without toy tinting.
 * - Baked dark contact-AO skirts grounding buildings & vehicles cleanly onto terrain.
 * - True silhouette helicopter shadow mesh (fuselage + wings + tail + rotor cross).
 *
 * Coordinate convention (matching docs/WASM_BRIDGE_ABI.md):
 *   +X = Forward (so rotation.y = -heading aligns directly with atan2(dz, dx))
 *   +Y = Up (base rests at y = 0)
 *   +Z = Right
 */

interface ColoredPart {
  geo: THREE.BufferGeometry;
  color: number;
  /** 0.0 = pure neutral industrial material; 1.0 = full team-color painted trim */
  teamMask?: number;
  tx?: number;
  ty?: number;
  tz?: number;
  rx?: number;
  ry?: number;
  rz?: number;
}

/** Solid gable: a triangle `halfW * 2` wide and `height` tall, extruded `length` along x. */
function gablePrism(length: number, halfW: number, height: number): THREE.BufferGeometry {
  const l = length * 0.5;
  const [a, b, c] = [[-l, 0, -halfW], [-l, 0, halfW], [-l, height, 0]];
  const [d, e, f] = [[l, 0, -halfW], [l, 0, halfW], [l, height, 0]];
  const tris = [a, b, c, d, f, e, b, e, f, b, f, c, d, a, c, d, c, f, a, d, e, a, e, b];
  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.BufferAttribute(new Float32Array(tris.flat()), 3));
  return geo;
}

function mergeColoredParts(parts: ColoredPart[]): THREE.BufferGeometry {
  let totalVerts = 0;
  const prepared: Array<{ g: THREE.BufferGeometry; color: THREE.Color; mask: number }> = [];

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
    prepared.push({ g, color: new THREE.Color(p.color), mask: p.teamMask ?? 0.0 });
    p.geo.dispose();
  }

  const positions = new Float32Array(totalVerts * 3);
  const normals = new Float32Array(totalVerts * 3);
  const colors = new Float32Array(totalVerts * 3);
  const teamMasks = new Float32Array(totalVerts);

  let offset = 0;
  for (const { g, color, mask } of prepared) {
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
      teamMasks[offset + i] = mask;
    }
    offset += count;
    g.dispose();
  }

  const merged = new THREE.BufferGeometry();
  merged.setAttribute('position', new THREE.BufferAttribute(positions, 3));
  merged.setAttribute('normal', new THREE.BufferAttribute(normals, 3));
  merged.setAttribute('color', new THREE.BufferAttribute(colors, 3));
  merged.setAttribute('aTeamMask', new THREE.BufferAttribute(teamMasks, 1));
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
  barracks: THREE.BufferGeometry;
  factory: THREE.BufferGeometry;
  helipad: THREE.BufferGeometry;
  civilianSmall: THREE.BufferGeometry;
  civilianLarge: THREE.BufferGeometry;
  /** Stands in for `civilianLarge` on farm maps. */
  barn: THREE.BufferGeometry;
  civilianBlock: THREE.BufferGeometry;
  civilianTower: THREE.BufferGeometry;
  oilDerrick: THREE.BufferGeometry;
  oilPumpjackBeam: THREE.BufferGeometry;
  rubblePile: THREE.BufferGeometry;
  treadTrack: THREE.BufferGeometry;
  garrisonFlag: THREE.BufferGeometry;
  scrap: THREE.BufferGeometry;
  tree: THREE.BufferGeometry;
  bridgeRail: THREE.BufferGeometry;
  selectionRing: THREE.BufferGeometry;
  tankShell: THREE.BufferGeometry;
  artilleryShell: THREE.BufferGeometry;
  smokeShell: THREE.BufferGeometry;
  rocketDart: THREE.BufferGeometry;
  bulletBolt: THREE.BufferGeometry;
}

export function createLowPolyGeometries(): LowPolyGeometrySet {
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
  //    Exact muzzle tip preserved at local (+0.94, +0.56, +0.22) for sim tracer/bazooka alignment!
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

  // 3. Fortified Sandbag Parapet: dark trench ring + stacked burlap sandbags + wooden stakes
  const sandbagParts: ColoredPart[] = [
    { geo: new THREE.CylinderGeometry(0.88, 0.96, 0.08, 10), color: 0x3b3126, ty: 0.04 },
  ];
  const segs = 8;
  for (let i = 0; i < segs; i++) {
    const a = (i / segs) * Math.PI * 2;
    sandbagParts.push({
      geo: new THREE.BoxGeometry(0.36, 0.42, 0.62),
      color: i % 2 === 0 ? 0xd9c293 : 0xc3a672,
      tx: Math.cos(a) * 0.78,
      ty: 0.22,
      tz: Math.sin(a) * 0.78,
      ry: -a,
    });
    if (i % 2 === 0) {
      sandbagParts.push({
        geo: new THREE.CylinderGeometry(0.05, 0.06, 0.54, 5),
        color: 0x523922,
        tx: Math.cos(a + 0.39) * 0.84,
        ty: 0.27,
        tz: Math.sin(a + 0.39) * 0.84,
      });
    }
  }
  const sandbagRing = mergeColoredParts(sandbagParts);

  // 4. Tank Hull (+X forward): RA2 75/25 rule — weathered steel armor hull, dark charcoal treads & engine deck,
  //    bright sloped nose glacis + headlights, crisp team-colored side-skirts & front trim stripe + contact AO plinth
  const tankHull = mergeColoredParts([
    { geo: new THREE.BoxGeometry(2.38, 0.08, 1.96), color: 0x161a20, ty: 0.04 }, // Contact AO ground skirt
    { geo: new THREE.BoxGeometry(2.34, 0.46, 0.46), color: 0x22272e, ty: 0.23, tz: -0.74 }, // Left tread
    { geo: new THREE.BoxGeometry(2.34, 0.46, 0.46), color: 0x22272e, ty: 0.23, tz: 0.74 }, // Right tread
    { geo: new THREE.BoxGeometry(2.18, 0.26, 0.16), color: 0xffffff, teamMask: 1.0, ty: 0.44, tz: -0.94 }, // Left team side-skirt
    { geo: new THREE.BoxGeometry(2.18, 0.26, 0.16), color: 0xffffff, teamMask: 1.0, ty: 0.44, tz: 0.94 }, // Right team side-skirt
    { geo: new THREE.BoxGeometry(1.96, 0.5, 1.24), color: 0x8e99a6, ty: 0.52 }, // Brushed steel main hull
    { geo: new THREE.BoxGeometry(0.32, 0.54, 1.28), color: 0xffffff, teamMask: 1.0, tx: 0.55, ty: 0.52 }, // Hull team chevron band
    { geo: new THREE.BoxGeometry(0.68, 0.34, 1.26), color: 0xd9e1ea, tx: 1.02, ty: 0.46, rz: -0.34 }, // Bright sloped glacis
    { geo: new THREE.BoxGeometry(0.18, 0.16, 0.24), color: 0xffe066, tx: 1.29, ty: 0.56, tz: -0.44 }, // Left headlight
    { geo: new THREE.BoxGeometry(0.18, 0.16, 0.24), color: 0xffe066, tx: 1.29, ty: 0.56, tz: 0.44 }, // Right headlight
    { geo: new THREE.BoxGeometry(0.74, 0.28, 1.06), color: 0x262c34, tx: -0.82, ty: 0.72 }, // Dark rear engine deck
    { geo: new THREE.BoxGeometry(0.24, 0.16, 0.82), color: 0x4b535e, tx: -1.06, ty: 0.84 }, // Exhaust louver
  ]);

  // 5. Tank Turret (+X barrel): neutral steel chassis + bold team top armor & side cheeks + dark gunmetal barrel + muzzle brake
  const tankTurret = mergeColoredParts([
    { geo: new THREE.BoxGeometry(1.18, 0.44, 1.06), color: 0x9aa6b4, tx: -0.02, ty: 0.96 }, // Steel turret housing
    { geo: new THREE.BoxGeometry(0.92, 0.14, 1.12), color: 0xffffff, teamMask: 1.0, tx: 0.02, ty: 1.16 }, // Vivid team turret roof plate
    { geo: new THREE.BoxGeometry(0.46, 0.34, 0.82), color: 0x6c7785, tx: -0.74, ty: 1.0 }, // Rear bustle stowage
    { geo: new THREE.CylinderGeometry(0.26, 0.28, 0.2, 6), color: 0x353c46, tx: -0.18, ty: 1.3, tz: -0.2 }, // Cupola hatch
    { geo: new THREE.BoxGeometry(0.34, 0.32, 0.48), color: 0x3a424d, tx: 0.58, ty: 0.98 }, // Heavy gun mantlet
    { geo: new THREE.CylinderGeometry(0.13, 0.16, 1.78, 6), color: 0x262d37, tx: 1.34, ty: 1.0, rz: Math.PI * 0.5 }, // Gunmetal barrel
    { geo: new THREE.CylinderGeometry(0.22, 0.22, 0.34, 6), color: 0xe6edf5, tx: 2.24, ty: 1.0, rz: Math.PI * 0.5 }, // Bright steel muzzle brake
  ]);

  // 6. Helicopter Body (+X forward): 75/25 gunship — brushed steel fuselage, cyan glass canopy, dark skids/turbines,
  //    bold team nose/side stripes + team tail fin
  const heliBody = mergeColoredParts([
    { geo: new THREE.BoxGeometry(2.04, 0.62, 0.86), color: 0x9ba7b5, ty: 0.5 }, // Brushed steel fuselage
    { geo: new THREE.BoxGeometry(1.32, 0.24, 0.94), color: 0xffffff, teamMask: 1.0, tx: -0.08, ty: 0.56 }, // Vivid team side & dorsal band
    { geo: new THREE.BoxGeometry(0.84, 0.42, 0.72), color: 0x7ce6fc, tx: 1.06, ty: 0.46, rz: -0.18 }, // Specular glass canopy
    { geo: new THREE.BoxGeometry(0.36, 0.24, 0.36), color: 0x262c34, tx: 1.24, ty: 0.2 }, // Chin gun turret
    { geo: new THREE.CylinderGeometry(0.18, 0.2, 1.12, 6), color: 0x5c6673, tx: -0.1, ty: 0.84, tz: -0.34, rz: Math.PI * 0.5 }, // Left turbine
    { geo: new THREE.CylinderGeometry(0.18, 0.2, 1.12, 6), color: 0x5c6673, tx: -0.1, ty: 0.84, tz: 0.34, rz: Math.PI * 0.5 }, // Right turbine
    { geo: new THREE.BoxGeometry(1.78, 0.24, 0.24), color: 0x8c98a6, tx: -1.66, ty: 0.58 }, // Tail boom
    { geo: new THREE.BoxGeometry(0.38, 0.82, 0.18), color: 0xffffff, teamMask: 1.0, tx: -2.44, ty: 0.84 }, // Team tail fin
    { geo: new THREE.BoxGeometry(0.54, 0.14, 2.38), color: 0x7c8896, tx: 0.16, ty: 0.38 }, // Stub wings
    { geo: new THREE.BoxGeometry(0.56, 0.16, 0.38), color: 0xffffff, teamMask: 1.0, tx: 0.16, ty: 0.4, tz: -1.04 }, // Left wingtip stripe
    { geo: new THREE.BoxGeometry(0.56, 0.16, 0.38), color: 0xffffff, teamMask: 1.0, tx: 0.16, ty: 0.4, tz: 1.04 }, // Right wingtip stripe
    { geo: new THREE.CylinderGeometry(0.2, 0.2, 0.78, 6), color: 0x353c46, tx: 0.26, ty: 0.24, tz: -1.0, rz: Math.PI * 0.5 }, // Left rocket pod
    { geo: new THREE.CylinderGeometry(0.2, 0.2, 0.78, 6), color: 0x353c46, tx: 0.26, ty: 0.24, tz: 1.0, rz: Math.PI * 0.5 }, // Right rocket pod
    { geo: new THREE.BoxGeometry(1.65, 0.08, 0.1), color: 0x262c34, tx: 0.1, ty: 0.04, tz: -0.48 }, // Left skid
    { geo: new THREE.BoxGeometry(1.65, 0.08, 0.1), color: 0x262c34, tx: 0.1, ty: 0.04, tz: 0.48 }, // Right skid
    { geo: new THREE.CylinderGeometry(0.13, 0.16, 0.38, 6), color: 0x262c34, ty: 0.96 }, // Rotor mast
  ]);

  // 7a. Helicopter Main Spinning Rotor
  const heliRotor = mergeColoredParts([
    { geo: new THREE.BoxGeometry(3.75, 0.06, 0.2), color: 0x20252d, ty: 1.14 },
    { geo: new THREE.BoxGeometry(0.2, 0.06, 3.75), color: 0x20252d, ty: 1.14 },
  ]);

  // 7b. Helicopter Spinning Tail Rotor
  const heliTailRotor = mergeColoredParts([
    { geo: new THREE.BoxGeometry(0.92, 0.12, 0.06), color: 0x20252d },
    { geo: new THREE.BoxGeometry(0.12, 0.92, 0.06), color: 0x20252d },
  ]);

  // 10. Barracks (4x4): RA2 concrete apron + contact AO, steel Quonset roof with ribs & team crest,
  //     front door on +X (exact alignment with sim spawn!), yellow door header, sandbag bunker, drums, radio mast
  const barracks = mergeColoredParts([
    { geo: new THREE.BoxGeometry(4.25, 0.06, 4.25), color: 0x1d232b, ty: 0.03 }, // Contact AO skirt
    { geo: new THREE.BoxGeometry(4.0, 0.26, 4.0), color: 0x5c646e, ty: 0.14 }, // Weathered concrete pad
    { geo: new THREE.BoxGeometry(3.32, 1.08, 2.86), color: 0xb6c0cc, ty: 0.8 }, // Concrete/steel lower walls
    {
      geo: new THREE.CylinderGeometry(1.42, 1.42, 3.34, 8, 1, false, 0, Math.PI),
      color: 0x9aa6b4,
      ty: 1.32,
      rx: -Math.PI * 0.5,
      rz: Math.PI * 0.5,
    }, // Brushed-steel Quonset roof
    // Structural steel Quonset ribs
    { geo: new THREE.BoxGeometry(0.14, 1.56, 2.94), color: 0x626c78, tx: -1.1, ty: 1.62 },
    { geo: new THREE.BoxGeometry(0.14, 1.56, 2.94), color: 0x626c78, tx: 0.0, ty: 1.62 },
    { geo: new THREE.BoxGeometry(0.14, 1.56, 2.94), color: 0x626c78, tx: 1.1, ty: 1.62 },
    // Vivid 25% team-color trim: roof crest + side trim strips
    { geo: new THREE.BoxGeometry(3.4, 0.36, 1.16), color: 0xffffff, teamMask: 1.0, ty: 2.66 },
    { geo: new THREE.BoxGeometry(3.38, 0.22, 2.94), color: 0xffffff, teamMask: 1.0, ty: 0.62 },
    // Front door on +X face + hazard lintel + sandbag sentry box
    { geo: new THREE.BoxGeometry(0.88, 1.08, 1.12), color: 0x1e242c, tx: 1.48, ty: 0.82 },
    { geo: new THREE.BoxGeometry(0.22, 0.16, 1.24), color: 0xf4c430, tx: 1.88, ty: 1.42 },
    { geo: new THREE.BoxGeometry(0.45, 0.42, 1.45), color: 0xcab080, tx: 1.78, ty: 0.46 },
    // Industrial props (oil drums + radio mast)
    { geo: new THREE.CylinderGeometry(0.18, 0.18, 0.48, 6), color: 0xd97706, tx: -1.65, ty: 0.5, tz: 1.45 },
    { geo: new THREE.CylinderGeometry(0.18, 0.18, 0.48, 6), color: 0x475569, tx: -1.25, ty: 0.5, tz: 1.55 },
    { geo: new THREE.CylinderGeometry(0.07, 0.11, 2.55, 5), color: 0xadb5bd, tx: -1.15, ty: 2.9, tz: -1.1 },
    { geo: new THREE.BoxGeometry(0.24, 0.24, 0.24), color: 0xff595e, tx: -1.15, ty: 4.2, tz: -1.1 },
  ]);

  // 11. Factory (5x5): RA2 concrete courtyard apron, yellow-black hazard vehicle bay ramp,
  //     weathered steel hall, 3-bay sawtooth roof with team crests, crane jib, twin blackened smokestacks
  const factory = mergeColoredParts([
    { geo: new THREE.BoxGeometry(5.4, 0.06, 5.4), color: 0x1a2028, ty: 0.03 }, // Contact AO skirt
    { geo: new THREE.BoxGeometry(5.15, 0.28, 5.15), color: 0x565f6a, ty: 0.16 }, // Heavy concrete apron
    { geo: new THREE.BoxGeometry(4.42, 2.08, 4.16), color: 0xa2aebc, ty: 1.34 }, // Brushed steel main hall
    { geo: new THREE.BoxGeometry(4.48, 0.28, 4.22), color: 0xffffff, teamMask: 1.0, ty: 0.68 }, // Team hull trim band
    // 3 sawtooth industrial roof bays (neutral steel roof + vivid team crest edge)
    { geo: new THREE.BoxGeometry(4.48, 0.48, 1.14), color: 0x808d9c, ty: 2.6, tz: -1.25, rx: 0.22 },
    { geo: new THREE.BoxGeometry(4.48, 0.48, 1.14), color: 0x808d9c, ty: 2.6, tz: 0.0, rx: 0.22 },
    { geo: new THREE.BoxGeometry(4.48, 0.48, 1.14), color: 0x808d9c, ty: 2.6, tz: 1.25, rx: 0.22 },
    { geo: new THREE.BoxGeometry(4.52, 0.22, 0.36), color: 0xffffff, teamMask: 1.0, ty: 2.86, tz: -1.48 },
    { geo: new THREE.BoxGeometry(4.52, 0.22, 0.36), color: 0xffffff, teamMask: 1.0, ty: 2.86, tz: -0.22 },
    { geo: new THREE.BoxGeometry(4.52, 0.22, 0.36), color: 0xffffff, teamMask: 1.0, ty: 2.86, tz: 1.02 },
    // Recessed vehicle exit bay (+X) with alternating yellow-black hazard striping
    { geo: new THREE.BoxGeometry(0.75, 1.56, 2.22), color: 0x1b2028, tx: 2.02, ty: 1.06 },
    { geo: new THREE.BoxGeometry(0.24, 0.22, 2.4), color: 0xf4c430, tx: 2.28, ty: 1.92 },
    { geo: new THREE.BoxGeometry(0.26, 0.24, 0.38), color: 0x1e242c, tx: 2.29, ty: 1.92, tz: -0.72 },
    { geo: new THREE.BoxGeometry(0.26, 0.24, 0.38), color: 0x1e242c, tx: 2.29, ty: 1.92, tz: 0.0 },
    { geo: new THREE.BoxGeometry(0.26, 0.24, 0.38), color: 0x1e242c, tx: 2.29, ty: 1.92, tz: 0.72 },
    { geo: new THREE.BoxGeometry(0.65, 0.14, 2.34), color: 0x3b424c, tx: 2.48, ty: 0.22 }, // Exit ramp plate
    // Industrial crane post + yellow jib on front-left corner
    { geo: new THREE.CylinderGeometry(0.14, 0.16, 1.85, 6), color: 0xd99b00, tx: 1.75, ty: 1.25, tz: -1.78 },
    { geo: new THREE.BoxGeometry(1.15, 0.16, 0.18), color: 0xf4c430, tx: 2.15, ty: 2.1, tz: -1.52, ry: -0.45 },
    // Twin tall blackened smokestacks
    { geo: new THREE.CylinderGeometry(0.28, 0.36, 2.75, 7), color: 0x495057, tx: -1.55, ty: 3.3, tz: -1.35 },
    { geo: new THREE.CylinderGeometry(0.28, 0.36, 2.25, 7), color: 0x495057, tx: -1.55, ty: 3.06, tz: -0.45 },
    { geo: new THREE.CylinderGeometry(0.32, 0.32, 0.24, 7), color: 0x1c2026, tx: -1.55, ty: 4.68, tz: -1.35 },
    { geo: new THREE.CylinderGeometry(0.32, 0.32, 0.24, 7), color: 0x1c2026, tx: -1.55, ty: 4.18, tz: -0.45 },
  ]);

  // 12. Helipad (4x4): octagonal concrete pad + contact AO, dark asphalt circle, bold yellow H,
  //     prominent perimeter team trim bands + team-trimmed control booth, corner beacons, radar dish
  const helipad = mergeColoredParts([
    { geo: new THREE.CylinderGeometry(2.42, 2.55, 0.06, 8), color: 0x1a2028, ty: 0.03 }, // Contact AO skirt
    { geo: new THREE.CylinderGeometry(2.22, 2.4, 0.42, 8), color: 0x67707b, ty: 0.22 }, // Concrete pad
    // Prominent perimeter team-color flank stripes facing all sides (unmistakable team read from iso angle!)
    { geo: new THREE.BoxGeometry(0.28, 0.24, 1.95), color: 0xffffff, teamMask: 1.0, tx: 2.12, ty: 0.34 },
    { geo: new THREE.BoxGeometry(1.95, 0.24, 0.28), color: 0xffffff, teamMask: 1.0, tz: 2.12, ty: 0.34 },
    { geo: new THREE.CylinderGeometry(1.82, 1.82, 0.08, 8), color: 0x303740, ty: 0.46 }, // Asphalt landing circle
    { geo: new THREE.BoxGeometry(1.42, 0.1, 0.26), color: 0xf4c430, ty: 0.51, tz: -0.55 }, // H left bar
    { geo: new THREE.BoxGeometry(1.42, 0.1, 0.26), color: 0xf4c430, ty: 0.51, tz: 0.55 }, // H right bar
    { geo: new THREE.BoxGeometry(0.26, 0.1, 1.15), color: 0xf4c430, ty: 0.51 }, // H crossbar
    { geo: new THREE.BoxGeometry(1.0, 1.12, 1.24), color: 0x9aa6b4, tx: -1.65, ty: 0.86, tz: -1.18 }, // Control booth
    { geo: new THREE.BoxGeometry(1.08, 0.42, 1.32), color: 0xffffff, teamMask: 1.0, tx: -1.65, ty: 1.3, tz: -1.18 }, // Team booth cap
    { geo: new THREE.BoxGeometry(0.18, 0.32, 0.72), color: 0x263544, tx: -1.14, ty: 0.96, tz: -1.18 }, // Dark smoked control glass
    { geo: new THREE.CylinderGeometry(0.08, 0.1, 1.2, 5), color: 0xadb5bd, tx: -1.65, ty: 2.02, tz: -1.18 }, // Radar mast
    { geo: new THREE.BoxGeometry(0.72, 0.28, 0.12), color: 0xe6edf5, tx: -1.65, ty: 2.58, tz: -1.18, ry: 0.4 }, // Radar dish
    { geo: new THREE.CylinderGeometry(0.1, 0.12, 0.48, 5), color: 0xffb703, tx: 1.65, ty: 0.66, tz: 1.15 },
    { geo: new THREE.CylinderGeometry(0.1, 0.12, 0.48, 5), color: 0xffb703, tx: 1.65, ty: 0.66, tz: -1.15 },
    { geo: new THREE.CylinderGeometry(0.1, 0.12, 0.48, 5), color: 0xffb703, tx: -1.65, ty: 0.66, tz: 1.15 },
  ]);

  // 13. Civilian Small House: stone stoop, warm sunlit stucco walls, pitched terracotta roof,
  //     stone chimney, recessed dark doorway & framed windows
  const civilianSmall = mergeColoredParts([
    { geo: new THREE.BoxGeometry(2.68, 0.18, 2.48), color: 0x7e786c, ty: 0.09 }, // Weathered stone foundation
    { geo: new THREE.BoxGeometry(2.42, 1.52, 2.22), color: 0xede3cf, ty: 0.9 }, // Warm sunlit stucco walls
    { geo: new THREE.ConeGeometry(1.94, 1.2, 4), color: 0xc8583a, ty: 2.24, ry: Math.PI * 0.25 }, // Terracotta roof
    { geo: new THREE.BoxGeometry(0.32, 0.8, 0.32), color: 0x8a6c5e, tx: -0.65, ty: 2.24, tz: -0.4 }, // Chimney
    { geo: new THREE.BoxGeometry(0.18, 0.76, 0.48), color: 0x523e32, tx: 1.18, ty: 0.5 }, // Recessed front door
    { geo: new THREE.BoxGeometry(2.5, 0.36, 0.48), color: 0x344354, ty: 1.08, tz: -0.56 },
    { geo: new THREE.BoxGeometry(2.5, 0.36, 0.48), color: 0x344354, ty: 1.08, tz: 0.56 },
    { geo: new THREE.BoxGeometry(0.48, 0.36, 2.3), color: 0x344354, tx: -0.45, ty: 1.08 },
  ]);

  // 14. Civilian Large Urban Block: stone plaza plinth, multi-story concrete facade,
  //     cornice parapet, rooftop stair penthouse + dual HVAC units + recessed window bands
  const civilianLarge = mergeColoredParts([
    { geo: new THREE.BoxGeometry(4.44, 0.2, 3.64), color: 0x7b756b, ty: 0.1 }, // Ground plinth
    { geo: new THREE.BoxGeometry(4.2, 2.75, 3.4), color: 0xd9d2c5, ty: 1.48 }, // Concrete block
    { geo: new THREE.BoxGeometry(4.42, 0.32, 3.62), color: 0x768392, ty: 2.98 }, // Cornice rim
    { geo: new THREE.BoxGeometry(3.85, 0.12, 3.05), color: 0x566170, ty: 3.16 }, // Tar roof inner deck
    { geo: new THREE.BoxGeometry(1.25, 0.68, 1.12), color: 0x919eb2, tx: -0.95, ty: 3.44, tz: 0.42 }, // Stair penthouse
    { geo: new THREE.BoxGeometry(0.72, 0.38, 0.72), color: 0x67727f, tx: 0.95, ty: 3.36, tz: -0.58 }, // HVAC 1
    { geo: new THREE.BoxGeometry(0.6, 0.32, 0.56), color: 0x7a8694, tx: 0.88, ty: 3.32, tz: 0.48 }, // HVAC 2
    { geo: new THREE.BoxGeometry(3.85, 0.42, 3.48), color: 0x334152, ty: 2.12 },
    { geo: new THREE.BoxGeometry(3.85, 0.42, 3.48), color: 0x334152, ty: 1.24 },
    { geo: new THREE.BoxGeometry(4.28, 0.42, 2.9), color: 0x334152, ty: 2.12 },
    { geo: new THREE.BoxGeometry(4.28, 0.42, 2.9), color: 0x334152, ty: 1.24 },
    { geo: new THREE.BoxGeometry(0.24, 0.8, 0.9), color: 0x2a333f, tx: 2.08, ty: 0.48 },
  ]);

  // 14-barn. Red barn with white trim and a grain silo, the same footprint and height as 14
  const barn = mergeColoredParts([
    { geo: new THREE.BoxGeometry(4.44, 0.16, 3.64), color: 0x7b6f5c, ty: 0.08 }, // Packed earth yard
    { geo: new THREE.BoxGeometry(3.1, 1.6, 3.0), color: 0xe0553f, tx: -0.5, ty: 0.95 }, // Plank walls
    { geo: gablePrism(3.1, 1.5, 1.35), color: 0xe0553f, tx: -0.5, ty: 1.75 }, // Gable ends
    { geo: new THREE.BoxGeometry(3.4, 0.14, 2.2), color: 0x8a8580, tx: -0.5, ty: 2.42, tz: 0.82, rx: 0.735 }, // Roof
    { geo: new THREE.BoxGeometry(3.4, 0.14, 2.2), color: 0x7d7873, tx: -0.5, ty: 2.42, tz: -0.82, rx: -0.735 },
    { geo: new THREE.BoxGeometry(0.08, 1.24, 1.24), color: 0x7d2a1f, tx: 1.07, ty: 0.8 }, // Big doors
    { geo: new THREE.BoxGeometry(0.1, 0.12, 1.42), color: 0xeee6d8, tx: 1.08, ty: 1.46 },
    { geo: new THREE.BoxGeometry(0.1, 1.3, 0.1), color: 0xeee6d8, tx: 1.08, ty: 0.8, tz: 0.66 },
    { geo: new THREE.BoxGeometry(0.1, 1.3, 0.1), color: 0xeee6d8, tx: 1.08, ty: 0.8, tz: -0.66 },
    { geo: new THREE.BoxGeometry(0.1, 1.62, 0.09), color: 0xeee6d8, tx: 1.09, ty: 0.8, rx: 0.79 },
    { geo: new THREE.BoxGeometry(0.1, 1.62, 0.09), color: 0xeee6d8, tx: 1.09, ty: 0.8, rx: -0.79 },
    { geo: new THREE.BoxGeometry(0.1, 0.5, 0.5), color: 0x3a2b24, tx: 1.06, ty: 2.15 }, // Hayloft hatch
    { geo: new THREE.BoxGeometry(0.44, 0.4, 3.06), color: 0x3a2b24, tx: -1.2, ty: 1.12 }, // Side windows
    { geo: new THREE.BoxGeometry(0.44, 0.4, 3.06), color: 0x3a2b24, tx: 0.1, ty: 1.12 },
    { geo: new THREE.CylinderGeometry(0.52, 0.52, 2.7, 10), color: 0xb9bdc0, tx: 1.62, ty: 1.45, tz: 1.2 }, // Silo
    { geo: new THREE.CylinderGeometry(0.55, 0.55, 0.12, 10), color: 0x8b9196, tx: 1.62, ty: 1.7, tz: 1.2 },
    { geo: new THREE.SphereGeometry(0.54, 10, 5, 0, Math.PI * 2, 0, Math.PI * 0.5), color: 0x8f969c, tx: 1.62, ty: 2.78, tz: 1.2 },
  ]);

  // 14-block. Apartment Block (6x6): shopfront base with awnings, two window storeys, balconies,
  //           parapet roof with stair house, water tank and vents
  const civilianBlock = mergeColoredParts([
    { geo: new THREE.BoxGeometry(5.8, 0.2, 5.8), color: 0x7b756b, ty: 0.1 },
    { geo: new THREE.BoxGeometry(5.3, 1.2, 5.3), color: 0x9c8f7e, ty: 0.8 }, // Shopfront storey
    { geo: new THREE.BoxGeometry(5.38, 0.62, 4.5), color: 0x2f3b49, ty: 0.72 }, // Shop windows
    { geo: new THREE.BoxGeometry(4.5, 0.62, 5.38), color: 0x2f3b49, ty: 0.72 },
    { geo: new THREE.BoxGeometry(5.72, 0.14, 4.7), color: 0xa8573f, ty: 1.24 }, // Awnings
    { geo: new THREE.BoxGeometry(4.7, 0.14, 5.72), color: 0xa8573f, ty: 1.24 },
    { geo: new THREE.BoxGeometry(5.1, 2.8, 5.1), color: 0xd8c7a6, ty: 2.7 }, // Upper storeys
    { geo: new THREE.BoxGeometry(5.18, 0.52, 4.3), color: 0x334152, ty: 2.15 },
    { geo: new THREE.BoxGeometry(4.3, 0.52, 5.18), color: 0x334152, ty: 2.15 },
    { geo: new THREE.BoxGeometry(5.18, 0.52, 4.3), color: 0x334152, ty: 3.25 },
    { geo: new THREE.BoxGeometry(4.3, 0.52, 5.18), color: 0x334152, ty: 3.25 },
    { geo: new THREE.BoxGeometry(5.22, 0.6, 0.3), color: 0xc9b690, ty: 2.7, tz: 1.05 }, // Facade piers
    { geo: new THREE.BoxGeometry(5.22, 2.6, 0.3), color: 0xcdbb96, ty: 2.7, tz: -0.72 },
    { geo: new THREE.BoxGeometry(5.22, 2.6, 0.3), color: 0xcdbb96, ty: 2.7, tz: 0.72 },
    { geo: new THREE.BoxGeometry(0.3, 2.6, 5.22), color: 0xcdbb96, ty: 2.7, tx: -0.72 },
    { geo: new THREE.BoxGeometry(0.3, 2.6, 5.22), color: 0xcdbb96, ty: 2.7, tx: 0.72 },
    { geo: new THREE.BoxGeometry(5.36, 0.34, 5.36), color: 0x8a7f70, ty: 4.2 }, // Parapet
    { geo: new THREE.BoxGeometry(4.8, 0.1, 4.8), color: 0x5a636e, ty: 4.36 }, // Roof deck
    { geo: new THREE.BoxGeometry(1.5, 0.6, 1.3), color: 0xb9ab93, tx: -1.3, ty: 4.66, tz: 1.1 }, // Stair house
    { geo: new THREE.CylinderGeometry(0.52, 0.52, 0.5, 10), color: 0x8f6a4b, tx: 1.35, ty: 4.62, tz: -1.2 }, // Water tank
    { geo: new THREE.BoxGeometry(0.8, 0.3, 0.8), color: 0x7a8694, tx: 1.25, ty: 4.52, tz: 1.1 }, // Vents
    { geo: new THREE.BoxGeometry(0.6, 0.26, 0.6), color: 0x67727f, tx: -1.3, ty: 4.5, tz: -1.3 },
  ]);

  // 14-tower. Office Tower (8x8): wide podium, stepped glass shaft and roof plant. Kept under 8 units
  //           tall so that it hides as little as possible behind it.
  const civilianTower = mergeColoredParts([
    { geo: new THREE.BoxGeometry(7.7, 0.2, 7.7), color: 0x7b756b, ty: 0.1 },
    { geo: new THREE.BoxGeometry(7.1, 1.7, 7.1), color: 0xb7ae9e, ty: 1.05 }, // Podium
    { geo: new THREE.BoxGeometry(7.18, 0.8, 6.1), color: 0x2f4255, ty: 0.95 },
    { geo: new THREE.BoxGeometry(6.1, 0.8, 7.18), color: 0x2f4255, ty: 0.95 },
    { geo: new THREE.BoxGeometry(7.3, 0.22, 7.3), color: 0x8c96a1, ty: 1.96 }, // Podium terrace
    { geo: new THREE.BoxGeometry(5.6, 4.7, 5.6), color: 0xaab6bf, ty: 4.4 }, // Shaft
    ...[2.75, 3.65, 4.55, 5.45, 6.3].flatMap((ty) => [
      { geo: new THREE.BoxGeometry(5.68, 0.52, 4.9), color: 0x3a6079, ty },
      { geo: new THREE.BoxGeometry(4.9, 0.52, 5.68), color: 0x3a6079, ty },
    ]),
    { geo: new THREE.BoxGeometry(5.76, 4.6, 0.34), color: 0xc3ccd2, ty: 4.4 }, // Centre fins
    { geo: new THREE.BoxGeometry(0.34, 4.6, 5.76), color: 0xc3ccd2, ty: 4.4 },
    { geo: new THREE.BoxGeometry(5.84, 0.36, 5.84), color: 0x8792a0, ty: 6.86 }, // Crown
    { geo: new THREE.BoxGeometry(5.3, 0.1, 5.3), color: 0x515c68, ty: 7.05 },
    { geo: new THREE.BoxGeometry(2.6, 0.7, 2.2), color: 0x9aa6b3, tx: -0.8, ty: 7.4, tz: 0.7 }, // Plant room
    { geo: new THREE.BoxGeometry(1.1, 0.4, 1.1), color: 0x67727f, tx: 1.6, ty: 7.26, tz: -1.4 },
    { geo: new THREE.BoxGeometry(1.1, 0.4, 1.1), color: 0x7a8694, tx: 1.6, ty: 7.26, tz: 0.9 },
    { geo: new THREE.BoxGeometry(1.6, 0.05, 1.6), color: 0xd8b34a, tx: -1.4, ty: 7.12, tz: -1.5 }, // Pad marking
  ]);

  // 14a. Red Alert 2-Inspired Oil Derrick (4x4 footprint, deep grounded plinth for hilltops,
  //      bright sunlit steel lattice derrick tower, pressurized crude storage tank with bold team trim,
  //      team-colored wellpad curbs & tower collar, and Samson A-frame pumpjack pivoting at (+0.68, +2.02, +0.22))
  const oilDerrick = mergeColoredParts([
    // Deep hilltop foundation skirt (extends -0.44 below y=0 so sloped hilltop corners never float)
    { geo: new THREE.BoxGeometry(4.18, 0.6, 4.18), color: 0x5b646f, ty: -0.14 },
    // Ground contact AO border
    { geo: new THREE.BoxGeometry(4.36, 0.08, 4.36), color: 0x232a32, ty: 0.04 },
    // Sunlit industrial concrete wellpad deck
    { geo: new THREE.BoxGeometry(3.88, 0.24, 3.88), color: 0x9ea7b2, ty: 0.22 },
    // Bold team-colored perimeter deck safety curbs (immediately readable team ownership from all angles!)
    { geo: new THREE.BoxGeometry(2.92, 0.14, 0.2), color: 0xffffff, teamMask: 1.0, ty: 0.38, tz: 1.82 },
    { geo: new THREE.BoxGeometry(2.92, 0.14, 0.2), color: 0xffffff, teamMask: 1.0, ty: 0.38, tz: -1.82 },
    { geo: new THREE.BoxGeometry(0.2, 0.14, 2.92), color: 0xffffff, teamMask: 1.0, tx: 1.82, ty: 0.38 },
    { geo: new THREE.BoxGeometry(0.2, 0.14, 2.92), color: 0xffffff, teamMask: 1.0, tx: -1.82, ty: 0.38 },
    // Hazard-yellow corner safety bollards
    { geo: new THREE.BoxGeometry(0.24, 0.36, 0.24), color: 0xf4c430, tx: 1.72, ty: 0.44, tz: 1.72 },
    { geo: new THREE.BoxGeometry(0.24, 0.36, 0.24), color: 0xf4c430, tx: -1.72, ty: 0.44, tz: 1.72 },
    { geo: new THREE.BoxGeometry(0.24, 0.36, 0.24), color: 0xf4c430, tx: 1.72, ty: 0.44, tz: -1.72 },
    { geo: new THREE.BoxGeometry(0.24, 0.36, 0.24), color: 0xf4c430, tx: -1.72, ty: 0.44, tz: -1.72 },

    // Tall 4-leg tapered galvanized steel lattice derrick tower centered at (-0.72, z=-0.52)
    { geo: new THREE.BoxGeometry(1.56, 0.28, 1.56), color: 0x687482, tx: -0.72, ty: 0.44, tz: -0.52 },
    // Team-colored tower base collar
    { geo: new THREE.BoxGeometry(1.42, 0.24, 1.42), color: 0xffffff, teamMask: 1.0, tx: -0.72, ty: 0.66, tz: -0.52 },
    // 4 tapered sunlit steel corner legs leaning inward toward crown block
    { geo: new THREE.BoxGeometry(0.16, 4.18, 0.16), color: 0x7c8a9a, tx: -1.24, ty: 2.48, tz: -1.04, rx: 0.11, rz: -0.11 },
    { geo: new THREE.BoxGeometry(0.16, 4.18, 0.16), color: 0x7c8a9a, tx: -0.2, ty: 2.48, tz: -1.04, rx: 0.11, rz: 0.11 },
    { geo: new THREE.BoxGeometry(0.16, 4.18, 0.16), color: 0x7c8a9a, tx: -1.24, ty: 2.48, tz: 0.0, rx: -0.11, rz: -0.11 },
    { geo: new THREE.BoxGeometry(0.16, 4.18, 0.16), color: 0x7c8a9a, tx: -0.2, ty: 2.48, tz: 0.0, rx: -0.11, rz: 0.11 },
    // Horizontal collar rings at 3 tiers
    { geo: new THREE.BoxGeometry(1.24, 0.13, 1.24), color: 0x63707f, tx: -0.72, ty: 1.52, tz: -0.52 },
    { geo: new THREE.BoxGeometry(1.0, 0.13, 1.0), color: 0x63707f, tx: -0.72, ty: 2.52, tz: -0.52 },
    { geo: new THREE.BoxGeometry(0.78, 0.13, 0.78), color: 0x63707f, tx: -0.72, ty: 3.74, tz: -0.52 },
    // Bold team-colored rig identification collar band (aTeamMask = 1.0)
    { geo: new THREE.BoxGeometry(0.96, 0.72, 0.96), color: 0xffffff, teamMask: 1.0, tx: -0.72, ty: 3.12, tz: -0.52 },
    // Crown block with team-colored fascia & warning beacon at tower apex (y ~ 4.78)
    { geo: new THREE.BoxGeometry(0.82, 0.24, 0.82), color: 0xffffff, teamMask: 1.0, tx: -0.72, ty: 4.5, tz: -0.52 },
    { geo: new THREE.BoxGeometry(0.68, 0.12, 0.68), color: 0x6c7886, tx: -0.72, ty: 4.66, tz: -0.52 },
    { geo: new THREE.CylinderGeometry(0.16, 0.2, 0.28, 8), color: 0xff9636, tx: -0.72, ty: 4.82, tz: -0.52 },

    // Pressurized cylindrical crude-oil storage tank at front-left (-0.82, z=+0.94)
    { geo: new THREE.CylinderGeometry(0.78, 0.82, 1.48, 12), color: 0x92a0b0, tx: -0.82, ty: 1.08, tz: 0.94 },
    // Wide vivid team-colored paint stripe wrapping storage tank (aTeamMask = 1.0)
    { geo: new THREE.CylinderGeometry(0.825, 0.825, 0.68, 12), color: 0xffffff, teamMask: 1.0, tx: -0.82, ty: 1.14, tz: 0.94 },
    // Tank top rim & team-colored inspection dome cap
    { geo: new THREE.CylinderGeometry(0.68, 0.78, 0.18, 12), color: 0x768392, tx: -0.82, ty: 1.88, tz: 0.94 },
    { geo: new THREE.CylinderGeometry(0.28, 0.3, 0.18, 8), color: 0xffffff, teamMask: 1.0, tx: -0.82, ty: 2.02, tz: 0.94 },
    // Overhead steel pipe manifold connecting tank to tower & wellhead
    { geo: new THREE.CylinderGeometry(0.1, 0.1, 1.4, 6), color: 0x8491a0, tx: -0.76, ty: 1.55, tz: 0.18, rx: Math.PI * 0.5 },
    { geo: new THREE.CylinderGeometry(0.09, 0.09, 1.5, 6), color: 0x8491a0, tx: 0.1, ty: 0.72, tz: 0.88, rz: Math.PI * 0.5 },

    // Samson A-frame pumpjack support post & wellhead on right side (pivot at x=+0.68, y=+2.02, z=+0.22)
    { geo: new THREE.BoxGeometry(0.22, 1.78, 0.22), color: 0x728090, tx: 0.42, ty: 1.16, tz: 0.22, rz: -0.17 },
    { geo: new THREE.BoxGeometry(0.22, 1.78, 0.22), color: 0x728090, tx: 0.94, ty: 1.16, tz: 0.22, rz: 0.17 },
    { geo: new THREE.BoxGeometry(0.32, 0.24, 0.42), color: 0x586473, tx: 0.68, ty: 2.02, tz: 0.22 },
    // Motor gearbox housing behind Samson post with team-colored control cabinet panel
    { geo: new THREE.BoxGeometry(0.76, 0.72, 0.84), color: 0x788594, tx: -0.05, ty: 0.68, tz: 0.22 },
    { geo: new THREE.BoxGeometry(0.56, 0.52, 0.9), color: 0xffffff, teamMask: 1.0, tx: -0.05, ty: 0.74, tz: 0.22 },
    // Wellhead pipe casing & Christmas-tree valve below horsehead at (+1.52, z=+0.22)
    { geo: new THREE.CylinderGeometry(0.2, 0.26, 0.86, 8), color: 0x6a7684, tx: 1.52, ty: 0.74, tz: 0.22 },
    { geo: new THREE.BoxGeometry(0.46, 0.14, 0.16), color: 0xe8ad2c, tx: 1.52, ty: 1.02, tz: 0.22 },
    // Industrial oil drums at front-right corner for RA2 ground-level detail
    { geo: new THREE.CylinderGeometry(0.22, 0.22, 0.56, 8), color: 0x687686, tx: 1.24, ty: 0.6, tz: 1.28 },
    { geo: new THREE.CylinderGeometry(0.22, 0.22, 0.56, 8), color: 0xe8ad2c, tx: 0.78, ty: 0.6, tz: 1.42 },
  ]);

  // 14a-2. Separate Animated Oil Derrick Pumpjack Walking Beam ("nodding donkey")
  //        Local origin (0,0,0) is the Samson-post saddle pivot; rotated around local Z!
  //        Uses unitMat + teamMask so the walking beam carries vivid team color stripe when captured!
  const oilPumpjackBeam = mergeColoredParts([
    // Central saddle collar
    { geo: new THREE.BoxGeometry(0.36, 0.3, 0.34), color: 0x5c6876, ty: 0.04 },
    // Heavy sunlit-steel I-beam walking arm spanning from crank counterweight (-X) to horsehead (+X)
    { geo: new THREE.BoxGeometry(2.12, 0.24, 0.22), color: 0x8693a3, tx: 0.02, ty: 0.08 },
    { geo: new THREE.BoxGeometry(2.16, 0.06, 0.3), color: 0x5c6876, tx: 0.02, ty: 0.22 },
    // Vivid team-colored dorsal & side identification band on walking beam
    { geo: new THREE.BoxGeometry(1.24, 0.16, 0.28), color: 0xffffff, teamMask: 1.0, tx: 0.0, ty: 0.12 },
    // Iconic curved hazard-yellow horsehead on wellhead (+X) end
    { geo: new THREE.BoxGeometry(0.38, 0.82, 0.32), color: 0xf4c430, tx: 1.0, ty: -0.02, rz: -0.14 },
    { geo: new THREE.BoxGeometry(0.18, 0.76, 0.36), color: 0x5c6876, tx: 1.12, ty: -0.04, rz: -0.12 },
    // Vertical steel bridle rod descending toward the wellhead casing
    { geo: new THREE.CylinderGeometry(0.045, 0.045, 1.05, 6), color: 0xd4dee8, tx: 0.92, ty: -0.78 },
    // Cast-iron counterweight & Pitman crank arm on rear (-X) end
    { geo: new THREE.BoxGeometry(0.42, 0.48, 0.38), color: 0x667382, tx: -0.98, ty: 0.06 },
    { geo: new THREE.BoxGeometry(0.12, 0.42, 0.42), color: 0xf4c430, tx: -1.04, ty: 0.06 },
    { geo: new THREE.BoxGeometry(0.1, 0.92, 0.1), color: 0x8491a0, tx: -0.74, ty: -0.46, rz: 0.16 },
  ]);

  // 14b. Persistent Building Collapse Rubble Pile
  const rubblePile = mergeColoredParts([
    { geo: new THREE.CylinderGeometry(1.88, 2.18, 0.16, 8), color: 0x2a2622, ty: 0.08 },
    { geo: new THREE.BoxGeometry(1.55, 0.55, 1.15), color: 0x7b756d, tx: -0.52, ty: 0.34, tz: 0.35, rx: 0.28, ry: 0.42, rz: -0.22 },
    { geo: new THREE.BoxGeometry(1.35, 0.46, 0.95), color: 0x918a80, tx: 0.62, ty: 0.32, tz: -0.4, rx: -0.24, ry: -0.55, rz: 0.18 },
    { geo: new THREE.BoxGeometry(1.1, 0.62, 0.82), color: 0x635d56, tx: 0.08, ty: 0.42, tz: 0.55, rx: 0.15, ry: 0.9, rz: 0.32 },
    { geo: new THREE.BoxGeometry(1.45, 0.18, 0.22), color: 0x4f3829, tx: -0.15, ty: 0.68, tz: -0.1, ry: 0.65, rz: 0.26 },
    { geo: new THREE.BoxGeometry(0.95, 0.24, 0.68), color: 0xa6634b, tx: 0.42, ty: 0.48, tz: 0.18, rx: -0.35, ry: 0.2 },
  ]);

  // 14d. Subtle Paired Tank Tread Track Mark (ground decal stamped behind moving armor)
  const treadTrack = mergeColoredParts([
    { geo: new THREE.BoxGeometry(0.88, 0.02, 0.34), color: 0x3f3528, ty: 0.01, tz: -0.74 },
    { geo: new THREE.BoxGeometry(0.88, 0.02, 0.34), color: 0x3f3528, ty: 0.01, tz: 0.74 },
  ]);

  // 14e. Civilian Garrison Rooftop Team Flag (dark iron pole + vivid team-colored banner!)
  const garrisonFlag = mergeColoredParts([
    { geo: new THREE.CylinderGeometry(0.11, 0.12, 3.2, 6), color: 0x1f2733, ty: 1.6 },
    { geo: new THREE.BoxGeometry(2.15, 1.15, 0.22), color: 0xffffff, teamMask: 1.0, tx: 1.1, ty: 2.55 },
  ]);

  // 15. Scrap Wreckage Pile (sparkling gold/brass & dark burnt chassis — high contrast!)
  const scrap = mergeColoredParts([
    { geo: new THREE.BoxGeometry(1.08, 0.34, 0.74), color: 0x8c6732, ty: 0.18, ry: 0.35 },
    { geo: new THREE.BoxGeometry(0.68, 0.3, 0.56), color: 0xe6b84c, tx: 0.22, ty: 0.36, rz: 0.25 },
    { geo: new THREE.CylinderGeometry(0.12, 0.12, 0.95, 5), color: 0x4b535e, tx: -0.18, ty: 0.28, rz: 1.1 },
  ]);

  // 16. Layered Multi-Tier Forest Tree (richer RA2 temperate foliage silhouette;
  //     trunk teamMask=0 preserves warm wood brown while cones teamMask=1 take conifer tint!)
  const tree = mergeColoredParts([
    { geo: new THREE.CylinderGeometry(0.16, 0.26, 0.92, 6), color: 0x7a563a, teamMask: 0.0, ty: 0.46 },
    { geo: new THREE.ConeGeometry(1.22, 1.55, 7), color: 0x245d36, teamMask: 1.0, ty: 1.4 },
    { geo: new THREE.ConeGeometry(0.98, 1.45, 7), color: 0x2f7644, teamMask: 1.0, ty: 2.15, ry: 0.42 },
    { geo: new THREE.ConeGeometry(0.66, 1.2, 6), color: 0x3e8d52, teamMask: 1.0, ty: 2.88, ry: 0.85 },
  ]);

  // 17. Bridge Concrete Parapet + Steel Guardrail Segment
  const bridgeRail = mergeColoredParts([
    { geo: new THREE.BoxGeometry(1.04, 0.28, 0.22), color: 0xa8b1bc, ty: 0.14 },
    { geo: new THREE.BoxGeometry(1.04, 0.09, 0.14), color: 0x3b4450, ty: 0.34 },
    { geo: new THREE.BoxGeometry(0.24, 0.44, 0.26), color: 0x525c68, tx: -0.44, ty: 0.22 },
    { geo: new THREE.BoxGeometry(0.24, 0.44, 0.26), color: 0x525c68, tx: 0.44, ty: 0.22 },
  ]);

  // 18. Selection Ring
  const selectionRing = new THREE.RingGeometry(0.95, 1.22, 16);
  selectionRing.rotateX(-Math.PI * 0.5);

  // 19. Sleek High-Velocity Tank Shell (+Z forward so lookAt aligns nose to flight direction!):
  //     Crisp white-gold ballistic nose + compact glowing gold body + tapered amber wake (visibly heavier than rifle bolts)
  const tankShell = mergeColoredParts([
    // Hot white-gold ballistic nose cone (+Z)
    { geo: new THREE.ConeGeometry(0.13, 0.42, 6), color: 0xfffce8, tz: 0.28, rx: Math.PI * 0.5 },
    // Sleek glowing gold core body
    { geo: new THREE.CylinderGeometry(0.11, 0.13, 0.52, 6), color: 0xffd43b, tz: -0.16, rx: Math.PI * 0.5 },
    // Compact tapered fiery amber-orange rear wake (-Z)
    { geo: new THREE.ConeGeometry(0.10, 1.18, 6), color: 0xff8c1a, tz: -0.98, rx: -Math.PI * 0.5 },
  ]);

  // 20. Rocket / Bazooka Dart (+Z forward): crisp fiery warhead & tail flare
  const rocketDart = mergeColoredParts([
    { geo: new THREE.ConeGeometry(0.14, 0.46, 5), color: 0xfff3bf, tz: 0.34, rx: Math.PI * 0.5 },
    { geo: new THREE.CylinderGeometry(0.12, 0.13, 0.55, 5), color: 0xff7b29, tz: -0.14, rx: Math.PI * 0.5 },
    { geo: new THREE.ConeGeometry(0.11, 1.15, 5), color: 0xff5400, tz: -0.96, rx: -Math.PI * 0.5 },
  ]);

  // 20b. Heavy Incoming Artillery Shell (+Z forward): bold incandescent warhead & long blazing fiery trail
  const artilleryShell = mergeColoredParts([
    { geo: new THREE.ConeGeometry(0.24, 0.72, 7), color: 0xffffff, tz: 0.48, rx: Math.PI * 0.5 },
    { geo: new THREE.CylinderGeometry(0.22, 0.24, 0.88, 7), color: 0xffe066, tz: -0.26, rx: Math.PI * 0.5 },
    { geo: new THREE.ConeGeometry(0.22, 2.15, 7), color: 0xff6b1a, tz: -1.72, rx: -Math.PI * 0.5 },
    { geo: new THREE.ConeGeometry(0.14, 1.55, 6), color: 0xff2e00, tz: -2.45, rx: -Math.PI * 0.5 },
  ]);

  // 20c. Incoming Smoke Canister Shell (+Z forward): dark gunmetal/silver canister trailing pale smoke ribbon
  const smokeShell = mergeColoredParts([
    { geo: new THREE.ConeGeometry(0.2, 0.54, 7), color: 0xd9e3ec, tz: 0.42, rx: Math.PI * 0.5 },
    { geo: new THREE.CylinderGeometry(0.19, 0.2, 0.92, 7), color: 0x4f5c6a, tz: -0.28, rx: Math.PI * 0.5 },
    { geo: new THREE.CylinderGeometry(0.21, 0.21, 0.24, 7), color: 0xb7c6d4, tz: -0.06, rx: Math.PI * 0.5 },
    { geo: new THREE.ConeGeometry(0.17, 1.65, 7), color: 0xdde7f0, tz: -1.5, rx: -Math.PI * 0.5 },
  ]);

  // 21. Compact 3D Bullet Bolt / Pellet (+Z forward, unit length 1.0 along Z, unit diameter 1.0 in XY)
  //     Used for Infantry rifle & Helicopter autocannon rounds — crisp flying 3D projectiles, NEVER long lines!
  const bulletBolt = mergeColoredParts([
    { geo: new THREE.ConeGeometry(0.5, 0.48, 5), color: 0xffffff, tz: 0.26, rx: Math.PI * 0.5 },
    { geo: new THREE.ConeGeometry(0.46, 0.52, 5), color: 0xffe8a3, tz: -0.24, rx: -Math.PI * 0.5 },
  ]);

  return {
    engineer,
    infantry,
    sandbagRing,
    tankHull,
    tankTurret,
    heliBody,
    heliRotor,
    heliTailRotor,
    barracks,
    factory,
    helipad,
    civilianSmall,
    civilianLarge,
    barn,
    civilianBlock,
    civilianTower,
    oilDerrick,
    oilPumpjackBeam,
    rubblePile,
    treadTrack,
    garrisonFlag,
    scrap,
    tree,
    bridgeRail,
    selectionRing,
    tankShell,
    artilleryShell,
    smokeShell,
    rocketDart,
    bulletBolt,
  };
}
