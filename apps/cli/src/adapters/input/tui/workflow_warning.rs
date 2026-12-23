//! The warning a launch shows under the composer when workflow folders above the Workspace were
//! not read because no record trusts the folder that holds them (F12 R66, ticket 45;
//! chunk-7efwbsvy.js `F9t` and `L9t`; fixtures/background/workflow-untrusted-120x40.json). The
//! first such folder is named and the others counted. At most three launches show it, each
//! counted in the global state file; it stays for the whole launch.

use std::path::Path;

use ratatui::text::Line;

use super::wrap;
use crate::adapters::output::{profile, workflows};

/// The notices' names in the global state file's counts: the folders not read, and the names no
/// command can have.
const ID: &str = "workflow-folders-never-trusted";
const NAMES_ID: &str = "bundled-skill-namesakes";

/// How many launches show each at most.
const LAUNCHES: u64 = 3;

/// How far the warning's rows are from each side of the screen, as a status line's are.
const MARGIN: usize = 2;

/// The warning this launch in `workspace` shows, if workflows are on, a folder above it was not
/// read and fewer than three launches showed the warning before; this one is counted.
pub(super) fn take(workspace: &Path) -> Option<String> {
    if !workflows::enabled(workspace) {
        return None;
    }
    let untrusted = workflows::discover(workspace, false).untrusted;
    let (first, more) = untrusted.split_first()?;
    if !profile::take_impression(ID, LAUNCHES).unwrap_or(true) {
        return None;
    }
    let home = profile::home_dir();
    Some(text(&shown(first, workspace, home.as_deref()), more.len()))
}

/// The warning this launch keeps under the composer when projects' workflows have no command,
/// their names being the built-in commands' `kept` (fixtures/background/
/// workflow-commands-120x40.json, t-menu and t-names), if fewer than three launches showed it
/// before (chunk-7efwbsvy.js `l9t`); this one is counted.
pub(super) fn take_names(kept: &[String]) -> Option<String> {
    let names: Vec<String> = kept.iter().map(|name| format!("/{name}")).collect();
    let (noun, named, whose) = match names.as_slice() {
        [] => return None,
        [_] => ("workflow", "is the name of a built-in command", "the"),
        _ => ("workflows", "are the names of built-in commands", "each"),
    };
    if !profile::take_impression(NAMES_ID, LAUNCHES).unwrap_or(true) {
        return None;
    }
    Some(format!(
        "⚠ No slash command for your {noun}: {} {named}. Change the name in {whose} workflow's \
             meta, then restart",
        names.join(", ")
    ))
}

/// The warning's text for the folder `folder`, as it is shown, and `more` other folders.
fn text(folder: &str, more: usize) -> String {
    let mut text = format!(
        "⚠ Workflows in {folder} weren't loaded because that folder isn't trusted. If you put \
         them there, run ryuzi in it and accept the trust dialog, which trusts everything under it"
    );
    if more > 0 {
        let noun = if more == 1 { "folder" } else { "folders" };
        text.push_str(&format!(" · {more} more {noun}"));
    }
    text
}

/// How a folder is named on the screen (chunk-h8q3eefp.js `Vr`): relative to the Workspace
/// inside it, from `~` inside the home folder, else whole.
fn shown(folder: &Path, workspace: &Path, home: Option<&Path>) -> String {
    if let Ok(inside) = folder.strip_prefix(workspace) {
        return inside.display().to_string();
    }
    match home.and_then(|home| folder.strip_prefix(home).ok()) {
        Some(inside) if !inside.as_os_str().is_empty() => {
            format!("~{}{}", std::path::MAIN_SEPARATOR, inside.display())
        }
        _ => folder.display().to_string(),
    }
}

/// The warning's rows on a screen `width` columns wide: wrapped at words two cells in from each
/// side.
pub(super) fn rows(warning: &str, width: usize) -> Vec<Line<'static>> {
    let room = width.saturating_sub(2 * MARGIN).max(1);
    wrap::words(warning, room)
        .into_iter()
        .map(|row| Line::raw(format!("{}{row}", " ".repeat(MARGIN))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The recorded rows at 120 columns (workflow-untrusted-120x40.json, t-untrusted-folders,
    /// launch 1): a 74-character folder, then the text wrapped two cells in, and one more folder
    /// counted after it.
    #[test]
    fn the_warning_wraps_as_recorded() {
        let folder = format!(r"D:\{}", "f".repeat(71));
        assert_eq!(folder.len(), 74);
        let rows: Vec<String> = rows(&text(&folder, 1), 120)
            .iter()
            .map(|line| line.to_string())
            .collect();
        assert_eq!(
            rows,
            [
                format!("  ⚠ Workflows in {folder} weren't loaded because"),
                "  that folder isn't trusted. If you put them there, run ryuzi in it and accept \
                 the trust dialog, which trusts"
                    .to_owned(),
                "  everything under it · 1 more folder".to_owned(),
            ]
        );
        assert!(text(&folder, 2).ends_with(" · 2 more folders"));
        assert!(text(&folder, 0).ends_with("everything under it"));
    }

    /// A folder inside the home folder is named from `~`, one inside the Workspace relative to
    /// it, any other whole.
    #[test]
    #[cfg(windows)]
    fn folders_are_named_as_the_comparator_names_them() {
        let home = Path::new(r"D:\h");
        let ws = Path::new(r"D:\h\p\ws");
        assert_eq!(shown(Path::new(r"D:\h\p"), ws, Some(home)), r"~\p");
        assert_eq!(shown(Path::new(r"D:\o"), ws, Some(home)), r"D:\o");
        assert_eq!(shown(Path::new(r"D:\h\p\ws\in"), ws, Some(home)), "in");
    }
}
