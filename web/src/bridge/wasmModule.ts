/**
 * The JavaScript interface of `crates/rts-wasm`, as this client uses it.
 *
 * The client and the WASM binary are always built from the same commit, so every method here is
 * required: call it, don't test for it. The generated `rts_wasm.d.ts` isn't in git, so the type is
 * written by hand; `crates/rts-wasm/src/lib.rs` has a test that every method below exists in Rust.
 */

import {
  COMMAND_RING_CAPACITY,
  HeaderWord,
  HudWord,
  MAX_FX_EVENTS,
  PLAYER_HUD_WORDS,
  SNAPSHOT_HEADER_WORDS,
  checkAbiVersion,
  type WasmBufferPointers,
} from './abi';

// wasm-interface-begin (parsed by the test in crates/rts-wasm/src/lib.rs)
/** One simulation inside WASM memory (`SimBridge` in Rust). */
export interface WasmSim {
  abi_version(): number;
  parallel_enabled(): boolean;

  step_elapsed_ms(elapsedMs: number, maxSteps: number): number;
  step_ticks(count: number): void;
  set_paused(paused: boolean): void;
  set_last_tick_ms(ms: number): void;

  front_buffer_index(): number;
  snapshot_header_ptr(): number;
  hud_ptr(): number;
  units_ptr(): number;
  buildings_ptr(): number;
  scrap_ptr(): number;
  projectiles_ptr(): number;
  fx_events_ptr(): number;
  smoke_clouds_ptr(): number;
  terrain_heights_ptr(): number;
  terrain_types_ptr(): number;
  river_sdf_ptr(): number;
  river_sdf_len(): number;
  fow_grid_ptr(): number;
  command_ring_header_ptr(): number;
  command_ring_data_ptr(): number;

  load_scenario(name: string): void;
  load_checkpoint(bytes: Uint8Array): void;
  save_checkpoint(): Uint8Array;
  is_skirmish(): boolean;
  can_rewind(): boolean;
  save_game(uiStateJson: string): Uint8Array;
  load_game(bytes: Uint8Array): string;
  rewind_ticks(ticksBack: number, pauseAfter: boolean): string;
  /** Empty if the match is not a skirmish without cheats, or is too short. */
  export_recording(): Uint8Array;
  load_bug_report_state(json: string): void;
  export_bug_report_with_details_json(
    description: string,
    screenshotPngB64: string,
    clientMetaJson: string
  ): string;
  init_multiplayer_map(
    seed: number,
    mapWidth: number,
    mapHeight: number,
    teamCount: number,
    mapId?: string,
    layout?: Uint8Array
  ): void;

  allow_cheats(): void;
  cheats_allowed(): boolean;
  run_console_command(input: string): string;
  game_vars_json(): string;

  map_features_json(): string;
  map_buildings_json(): string;
  active_bot_profiles_json(): string;
  /** `BotThought[]`, or an empty string if there are none since the last call. */
  take_bot_thoughts_json(): string;
  player_income_per_sec(playerId: number): number;
  pathing_telemetry_json(): string;
  reset_motion_metrics(): void;

  select_entity_ids(ids: Uint32Array): number;
  select_building_ids(ids: Uint32Array): number;
  selected_order_chains_json(): string;
  selected_spotting_info_json(unitIds: Uint32Array, buildingIds: Uint32Array): string;
  preview_formation_slots(
    x0: number,
    z0: number,
    x1: number,
    z1: number,
    depth: number
  ): Float32Array;
  placement_problem(
    gx: number,
    gz: number,
    kind: number,
    teamId: number,
    knownBuildings?: Float32Array
  ): string | undefined;
}

interface WasmSimConstructor {
  new (seed: number, unitCount: number): WasmSim;
  new_skirmish_with_bots_configured(
    seed: number,
    playerCount: number,
    teamCount: number,
    mapWidth: number,
    mapHeight: number,
    botProfilesJson: string,
    aiDifficulty: number,
    mapId?: string,
    layout?: Uint8Array
  ): WasmSim;
}

interface WasmModuleFunctions {
  ai_catalog_json(): string;
  build_git_commit(): string;
  /** Encoded layout, or empty if the map has none for these settings. */
  generate_map_layout(mapId: string, seed: number, teamCount: number, size: number): Uint8Array;
}
// wasm-interface-end

export interface WasmModule extends WasmModuleFunctions {
  default(): Promise<{ memory: WebAssembly.Memory }>;
  SimBridge: WasmSimConstructor;
  /** Only in the threaded build (`wasm/`), not in `wasm-single/`. */
  initThreadPool?(threads: number): Promise<void>;
}

export interface SimSetup {
  seed: number;
  unitCount: number;
  /** With both counts set, starts a skirmish against bots; otherwise the benchmark. */
  skirmishPlayers?: number;
  skirmishTeams?: number;
  botProfilesJson?: string;
  mapWidth?: number;
  mapHeight?: number;
  aiDifficulty: number;
  mapId?: string;
  /** Encoded map layout. Without one, the simulation generates it from the seed. */
  layout?: Uint8Array;
  allowCheats?: boolean;
}

export async function loadWasmModule(
  url: string
): Promise<{ mod: WasmModule; memory: WebAssembly.Memory }> {
  const mod = (await import(/* @vite-ignore */ url)) as WasmModule;
  const { memory } = await mod.default();
  return { mod, memory };
}

/** Creates the simulation, and throws if the binary doesn't match this client's snapshot layout. */
export function createWasmSim(mod: WasmModule, setup: SimSetup): WasmSim {
  const sim =
    setup.skirmishPlayers && setup.skirmishTeams
      ? mod.SimBridge.new_skirmish_with_bots_configured(
          setup.seed,
          setup.skirmishPlayers,
          setup.skirmishTeams,
          setup.mapWidth ?? 256,
          setup.mapHeight ?? 256,
          setup.botProfilesJson ?? '[]',
          setup.aiDifficulty,
          setup.mapId,
          setup.layout
        )
      : new mod.SimBridge(setup.seed, setup.unitCount);
  checkAbiVersion(sim.abi_version());
  if (setup.allowCheats) sim.allow_cheats();
  return sim;
}

export function isSharedBuffer(buffer: ArrayBufferLike): buffer is SharedArrayBuffer {
  return typeof SharedArrayBuffer !== 'undefined' && buffer instanceof SharedArrayBuffer;
}

/** Where the front snapshot and the command ring are now. Growing memory can move them. */
export function readBufferPointers(sim: WasmSim, memoryBuffer: ArrayBufferLike): WasmBufferPointers {
  const headerPtr = sim.snapshot_header_ptr();
  const hdr = new Uint32Array(memoryBuffer, headerPtr, SNAPSHOT_HEADER_WORDS);
  const hudPtr = sim.hud_ptr();
  const hud = new Uint32Array(memoryBuffer, hudPtr, PLAYER_HUD_WORDS);
  const cmdHeaderPtr = sim.command_ring_header_ptr();
  const cmdHdr = new Uint32Array(memoryBuffer, cmdHeaderPtr, 4);

  return {
    headerPtr,
    hudPtr,
    unitsPtr: sim.units_ptr(),
    buildingsPtr: sim.buildings_ptr(),
    scrapPtr: sim.scrap_ptr(),
    projectilesPtr: sim.projectiles_ptr(),
    fxEventsPtr: sim.fx_events_ptr(),
    smokeCloudsPtr: sim.smoke_clouds_ptr(),
    terrainHeightsPtr: sim.terrain_heights_ptr(),
    terrainTypesPtr: sim.terrain_types_ptr(),
    riverSdfPtr: sim.river_sdf_ptr(),
    riverSdfLen: sim.river_sdf_len(),
    fowGridPtr: sim.fow_grid_ptr(),
    cmdHeaderPtr,
    cmdRingPtr: sim.command_ring_data_ptr(),
    maxUnits: hdr[HeaderWord.MaxUnits],
    maxBuildings: hdr[HeaderWord.MaxBuildings],
    maxScrap: hdr[HeaderWord.MaxScrap],
    maxProjectiles: hdr[HeaderWord.MaxProjectiles],
    maxFxEvents: hud[HudWord.MaxFxEvents] || MAX_FX_EVENTS,
    mapWidth: hdr[HeaderWord.MapWidth],
    mapHeight: hdr[HeaderWord.MapHeight],
    cmdCapacity: cmdHdr[2] || COMMAND_RING_CAPACITY,
  };
}
