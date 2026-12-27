//! Unit training budget for Factories and Barracks.

use rts_sim::types::{BuildingKind, UnitKind};
use rts_sim::vars::DefaultStats;

use crate::observe::{BotObservation, ObservedBuilding};

use super::economy::{base_pressure, rush_screen, units, Economy, FACTORY_SCREEN};
use super::engineers::derrick_targets;
use super::genes::TEAM_SCREEN;
use super::intel::Intel;
use super::orders::Orders;

/// Extra Infantry per enemy Helicopter met, and the most extra ever kept.
const AA_PER_HELI: usize = 8;
const AA_MAX: usize = 32;

/// What this think's training decisions are based on.
struct Muster {
    has_factory: bool,
    engineers: usize,
    own_infantry: usize,
    /// Own plus teammate Infantry.
    infantry: usize,
    team_scale: f32,
    pressure: f32,
    defence: f32,
    banked: bool,
    armor_first: bool,
    want_engineers: usize,
    screen: usize,
    /// Team game, Factory up and own screen short.
    screen_first: bool,
}

/// Credits and supply still unspent this think.
struct Purse {
    credits: f32,
    supply: usize,
}

impl Purse {
    /// Trains one unit and pays for it.
    fn train(&mut self, obs: &BotObservation<'_>, orders: &mut Orders, building: u32, kind: UnitKind) {
        orders.train(obs, building, kind);
        self.credits -= f32::from(kind.credit_cost());
        self.supply -= kind.supply_cost() as usize;
    }

    /// Whether there is supply room for one more of `kind`.
    fn fits(&self, kind: UnitKind) -> bool {
        self.supply >= kind.supply_cost() as usize
    }
}

/// Own completed buildings of one kind.
fn complete<'a>(
    obs: &'a BotObservation<'_>,
    kind: BuildingKind,
) -> impl Iterator<Item = &'a ObservedBuilding> {
    obs.my_buildings
        .iter()
        .filter(move |b| b.kind == kind && b.is_complete())
}

impl Economy {
    /// Spends what the building plan leaves over on units.
    pub(super) fn production(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        reserve: f32,
    ) {
        let mut purse = Purse {
            credits: obs.economy.credits,
            supply: obs.remaining_supply(),
        };
        if purse.supply == 0 {
            return;
        }
        let muster = self.muster(obs, intel, orders, reserve);
        // Factories first: a Tank is the best use of credits once a screen exists. In team games
        // a thin screen comes before the Tanks.
        if !muster.screen_first {
            train_tanks(obs, orders, &muster, &mut purse, reserve);
        }
        for b in complete(obs, BuildingKind::Barracks) {
            self.train_at_barracks(obs, intel, orders, &muster, &mut purse, b, reserve);
        }
        if muster.screen_first {
            train_tanks(obs, orders, &muster, &mut purse, reserve);
        }
    }

    /// Counts the army and sets the Engineer and Infantry targets.
    fn muster(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &Orders,
        reserve: f32,
    ) -> Muster {
        let credits = obs.economy.credits;
        let has_factory = complete(obs, BuildingKind::Factory).next().is_some();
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
        // Tanks cannot look up: every Helicopter we have met asks for more rifles.
        let anti_air = (intel.air * AA_PER_HELI).min(AA_MAX);
        let screen = if intel.rush {
            rush_screen(intel)
        } else if armor_first {
            3
        } else if has_factory {
            self.params.screen_infantry + anti_air
        } else {
            // Match what we have seen coming.
            (intel.enemy_strength().ceil() as usize + 1).clamp(3, 8)
        };
        let team = !obs.ally_units.is_empty();
        let screen_first = team && has_factory && !armor_first && own_infantry < TEAM_SCREEN + anti_air;
        Muster {
            screen_first,
            has_factory,
            engineers,
            own_infantry,
            infantry,
            team_scale,
            pressure,
            defence,
            banked,
            armor_first,
            want_engineers,
            screen,
        }
    }

    /// Early insurance against a mass-Infantry opener; a confirmed rush gets all spare cash.
    fn hedging(&self, obs: &BotObservation<'_>, intel: &Intel, m: &Muster, credits: f32) -> bool {
        let crowd = 4 * if obs.ally_units.is_empty() { 1 } else { 2 };
        let extra = if intel.enemy_infantry() >= crowd + 2 { 3 } else { 0 };
        let insure = m.team_scale * (self.params.hedge_infantry + extra) as f32;
        !m.has_factory
            && ((obs.tick < 3200 && (m.infantry as f32) < insure)
                || (intel.rush
                    && m.own_infantry < FACTORY_SCREEN
                    && obs.tick < 4400
                    && (m.infantry as f32) < m.team_scale * 16.0
                    && credits >= 400.0))
    }

    /// Queues an Engineer or an Infantry at one Barracks.
    #[allow(clippy::too_many_arguments)]
    fn train_at_barracks(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        m: &Muster,
        purse: &mut Purse,
        b: &ObservedBuilding,
        reserve: f32,
    ) {
        let hedge = self.hedging(obs, intel, m, purse.credits);
        let depth = if intel.rush && hedge { 3 } else if intel.hot || hedge { 2 } else { 1 };
        if m.banked || b.queue_len >= depth {
            return;
        }
        if m.engineers < m.want_engineers && (m.infantry >= 1 || m.engineers < 2) {
            // The third Engineer pays for itself on a Derrick: savings do not block it.
            let held = if !m.has_factory && m.engineers < 3 {
                0.0
            } else if m.armor_first && m.engineers >= 2 {
                reserve + 400.0
            } else {
                reserve
            };
            let cost = f32::from(UnitKind::Engineer.credit_cost());
            if purse.credits >= cost
                && purse.fits(UnitKind::Engineer)
                && (m.engineers < 2 || purse.credits - held >= cost)
            {
                purse.train(obs, orders, b.id, UnitKind::Engineer);
            }
            return;
        }
        let credits = purse.credits;
        let cost = f32::from(UnitKind::Infantry.credit_cost());
        let free = credits - reserve;
        let short = (m.infantry as f32) < m.team_scale * m.screen as f32 || m.screen_first;
        let core = short
            && (free >= cost
                || (m.pressure > 0.0 && m.own_infantry < FACTORY_SCREEN && credits >= cost));
        // A base being overrun has no use for savings.
        let dying = m.pressure > m.defence + 1.0 && credits >= cost;
        let bare = m.own_infantry < 3 && credits >= cost;
        if (core || dying || bare || (hedge && credits >= cost))
            && purse.fits(UnitKind::Infantry)
        {
            purse.train(obs, orders, b.id, UnitKind::Infantry);
        }
    }
}

/// Queues Tanks.
fn train_tanks(
    obs: &BotObservation<'_>,
    orders: &mut Orders,
    m: &Muster,
    purse: &mut Purse,
    reserve: f32,
) {
    for b in complete(obs, BuildingKind::Factory) {
        if b.queue_len >= 2 {
            continue;
        }
        let cost = f32::from(UnitKind::Tank.credit_cost());
        // Saving for a second Factory must not idle the one we have.
        let spare = if b.queue_len == 0 {
            purse.credits
        } else {
            purse.credits - reserve
        };
        if spare >= cost && purse.fits(UnitKind::Tank) && (m.infantry >= 3 || m.pressure == 0.0) {
            purse.train(obs, orders, b.id, UnitKind::Tank);
        }
    }
}
