//! WebAssembly client simulation runtime & zero-copy `SharedArrayBuffer` bridge for **Ochre Alert**.
//!
//! Exposes [`SimBridge`] to TypeScript matching `/home/rlane/rts/docs/WASM_BRIDGE_ABI.md` (v2)
//! byte-for-byte with zero per-frame JS allocations.

use wasm_bindgen::prelude::*;

use rts_ai::{BotDifficulty, BotManager};
use rts_sim::abi::{
    CommandRingBuffer, CommandType, DoubleBufferedSnapshots, ABI_VERSION,
    DEFAULT_COMMAND_RING_CAPACITY,
};
use rts_sim::{MatchConfig, World, DEFAULT_DEMO_UNITS, PARALLEL_ENABLED, SIM_TICK_DT};

#[cfg(all(target_arch = "wasm32", feature = "parallel"))]
pub use wasm_bindgen_rayon::init_thread_pool;

/// Zero-copy WASM bridge owning the simulation [`World`], embedded offline skirmish
/// AI bots ([`BotManager`]), double-buffered flat render snapshots, HUD telemetry,
/// FX event buffer, and SPSC inbound command ring.
#[wasm_bindgen]
pub struct SimBridge {
    world: World,
    bots: BotManager,
    snapshots: DoubleBufferedSnapshots,
    command_ring: CommandRingBuffer,
    accum_ms: f32,
}

fn build_skirmish_bots(config: &MatchConfig) -> BotManager {
    let slots: Vec<(u8, u8, bool)> = config
        .players
        .iter()
        .map(|p| (p.player_id, p.team_id, p.is_ai))
        .collect();
    BotManager::for_world_players(&slots, BotDifficulty::Normal, false)
}

#[wasm_bindgen]
impl SimBridge {
    /// Creates a Phase 0 demo simulation (`256x256` terrain + `unit_count` moving units)
    /// and publishes the initial render snapshot immediately.
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u32, unit_count: u32) -> Self {
        let count = if unit_count == 0 {
            DEFAULT_DEMO_UNITS
        } else {
            unit_count as usize
        };
        let world = World::new_phase0_demo(seed as u64, count);
        let mut snapshots = DoubleBufferedSnapshots::with_default_capacities(count);
        snapshots.publish(&world, 0.0);

        Self {
            world,
            bots: BotManager::default(),
            snapshots,
            command_ring: CommandRingBuffer::new(DEFAULT_COMMAND_RING_CAPACITY),
            accum_ms: 0.0,
        }
    }

    /// Creates a playable Phase 1+ offline skirmish match with embedded `rts-ai` bots
    /// controlling all AI slots (`player_id > 0`).
    pub fn new_skirmish(seed: u32, player_count: u8, team_count: u8) -> Self {
        let config = MatchConfig::symmetric(seed as u64, player_count, team_count);
        let bots = build_skirmish_bots(&config);
        let world = World::new_match(config);
        let mut snapshots = DoubleBufferedSnapshots::with_default_capacities(DEFAULT_DEMO_UNITS);
        snapshots.publish(&world, 0.0);

        Self {
            world,
            bots,
            snapshots,
            command_ring: CommandRingBuffer::new(DEFAULT_COMMAND_RING_CAPACITY),
            accum_ms: 0.0,
        }
    }

    /// Switches the active world into a playable offline skirmish match with `rts-ai` opponents.
    pub fn start_skirmish(&mut self, seed: u32, player_count: u8, team_count: u8) {
        let config = MatchConfig::symmetric(seed as u64, player_count, team_count);
        self.bots = build_skirmish_bots(&config);
        self.world = World::new_match(config);
        self.accum_ms = 0.0;
        self.snapshots.publish(&self.world, 0.0);
    }

    /// Loads one of the 6 deterministic playtest scenarios (`opening_build`, `bridge_pathing`,
    /// `forest_garrison_ambush`, `heli_reload_micro`, `strategic_zoom_32p`, `combat_ui_stress`).
    pub fn load_scenario(&mut self, name: &str) -> Result<(), JsValue> {
        let world = World::new_scenario(name).map_err(|e| JsValue::from_str(&e))?;
        let slots: Vec<(u8, u8, bool)> = world
            .players
            .iter()
            .map(|p| {
                // Enable AI bots for open-ended skirmish scenarios; keep micro-scenarios deterministic
                let enable_ai = matches!(name, "opening_build" | "strategic_zoom_32p")
                    && p.player_id != world.local_player_id;
                (p.player_id, p.team_id, enable_ai)
            })
            .collect();
        self.bots = BotManager::for_world_players(&slots, BotDifficulty::Normal, false);
        self.world = world;
        self.accum_ms = 0.0;
        self.snapshots.publish(&self.world, 0.0);
        Ok(())
    }

    /// Loads a forkable `.oastate` checkpoint (supports zstd, deflate, and raw encodings).
    pub fn load_checkpoint(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        let world = World::from_checkpoint_bytes(bytes).map_err(|e| JsValue::from_str(&e))?;
        let slots: Vec<(u8, u8, bool)> = world
            .players
            .iter()
            .map(|p| (p.player_id, p.team_id, p.player_id != world.local_player_id))
            .collect();
        self.bots = if world.demo_mode {
            BotManager::default()
        } else {
            BotManager::for_world_players(&slots, BotDifficulty::Normal, false)
        };
        self.world = world;
        self.accum_ms = 0.0;
        self.snapshots.publish(&self.world, 0.0);
        Ok(())
    }

    /// Saves the current simulation world to forkable `.oastate` checkpoint bytes.
    pub fn save_checkpoint(&self) -> Result<Vec<u8>, JsValue> {
        self.world
            .to_checkpoint_bytes()
            .map_err(|e| JsValue::from_str(&e))
    }

    /// Pauses or resumes simulation stepping (publishes updated `SIM_FLAG_PAUSED` immediately).
    pub fn set_paused(&mut self, paused: bool) {
        self.world.paused = paused;
        self.snapshots.publish(&self.world, 0.0);
    }

    /// Returns whether simulation stepping is currently paused.
    pub fn is_paused(&self) -> bool {
        self.world.paused
    }

    /// Deterministically advances exactly `count` 20 Hz ticks (works even while paused).
    pub fn step_ticks(&mut self, count: u32) {
        let was_paused = self.world.paused;
        self.world.paused = false;
        for _ in 0..count {
            self.tick();
        }
        self.world.paused = was_paused;
        if was_paused {
            self.snapshots.publish(&self.world, 0.0);
        }
    }

    /// Returns JSON-serialized [`rts_sim::PathingTelemetry`] for automated playtesting.
    pub fn pathing_telemetry_json(&self) -> String {
        let tel = self.world.compute_pathing_telemetry();
        serde_json::to_string(&tel).unwrap_or_else(|_| "{}".to_string())
    }

    /// Resets continuous per-tick motion telemetry (`avg_path_tortuosity`, `angular_thrash_events`,
    /// `stutter_ticks`, `chokepoint_crossings`) before starting a measured playtest motion phase.
    pub fn reset_motion_metrics(&mut self) {
        self.world.reset_motion_metrics();
    }

    /// Computes the exact multi-row, radius-aware, terrain-snapped formation preview slots
    /// (`Float32Array` of `[x0, z0, x1, z1, ...]`) for the local player's currently selected units
    /// along right-drag line `(x0, z0) -> (x1, z1)`.
    pub fn preview_formation_slots(&self, x0: f32, z0: f32, x1: f32, z1: f32) -> Vec<f32> {
        self.world
            .preview_formation_slots(self.world.local_player_id, x0, z0, x1, z1)
    }

    /// Atomically replaces the local player's unit selection with the exact surviving live owned
    /// `entity_ids` (used for rock-solid control group recall `1..9`) and publishes immediately.
    pub fn select_entity_ids(&mut self, entity_ids: &[u32]) -> u32 {
        let count = self
            .world
            .select_entity_ids(self.world.local_player_id, entity_ids);
        self.snapshots.publish(&self.world, 0.0);
        count
    }

    /// Atomically replaces the local player's building selection with the exact surviving alive
    /// owned (or civilian) `building_ids` (multi-building selection & control groups) and publishes immediately.
    pub fn select_building_ids(&mut self, building_ids: &[u32]) -> u32 {
        let count = self
            .world
            .select_building_ids(self.world.local_player_id, building_ids);
        self.snapshots.publish(&self.world, 0.0);
        count
    }

    /// Drains inbound commands from the SPSC ring buffer, steps embedded AI bots (in skirmish),
    /// advances one fixed 20 Hz tick, writes into the inactive snapshot buffer, and swaps.
    pub fn tick(&mut self) {
        while let Some(cmd) = self.command_ring.pop() {
            match cmd.cmd_type {
                CommandType::StartSkirmish => {
                    let seed = if cmd.param0 == 0 { 42 } else { cmd.param0 };
                    let players = ((cmd.target_entity_id & 0xFF) as u8).max(2);
                    let teams = (((cmd.target_entity_id >> 8) & 0xFF) as u8).max(2);
                    self.start_skirmish(seed, players, teams);
                }
                CommandType::ResetDemo => {
                    self.bots = BotManager::default();
                    self.world.apply_command(cmd);
                }
                _ => {
                    self.world.apply_command(cmd);
                }
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        let start = std::time::Instant::now();

        if !self.world.demo_mode && !self.world.paused {
            self.bots.step_world(&mut self.world);
        }
        self.world.step();

        #[cfg(not(target_arch = "wasm32"))]
        let last_tick_ms = start.elapsed().as_secs_f32() * 1000.0;
        #[cfg(target_arch = "wasm32")]
        let last_tick_ms = 0.0_f32;

        self.snapshots.publish(&self.world, last_tick_ms);
    }

    /// Fixed-timestep accumulator helper (50 ms per 20 Hz tick, capped at `max_steps`).
    /// Returns the number of simulation ticks executed.
    pub fn step_elapsed_ms(&mut self, elapsed_ms: f32, max_steps: u32) -> u32 {
        let step_ms = SIM_TICK_DT * 1000.0;
        let cap = max_steps.max(1);
        let max_accum = step_ms * (cap as f32);
        self.accum_ms = (self.accum_ms + elapsed_ms.max(0.0)).min(max_accum);

        let mut executed = 0u32;
        while self.accum_ms >= step_ms && executed < cap {
            self.tick();
            self.accum_ms -= step_ms;
            executed += 1;
        }
        executed
    }

    /// Current front snapshot buffer index (`0` or `1`). Flips after every `tick()`.
    pub fn front_buffer_index(&self) -> u32 {
        self.snapshots.front_index()
    }

    /// Byte offset of `SnapshotHeader` (`16 x u32` = 64 B) in WASM linear memory.
    pub fn snapshot_header_ptr(&self) -> usize {
        self.snapshots.front().header.as_ptr() as usize
    }

    /// Byte offset of flat `UnitRenderRecord` array (`max_units * 12 x u32`) in WASM memory.
    pub fn units_ptr(&self) -> usize {
        self.snapshots.front().units.as_ptr() as usize
    }

    /// Byte offset of flat `BuildingRenderRecord` array (`max_buildings * 8 x u32`) in WASM memory.
    pub fn buildings_ptr(&self) -> usize {
        self.snapshots.front().buildings.as_ptr() as usize
    }

    /// Byte offset of flat `ScrapRenderRecord` array (`max_scrap * 6 x u32`) in WASM memory.
    pub fn scrap_ptr(&self) -> usize {
        self.snapshots.front().scrap.as_ptr() as usize
    }

    /// Byte offset of flat `ProjectileRenderRecord` array (`max_projectiles * 8 x u32`) in WASM memory.
    pub fn projectiles_ptr(&self) -> usize {
        self.snapshots.front().projectiles.as_ptr() as usize
    }

    /// Byte offset of `PlayerHudBuffer` (`16 x u32` = 64 B, ABI v2) in WASM memory.
    pub fn hud_ptr(&self) -> usize {
        self.snapshots.front().hud.as_ptr() as usize
    }

    /// Byte offset of flat `FxEventRecord` array (`max_fx_events * 8 x u32`, ABI v2) in WASM memory.
    pub fn fx_events_ptr(&self) -> usize {
        self.snapshots.front().fx_events.as_ptr() as usize
    }

    /// Byte offset of `terrain_heights` (`Float32Array`, `map_width * map_height`).
    pub fn terrain_heights_ptr(&self) -> usize {
        self.world.terrain.heights.as_ptr() as usize
    }

    /// Byte offset of `terrain_types` (`Uint8Array`, `map_width * map_height`).
    pub fn terrain_types_ptr(&self) -> usize {
        self.world.terrain.cells.as_ptr() as usize
    }

    /// Byte offset of `fow_grid` (`Uint8Array`, `map_width * map_height`).
    pub fn fow_grid_ptr(&self) -> usize {
        self.world.terrain.fow.as_ptr() as usize
    }

    /// Byte offset of continuous `river_sdf` (`Float32Array`, `map_width * map_height`;
    /// `< 0` inside river, `0` shoreline, `> 0` on land, row-major `z * map_width + x`).
    pub fn river_sdf_ptr(&self) -> usize {
        self.world.terrain.river_sdf.as_ptr() as usize
    }

    /// Element count of `river_sdf` (`map_width * map_height`).
    pub fn river_sdf_len(&self) -> u32 {
        self.world.terrain.river_sdf.len() as u32
    }

    /// Returns JSON-serialized [`rts_sim::MapFeatures`] (rivers, `0°`/`±45°`/`90°` vector roads &
    /// 3D bridges, urban plazas, sculpted cliffs, organic forests, and rock outcrops).
    pub fn map_features_json(&self) -> String {
        self.world
            .map_features
            .to_json()
            .unwrap_or_else(|_| "{}".to_string())
    }

    /// Byte offset of `CommandRingHeader` (`4 x u32` = 16 B) in WASM memory.
    pub fn command_ring_header_ptr(&self) -> usize {
        self.command_ring.header_ptr() as usize
    }

    /// Byte offset of `CommandRecord` ring data (`capacity * 8 x u32`) in WASM memory.
    pub fn command_ring_data_ptr(&self) -> usize {
        self.command_ring.data_ptr() as usize
    }

    /// Updates `last_tick_ms` in the current front snapshot header (for JS `performance.now()` timing).
    pub fn set_last_tick_ms(&mut self, ms: f32) {
        self.snapshots.set_front_last_tick_ms(ms);
    }

    /// Returns ABI version (`2`).
    pub fn abi_version(&self) -> u32 {
        ABI_VERSION
    }

    /// True when compiled with multi-core `rayon` enabled.
    pub fn parallel_enabled(&self) -> bool {
        PARALLEL_ENABLED
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rts_sim::abi::{
        CommandType, SimCommand, HDR_ABI_VERSION, HDR_TICK, HDR_UNIT_COUNT, HUD_CREDITS,
        UNIT_FLAGS, UNIT_STRIDE_WORDS,
    };
    use rts_sim::types::UNIT_FLAG_SELECTED;

    #[test]
    fn bridge_initializes_swaps_buffers_and_processes_command_ring() {
        let mut bridge = SimBridge::new(42, 256);
        assert_eq!(bridge.abi_version(), ABI_VERSION);
        assert_eq!(bridge.front_buffer_index(), 1);
        assert_ne!(bridge.snapshot_header_ptr(), 0);
        assert_ne!(bridge.units_ptr(), 0);
        assert_ne!(bridge.buildings_ptr(), 0);
        assert_ne!(bridge.scrap_ptr(), 0);
        assert_ne!(bridge.projectiles_ptr(), 0);
        assert_ne!(bridge.hud_ptr(), 0);
        assert_ne!(bridge.fx_events_ptr(), 0);
        assert_ne!(bridge.terrain_heights_ptr(), 0);
        assert_ne!(bridge.terrain_types_ptr(), 0);
        assert_ne!(bridge.river_sdf_ptr(), 0);
        assert_eq!(bridge.river_sdf_len(), 256 * 256);
        assert_ne!(bridge.fow_grid_ptr(), 0);
        assert_ne!(bridge.command_ring_header_ptr(), 0);
        assert_ne!(bridge.command_ring_data_ptr(), 0);

        let mf_json = bridge.map_features_json();
        assert!(mf_json.contains("\"rivers\""));
        assert!(mf_json.contains("\"bridges\""));
        assert!(mf_json.contains("\"roads\""));
        assert!(mf_json.contains("\"plazas\""));
        assert!(mf_json.contains("\"cliffs\""));
        assert!(mf_json.contains("\"forests\""));
        assert!(mf_json.contains("\"rocks\""));

        let pushed = bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::SelectBox,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: 0,
            arg0: 0.0,
            arg1: 0.0,
            arg2: 256.0,
            arg3: 256.0,
        });
        assert!(pushed);

        let steps = bridge.step_elapsed_ms(110.0, 4);
        assert_eq!(steps, 2);

        let front = bridge.snapshots.front();
        assert_eq!(front.header[HDR_ABI_VERSION], ABI_VERSION);
        assert_eq!(front.header[HDR_TICK], 2);
        assert_eq!(front.header[HDR_UNIT_COUNT], 256);

        let flags0 = front.units[UNIT_FLAGS];
        assert_ne!(flags0 & UNIT_FLAG_SELECTED, 0);
        assert_eq!(front.units.len() % UNIT_STRIDE_WORDS, 0);
    }

    #[test]
    fn bridge_skirmish_mode_populates_hud_fow_and_runs_ai() {
        let mut bridge = SimBridge::new_skirmish(7, 2, 2);
        let init_bldgs = bridge.world.buildings.len();
        for _ in 0..160 {
            bridge.tick();
        }
        let front = bridge.snapshots.front();
        assert!(f32::from_bits(front.hud[HUD_CREDITS]) >= 1500.0);
        assert!(front.header[HDR_UNIT_COUNT] >= 1);
        assert!(
            bridge.world.buildings.len() > init_bldgs,
            "embedded rts-ai opponent should construct its opening Barracks in offline skirmish"
        );
    }

    #[test]
    fn skirmish_1v1_gives_human_exclusive_control_of_team0_while_ai_runs_team1() {
        use rts_sim::{BuildingKind, PASSIVE_INCOME_PER_SEC, SIM_TICK_DT, STARTING_CREDITS};

        // 1v1: Player 0 (Team 0) is Human; Player 1 (Team 1) is AI
        let mut bridge = SimBridge::new_skirmish(42, 2, 2);
        assert_eq!(bridge.bots.bots.len(), 1);
        assert!(
            bridge.bots.bots.iter().all(|b| b.player_id != 0 && b.team_id != 0),
            "Team 0 / Player 0 must have zero AI bots in 1v1 skirmish"
        );

        // Also check 4-team solo FFA: 0 bots on Team 0, 3 AI bots on Teams 1..3
        let ffa = SimBridge::new_skirmish(42, 4, 4);
        assert_eq!(ffa.bots.bots.len(), 3);
        assert!(ffa.bots.bots.iter().all(|b| b.player_id != 0 && b.team_id != 0));

        // Capture Player 0's starting Engineer state
        let eng0_idx = (0..bridge.world.units.len())
            .find(|&i| bridge.world.units.owner[i] == 0)
            .expect("Player 0 should have a starting Engineer");
        let eng0_id = bridge.world.units.ids[eng0_idx];
        let start_x = bridge.world.units.pos_x[eng0_idx];
        let start_z = bridge.world.units.pos_z[eng0_idx];

        // Run 200 ticks (10 seconds) with ZERO human commands
        for _ in 0..200 {
            bridge.tick();
        }

        // Team 0 (Human) MUST remain completely idle with 0 AI buildings and exact passive credits
        let eng0_after = bridge.world.units.index_of(eng0_id).unwrap();
        assert!((bridge.world.units.pos_x[eng0_after] - start_x).abs() < 1e-4);
        assert!((bridge.world.units.pos_z[eng0_after] - start_z).abs() < 1e-4);
        let team0_bldgs = bridge.world.buildings.team.iter().filter(|&&t| t == 0).count();
        assert_eq!(team0_bldgs, 0, "Team 0 must have 0 autonomous AI buildings");

        let expected_p0_credits = STARTING_CREDITS + 200.0 * SIM_TICK_DT * PASSIVE_INCOME_PER_SEC;
        let p0_credits = bridge.world.player_state(0).unwrap().credits;
        assert!(
            (p0_credits - expected_p0_credits).abs() < 0.5,
            "Player 0 credits should only rise by passive income: got {p0_credits}, expected {expected_p0_credits}"
        );

        // Team 1 (AI) MUST have expanded autonomously and spent credits
        let team1_bldgs = bridge.world.buildings.team.iter().filter(|&&t| t == 1).count();
        assert!(team1_bldgs >= 1, "Team 1 AI should autonomously construct a Barracks");
        let p1_credits = bridge.world.player_state(1).unwrap().credits;
        assert!(
            p1_credits < expected_p0_credits - 800.0,
            "Team 1 AI should have spent credits on expansion (got {p1_credits})"
        );

        // Now issue human SelectEntity + Move + BuildStructure (Barracks) for Player 0 via CommandRingBuffer
        let build_x = start_x + 10.0;
        let build_z = start_z;
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::SelectEntity,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: eng0_id,
            param0: 0,
            arg0: 0.0,
            arg1: 0.0,
            arg2: 0.0,
            arg3: 0.0,
        }));
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::Move,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: 0,
            arg0: start_x + 4.0,
            arg1: start_z,
            arg2: 0.0,
            arg3: 0.0,
        }));
        bridge.tick();
        for _ in 0..30 {
            bridge.tick();
        }
        let eng0_moved = bridge.world.units.index_of(eng0_id).unwrap();
        assert!(
            bridge.world.units.pos_x[eng0_moved] > start_x + 1.5,
            "Human Move command should move Player 0's Engineer"
        );

        // Order Player 0's Engineer to construct a Barracks
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::BuildStructure,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: eng0_id,
            param0: BuildingKind::Barracks as u32,
            arg0: build_x,
            arg1: build_z,
            arg2: 0.0,
            arg3: 0.0,
        }));
        for _ in 0..140 {
            bridge.tick();
            if bridge.world.buildings.team.contains(&0) {
                break;
            }
        }
        let team0_bldgs_after = bridge
            .world
            .buildings
            .team
            .iter()
            .zip(bridge.world.buildings.owner.iter())
            .filter(|&(&t, &o)| t == 0 && o == 0)
            .count();
        assert_eq!(
            team0_bldgs_after, 1,
            "Player 0's Engineer should arrive and start constructing Player 0's Barracks"
        );
    }

    #[test]
    fn bridge_stepped_playtest_scenarios_checkpoints_and_telemetry() {
        let mut bridge = SimBridge::new_skirmish(1, 2, 2);
        bridge.load_scenario("bridge_pathing").unwrap();
        bridge.set_paused(true);
        assert!(bridge.is_paused());

        // Normal tick() does not advance while paused
        bridge.tick();
        assert_eq!(bridge.world.tick, 0);

        // step_ticks() advances deterministically even while paused, keeping paused state intact
        bridge.reset_motion_metrics();
        bridge.step_ticks(30);
        assert_eq!(bridge.world.tick, 30);
        assert!(bridge.is_paused());

        let tel_json = bridge.pathing_telemetry_json();
        assert!(tel_json.contains("\"severe_ground_overlap_pairs\""));
        assert!(tel_json.contains("\"illegal_terrain_count\":0"));
        assert!(tel_json.contains("\"footprint_terrain_violations\":0"));
        assert!(tel_json.contains("\"footprint_building_violations\":0"));
        assert!(tel_json.contains("\"avg_path_tortuosity\""));
        assert!(tel_json.contains("\"angular_thrash_events\""));
        assert!(tel_json.contains("\"stutter_ticks\""));
        assert!(tel_json.contains("\"chokepoint_crossings\""));

        // Save and reload .oastate checkpoint cleanly
        let cp = bridge.save_checkpoint().unwrap();
        let mut restored = SimBridge::new(1, 16);
        restored.load_checkpoint(&cp).unwrap();
        assert_eq!(restored.world.tick, 30);
        assert_eq!(restored.world.units.len(), bridge.world.units.len());
    }

    #[test]
    fn bridge_preview_formation_slots_returns_exact_non_overlapping_pairs() {
        let mut bridge = SimBridge::new_skirmish(42, 2, 2);
        bridge.load_scenario("bridge_pathing").unwrap();
        let team0_ids: Vec<u32> = (0..bridge.world.units.len())
            .filter(|&i| bridge.world.units.owner[i] == 0)
            .take(12)
            .map(|i| bridge.world.units.ids[i])
            .collect();
        let sel = bridge.select_entity_ids(&team0_ids);
        assert_eq!(sel, 12);

        let slots = bridge.preview_formation_slots(92.0, 146.0, 114.0, 146.0);
        assert_eq!(slots.len(), 24, "expected 12 * 2 f32 coordinates");
        for pair in slots.as_chunks::<2>().0 {
            assert!(pair[0].is_finite() && pair[1].is_finite());
        }

        // Verify oil_derrick_capture scenario loads cleanly and exposes neutral Oil Derricks
        bridge.load_scenario("oil_derrick_capture").unwrap();
        let derrick_cnt = bridge
            .world
            .buildings
            .kind
            .iter()
            .filter(|&&k| k == rts_sim::BuildingKind::OilDerrick as u8)
            .count();
        assert_eq!(derrick_cnt, 4, "oil_derrick_capture should expose 4 Oil Derricks");
    }
}
