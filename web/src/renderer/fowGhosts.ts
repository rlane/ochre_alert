import {
  FowState,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
  type SnapshotViews,
} from '../bridge/abi';

export const FOW_GHOST_TIMEOUT_SEC = 60.0;
export const FOW_GHOST_OPACITY_START = 0.58;
export const FOW_GHOST_OPACITY_END = 0.20;

export interface FowGhostRecord {
  unitId: number;
  kind: UnitKind;
  team: number;
  owner: number;
  x: number;
  y: number;
  z: number;
  hullHeading: number;
  turretHeading: number;
  flags: number;
  aux: number;
  lastSeenSimTimeSec: number;
}

export function computeGhostOpacity(ageSec: number): number {
  const t = Math.max(0, Math.min(1, ageSec / FOW_GHOST_TIMEOUT_SEC));
  return FOW_GHOST_OPACITY_START + (FOW_GHOST_OPACITY_END - FOW_GHOST_OPACITY_START) * t;
}

/**
 * Pure client-side Fog of War last-seen ghost unit memory (zero FoW leak!).
 *
 * Works identically across offline skirmish, multiplayer, and replays:
 * - Tracks only enemy/non-local-team units that were visible in the live snapshot and then
 *   disappeared into Fog of War shroud/unexplored tiles.
 * - Uses simulation time (`simTimeSec`) so pausing freezes ghost decay cleanly.
 * - Immediately clears any ghost on:
 *   1. `unitId` reappearing in the live visible snapshot
 *   2. Last-seen tile `(floor(x), floor(z))` becoming `FowState.Visible (2)`
 *   3. A `UnitDeath` FX event within `1.5` tiles of its last-seen position
 *   4. `simTimeSec - lastSeenSimTimeSec >= 60.0` seconds
 *   5. Match reset / map reload (`simTimeSec < lastSeenSimTimeSec`) or team/mode switch
 */
export interface FowGhostTrackerSnapshot {
  lastSimTimeSec: number;
  lastLocalTeam: number;
  liveVisibleEnemies: FowGhostRecord[];
  ghosts: FowGhostRecord[];
}

export class FowGhostTracker {
  private readonly liveVisibleEnemies = new Map<number, FowGhostRecord>();
  private readonly ghosts = new Map<number, FowGhostRecord>();
  private readonly seenThisFrame = new Set<number>();
  private readonly recordPool: FowGhostRecord[] = [];
  private lastSimTimeSec = -1;
  private lastLocalTeam = -1;

  private acquireRecord(): FowGhostRecord {
    return (
      this.recordPool.pop() ?? {
        unitId: 0,
        kind: UnitKind.Infantry,
        team: 0,
        owner: 0,
        x: 0,
        y: 0,
        z: 0,
        hullHeading: 0,
        turretHeading: 0,
        flags: 0,
        aux: 0,
        lastSeenSimTimeSec: 0,
      }
    );
  }

  private releaseRecord(rec: FowGhostRecord): void {
    if (this.recordPool.length < 1024) {
      this.recordPool.push(rec);
    }
  }

  public clear(): void {
    for (const rec of this.liveVisibleEnemies.values()) this.releaseRecord(rec);
    for (const rec of this.ghosts.values()) this.releaseRecord(rec);
    this.liveVisibleEnemies.clear();
    this.ghosts.clear();
    this.seenThisFrame.clear();
    this.lastSimTimeSec = -1;
  }

  public get count(): number {
    return this.ghosts.size;
  }

  public getGhosts(): ReadonlyMap<number, FowGhostRecord> {
    return this.ghosts;
  }

  public exportState(): FowGhostTrackerSnapshot {
    return {
      lastSimTimeSec: this.lastSimTimeSec,
      lastLocalTeam: this.lastLocalTeam,
      liveVisibleEnemies: Array.from(this.liveVisibleEnemies.values(), (r) => ({ ...r })),
      ghosts: Array.from(this.ghosts.values(), (r) => ({ ...r })),
    };
  }

  public restoreState(snap: FowGhostTrackerSnapshot | undefined): void {
    this.clear();
    if (!snap) return;
    this.lastSimTimeSec = snap.lastSimTimeSec;
    this.lastLocalTeam = snap.lastLocalTeam;
    for (const r of snap.liveVisibleEnemies) this.liveVisibleEnemies.set(r.unitId, { ...r });
    for (const r of snap.ghosts) this.ghosts.set(r.unitId, { ...r });
  }

  /**
   * Immediately clears any ghost (or tracked live enemy about to vanish on the same tick)
   * right at a `UnitDeath` FX event (`dist < 1.5` tiles).
   */
  public notifyUnitDeath(x: number, z: number, radius = 1.5): void {
    const r2 = radius * radius;
    for (const [id, g] of this.ghosts) {
      const dx = g.x - x;
      const dz = g.z - z;
      if (dx * dx + dz * dz < r2) {
        this.ghosts.delete(id);
        this.releaseRecord(g);
      }
    }
    for (const [id, rec] of this.liveVisibleEnemies) {
      const dx = rec.x - x;
      const dz = rec.z - z;
      if (dx * dx + dz * dz < r2) {
        this.liveVisibleEnemies.delete(id);
        this.releaseRecord(rec);
      }
    }
  }

  public update(
    views: SnapshotViews,
    unitCount: number,
    mapWidth: number,
    mapHeight: number,
    localTeam: number,
    simTimeSec: number,
    fowEnabled: boolean,
    omniscient: boolean,
    isSpectator: boolean
  ): void {
    if (
      omniscient ||
      !fowEnabled ||
      isSpectator ||
      localTeam === 255 ||
      mapWidth <= 0 ||
      mapHeight <= 0
    ) {
      if (this.ghosts.size > 0 || this.liveVisibleEnemies.size > 0) {
        this.clear();
      }
      return;
    }

    const fowGrid = views.fowGrid;
    if (fowGrid.length < mapWidth * mapHeight) {
      return;
    }

    // Rule 5: Match reset / map reload / team change
    if (
      (this.lastSimTimeSec >= 0 && simTimeSec + 1e-4 < this.lastSimTimeSec) ||
      (this.lastLocalTeam >= 0 && this.lastLocalTeam !== localTeam)
    ) {
      this.clear();
    }
    this.lastSimTimeSec = simTimeSec;
    this.lastLocalTeam = localTeam;

    const f32 = views.unitsF32;
    const u32 = views.unitsU32;
    this.seenThisFrame.clear();

    // 1. Scan live visible enemy units
    for (let i = 0; i < unitCount; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      const flags = u32[base + UnitWord.Flags];
      if (
        (flags & UnitFlags.Alive) === 0 ||
        (flags & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0
      ) {
        continue;
      }

      const meta = u32[base + UnitWord.MetaPacked];
      const team = (meta >>> 8) & 0xff;
      if (team === localTeam || team === 255) continue;

      const x = f32[base + UnitWord.PosX];
      const z = f32[base + UnitWord.PosZ];
      const ix = Math.max(0, Math.min(mapWidth - 1, Math.floor(x)));
      const iz = Math.max(0, Math.min(mapHeight - 1, Math.floor(z)));
      if (fowGrid[iz * mapWidth + ix] !== FowState.Visible) continue;
      if ((flags & UnitFlags.Stealth) !== 0 && (flags & UnitFlags.Revealed) === 0) continue;

      const unitId = u32[base + UnitWord.EntityId];
      if (unitId === 0) continue;

      this.seenThisFrame.add(unitId);

      // Rule 1: Unit reappeared in live visible snapshot -> clear any existing ghost immediately
      const prevGhost = this.ghosts.get(unitId);
      if (prevGhost) {
        this.ghosts.delete(unitId);
        this.releaseRecord(prevGhost);
      }

      let rec = this.liveVisibleEnemies.get(unitId);
      if (!rec) {
        rec = this.acquireRecord();
        this.liveVisibleEnemies.set(unitId, rec);
      }
      rec.unitId = unitId;
      rec.kind = (meta & 0xff);
      rec.team = team;
      rec.owner = (meta >>> 16) & 0xff;
      rec.x = x;
      rec.y = f32[base + UnitWord.PosY];
      rec.z = z;
      rec.hullHeading = f32[base + UnitWord.HullHeading];
      rec.turretHeading = f32[base + UnitWord.TurretHeading];
      rec.flags = flags;
      rec.aux = (meta >>> 24) & 0xff;
      rec.lastSeenSimTimeSec = simTimeSec;
    }

    // 2. Promote disappeared enemies into ghosts ONLY if their last-seen tile is no longer live-visible
    for (const [unitId, rec] of this.liveVisibleEnemies) {
      if (this.seenThisFrame.has(unitId)) continue;
      this.liveVisibleEnemies.delete(unitId);

      const ix = Math.max(0, Math.min(mapWidth - 1, Math.floor(rec.x)));
      const iz = Math.max(0, Math.min(mapHeight - 1, Math.floor(rec.z)));
      if (fowGrid[iz * mapWidth + ix] === FowState.Visible) {
        // Disappeared while under active vision (died or garrisoned in plain sight) -> do not ghost
        this.releaseRecord(rec);
        continue;
      }

      const existing = this.ghosts.get(unitId);
      if (existing) {
        this.releaseRecord(existing);
      }
      this.ghosts.set(unitId, rec);
    }

    // 3. Prune active ghosts (Rule 2: tile visible, Rule 4: 60s timeout, Rule 5: simTime rewind)
    for (const [unitId, g] of this.ghosts) {
      if (
        simTimeSec < g.lastSeenSimTimeSec ||
        simTimeSec - g.lastSeenSimTimeSec >= FOW_GHOST_TIMEOUT_SEC
      ) {
        this.ghosts.delete(unitId);
        this.releaseRecord(g);
        continue;
      }
      const ix = Math.max(0, Math.min(mapWidth - 1, Math.floor(g.x)));
      const iz = Math.max(0, Math.min(mapHeight - 1, Math.floor(g.z)));
      if (fowGrid[iz * mapWidth + ix] === FowState.Visible) {
        this.ghosts.delete(unitId);
        this.releaseRecord(g);
      }
    }
  }
}
