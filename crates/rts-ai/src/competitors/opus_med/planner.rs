//! Macro: which building comes next, where it stands, and what production queues.

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};
use rts_sim::vars::DefaultStats;

use super::barrage::war_chest;
use super::derricks::open_derricks;
use super::geom::*;
use super::helicopters::grounded;
use super::memory::TacticalMemory;
use super::openings::{next_building, queue_opening};
use super::plans::Playbook;
use super::targets::pick_exploration_target;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};
use crate::planner::is_valid_build_site;

/// Share of the unit cap (in supply) that Infantry may fill.
const INF_CAP_RATIO: f32 = 0.42;
/// Own Infantry above which spare credits wait for Tanks instead.
const INF_SCREEN: usize = 10;
/// The same in teams, whose outposts alone hold the forward ground.
const TEAM_SCREEN: usize = 14;
/// The same for the siege plan, whose Infantry do the fighting.
const SIEGE_SCREEN: usize = 16;
/// The same for the airstrike plan: once its Factory stands, Tanks come first.
const STRIKE_SCREEN: usize = 8;
/// Most Tanks we build; the money beyond that goes into Infantry.
const TANK_CAP: usize = 32;
/// Tanks a lone player has before it adds a Helipad: the first Tank battle comes before that.
const SOLO_PAD_TANKS: usize = 7;
/// Most Helicopters per player.
const HELI_CAP: usize = 8;
/// Tanks a team's flyer has before it adds a Helipad.
const PAD_TANKS: usize = 3;
/// The same for the airstrike plan, whose Helicopters cover the trenches.
const STRIKE_PAD_TANKS: usize = 2;
/// Tanks per Helicopter from which on the Factory waits until the next one is paid.
const TANKS_PER_HELI: usize = 3;
/// Enemies this close to one of our buildings count as attackers.
const UNDER_ATTACK_R: f32 = 38.0;

/// Whether we fly at all: in teams only one player does, once it has Tanks of its own.
pub fn flies_first(obs: &BotObservation<'_>) -> bool {
    let ally = obs.ally_units.iter().map(|u| u.owner).chain(obs.ally_buildings.iter().map(|b| b.owner)).min();
    ally.is_none_or(|a| obs.player_id < a)
}

/// The next production building we want, if any.
pub fn desired_next_building(
    obs: &BotObservation<'_>, mem: &TacticalMemory, credits: f32, full_tech: bool,
) -> Option<BuildingKind> {
    use BuildingKind::{Barracks, Factory, Helipad};
    let count = |kind| obs.my_buildings.iter().filter(|b| b.kind == kind).count();
    let (barracks, factories) = (count(Barracks), count(Factory));
    if mem.playbook != Playbook::Gunline && factories == 0 {
        return next_building(obs, mem);
    }
    if barracks == 0 {
        return Some(Barracks);
    }
    if !has_complete(obs, Barracks) {
        return None;
    }
    // A second Factory only once credits pile up: income hardly feeds one that never stops.
    let tanks = of_kind(&obs.my_units, UnitKind::Tank).count();
    let pad_tanks = if mem.playbook == Playbook::Airstrike { STRIKE_PAD_TANKS } else if has_team(obs) { PAD_TANKS } else { SOLO_PAD_TANKS };
    let flies = full_tech && flies_first(obs) && factories > 0 && tanks >= pad_tanks;
    if flies && count(Helipad) == 0 {
        return Some(Helipad);
    }
    let expand = full_tech && factories < 2 && tanks >= 4 && credits >= 1600.0;
    if factories == 0 || expand {
        Some(Factory)
    } else if full_tech && barracks < 2 && credits >= 3400.0 {
        Some(Barracks)
    } else {
        None
    }
}

/// Deterministic spiral search for a valid build site around `anchor`. `attempt` turns the
/// starting angle when retrying after a blocked arrival.
pub fn find_build_site(
    obs: &BotObservation<'_>, kind: BuildingKind, anchor: (f32, f32), attempt: u32,
) -> Option<(f32, f32)> {
    // Factories go to the rear, away from the map center.
    let base_angle = if kind == BuildingKind::Factory {
        let away =
            (anchor.1 - obs.map_height as f32 * 0.5).atan2(anchor.0 - obs.map_width as f32 * 0.5);
        away + ((attempt as f32) * 0.75)
    } else {
        ((obs.player_id as f32) * 1.618 + (attempt as f32) * 0.93) % std::f32::consts::TAU
    };
    // A footprint covers its exact size only when an odd one is centred on a half tile and an even
    // one on a whole tile; otherwise it needs an extra row and column of free ground.
    let half = if kind.footprint().0 % 2 == 1 { 0.5 } else { 0.0 };
    for ring in 1..=30 {
        let radius = (ring as f32) * 3.3;
        let samples = (8 + ring * 2).min(32);
        for s in 0..samples {
            let ang = base_angle + (s as f32) * (std::f32::consts::TAU / (samples as f32));
            let cx = (anchor.0 + ang.cos() * radius).floor() + half;
            let cz = (anchor.1 + ang.sin() * radius).floor() + half;
            if is_valid_build_site(obs, kind, cx, cz) {
                return Some((cx, cz));
            }
        }
    }
    None
}

/// Our army, free supply and threat level; the counts include units queued this decision.
struct Census {
    engs: usize,
    infs: usize,
    /// Units waiting in our Barracks (of either kind).
    queued: usize,
    tanks: usize,
    supply_left: usize,
    enemy_helis: usize,
    has_factory: bool,
    small_map: bool,
    under_attack: bool,
    /// Only a serious attack breaks into the tech savings.
    serious_attack: bool,
    /// The remembered enemy army clearly outguns ours.
    behind: bool,
}

/// Credits left in total, and what remains of them after savings.
struct Purse {
    budget: f32,
    avail: f32,
}

impl Census {
    /// Counts our units and weighs raiders and remembered enemies against them.
    fn take(obs: &BotObservation<'_>, mem: &TacticalMemory, supply_left: usize) -> Self {
        let count = |kind| of_kind(&obs.my_units, kind).count();
        let (infs, tanks) = (count(UnitKind::Infantry), count(UnitKind::Tank));
        let army = infs as f32 + tanks as f32 * 4.2;
        let raiders: Vec<&ObservedUnit> = obs
            .enemy_units
            .iter()
            .filter(|e| obs.my_buildings.iter().any(|b| within(e, b, UNDER_ATTACK_R)))
            .collect();
        // A couple of observers near the base is not an attack: weigh raiders against our army.
        let raid_power = power_sum(raiders.iter().copied());
        let under_attack = raid_power > 0.0 && raid_power > army * 0.3;
        Self {
            engs: count(UnitKind::Engineer),
            infs,
            queued: of_barracks(obs).map(|b| b.queue_len).sum(),
            tanks,
            supply_left,
            enemy_helis: mem.enemy_count_est(obs.tick, UnitKind::Helicopter),
            has_factory: has_complete(obs, BuildingKind::Factory),
            small_map: obs.map_width.min(obs.map_height) <= 210,
            under_attack,
            serious_attack: (raiders.len() >= 3 && under_attack)
                || (!raiders.is_empty() && infs < 3)
                || of_kind(&obs.enemy_units, UnitKind::Helicopter).next().is_some(),
            behind: mem.enemy_power_est(obs.tick) > army * 1.4 + 3.0,
        }
    }
}

fn of_barracks<'a>(obs: &'a BotObservation<'_>) -> impl Iterator<Item = &'a ObservedBuilding> {
    obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks)
}

/// Queues units at every completed production building and sets each one's rally point once.
pub fn plan_production(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    credits: f32,
    full_tech: bool,
    out: &mut Vec<PlayerCommand>,
) {
    set_rally_points(obs, mem, out);
    let used = obs.effective_supply_used();
    let unit_cap = obs.economy.unit_cap as usize;
    if used >= unit_cap {
        return;
    }
    if mem.playbook != Playbook::Gunline && !has_complete(obs, BuildingKind::Factory) {
        // Queued Engineers are invisible: leave time for the last one to appear.
        let last = mem.last_eng_queue_tick;
        let eng_due = last == 0 || obs.tick.saturating_sub(last) >= if mem.engs_ordered < 3 { 150 } else { 600 };
        if queue_opening(obs, mem, credits, eng_due, out) {
            mem.last_eng_queue_tick = obs.tick;
            mem.engs_ordered += 1;
        }
        return;
    }
    let mut c = Census::take(obs, mem, unit_cap - used);
    let saving = tech_savings(obs, mem, &c, credits, full_tech);
    let avail = if c.serious_attack { credits } else { (credits - saving).max(0.0) };
    let chest = war_chest(obs, mem, c.tanks);
    let mut purse = Purse { budget: (credits - chest).max(0.0), avail: (avail - chest).max(0.0) };
    // A running Factory would eat the savings for the Helipad: its Tanks wait.
    if saving == BuildingKind::Helipad.credit_cost() as f32 && c.has_factory && !c.serious_attack {
        purse.budget = (purse.budget - saving).max(0.0);
    }
    queue_helicopters(obs, mem, &mut c, &mut purse, out);
    // Until the line in front of the base is manned, the next soldiers are paid before the next Tank.
    let guards = mem.guards_wanted(obs);
    let pay = if c.infs < guards && c.has_factory { purse.budget.min(160.0) } else { 0.0 };
    purse.budget -= pay;
    purse.avail = (purse.avail - pay).max(0.0);
    let reserve = queue_heavy(obs, &mut c, &mut purse, saving, full_tech, out);
    purse.budget += pay;
    purse.avail += pay;

    // Behind a basic screen, Infantry leave the money for an idle heavy line.
    let screen = match c.tanks {
        _ if mem.siege.on_foot(Playbook::Siege) && mem.playbook == Playbook::Airstrike => STRIKE_SCREEN,
        _ if mem.siege.on_foot(mem.playbook) => SIEGE_SCREEN,
        // Whoever flies meets those who fly: its Bazookas have to outnumber their Helicopters.
        _ if c.enemy_helis > 0 && mem.playbook == Playbook::Airstrike => (8 + c.enemy_helis * 2).min(18),
        _ if c.enemy_helis > 0 => (6 + c.enemy_helis).min(11),
        0 => 3,
        1..=2 => 4,
        // The first Tank battle is won by Tanks: the rest of the screen follows the fifth.
        3..=4 if !has_team(obs) => 6,
        _ if !has_team(obs) => 8,
        _ => 5,
    }
    .max(guards);
    if full_tech && c.infs >= screen {
        purse.avail = (purse.avail - reserve).max(0.0);
    }
    let desired_engs = desired_engineers(obs, mem, &c, full_tech);
    let max_inf = max_infantry(obs, mem, &c, credits - chest, full_tech).max(if full_tech { guards } else { 0 });
    queue_barracks(obs, mem, &mut c, &mut purse, (desired_engs, max_inf, full_tech), out);
}

/// Points each new production building's rally toward the enemy, once.
fn set_rally_points(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let rally = pick_exploration_target(obs, mem, mem.scout_phase);
    for b in production(&obs.my_buildings).filter(|b| b.is_complete()) {
        if !mem.rallied_buildings.contains(&b.id) {
            mem.rallied_buildings.push(b.id);
            let dir = (rally.0 - b.x, rally.1 - b.z);
            let p = along(b.pos(), dir, dist(rally, b).max(1.0), 9.0);
            let (x, z) = clamp_map(obs, p, 5.0);
            out.push(PlayerCommand::SetRally { player_id: obs.player_id, building_id: b.id, x, z });
        }
    }
}

/// Credits to bank for the next building behind a minimal screen. Once 650 are banked, losing a
/// scout no longer makes the Barracks spend them.
fn tech_savings(obs: &BotObservation<'_>, mem: &TacticalMemory, c: &Census, credits: f32, full_tech: bool) -> f32 {
    match desired_next_building(obs, mem, credits, full_tech) {
        Some(next) if next != BuildingKind::Barracks && !c.under_attack && !c.behind => {
            let wanted = mem.guards_wanted(obs);
            let screened = c.infs + c.queued >= wanted.max(3) && c.engs >= 2;
            let locked_in = wanted <= 3 && credits >= 650.0 && c.engs >= 1 && c.infs >= 2;
            if screened || locked_in { next.credit_cost() as f32 } else { 0.0 }
        }
        _ => 0.0,
    }
}

/// Queues Helicopters ahead of Tanks, one at a time per Helipad. A running Factory eats all income,
/// so credits for an overdue Helicopter are taken out of the purse until it is paid.
fn queue_helicopters(
    obs: &BotObservation<'_>, mem: &TacticalMemory, c: &mut Census, purse: &mut Purse, out: &mut Vec<PlayerCommand>,
) {
    let kind = UnitKind::Helicopter;
    let (cost, supply) = (kind.credit_cost() as f32, kind.supply_cost() as usize);
    let helis = of_kind(&obs.my_units, kind).count();
    let pads = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad && b.is_complete());
    for b in pads.filter(|b| b.queue_len == 0 && !grounded(obs, mem)) {
        let share = mem.helis_built.is_empty() || c.tanks > helis || (mem.playbook == Playbook::Airstrike && helis < 3);
        if share && helis < HELI_CAP && c.supply_left >= supply && purse.budget >= cost {
            out.push(PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind });
            purse.avail = (purse.avail - cost).max(0.0);
            purse.budget -= cost;
            c.supply_left -= supply;
        } else if share && helis < HELI_CAP && !c.serious_attack && c.tanks >= helis.max(1) * TANKS_PER_HELI {
            purse.avail = (purse.avail - cost).max(0.0);
            purse.budget = (purse.budget - cost).max(0.0);
        }
    }
}

/// Queues Tanks. Returns the credits an idle Factory is still waiting for.
fn queue_heavy(
    obs: &BotObservation<'_>,
    c: &mut Census,
    purse: &mut Purse,
    saving: f32,
    full_tech: bool,
    out: &mut Vec<PlayerCommand>,
) -> f32 {
    let kind = UnitKind::Tank;
    let (cost, supply) = (kind.credit_cost() as f32, kind.supply_cost() as usize);
    let target = if full_tech { TANK_CAP } else { 2 };
    // One Tank may be paid for ahead of time, while its Factory is still under construction.
    let max_queue = |b: &ObservedBuilding| 1 + (full_tech && b.is_complete()) as usize;
    let mut waiting = false;
    let factories = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory);
    for b in factories.filter(|b| b.queue_len < max_queue(b)) {
        if c.tanks >= target || c.supply_left < supply {
            break;
        }
        // Saving for another building never idles a running Factory.
        if purse.avail >= cost || (b.queue_len == 0 && purse.budget >= cost) {
            out.push(PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind });
            purse.avail = (purse.avail - cost).max(0.0);
            purse.budget -= cost;
            c.tanks += 1;
            c.supply_left -= supply;
        } else if saving <= 0.0 {
            // Also behind a Tank in training: Infantry bought meanwhile would delay the next one.
            waiting |= c.tanks < (c.infs / 2).max(6).min(target);
        }
    }
    if waiting { cost } else { 0.0 }
}

/// How many Engineers we want: salvage and Derrick crews pay for themselves once armor can cover
/// them.
fn desired_engineers(obs: &BotObservation<'_>, mem: &TacticalMemory, c: &Census, full_tech: bool) -> usize {
    let open = open_derricks(obs, mem);
    if !full_tech || c.under_attack || c.behind {
        // A lone player without a second Engineer never gets its Derricks back.
        1 + (full_tech && !has_team(obs) && c.has_factory) as usize
    } else if c.tanks >= 1 && c.has_factory {
        let piles = obs.visible_scrap.iter().filter(|s| s.credit_value >= 100).count();
        2 + ((c.tanks >= 2 && piles >= 2) || open >= 1) as usize
            // A big wreck field is worth many Tanks to whoever clears it first. Teams lost crew after
            // crew there.
            + if c.tanks >= 4 && !has_team(obs) { (piles / 4).min(2) } else { 0 }
    } else {
        // In a duel nobody else captures: a third Engineer pays for itself with one Derrick.
        2 + (!has_team(obs) || (open >= 2 && obs.tick > 1200)) as usize
    }
}

/// How many Infantry we want at most.
fn max_infantry(
    obs: &BotObservation<'_>, mem: &TacticalMemory, c: &Census, credits: f32, full_tech: bool,
) -> usize {
    let share = |ratio: f32| (obs.economy.unit_cap as f32 * ratio).round() as usize;
    let max_inf = if !full_tech {
        4
    } else if c.has_factory {
        share(INF_CAP_RATIO + 0.10).max(10)
    } else if c.behind {
        let enemy_infs = mem.enemy_count_est(obs.tick, UnitKind::Infantry);
        (enemy_infs + 2 + c.enemy_helis * 3).clamp(4, 16)
    } else if c.under_attack {
        12
    } else if c.small_map {
        6
    } else {
        4
    };
    // With a Factory up, Infantry past the screen only soak up Tank money (Bazooka crews against
    // air excepted); a real float may still be spent on them.
    if c.has_factory && !c.serious_attack && credits < 900.0 {
        max_inf.min(if mem.siege.on_foot(mem.playbook) { 2 * SIEGE_SCREEN } else if has_team(obs) { TEAM_SCREEN } else { INF_SCREEN } + c.enemy_helis * 2)
    } else {
        max_inf
    }
}

/// Queues Engineers and Infantry up to the wanted numbers `(engineers, infantry, full_tech)`.
fn queue_barracks(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    c: &mut Census,
    purse: &mut Purse,
    (desired_engs, max_inf, full_tech): (usize, usize, bool),
    out: &mut Vec<PlayerCommand>,
) {
    let max_queue = 1 + full_tech as usize;
    let ready = |b: &&ObservedBuilding| {
        b.kind == BuildingKind::Barracks && b.is_complete() && b.queue_len < max_queue
    };
    for b in obs.my_buildings.iter().filter(ready) {
        // Queued Engineers are invisible in `my_units`: don't double-queue. Replacements are
        // rationed, since a stream of them into a lost field buys nothing.
        let eng_gap = match c.engs {
            0 => 200,
            _ if mem.engs_ordered == 1 && !has_team(obs) => 115,
            _ if desired_engs >= 5 => 200,
            _ => 700,
        };
        let last = mem.last_eng_queue_tick;
        let eng_in_flight = last > 0 && obs.tick.saturating_sub(last) < eng_gap;
        let affords = |kind: UnitKind, credits: f32| {
            c.supply_left >= kind.supply_cost() as usize && credits >= kind.credit_cost() as f32
        };
        let kind = if c.engs < desired_engs && !eng_in_flight && affords(UnitKind::Engineer, purse.budget)
        {
            mem.last_eng_queue_tick = obs.tick;
            mem.engs_ordered += 1;
            c.engs += 1;
            UnitKind::Engineer
        } else if (c.engs > 0 || eng_in_flight || c.infs == 0)
            && c.infs + b.queue_len < max_inf
            && affords(UnitKind::Infantry, purse.avail)
        {
            c.infs += 1;
            UnitKind::Infantry
        } else {
            continue;
        };
        out.push(PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind });
        let cost = kind.credit_cost() as f32;
        purse.budget -= cost;
        purse.avail = (purse.avail - cost).max(0.0);
        c.supply_left -= kind.supply_cost() as usize;
    }
}
