//! The game plans of `neon_high`. The arena or the match picks one; see `crate::plan`.
//! `Ambush` is how the bot played before it had plans, and must stay exactly that.

use crate::plan::Plan;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Playbook {
    /// Fast Factory, hidden spotters, and a pincer attack with many Tanks.
    #[default]
    Ambush,
    /// A dozen Infantry march on the enemy base before the first Tanks.
    Rush,
    /// The same rush, but Helicopters follow it instead of Tanks. The Factory comes late.
    Air,
}

pub const PLANS: &[Plan] = &[
    Plan { name: "ambush", summary: "Fast Factory, then a creeping tank line and a late pincer attack" },
    Plan { name: "rush", summary: "Infantry storms the base before tanks are out; its own tanks follow late" },
    Plan { name: "air", summary: "Infantry storms the base, then helicopters hunt tanks and engineers" },
];

impl Playbook {
    /// In the order of [`PLANS`].
    pub fn from_index(plan: usize) -> Self {
        [Self::Ambush, Self::Rush, Self::Air].get(plan).copied().unwrap_or_default()
    }

    pub fn opens_with_rush(self) -> bool {
        matches!(self, Self::Rush | Self::Air)
    }
}
