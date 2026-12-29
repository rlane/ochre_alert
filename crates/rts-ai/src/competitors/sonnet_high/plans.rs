//! The game plans of `sonnet_high`. The arena or the match picks one; see `crate::plan`.
//! `Line` is how the bot played before it had plans, and must stay exactly that.

use crate::plan::Plan;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Playbook {
    /// A dug-in rifle line, Tanks massing behind it, and a late strike from strength.
    #[default]
    Line,
    /// A mob of rifles goes for their base at once; Tanks and smoke follow.
    Storm,
    /// Several Barracks and no Factory: ambushes on their Derricks, then a flood of rifles.
    Thicket,
}

pub const PLANS: &[Plan] = &[
    Plan { name: "line", summary: "A dug-in trench line, tanks massing behind it, one late great strike" },
    Plan { name: "storm", summary: "A mob of rifles at your door within minutes; tanks and smoke if it drags on" },
    Plan { name: "thicket", summary: "Barracks upon barracks: ambushes at your derricks, then a flood of bazookas" },
];

impl Playbook {
    /// In the order of [`PLANS`].
    pub fn from_index(plan: usize) -> Self {
        [Self::Line, Self::Storm, Self::Thicket].get(plan).copied().unwrap_or_default()
    }
}
