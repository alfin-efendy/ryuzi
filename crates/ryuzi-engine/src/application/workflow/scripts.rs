//! Workflow script files (F12 R66; ticket 46): the port that reads the file a `scriptPath` names
//! and saves the script a launch runs, and the name of that saved file, as the comparator writes
//! it (chunk-xs8qwraz.js `zAe` and `gcs`, chunk-b9n4x7ks.js `oen`;
//! fixtures/background/workflow-paths-print.json). The permission rules are the caller's: the port
//! asks them about the place the opened file is in before it reads it.

use std::path::Path;

/// Why a script file was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    /// There is no such file.
    Missing,
    /// The file could not be opened or read.
    Failed,
    /// Reading it is not allowed: by the rules, or it is a file of more than one hard link, or
    /// another file stood in its place while it was opened.
    Refused,
    NotRegular,
    /// Larger than [`super::SCRIPT_BYTES`].
    TooLarge,
}

/// Where the client reads and saves workflow script files.
pub trait ScriptFiles: Send + Sync {
    /// The script in the file at the absolute `path`: a regular file of one hard link and at most
    /// [`super::SCRIPT_BYTES`] bytes, whose place, once opened and every link followed,
    /// `allowed` lets be read. Its CRLF line ends are read as LF.
    fn read(&self, path: &Path, allowed: &dyn Fn(&Path) -> bool) -> Result<String, Unread>;

    /// Writes `script` as the file at `path`, with its folders.
    fn save(&self, path: &Path, script: &str) -> Result<(), String>;
}

/// Whose workflows a saved one joins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Project,
    User,
}

/// The name of the file the script of run `run` of the workflow `name` is saved as:
/// `<slug>-<runId>.js`.
pub fn file_name(name: &str, run: &str) -> String {
    format!("{}-{run}.js", slug(name))
}

/// The workflow `name` as a file name: in lower case with each run of other characters than `a-z`
/// and `0-9` as one `-`, none at either end, or `workflow` when nothing is left.
pub fn slug(name: &str) -> String {
    let lower = name.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit())
        .filter(|word| !word.is_empty())
        .collect();
    match words.is_empty() {
        true => "workflow".to_owned(),
        false => words.join("-"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The recorded names (workflow-paths-print.json, persist): a space, `_`, `.` and letters
    /// outside `a-z` each end a word; a name of signs alone is `workflow`.
    #[test]
    fn a_saved_script_is_named_by_the_slug_of_the_name_and_the_run() {
        let run = "wf_12345678-abc";
        for (name, slug) in [
            ("My Flow_v2.1 Ünï!", "my-flow-v2-1-n"),
            ("Named Marker_v2.1", "named-marker-v2-1"),
            ("!!!", "workflow"),
            ("quick", "quick"),
            ("--a--", "a"),
            ("..\\..\\x", "x"),
        ] {
            assert_eq!(file_name(name, run), format!("{slug}-{run}.js"), "{name}");
        }
    }
}
