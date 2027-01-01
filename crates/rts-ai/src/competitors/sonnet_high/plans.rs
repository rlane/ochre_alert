//! The game plans of `sonnet_high`. The arena or the match picks one; see `crate::plan`.

use crate::plan::Plan;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Playbook {
    /// A dug-in rifle line that creeps up to their base, and charges if it clearly leads in Tanks.
    #[default]
    Line,
    /// A mob of rifles goes for their base at once; Tanks and smoke follow.
    Storm,
    /// Several Barracks and no Factory: ambushes on their Derricks, then a flood of rifles.
    Thicket,
}

pub const PLANS: &[Plan] = &[
    Plan { name: "line", summary: "A trench line that creeps up to your base bound by bound, tanks firing over it from behind" },
    Plan { name: "storm", summary: "A mob of rifles at your door within minutes; tanks and smoke if it drags on" },
    Plan { name: "thicket", summary: "Barracks upon barracks: ambushes at your derricks, then a flood of bazookas" },
];

impl Playbook {
    /// In the order of [`PLANS`].
    pub fn from_index(plan: usize) -> Self {
        [Self::Line, Self::Storm, Self::Thicket].get(plan).copied().unwrap_or_default()
    }
}
