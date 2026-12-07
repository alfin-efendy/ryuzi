//! What the shell draws: the trust dialog, the invalid settings dialog, the message after a
//! declined trust dialog and the composer in either renderer. Text follows the comparator's with
//! Ryuzi's identity (ADR 0001) and project directory (ADR 0005). Rows that depend on an Active
//! Model are left blank until M2 and M4 (ADR 0018).

use std::path::Path;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;
use unicode_segmentation::UnicodeSegmentation;

use super::draft::{self, Draft};
use super::menu::Menu;
use super::wrap;
use crate::domain::workspace::{SettingsError, TrustRoot};

pub const PRODUCT: &str = "Ryuzi";
pub const COMMAND: &str = "ryuzi";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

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

/// The notice on stderr when a fullscreen start failed and this launch uses the classic
/// renderer. The terminal wraps it.
pub fn strike_notice() -> String {
    format!(
        "{PRODUCT}'s fullscreen renderer didn't finish starting last time on this machine, so this \
         launch is using the classic renderer. It will try fullscreen again next launch; /tui \
         classic keeps the classic renderer."
    )
}

/// The notice on stderr when a second failed start turned the fullscreen renderer off.
pub fn tripped_notice() -> String {
    format!(
        "{PRODUCT}'s fullscreen renderer has repeatedly failed to start on this machine, so it \
         has been turned off here. Run /tui fullscreen to try it again (this also resets after \
         an update)."
    )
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

/// The composer's header rows: beside the logo and its gap (11 cells), a text column of the
/// remaining cells holds the product and version wrapped at spaces, the label row (blank until
/// M2, ADR 0018) and the Workspace cut to max(width - 15, 20) cells, broken by cells to the
/// column when narrower. The logo's three rows stand beside the middle text rows, the first at
/// row (n - 2) / 2 of n (fixtures/terminal/header-path-overflow.json, composer-narrow-widths.json,
/// widths-below-40.json); at 40 columns and wider that is three rows.
fn header(width: usize, workspace: &str) -> Vec<String> {
    let gap = LOGO[0].chars().count() + 1;
    let column = width.saturating_sub(gap).max(1);
    let mut rows = wrap::words(&format!("{PRODUCT} v{VERSION}"), column);
    rows.push(String::new());
    rows.extend(break_cells(
        &cut(workspace, width.saturating_sub(15).max(20)),
        column,
    ));
    let first_logo = (rows.len() - 2) / 2;
    rows.iter()
        .enumerate()
        .map(|(index, text)| {
            let logo = match index.checked_sub(first_logo) {
                Some(logo) if logo < LOGO.len() => LOGO[logo].to_owned(),
                _ => " ".repeat(gap - 1),
            };
            format!("{logo} {text}").trim_end().to_owned()
        })
        .collect()
}

/// The cells a grapheme takes in the header: two for an emoji sequence with a zero-width joiner
/// or a skin-tone modifier, else the sum of its characters' cells
/// (fixtures/terminal/header-emoji-and-combining-paths-120x40.json).
fn grapheme_cells(grapheme: &str) -> usize {
    let joined = grapheme
        .chars()
        .any(|c| c == '\u{200d}' || ('\u{1f3fb}'..='\u{1f3ff}').contains(&c));
    match joined {
        true => 2,
        false => cells(grapheme),
    }
}

/// `text` broken into rows of at most `width` cells, by whole graphemes.
fn break_cells(text: &str, width: usize) -> Vec<String> {
    let mut rows = vec![String::new()];
    let mut used = 0;
    for grapheme in text.graphemes(true) {
        let length = grapheme_cells(grapheme);
        if used > 0 && used + length > width {
            rows.push(String::new());
            used = 0;
        }
        rows.last_mut().expect("a row").push_str(grapheme);
        used += length;
    }
    rows
}

/// The cells the draft's text wraps at on a screen `width` columns wide: two for the prompt or
/// indent and two free at the right.
pub fn text_width(width: usize) -> usize {
    width.saturating_sub(4).max(1)
}

/// Whether the fullscreen frame keeps its footer row: while the frame with it, that is the
/// notice row, two rules, the draft's rows and the footer row, takes at most half the screen
/// (fixtures/terminal/paste-threshold-short-screens.json: no footer row at 9 and 8 rows, nor when
/// three draft rows fill 12 rows or two fill 11).
fn has_footer_row(draft_rows: usize, height: usize) -> bool {
    2 * (draft_rows + 4) <= height
}

/// The draft as drawn: its rows, the first after '❯' and a no-break space and the others
/// indented by two spaces, and the drawn cursor's row and cell column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftView {
    pub rows: Vec<String>,
    pub cursor: (usize, usize),
    /// The label of the rule above the draft while it shows a history entry.
    pub history: Option<String>,
}

impl DraftView {
    pub fn new(draft: &Draft, width: usize) -> DraftView {
        let rows = draft.rows(text_width(width));
        let (row, column) = draft.position(&rows);
        let rows = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let prompt = if index == 0 { "❯\u{a0}" } else { "  " };
                format!("{prompt}{}", draft.row_text(*row))
            })
            .collect();
        DraftView {
            rows,
            cursor: (row, column + 2),
            history: None,
        }
    }

    /// The view with `label` in the rule above it, as '─── History 1/1 ' and the rest of the
    /// rule (fixtures/terminal/composer-keys-queued-120x40.json).
    pub fn with_history(mut self, label: Option<String>) -> DraftView {
        self.history = label;
        self
    }

    /// The view with a command's argument `hint` one cell after the drawn cursor, at the end of
    /// a one-row draft (fixtures/discovery/filter-and-help.json).
    pub fn with_hint(mut self, hint: Option<String>) -> DraftView {
        if let (Some(hint), [row]) = (hint, self.rows.as_mut_slice()) {
            row.push(' ');
            row.push_str(&hint);
        }
        self
    }
}

/// The glyph and space before a notice in the transcript.
const NOTICE: &str = "∷ ";

/// An entry of the transcript above the composer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A notice, drawn after [`NOTICE`] (fixtures/discovery/unknown-command.json).
    Notice(String),
    /// A row drawn as it is.
    Row(String),
    /// Rows drawn as they are, with no blank row between them.
    Rows(Vec<String>),
}

impl Entry {
    /// The entry's rows on a screen `width` columns wide. A notice's text wraps as the
    /// comparator wraps it, in a column [`NOTICE_MARGIN`] cells narrower than the screen that
    /// starts after the glyph's two cells.
    pub fn rows(&self, width: usize) -> Vec<String> {
        match self {
            Entry::Notice(text) => wrap::hard(text, width.saturating_sub(NOTICE_MARGIN))
                .into_iter()
                .enumerate()
                .map(|(index, row)| match index {
                    0 => format!("{NOTICE}{row}"),
                    _ => format!("  {row}"),
                })
                .collect(),
            Entry::Row(row) => vec![row.clone()],
            Entry::Rows(rows) => rows.clone(),
        }
    }
}

/// The command echoed after '❯' and an ordinary space, and the result of /tui naming the
/// renderer that is running, after '⎿', a space and a no-break space
/// (fixtures/terminal/tui-noops-120x40.json).
pub fn already_using(command: &str, renderer: &str) -> Entry {
    Entry::Rows(vec![
        format!("❯ {command}"),
        format!("  ⎿ \u{a0}Already using the {renderer} renderer."),
    ])
}

/// The rule above the draft, with the history label when it has one.
fn upper_rule(width: usize, label: Option<&str>) -> String {
    match label {
        Some(label) => {
            let head = format!("{RULE}{RULE}{RULE} {label} ");
            format!("{head}{}", rule(width.saturating_sub(cells(&head))))
        }
        None => rule(width),
    }
}

/// How much narrower than the screen a notice's text column is (evidence 72a1d676, long80 and
/// long120).
const NOTICE_MARGIN: usize = 10;

/// What the composer shows: the Workspace, a message under the header, the transcript, the
/// draft, the open list, the notice on the right and the hint on the left of the footer row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame<'a> {
    pub workspace: &'a str,
    pub message: Option<&'static str>,
    pub transcript: &'a [Entry],
    pub draft: DraftView,
    pub menu: Option<Menu>,
    pub notice: Option<String>,
    pub footer: Option<&'static str>,
}

/// The message under the header after /tui fullscreen.
pub const FULLSCREEN_ON: &str =
    "  ✔ Using flicker-free rendering · if you want to go back, use /tui classic";
/// The message under the header after /tui classic.
pub const CLASSIC_ON: &str = "  Switched back to the classic renderer";

/// The fullscreen renderer's frame: the header from row 1, the message in row 5 and the
/// transcript from row 6 (fixtures/discovery/unknown-command.json), a blank row and an entry
/// each, below the message when there is one;
/// at the bottom the footer row, when [`has_footer_row`], a rule, the draft growing upward, a
/// rule, and above it the open list, ending on the notice row, or else the notice, whose text
/// ends two cells before the right edge. Once everything above the notice row does not fit, it shows the end of it, the
/// header scrolled away first; an open list does not move it, and hides the rows it covers and
/// the row above it.
impl Widget for &Frame<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let width = usize::from(area.width);
        let mut put = |row: usize, text: &str| {
            if let Ok(row) = u16::try_from(row) {
                if row < area.height {
                    buf.set_stringn(area.x, area.y + row, text, width, Style::default());
                }
            }
        };
        let mut above = vec![String::new()];
        above.extend(header(width, self.workspace));
        above.push(String::new());
        above.extend(self.message.map(String::from));
        for entry in self.transcript {
            above.push(String::new());
            above.extend(entry.rows(width));
        }
        let height = usize::from(area.height);
        let rows = &self.draft.rows;
        let footer_row = has_footer_row(rows.len(), height);
        let lower = height.saturating_sub(usize::from(footer_row) + 1);
        let Some(top) = lower.checked_sub(rows.len()) else {
            for (row, text) in above.iter().enumerate() {
                put(row, text);
            }
            return;
        };
        for (index, text) in rows.iter().enumerate() {
            put(top + index, text);
        }
        put(lower, &rule(width));
        if let Some(rule_row) = top.checked_sub(1) {
            put(rule_row, &upper_rule(width, self.draft.history.as_deref()));
        }
        // The open list, ending on the notice row, and its first row.
        let list = match (&self.menu, top.checked_sub(2)) {
            (Some(menu), Some(bottom)) => {
                let rows = menu.fullscreen(width);
                let from = (bottom + 1).saturating_sub(rows.len());
                Some((from, rows))
            }
            _ => None,
        };
        let room = top.saturating_sub(2);
        let skipped = above.len().saturating_sub(room);
        let end = list
            .as_ref()
            .map_or(room, |(from, _)| from.saturating_sub(1).min(room));
        for (row, text) in (0..end).zip(&above[skipped..]) {
            put(row, text);
        }
        match (list, top.checked_sub(2)) {
            (Some((from, rows)), _) => {
                for (row, text) in (from..).zip(&rows) {
                    put(row, text);
                }
            }
            (None, Some(row)) => {
                if let Some(notice) = &self.notice {
                    put(row, &ending_at(notice, width.saturating_sub(2)));
                }
            }
            _ => {}
        }
        if let (true, Some(footer)) = (footer_row, self.footer) {
            put(height - 1, footer);
        }
        let (row, column) = self.draft.cursor;
        let at = (u16::try_from(column), u16::try_from(top + row));
        if let (Ok(x), Ok(y)) = at {
            if let Some(cell) = buf.cell_mut((area.x + x, area.y + y)) {
                cell.set_style(Style::default().add_modifier(Modifier::REVERSED));
            }
        }
    }
}

/// The classic renderer's rows printed once above its frame: the header, then the message, if
/// any, between blank rows.
pub fn classic_header(width: usize, workspace: &str, message: Option<&str>) -> Vec<String> {
    let mut rows = header(width, workspace);
    rows.push(String::new());
    if let Some(message) = message {
        rows.push(message.into());
        rows.push(String::new());
    }
    rows.push(String::new());
    rows
}

/// The rows a command submitted in the classic renderer leaves above its composer: the command
/// after '❯' and an ordinary space, a blank row, the row of the comparator's spinner and a blank
/// row (fixtures/terminal/exit-paths.json). The comparator's spinner runs there while it relaunches
/// itself for /tui fullscreen; Ryuzi switches in its own process, so the row stays blank.
pub fn echo(command: &str) -> [String; 4] {
    [
        format!("❯ {command}"),
        String::new(),
        String::new(),
        String::new(),
    ]
}

/// The classic renderer's frame on a screen `width` columns wide and `height` rows high, drawn
/// inline below its header: a rule, the draft growing downward with its cursor cell in inverse
/// video, a rule, and the open list, or else the footer row, whose notice ends two cells before
/// the right edge.
pub fn classic_frame(width: usize, height: usize, frame: &Frame) -> Vec<String> {
    let mut rows = vec![upper_rule(width, frame.draft.history.as_deref())];
    let (cursor_row, cursor_column) = frame.draft.cursor;
    for (index, text) in frame.draft.rows.iter().enumerate() {
        rows.push(match index == cursor_row {
            true => inverse_at(text, cursor_column),
            false => text.clone(),
        });
    }
    rows.push(rule(width));
    if let Some(menu) = &frame.menu {
        rows.extend(menu.classic(width, height));
        return rows;
    }
    let left = frame.footer.unwrap_or_default();
    let footer = match &frame.notice {
        Some(notice) => {
            let used = cells(left) + cells(notice);
            match width.saturating_sub(2).checked_sub(used) {
                Some(pad) => format!("{left}{}{notice}", " ".repeat(pad)),
                None => left.to_owned(),
            }
        }
        None => left.to_owned(),
    };
    rows.push(footer);
    rows
}

/// `text` with the character at cell `column` in inverse video, or an inverse space after it.
fn inverse_at(text: &str, column: usize) -> String {
    let mut used = 0;
    for (at, c) in text.char_indices() {
        if used >= column {
            let after = at + c.len_utf8();
            return format!("{}\x1b[7m{c}\x1b[27m{}", &text[..at], &text[after..]);
        }
        used += draft::cells(c);
    }
    format!("{text}\x1b[7m \x1b[27m")
}

/// `text` right-aligned to end at cell `end`.
fn ending_at(text: &str, end: usize) -> String {
    format!("{}{text}", " ".repeat(end.saturating_sub(cells(text))))
}

fn cells(text: &str) -> usize {
    text.chars().map(draft::cells).sum()
}
fn rule(width: usize) -> String {
    std::iter::repeat_n(RULE, width).collect()
}

/// `text` in at most `room` cells: whole when it fits, else the whole graphemes that fit in
/// `room - 1` cells and '…'. Spaces are kept as they are
/// (fixtures/terminal/header-wide-and-space-paths-120x40.json).
fn cut(text: &str, room: usize) -> String {
    let graphemes: Vec<&str> = text.graphemes(true).collect();
    if graphemes.iter().map(|g| grapheme_cells(g)).sum::<usize>() <= room {
        return text.into();
    }
    let mut kept = String::new();
    let mut used = 0;
    for grapheme in graphemes {
        used += grapheme_cells(grapheme);
        if used > room.saturating_sub(1) {
            break;
        }
        kept.push_str(grapheme);
    }
    kept.push('…');
    kept
}

#[cfg(test)]
mod tests {
    use super::super::menu::Item;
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
    fn the_no_op_result_follows_its_marker_with_a_space_and_a_no_break_space() {
        // fixtures/terminal/tui-noops-120x40.json
        let rows = already_using("/tui fullscreen", "fullscreen").rows(120);
        assert_eq!(rows[0], "❯ /tui fullscreen");
        assert_eq!(rows[1], "  ⎿ \u{a0}Already using the fullscreen renderer.");
    }

    #[test]
    fn the_header_cuts_a_path_by_grapheme_and_cell() {
        // fixtures/terminal/header-wide-and-space-paths-120x40.json and
        // header-emoji-and-combining-paths-120x40.json: at most 105 cells, else whole graphemes
        // in 104 cells and '…'; a wide character crossing the limit is dropped whole.
        let narrow = "D".repeat(39);
        let rows = header(120, &format!("{narrow}{}", "漢".repeat(40)));
        assert_eq!(rows[2], format!("{} {narrow}{}…", LOGO[2], "漢".repeat(32)));
        let woman = "\u{1f469}\u{200d}\u{1f4bb}";
        let rows = header(120, &format!("{}{}", "D".repeat(41), woman.repeat(35)));
        assert_eq!(
            rows[2],
            format!("{} {}{}…", LOGO[2], "D".repeat(41), woman.repeat(31))
        );
        let acute = "e\u{301}";
        let rows = header(120, &format!("{}{}", "D".repeat(43), acute.repeat(70)));
        assert_eq!(
            rows[2],
            format!("{} {}{}…", LOGO[2], "D".repeat(43), acute.repeat(61))
        );
        let short = format!("D:\\ws-{woman} {acute} \u{1f1ef}\u{1f1f5} \u{1f44d}\u{1f3fd}");
        assert_eq!(header(120, &short)[2], format!("{} {short}", LOGO[2]));
    }

    #[test]
    fn below_40_columns_the_header_wraps_its_text_beside_the_logo() {
        // fixtures/terminal/widths-below-40.json: a text column of columns - 11 cells, the path
        // cut to 20 cells and broken to the column, the logo beside the middle rows.
        let path = format!("D:\\{}", "p".repeat(40));
        let pad = " ".repeat(11);
        assert_eq!(
            header(20, &path),
            [
                format!("{pad}{PRODUCT}"),
                format!("{pad}v{VERSION}"),
                LOGO[0].trim_end().to_owned(),
                format!("{} D:\\pppppp", LOGO[1]),
                format!("{} ppppppppp", LOGO[2]),
                format!("{pad}p…"),
            ]
        );
        assert_eq!(
            header(30, &path),
            [
                format!("{pad}{PRODUCT} v{VERSION}"),
                LOGO[0].trim_end().to_owned(),
                format!("{} D:\\pppppppppppppppp", LOGO[1]),
                format!("{} …", LOGO[2]),
            ]
        );
    }

    #[test]
    fn the_header_shows_a_workspace_in_home_relative_to_it() {
        let home = Path::new(r"D:\p\home");
        assert_eq!(shown_workspace(&home.join("A"), Some(home)), r"~\A");
        assert_eq!(shown_workspace(home, Some(home)), r"D:\p\home");
        assert_eq!(shown_workspace(Path::new(r"D:\ws"), Some(home)), r"D:\ws");
        assert_eq!(shown_workspace(Path::new(r"D:\ws"), None), r"D:\ws");
    }

    fn draft(text: &str) -> Draft {
        let mut draft = Draft::default();
        draft.insert(text);
        draft
    }

    #[test]
    fn the_fullscreen_frame() {
        let area = Rect::new(0, 0, 80, 24);
        let mut buf = Buffer::empty(area);
        let workspace = "w".repeat(102);
        let frame = Frame {
            workspace: &workspace,
            message: None,
            transcript: &[],
            menu: None,
            draft: DraftView::new(&draft("one\ntwo"), 80),
            notice: Some("ctrl+g to edit in Notepad".into()),
            footer: Some("  Press Ctrl-C again to exit"),
        };
        (&frame).render(area, &mut buf);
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
        assert_eq!(
            row(18),
            format!("{}ctrl+g to edit in Notepad", " ".repeat(53))
        );
        assert_eq!(row(19), rule(80));
        assert_eq!(row(20), "❯\u{a0}one");
        assert_eq!(row(21), "  two");
        assert_eq!(row(22), rule(80));
        assert_eq!(row(23), "  Press Ctrl-C again to exit");
        assert!(buf[(5, 21)].modifier.contains(Modifier::REVERSED));
    }

    #[test]
    fn a_frame_on_a_short_screen_leaves_out_its_footer_row() {
        // fixtures/terminal/paste-threshold-short-screens.json: no footer row at 9 and 8 rows,
        // nor when three draft lines fill 12 rows or two fill 11; the lower rule is then the
        // last row.
        let cases = [
            (12, "a", true),
            (12, "a\nb", true),
            (12, "a\nb\nc", false),
            (11, "a", true),
            (11, "a\nb", false),
            (10, "a", true),
            (9, "a", false),
            (8, "a", false),
        ];
        for (rows, text, footer) in cases {
            let area = Rect::new(0, 0, 120, rows);
            let mut buf = Buffer::empty(area);
            let frame = Frame {
                workspace: "w",
                message: None,
                transcript: &[],
                menu: None,
                draft: DraftView::new(&draft(text), 120),
                notice: None,
                footer: Some("  Press Ctrl-C again to exit"),
            };
            (&frame).render(area, &mut buf);
            let row = |y: u16| -> String {
                (0..120)
                    .map(|x| buf[(x, y)].symbol().to_string())
                    .collect::<String>()
                    .trim_end_matches(' ')
                    .to_string()
            };
            let lines = u16::try_from(text.lines().count()).unwrap();
            let lower = if footer { rows - 2 } else { rows - 1 };
            let context = format!("{rows} rows, {lines} lines");
            assert_eq!(row(lower), rule(120), "{context}");
            assert_eq!(row(lower - lines - 1), rule(120), "{context}");
            assert_eq!(row(lower - lines), "❯\u{a0}a", "{context}");
            if footer {
                assert_eq!(row(rows - 1), "  Press Ctrl-C again to exit", "{context}");
            }
        }
    }

    #[test]
    fn an_open_list_hides_the_transcript_rows_it_covers_and_the_row_above() {
        // The comparator at 80x24 keeps the transcript where the closed composer has it
        // (evidence 53c4d5d6, ov80 and ov80x7).
        let area = Rect::new(0, 0, 80, 24);
        let mut buf = Buffer::empty(area);
        let mut transcript: Vec<Entry> = (1..=6).map(|n| Entry::Row(format!("e{n}"))).collect();
        transcript.push(Entry::Row("x".repeat(79)));
        let menu = Menu::Commands {
            items: ["/a", "/b", "/c"]
                .iter()
                .map(|label| Item {
                    label: (*label).into(),
                    description: "d".into(),
                })
                .collect(),
            selected: Some(0),
            column: 10,
        };
        let rows = menu.fullscreen(80);
        assert_eq!(rows.len(), 3);
        let frame = Frame {
            workspace: "w",
            message: None,
            transcript: &transcript,
            menu: Some(menu),
            draft: DraftView::new(&draft("/"), 80),
            notice: None,
            footer: None,
        };
        (&frame).render(area, &mut buf);
        let row = |y: u16| -> String {
            (0..80)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
                .trim_end_matches(' ')
                .to_string()
        };
        assert_eq!(row(6), "e1");
        assert_eq!(row(14), "e5");
        assert_eq!(row(15), "");
        assert_eq!(row(16), "");
        assert_eq!(row(17), rows[0].trim_end());
        assert_eq!(row(19), rows[2].trim_end());
        assert_eq!(row(20), rule(80));
        assert_eq!(row(21), "❯\u{a0}/");
    }

    #[test]
    fn a_transcript_taller_than_the_screen_scrolls_the_header_away() {
        // The comparator at 80x24 (evidence 53c4d5d6, ov80x7 and ov80x9): a blank row before
        // each entry, and everything above the notice row scrolls once it is full.
        let area = Rect::new(0, 0, 80, 24);
        let shown = |count: usize| {
            let mut buf = Buffer::empty(area);
            let transcript: Vec<Entry> = (1..=count).map(|n| Entry::Row(format!("e{n}"))).collect();
            let frame = Frame {
                workspace: "w",
                message: None,
                transcript: &transcript,
                menu: None,
                draft: DraftView::new(&draft(""), 80),
                notice: None,
                footer: None,
            };
            (&frame).render(area, &mut buf);
            (0..20)
                .map(|y| {
                    (0..80)
                        .map(|x| buf[(x, y)].symbol().to_string())
                        .collect::<String>()
                        .trim_end_matches(' ')
                        .to_string()
                })
                .collect::<Vec<String>>()
        };
        let seven = shown(7);
        assert_eq!(seven[1], format!("  █▀▀▄     Ryuzi v{VERSION}"));
        assert_eq!(seven[6], "e1");
        assert_eq!(seven[18], "e7");
        assert_eq!(seven[19], "");
        let eight = shown(8);
        assert_eq!(eight[0], "  █▀█");
        assert_eq!(eight[1], "  ▀  ▀     w");
        assert_eq!(eight[4], "e1");
        assert_eq!(eight[18], "e8");
        let nine = shown(9);
        assert_eq!(nine[0], "");
        assert_eq!(nine[2], "e1");
        assert_eq!(nine[18], "e9");
    }

    #[test]
    fn a_notice_wraps_ten_cells_short_of_the_width_two_cells_in() {
        // The comparator's notices at 80 and 120 columns (evidence 72a1d676, long80 and
        // long120).
        let args = Entry::Notice(
            "Args from unknown skill: this is a fairly long argument list that keeps going well \
             past the right edge of the screen"
                .into(),
        );
        assert_eq!(
            args.rows(80),
            [
                "∷ Args from unknown skill: this is a fairly long argument list that ",
                "  keeps going well past the right edge of the screen"
            ]
        );
        assert_eq!(args.rows(120)[1], "  screen");
        let name = Entry::Notice(format!("Unknown command: /{}-tail", "x".repeat(70)));
        assert_eq!(
            name.rows(80),
            [
                format!("∷ Unknown command: /{}", "x".repeat(52)),
                format!("  {}-tail", "x".repeat(18))
            ]
        );
        assert_eq!(name.rows(120).len(), 1);
        let row = Entry::Row("❯ Commands are in the form /command [args]".into());
        assert_eq!(row.rows(20).len(), 1);
    }

    #[test]
    fn wrapped_notices_take_their_rows_in_the_transcript() {
        // long80 after its last notice: rows 6, 8-9, 11-12, 14 and 16-17.
        let area = Rect::new(0, 0, 80, 24);
        let mut buf = Buffer::empty(area);
        let transcript = [
            "Unknown command: /nosuch".to_string(),
            "Args from unknown skill: this is a fairly long argument list that keeps going well \
             past the right edge of the screen"
                .into(),
            format!("Unknown command: /{}-tail", "x".repeat(70)),
            "Unknown command: /hlep. Did you mean /help?".into(),
            "Args from unknown skill: with some words after a near miss so that the suggestion \
             and the arguments both run long"
                .into(),
        ]
        .map(Entry::Notice);
        let frame = Frame {
            workspace: "w",
            message: None,
            transcript: &transcript,
            menu: None,
            draft: DraftView::new(&draft(""), 80),
            notice: None,
            footer: None,
        };
        (&frame).render(area, &mut buf);
        let row = |y: u16| -> String {
            (0..80)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
                .trim_end_matches(' ')
                .to_string()
        };
        assert_eq!(row(6), "∷ Unknown command: /nosuch");
        assert_eq!(
            row(8),
            "∷ Args from unknown skill: this is a fairly long argument list that"
        );
        assert_eq!(
            row(9),
            "  keeps going well past the right edge of the screen"
        );
        assert_eq!(row(10), "");
        assert_eq!(row(12), format!("  {}-tail", "x".repeat(18)));
        assert_eq!(row(14), "∷ Unknown command: /hlep. Did you mean /help?");
        assert_eq!(
            row(16),
            "∷ Args from unknown skill: with some words after a near miss so that the"
        );
        assert_eq!(row(17), "  suggestion and the arguments both run long");
        assert_eq!(row(18), "");
    }

    #[test]
    fn the_classic_frame() {
        let frame = Frame {
            workspace: r"D:\ws",
            message: None,
            transcript: &[],
            menu: None,
            draft: DraftView::new(&draft("漢字 one"), 40),
            notice: Some("esc again to clear".into()),
            footer: None,
        };
        assert_eq!(
            classic_header(40, frame.workspace, Some(CLASSIC_ON))[3..],
            ["", CLASSIC_ON, "", ""]
        );
        let rows = classic_frame(40, 24, &frame);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0], rule(40));
        assert_eq!(rows[1], "❯\u{a0}漢字 one\x1b[7m \x1b[27m");
        assert_eq!(rows[3], format!("{}esc again to clear", " ".repeat(20)));
        let mut moved = draft("漢字 one");
        moved.home(text_width(40));
        let frame = Frame {
            draft: DraftView::new(&moved, 40),
            notice: None,
            footer: Some("  Press Ctrl-C again to exit"),
            ..frame
        };
        let rows = classic_frame(40, 24, &frame);
        assert_eq!(rows[1], "❯\u{a0}\x1b[7m漢\x1b[27m字 one");
        assert_eq!(rows[3], "  Press Ctrl-C again to exit");
    }

    #[test]
    fn a_submitted_command_is_echoed_after_an_ordinary_space() {
        assert_eq!(
            echo("/tui fullscreen"),
            ["❯ /tui fullscreen", "", "", ""].map(String::from)
        );
    }
}
