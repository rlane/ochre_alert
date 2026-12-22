//! Competitor AI owned exclusively by **Claude Sonnet 5.5 High** (`sonnet-high`).
//!
//! Layout:
//! - `orders`  : priority command queue; unit/production state is committed only when APM admits.
//! - `intel`   : FoW-only memory of enemy units and production sites.
//! - `economy` : construction, production budget, and Engineer jobs (repair, Derricks, scrap).
//! - `scout`   : frontier sweep over unexplored map cells.
//! - `army`    : gather / strike / retreat controller plus Tank and Infantry micro.
//!
//! Fair-play rules:
//! - Only edit files inside `crates/rts-ai/src/competitors/sonnet_high/`.
//! - Strictly FoW-only (`BotObservation` + static terrain; NEVER `terrain.building_occ`/`fow`).
//! - Hard 100 APM ceiling (`<= 100` commands per 60s rolling window, `<= 6` per 1s burst).

mod army;
mod economy;
mod intel;
mod orders;
mod scout;

use rts_sim::PlayerCommand;

use crate::apm::ApmLimiter;
use crate::competitors::CompetitorBot;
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
            economy: economy::Economy::default(),
            scouts: scout::Scouts::default(),
            army: army::Army::default(),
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
