//! What the shell draws: the trust dialog, the invalid settings dialog, the message after a
//! declined trust dialog and the composer. Text follows the comparator's with Ryuzi's identity
//! (ADR 0001) and project directory (ADR 0005).

use std::path::Path;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

use super::wrap;
use crate::domain::workspace::{SettingsError, TrustRoot};

pub const PRODUCT: &str = "Ryuzi";
pub const COMMAND: &str = "ryuzi";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Ryuzi's logo on the composer's first three rows: nine cells of art and one space.
const LOGO: [&str; 3] = ["  █▀▀▄    ", "  █▀█     ", "  ▀  ▀    "];

const RULE: char = '─';
const FOOTER: &str = "Enter to confirm · Esc to cancel";
const CTRL_C_HINT: &str = "Press Ctrl-C again to exit";

const SAFETY_CHECK: &str = "Quick safety check: Is this a project you created or one you trust? \
    (Like your own code, a well-known open source project, or work from your team). If not, take \
    a moment to review what's in this folder first.";

const SAYING_YES: &str = "Saying yes trusts that whole repository, including anything added \
    there later, and its settings can run commands.";

/// The trust dialog's rows, from the blank row above its rule to its footer. `focus` is 0 for
/// 'No, exit' and 1 for the Yes choice. In a subfolder of a repository the dialog names the
/// repository, whose root accepting trusts; in the home directory it says that Yes lasts for
/// this session.
pub fn trust_dialog(
    width: usize,
    workspace: &Path,
    root: &TrustRoot,
    sets_environment: bool,
    focus: usize,
    armed: bool,
) -> Vec<String> {
    let text = width.saturating_sub(2);
    let indent = |rows: Vec<String>| rows.into_iter().map(|row| format!(" {row}"));
    let mut rows = vec![String::new(), rule(width), " Accessing workspace:".into()];
    rows.push(String::new());
    rows.extend(indent(wrap::characters(&workspace.to_string_lossy(), text)));
    rows.push(String::new());
    rows.extend(indent(wrap::words(SAFETY_CHECK, text)));
    rows.push(String::new());
    let mut able = format!("{PRODUCT}'ll be able to read, edit, and execute files here.");
    if *root == TrustRoot::Home {
        able.push_str(" This is your home folder, so Yes lasts for this session only.");
    }
    rows.extend(indent(wrap::words(&able, text)));
    rows.push(String::new());
    if sets_environment {
        let loads = "Trusting this folder loads .ryuzi/settings.json (sets environment variables).";
        rows.extend(indent(wrap::words(loads, text)));
    }
    rows.push(" Security guide".into());
    rows.push(String::new());
    let mut yes = "Yes, I trust this folder";
    // In the repository's root itself the plain dialog is shown.
    let repository = match root {
        TrustRoot::Repository(repository) if repository != workspace => Some(repository),
        _ => None,
    };
    if let Some(repository) = repository {
        let repository = repository.to_string_lossy().replace('\\', "/");
        rows.push(" This folder is part of the repository at:".into());
        rows.extend(indent(wrap::characters(&repository, text)));
        rows.extend(indent(wrap::words(SAYING_YES, text)));
        rows.push(String::new());
        yes = "Yes, I trust this folder and its repository";
    }
    for (index, label) in ["No, exit", yes].iter().enumerate() {
        let marker = if index == focus { '❯' } else { ' ' };
        rows.push(format!(" {marker} {label}"));
    }
    rows.push(String::new());
    rows.push(format!(" {}", if armed { CTRL_C_HINT } else { FOOTER }));
    rows
}

/// The message printed below a declined trust dialog.
pub fn declined() -> [String; 2] {
    [
        format!("{PRODUCT} didn't start because this folder isn't trusted."),
        format!("Run {COMMAND} again and choose Yes, or run it in another folder."),
    ]
}

/// The invalid settings dialog's rows, from the blank row above its rule to its footer. `focus`
/// indexes 'Fix with Ryuzi', 'Exit and fix manually' and 'Continue without these settings'.
pub fn settings_dialog(
    width: usize,
    error: &SettingsError,
    focus: usize,
    armed: bool,
) -> Vec<String> {
    let text = width.saturating_sub(4);
    let indent = |rows: Vec<String>| rows.into_iter().map(|row| format!("  {row}"));
    let mut rows = vec![String::new(), rule(width), "  Settings Error".into()];
    rows.push(String::new());
    rows.extend(indent(wrap::characters(
        &error.file.to_string_lossy(),
        text,
    )));
    let problem = format!(
        "└ Invalid or malformed JSON (line {}, column {})",
        error.line, error.column
    );
    rows.extend(indent(wrap::words(&problem, text)));
    rows.push(String::new());
    let skipped = "Files with errors are skipped entirely, not just the invalid settings.";
    rows.extend(indent(wrap::words(skipped, text)));
    rows.push(String::new());
    let fix = format!("Fix with {PRODUCT}");
    let choices = [
        fix.as_str(),
        "Exit and fix manually",
        "Continue without these settings",
    ];
    for (index, label) in choices.iter().enumerate() {
        let marker = if index == focus { '❯' } else { ' ' };
        rows.push(format!("  {marker} {}. {label}", index + 1));
    }
    rows.push(String::new());
    rows.push(format!("  {}", if armed { CTRL_C_HINT } else { FOOTER }));
    rows
}

/// The Workspace as the composer header shows it: relative to the home directory when it lies
/// inside it. The home directory itself is shown whole.
pub fn shown_workspace(workspace: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| workspace.strip_prefix(home).ok()) {
        Some(inside) if inside.as_os_str().is_empty() => workspace.display().to_string(),
        Some(inside) => format!("~{}{}", std::path::MAIN_SEPARATOR, inside.display()),
        None => workspace.display().to_string(),
    }
}

/// The composer in the alternate screen: the header, the empty prompt between two rules with
/// its drawn cursor, and the footer row.
pub struct Composer<'a> {
    pub workspace: &'a str,
    pub armed: bool,
}

impl Widget for Composer<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let width = usize::from(area.width);
        // The header row is cut to leave four columns free, with a final '…' when cut.
        let room = width.saturating_sub(4 + LOGO[2].chars().count() + 1);
        let header = [
            format!("{} {PRODUCT} v{VERSION}", LOGO[0]),
            LOGO[1].to_string(),
            format!("{} {}", LOGO[2], cut(self.workspace, room)),
        ];
        for (row, text) in (1..).zip(&header) {
            if row < area.height {
                buf.set_stringn(area.x, area.y + row, text, width, Style::default());
            }
        }
        if area.height < 8 {
            return;
        }
        let bottom = area.bottom();
        let rule = rule(width);
        buf.set_stringn(area.x, bottom - 4, &rule, width, Style::default());
        buf.set_stringn(area.x, bottom - 3, "❯\u{a0}", width, Style::default());
        if let Some(cell) = buf.cell_mut((area.x + 2, bottom - 3)) {
            cell.set_style(Style::default().add_modifier(Modifier::REVERSED));
        }
        buf.set_stringn(area.x, bottom - 2, &rule, width, Style::default());
        if self.armed {
            let hint = format!("  {CTRL_C_HINT}");
            buf.set_stringn(area.x, bottom - 1, hint, width, Style::default());
        }
    }
}

fn rule(width: usize) -> String {
    std::iter::repeat_n(RULE, width).collect()
}

/// `text` in at most `room` characters, ending in '…' when it had to be cut.
fn cut(text: &str, room: usize) -> String {
    if text.chars().count() <= room {
        return text.into();
    }
    let mut kept: String = text.chars().take(room.saturating_sub(1)).collect();
    kept.push('…');
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn the_trust_dialog_at_120_columns() {
        let rows = trust_dialog(
            120,
            Path::new(r"D:\probe\ws"),
            &TrustRoot::Folder,
            false,
            0,
            false,
        );
        assert_eq!(rows.len(), 17);
        assert_eq!(rows[1], rule(120));
        assert_eq!(rows[4], r" D:\probe\ws");
        assert_eq!(
            rows[9],
            " Ryuzi'll be able to read, edit, and execute files here."
        );
        assert_eq!(rows[11], " Security guide");
        assert_eq!(rows[13], " ❯ No, exit");
        assert_eq!(rows[14], "   Yes, I trust this folder");
        assert_eq!(rows[16], " Enter to confirm · Esc to cancel");
    }

    #[test]
    fn project_environment_adds_a_row_above_the_security_guide() {
        let rows = trust_dialog(
            120,
            Path::new(r"D:\probe\ws"),
            &TrustRoot::Folder,
            true,
            1,
            true,
        );
        assert_eq!(
            rows[11],
            " Trusting this folder loads .ryuzi/settings.json (sets environment variables)."
        );
        assert_eq!(rows[12], " Security guide");
        assert_eq!(rows[14], "   No, exit");
        assert_eq!(rows[15], " ❯ Yes, I trust this folder");
        assert_eq!(rows[17], " Press Ctrl-C again to exit");
    }

    #[test]
    fn a_subfolder_of_a_repository_names_the_repository() {
        let root = TrustRoot::Repository(PathBuf::from(r"D:\o\repo"));
        let rows = trust_dialog(120, Path::new(r"D:\o\repo\sub"), &root, false, 0, false);
        assert_eq!(rows.len(), 21);
        assert_eq!(rows[11], " Security guide");
        assert_eq!(rows[12], "");
        assert_eq!(rows[13], " This folder is part of the repository at:");
        assert_eq!(rows[14], " D:/o/repo");
        assert_eq!(
            rows[15],
            " Saying yes trusts that whole repository, including anything added there later, and \
             its settings can run commands."
        );
        assert_eq!(rows[16], "");
        assert_eq!(rows[17], " ❯ No, exit");
        assert_eq!(rows[18], "   Yes, I trust this folder and its repository");
        assert_eq!(rows[20], " Enter to confirm · Esc to cancel");

        let in_root = trust_dialog(120, Path::new(r"D:\o\repo"), &root, false, 0, false);
        let plain = trust_dialog(
            120,
            Path::new(r"D:\o\repo"),
            &TrustRoot::Folder,
            false,
            0,
            false,
        );
        assert_eq!(in_root, plain);
    }

    #[test]
    fn the_home_directory_says_yes_lasts_for_this_session() {
        let rows = trust_dialog(
            120,
            Path::new(r"D:\p\home"),
            &TrustRoot::Home,
            false,
            0,
            false,
        );
        assert_eq!(rows.len(), 17);
        assert_eq!(
            rows[9],
            " Ryuzi'll be able to read, edit, and execute files here. This is your home folder, so \
             Yes lasts for this session only."
        );
        assert_eq!(rows[11], " Security guide");
        assert_eq!(rows[14], "   Yes, I trust this folder");
        let narrow = trust_dialog(
            114,
            Path::new(r"D:\p\home"),
            &TrustRoot::Home,
            false,
            0,
            false,
        );
        assert_eq!(narrow[10], " only.");
    }

    #[test]
    fn the_settings_dialog_wraps_its_path_at_116_characters() {
        let error = SettingsError {
            file: PathBuf::from(format!(r"D:\{}\.ryuzi\settings.json", "x".repeat(112))),
            line: 2,
            column: 1,
        };
        let rows = settings_dialog(120, &error, 2, false);
        assert_eq!(rows.len(), 15);
        assert_eq!(rows[4].chars().count(), 118);
        assert_eq!(rows[5], r"  .ryuzi\settings.json");
        assert_eq!(rows[6], "  └ Invalid or malformed JSON (line 2, column 1)");
        assert_eq!(rows[10], "    1. Fix with Ryuzi");
        assert_eq!(rows[12], "  ❯ 3. Continue without these settings");
        assert_eq!(rows[14], "  Enter to confirm · Esc to cancel");
    }

    #[test]
    fn the_header_shows_a_workspace_in_home_relative_to_it() {
        let home = Path::new(r"D:\p\home");
        assert_eq!(shown_workspace(&home.join("A"), Some(home)), r"~\A");
        assert_eq!(shown_workspace(home, Some(home)), r"D:\p\home");
        assert_eq!(shown_workspace(Path::new(r"D:\ws"), Some(home)), r"D:\ws");
        assert_eq!(shown_workspace(Path::new(r"D:\ws"), None), r"D:\ws");
    }

    #[test]
    fn the_composer_frame() {
        let area = Rect::new(0, 0, 80, 24);
        let mut buf = Buffer::empty(area);
        let workspace = "w".repeat(102);
        Composer {
            workspace: &workspace,
            armed: true,
        }
        .render(area, &mut buf);
        let row = |y: u16| -> String {
            (0..80)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
                .trim_end_matches(' ')
                .to_string()
        };
        assert_eq!(row(1), format!("  █▀▀▄     Ryuzi v{VERSION}"));
        assert_eq!(row(2), "  █▀█");
        assert_eq!(row(3).chars().count(), 76);
        assert!(row(3).ends_with('…'));
        assert_eq!(row(20), rule(80));
        assert_eq!(row(21), "❯\u{a0}");
        assert_eq!(row(22), rule(80));
        assert_eq!(row(23), "  Press Ctrl-C again to exit");
        assert!(buf[(2, 21)].modifier.contains(Modifier::REVERSED));
    }
}
