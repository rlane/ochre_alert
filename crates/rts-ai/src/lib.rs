//! Tactical AI bot controller for **Ochre Alert** (`rts-ai`).
//!
//! Bots observe strictly their own team's Fog of War ([`BotObservation`]) and emit
//! validated [`rts_sim::PlayerCommand`] payloads identical to human players.
//! Usable across `rts-server` (multiplayer AI fill), `rts-wasm` (offline browser
//! skirmish), and `rts-soak` (32-player live WebSocket clients).

pub mod apm;
pub mod competitors;
pub mod gene;
pub mod genome;
pub mod geo;
#[cfg(feature = "hof_anchors")]
pub mod hof_prev1;
#[cfg(feature = "hof_anchors")]
pub mod hof_prev2;
#[cfg(feature = "exploiters")]
pub mod exploiters;
pub mod narrator;
pub mod observe;
pub mod plan;
pub mod planner;
pub mod thoughts;

pub use apm::{ApmLimiter, CommandPriority, APM_WINDOW_TICKS, MAX_APM, MAX_BURST_PER_SEC};
pub use competitors::{CompetitorBot, CompetitorId, EvolvableBot};
pub use genome::BotGenome;
pub use observe::{
    BotObservation, ObservedBuilding, ObservedEconomy, ObservedMapPing, ObservedNoise,
    ObservedScrap, ObservedUnit,
};
pub use plan::Plan;
pub use thoughts::{BotThought, Thought, ThoughtFilter};

use rts_sim::{PlayerCommand, World};

/// Bot tactical difficulty tier (controls decision cadence and AI base-income multiplier).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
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

/// The round of `ai_arena/tournaments` that the order of [`BotProfile::ALL`], the ratings and the
/// taglines are based on. A test fails when there is a newer round: read its report, then update all
/// of them (`docs/WORKER_PLAYBOOK.md`, section 4).
pub const TOURNAMENT_ROUND: u32 = 37;

/// An AI that players can choose, offline (`rts-wasm`) and on a server (`rts-server`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub enum BotProfile {
    #[default]
    OpusMed,
    CarbonMed,
    HeliumHigh,
    SonnetHigh,
    NeonHigh,
}

#[derive(serde::Serialize)]
struct BotCatalogEntry {
    id: &'static str,
    display_name: &'static str,
    tagline: String,
    elo: u32,
}

#[derive(serde::Serialize)]
struct ActiveBotProfileEntry {
    player_id: u8,
    team_id: u8,
    profile_id: &'static str,
    display_name: &'static str,
}

impl BotProfile {
    /// Best first, by the league score of [`TOURNAMENT_ROUND`]. Weak plans lower it, so a higher
    /// Elo rating may come later.
    pub const ALL: &'static [BotProfile] = &[
        Self::OpusMed,
        Self::CarbonMed,
        Self::HeliumHigh,
        Self::SonnetHigh,
        Self::NeonHigh,
    ];

    /// The profiles that are compiled into this build.
    pub fn enabled_profiles() -> Vec<BotProfile> {
        let is_enabled = |p: &BotProfile| p.competitor_id().is_enabled();
        Self::ALL.iter().copied().filter(is_enabled).collect()
    }

    /// Stable identifier on the wire and in JSON.
    pub fn id(self) -> &'static str {
        self.competitor_id().as_str()
    }

    /// Ignores case, surrounding space and a plan after `#`, and knows some short names.
    pub fn from_id(s: &str) -> Option<Self> {
        let id = s.split('#').next().unwrap_or_default();
        match id.trim().to_ascii_lowercase().as_str() {
            "default" => Some(Self::default()),
            "sonnet_high" | "sonnet" => Some(Self::SonnetHigh),
            "carbon_med" | "carbon" => Some(Self::CarbonMed),
            "neon_high" | "neon" => Some(Self::NeonHigh),
            "helium_high" | "helium" => Some(Self::HeliumHigh),
            "opus_med" | "opus" => Some(Self::OpusMed),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::SonnetHigh => "Sonnet High",
            Self::CarbonMed => "Carbon Med",
            Self::NeonHigh => "Neon High",
            Self::HeliumHigh => "Helium High",
            Self::OpusMed => "Opus Med",
        }
    }

    /// Where it is strong and how it plays, from the report of [`TOURNAMENT_ROUND`].
    fn style(self) -> &'static str {
        match self {
            Self::OpusMed => "Best in 1v1, Second in 2v2 · Many Derricks",
            Self::CarbonMed => "Best in 2v2, Third in 1v1 · Latest Factory",
            Self::HeliumHigh => "Second in 1v1, Third in 2v2 · Few Derricks",
            Self::SonnetHigh => "Fourth in Both Modes · Heavy 2v2 Losses",
            Self::NeonHigh => "Fifth in Both Modes · Fastest Factory",
        }
    }

    /// Rank among the selectable bots, and [`Self::style`].
    pub fn tagline(self) -> String {
        let rank = 1 + Self::ALL.iter().position(|&p| p == self).unwrap();
        format!("R{TOURNAMENT_ROUND} #{rank} · {}", self.style())
    }

    /// Mean of the 1v1 and 2v2 ratings of [`TOURNAMENT_ROUND`].
    pub fn elo(self) -> u32 {
        match self {
            Self::OpusMed => 1910,
            Self::CarbonMed => 1833,
            Self::HeliumHigh => 1763,
            Self::SonnetHigh => 1669,
            Self::NeonHigh => 1628,
        }
    }

    pub fn competitor_id(self) -> CompetitorId {
        match self {
            Self::SonnetHigh => CompetitorId::SonnetHigh,
            Self::CarbonMed => CompetitorId::CarbonMed,
            Self::NeonHigh => CompetitorId::NeonHigh,
            Self::HeliumHigh => CompetitorId::HeliumHigh,
            Self::OpusMed => CompetitorId::OpusMed,
        }
    }

    /// The profiles in this build as a JSON array, for the client.
    pub fn catalog_json() -> String {
        let entries: Vec<BotCatalogEntry> = Self::enabled_profiles()
            .into_iter()
            .map(|p| BotCatalogEntry {
                id: p.id(),
                display_name: p.display_name(),
                tagline: p.tagline(),
                elo: p.elo(),
            })
            .collect();
        serde_json::to_string(&entries).unwrap_or_else(|_| "[]".to_string())
    }

    /// Name of a player with this bot, which tells apart several with the same one.
    pub fn player_name(self, player_id: u8) -> String {
        format!("{} ({})", self.display_name(), player_id + 1)
    }

    /// Panics if the bot is not compiled into this build.
    pub fn instantiate(self, player_id: u8, team_id: u8, difficulty: BotDifficulty) -> ManagedBot {
        let bot = self.competitor_id().create(player_id, team_id, difficulty);
        ManagedBot::with_bot(self, bot)
    }
}

/// Lossless serializable representation of [`BotThought`] (retaining `tag` and `why`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedBotThought {
    pub player_id: u8,
    pub team_id: u8,
    pub name: String,
    pub tick: u32,
    pub thought: Thought,
}

impl From<&BotThought> for SavedBotThought {
    fn from(bt: &BotThought) -> Self {
        Self {
            player_id: bt.player_id,
            team_id: bt.team_id,
            name: bt.name.clone(),
            tick: bt.tick,
            thought: bt.thought.clone(),
        }
    }
}

impl From<SavedBotThought> for BotThought {
    fn from(s: SavedBotThought) -> Self {
        Self {
            player_id: s.player_id,
            team_id: s.team_id,
            name: s.name,
            tick: s.tick,
            thought: s.thought,
        }
    }
}

/// Serializable snapshot of a single [`ManagedBot`].
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ManagedBotState {
    pub player_id: u8,
    pub team_id: u8,
    pub profile: BotProfile,
    pub plan: usize,
    pub state: serde_json::Value,
    pub thought_filter: ThoughtFilter,
    pub thought: Option<SavedBotThought>,
}

/// Schema version embedded in [`BotManagerState`] so incompatible bot snapshots fail cleanly.
pub const BOT_STATE_SCHEMA_VERSION: u16 = 1;

/// Serializable snapshot of a [`BotManager`].
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct BotManagerState {
    #[serde(default)]
    pub schema_version: u16,
    pub bots: Vec<ManagedBotState>,
}

/// A bot in a match, run by [`BotManager`] or `rts-server`.
pub struct ManagedBot {
    pub player_id: u8,
    pub team_id: u8,
    pub profile: BotProfile,
    plan: usize,
    bot: Box<dyn CompetitorBot>,
    thought_filter: ThoughtFilter,
    thought: Option<BotThought>,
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
    /// Runs a bot of any kind under the name of `profile`, for example one made for a test.
    pub fn with_bot(profile: BotProfile, bot: Box<dyn CompetitorBot>) -> Self {
        Self {
            player_id: bot.player_id(),
            team_id: bot.team_id(),
            profile,
            plan: 0,
            bot,
            thought_filter: ThoughtFilter::default(),
            thought: None,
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

    /// Gives the bot one of its plans at random. Without this, it follows its first one.
    pub fn draw_plan(&mut self, random: u64) {
        self.plan = plan::draw_plan(self.bot.plans(), random);
        self.bot.follow_plan(self.plan);
    }

    /// The bot's ID, and which plan it follows, for [`Self::follow_spec`].
    pub fn spec(&self) -> String {
        match self.bot.plans().get(self.plan) {
            Some(plan) => format!("{}#{}", self.profile.id(), plan.name),
            None => self.profile.id().to_string(),
        }
    }

    /// Follows the plan named in a spec such as `neon_high#air`. Returns false if there is none.
    pub fn follow_spec(&mut self, spec: &str) -> bool {
        let name = spec.split_once('#').map(|(_, name)| name.trim());
        let Some(plan) = name.and_then(|name| plan::find_plan(self.bot.plans(), name)) else {
            return false;
        };
        self.plan = plan;
        self.bot.follow_plan(plan);
        true
    }

    /// Issues orders based only on what the bot's team can see.
    pub fn think_player_commands(&mut self, world: &World) -> Vec<PlayerCommand> {
        if world.winner_team().is_some() {
            return Vec::new();
        }
        self.hear(&ObservedNoise::all_from_world(world, self.team_id));
        self.think_observation(&BotObservation::from_world(
            world,
            self.player_id,
            self.team_id,
        ))
    }

    /// See [`CompetitorBot::hear`].
    pub fn hear(&mut self, noises: &[ObservedNoise]) {
        self.bot.hear(noises);
    }

    /// For clients that have no [`World`], only what the server sent them.
    /// Call [`Self::hear`] first.
    pub fn think_observation(&mut self, obs: &BotObservation<'_>) -> Vec<PlayerCommand> {
        let commands = self.bot.think_observation(obs);
        if let Some(raw) = self.bot.take_thought() {
            if let Some(thought) = self.thought_filter.admit(obs.tick, raw) {
                self.thought = Some(BotThought {
                    player_id: self.player_id,
                    team_id: self.team_id,
                    name: self.profile.player_name(self.player_id),
                    tick: obs.tick,
                    thought,
                });
            }
        }
        commands
    }

    /// The bot's latest thought, unless it was taken already.
    pub fn take_thought(&mut self) -> Option<BotThought> {
        self.thought.take()
    }

    pub fn to_state(&self) -> Result<ManagedBotState, String> {
        Ok(ManagedBotState {
            player_id: self.player_id,
            team_id: self.team_id,
            profile: self.profile,
            plan: self.plan,
            state: self.bot.snapshot_state()?,
            thought_filter: self.thought_filter.clone(),
            thought: self.thought.as_ref().map(SavedBotThought::from),
        })
    }

    pub fn from_state(s: ManagedBotState) -> Result<Self, String> {
        let bot = s.profile.competitor_id().restore_state(s.state)?;
        Ok(Self {
            player_id: s.player_id,
            team_id: s.team_id,
            profile: s.profile,
            plan: s.plan,
            bot,
            thought_filter: s.thought_filter,
            thought: s.thought.map(BotThought::from),
        })
    }
}

/// Convenience manager for running multiple (potentially heterogeneous) AI bots in
/// an offline skirmish or server match.
#[derive(Debug, Default)]
pub struct BotManager {
    pub bots: Vec<ManagedBot>,
}

impl BotManager {
    /// Creates default bots for all AI-flagged slots in a [`World`]
    /// (or all slots if `all_slots == true`).
    pub fn for_world_players(
        players: &[(u8, u8, bool)],
        difficulty: BotDifficulty,
        all_slots: bool,
    ) -> Self {
        let slots: Vec<(u8, u8, bool, BotProfile)> = players
            .iter()
            .map(|&(pid, tid, is_ai)| (pid, tid, is_ai, BotProfile::default()))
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

    /// The latest thought of each bot, except those that were taken already.
    pub fn take_thoughts(&mut self) -> Vec<BotThought> {
        self.bots
            .iter_mut()
            .filter_map(ManagedBot::take_thought)
            .collect()
    }

    /// What each managed bot orders now, with its player ID. None sees what the others order.
    pub fn think(&mut self, world: &World) -> Vec<(u8, PlayerCommand)> {
        let mut orders = Vec::new();
        for bot in &mut self.bots {
            let player_id = bot.player_id;
            let commands = bot.think_player_commands(world);
            orders.extend(commands.into_iter().map(|c| (player_id, c)));
        }
        orders
    }

    /// Steps all managed bots and applies their validated `PlayerCommand`s to `world`.
    pub fn step_world(&mut self, world: &mut World) -> usize {
        let all_cmds = self.think(world);
        let count = all_cmds.len();
        for (_, cmd) in all_cmds {
            world.apply_player_command(cmd);
        }
        count
    }

    pub fn to_state(&self) -> Result<BotManagerState, String> {
        let bots = self
            .bots
            .iter()
            .map(ManagedBot::to_state)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(BotManagerState {
            schema_version: BOT_STATE_SCHEMA_VERSION,
            bots,
        })
    }

    pub fn from_state(state: BotManagerState) -> Result<Self, String> {
        if state.schema_version != 0 && state.schema_version != BOT_STATE_SCHEMA_VERSION {
            return Err(format!(
                "incompatible bot state schema version {} (expected {BOT_STATE_SCHEMA_VERSION})",
                state.schema_version
            ));
        }
        let bots = state
            .bots
            .into_iter()
            .map(ManagedBot::from_state)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { bots })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rts_sim::types::{
        BuildingKind, MatchConfig, UnitKind, MAP_SIZE_HUGE, NEUTRAL_ID,
    };

    /// Says something new at every tick, and does nothing.
    struct Chatterbox;

    impl CompetitorBot for Chatterbox {
        fn id(&self) -> &'static str {
            "chatterbox"
        }
        fn display_name(&self) -> &'static str {
            "Chatterbox"
        }
        fn player_id(&self) -> u8 {
            1
        }
        fn team_id(&self) -> u8 {
            1
        }
        fn think_observation(&mut self, _: &BotObservation<'_>) -> Vec<PlayerCommand> {
            Vec::new()
        }
        fn take_thought(&mut self) -> Option<Thought> {
            let text = "x".repeat(500);
            Some(Thought { text, ..Thought::default() })
        }
    }

    #[test]
    fn thoughts_reach_whoever_runs_the_bots() {
        let mut world = World::new_match(MatchConfig::skirmish_1v1(42));
        let mut manager = BotManager {
            bots: vec![ManagedBot::with_bot(BotProfile::OpusMed, Box::new(Chatterbox))],
        };
        manager.step_world(&mut world);
        let thoughts = manager.take_thoughts();
        assert_eq!(thoughts.len(), 1);
        assert_eq!((thoughts[0].player_id, thoughts[0].team_id), (1, 1));
        assert_eq!(thoughts[0].name, "Opus Med (2)");
        assert_eq!(thoughts[0].thought.text.chars().count(), 79);
        assert!(manager.take_thoughts().is_empty(), "each is taken once");
    }

    fn default_bot(player_id: u8, team_id: u8, difficulty: BotDifficulty) -> ManagedBot {
        BotProfile::default().instantiate(player_id, team_id, difficulty)
    }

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
        // Nobody on team 0 has seen the building since the soldier went in
        for civ in &obs0.civilian_buildings {
            if civ.id == civ_id {
                assert_eq!((civ.team, civ.garrison_count), (NEUTRAL_ID, 0));
            }
        }
    }

    #[test]
    fn bots_know_garrisons_as_well_as_humans_do() {
        fn order(world: &mut World, cmd: PlayerCommand) {
            world.apply_player_command(cmd);
            for _ in 0..20 {
                world.step();
            }
        }
        fn enter(world: &mut World, player_id: u8, unit_ids: &[u32], building_id: u32) {
            let unit_ids = unit_ids.to_vec();
            order(world, PlayerCommand::Garrison { player_id, unit_ids, building_id, shift_queue: false });
        }
        // Team, owner and size of the garrison as `player` sees it
        fn garrison(world: &World, player: u8, id: u32) -> (u8, u8, u8) {
            let obs = BotObservation::from_world(world, player, player);
            let b = obs.civilian_buildings.iter().find(|b| b.id == id).expect("explored");
            (b.team, b.owner, b.garrison_count)
        }
        fn put(world: &mut World, unit: u32, x: f32, z: f32) {
            let i = world.units.index_of(unit).unwrap();
            (world.units.pos_x[i], world.units.pos_z[i]) = (x, z);
            (world.units.target_x[i], world.units.target_z[i]) = (x, z);
            world.refresh_spatial_and_fow();
        }
        const EMPTY: (u8, u8, u8) = (NEUTRAL_ID, NEUTRAL_ID, 0);

        let mut world = World::new_match(MatchConfig::skirmish_1v1(42));
        let civ = (0..world.buildings.len())
            .find(|&i| BuildingKind::from_u8(world.buildings.kind[i]).unwrap().is_civilian())
            .unwrap();
        let id = world.buildings.ids[civ];
        let (x, z) = (world.buildings.pos_x[civ], world.buildings.pos_z[civ]);
        let far = (world.units.pos_x[0], world.units.pos_z[0]);
        let scout = world.spawn_match_unit(UnitKind::Helicopter, 0, 0, x, z + 12.0, 0.0);
        world.refresh_spatial_and_fow();
        assert_eq!(garrison(&world, 0, id), EMPTY);

        // Out of sight, enemies move in
        put(&mut world, scout, far.0, far.1);
        let soldiers = [2.0, -2.0].map(|dx| world.spawn_match_unit(UnitKind::Infantry, 1, 1, x + dx, z, 0.0));
        enter(&mut world, 1, &soldiers, id);
        assert_eq!(garrison(&world, 1, id), (1, 1, 2), "the own garrison");
        assert_eq!(garrison(&world, 0, id), EMPTY, "not seen yet");

        put(&mut world, scout, x, z + 12.0);
        assert_eq!(garrison(&world, 0, id), (1, 1, 2), "in sight");
        let obs = BotObservation::from_world(&world, 0, 0);
        assert!(!obs.enemy_units.iter().any(|u| soldiers.contains(&u.id)), "only the building tells");

        // Out of sight again, they leave
        put(&mut world, scout, far.0, far.1);
        order(&mut world, PlayerCommand::Ungarrison { player_id: 1, building_id: id });
        assert_eq!(garrison(&world, 1, id), EMPTY);
        assert_eq!(garrison(&world, 0, id), (1, 1, 2), "as last seen");

        put(&mut world, scout, x, z + 12.0);
        assert_eq!(garrison(&world, 0, id), EMPTY, "seen again");
    }

    #[test]
    fn bot_opens_barracks_expands_and_handles_engineer_respawn() {
        let mut world = World::new_match(MatchConfig::symmetric(77, 4, 2));
        let mut bots: Vec<ManagedBot> = world
            .players
            .iter()
            .map(|p| default_bot(p.player_id, p.team_id, BotDifficulty::Hard))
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
    fn bot_with_three_times_the_income_wins_a_1v1() {
        // Bots can hold each other off for much longer than a test should take, even against three
        // times the income. NeonHigh finishes in about half of the time allowed here; CarbonMed,
        // OpusMed and SonnetHigh often need more than all of it.
        let mut world = World::new_match(MatchConfig::skirmish_1v1(104));
        for (player, income) in world.players.iter_mut().zip([45.0, 15.0]) {
            player.passive_income_per_sec = income;
            player.base_passive_income_per_sec = income;
        }
        let mut bots = vec![
            BotProfile::NeonHigh.instantiate(0, 0, BotDifficulty::Hard),
            BotProfile::NeonHigh.instantiate(1, 1, BotDifficulty::Hard),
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
            "tick={}, counters={:?}",
            world.tick,
            world.counters
        );
    }

    #[test]
    fn multi_team_4v4v4v4_16_bots_expand_and_fight_cleanly() {
        let mut cfg = MatchConfig::symmetric(55, 16, 4);
        cfg.passive_income_per_sec = 35.0;
        let mut world = World::new_match(cfg);
        let slots: Vec<_> = world
            .players
            .iter()
            .map(|p| (p.player_id, p.team_id, true))
            .collect();
        let mut mgr = BotManager::for_world_players(&slots, BotDifficulty::Normal, true);

        for _ in 0..6000 {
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

    /// Bots that take part in the self-play league must explain themselves (docs/WORKER_PLAYBOOK.md).
    #[test]
    fn competitors_voice_paced_readable_thoughts() {
        use crate::narrator::MIN_GAP_TICKS;
        use crate::thoughts::MAX_THOUGHT_CHARS;

        const MINUTES: u32 = 4;
        let talkers = CompetitorId::ENABLED
            .iter()
            .filter(|c| !matches!(c, CompetitorId::HeliumHigh | CompetitorId::HydrogenHigh));
        for &cid in talkers {
            let mut w = World::new_match(MatchConfig::skirmish_1v1(101));
            let mut bots = [0, 1].map(|p| cid.create(p, p, BotDifficulty::Hard));
            let mut said: [Vec<(u32, Thought)>; 2] = Default::default();
            for _ in 0..MINUTES * 60 * rts_sim::types::SIM_TICK_HZ {
                let mut cmds = Vec::new();
                for (bot, log) in bots.iter_mut().zip(&mut said) {
                    let obs = BotObservation::from_world(&w, bot.player_id(), bot.team_id());
                    cmds.extend(bot.think_observation(&obs));
                    log.extend(bot.take_thought().map(|t| (obs.tick, t)));
                }
                for cmd in cmds {
                    w.apply_player_command(cmd);
                }
                w.step();
            }
            for log in &said {
                let name = cid.as_str();
                let per_minute = log.len() as f32 / MINUTES as f32;
                assert!((1.0..=8.0).contains(&per_minute), "{name}: {per_minute} thoughts/min");
                assert!(log.iter().any(|(_, t)| t.is_shift), "{name}: no shifts");
                assert!(log.iter().any(|(_, t)| !t.is_shift), "{name}: no musings");
                let paced = log.windows(2).all(|w| w[1].0 - w[0].0 >= MIN_GAP_TICKS);
                assert!(paced, "{name}: too fast");
                for (_, t) in log {
                    let chars = t.text.chars().count();
                    assert!((1..=MAX_THOUGHT_CHARS).contains(&chars), "{name}: length of {t:?}");
                    assert!(!t.text.contains(['{', '}']), "{name}: unfilled field in {t:?}");
                    assert!(!t.tag.is_empty() && !t.why.is_empty(), "{name}: unexplained {t:?}");
                }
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
    fn all_competitors_obey_strict_fow_and_120_apm_with_every_plan() {
        audit_fow_and_apm(CompetitorId::ENABLED.iter().flat_map(|&cid| {
            // The first plan is the default, which has its own test.
            (1..cid.plans().len()).map(move |plan| {
                let make: BotMaker = Box::new(move || {
                    let mut bot = cid.create(0, 0, BotDifficulty::Hard);
                    bot.follow_plan(plan);
                    bot
                });
                (cid, make)
            })
        }));
    }

    /// Every plan after the first allows more code, as an incentive to have them.
    #[test]
    fn competitor_folders_are_within_the_line_cap() {
        const LINES: usize = 4500;
        const LINES_PER_EXTRA_PLAN: usize = 500;
        const MAX_EXTRA_PLANS: usize = 4;
        fn count_lines(dir: &std::path::Path) -> usize {
            let entries = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
            entries
                .map(|path| match path.extension() {
                    _ if path.is_dir() => count_lines(&path),
                    // Spoken lines are free
                    Some(ext) if ext == "rs" && !path.ends_with("thoughts.rs") => {
                        std::fs::read_to_string(&path).unwrap().lines().count()
                    }
                    _ => 0,
                })
                .sum()
        }
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/competitors");
        for &cid in CompetitorId::ENABLED {
            let extra_plans = cid.plans().len().saturating_sub(1).min(MAX_EXTRA_PLANS);
            let cap = LINES + extra_plans * LINES_PER_EXTRA_PLAN;
            let lines = count_lines(&folder.join(cid.as_str()));
            assert!(
                lines <= cap,
                "{} has {lines} lines without thoughts.rs, but the cap is {cap}",
                cid.as_str()
            );
        }
    }

    #[test]
    fn competitors_give_their_plan_away_at_the_start() {
        let world = World::new_match(MatchConfig::skirmish_1v1(101));
        let obs = BotObservation::from_world(&world, 0, 0);
        for &cid in CompetitorId::ENABLED {
            for (i, plan) in cid.plans().iter().enumerate() {
                let mut bot = cid.create(0, 0, BotDifficulty::Hard);
                bot.follow_plan(i);
                bot.think_observation(&obs);
                let tag = bot.take_thought().map(|t| t.tag);
                assert_eq!(tag, Some(format!("plan_{}", plan.name)), "{}", cid.as_str());
            }
        }
    }

    #[test]
    fn competitor_plans_are_valid() {
        for &cid in CompetitorId::ENABLED {
            let names: std::collections::BTreeSet<_> = cid.plans().iter().map(|p| p.name).collect();
            assert_eq!(names.len(), cid.plans().len(), "{cid:?} has duplicate plan names");
            for plan in cid.plans() {
                let is_plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
                assert!(!plan.name.is_empty() && plan.name.chars().all(is_plain), "{plan:?}");
                assert!(!plan.summary.is_empty(), "{plan:?}");
            }
        }
    }

    #[test]
    fn plans_are_drawn_named_and_kept_from_the_players() {
        let make = || BotProfile::NeonHigh.instantiate(1, 1, BotDifficulty::Normal);
        let drawn: std::collections::BTreeSet<String> = (0..50)
            .map(|random| {
                let mut bot = make();
                bot.draw_plan(random);
                bot.spec()
            })
            .collect();
        assert_eq!(drawn.len(), CompetitorId::NeonHigh.plans().len());
        for spec in &drawn {
            assert_eq!(BotProfile::from_id(spec), Some(BotProfile::NeonHigh));
            let mut manager = BotManager { bots: vec![make()] };
            assert!(manager.bots[0].follow_spec(spec));
            assert_eq!(&manager.bots[0].spec(), spec);
            assert!(!manager.active_profiles_json().contains('#'));
        }
        assert!(!make().follow_spec("neon_high#nonsense"));
        assert!(!make().follow_spec("neon_high"));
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
        let mut boot0 = default_bot(0, 0, BotDifficulty::Hard);
        let mut boot1 = default_bot(1, 1, BotDifficulty::Hard);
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
            let mut opp = default_bot(1, 1, BotDifficulty::Hard);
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

        // Pin CarbonMed rather than BotProfile::default(): OpusMed's pick_derrick skips a Derrick
        // on the enemy's half unless nearby combat power >= 4.0.
        let mut bot0 = BotProfile::CarbonMed.instantiate(0, 0, BotDifficulty::Hard);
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

        for &p in BotProfile::ALL {
            assert_eq!(BotProfile::from_id(p.id()), Some(p));
            assert_eq!(BotProfile::from_id(&p.id().to_uppercase()), Some(p));
        }
        // Bots that were removed.
        for id in ["unknown_bot", "standard", "baseline_v0", "hydrogen_high"] {
            assert_eq!(BotProfile::from_id(id), None);
        }
        assert_eq!(BotProfile::from_id("default"), Some(BotProfile::ALL[0]));

        let catalog: serde_json::Value =
            serde_json::from_str(&BotProfile::catalog_json()).unwrap();
        assert_eq!(catalog.as_array().unwrap().len(), BotProfile::ALL.len());
        let best = BotProfile::ALL[0];
        assert_eq!(catalog[0]["id"], best.id());
        assert_eq!(
            catalog[0]["tagline"],
            format!("R{TOURNAMENT_ROUND} #1 · {}", best.style())
        );
    }

    #[test]
    fn bot_manager_runs_heterogeneous_profiles_in_same_match() {
        // 4-player 2v2: Player 0 is human (must never be controlled by BotManager),
        // while Players 1..3 run three distinct Round 5 competitors side-by-side.
        let mut cfg = MatchConfig::symmetric(1337, 4, 2);
        cfg.players[0].is_ai = false;
        let mut world = World::new_match(cfg.clone());

        let slots = vec![
            (cfg.players[0].player_id, cfg.players[0].team_id, false, BotProfile::default()),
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
    }

    /// With so many bots at each base, good ground runs out and teammates race for the same sites.
    #[test]
    fn every_bot_of_a_crowded_team_builds_its_first_barracks() {
        let without_barracks = |profile: BotProfile, teams: u8| {
            // The size that the lobby suggests for so many players
            let mut cfg =
                MatchConfig::symmetric_sized(346977, 32, teams, MAP_SIZE_HUGE, MAP_SIZE_HUGE);
            cfg.players[0].is_ai = false;
            let slots: Vec<(u8, u8, bool, BotProfile)> = cfg
                .players
                .iter()
                .map(|p| (p.player_id, p.team_id, p.is_ai, profile))
                .collect();
            let mut world = World::new_match(cfg);
            let mut bots = BotManager::for_world_players_with_profiles(
                &slots,
                BotDifficulty::Normal,
                false,
            );
            // An enemy may destroy a Barracks again, so remember who has had one.
            let mut missing: Vec<u8> = (1..32).collect();
            for _ in 0..24 {
                for _ in 0..100 {
                    bots.step_world(&mut world);
                    world.step();
                }
                missing.retain(|&id| {
                    !(0..world.buildings.len()).any(|i| {
                        world.buildings.owner[i] == id
                            && world.buildings.kind[i] == BuildingKind::Barracks as u8
                    })
                });
                if missing.is_empty() {
                    break;
                }
            }
            missing
        };
        let mut cases: Vec<(BotProfile, u8)> = BotProfile::ALL.iter().map(|&p| (p, 4)).collect();
        cases.extend([(BotProfile::NeonHigh, 2), (BotProfile::OpusMed, 2)]);
        for (profile, teams) in cases {
            let missing = without_barracks(profile, teams);
            assert!(
                missing.is_empty(),
                "{} ({teams} teams): players {missing:?} built no Barracks in two minutes",
                profile.id()
            );
        }
    }

    #[test]
    fn ai_building_placement_respects_6_tile_keepout_and_4_tile_forest_clearance() {
        let mut world = World::new_match(MatchConfig::on_proving_ground(2));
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
    fn bot_manager_all_profiles_play_cleanly_on_small_192_and_huge_384_maps() {
        for &(label, dim) in &[("small", 192u32), ("huge", 384u32)] {
            let mut cfg = MatchConfig::symmetric(1337, 8, 2);
            cfg.map_width = dim;
            cfg.map_height = dim;
            let mut world = World::new_match(cfg);
            assert_eq!((world.terrain.width, world.terrain.height), (dim, dim));

            let profiles = BotProfile::ALL;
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
                "{label} ({dim}x{dim}): expected >= 6/8 players to start production buildings within 320 ticks, got {players_with_production}/8"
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
    fn all_competitors_save_restore_determinism() {
        fn gameplay_digest(w: &World) -> Vec<(&'static str, u64)> {
            w.state_digest()
                .into_iter()
                .filter(|(k, _)| *k != "telemetry")
                .collect()
        }

        // 1. Test every enabled CompetitorId (including HydrogenHigh) and up to 2 plans each.
        for &cid in CompetitorId::ENABLED {
            let plan_count = cid.plans().len().clamp(1, 2);
            for plan_idx in 0..plan_count {
                let mut cfg = MatchConfig::skirmish_1v1(101);
                cfg.passive_income_per_sec = 30.0;
                let mut w1 = World::new_match(cfg);
                let mut b1 = [0u8, 1u8].map(|p| {
                    let mut bot = cid.create(p, p, BotDifficulty::Hard);
                    if !cid.plans().is_empty() {
                        bot.follow_plan(plan_idx);
                    }
                    bot
                });
                for _ in 0..1000 {
                    for bot in &mut b1 {
                        let obs = BotObservation::from_world(&w1, bot.player_id(), bot.team_id());
                        bot.hear(&ObservedNoise::all_from_world(&w1, bot.team_id()));
                        let cmds = bot.think_observation(&obs);
                        let _ = bot.take_thought();
                        for cmd in cmds {
                            w1.apply_player_command(cmd);
                        }
                    }
                    w1.step();
                }

                let cp = w1.to_checkpoint_bytes().expect("checkpoint");
                let mut w2 = World::from_checkpoint_bytes(&cp).expect("restore world");
                let b1_json: Vec<Vec<u8>> = b1
                    .iter()
                    .map(|bot| serde_json::to_vec(&bot.snapshot_state().expect("snap")).unwrap())
                    .collect();
                let mut b2: [Box<dyn CompetitorBot>; 2] = [
                    cid.restore_state(serde_json::from_slice(&b1_json[0]).unwrap())
                        .expect("restore bot 0"),
                    cid.restore_state(serde_json::from_slice(&b1_json[1]).unwrap())
                        .expect("restore bot 1"),
                ];

                for step_i in 0..200 {
                    for (bot_a, bot_b) in b1.iter_mut().zip(&mut b2) {
                        let noises1 = ObservedNoise::all_from_world(&w1, bot_a.team_id());
                        let noises2 = ObservedNoise::all_from_world(&w2, bot_b.team_id());
                        bot_a.hear(&noises1);
                        bot_b.hear(&noises2);
                        let obs1 = BotObservation::from_world(&w1, bot_a.player_id(), bot_a.team_id());
                        let obs2 = BotObservation::from_world(&w2, bot_b.player_id(), bot_b.team_id());
                        let c1 = bot_a.think_observation(&obs1);
                        let c2 = bot_b.think_observation(&obs2);
                        assert_eq!(c1, c2, "{cid:?} plan={plan_idx} tick={} step={step_i} cmds", w1.tick);
                        assert_eq!(
                            bot_a.take_thought(),
                            bot_b.take_thought(),
                            "{cid:?} plan={plan_idx} tick={} thoughts",
                            w1.tick
                        );
                        for cmd in c1 {
                            w1.apply_player_command(cmd);
                        }
                        for cmd in c2 {
                            w2.apply_player_command(cmd);
                        }
                    }
                    w1.step();
                    w2.step();
                    assert_eq!(
                        w1.fx_digest(),
                        w2.fx_digest(),
                        "{cid:?} plan={plan_idx} tick={} fx",
                        w1.tick
                    );
                }
                assert_eq!(
                    gameplay_digest(&w1),
                    gameplay_digest(&w2),
                    "{cid:?} plan={plan_idx} state_digest"
                );
            }
        }

        // 2. Test BotManager::to_state() -> JSON -> from_state() across all BotProfile::ALL.
        for &profile in BotProfile::ALL {
            let mut cfg = MatchConfig::skirmish_1v1(202);
            cfg.passive_income_per_sec = 25.0;
            let mut w1 = World::new_match(cfg);
            let mut m1 = BotManager::for_world_players_with_profiles(
                &[(0, 0, true, profile), (1, 1, true, profile)],
                BotDifficulty::Hard,
                true,
            );
            for _ in 0..800 {
                m1.step_world(&mut w1);
                w1.step();
                // Intentionally leave some thoughts untaken near checkpoint to test SavedBotThought!
                if w1.tick < 760 {
                    let _ = m1.take_thoughts();
                }
            }
            let cp = w1.to_checkpoint_bytes().expect("checkpoint");
            let state_json = serde_json::to_vec(&m1.to_state().expect("bot mgr state")).unwrap();
            let mut w2 = World::from_checkpoint_bytes(&cp).expect("restore world");
            let mut m2 = BotManager::from_state(serde_json::from_slice(&state_json).unwrap())
                .expect("restore bot mgr");
            assert_eq!(m1.take_thoughts(), m2.take_thoughts(), "{profile:?} pending thoughts");
            for _ in 0..160 {
                m1.step_world(&mut w1);
                m2.step_world(&mut w2);
                w1.step();
                w2.step();
                assert_eq!(w1.fx_digest(), w2.fx_digest(), "{profile:?} fx tick={}", w1.tick);
                assert_eq!(
                    m1.take_thoughts(),
                    m2.take_thoughts(),
                    "{profile:?} thoughts tick={}",
                    w1.tick
                );
            }
            assert_eq!(gameplay_digest(&w1), gameplay_digest(&w2), "{profile:?} state_digest");
        }
    }

    #[test]
    fn all_competitors_all_plans_2v2_and_late_game_restore() {
        fn gameplay_digest(w: &World) -> Vec<(&'static str, u64)> {
            w.state_digest()
                .into_iter()
                .filter(|(k, _)| *k != "telemetry")
                .collect()
        }

        // 1. ApmLimiter mid-burst save/restore preserves exact sliding-window budget.
        let mut apm = ApmLimiter::default();
        for _ in 0..MAX_BURST_PER_SEC {
            assert!(apm.try_consume(100));
        }
        assert!(!apm.try_consume(100));
        let apm_json = serde_json::to_vec(&apm).unwrap();
        let mut apm2: ApmLimiter = serde_json::from_slice(&apm_json).unwrap();
        assert_eq!(apm.available_budget(110), 0);
        assert_eq!(apm2.available_budget(110), 0);
        assert_eq!(apm.available_budget(120), apm2.available_budget(120));
        assert_eq!(apm.total_dropped, apm2.total_dropped);
        assert_eq!(apm.peak_burst_count, apm2.peak_burst_count);

        // 2. Remaining plans (plan_idx >= 2) for every enabled CompetitorId (incl. all 3 carbon_med Generals).
        for &cid in CompetitorId::ENABLED {
            for plan_idx in 2..cid.plans().len() {
                let mut cfg = MatchConfig::skirmish_1v1(404 + plan_idx as u64);
                cfg.passive_income_per_sec = 32.0;
                let mut w1 = World::new_match(cfg);
                let mut b1 = [0u8, 1u8].map(|p| {
                    let mut bot = cid.create(p, p, BotDifficulty::Hard);
                    bot.follow_plan(plan_idx);
                    bot
                });
                for _ in 0..700 {
                    for bot in &mut b1 {
                        let obs = BotObservation::from_world(&w1, bot.player_id(), bot.team_id());
                        bot.hear(&ObservedNoise::all_from_world(&w1, bot.team_id()));
                        let cmds = bot.think_observation(&obs);
                        let _ = bot.take_thought();
                        for cmd in cmds {
                            w1.apply_player_command(cmd);
                        }
                    }
                    w1.step();
                }
                let cp = w1.to_checkpoint_bytes().expect("cp");
                let snaps: Vec<serde_json::Value> = b1
                    .iter()
                    .map(|bot| {
                        let val = bot.snapshot_state().expect("snap");
                        if cid == CompetitorId::CarbonMed {
                            let entries = val["roster"]["entries"].as_array().expect("roster entries");
                            assert!(!entries.is_empty(), "carbon_med plan {plan_idx} should have active lieutenants");
                        }
                        serde_json::from_slice(&serde_json::to_vec(&val).unwrap()).unwrap()
                    })
                    .collect();
                let mut w2 = World::from_checkpoint_bytes(&cp).expect("restore world");
                let mut b2 = [
                    cid.restore_state(snaps[0].clone()).expect("restore 0"),
                    cid.restore_state(snaps[1].clone()).expect("restore 1"),
                ];
                for _ in 0..160 {
                    for (ba, bb) in b1.iter_mut().zip(&mut b2) {
                        ba.hear(&ObservedNoise::all_from_world(&w1, ba.team_id()));
                        bb.hear(&ObservedNoise::all_from_world(&w2, bb.team_id()));
                        let oa = BotObservation::from_world(&w1, ba.player_id(), ba.team_id());
                        let ob = BotObservation::from_world(&w2, bb.player_id(), bb.team_id());
                        let ca = ba.think_observation(&oa);
                        let cb = bb.think_observation(&ob);
                        assert_eq!(ca, cb, "{cid:?} plan={plan_idx} tick={} cmds", w1.tick);
                        assert_eq!(ba.take_thought(), bb.take_thought(), "{cid:?} plan={plan_idx} thought");
                        for c in ca { w1.apply_player_command(c); }
                        for c in cb { w2.apply_player_command(c); }
                    }
                    w1.step();
                    w2.step();
                    assert_eq!(w1.fx_digest(), w2.fx_digest(), "{cid:?} plan={plan_idx} fx");
                }
                assert_eq!(gameplay_digest(&w1), gameplay_digest(&w2), "{cid:?} plan={plan_idx} digest");
            }
        }

        // 3. Heterogeneous 2v2 late-game (~3000 ticks) across all 4 BotDifficulty tiers.
        let diffs = [
            BotDifficulty::Easy,
            BotDifficulty::Normal,
            BotDifficulty::Hard,
            BotDifficulty::Brutal,
        ];
        let teams_setups = [
            (
                diffs[0],
                [
                    (0, 0, true, BotProfile::CarbonMed),
                    (1, 1, true, BotProfile::NeonHigh),
                    (2, 0, true, BotProfile::OpusMed),
                    (3, 1, true, BotProfile::SonnetHigh),
                ],
                1200u32,
            ),
            (
                diffs[1],
                [
                    (0, 0, true, BotProfile::HeliumHigh),
                    (1, 1, true, BotProfile::CarbonMed),
                    (2, 0, true, BotProfile::OpusMed),
                    (3, 1, true, BotProfile::NeonHigh),
                ],
                1200u32,
            ),
            (
                diffs[2],
                [
                    (0, 0, true, BotProfile::CarbonMed),
                    (1, 1, true, BotProfile::OpusMed),
                    (2, 0, true, BotProfile::NeonHigh),
                    (3, 1, true, BotProfile::SonnetHigh),
                ],
                3000u32,
            ),
            (
                diffs[3],
                [
                    (0, 0, true, BotProfile::SonnetHigh),
                    (1, 1, true, BotProfile::HeliumHigh),
                    (2, 0, true, BotProfile::CarbonMed),
                    (3, 1, true, BotProfile::OpusMed),
                ],
                1200u32,
            ),
        ];
        for (idx, (diff, slots, ticks)) in teams_setups.into_iter().enumerate() {
            let mut cfg = MatchConfig::symmetric(500 + idx as u64, 4, 2);
            cfg.passive_income_per_sec = 35.0;
            let mut w1 = World::new_match(cfg);
            let mut m1 = BotManager::for_world_players_with_profiles(&slots, diff, true);
            for _ in 0..ticks {
                m1.step_world(&mut w1);
                w1.step();
                if w1.tick + 40 < ticks {
                    let _ = m1.take_thoughts();
                }
            }
            let cp = w1.to_checkpoint_bytes().expect("cp");
            let state_json = serde_json::to_vec(&m1.to_state().expect("to_state")).unwrap();
            let mut w2 = World::from_checkpoint_bytes(&cp).expect("restore world");
            let mut m2 = BotManager::from_state(serde_json::from_slice(&state_json).unwrap())
                .expect("from_state");
            assert_eq!(m1.take_thoughts(), m2.take_thoughts(), "{diff:?} pending thoughts");
            for _ in 0..200 {
                m1.step_world(&mut w1);
                m2.step_world(&mut w2);
                w1.step();
                w2.step();
                assert_eq!(w1.fx_digest(), w2.fx_digest(), "{diff:?} fx tick={}", w1.tick);
                assert_eq!(m1.take_thoughts(), m2.take_thoughts(), "{diff:?} thoughts tick={}", w1.tick);
            }
            assert_eq!(gameplay_digest(&w1), gameplay_digest(&w2), "{diff:?} digest");
        }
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

    #[cfg(feature = "exploiters")]
    #[test]
    fn exploiter_bots_obey_fow_apm_and_reproducibility() {
        let bots: [(&str, fn(u8, u8, BotDifficulty) -> Box<dyn CompetitorBot>, fn(u8, u8, BotDifficulty, &[f32]) -> Box<dyn CompetitorBot>, usize); 6] = [
            (
                "exp_flanker",
                |p, t, d| Box::new(crate::exploiters::flanker::Competitor::new(p, t, d)),
                |p, t, d, g| Box::new(crate::exploiters::flanker::Competitor::from_genome(p, t, d, g)),
                crate::exploiters::flanker::Competitor::genes().len(),
            ),
            (
                "exp_ambush",
                |p, t, d| Box::new(crate::exploiters::ambush::Competitor::new(p, t, d)),
                |p, t, d, g| Box::new(crate::exploiters::ambush::Competitor::from_genome(p, t, d, g)),
                crate::exploiters::ambush::Competitor::genes().len(),
            ),
            (
                "exp_rush",
                |p, t, d| Box::new(crate::exploiters::rush::Competitor::new(p, t, d)),
                |p, t, d, g| Box::new(crate::exploiters::rush::Competitor::from_genome(p, t, d, g)),
                crate::exploiters::rush::Competitor::genes().len(),
            ),
            (
                "exp_urban",
                |p, t, d| Box::new(crate::exploiters::urban::Competitor::new(p, t, d)),
                |p, t, d, g| Box::new(crate::exploiters::urban::Competitor::from_genome(p, t, d, g)),
                crate::exploiters::urban::Competitor::genes().len(),
            ),
            (
                "exp_greed",
                |p, t, d| Box::new(crate::exploiters::greed::Competitor::new(p, t, d)),
                |p, t, d, g| Box::new(crate::exploiters::greed::Competitor::from_genome(p, t, d, g)),
                crate::exploiters::greed::Competitor::genes().len(),
            ),
            (
                "exp_gunship",
                |p, t, d| Box::new(crate::exploiters::gunship::Competitor::new(p, t, d)),
                |p, t, d, g| Box::new(crate::exploiters::gunship::Competitor::from_genome(p, t, d, g)),
                crate::exploiters::gunship::Competitor::genes().len(),
            ),
        ];
        for (name, ctor, from_g, n_genes) in bots {
            assert!(n_genes <= 12, "{name} declares {n_genes} genes (max 12)");
            // Smoke-test extreme genomes (all 0.0 and all 1.0)
            for val in [0.0_f32, 1.0_f32] {
                let g = vec![val; n_genes];
                let mut b0 = from_g(0, 0, BotDifficulty::Hard, &g);
                let mut cfg = MatchConfig::skirmish_1v1(101);
                cfg.passive_income_per_sec = 20.0;
                let mut w = World::new_match(cfg);
                for _ in 0..20 {
                    let obs = BotObservation::from_world(&w, 0, 0);
                    for cmd in b0.think_observation(&obs) {
                        w.apply_player_command(cmd);
                    }
                    w.step();
                }
            }
            let mut cfg = MatchConfig::skirmish_1v1(101);
            cfg.passive_income_per_sec = 20.0;
            let mut world = World::new_match(cfg);
            let mut a = [ctor(0, 0, BotDifficulty::Hard), ctor(1, 1, BotDifficulty::Hard)];
            let mut b = [ctor(0, 0, BotDifficulty::Hard), ctor(1, 1, BotDifficulty::Hard)];
            let mut apm = [ApmLimiter::default(), ApmLimiter::default()];
            while world.tick < 6000 && world.winner_team().is_none() {
                for i in 0..2 {
                    let obs = BotObservation::from_world(&world, i as u8, i as u8);
                    let noises = ObservedNoise::all_from_world(&world, i as u8);
                    a[i].hear(&noises);
                    b[i].hear(&noises);
                    let cmds_a = a[i].think_observation(&obs);
                    let cmds_b = b[i].think_observation(&obs);
                    assert_eq!(cmds_a, cmds_b, "{name} non-deterministic at tick {}", world.tick);
                    for cmd in cmds_a {
                        assert!(apm[i].try_consume(world.tick), "{name} exceeded 80 APM at tick {}", world.tick);
                        world.apply_player_command(cmd);
                    }
                }
                world.step();
            }
        }
    }
}
