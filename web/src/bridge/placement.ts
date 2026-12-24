import { BUILDING_STRIDE_WORDS, BuildingFlags, BuildingWord, type BuildingKind } from './abi';
import { LiveQuery } from './liveQuery';
import type { SimBridge } from './simBridge';

export interface PlacementCheck {
  valid: boolean;
  /** Why not. */
  reason: string;
}

/** How often to ask again about the same site, as something may have been built there. */
const RECHECK_MS = 250;

const VALID: PlacementCheck = { valid: true, reason: '' };

/**
 * Whether a building may go somewhere. The rule itself is in
 * `crates/rts-sim/src/placement_rule.rs`; the simulation applies it again when construction starts.
 */
export class BuildingPlacement {
  private readonly latest = new LiveQuery<PlacementCheck>(VALID);

  constructor(private readonly sim: SimBridge) {}

  public reset(): void {
    this.latest.reset(VALID);
  }

  /**
   * For showing a site while the player looks for one: call every frame. The answer for a new site
   * comes a moment later, and until then the last one stands. `(x, z)` is the center.
   */
  public check(x: number, z: number, kind: BuildingKind): PlacementCheck {
    const key = `${x},${z},${kind},${Math.floor(performance.now() / RECHECK_MS)}`;
    return this.latest.get(key, () => this.ask(x, z, kind));
  }

  /** The answer for exactly this site. */
  public async ask(
    x: number,
    z: number,
    kind: BuildingKind,
    teamId = this.sim.localTeamId
  ): Promise<PlacementCheck> {
    const reason = await this.sim.requestPlacementProblem({
      gx: Math.trunc(x),
      gz: Math.trunc(z),
      kind,
      teamId,
      knownBuildings: this.sim.commandSink ? this.knownBuildings() : undefined,
    });
    return reason === undefined ? VALID : { valid: false, reason };
  }

  /** The buildings in the snapshot, as `placement_problem` in `crates/rts-wasm` wants them. */
  private knownBuildings(): Float32Array {
    const { buildingsF32: f32, buildingsU32: u32 } = this.sim.views;
    const known: number[] = [];
    for (let i = 0; i < this.sim.getBuildingCount(); i++) {
      const base = i * BUILDING_STRIDE_WORDS;
      if ((u32[base + BuildingWord.FlagsSize] & BuildingFlags.Alive) === 0) continue;
      const meta = u32[base + BuildingWord.MetaPacked];
      known.push(meta & 0xff, (meta >>> 8) & 0xff);
      known.push(f32[base + BuildingWord.PosX], f32[base + BuildingWord.PosZ]);
      const flagsSize = u32[base + BuildingWord.FlagsSize];
      known.push((flagsSize >>> 16) & 0xf, (flagsSize >>> 20) & 0xf);
    }
    return Float32Array.from(known);
  }
}
