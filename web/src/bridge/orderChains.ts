import { UNIT_STRIDE_WORDS, UnitFlags, UnitWord } from './abi';
import { LiveQuery } from './liveQuery';
import type { SimBridge } from './simBridge';

export interface OrderChainWaypoint {
  kind: string;
  x: number;
  z: number;
}

/** The orders that a unit still has to carry out, for drawing. */
export interface UnitOrderChain {
  unit_id: number;
  x: number;
  z: number;
  waypoints: OrderChainWaypoint[];
}

/** The order that a unit is carrying out now, as far as the client can tell. */
interface CurrentOrder {
  x: number;
  z: number;
  issuedTick: number;
  sawMoving: boolean;
}

const MAX_WAYPOINTS = 24;

/**
 * The queued orders of the selected units.
 *
 * The local simulation knows them. A server doesn't send them, so in multiplayer this remembers
 * what the player ordered, and guesses from the units' movement when an order is done.
 */
export class OrderChains {
  private readonly fromSim = new LiveQuery<UnitOrderChain[]>([]);
  /** Counts orders, so that a new one shows without waiting for the next tick. */
  private version = 0;

  /** Both by entity ID. */
  private readonly remembered = new Map<number, OrderChainWaypoint[]>();
  private readonly current = new Map<number, CurrentOrder>();
  /** Used only in `update`, and kept to avoid garbage every frame. */
  private readonly gone = new Set<number>();

  constructor(private readonly sim: SimBridge) {}

  public reset(): void {
    this.fromSim.reset([]);
    this.remembered.clear();
    this.current.clear();
  }

  /** Call when units are given an order. */
  public add(
    unitIds: readonly number[],
    x: number,
    z: number,
    shiftQueue: boolean,
    kind: string
  ): void {
    for (const id of unitIds) this.addOne(id, { kind, x, z }, shiftQueue);
  }

  private addOne(id: number, waypoint: OrderChainWaypoint, shiftQueue: boolean): void {
    this.version++;
    if (this.sim.hasLocalSim) return;
    const chain = this.remembered.get(id);
    if (shiftQueue && chain && chain.length > 0) {
      if (chain.length < MAX_WAYPOINTS) chain.push(waypoint);
      if (this.current.has(id)) return;
    } else {
      this.remembered.set(id, [waypoint]);
    }
    this.current.set(id, this.startOrder(waypoint));
  }

  /** Call when units drop their orders. */
  public drop(unitIds: readonly number[]): void {
    this.version++;
    for (const id of unitIds) this.forget(id);
  }

  private forget(id: number): void {
    this.current.delete(id);
    this.remembered.delete(id);
  }

  private startOrder({ x, z }: OrderChainWaypoint): CurrentOrder {
    return { x, z, issuedTick: this.sim.getTick(), sawMoving: false };
  }

  /** Call every frame: moves on from orders that are done. */
  public update(): void {
    if (this.current.size === 0) return;
    const { unitsF32: f32, unitsU32: u32 } = this.sim.views;
    const tick = this.sim.getTick();
    const gone = this.gone;
    gone.clear();
    for (const id of this.current.keys()) gone.add(id);

    for (let i = 0; i < this.sim.getUnitCount(); i++) {
      const base = i * UNIT_STRIDE_WORDS;
      const flags = u32[base + UnitWord.Flags];
      if ((flags & UnitFlags.Alive) === 0) continue;
      if ((flags & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0) continue;
      const id = u32[base + UnitWord.EntityId];
      const order = this.current.get(id);
      if (!order) continue;
      gone.delete(id);

      const isMoving = (flags & UnitFlags.Moving) !== 0;
      if (isMoving) order.sawMoving = true;
      const dx = f32[base + UnitWord.PosX] - order.x;
      const dz = f32[base + UnitWord.PosZ] - order.z;
      const arrived = dx * dx + dz * dz < 1.8 * 1.8;
      const stopped = order.sawMoving && !isMoving;
      const neverStarted = !order.sawMoving && tick - order.issuedTick >= 4;
      if (arrived || stopped || neverStarted) this.finishOrder(id);
    }
    for (const id of gone) this.forget(id);
  }

  private finishOrder(id: number): void {
    const chain = this.remembered.get(id);
    chain?.shift();
    if (chain && chain.length > 0) {
      this.current.set(id, this.startOrder(chain[0]));
    } else {
      this.forget(id);
    }
  }

  /** Call every frame. */
  public getSelected(): readonly UnitOrderChain[] {
    const count = this.sim.selection.count;
    if (count === 0) {
      this.fromSim.reset([]);
      return [];
    }
    if (!this.sim.hasLocalSim) return this.getRememberedForSelection();
    return this.fromSim.get(`${this.sim.getTick()}:${count}:${this.version}`, async () =>
      JSON.parse(await this.sim.request('get_selected_order_chains', {}))
    );
  }

  private getRememberedForSelection(): UnitOrderChain[] {
    if (this.remembered.size === 0) return [];
    const { unitsF32: f32, unitsU32: u32 } = this.sim.views;
    const { indices, count } = this.sim.selection;
    const chains: UnitOrderChain[] = [];
    for (let i = 0; i < count; i++) {
      const base = indices[i] * UNIT_STRIDE_WORDS;
      const id = u32[base + UnitWord.EntityId];
      const waypoints = this.remembered.get(id);
      if (waypoints) {
        chains.push({
          unit_id: id,
          x: f32[base + UnitWord.PosX],
          z: f32[base + UnitWord.PosZ],
          waypoints,
        });
      }
    }
    return chains;
  }
}
