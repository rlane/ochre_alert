//! Unit training budget for Factories and Barracks.

use rts_sim::types::{BuildingKind, UnitKind};
use rts_sim::vars::DefaultStats;

use crate::observe::BotObservation;

use super::economy::{base_pressure, rush_screen, units, Economy};
use super::engineers::derrick_targets;
use super::intel::Intel;
use super::orders::Orders;

impl Economy {
    pub(super) fn production(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        reserve: f32,
    ) {
        let mut remaining_supply = obs.remaining_supply();
        if remaining_supply == 0 {
            return;
        }
        let mut credits = obs.economy.credits;
        let has_factory = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
        let engineers = units(obs, UnitKind::Engineer) + orders.training_count(UnitKind::Engineer);
        let own_infantry = units(obs, UnitKind::Infantry) + orders.training_count(UnitKind::Infantry);
        // In team games the teammate's Infantry is part of the same screen.
        let ally_infantry = obs
            .ally_units
            .iter()
            .filter(|u| u.kind == UnitKind::Infantry)
            .count();
        let infantry = own_infantry + ally_infantry;
        // Two allied bots face two enemies: scale the screens by less than 2x.
        let team_scale = if !obs.ally_units.is_empty() { self.params.team_screen_scale } else { 1.0 };
        let (pressure, defence) = base_pressure(obs);
        let banked = !has_factory && reserve > 0.0 && credits >= 2150.0 && pressure == 0.0;
        let tanks = units(obs, UnitKind::Tank) + orders.training_count(UnitKind::Tank);
        // Tanks #1 and #2 outrank extra Engineers and screen.
        let armor_first = has_factory && tanks < 2 && pressure <= defence;

        let targets = derrick_targets(obs, intel).len();
        let want_engineers = if intel.hot {
            2
        } else if armor_first {
            if targets > 0 { 3 } else { 2 }
        } else if targets > 0 && infantry >= 2 {
            2 + targets.min(2)
        } else if has_factory && credits > 700.0 {
            3
        } else {
            2
        };
        let screen = if intel.rush {
            rush_screen(intel)
        } else if armor_first {
            3
        } else if has_factory {
            self.params.screen_infantry
        } else {
            // Match what we have seen coming.
            (intel.enemy_strength().ceil() as usize + 1).clamp(3, 8)
        };

        // Factories first: a Tank is the best use of credits once a screen exists.
        let mut tank_fund = 0.0;
        for b in obs
            .my_buildings
            .iter()
            .filter(|b| b.kind == BuildingKind::Factory && b.is_complete())
        {
            if b.queue_len >= 2 {
                continue;
            }
            let cost = f32::from(UnitKind::Tank.credit_cost());
            // Saving for a second Factory must not idle the one we have.
            let spare = if b.queue_len == 0 {
                credits
            } else {
                credits - reserve
            };
            if spare >= cost
                && remaining_supply >= UnitKind::Tank.supply_cost() as usize
                && (infantry >= 3 || pressure == 0.0)
            {
                orders.train(obs, b.id, UnitKind::Tank);
                credits -= cost;
                remaining_supply -= UnitKind::Tank.supply_cost() as usize;
            } else if b.queue_len == 0 {
                tank_fund = cost;
            }
        }

        for b in obs
            .my_buildings
            .iter()
            .filter(|b| b.kind == BuildingKind::Barracks && b.is_complete())
        {
            // Early insurance against a mass-Infantry opener; a confirmed rush gets all spare cash.
            let hedge = !has_factory
                && ((obs.tick < 3200 && (infantry as f32) < team_scale * (self.params.hedge_infantry
                        + if intel.enemy_infantry() >= 4 * if obs.ally_units.is_empty() { 1 } else { 2 } { 3 } else { 0 }) as f32)
                    || (intel.rush && obs.tick < 4400 && (infantry as f32) < team_scale * 16.0 && credits >= 400.0));
            let depth = if intel.rush && hedge { 3 } else if intel.hot || hedge { 2 } else { 1 };
            if banked || b.queue_len >= depth {
                continue;
            }
            let eng_cost = f32::from(UnitKind::Engineer.credit_cost());
            if engineers < want_engineers && (engineers == 0 || infantry >= 1 || engineers < 2) {
                let held = if armor_first && engineers >= 2 {
                    reserve + 400.0
                } else {
                    reserve
                };
                if credits >= eng_cost
                    && remaining_supply >= UnitKind::Engineer.supply_cost() as usize
                    && (engineers < 2 || credits - held >= eng_cost)
                {
                    orders.train(obs, b.id, UnitKind::Engineer);
                    credits -= eng_cost;
                    remaining_supply -= UnitKind::Engineer.supply_cost() as usize;
                }
                continue;
            }
            let cost = f32::from(UnitKind::Infantry.credit_cost());
            let free = credits - reserve;
            let core = (infantry as f32) < team_scale * screen as f32 && (free >= cost || (pressure > 0.0 && credits >= cost));
            // A base being overrun has no use for savings.
            let dying = pressure > defence + 1.0 && credits >= cost;
            let tank_saving = if has_factory { 400.0 } else { 0.0 };
            let surplus = own_infantry < self.params.infantry_cap && infantry < self.params.infantry_cap.max(30) && free - tank_fund.max(tank_saving) >= cost + 200.0;
            let bare = own_infantry < 3 && credits >= cost;
            if (core || surplus || dying || bare || (hedge && credits >= cost))
                && remaining_supply >= UnitKind::Infantry.supply_cost() as usize
            {
                orders.train(obs, b.id, UnitKind::Infantry);
                credits -= cost;
                remaining_supply -= UnitKind::Infantry.supply_cost() as usize;
            }
        }
    }
}
