//! Buildings and training of all three plans, and the army of `storm`. All train rifles first.
//! `storm` sends the mob forward and follows it with Tanks; `thicket` adds Barracks and leaves the
//! Factory for late; `line` puts the rifles in trenches and everything else into Tanks.

use rts_sim::types::{BuildingKind, UnitKind};
use rts_sim::vars::DefaultStats;

use crate::observe::{BotObservation, ObservedUnit};

use super::army::Army;
use super::economy::{base_pressure, count, units, Economy};
use super::engineers::derrick_targets;
use super::intel::Intel;
use super::orders::Orders;
use super::plans::Playbook;
use super::scout::Scouts;

/// Rifles trained before the first Factory is planned.
const OPENING_MOB: usize = 16;
/// Tick from which the Factory is planned whatever the mob's size.
const FACTORY_BY: u32 = 2600;
/// `line`: rifles that hold the trenches before the Factory is planned, and the latest tick for it.
const BASTION: usize = 7;
/// ...and in a team game, where the Factory that early did not pay.
const TEAM_BASTION: usize = 13;
const BASTION_BY: u32 = 2600;
/// `line`: rifles wanted in the trenches, and how many of them come before any savings.
const GARRISON: usize = 18;
const GARRISON_FIRST: usize = 9;
/// ...and once a Factory stands: shelled rifles replaced without end starve the Tanks.
const GARRISON_ARMORED: usize = 6;
/// `line` under gunships: rifles (Bazookas against them) and the Barracks that train them.
const FLAK_FOOT: usize = 44;
const FLAK_BARRACKS: usize = 3;
const OPENING_GARRISON: usize = 24;
/// The next building.
fn wanted(obs: &BotObservation<'_>, mob: usize, plan: Playbook, gunships: bool) -> Option<BuildingKind> {
    let thicket = plan == Playbook::Thicket;
    let barracks = count(obs, BuildingKind::Barracks);
    if barracks == 0 {
        return Some(BuildingKind::Barracks);
    }
    if !obs.my_buildings.iter().any(|b| b.is_complete()) {
        return None;
    }
    // A foundation gets finished before the next is planned.
    if let Some(f) = obs.my_buildings.iter().find(|b| !b.is_complete()) {
        return Some(f.kind);
    }
    let factories = count(obs, BuildingKind::Factory);
    let credits = obs.economy.credits;
    if thicket {
        return if barracks < 2 || (barracks == 2 && credits >= 1500.0) {
            Some(BuildingKind::Barracks)
        } else {
            (factories == 0 && credits >= 2600.0).then_some(BuildingKind::Factory)
        };
    }
    if plan == Playbook::Line {
        // One Barracks fills the trenches, then the money turns to armor at once.
        if factories == 0 {
            let solo = obs.ally_units.is_empty() && obs.ally_buildings.is_empty();
            let bastion = if solo { BASTION } else { TEAM_BASTION };
            return (mob >= bastion || obs.tick >= BASTION_BY).then_some(BuildingKind::Factory);
        }
        if gunships && barracks < FLAK_BARRACKS && credits >= 900.0 {
            return Some(BuildingKind::Barracks);
        }
        if barracks < 2 && credits >= 1500.0 {
            return Some(BuildingKind::Barracks);
        }
        let second = factories == 1 && credits >= 1800.0 && units(obs, UnitKind::Tank) >= 3;
        return second.then_some(BuildingKind::Factory);
    }
    if factories == 0 {
        (mob >= OPENING_MOB || obs.tick >= FACTORY_BY).then_some(BuildingKind::Factory)
    } else if factories == 1 && credits >= 1300.0 && units(obs, UnitKind::Tank) >= 2 {
        Some(BuildingKind::Factory)
    } else if barracks == 1 && credits >= 1500.0 {
        Some(BuildingKind::Barracks)
    } else if factories == 2 && credits >= 2800.0 {
        Some(BuildingKind::Factory)
    } else {
        None
    }
}

impl Economy {
    /// Tanks first, then Engineers and a lot of rifles.
    fn attack_spend(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        wanted: Option<BuildingKind>,
        plan: Playbook,
    ) {
        let thicket = plan == Playbook::Thicket;
        let line = plan == Playbook::Line;
        let (pressure, defence) = base_pressure(obs);
        let overrun = pressure > defence + 1.0;
        let infantry = units(obs, UnitKind::Infantry) + orders.training_count(UnitKind::Infantry);
        let engineers = units(obs, UnitKind::Engineer) + orders.training_count(UnitKind::Engineer);
        let started = obs.my_buildings.iter().any(|b| !b.is_complete());
        let mut reserve = match wanted {
            Some(kind) if !started => f32::from(kind.credit_cost()),
            _ => 0.0,
        };
        let mut credits = obs.economy.credits;
        let mut supply = obs.remaining_supply();
        let mut train = |orders: &mut Orders, credits: &mut f32, id: u32, kind: UnitKind| {
            if supply >= kind.supply_cost() as usize {
                orders.train(obs, id, kind);
                *credits -= f32::from(kind.credit_cost());
                supply -= kind.supply_cost() as usize;
            }
        };
        let done = |kind: BuildingKind| {
            obs.my_buildings.iter().filter(move |b| b.kind == kind && b.is_complete())
        };
        let tank = f32::from(UnitKind::Tank.credit_cost());
        // A Factory takes 400 as soon as it has it, so a lost Barracks would never be paid for:
        // its price is held back, and so is a further Barracks of `line` once it has Tanks.
        let barracks = count(obs, BuildingKind::Barracks);
        let short = barracks == 0
            || (line && wanted == Some(BuildingKind::Barracks) && !started && units(obs, UnitKind::Tank) >= 2);
        let hold = short && engineers > 0 && !overrun;
        for b in done(BuildingKind::Factory) {
            // Otherwise an idle Factory may dip into the savings.
            let spare = if b.queue_len == 0 && !hold { credits } else { credits - reserve };
            if b.queue_len < 2 && spare >= tank {
                train(orders, &mut credits, b.id, UnitKind::Tank);
            }
        }
        // Rifles train fast enough to eat every credit: the next Tank is put aside first.
        // `line` lives on its Tanks and always saves for one more.
        if done(BuildingKind::Factory).any(|b| b.queue_len == 0 || (line && intel.air == 0 && b.queue_len < 2)) {
            reserve += tank;
        }
        // Gunships hunt Engineers: replacing them one after another only feeds the fleet.
        let spare_hands = if line && intel.air > 0 { 0 } else { 2 };
        let want_engineers = 2 + derrick_targets(obs, intel).len().min(spare_hands);
        // Cash that piles up goes into rifles.
        let flood = if obs.economy.credits > 900.0 { 16.0 } else { 0.0 };
        let team = if obs.ally_units.is_empty() { 1.0 } else { 0.8 };
        let base = match (thicket, obs.ally_units.is_empty()) {
            (true, _) => 60.0,
            (false, true) => 18.0,
            (false, false) => 24.0,
        };
        // `line`: deeper trenches until the Factory is planned, then a garrison; never a flood.
        let armored = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory);
        let dug = if armored || wanted == Some(BuildingKind::Factory) { GARRISON } else { OPENING_GARRISON };
        let (base, flood) = if line { (dug as f32, 0.0) } else { (base, flood) };
        // Gunships are only stopped by Bazookas in numbers.
        let anti_air = if line { (intel.air * 8).min(32) } else { (intel.air * 4).min(16) };
        let flak = line && intel.gunships;
        let screen = if flak { FLAK_FOOT } else { ((base + flood) * team) as usize + anti_air };
        for b in done(BuildingKind::Barracks) {
            if b.queue_len >= if credits > 600.0 { 2 } else { 1 } {
                continue;
            }
            if engineers < want_engineers && (infantry >= 3 || engineers < 2) {
                if credits >= f32::from(UnitKind::Engineer.credit_cost()) {
                    train(orders, &mut credits, b.id, UnitKind::Engineer);
                }
                continue;
            }
            let cost = f32::from(UnitKind::Infantry.credit_cost());
            let keep = match (thicket, obs.ally_units.is_empty()) {
                _ if flak => FLAK_FOOT / 2,
                _ if line && armored => GARRISON_ARMORED,
                _ if line => GARRISON_FIRST,
                (true, _) => 20,
                (false, true) => 12,
                (false, false) => 6,
            };
            let held = if overrun || infantry < keep { 0.0 } else { reserve };
            if (infantry < screen || overrun) && credits - held >= cost {
                train(orders, &mut credits, b.id, UnitKind::Infantry);
            }
        }
    }

    /// Building, Engineers and training of an attacking plan.
    pub(super) fn run_attack(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        plan: Playbook,
    ) {
        let mob = units(obs, UnitKind::Infantry) + orders.training_count(UnitKind::Infantry);
        let next = wanted(obs, mob, plan, intel.gunships);
        // Engineers only walk to a building that is not yet placed.
        let job = next.filter(|_| obs.my_buildings.iter().all(|b| b.is_complete()));
        self.engineers(obs, intel, orders, job);
        self.attack_spend(obs, intel, orders, next, plan);
    }
}

impl Army {
    /// The army of the storm.
    pub(super) fn run_storm(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        scouts: &Scouts,
        orders: &mut Orders,
    ) {
        self.docking(obs, orders);
        let army: Vec<&ObservedUnit> = obs
            .my_units
            .iter()
            .filter(|u| {
                matches!(u.kind, UnitKind::Infantry | UnitKind::Tank)
                    && !scouts.contains(u.id)
                    && !u.is_docked()
                    && !self.healing.contains(&u.id)
            })
            .collect();
        // Against two armies the rifles dig in under Tank fire rather than walk on into it.
        self.patient = !self.solo;
        self.assault(obs, intel, orders, &army);
    }
}
