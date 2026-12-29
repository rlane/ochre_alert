//! Strategy registry mapping simulation Plans to concrete General implementations.

pub mod credit_ledger;
pub mod ironclad;
pub mod skyfall;
pub mod stormfront;

use crate::competitors::carbon_med::interface::General;
use crate::competitors::carbon_med::plans::Playbook;

/// Instantiates the concrete [`General`] corresponding to `playbook`.
pub fn create_general(playbook: Playbook) -> Box<dyn General> {
    match playbook {
        Playbook::Ironclad => Box::new(ironclad::IroncladGeneral::new()),
        Playbook::Stormfront => Box::new(stormfront::StormfrontGeneral::new()),
        Playbook::Skyfall => Box::new(skyfall::SkyfallGeneral::new()),
    }
}
