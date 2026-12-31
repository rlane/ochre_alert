//! Skirmishes against bots, as the browser plays them: how one starts, and how to repeat one from
//! what the player did. The WASM client and the server share this, so that the server can check the
//! replays that clients upload.

mod inputs;
#[cfg(not(target_arch = "wasm32"))]
mod portable_math;
mod recording;
mod save;
mod setup;

pub use inputs::{InputQueue, Inputs};
#[cfg(not(target_arch = "wasm32"))]
pub use portable_math::assert_active as assert_portable_math;
pub use recording::{RecordingError, SkirmishRecording, MAX_TICKS, MIN_TICKS};
pub use save::{SaveGame, SaveMeta, SAVE_MAGIC, SAVE_SCHEMA_VERSION, SAVE_VERSION};
pub use setup::{follow_plans, make_bots, select_starting_engineer, skirmish_config};

/// The player of a skirmish. All others are bots.
pub const HUMAN: u8 = 0;
