import type { BridgeSection, BridgeShape } from './bridgeShape';
import { reverse } from './geom2d';
import { vertex, type MeshBuilder, type Rgb } from './meshBuilder';
import type { RoadBuilders } from './roadBuilders';
import {
  ASPHALT_TEXTURE_SCALE,
  BRICK_CURB,
  CENTER_LINE_HALF_WIDTH,
  CENTER_LINE_PAINT,
  CENTER_LINES,
  CURB_HEIGHT,
  CURB_INNER_SIDE,
  CURB_SIDE,
  CURB_SKIRT,
  CURB_TOP,
  EDGE_LINE_HALF_WIDTH,
  EDGE_LINE_INSET,
  EDGE_LINE_PAINT,
  MARKING_LIFT,
  WALL_BOTTOM,
} from './roadProfile';
import { addStrip, addWall } from './strips';

const WALL_TEXTURE_SCALE = 0.24;
/** The asphalt of a ramp goes on for this long under the road, a little lower. */
const RAMP_OVERLAP = 0.22;
const RAMP_OVERLAP_DROP = 0.002;

/**
 * Cobbles look different from the road, so an overlap would show. A lip that dips steeply under the
 * road closes the seam instead.
 */
const LIP_LENGTH = 0.1;
const LIP_DROP = 0.12;

const COBBLE_TEXTURE_SCALE = 0.2;
const COBBLE_COLOR: Rgb = [0.94, 0.88, 0.8];
const TIMBER_COLOR: Rgb = [0.76, 0.62, 0.46];

const PARAPET_TOP: Rgb = [0.84, 0.83, 0.8];
const WALL_COLOR: Rgb = [1, 1, 1];
const PIER_TOP: Rgb = [0.82, 0.8, 0.76];
/** The sides of a box, in the order of `addBoxSides`: the lighter ones face along the bridge. */
const PIER_SIDES: BoxColors = [
  [0.92, 0.92, 0.92],
  [0.96, 0.96, 0.96],
  [0.92, 0.92, 0.92],
  [0.88, 0.88, 0.88],
];
const POST_COLOR: Rgb = [0.28, 0.31, 0.35];
const POST_END_COLOR: Rgb = [0.36, 0.4, 0.45];
const POST_SIDES: BoxColors = [POST_COLOR, POST_END_COLOR, POST_COLOR, POST_END_COLOR];
const RAIL_TOP: Rgb = [0.52, 0.56, 0.62];
const RAIL_SIDE: Rgb = [0.34, 0.37, 0.42];

type BoxColors = readonly [Rgb, Rgb, Rgb, Rgb];

/** `isCobbled`: for villages. */
export function addBridge(
  bridge: BridgeShape,
  builders: RoadBuilders,
  isCobbled = false
): void {
  const [rampStart, deckStart, deckEnd, rampEnd] = bridge.sections;
  const timberOrCobbled = isCobbled || bridge.infantryOnly;
  const deckTint = bridge.infantryOnly ? TIMBER_COLOR : COBBLE_COLOR;
  addRampOrDeck(bridge, rampStart, deckStart, builders, timberOrCobbled, deckTint);
  addRampOrDeck(bridge, deckStart, deckEnd, builders, timberOrCobbled, deckTint);
  addRampOrDeck(bridge, deckEnd, rampEnd, builders, timberOrCobbled, deckTint);
  addPiers(bridge, builders);
  addRails(bridge, builders.rails);
}

/** Static approach ramps for a destructible bridge (always rendered). */
export function addBridgeAbutments(
  bridge: BridgeShape,
  builders: RoadBuilders,
  isCobbled = false
): void {
  const [rampStart, deckStart, deckEnd, rampEnd] = bridge.sections;
  const timberOrCobbled = isCobbled || bridge.infantryOnly;
  const deckTint = bridge.infantryOnly ? TIMBER_COLOR : COBBLE_COLOR;
  addRampOrDeck(bridge, rampStart, deckStart, builders, timberOrCobbled, deckTint);
  addRampOrDeck(bridge, deckEnd, rampEnd, builders, timberOrCobbled, deckTint);
}

/** Collapsible center span (deck, piers, rails) for a destructible bridge. */
export function addBridgeDeckSpan(
  bridge: BridgeShape,
  builders: RoadBuilders,
  isCobbled = false
): void {
  const [, deckStart, deckEnd] = bridge.sections;
  const timberOrCobbled = isCobbled || bridge.infantryOnly;
  const deckTint = bridge.infantryOnly ? TIMBER_COLOR : COBBLE_COLOR;
  addRampOrDeck(bridge, deckStart, deckEnd, builders, timberOrCobbled, deckTint);
  addPiers(bridge, builders);
  addRails(bridge, builders.rails);
}

/** Short broken deck stubs tilting slightly downward at each end of a collapsed bridge. */
export function addRuinedBridgeStubs(bridge: BridgeShape, builders: RoadBuilders): void {
  const stubLen = Math.min(2.2, bridge.length * 0.18);
  const hw = bridge.halfWidth;
  const topY = bridge.deckY;
  const endY = Math.max(0.32, topY - 0.32);
  const wallTint: Rgb = [0.48, 0.46, 0.43];
  const deckTint: Rgb = [0.38, 0.36, 0.33];

  for (const [startAlong, dir] of [
    [0, 1],
    [bridge.length, -1],
  ] as const) {
    const endAlong = startAlong + dir * stubLen;
    const aL = bridge.at(startAlong, hw);
    const aR = bridge.at(startAlong, -hw);
    const bL = bridge.at(endAlong, hw * 0.92);
    const bR = bridge.at(endAlong, -hw * 0.92);
    builders.curbs.quad(
      vertex(aL, topY),
      vertex(aR, topY),
      vertex(bR, endY),
      vertex(bL, endY),
      deckTint
    );
    builders.masonry.quad(
      vertex(aL, WALL_BOTTOM, 0, 0),
      vertex(bL, WALL_BOTTOM, 0.6, 0),
      vertex(bL, endY, 0.6, 0.5),
      vertex(aL, topY, 0, 1),
      wallTint,
      bridge.left
    );
    builders.masonry.quad(
      vertex(bR, WALL_BOTTOM, 0, 0),
      vertex(aR, WALL_BOTTOM, 0.6, 0),
      vertex(aR, topY, 0, 1),
      vertex(bR, endY, 0.6, 0.5),
      wallTint,
      reverse(bridge.left)
    );
    builders.masonry.quad(
      vertex(bL, WALL_BOTTOM, 0, 0),
      vertex(bR, WALL_BOTTOM, 1.0, 0),
      vertex(bR, endY, 1.0, 0.5),
      vertex(bL, endY, 0, 0.5),
      wallTint,
      dir > 0 ? bridge.forward : reverse(bridge.forward)
    );
  }
}

function addRampOrDeck(
  bridge: BridgeShape,
  from: BridgeSection,
  to: BridgeSection,
  { asphalt, cobbles, markings, curbs, masonry }: RoadBuilders,
  isCobbled: boolean,
  cobbleColor: Rgb = COBBLE_COLOR
): void {
  const isDeck = from.y === bridge.deckY && to.y === bridge.deckY;

  const surfaceEnd = ({ along, y, halfWidth }: BridgeSection, overlap = 0, drop = 0) => {
    const isRampStart = along < 0;
    if (isRampStart || along > bridge.length) {
      along += isRampStart ? -overlap : overlap;
      y -= drop;
    }
    const v = (along + bridge.rampLength) * ASPHALT_TEXTURE_SCALE;
    const u = isCobbled ? halfWidth * COBBLE_TEXTURE_SCALE : 0;
    return {
      left: vertex(bridge.at(along, halfWidth), y, u, v),
      right: vertex(bridge.at(along, -halfWidth), y, isCobbled ? -u : 1, v),
    };
  };
  if (isCobbled) {
    const addCobbles = (a: ReturnType<typeof surfaceEnd>, b: ReturnType<typeof surfaceEnd>) =>
      cobbles.quad(a.left, a.right, b.right, b.left, cobbleColor);
    addCobbles(surfaceEnd(from), surfaceEnd(to));
    if (!isDeck) {
      const rampEnd = from.along < 0 ? from : to;
      addCobbles(surfaceEnd(rampEnd), surfaceEnd(rampEnd, LIP_LENGTH, LIP_DROP));
    }
  } else {
    const [start, end] = [from, to].map((at) => surfaceEnd(at, RAMP_OVERLAP, RAMP_OVERLAP_DROP));
    asphalt.quad(start.left, start.right, end.right, end.left);
  }

  /** `left`: from the middle of the bridge. */
  const addLine = (left: (at: BridgeSection) => number, halfWidth: number, paint: Rgb) => {
    const edge = (at: BridgeSection) => ({
      outer: bridge.at(at.along, left(at) + halfWidth),
      inner: bridge.at(at.along, left(at) - halfWidth),
      y: at.y + MARKING_LIFT,
    });
    addStrip(markings, edge(from), edge(to), paint);
  };
  if (!isCobbled) {
    for (const line of CENTER_LINES) addLine(() => line, CENTER_LINE_HALF_WIDTH, CENTER_LINE_PAINT);
    for (const side of [-1, 1]) {
      const line = ({ halfWidth }: BridgeSection) => side * (halfWidth - EDGE_LINE_INSET);
      addLine(line, EDGE_LINE_HALF_WIDTH, EDGE_LINE_PAINT);
    }
  }

  // Cobbled village bridge ramps end their tall deck parapets at the stone end piers so no flat
  // grey side-wall slabs jut out over the snow or dirt beside bridge entrances.
  if (isCobbled && !isDeck) {
    const rampEnd = from.along < 0 ? from : to;
    const hasBrickCurb = rampEnd.roadKind === 'BrickStreet';
    const bottom = Math.min(from.y, to.y) - 0.45;
    for (const side of [1, -1]) {
      const outward = side > 0 ? bridge.left : reverse(bridge.left);
      if (hasBrickCurb) {
        // Continue the village street's low warm tan brick curb cleanly up to the stone pier.
        const cw = rampEnd.curbWidth;
        const edge = ({ along, y, halfWidth }: BridgeSection) => ({
          inner: bridge.at(along, side * halfWidth),
          outer: bridge.at(along, side * (halfWidth + cw)),
          asphaltY: y,
          y: y + CURB_HEIGHT,
          u: (along + bridge.rampLength) * WALL_TEXTURE_SCALE,
        });
        const [a, b] = [edge(from), edge(to)];
        addStrip(curbs, a, b, BRICK_CURB.top);
        addWall(
          curbs,
          { at: a.inner, bottom: a.asphaltY, top: a.y },
          { at: b.inner, bottom: b.asphaltY, top: b.y },
          BRICK_CURB.side,
          reverse(outward)
        );
        addWall(
          curbs,
          { at: a.outer, bottom: a.asphaltY - CURB_SKIRT, top: a.y },
          { at: b.outer, bottom: b.asphaltY - CURB_SKIRT, top: b.y },
          BRICK_CURB.side,
          outward
        );
      } else {
        // Dirt-track entrance: no protruding grey curb; just a flush stone edge beneath the cobbles.
        const edge = ({ along, y, halfWidth }: BridgeSection) => ({
          at: bridge.at(along, side * halfWidth),
          y,
          u: (along + bridge.rampLength) * WALL_TEXTURE_SCALE,
        });
        const [a, b] = [edge(from), edge(to)];
        masonry.quad(
          vertex(a.at, bottom, a.u, 0),
          vertex(b.at, bottom, b.u, 0),
          vertex(b.at, b.y, b.u, 1),
          vertex(a.at, a.y, a.u, 1),
          WALL_COLOR,
          outward
        );
      }
    }
    return;
  }

  // The curbs of the ramps rise to the parapets of the deck.
  const bottom = isDeck ? WALL_BOTTOM : Math.min(from.y, to.y) - 0.45;
  for (const side of [1, -1]) {
    const outward = side > 0 ? bridge.left : reverse(bridge.left);
    const edge = ({ along, y, halfWidth, curbWidth, curbHeight }: BridgeSection) => ({
      inner: bridge.at(along, side * halfWidth),
      outer: bridge.at(along, side * (halfWidth + curbWidth)),
      asphaltY: y,
      y: y + curbHeight,
      u: (along + bridge.rampLength) * WALL_TEXTURE_SCALE,
    });
    const [a, b] = [edge(from), edge(to)];
    addStrip(curbs, a, b, isDeck ? PARAPET_TOP : CURB_TOP);
    addWall(
      curbs,
      { at: a.inner, bottom: a.asphaltY, top: a.y },
      { at: b.inner, bottom: b.asphaltY, top: b.y },
      CURB_INNER_SIDE,
      reverse(outward)
    );
    (isDeck ? masonry : curbs).quad(
      vertex(a.outer, bottom, a.u, 0),
      vertex(b.outer, bottom, b.u, 0),
      vertex(b.outer, b.y, b.u, 1),
      vertex(a.outer, a.y, a.u, 1),
      isDeck ? WALL_COLOR : CURB_SIDE,
      outward
    );
    // Close both ends of the cobbled deck parapet cleanly where the ramp drops down.
    if (isCobbled && isDeck) {
      addWall(
        curbs,
        { at: a.inner, bottom: a.asphaltY, top: a.y },
        { at: a.outer, bottom: a.asphaltY, top: a.y },
        CURB_SIDE,
        reverse(bridge.forward)
      );
      addWall(
        curbs,
        { at: b.inner, bottom: b.asphaltY, top: b.y },
        { at: b.outer, bottom: b.asphaltY, top: b.y },
        CURB_SIDE,
        bridge.forward
      );
    }
  }
}

/** Piers in the river, and larger ones at both ends of the deck. */
function addPiers(bridge: BridgeShape, { curbs, masonry }: RoadBuilders): void {
  const count = Math.max(2, Math.round(bridge.length / 4.2));
  for (let i = 0; i <= count; i++) {
    const along = (i / count) * bridge.length;
    const isEnd = i === 0 || i === count;
    const halfLength = isEnd ? 0.65 : 0.42;
    const top = bridge.deckY + (isEnd ? 0.46 : 0.32);
    for (const side of [1, -1]) {
      const edges = [0.38, isEnd ? 0.88 : 0.72].map((out) => side * (bridge.halfWidth + out));
      const box: Box = {
        minAlong: along - halfLength,
        maxAlong: along + halfLength,
        minLeft: Math.min(...edges),
        maxLeft: Math.max(...edges),
        bottom: WALL_BOTTOM,
        top,
      };
      const [a, b, c, d] = boxCorners(bridge, box);
      curbs.quad(vertex(a, top), vertex(d, top), vertex(c, top), vertex(b, top), PIER_TOP);
      addBoxSides(bridge, box, masonry, 0.5, PIER_SIDES);
    }
  }
}

/** A rail on posts along each side of the deck. */
function addRails(bridge: BridgeShape, rails: MeshBuilder): void {
  const halfWidth = 0.055;
  const railY = bridge.deckY + 0.64;
  const top = railY + 0.08;
  const bottom = railY - 0.04;
  const postCount = Math.max(3, Math.round(bridge.length / 2.1));
  const postHalfWidth = 0.065;
  for (const side of [1, -1]) {
    const left = side * (bridge.halfWidth + 0.22);
    const edge = (along: number) => ({
      outer: bridge.at(along, left + halfWidth),
      inner: bridge.at(along, left - halfWidth),
      y: top,
    });
    const [start, end] = [edge(0), edge(bridge.length)];
    const wall = (at: typeof start.outer) => ({ at, bottom, top });
    addStrip(rails, start, end, RAIL_TOP);
    addWall(rails, wall(start.outer), wall(end.outer), RAIL_SIDE, bridge.left);
    addWall(rails, wall(end.inner), wall(start.inner), RAIL_SIDE, reverse(bridge.left));

    for (let i = 0; i <= postCount; i++) {
      const along = (i / postCount) * bridge.length;
      const post: Box = {
        minAlong: along - postHalfWidth,
        maxAlong: along + postHalfWidth,
        minLeft: left - postHalfWidth,
        maxLeft: left + postHalfWidth,
        bottom: bridge.deckY + 0.32,
        top: railY,
      };
      addBoxSides(bridge, post, rails, 1, POST_SIDES);
    }
  }
}

/** Along the bridge. */
interface Box {
  minAlong: number;
  maxAlong: number;
  minLeft: number;
  maxLeft: number;
  bottom: number;
  top: number;
}

const boxCorners = (bridge: BridgeShape, { minAlong, maxAlong, minLeft, maxLeft }: Box) => [
  bridge.at(minAlong, minLeft),
  bridge.at(maxAlong, minLeft),
  bridge.at(maxAlong, maxLeft),
  bridge.at(minAlong, maxLeft),
];

/** `colors`: of the sides that face to the right, forward, to the left, and backward. */
function addBoxSides(
  bridge: BridgeShape,
  box: Box,
  builder: MeshBuilder,
  textureWidth: number,
  colors: BoxColors
): void {
  const { forward, left } = bridge;
  const corners = boxCorners(bridge, box);
  [reverse(left), forward, left, reverse(forward)].forEach((facing, i) => {
    const [a, b] = [corners[(i + 1) % 4], corners[i]];
    builder.quad(
      vertex(a, box.bottom, textureWidth, 0),
      vertex(b, box.bottom, 0, 0),
      vertex(b, box.top, 0, 1),
      vertex(a, box.top, textureWidth, 1),
      colors[i],
      facing
    );
  });
}
