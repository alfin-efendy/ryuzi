//! Adapters that write state outside the process: the engine's own, and the terminal program's
//! debug log file and frame timing log.

pub use ryuzi_engine::adapters::output::*;

pub mod debug_log;
pub mod frame_timing;
pub mod spell_checker;
