import type { BridgeSpan, RoadKind } from '../../bridge/mapFeatures';
import { direction, distance, leftOf, lerp, locate, move, type Vec2 } from './geom2d';
import type { RoadGround } from './ground';
import type { RoadNetwork } from './roadNetwork';
import { ASPHALT_LIFT, CURB_HEIGHT, curbWidth } from './roadProfile';

const DECK_LIFT = 0.08;
const PARAPET_HEIGHT = 0.34;

/** A cut across the bridge. Between two of them, everything changes evenly. */
export interface BridgeSection {
  /** Distance from the start of the deck, negative on the first ramp. */
  readonly along: number;
  /** Of the asphalt. */
  readonly y: number;
  readonly halfWidth: number;
  /** Of the curb of a ramp, or the parapet of the deck. */
  readonly curbWidth: number;
  readonly curbHeight: number;
  /** Kind of paved road meeting this ramp end, if any. */
  readonly roadKind?: RoadKind;
}

/** A flat deck with a sloped ramp at each end, which is as wide as the road that leads to it. */
export class BridgeShape {
  public readonly forward: Vec2;
  public readonly left: Vec2;
  /** Of the deck, without the ramps. */
  public readonly length: number;
  public readonly rampLength: number;
  public readonly halfWidth: number;
  public readonly deckY: number;
  /** The end of the first ramp, both ends of the deck, and the end of the second ramp. */
  public readonly sections: readonly BridgeSection[];
  public readonly infantryOnly: boolean;
  public readonly destructible: boolean;
  public readonly bridgeIndex: number;
  public destroyed: boolean;

  private readonly start: Vec2;

  constructor(bridge: BridgeSpan, roads: RoadNetwork, ground: RoadGround, bridgeIndex = 0) {
    this.start = { x: bridge.x0, z: bridge.z0 };
    const end = { x: bridge.x1, z: bridge.z1 };
    this.length = distance(this.start, end);
    this.forward = direction(this.start, end);
    this.left = leftOf(this.forward);
    this.rampLength = Math.max(1.5, Math.min(bridge.ramp_len || 2.5, this.length * 0.3));
    this.halfWidth = bridge.width / 2;
    this.deckY = bridge.deck_height + DECK_LIFT;
    this.infantryOnly = bridge.infantry_only === true;
    this.destructible = bridge.destructible === true;
    this.bridgeIndex = bridgeIndex;
    this.destroyed = bridge.destroyed === true;

    const rampEnd = (along: number): BridgeSection => {
      const p = this.at(along);
      const road = roads.findPavedRoadAt(p, Math.max(5.5, this.halfWidth * 2.1));
      return {
        along,
        y: ground.roadBase(p) + ASPHALT_LIFT,
        halfWidth: Math.min(this.halfWidth, road?.halfWidth ?? Infinity),
        curbWidth: road?.curbWidth ?? curbWidth('Highway', bridge.width),
        curbHeight: CURB_HEIGHT,
        roadKind: road?.kind,
      };
    };
    const deckEnd = (along: number): BridgeSection => ({
      along,
      y: this.deckY,
      halfWidth: this.halfWidth,
      curbWidth: Math.max(0.44, Math.min(0.62, this.halfWidth * 0.16)),
      curbHeight: PARAPET_HEIGHT,
    });
    this.sections = [
      rampEnd(-this.rampLength),
      deckEnd(0),
      deckEnd(this.length),
      rampEnd(this.length + this.rampLength),
    ];
  }

  public at(along: number, left = 0): Vec2 {
    return move(move(this.start, this.forward, along), this.left, left);
  }

  public locate(p: Vec2): { along: number; left: number } {
    return locate(p, this.start, this.forward);
  }

  /** If `p` is on a ramp, moves it along the bridge to just before the ramp. */
  public moveOffRamp(p: Vec2): Vec2 {
    const { along, left } = this.locate(p);
    const end = this.rampLength + 0.9;
    const isOnBridge =
      along >= -end && along <= this.length + end && Math.abs(left) <= this.halfWidth + 1.5;
    if (!isOnBridge) return p;
    return this.at(along < this.length / 2 ? -end : this.length + end, left);
  }

  /**
   * Whether `p` is in the rectangle around the deck, or around the deck and its ramps. `margin`
   * makes it longer at each end; its width is `widthShare` times that of the deck, to each side.
   */
  public isInRectangle(
    p: Vec2,
    options: { margin: number; widthShare: number; withRamps: boolean }
  ): boolean {
    const { along, left } = this.locate(p);
    const extra = options.margin + (options.withRamps ? this.rampLength : 0);
    return (
      along >= -extra &&
      along <= this.length + extra &&
      Math.abs(left) <= this.halfWidth * 2 * options.widthShare
    );
  }

  /**
   * The asphalt of the deck and the ramps at `p`: its height, and the distance from `p` to its edge,
   * which is negative up to `sidePad` outside of it. Null if `p` is not on it.
   */
  public asphaltAt(
    p: Vec2,
    endPad: number,
    sidePad: number
  ): { y: number; edgeClearance: number } | null {
    const { along, left } = this.locate(p);
    if (along < -this.rampLength - endPad || along > this.length + this.rampLength + endPad) {
      return null;
    }
    const [, deckStart, deckEnd] = this.sections;
    const i = along < deckStart.along ? 0 : along <= deckEnd.along ? 1 : 2;
    const from = this.sections[i];
    const to = this.sections[i + 1];
    const t = Math.max(0, Math.min(1, (along - from.along) / (to.along - from.along)));
    const edgeClearance = lerp(from.halfWidth, to.halfWidth, t) - Math.abs(left);
    return edgeClearance < -sidePad ? null : { y: lerp(from.y, to.y, t), edgeClearance };
  }
}
