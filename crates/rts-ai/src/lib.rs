//! Tactical AI bot controller for **Ochre Alert** (`rts-ai`).
//!
//! Bots observe strictly their own team's Fog of War ([`BotObservation`]) and emit
//! validated [`rts_sim::PlayerCommand`] payloads identical to human players.
//! Usable across `rts-server` (multiplayer AI fill), `rts-wasm` (offline browser
//! skirmish), and `rts-soak` (32-player live WebSocket clients).

pub mod apm;
pub mod baseline_v0;
pub mod common;
pub mod competitors;
pub mod genome;
#[cfg(feature = "hof_anchors")]
pub mod hof_r5_opus;
pub mod observe;
pub mod planner;
pub mod tactics;

pub use apm::{ApmLimiter, CommandPriority, APM_WINDOW_TICKS, MAX_APM, MAX_BURST_PER_SEC};
pub use baseline_v0::BaselineV0Bot;
pub use competitors::{CompetitorBot, CompetitorId};
pub use genome::BotGenome;
pub use observe::{BotObservation, ObservedBuilding, ObservedEconomy, ObservedScrap, ObservedUnit};
pub use planner::TechFocus;
pub use tactics::{PendingBuild, TacticalMemory};

use rts_sim::abi::SimCommand;
use rts_sim::{PlayerCommand, World};

use crate::planner::{pick_exploration_target, plan_production};
use crate::tactics::{micro_engineers, micro_helicopters, micro_infantry, micro_tanks};

/// Bot tactical difficulty tier (controls decision cadence).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotDifficulty {
    Easy,
    Normal,
    Hard,
}

/// Tactical utility/state-machine bot controller bound to a single player slot.
#[derive(Debug, Clone)]
pub struct SkirmishBot {
    pub player_id: u8,
    pub team_id: u8,
    pub difficulty: BotDifficulty,
    pub focus: TechFocus,
    pub genome: BotGenome,
    decision_interval_ticks: u32,
    last_decision_tick: u32,
    initialized: bool,
    memory: TacticalMemory,
    pub apm: ApmLimiter,
}

impl SkirmishBot {
    pub fn new(player_id: u8, team_id: u8, difficulty: BotDifficulty) -> Self {
        Self::with_genome(player_id, team_id, difficulty, BotGenome::default())
    }

    pub fn with_genome(
        player_id: u8,
        team_id: u8,
        difficulty: BotDifficulty,
        mut genome: BotGenome,
    ) -> Self {
        genome.clamp();
        let decision_interval_ticks = match difficulty {
            BotDifficulty::Easy => 30,
            BotDifficulty::Normal => 15,
            BotDifficulty::Hard => genome.decision_interval.clamp(4, 16),
        };
        let focus = genome.resolve_focus(player_id);
        Self {
            player_id,
            team_id,
            difficulty,
            focus,
            genome,
            decision_interval_ticks,
            last_decision_tick: 0,
            initialized: false,
            memory: TacticalMemory::default(),
            apm: ApmLimiter::default(),
        }
    }

    /// Evaluates the world strictly through this bot's team Fog of War and emits
    /// validated [`PlayerCommand`]s.
    pub fn think_player_commands(&mut self, world: &World) -> Vec<PlayerCommand> {
        if world.demo_mode || world.winner_team().is_some() {
            return Vec::new();
        }
        let obs = BotObservation::from_world(world, self.player_id, self.team_id);
        self.think_observation(&obs)
    }

    /// Evaluates an externally-constructed FoW-filtered [`BotObservation`]
    /// (for remote WebSocket clients in `rts-soak` that only have `ClientViewState`).
    pub fn think_observation(&mut self, obs: &BotObservation<'_>) -> Vec<PlayerCommand> {
        let tick = obs.tick;
        // Stagger initial decision tick slightly by player_id so 32 bots don't spike on the same tick
        if self.initialized
            && tick.saturating_sub(self.last_decision_tick) < self.decision_interval_ticks
        {
            return Vec::new();
        }
        if !self.initialized && tick < (self.player_id as u32 % 5) {
            return Vec::new();
        }
        self.initialized = true;
        self.last_decision_tick = tick;

        self.memory.refresh(obs, &self.genome);

        let mut cmds = Vec::new();
        let (home_x, home_z) = self.memory.home(obs);
        let rally_target = pick_exploration_target(
            obs,
            home_x,
            home_z,
            &self.memory.remembered_enemy_buildings,
            self.memory.scout_phase,
            false,
        );

        // 1. Macro economy & unit production queues
        plan_production(
            obs,
            self.focus,
            self.difficulty != BotDifficulty::Easy,
            &self.genome,
            rally_target,
            &mut self.memory.rallied_buildings,
            &mut cmds,
        );

        // 2. Engineer construction, cooperative repair/assist, 50% scrap reclamation
        micro_engineers(
            obs,
            &mut self.memory,
            self.focus,
            self.difficulty != BotDifficulty::Easy,
            &self.genome,
            &mut cmds,
        );

        // 3. Infantry garrisoning, fortify anti-crush/frontline, combined-arms combat
        micro_infantry(obs, &mut self.memory, &self.genome, &mut cmds);

        // 4. Tank crush, building siege, spread-concave push
        micro_tanks(obs, &mut self.memory, &self.genome, &mut cmds);

        // 5. Helicopter raids, air-to-air intercept, mandatory manual Helipad reload
        micro_helicopters(obs, &mut self.memory, &self.genome, &mut cmds);

        // Enforce strict human-fair 120 APM ceiling (rolling 60s <= 120, 1s burst <= 6)
        self.apm.admit_commands(tick, cmds)
    }

    /// Legacy Phase 0 entry point kept for backwards compatibility with callers still expecting `SimCommand`.
    /// Prefer [`Self::think_player_commands`] for full Phase 1-3 gameplay.
    pub fn think(&mut self, world: &World) -> Vec<SimCommand> {
        let tick = world.tick;
        if tick.saturating_sub(self.last_decision_tick) < self.decision_interval_ticks {
            return Vec::new();
        }
        self.last_decision_tick = tick;
        Vec::new()
    }

    /// Exposes read-only tactical memory for diagnostics/tests.
    pub fn memory(&self) -> &TacticalMemory {
        &self.memory
    }
}

/// Convenience manager for running multiple AI bots in an offline skirmish or server match.
#[derive(Debug, Clone, Default)]
pub struct BotManager {
    pub bots: Vec<SkirmishBot>,
}

impl BotManager {
    pub fn new(bots: Vec<SkirmishBot>) -> Self {
        Self { bots }
    }

    /// Creates bots for all AI-flagged slots in a [`World`] (or all slots if `all_slots == true`).
    pub fn for_world_players(
        players: &[(u8, u8, bool)],
        difficulty: BotDifficulty,
        all_slots: bool,
    ) -> Self {
        let bots = players
            .iter()
            .filter(|(_, _, is_ai)| all_slots || *is_ai)
            .map(|&(pid, tid, _)| SkirmishBot::new(pid, tid, difficulty))
            .collect();
        Self { bots }
    }

    /// Steps all managed bots and applies their validated `PlayerCommand`s to `world`.
    pub fn step_world(&mut self, world: &mut World) -> usize {
        let mut all_cmds = Vec::new();
        for bot in &mut self.bots {
            all_cmds.extend(bot.think_player_commands(world));
        }
        let count = all_cmds.len();
        for cmd in all_cmds {
            world.apply_player_command(cmd);
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rts_sim::types::{
        BuildingKind, MatchConfig, UnitKind, HELI_MAX_ROCKETS, UNIT_FLAG_LOW_AMMO,
    };

    #[test]
    fn bot_observation_enforces_strict_fog_of_war_no_maphack() {
        let mut world = World::new_match(MatchConfig::skirmish_1v1(42));

        // Spawn an enemy Tank far across the map outside Team 0's live vision
        let far_enemy = world.spawn_match_unit(UnitKind::Tank, 1, 1, 220.0, 36.0, 0.0);

        // Spawn a stealthed enemy Infantry inside a civilian building near center
        let civ_bi = (0..world.buildings.len())
            .find(|&i| BuildingKind::from_u8(world.buildings.kind[i]).unwrap().is_civilian())
            .unwrap();
        let civ_id = world.buildings.ids[civ_bi];
        let cx = world.buildings.pos_x[civ_bi];
        let cz = world.buildings.pos_z[civ_bi];
        let stealth_inf = world.spawn_match_unit(UnitKind::Infantry, 1, 1, cx + 2.0, cz, 0.0);
        world.apply_player_command(PlayerCommand::Garrison {
            player_id: 1,
            unit_ids: vec![stealth_inf],
            building_id: civ_id,
            shift_queue: false,
        });
        for _ in 0..20 {
            world.step();
        }

        let obs0 = BotObservation::from_world(&world, 0, 0);
        assert!(
            !obs0.enemy_units.iter().any(|u| u.id == far_enemy),
            "BotObservation must NEVER leak enemy units outside team FoW"
        );
        assert!(
            !obs0.enemy_units.iter().any(|u| u.id == stealth_inf),
            "BotObservation must NEVER leak stealthed garrisoned enemy Infantry"
        );
        // Any visible enemy civilian building must have garrison_count masked to 0
        for civ in &obs0.civilian_buildings {
            if civ.id == civ_id {
                assert_eq!(civ.garrison_count, 0);
            }
        }
    }

    #[test]
    fn bot_manually_reloads_empty_helicopter_at_helipad() {
        let mut world = World::new_match(MatchConfig::skirmish_1v1(19));
        let (hx, hz) = world.terrain.find_nearest_passable(UnitKind::Tank, 46.0, 210.0, 12);
        let _pad = world.spawn_match_building(BuildingKind::Helipad, 0, 0, hx, hz, 1.0);
        let heli = world.spawn_match_unit(UnitKind::Helicopter, 0, 0, hx + 14.0, hz, 0.0);
        let hi = world.units.index_of(heli).unwrap();
        world.units.rocket_count[hi] = 0;
        world.units.flags[hi] |= UNIT_FLAG_LOW_AMMO;

        let mut bot = SkirmishBot::new(0, 0, BotDifficulty::Hard);
        for _ in 0..180 {
            for cmd in bot.think_player_commands(&world) {
                world.apply_player_command(cmd);
            }
            world.step();
            if world.counters.heli_reloads_completed >= 1 {
                break;
            }
        }
        assert!(
            world.counters.heli_reloads_completed >= 1,
            "AI bot must manually return empty Helicopter to Helipad and complete reload"
        );
        let hi2 = world.units.index_of(heli).unwrap();
        assert_eq!(world.units.rocket_count[hi2], HELI_MAX_ROCKETS);
    }

    #[test]
    fn bot_opens_barracks_expands_and_handles_engineer_respawn() {
        let mut world = World::new_match(MatchConfig::symmetric(77, 4, 2));
        let mut bots: Vec<SkirmishBot> = world
            .players
            .iter()
            .map(|p| SkirmishBot::new(p.player_id, p.team_id, BotDifficulty::Hard))
            .collect();

        // Run 600 ticks (30s): all 4 players should build Barracks & start training units
        for _ in 0..600 {
            for bot in &mut bots {
                for cmd in bot.think_player_commands(&world) {
                    world.apply_player_command(cmd);
                }
            }
            world.step();
        }
        assert!(
            world.counters.buildings_constructed >= 4,
            "All 4 bots should construct opening Barracks, got {}",
            world.counters.buildings_constructed
        );

        // Wipe Player 0's units & buildings while teammate Player 2 still has a Barracks
        for i in 0..world.units.len() {
            if world.units.owner[i] == 0 {
                world.units.hp[i] = 0.0;
                world.units.flags[i] &= !rts_sim::types::UNIT_FLAG_ALIVE;
            }
        }
        for i in 0..world.buildings.len() {
            if world.buildings.owner[i] == 0 {
                world.buildings.hp[i] = 0.0;
                world.buildings.flags[i] &= !rts_sim::types::BLDG_FLAG_ALIVE;
            }
        }
        world.step();

        // Advance 320 ticks (16s) -> Engineer auto-respawns for Player 0 and bot resumes playing!
        for _ in 0..320 {
            for bot in &mut bots {
                for cmd in bot.think_player_commands(&world) {
                    world.apply_player_command(cmd);
                }
            }
            world.step();
        }
        assert!(
            world.counters.engineer_respawns >= 1,
            "expected engineer respawn: p0_units={} p0_respawn_timer={:.2} team0_barracks={} all_bldgs={:?}",
            world.units.owner.iter().filter(|&&o| o == 0).count(),
            world.player_state(0).unwrap().engineer_respawn_timer,
            (0..world.buildings.len())
                .filter(|&i| world.buildings.team[i] == 0
                    && world.buildings.kind[i] == BuildingKind::Barracks as u8)
                .count(),
            (0..world.buildings.len())
                .map(|i| (world.buildings.owner[i], world.buildings.team[i], world.buildings.kind[i], world.buildings.build_progress[i]))
                .collect::<Vec<_>>()
        );
        assert!(world.units.owner.contains(&0));
    }

    #[test]
    fn bots_play_1v1_match_to_decisive_victory_fairly() {
        let mut cfg = MatchConfig::skirmish_1v1(101);
        // Slightly faster economy in unit test so full combined-arms + victory runs fast in debug
        cfg.passive_income_per_sec = 45.0;
        let mut world = World::new_match(cfg);
        let mut bots = vec![
            SkirmishBot::new(0, 0, BotDifficulty::Hard),
            SkirmishBot::new(1, 1, BotDifficulty::Easy),
        ];

        for _ in 0..12000 {
            for bot in &mut bots {
                for cmd in bot.think_player_commands(&world) {
                    world.apply_player_command(cmd);
                }
            }
            world.step();
            if world.winner_team().is_some() {
                break;
            }
        }

        assert!(
            world.counters.buildings_constructed >= 4,
            "bots should construct production buildings"
        );
        assert!(
            world.counters.scrap_spawned >= 4,
            "bots should engage with vehicles/aircraft and spawn scrap"
        );
        assert!(
            world.counters.fortifies_completed >= 1,
            "bots should use Infantry fortify"
        );
        assert_eq!(
            world.winner_team(),
            Some(0),
            "Hard bot should decisively defeat Easy bot through fair FoW-only play (tick={}, counters={:?})",
            world.tick,
            world.counters
        );
    }

    #[test]
    fn multi_team_4v4v4v4_16_bots_expand_and_fight_cleanly() {
        let mut cfg = MatchConfig::symmetric(55, 16, 4);
        cfg.passive_income_per_sec = 35.0;
        let mut world = World::new_match(cfg);
        let mut mgr = BotManager::new(
            world
                .players
                .iter()
                .map(|p| SkirmishBot::new(p.player_id, p.team_id, BotDifficulty::Normal))
                .collect(),
        );

        for _ in 0..2400 {
            mgr.step_world(&mut world);
            world.step();
        }
        assert!(world.counters.buildings_constructed >= 12);
        assert!(world.counters.scrap_spawned >= 1);
    }

    #[test]
    fn bot_zero_cheating_hidden_state_mutation_invariance() {
        let mut world_a = World::new_match(MatchConfig::skirmish_1v1(42));
        // Advance a bit so Team 0 has a Barracks and units
        let mut boot0 = SkirmishBot::new(0, 0, BotDifficulty::Hard);
        let mut boot1 = SkirmishBot::new(1, 1, BotDifficulty::Hard);
        for _ in 0..800 {
            for cmd in boot0.think_player_commands(&world_a) {
                world_a.apply_player_command(cmd);
            }
            for cmd in boot1.think_player_commands(&world_a) {
                world_a.apply_player_command(cmd);
            }
            world_a.step();
        }

        // Clone world and heavily mutate strictly-hidden enemy state outside Team 0's FoW,
        // plus scramble terrain.fow and hidden entries of terrain.building_occ!
        let mut world_b = world_a.clone();
        let (fx, fz) = (220.0_f32, 36.0_f32);
        assert_ne!(
            BotObservation::from_world(&world_a, 0, 0).fow_at(fx, fz),
            rts_sim::FowState::Visible,
            "test point must be outside Team 0 live vision"
        );
        // Spawn extra hidden enemy units, building, and scrap in world_b
        world_b.spawn_match_unit(UnitKind::Tank, 1, 1, fx, fz, 0.0);
        world_b.spawn_match_unit(UnitKind::Helicopter, 1, 1, fx + 4.0, fz + 2.0, 0.0);
        world_b.spawn_match_building(BuildingKind::Factory, 1, 1, fx - 6.0, fz + 6.0, 1.0);
        world_b.refresh_spatial_and_fow();
        // Also corrupt world_b.terrain.fow (belongs to local_team_id, must NEVER be read by AI)
        for v in &mut world_b.terrain.fow {
            *v = 2;
        }
        // Corrupt hidden building_occ tiles in world_b
        let obs_check = BotObservation::from_world(&world_a, 0, 0);
        for iz in 0..world_b.terrain.height {
            for ix in 0..world_b.terrain.width {
                if obs_check.fow_at(ix as f32 + 0.5, iz as f32 + 0.5) != rts_sim::FowState::Visible
                {
                    let idx = world_b.terrain.index(ix, iz);
                    world_b.terrain.building_occ[idx] = 9999;
                }
            }
        }

        let mut bot_a = boot0.clone();
        let mut bot_b = boot0.clone();
        let cmds_a = bot_a.think_player_commands(&world_a);
        let cmds_b = bot_b.think_player_commands(&world_b);
        assert_eq!(
            cmds_a, cmds_b,
            "Bot MUST emit bit-for-bit identical commands regardless of hidden enemy state or terrain.building_occ/fow!"
        );
    }

    #[test]
    fn bot_strictly_obeys_120_apm_limit_across_full_match() {
        use std::collections::VecDeque;

        let mut cfg = MatchConfig::skirmish_1v1(2026);
        cfg.passive_income_per_sec = 40.0;
        let mut world = World::new_match(cfg);
        let mut bots = vec![
            SkirmishBot::new(0, 0, BotDifficulty::Hard),
            SkirmishBot::new(1, 1, BotDifficulty::Hard),
        ];
        let mut windows: [VecDeque<u32>; 2] = [VecDeque::new(), VecDeque::new()];

        for _ in 0..6000 {
            let tick = world.tick;
            for (idx, bot) in bots.iter_mut().enumerate() {
                let cmds = bot.think_player_commands(&world);
                while let Some(&front) = windows[idx].front() {
                    if tick.saturating_sub(front) >= APM_WINDOW_TICKS {
                        windows[idx].pop_front();
                    } else {
                        break;
                    }
                }
                for cmd in cmds {
                    windows[idx].push_back(tick);
                    world.apply_player_command(cmd);
                }
        assert!(
            windows[idx].len() <= MAX_APM as usize,
            "Bot {idx} exceeded 120 APM: {} commands in 60s window at tick {tick}",
            windows[idx].len()
        );
        let burst_1s = windows[idx]
            .iter()
            .rev()
            .take_while(|&&t| tick.saturating_sub(t) < 20)
            .count();
        assert!(
            burst_1s <= MAX_BURST_PER_SEC,
            "Bot {idx} exceeded 1s burst cap ({MAX_BURST_PER_SEC}): {burst_1s} at tick {tick}"
        );
            }
            world.step();
            if world.winner_team().is_some() {
                break;
            }
        }
    }

    #[test]
    fn all_competitors_obey_strict_fow_and_120_apm() {
        use std::collections::VecDeque;

        // Build a mid-game world with Fog of War and verify every competitor produces
        // bit-for-bit identical commands when hidden enemy state & terrain.building_occ/fow mutate,
        // AND stays strictly <= 120 APM (<= 6 burst/sec) during live play.
        let mut base_world = World::new_match(MatchConfig::skirmish_1v1(42));
        let mut boot0 = SkirmishBot::new(0, 0, BotDifficulty::Hard);
        let mut boot1 = SkirmishBot::new(1, 1, BotDifficulty::Hard);
        for _ in 0..700 {
            for cmd in boot0.think_player_commands(&base_world) {
                base_world.apply_player_command(cmd);
            }
            for cmd in boot1.think_player_commands(&base_world) {
                base_world.apply_player_command(cmd);
            }
            base_world.step();
        }

        let mut mutated = base_world.clone();
        let (fx, fz) = (220.0_f32, 36.0_f32);
        mutated.spawn_match_unit(UnitKind::Tank, 1, 1, fx, fz, 0.0);
        mutated.spawn_match_unit(UnitKind::Helicopter, 1, 1, fx + 4.0, fz + 2.0, 0.0);
        mutated.spawn_match_building(BuildingKind::Factory, 1, 1, fx - 6.0, fz + 6.0, 1.0);
        mutated.refresh_spatial_and_fow();
        for v in &mut mutated.terrain.fow {
            *v = 2;
        }
        let obs_check = BotObservation::from_world(&base_world, 0, 0);
        for iz in 0..mutated.terrain.height {
            for ix in 0..mutated.terrain.width {
                if obs_check.fow_at(ix as f32 + 0.5, iz as f32 + 0.5) != rts_sim::FowState::Visible
                {
                    let idx = mutated.terrain.index(ix, iz);
                    mutated.terrain.building_occ[idx] = 9999;
                }
            }
        }

        let obs_a = BotObservation::from_world(&base_world, 0, 0);
        let obs_b = BotObservation::from_world(&mutated, 0, 0);

        for &cid in CompetitorId::ENABLED {
            // 1. Strict FoW anti-cheat invariance check
            let mut ca = cid.create(0, 0, BotDifficulty::Hard);
            let mut cb = cid.create(0, 0, BotDifficulty::Hard);
            let cmds_a = ca.think_observation(&obs_a);
            let cmds_b = cb.think_observation(&obs_b);
            assert_eq!(
                cmds_a,
                cmds_b,
                "Competitor '{}' leaked hidden enemy state or terrain.building_occ/fow!",
                cid.as_str()
            );

            // 2. Strict 120 APM + 6/s burst check over 2400 ticks (2 minutes of active play)
            let mut cfg = MatchConfig::skirmish_1v1(101);
            cfg.passive_income_per_sec = 30.0;
            let mut w = World::new_match(cfg);
            let mut bot = cid.create(0, 0, BotDifficulty::Hard);
            let mut opp = BaselineV0Bot::new(1, 1, BotDifficulty::Hard);
            let mut win: VecDeque<u32> = VecDeque::new();

            for _ in 0..2400 {
                let tick = w.tick;
                let ob0 = BotObservation::from_world(&w, 0, 0);
                let c0 = bot.think_observation(&ob0);
                while let Some(&front) = win.front() {
                    if tick.saturating_sub(front) >= APM_WINDOW_TICKS {
                        win.pop_front();
                    } else {
                        break;
                    }
                }
                for cmd in c0 {
                    win.push_back(tick);
                    w.apply_player_command(cmd);
                }
                assert!(
                    win.len() <= MAX_APM as usize,
                    "Competitor '{}' exceeded 120 APM ({} in 60s) at tick {tick}",
                    cid.as_str(),
                    win.len()
                );
                let burst = win
                    .iter()
                    .rev()
                    .take_while(|&&t| tick.saturating_sub(t) < 20)
                    .count();
                assert!(
                    burst <= MAX_BURST_PER_SEC,
                    "Competitor '{}' exceeded 1s burst cap ({burst} > {MAX_BURST_PER_SEC}) at tick {tick}",
                    cid.as_str()
                );
                let ob1 = BotObservation::from_world(&w, 1, 1);
                for cmd in opp.think_observation(&ob1) {
                    w.apply_player_command(cmd);
                }
                w.step();
                if w.winner_team().is_some() {
                    break;
                }
            }
        }
    }

    #[test]
    fn bot_captures_visible_oil_derrick_and_boosts_team_income() {
        let mut world = World::new_match(MatchConfig::skirmish_1v1(99));
        let (dx, dz) = (0..world.buildings.len())
            .find(|&i| world.buildings.kind[i] == BuildingKind::OilDerrick as u8)
            .map(|i| (world.buildings.pos_x[i], world.buildings.pos_z[i]))
            .expect("match map should contain Oil Derricks");

        // Give Player 0 a completed Barracks + 2 spare Engineers right near the Oil Derrick
        let (bx, bz) = world
            .terrain
            .find_nearest_passable(UnitKind::Tank, dx - 10.0, dz, 10);
        world.spawn_match_building(BuildingKind::Barracks, 0, 0, bx, bz, 1.0);
        world.spawn_match_unit(UnitKind::Engineer, 0, 0, dx - 5.0, dz, 0.0);
        world.spawn_match_unit(UnitKind::Engineer, 0, 0, dx - 5.0, dz + 2.0, 0.0);
        let base_income = world.player_state(0).unwrap().passive_income_per_sec;

        let mut bot0 = SkirmishBot::new(0, 0, BotDifficulty::Hard);
        for _ in 0..1000 {
            for cmd in bot0.think_player_commands(&world) {
                world.apply_player_command(cmd);
            }
            world.step();
            if world.counters.derricks_captured >= 1 {
                break;
            }
        }
        assert!(
            world.counters.derricks_captured >= 1,
            "AI bot should dispatch spare Engineers to cooperatively capture visible Oil Derrick"
        );
        let new_income = world.player_state(0).unwrap().passive_income_per_sec;
        assert!(
            new_income >= base_income + 0.99,
            "Captured Oil Derrick must add +1.0 credit/s (before={base_income}, after={new_income})"
        );
    }
}
