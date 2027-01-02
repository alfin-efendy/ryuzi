//! What the shell draws: the trust dialog, the invalid settings dialog, the message after a
//! declined trust dialog and the composer in either renderer. Text follows the comparator's with
//! Ryuzi's identity (ADR 0001) and project directory (ADR 0005). Rows that depend on an Active
//! Model are left blank until M2 and M4 (ADR 0018).

mod entries;
mod laid;
mod results;
mod shell_change;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::Widget;
use unicode_segmentation::UnicodeSegmentation;

use super::draft::{self, Draft};
use super::grouped;
use super::hidden;
use super::markdown::{self, Marked};
use super::menu::Menu;
use super::mermaid;
use super::own_colours;
use super::printable;
use super::result_clicks::{blank, Hover, Target};
use super::rewind;
use super::selection::{self, Copying};
use super::theme::{self, Colours, Role, Span};
use super::wrap;
use crate::adapters::output::safe_mode::{self, By};
use crate::application::chat::{Billing, CredentialMask};
use crate::application::tools::team::Part;
use crate::domain::cross_session;
use crate::domain::working_diff::Edited;
use crate::domain::workspace::{SettingsError, TrustRoot};
pub(super) use entries::{Entries, Revision};
pub(super) use laid::Laid;
pub(super) use results::shell_preview;
pub use shell_change::ShellChange;

pub use crate::identity::{COMMAND, PRODUCT, VERSION};

/// Ryuzi's eight-cell mark with a space on each side. The header adds the gap before the text.
pub(super) const LOGO: [&str; 3] = [" ▀▀▀▀▀▜█▌ ", "   ▜▄▄▛▘  ", "    ▝▜▖   "];

const RULE: char = '─';
const FOOTER: &str = "Enter to confirm · Esc to cancel";
pub(super) const CTRL_C_HINT: &str = "Press Ctrl-C again to exit";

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
    rows.extend(indent(wrap::graphemes(&workspace.to_string_lossy(), text)));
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
        rows.extend(indent(wrap::graphemes(&repository, text)));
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

/// Keep the warning's recorded line breaks at 120 columns after substituting the name.
pub fn bypass_dialog(width: usize, focus: usize, armed: bool) -> Vec<String> {
    let mut rows = vec![String::new(), rule(width)];
    let warning = format!(
        "In Bypass Permissions mode, {PRODUCT} will not ask for your approval before running \
         potentially dangerous"
    );
    for line in [
        &format!("WARNING: {PRODUCT} running in Bypass Permissions mode"),
        "",
        &warning,
        "commands.",
        "This mode should only be used in a sandboxed container/VM that has restricted internet \
         access and can easily be",
        "restored if damaged.",
        "",
        "By proceeding, you accept all responsibility for actions taken while running in Bypass \
         Permissions mode.",
        "",
        "https://code.claude.com/docs/en/security",
    ] {
        if line.is_empty() {
            rows.push(String::new());
        } else {
            rows.extend(
                wrap::words(line, width.saturating_sub(4))
                    .into_iter()
                    .map(|row| format!("  {row}")),
            );
        }
    }
    rows.push(String::new());
    for (index, label) in ["No, exit", "Yes, I accept"].iter().enumerate() {
        let marker = if index == focus { '❯' } else { ' ' };
        rows.push(format!("  {marker} {label}"));
    }
    rows.push(String::new());
    rows.push(format!("  {}", if armed { CTRL_C_HINT } else { FOOTER }));
    rows
}

/// The add-directory dialog's rows, from the blank row above its rule to its footer, in the
/// comparator's layout and words with Ryuzi's name, re-wrapped (ADR 0003;
/// fixtures/authorization/read-outside-prompt-120x40.json, cases[1]). `focus` is 0 for 'No, start
/// without it' and 1 for 'Yes, add it'.
pub fn add_directory_dialog(width: usize, folder: &Path, focus: usize, armed: bool) -> Vec<String> {
    // The dialog's text column leaves three cells at each side, as the panel's trust question
    // does (`permissions::indented(_, width, 3)`); at 120 columns the recorded rows wrap at 114
    // cells (fixtures/settings/additional-directories-settings-120x40.json, startupQuestion rows
    // 7 to 9). Other widths are not measured.
    let text = width.saturating_sub(6);
    let indent = |rows: Vec<String>| rows.into_iter().map(|row| format!(" {row}"));
    let mut rows = vec![
        String::new(),
        rule(width),
        " Adding a new directory:".into(),
    ];
    rows.push(String::new());
    rows.extend(indent(wrap::graphemes(&folder.to_string_lossy(), text)));
    rows.push(String::new());
    let question = "This session hasn't worked here before. Is this a directory you created or \
                    one you trust?";
    rows.extend(indent(wrap::words(question, text)));
    let able = format!(
        "{PRODUCT}'ll be able to read, edit, and execute files here. Its skills, commands, and \
         agents load and can run commands, and so can the git settings of its repository. Your \
         answer holds for this session. Starting {PRODUCT} in this directory and trusting it \
         there lasts, and covers its whole repository or everything below it."
    );
    rows.extend(indent(wrap::words(&able, text)));
    rows.push(String::new());
    rows.push(" Security guide".into());
    rows.push(String::new());
    for (index, label) in ["No, start without it", "Yes, add it"].iter().enumerate() {
        let marker = if index == focus { '❯' } else { ' ' };
        rows.push(format!(" {marker} {label}"));
    }
    rows.push(String::new());
    let footer = if armed {
        CTRL_C_HINT
    } else {
        "Enter to confirm · Esc to exit"
    };
    rows.push(format!(" {footer}"));
    rows
}

/// How many imports the external imports dialog lists in full; with more it lists two fewer and
/// two summary rows (screen.nine; the limit itself is read from the comparator, not measured).
const IMPORTS_LISTED: usize = 8;

/// The external imports dialog's rows, from the blank row above its rule to its footer, in the
/// comparator's layout and words with Ryuzi's names (ADR 0043, ADR 0003;
/// fixtures/context/external-imports-dialog-120x40.json, screen.three and screen.nine). `focus`
/// is 0 for 'No, disable external imports' and 1 for 'Yes, allow external imports'. The row
/// where the comparator links its security documentation is left blank: what Ryuzi shows there
/// is not decided (the fixture's ryuziDifference.open).
pub fn external_imports_dialog(
    width: usize,
    imports: &[PathBuf],
    focus: usize,
    armed: bool,
) -> Vec<String> {
    let text = width.saturating_sub(4);
    let indent = |rows: Vec<String>| rows.into_iter().map(|row| format!("  {row}"));
    let mut rows = vec![
        String::new(),
        rule(width),
        "  Allow external AGENTS.md file imports?".into(),
        String::new(),
    ];
    let warning = "This project's AGENTS.md or .ryuzi/rules imports files outside the current \
                   working directory. Never allow this for third-party repositories.";
    rows.extend(indent(wrap::words(warning, text)));
    rows.push(String::new());
    rows.push("  External imports:".into());
    let listed = match imports.len() <= IMPORTS_LISTED {
        true => imports.len(),
        false => IMPORTS_LISTED - 2,
    };
    for import in &imports[..listed] {
        let path = cut_middle(&import.to_string_lossy(), text.saturating_sub(2));
        rows.push(format!("    {path}"));
    }
    let hidden = imports.len() - listed;
    if hidden > 0 {
        rows.push(format!("    … +{hidden} imports not shown."));
        rows.push("    Yes covers those too, plus any this project adds later.".into());
    }
    rows.push(String::new());
    let important = format!(
        "Important: Only use {PRODUCT} with files you trust. Accessing untrusted files may pose \
         security risks"
    );
    rows.extend(indent(wrap::words(&important, text)));
    // The security link's row.
    rows.push(String::new());
    rows.push(String::new());
    let labels = [
        "No, disable external imports",
        "Yes, allow external imports",
    ];
    for (index, label) in labels.iter().enumerate() {
        let marker = if index == focus { '❯' } else { ' ' };
        rows.push(format!("  {marker} {label}"));
    }
    rows.push(String::new());
    let footer = if armed {
        CTRL_C_HINT
    } else {
        "Enter to confirm · Esc to disable"
    };
    rows.push(format!("  {footer}"));
    rows
}

/// The project `.mcp.json` server approval dialog's rows, from the blank row above its rule to its
/// footer (fixtures/settings/hooks-and-mcp-before-trust-120x40-and-print.json, screens.mcpDialog).
/// `focus` indexes 'Use this MCP server', 'Use this and all future MCP servers in this project' and
/// 'Continue without using this MCP server'.
pub fn mcp_dialog(width: usize, name: &str, focus: usize, armed: bool) -> Vec<String> {
    let text = width.saturating_sub(4);
    let indent = |rows: Vec<String>| rows.into_iter().map(|row| format!("  {row}"));
    let mut rows = vec![
        String::new(),
        rule(width),
        cut(
            &format!("  New MCP server found in this project: {name}"),
            width,
        ),
        String::new(),
    ];
    let warning = "MCP servers may execute code or access system resources. All tool calls \
                   require approval. Learn more in the MCP documentation.";
    rows.extend(indent(wrap::words(warning, text)));
    rows.push(String::new());
    let choices = [
        "Use this MCP server",
        "Use this and all future MCP servers in this project",
        "Continue without using this MCP server",
    ];
    for (index, label) in choices.iter().enumerate() {
        let marker = if index == focus { '❯' } else { ' ' };
        rows.push(format!("  {marker} {label}"));
    }
    rows.push(String::new());
    let footer = if armed {
        CTRL_C_HINT
    } else {
        "Enter to confirm · Esc to reject"
    };
    rows.push(format!("  {footer}"));
    rows
}

/// `text` in at most `room` cells: whole when it fits, else its start, '…' and its end, the
/// start taking half of `room` (the comparator cuts a long import path in the middle; not
/// measured).
fn cut_middle(text: &str, room: usize) -> String {
    cut_path(text, room, room / 2)
}

pub(super) fn cut_path(text: &str, room: usize, start: usize) -> String {
    if wrap::cells(text) <= room {
        return text.into();
    }
    let graphemes: Vec<&str> = text.graphemes(true).collect();
    let head = fitting(graphemes.iter().copied(), start);
    let mut tail = fitting(
        graphemes.iter().rev().copied(),
        room.saturating_sub(start + 1),
    );
    tail.reverse();
    format!("{}…{}", head.concat(), tail.concat())
}

/// The first graphemes of `parts` that fit in `cells` cells.
fn fitting<'a>(parts: impl Iterator<Item = &'a str>, cells: usize) -> Vec<&'a str> {
    let mut used = 0;
    parts
        .take_while(|grapheme| {
            used += draft::grapheme_cells(grapheme);
            used <= cells
        })
        .collect()
}

/// The line a launch leaves on the main screen once the add-directory dialog was declined, where
/// the dialog was (differential, read-outside-prompt-120x40's cases[2]: 'Starting without
/// {folder}…' on the main screen's first row after the comparator ended).
pub fn starting_without(folders: &[String]) -> String {
    format!("Starting without {}…", folders.join(", "))
}

/// The information notice of a launch that started without the folders `--add-dir` named
/// (fixtures/authorization/read-outside-prompt-120x40.json, cases[2]).
pub fn started_without(folders: &[String]) -> String {
    format!(
        "Started without --add-dir {} · use /add-dir to add a directory",
        folders.join(", ")
    )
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
        if variable == "OPENAI_API_KEY" {
            format!("  {variable}: ...{tail}")
        } else {
            format!("  {variable}: sk-ant-...{tail}")
        },
        String::new(),
        "  Do you want to use this API key?".into(),
        String::new(),
        format!("  {}Yes", marker(0)),
        format!("  {}No (recommended)", marker(1)),
        String::new(),
        format!("  {}", if armed { CTRL_C_HINT } else { FOOTER }),
    ]
}

pub(super) fn settings_problem(error: &SettingsError) -> String {
    format!(
        "Invalid or malformed JSON (line {}, column {})",
        error.line, error.column
    )
}

/// The invalid settings dialog's rows, from the blank row above its rule to its footer. `focus`
/// indexes 'Fix with Ryuzi', 'Exit and fix manually' and 'Continue without these settings'.
pub fn settings_dialog(
    width: usize,
    errors: &[SettingsError],
    focus: usize,
    armed: bool,
) -> Vec<String> {
    let text = width.saturating_sub(4);
    let indent = |rows: Vec<String>| rows.into_iter().map(|row| format!("  {row}"));
    let mut rows = vec![String::new(), rule(width), "  Settings Error".into()];
    for error in errors {
        rows.push(String::new());
        rows.extend(indent(wrap::words(&error.file.to_string_lossy(), text)));
        let problem = format!("└ {}", settings_problem(error));
        rows.extend(indent(wrap::words(&problem, text)));
    }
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

/// The Workspace as the composer header shows it, or a settings file as the panel's warning names
/// it: relative to the home directory when it lies inside it. The home directory itself is shown
/// whole.
pub fn shown_workspace(workspace: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| workspace.strip_prefix(home).ok()) {
        Some(inside) if inside.as_os_str().is_empty() => workspace.display().to_string(),
        Some(inside) => format!("~{}{}", std::path::MAIN_SEPARATOR, inside.display()),
        None => workspace.display().to_string(),
    }
}

/// The composer's header rows: beside the logo and its gap (11 cells), a text column of the
/// remaining cells holds the product and version wrapped at spaces, the label row with the Active
/// Model's label, if any, cut to width - 15 cells (blank without one, ADR 0018), and the
/// Workspace cut to max(width - 15, 20) cells, broken by cells to the column when narrower; an
/// empty Workspace, the hidden path, has no row. The logo and the text stand beside each other's
/// middle rows, the shorter one half a row lower when that does not come out even: the logo's
/// first row at row (n - 2) / 2 of n text rows, and two text rows beside the logo's last two
/// (fixtures/terminal/header-path-overflow.json, composer-narrow-widths.json,
/// widths-below-40.json, header-hidden-path-120x40.json); at 40 columns and wider that is three
/// rows.
fn header(width: usize, workspace: &str, model: Option<&str>) -> Vec<String> {
    let gap = LOGO[0].chars().count() + 1;
    let column = width.saturating_sub(gap).max(1);
    let mut rows = wrap::words(&format!("{PRODUCT} v{VERSION}"), column);
    rows.push(model.map_or_else(String::new, |model| cut(model, width.saturating_sub(15))));
    if !workspace.is_empty() {
        rows.extend(wrap::graphemes(
            &cut(workspace, width.saturating_sub(15).max(20)),
            column,
        ));
    }
    let height = rows.len().max(LOGO.len());
    let first_text = (height - rows.len()).div_ceil(2);
    let first_logo = (height - LOGO.len()).div_ceil(2);
    (0..height)
        .map(|index| {
            let text = index
                .checked_sub(first_text)
                .and_then(|text| rows.get(text))
                .map_or("", String::as_str);
            let logo = match index.checked_sub(first_logo) {
                Some(logo) if logo < LOGO.len() => LOGO[logo].to_owned(),
                _ => " ".repeat(gap - 1),
            };
            format!("{logo} {text}").trim_end().to_owned()
        })
        .collect()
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
        Billing::Claude => "Claude subscription",
        Billing::Codex => "Codex subscription",
        Billing::Antigravity => "Antigravity subscription",
        Billing::OpenCodeGo => "OpenCode Go subscription",
        Billing::Public => "Public access",
        Billing::Mixed => "Mixed billing",
    }
}

/// The cells the draft's text wraps at on a screen `width` columns wide: two for the prompt or
/// indent and two free at the right.
pub fn text_width(width: usize) -> usize {
    width.saturating_sub(4).max(1)
}

/// Whether the fullscreen frame keeps its footer row: while the frame with it, that is the
/// notice row, two rules, the draft's rows shown and the footer row, takes at most half the
/// screen (fixtures/terminal/paste-threshold-short-screens.json: no footer row at 9 and 8 rows,
/// nor when three draft rows fill 12 rows or two fill 11). A tall draft shows at most
/// [`draft_area`] rows, so the footer row stays (fixtures/terminal/tall-draft-footer.json).
pub(super) fn has_footer_row(draft_rows: usize, height: usize) -> bool {
    2 * (draft_rows + 4) <= height
}

/// The most rows the fullscreen frame shows of the draft on a screen `height` rows high: half
/// the screen less five (fixtures/terminal/tall-draft-footer.json: 7 at 24 rows, 15 at 40), and
/// at least the three a short screen shows (paste-threshold-short-screens.json). A taller draft
/// scrolls inside them, the cursor's row as near their middle as the draft allows: the view
/// starts at the cursor's row less half the area, pulled back at the draft's ends
/// (fixtures/terminal/tall-draft-middle-row.json).
fn draft_area(height: usize) -> usize {
    (height / 2).saturating_sub(5).max(3)
}

pub(super) const MANUAL_MODE: &str = "  ⏸ manual mode on";

/// The manual footer stays on one line. Below 80 columns its clipping is not measured.
fn manual_row(footer: &str, width: usize) -> Option<String> {
    footer
        .starts_with(MANUAL_MODE)
        .then(|| footer.chars().take(width).collect())
}

/// The footer row's hint wrapped at spaces to the draft's text width, two cells in: two rows
/// below 30 columns for the Ctrl+C hint (fixtures/terminal/ctrl-c-hint-narrow-widths.json).
fn footer_rows(footer: &str, width: usize) -> Vec<String> {
    if footer.contains('\n') {
        return footer
            .lines()
            .map(|line| line.chars().take(width).collect())
            .collect();
    }
    if let Some(row) = manual_row(footer, width) {
        return vec![row];
    }
    wrap::words(footer.trim_start(), text_width(width))
        .into_iter()
        .map(|row| format!("  {row}"))
        .collect()
}

pub(super) const SHORTCUTS: [&[&str]; 3] = [
    &["/ for commands", "@ for file paths"],
    &[
        "esc esc to clear input",
        "shift+tab to cycle modes",
        "ctrl+o to see full transcript",
        "backslash (\\) then enter for newline",
    ],
    &[],
];

/// Keep the full panel's column widths even when a column has no supported keys.
/// The first two include a two-cell gap. Shrink all three proportionally between
/// the outer margins, rounding cumulative boundaries to the nearest cell.
pub(super) fn shortcut_rows(width: usize, columns: [&[&str]; 3]) -> Vec<String> {
    let available = text_width(width).min(84);
    let edge = |units: usize| 2 + (available * units + 42) / 84;
    let starts = [edge(0), edge(24), edge(59)];
    let ends = [edge(24) - 2, edge(59) - 2, edge(84)];
    let mut rows = Vec::<String>::new();
    for (i, entries) in columns.into_iter().enumerate() {
        let start = starts[i];
        let cells = ends[i].saturating_sub(start);
        let lines = entries.iter().flat_map(|entry| wrap::words(entry, cells));
        for (index, line) in lines.enumerate() {
            if index == rows.len() {
                rows.push(String::new());
            }
            let row = &mut rows[index];
            // All shortcut labels are ASCII.
            row.push_str(&" ".repeat(start.saturating_sub(row.len())));
            row.push_str(&line);
        }
    }
    rows
}

/// The draft as drawn: its rows, the first after the pointer ('❯', or '>' without Unicode) and a no-break space and the others
/// indented by two spaces, and the drawn cursor's row and cell column.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DraftView {
    pub rows: Vec<String>,
    pub cursor: (usize, usize),
    /// The label of the rule above the draft while it shows a history entry.
    pub history: Option<String>,
    pub name: Option<String>,
    pub agent: Option<String>,
    /// The cells a Vim visual mode selects, drawn in inverse video in place of the cursor's, as
    /// their row, first column and cells.
    pub selection: Option<Vec<(usize, usize, usize)>>,
    /// The cells of misspelled words, as their row, first column, cells and style.
    pub misspelled: Vec<(usize, usize, usize, Style)>,
}

impl DraftView {
    pub fn new(draft: &Draft, width: usize) -> DraftView {
        let rows = draft.rows(text_width(width));
        let (row, column) = draft.drawn_position(&rows);
        let rows = rows
            .iter()
            .enumerate()
            .map(|(index, row)| match index {
                0 => format!(
                    "{}\u{a0}{}",
                    super::glyphs::glyphs().pointer,
                    draft.row_text(*row)
                ),
                _ => format!("  {}", draft.row_text(*row)),
            })
            .collect();
        DraftView {
            rows,
            cursor: (row, column + 2),
            history: None,
            name: None,
            agent: None,
            selection: None,
            misspelled: Vec::new(),
        }
    }

    /// The view with the characters `ranges` of `draft`, misspelled words, drawn in `style`
    /// (fixtures/terminal/draft-spelling-120x40.json).
    pub fn with_misspelled(
        mut self,
        draft: &Draft,
        width: usize,
        ranges: &[(usize, usize)],
        style: Style,
    ) -> DraftView {
        self.misspelled = ranges
            .iter()
            .flat_map(|&(start, end)| draft.cells_of(start, end, text_width(width)))
            .map(|(row, column, cells)| (row, column + 2, cells, style))
            .collect();
        self
    }

    /// The view with the characters `start..end` of `draft` selected: their cells drawn in inverse
    /// video in place of the cursor's (fixtures/terminal/vim-modes-120x40.json, v and V).
    pub fn with_selection(
        mut self,
        draft: &Draft,
        width: usize,
        selection: Option<(usize, usize)>,
    ) -> DraftView {
        self.selection = selection.map(|(start, end)| {
            draft
                .cells_of(start, end, text_width(width))
                .into_iter()
                .map(|(row, column, cells)| (row, column + 2, cells))
                .collect()
        });
        self
    }

    pub fn with_name(mut self, name: Option<String>) -> Self {
        self.name = name;
        self
    }

    fn upper_rule(&self, width: usize, above: Option<&str>) -> String {
        if let Some(agent) = &self.agent {
            let tail = format!(" {agent} ─");
            let left = rule(width.saturating_sub(wrap::cells(&tail)));
            return format!("{left}{tail}");
        }
        let label = self.history.as_deref().or(above);
        if label.is_none() && width > 4 {
            if let Some(name) = &self.name {
                return named_rule(width, name);
            }
        }
        labelled_rule(width, label)
    }

    /// The view with `label` in the rule above it, as '─── History 1/1 ' and the rest of the
    /// rule (fixtures/terminal/composer-keys-queued-120x40.json).
    pub fn with_history(mut self, label: Option<String>) -> DraftView {
        self.history = label;
        self
    }

    /// The view with `placeholder` in an empty draft's row, the drawn cursor on its first cell
    /// (fixtures/terminal/error-401-120x40.json, connection-error-120x40.json).
    pub fn with_placeholder(mut self, placeholder: Option<&str>) -> DraftView {
        if let (Some(placeholder), [row]) = (placeholder, self.rows.as_mut_slice()) {
            if *row == format!("{}\u{a0}", super::glyphs::glyphs().pointer) {
                row.push_str(placeholder);
            }
        }
        self
    }

    /// The view of a draft in shell mode: '!' in the pointer's place
    /// (fixtures/terminal/composer-shell-mode-120x40.json, bang-mode), and the rest of the
    /// history's `suggestion` after a one-row draft, the drawn cursor on its first cell
    /// (fixtures/terminal/composer-shell-tab-and-silent-120x40.json, ec).
    pub fn with_shell(mut self, shell: bool, suggestion: Option<String>) -> DraftView {
        if !shell {
            return self;
        }
        if let Some(first) = self.rows.first_mut() {
            if let Some(rest) = first.strip_prefix(super::glyphs::glyphs().pointer) {
                *first = format!("!{rest}");
            }
        }
        if let (Some(rest), [row]) = (suggestion, self.rows.as_mut_slice()) {
            row.push_str(&rest);
        }
        self
    }

    /// The view with a command's argument `hint` one cell after the drawn cursor, at the end of
    /// a one-row draft (fixtures/discovery/filter-and-help.json).
    pub fn with_hint(mut self, hint: Option<String>) -> DraftView {
        if let (Some(hint), [row]) = (hint, self.rows.as_mut_slice()) {
            row.push(' ');
            row.push_str(&printable::line(hint));
        }
        self
    }
}

/// The glyph and space before a notice in the transcript.
pub(super) const NOTICE: &str = "∷ ";

/// An entry of the transcript above the composer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// The summary of a compaction, visible in the detailed transcript only.
    Summary(String),
    /// The summary of a /rewind, under the label its own entry holds, visible likewise.
    Summarized(String),
    /// Where the classic renderer's screen starts after a compaction, in place of the Turns that
    /// are no longer sent (fixtures/context/compact-classic-120x40.json): the banner and, for a
    /// Session with a journal, the line that names its file.
    Compacted {
        /// The journal's path as the screen shows it.
        path: Option<String>,
        /// The `/rewind` point of the `/compact` command, whose restore keeps the summary.
        command: Option<usize>,
    },
    /// A validation error visible only in the detailed transcript.
    ToolError(Vec<String>),
    /// An entry of a /loop tick that changed nothing, folded under the next tick's row: visible
    /// only in the detailed transcript (fixtures/background/loop-120x40.json, tty-noop).
    Folded(Box<Entry>),
    /// A tool refusal shown directly below the preceding entry.
    Refusal(String),
    /// The error of a call that leaves no row of its own, directly below the preceding entry
    /// (fixtures/terminal/grouped-other-tools-120x40.json): `shown`, and in the detailed
    /// transcript `detail`.
    CallError {
        shown: String,
        detail: Vec<String>,
    },
    /// The chip of an image a submitted prompt carries, as a result row directly below the
    /// prompt's entry, one for each image (fixtures/terminal/image-paste-120x40.json).
    Pasted(String),
    /// A notice, drawn after [`NOTICE`] (fixtures/discovery/unknown-command.json).
    Notice(String),
    /// A row drawn as it is.
    Row(String),
    /// A row broken at its words when it is wider than the screen, its later rows two cells in:
    /// a background command's end (fixtures/terminal/composer-shell-background-120x40.json, the
    /// row of the command's end).
    Wrapped(String),
    /// What a team's protocol message says, in a round frame as wide as the screen: its title, a
    /// blank row and its parts (fixtures/background/team-shutdown-120x40.json, t-reject and
    /// t-peer).
    Framed {
        title: String,
        parts: Vec<Part>,
    },
    /// A monitor's event: its `row`, cut at the screen's edge with '…' when it is wider
    /// (fixtures/background/bg-monitor-persistent-120x40.json, the expiry notice's row), and
    /// `whole`, which the detailed transcript shows instead: the monitor's name and the event's
    /// lines under it (fixtures/terminal/reopened-call-kinds-120x100.json, told).
    Event {
        row: String,
        whole: String,
    },
    /// A message another Session sent, under the name it gives: its first line, drawn dim, and
    /// in the detailed transcript the whole body as Markdown (chunk-507xrg0c.js `RVe`,
    /// chunk-9pcrr9y5.js `q`; read from the source and not measured). A teammate's message, and the
    /// lead's to a teammate, has a `summary`: its row says only who sent it, and the detailed
    /// transcript shows the summary after the name
    /// (fixtures/background/teammate-view-tools-120x40.json, mate-turns-run-1).
    PeerMessage {
        name: String,
        summary: Option<String>,
        body: String,
    },
    /// A message that this conversation's sub-agent `name` sent it: the row says only that, and
    /// the detailed transcript adds what it says
    /// (fixtures/background/sub-agent-messages-120x40.json).
    AgentMessage {
        name: String,
        body: String,
    },
    /// The report an observer sent under the name `from`, `text` being what the Model reads: a row
    /// says who sent it, and the detailed transcript shows the whole of it
    /// (fixtures/background/observer-120x40.json, expand).
    ObserverReport {
        from: String,
        text: String,
    },
    /// What opens a sub-agent's view: where its task came from, unless that row is turned off,
    /// and its prompt (fixtures/background/subagent-view-activity-120x40.json).
    AgentPrompt {
        from_main: bool,
        prompt: String,
    },
    /// Consecutive calls of a Turn that ran, folded into one row ([`grouped`]).
    Group(Vec<grouped::Folded>),
    /// Rows drawn as they are, with no blank row between them.
    Rows(Vec<String>),
    /// A successful tool call followed by its result. The outcome determines the bullet colour.
    SuccessfulCall(Vec<String>),
    /// A call that is named and joins no group: TaskStop, EnterWorktree or ExitWorktree
    /// (fixtures/terminal/own-tool-rows-120x40.json). Its row without the mark, what it came to or
    /// its error, and `detail` where the detailed transcript shows more than `result`, whose last
    /// line then counts what a cut error leaves out. The rows under it leave `margin` cells free
    /// at the right edge.
    OwnCall {
        title: String,
        result: Vec<String>,
        detail: Option<Vec<String>>,
        margin: usize,
        failed: bool,
    },
    FileError {
        rows: Vec<String>,
        path: String,
        error: String,
        /// The lines a failed Edit's input adds and removes, which the focus view counts.
        lines: Option<(usize, usize)>,
    },
    FileChange {
        rows: Vec<String>,
        path: String,
        /// All numbered lines or diff rows when the preview was cut short.
        full: Option<Vec<String>>,
        /// The lines the call's input adds and removes, which the focus view counts.
        added: usize,
        removed: usize,
        /// What it changed, which the panel of /diff shows; nothing for a notebook's cell.
        edited: Arc<Edited>,
    },
    Tool {
        summary: String,
        title: String,
        result: Vec<String>,
    },
    /// A command that changed files, and what it changed.
    ShellChange(Box<ShellChange>),
    /// A Workflow call (F12 R66): its row, the row the detailed transcript shows in its place,
    /// the Task whose run its result rows follow while that run is listed, and those rows.
    Workflow {
        title: String,
        detail: String,
        task: Option<String>,
        result: Vec<String>,
    },
    /// The row of a Turn that ended with workflows still to be told: the waiting row, which the
    /// detailed transcript shows as the Turn's completion row once they were
    /// (fixtures/background/workflow-shell-120x40.json, t-inline, verbose and done-verbose).
    Waiting {
        row: String,
        worked: String,
        settled: bool,
    },
    /// A foreground answer, or a launch when the agent was queued. `done` is what the answer's
    /// row shows but in the detailed transcript, which shows the answer.
    Agent {
        managed: bool,
        row: String,
        done: Option<String>,
        result: Option<String>,
        prompt: String,
        /// The sub-agent's own calls with their results, as the screen-reader mode reads them in
        /// the detailed transcript; none in a reopened Session, whose record keeps them apart.
        calls: Vec<String>,
        label: String,
    },
    ApprovedPlan {
        text: String,
        path: Option<String>,
    },
    RejectedPlan {
        preceding: Vec<String>,
        text: String,
    },
    /// A submitted prompt or command line, after '❯' and an ordinary space, each of its lines
    /// wrapped as a notice is, in a column [`ECHO_MARGIN`] cells narrower than the screen
    /// (fixtures/terminal/emoji-sequences-draft-transcript-header-120x40.json), and the rows of
    /// its result under it, the first after '⎿', a space and a no-break space
    /// (fixtures/selection/env-model-120x40.json), the others five cells in. Each result row
    /// wraps as a notice does, in a column that starts [`RESULT_INDENT`] cells in and ends at the
    /// right edge (fixtures/selection/effort-command-120x40.json rows 14-15 and 27-28).
    /// A command's line, which starts with '/', wraps as [`echo_rows`] says instead.
    Submitted {
        line: String,
        result: Vec<String>,
    },
    /// A submitted prompt that starts with '/' and named no command, such as a path: drawn as
    /// any prompt is (fixtures/terminal/wrapped-rows-120x40.json, the /nodir prompt). Made by
    /// [`Entry::prompt`].
    SlashPrompt {
        line: String,
        result: Vec<String>,
    },
    /// A command run in shell mode: '!' and an ordinary space before it, wrapped as a submitted
    /// line is, and the rows of its result under it as a submitted line's
    /// (fixtures/terminal/composer-shell-mode-120x40.json, cx-bang and cx-bang-fail).
    Shell {
        line: String,
        result: Vec<String>,
    },
    /// A row drawn as it is, and the rows of a result under it, wrapped as a submitted line's
    /// result is: a file change's call and its error (the comparator at 120x40, evidence
    /// ff0687ae-07e4-4d0a-95fc-ca48abef8fc2, case stale-write).
    Answered {
        row: String,
        result: Vec<String>,
    },
    /// A reply's text: '● ' before its first row and two spaces before the others
    /// (fixtures/terminal/stream-two-chunks-120x40.json), its markdown rendered.
    Reply {
        text: String,
        label: Option<String>,
    },
}

impl Entry {
    pub(super) fn reply(text: String) -> Self {
        Self::Reply { text, label: None }
    }

    /// The entry of a submitted prompt's `line` and the rows of its `result`.
    pub(super) fn prompt(line: String, result: Vec<String>) -> Self {
        match line.starts_with('/') {
            true => Self::SlashPrompt { line, result },
            false => Self::Submitted { line, result },
        }
    }

    /// The entry's rows on a screen `width` columns wide. A notice's text wraps as the
    /// comparator wraps it, in a column [`NOTICE_MARGIN`] cells narrower than the screen that
    /// starts after the glyph's two cells; a result row wraps the same way five cells in, up to
    /// the right edge. A reply's markdown is rendered in a column two cells in, its lines wrapping
    /// the same way, a word longer than the row starting on the row of the word before it unless
    /// that takes more rows (the comparator at 120x40, evidence
    /// 694b6f36-cf78-48de-b5e2-598987e0358d, case zwj-wide-m).
    pub fn rows(&self, width: usize) -> Vec<String> {
        self.transcript_rows(width, false, false)
    }

    pub(super) fn transcript_rows(
        &self,
        width: usize,
        verbose: bool,
        classic: bool,
    ) -> Vec<String> {
        self.laid(width, verbose, classic).rows
    }

    /// [`Entry::transcript_rows`] with what a selection copies of them.
    pub(super) fn laid(&self, width: usize, verbose: bool, classic: bool) -> Laid {
        printable::entry(self, printable::Place::Drawn { reveal: false }).laid_held(
            width,
            verbose,
            classic,
            Alone::Commands,
        )
    }

    /// [`Entry::laid`] of the text the entry holds, which has passed [`printable`] already, its
    /// calls drawn as `alone` says.
    #[expect(
        clippy::cognitive_complexity,
        reason = "One arm for each kind of transcript entry, many with a layout of their own for the detailed transcript."
    )]
    pub(super) fn laid_held(
        &self,
        width: usize,
        verbose: bool,
        classic: bool,
        alone: Alone,
    ) -> Laid {
        match self {
            Entry::Agent {
                managed: true, row, ..
            } => {
                let mut laid = Laid::wrapped(row, width, "", "").selectable_call();
                laid.append(result_rows(
                    &["Backgrounded agent (↓ to manage · ctrl+o to expand)".into()],
                    width,
                ));
                laid
            }
            Entry::Agent {
                row, done, result, ..
            } => {
                let text = done
                    .as_ref()
                    .or(result.as_ref())
                    .map(String::as_str)
                    .unwrap_or("Backgrounded agent (ctrl+o to expand)");
                let mut laid = Laid::wrapped(row, width, "", "").selectable_call();
                laid.append(result_rows(&[text.to_owned()], width));
                // With the blank row between entries, two stand below its totals
                // (agent-switches-120x40.json, disable-agent).
                if done.is_some() {
                    laid.push(String::new());
                }
                laid
            }
            Entry::ToolError(lines) => result_rows(lines, width),
            Entry::Compacted { path, .. } => {
                let mut laid = Laid::from(vec![rewind::COMPACTED_BANNER.to_owned()]);
                if let Some(path) = path {
                    let line = rewind::saved_line(path);
                    let column = width.saturating_sub(2);
                    laid.append(Laid::wrapped(&line, column, "  ", "  "));
                }
                // With the blank row between entries, two stand below (compact-classic-120x40.json).
                laid.push(String::new());
                laid
            }
            // The detailed transcript draws what it holds instead.
            Entry::Folded(_) => Laid::default(),
            Entry::Refusal(line) | Entry::Pasted(line) | Entry::CallError { shown: line, .. } => {
                result_rows(std::slice::from_ref(line), width)
            }
            Entry::Summary(summary) => {
                let lines: Vec<String> = summary.lines().map(str::to_owned).collect();
                compact_summary(&lines, width)
            }
            Entry::Summarized(summary) => {
                let mut laid = Laid::default();
                for line in summary.lines() {
                    laid.append(Laid::wrapped(line, width, "", ""));
                }
                laid
            }
            Entry::Notice(text) => {
                let width = width.saturating_sub(NOTICE_MARGIN);
                Laid::wrapped(text, width, NOTICE, "  ").selectable()
            }
            Entry::Tool {
                summary,
                title,
                result,
            } => {
                if verbose || (classic && title.starts_with("● Bash(")) {
                    let apart = match alone {
                        Alone::No => false,
                        Alone::Commands => title.starts_with("● Bash("),
                        Alone::Every => true,
                    };
                    expanded_call(title, result, width, (!verbose).then_some(3), apart)
                } else if classic {
                    vec![format!("{summary} (ctrl+o to expand)")].into()
                } else {
                    vec![summary.clone()].into()
                }
            }
            Entry::ShellChange(change) => change.laid(width, verbose, classic, alone != Alone::No),
            Entry::Row(row) => vec![row.clone()].into(),
            Entry::Waiting {
                row,
                worked,
                settled,
            } => vec![if verbose && *settled { worked } else { row }.clone()].into(),
            Entry::Workflow {
                title,
                detail,
                result,
                ..
            } => {
                let title = if verbose { detail } else { title };
                let mut laid = call_rows("● ", title, width).selectable_call();
                laid.append(result_rows(result, width));
                laid
            }
            Entry::Framed { title, parts } => framed(title, parts, width).into(),
            Entry::Event { row, .. } if !verbose => vec![cut(row, width)].into(),
            Entry::ObserverReport { from, .. } if !verbose => {
                let from = peer_handle(from);
                wrapped_at_words(
                    &format!("\u{203a} Message from @{from} (ctrl+o to expand)"),
                    width,
                )
            }
            Entry::ObserverReport { from, text } => {
                Entry::Wrapped(format!("\u{203a} Message from {from}\n{text}"))
                    .laid_held(width, verbose, classic, alone)
            }
            Entry::PeerMessage {
                name,
                summary: Some(_),
                ..
            }
            | Entry::AgentMessage { name, .. }
                if !verbose =>
            {
                wrapped_at_words(
                    &format!("\u{203a} Message from @{name} (ctrl+o to expand)"),
                    width,
                )
            }
            Entry::PeerMessage { name, body, .. } | Entry::AgentMessage { name, body }
                if verbose =>
            {
                let column = width.saturating_sub(2);
                let prose = MAX_PROSE_WIDTH.get().unwrap_or(column);
                let body = mermaid::shown(body, Some(width));
                let code = markdown::Code {
                    theme: Some("dark"),
                    level: theme::Level::None,
                };
                let (body, _, soft) =
                    markdown::layout(&body, column, prose, false, code, markdown::Tables::Fitted);
                let sender = match self {
                    Entry::PeerMessage { summary, .. } => {
                        format!("@ {name}❯ {}", summary.as_deref().unwrap_or_default())
                    }
                    _ => format!("\u{203a} Message from {name}"),
                };
                let mut laid = wrapped_at_words(sender.trim_end(), width);
                // The body's rows start after their two cells, as a reply's do.
                laid.copying.append(soft, laid.rows.len(), 2);
                laid.rows
                    .extend(body.into_iter().map(|row| format!("  {row}")));
                laid
            }
            Entry::PeerMessage { name, body, .. } | Entry::AgentMessage { name, body } => {
                let line = body.lines().find(|line| !line.trim().is_empty());
                let line = line.unwrap_or_default().split_whitespace();
                let preview = cut(&line.collect::<Vec<_>>().join(" "), PEER_PREVIEW);
                let preview = match preview.is_empty() {
                    true => preview,
                    false => format!(": {preview}"),
                };
                let name = peer_handle(name);
                let text = format!("Message from @{name}{preview} (ctrl+o to expand)");
                Laid::wrapped(&text, width.saturating_sub(2), "› ", "  ")
            }
            Entry::Wrapped(row) | Entry::Event { whole: row, .. } => {
                // Lines of its own after the first start two cells in: a teammate's result
                // under its notice (fixtures/background/team-in-process-120x40.json, t-life).
                let (row, under) = (row.split_once('\n'))
                    .map_or((row.as_str(), None), |(first, under)| (first, Some(under)));
                let mut laid = wrapped_at_words(row, width);
                for line in under.iter().flat_map(|under| under.lines()) {
                    let pieces = wrap::words(line, width.saturating_sub(2));
                    let left = wrap::left_out(line, &pieces);
                    for (index, (piece, skipped)) in pieces.into_iter().zip(left).enumerate() {
                        if index > 0 {
                            laid.join(skipped, 2);
                        }
                        laid.push(format!("  {piece}"));
                    }
                }
                laid
            }
            Entry::FileChange {
                rows, path, full, ..
            } => {
                let rows = results::file_rows(rows, path, full.as_deref(), width, verbose, classic);
                let gutters = results::file_gutters(&rows);
                let mut laid = Laid::from(rows);
                laid.copying.gutters = gutters;
                laid
            }
            Entry::FileError {
                rows, path, error, ..
            } if verbose => results::error_rows(rows, path, error, width),
            Entry::AgentPrompt { from_main, prompt } => {
                let mut laid = Laid::from(match from_main {
                    true => vec!["› From main".into()],
                    false => Vec::new(),
                });
                let prompt = format!("{} {prompt}", super::glyphs::glyphs().pointer);
                laid.append(Laid::wrapped(&prompt, width, "", ""));
                laid
            }
            Entry::Group(members) => grouped::laid(members, width, verbose, classic, alone),
            Entry::Rows(rows) | Entry::SuccessfulCall(rows) | Entry::FileError { rows, .. } => {
                let mut laid = Laid::default();
                for row in rows {
                    laid.append(expand_result_row(row, width));
                }
                laid
            }
            Entry::ApprovedPlan { text, path } => {
                super::plan::approved_rows(text, path.as_deref(), width)
            }
            Entry::RejectedPlan { preceding, text } => {
                let mut rows = preceding.clone();
                rows.extend(super::plan::rejected_rows(text, width));
                rows.into()
            }
            Entry::Submitted { line, result } | Entry::SlashPrompt { line, result } => {
                let command = matches!(self, Entry::Submitted { .. });
                submitted_rows(&echo_rows(line, command, width), line, result, width)
            }
            Entry::Answered { row, result } => {
                // The images an answer sent follow it, each chip with its own marker
                // (fixtures/terminal/question-attachments-120x40.json, keep2).
                let text = result.iter().take_while(|line| !image_chip(line)).count();
                let mut laid = Laid::from(vec![row.clone()]).selectable_call();
                laid.append(result_rows(&result[..text], width));
                for chip in result[text..].chunks(1) {
                    laid.append(result_rows(chip, width));
                }
                laid
            }
            Entry::OwnCall {
                title,
                result,
                detail,
                margin,
                failed,
            } => {
                let mut laid = call_rows("● ", title, width).selectable_call();
                let whole = detail.as_ref().filter(|_| verbose);
                let shown = whole.unwrap_or(result);
                laid.append(result_rows(shown, width.saturating_sub(*margin)));
                if *failed && classic && detail.is_some() && whole.is_none() {
                    if let Some(count) = laid.rows.last_mut() {
                        count.push_str(" (ctrl+o to expand)");
                    }
                }
                laid
            }
            Entry::Shell { line, result } => {
                let column = width.saturating_sub(ECHO_MARGIN);
                let mut laid = Laid::wrapped(line, column, "! ", "  ").selectable();
                laid.append(result_rows(result, width));
                laid
            }
            Entry::Reply { text, .. } => reply_rows(text, width, MAX_PROSE_WIDTH.get()),
        }
    }
}

/// Which calls are drawn on their own, not as a group's: the arguments of such a call are in a
/// column of their own (fixtures/terminal/wrapped-rows-120x40.json).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Alone {
    /// A group shown in place in the fullscreen renderer.
    No,
    /// The classic renderer: a shell command that neither searches, reads nor lists.
    Commands,
    /// The fullscreen renderer's detailed transcript.
    Every,
}

/// A call that shows its result: its row, drawn on its own when `apart`, then the result's rows.
/// A `preview` shortens a shell command ([`shortened`]) and shows as many of the result's lines.
pub(super) fn expanded_call(
    title: &str,
    result: &[String],
    width: usize,
    preview: Option<usize>,
    apart: bool,
) -> Laid {
    let title = match preview {
        Some(_) => shortened(title),
        None => title.into(),
    };
    let mut laid = match title.strip_prefix("● ") {
        // Its arguments wrap under their opening parenthesis.
        Some(call) if apart => call_rows("● ", call, width),
        Some(call) => Laid::wrapped(call, width.saturating_sub(2), "● ", "  "),
        None => Laid::wrapped(&title, width, "", ""),
    }
    .selectable_call();
    let shown = preview.map_or(result.len(), |lines| result.len().min(lines));
    laid.append(result_rows(&result[..shown], width));
    if shown < result.len() {
        let extra = result.len() - shown;
        let noun = if extra == 1 { "line" } else { "lines" };
        laid.push(format!("     … +{extra} {noun} (ctrl+o to expand)"));
    }
    laid
}

/// A Bash call's `title` with its command as [`shortened_command`] cuts it.
pub(super) fn shortened(title: &str) -> std::borrow::Cow<'_, str> {
    let command = title
        .strip_prefix("● Bash(")
        .and_then(|rest| rest.strip_suffix(')'));
    match command.map(shortened_command) {
        Some(std::borrow::Cow::Owned(cut)) => format!("● Bash({cut})").into(),
        _ => title.into(),
    }
}

/// Two lines and 160 characters of `command` at most, and '…' where it was cut
/// (fixtures/terminal/wrapped-rows-120x40.json, calls-classic; chunk-da1c6w77.js `x`).
pub(super) fn shortened_command(command: &str) -> std::borrow::Cow<'_, str> {
    const LINES: usize = 2;
    const CHARACTERS: usize = 160;
    let kept = match command.match_indices('\n').nth(LINES - 1) {
        Some((end, _)) => &command[..end],
        None => command,
    };
    // The reference counts UTF-16 units.
    let mut units = 0;
    let end = kept.char_indices().find(|(_, c)| {
        units += c.len_utf16();
        units > CHARACTERS
    });
    let kept = end.map_or(kept, |(end, _)| &kept[..end]);
    match kept.len() < command.len() {
        true => format!("{}…", kept.trim()).into(),
        false => command.into(),
    }
}

/// The rows of a submitted `line` after '❯' and a space. A command's line is one text one cell
/// short of the right edge, its later rows at the left edge
/// (fixtures/terminal/wrapped-rows-120x40.json); a prompt's later rows are two cells in.
fn echo_rows(line: &str, command: bool, width: usize) -> Laid {
    #[cfg(test)]
    ECHO_LAYOUTS.set(ECHO_LAYOUTS.get() + 1);
    if command && line.starts_with('/') {
        let pointer = format!("{} ", super::glyphs::glyphs().pointer);
        let echo = format!("{pointer}{line}");
        Laid::wrapped(&echo, width.saturating_sub(1), "", "")
    } else {
        prompt_rows(line, width)
    }
}

/// Where the texts of the entry being laid out are kept, and its index.
type Keeping<'a> = Option<(&'a LayoutCache, usize)>;

/// [`echo_rows`], those of the last layout where `layout` holds them.
fn echoed(line: &str, command: bool, width: usize, layout: Keeping<'_>) -> Rc<Laid> {
    let lay = || Rc::new(echo_rows(line, command, width));
    let Some((layout, index)) = layout else {
        return lay();
    };
    let echoes = match command {
        true => &layout.submitted,
        false => &layout.slash_prompts,
    };
    let inputs = (width, super::glyphs::glyphs().pointer);
    echoes.borrow_mut().rows(inputs, (index, line), lay)
}

/// A submitted `line`'s rows, `echo`, with those of its result.
fn submitted_rows(echo: &Laid, line: &str, result: &[String], width: usize) -> Laid {
    let mut laid = echo.clone().selectable();
    if line.split_whitespace().next() == Some("/compact") {
        // Each compaction result has its own marker, including restored skills.
        for part in result.chunks(1) {
            laid.append(result_rows(part, width));
        }
    } else {
        laid.append(result_rows(result, width));
    }
    laid
}

/// The rows of a prompt's `line` after '❯' and a space, the later ones two cells in.
fn prompt_rows(line: &str, width: usize) -> Laid {
    let pointer = format!("{} ", super::glyphs::glyphs().pointer);
    let column = width.saturating_sub(ECHO_MARGIN);
    Laid::wrapped(line, column, &pointer, "  ")
}

/// The rows of a `line` that waits in the queue: the reference draws a command there through its
/// prompt too (chunk-7efwbsvy.js `D4`, chunk-mkqsfv3s.js `ULo`).
pub(super) fn queued_rows(line: String, width: usize) -> Laid {
    let entry = Entry::Submitted {
        line,
        result: Vec::new(),
    };
    match printable::entry(&entry, printable::Place::Drawn { reveal: false }).as_ref() {
        Entry::Submitted { line, .. } => prompt_rows(line, width).selectable(),
        _ => Laid::default(),
    }
}

/// `row` wrapped at words, the rows after the first two cells in and two cells narrower.
fn wrapped_at_words(row: &str, width: usize) -> Laid {
    let mut pieces = wrap::words(row, width);
    if pieces.len() > 1 {
        let rest = pieces.split_off(1).join(" ");
        pieces.extend(wrap::words(&rest, width.saturating_sub(2)));
    }
    let left = wrap::left_out(row, &pieces);
    let mut laid = Laid::default();
    for (index, (piece, skipped)) in pieces.into_iter().zip(left).enumerate() {
        if index == 0 {
            laid.push(piece);
        } else {
            laid.join(skipped, 2);
            laid.push(format!("  {piece}"));
        }
    }
    laid
}

/// A reply's rendered rows: '● ' before the first and two spaces before the others.
fn bulleted(rows: Vec<String>) -> Vec<String> {
    rows.into_iter()
        .enumerate()
        .map(|(index, row)| match index {
            0 => format!("● {row}"),
            _ => format!("  {row}"),
        })
        .collect()
}

/// A stored command target row wrapped as the comparator draws it: after '⎿', a space and a
/// no-break space (or two plain spaces while the prompt is open) on its first row and five cells
/// in on the others, in a column that starts [`RESULT_INDENT`] cells in and ends at the right
/// edge. Every other row is returned as it is.
fn expand_result_row(row: &str, width: usize) -> Laid {
    let (prefix, rest) = if let Some(rest) = row.strip_prefix("  ⎿ \u{a0}$ ") {
        ("  ⎿ \u{a0}", rest)
    } else if let Some(rest) = row.strip_prefix("  ⎿  $ ") {
        ("  ⎿  ", rest)
    } else {
        return Laid::from(vec![row.to_owned()]).selectable_call();
    };
    let width = width.saturating_sub(RESULT_INDENT);
    Laid::wrapped(&format!("$ {rest}"), width, prefix, "     ")
}

/// Whether `line` is an image's chip, `[Image #N]`.
fn image_chip(line: &str) -> bool {
    (line
        .strip_prefix("[Image #")
        .and_then(|rest| rest.strip_suffix(']')))
    .is_some_and(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
}

/// The rows of a `result` under the row it belongs to, the first after '⎿', a space and a
/// no-break space, the others five cells in, each wrapping in a column that starts
/// [`RESULT_INDENT`] cells in and ends at the right edge.
fn result_rows(result: &[String], width: usize) -> Laid {
    let column = width.saturating_sub(RESULT_INDENT);
    let mut laid = Laid::default();
    for row in result {
        let first = if laid.rows.is_empty() {
            "  ⎿ \u{a0}"
        } else {
            "     "
        };
        laid.append(Laid::wrapped(row, column, first, "     "));
    }
    laid
}

/// The lines a file result adds and removes in the focus view's summary; None for an entry the
/// summary does not stand for.
fn changed_lines(entry: &Entry) -> Option<(usize, usize)> {
    match entry {
        Entry::FileChange { added, removed, .. } => Some((*added, *removed)),
        Entry::FileError { lines, .. } => *lines,
        _ => None,
    }
}

/// Whether the call of another tool that `entry` shows failed; None for any other entry. These are
/// the calls the focus view counts as 'called 1 tool' (chunk-xghz0rbr.js, `otherToolCount`). A
/// Skill call that a rule refuses keeps its rows: no recording shows it in the focus view.
fn other_call(entry: &Entry) -> Option<bool> {
    const NAMED: [&str; 6] = [
        "● Skill(",
        "● Fetch(",
        "● Web Search(",
        "● Monitor(",
        "● Cron",
        "● Stop Task",
    ];
    let named = |row: &str| NAMED.iter().any(|name| row.starts_with(name));
    match entry {
        Entry::OwnCall { failed, .. } => Some(*failed),
        Entry::SuccessfulCall(rows) => named(rows.first()?).then_some(false),
        // A stopped teammate.
        Entry::Rows(rows) => (rows.first()? == "● Stop Task").then_some(false),
        Entry::Answered { row, result } => {
            let refused = |line: &String| line.ends_with("blocked by permission rules");
            (named(row) && !result.first().is_some_and(refused)).then_some(true)
        }
        Entry::Row(row) => match row.as_str() {
            "  Ran 1 call" => Some(false),
            "  Ran 1 call · 1 failed" => Some(true),
            _ => None,
        },
        _ => None,
    }
}

/// Counts what `entry` adds to a focus summary, and gives the messages of the reference it stands
/// for: a group is one, any other call is one and its result. None for an entry no summary holds.
/// The errors of tools Ryuzi lacks that joined a call's rows are failed calls of their own.
fn sum(entry: &Entry, counts: &mut grouped::Counts) -> Option<usize> {
    if let Entry::Group(members) = entry {
        // One that a call which did not run ends keeps its rows, as such a call's do alone.
        if members
            .iter()
            .any(|member| member.kind == grouped::Kind::NotRun)
        {
            return None;
        }
        counts.add(members.iter());
        return Some(1);
    }
    if matches!(entry, Entry::Refusal(row) if grouped::is_loaded(row)) {
        return Some(0);
    }
    if matches!(entry, Entry::ShellChange(_)) {
        counts.command();
        return Some(1);
    }
    if let Some((added, removed)) = changed_lines(entry) {
        counts.edits += 1;
        counts.added += added;
        counts.removed += removed;
        counts.failed += usize::from(matches!(entry, Entry::FileError { .. }));
    } else {
        counts.failed += usize::from(other_call(entry)?);
        counts.others += 1;
    }
    let missing = match entry {
        Entry::Rows(rows)
        | Entry::SuccessfulCall(rows)
        | Entry::FileChange { rows, .. }
        | Entry::FileError { rows, .. } => results::joined_errors(rows).len(),
        _ => 0,
    };
    counts.others += missing;
    counts.failed += missing;
    Some(2 + 2 * missing)
}

/// What the focus view knows of the running Turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Live {
    /// The first two cells of the row of running calls.
    pub blink: &'static str,
    pub call: LiveCall,
}

/// The call a running Turn shows, for the summary of the calls before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LiveCall {
    /// No call is shown.
    None,
    /// A read, a command or a file change: its rows stand for the whole summary.
    Joins,
    /// A call of another tool, which the summary counts in place of its rows.
    Other,
    /// A call no summary counts.
    Apart,
}

/// The widest first line of a received message in its row (chunk-sgwgm3b0.js `psl`).
const PEER_PREVIEW: usize = 120;

/// The Session called `name` in a received message's row: its handle, at most 20 characters
/// (chunk-sgwgm3b0.js `jPe`).
fn peer_handle(name: &str) -> String {
    let handle = cross_session::handle(name).unwrap_or_else(|| "peer".into());
    match handle.char_indices().nth(20) {
        Some((end, _)) => format!("{}…", &handle[..end]),
        None => handle,
    }
}

/// What each of an entry's `count` rows shows, for its colours: a submitted line's rows and its
/// result's, a reply's first row, and the rows of tool calls and the completion row.
fn entry_roles(entry: &Entry, count: usize, width: usize, layout: Keeping<'_>) -> Vec<Role> {
    let mut roles = vec![Role::Plain; count];
    match entry {
        Entry::Submitted { line, .. }
        | Entry::SlashPrompt { line, .. }
        | Entry::Shell { line, .. } => {
            let echo = match entry {
                Entry::Submitted { .. } => echoed(line, true, width, layout).rows.len(),
                Entry::SlashPrompt { .. } => echoed(line, false, width, layout).rows.len(),
                _ => line
                    .split('\n')
                    .map(|line| wrap::hard(line, width.saturating_sub(ECHO_MARGIN)).len())
                    .sum(),
            }
            .min(count);
            roles[..echo].fill(if matches!(entry, Entry::Shell { .. }) {
                Role::ShellInput
            } else {
                Role::Submitted
            });
            roles[echo..].fill(Role::Result);
        }
        Entry::SuccessfulCall(_) | Entry::FileChange { .. } => {
            if let Some((first, results)) = roles.split_first_mut() {
                *first = Role::SuccessfulCall;
                results.fill(Role::Calls);
            }
        }
        Entry::Tool { .. }
        | Entry::ShellChange(_)
        | Entry::Group(_)
        | Entry::Row(_)
        | Entry::Waiting { .. }
        | Entry::Workflow { .. }
        | Entry::Wrapped(_)
        | Entry::PeerMessage {
            summary: Some(_), ..
        }
        | Entry::AgentMessage { .. }
        | Entry::ObserverReport { .. }
        | Entry::Framed { .. }
        | Entry::Event { .. }
        | Entry::Rows(_)
        | Entry::OwnCall { .. }
        | Entry::Answered { .. } => roles.fill(Role::Calls),
        Entry::Refusal(_) | Entry::CallError { .. } => roles.fill(Role::Result),
        Entry::Summary(_) => roles.fill(Role::Summary),
        _ => {}
    }
    roles
}

pub(super) const COMPACT_LABEL: &str = "● Compact summary";

/// The label of a compaction's summary and its `lines` as the label's result, their markdown as it
/// stands (compact-detail-120x40.json).
pub(super) fn compact_summary(lines: &[String], width: usize) -> Laid {
    let mut laid = Laid::from(vec![COMPACT_LABEL.to_owned()]);
    laid.append(result_rows(lines, width));
    laid
}

/// Gives the rows of the summary in a group, of `rows` drawn as `roles`, the role they have alone.
fn mark_summary(rows: &[String], roles: &mut [Role]) {
    let mut summary = false;
    for (row, role) in rows.iter().zip(roles) {
        summary = row == COMPACT_LABEL
            || summary && (row.is_empty() || row.starts_with("  ⎿") || row.starts_with("     "));
        if summary {
            *role = Role::Summary;
        }
    }
}

/// The errors of missing tools that joined `entry`, a file change.
pub(super) fn joined_errors(entry: &Entry) -> &[String] {
    match entry {
        Entry::FileChange { rows, .. } => results::joined_errors(rows),
        _ => &[],
    }
}

/// The parts of `entry` that a later one can join while the entry is the last: each row of a call,
/// under which the errors of missing tools go, the rejection of a plan under the change that wrote
/// it, and what came of a prompt. Of a change, whose own rows follow the screen, only the errors
/// count, and of a group the call that did not run and ended it.
fn joined_parts(entry: &Entry) -> usize {
    match entry {
        Entry::Rows(rows) | Entry::SuccessfulCall(rows) | Entry::FileError { rows, .. } => {
            rows.len()
        }
        Entry::RejectedPlan { preceding, .. } => preceding.len() + 1,
        Entry::Submitted { result, .. } | Entry::SlashPrompt { result, .. } => result.len(),
        Entry::Group(members) => usize::from(grouped::closed(members)),
        _ => joined_errors(entry).len(),
    }
}

/// What joined `entry` after its first `joined` parts ([`joined_parts`]), as an entry of its own.
pub(super) fn late(entry: &Entry, joined: usize) -> Option<Entry> {
    if joined >= joined_parts(entry) {
        return None;
    }
    Some(match entry {
        Entry::Rows(rows) | Entry::SuccessfulCall(rows) | Entry::FileError { rows, .. } => {
            Entry::Rows(rows[joined..].to_vec())
        }
        Entry::RejectedPlan { preceding, text } => Entry::RejectedPlan {
            preceding: preceding[joined..].to_vec(),
            text: text.clone(),
        },
        Entry::Submitted { result, .. } | Entry::SlashPrompt { result, .. } => {
            Entry::ToolError(result[joined..].to_vec())
        }
        Entry::Group(members) => Entry::Group(members.last().cloned().into_iter().collect()),
        _ => Entry::Rows(joined_errors(entry)[joined..].to_vec()),
    })
}

/// The Session's header and visible transcript at the file export's fixed width.
pub fn export(
    workspace: &str,
    model: Option<&str>,
    transcript: &[Entry],
    mask: &CredentialMask,
) -> String {
    const WIDTH: usize = 80;
    let redact = |text: &str| export_text(text, mask);
    let mut rows = header(WIDTH, &redact(workspace), model.map(redact).as_deref());
    rows.push(String::new());
    for entry in transcript {
        let entry = match entry {
            Entry::Summary(_) | Entry::Summarized(_) | Entry::ToolError(_) | Entry::Folded(_) => {
                continue
            }
            // An export names no file and calls the earlier Turns history
            // (compact-classic-120x40.json, the exports).
            Entry::Compacted { .. } => Entry::Rows(vec![
                format!("{NOTICE}Conversation compacted (ctrl+o for history)"),
                String::new(),
            ]),
            Entry::Group(members) if grouped::silent(members) => continue,
            Entry::Notice(text) => Entry::Notice(redact(text)),
            Entry::Refusal(text) | Entry::CallError { shown: text, .. } => {
                Entry::Refusal(redact(text))
            }
            Entry::Pasted(text) => Entry::Pasted(redact(text)),
            Entry::Tool { .. } | Entry::Group(_) | Entry::ShellChange(_) => {
                Entry::Rows(entry.rows(WIDTH).iter().map(|row| redact(row)).collect())
            }
            Entry::Row(row) => Entry::Row(redact(row)),
            Entry::Waiting { row, .. } => Entry::Row(redact(row)),
            Entry::Workflow { title, result, .. } => Entry::Answered {
                row: redact(&format!("● {title}")),
                result: result.iter().map(|row| redact(row)).collect(),
            },
            Entry::Wrapped(row) => Entry::Wrapped(redact(row)),
            Entry::Framed { title, parts } => Entry::Framed {
                title: redact(title),
                parts: parts
                    .iter()
                    .map(|part| match part {
                        Part::Text(text) => Part::Text(redact(text)),
                        Part::Ruled(text) => Part::Ruled(redact(text)),
                        Part::Gap => Part::Gap,
                    })
                    .collect(),
            },
            Entry::Event { row, whole } => Entry::Event {
                row: redact(row),
                whole: redact(whole),
            },
            Entry::ObserverReport { from, text } => Entry::ObserverReport {
                from: redact(from),
                text: redact(text),
            },
            Entry::PeerMessage {
                name,
                summary,
                body,
            } => Entry::PeerMessage {
                name: redact(name),
                summary: summary.as_deref().map(redact),
                body: redact(body),
            },
            Entry::AgentMessage { name, body } => Entry::AgentMessage {
                name: redact(name),
                body: redact(body),
            },
            Entry::Rows(rows)
            | Entry::SuccessfulCall(rows)
            | Entry::FileError { rows, .. }
            | Entry::FileChange { rows, .. } => {
                Entry::Rows(rows.iter().map(|row| redact(row)).collect())
            }
            Entry::Agent { row, result, .. } => Entry::Answered {
                row: redact(row),
                result: vec![redact(result.as_deref().unwrap_or("Backgrounded agent"))],
            },
            Entry::ApprovedPlan { text, path } => Entry::ApprovedPlan {
                text: redact(text),
                path: path.as_deref().map(redact),
            },
            Entry::RejectedPlan { preceding, text } => Entry::RejectedPlan {
                preceding: preceding.iter().map(|row| redact(row)).collect(),
                text: redact(text),
            },
            Entry::Shell { line, result } => Entry::Shell {
                line: redact(line),
                result: result.iter().map(|row| redact(row)).collect(),
            },
            Entry::Submitted { line, result } => Entry::Submitted {
                line: redact(line),
                result: result.iter().map(|row| redact(row)).collect(),
            },
            Entry::SlashPrompt { line, result } => Entry::SlashPrompt {
                line: redact(line),
                result: result.iter().map(|row| redact(row)).collect(),
            },
            Entry::Answered { row, result } => Entry::Answered {
                row: redact(row),
                result: result.iter().map(|row| redact(row)).collect(),
            },
            Entry::OwnCall {
                title,
                result,
                margin,
                failed,
                ..
            } => Entry::OwnCall {
                title: redact(title),
                result: result.iter().map(|row| redact(row)).collect(),
                detail: None,
                margin: *margin,
                failed: *failed,
            },
            Entry::Reply { text, .. } => Entry::reply(redact(text)),
            Entry::AgentPrompt { from_main, prompt } => Entry::AgentPrompt {
                from_main: *from_main,
                prompt: redact(prompt),
            },
        };
        // File and clipboard exports keep the redacted Markdown source of a diagram.
        let rendered = match &entry {
            Entry::Reply { text, .. } => {
                let text = printable::text(text, printable::Rule::Reply);
                markdown_rows(&text, WIDTH, MAX_PROSE_WIDTH.get())
            }
            _ => entry.rows(WIDTH),
        };
        rows.push(String::new());
        rows.extend(rendered.iter().map(|row| row.trim_end().to_owned()));
    }
    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }
    rows.join("\n")
}

/// Removes terminal control characters and masks credential-like text before wrapping it.
pub fn export_text(text: &str, mask: &CredentialMask) -> String {
    use crate::domain::secret;

    let plain: String = text
        .chars()
        .filter(|&ch| matches!(ch, '\n' | '\t') || !ch.is_control())
        .collect();
    secret::exported(&mask.redact(&plain))
}

/// The command echoed after '❯' and an ordinary space, and the result of /tui naming the
/// renderer that is running, after '⎿', a space and a no-break space
/// (fixtures/terminal/tui-noops-120x40.json).
pub fn already_using(command: &str, renderer: &str) -> Entry {
    Entry::Rows(vec![
        format!("{} {command}", super::glyphs::glyphs().pointer),
        format!("  ⎿ \u{a0}Already using the {renderer} renderer."),
    ])
}

/// The composer's rule with the Session's `name` near its end, on a screen wider than 4 columns.
pub(super) fn named_rule(width: usize, name: &str) -> String {
    let name = cut(name, width.saturating_sub(4));
    let left = rule(width.saturating_sub(wrap::cells(&name) + 3));
    format!("{left} {name} ─")
}

/// A rule around the draft, as '─── {label} ' and the rest of the rule when it has a label: the
/// history entry shown, or the rows of a tall draft above or below its area.
fn labelled_rule(width: usize, label: Option<&str>) -> String {
    match label {
        Some(label) => {
            let head = format!("{RULE}{RULE}{RULE} {label} ");
            format!("{head}{}", rule(width.saturating_sub(wrap::cells(&head))))
        }
        None => rule(width),
    }
}

/// How much narrower than the screen a notice's text column is (evidence 72a1d676, long80 and
/// long120).
const NOTICE_MARGIN: usize = 10;

/// The cells before a result's text: '  ⎿ ' and a no-break space, or five spaces.
const RESULT_INDENT: usize = 5;

/// How much narrower than the screen a submitted line's text column is.
const ECHO_MARGIN: usize = 3;

/// The commands whose submitted line ends its background one cell after its text in the
/// fullscreen renderer (fixtures/terminal/command-echo-120x40.json). Every other line, /effort's
/// and a prompt's among them, fills the row.
const ENDED_ECHOES: [&str; 3] = ["/rename", "/tui", "/color"];

/// The fullscreen rows and roles of a submitted command of [`ENDED_ECHOES`]: '❯ ' and the line
/// wrapped one cell short of the right edge, its later rows at the left edge, each ending its
/// background one cell after the widest, at the right edge at most, then the result's rows
/// (fixtures/terminal/command-echo-120x40.json, wrap). None for any other entry.
fn ended_echo(entry: &Entry, width: usize) -> Option<(Laid, Vec<Role>)> {
    let Entry::Submitted { line, result } = entry else {
        return None;
    };
    let command = line.split_whitespace().next()?;
    if !ENDED_ECHOES.contains(&command) || line.contains('\n') {
        return None;
    }
    let mut laid = echo_rows(line, true, width).selectable();
    let widest = laid
        .rows
        .iter()
        .map(|row| wrap::cells(row.trim_end()))
        .max()
        .unwrap_or(0);
    let mut roles = vec![Role::Command((widest + 1).min(width)); laid.rows.len()];
    laid.append(result_rows(result, width));
    roles.resize(laid.rows.len(), Role::Result);
    Some((laid, roles))
}

thread_local! {
    #[cfg(test)]
    pub(super) static LAYOUTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    #[cfg(test)]
    pub(super) static ENTRY_LAYOUTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    #[cfg(test)]
    pub(super) static REPLY_LAYOUTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    #[cfg(test)]
    pub(super) static ECHO_LAYOUTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    // Each shell renders on its own thread and refreshes this when it opens a Session.
    static MAX_PROSE_WIDTH: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    // Keep only Edit results visible in the last frame drawn by this shell.
    static EDITS: std::cell::RefCell<Vec<DrawnEdit>> = const { std::cell::RefCell::new(Vec::new()) };
}

struct DrawnEdit {
    rows: Vec<String>,
    colours: Colours,
    plain: bool,
    width: usize,
    marks: Vec<Vec<Marked>>,
}

pub(super) fn set_max_prose_width(width: Option<usize>) {
    MAX_PROSE_WIDTH.set(width);
}

/// A thinking's rows in the detailed transcript: its markdown as a reply's, `∴ ` before the first
/// (fixtures/terminal/thinking-with-calls-120x40.json, main-long `detail`).
pub(super) fn thought_rows(text: &str, width: usize) -> Laid {
    let mut laid = reply_rows(text, width, None);
    if let Some(row) = laid.rows.first_mut() {
        if let Some(rest) = row.strip_prefix("● ") {
            *row = format!("∴ {rest}");
        }
    }
    laid
}

/// A reply's rows on a screen `width` columns wide: its markdown in a column two cells in, its
/// prose in at most `max_prose` cells of it, the smaller of the two (chunk-jqy333nh.js,
/// `Math.min(n-we, r.maxProseWidth??Infinity)`), '● ' before its first row and two spaces before
/// the others; its Mermaid fences drawn at `width` columns ([`mermaid::shown`]). With them, what a
/// selection copies of them.
fn reply_rows(text: &str, width: usize, max_prose: Option<usize>) -> Laid {
    let text = printable::text(text, printable::Rule::Reply);
    let text = mermaid::shown(&text, Some(width));
    let column = width.saturating_sub(2);
    let code = markdown::Code {
        theme: Some("dark"),
        level: theme::Level::None,
    };
    let prose = max_prose.unwrap_or(column);
    let (rows, _, soft) =
        markdown::layout(&text, column, prose, false, code, markdown::Tables::Fitted);
    let mut laid = Laid::default();
    // The reply's rows start after its two cells.
    laid.copying.append(soft, 0, 2);
    laid.rows = bulleted(rows);
    laid
}

fn markdown_rows(text: &str, width: usize, max_prose: Option<usize>) -> Vec<String> {
    let column = width.saturating_sub(2);
    let prose = max_prose.unwrap_or(column);
    let code = markdown::Code {
        theme: Some("dark"),
        level: theme::Level::None,
    };
    bulleted(markdown::layout(text, column, prose, false, code, markdown::Tables::Fitted).0)
}

/// The colours the text `raw` of a reply brings to its `rows`, which hold `marks`: from its marked
/// copy, which `lay` lays out as the reply itself ([`own_colours`]). The columns are the screen's.
fn reply_colours(
    raw: &str,
    (rows, marks): (&[String], &[Vec<Marked>]),
    level: theme::Level,
    lay: impl FnOnce(&str) -> Vec<String>,
) -> Vec<Vec<own_colours::Run>> {
    if !printable::holds_colour(raw) {
        return vec![Vec::new(); rows.len()];
    }
    let copy = lay(&printable::coloured(raw, printable::Rule::Reply));
    let mut runs = own_colours::runs(own_colours::Kind::Reply, &copy, rows, marks, level);
    for (from, to, _) in runs.iter_mut().flatten() {
        *from += 2;
        *to += 2;
    }
    runs
}

/// `row` with the blank cells after its text that the colours `runs` show on.
fn with_blanks(mut row: String, runs: &[own_colours::Run]) -> String {
    let shows = |style: &Style| {
        let drawn = Modifier::REVERSED | Modifier::UNDERLINED | Modifier::CROSSED_OUT;
        style.bg.is_some_and(|bg| bg != Color::Reset) || style.add_modifier.intersects(drawn)
    };
    let shown = runs.iter().rev().find(|(_, _, style)| shows(style));
    let end = shown.map_or(0, |&(_, to, _)| to);
    row.push_str(&" ".repeat(end.saturating_sub(wrap::cells(&row))));
    row
}

/// `row` as the classic renderer prints it with the colours `runs` its text brings.
fn classic_own_row(row: String, runs: &[own_colours::Run]) -> String {
    if runs.is_empty() {
        return row;
    }
    let row = with_blanks(row, runs);
    let Ok(columns) = u16::try_from(wrap::cells(&row)) else {
        return row;
    };
    let area = Rect::new(0, 0, columns, 1);
    let mut buf = Buffer::empty(area);
    own_colours::paint(&mut buf, area, 0, runs, 0..0);
    styled_row(&row, &buf, 0, 0, &[])
}

/// The rows the classic renderer prints of `entry`, neither a reply nor a submitted line, with the
/// colours its text brings at colour `level`.
pub(super) fn classic_entry_rows(
    entry: &Entry,
    width: usize,
    verbose: bool,
    level: theme::Level,
) -> Vec<String> {
    let rows = entry.transcript_rows(width, verbose, true);
    let Some((kind, copy)) = printable::marked(entry) else {
        return rows;
    };
    let copy = copy.laid_held(width, verbose, true, Alone::Commands).rows;
    let own = own_colours::runs(kind, &copy, &rows, &[], level);
    let rows = rows.into_iter().zip(own);
    rows.map(|(row, runs)| classic_own_row(row, &runs))
        .collect()
}

/// A reply's rows as the classic renderer prints them: the rows and cell styles the fullscreen
/// frame draws, the bullet, a dim language name and highlighted code in `colours`, each style
/// written with SGR (fixtures/terminal/mermaid-fences-120x40.json: `seed-classic-*` and
/// `default-classic-*` draw the rows and cells of `seed-full-*`), its Mermaid fences drawn at
/// `width` columns as the frame draws them. Without colours the rows are plain text.
pub(super) fn classic_reply_rows(
    text: &str,
    width: usize,
    colours: Colours,
    plain_code: bool,
) -> Vec<String> {
    let column = width.saturating_sub(2);
    let prose = MAX_PROSE_WIDTH.get().unwrap_or(column);
    let code = markdown::Code {
        theme: (!plain_code).then(|| colours.theme_name()),
        level: colours.level,
    };
    let lay = |text: &str| {
        let tables = markdown::Tables::Fitted;
        markdown::layout(text, column, prose, false, code, tables)
    };
    let raw = text;
    let text = printable::text(raw, printable::Rule::Reply);
    let text = mermaid::shown(&text, Some(width));
    let (rows, marks, _) = lay(&text);
    let own = reply_colours(raw, (&rows, &marks), colours.level, |copy| {
        lay(&mermaid::shown(copy, Some(width))).0
    });
    let Ok(columns) = u16::try_from(width) else {
        return bulleted(rows);
    };
    let area = Rect::new(0, 0, columns, 1);
    let mut seen_diagram = false;
    bulleted(rows)
        .into_iter()
        .zip(marks.into_iter().zip(own))
        .enumerate()
        .map(|(index, (row, (runs, own)))| {
            let row = with_blanks(row, &own);
            // One row at a time, as the frame paints it: the bullet, then the marks two cells in.
            let mut buf = Buffer::empty(area);
            buf.set_string(0, 0, &row, Style::default());
            let role = match index {
                0 => Role::Reply(0),
                _ => Role::Prose(0),
            };
            let runs: Vec<Marked> = runs
                .into_iter()
                .map(|(from, to, mark)| (from + 2, to + 2, mark))
                .collect();
            let diagram_label = matches!(text, std::borrow::Cow::Owned(_))
                && runs
                    .iter()
                    .any(|(_, _, mark)| *mark == markdown::Mark::Language)
                && mermaid::is_label(row.strip_prefix("● ").unwrap_or(&row).trim());
            theme::paint(
                &mut buf,
                area,
                &[role],
                std::slice::from_ref(&runs),
                colours,
                None,
            );
            // In classic, only the first Mermaid label dims its spaces (pair and twice).
            // Count the earlier label even when its fence stays source.
            if diagram_label {
                if seen_diagram {
                    for cell in &mut buf.content {
                        if cell.symbol() == " " {
                            cell.modifier.remove(Modifier::DIM);
                        }
                    }
                }
                seen_diagram = true;
            }
            own_colours::paint(&mut buf, area, 0, &own, 0..0);
            styled_row(&row, &buf, 0, 0, &runs)
        })
        .collect()
}

/// The rows the classic renderer prints of a submitted line and its result, the line's on their
/// background from edge to edge (fixtures/terminal/wrapped-rows-120x40.json, colour-classic).
/// Without colours the rows are plain text.
pub(super) fn classic_submitted_rows(
    entry: &Entry,
    width: usize,
    verbose: bool,
    colours: Colours,
) -> Vec<String> {
    let entry = printable::entry(entry, printable::Place::Drawn { reveal: false });
    let rows = entry.laid_held(width, verbose, true, Alone::Commands).rows;
    let Some(columns) = u16::try_from(width)
        .ok()
        .filter(|_| colours.panel_palette().is_some())
    else {
        return rows;
    };
    let roles = entry_roles(&entry, rows.len(), width, None);
    rows.into_iter()
        .zip(roles)
        .map(|(row, role)| {
            if role != Role::Submitted {
                return row;
            }
            let row = format!(
                "{row}{}",
                " ".repeat(width.saturating_sub(wrap::cells(&row)))
            );
            painted_row(&row, role, columns, colours)
        })
        .collect()
}

/// `row` in the styles that the frame gives a row of `role`, written with SGR.
fn painted_row(row: &str, role: Role, columns: u16, colours: Colours) -> String {
    let area = Rect::new(0, 0, columns, 1);
    let mut buf = Buffer::empty(area);
    buf.set_string(0, 0, row, Style::default());
    theme::paint(&mut buf, area, &[role], &[], colours, None);
    styled_row(row, &buf, 0, 0, &[])
}

/// `text`, starting at `column` on row `y` of `buf`, with each grapheme in the style of its first cell there, a
/// change of style written as a reset and the new style's SGR, and a reset at the end.
fn styled_row(text: &str, buf: &Buffer, y: u16, column: usize, runs: &[Marked]) -> String {
    let mut out = String::new();
    let mut current = Style::default();
    let mut used = column;
    let mut end = None;
    for grapheme in text.graphemes(true) {
        let shown = |colour: Color| (colour != Color::Reset).then_some(colour);
        let style = u16::try_from(used)
            .ok()
            .filter(|&x| x < buf.area.width)
            .map_or(Style::default(), |x| {
                let cell = &buf[(x, y)];
                Style {
                    fg: shown(cell.fg),
                    bg: shown(cell.bg),
                    add_modifier: cell.modifier,
                    ..Style::default()
                }
            });
        if style != current {
            out.push_str("\x1b[0m");
            out.push_str(&full_sgr(style));
            current = style;
        }
        if let Some((_, to, markdown::Mark::Link(url))) =
            runs.iter().find(|(from, _, _)| *from == used)
        {
            out.push_str(&format!("\x1b]8;;{url}\x1b\\"));
            end = Some(*to);
        }
        out.push_str(grapheme);
        used += wrap::cells(grapheme);
        if end == Some(used) {
            out.push_str("\x1b]8;;\x1b\\");
            end = None;
        }
    }
    if current != Style::default() {
        out.push_str("\x1b[0m");
    }
    out
}

/// The SGR sequence of `style`'s attributes, foreground and background.
fn full_sgr(style: Style) -> String {
    let mut codes: Vec<String> = [
        (Modifier::BOLD, "1"),
        (Modifier::DIM, "2"),
        (Modifier::ITALIC, "3"),
        (Modifier::UNDERLINED, "4"),
        (Modifier::SLOW_BLINK, "5"),
        (Modifier::REVERSED, "7"),
        (Modifier::CROSSED_OUT, "9"),
    ]
    .into_iter()
    .filter(|(modifier, _)| style.add_modifier.contains(*modifier))
    .map(|(_, code)| code.to_owned())
    .collect();
    for (colour, base) in [(style.fg, 38), (style.bg, 48)] {
        match colour {
            Some(Color::Rgb(r, g, b)) => codes.push(format!("{base};2;{r};{g};{b}")),
            Some(Color::Indexed(index)) => codes.push(format!("{base};5;{index}")),
            Some(Color::Reset) | None => {}
            Some(named) => {
                let index = [
                    Color::Black,
                    Color::Red,
                    Color::Green,
                    Color::Yellow,
                    Color::Blue,
                    Color::Magenta,
                    Color::Cyan,
                    Color::Gray,
                    Color::DarkGray,
                    Color::LightRed,
                    Color::LightGreen,
                    Color::LightYellow,
                    Color::LightBlue,
                    Color::LightMagenta,
                    Color::LightCyan,
                    Color::White,
                ]
                .iter()
                .position(|known| *known == named)
                .unwrap_or_default();
                codes.push(format!("{base};5;{index}"));
            }
        }
    }
    codes.iter().map(|code| format!("\x1b[{code}m")).collect()
}

/// The first visible row and number of entries when the reader left the bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ScrollAnchor {
    pub first: usize,
    pub entries: usize,
}

/// What the composer shows: the Workspace, a message under the header, the transcript, the
/// draft, the open list, the notice on the right and the hint on the left of the footer row; and
/// the conversation's parts: the Active Model's label on header row 2, the notice under the
/// header at start, the spinner of a running Turn, the consent panel that takes the composer's
/// place, and whether the detailed transcript (Ctrl+O) replaces the composer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Frame<'a> {
    pub workspace: &'a str,
    /// The rows over the header, which only a teammate's view has and its detailed transcript
    /// leaves out.
    pub(super) head: Option<Laid>,
    pub message: Option<&'static str>,
    pub transcript: &'a [Entry],
    pub draft: DraftView,
    pub menu: Option<Menu>,
    pub notice: Option<String>,
    pub footer: Option<String>,
    /// Whether a workflow run's row in the footer is selected.
    pub run_selected: bool,
    pub status_rows: Vec<ratatui::text::Line<'static>>,
    pub shortcuts: Option<[&'a [&'a str]; 3]>,
    pub model: Option<String>,
    /// The information notice under the header, after [`INFO`].
    pub info: Option<String>,
    pub startup: Option<String>,
    /// The company announcement under the header, after [`STARTUP`].
    pub announcement: Option<String>,
    /// The notices under the header that only the detailed transcript shows.
    pub hidden_notices: Vec<String>,
    pub spinner: Option<String>,
    /// The tip row under the spinner row.
    pub tip: Option<String>,
    /// A question waits until the draft is not edited any more, which a row above the composer
    /// says in the place of the spinner ([`super::typing`]).
    pub waiting: bool,
    pub panel: Option<Vec<String>>,
    pub(super) plan: Option<super::plan::Layout<'a>>,
    /// The cursor cell the panel draws, as its row from the panel's first and its column.
    pub panel_cursor: Option<(usize, usize)>,
    /// The cells the panel draws in inverse video, as their row from the panel's first, their
    /// first column and their number.
    pub panel_inverse: Option<(usize, usize, usize)>,
    /// The panel's option under the pointer.
    pub(super) mark: Option<super::option_hover::Mark>,
    pub detailed: bool,
    pub show_all: bool,
    pub verbose: bool,
    pub focus: bool,
    /// The running Turn, in the focus view of the conversation itself.
    pub(super) live: Option<Live>,
    /// How many rows the transcript is scrolled up from its bottom.
    pub scroll: usize,
    pub(super) anchor: Option<ScrollAnchor>,
    /// The running Turn's thinking group, drawn after the transcript.
    pub(super) group: Option<Laid>,
    /// The theme's colours, their level and whether struck text is drawn struck through.
    pub colours: Colours,
    /// The Session colour /color set for the composer's rules, none for the theme's own.
    pub bar: Option<String>,
    /// Whether code is drawn without syntax highlighting: a reply's code block then names its
    /// language on its first row.
    pub plain_code: bool,
    /// The cells the panel draws in a style of the theme.
    pub panel_styles: Vec<Span>,
    /// The selection, whose cells are drawn in inverse video.
    pub(super) selection: Option<selection::Placement>,
    /// While /scroll-speed is open: the transcript above the dialog scrolls with `scroll`, and
    /// with `Some(true)` the dialog's scroll test follows the transcript.
    pub scroll_test: Option<bool>,
    /// The transcript entries a click opened ([`super::result_clicks`]): drawn as the detailed
    /// transcript draws them, with a blank row under them.
    pub(super) opened: Vec<usize>,
    pub(super) hover: Hover,
    pub(super) layout: Option<KeptLayout<'a>>,
    /// The panel of /diff, which stands above the composer with a blank row after it.
    pub(super) diff: Option<super::diff_panel::Boxed>,
    /// How many of the screen's cells, on its right, the changes beside the transcript take, and
    /// what stands in them ([`super::diff_panel::beside`]). The transcript is laid out in the
    /// others ([`Frame::column`]); what stands under it has the whole width.
    pub(super) side: usize,
    pub(super) beside: Option<super::diff_panel::beside::Drawn>,
    /// The panel is one that stands under the transcript beside them, not across the screen.
    pub(super) panel_beside: bool,
}

/// The numbered rows of /scroll-speed's scroll test (chunk-95501bc6.js `wR`).
const SCROLL_TEST_ROWS: usize = 200;

/// What the transcript's last row shows while it is scrolled up, centered with a blank cell on each
/// side (fixtures/terminal/reply-rendering-120x40.json, reply-rendering-80x24.json).
const SCROLLED: &str = "Jump to bottom (ctrl+End) ↓";

/// The glyph and space before each row of a notice under the header
/// (evidence 9073b279-a8ab-44a8-8a15-b92411b8c6d4, a-project-haiku).
const STARTUP: &str = "▎ ";

/// The glyph and space before an information notice under the header, whose later rows are two
/// cells in (fixtures/authorization/read-outside-prompt-120x40.json, cases[2]).
const INFO: &str = "ℹ ";
/// The first text of safe mode's notice, after `⚠`.
const SAFE_MODE_OFF: &str = "Safe mode: all customizations are off (AGENTS.md, skills, plugins, hooks, MCP, agents, and more)";

/// The footer of the detailed transcript, as far as Ryuzi offers its keys.
pub const DETAILED_FOOTER: &str = "  Showing detailed transcript · ctrl+o to toggle";

/// The message under the header after /tui fullscreen.
pub const FULLSCREEN_ON: &str =
    "  ✔ Using flicker-free rendering · if you want to go back, use /tui classic
    · Click to move your cursor in the text input
    · Click to expand collapsed tool results
    · By default, text auto-copies when you select it (/config to change)
    · Hold Shift while selecting to use your terminal's native copy instead";
/// The message under the header after /tui classic.
pub const CLASSIC_ON: &str = "  Switched back to the classic renderer";

/// The fullscreen renderer's frame: the header from row 1, the message in row 5 and the
/// transcript from row 6 (fixtures/discovery/unknown-command.json), a blank row and an entry
/// each, below the message when there is one;
/// at the bottom the footer rows, when [`has_footer_row`], a rule, the draft growing upward up
/// to [`draft_area`] rows, a rule, and above it the open list, ending on the notice row, or else
/// the notice, whose text ends two cells before the right edge. Once everything above the notice
/// row does not fit, it shows the end of it, the header scrolled away first; an open list does
/// not move it, and hides the rows it covers and the row above it.
impl Widget for &Frame<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let screen = (usize::from(area.width), usize::from(area.height));
        let above = self.above(screen.0);
        let mut roles = self.draw(area, buf, &above);
        let mut marks = std::borrow::Cow::Borrowed(above.marks.as_slice());
        self.mark_edits(self.column(screen.0), &mut roles, &mut marks);
        // Beside the changes a row of the transcript ends at their border.
        let beside = self.beside_rows(screen.0, screen.1).unwrap_or(0);
        let (top, under) = roles.split_at(beside);
        let transcript = Rect {
            width: self.column(screen.0) as u16,
            height: beside as u16,
            ..area
        };
        let rest = Rect {
            y: area.y + beside as u16,
            height: area.height - beside as u16,
            ..area
        };
        for (area, roles) in [(transcript, top), (rest, under)] {
            theme::paint(buf, area, roles, &marks, self.colours, self.bar.as_deref());
        }
        self.paint_own(area, buf, &roles, above);
    }
}

impl Frame<'_> {
    /// Draws the colours that the texts on the screen bring themselves over the theme's, but not
    /// over what covers a text: the hint of a scrolled view and the prompt pinned on its first row
    /// (fixtures/terminal/own-colours-120x40.json, scroll-full).
    fn paint_own(&self, area: Rect, buf: &mut Buffer, roles: &[Role], above: Rc<Above>) {
        let screen = (usize::from(area.width), usize::from(area.height));
        let Some((skipped, shown)) = self.shown_rows(&above, screen.0, screen.1) else {
            return;
        };
        let view = (above, skipped, shown);
        let covered = self.first_row_is_covered(&view, screen) == Some(true);
        let rows = view.0.own.iter().skip(skipped).zip(0..area.height);
        for (runs, y) in rows.take(shown).skip(usize::from(covered)) {
            let hint = match roles[usize::from(y)] {
                Role::Jump(from, to, _) => from..to,
                _ => 0..0,
            };
            own_colours::paint(buf, area, y, runs, hint);
        }
    }

    /// Compare whole Edit results, even when the first line is above the screen. Reuse the
    /// marks while the result, theme, highlighting setting and available width stay the same.
    fn mark_edits(
        &self,
        width: usize,
        roles: &mut [Role],
        marks: &mut std::borrow::Cow<'_, [Vec<Marked>]>,
    ) {
        EDITS.with_borrow_mut(|cache| {
            let mut used = 0;
            let mut last = None;
            for role in roles {
                let Role::CallResult(entry, offset) = *role else {
                    continue;
                };
                *role = Role::Calls;
                let opened = self.opened_by_click(self.clicked_entry(entry));
                if last != Some(entry) {
                    // The detailed transcript drew what a folded entry holds.
                    let drawn = match &self.transcript[entry] {
                        Entry::Folded(folded) => folded,
                        shown => shown,
                    };
                    let rows = drawn.transcript_rows(
                        width,
                        self.detailed || self.verbose || opened,
                        false,
                    );
                    if let Some(at) = cache[used..].iter().position(|edit| {
                        edit.rows == rows
                            && edit.colours == self.colours
                            && edit.plain == self.plain_code
                            && edit.width == width
                    }) {
                        cache.swap(used, used + at);
                    } else {
                        cache.insert(
                            used,
                            DrawnEdit {
                                marks: theme::edit_marks(
                                    &rows,
                                    self.colours,
                                    self.plain_code,
                                    width,
                                ),
                                rows,
                                colours: self.colours,
                                plain: self.plain_code,
                                width,
                            },
                        );
                    }
                    used += 1;
                    last = Some(entry);
                }
                let runs = &cache[used - 1].marks[offset];
                if !runs.is_empty() {
                    *role = if opened {
                        Role::OpenedEdit(marks.len())
                    } else {
                        Role::Edit(marks.len())
                    };
                    marks.to_mut().push(runs.clone());
                }
            }
            cache.truncate(used);
        });
    }

    /// The rows of `bottom`, which ends the screen, that a screen `height` rows tall shows, and
    /// how many are above them: a panel scrolled up, or taller than the screen.
    fn placed(&self, bottom: Vec<String>, height: usize) -> (Vec<String>, usize) {
        if self.panel.is_some() && self.scroll > 0 && self.scroll_test.is_none() {
            let start = bottom.len().saturating_sub(height + self.scroll);
            (bottom.into_iter().skip(start).take(height).collect(), start)
        } else {
            fitted(bottom, height)
        }
    }

    /// The panel's row, counted from its first, that a screen `height` rows tall shows on `row`.
    pub(super) fn panel_row(&self, row: usize, height: usize) -> Option<usize> {
        let (shown, hidden) = self.placed(self.panel.clone()?, height);
        let top = height.saturating_sub(shown.len());
        (top..height).contains(&row).then(|| row - top + hidden)
    }

    /// The cells the transcript has of a screen `width` cells wide.
    pub(super) fn column(&self, width: usize) -> usize {
        width.saturating_sub(self.side)
    }

    /// How many rows the changes beside the transcript have on a screen `width` x `height`: down
    /// to what stands under the transcript, or to the open list with the blank row above it.
    pub(super) fn beside_rows(&self, width: usize, height: usize) -> Option<usize> {
        if self.side == 0 {
            return None;
        }
        if let Some(panel) = &self.panel {
            let under = if self.panel_beside { 0 } else { panel.len() };
            return Some(height.saturating_sub(under));
        }
        let (top, room) = self.room(width, height)?;
        Some(match &self.menu {
            Some(menu) => (room + 1).saturating_sub(menu.fullscreen(width).len() + 1),
            None => top.saturating_sub(1),
        })
    }

    /// Draws the changes beside the transcript over what its rows have there.
    fn draw_beside(&self, area: Rect, buf: &mut Buffer) {
        let screen = (usize::from(area.width), usize::from(area.height));
        if let (Some(beside), Some(rows)) = (&self.beside, self.beside_rows(screen.0, screen.1)) {
            beside.draw(area, buf, self.column(screen.0), rows);
        }
    }

    /// Draws the frame's text and inverse cells, and the panel's styled cells, and returns what
    /// each of its rows shows, for the theme's colours.
    #[expect(
        clippy::cognitive_complexity,
        reason = "Places the parts of the screen one against another: the rows left for each depend on those already placed."
    )]
    fn draw(&self, area: Rect, buf: &mut Buffer, layout: &Above) -> Vec<Role> {
        let width = usize::from(area.width);
        let column = self.column(width);
        let mut roles = vec![Role::Plain; usize::from(area.height)];
        // A row takes the place of all of what was drawn there: a list's row over the spinner's is
        // often the shorter one.
        let mut put = |row: usize, text: &str, role: Role| {
            if let Ok(y) = u16::try_from(row) {
                if y < area.height {
                    for x in area.left()..area.right() {
                        buf[(x, area.y + y)].reset();
                    }
                    buf.set_stringn(area.x, area.y + y, text, width, Style::default());
                    roles[row] = role;
                }
            }
        };
        let Above {
            rows: above,
            prompts,
            entry_ends,
            roles: above_roles,
            copying,
            ..
        } = layout;
        let height = usize::from(area.height);
        // The consent panel takes the place of the composer and its footer, showing its end when
        // it is taller than the screen ([`fitted`]); the detailed transcript leaves only the
        // lower rule and its own footer.
        let bottom = match (&self.panel, self.detailed) {
            (Some(panel), _) => Some(panel.clone()),
            (None, true) => Some(vec![String::new(), rule(width), DETAILED_FOOTER.to_owned()]),
            (None, false) => None,
        };
        if let Some(bottom) = bottom {
            let (bottom, hidden) = self.placed(bottom, height);
            if let Some(plan) = &self.plan {
                plan.rendered(
                    hidden,
                    if self.panel_beside { column } else { width },
                    height,
                );
            }
            let top = height.saturating_sub(bottom.len());
            let mut skipped = above.len().saturating_sub(top);
            if self.panel.is_none() || self.scroll_test.is_some() {
                skipped = skipped.saturating_sub(self.scroll);
            }
            // Above a panel, leave row zero blank if only the last row of an entry fits
            // (fixtures/authorization/write-over-and-edit-failures-120x40.json, step 2).
            let clipped = skipped > 0 && entry_ends.contains(&(skipped + 1));
            let visible = above[skipped..].iter().take(top).enumerate();
            for (row, text) in visible.skip(usize::from(clipped)) {
                put(row, text, above_roles[skipped + row]);
            }
            // Scrolled up under /scroll-speed, the last prompt above the view stays on row zero,
            // as it does without a dialog (fixtures/terminal/wheel-scroll-120x40.json, feel).
            if self.scroll_test.is_some() && self.scroll > 0 && top > 0 {
                if let Some(&prompt) = prompts.iter().rev().find(|&&at| at <= skipped) {
                    put(
                        0,
                        &overlay("", 0, &above[prompt], column),
                        above_roles[prompt],
                    );
                }
            }
            for (index, text) in bottom.iter().enumerate() {
                put(top + index, text, Role::Plain);
            }
            // A selection stays drawn on the transcript rows a dialog leaves above it
            // (fixtures/terminal/scroll-bindings-120x40.json, ask-false).
            self.draw_beside(area, buf);
            self.draw_selection(area, buf, (above, copying), skipped, top);
            if self.panel.is_some() {
                for &(row, from, to, style) in &self.panel_styles {
                    let Some(y) = (top + row).checked_sub(hidden) else {
                        continue;
                    };
                    for x in from..to.min(width) {
                        if let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) {
                            if let Some(cell) = buf.cell_mut((area.x + x, area.y + y)) {
                                cell.set_style(style);
                            }
                        }
                    }
                }
            }
            if let (Some(_), Some(mark)) = (&self.panel, &self.mark) {
                let (rows, columns, style) = match self.colours.panel_palette() {
                    Some(palette) => (
                        mark.rows.clone(),
                        mark.columns.clone(),
                        Style::new().bg(palette.submitted),
                    ),
                    None => (
                        mark.rows.start..mark.rows.start + 1,
                        mark.pointer..mark.pointer + 1,
                        Style::new().add_modifier(Modifier::REVERSED),
                    ),
                };
                for y in rows.filter_map(|row| (top + row).checked_sub(hidden)) {
                    for x in columns.clone() {
                        if let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) {
                            let cell = buf.cell_mut((area.x + x, area.y + y));
                            // Selected cells keep their look.
                            if let Some(cell) =
                                cell.filter(|cell| !cell.modifier.contains(Modifier::REVERSED))
                            {
                                cell.set_style(style);
                            }
                        }
                    }
                }
            }
            let inverse = self
                .panel_inverse
                .and_then(|(row, column, cells)| Some((row.checked_sub(hidden)?, column, cells)));
            if let (Some(_), Some((row, column, cells))) = (&self.panel, inverse) {
                for x in column..column + cells {
                    let at = (u16::try_from(x), u16::try_from(top + row));
                    if let (Ok(x), Ok(y)) = at {
                        if let Some(cell) = buf.cell_mut((area.x + x, area.y + y)) {
                            cell.set_style(Style::default().add_modifier(Modifier::REVERSED));
                        }
                    }
                }
            }
            let cursor = self.panel_cursor.and_then(|(row, column)| {
                let row = row.checked_sub(hidden)?;
                Some((column, top + row))
            });
            if let (Some(_), Some((column, row))) = (&self.panel, cursor) {
                let at = (u16::try_from(column), u16::try_from(row));
                if let (Ok(x), Ok(y)) = at {
                    if let Some(cell) = buf.cell_mut((area.x + x, area.y + y)) {
                        cell.set_style(Style::default().add_modifier(Modifier::REVERSED));
                    }
                }
            }
            return roles;
        }
        let rows = &self.draft.rows;
        let (cursor_row, cursor_column) = self.draft.cursor;
        let (shown, skipped_rows, footer) = self.shown_draft(width, height);
        let status = self.status_height(shown, footer.len(), height);
        let lower = height.saturating_sub(footer.len() + status + 1);
        let Some((top, room)) = self.room(width, height) else {
            for (row, text) in above.iter().enumerate() {
                put(row, text, above_roles[row]);
            }
            return roles;
        };
        for (index, text) in rows[skipped_rows..skipped_rows + shown].iter().enumerate() {
            put(top + index, text, Role::Plain);
        }
        let below = rows.len() - skipped_rows - shown;
        let below = (below > 0).then(|| format!("↓ {below} more"));
        put(lower, &labelled_rule(width, below.as_deref()), Role::Rule);
        if let Some(rule_row) = top.checked_sub(1) {
            let above = (skipped_rows > 0).then(|| format!("↑ {skipped_rows} more"));
            put(
                rule_row,
                &self.draft.upper_rule(width, above.as_deref()),
                Role::Rule,
            );
        }
        // The row of a question that waits is the composer's: what stands above the composer
        // stands above it and a blank row
        // (fixtures/authorization/question-while-typing-120x40.json).
        if let (true, Some(row)) = (self.waiting, top.checked_sub(2)) {
            put(row, super::typing::WAITING, Role::Notice);
        }
        let top_above = self.top_above(top);
        if let Some(panel) = &self.diff {
            // The last of its rows, and a blank one, stand on the upper rule.
            let first = top_above.saturating_sub(1);
            for (index, text) in panel.rows.iter().enumerate() {
                put(first + index, text, Role::Plain);
            }
        }
        // The open list, ending on the notice row, and its first row.
        let list = match (self.menu.as_ref(), top_above.checked_sub(2)) {
            (Some(menu), Some(bottom)) => {
                let rows = menu.fullscreen(width);
                let from = (bottom + 1).saturating_sub(rows.len());
                Some((from, rows))
            }
            _ => None,
        };
        // A running Turn's spinner takes the row above the notice row, or the row above its tip
        // row there. Scrolled up, the view keeps the last prompt above it on its first row and
        // says how to go back down on its last.
        let bottom = above.len().saturating_sub(room);
        let skipped = self.scroll_start(bottom);
        let scroll = bottom - skipped;
        let end = list
            .as_ref()
            .map_or(room, |(from, _)| from.saturating_sub(1).min(room));
        // As above a panel, a lone last row of a clipped entry stays blank.
        let clipped = skipped > 0 && entry_ends.contains(&(skipped + 1));
        for (row, text) in (0..end).zip(&above[skipped..]).skip(usize::from(clipped)) {
            let role = match above_roles[skipped + row] {
                Role::Group(i) if self.hover.target == Some(Target::Result(i)) => {
                    Role::HoveredGroup
                }
                Role::Group(i) if self.hover.left == Some(i) => Role::LeftGroup,
                Role::Opened(i) if matches!(self.transcript[i], Entry::FileChange { .. }) => {
                    Role::OpenedFile
                }
                Role::Failed(Some(i), false) if self.hover.target == Some(Target::Result(i)) => {
                    Role::HoveredFailure
                }
                Role::ShellMore(i) | Role::FoldedResult(i)
                    if self.hover.target == Some(Target::Result(i)) =>
                {
                    Role::HoveredResult
                }
                role => role,
            };
            put(row, text, role);
        }
        let tip = self.tip.as_deref().filter(|_| self.spinner.is_some());
        let above_tip = top_above.checked_sub(3 + usize::from(tip.is_some()));
        if let (0, Some(spinner), Some(row)) = (scroll, &self.spinner, above_tip) {
            put(row, &cut(spinner, column), Role::Plain);
        }
        if let (0, Some(tip), Some(row)) = (scroll, tip, top_above.checked_sub(3)) {
            put(row, &cut(tip, column), Role::Plain);
        }
        if let (true, Some(last)) = (scroll > 0, end.checked_sub(1)) {
            // Pin the prompt even when its only row was clipped at row zero.
            if let Some(&prompt) = prompts.iter().rev().find(|&&at| at <= skipped) {
                put(
                    0,
                    &overlay("", 0, &above[prompt], column),
                    above_roles[prompt],
                );
            }
            let under = above.get(skipped + last).map_or("", String::as_str);
            // A selection that shows hides the hint (chunk-95501bc6.js `Ig`;
            // fixtures/terminal/mouse-selection-120x40.json, vars-none, and
            // fixed-selection-scroll-120x40.json, wheel-inside).
            let view = selection::View {
                skipped,
                shown: end,
            };
            if let Some((start, hint)) = self.jump_pill(column, view) {
                put(
                    last,
                    &overlay(under, start, &hint, column),
                    Role::Jump(
                        start,
                        start + wrap::cells(&hint),
                        self.hover.target == Some(Target::Jump),
                    ),
                );
            }
        }
        match (list, top_above.checked_sub(2)) {
            (Some((from, rows)), _) => {
                for (row, text) in (from..).zip(&rows) {
                    put(row, text, Role::Plain);
                }
            }
            (None, Some(row)) => {
                if let Some(notice) = &self.notice {
                    put(
                        row,
                        &ending_at(notice, column.saturating_sub(2)),
                        Role::Notice,
                    );
                }
            }
            _ => {}
        }
        for (index, text) in footer.iter().enumerate() {
            let role = if index == 0 {
                Role::Footer
            } else {
                Role::Plain
            };
            put(lower + status + 1 + index, text, role);
        }
        if let Some(panel) = &self.diff {
            let first = top_above.saturating_sub(1);
            let inverse = Style::new().add_modifier(Modifier::REVERSED);
            let inverse = panel
                .inverse
                .map(|(row, from, to)| (row, from, to, inverse));
            for (row, from, to, style) in panel.styles.iter().copied().chain(inverse) {
                for x in from..to.min(width) {
                    let at = (area.x + x as u16, area.y + (first + row) as u16);
                    if let Some(cell) = buf.cell_mut(at) {
                        cell.set_style(style);
                    }
                }
            }
        }
        for (index, line) in self.status_rows.iter().take(status).enumerate() {
            buf.set_line(
                area.x,
                area.y + (lower + 1 + index) as u16,
                line,
                area.width,
            );
        }
        self.draw_beside(area, buf);
        self.draw_selection(area, buf, (above, copying), skipped, end);
        let drawn_rows = skipped_rows..skipped_rows + shown;
        for &(row, column, count, style) in &self.draft.misspelled {
            if !drawn_rows.contains(&row) {
                continue;
            }
            for x in column..column + count {
                let at = (u16::try_from(x), u16::try_from(top + row - skipped_rows));
                if let (Ok(x), Ok(y)) = at {
                    if let Some(cell) = buf.cell_mut((area.x + x, area.y + y)) {
                        cell.set_style(style);
                    }
                }
            }
        }
        // A selected workflow run's row has the keys, and the composer draws no cursor cell
        // (fixtures/background/workflow-shell-120x40.json, t-inline: down).
        if self.run_selected {
            return roles;
        }
        if let Some((prefix, count)) = footer
            .first()
            .and_then(|row| row.strip_suffix(super::background_panel::FOCUSED))
            .and_then(|row| {
                row.trim_end_matches(" · esc to interrupt")
                    .rsplit_once(" · ")
            })
        {
            let start = wrap::cells(prefix) + 3;
            for x in start..start + wrap::cells(count) {
                if let Some(cell) =
                    buf.cell_mut((area.x + x as u16, area.y + (lower + status + 1) as u16))
                {
                    cell.set_style(Style::default().add_modifier(Modifier::REVERSED));
                }
            }
            return roles;
        }
        if let Some(cells) = &self.draft.selection {
            let shown_rows = skipped_rows..skipped_rows + shown;
            for &(row, column, count) in cells.iter().filter(|cell| shown_rows.contains(&cell.0)) {
                let row = top + row - skipped_rows;
                for x in column..column + count {
                    let at = (u16::try_from(x), u16::try_from(row));
                    if let (Ok(x), Ok(y)) = at {
                        if let Some(cell) = buf.cell_mut((area.x + x, area.y + y)) {
                            cell.set_style(Style::default().add_modifier(Modifier::REVERSED));
                        }
                    }
                }
            }
            return roles;
        }
        let row = top + cursor_row - skipped_rows;
        let at = (u16::try_from(cursor_column), u16::try_from(row));
        if let (Ok(x), Ok(y)) = at {
            if let Some(cell) = buf.cell_mut((area.x + x, area.y + y)) {
                cell.set_style(Style::default().add_modifier(Modifier::REVERSED));
            }
        }
        roles
    }
}

/// The rows of a panel on a screen `height` rows tall, and how many of its rows are above the
/// screen: a panel taller than the screen shows its last rows, as the comparator scrolls its
/// permission dialog to its end. Once more than the panel's first row is hidden, the lowest blank
/// row on the screen below the first says how many rows are above the screen, not counting the
/// panel's first: ' ↑ 33 more lines' in place of the blank row above ' Esc to cancel' (evidence
/// a703ae8a-1015-41a4-8a0f-2d7f964fc76e, cases long-yes and long-no: the Create, Edit and
/// Overwrite prompts of 60-line changes at 120x40). With no such blank row a row is added at the
/// end for it (static reading of the comparator's bundle, chunk-7efwbsvy.js).
pub(super) fn fitted(mut rows: Vec<String>, height: usize) -> (Vec<String>, usize) {
    if rows.len() <= height + 1 {
        let hidden = rows.len().saturating_sub(height);
        return (rows.split_off(hidden), hidden);
    }
    let first = rows.len() - height;
    let blank = (first + 1..rows.len())
        .rev()
        .find(|&at| rows[at].is_empty());
    let at = blank.unwrap_or_else(|| {
        rows.push(String::new());
        rows.len() - 1
    });
    let hidden = rows.len() - height;
    let count = hidden - 1;
    let lines = if count == 1 { "line" } else { "lines" };
    rows[at] = format!(" ↑ {count} more {lines}");
    (rows.split_off(hidden), hidden)
}

/// A tool call's row whose title, `Name(arguments)`, is wider than the screen: the arguments
/// broken at their words in a column that starts under their opening parenthesis, as their own
/// lines are (fixtures/background/workflow-shell-120x40.json, r-rich and t-inline, verbose).
pub(super) fn call_rows(bullet: &str, title: &str, width: usize) -> Laid {
    let (name, arguments) = title.split_at(title.find('(').unwrap_or(title.len()));
    let indent = wrap::cells(bullet) + wrap::cells(name);
    let column = width.saturating_sub(indent);
    let first = format!("{bullet}{name}");
    Laid::wrapped(arguments, column, &first, &" ".repeat(indent))
}

/// The rows above the composer, with what [`Frame::above`] knows of each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Above {
    pub(super) rows: Vec<String>,
    /// What a selection copies of them.
    copying: Copying,
    /// The rows of submitted lines.
    prompts: Vec<usize>,
    /// Each transcript entry's exclusive end.
    entry_ends: Vec<usize>,
    /// What each row is, for its colours.
    roles: Vec<Role>,
    /// The marked spans of each row.
    marks: Vec<Vec<Marked>>,
    /// The colours the text of each row brings itself.
    own: Vec<Vec<own_colours::Run>>,
}

impl Above {
    /// Takes the rows from `row` on away, which stand under the entries.
    fn cut(&mut self, row: usize) {
        self.rows.truncate(row);
        self.copying.cut(row);
        self.roles.truncate(row);
        self.marks.truncate(row);
        self.own.truncate(row);
    }

    /// Where an entry after these rows starts.
    fn start(&self) -> Start {
        Start {
            row: self.rows.len(),
            role: self.roles.last().copied(),
            prompts: self.prompts.len(),
            entry_ends: self.entry_ends.len(),
        }
    }

    /// Takes the entries from the one that starts at `start` on away.
    fn cut_entries(&mut self, start: Start) {
        self.cut(start.row);
        if let (Some(last), Some(role)) = (self.roles.last_mut(), start.role) {
            *last = role;
        }
        self.prompts.truncate(start.prompts);
        self.entry_ends.truncate(start.entry_ends);
    }
}

/// What is above an entry: how many rows, prompts and entry ends, and what the last row was before
/// the entry, which can be part of what a click opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Start {
    row: usize,
    role: Option<Role>,
    prompts: usize,
    entry_ends: usize,
}

/// The last fullscreen layout. Scroll, selection and hover only change which cells of it
/// are visible or highlighted. Streaming can replace an entry without changing the count.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct LayoutCache {
    last: RefCell<Option<CachedLayout>>,
    replies: RefCell<LaidTexts<ReplyInputs, ReplyRows>>,
    /// The rows of submitted lines ([`echo_rows`]), and of commands that are prompts.
    submitted: RefCell<LaidTexts<EchoInputs, Rc<Laid>>>,
    slash_prompts: RefCell<LaidTexts<EchoInputs, Rc<Laid>>>,
}

/// A reply's rows, their marks and what a selection copies of them.
type ReplyRows = (Vec<String>, Vec<Vec<Marked>>, Copying);

/// What a reply's rows depend on besides its text: the width, that of its prose, whether struck
/// text is drawn so, and its code's colours.
type ReplyInputs = (usize, usize, bool, markdown::Code);

/// What a submitted line's rows depend on besides its text: the width and the pointer.
type EchoInputs = (usize, &'static str);

/// The rows of the last layout's texts of one kind. An entry that changes has those after it laid
/// out again, and the Markdown of replies and the wrapping of long prompts take most of that time.
#[derive(Debug, PartialEq, Eq)]
struct LaidTexts<Inputs, Rows> {
    /// What the rows depend on besides the text.
    inputs: Option<Inputs>,
    /// Of each text the first entry that has it, and its rows.
    rows: HashMap<String, (usize, Rows)>,
    /// Those of the layout before, which the running one takes from.
    before: HashMap<String, Rows>,
}

impl<Inputs, Rows> Default for LaidTexts<Inputs, Rows> {
    fn default() -> Self {
        Self {
            inputs: None,
            rows: HashMap::new(),
            before: HashMap::new(),
        }
    }
}

impl<Inputs: PartialEq, Rows: Clone> LaidTexts<Inputs, Rows> {
    /// The entries from `index` on are laid out again.
    fn start(&mut self, index: usize) {
        let again = self.rows.extract_if(|_, (first, _)| *first >= index);
        self.before = again.map(|(text, (_, rows))| (text, rows)).collect();
    }

    /// The rows of `text`, which the entry `index` has, with `inputs`, from `lay` where none are
    /// held.
    fn rows(
        &mut self,
        inputs: Inputs,
        (index, text): (usize, &str),
        lay: impl FnOnce() -> Rows,
    ) -> Rows {
        let inputs = Some(inputs);
        if self.inputs != inputs {
            *self = Self {
                inputs,
                ..Self::default()
            };
        }
        if let Some((_, rows)) = self.rows.get(text) {
            return rows.clone();
        }
        let rows = self.before.remove(text).unwrap_or_else(lay);
        self.rows.insert(text.to_owned(), (index, rows.clone()));
        rows
    }

    /// What the transcript no longer shows is let go.
    fn end(&mut self) {
        self.before = HashMap::new();
    }
}

/// The last layout and the revision of each entry of `transcript`: as far as those are the same,
/// the layout still holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct KeptLayout<'a> {
    pub(super) cache: &'a LayoutCache,
    pub(super) entries: &'a [Revision],
}

#[derive(Debug, PartialEq, Eq)]
struct CachedLayout {
    inputs: LayoutInputs,
    above: Rc<Above>,
    entries: Vec<Revision>,
    places: Places,
    /// None until they are laid out.
    under: Option<Under>,
}

/// Where the entries of a layout stand.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Places {
    starts: Vec<Start>,
    end: Start,
    latest_shell: Option<usize>,
    /// What the summary that the running Turn may still add to counts.
    calling: Option<grouped::Counts>,
}

/// What stands under the entries. While a call runs it changes several times a second, and the
/// entries' rows stay.
#[derive(Debug, PartialEq, Eq)]
struct Under {
    live: Option<Live>,
    group: Option<Laid>,
    ruler: bool,
    spinner: bool,
    tip: bool,
}

#[derive(Debug, PartialEq, Eq)]
struct LayoutInputs {
    width: usize,
    prose: Option<usize>,
    reveal: bool,
    workspace: String,
    head: Option<Laid>,
    model: Option<String>,
    message: Option<&'static str>,
    info: Option<String>,
    startup: Option<String>,
    announcement: Option<String>,
    hidden_notices: Vec<String>,
    detailed: bool,
    focus: bool,
    live: Option<LiveCall>,
    verbose: bool,
    plain_code: bool,
    colours: Colours,
    opened: Vec<usize>,
    panel: bool,
}

impl Places {
    /// Those of no entry yet under the rows `above`.
    fn of_none(above: &Above) -> Self {
        Self {
            starts: Vec::new(),
            end: above.start(),
            latest_shell: None,
            calling: None,
        }
    }

    /// Takes the entries from `index` on away, also from `above`, where they stand.
    fn cut(&mut self, above: &mut Above, index: usize) {
        above.cut_entries(*self.starts.get(index).unwrap_or(&self.end));
        self.starts.truncate(index);
    }
}

impl Frame<'_> {
    /// The rows above the composer on a screen `width` cells wide: a blank row, the header, under
    /// what a teammate's view has over it (fixtures/background/teammate-view-tools-120x40.json), a
    /// blank row, the message, the notice under the header, each transcript entry after a blank row
    /// and the running Turn's thinking group after one; the rows of submitted lines and each
    /// entry's exclusive end.
    fn above(&self, width: usize) -> Rc<Above> {
        let above = self.kept_above(width);
        #[cfg(test)]
        self.assert_as_fresh(&above, width);
        above
    }

    /// Every layout a test draws is the one the frame gives without any kept part.
    #[cfg(test)]
    fn assert_as_fresh(&self, above: &Above, width: usize) {
        let counts = (LAYOUTS.get(), REPLY_LAYOUTS.get(), ECHO_LAYOUTS.get());
        let entries = ENTRY_LAYOUTS.get();
        let fresh = Frame {
            layout: None,
            ..self.clone()
        };
        let fresh = fresh.above_with(self.column(width), hidden::shown(), false);
        LAYOUTS.set(counts.0);
        REPLY_LAYOUTS.set(counts.1);
        ECHO_LAYOUTS.set(counts.2);
        ENTRY_LAYOUTS.set(entries);
        assert!(*above == fresh, "a kept layout is not the one made afresh");
    }

    /// [`Frame::above`], from the last layout as far as it still holds.
    fn kept_above(&self, width: usize) -> Rc<Above> {
        let width = self.column(width);
        let reveal = hidden::shown();
        let Some(KeptLayout { cache, entries }) = self.layout else {
            return Rc::new(self.above_with(width, reveal, false));
        };
        let under = Under {
            // Its mark blinks: the rest of a Turn keeps the layout.
            live: self.live.filter(|live| {
                let last = self.transcript.last();
                live.call == LiveCall::Other
                    || last.is_some_and(|entry| sum(entry, &mut Default::default()).is_some())
            }),
            group: self.group.clone(),
            ruler: self.scroll_test == Some(true),
            spinner: self.spinner.is_some(),
            tip: self.tip.is_some(),
        };
        let inputs = LayoutInputs {
            width,
            prose: MAX_PROSE_WIDTH.get(),
            reveal,
            workspace: self.workspace.into(),
            head: self.head.clone(),
            model: self.model.clone(),
            message: self.message,
            info: self.info.clone(),
            startup: self.startup.clone(),
            announcement: self.announcement.clone(),
            hidden_notices: self.hidden_notices.clone(),
            detailed: self.detailed,
            focus: self.focus,
            live: under.live.map(|live| live.call),
            verbose: self.verbose,
            plain_code: self.plain_code,
            colours: self.colours,
            opened: self.opened.clone(),
            panel: self.panel.is_some(),
        };
        let last = cache.last.take().filter(|last| last.inputs == inputs);
        let mut last = last.unwrap_or_else(|| {
            let above = self.over_entries(width);
            CachedLayout {
                inputs,
                entries: Vec::new(),
                places: Places::of_none(&above),
                above: Rc::new(above),
                under: None,
            }
        });
        let same = self.still_laid(&last, entries);
        let changed = last.under.is_none() || same < entries.len().max(last.entries.len());
        if changed || last.under.as_ref() != Some(&under) {
            // No one else holds the last layout: a frame gives it back once it is drawn.
            let above = Rc::make_mut(&mut last.above);
            above.cut(last.places.end.row);
            if changed {
                cache.replies.borrow_mut().start(same);
                cache.submitted.borrow_mut().start(same);
                cache.slash_prompts.borrow_mut().start(same);
                last.places.cut(above, same);
                self.lay_entries(above, &mut last.places, (width, reveal, false));
                cache.replies.borrow_mut().end();
                cache.submitted.borrow_mut().end();
                cache.slash_prompts.borrow_mut().end();
                last.entries.truncate(same);
                last.entries.extend(&entries[same..]);
            }
            self.lay_under(above, last.places.calling);
            last.under = Some(under);
        }
        let above = Rc::clone(&last.above);
        cache.last.replace(Some(last));
        above
    }

    /// How many of the first entries stand in this frame, whose entries have the revisions
    /// `entries`, as they do in `last`.
    fn still_laid(&self, last: &CachedLayout, entries: &[Revision]) -> usize {
        let pairs = last.entries.iter().zip(entries);
        let same = pairs.take_while(|(last, entry)| last == entry).count();
        if same == entries.len().max(last.entries.len()) {
            return same;
        }
        if self.focus || self.detailed {
            // The summaries of the focus view and the labels of the detailed one go over entries.
            return 0;
        }
        // A shell command before the last one shows less of its output.
        let shells = [last.places.latest_shell, self.latest_shell()];
        match shells[0] == shells[1] {
            true => same,
            false => shells.into_iter().flatten().fold(same, usize::min),
        }
    }

    fn latest_shell(&self) -> Option<usize> {
        let shell = |entry: &Entry| matches!(entry, Entry::Shell { .. });
        self.transcript.iter().rposition(shell)
    }

    /// [`Frame::above`], with a reply's hidden characters shown as markers when `reveal`.
    fn above_with(&self, width: usize, reveal: bool, classic: bool) -> Above {
        let mut above = self.over_entries(width);
        let mut places = Places::of_none(&above);
        self.lay_entries(&mut above, &mut places, (width, reveal, classic));
        self.lay_under(&mut above, places.calling);
        above
    }

    /// The rows over the first entry.
    fn over_entries(&self, width: usize) -> Above {
        let mut above = vec![String::new()];
        let mut copying = Copying::default();
        if let Some(head) = self.head.as_ref().filter(|_| !self.detailed) {
            copying.append(head.copying.clone(), above.len(), 0);
            above.extend(head.iter().cloned());
            above.push(String::new());
        }
        let header = header(width, self.workspace, self.model.as_deref());
        let mut roles = vec![Role::Plain; above.len()];
        roles.extend((0..header.len()).map(Role::Header));
        above.extend(header);
        above.push(String::new());
        if let Some(message) = self.message {
            above.extend(message.lines().map(String::from));
        }
        roles.resize(above.len(), Role::Plain);
        let [off, way] = safe_mode_rows(safe_mode::by(), width);
        roles.extend(off.iter().map(|_| Role::Warning));
        roles.extend(way.iter().map(|_| Role::Notice));
        above.extend(off);
        above.extend(way);
        above.extend(info_rows(self.info.as_deref(), width));
        above.extend(startup_rows(self.startup.as_deref(), width));
        above.extend(announcement_rows(self.announcement.as_deref(), width));
        above.extend(hidden_notice_rows(
            &self.hidden_notices,
            self.detailed,
            width,
        ));
        roles.resize(above.len(), Role::Plain);
        Above {
            rows: above,
            copying,
            prompts: Vec::new(),
            entry_ends: Vec::new(),
            roles,
            marks: Vec::new(),
            own: Vec::new(),
        }
    }

    /// Adds the entries after those of `places` to `laid`, where those stand, and to `places`.
    #[expect(
        clippy::cognitive_complexity,
        reason = "Builds the rows of all entries in one pass, which keeps the rows, their roles, marks and copied cells in step."
    )]
    fn lay_entries(
        &self,
        laid: &mut Above,
        places: &mut Places,
        (width, reveal, classic): (usize, bool, bool),
    ) {
        #[cfg(test)]
        LAYOUTS.set(LAYOUTS.get() + 1);
        let mut agent_label = None;
        let latest_shell = self.latest_shell();
        let first = places.starts.len();
        let mut entries = self.transcript.iter().enumerate().skip(first);
        let mut hidden = 0;
        // The entries of a focus summary a click opened: its first and its last.
        let mut shown_summary: Option<(usize, usize)> = None;
        // What the summary that the running Turn may still add to counts.
        let mut calling: Option<grouped::Counts> = None;
        while let Some((index, entry)) = entries.next() {
            #[cfg(test)]
            ENTRY_LAYOUTS.set(ENTRY_LAYOUTS.get() + 1);
            laid.roles.resize(laid.rows.len(), Role::Plain);
            // The entries a summary stands for start where it does.
            places.starts.resize(index + 1, laid.start());
            let Above {
                rows: above,
                copying,
                prompts,
                entry_ends,
                roles,
                marks,
                own,
            } = &mut *laid;
            let rendered;
            let in_summary = shown_summary.filter(|&(_, last)| index <= last);
            // The entry a summary row, not yet opened, stands for.
            let mut summarized = None;
            let run = match in_summary {
                None if self.focus && !self.detailed => self.summary_run(index),
                _ => None,
            };
            let entry = match (entry, run) {
                (_, Some((_, last))) => {
                    let mut counts = grouped::Counts::default();
                    let messages: usize = (self.transcript[index..=last].iter())
                        .filter_map(|entry| sum(entry, &mut counts))
                        .sum();
                    hidden += messages - 1;
                    if self.opened_by_click(index) {
                        shown_summary = Some((index, last));
                        entry
                    } else {
                        for _ in index..last {
                            entries.next();
                        }
                        let live = self.live_after(last);
                        match live.filter(|&call| counts.others > 0 || call == LiveCall::Other) {
                            Some(LiveCall::Joins) => continue,
                            Some(LiveCall::None | LiveCall::Other) => {
                                calling = Some(counts);
                                continue;
                            }
                            Some(LiveCall::Apart) | None => {}
                        }
                        summarized = Some(index);
                        rendered = Entry::Row(counts.summary());
                        &rendered
                    }
                }
                (Entry::Row(row), _) if hidden > 0 && row.starts_with("✻ Worked for ") => {
                    let noun = if hidden == 1 { "message" } else { "messages" };
                    rendered =
                        Entry::Row(format!("{row} · {hidden} {noun} hidden (/focus to show)"));
                    hidden = 0;
                    &rendered
                }
                // The focus view names no file a read attached (reopened-call-kinds-120x100.json,
                // loaded-focus).
                (Entry::Refusal(row), _)
                    if self.focus && !self.detailed && grouped::is_loaded(row) =>
                {
                    continue
                }
                (Entry::Group(members), _)
                    if self.focus
                        && !self.detailed
                        && members.iter().any(|m| m.kind == grouped::Kind::Loaded) =>
                {
                    let calls = members.iter().filter(|m| m.kind != grouped::Kind::Loaded);
                    rendered = Entry::Group(calls.cloned().collect());
                    &rendered
                }
                (Entry::Folded(folded), _) if self.detailed => folded,
                (Entry::CallError { detail, .. }, _) if self.detailed => {
                    rendered = Entry::ToolError(detail.clone());
                    &rendered
                }
                (entry, _) => entry,
            };
            let raw = entry;
            let filtered = printable::entry(raw, printable::Place::Drawn { reveal });
            let entry = filtered.as_ref();
            if matches!(
                entry,
                Entry::Summary(_) | Entry::Summarized(_) | Entry::ToolError(_) | Entry::Folded(_)
            ) && !self.detailed
            {
                continue;
            }
            // A group of Task calls alone draws nothing, not even the blank row above it.
            if matches!(entry, Entry::Group(members) if grouped::silent(members))
                && !(self.detailed && classic)
            {
                continue;
            }
            if !matches!(
                entry,
                Entry::ToolError(_)
                    | Entry::Refusal(_)
                    | Entry::CallError { .. }
                    | Entry::Pasted(_)
            ) {
                above.push(agent_label.take().unwrap_or_default());
            }
            // A result row under an expanded Agent call goes above the blank line that ends
            // the call's rows (fixtures/background/send-message-delivery-120x40.json, expanded).
            let under_agent = agent_label.is_some()
                && matches!(entry, Entry::Refusal(_))
                && above.last().is_some_and(String::is_empty);
            if under_agent {
                above.pop();
            }
            if let Entry::Submitted { .. } | Entry::SlashPrompt { .. } = entry {
                prompts.push(above.len());
            }
            match entry {
                Entry::Agent {
                    row,
                    result,
                    prompt,
                    label,
                    ..
                } if self.detailed => {
                    let mut laid = Laid::wrapped(row, width, "", "").selectable_call();
                    let text = result.as_deref().unwrap_or("Backgrounded agent");
                    laid.append(result_rows(&[text.to_owned()], width));
                    laid.push("  ⎿ \u{a0}Prompt:".into());
                    for line in prompt.lines() {
                        let column = width.saturating_sub(7);
                        laid.append(Laid::wrapped(line, column, "       ", "       "));
                    }
                    laid.push(String::new());
                    copying.append(laid.copying, above.len(), 0);
                    above.extend(laid.rows);
                    let padding = width.saturating_sub(1 + wrap::cells(label));
                    agent_label = Some(format!("{}{label}", " ".repeat(padding)));
                }
                Entry::Reply { text, label } => {
                    if let Some(label) = label
                        .as_ref()
                        .filter(|_| self.detailed && above.last().is_some_and(String::is_empty))
                    {
                        let padding = width.saturating_sub(1 + wrap::cells(label));
                        above.push(format!("{}{label}", " ".repeat(padding)));
                    }
                    // A reply's rows with the marks of their cells, two cells in, its Mermaid
                    // drawings in place; with hidden characters shown, each as its marker in
                    // inverse video.
                    let shown = mermaid::shown(text, Some(width));
                    let width = width.saturating_sub(2);
                    let prose = MAX_PROSE_WIDTH.get().unwrap_or(width);
                    let revealed = reveal.then(|| hidden::reveal(&shown));
                    let text = revealed.as_deref().unwrap_or(&shown);
                    let code = markdown::Code {
                        theme: (!self.plain_code).then(|| self.colours.theme_name()),
                        level: self.colours.level,
                    };
                    let struck = self.colours.struck;
                    let lay = |text: &str| {
                        let rows = || {
                            #[cfg(test)]
                            REPLY_LAYOUTS.set(REPLY_LAYOUTS.get() + 1);
                            let tables = markdown::Tables::Fitted;
                            markdown::layout(text, width, prose, struck, code, tables)
                        };
                        match self.layout {
                            Some(KeptLayout { cache, .. }) => {
                                let inputs = (width, prose, struck, code);
                                let mut replies = cache.replies.borrow_mut();
                                replies.rows(inputs, (index, text), rows)
                            }
                            None => rows(),
                        }
                    };
                    let (rows, mut row_marks, soft) = lay(text);
                    if let (Entry::Reply { text: raw, .. }, false) = (raw, reveal) {
                        let runs = reply_colours(raw, (&rows, &row_marks), code.level, |copy| {
                            lay(&mermaid::shown(copy, Some(width + 2))).0
                        });
                        own.resize(above.len(), Vec::new());
                        own.extend(runs);
                    }
                    // The reply's rows start after its two cells.
                    copying.append(soft, above.len(), 2);
                    if revealed.is_some() {
                        for (row, runs) in rows.iter().zip(&mut row_marks) {
                            runs.extend(
                                hidden::marker_cells(row)
                                    .into_iter()
                                    .map(|(from, to)| (from, to, markdown::Mark::Hidden)),
                            );
                        }
                    }
                    roles.resize(above.len(), Role::Plain);
                    marks.resize(above.len(), Vec::new());
                    for (index, (row, runs)) in
                        bulleted(rows).into_iter().zip(row_marks).enumerate()
                    {
                        let at = above.len();
                        roles.push(if index == 0 {
                            Role::Reply(at)
                        } else {
                            Role::Prose(at)
                        });
                        above.push(row);
                        marks.push(
                            runs.into_iter()
                                .map(|(from, to, mark)| (from + 2, to + 2, mark))
                                .collect(),
                        );
                    }
                }
                _ => {
                    // What a click opens the entry under: itself, or the first of its summary.
                    let in_summary = shown_summary.filter(|&(_, last)| index <= last);
                    let clicked = in_summary.map_or(index, |(first, _)| first);
                    let opened = self.opened_by_click(clicked);
                    let verbose = self.detailed || self.verbose || opened;
                    let preview = if !verbose && latest_shell.is_some_and(|last| index < last) {
                        results::shell_preview(entry, width)
                    } else {
                        None
                    };
                    let entry = preview.as_ref().map_or(entry, |(preview, _)| preview);
                    let copy = printable::marked(raw).map(|(kind, copy)| {
                        let preview = preview.as_ref();
                        let preview = preview.and_then(|_| results::shell_preview(&copy, width));
                        (kind, preview.map_or(copy, |(preview, _)| preview))
                    });
                    let file = matches!(entry, Entry::FileChange { .. } | Entry::FileError { .. });
                    // A missing tool's errors stand under the change, outside what a click opens.
                    let errors = match entry {
                        Entry::FileChange { rows, .. } => results::joined_errors(rows).len(),
                        _ => 0,
                    };
                    let cache = self.layout.map(|kept| (kept.cache, index));
                    let lay = |entry: &Entry| {
                        // Only the classic detailed transcript names a group's Task calls.
                        // Only the classic transcript names the key that shows a diff's rest.
                        let named =
                            classic && matches!(entry, Entry::Group(_) | Entry::ShellChange(_));
                        // The fullscreen renderer groups no call in its detailed transcript, and
                        // draws a call shown in place as its group's.
                        let alone = match (classic, self.detailed) {
                            (true, _) => Alone::Commands,
                            (false, true) => Alone::Every,
                            (false, false) => Alone::No,
                        };
                        let mut laid = match entry {
                            Entry::Submitted { line, result }
                            | Entry::SlashPrompt { line, result } => {
                                let command = matches!(entry, Entry::Submitted { .. });
                                let echo = echoed(line, command, width, cache);
                                submitted_rows(&echo, line, result, width)
                            }
                            _ => entry.laid_held(width, verbose, named, alone),
                        };
                        // A file result opened under a summary keeps its rows together
                        // (fixtures/terminal/replayed-results-120x40.json, the focus cases).
                        if opened && file && in_summary.is_none() {
                            laid.insert_blank(1);
                        }
                        // fixtures/terminal/result-clicks-120x40.json, seq open.
                        if opened && in_summary.is_none_or(|(_, last)| index == last) {
                            laid.insert_blank(laid.rows.len() - errors);
                        }
                        laid
                    };
                    let (laid, entry_roles) = ended_echo(entry, width).unwrap_or_else(|| {
                        let laid = lay(entry);
                        let mut entry_roles = entry_roles(entry, laid.rows.len(), width, cache);
                        match entry {
                            Entry::PeerMessage { .. } if verbose => {
                                entry_roles.fill(Role::Plain);
                                entry_roles[0] = Role::Sender;
                            }
                            Entry::AgentMessage { .. } if verbose => {
                                entry_roles.fill(Role::Plain);
                            }
                            Entry::PeerMessage { summary: None, .. } => {
                                entry_roles.fill(Role::Received);
                            }
                            Entry::Group(_) if self.detailed => {
                                mark_summary(&laid.rows, &mut entry_roles);
                            }
                            _ => {}
                        }
                        (laid, entry_roles)
                    });
                    let rows = laid.rows;
                    if let Some((kind, copy)) = copy {
                        let copy = lay(&copy).rows;
                        own.resize(above.len(), Vec::new());
                        own.extend(own_colours::runs(
                            kind,
                            &copy,
                            &rows,
                            &[],
                            self.colours.level,
                        ));
                    }
                    copying.append(laid.copying, above.len(), 0);
                    roles.resize(above.len(), Role::Plain);
                    let foldable = summarized.is_some()
                        || !verbose && (preview.is_some() || results::expandable(entry, width));
                    if opened
                        && !matches!(entry, Entry::Shell { .. })
                        && above.last().is_some_and(String::is_empty)
                    {
                        *roles.last_mut().unwrap() = Role::Opened(clicked);
                    }
                    let start = roles.len();
                    roles.extend(entry_roles);
                    let current = &mut roles[start..];
                    if opened || foldable {
                        // A shell command stays outside its output. A file title belongs to
                        // the opened box but is inert while the preview is folded.
                        let target = if opened {
                            Role::Opened(clicked)
                        } else {
                            Role::FoldedResult(index)
                        };
                        let own = current.len() - errors;
                        for role in current[..own].iter_mut().skip(usize::from(file && !opened)) {
                            if *role != Role::ShellInput {
                                *role = target;
                            }
                        }
                        if preview.is_some() {
                            *current.last_mut().unwrap() = Role::ShellMore(index);
                        }
                    } else if matches!(entry, Entry::Group(_)) && !verbose {
                        current.fill(Role::Group(index));
                    }
                    if matches!(entry, Entry::FileError { .. })
                        || matches!(entry, Entry::Group(members) if verbose && members.iter().any(|m| m.failed))
                    {
                        results::mark_errors(
                            &rows,
                            current,
                            entry,
                            opened.then_some(clicked),
                            foldable.then_some(index),
                        );
                    }
                    if !foldable
                        && matches!(
                            entry,
                            Entry::SuccessfulCall(_) | Entry::Rows(_) | Entry::FileChange { .. }
                        )
                    {
                        if let Some(header) = rows
                            .iter()
                            .position(|row| super::highlight::edit::result_header(row))
                        {
                            // An opened file result has a blank row after its title, but
                            // under a summary, and one after its last row, which under a
                            // summary only the last entry has.
                            let gap = usize::from(opened && file && in_summary.is_none());
                            let end = usize::from(
                                opened && file && in_summary.is_none_or(|(_, last)| index == last),
                            );
                            for offset in header + 1..rows.len() - end - errors {
                                roles[above.len() + offset] = Role::CallResult(index, offset - gap);
                            }
                        }
                    }
                    above.extend(rows);
                }
            }
            if under_agent {
                above.push(String::new());
            }
            if self.panel.is_some() || !self.detailed {
                entry_ends.push(above.len());
            }
        }
        laid.rows.extend(agent_label);
        laid.roles.resize(laid.rows.len(), Role::Plain);
        places.end = laid.start();
        places.latest_shell = latest_shell;
        places.calling = calling;
    }

    /// Adds what stands under the entries of `above`: the summary that the running Turn may still
    /// add to, which counts `calling`, the rows of what runs, the ruler of the scroll test and the
    /// room of the spinner.
    fn lay_under(&self, above: &mut Above, mut calling: Option<grouped::Counts>) {
        let rows = &mut above.rows;
        if let Some(live) = self.live {
            if live.call == LiveCall::Other {
                calling.get_or_insert_default().others += 1;
            }
            if let Some(counts) = calling {
                rows.push(String::new());
                rows.push(format!("{}{}…", live.blink, counts.words(true)));
            }
        }
        if let Some(group) = &self.group {
            rows.push(String::new());
            above.copying.append(group.copying.clone(), rows.len(), 0);
            rows.extend(group.iter().cloned());
        }
        if self.scroll_test == Some(true) && !self.detailed {
            rows.push(String::new());
            rows.extend(super::wheel::ruler(SCROLL_TEST_ROWS));
        }
        // At the bottom the spinner and its preceding gap take two rows, and its tip row one
        // more. Paging moves them out of view, so the hint can overlay the full viewport.
        if !self.detailed && self.panel.is_none() && self.spinner.is_some() {
            rows.extend([String::new(), String::new()]);
            rows.extend(self.tip.as_ref().map(|_| String::new()));
        }
        above.roles.resize(rows.len(), Role::Plain);
        above.marks.resize(rows.len(), Vec::new());
        above.own.resize(rows.len(), Vec::new());
    }

    /// On a screen `width` x `height`: how many of the draft's rows its area shows, how many rows
    /// above them it scrolls past to keep the cursor's row near its middle, and the footer rows
    /// under the lower rule.
    fn shown_draft(&self, width: usize, height: usize) -> (usize, usize, Vec<String>) {
        let rows = self.draft.rows.len();
        let area_rows = draft_area(height);
        let shown = rows.min(area_rows);
        let skipped = self
            .draft
            .cursor
            .0
            .saturating_sub(area_rows / 2)
            .min(rows - shown);
        let footer = if !has_footer_row(shown, height) {
            Vec::new()
        } else if let Some(columns) = self.shortcuts {
            let mut rows = shortcut_rows(width, columns);
            // Below 60x20 the panel was not measured. Show only the rows that fit.
            rows.truncate(height.saturating_sub(shown + 3));
            rows
        } else if let Some(footer) = &self.footer {
            footer_rows(footer, width)
        } else {
            vec![String::new()]
        };
        let mut footer = footer;
        footer.truncate(height.saturating_sub(shown + 3));
        (shown, skipped, footer)
    }

    fn status_height(&self, shown: usize, footer: usize, height: usize) -> usize {
        if footer == 0 || self.shortcuts.is_some() {
            0
        } else {
            self.status_rows
                .len()
                .min(height.saturating_sub(shown + 3 + footer))
        }
    }

    /// The composer's first row and how many transcript rows are above the notice row on a screen
    /// `width` x `height`, when the composer is shown and fits.
    fn room(&self, width: usize, height: usize) -> Option<(usize, usize)> {
        if self.panel.is_some() || self.detailed {
            return None;
        }
        let (shown, _, footer) = self.shown_draft(width, height);
        let lower = height
            .saturating_sub(footer.len() + self.status_height(shown, footer.len(), height) + 1);
        let top = lower.checked_sub(shown)?;
        Some((top, self.top_above(top).saturating_sub(2)))
    }

    /// The row over which the notice and what is above it stand, with the composer's first row at
    /// `top`: two rows higher while a question waits.
    fn top_above(&self, top: usize) -> usize {
        let panel = self.diff.as_ref().map_or(0, |panel| panel.rows.len() + 1);
        top.saturating_sub(2 * usize::from(self.waiting) + panel)
    }

    /// How many rows a panel above the composer can have on a screen `width` x `height`, with a
    /// blank row after it and one row above it; none where the composer is not shown.
    pub(super) fn free_above(&self, width: usize, height: usize) -> Option<usize> {
        let (top, _) = self.room(width, height)?;
        Some(self.top_above(top).saturating_sub(3))
    }

    /// Once new entries arrive, measuring from the bottom would move the text
    /// under the reader. All three autoScrollEnabled cases keep the same top.
    pub(super) fn scroll_start(&self, limit: usize) -> usize {
        match self.anchor {
            Some(anchor) if self.transcript.len() > anchor.entries => anchor.first.min(limit),
            _ => limit.saturating_sub(self.scroll),
        }
    }

    fn draw_selection(
        &self,
        area: Rect,
        buf: &mut Buffer,
        (above, copying): (&[String], &Copying),
        skipped: usize,
        shown: usize,
    ) {
        let width = usize::from(area.width);
        if let Some(selection) = self.selection {
            let range = selection.highlight(selection::View { skipped, shown }, width);
            let limit = if range.below || range.beside {
                usize::from(area.height)
            } else {
                shown
            };
            let bottom = if range.beside {
                skipped
            } else {
                skipped + shown
            };
            for (row, from, to) in range.runs(above, width, bottom, copying) {
                let drawn = row.checked_sub(skipped).filter(|_| row >= range.top);
                let Some(y) = drawn.filter(|&y| y < limit) else {
                    continue;
                };
                for x in from..to.min(width) {
                    if let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) {
                        if let Some(cell) = buf.cell_mut((area.x + x, area.y + y)) {
                            cell.set_style(Style::default().add_modifier(Modifier::REVERSED));
                        }
                    }
                }
            }
        }
    }

    /// The transcript's rows, how many of them are above the screen and how many rows the screen
    /// shows of them from its first, on a screen `width` x `height` with the composer: where a
    /// mouse report's cell is in the transcript.
    pub(super) fn transcript_view(
        &self,
        width: usize,
        height: usize,
    ) -> Option<(Rc<Above>, usize, usize)> {
        let above = self.above(width);
        let (skipped, shown) = self.shown_rows(&above, width, height)?;
        Some((above, skipped, shown))
    }

    /// [`Frame::transcript_view`] of the rows `above`.
    fn shown_rows(&self, above: &Above, width: usize, height: usize) -> Option<(usize, usize)> {
        // A dialog leaves the transcript's last rows above it, where a kept selection is drawn
        // and copied from (fixtures/terminal/scroll-bindings-120x40.json, ask-false).
        if let Some(panel) = &self.panel {
            let room = height.saturating_sub(panel.len());
            let mut skipped = above.rows.len().saturating_sub(room);
            if self.scroll_test.is_some() {
                skipped = skipped.saturating_sub(self.scroll);
            }
            return Some((skipped, room));
        }
        let room = if self.detailed {
            height.saturating_sub(3)
        } else {
            self.room(width, height)?.1
        };
        let skipped = self.scroll_start(above.rows.len().saturating_sub(room));
        let shown = if let Some(menu) = &self.menu {
            room.saturating_sub(menu.fullscreen(width).len())
        } else {
            room
        };
        Some((skipped, shown))
    }

    /// Read the composer's or panel's actual cells, including its rules,
    /// cursor text and status line. Only copying or selecting a word needs
    /// this buffer. Ordinary drag reports reuse the transcript layout.
    fn fixed_rows(
        &self,
        above: &Above,
        (width, height): (usize, usize),
        top: usize,
    ) -> Vec<String> {
        let area = Rect::new(0, 0, width as u16, height as u16);
        let mut buf = Buffer::empty(area);
        self.draw(area, &mut buf, above);
        (top..height)
            .map(|y| {
                let mut line = String::new();
                let mut x = 0;
                while x < width {
                    let symbol = buf[(x as u16, y as u16)].symbol();
                    line.push_str(symbol);
                    x += wrap::cells(symbol).max(1);
                }
                line
            })
            .collect()
    }

    /// What a double click reads at the screen cell (`row`, `column`): the row's text, the cells
    /// at its start that are never selected, and the columns of the URL under the cell.
    pub(super) fn word_row(
        &self,
        view: &(Rc<Above>, usize, usize),
        screen: (usize, usize),
        row: usize,
        column: usize,
    ) -> selection::WordRow {
        let columns = |url: super::reply_links::Url| (url.from, url.to);
        let (above, skipped, shown) = view;
        if row >= *shown {
            // Drawn once for both the text and its URL.
            let rows = self.fixed_rows(above, screen, row);
            let line = rows.into_iter().next().unwrap_or_default();
            let url = super::reply_links::under(
                |offset| (offset == 0).then_some((line.as_str(), 0)),
                column,
            );
            return (line, 0, url.map(columns));
        }
        let url = self.url_at(view, screen, row, column).map(columns);
        let at = skipped + row;
        above.rows.get(at).map_or_else(Default::default, |text| {
            (text.clone(), above.copying.gutter(&above.rows, at), url)
        })
    }

    /// The URL under the cell (`row`, `column`) of a screen row the transcript shows, with its
    /// first and last columns in that row. It is also read from the rows on the screen that a
    /// wrap joins to that row (fixtures/terminal/double-click-url-120x40.json).
    pub(super) fn url_at(
        &self,
        view: &(Rc<Above>, usize, usize),
        screen: (usize, usize),
        row: usize,
        column: usize,
    ) -> Option<super::reply_links::Url> {
        let (above, skipped, shown) = view;
        let at = skipped + row;
        // The rows whose text the screen shows.
        let drawn =
            skipped + usize::from(self.first_row_is_covered(view, screen)?)..skipped + shown;
        super::reply_links::under(
            |offset| {
                let index = at.checked_add_signed(offset)?;
                if !drawn.contains(&index) {
                    return None;
                }
                let text = above.rows.get(index)?;
                // The wrap between this row and the one towards the clicked row left nothing out.
                let joint = match offset.signum() {
                    -1 => Some(index + 1),
                    1 => Some(index),
                    _ => None,
                };
                if let Some(joint) = joint {
                    above
                        .copying
                        .join(joint)
                        .filter(|join| join.trailing == 0 && join.skipped == 0)?;
                }
                let gutter = above.copying.gutter(&above.rows, index);
                let start = above.copying.join(index).map_or(0, |join| join.column);
                Some((text.as_str(), start.max(gutter)))
            },
            column,
        )
    }

    /// Whether the transcript's first row on the screen is hidden, under a pinned prompt or left
    /// blank, or nothing where the screen has no room for the composer.
    fn first_row_is_covered(
        &self,
        (above, skipped, shown): &(Rc<Above>, usize, usize),
        screen: (usize, usize),
    ) -> Option<bool> {
        if self.detailed {
            // No prompt is pinned there.
            return Some(first_row_covered(above, *skipped, *skipped));
        }
        let room = match (&self.panel, &self.menu) {
            (None, Some(_)) => self.room(screen.0, screen.1)?.1,
            _ => *shown,
        };
        let bottom = above.rows.len().saturating_sub(room);
        Some(first_row_covered(above, *skipped, bottom))
    }

    /// The URL a click on the screen cell (`row`, `column`) is on: the OSC 8 target the cell was
    /// drawn with, a footer badge's among them, else the URL its text shows
    /// (chunk-jejvrp4j.js `getHyperlinkAt`). The draft's input box takes its own clicks, so
    /// there is none in the draft, and the pinned prompt hides what is under it
    /// (fixtures/terminal/url-clicks-120x40.json, draft).
    pub(super) fn link_at(
        &self,
        view: &(Rc<Above>, usize, usize),
        (width, height): (usize, usize),
        (row, column): (usize, usize),
        conversation: &super::conversation::Conversation,
    ) -> Option<String> {
        if column >= width || self.draft_cell(width, height, row, column).is_some() {
            return None;
        }
        let (above, skipped, shown) = view;
        if row < *shown {
            if row == 0 && self.first_row_is_covered(view, (width, height))? {
                return None;
            }
            let marks = above.marks.get(skipped + row);
            if let Some(url) = marks.and_then(|marks| super::reply_links::marked(marks, column)) {
                return Some(url);
            }
            let found = self.url_at(view, (width, height), row, column)?;
            // The box of a rejected plan as wide as the screen may have cut a URL that fills it.
            let line = &above.rows[skipped + row];
            let boxed = line.starts_with("     │ ") && line.ends_with(" │");
            let edge = self.column(width);
            let cut = boxed && wrap::cells(line) == edge && found.to + 3 == edge;
            return (!cut).then_some(found.url);
        }
        let rows = self.fixed_rows(above, (width, height), *shown);
        let at = row - shown;
        let badge = |row: &String| Some(conversation.footer.link_at(row, column)?.to_owned());
        let badge = rows.last().filter(|_| row + 1 == height).and_then(badge);
        let text = conversation.panel_text();
        badge.or_else(|| super::reply_links::below(&rows, at, column, width, text.as_deref()))
    }

    pub(super) fn selected_text(&self, screen: (usize, usize)) -> String {
        let Some(selection) = self.selection else {
            return String::new();
        };
        let Some((above, skipped, shown)) = self.transcript_view(screen.0, screen.1) else {
            return String::new();
        };
        let selection = selection.highlight(selection::View { skipped, shown }, screen.0);
        if selection.beside {
            let rows = self.fixed_rows(&above, screen, 0);
            return selection.text(&above.rows, screen.0, skipped, &above.copying, &rows);
        }
        // The spinner and its tip are drawn over the blank rows the transcript ends with, so
        // those of them on the screen are read as drawn
        // (fixtures/terminal/fixed-selection-scroll-120x40.json, up and down).
        let written = above.rows.iter().rposition(|row| !row.is_empty());
        let written = written.map_or(0, |last| last + 1);
        let end = skipped + shown;
        let (bottom, below) = if selection.below || written < end {
            let bottom = written.clamp(skipped, end);
            let mut rows = self.fixed_rows(&above, screen, bottom - skipped);
            if !selection.below {
                rows.truncate(end - bottom);
            }
            (bottom, rows)
        } else {
            (above.rows.len(), Vec::new())
        };
        selection.text(&above.rows, screen.0, bottom, &above.copying, &below)
    }

    /// The draft's row and the cell column in its text that the screen cell (`row`, `column`)
    /// shows on a screen `width` x `height`: where a click there puts the cursor. The rows the
    /// area scrolled away count, and the pointer's two cells, as the indent of the rows under
    /// it, are not the text's (chunk-7efwbsvy.js `ZRt`: the input box's `onClick`, `Jk`;
    /// fixtures/terminal/draft-clicks-120x40.json, scrolled and single).
    pub(super) fn draft_cell(
        &self,
        width: usize,
        height: usize,
        row: usize,
        column: usize,
    ) -> Option<(usize, usize)> {
        let (top, _) = self.room(width, height)?;
        let (shown, skipped, _) = self.shown_draft(width, height);
        let local = row.checked_sub(top).filter(|&local| local < shown)?;
        Some((skipped + local, column.checked_sub(2)?))
    }

    /// Ratatui's diff has no hyperlink attribute. Repaint just the linked cells,
    /// preserving selection styles and skipping text covered by a prompt or menu.
    pub(super) fn reply_links(&self, buf: &Buffer) -> String {
        let width = usize::from(buf.area.width);
        let mut out = String::new();
        let Some((above, skip, room)) = self.transcript_view(width, usize::from(buf.area.height))
        else {
            return out;
        };
        for (y, runs) in above.marks.iter().skip(skip).take(room).enumerate() {
            for run @ (from, to, mark) in runs {
                if !matches!(mark, markdown::Mark::Link(_)) || *to > width {
                    continue;
                }
                let row = &above.rows[skip + y];
                let mut x = 0;
                let mut label = String::new();
                for g in row.graphemes(true) {
                    if x >= *to {
                        break;
                    }
                    if x >= *from {
                        if buf[(x as u16, y as u16)].symbol() != g {
                            label.clear();
                            break;
                        }
                        label.push_str(g);
                    }
                    x += wrap::cells(g);
                }
                if !label.is_empty() && !label.contains(char::is_control) && x == *to {
                    out.push_str(&format!("\x1b[{};{}H", y + 1, from + 1));
                    out.push_str(&styled_row(
                        &label,
                        buf,
                        y as u16,
                        *from,
                        std::slice::from_ref(run),
                    ));
                }
            }
        }
        out
    }

    /// The call the running Turn shows, when it may still add to a summary that ends at `last`.
    fn live_after(&self, last: usize) -> Option<LiveCall> {
        let live = self.live.filter(|_| last + 1 == self.transcript.len());
        live.map(|live| live.call)
    }

    /// The first and the last entry of the focus summary that stands for the one at `at`: the
    /// calls that follow each other when one is of another tool, and file changes alone otherwise.
    fn summary_run(&self, at: usize) -> Option<(usize, usize)> {
        let entries = self.transcript;
        let run = |joins: fn(&Entry) -> bool| {
            if !joins(&entries[at]) {
                return None;
            }
            // The summary of a compaction between two calls draws nothing here.
            let reach = |others: &mut dyn Iterator<Item = &Entry>| {
                others
                    .take_while(|e| joins(e) || matches!(e, Entry::Summary(_)))
                    .enumerate()
                    .filter(|(_, e)| joins(e))
                    .last()
                    .map_or(0, |(i, _)| i + 1)
            };
            let before = reach(&mut entries[..at].iter().rev());
            Some((at - before, at + reach(&mut entries[at + 1..].iter())))
        };
        let (first, last) = run(|entry| sum(entry, &mut Default::default()).is_some())?;
        let mut counts = grouped::Counts::default();
        for entry in &entries[first..=last] {
            sum(entry, &mut counts);
        }
        if counts.others > 0 || self.live_after(last) == Some(LiveCall::Other) {
            return Some((first, last));
        }
        run(|entry| changed_lines(entry).is_some())
    }

    /// The entry a click opens `index` under: itself, or in the focus view the first of those its
    /// summary stands for.
    fn clicked_entry(&self, index: usize) -> usize {
        let run = match self.focus && !self.detailed {
            true => self.summary_run(index),
            false => None,
        };
        run.map_or(index, |(first, _)| first)
    }

    /// Whether the entry at `index` is drawn opened by a click: only where the transcript draws
    /// its entries collapsed.
    fn opened_by_click(&self, index: usize) -> bool {
        !self.detailed && !self.verbose && self.opened.contains(&index)
    }

    fn jump_pill(&self, width: usize, view: selection::View) -> Option<(usize, String)> {
        if self.selection.is_some_and(|held| !held.scrolled_away(view)) {
            return None;
        }
        // The hint clears one cell on each side of it.
        // Each run of replies below the held view is one new message (chunk-95501bc6.js
        // `pP`): another entry between two replies starts a new run.
        let new = self.anchor.map_or(0, |anchor| {
            let mut after_reply = false;
            let mut runs = 0;
            for entry in self.transcript.iter().skip(anchor.entries) {
                let reply = matches!(entry, Entry::Reply { .. });
                runs += usize::from(reply && !after_reply);
                after_reply = reply;
            }
            runs
        });
        let hint = match new {
            0 => SCROLLED.to_owned(),
            1 => "1 new message (ctrl+End) ↓".to_owned(),
            n => format!("{n} new messages (ctrl+End) ↓"),
        };
        // Both labels start at column 47 at 120 columns, even though the
        // new-message label has one fewer cell.
        let column = width.saturating_sub(wrap::cells(SCROLLED)) / 2;
        Some((column, format!(" {hint} ")))
    }

    /// A release and a motion hit the same visible cells. The painted background
    /// of an opened box fills its otherwise blank cells (chunk-jejvrp4j.js, Do and br).
    pub(super) fn target(
        &self,
        view: &(Rc<Above>, usize, usize),
        width: usize,
        height: usize,
        mouse: super::keys::Mouse,
    ) -> Option<Target> {
        if self.detailed {
            return None;
        }
        let (row, jump) = self.pointer_row(view, width, height, mouse)?;
        if jump {
            return Some(Target::Jump);
        }
        let above = &view.0;
        let role = *above.roles.get(row)?;
        let index = match role {
            Role::CallResult(i, _) if self.opened_by_click(self.clicked_entry(i)) => {
                self.clicked_entry(i)
            }
            Role::Failed(Some(i), _) => i,
            Role::Group(i) | Role::Opened(i) | Role::FoldedResult(i) | Role::ShellMore(i) => i,
            _ => return None,
        };
        let painted = self.opened_by_click(index) && self.colours.panel_palette().is_some();
        (painted || !blank(&above.rows[row], mouse.column)).then_some(Target::Result(index))
    }

    fn pointer_row(
        &self,
        (above, skipped, room): &(Rc<Above>, usize, usize),
        width: usize,
        height: usize,
        mouse: super::keys::Mouse,
    ) -> Option<(usize, bool)> {
        if self.panel.is_some() || mouse.column >= self.column(width) {
            return None;
        }
        let (skipped, room) = (*skipped, *room);
        let end = room;
        if mouse.row >= end {
            return None;
        }
        let full_room = if self.menu.is_some() {
            self.room(width, height)?.1
        } else {
            room
        };
        let bottom = above.rows.len().saturating_sub(full_room);
        let row = skipped + mouse.row;
        if self.detailed {
            return Some((row, false));
        }
        if skipped < bottom && mouse.row + 1 == end {
            let view = selection::View {
                skipped,
                shown: end,
            };
            if let Some((start, hint)) = self.jump_pill(self.column(width), view) {
                if (start..start + wrap::cells(&hint)).contains(&mouse.column) {
                    return Some((row, true));
                }
            }
        }
        if row == skipped && first_row_covered(above, skipped, bottom) {
            return None;
        }
        Some((row, false))
    }

    /// How many rows the transcript area of a screen `width` x `height` has, and how far it can
    /// scroll up. Panels that fit can handle paging within their own viewport.
    pub fn scroll_bounds(&self, width: usize, height: usize) -> Option<(usize, usize)> {
        if let (Some(panel), Some(_)) = (&self.panel, self.scroll_test) {
            let room = height.saturating_sub(panel.len());
            let above = self.above(width);
            return Some((room, above.rows.len().saturating_sub(room)));
        }
        if let Some(panel) = &self.panel {
            return (panel.len() > height).then(|| (height, panel.len() - height));
        }
        let room = if self.detailed {
            height.saturating_sub(3)
        } else {
            self.room(width, height)?.1
        };
        let above = self.above(width);
        Some((room, above.rows.len().saturating_sub(room)))
    }
}

/// The rows of a conversation's `entry` as the transcript draws it among others, the blank row
/// above it included; `detailed`, as the detailed transcript does.
pub(super) fn entry_rows(entry: &Entry, width: usize, detailed: bool) -> Vec<String> {
    let frame = Frame {
        transcript: std::slice::from_ref(entry),
        detailed,
        ..Frame::default()
    };
    // The header between its two blank rows.
    let above = header(width, frame.workspace, None).len() + 2;
    let rows = frame.above_with(width, false, false).rows;
    rows.into_iter().skip(above).collect()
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

/// The company announcement under the header, each row after [`STARTUP`], its text wrapped at
/// spaces in the screen's width less those two cells and a word wider than that broken
/// (fixtures/terminal/company-announcements-120x40.json, wrap launches).
pub(super) fn announcement_rows(announcement: Option<&str>, width: usize) -> Vec<String> {
    let Some(text) = announcement else {
        return Vec::new();
    };
    wrap::words(text, width.saturating_sub(2))
        .into_iter()
        .map(|row| format!("{STARTUP}{row}"))
        .collect()
}

/// Notices that only the detailed transcript shows: there each after a blank row, two cells in,
/// and elsewhere folded into one row that counts them (fixtures/terminal/powerup-120x40.json,
/// b-banner).
fn hidden_notice_rows(notices: &[String], detailed: bool, width: usize) -> Vec<String> {
    if !detailed {
        let noun = match notices.len() {
            0 => return Vec::new(),
            1 => "notice",
            _ => "notices",
        };
        let count = notices.len();
        return vec![format!("  {count} more {noun} hidden (ctrl+o to expand)")];
    }
    let mut rows = Vec::new();
    for text in notices {
        rows.push(String::new());
        rows.extend(
            wrap::words(text, width.saturating_sub(2).max(1))
                .into_iter()
                .map(|row| format!("  {row}")),
        );
    }
    rows
}

/// The information notice under the header, its text wrapped at spaces two cells in, the first
/// row after [`INFO`]: 'ℹ Started without --add-dir {folder} · use /add-dir to add a directory'
/// breaks after 'add a' once it passes the screen's width
/// (fixtures/authorization/read-outside-prompt-120x40.json, cases[2]).
fn info_rows(info: Option<&str>, width: usize) -> Vec<String> {
    let Some(text) = info else {
        return Vec::new();
    };
    wrap::words(text, width.saturating_sub(2).max(1))
        .into_iter()
        .enumerate()
        .map(|(index, row)| match index {
            0 => format!("{INFO}{row}"),
            _ => format!("  {row}"),
        })
        .collect()
}

/// What safe mode says as long as the Session is open: what is off, and how to leave it.
pub(super) fn safe_mode_texts(by: By) -> [String; 2] {
    let way = by.way_out_first();
    let way = format!("{way} to turn customizations back on");
    [SAFE_MODE_OFF.to_owned(), way]
}

/// [`safe_mode_texts`] under the header, wrapped two cells in: the rows of
/// each (fixtures/settings/safe-mode-120x40.json, start and variable).
fn safe_mode_rows(by: Option<By>, width: usize) -> [Vec<String>; 2] {
    let Some(by) = by else {
        return Default::default();
    };
    let indented = |text: &str, first: &str| -> Vec<String> {
        let rows = wrap::words(text, width.saturating_sub(2).max(1));
        let lead = |at| if at == 0 { first } else { "  " };
        (rows.into_iter().enumerate())
            .map(|(at, row)| format!("{}{row}", lead(at)))
            .collect()
    };
    let [off, way] = safe_mode_texts(by);
    [indented(&off, "⚠ "), indented(&way, "  ")]
}

/// The classic renderer's rows printed once above its frame: the header, then the message, if
/// any, between blank rows, the notice of safe mode, the information notice, the notice under the
/// header and the company announcement.
pub fn classic_header(
    width: usize,
    workspace: &str,
    message: Option<&str>,
    model: Option<&str>,
    info: Option<&str>,
    startup: Option<&str>,
    announcement: Option<&str>,
) -> Vec<String> {
    let shown = |text: Option<&str>| text.map(|text| printable::line(text.to_owned()));
    let [model, info, startup, announcement] = [model, info, startup, announcement].map(shown);
    let workspace = printable::line(workspace.to_owned());
    let mut rows = header(width, &workspace, model.as_deref());
    rows.push(String::new());
    if let Some(message) = message {
        rows.push(message.into());
        rows.push(String::new());
    }
    let safe = safe_mode_rows(safe_mode::by(), width).concat();
    if !safe.is_empty() {
        rows.extend(safe);
        rows.push(String::new());
    }
    let info = info_rows(info.as_deref(), width);
    if !info.is_empty() {
        rows.extend(info);
        rows.push(String::new());
    }
    let startup = startup_rows(startup.as_deref(), width);
    if !startup.is_empty() {
        rows.extend(startup);
        rows.push(String::new());
    }
    // The announcement takes the second blank row's place
    // (fixtures/terminal/company-announcements-120x40.json, ann-one-classic).
    rows.extend(announcement_rows(announcement.as_deref(), width));
    rows.push(String::new());
    rows
}

/// The command and blank row above the busy classic frame at the switch.
pub fn echo(command: &str) -> [String; 2] {
    [
        format!("{} {command}", super::glyphs::glyphs().pointer),
        String::new(),
    ]
}

/// Whether the screen's first row shows something else than the transcript's row `skipped`: a
/// blank for the lone last row of a clipped entry or, scrolled up from `bottom`, the pinned prompt.
fn first_row_covered(above: &Above, skipped: usize, bottom: usize) -> bool {
    (skipped > 0 && above.entry_ends.contains(&(skipped + 1)))
        || (skipped < bottom && above.prompts.iter().any(|&prompt| prompt <= skipped))
}

/// The classic renderer's frame on a screen `width` columns wide and `height` rows high, drawn
/// inline below its header: a rule, the draft growing downward with its cursor cell in inverse
/// video, a rule, and the open list, or else the footer row, whose notice ends two cells before
/// the right edge. The consent panel takes the frame's place, and a running Turn's spinner and a
/// blank row come before it.
pub fn classic_frame(width: usize, height: usize, frame: &Frame) -> Vec<String> {
    // A panel's leading blank rows keep the fullscreen transcript off its rule; inline, the panel
    // starts at its rule.
    if let Some(panel) = &frame.panel {
        if let Some(plan) = &frame.plan {
            // rewrite_inline ends with CRLF. Leave that cursor row free
            // and keep each visible panel row on one physical line.
            let hidden = panel.len().saturating_sub(height.saturating_sub(1));
            plan.rendered(hidden, width, height);
            let mut rows: Vec<_> = panel[hidden..].iter().map(|row| cut(row, width)).collect();
            if let Some((row, column)) = frame.panel_cursor {
                if let Some(line) = row.checked_sub(hidden).and_then(|i| rows.get_mut(i)) {
                    if column < width {
                        *line = inverse_at(line, column);
                    }
                }
            }
            return rows;
        }
        let mut rows: Vec<_> = panel
            .iter()
            .skip_while(|row| row.is_empty())
            .cloned()
            .collect();
        if let Some(guide) = panel.iter().rposition(|row| !row.is_empty()) {
            let leading = panel.len() - rows.len();
            if frame.panel_styles.iter().any(|&(row, from, _, style)| {
                row == guide
                    && from == 2
                    && frame
                        .colours
                        .panel_palette()
                        .is_some_and(|p| style == p.secondary)
            }) {
                frame.colours.classic_guide(&mut rows[guide - leading]);
            }
        }
        if let (Some((1, column, cells)), Some(strip)) = (frame.panel_inverse, rows.get_mut(1)) {
            super::plugin_panel::mark_classic(strip, column, cells);
        }
        if let Some(group) = &frame.group {
            rows.splice(0..0, group.iter().cloned().chain([String::new()]));
        }
        return rows;
    }
    if frame.detailed {
        return classic_detailed(width, height, frame).1;
    }
    // Waiting prompts are measured in fullscreen only. Keep the same group inline.
    let mut rows = frame.group.clone().unwrap_or_default().rows;
    if !rows.is_empty() {
        rows.push(String::new());
    }
    if let Some(spinner) = &frame.spinner {
        rows.push(spinner.clone());
        rows.extend(frame.tip.clone());
        rows.push(String::new());
    }
    if frame.waiting {
        rows.extend([String::new(), super::typing::WAITING.to_owned()]);
    }
    if let Some(panel) = &frame.diff {
        for (index, text) in panel.rows.iter().enumerate() {
            rows.push(match panel.inverse {
                Some((row, from, to)) if row == index => {
                    inverse_runs(text, &[(index, from, to - from)], index)
                }
                _ => text.clone(),
            });
        }
        rows.push(String::new());
    }
    rows.push(frame.draft.upper_rule(width, None));
    let (cursor_row, cursor_column) = frame.draft.cursor;
    for (index, text) in frame.draft.rows.iter().enumerate() {
        let misspelled: Vec<_> = frame
            .draft
            .misspelled
            .iter()
            .filter(|cell| cell.0 == index)
            .map(|&(_, column, count, style)| (column, column + count, style))
            .collect();
        rows.push(match &frame.draft.selection {
            Some(cells) => inverse_runs(text, cells, index),
            None if !misspelled.is_empty() => marked_row(
                text,
                &misspelled,
                (index == cursor_row).then_some(cursor_column),
            ),
            None if index == cursor_row => inverse_at(text, cursor_column),
            None => text.clone(),
        });
    }
    rows.push(rule(width));
    if let Some(menu) = frame.menu.as_ref() {
        rows.extend(menu.classic(width, height));
        return rows;
    }
    if frame.shortcuts.is_some() {
        rows.extend(frame.shown_draft(width, height).2);
        return rows;
    }
    rows.extend(frame.status_rows.iter().map(super::status_line::classic));
    let left = frame.footer.as_deref().unwrap_or_default();
    // The agent panel's rows follow the footer's first row and the notice beside or under it
    // (fixtures/terminal/subagent-status-line-120x40.json `classic`).
    let (left, panel) = left.split_once('\n').unwrap_or((left, ""));
    let panel = panel
        .split_terminator('\n')
        .map(|row| row.chars().take(width).collect::<String>());
    let left_only = || manual_row(left, width).unwrap_or_else(|| left.to_owned());
    let footer = match &frame.notice {
        Some(notice) => {
            let used = wrap::cells(left) + wrap::cells(notice);
            match width.saturating_sub(2).checked_sub(used) {
                Some(pad) => format!("{left}{}{notice}", " ".repeat(pad)),
                // composer-narrow-classic.json: keep the same end column below the footer.
                None if notice.ends_with(" · /effort") && wrap::cells(notice) + 2 <= width => {
                    rows.push(left_only());
                    ending_at(notice, width - 2)
                }
                None => left_only(),
            }
        }
        None => left_only(),
    };
    rows.push(footer);
    rows.extend(panel);
    rows
}

/// The classic renderer's detailed transcript: its rows that do not fit on the screen, which go to
/// the scrollback when it opens (compact-detail-120x40.json, classic-plain), and its frame.
pub(super) fn classic_detailed(
    width: usize,
    height: usize,
    frame: &Frame,
) -> (Vec<String>, Vec<String>) {
    // Classic caps messages, not the number of terminal rows (chunk-95501bc6.js, _l).
    let messages = frame
        .transcript
        .iter()
        .enumerate()
        .rev()
        .flat_map(|(index, entry)| {
            let count = match entry {
                Entry::Group(members) => members.len(),
                Entry::Submitted { .. }
                | Entry::SlashPrompt { .. }
                | Entry::Reply { .. }
                | Entry::Tool { .. }
                | Entry::Workflow { .. }
                | Entry::Agent { .. } => 1,
                _ => 0,
            };
            (0..count).rev().map(move |offset| (index, offset))
        })
        .collect::<Vec<_>>();
    let hidden = messages.len().saturating_sub(30);
    let (start, offset) = if hidden > 0 && !frame.show_all {
        messages[29]
    } else {
        (0, 0)
    };
    let mut transcript = std::borrow::Cow::Borrowed(&frame.transcript[start..]);
    if offset > 0 {
        if let Entry::Group(members) = &mut transcript.to_mut()[0] {
            members.drain(..offset);
        }
    }
    let capped = Frame {
        transcript: &transcript,
        ..frame.clone()
    };
    // The classic renderer's hidden characters are not measured: no markers there.
    let Above {
        mut rows,
        roles,
        own,
        ..
    } = capped.above_with(width, false, true);
    let columns = u16::try_from(width).ok();
    let columns = columns.filter(|_| frame.colours.panel_palette().is_some());
    if let Some(columns) = columns {
        for (row, role) in rows.iter_mut().zip(roles) {
            if role == Role::Summary {
                *row = painted_row(row, role, columns, frame.colours);
            }
        }
    }
    for (row, runs) in rows.iter_mut().zip(&own) {
        *row = classic_own_row(std::mem::take(row), runs);
    }
    rows.remove(0);
    if hidden > 0 {
        let action = if frame.show_all { "hide" } else { "show" };
        // A titled divider across the screen (chunk-vxsfc8sq.js, vv).
        let title = format!("ctrl+e to {action} {hidden} previous messages");
        let spare = width.saturating_sub(wrap::cells(&title) + 2);
        let left: String = std::iter::repeat_n(RULE, spare / 2).collect();
        let right: String = std::iter::repeat_n(RULE, spare - spare / 2).collect();
        let marker = format!("{left} {title} {right}");
        let index = rows
            .len()
            .min(header(width, frame.workspace, frame.model.as_deref()).len());
        rows.insert(index, marker);
    }
    rows.push(String::new());
    let skip = rows.len().saturating_sub(height.saturating_sub(3));
    let scrolled = rows.drain(..skip).collect();
    rows.push(rule(width));
    let action = if frame.show_all {
        "collapse"
    } else {
        "show all"
    };
    let mut footer = format!("{DETAILED_FOOTER} · ctrl+e to {action}");
    let cells = wrap::cells(&footer);
    if width >= cells + 9 {
        footer.push_str(&" ".repeat(width - cells - 8));
        footer.push_str("verbose");
    }
    rows.push(footer);
    (scrolled, rows)
}

/// `text`, the draft's row `row`, with the selected `cells` on it in inverse video, a cell past
/// its end as an inverse space.
fn inverse_runs(text: &str, cells: &[(usize, usize, usize)], row: usize) -> String {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &(_, column, count) in cells.iter().filter(|cell| cell.0 == row) {
        match runs.last_mut() {
            Some(run) if run.1 == column => run.1 += count,
            _ => runs.push((column, column + count)),
        }
    }
    let mut text = text.to_owned();
    for &(start, end) in runs.iter().rev() {
        let (mut from, mut to, mut used) = (None, None, 0);
        for (at, c) in text.char_indices() {
            if used == start && from.is_none() {
                from = Some(at);
            }
            if used == end {
                to = Some(at);
                break;
            }
            used += draft::cells(c);
        }
        let from = from.unwrap_or(text.len());
        let to = to.unwrap_or(text.len());
        let pad = " ".repeat(end.saturating_sub(start.max(used)));
        text = format!(
            "{}\x1b[7m{}{pad}\x1b[27m{}",
            &text[..from],
            &text[from..to],
            &text[to..]
        );
    }
    text
}

/// `text`, a draft row of the classic renderer, with the cells `marks` (first column, end
/// column, style) in their styles, misspelled words, and the drawn cursor at `cursor` in inverse
/// video, as [`inverse_at`] draws it (fixtures/terminal/draft-spelling-120x40.json, classic).
fn marked_row(text: &str, marks: &[(usize, usize, Style)], cursor: Option<usize>) -> String {
    const OFF: &str = "\x1b[24m\x1b[39m";
    let mut out = String::new();
    let mut used = 0;
    let mut open: Option<usize> = None;
    let mut cursor_drawn = false;
    // A word's cells come one grapheme at a time: one run for each word.
    let mut runs: Vec<(usize, usize, Style)> = Vec::new();
    for &(from, to, style) in marks {
        match runs.last_mut() {
            Some(last) if last.1 == from && last.2 == style => last.1 = to,
            _ => runs.push((from, to, style)),
        }
    }
    let marks = &runs;
    for grapheme in text.graphemes(true) {
        if open.is_some_and(|end| used >= end) {
            out.push_str(OFF);
            open = None;
        }
        if open.is_none() {
            if let Some(&(_, end, style)) = marks.iter().find(|mark| mark.0 == used) {
                out.push_str(&sgr(style));
                open = Some(end);
            }
        }
        if !cursor_drawn && cursor.is_some_and(|column| used >= column) {
            out.push_str(&format!("\x1b[7m{grapheme}\x1b[27m"));
            cursor_drawn = true;
        } else {
            out.push_str(grapheme);
        }
        used += draft::grapheme_cells(grapheme);
    }
    if open.is_some() {
        out.push_str(OFF);
    }
    if !cursor_drawn && cursor.is_some() {
        out.push_str("\x1b[7m \x1b[27m");
    }
    out
}

/// The SGR sequence of `style`'s underline and foreground colour.
fn sgr(style: Style) -> String {
    let mut codes = Vec::new();
    if style.add_modifier.contains(Modifier::UNDERLINED) {
        codes.push("4".to_owned());
    }
    match style.fg {
        Some(Color::Rgb(r, g, b)) => codes.push(format!("38;2;{r};{g};{b}")),
        Some(Color::Indexed(index)) => codes.push(format!("38;5;{index}")),
        _ => {}
    }
    codes.iter().map(|code| format!("\x1b[{code}m")).collect()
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

/// `row` with `text` drawn over it from cell `column`, as wide as the screen's `width` cells: a
/// grapheme of `row` that `text` covers in part leaves spaces in its cells. Text is measured as
/// the draft measures it, by whole graphemes ([`wrap::cells`]).
fn overlay(row: &str, column: usize, text: &str, width: usize) -> String {
    let end = column + wrap::cells(text);
    let (mut before, mut after, mut used) = (String::new(), String::new(), 0);
    for grapheme in row.graphemes(true) {
        let size = wrap::cells(grapheme);
        if used + size <= column {
            before.push_str(grapheme);
        } else if used >= end {
            after.push_str(grapheme);
        } else if used + size > end {
            after.push_str(&" ".repeat(used + size - end));
        }
        used += size;
    }
    let pad = " ".repeat(column - wrap::cells(&before));
    let drawn = format!("{before}{pad}{text}{after}");
    let rest = " ".repeat(width.saturating_sub(wrap::cells(&drawn)));
    format!("{drawn}{rest}")
}

/// `text` right-aligned to end at cell `end`, measured as the draft measures text, by whole
/// graphemes ([`wrap::cells`]).
fn ending_at(text: &str, end: usize) -> String {
    format!(
        "{}{text}",
        " ".repeat(end.saturating_sub(wrap::cells(text)))
    )
}

fn rule(width: usize) -> String {
    std::iter::repeat_n(RULE, width).collect()
}

/// The rows of an [`Entry::Framed`]: its text stands a cell inside the border, a ruled text a
/// cell further.
fn framed(title: &str, parts: &[Part], width: usize) -> Vec<String> {
    let room = width.saturating_sub(4);
    let side = |text: &str| {
        let pad = " ".repeat(room.saturating_sub(wrap::cells(text)));
        format!("\u{2502} {text}{pad} \u{2502}")
    };
    let edge = |left: char, right: char| {
        let line = "\u{2500}".repeat(width.saturating_sub(2));
        format!("{left}{line}{right}")
    };
    let wrapped = |text: &str, room: usize| -> Vec<String> {
        text.lines()
            .flat_map(|line| wrap::words(line, room))
            .collect()
    };
    let mut rows = vec![edge('\u{256d}', '\u{256e}'), side(title), side("")];
    for part in parts {
        match part {
            Part::Text(text) => rows.extend(wrapped(text, room).iter().map(|row| side(row))),
            Part::Ruled(text) => {
                let dashed = side(&"\u{254c}".repeat(room));
                rows.push(dashed.clone());
                let inner = wrapped(text, room.saturating_sub(2));
                rows.extend(inner.iter().map(|row| side(&format!(" {row}"))));
                rows.push(dashed);
            }
            Part::Gap => rows.push(side("")),
        }
    }
    rows.push(edge('\u{2570}', '\u{256f}'));
    rows
}

/// `text` in at most `room` cells: whole when it fits, else the whole graphemes that fit in
/// `room - 1` cells and '…'. Spaces are kept as they are
/// (fixtures/terminal/header-wide-and-space-paths-120x40.json).
pub(super) fn cut(text: &str, room: usize) -> String {
    if wrap::cells(text) <= room {
        return text.into();
    }
    let mut kept = String::new();
    let mut used = 0;
    for grapheme in text.graphemes(true) {
        used += draft::grapheme_cells(grapheme);
        if used > room.saturating_sub(1) {
            break;
        }
        kept.push_str(grapheme);
    }
    kept.push('…');
    kept
}

#[cfg(test)]
pub(super) mod tests {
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
        let rows = settings_dialog(120, &[error], 2, false);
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
    fn the_header_draws_the_mark() {
        // fixtures/terminal/widths-below-40.json reserves eleven cells including the gap.
        assert_eq!(
            header(120, "workspace", Some("model")),
            [
                format!(" ▀▀▀▀▀▜█▌  Ryuzi v{VERSION}"),
                "   ▜▄▄▛▘   model".to_owned(),
                "    ▝▜▖    workspace".to_owned(),
            ]
        );
    }

    #[test]
    fn a_hidden_path_moves_the_text_beside_the_lower_logo_rows() {
        // fixtures/terminal/header-hidden-path-120x40.json: without the path the header keeps
        // the logo's three rows, the logo's first row alone and the text beside the other two.
        assert_eq!(
            header(120, "", Some("model")),
            [
                LOGO[0].trim_end().to_owned(),
                format!("{} Ryuzi v{VERSION}", LOGO[1]),
                format!("{} model", LOGO[2]),
            ]
        );
        assert_eq!(header(120, "", None)[2], LOGO[2].trim_end());
    }

    #[test]
    fn the_header_cuts_a_path_by_grapheme_and_cell() {
        // fixtures/terminal/header-wide-and-space-paths-120x40.json and
        // header-emoji-and-combining-paths-120x40.json: at most 105 cells, else whole graphemes
        // in 104 cells and '…'; a wide character crossing the limit is dropped whole.
        let narrow = "D".repeat(39);
        let rows = header(120, &format!("{narrow}{}", "漢".repeat(40)), None);
        assert_eq!(rows[2], format!("{} {narrow}{}…", LOGO[2], "漢".repeat(32)));
        let woman = "\u{1f469}\u{200d}\u{1f4bb}";
        let rows = header(
            120,
            &format!("{}{}", "D".repeat(41), woman.repeat(35)),
            None,
        );
        assert_eq!(
            rows[2],
            format!("{} {}{}…", LOGO[2], "D".repeat(41), woman.repeat(31))
        );
        let acute = "e\u{301}";
        let rows = header(
            120,
            &format!("{}{}", "D".repeat(43), acute.repeat(70)),
            None,
        );
        assert_eq!(
            rows[2],
            format!("{} {}{}…", LOGO[2], "D".repeat(43), acute.repeat(61))
        );
        let short = format!("D:\\ws-{woman} {acute} \u{1f1ef}\u{1f1f5} \u{1f44d}\u{1f3fd}");
        assert_eq!(header(120, &short, None)[2], format!("{} {short}", LOGO[2]));
    }

    #[test]
    fn below_40_columns_the_header_wraps_its_text_beside_the_logo() {
        // fixtures/terminal/widths-below-40.json: a text column of columns - 11 cells, the path
        // cut to 20 cells and broken to the column, the logo beside the middle rows.
        let path = format!("D:\\{}", "p".repeat(40));
        let pad = " ".repeat(11);
        assert_eq!(
            header(20, &path, None),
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
            header(30, &path, None),
            [
                format!("{pad}{PRODUCT} v{VERSION}"),
                LOGO[0].trim_end().to_owned(),
                format!("{} D:\\pppppppppppppppp", LOGO[1]),
                format!("{} …", LOGO[2]),
            ]
        );
    }

    #[test]
    #[cfg(windows)]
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

    /// fixtures/terminal/draft-spelling-120x40.json, auto-all and classic: the cells of a
    /// misspelled word are underlined in its colour in both renderers, the drawn cursor stays
    /// inverse beside them.
    #[test]
    fn misspelled_words_are_underlined_in_their_colour() {
        let style = Style::new()
            .fg(Color::Rgb(255, 107, 128))
            .add_modifier(Modifier::UNDERLINED);
        let text = draft("the teh ");
        let frame = Frame {
            draft: DraftView::new(&text, 120).with_misspelled(&text, 120, &[(4, 7)], style),
            ..Default::default()
        };
        let area = Rect::new(0, 0, 120, 24);
        let mut buf = Buffer::empty(area);
        (&frame).render(area, &mut buf);
        let row = (0..24).find(|y| buf[(0, *y)].symbol() == "❯").unwrap();
        let styled = |x: u16| {
            let cell = &buf[(x, row)];
            (cell.fg, cell.modifier.contains(Modifier::UNDERLINED))
        };
        assert_eq!(styled(5), (Color::Reset, false));
        for x in 6..9 {
            assert_eq!(styled(x), (Color::Rgb(255, 107, 128), true), "{x}");
        }
        assert_eq!(styled(9), (Color::Reset, false));
        assert!(buf[(10, row)].modifier.contains(Modifier::REVERSED));
        let classic = classic_frame(120, 24, &frame);
        let row = classic
            .iter()
            .find(|row| row.starts_with('❯'))
            .expect("a draft row");
        assert_eq!(
            row,
            "❯\u{a0}the \x1b[4m\x1b[38;2;255;107;128mteh\x1b[24m\x1b[39m \x1b[7m \x1b[27m"
        );
        assert_eq!(
            sgr(Style::new()
                .fg(Color::Indexed(5))
                .add_modifier(Modifier::UNDERLINED)),
            "\x1b[4m\x1b[38;5;5m"
        );
    }

    #[test]
    fn classic_spelling_keeps_the_mark_and_cursor_after_a_joined_emoji() {
        let text = draft("👩‍💻 teh ");
        let style = Style::new()
            .fg(Color::Indexed(5))
            .add_modifier(Modifier::UNDERLINED);
        let frame = Frame {
            draft: DraftView::new(&text, 120).with_misspelled(&text, 120, &[(4, 7)], style),
            ..Default::default()
        };
        let rows = classic_frame(120, 24, &frame);
        let row = rows.iter().find(|row| row.starts_with('❯')).unwrap();
        assert_eq!(
            row,
            "❯\u{a0}👩‍💻 \x1b[4m\x1b[38;5;5mteh\x1b[24m\x1b[39m \x1b[7m \x1b[27m"
        );
    }

    #[test]
    fn redrawing_edit_results_tracks_the_visible_text_and_colours() {
        use ratatui::style::Color;

        let result = |new: &str| {
            Entry::SuccessfulCall(vec![
                "● Update(note.txt)".into(),
                "  ⎿ \u{a0}Added 1 line, removed 1 line".into(),
                "      1 -ab cd".into(),
                format!("      1 +{new}"),
            ])
        };
        let entries = [result("ab xy")];
        let draw = |entries: &[Entry], width: u16, name: &str, level, plain_code| {
            let mut colours = theme::Theme::from_environment(Some(name.into())).colours(None);
            colours.level = level;
            let frame = Frame {
                transcript: entries,
                colours,
                plain_code,
                draft: DraftView::new(&draft(""), usize::from(width)),
                ..Default::default()
            };
            let area = Rect::new(0, 0, width, 24);
            let mut buf = Buffer::empty(area);
            (&frame).render(area, &mut buf);
            let row = (0..24)
                .rev()
                .find(|y| buf[(8, *y)].symbol() == "+")
                .unwrap();
            [12, width - 8, width - 7].map(|x| buf[(x, row)].bg)
        };
        let rgb = theme::Level::TrueColour;
        let line = Color::Rgb(2, 40, 0);
        let word = Color::Rgb(4, 71, 0);
        for width in [80, 80, 120, 80] {
            assert_eq!(
                draw(&entries, width, "dark", rgb, false),
                [word, line, Color::Reset]
            );
        }
        assert_eq!(
            draw(&entries, 80, "light", rgb, false)[0],
            Color::Rgb(178, 255, 178)
        );
        assert_eq!(draw(&entries, 80, "dark", rgb, false)[0], word);
        assert_eq!(
            draw(&entries, 80, "dark", rgb, true)[0],
            Color::Rgb(56, 166, 96)
        );
        assert_eq!(
            draw(&entries, 80, "dark", theme::Level::Palette256, false)[0],
            Color::Indexed(28)
        );
        assert_eq!(draw(&entries, 80, "dark", rgb, false)[0], word);
        assert_eq!(draw(&[result("xx cd")], 80, "dark", rgb, false)[0], line);
    }

    #[test]
    fn an_edit_result_held_as_a_file_change_keeps_its_backgrounds() {
        use ratatui::style::Color;

        let change = |path: &str, new: &str| Entry::FileChange {
            rows: vec![
                format!("● Update({path})"),
                "  ⎿ \u{a0}Added 1 line, removed 1 line".into(),
                "      1 -ab cd".into(),
                format!("      1 +{new}"),
            ],
            path: format!("D:\\ws\\{path}"),
            full: None,
            added: 1,
            removed: 1,
            edited: Default::default(),
        };
        // The backgrounds of the last '+' row on the screen, at the changed word, the line's end
        // and past it; none when no '+' row is drawn.
        let draw = |entries: &[Entry], detailed, focus| {
            let mut colours = theme::Theme::from_environment(Some("dark".into())).colours(None);
            colours.level = theme::Level::TrueColour;
            let frame = Frame {
                transcript: entries,
                colours,
                detailed,
                focus,
                draft: DraftView::new(&draft(""), 80),
                ..Default::default()
            };
            let area = Rect::new(0, 0, 80, 40);
            let mut buf = Buffer::empty(area);
            (&frame).render(area, &mut buf);
            (0..40)
                .rev()
                .find(|y| buf[(8, *y)].symbol() == "+")
                .map(|row| [12, 72, 73].map(|x| buf[(x, row)].bg))
        };
        let line = Color::Rgb(2, 40, 0);
        let word = Color::Rgb(4, 71, 0);
        let entries = [
            Entry::Row("first".into()),
            change("a.txt", "ab xy"),
            change("b.txt", "xx cd"),
        ];
        // The normal and the detailed view look the second change up by its place in the
        // transcript: its own changed line, without a changed word.
        assert_eq!(
            draw(&entries, false, false),
            Some([line, line, Color::Reset])
        );
        assert_eq!(
            draw(&entries, true, false),
            Some([line, line, Color::Reset])
        );
        assert_eq!(
            draw(&entries[..2], true, false),
            Some([word, line, Color::Reset])
        );
        // A group collapsed in focus view draws no Edit result; a call after it still finds its
        // own entry.
        assert_eq!(draw(&entries, false, true), None);
        let after = [
            change("a.txt", "ab xy"),
            change("b.txt", "xx cd"),
            Entry::SuccessfulCall(vec![
                "● Update(c.txt)".into(),
                "  ⎿ \u{a0}Added 1 line, removed 1 line".into(),
                "      1 -ab cd".into(),
                "      1 +ab xy".into(),
            ]),
        ];
        assert_eq!(draw(&after, false, true), Some([word, line, Color::Reset]));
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
            footer: Some("  Press Ctrl-C again to exit".into()),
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
        assert_eq!(row(1), format!("{} Ryuzi v{VERSION}", LOGO[0]));
        assert_eq!(row(2), LOGO[1].trim_end());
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
                footer: Some("  Press Ctrl-C again to exit".into()),
                ..Default::default()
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

    /// `frame` drawn on a screen `width` by `height`: its rows without trailing spaces, the
    /// covered cell of a wide character left out, and the inverse cells.
    pub(in super::super) fn drawn(
        frame: &Frame,
        width: u16,
        height: u16,
    ) -> (Vec<String>, Vec<(usize, usize)>) {
        use unicode_width::UnicodeWidthStr;
        let area = Rect::new(0, 0, width, height);
        let mut buf = Buffer::empty(area);
        frame.render(area, &mut buf);
        let mut inverse = Vec::new();
        let rows = (0..height)
            .map(|y| {
                let mut text = String::new();
                let mut x = 0;
                while x < width {
                    let cell = &buf[(x, y)];
                    if cell.modifier.contains(Modifier::REVERSED) {
                        inverse.push((usize::from(y), usize::from(x)));
                    }
                    text.push_str(cell.symbol());
                    x += u16::try_from(cell.symbol().width().max(1)).unwrap();
                }
                text.trim_end_matches(' ').to_owned()
            })
            .collect();
        (rows, inverse)
    }

    /// The lines 'line 01' to 'line {count}', with the cursor at the end of line `at` (1-based).
    fn tall(count: usize, at: usize) -> Draft {
        let lines: Vec<String> = (1..=count).map(|n| format!("line {n:02}")).collect();
        let mut draft = Draft::default();
        draft.insert(&lines[..at].join("\n"));
        let rest: String = lines[at..].iter().map(|line| format!("\n{line}")).collect();
        draft.insert(&rest);
        for _ in 0..rest.chars().count() {
            draft.left();
        }
        draft
    }

    #[test]
    fn a_tall_draft_scrolls_inside_its_area_and_keeps_the_footer_row() {
        // fixtures/terminal/tall-draft-footer.json, and the comparator between the area's ends
        // (evidence 4b61f604-8c52-4460-972d-5a369d63eb93, tall-mid-80x24).
        let line = |n: usize, first: bool| match first {
            true => format!("❯\u{a0}line {n:02}"),
            false => format!("  line {n:02}"),
        };
        let labelled =
            |label: &str| format!("─── {label} {}", rule(80 - 4 - label.chars().count() - 1));
        let cases = [
            (7, 7, 1, None, None, 21),
            (8, 8, 2, Some("↑ 1 more"), None, 21),
            (12, 12, 6, Some("↑ 5 more"), None, 21),
            (12, 1, 1, None, Some("↓ 5 more"), 15),
            (12, 8, 5, Some("↑ 4 more"), Some("↓ 1 more"), 18),
            (12, 4, 1, None, Some("↓ 5 more"), 18),
        ];
        for (count, at, first, upper, lower, cursor_row) in cases {
            let frame = Frame {
                workspace: "w",
                draft: DraftView::new(&tall(count, at), 80),
                footer: Some("  Press Ctrl-C again to exit".into()),
                ..Default::default()
            };
            let (rows, inverse) = drawn(&frame, 80, 24);
            let context = format!("{count} lines, cursor on {at}");
            assert_eq!(
                rows[14],
                upper.map_or_else(|| rule(80), labelled),
                "{context}"
            );
            for (row, n) in (15..22).zip(first..) {
                assert_eq!(rows[row], line(n, n == 1), "{context}: row {row}");
            }
            assert_eq!(
                rows[22],
                lower.map_or_else(|| rule(80), labelled),
                "{context}"
            );
            assert_eq!(rows[23], "  Press Ctrl-C again to exit", "{context}");
            assert_eq!(inverse, [(cursor_row, 9)], "{context}");
        }
        // At 40 rows the area holds 15 rows.
        let frame = Frame {
            workspace: "w",
            draft: DraftView::new(&tall(20, 20), 120),
            ..Default::default()
        };
        let (rows, inverse) = drawn(&frame, 120, 40);
        assert_eq!(rows[22], format!("─── ↑ 5 more {}", rule(107)));
        assert_eq!(rows[23], "  line 06");
        assert_eq!(rows[37], "  line 20");
        assert_eq!(rows[38], rule(120));
        assert_eq!(inverse, [(37, 9)]);
    }

    /// fixtures/terminal/draft-clicks-120x40.json, scrolled and single: a cell of a shown draft
    /// row is that row of the draft, counted past the rows scrolled away, and its column less the
    /// pointer's two cells; the pointer's cells and the rows around the draft are not the draft's.
    #[test]
    fn a_screen_cell_of_the_draft_is_its_row_and_text_column() {
        let frame = Frame {
            workspace: "w",
            draft: DraftView::new(&tall(20, 20), 120),
            ..Default::default()
        };
        let cells = [
            (23, 4),
            (37, 2),
            (30, 119),
            (37, 1),
            (23, 0),
            (22, 4),
            (38, 4),
            (10, 4),
        ];
        let found: Vec<_> = cells
            .iter()
            .map(|&(row, column)| frame.draft_cell(120, 40, row, column))
            .collect();
        let expected = [
            Some((5, 2)),
            Some((19, 0)),
            Some((12, 117)),
            None,
            None,
            None,
            None,
            None,
        ];
        assert_eq!(found, expected);
        let frame = Frame {
            workspace: "w",
            draft: DraftView::new(&draft("alpha bravo charlie"), 120),
            ..Default::default()
        };
        assert_eq!(frame.draft_cell(120, 40, 37, 10), Some((0, 8)));
        assert_eq!(frame.draft_cell(120, 40, 36, 10), None);
    }

    #[test]
    fn the_draft_area_scrolls_around_its_middle_row() {
        // fixtures/terminal/tall-draft-middle-row.json: every step at both sizes, Up from the last
        // line and Down back; the view depends only on the cursor's line.
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/terminal/tall-draft-middle-row.json"
        ))
        .unwrap();
        for (width, height, lines, key) in
            [(80, 24, 12, "steps80x24"), (120, 40, 20, "steps120x40")]
        {
            let lower = usize::from(height) - 2;
            let upper = lower - draft_area(usize::from(height)) - 1;
            let ruled = |label: &str| match label {
                "plain" => rule(usize::from(width)),
                head => format!("{head}{}", rule(usize::from(width) - wrap::cells(head))),
            };
            let steps = fixture["expected"][key].as_array().unwrap();
            assert_eq!(steps.len(), 2 * lines - 1, "{key}");
            for step in steps {
                let context = format!("{width}x{height} {}", step["at"]);
                let line = step["cursorLine"].as_u64().unwrap() as usize;
                let frame = Frame {
                    workspace: "w",
                    draft: DraftView::new(&tall(lines, line), usize::from(width)),
                    ..Default::default()
                };
                let (rows, inverse) = drawn(&frame, width, height);
                let (first, last) = step["shown"].as_str().unwrap().split_once('–').unwrap();
                let (first, last): (usize, usize) = (first.parse().unwrap(), last.parse().unwrap());
                assert_eq!(
                    rows[upper],
                    ruled(step["upperRule"].as_str().unwrap()),
                    "{context}"
                );
                for (row, n) in (upper + 1..lower).zip(first..=last) {
                    let text = match n {
                        1 => "❯\u{a0}line 01".to_owned(),
                        n => format!("  line {n:02}"),
                    };
                    assert_eq!(rows[row], text, "{context}: row {row}");
                }
                assert_eq!(last + 1 - first, lower - upper - 1, "{context}");
                assert_eq!(
                    rows[lower],
                    ruled(step["lowerRule"].as_str().unwrap()),
                    "{context}"
                );
                let cursor = step["cursor"].as_array().unwrap();
                let cursor = (
                    cursor[0].as_u64().unwrap() as usize,
                    cursor[1].as_u64().unwrap() as usize,
                );
                assert_eq!(inverse, [cursor], "{context}");
            }
        }
    }

    #[test]
    fn a_reply_breaks_a_long_word_from_the_row_it_follows_as_a_notice_does() {
        // The comparator at 120x40 (evidence 694b6f36-cf78-48de-b5e2-598987e0358d, case
        // zwj-wide-m): a word longer than the row starts on the row of the word before it unless
        // that takes more rows, and a wide character that does not fit starts the next row.
        let wide = "\u{6f22}";
        let reply = Entry::reply(format!("ab {}\n\nws {}", "x".repeat(130), wide.repeat(70)));
        assert_eq!(
            trimmed(&reply, 120),
            [
                format!("● ab {}", "x".repeat(115)),
                format!("  {}", "x".repeat(15)),
                String::new(),
                format!("  ws {}", wide.repeat(57)),
                format!("  {}", wide.repeat(13)),
            ]
        );
        // A word that would take more rows started there starts the next row.
        let later = Entry::reply(format!("{} {}", "w".repeat(113), "y".repeat(130)));
        assert_eq!(
            trimmed(&later, 120),
            [
                format!("● {}", "w".repeat(113)),
                format!("  {}", "y".repeat(118)),
                format!("  {}", "y".repeat(12)),
            ]
        );
    }

    #[test]
    fn a_reply_line_keeps_the_spaces_it_ends_with_when_they_wrap() {
        // The comparator at 120x40 and 80x24 (wrap-cells.json; evidence
        // 53d0d221-7ba3-49c4-8961-5c946d03d137, cases iw-sp-m and iw-sp-80-m): the first of two
        // spaces fills a row; a lone space after a full row wraps to a blank row of its own; three
        // spaces after a full row leave two on the next.
        for width in [120, 80] {
            let w = width - 2;
            let half = (w - 1) / 2;
            let full = format!("{} {}", "x".repeat(half), "y".repeat(w - 1 - half));
            let reply = Entry::reply(format!(
                "{}  fg\n\n{} \n\n{full}   three\n\n{} {}",
                "x".repeat(w - 1),
                "m".repeat(w),
                "k".repeat(w - 1),
                "l".repeat(20)
            ));
            assert_eq!(
                trimmed(&reply, width),
                [
                    format!("● {}", "x".repeat(w - 1)),
                    "  fg".to_owned(),
                    String::new(),
                    format!("  {}", "m".repeat(w)),
                    String::new(),
                    String::new(),
                    format!("  {full}"),
                    "    three".to_owned(),
                    String::new(),
                    format!("  {}", "k".repeat(w - 1)),
                    format!("  {}", "l".repeat(20)),
                ],
                "{width}"
            );
        }
    }

    #[test]
    fn a_hard_break_drops_the_spaces_before_it_and_a_paragraph_end_keeps_them() {
        // The comparator at 120x40 and 80x24 (evidence 4b34a15c-e023-49d6-a847-70c41febc9f7,
        // cases iw-sp2-m and iw-sp2-80-m): two or more spaces before the next line of the same
        // paragraph are a hard break, drawn without them, while one space before it stays and
        // wraps to a blank row after a full row.
        for width in [120, 80] {
            let w = width - 2;
            let reply = Entry::reply(format!(
                "{}  \nafter two spaces at the width\n\n{}  \nafter two spaces one short\n\n\
                 {} \nafter one space at the width\n\n{}    \ntail after four spaces",
                "m".repeat(w),
                "n".repeat(w - 1),
                "o".repeat(w),
                "p".repeat(w - 2),
            ));
            assert_eq!(
                trimmed(&reply, width),
                [
                    format!("● {}", "m".repeat(w)),
                    "  after two spaces at the width".to_owned(),
                    String::new(),
                    format!("  {}", "n".repeat(w - 1)),
                    "  after two spaces one short".to_owned(),
                    String::new(),
                    format!("  {}", "o".repeat(w)),
                    String::new(),
                    "  after one space at the width".to_owned(),
                    String::new(),
                    format!("  {}", "p".repeat(w - 2)),
                    "  tail after four spaces".to_owned(),
                ],
                "{width}"
            );
        }
        // The same evidence at 120x40, case iw-sp3-m: spaces that end a paragraph's last line
        // stay, and those past a full row take a blank row.
        let w = 118;
        let reply = Entry::reply(format!(
            "{}  \n\n{}   \n\n{}  \n\n{} \n\nend",
            "m".repeat(w),
            "n".repeat(w),
            "o".repeat(w - 1),
            "q".repeat(w - 1),
        ));
        assert_eq!(
            trimmed(&reply, 120),
            [
                format!("● {}", "m".repeat(w)),
                String::new(),
                String::new(),
                format!("  {}", "n".repeat(w)),
                String::new(),
                String::new(),
                format!("  {}", "o".repeat(w - 1)),
                String::new(),
                String::new(),
                format!("  {}", "q".repeat(w - 1)),
                String::new(),
                "  end".to_owned(),
            ]
        );
    }

    #[test]
    fn a_reply_is_drawn_as_the_comparator_draws_its_whitespace_and_markdown() {
        // fixtures/terminal/reply-line-end-spaces.json, reply-tab-before-line-break.json and
        // reply-line-before-block.json (evidence 2ddffa4d-be82-41a8-aff7-575e14bfb49e) and
        // reply-wrap-and-markdown.json (evidence c163aac2-2a56-458d-a677-1011dc014155), every
        // variant at 120x40 and 80x24: the echo's rows, a blank row, the reply's rows, a blank
        // row and the completion row. The screen shows no U+200D, no U+FE0F (joined.rs writes a
        // space the selector joins without it, as the comparator's writer does) and not the
        // second emoji of a sequence a joiner makes, so both sides are compared without them.
        // Narrowed: the comparator's '…' where a joiner sequence fills a row's last two cells
        // (wrap-cells.json), and the blank row the comparator's screen shows after a full row
        // that ends a long word with a space U+0301 joins. On the same host Ryuzi's frame has no
        // such row and conhost, giving the mark a cell of its own, pushes the row's last cell
        // onto the next row (differential, joined-space-before-long-word-120 and -80-a).
        let fixtures = [
            include_str!("../../../../../../tests/fixtures/terminal/reply-line-end-spaces.json"),
            include_str!(
                "../../../../../../tests/fixtures/terminal/reply-tab-before-line-break.json"
            ),
            include_str!("../../../../../../tests/fixtures/terminal/reply-line-before-block.json"),
            include_str!("../../../../../../tests/fixtures/terminal/reply-wrap-and-markdown.json"),
        ];
        let seen = |row: &str| {
            row.replace("\u{200d}\u{1f4bb}", "")
                .replace(['\u{200d}', '\u{fe0f}'], "")
        };
        for fixture in fixtures {
            let fixture: serde_json::Value = serde_json::from_str(fixture).unwrap();
            for variant in fixture["variants"].as_array().unwrap() {
                let name = variant["variant"].as_str().unwrap();
                let width = variant["size"]["columns"].as_u64().unwrap() as usize;
                let mut rows: Vec<(u64, String)> = variant["rows"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(row, text)| (row.parse().unwrap(), text.as_str().unwrap().to_owned()))
                    .collect();
                rows.sort();
                let rows: Vec<String> = rows.into_iter().map(|(_, text)| text).collect();
                let (completion, rows) = rows.split_last().unwrap();
                assert!(completion.starts_with("✻ "), "{name}");
                assert_eq!(rows.last().map(String::as_str), Some(""), "{name}");
                let blank = rows.iter().position(String::is_empty).unwrap();
                let (echo, reply) = (&rows[..blank], &rows[blank + 1..rows.len() - 1]);
                let prompt = variant["promptUtf8"].as_str().unwrap_or("Show the reply.");
                let submitted = Entry::Submitted {
                    line: prompt.into(),
                    result: Vec::new(),
                };
                assert_eq!(trimmed(&submitted, width), echo, "{name}");
                let mut expected: Vec<String> = reply.iter().map(|row| seen(row)).collect();
                if name.starts_with("joined-space-before-long-word") {
                    while let Some(at) = (1..expected.len())
                        .find(|&at| expected[at].is_empty() && expected[at - 1].contains('\u{301}'))
                    {
                        expected.remove(at);
                    }
                }
                let text = variant["replyUtf8"].as_str().unwrap();
                let drawn: Vec<String> = trimmed(&Entry::reply(text.into()), width)
                    .iter()
                    .map(|row| seen(row))
                    .collect();
                assert_eq!(drawn.len(), expected.len(), "{name}: {drawn:#?}");
                for (at, (drawn, expected)) in drawn.iter().zip(&expected).enumerate() {
                    if name.starts_with("zwj-end") && expected.ends_with('…') {
                        continue;
                    }
                    assert_eq!(drawn, expected, "{name}: reply row {at}");
                }
            }
        }
    }

    #[test]
    fn another_rendering_thread_keeps_its_own_prose_width() {
        let reply = Entry::reply("word ".repeat(11));
        super::set_max_prose_width(Some(40));
        let other = std::thread::spawn(move || reply.rows(120)).join().unwrap();
        super::set_max_prose_width(None);
        assert_eq!(other.len(), 1);
    }

    #[test]
    fn a_reply_wraps_its_prose_at_max_prose_width() {
        // fixtures/terminal/reply-max-prose-width-120x40.json (evidence
        // 1d61572e-4cc0-4510-95d9-a3fe9bac82a0): the reply's rows between the echo's blank row and
        // the blank row before the completion row, with the setting the launch read (none for 39
        // and 60.5), and on a screen narrower than the setting the screen's column.
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/terminal/reply-max-prose-width-120x40.json"
        ))
        .unwrap();
        for variant in fixture["variants"].as_array().unwrap() {
            let name = variant["variant"].as_str().unwrap();
            let setting = &variant["userSettings"]["maxProseWidth"];
            let max_prose = match setting.as_u64() {
                Some(width) if width >= 40 => Some(width as usize),
                _ => None,
            };
            let mut rows: Vec<(u64, String)> = variant["rows"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(row, text)| (row.parse().unwrap(), text.as_str().unwrap().to_owned()))
                .collect();
            rows.sort();
            let expected: Vec<String> = rows[2..rows.len() - 2]
                .iter()
                .map(|(_, text)| text.clone())
                .collect();
            let text = variant["replyUtf8"].as_str().unwrap();
            let drawn: Vec<String> = reply_rows(text, 120, max_prose)
                .iter()
                .map(|row| row.trim_end().to_owned())
                .collect();
            assert_eq!(drawn, expected, "{name}");
        }
        let text = "alpha bravo charlie delta echo foxtrot golf hotel india juliet kilo lima";
        assert_eq!(
            reply_rows(text, 50, Some(60)).rows,
            [
                "● alpha bravo charlie delta echo foxtrot golf",
                "  hotel india juliet kilo lima",
            ]
        );
    }

    #[test]
    fn a_dialog_path_breaks_by_cells() {
        // The comparator's trust dialog at 120x40 (evidence 694b6f36-cf78-48de-b5e2-598987e0358d,
        // case trust-cjk): the path breaks at 118 cells by whole characters, a wide one that does
        // not fit starting the next row.
        let wide = "\u{6f22}";
        let prefix = format!(r"D:\{}\ws-a", "p".repeat(35));
        assert_eq!(prefix.chars().count(), 43);
        let path = format!("{prefix}{}", wide.repeat(60));
        let rows = trust_dialog(120, Path::new(&path), &TrustRoot::Folder, false, 0, false);
        assert_eq!(rows[4], format!(" {prefix}{}", wide.repeat(37)));
        assert_eq!(rows[5], format!(" {}", wide.repeat(23)));
        assert_eq!(rows[6], "");
        // The settings dialog's file, two cells further in.
        let error = SettingsError {
            file: PathBuf::from(format!(r"D:\{}", wide.repeat(70))),
            line: 1,
            column: 1,
        };
        let rows = settings_dialog(120, &[error], 0, false);
        assert_eq!(rows[4], format!(r"  D:\{}", wide.repeat(56)));
        assert_eq!(rows[5], format!("  {}", wide.repeat(14)));
    }

    #[test]
    fn notices_and_rules_are_measured_in_grapheme_cells() {
        // As wrap.rs measures text, by the comparator's count of whole graphemes
        // (fixtures/terminal/emoji-sequences-draft-transcript-header-120x40.json: two cells for a
        // sequence with a zero-width joiner or a skin tone), not by its characters' widths.
        let woman = "\u{1f469}\u{200d}\u{1f4bb}";
        let thumb = "\u{1f44d}\u{1f3fd}";
        let hint = format!("ctrl+g to edit in {woman}");
        assert_eq!(ending_at(&hint, 118), format!("{}{hint}", " ".repeat(98)));
        let hint = format!("ctrl+g to edit in x{thumb}y");
        assert_eq!(ending_at(&hint, 118), format!("{}{hint}", " ".repeat(96)));
        // The classic footer row pads its notice by the same count.
        let frame = Frame {
            workspace: "w",
            draft: DraftView::new(&draft(""), 40),
            notice: Some(format!("in {woman}")),
            ..Default::default()
        };
        assert_eq!(
            classic_frame(40, 24, &frame)[3],
            format!("{}in {woman}", " ".repeat(33))
        );
        // Narrow, wide and combined characters count as before.
        assert_eq!(
            labelled_rule(20, Some("↑ 5 more")),
            format!("─── ↑ 5 more {}", rule(7))
        );
        assert_eq!(ending_at("漢字 e\u{301}", 8), "  漢字 e\u{301}");
    }

    #[test]
    fn the_ctrl_c_hint_wraps_at_narrow_widths_and_moves_the_frame_up() {
        // fixtures/terminal/ctrl-c-hint-narrow-widths.json.
        let cases: [(u16, &[&str]); 7] = [
            (20, &["  Press Ctrl-C", "  again to exit"]),
            (21, &["  Press Ctrl-C", "  again to exit"]),
            (22, &["  Press Ctrl-C again", "  to exit"]),
            (24, &["  Press Ctrl-C again", "  to exit"]),
            (25, &["  Press Ctrl-C again to", "  exit"]),
            (29, &["  Press Ctrl-C again to", "  exit"]),
            (30, &["  Press Ctrl-C again to exit"]),
        ];
        for (width, hint) in cases {
            let frame = Frame {
                workspace: "w",
                draft: DraftView::new(&Draft::default(), usize::from(width)),
                footer: Some("  Press Ctrl-C again to exit".into()),
                ..Default::default()
            };
            let (rows, _) = drawn(&frame, width, 24);
            let lower = 23 - hint.len();
            let context = format!("{width} columns");
            assert_eq!(rows[lower], rule(usize::from(width)), "{context}");
            assert_eq!(rows[lower - 1], "❯\u{a0}", "{context}");
            assert_eq!(rows[lower - 2], rule(usize::from(width)), "{context}");
            assert_eq!(&rows[lower + 1..], hint, "{context}");
        }
    }

    #[test]
    fn the_echo_and_the_reply_wrap_by_the_cells_the_comparator_counts() {
        // fixtures/terminal/emoji-sequences-draft-transcript-header-120x40.json, transcript: the
        // echo breaks after 117 cells and the reply after 118, the woman technologist counting 2.
        let woman = "\u{1f469}\u{200d}\u{1f4bb}";
        let echo = Entry::Submitted {
            line: format!("g x\n{woman}{}", "y".repeat(130)),
            result: Vec::new(),
        };
        assert_eq!(
            trimmed(&echo, 120),
            [
                "❯ g x".to_owned(),
                format!("  {woman}{}", "y".repeat(115)),
                format!("  {}", "y".repeat(15)),
            ]
        );
        let reply = Entry::reply(format!("a {woman} b\n\n{woman}{}", "z".repeat(130)));
        assert_eq!(
            trimmed(&reply, 120),
            [
                format!("● a {woman} b"),
                String::new(),
                format!("  {woman}{}", "z".repeat(116)),
                format!("  {}", "z".repeat(14)),
            ]
        );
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
        assert_eq!(seven[1], format!("{} Ryuzi v{VERSION}", LOGO[0]));
        assert_eq!(seven[6], "e1");
        assert_eq!(seven[18], "e7");
        assert_eq!(seven[19], "");
        let eight = shown(8);
        assert_eq!(eight[0], LOGO[1].trim_end());
        assert_eq!(eight[1], format!("{} w", LOGO[2]));
        assert_eq!(eight[4], "e1");
        assert_eq!(eight[18], "e8");
        let nine = shown(9);
        assert_eq!(nine[0], "");
        assert_eq!(nine[2], "e1");
        assert_eq!(nine[18], "e9");
    }

    #[test]
    fn paging_pins_the_prompt_even_when_it_lands_exactly_on_row_zero() {
        // scroll-hint-cells-120x40.json, pgup-2: the third page puts the prompt
        // itself at the top. A numbered reply makes both visible boundaries explicit.
        let transcript = [
            Entry::Submitted {
                line: "Show the tall reply.".into(),
                result: Vec::new(),
            },
            Entry::Rows((1..=84).map(|n| format!("line {n}")).collect()),
        ];
        let mut frame = Frame {
            transcript: &transcript,
            draft: DraftView::new(&draft(""), 120),
            ..Default::default()
        };
        assert_eq!(frame.scroll_bounds(120, 40), Some((35, 57)));
        for (scroll, first, last) in [(17, 35, 67), (34, 18, 50), (51, 1, 33)] {
            frame.scroll = scroll;
            let rows = drawn(&frame, 120, 40).0;
            assert_eq!(rows[0], "❯ Show the tall reply.");
            assert_eq!(rows[2], format!("line {first}"));
            assert_eq!(rows[34], format!("line {last:<42}{SCROLLED}"));
        }
        frame.scroll = usize::MAX;
        let rows = drawn(&frame, 120, 40).0;
        assert_eq!(rows[0], "");
        assert_eq!(rows[6], "❯ Show the tall reply.");
        assert_eq!(rows[8], "line 1");
        frame.scroll = 0;
        let rows = drawn(&frame, 120, 40).0;
        assert_eq!(rows[0], "line 50");
        assert_eq!(rows[34], "line 84");
    }

    #[test]
    fn the_hint_counts_the_runs_of_new_replies_below_a_held_view() {
        // transcript-keys-120x40.json, tick2, records a count of one. The plural form and the
        // count of each run of replies are read from the reference's source
        // (chunk-95501bc6.js `Ig` and `pP`).
        let mut transcript = vec![
            Entry::Submitted {
                line: "Show the tall reply.".into(),
                result: Vec::new(),
            },
            Entry::Rows((1..=84).map(|n| format!("line {n}")).collect()),
        ];
        for (new, hint) in [
            (vec![Entry::Row("✻ Done".into())], SCROLLED),
            (
                vec![Entry::reply("One.".into())],
                "1 new message (ctrl+End) ↓",
            ),
            (
                vec![
                    Entry::reply("One.".into()),
                    Entry::reply("Two.".into()),
                    Entry::Rows(vec!["  ⎿  Read 1 line".into()]),
                    Entry::reply("Three.".into()),
                ],
                "2 new messages (ctrl+End) ↓",
            ),
        ] {
            transcript.truncate(2);
            transcript.extend(new);
            let frame = Frame {
                transcript: &transcript,
                draft: DraftView::new(&draft(""), 120),
                scroll: 17,
                anchor: Some(ScrollAnchor {
                    first: 40,
                    entries: 2,
                }),
                ..Default::default()
            };
            let rows = drawn(&frame, 120, 40).0;
            assert_eq!(rows[2], "line 35");
            assert_eq!(rows[34], format!("line {:<42}{hint}", 67));
        }
    }

    #[test]
    fn the_tip_row_scrolls_with_its_spinner_and_the_gap_above_it() {
        // transcript-keys-120x40.json, stream: at the bottom a blank row separates the
        // transcript from the spinner, and paged up neither shows. spinner-settings-120x40.json
        // puts the tip row under the spinner; the reference draws both in one box under the
        // spinner row's top margin (chunk-7efwbsvy.js `TXt`), so the tip scrolls with them.
        let transcript = [
            Entry::Submitted {
                line: "Show the tall reply.".into(),
                result: Vec::new(),
            },
            Entry::Rows((1..=84).map(|n| format!("line {n}")).collect()),
        ];
        let spinner = "✻ Working… (31s)";
        let tip = "  ⎿  Tip: Use /btw to ask a side question without interrupting Claude";
        let mut frame = Frame {
            transcript: &transcript,
            draft: DraftView::new(&draft(""), 120),
            spinner: Some(spinner.into()),
            tip: Some(tip.into()),
            ..Default::default()
        };
        let rows = drawn(&frame, 120, 40).0;
        assert_eq!(rows[0], "line 53");
        assert_eq!(rows[31], "line 84");
        assert_eq!(rows[32], "");
        assert_eq!(rows[33], spinner);
        assert_eq!(rows[34], tip);
        frame.scroll = 17;
        let rows = drawn(&frame, 120, 40).0;
        assert_eq!(rows[0], "❯ Show the tall reply.");
        assert_eq!(rows[2], "line 38");
        assert_eq!(rows[34], format!("line {:<42}{SCROLLED}", 70));
        assert!(
            rows.iter()
                .all(|row| !row.contains("Working") && !row.contains("Tip:")),
            "{rows:#?}"
        );
    }

    #[test]
    fn a_list_over_a_running_turn_hides_the_whole_of_the_rows_under_it() {
        let choices: Vec<String> = ["one", "two", "three"].map(String::from).into();
        let list = |choices: &[String]| Menu::Choices {
            choices: choices.to_vec(),
            selected: None,
        };
        for tip in [None, Some("  ⎿  Tip: Use /btw to ask a side question")] {
            for shown in 1..=choices.len() {
                let frame = Frame {
                    draft: DraftView::new(&draft("/effort "), 120),
                    menu: Some(list(&choices[..shown])),
                    spinner: Some("✻ Working… (16s · ↓ 3 tokens)".into()),
                    tip: tip.map(String::from),
                    ..Default::default()
                };
                let want = list(&choices[..shown]).fullscreen(120);
                let rows = drawn(&frame, 120, 40).0;
                let first = 36 - shown;
                assert_eq!(rows[first..36], want, "{tip:?}");
                // The classic frame prints its rows one under another, each on a row of its own.
                let classic = classic_frame(120, 40, &frame);
                let want = list(&choices[..shown]).classic(120, 40);
                assert!(classic.ends_with(&want), "{classic:#?}");
            }
        }
    }

    #[test]
    fn a_panel_leaves_the_top_row_blank_when_only_one_row_of_an_entry_fits() {
        // fixtures/discovery/scrolled-transcript-top-row-80x24.json, observed.rowZero:
        // count the visible rows of the entry, including any blank rows inside it.
        let transcript = [
            Entry::Rows(vec![
                "first".into(),
                "second".into(),
                "".into(),
                "third".into(),
                "last".into(),
            ]),
            Entry::Row("next".into()),
        ];
        let frame = Frame {
            transcript: &transcript,
            panel: Some(vec!["panel".into()]),
            ..Default::default()
        };
        assert_eq!(
            drawn(&frame, 80, 7).0,
            ["second", "", "third", "last", "", "next", "panel"]
        );
        assert_eq!(
            drawn(&frame, 80, 5).0,
            ["third", "last", "", "next", "panel"]
        );
        assert_eq!(drawn(&frame, 80, 4).0, ["", "", "next", "panel"]);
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
                "Couldn't save your Anthropic key: D:\\examples\\sample-data\\trial-1\\\
                 ryuzi-save-fails\\run-1\\home\\.ryuzi\\credentials.json: Access is denied. (os \
                 error 5) · Not logged in"
                    .into(),
            ],
        };
        assert_eq!(
            trimmed(&failed, 80),
            [
                "❯ /login anthropic",
                "  ⎿ \u{a0}Couldn't save your Anthropic key: D:\\examples\\sample-data\\trial-1\\\
                 ryuzi-sav",
                "     e-fails\\run-1\\home\\.ryuzi\\credentials.json: Access is denied. (os error \
                 5)",
                "     · Not logged in",
            ]
        );
        assert!(failed.rows(80).iter().all(|row| wrap::cells(row) <= 80));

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

    /// fixtures/terminal/terminal-setup-120x40.json case none and key-decoding-120x40.json
    /// launch altgr-no-wt: without a Unicode marker the draft's prompt and a submitted line's
    /// echo take '>' where '❯' stands, in the same cell.
    #[test]
    fn the_prompt_and_echo_rows_take_the_fallback_pointer() {
        let echo = Entry::Submitted {
            line: "/terminal-setup".into(),
            result: vec!["Terminal setup can't run from your current terminal.".into()],
        };
        super::super::glyphs::with_fallback(|| {
            let view = DraftView::new(&draft("hello world"), 120);
            assert_eq!(view.rows, [">\u{a0}hello world"]);
            assert_eq!(view.cursor, (0, 13));
            let empty = DraftView::new(&draft(""), 120).with_placeholder(Some("Try"));
            assert_eq!(empty.rows, [">\u{a0}Try"]);
            assert_eq!(trimmed(&echo, 120)[0], "> /terminal-setup");
            assert_eq!(
                already_using("/tui fullscreen", "fullscreen").rows(120)[0],
                "> /tui fullscreen"
            );
            assert_eq!(super::echo("/tui classic")[0], "> /tui classic");
        });
        assert_eq!(trimmed(&echo, 120)[0], "❯ /terminal-setup");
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

    /// A send's row goes right under an expanded Agent call, above the blank row that ends it
    /// (fixtures/background/send-message-delivery-120x40.json, expanded), and takes no other
    /// call's row when one stands between them.
    #[test]
    fn a_result_row_under_an_expanded_agent_call_takes_no_other_row() {
        let agent = Entry::Agent {
            managed: false,
            row: "● Agent(Worker)".into(),
            done: None,
            result: None,
            prompt: "Look.".into(),
            calls: Vec::new(),
            label: "label".into(),
        };
        let between = Entry::ToolError(vec!["Error: InputValidationError: bad".into()]);
        for entries in [vec![], vec![between]] {
            let mut transcript = vec![agent.clone()];
            transcript.extend(entries.iter().cloned());
            transcript.push(Entry::Refusal("Message queued.".into()));
            let frame = Frame {
                detailed: true,
                transcript: &transcript,
                ..Default::default()
            };
            let rows = classic_frame(120, 100, &frame);
            let at = |text: &str| rows.iter().position(|row| row.contains(text)).unwrap();
            let (prompt, queued) = (at("Look."), at("Message queued."));
            if entries.is_empty() {
                assert_eq!(queued, prompt + 1, "{rows:#?}");
                assert_eq!(rows[queued + 1].trim(), "", "{rows:#?}");
            } else {
                assert!(at("InputValidationError") < queued, "{rows:#?}");
            }
        }
    }

    #[test]
    fn detailed_classic_cap_counts_calls_in_a_group() {
        let member = grouped::Folded {
            id: String::new(),
            kind: grouped::Kind::Read,
            path: None,
            failed: false,
            detail: Some(("● Bash(cat x)".into(), vec!["x".into()])),
        };
        let mut transcript = vec![Entry::reply("old".into()), Entry::Group(vec![member; 2])];
        transcript.extend((0..29).map(|i| Entry::reply(format!("reply-{i}"))));
        let frame = Frame {
            detailed: true,
            verbose: true,
            transcript: &transcript,
            ..Default::default()
        };
        let rows = classic_frame(120, 100, &frame);
        assert!(rows
            .iter()
            .any(|r| r.contains("ctrl+e to show 2 previous messages")));
        assert_eq!(rows.iter().filter(|r| r.contains("Bash(cat x)")).count(), 1);
    }

    #[test]
    fn detailed_classic_cap() {
        let transcript: Vec<_> = (0..32)
            .map(|i| Entry::reply(format!("reply-{i}")))
            .collect();
        let frame = Frame {
            detailed: true,
            transcript: &transcript,
            ..Default::default()
        };
        let rows = classic_frame(120, 100, &frame);
        assert_eq!(rows.iter().filter(|r| r.contains("reply-")).count(), 30);
        assert!(rows
            .iter()
            .any(|r| r.contains("ctrl+e to show 2 previous messages")));
        assert!(rows.iter().any(|r| r.ends_with("reply-2")));
        let expanded = classic_frame(
            120,
            100,
            &Frame {
                show_all: true,
                ..frame
            },
        );
        assert_eq!(expanded.iter().filter(|r| r.contains("reply-")).count(), 32);
        assert!(expanded
            .iter()
            .any(|r| r.contains("ctrl+e to hide 2 previous messages")));
    }

    /// The marker is the reference's titled divider (chunk-95501bc6.js draws it with `vv` of
    /// chunk-vxsfc8sq.js at the screen's columns): '─' rows on both sides of the title and a
    /// space, the odd cell on the right.
    #[test]
    fn the_classic_cap_marker_is_a_titled_rule() {
        let transcript: Vec<_> = (0..32)
            .map(|i| Entry::reply(format!("reply-{i}")))
            .collect();
        for (show_all, title) in [
            (false, "ctrl+e to show 2 previous messages"),
            (true, "ctrl+e to hide 2 previous messages"),
        ] {
            let frame = Frame {
                detailed: true,
                show_all,
                transcript: &transcript,
                ..Default::default()
            };
            let rows = classic_frame(120, 100, &frame);
            let spare = 120 - (title.len() + 2);
            let left = spare / 2;
            let marker = format!("{} {title} {}", "─".repeat(left), "─".repeat(spare - left));
            assert!(rows.contains(&marker), "{rows:#?}");
        }
    }

    /// The classic detailed footer ends with 'verbose' at the recorded cell
    /// (fixtures/terminal/detailed-transcript-120x40.json, the classic variant and classicshort).
    #[test]
    fn the_classic_detailed_footer_takes_the_recorded_cells() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/terminal/detailed-transcript-120x40.json"
        ))
        .unwrap();
        let classic = &fixture["variants"][1];
        assert_eq!(classic["settings"]["tui"], "default");
        let short = fixture["matrix"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["run"] == "f02-24/classicshort/run-1")
            .unwrap();
        let transcript = [Entry::reply("TS-ONE-DONE".into())];
        for (show_all, recorded) in [
            (false, &classic["rows"]["detail"]["28"]),
            (true, &short["changedRows"]["once"]["38"]),
        ] {
            let frame = Frame {
                detailed: true,
                show_all,
                transcript: &transcript,
                ..Default::default()
            };
            let rows = classic_frame(120, 40, &frame);
            assert_eq!(rows.last().unwrap(), recorded.as_str().unwrap());
        }
    }

    /// The classic renderer prints its header and the draft's row as they are: neither holds a
    /// control character of a setting, a Model's id or a command's file.
    #[test]
    fn the_classic_header_and_the_hint_hold_no_control_characters() {
        let hostile = |name: &str| format!("{name}[\x1b]52;c;cnl1emk=\x07\x1b[7C\u{9b}\u{202e}]");
        let header = classic_header(
            120,
            &hostile("WS"),
            None,
            Some(&hostile("MODEL")),
            Some(&hostile("INFO")),
            Some(&hostile("STARTUP")),
            Some(&hostile("ANNOUNCED")),
        );
        let hinted = DraftView::new(&draft("/x "), 120).with_hint(Some(hostile("HINT")));
        let frame = Frame {
            workspace: "w",
            draft: hinted,
            ..Default::default()
        };
        let style = regex::Regex::new(r"\x1b\[[0-9;]*m").unwrap();
        let rows: Vec<String> = (header.iter().chain(&classic_frame(120, 24, &frame)))
            .map(|row| style.replace_all(row, "").into_owned())
            .collect();
        for name in ["WS", "MODEL", "INFO", "STARTUP", "ANNOUNCED", "HINT"] {
            let shown = format!("{name}[\u{fffd}]");
            assert!(rows.iter().any(|row| row.contains(&shown)), "{rows:#?}");
        }
        for row in &rows {
            let found = row.chars().find(|c| c.is_control() || *c == '\u{202e}');
            assert_eq!(found, None, "{row:?}");
        }
    }

    /// fixtures/settings/safe-mode-120x40.json, `start` and `variable`.
    #[test]
    fn safe_mode_is_named_under_the_header() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/settings/safe-mode-120x40.json"
        ))
        .unwrap();
        for (by, case) in [(By::Option, "start"), (By::Variable, "variable")] {
            let rows = safe_mode_rows(Some(by), 120).concat();
            assert_eq!(
                serde_json::json!(rows),
                fixture["expected"][case]["notice"],
                "{case}"
            );
        }
        let [off, way] = safe_mode_rows(Some(By::Background), 40);
        assert!(off[0].starts_with("⚠ Safe mode: ") && off[1].starts_with("  "));
        assert!(off.iter().chain(&way).all(|row| wrap::cells(row) <= 40));
        assert_eq!(safe_mode_rows(None, 120).concat(), Vec::<String>::new());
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
            classic_header(
                40,
                frame.workspace,
                Some(CLASSIC_ON),
                None,
                None,
                None,
                None
            )[3..],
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
            footer: Some("  Press Ctrl-C again to exit".into()),
            ..frame
        };
        let rows = classic_frame(40, 24, &frame);
        assert_eq!(rows[1], "❯\u{a0}\x1b[7m漢\x1b[27m字 one");
        assert_eq!(rows[3], "  Press Ctrl-C again to exit");
    }

    /// The fullscreen echo rows of a submitted `line` at `width` and their roles, as the frame
    /// draws them.
    fn echo_roles(line: &str, width: usize) -> Vec<(String, Role)> {
        let entry = Entry::Submitted {
            line: line.into(),
            result: vec!["done".into()],
        };
        let (laid, roles) = ended_echo(&entry, width).unwrap_or_else(|| {
            let rows = entry.rows(width);
            let roles = entry_roles(&entry, rows.len(), width, None);
            (rows.into(), roles)
        });
        laid.rows
            .into_iter()
            .map(|row| row.trim_end().to_owned())
            .zip(roles)
            .filter(|(_, role)| *role != Role::Result)
            .collect()
    }

    /// The '/rename' line whose echo, '❯ /rename ' and a name of 'N's, is `cells` wide.
    fn rename_of(cells: usize) -> String {
        format!(
            "/rename {}",
            "N".repeat(cells - "❯ /rename ".chars().count())
        )
    }

    /// fixtures/terminal/command-echo-120x40.json, commands and prompts: /rename, /tui and /color
    /// end their background one cell after the text, wide characters taking two cells.
    #[test]
    fn rename_tui_and_color_lines_end_one_cell_after_their_text() {
        for (line, end) in [
            ("/rename Alpha", 16),
            ("/tui", 7),
            ("/color red", 13),
            ("/rename 日本語の名前", 23),
        ] {
            assert_eq!(
                echo_roles(line, 120),
                [(format!("❯ {line}"), Role::Command(end))],
                "{line}"
            );
        }
    }

    /// fixtures/terminal/wrapped-rows-120x40.json, colour: a command's typed line break starts its
    /// row at the left edge, and every row fills the row.
    #[test]
    fn a_typed_newline_keeps_full_width_submitted_rows() {
        assert_eq!(
            echo_roles("/rename Alpha\nBeta", 120),
            [
                ("❯ /rename Alpha".to_owned(), Role::Submitted),
                ("Beta".to_owned(), Role::Submitted),
            ]
        );
    }

    /// fixtures/terminal/command-echo-120x40.json, commands, prompts and wrap: /effort low and
    /// prompts fill the row, wrapped rows two cells in.
    #[test]
    fn effort_and_prompt_lines_fill_the_row() {
        for line in ["/effort low", "Say it.", "Say 日本語の名前 now."] {
            assert_eq!(
                echo_roles(line, 120),
                [(format!("❯ {line}"), Role::Submitted)],
                "{line}"
            );
        }
        let words: Vec<String> = (1..=24).map(|n| format!("word{n:02}")).collect();
        let roles = echo_roles(&format!("Say it. {}", words.join(" ")), 120);
        assert_eq!(roles.len(), 2);
        assert!(roles[1].0.starts_with("  word16"), "{:?}", roles[1].0);
        assert!(roles.iter().all(|(_, role)| *role == Role::Submitted));
    }

    /// fixtures/terminal/command-echo-120x40.json, wrap: the end is the width at most; a line
    /// wraps one cell short of the right edge, its later rows at the left edge, and every row
    /// takes the end of the widest.
    #[test]
    fn command_lines_at_the_right_edge_and_wrapped() {
        let n = |count: usize| "N".repeat(count);
        assert_eq!(
            echo_roles(&rename_of(118), 120),
            [(format!("❯ {}", rename_of(118)), Role::Command(119))]
        );
        assert_eq!(
            echo_roles(&rename_of(119), 120),
            [(format!("❯ {}", rename_of(119)), Role::Command(120))]
        );
        assert_eq!(
            echo_roles(&rename_of(120), 120),
            [
                ("❯ /rename".to_owned(), Role::Command(111)),
                (n(110), Role::Command(111)),
            ]
        );
        assert_eq!(
            echo_roles(&rename_of(150), 120),
            [
                (format!("❯ /rename {}", n(109)), Role::Command(120)),
                (n(31), Role::Command(120)),
            ]
        );
    }

    /// fixtures/terminal/wrapped-rows-120x40.json, echo-classic: a wrapped command's later rows
    /// start at the left edge in the classic renderer's printed rows too.
    #[test]
    fn a_wrapped_command_starts_its_later_rows_at_the_left_edge_outside_the_frame() {
        let entry = Entry::Submitted {
            line: rename_of(150),
            result: vec!["done".into()],
        };
        let rows = trimmed(&entry, 120);
        assert_eq!(rows[1], "N".repeat(31));
        assert_eq!(rows[2], "  ⎿ \u{a0}done");
    }

    /// A Read that loaded files stands on its own in the fullscreen detailed transcript as every
    /// call does there (chunk-95501bc6.js, `expandRows`), and wraps under its parenthesis.
    #[test]
    fn a_read_that_loaded_files_wraps_under_its_parenthesis_in_the_detailed_transcript() {
        let read = grouped::Folded {
            id: "r".into(),
            kind: grouped::Kind::Read,
            path: None,
            failed: false,
            detail: Some((
                format!("● Read({})", "n".repeat(150)),
                vec!["Read 2 lines".into()],
            )),
        };
        let transcript = [Entry::Group(vec![
            read,
            grouped::Folded::loaded("AGENTS.md"),
        ])];
        let second_row = |detailed| {
            let frame = Frame {
                workspace: "w",
                transcript: &transcript,
                detailed,
                verbose: true,
                ..Default::default()
            };
            let rows = frame.above(120).rows.clone();
            let first = rows
                .iter()
                .position(|row| row.starts_with("● Read("))
                .unwrap();
            rows[first + 1].clone()
        };
        assert_eq!(second_row(true), format!("      {})", "n".repeat(37)));
        assert_eq!(second_row(false), format!("  {})", "n".repeat(37)));
    }

    /// The error under a failed call keeps its colour when the call takes more than one row, and
    /// the call's later rows take none.
    #[test]
    fn a_failed_call_of_several_rows_marks_its_error_only() {
        for command in [format!(": {}", "err ".repeat(40)), ": a\n: b".into()] {
            let transcript = [Entry::Group(vec![grouped::Folded {
                id: String::new(),
                kind: grouped::Kind::Command,
                path: None,
                failed: true,
                detail: Some((
                    format!("● Bash({command})"),
                    vec!["Error: Exit code 3".into()],
                )),
            }])];
            let frame = Frame {
                workspace: "w",
                transcript: &transcript,
                detailed: true,
                ..Default::default()
            };
            let above = frame.above(120);
            let first = (above.rows.iter())
                .position(|row| row.starts_with("● Bash("))
                .unwrap();
            let failed: Vec<bool> = above.roles[first..first + 3]
                .iter()
                .map(|role| matches!(role, Role::Failed(..)))
                .collect();
            assert_eq!(failed, [true, false, true], "{command}");
        }
    }

    /// A prompt that starts with a path, or with two slashes, names no command: its later rows
    /// stay two cells in (fixtures/terminal/wrapped-rows-120x40.json, the /nodir prompt).
    #[test]
    fn a_wrapped_prompt_that_starts_with_a_slash_keeps_its_indent() {
        for head in ["/nodir/file.txt", "//note"] {
            let line = format!("{head} {}", "word ".repeat(30).trim_end());
            let entry = Entry::prompt(line, Vec::new());
            assert!(trimmed(&entry, 120)[1].starts_with("  word"), "{head}");
        }
    }

    #[test]
    fn a_submitted_command_is_echoed_after_an_ordinary_space() {
        assert_eq!(
            echo("/tui fullscreen"),
            ["❯ /tui fullscreen", ""].map(String::from)
        );
    }

    /// fixtures/authorization/read-outside-prompt-120x40.json, cases[1]: the add-directory
    /// dialog's rows at 120 columns, with Ryuzi's name, its default on 'No, start without it'.
    #[test]
    fn the_add_directory_dialog_asks_about_the_folder() {
        let rows = add_directory_dialog(120, Path::new(r"D:\p\outside"), 0, false);
        assert_eq!(rows[0], "");
        assert_eq!(rows[1], rule(120));
        assert_eq!(rows[2], " Adding a new directory:");
        assert_eq!(rows[4], r" D:\p\outside");
        assert_eq!(
            rows[6],
            " This session hasn't worked here before. Is this a directory you created or one you \
             trust?"
        );
        assert!(rows[7].starts_with(" Ryuzi'll be able to read, edit, and execute files here."));
        let last = rows.len() - 1;
        // The fixture's rows 10 to 16, as its row 6 question and three rows of text above them.
        assert_eq!(last, 16);
        assert_eq!(rows[last - 5], " Security guide");
        assert_eq!(rows[last - 3], " ❯ No, start without it");
        assert_eq!(rows[last - 2], "   Yes, add it");
        assert_eq!(rows[last], " Enter to confirm · Esc to exit");
        let yes = add_directory_dialog(120, Path::new(r"D:\p\outside"), 1, false);
        assert_eq!(yes[last - 2], " ❯ Yes, add it");
    }

    /// fixtures/context/external-imports-dialog-120x40.json, screen.three, with Ryuzi's names
    /// (ADR 0043): the rows from the blank row above the rule to the footer, No first and
    /// focused; the security link row is blank, as what Ryuzi shows there is not decided.
    #[test]
    fn the_external_imports_dialog_lists_the_imports() {
        let imports: Vec<PathBuf> = ["proj\\outside-rel.md", "proj\\outside-abs.md", "tilde.md"]
            .iter()
            .map(|name| PathBuf::from(format!(r"D:\h\{name}")))
            .collect();
        let rows = external_imports_dialog(120, &imports, 0, false);
        let wanted = [
            String::new(),
            rule(120),
            "  Allow external AGENTS.md file imports?".into(),
            String::new(),
            "  This project's AGENTS.md or .ryuzi/rules imports files outside the current working \
             directory. Never allow this for"
                .into(),
            "  third-party repositories.".into(),
            String::new(),
            "  External imports:".into(),
            r"    D:\h\proj\outside-rel.md".into(),
            r"    D:\h\proj\outside-abs.md".into(),
            r"    D:\h\tilde.md".into(),
            String::new(),
            "  Important: Only use Ryuzi with files you trust. Accessing untrusted files may pose \
             security risks"
                .into(),
            String::new(),
            String::new(),
            "  ❯ No, disable external imports".into(),
            "    Yes, allow external imports".into(),
            String::new(),
            "  Enter to confirm · Esc to disable".into(),
        ];
        assert_eq!(rows, wanted);
        let yes = external_imports_dialog(120, &imports, 1, false);
        assert_eq!(yes[15], "    No, disable external imports");
        assert_eq!(yes[16], "  ❯ Yes, allow external imports");
        let armed = external_imports_dialog(120, &imports, 0, true);
        assert_eq!(armed[18], format!("  {CTRL_C_HINT}"));
    }

    #[test]
    fn a_long_server_name_is_cut_with_an_ellipsis_at_the_rows_end() {
        let long = "a".repeat(100);
        let rows = mcp_dialog(120, &long, 2, false);
        assert!(wrap::cells(&rows[2]) <= 120, "{}", rows[2]);
        assert_eq!(wrap::cells(&rows[2]), 120);
        assert!(rows[2].ends_with('…'), "{}", rows[2]);
        assert!(rows[2].starts_with("  New MCP server found in this project: "));
        let short = mcp_dialog(120, "proj", 2, false);
        assert_eq!(short[2], "  New MCP server found in this project: proj");
    }

    /// screen.nine: more than eight imports list the first six and two summary rows; up to
    /// eight are all listed (static reading only).
    #[test]
    fn the_external_imports_dialog_summarizes_more_than_eight() {
        let imports = |count: usize| -> Vec<PathBuf> {
            (1..=count)
                .map(|n| PathBuf::from(format!(r"D:\h\proj\ext{n}.md")))
                .collect()
        };
        let rows = external_imports_dialog(120, &imports(9), 0, false);
        assert_eq!(rows[7], "  External imports:");
        assert_eq!(rows[8], r"    D:\h\proj\ext1.md");
        assert_eq!(rows[13], r"    D:\h\proj\ext6.md");
        assert_eq!(rows[14], "    … +3 imports not shown.");
        assert_eq!(
            rows[15],
            "    Yes covers those too, plus any this project adds later."
        );
        assert_eq!(rows[16], "");
        assert_eq!(rows[20], "  ❯ No, disable external imports");
        assert_eq!(rows[23], "  Enter to confirm · Esc to disable");
        assert_eq!(rows.len(), 24);
        let eight = external_imports_dialog(120, &imports(8), 0, false);
        assert_eq!(eight[15], r"    D:\h\proj\ext8.md");
        assert_eq!(eight[16], "");
    }

    #[test]
    fn a_long_import_path_is_cut_in_the_middle() {
        assert_eq!(cut_middle(r"D:\abcdefgh.md", 20), r"D:\abcdefgh.md");
        assert_eq!(cut_middle(r"D:\abcdefgh.md", 9), r"D:\a…h.md");
        let long = PathBuf::from(format!(r"D:\{}.md", "x".repeat(60)));
        let rows = external_imports_dialog(40, &[long], 0, false);
        let path = rows.iter().find(|row| row.starts_with(r"    D:\")).unwrap();
        // Four cells of indent and the 34 cells the path is cut to, two short of the edge.
        assert_eq!(wrap::cells(path), 38);
        assert!(path.contains('…') && path.ends_with("xx.md"), "{path}");
    }

    /// fixtures/authorization/read-outside-prompt-120x40.json, cases[2] and its outsideLength
    /// rule: the notice is 62 cells plus the folder's length; it takes one row up to a folder of
    /// 58 characters and breaks after 'add a' from 59.
    #[test]
    fn the_started_without_notice_wraps_after_add_a() {
        let folder = |length: usize| format!(r"D:\{}", "f".repeat(length - 3));
        let notice = |length: usize| info_rows(Some(&started_without(&[folder(length)])), 120);
        let fits = notice(58);
        assert_eq!(fits.len(), 1);
        assert_eq!(wrap::cells(&fits[0]), 120);
        assert!(fits[0].starts_with("ℹ Started without --add-dir D:\\"));
        let wrapped = notice(59);
        assert_eq!(wrapped.len(), 2);
        assert!(wrapped[0].ends_with(" · use /add-dir to add a"));
        assert_eq!(wrapped[1], "  directory");
    }

    /// A panel that fits, or hides only its first row, is drawn without the count; a taller one
    /// shows its end with the count in its lowest blank row below the screen's first, or in a row
    /// added at the end when it has none there (static reading of chunk-7efwbsvy.js).
    #[test]
    fn a_panel_taller_than_the_screen_shows_its_end_and_counts_the_rows_above() {
        let panel = |rows: &[&str]| rows.iter().map(|row| (*row).to_owned()).collect::<Vec<_>>();
        let tall = panel(&["", "a", "b", "c", "", "d", "", "e"]);
        assert_eq!(fitted(tall.clone(), 8), (tall.clone(), 0));
        assert_eq!(fitted(tall.clone(), 7), (tall[1..].to_vec(), 1));
        let (shown, hidden) = fitted(tall.clone(), 4);
        assert_eq!(hidden, 4);
        assert_eq!(shown, panel(&["", "d", " ↑ 3 more lines", "e"]));
        let (shown, hidden) = fitted(tall, 2);
        assert_eq!((shown, hidden), (panel(&["e", " ↑ 6 more lines"]), 7));
        let (shown, hidden) = fitted(panel(&["", "a", "b", "c"]), 2);
        assert_eq!((shown, hidden), (panel(&["c", " ↑ 2 more lines"]), 3));
        let (shown, hidden) = fitted(panel(&["", "a", "b", "c"]), 1);
        assert_eq!((shown, hidden), (panel(&[" ↑ 3 more lines"]), 4));
    }

    /// fixtures/terminal/mermaid-fences-120x40.json, `seed-classic-120`: the classic renderer
    /// prints a reply in the styles the frame draws it in, the bullet in the theme's text colour,
    /// a dim language name and the JavaScript tokens in their colours; without colours, plain.
    #[test]
    fn classic_reply_rows_carry_the_frames_styles() {
        let mut colours = theme::Theme::from_environment(Some("dark".into())).colours(None);
        colours.level = theme::Level::TrueColour;
        let rows = classic_reply_rows(
            "Before unsupported\n\n```mermaid\npie\n\"one\" : 1\n```\n\nAfter unsupported",
            120,
            colours,
            false,
        );
        assert_eq!(
            rows,
            [
                "\x1b[0m\x1b[38;2;255;255;255m●\x1b[0m Before unsupported",
                "  ",
                "  \x1b[0m\x1b[2mmermaid\x1b[0m",
                "  pie",
                "  \"one\" : 1",
                "  ",
                "  After unsupported",
            ]
        );
        let rows = classic_reply_rows(
            "Before ordinary\n\n```js\nconst answer = 42;\n```\n\nAfter ordinary",
            80,
            colours,
            false,
        );
        assert!(
            rows[2].starts_with("  \x1b[0m\x1b[38;5;12mconst"),
            "{:?}",
            rows[2]
        );
        assert!(rows[2].contains("\x1b[38;5;2m42\x1b[0m;"), "{:?}", rows[2]);
        colours.level = theme::Level::None;
        let plain = classic_reply_rows("Before\n\n```mermaid\npie\n```", 120, colours, false);
        assert_eq!(plain, ["● Before", "  ", "  mermaid", "  pie"]);
    }
}
