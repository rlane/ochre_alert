//! Frozen Hall-of-Fame anchor `hof:prev1` (`hof_r10_sonnet`): Round 10 #1 `sonnet_high` @ `b9ed198`.
//!
//! Most recent winner: arena Elo is anchored on it at `1900.0`.
//! The snapshot includes the genome evolved after Round 10 (`genes.rs`, `genome.json`) and the
//! build-site fix `6352749`. It is frozen, so `rts-arena evolve` never tunes it. Do not edit.
//! Gated behind the `hof_anchors` Cargo feature so routine worker builds stay fast.
//!
//! Layout:
//! - `orders`  : priority command queue; unit/production state is committed only when APM admits.
//! - `intel`   : FoW-only memory of enemy units and production sites.
//! - `economy` : construction, production budget, and Engineer jobs (repair, Derricks, scrap).
//! - `scout`   : frontier sweep over unexplored map cells.
//! - `genes`   : tunable constants; `genome.json` holds their evolved values.
//! - `army`    : gather / strike / retreat controller plus Tank and Infantry micro.

mod army;
mod economy;
mod genes;
mod intel;
mod orders;
mod scout;

use rts_sim::PlayerCommand;

use crate::apm::ApmLimiter;
use crate::competitors::{shipped_genome, CompetitorBot, EvolvableBot};
use crate::gene::Gene;
use crate::observe::BotObservation;
use crate::BotDifficulty;

pub struct Competitor {
    player_id: u8,
    team_id: u8,
    interval: u32,
    next_tick: u32,
    intel: intel::Intel,
    orders: orders::Orders,
    economy: economy::Economy,
    scouts: scout::Scouts,
    army: army::Army,
    apm: ApmLimiter,
}

impl Competitor {
    pub fn new(player_id: u8, team_id: u8, difficulty: BotDifficulty) -> Self {
        Self::from_genome(player_id, team_id, difficulty, &shipped_genome::<Self>())
    }
}

impl EvolvableBot for Competitor {
    fn genes() -> &'static [Gene] {
        genes::GENES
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
            intel: intel::Intel::default(),
            orders: orders::Orders::default(),
            economy: economy::Economy::new(params),
            scouts: scout::Scouts::default(),
            army: army::Army::new(params),
            apm: ApmLimiter::default(),
        }
    }
}

impl CompetitorBot for Competitor {
    fn id(&self) -> &'static str {
        "hof_r10_sonnet"
    }

    fn display_name(&self) -> &'static str {
        "HoF Prev1 (R10 #1 sonnet_high)"
    }

    fn player_id(&self) -> u8 {
        self.player_id
    }

    fn team_id(&self) -> u8 {
        self.team_id
    }

    fn think_observation(&mut self, obs: &BotObservation<'_>) -> Vec<PlayerCommand> {
        if obs.tick < self.next_tick {
            return Vec::new();
        }
        self.next_tick = obs.tick + self.interval;

        self.intel.update(obs);
        self.orders.sync(obs);
        self.scouts.run(obs, &self.intel, &mut self.orders);
        self.economy.run(obs, &self.intel, &mut self.orders);
        self.army
            .run(obs, &self.intel, &self.scouts, &mut self.orders);
        self.orders.flush(&mut self.apm, obs.tick)
    }
}
