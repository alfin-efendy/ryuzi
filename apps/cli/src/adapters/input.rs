//! Adapters that turn command lines and other user input into requests, and replies into output.

pub use crate::domain::turn::failure;
pub mod accounts;
mod agent_records;
pub mod cli;
pub mod combos;
pub mod debug;
pub mod print;
pub mod selection;
pub mod session;
pub mod tui;
mod variable;

fn stop_block_cap() -> i64 {
    std::env::var("RYUZI_STOP_HOOK_BLOCK_CAP")
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(crate::application::hooks::STOP_BLOCK_CAP)
}
