//! Tactical AI bot controller for **Ochre Alert** (`rts-ai`).
//!
//! Bots observe strictly their own team's Fog of War ([`BotObservation`]) and emit
//! validated [`rts_sim::PlayerCommand`] payloads identical to human players.
//! Usable across `rts-server` (multiplayer AI fill), `rts-wasm` (offline browser
//! skirmish), and `rts-soak` (32-player live WebSocket clients).

pub mod apm;
pub mod baseline_v0;
pub mod competitors;
pub mod gene;
pub mod genome;
#[cfg(feature = "hof_anchors")]
pub mod hof_prev1;
#[cfg(feature = "hof_anchors")]
pub mod hof_prev2;
pub mod observe;
pub mod planner;
pub mod tactics;

pub use apm::{ApmLimiter, CommandPriority, APM_WINDOW_TICKS, MAX_APM, MAX_BURST_PER_SEC};
pub use baseline_v0::BaselineV0Bot;
pub use competitors::{CompetitorBot, CompetitorId, EvolvableBot};
pub use genome::BotGenome;
pub use observe::{
    BotObservation, ObservedBuilding, ObservedEconomy, ObservedMapPing, ObservedScrap,
    ObservedUnit,
};
pub use planner::TechFocus;
pub use tactics::{PendingBuild, TacticalMemory};

use rts_sim::{PlayerCommand, World};

use crate::planner::{pick_exploration_target, plan_production};
use crate::tactics::{
    micro_engineers, micro_helicopters, micro_infantry, micro_support_abilities, micro_tanks,
    micro_team_pings,
};

/// Bot tactical difficulty tier (controls decision cadence and AI base-income multiplier).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BotDifficulty {
    Easy = 0,
    Normal = 1,
    Hard = 2,
    Brutal = 3,
}

impl BotDifficulty {
    #[inline]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Easy,
            1 => Self::Normal,
            2 => Self::Hard,
            3 => Self::Brutal,
            _ => Self::Normal,
        }
    }

    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    #[inline]
    pub const fn income_multiplier(self) -> f32 {
        rts_sim::ai_income_multiplier_for_difficulty(self.as_u8())
    }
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
            BotDifficulty::Hard | BotDifficulty::Brutal => genome.decision_interval.clamp(4, 16),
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
        if world.winner_team().is_some() {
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

        // 6. Off-map support abilities (Artillery, Smoke) & emergency EjectDocked
        micro_support_abilities(obs, &mut cmds);

        // 7. Throttled team map pings (Defend / Repair / Attack / Scrap)
        micro_team_pings(obs, &mut self.memory, &mut cmds);

        // Enforce strict human-fair 80 APM ceiling (rolling 60s <= 80, 1s burst <= 6)
        self.apm.admit_commands(tick, cmds)
    }
}

/// Selectable AI bot profile usable in offline skirmish (`rts-wasm`) and
/// multiplayer AI backfill (`rts-server`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub enum BotProfile {
    /// Round 6 #1 tournament champion (`neon_high` — 84% sweep, Fast Armor & Derricks).
    #[default]
    NeonHigh,
    /// Round 6 #2 tournament bot (`opus_med` — High-APM Scrap & Relentless Micro).
    OpusMed,
    /// Round 6 #3 tournament bot (`sonnet_high` — Tactical Combined-Arms & Derricks).
    SonnetHigh,
    /// Round 6 #5 tournament bot (`carbon_med` — Fast Factory & Heavy Scrap Eco).
    CarbonMed,
    /// Round 5 #4 tournament bot (`helium_high` — High-Scrap Armor Pressure).
    HeliumHigh,
    /// Round 5 #6 tournament bot (`hydrogen_high` — High-Tempo Skirmisher).
    HydrogenHigh,
    /// Balanced `SkirmishBot` (`standard` / `champion_v3`, Round 6 #6).
    Standard,
    /// Original Iteration-0 anchor bot (`baseline_v0`, ideal beginner opponent).
    BaselineV0,
}

#[derive(serde::Serialize)]
struct BotCatalogEntry {
    id: &'static str,
    display_name: &'static str,
    tagline: &'static str,
    elo: Option<u32>,
    round5_elo: Option<u32>,
    tournament_round: &'static str,
}

#[derive(serde::Serialize)]
struct ActiveBotProfileEntry {
    player_id: u8,
    team_id: u8,
    profile_id: &'static str,
    display_name: &'static str,
}

impl BotProfile {
    /// Ordered list of all defined AI profiles (ranked by Official Round 6 / Round 5 standings).
    pub const ALL: &'static [BotProfile] = &[
        Self::NeonHigh,
        Self::OpusMed,
        Self::SonnetHigh,
        Self::CarbonMed,
        Self::HeliumHigh,
        Self::HydrogenHigh,
        Self::Standard,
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
            "default" => Some(Self::default()),
            "standard" | "champ_v3" | "champion_v3" | "current" => Some(Self::Standard),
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

    /// Concise style/rank tag grounded in Official Round 6 / Round 5 tournament standings.
    pub fn tagline(&self) -> &'static str {
        match self {
            Self::NeonHigh => "R6 #1 · 84% Sweep · Fast Armor & Derricks",
            Self::OpusMed => "R6 #2 · High-APM Scrap & Relentless Micro",
            Self::SonnetHigh => "R6 #3 · Tactical Combined-Arms & Derricks",
            Self::CarbonMed => "R6 #5 · Fast Factory & Heavy Scrap Eco",
            Self::HeliumHigh => "R5 #4 · High-Scrap Armor Pressure",
            Self::HydrogenHigh => "R5 #6 · High-Tempo Skirmisher",
            Self::Standard => "R6 #6 · Balanced Combined-Arms",
            Self::BaselineV0 => "Beginner Anchor AI",
        }
    }

    /// Latest official tournament Elo (Round 6 where ranked, else Round 5 / Anchor).
    pub fn elo(&self) -> Option<u32> {
        match self {
            Self::NeonHigh => Some(2159),
            Self::OpusMed => Some(1961),
            Self::SonnetHigh => Some(1953),
            Self::CarbonMed => Some(1845),
            Self::HeliumHigh => Some(1827),
            Self::HydrogenHigh => Some(1457),
            Self::Standard => Some(1456),
            Self::BaselineV0 => Some(1000),
        }
    }

    /// Tournament round tag for the displayed rating (`"R6"`, `"R5"`, or `"Anchor"`).
    pub fn tournament_round(&self) -> &'static str {
        match self {
            Self::NeonHigh | Self::OpusMed | Self::SonnetHigh | Self::CarbonMed | Self::Standard => {
                "R6"
            }
            Self::HeliumHigh | Self::HydrogenHigh => "R5",
            Self::BaselineV0 => "Anchor",
        }
    }

    /// Backwards-compatible Elo accessor returning the latest official rating.
    pub fn round5_elo(&self) -> Option<u32> {
        self.elo()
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
                elo: p.elo(),
                round5_elo: p.round5_elo(),
                tournament_round: p.tournament_round(),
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
        if world.winner_team().is_some() {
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
    fn enemy_production_activity_is_hidden_from_bots() {
        use rts_sim::types::{BLDG_FLAG_PRODUCING, BLDG_FLAG_RELOADING_HELI, BLDG_FLAG_REPAIRING_UNIT};
        let activity = BLDG_FLAG_PRODUCING | BLDG_FLAG_RELOADING_HELI | BLDG_FLAG_REPAIRING_UNIT;
        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let eng = (0..w.units.len()).find(|&i| w.units.team[i] == 0).unwrap();
        let (x, z) = (w.units.pos_x[eng], w.units.pos_z[eng]);
        let mine = w.spawn_match_building(BuildingKind::Factory, 0, 0, x + 6.0, z, 1.0);
        let theirs = w.spawn_match_building(BuildingKind::Factory, 1, 1, x - 6.0, z, 1.0);
        for id in [mine, theirs] {
            let bi = w.buildings.index_of(id).unwrap();
            w.buildings.flags[bi] |= activity;
        }
        w.refresh_spatial_and_fow();
        let obs = BotObservation::from_world(&w, 0, 0);
        let own = obs.my_buildings.iter().find(|b| b.id == mine).unwrap();
        assert_eq!(own.flags & activity, activity);
        let enemy = obs.enemy_buildings.iter().find(|b| b.id == theirs).unwrap();
        assert_eq!(enemy.flags & activity, 0);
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
            "Bot {idx} exceeded MAX_APM ({MAX_APM}): {} commands in 60s window at tick {tick}",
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

    type BotMaker = Box<dyn Fn() -> Box<dyn CompetitorBot>>;

    #[test]
    fn all_competitors_obey_strict_fow_and_120_apm() {
        audit_fow_and_apm(CompetitorId::ENABLED.iter().map(|&cid| {
            let make: BotMaker = Box::new(move || cid.create(0, 0, BotDifficulty::Hard));
            (cid, make)
        }));
    }

    #[test]
    fn all_competitors_obey_strict_fow_and_120_apm_at_gene_extremes() {
        let evolvable = CompetitorId::ENABLED.iter().filter(|cid| !cid.genes().is_empty());
        audit_fow_and_apm(evolvable.flat_map(|&cid| {
            [0.0, 1.0].map(|position| {
                let genome = vec![position; cid.genes().len()];
                let make: BotMaker =
                    Box::new(move || cid.create_with_genome(0, 0, BotDifficulty::Hard, &genome));
                (cid, make)
            })
        }));
    }

    #[test]
    fn competitor_gene_tables_are_valid() {
        for &cid in CompetitorId::ENABLED {
            let genes = cid.genes();
            let bot = cid.as_str();
            assert!(genes.len() <= gene::MAX_GENES, "{bot} has too many genes");
            let names: std::collections::BTreeSet<_> = genes.iter().map(|g| g.name).collect();
            assert_eq!(names.len(), genes.len(), "{bot} has duplicate gene names");
            for g in genes {
                assert!(g.min < g.max, "{bot} {}: empty range", g.name);
                assert!((g.min..=g.max).contains(&g.default), "{bot} {}: default", g.name);
                for (position, value) in [
                    (g.encode(g.default), g.default),
                    (f32::NAN, g.default),
                    (0.0, g.min),
                    (-1.0, g.min),
                    (1.0, g.max),
                    (2.0, g.max),
                ] {
                    assert_eq!(g.decode(position), value, "{bot} {} at {position}", g.name);
                }
            }
            assert_eq!(cid.shipped_genome().len(), genes.len(), "{bot}");
        }
    }

    fn audit_fow_and_apm(bots: impl Iterator<Item = (CompetitorId, BotMaker)>) {
        use std::collections::VecDeque;

        // Build a mid-game world with Fog of War and verify every competitor produces
        // bit-for-bit identical commands when hidden enemy state & terrain.building_occ/fow mutate,
        // AND stays strictly <= 80 APM (<= 6 burst/sec) during live play.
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

        for (cid, make) in bots {
            // 1. Strict FoW anti-cheat invariance check
            let mut ca = make();
            let mut cb = make();
            let cmds_a = ca.think_observation(&obs_a);
            let cmds_b = cb.think_observation(&obs_b);
            assert_eq!(
                cmds_a,
                cmds_b,
                "Competitor '{}' leaked hidden enemy state or terrain.building_occ/fow!",
                cid.as_str()
            );

            // 2. Strict 80 APM + 6/s burst check over 2400 ticks (2 minutes of active play)
            let mut cfg = MatchConfig::skirmish_1v1(101);
            cfg.passive_income_per_sec = 30.0;
            let mut w = World::new_match(cfg);
            let mut bot = make();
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
                    "Competitor '{}' exceeded MAX_APM ({} in 60s) at tick {tick}",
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

        assert_eq!(BotProfile::default(), BotProfile::NeonHigh);
        assert_eq!(BotProfile::from_id("default"), Some(BotProfile::NeonHigh));
        let raw = BotProfile::catalog_json();
        let parsed: serde_json::Value =
            serde_json::from_str(&raw).expect("catalog_json must be valid JSON");
        let arr = parsed.as_array().expect("catalog_json must be a JSON array");
        assert_eq!(arr.len(), 8);
        assert_eq!(arr[0]["id"], "neon_high");
        assert_eq!(arr[0]["elo"], 2159);
        assert_eq!(arr[0]["round5_elo"], 2159);
        assert_eq!(arr[0]["tournament_round"], "R6");
        assert_eq!(arr[1]["id"], "opus_med");
        assert_eq!(arr[1]["elo"], 1961);
        assert_eq!(arr[2]["id"], "sonnet_high");
        assert_eq!(arr[2]["elo"], 1953);
        assert_eq!(arr[3]["id"], "carbon_med");
        assert_eq!(arr[3]["elo"], 1845);
        assert_eq!(arr[4]["id"], "helium_high");
        assert_eq!(arr[4]["elo"], 1827);
        assert_eq!(arr[4]["tournament_round"], "R5");
        assert_eq!(arr[5]["id"], "hydrogen_high");
        assert_eq!(arr[5]["elo"], 1457);
        assert_eq!(arr[6]["id"], "standard");
        assert_eq!(arr[6]["elo"], 1456);
        assert_eq!(arr[6]["tournament_round"], "R6");
        assert_eq!(arr[7]["id"], "baseline_v0");
        assert_eq!(arr[7]["elo"], 1000);
        assert_eq!(arr[7]["round5_elo"], 1000);
        assert_eq!(arr[7]["tournament_round"], "Anchor");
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

    #[test]
    fn bot_observation_isolates_team_pings_filters_smoke_and_tracks_docked_units() {
        use rts_sim::types::{MapPingKind, SmokeCloud, UNIT_FLAG_DOCKED};

        let mut world = World::new_match(MatchConfig::symmetric(4242, 4, 2));
        // Team 0 = players 0 & 2; Team 1 = players 1 & 3
        assert!(world.push_map_ping(0, MapPingKind::Attack, 90.0, 95.0));
        assert!(world.push_map_ping(1, MapPingKind::Defend, 160.0, 165.0));
        assert!(world.push_map_ping(2, MapPingKind::Scrap, 70.0, 80.0));

        // Add one smoke cloud near player 0 (visible) and one in unexplored fog far away
        let p0x = world.units.pos_x[0];
        let p0z = world.units.pos_z[0];
        world.smoke_clouds.push(SmokeCloud {
            x: p0x + 2.0,
            z: p0z,
            radius: 7.0,
            remaining_sec: 20.0,
            max_duration_sec: 25.0,
        });
        let far_x = if p0x > 128.0 { 12.0 } else { 244.0 };
        let far_z = if p0z > 128.0 { 12.0 } else { 244.0 };
        world.smoke_clouds.push(SmokeCloud {
            x: far_x,
            z: far_z,
            radius: 7.0,
            remaining_sec: 20.0,
            max_duration_sec: 25.0,
        });

        // Mark an own Tank as docked and an enemy Tank as docked
        let my_tank = world.spawn_match_unit(UnitKind::Tank, 0, 0, p0x + 3.0, p0z, 0.0);
        let enemy_tank = world.spawn_match_unit(UnitKind::Tank, 1, 1, p0x + 5.0, p0z, 0.0);
        let my_ti = world.units.index_of(my_tank).unwrap();
        let enemy_ti = world.units.index_of(enemy_tank).unwrap();
        world.units.flags[my_ti] |= UNIT_FLAG_DOCKED;
        world.units.flags[enemy_ti] |= UNIT_FLAG_DOCKED;
        world.players[0].artillery_cooldown_sec = 12.5;
        world.players[0].smoke_cooldown_sec = 7.25;
        world.refresh_spatial_and_fow();

        let obs0 = BotObservation::from_world(&world, 0, 0);
        assert_eq!(obs0.team_pings.len(), 2, "Team 0 must see only Team 0's 2 pings");
        assert!(obs0.team_pings.iter().all(|p| p.player_id == 0 || p.player_id == 2));
        assert!(
            !obs0.team_pings.iter().any(|p| p.player_id == 1),
            "BotObservation must NEVER leak enemy Team 1 pings"
        );
        assert_eq!(obs0.smoke_clouds.len(), 1, "Unexplored smoke cloud must be FoW-filtered");
        assert!((obs0.economy.artillery_cooldown_sec - 12.5).abs() < 1e-4);
        assert!((obs0.economy.smoke_cooldown_sec - 7.25).abs() < 1e-4);
        assert!((obs0.economy.passive_income_per_sec - 10.0).abs() < 1e-4);
        assert!(
            obs0.my_units.iter().any(|u| u.id == my_tank && u.is_docked()),
            "Own docked Tank must remain observable in my_units with is_docked() == true"
        );
        assert!(
            !obs0.enemy_units.iter().any(|u| u.id == enemy_tank),
            "Enemy docked Tank must NEVER be leaked to enemy BotObservation"
        );
    }

    #[test]
    fn skirmish_bot_exercises_artillery_smoke_docking_eject_hold_fire_and_team_pings() {
        use rts_sim::types::{MapPingKind, TerrainCell, UNIT_FLAG_STEALTH};

        // Helper for a clean open arena with known FoW
        let make_arena = |seed: u64| -> World {
            let mut w = World::new_match(MatchConfig::symmetric(seed, 4, 2));
            for z in 70..190u32 {
                for x in 70..190u32 {
                    let idx = w.terrain.index(x, z);
                    w.terrain.cells[idx] = TerrainCell::Open as u8;
                    if !w.terrain.river_sdf.is_empty() {
                        w.terrain.river_sdf[idx] = 10.0;
                    }
                    w.terrain.building_occ[idx] = 0;
                }
            }
            w.buildings.flags.fill(0);
            w.units.flags.fill(0);
            w
        };

        // 1. ArtilleryCall on clustered visible enemy buildings (FF-safe)
        let mut w_arty = make_arena(5001);
        w_arty.players[0].credits = 2000.0;
        // Friendly spotter at (108, 128): distances 18 & 23 tiles -> both > 15t FF buffer and < 27t Inf vision!
        w_arty.spawn_match_unit(UnitKind::Infantry, 0, 0, 108.0, 128.0, 0.0);
        w_arty.spawn_match_building(BuildingKind::Barracks, 1, 1, 126.0, 128.0, 1.0);
        w_arty.spawn_match_building(BuildingKind::Factory, 1, 1, 131.0, 128.0, 1.0);
        w_arty.refresh_spatial_and_fow();
        let mut bot = SkirmishBot::new(0, 0, BotDifficulty::Hard);
        let cmds = bot.think_player_commands(&w_arty);
        assert!(
            cmds.iter().any(|c| matches!(c, PlayerCommand::ArtilleryCall { .. })),
            "SkirmishBot must call Artillery on FF-safe clustered visible enemy buildings: {cmds:?}"
        );

        // 2. SmokeCall to screen an endangered damaged Tank under enemy Tank fire
        let mut w_smoke = make_arena(5002);
        w_smoke.players[0].credits = 900.0;
        let dmg_tank = w_smoke.spawn_match_unit(UnitKind::Tank, 0, 0, 110.0, 128.0, 0.0);
        let dti = w_smoke.units.index_of(dmg_tank).unwrap();
        w_smoke.units.hp[dti] = 200.0;
        w_smoke.spawn_match_unit(UnitKind::Tank, 1, 1, 132.0, 128.0, std::f32::consts::PI);
        w_smoke.refresh_spatial_and_fow();
        let mut bot_s = SkirmishBot::new(0, 0, BotDifficulty::Hard);
        let cmds_s = bot_s.think_player_commands(&w_smoke);
        assert!(
            cmds_s.iter().any(|c| matches!(c, PlayerCommand::SmokeCall { .. })),
            "SkirmishBot must drop Smoke to screen an endangered damaged Tank: {cmds_s:?}"
        );

        // 3. HoldFire ON for healthy stealthed forest ambush Infantry at 18 tiles, OFF at 8 tiles
        let mut w_hf = make_arena(5003);
        let fidx = w_hf.terrain.index(110, 128);
        w_hf.terrain.cells[fidx] = TerrainCell::Forest as u8;
        let ambusher = w_hf.spawn_match_unit(UnitKind::Infantry, 0, 0, 110.5, 128.5, 0.0);
        let ai = w_hf.units.index_of(ambusher).unwrap();
        w_hf.units.flags[ai] |= UNIT_FLAG_STEALTH;
        let etank = w_hf.spawn_match_unit(UnitKind::Tank, 1, 1, 128.5, 128.5, std::f32::consts::PI);
        w_hf.refresh_spatial_and_fow();
        let mut bot_hf = SkirmishBot::new(0, 0, BotDifficulty::Hard);
        let cmds_hf = bot_hf.think_player_commands(&w_hf);
        assert!(
            cmds_hf.iter().any(|c| matches!(
                c,
                PlayerCommand::HoldFire { unit_ids, enable: Some(true), .. } if unit_ids.contains(&ambusher)
            )),
            "SkirmishBot must enable HoldFire for stealthed forest ambush Infantry: {cmds_hf:?}"
        );
        for c in cmds_hf {
            w_hf.apply_player_command(c);
        }
        // Move enemy Tank into close ambush range (8 tiles) -> HoldFire turns OFF!
        let eti = w_hf.units.index_of(etank).unwrap();
        w_hf.units.pos_x[eti] = 118.5;
        w_hf.tick += 20;
        w_hf.refresh_spatial_and_fow();
        let cmds_hf2 = bot_hf.think_player_commands(&w_hf);
        assert!(
            cmds_hf2.iter().any(|c| matches!(
                c,
                PlayerCommand::HoldFire { unit_ids, enable: Some(false), .. } if unit_ids.contains(&ambusher)
            )),
            "SkirmishBot must release HoldFire once enemy closes into ambush range: {cmds_hf2:?}"
        );

        // 4. RepairAtBuilding for injured Tank at free Factory + EjectDocked when Factory < 25% HP
        let mut w_dock = make_arena(5004);
        w_dock.players[0].credits = 200.0;
        let fac_id = w_dock.spawn_match_building(BuildingKind::Factory, 0, 0, 100.0, 128.0, 1.0);
        let inj_tank = w_dock.spawn_match_unit(UnitKind::Tank, 0, 0, 118.0, 128.0, 0.0);
        let iti = w_dock.units.index_of(inj_tank).unwrap();
        w_dock.units.hp[iti] = 240.0;
        w_dock.refresh_spatial_and_fow();
        let mut bot_d = SkirmishBot::new(0, 0, BotDifficulty::Hard);
        let cmds_d = bot_d.think_player_commands(&w_dock);
        assert!(
            cmds_d.iter().any(|c| matches!(
                c,
                PlayerCommand::RepairAtBuilding { unit_ids, building_id, .. }
                    if unit_ids.contains(&inj_tank) && *building_id == fac_id
            )),
            "SkirmishBot must dock injured Tank at free Factory via RepairAtBuilding: {cmds_d:?}"
        );
        // Simulate critically damaged servicing Factory (< 25% HP) -> emergency EjectDocked!
        let fbi = w_dock.buildings.index_of(fac_id).unwrap();
        w_dock.buildings.hp[fbi] = 500.0;
        w_dock.buildings.flags[fbi] |= rts_sim::BLDG_FLAG_REPAIRING_UNIT;
        w_dock.tick += 20;
        let cmds_ej = bot_d.think_player_commands(&w_dock);
        assert!(
            cmds_ej.iter().any(|c| matches!(
                c,
                PlayerCommand::EjectDocked { building_id, .. } if *building_id == fac_id
            )),
            "SkirmishBot must emit EjectDocked when servicing Factory HP < 25%: {cmds_ej:?}"
        );

        // 4b. RepairUnit: idle Engineer field-repairs nearby damaged Tank (< 48% HP)
        let mut w_rep = make_arena(5007);
        w_rep.players[0].credits = 200.0;
        w_rep.tick = 100;
        w_rep.spawn_match_building(BuildingKind::Barracks, 0, 0, 100.0, 128.0, 1.0);
        let eng_r = w_rep.spawn_match_unit(UnitKind::Engineer, 0, 0, 108.0, 128.0, 0.0);
        let tank_r = w_rep.spawn_match_unit(UnitKind::Tank, 0, 0, 114.0, 128.0, 0.0);
        let tri = w_rep.units.index_of(tank_r).unwrap();
        w_rep.units.hp[tri] = 180.0; // < 48% of 550
        w_rep.refresh_spatial_and_fow();
        let mut bot_r = SkirmishBot::new(0, 0, BotDifficulty::Hard);
        let cmds_r = bot_r.think_player_commands(&w_rep);
        assert!(
            cmds_r.iter().any(|c| matches!(
                c,
                PlayerCommand::RepairUnit { engineer_ids, unit_id, .. }
                    if engineer_ids.contains(&eng_r) && *unit_id == tank_r
            )),
            "SkirmishBot must dispatch idle Engineer to field-repair damaged Tank via RepairUnit: {cmds_r:?}"
        );

        // 5. Bot creates Defend ping when base is attacked & observes teammate Attack ping!
        let mut w_ping = make_arena(5005);
        w_ping.players[0].credits = 100.0;
        w_ping.spawn_match_building(BuildingKind::Barracks, 0, 0, 100.0, 128.0, 1.0);
        // Distance 15.0 < 18.0 Barracks vision so the enemy Tank is live-visible!
        w_ping.spawn_match_unit(UnitKind::Tank, 1, 1, 115.0, 128.0, std::f32::consts::PI);
        w_ping.refresh_spatial_and_fow();
        let mut bot_p = SkirmishBot::new(0, 0, BotDifficulty::Hard);
        let cmds_p = bot_p.think_player_commands(&w_ping);
        assert!(
            cmds_p.iter().any(|c| matches!(
                c,
                PlayerCommand::MapPing { kind: MapPingKind::Defend, .. }
            )),
            "SkirmishBot must emit Defend MapPing when base is threatened: {cmds_p:?}"
        );

        // Observe teammate (Player 2, Team 0) Attack ping -> bot's idle attack squad moves toward ping!
        let mut w_obs_ping = make_arena(5006);
        w_obs_ping.players[0].credits = 100.0;
        w_obs_ping.spawn_match_building(BuildingKind::Barracks, 0, 0, 100.0, 128.0, 1.0);
        for k in 0..4 {
            w_obs_ping.spawn_match_unit(UnitKind::Tank, 0, 0, 106.0 + k as f32 * 3.0, 128.0, 0.0);
        }
        w_obs_ping.tick = 100;
        assert!(w_obs_ping.push_map_ping(2, MapPingKind::Attack, 165.0, 165.0));
        w_obs_ping.refresh_spatial_and_fow();
        let mut bot_op = SkirmishBot::new(0, 0, BotDifficulty::Hard);
        let cmds_op = bot_op.think_player_commands(&w_obs_ping);
        assert!(
            cmds_op.iter().any(|c| match c {
                PlayerCommand::Move { x, z, .. } => (*x - 165.0).abs() < 12.0 && (*z - 165.0).abs() < 12.0,
                PlayerCommand::FormationMove { center_x, center_z, .. } => {
                    (*center_x - 165.0).abs() < 12.0 && (*center_z - 165.0).abs() < 12.0
                }
                _ => false,
            }),
            "SkirmishBot must rally attackers toward teammate's Attack ping (165, 165): {cmds_op:?}"
        );
    }

    #[test]
    fn bot_difficulty_brutal_tier_helpers_match_canonical_multipliers() {
        assert_eq!(BotDifficulty::from_u8(0), BotDifficulty::Easy);
        assert_eq!(BotDifficulty::from_u8(1), BotDifficulty::Normal);
        assert_eq!(BotDifficulty::from_u8(2), BotDifficulty::Hard);
        assert_eq!(BotDifficulty::from_u8(3), BotDifficulty::Brutal);
        assert_eq!(BotDifficulty::from_u8(99), BotDifficulty::Normal);
        assert!((BotDifficulty::Easy.income_multiplier() - 0.70).abs() < 1e-5);
        assert!((BotDifficulty::Normal.income_multiplier() - 1.00).abs() < 1e-5);
        assert!((BotDifficulty::Hard.income_multiplier() - 1.30).abs() < 1e-5);
        assert!((BotDifficulty::Brutal.income_multiplier() - 1.60).abs() < 1e-5);
    }

    /// Two copies of each bot watch the same match and must issue identical orders every tick.
    /// Iterating a `HashMap` while issuing orders breaks this: each map has its own random order.
    #[test]
    fn every_bot_profile_is_reproducible() {
        let first_difference = |profile: BotProfile| {
            let mut cfg = MatchConfig::skirmish_1v1(101);
            cfg.passive_income_per_sec = 45.0;
            let mut world = World::new_match(cfg);
            let bots = || [0, 1].map(|p| profile.instantiate(p, p, BotDifficulty::Hard));
            let (mut a, mut b) = (bots(), bots());
            while world.tick < 5000 && world.winner_team().is_none() {
                for (bot_a, bot_b) in a.iter_mut().zip(&mut b) {
                    let cmds = bot_a.think_player_commands(&world);
                    if cmds != bot_b.think_player_commands(&world) {
                        return Some((profile, world.tick));
                    }
                    for cmd in cmds {
                        world.apply_player_command(cmd);
                    }
                }
                world.step();
            }
            None
        };
        let differences: Vec<_> = std::thread::scope(|s| {
            let runs: Vec<_> = BotProfile::ALL
                .iter()
                .map(|&p| s.spawn(move || first_difference(p)))
                .collect();
            runs.into_iter().filter_map(|r| r.join().unwrap()).collect()
        });
        assert!(differences.is_empty(), "bots differ between runs: {differences:?}");
    }
}
