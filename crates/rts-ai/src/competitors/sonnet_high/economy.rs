//! State of the construction job, and army counts shared by the plans.

use rts_sim::types::{BuildingKind, UnitKind};

use crate::observe::{BotObservation, ObservedUnit};

use super::intel::strength;
use super::orders::dist;

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(super) struct Job {
    pub(super) kind: BuildingKind,
    pub(super) x: f32,
    pub(super) z: f32,
    pub(super) builder: u32,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Economy {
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
    pub fn new() -> Self {
        Self {
            job: None,
            failed_sites: Vec::new(),
            auto: Default::default(),
        }
    }
}
