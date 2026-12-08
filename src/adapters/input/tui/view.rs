//! What the shell draws: the trust dialog, the invalid settings dialog, the message after a
//! declined trust dialog and the composer in either renderer. Text follows the comparator's with
//! Ryuzi's identity (ADR 0001) and project directory (ADR 0005). Rows that depend on an Active
//! Model are left blank until M2 and M4 (ADR 0018).

use std::path::Path;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

use super::draft::{self, Draft};
use super::menu::Menu;
use super::wrap;
use crate::application::chat::Billing;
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

/// The environment key dialog's rows, from the blank row above its rule to its footer, as the
/// comparator draws it at a relaunch (fixtures/access/api-key-approval-relaunch-120x40.json):
/// the key by its variable, the comparator's 'sk-ant-...' and its last characters `tail`. `focus`
/// is 0 for Yes and 1 for No.
pub fn api_key_dialog(
    width: usize,
    variable: &str,
    tail: &str,
    focus: usize,
    armed: bool,
) -> Vec<String> {
    let marker = |index| if index == focus { "❯ " } else { "  " };
    vec![
        String::new(),
        rule(width),
        "  Detected a custom API key in your environment".into(),
        String::new(),
        format!("  {variable}: sk-ant-...{tail}"),
        String::new(),
        "  Do you want to use this API key?".into(),
        String::new(),
        format!("  {}Yes", marker(0)),
        format!("  {}No (recommended)", marker(1)),
        String::new(),
        format!("  {}", if armed { CTRL_C_HINT } else { FOOTER }),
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

/// The composer's header rows: the logo with the product and version, the logo with the Active
/// Model's label, if any, and the logo with the Workspace, cut to leave four columns free, with a
/// final '…' when cut.
fn header(width: usize, workspace: &str, model: Option<&str>) -> [String; 3] {
    let room = width.saturating_sub(4 + LOGO[2].chars().count() + 1);
    [
        format!("{} {PRODUCT} v{VERSION}", LOGO[0]),
        match model {
            Some(model) => format!("{} {}", LOGO[1], cut(model, room)),
            None => LOGO[1].trim_end().to_string(),
        },
        format!("{} {}", LOGO[2], cut(workspace, room)),
    ]
}

/// Header row 2's label: the Active Model's ID unchanged (ADR 0001) and the billing label of its
/// credential (fixtures/terminal/model-origin-display.json).
pub fn model_label(id: &str, billing: &str) -> String {
    format!("{id} · {billing}")
}

/// How the header names the way a credential is billed: the comparator's label for an API key
/// (fixtures/terminal/model-origin-display.json).
pub fn billing(billing: Billing) -> &'static str {
    match billing {
        Billing::ApiUsage => "API Usage Billing",
    }
}

/// The cells the draft's text wraps at on a screen `width` columns wide: two for the prompt or
/// indent and two free at the right.
pub fn text_width(width: usize) -> usize {
    width.saturating_sub(4).max(1)
}

/// The draft as drawn: its rows, the first after '❯' and a no-break space and the others
/// indented by two spaces, and the drawn cursor's row and cell column.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DraftView {
    pub rows: Vec<String>,
    pub cursor: (usize, usize),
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
        }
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
    /// A submitted prompt or command line, after '❯' and an ordinary space, and the rows of its
    /// result under it, the first after '⎿', a space and a no-break space
    /// (fixtures/selection/env-model-120x40.json), the others five cells in. Each result row
    /// wraps as a notice does, in a column that starts [`RESULT_INDENT`] cells in and ends at the
    /// right edge (fixtures/selection/effort-command-120x40.json rows 14-15 and 27-28).
    Submitted { line: String, result: Vec<String> },
    /// A reply's text: '● ' before its first row and two spaces before the others
    /// (fixtures/terminal/stream-two-chunks-120x40.json).
    Reply(String),
}

impl Entry {
    /// The entry's rows on a screen `width` columns wide. A notice's text wraps as the
    /// comparator wraps it, in a column [`NOTICE_MARGIN`] cells narrower than the screen that
    /// starts after the glyph's two cells; a result row wraps the same way five cells in, up to
    /// the right edge. A reply wraps at words two cells in.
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
            Entry::Submitted { line, result } => {
                let echo = line
                    .split('\n')
                    .enumerate()
                    .map(|(index, row)| match index {
                        0 => format!("❯ {row}"),
                        _ => format!("  {row}"),
                    });
                let result = result
                    .iter()
                    .flat_map(|row| wrap::hard(row, width.saturating_sub(RESULT_INDENT)))
                    .enumerate()
                    .map(|(index, row)| match index {
                        0 => format!("  ⎿ \u{a0}{row}"),
                        _ => format!("     {row}"),
                    });
                echo.chain(result).collect()
            }
            Entry::Reply(text) => text
                .split('\n')
                .flat_map(|line| match line.is_empty() {
                    true => vec![String::new()],
                    false => wrap::words(line, width.saturating_sub(2).max(1)),
                })
                .enumerate()
                .map(|(index, row)| match index {
                    0 => format!("● {row}"),
                    _ => format!("  {row}"),
                })
                .collect(),
        }
    }
}

/// How much narrower than the screen a notice's text column is (evidence 72a1d676, long80 and
/// long120).
const NOTICE_MARGIN: usize = 10;

/// The cells before a result's text: '  ⎿ ' and a no-break space, or five spaces.
const RESULT_INDENT: usize = 5;

/// What the composer shows: the Workspace, a message under the header, the transcript, the
/// draft, the open list, the notice on the right and the hint on the left of the footer row; and
/// the conversation's parts: the Active Model's label on header row 2, the notice under the
/// header at start, the spinner of a running Turn, the consent panel that takes the composer's
/// place, and whether the detailed transcript (Ctrl+O) replaces the composer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Frame<'a> {
    pub workspace: &'a str,
    pub message: Option<&'static str>,
    pub transcript: &'a [Entry],
    pub draft: DraftView,
    pub menu: Option<Menu>,
    pub notice: Option<String>,
    pub footer: Option<&'static str>,
    pub model: Option<String>,
    pub startup: Option<String>,
    pub spinner: Option<String>,
    pub panel: Option<Vec<String>>,
    pub detailed: bool,
}

/// The glyph and space before each row of a notice under the header
/// (evidence 9073b279-a8ab-44a8-8a15-b92411b8c6d4, a-project-haiku).
const STARTUP: &str = "▎ ";

/// The footer of the detailed transcript, as far as Ryuzi offers its keys.
pub const DETAILED_FOOTER: &str = "  Showing detailed transcript · ctrl+o to toggle";

/// The message under the header after /tui fullscreen.
pub const FULLSCREEN_ON: &str =
    "  ✔ Using flicker-free rendering · if you want to go back, use /tui classic";
/// The message under the header after /tui classic.
pub const CLASSIC_ON: &str = "  Switched back to the classic renderer";

/// The fullscreen renderer's frame: the header from row 1, the message in row 5 and the
/// transcript from row 6 (fixtures/discovery/unknown-command.json), a blank row and an entry
/// each, below the message when there is one;
/// at the bottom the footer row, a rule, the draft growing upward, a rule, and above it the open
/// list, ending on the notice row, or else the notice, whose text ends two cells before the
/// right edge. Once everything above the notice row does not fit, it shows the end of it, the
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
        let above = self.above(width);
        let height = usize::from(area.height);
        // The consent panel takes the place of the composer and its footer; the detailed
        // transcript leaves only the lower rule and its own footer.
        let bottom = match (&self.panel, self.detailed) {
            (Some(panel), _) => Some(panel.clone()),
            (None, true) => Some(vec![rule(width), DETAILED_FOOTER.to_owned()]),
            (None, false) => None,
        };
        if let Some(bottom) = bottom {
            let top = height.saturating_sub(bottom.len());
            let skipped = above.len().saturating_sub(top);
            for (row, text) in above[skipped..].iter().enumerate() {
                put(row, text);
            }
            for (index, text) in bottom.iter().enumerate() {
                put(top + index, text);
            }
            return;
        }
        let rows = &self.draft.rows;
        let Some(top) = height.checked_sub(2 + rows.len()) else {
            for (row, text) in above.iter().enumerate() {
                put(row, text);
            }
            return;
        };
        for (index, text) in rows.iter().enumerate() {
            put(top + index, text);
        }
        put(height - 2, &rule(width));
        if let Some(rule_row) = top.checked_sub(1) {
            put(rule_row, &rule(width));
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
        // A running Turn's spinner takes the row above the notice row.
        let room = top.saturating_sub(2 + usize::from(self.spinner.is_some()));
        let skipped = above.len().saturating_sub(room);
        if let (Some(spinner), Some(row)) = (&self.spinner, top.checked_sub(3)) {
            put(row, spinner);
        }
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
        if let Some(footer) = self.footer {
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

impl Frame<'_> {
    /// The rows above the composer: a blank row, the header, a blank row, the message, the notice
    /// under the header, and each transcript entry after a blank row.
    fn above(&self, width: usize) -> Vec<String> {
        let mut above = vec![String::new()];
        above.extend(header(width, self.workspace, self.model.as_deref()));
        above.push(String::new());
        above.extend(self.message.map(String::from));
        above.extend(startup_rows(self.startup.as_deref(), width));
        for entry in self.transcript {
            above.push(String::new());
            above.extend(entry.rows(width));
        }
        above
    }
}

/// The notice under the header, each row after [`STARTUP`].
fn startup_rows(startup: Option<&str>, width: usize) -> Vec<String> {
    let Some(text) = startup else {
        return Vec::new();
    };
    wrap::words(text, text_width(width))
        .into_iter()
        .map(|row| format!("{STARTUP}{row}"))
        .collect()
}

/// The classic renderer's rows printed once above its frame: the header, then the message, if
/// any, between blank rows, and the notice under the header.
pub fn classic_header(
    width: usize,
    workspace: &str,
    message: Option<&str>,
    model: Option<&str>,
    startup: Option<&str>,
) -> Vec<String> {
    let mut rows: Vec<String> = header(width, workspace, model).into();
    rows.push(String::new());
    if let Some(message) = message {
        rows.push(message.into());
        rows.push(String::new());
    }
    let startup = startup_rows(startup, width);
    if !startup.is_empty() {
        rows.extend(startup);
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
/// the right edge. The consent panel takes the frame's place, and a running Turn's spinner and a
/// blank row come before it.
pub fn classic_frame(width: usize, height: usize, frame: &Frame) -> Vec<String> {
    if let Some(panel) = &frame.panel {
        return panel.clone();
    }
    let mut rows = Vec::new();
    if let Some(spinner) = &frame.spinner {
        rows.push(spinner.clone());
        rows.push(String::new());
    }
    rows.push(rule(width));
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
            ..Default::default()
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
            ..Default::default()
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
                ..Default::default()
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

    /// `entry`'s rows on a screen `width` columns wide, without trailing spaces.
    fn trimmed(entry: &Entry, width: usize) -> Vec<String> {
        entry
            .rows(width)
            .iter()
            .map(|row| row.trim_end().to_owned())
            .collect()
    }

    #[test]
    fn a_long_result_wraps_five_cells_in_across_the_whole_width() {
        // The comparator's /effort results at 120 columns, whose text column starts after
        // '  ⎿  ' and ends at the right edge (fixtures/selection/effort-command-120x40.json rows
        // 14-15, 24 and 27-28, effort-levels-and-ultracode-120x40.json rows 11-12).
        let effort = |result: &str| Entry::Submitted {
            line: "/effort".into(),
            result: vec![result.into()],
        };
        let high = effort(
            "Set effort level to high (saved as your default for new sessions): Comprehensive \
             implementation with extensive testing and documentation",
        );
        assert_eq!(
            trimmed(&high, 120),
            [
                "❯ /effort",
                "  ⎿ \u{a0}Set effort level to high (saved as your default for new sessions): \
                 Comprehensive implementation with extensive",
                "     testing and documentation",
            ]
        );
        let low = effort(
            "Set effort level to low (saved as your default for new sessions): Quick, \
             straightforward implementation with minimal overhead",
        );
        assert_eq!(trimmed(&low, 120)[2], "     minimal overhead");
        let medium = effort(
            "Set effort level to medium (saved as your default for new sessions): Balanced \
             approach with standard implementation and testing",
        );
        assert_eq!(medium.rows(120)[1].chars().count(), 120);
        assert_eq!(medium.rows(120)[2], "     and testing");
        let session = effort(
            "Set effort level to low (this session only): Quick, straightforward implementation \
             with minimal overhead",
        );
        assert_eq!(session.rows(120).len(), 2);

        // A save failure naming a path longer than the column: the path is broken by
        // character and nothing is cut at the right edge.
        let failed = Entry::Submitted {
            line: "/login anthropic".into(),
            result: vec![
                "Couldn't save your Anthropic key: D:\\ryuzi-probes\\parity-p07\\runs\\\
                 ryuzi-save-fails\\run-1\\home\\.ryuzi\\credentials.json: Access is denied. (os \
                 error 5) · Not logged in"
                    .into(),
            ],
        };
        assert_eq!(
            trimmed(&failed, 80),
            [
                "❯ /login anthropic",
                "  ⎿ \u{a0}Couldn't save your Anthropic key: D:\\ryuzi-probes\\parity-p07\\runs\\\
                 ryuzi-sav",
                "     e-fails\\run-1\\home\\.ryuzi\\credentials.json: Access is denied. (os error \
                 5)",
                "     · Not logged in",
            ]
        );
        assert!(failed.rows(80).iter().all(|row| cells(row) <= 80));

        // Each result row wraps on its own, and the rows after the first start five cells in.
        let two = Entry::Submitted {
            line: "/login openai".into(),
            result: vec![
                "Logged in to OpenAI".into(),
                "Your OpenAI key is saved for this Windows account".into(),
            ],
        };
        assert_eq!(
            trimmed(&two, 40),
            [
                "❯ /login openai",
                "  ⎿ \u{a0}Logged in to OpenAI",
                "     Your OpenAI key is saved for this",
                "     Windows account",
            ]
        );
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
            ..Default::default()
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
            ..Default::default()
        };
        assert_eq!(
            classic_header(40, frame.workspace, Some(CLASSIC_ON), None, None)[3..],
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
