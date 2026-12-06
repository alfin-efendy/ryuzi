//! Ryuzi's own directory in the temporary directory, `ryuzi/`, the counterpart of the
//! comparator's `claude/` (ADR 0019). It is left in place, empty, after exit.

use std::env;
use std::fs;

/// Creates `ryuzi/` in the temporary directory if it is missing. A failure is not reported:
/// nothing is kept there yet.
pub fn create_directory() {
    let _ = fs::create_dir_all(env::temp_dir().join("ryuzi"));
}
