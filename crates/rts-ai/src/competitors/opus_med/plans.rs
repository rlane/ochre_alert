//! The game plans of `opus_med`. The arena or the match picks one; see `crate::plan`.
//! `Gunline` is how the bot played before it had plans, and must stay exactly that.

use crate::plan::Plan;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Playbook {
    /// Factory first, a waiting Tank line with hidden lookouts, one late superior wave.
    #[default]
    Gunline,
    /// A crowd of Infantry digs in around the enemy base before many Tanks are out.
    Siege,
    /// Helipad long before a Factory (in teams before anything else); Helicopters hunt Engineers and the
    /// first Barracks, and a landing force on foot follows them.
    Airstrike,
}

pub const PLANS: &[Plan] = &[
    Plan { name: "gunline", summary: "Tanks wait behind hidden lookouts, then attack in one superior wave" },
    Plan { name: "siege", summary: "Mass infantry digs trenches around the enemy base early, then storms it" },
    Plan { name: "airstrike", summary: "Early Helipad: helicopters hunt engineers and tanks, infantry lands behind them" },
];

impl Playbook {
    /// In the order of [`PLANS`].
    pub fn from_index(plan: usize) -> Self {
        [Self::Gunline, Self::Siege, Self::Airstrike].get(plan).copied().unwrap_or_default()
    }
}
