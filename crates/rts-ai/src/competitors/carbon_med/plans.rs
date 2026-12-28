//! Game plans of `carbon_med`. The match or arena draws one at start; see `crate::plan`.
//! `Ledger` is our Round 27 play and must keep the exact same orders.

use crate::plan::Plan;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Playbook {
    /// Balanced books: fast Factory, stealth spotters, midfield hold, and a massed armor wave.
    #[default]
    Ledger,
    /// Foreclosure protocol: early flank raiders and the very first Tanks hunt Derricks and Engineers.
    Foreclose,
    /// Airborne acquisition: fast Factory into early Helipads, gunship raids and airlifted Derrick crews.
    Skybaron,
}

pub const PLANS: &[Plan] = &[
    Plan {
        name: "ledger",
        summary: "Fast Factory, hidden spotters on a midfield line, and a massed combined-arms wave",
    },
    Plan {
        name: "foreclose",
        summary: "Flank raiders and the very first tanks sweep wide to seize enemy derricks and engineers",
    },
    Plan {
        name: "skybaron",
        summary: "Fast Factory into early Helipads: gunship packs and airlifted crews strike with armor",
    },
];

impl Playbook {
    /// Maps an index in [`PLANS`] to its [`Playbook`], defaulting to [`Self::Ledger`].
    pub fn from_index(plan: usize) -> Self {
        [Self::Ledger, Self::Foreclose, Self::Skybaron]
            .get(plan)
            .copied()
            .unwrap_or_default()
    }

    /// Tag emitted in the very first thought of the match (`plan_<name>`).
    pub fn thought_tag(self) -> &'static str {
        match self {
            Self::Ledger => "plan_ledger",
            Self::Foreclose => "plan_foreclose",
            Self::Skybaron => "plan_skybaron",
        }
    }
}
