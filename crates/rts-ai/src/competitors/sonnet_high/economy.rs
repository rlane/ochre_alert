//! Building plan and savings target; drives `engineers` and `production` each think.

use rts_sim::types::{BuildingKind, UnitKind};
use rts_sim::vars::DefaultStats;

use crate::observe::{BotObservation, ObservedUnit};

use super::genes::Params;
use super::intel::{strength, Intel};
use super::orders::{dist, Orders};

/// Bank that buys a second Factory once four Tanks are out.
const SECOND_FACTORY_BANK: f32 = 2500.0;

#[derive(Clone, Copy)]
pub(super) struct Job {
    pub(super) kind: BuildingKind,
    pub(super) x: f32,
    pub(super) z: f32,
    pub(super) builder: u32,
}

pub struct Economy {
    pub(super) params: Params,
    pub(super) job: Option<Job>,
    pub(super) failed_sites: Vec<(f32, f32)>,
    /// Engineers already told to repair on their own.
    pub(super) auto: std::collections::BTreeSet<u32>,
}

pub(super) fn count(obs: &BotObservation<'_>, kind: BuildingKind) -> usize {
    obs.my_buildings.iter().filter(|b| b.kind == kind).count()
}

pub(super) fn units(obs: &BotObservation<'_>, kind: UnitKind) -> usize {
    obs.my_units.iter().filter(|u| u.kind == kind).count()
}

/// Own Infantry that are enough under a rush: from here on the Factory comes first.
pub(super) const FACTORY_SCREEN: usize = 8;

/// Defenders wanted against the rush seen so far.
pub(super) fn rush_screen(intel: &Intel) -> usize {
    if intel.hot {
        intel.rush_size.clamp(10, 14)
    } else {
        // Massing at home: keep a solid screen and the money flowing.
        7
    }
}

/// Enemy strength close to our production and how much of ours is there to meet it.
pub(super) fn base_pressure(obs: &BotObservation<'_>) -> (f32, f32) {
    let near = |u: &ObservedUnit| {
        obs.my_buildings
            .iter()
            .any(|b| dist(u.x, u.z, b.x, b.z) < 36.0)
    };
    let enemy = obs.enemy_units.iter().filter(|u| near(u)).map(strength).sum();
    let ours = obs.my_units.iter().filter(|u| near(u)).map(strength).sum();
    (enemy, ours)
}

impl Economy {
    pub fn new(params: Params) -> Self {
        Self {
            params,
            job: None,
            failed_sites: Vec::new(),
            auto: Default::default(),
        }
    }

    fn wanted_building(&self, obs: &BotObservation<'_>) -> Option<BuildingKind> {
        if count(obs, BuildingKind::Barracks) == 0 {
            return Some(BuildingKind::Barracks);
        }
        if !obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Barracks && b.is_complete())
        {
            return None;
        }
        let factories = count(obs, BuildingKind::Factory);
        let second = factories == 1
            && (obs.economy.credits >= 2500.0
                || (obs.economy.credits >= SECOND_FACTORY_BANK && units(obs, UnitKind::Tank) >= 4));
        if factories == 0 || second {
            return Some(BuildingKind::Factory);
        }
        None
    }

    /// Credits production must leave untouched for the next building.
    fn reserve(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        wanted: Option<BuildingKind>,
    ) -> f32 {
        let Some(kind) = wanted else {
            return 0.0;
        };
        let (pressure, defence) = base_pressure(obs);
        if pressure > defence + 1.0 {
            return 0.0;
        }
        // Under a rush the screen comes first; tech money is only set aside once it stands.
        if intel.rush && kind == BuildingKind::Factory {
            return if units(obs, UnitKind::Infantry) >= FACTORY_SCREEN && pressure <= defence {
                f32::from(kind.credit_cost())
            } else {
                0.0
            };
        }
        // The first Factory is saved for as soon as a minimal screen exists, or once a good part
        // of it is banked, so that losing a few Infantry never restarts the savings.
        let screen = units(obs, UnitKind::Infantry) >= 3 && units(obs, UnitKind::Engineer) >= 2;
        if kind != BuildingKind::Factory
            || count(obs, BuildingKind::Factory) > 0
            || screen
            || obs.economy.credits >= 650.0
        {
            f32::from(kind.credit_cost())
        } else {
            0.0
        }
    }

    pub fn run(&mut self, obs: &BotObservation<'_>, intel: &Intel, orders: &mut Orders) {
        let wanted = self.wanted_building(obs);
        let reserve = self.reserve(obs, intel, wanted);
        self.engineers(obs, intel, orders, wanted);
        self.production(obs, intel, orders, reserve);
    }
}
