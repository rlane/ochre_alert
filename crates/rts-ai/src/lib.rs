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

/// Selectable AI bot profile usable in offline skirmish (`rts-wasm`) and
/// multiplayer AI backfill (`rts-server`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub enum BotProfile {
    /// Default balanced `SkirmishBot` (`champion_v3`, tuned for both 1v1 and 32p teams).
    #[default]
    Standard,
    /// Round 5 #1 tournament bot (`opus_med` — Claude Opus 5.5 Medium).
    OpusMed,
    /// Round 5 #2 tournament bot (`sonnet_high` — Claude Sonnet 5.5 High).
    SonnetHigh,
    /// Round 5 #3 tournament bot (`carbon_med` — Gemini Carbon Medium).
    CarbonMed,
    /// Round 5 #4 tournament bot (`helium_high` — Gemini Helium High).
    HeliumHigh,
    /// Round 5 #5 tournament bot (`neon_high` — Gemini Neon High).
    NeonHigh,
    /// Round 5 #6 tournament bot (`hydrogen_high` — Gemini Hydrogen High).
    HydrogenHigh,
    /// Original Iteration-0 anchor bot (`baseline_v0`, ideal beginner opponent).
    BaselineV0,
}

#[derive(serde::Serialize)]
struct BotCatalogEntry {
    id: &'static str,
    display_name: &'static str,
    tagline: &'static str,
    round5_elo: Option<u32>,
}

#[derive(serde::Serialize)]
struct ActiveBotProfileEntry {
    player_id: u8,
    team_id: u8,
    profile_id: &'static str,
    display_name: &'static str,
}

impl BotProfile {
    /// Ordered list of all defined AI profiles (Standard, R5 #1..#6, Baseline v0).
    pub const ALL: &'static [BotProfile] = &[
        Self::Standard,
        Self::OpusMed,
        Self::SonnetHigh,
        Self::CarbonMed,
        Self::HeliumHigh,
        Self::NeonHigh,
        Self::HydrogenHigh,
        Self::BaselineV0,
    ];

    /// Returns all defined AI profiles in canonical display order.
    pub fn all() -> &'static [BotProfile] {
        Self::ALL
    }

    /// Returns only profiles enabled by Cargo features in this build.
    pub fn enabled_profiles() -> Vec<BotProfile> {
        Self::ALL
            .iter()
            .copied()
            .filter(|p| p.is_enabled())
            .collect()
    }

    /// Stable lowercase wire/JSON identifier.
    pub fn id(&self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::OpusMed => "opus_med",
            Self::SonnetHigh => "sonnet_high",
            Self::CarbonMed => "carbon_med",
            Self::HeliumHigh => "helium_high",
            Self::NeonHigh => "neon_high",
            Self::HydrogenHigh => "hydrogen_high",
            Self::BaselineV0 => "baseline_v0",
        }
    }

    /// Parses a profile ID (case-insensitive, trimmed, supporting common short aliases).
    pub fn from_id(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "standard" | "default" | "champ_v3" | "champion_v3" | "current" => Some(Self::Standard),
            "opus_med" | "opus" => Some(Self::OpusMed),
            "sonnet_high" | "sonnet" => Some(Self::SonnetHigh),
            "carbon_med" | "carbon" => Some(Self::CarbonMed),
            "helium_high" | "helium" => Some(Self::HeliumHigh),
            "neon_high" | "neon" => Some(Self::NeonHigh),
            "hydrogen_high" | "hydrogen" => Some(Self::HydrogenHigh),
            "baseline_v0" | "baseline" | "v0" => Some(Self::BaselineV0),
            _ => None,
        }
    }

    /// Human-readable UI display name.
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Standard => "Standard (Champ v3)",
            Self::OpusMed => "Opus Med",
            Self::SonnetHigh => "Sonnet High",
            Self::CarbonMed => "Carbon Med",
            Self::HeliumHigh => "Helium High",
            Self::NeonHigh => "Neon High",
            Self::HydrogenHigh => "Hydrogen High",
            Self::BaselineV0 => "Baseline v0",
        }
    }

    /// Concise style/rank tag grounded in Official Round 5 tournament standings.
    pub fn tagline(&self) -> &'static str {
        match self {
            Self::Standard => "R5 #7 · Balanced Combined-Arms",
            Self::OpusMed => "R5 #1 · Relentless Rush & Micro",
            Self::SonnetHigh => "R5 #2 · Macro & Scrap King",
            Self::CarbonMed => "R5 #3 · Fast Factory & Efficiency",
            Self::HeliumHigh => "R5 #4 · High-Scrap Armor Pressure",
            Self::NeonHigh => "R5 #5 · Fast Armor Timing",
            Self::HydrogenHigh => "R5 #6 · High-Tempo Skirmisher",
            Self::BaselineV0 => "R5 #8 · Beginner Anchor AI",
        }
    }

    /// Official Round 5 1v1 tournament Elo (anchored at `baseline_v0 = 1000`).
    pub fn round5_elo(&self) -> Option<u32> {
        match self {
            Self::Standard => Some(1340),
            Self::OpusMed => Some(1905),
            Self::SonnetHigh => Some(1876),
            Self::CarbonMed => Some(1848),
            Self::HeliumHigh => Some(1827),
            Self::NeonHigh => Some(1671),
            Self::HydrogenHigh => Some(1457),
            Self::BaselineV0 => Some(1000),
        }
    }

    /// Maps competitor profiles to their underlying [`CompetitorId`].
    pub fn competitor_id(&self) -> Option<CompetitorId> {
        match self {
            Self::OpusMed => Some(CompetitorId::OpusMed),
            Self::SonnetHigh => Some(CompetitorId::SonnetHigh),
            Self::CarbonMed => Some(CompetitorId::CarbonMed),
            Self::HeliumHigh => Some(CompetitorId::HeliumHigh),
            Self::NeonHigh => Some(CompetitorId::NeonHigh),
            Self::HydrogenHigh => Some(CompetitorId::HydrogenHigh),
            Self::Standard | Self::BaselineV0 => None,
        }
    }

    /// Returns `true` if this profile is compiled into the current build.
    pub fn is_enabled(&self) -> bool {
        match self.competitor_id() {
            Some(cid) => cid.is_enabled(),
            None => true,
        }
    }

    /// Serializes all enabled AI profiles as a JSON array for UI/WASM consumption.
    pub fn catalog_json() -> String {
        let entries: Vec<BotCatalogEntry> = Self::enabled_profiles()
            .into_iter()
            .map(|p| BotCatalogEntry {
                id: p.id(),
                display_name: p.display_name(),
                tagline: p.tagline(),
                round5_elo: p.round5_elo(),
            })
            .collect();
        serde_json::to_string(&entries).unwrap_or_else(|_| "[]".to_string())
    }

    /// Instantiates a live [`ManagedBot`] for `(player_id, team_id)` at `difficulty`.
    /// Falls back cleanly to [`BotProfile::Standard`] if a competitor feature is disabled.
    pub fn instantiate(self, player_id: u8, team_id: u8, difficulty: BotDifficulty) -> ManagedBot {
        match self {
            Self::Standard => ManagedBot::from_skirmish(SkirmishBot::new(player_id, team_id, difficulty)),
            Self::BaselineV0 => ManagedBot {
                player_id,
                team_id,
                profile: Self::BaselineV0,
                inner: ManagedBotKind::BaselineV0(Box::new(BaselineV0Bot::new(
                    player_id, team_id, difficulty,
                ))),
            },
            other => {
                if let Some(cid) = other.competitor_id().filter(|c| c.is_enabled()) {
                    ManagedBot {
                        player_id,
                        team_id,
                        profile: other,
                        inner: ManagedBotKind::Competitor(cid.create(
                            player_id, team_id, difficulty,
                        )),
                    }
                } else {
                    ManagedBot::from_skirmish(SkirmishBot::new(player_id, team_id, difficulty))
                }
            }
        }
    }
}

enum ManagedBotKind {
    Standard(Box<SkirmishBot>),
    BaselineV0(Box<BaselineV0Bot>),
    Competitor(Box<dyn CompetitorBot>),
}

/// Polymorphic live AI bot instance managed by [`BotManager`] or `rts-server`.
/// Exposes `player_id`, `team_id`, and `profile` fields directly for ergonomic
/// backwards compatibility with existing `BotManager::bots` callers.
pub struct ManagedBot {
    pub player_id: u8,
    pub team_id: u8,
    pub profile: BotProfile,
    inner: ManagedBotKind,
}

impl std::fmt::Debug for ManagedBot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ManagedBot")
            .field("player_id", &self.player_id)
            .field("team_id", &self.team_id)
            .field("profile", &self.profile)
            .finish()
    }
}

impl ManagedBot {
    pub fn from_skirmish(bot: SkirmishBot) -> Self {
        Self {
            player_id: bot.player_id,
            team_id: bot.team_id,
            profile: BotProfile::Standard,
            inner: ManagedBotKind::Standard(Box::new(bot)),
        }
    }

    pub fn player_id(&self) -> u8 {
        self.player_id
    }

    pub fn team_id(&self) -> u8 {
        self.team_id
    }

    pub fn profile(&self) -> BotProfile {
        self.profile
    }

    /// Evaluates the world strictly through this bot's team Fog of War and emits
    /// validated [`PlayerCommand`]s.
    pub fn think_player_commands(&mut self, world: &World) -> Vec<PlayerCommand> {
        if world.demo_mode || world.winner_team().is_some() {
            return Vec::new();
        }
        match &mut self.inner {
            ManagedBotKind::Standard(b) => b.think_player_commands(world),
            ManagedBotKind::BaselineV0(b) => b.think_player_commands(world),
            ManagedBotKind::Competitor(bot) => {
                let obs = BotObservation::from_world(world, self.player_id, self.team_id);
                bot.think_observation(&obs)
            }
        }
    }

    /// Evaluates an externally-constructed FoW-filtered [`BotObservation`].
    pub fn think_observation(&mut self, obs: &BotObservation<'_>) -> Vec<PlayerCommand> {
        match &mut self.inner {
            ManagedBotKind::Standard(b) => b.think_observation(obs),
            ManagedBotKind::BaselineV0(b) => b.think_observation(obs),
            ManagedBotKind::Competitor(bot) => bot.think_observation(obs),
        }
    }
}

/// Convenience manager for running multiple (potentially heterogeneous) AI bots in
/// an offline skirmish or server match.
#[derive(Debug, Default)]
pub struct BotManager {
    pub bots: Vec<ManagedBot>,
}

impl BotManager {
    /// Backwards-compatible constructor wrapping standard [`SkirmishBot`] instances.
    pub fn new(bots: Vec<SkirmishBot>) -> Self {
        Self {
            bots: bots.into_iter().map(ManagedBot::from_skirmish).collect(),
        }
    }

    /// Constructs a manager directly from polymorphic [`ManagedBot`] instances.
    pub fn from_managed(bots: Vec<ManagedBot>) -> Self {
        Self { bots }
    }

    /// Creates standard bots for all AI-flagged slots in a [`World`]
    /// (or all slots if `all_slots == true`). Backwards-compatible default (`BotProfile::Standard`).
    pub fn for_world_players(
        players: &[(u8, u8, bool)],
        difficulty: BotDifficulty,
        all_slots: bool,
    ) -> Self {
        let slots: Vec<(u8, u8, bool, BotProfile)> = players
            .iter()
            .map(|&(pid, tid, is_ai)| (pid, tid, is_ai, BotProfile::Standard))
            .collect();
        Self::for_world_players_with_profiles(&slots, difficulty, all_slots)
    }

    /// Creates heterogeneous AI bots for all AI-flagged slots in `slots`
    /// (`(player_id, team_id, is_ai, profile)`), or all slots when `control_all_slots == true`.
    pub fn for_world_players_with_profiles(
        slots: &[(u8, u8, bool, BotProfile)],
        difficulty: BotDifficulty,
        control_all_slots: bool,
    ) -> Self {
        let bots = slots
            .iter()
            .filter(|(_, _, is_ai, _)| control_all_slots || *is_ai)
            .map(|&(pid, tid, _, profile)| profile.instantiate(pid, tid, difficulty))
            .collect();
        Self { bots }
    }

    pub fn len(&self) -> usize {
        self.bots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bots.is_empty()
    }

    /// Returns `(player_id, team_id, resolved_profile)` for every managed AI slot.
    pub fn active_profiles(&self) -> Vec<(u8, u8, BotProfile)> {
        self.bots
            .iter()
            .map(|b| (b.player_id(), b.team_id(), b.profile()))
            .collect()
    }

    /// Serializes active managed bot slots as JSON (`[{ player_id, team_id, profile_id, display_name }]`).
    pub fn active_profiles_json(&self) -> String {
        let entries: Vec<ActiveBotProfileEntry> = self
            .bots
            .iter()
            .map(|b| {
                let p = b.profile();
                ActiveBotProfileEntry {
                    player_id: b.player_id(),
                    team_id: b.team_id(),
                    profile_id: p.id(),
                    display_name: p.display_name(),
                }
            })
            .collect();
        serde_json::to_string(&entries).unwrap_or_else(|_| "[]".to_string())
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

        for _ in 0..3200 {
            mgr.step_world(&mut world);
            world.step();
        }
        assert!(world.counters.buildings_constructed >= 16);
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
        world_b.terrain.fow.fill(2);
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
        let mut bots = [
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
        mutated.terrain.fow.fill(2);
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

    #[test]
    fn bot_profile_catalog_roundtrip_and_send_bound() {
        fn assert_send<T: Send>() {}
        assert_send::<ManagedBot>();
        assert_send::<BotManager>();

        let all = BotProfile::all();
        assert_eq!(all.len(), 8, "Expected 8 AI profiles in catalog");
        for &p in all {
            assert!(p.is_enabled(), "Profile {} should be enabled by default", p.id());
            assert_eq!(BotProfile::from_id(p.id()), Some(p));
            assert_eq!(BotProfile::from_id(&p.id().to_uppercase()), Some(p));
            assert!(!p.display_name().is_empty());
            assert!(!p.tagline().is_empty());
            assert!(p.round5_elo().is_some());
        }
        assert_eq!(BotProfile::from_id("unknown_bot"), None);

        let raw = BotProfile::catalog_json();
        let parsed: serde_json::Value =
            serde_json::from_str(&raw).expect("catalog_json must be valid JSON");
        let arr = parsed.as_array().expect("catalog_json must be a JSON array");
        assert_eq!(arr.len(), 8);
        assert_eq!(arr[0]["id"], "standard");
        assert_eq!(arr[1]["id"], "opus_med");
        assert_eq!(arr[1]["round5_elo"], 1905);
        assert_eq!(arr[7]["id"], "baseline_v0");
        assert_eq!(arr[7]["round5_elo"], 1000);
    }

    #[test]
    fn bot_manager_runs_heterogeneous_profiles_in_same_match() {
        // 4-player 2v2: Player 0 is human (must never be controlled by BotManager),
        // while Players 1..3 run three distinct Round 5 competitors side-by-side.
        let mut cfg = MatchConfig::symmetric(1337, 4, 2);
        cfg.players[0].is_ai = false;
        let mut world = World::new_match(cfg.clone());

        let slots = vec![
            (cfg.players[0].player_id, cfg.players[0].team_id, false, BotProfile::Standard),
            (cfg.players[1].player_id, cfg.players[1].team_id, true, BotProfile::SonnetHigh),
            (cfg.players[2].player_id, cfg.players[2].team_id, true, BotProfile::OpusMed),
            (cfg.players[3].player_id, cfg.players[3].team_id, true, BotProfile::CarbonMed),
        ];
        let mut mgr = BotManager::for_world_players_with_profiles(&slots, BotDifficulty::Hard, false);
        assert_eq!(mgr.len(), 3);
        assert_eq!(
            mgr.active_profiles(),
            vec![
                (1, cfg.players[1].team_id, BotProfile::SonnetHigh),
                (2, cfg.players[2].team_id, BotProfile::OpusMed),
                (3, cfg.players[3].team_id, BotProfile::CarbonMed),
            ]
        );
        let active_json: serde_json::Value =
            serde_json::from_str(&mgr.active_profiles_json()).unwrap();
        assert_eq!(active_json.as_array().unwrap().len(), 3);
        assert_eq!(active_json[0]["profile_id"], "sonnet_high");
        assert_eq!(active_json[1]["profile_id"], "opus_med");
        assert_eq!(active_json[2]["profile_id"], "carbon_med");

        let p0_start: Vec<(f32, f32)> = (0..world.units.len())
            .filter(|&i| world.units.owner[i] == 0)
            .map(|i| (world.units.pos_x[i], world.units.pos_z[i]))
            .collect();

        let mut total_cmds = 0usize;
        for _ in 0..300 {
            total_cmds += mgr.step_world(&mut world);
            world.step();
        }
        assert!(total_cmds > 0, "Heterogeneous bots must issue live commands");

        // Player 0 (human) units must not have moved autonomously
        let p0_end: Vec<(f32, f32)> = (0..world.units.len())
            .filter(|&i| world.units.owner[i] == 0)
            .map(|i| (world.units.pos_x[i], world.units.pos_z[i]))
            .collect();
        assert_eq!(p0_start.len(), p0_end.len());
        for (a, b) in p0_start.iter().zip(p0_end.iter()) {
            let d2 = (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2);
            assert!(d2 < 0.01, "Human Player 0 unit moved autonomously!");
        }

        // Verify the remaining 5 profiles (Standard, HeliumHigh, NeonHigh, HydrogenHigh, BaselineV0)
        // also instantiate and step cleanly together in a single BotManager.
        let cfg2 = MatchConfig::symmetric(2027, 6, 2);
        let mut world2 = World::new_match(cfg2.clone());
        let profiles2 = [
            BotProfile::Standard,
            BotProfile::HeliumHigh,
            BotProfile::NeonHigh,
            BotProfile::HydrogenHigh,
            BotProfile::BaselineV0,
            BotProfile::OpusMed,
        ];
        let slots2: Vec<(u8, u8, bool, BotProfile)> = cfg2
            .players
            .iter()
            .enumerate()
            .map(|(i, p)| (p.player_id, p.team_id, true, profiles2[i]))
            .collect();
        let mut mgr2 =
            BotManager::for_world_players_with_profiles(&slots2, BotDifficulty::Hard, false);
        assert_eq!(mgr2.len(), 6);
        let mut cmds2 = 0usize;
        for _ in 0..160 {
            cmds2 += mgr2.step_world(&mut world2);
            world2.step();
        }
        assert!(cmds2 > 0, "All 8 BotProfile variants must tick cleanly inside BotManager");
    }

    #[test]
    fn all_profiles_build_opening_barracks_in_8v8v8v8_seed_346977() {
        // Bug Report #2 regression (`tick-1194`, `8v8v8v8`, `seed=346977`):
        // Every AI player on a 4-team 8v8v8v8 team (with human host at player 0) must find a clean
        // off-road open site and construct its opening Barracks (never stalling 50-70s with 0 buildings!).
        for &profile in BotProfile::all() {
            let mut cfg = MatchConfig::symmetric(346977, 32, 4);
            cfg.players[0].is_ai = false; // Human host on Team 0
            let mut world = World::new_match(cfg.clone());
            let slots: Vec<(u8, u8, bool, BotProfile)> = cfg
                .players
                .iter()
                .map(|p| (p.player_id, p.team_id, p.is_ai, profile))
                .collect();
            let mut mgr = BotManager::for_world_players_with_profiles(
                &slots,
                BotDifficulty::Normal,
                false,
            );
            for _ in 0..1200 {
                mgr.step_world(&mut world);
                world.step();
            }

            let mut team0_ai_with_barracks = 0usize;
            let mut total_ai_with_barracks = 0usize;
            for p in &world.players {
                if p.player_id == 0 {
                    continue;
                }
                let has_barracks = (0..world.buildings.len()).any(|bi| {
                    (world.buildings.flags[bi] & rts_sim::types::BLDG_FLAG_ALIVE) != 0
                        && world.buildings.owner[bi] == p.player_id
                        && BuildingKind::from_u8(world.buildings.kind[bi])
                            == Some(BuildingKind::Barracks)
                });
                if has_barracks {
                    total_ai_with_barracks += 1;
                    if p.team_id == 0 {
                        team0_ai_with_barracks += 1;
                    }
                }
            }
            assert_eq!(
                team0_ai_with_barracks,
                7,
                "Profile '{}' must build Barracks for all 7 AI teammates on Team 0 in 8v8v8v8 (seed=346977), got {}/7",
                profile.id(),
                team0_ai_with_barracks
            );
            assert_eq!(
                total_ai_with_barracks,
                31,
                "Profile '{}' must build Barracks for all 31 AI players in 8v8v8v8 (seed=346977), got {}/31",
                profile.id(),
                total_ai_with_barracks
            );
        }

        // Also verify dense 16v16 (2 teams, 16 players per corner!) builds opening Barracks for all 31 AI players
        let mut cfg_16v16 = MatchConfig::symmetric(346977, 32, 2);
        cfg_16v16.players[0].is_ai = false;
        let mut world_16 = World::new_match(cfg_16v16.clone());
        let slots_16: Vec<(u8, u8, bool, BotProfile)> = cfg_16v16
            .players
            .iter()
            .map(|p| (p.player_id, p.team_id, p.is_ai, BotProfile::Standard))
            .collect();
        let mut mgr_16 = BotManager::for_world_players_with_profiles(
            &slots_16,
            BotDifficulty::Normal,
            false,
        );
        for _ in 0..1200 {
            mgr_16.step_world(&mut world_16);
            world_16.step();
        }
        let ai_16_with_barracks = world_16
            .players
            .iter()
            .filter(|p| p.player_id != 0)
            .filter(|p| {
                (0..world_16.buildings.len()).any(|bi| {
                    (world_16.buildings.flags[bi] & rts_sim::types::BLDG_FLAG_ALIVE) != 0
                        && world_16.buildings.owner[bi] == p.player_id
                        && BuildingKind::from_u8(world_16.buildings.kind[bi])
                            == Some(BuildingKind::Barracks)
                })
            })
            .count();
        assert_eq!(
            ai_16_with_barracks, 31,
            "Standard bot must build opening Barracks for all 31 AI players in 16v16, got {}/31",
            ai_16_with_barracks
        );
    }

    #[test]
    fn ai_infantry_fortify_against_tanks_and_helicopters_for_bazookas() {
        // Verify AI Infantry cleanly issue Fortify when engaging enemy Tanks OR Helicopters
        // in Bazooka range (essential since only fortified/garrisoned Infantry fire Bazookas).
        for enemy_kind in [UnitKind::Tank, UnitKind::Helicopter] {
            let mut world = World::new_match(MatchConfig::skirmish_1v1(42));
            let (ix, iz) = world
                .terrain
                .find_nearest_passable(UnitKind::Infantry, 128.0, 128.0, 16);
            let inf_id = world.spawn_match_unit(UnitKind::Infantry, 0, 0, ix, iz, 0.0);
            world.spawn_match_unit(enemy_kind, 1, 1, ix + 11.0, iz, 0.0);
            world.refresh_spatial_and_fow();

            let mut bot = SkirmishBot::new(0, 0, BotDifficulty::Hard);
            let mut saw_fortify = false;
            for _ in 0..120 {
                let cmds = bot.think_player_commands(&world);
                for cmd in cmds {
                    if let PlayerCommand::Fortify {
                        ref unit_ids,
                        enable: Some(true),
                        ..
                    } = cmd
                    {
                        if unit_ids.contains(&inf_id) {
                            saw_fortify = true;
                        }
                    }
                    world.apply_player_command(cmd);
                }
                world.step();
                if saw_fortify {
                    break;
                }
            }
            assert!(
                saw_fortify,
                "AI Infantry must fortify to fire Bazookas when engaging nearby {:?}",
                enemy_kind
            );
        }
    }

    #[test]
    fn ai_building_placement_respects_6_tile_keepout_and_4_tile_forest_clearance() {
        let mut world = World::new_match(MatchConfig::skirmish_1v1(42));
        // Clear a generous 40x40 open arena at (100..140, 100..140)
        for z in 95..145u32 {
            for x in 95..145u32 {
                let idx = world.terrain.index(x, z);
                world.terrain.cells[idx] = rts_sim::types::TerrainCell::Open as u8;
                if !world.terrain.river_sdf.is_empty() {
                    world.terrain.river_sdf[idx] = 10.0;
                }
                world.terrain.building_occ[idx] = 0;
            }
        }
        // Place a Forest tile at (120, 120)
        let fidx = world.terrain.index(120, 120);
        world.terrain.cells[fidx] = rts_sim::types::TerrainCell::Forest as u8;
        // Place a friendly Barracks (4x4, half=2) at (105.5, 105.5)
        world.spawn_match_building(BuildingKind::Barracks, 0, 0, 105.5, 105.5, 1.0);
        world.refresh_spatial_and_fow();

        let obs = BotObservation::from_world(&world, 0, 0);

        // Forest at (120, 120): a 4x4 Barracks centered at (114.5, 120.5) has footprint max_x = 116,
        // distance to forest 120 = 4 tiles -> MUST be rejected (requires > 4, i.e., >= 4 open tiles gap).
        assert!(
            !crate::planner::is_valid_build_site(&obs, BuildingKind::Barracks, 114.5, 120.5),
            "site within 4 tiles of forest must be rejected"
        );
        // Centered at (113.5, 120.5): max_x = 115, 115 + 4 = 119 < 120 -> 4 open tiles gap -> legal!
        assert!(
            crate::planner::is_valid_build_site(&obs, BuildingKind::Barracks, 113.5, 120.5),
            "site with 4 full open tiles between footprint and forest must be accepted"
        );

        // Same-team Barracks at (105.5, 105.5): another 4x4 Barracks at (115.5, 105.5) has
        // edge-to-edge gap = 10 - (2 + 2) = 6.0 -> rejected under conservative 6.55 AI keep-out;
        // at (114.5, 105.5) gap = 5.0 -> strictly rejected; at (116.5, 105.5) gap = 7.0 -> accepted!
        assert!(
            !crate::planner::is_valid_build_site(&obs, BuildingKind::Barracks, 114.5, 105.5),
            "same-team building with 5-tile gap must be rejected"
        );
        assert!(
            crate::planner::is_valid_build_site(&obs, BuildingKind::Barracks, 116.5, 105.5),
            "same-team building with 7-tile gap must be accepted"
        );
    }

    #[test]
    fn bot_manager_all_eight_profiles_play_cleanly_on_small_192_and_huge_384_maps() {
        for &(label, dim) in &[("small", 192u32), ("huge", 384u32)] {
            let mut cfg = MatchConfig::symmetric(1337, 8, 2);
            cfg.map_width = dim;
            cfg.map_height = dim;
            let mut world = World::new_match(cfg);
            assert_eq!((world.terrain.width, world.terrain.height), (dim, dim));

            let profiles = BotProfile::all();
            assert_eq!(profiles.len(), 8);
            let slots: Vec<(u8, u8, bool, BotProfile)> = world
                .players
                .iter()
                .enumerate()
                .map(|(i, p)| (p.player_id, p.team_id, true, profiles[i % profiles.len()]))
                .collect();
            let mut mgr =
                BotManager::for_world_players_with_profiles(&slots, BotDifficulty::Normal, true);
            assert_eq!(mgr.len(), 8);

            let mut total_cmds = 0usize;
            for _ in 0..320 {
                total_cmds += mgr.step_world(&mut world);
                world.step();
            }

            assert!(
                total_cmds > 0,
                "{label} ({dim}x{dim}): BotManager must emit commands"
            );

            let max_f = dim as f32;
            for i in 0..world.units.len() {
                if (world.units.flags[i] & rts_sim::types::UNIT_FLAG_ALIVE) == 0 {
                    continue;
                }
                let x = world.units.pos_x[i];
                let z = world.units.pos_z[i];
                assert!(
                    x.is_finite() && z.is_finite() && x >= 0.0 && x <= max_f && z >= 0.0 && z <= max_f,
                    "{label} ({dim}x{dim}): unit out of bounds ({x}, {z})"
                );
            }

            let players_with_production = world
                .players
                .iter()
                .filter(|p| {
                    (0..world.buildings.len()).any(|bi| {
                        (world.buildings.flags[bi] & rts_sim::types::BLDG_FLAG_ALIVE) != 0
                            && world.buildings.owner[bi] == p.player_id
                            && BuildingKind::from_u8(world.buildings.kind[bi])
                                .is_some_and(|k| k.is_production())
                    })
                })
                .count();
            assert!(
                players_with_production >= 6,
                "{label} ({dim}x{dim}): expected >= 6/8 bot profiles to start production buildings within 320 ticks, got {players_with_production}/8"
            );
        }
    }
}
