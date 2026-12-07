//! Ryuzi's own directory in the temporary directory, `ryuzi/`, the counterpart of the
//! comparator's `claude/` (ADR 0019). It is left in place, empty, after exit.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

/// Creates `ryuzi/` in the temporary directory if it is missing. A failure is not reported:
/// nothing is kept there yet.
pub fn create_directory() {
    if let Some(root) = root(|name| env::var_os(name)) {
        let _ = fs::create_dir_all(root.join("ryuzi"));
    }
}

/// The temporary directory, each variable looked up with `var`: `RYUZI_TMPDIR` when it is set,
/// otherwise on Windows TEMP and then TMP, the order the comparator reads them
/// (`fixtures/print/temporary-directory-order.json`). An empty variable counts as unset. Without
/// any of them, the standard library's lookup decides, which no fixture measures.
fn root(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let var = |name| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let windows = || match cfg!(windows) {
        true => var("TEMP").or_else(|| var("TMP")),
        false => None,
    };
    Some(
        var("RYUZI_TMPDIR")
            .or_else(windows)
            .unwrap_or_else(env::temp_dir),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lookup that sees only `vars`.
    fn only(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let vars: Vec<(String, OsString)> = vars
            .iter()
            .map(|(name, value)| (name.to_string(), OsString::from(value)))
            .collect();
        move |name| {
            vars.iter()
                .find(|(other, _)| other == name)
                .map(|(_, value)| value.clone())
        }
    }

    #[test]
    fn ryuzi_tmpdir_comes_first() {
        let var = only(&[("RYUZI_TMPDIR", r"D:\own"), ("TEMP", r"D:\temp")]);
        assert_eq!(root(var), Some(PathBuf::from(r"D:\own")));
    }

    #[cfg(windows)]
    #[test]
    fn temp_comes_before_tmp() {
        let both = only(&[
            ("TEMP", r"D:\temp"),
            ("TMP", r"D:\tmp"),
            ("SystemRoot", r"D:\sys"),
        ]);
        assert_eq!(root(both), Some(PathBuf::from(r"D:\temp")));
        let tmp = only(&[("TMP", r"D:\tmp"), ("SystemRoot", r"D:\sys")]);
        assert_eq!(root(tmp), Some(PathBuf::from(r"D:\tmp")));
    }

    /// ADR 0031, step 1: without TEMP or TMP, `temp` in `SystemRoot`, before `windir`.
    #[cfg(windows)]
    #[test]
    fn without_temp_or_tmp_the_root_is_temp_in_systemroot() {
        let var = only(&[("SystemRoot", r"D:\sys"), ("windir", r"D:\win")]);
        assert_eq!(root(var), Some(PathBuf::from(r"D:\sys\temp")));
    }

    /// ADR 0031, step 2: without `SystemRoot` either, `temp` in `windir`.
    #[cfg(windows)]
    #[test]
    fn without_systemroot_the_root_is_temp_in_windir() {
        let var = only(&[("windir", r"D:\win"), ("USERPROFILE", r"D:\home")]);
        assert_eq!(root(var), Some(PathBuf::from(r"D:\win\temp")));
    }

    /// ADR 0031, step 3: with neither, there is no root, so no `ryuzi/` is made. The home
    /// directory is not a fallback.
    #[cfg(windows)]
    #[test]
    fn with_neither_systemroot_nor_windir_there_is_no_root() {
        let var = only(&[("USERPROFILE", r"D:\home"), ("HOME", r"D:\home")]);
        assert_eq!(root(var), None);
    }

    /// ADR 0031: an empty value counts as unset at every step.
    #[cfg(windows)]
    #[test]
    fn an_empty_value_counts_as_unset() {
        let empty = |name| (name, "");
        let to_windir = only(&[
            empty("RYUZI_TMPDIR"),
            empty("TEMP"),
            empty("TMP"),
            empty("SystemRoot"),
            ("windir", r"D:\win"),
        ]);
        assert_eq!(root(to_windir), Some(PathBuf::from(r"D:\win\temp")));
        let to_none = only(&[
            empty("TEMP"),
            empty("TMP"),
            empty("SystemRoot"),
            empty("windir"),
        ]);
        assert_eq!(root(to_none), None);
    }
}
