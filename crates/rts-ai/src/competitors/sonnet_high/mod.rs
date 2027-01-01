//! Competitor AI owned exclusively by **Claude Sonnet 5.5 High** (`sonnet-high`).
//!
//! Layout:
//! - `orders`  : priority command queue; unit/production state is committed only when APM admits.
//! - `intel`   : FoW-only memory of enemy units and production sites.
//! - `storm`   : building plan and training of all plans; with `economy`, `siting`, `engineers`.
//! - `scout`   : frontier sweep over unexplored map cells.
//! - `genes`   : tunable constants; `genome.json` holds their evolved values.
//! - `army`    : gather / strike / retreat controller; with `micro` and `support`.
//! - `trench`  : the dug-in rifle line of `line`; `advance`: its charge.
//! - `guards`  : team games: dug-in pairs at our Derricks.
//! - `thoughts`: what the bot says about its decisions; reads state only.
//! - `plans`   : the three game plans; `line` uses `army` and `trench`, `storm` and `thicket`
//!   use `assault`.
//!
//! Fair-play rules:
//! - Only edit files inside `crates/rts-ai/src/competitors/sonnet_high/`.
//! - Strictly FoW-only (`BotObservation` + static terrain; NEVER `terrain.building_occ`/`fow`).
//! - Hard 80 APM ceiling (`<= 80` commands per 60s rolling window, `<= 6` per 1s burst).

mod advance;
mod army;
mod assault;
mod economy;
mod engineers;
mod genes;
mod guards;
mod intel;
mod micro;
mod orders;
mod plans;
mod scout;
mod siting;
mod storm;
mod support;
mod thoughts;
mod trench;

use rts_sim::PlayerCommand;

use crate::apm::ApmLimiter;
use crate::competitors::{shipped_genome, CompetitorBot, EvolvableBot};
use crate::gene::Gene;
use crate::observe::BotObservation;
use crate::plan::Plan;
use crate::thoughts::Thought;
use crate::BotDifficulty;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Competitor {
    player_id: u8,
    team_id: u8,
    interval: u32,
    next_tick: u32,
    /// Whether the 1v1 or team tuning has been chosen (needs the first observation).
    mode_set: bool,
    plan: plans::Playbook,
    intel: intel::Intel,
    orders: orders::Orders,
    economy: economy::Economy,
    scouts: scout::Scouts,
    army: army::Army,
    mind: thoughts::Mind,
    apm: ApmLimiter,
}

impl Competitor {
    pub fn new(player_id: u8, team_id: u8, difficulty: BotDifficulty) -> Self {
        Self::from_genome(player_id, team_id, difficulty, &shipped_genome::<Self>())
    }

    pub fn attach_script(&mut self) {
        self.mind.attach_script();
    }
}

impl EvolvableBot for Competitor {
    fn genes() -> &'static [Gene] {
        genes::GENES
    }

    fn genome_epoch() -> u32 {
        1
    }

    fn genome_json() -> &'static str {
        include_str!("genome.json")
    }

    fn from_genome(player_id: u8, team_id: u8, difficulty: BotDifficulty, genome: &[f32]) -> Self {
        let params = genes::Params::decode(genome);
        let interval = match difficulty {
            BotDifficulty::Easy => 30,
            BotDifficulty::Normal => 14,
            BotDifficulty::Hard | BotDifficulty::Brutal => 6,
        };
        Self {
            player_id,
            team_id,
            interval,
            next_tick: u32::from(player_id % 3),
            mode_set: false,
            plan: plans::Playbook::default(),
            intel: intel::Intel::default(),
            orders: orders::Orders::default(),
            economy: economy::Economy::new(),
            scouts: scout::Scouts::default(),
            army: army::Army::new(params),
            mind: thoughts::Mind::new(player_id),
            apm: ApmLimiter::default(),
        }
    }
}

impl CompetitorBot for Competitor {
    fn id(&self) -> &'static str {
        "sonnet_high"
    }

    fn display_name(&self) -> &'static str {
        "Claude Sonnet 5.5 High"
    }

    fn snapshot_state(&self) -> Result<serde_json::Value, String> {
        serde_json::to_value(self).map_err(|e| format!("failed to serialize sonnet_high: {e}"))
    }

    fn player_id(&self) -> u8 {
        self.player_id
    }

    fn team_id(&self) -> u8 {
        self.team_id
    }

    fn plans(&self) -> &'static [Plan] {
        plans::PLANS
    }

    fn follow_plan(&mut self, plan: usize) {
        self.plan = plans::Playbook::from_index(plan);
        self.mind.follow(self.plan);
    }

    fn think_observation(&mut self, obs: &BotObservation<'_>) -> Vec<PlayerCommand> {
        if obs.tick < self.next_tick {
            return Vec::new();
        }
        self.next_tick = obs.tick + self.interval;

        if !self.mode_set {
            self.mode_set = true;
            if obs.ally_units.is_empty() && obs.ally_buildings.is_empty() {
                self.army.params = self.army.params.solo();
                self.army.solo = true;
            }
        }

        self.intel.update(obs);
        self.orders.sync(obs);
        self.scouts.run(obs, &self.intel, &mut self.orders);
        let (intel, orders) = (&self.intel, &mut self.orders);
        match self.plan {
            plans::Playbook::Line => {
                self.economy.run_attack(obs, intel, orders, self.plan);
                self.army.run(obs, intel, &self.scouts, orders);
            }
            plans::Playbook::Storm => {
                self.economy.run_attack(obs, intel, orders, self.plan);
                self.army.run_storm(obs, intel, &self.scouts, orders);
            }
            plans::Playbook::Thicket => {
                self.economy.run_attack(obs, intel, orders, self.plan);
                self.army.run_thicket(obs, intel, &self.scouts, orders);
            }
        }
        let issued = self.orders.flush(&mut self.apm, obs.tick);
        self.mind.reflect(obs, &self.intel, &self.army, &issued);
        issued
    }

    fn take_thought(&mut self) -> Option<Thought> {
        self.mind.take()
    }
}
