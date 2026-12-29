//! Game plans of `carbon_med` v2, mapped 1-to-1 to distinct [`General`](crate::competitors::carbon_med::interface::General) classes.

use crate::plan::Plan;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Playbook {
    /// Combined-arms Tank concave behind stealth spotters with wide flanking detachments.
    #[default]
    Ironclad,
    /// Multi-Barracks forward Infantry siege seizing ground & garrisons with Smoke cover.
    Stormfront,
    /// Fast dual-Helipad gunship wings raiding flanks with perimeter airlift drops.
    Skyfall,
}

pub const PLANS: &[Plan] = &[
    Plan {
        name: "ironclad",
        summary: "Balanced opening into fast Factories, stealth spotters, single-rank tank line and flank raiders",
    },
    Plan {
        name: "stormfront",
        summary: "Dual-Barracks infantry siege using garrisons, trenches, and smoke before a Factory transition",
    },
    Plan {
        name: "skyfall",
        summary: "Fast dual-Helipad gunship wings raiding engineers and flanks with perimeter airlift drops",
    },
];

impl Playbook {
    pub fn from_index(plan: usize) -> Self {
        [Self::Ironclad, Self::Stormfront, Self::Skyfall]
            .get(plan)
            .copied()
            .unwrap_or_default()
    }

    pub fn thought_tag(self) -> &'static str {
        match self {
            Self::Ironclad => "plan_ironclad",
            Self::Stormfront => "plan_stormfront",
            Self::Skyfall => "plan_skyfall",
        }
    }
}
