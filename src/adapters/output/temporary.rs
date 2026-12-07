//! Ryuzi's own directory in the temporary directory, `ryuzi/`, the counterpart of the
//! comparator's `claude/` (ADR 0019). It is left in place, empty, after exit.

use std::env;
use std::fs;
use std::path::PathBuf;

/// Creates `ryuzi/` in the temporary directory if it is missing. A failure is not reported:
/// nothing is kept there yet.
pub fn create_directory() {
    let _ = fs::create_dir_all(root().join("ryuzi"));
}

/// The temporary directory: `RYUZI_TMPDIR` when it is set, otherwise on Windows TEMP and then
/// TMP, the order the comparator reads them (`fixtures/print/temporary-directory-order.json`).
/// An empty variable counts as unset. Without any of them, the standard library's lookup
/// decides, which no fixture measures.
fn root() -> PathBuf {
    let var = |name| {
        env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let windows = || match cfg!(windows) {
        true => var("TEMP").or_else(|| var("TMP")),
        false => None,
    };
    var("RYUZI_TMPDIR")
        .or_else(windows)
        .unwrap_or_else(env::temp_dir)
}
