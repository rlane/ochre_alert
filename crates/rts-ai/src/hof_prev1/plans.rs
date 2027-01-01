//! The game plans of `opus_med`. The arena or the match picks one; see `crate::plan`.
//! `Gunline` is how the bot played before it had plans, and must stay exactly that.

use crate::plan::Plan;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Playbook {
    /// Factory first, a waiting Tank line with hidden lookouts, one late superior wave.
    #[default]
    Gunline,
    /// Nothing but Infantry for four minutes: they gather, march late as one crowd and dig in around the enemy base.
    Siege,
    /// A smaller vanguard digs in at the enemy base, Tanks follow by 5:00, and a Helipad right after them:
    /// Helicopters strike the Tanks and Engineers that face the trenches.
    Airstrike,
}

pub const PLANS: &[Plan] = &[
    Plan { name: "gunline", summary: "Tanks wait behind hidden lookouts, then attack in one superior wave" },
    Plan { name: "siege", summary: "Mass infantry digs trenches around the enemy base early, then storms it" },
    Plan { name: "airstrike", summary: "Infantry pins you at home, then tanks and helicopters strike together" },
];

impl Playbook {
    /// In the order of [`PLANS`].
    pub fn from_index(plan: usize) -> Self {
        [Self::Gunline, Self::Siege, Self::Airstrike].get(plan).copied().unwrap_or_default()
    }
}
