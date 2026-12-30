import * as THREE from 'three';
import type { BiomePalette } from './biomes';
import { coverUpperFaces, mergeColoredParts, type ColoredPart } from './geometries';

/** Models for the four sizes of civilian building. */
export interface CivilianModels {
  small: THREE.BufferGeometry;
  large: THREE.BufferGeometry;
  block: THREE.BufferGeometry;
  tower: THREE.BufferGeometry;
  /** Drawn on top of some of the small buildings. */
  dome: THREE.BufferGeometry | null;
}

/** Builds the civilian buildings of one biome. Farm maps, the ones with crop fields, have barns. */
export function createCivilianModels(palette: BiomePalette, isFarm: boolean): CivilianModels {
  const snow = palette.snowCover;
  const isDesert =
    palette.name === 'desert' ||
    palette.name === 'badlands' ||
    palette.name === 'tropical_atoll';
  const models: CivilianModels = {
    small: isDesert ? createAdobeHouse() : snow === null ? createHouse() : createChalet(),
    large: isFarm ? createBarn() : snow === null ? createOffice(isDesert) : createInn(),
    block: createApartmentBlock(isDesert),
    tower: createTower(isDesert),
    dome: isDesert ? createDome() : null,
  };
  if (snow !== null) {
    coverUpperFaces(models.small, snow, 1.5);
    coverUpperFaces(models.large, snow, 1.6);
    coverUpperFaces(models.block, snow, 1.2);
    coverUpperFaces(models.tower, snow, 1.9);
  }
  return models;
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


// Civilian Small House: stone stoop, warm sunlit stucco walls, pitched terracotta roof,
//     stone chimney, recessed dark doorway & framed windows
function createHouse(): THREE.BufferGeometry {
  return mergeColoredParts([
    { geo: new THREE.BoxGeometry(2.68, 0.18, 2.48), color: 0x7e786c, ty: 0.09 }, // Weathered stone foundation
    { geo: new THREE.BoxGeometry(2.42, 1.52, 2.22), color: 0xede3cf, ty: 0.9 }, // Warm sunlit stucco walls
    { geo: new THREE.ConeGeometry(1.94, 1.2, 4), color: 0xc8583a, ty: 2.24, ry: Math.PI * 0.25 }, // Terracotta roof
    { geo: new THREE.BoxGeometry(0.32, 0.8, 0.32), color: 0x8a6c5e, tx: -0.65, ty: 2.24, tz: -0.4 }, // Chimney
    { geo: new THREE.BoxGeometry(0.18, 0.76, 0.48), color: 0x523e32, tx: 1.18, ty: 0.5 }, // Recessed front door
    { geo: new THREE.BoxGeometry(2.5, 0.36, 0.48), color: 0x344354, ty: 1.08, tz: -0.56 },
    { geo: new THREE.BoxGeometry(2.5, 0.36, 0.48), color: 0x344354, ty: 1.08, tz: 0.56 },
    { geo: new THREE.BoxGeometry(0.48, 0.36, 2.3), color: 0x344354, tx: -0.45, ty: 1.08 },
  ]);
}

// Civilian Large Urban Block: stone plaza plinth, multi-story concrete facade,
//     cornice parapet, rooftop stair penthouse + dual HVAC units + recessed window bands
function createOffice(isDesert: boolean): THREE.BufferGeometry {
  return mergeColoredParts([
    { geo: new THREE.BoxGeometry(4.44, 0.2, 3.64), color: 0x7b756b, ty: 0.1 }, // Ground plinth
    { geo: new THREE.BoxGeometry(4.2, 2.75, 3.4), color: isDesert ? 0xd6b078 : 0xd9d2c5, ty: 1.48 }, // Concrete block
    { geo: new THREE.BoxGeometry(4.42, 0.32, 3.62), color: isDesert ? 0xb5895a : 0x768392, ty: 2.98 }, // Cornice rim
    { geo: new THREE.BoxGeometry(3.85, 0.12, 3.05), color: isDesert ? 0xc7a676 : 0x566170, ty: 3.16 }, // Tar roof inner deck
    { geo: new THREE.BoxGeometry(1.25, 0.68, 1.12), color: isDesert ? 0xd6b078 : 0x919eb2, tx: -0.95, ty: 3.44, tz: 0.42 }, // Stair penthouse
    { geo: new THREE.BoxGeometry(0.72, 0.38, 0.72), color: 0x67727f, tx: 0.95, ty: 3.36, tz: -0.58 }, // HVAC 1
    { geo: new THREE.BoxGeometry(0.6, 0.32, 0.56), color: 0x7a8694, tx: 0.88, ty: 3.32, tz: 0.48 }, // HVAC 2
    { geo: new THREE.BoxGeometry(3.85, 0.42, 3.48), color: 0x334152, ty: 2.12 },
    { geo: new THREE.BoxGeometry(3.85, 0.42, 3.48), color: 0x334152, ty: 1.24 },
    { geo: new THREE.BoxGeometry(4.28, 0.42, 2.9), color: 0x334152, ty: 2.12 },
    { geo: new THREE.BoxGeometry(4.28, 0.42, 2.9), color: 0x334152, ty: 1.24 },
    { geo: new THREE.BoxGeometry(0.24, 0.8, 0.9), color: 0x2a333f, tx: 2.08, ty: 0.48 },
  ]);
}

// Red barn with white trim and a grain silo, the same footprint and height as 14
function createBarn(): THREE.BufferGeometry {
  return mergeColoredParts([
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
}

// Apartment Block (6x6): shopfront base with awnings, two window storeys, balconies,
//           parapet roof with stair house, water tank and vents
function createApartmentBlock(isDesert: boolean): THREE.BufferGeometry {
  return mergeColoredParts([
    { geo: new THREE.BoxGeometry(5.8, 0.2, 5.8), color: 0x7b756b, ty: 0.1 },
    { geo: new THREE.BoxGeometry(5.3, 1.2, 5.3), color: isDesert ? 0xa68a66 : 0x9c8f7e, ty: 0.8 }, // Shopfront storey
    { geo: new THREE.BoxGeometry(5.38, 0.62, 4.5), color: 0x2f3b49, ty: 0.72 }, // Shop windows
    { geo: new THREE.BoxGeometry(4.5, 0.62, 5.38), color: 0x2f3b49, ty: 0.72 },
    { geo: new THREE.BoxGeometry(5.72, 0.14, 4.7), color: isDesert ? 0x3f8f92 : 0xa8573f, ty: 1.24 }, // Awnings
    { geo: new THREE.BoxGeometry(4.7, 0.14, 5.72), color: isDesert ? 0x3f8f92 : 0xa8573f, ty: 1.24 },
    { geo: new THREE.BoxGeometry(5.1, 2.8, 5.1), color: isDesert ? 0xc9b9a0 : 0xd8c7a6, ty: 2.7 }, // Upper storeys
    { geo: new THREE.BoxGeometry(5.18, 0.52, 4.3), color: 0x334152, ty: 2.15 },
    { geo: new THREE.BoxGeometry(4.3, 0.52, 5.18), color: 0x334152, ty: 2.15 },
    { geo: new THREE.BoxGeometry(5.18, 0.52, 4.3), color: 0x334152, ty: 3.25 },
    { geo: new THREE.BoxGeometry(4.3, 0.52, 5.18), color: 0x334152, ty: 3.25 },
    { geo: new THREE.BoxGeometry(5.22, 0.6, 0.3), color: 0xc9b690, ty: 2.7, tz: 1.05 }, // Facade piers
    { geo: new THREE.BoxGeometry(5.22, 2.6, 0.3), color: isDesert ? 0xd8cab2 : 0xcdbb96, ty: 2.7, tz: -0.72 },
    { geo: new THREE.BoxGeometry(5.22, 2.6, 0.3), color: isDesert ? 0xd8cab2 : 0xcdbb96, ty: 2.7, tz: 0.72 },
    { geo: new THREE.BoxGeometry(0.3, 2.6, 5.22), color: isDesert ? 0xd8cab2 : 0xcdbb96, ty: 2.7, tx: -0.72 },
    { geo: new THREE.BoxGeometry(0.3, 2.6, 5.22), color: isDesert ? 0xd8cab2 : 0xcdbb96, ty: 2.7, tx: 0.72 },
    { geo: new THREE.BoxGeometry(5.36, 0.34, 5.36), color: 0x8a7f70, ty: 4.2 }, // Parapet
    { geo: new THREE.BoxGeometry(4.8, 0.1, 4.8), color: isDesert ? 0xb09c7e : 0x5a636e, ty: 4.36 }, // Roof deck
    { geo: new THREE.BoxGeometry(1.5, 0.6, 1.3), color: 0xb9ab93, tx: -1.3, ty: 4.66, tz: 1.1 }, // Stair house
    { geo: new THREE.CylinderGeometry(0.52, 0.52, 0.5, 10), color: 0x8f6a4b, tx: 1.35, ty: 4.62, tz: -1.2 }, // Water tank
    { geo: new THREE.BoxGeometry(0.8, 0.3, 0.8), color: 0x7a8694, tx: 1.25, ty: 4.52, tz: 1.1 }, // Vents
    { geo: new THREE.BoxGeometry(0.6, 0.26, 0.6), color: 0x67727f, tx: -1.3, ty: 4.5, tz: -1.3 },
  ]);
}

// Office Tower (8x8): wide podium, stepped glass shaft and roof plant. Kept under 8 units
//           tall so that it hides as little as possible behind it.
function createTower(isDesert: boolean): THREE.BufferGeometry {
  return mergeColoredParts([
    { geo: new THREE.BoxGeometry(7.7, 0.2, 7.7), color: 0x7b756b, ty: 0.1 },
    { geo: new THREE.BoxGeometry(7.1, 1.7, 7.1), color: isDesert ? 0xcfb48a : 0xb7ae9e, ty: 1.05 }, // Podium
    { geo: new THREE.BoxGeometry(7.18, 0.8, 6.1), color: 0x2f4255, ty: 0.95 },
    { geo: new THREE.BoxGeometry(6.1, 0.8, 7.18), color: 0x2f4255, ty: 0.95 },
    { geo: new THREE.BoxGeometry(7.3, 0.22, 7.3), color: 0x8c96a1, ty: 1.96 }, // Podium terrace
    { geo: new THREE.BoxGeometry(5.6, 4.7, 5.6), color: isDesert ? 0xb9c4c9 : 0xaab6bf, ty: 4.4 }, // Shaft
    ...[2.75, 3.65, 4.55, 5.45, 6.3].flatMap((ty) => [
      { geo: new THREE.BoxGeometry(5.68, 0.52, 4.9), color: isDesert ? 0x3f6b82 : 0x3a6079, ty },
      { geo: new THREE.BoxGeometry(4.9, 0.52, 5.68), color: isDesert ? 0x3f6b82 : 0x3a6079, ty },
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
}

const PLASTER = 0xd9c3a0;
const TIMBER = 0x8f5a3a;
const BEAM = 0x5e3a26;

function litWindow(w: number, h: number, d: number, tx: number, ty: number, tz: number): ColoredPart {
  return { geo: new THREE.BoxGeometry(w, h, d), color: 0xffcf7a, glow: 2.2, tx, ty, tz };
}

// Mountain chalet, the same footprint as the house: plaster ground floor, timber upper floor under
// a wide gable roof, balcony, chimney and lit windows
function createChalet(): THREE.BufferGeometry {
  return mergeColoredParts([
    { geo: new THREE.BoxGeometry(2.68, 0.2, 2.48), color: 0x69717e, ty: 0.1 }, // Stone foundation
    { geo: new THREE.BoxGeometry(2.3, 0.85, 2.0), color: PLASTER, ty: 0.6 },
    { geo: new THREE.BoxGeometry(2.42, 0.62, 2.12), color: TIMBER, ty: 1.32 },
    { geo: gablePrism(2.42, 1.06, 0.82), color: TIMBER, ty: 1.62 },
    { geo: new THREE.BoxGeometry(2.86, 0.16, 1.66), color: BEAM, ty: 2.0, tz: 0.68, rx: 0.66 }, // Roof
    { geo: new THREE.BoxGeometry(2.86, 0.16, 1.66), color: BEAM, ty: 2.0, tz: -0.68, rx: -0.66 },
    { geo: new THREE.BoxGeometry(0.34, 0.8, 0.34), color: 0x7a6a60, tx: -0.6, ty: 2.5, tz: -0.42 }, // Chimney
    { geo: new THREE.BoxGeometry(0.36, 0.08, 2.0), color: BEAM, tx: 1.32, ty: 1.06 }, // Balcony
    { geo: new THREE.BoxGeometry(0.06, 0.26, 2.0), color: BEAM, tx: 1.47, ty: 1.22 },
    { geo: new THREE.BoxGeometry(0.1, 0.66, 0.42), color: 0x4a2f22, tx: 1.14, ty: 0.53 }, // Door
    litWindow(0.1, 0.32, 0.36, 1.14, 0.68, 0.62),
    litWindow(0.1, 0.32, 0.36, 1.14, 0.68, -0.62),
    litWindow(0.1, 0.34, 0.34, 1.2, 1.62, 0.3),
    litWindow(0.1, 0.34, 0.34, 1.2, 1.62, -0.3),
    litWindow(0.4, 0.32, 2.08, -0.62, 0.66, 0),
    litWindow(0.4, 0.32, 2.08, 0.52, 0.66, 0),
    litWindow(0.34, 0.28, 2.18, -0.05, 1.3, 0),
  ]);
}

// Mountain inn, the same footprint and height as the office: two plaster storeys, a timber loft
// under a broad gable roof with two dormers, and rows of lit windows
function createInn(): THREE.BufferGeometry {
  return mergeColoredParts([
    { geo: new THREE.BoxGeometry(4.44, 0.24, 3.64), color: 0x69717e, ty: 0.12 }, // Stone foundation
    { geo: new THREE.BoxGeometry(4.0, 1.5, 3.1), color: PLASTER, ty: 0.98 },
    { geo: new THREE.BoxGeometry(4.12, 0.14, 3.22), color: BEAM, ty: 1.02 }, // Floor beams
    { geo: new THREE.BoxGeometry(4.14, 0.34, 3.24), color: TIMBER, ty: 1.88 },
    { geo: gablePrism(4.14, 1.62, 1.16), color: TIMBER, ty: 2.04 },
    { geo: new THREE.BoxGeometry(4.6, 0.18, 2.36), color: BEAM, ty: 2.54, tz: 0.97, rx: 0.62 }, // Roof
    { geo: new THREE.BoxGeometry(4.6, 0.18, 2.36), color: BEAM, ty: 2.54, tz: -0.97, rx: -0.62 },
    ...[-1.05, 1.05].flatMap((tx) => [
      { geo: new THREE.BoxGeometry(0.72, 0.62, 2.9), color: TIMBER, tx, ty: 2.32 }, // Dormers
      { geo: new THREE.BoxGeometry(0.9, 0.12, 3.1), color: BEAM, tx, ty: 2.68 },
      litWindow(0.42, 0.3, 2.96, tx, 2.36, 0),
    ]),
    { geo: new THREE.BoxGeometry(0.44, 0.9, 0.44), color: 0x7a6a60, tx: -0.1, ty: 3.25, tz: -0.5 }, // Chimney
    { geo: new THREE.BoxGeometry(0.42, 0.1, 2.9), color: BEAM, tx: 2.2, ty: 1.72 }, // Balcony
    { geo: new THREE.BoxGeometry(0.06, 0.28, 2.9), color: BEAM, tx: 2.38, ty: 1.88 },
    { geo: new THREE.BoxGeometry(0.12, 0.72, 0.72), color: 0x4a2f22, tx: 2.0, ty: 0.6 }, // Door
    ...[-1.3, -0.45, 0.45, 1.3].flatMap((tx) => [
      litWindow(0.42, 0.34, 3.18, tx, 0.66, 0),
      litWindow(0.42, 0.34, 3.18, tx, 1.4, 0),
    ]),
    ...[-0.95, 0.95].flatMap((tz) => [
      litWindow(0.1, 0.34, 0.44, 1.98, 0.66, tz),
      litWindow(0.1, 0.34, 0.44, 1.98, 1.4, tz),
    ]),
    litWindow(0.1, 0.4, 0.5, 2.06, 2.42, 0),
  ]);
}

// Flat-roofed adobe house, the same footprint as the house: walls that rise into a parapet, a
// lower wing, roof beams, small deep windows and a cloth awning
function createAdobeHouse(): THREE.BufferGeometry {
  const wall = 0xead9b5;
  const roof = 0xcfae7c;
  const dark = 0x4a3a2c;
  return mergeColoredParts([
    { geo: new THREE.BoxGeometry(2.68, 0.16, 2.48), color: 0xb08f64, ty: 0.08 }, // Stone foundation
    { geo: new THREE.BoxGeometry(1.8, 1.7, 2.2), color: wall, tx: -0.36, ty: 0.98 },
    { geo: new THREE.BoxGeometry(1.52, 0.04, 1.92), color: roof, tx: -0.36, ty: 1.85 }, // Roof deck
    { geo: new THREE.BoxGeometry(1.8, 0.16, 0.14), color: wall, tx: -0.36, ty: 1.91, tz: 1.03 }, // Parapet
    { geo: new THREE.BoxGeometry(1.8, 0.16, 0.14), color: wall, tx: -0.36, ty: 1.91, tz: -1.03 },
    { geo: new THREE.BoxGeometry(0.14, 0.16, 2.2), color: wall, tx: 0.47, ty: 1.91 },
    { geo: new THREE.BoxGeometry(0.14, 0.16, 2.2), color: wall, tx: -1.19, ty: 1.91 },
    { geo: new THREE.BoxGeometry(0.76, 1.05, 1.5), color: 0xe0cba2, tx: 0.88, ty: 0.68, tz: -0.35 }, // Lower wing
    { geo: new THREE.BoxGeometry(0.6, 0.04, 1.3), color: roof, tx: 0.88, ty: 1.22, tz: -0.35 },
    { geo: new THREE.BoxGeometry(0.7, 0.06, 0.62), color: 0xb5543a, tx: 0.9, ty: 1.05, tz: 0.74, rz: -0.22 }, // Awning
    { geo: new THREE.BoxGeometry(0.08, 0.72, 0.4), color: dark, tx: 0.54, ty: 0.52, tz: 0.74 }, // Door
    { geo: new THREE.BoxGeometry(0.06, 0.26, 0.28), color: dark, tx: 1.25, ty: 0.78, tz: -0.05 }, // Windows
    { geo: new THREE.BoxGeometry(0.06, 0.26, 0.28), color: dark, tx: 1.25, ty: 0.78, tz: -0.7 },
    { geo: new THREE.BoxGeometry(0.28, 0.28, 2.24), color: dark, tx: -0.85, ty: 1.2 },
    { geo: new THREE.BoxGeometry(0.28, 0.28, 2.24), color: dark, tx: 0.05, ty: 1.2 },
    { geo: new THREE.BoxGeometry(1.86, 0.28, 0.26), color: dark, tx: -0.36, ty: 1.3, tz: -0.45 },
    ...[-0.8, 0.8].map((tz) => (
      { geo: new THREE.BoxGeometry(2.0, 0.09, 0.09), color: 0x7a5a3c, tx: -0.36, ty: 1.66, tz } // Roof beams
    )),
  ]);
}

// Glazed teal dome that sits on the roof of an adobe house
function createDome(): THREE.BufferGeometry {
  return mergeColoredParts([
    { geo: new THREE.CylinderGeometry(0.72, 0.76, 0.24, 12), color: 0xead9b5, tx: -0.36, ty: 1.96 },
    { geo: new THREE.SphereGeometry(0.7, 12, 6, 0, Math.PI * 2, 0, Math.PI * 0.5), color: 0x4fa3a5, tx: -0.36, ty: 2.06 },
    { geo: new THREE.ConeGeometry(0.06, 0.34, 5), color: 0xd8b34a, tx: -0.36, ty: 2.9 },
  ]);
}
