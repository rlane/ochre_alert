import type { RoadKind } from '../../bridge/mapFeatures';
import type { Rgb } from './meshBuilder';

/**
 * How high everything lies above the ground, and the widths and colors that roads, junctions,
 * bridges and plazas share so that they join without a step. Both the meshes and `RoadSurface`,
 * which says how high the drawn surface is, use these.
 */

export interface CurbColors {
  readonly top: Rgb;
  readonly side: Rgb;
}

export const WATER_LEVEL = 0.28;
/** Where walls and piers end, below the water. */
export const WALL_BOTTOM = -0.85;

/** Above the ground. */
export const ASPHALT_LIFT = 0.135;
export const DIRT_LIFT = 0.065;
export const PLAZA_LIFT = 0.075;
/** A little below a road's curb, so that they don't flicker where they meet. */
export const PLAZA_CURB_LIFT = 0.198;

/** A round square covers the ends of the streets that run into it. */
export const ROUND_SQUARE_LIFT = 0.147;

/** Above the asphalt. */
export const CURB_HEIGHT = 0.075;
export const MARKING_LIFT = 0.022;

/** How far the outer side of a curb goes down, from the asphalt of a road or the base of a plaza. */
export const CURB_SKIRT = 0.16;

/** From the edge of the asphalt to the middle of the line along it. */
export const EDGE_LINE_INSET = 0.22;
export const EDGE_LINE_HALF_WIDTH = 0.045;
export const CENTER_LINE_HALF_WIDTH = 0.05;
/** The two center lines of a highway, to the left of its middle. */
export const CENTER_LINES = [-0.11, 0.11];

/** Texture repeats per world unit along roads. */
export const ASPHALT_TEXTURE_SCALE = 0.18;

/** Texture repeats per world unit on bricks, whose size is the same everywhere. */
export const BRICK_TEXTURE_SCALE = 0.22;

/** Of the curbs of brick streets and squares. */
export const BRICK_CURB: CurbColors = { top: [0.6, 0.53, 0.45], side: [0.42, 0.37, 0.31] };

export const CURB_TOP: Rgb = [0.78, 0.77, 0.74];
export const CURB_SIDE: Rgb = [0.56, 0.55, 0.52];
export const PAVED_CURB: CurbColors = { top: CURB_TOP, side: CURB_SIDE };
export const CURB_INNER_SIDE: Rgb = [0.64, 0.63, 0.6];
export const EDGE_LINE_PAINT: Rgb = [0.78, 0.79, 0.8];
export const CENTER_LINE_PAINT: Rgb = [0.88, 0.72, 0.22];

export const curbColors = (kind: RoadKind): CurbColors =>
  kind === 'BrickStreet' ? BRICK_CURB : PAVED_CURB;

export function curbWidth(kind: RoadKind, roadWidth: number): number {
  switch (kind) {
    case 'Highway':
      return roadWidth >= 5.5 ? 0.38 : 0.34;
    case 'UrbanStreet':
    case 'BrickStreet':
      return roadWidth >= 4.2 ? 0.32 : 0.28;
    case 'DirtTrack':
      return 0;
  }
}
