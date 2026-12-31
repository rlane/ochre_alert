import type { UnitKind } from './abi';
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
 * Live spotting telemetry for the current selection. Available when running the local simulation.
 */
export class SpottingQuery {
  private readonly fromSim = new LiveQuery<SelectedSpottingInfo>(EMPTY_SPOTTING_INFO);

  constructor(private readonly sim: SimBridge) {}

  public reset(): void {
    this.fromSim.reset(EMPTY_SPOTTING_INFO);
  }

  public getSelected(): SelectedSpottingInfo {
    const unitCount = this.sim.selection.count;
    const bldgIds = this.sim.selection.buildingIds;
    if ((unitCount === 0 && bldgIds.length === 0) || !this.sim.hasLocalSim) {
      this.fromSim.reset(EMPTY_SPOTTING_INFO);
      return EMPTY_SPOTTING_INFO;
    }
    const unitIds = this.sim.selection.unitIds();
    const key = `${this.sim.getTick()}:${unitIds.join(',')}|${bldgIds.join(',')}`;
    return this.fromSim.get(key, async () =>
      JSON.parse(
        await this.sim.request('get_selected_spotting_info', {
          unitIds: new Uint32Array(unitIds),
          buildingIds: new Uint32Array(bldgIds),
        })
      ) as SelectedSpottingInfo
    );
  }
}
