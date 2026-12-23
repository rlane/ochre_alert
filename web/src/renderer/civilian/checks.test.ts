import * as THREE from 'three';
import { afterEach, describe, expect, it } from 'vitest';
import { DESERT_BIOME, SNOW_BIOME, TEMPERATE_BIOME } from '../biomes';
import { findDefects } from './checks';
import type { BuildingDesign } from './design';
import { DESIGNS, type CivilianBiome } from './index';

const PALETTES = { alpine: SNOW_BIOME, farmland: TEMPERATE_BIOME, desert: DESERT_BIOME };
/** In tiles; see `lighting.ts`. */
const SHADOW_BIAS = 0.02;

// The checks never wait for anything, and Vitest gives up on a worker that is silent for a minute
afterEach(() => new Promise((resolve) => setTimeout(resolve)));

describe.each(Object.keys(DESIGNS) as CivilianBiome[])('%s buildings', (biome) => {
  it.each(DESIGNS[biome].map((design) => [design.id, design] as const))(
    '%s has no flicker, shadow gaps, or loose parts',
    (_id, design) => expect(findDefects(design, PALETTES[biome])).toEqual([]),
    30_000
  );
});

describe('findDefects', () => {
  const kinds = (draw: BuildingDesign['draw'], bias = 0) => {
    const design: BuildingDesign = { id: 'test', name: '', size: 'small', footprint: [3, 3], note: '', draw };
    return [...new Set(findDefects(design, TEMPERATE_BIOME, bias).map((d) => d.kind))].sort();
  };

  it('accepts a plain house', () => {
    expect(
      kinds((k) => {
        const body = k.box(0xffffff, 2, 1, 2);
        k.gable(2, 2, 0.8, [0, 1, 0], { wall: 0xffffff, roof: 0xaa3322 });
        k.on(body, 'all', (w) => k.windows(w, 2, 1, 0.3, 0.3, { y: 0.5, frame: 0x222222 }));
      })
    ).toEqual([]);
  });

  it('finds surfaces in one plane', () => {
    expect(kinds((k) => { k.box(0xffffff, 2, 1, 2); k.box(0xaa3322, 1, 1, 1, [0.5, 0, 0]); })).toEqual(['flicker']);
  });

  it('finds panes that cut into each other', () => {
    expect(
      kinds((k) => k.on(k.box(0xffffff, 2, 1, 2), '+x', () => { k.pane(0.5, 0.5, 0, 0.5, { color: 1 }); k.pane(0.5, 0.5, 0.3, 0.6, { color: 2 }); }))
    ).toEqual(['collision']);
  });

  it('finds loose parts', () => {
    expect(kinds((k) => { k.box(0xffffff, 2, 1, 2); k.box(0xaa3322, 0.5, 0.5, 0.5, [0, 1.1, 0]); })).toEqual(['floating part']);
  });

  it('finds open solids and the holes in their shadows', () => {
    const found = kinds((k) => {
      k.box(0xffffff, 2, 0.2, 2);
      const geo = new THREE.CylinderGeometry(0.02, 0.8, 1, 8, 1, true).toNonIndexed();
      // Without the half that is away from one of the suns
      const half = geo.attributes.position.count / 2;
      geo.setAttribute('position', new THREE.BufferAttribute(geo.attributes.position.array.slice(0, half * 3), 3));
      geo.deleteAttribute('uv');
      geo.deleteAttribute('normal');
      geo.translate(0, 0.7, 0);
      k.parts.push({ geo, color: 0xaa3322 });
    });
    expect(found).toEqual(['open part', 'shadow gap']);
  });

  it('finds gaps from a bias that is too large', () => {
    const draw: BuildingDesign['draw'] = (k) => { k.box(0xffffff, 2, 1, 2); k.box(0xaa3322, 0.3, 0.5, 0.3, [0, 1, 0]); };
    expect(kinds(draw, SHADOW_BIAS)).toEqual([]);
    expect(kinds(draw, 0.2)).toEqual(['shadow gap']);
  });
});
