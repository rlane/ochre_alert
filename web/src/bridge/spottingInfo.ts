import { UNIT_STRIDE_WORDS, UnitWord, type UnitKind } from './abi';
import { LiveQuery } from './liveQuery';
import type { SimBridge } from './simBridge';

export interface SpottedShooterInfo {
  unit_id: number;
  kind: UnitKind;
  x: number;
  z: number;
  target_id: number;
  aim_x: number;
  aim_z: number;
  error_radius: number;
  initial_error_radius: number;
  bracket_steps: number;
  bracket_max_steps: number;
  primary_spotter_id: number;
  primary_spotter_x: number;
  primary_spotter_z: number;
  bracket_spotter_id: number;
  spotter_count: number;
  report_age_sec: number;
  pending_call_in: boolean;
  in_smoke: boolean;
}

export interface SpotterInfo {
  entity_id: number;
  is_building: boolean;
  kind: number;
  x: number;
  z: number;
  used_targets: number;
  target_cap: number;
  used_brackets: number;
  bracket_cap: number;
  primary_targets: number;
  supported_shooters: number;
  suppressed: number;
  moving: boolean;
  fortified_or_garrisoned: boolean;
  error_mult: number;
  latency_mult: number;
}

export interface RadioLinkInfo {
  from_id: number;
  to_id: number;
  from_x: number;
  from_y: number;
  from_z: number;
  to_x: number;
  to_y: number;
  to_z: number;
  is_bracketed: boolean;
}

export type RadioPacketKind = 'report' | 'bracket';

export interface RadioPacketInfo {
  from_id: number;
  to_id: number;
  from_x: number;
  from_y: number;
  from_z: number;
  to_x: number;
  to_y: number;
  to_z: number;
  kind: RadioPacketKind;
  start_tick: number;
  end_tick: number;
  is_bracketed: boolean;
}

export interface SelectedSpottingInfo {
  tick: number;
  shooters: SpottedShooterInfo[];
  spotters: SpotterInfo[];
  radio_links: RadioLinkInfo[];
  packets: RadioPacketInfo[];
}

export const EMPTY_SPOTTING_INFO: SelectedSpottingInfo = {
  tick: 0,
  shooters: [],
  spotters: [],
  radio_links: [],
  packets: [],
};

/**
 * Live spotting telemetry for the current selection.
 *
 * Only available when running the local simulation (`hasLocalSim`): multiplayer clients currently
 * still display dual range rings and generic indirect-range HUD hints, but receive empty live
 * error-circle, radio-packet, and spotter-bandwidth telemetry until server support is added.
 */
export class SpottingQuery {
  private readonly fromSim = new LiveQuery<SelectedSpottingInfo>(EMPTY_SPOTTING_INFO);
  private lastTick = -1;
  private lastUnitCount = 0;
  private lastBldgCount = 0;
  private lastUnitIds: number[] = [];
  private lastBldgIds: number[] = [];
  private lastKey = '';

  constructor(private readonly sim: SimBridge) {}

  public reset(): void {
    this.fromSim.reset(EMPTY_SPOTTING_INFO);
    this.lastTick = -1;
    this.lastUnitCount = 0;
    this.lastBldgCount = 0;
    this.lastUnitIds.length = 0;
    this.lastBldgIds.length = 0;
    this.lastKey = '';
  }

  public getSelected(): SelectedSpottingInfo {
    const unitCount = this.sim.selection.count;
    const bldgIds = this.sim.selection.buildingIds;
    const bldgCount = bldgIds.length;
    if ((unitCount === 0 && bldgCount === 0) || !this.sim.hasLocalSim) {
      if (this.lastTick !== -1) this.reset();
      return EMPTY_SPOTTING_INFO;
    }

    const tick = this.sim.getTick();
    const u32 = this.sim.views.unitsU32;
    const indices = this.sim.selection.indices;
    let same =
      tick === this.lastTick &&
      unitCount === this.lastUnitCount &&
      bldgCount === this.lastBldgCount;

    if (same) {
      for (let i = 0; i < unitCount; i++) {
        if (u32[indices[i] * UNIT_STRIDE_WORDS + UnitWord.EntityId] !== this.lastUnitIds[i]) {
          same = false;
          break;
        }
      }
    }
    if (same) {
      for (let i = 0; i < bldgCount; i++) {
        if (bldgIds[i] !== this.lastBldgIds[i]) {
          same = false;
          break;
        }
      }
    }

    if (!same) {
      this.lastTick = tick;
      this.lastUnitCount = unitCount;
      this.lastBldgCount = bldgCount;
      this.lastUnitIds.length = unitCount;
      for (let i = 0; i < unitCount; i++) {
        this.lastUnitIds[i] = u32[indices[i] * UNIT_STRIDE_WORDS + UnitWord.EntityId];
      }
      this.lastBldgIds.length = bldgCount;
      for (let i = 0; i < bldgCount; i++) {
        this.lastBldgIds[i] = bldgIds[i];
      }
      this.lastKey = `${tick}:${this.lastUnitIds.join(',')}|${this.lastBldgIds.join(',')}`;
    }

    return this.fromSim.get(this.lastKey, async () => {
      const unitIds = this.lastUnitIds.filter((id) => id > 0);
      const buildingIds = this.lastBldgIds.slice();
      return JSON.parse(
        await this.sim.request('get_selected_spotting_info', {
          unitIds: new Uint32Array(unitIds),
          buildingIds: new Uint32Array(buildingIds),
        })
      ) as SelectedSpottingInfo;
    });
  }
}
