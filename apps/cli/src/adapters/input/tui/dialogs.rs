//! Dialogs and questions: the decisions the shell draws below the cursor before the composer
//! opens or while `/resume` switches Sessions, and the keys that answer them.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

use ratatui::backend::Backend;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::{Terminal, TerminalOptions, Viewport};

use super::composer::EXIT_WINDOW;
use super::joined::erase_inline;
use super::keys::{Input, Key};
use super::shell::{backend, size};
use super::terminal::{Console, Event};
use super::{printable, quit, view, wrap, Boot, Ending};
use crate::adapters::output::settings;
use crate::domain::workspace::{SettingsError, TrustRoot};

/// A decision on screen.
pub(super) enum Dialog<'a> {
    Bypass,
    /// The environment's key for `variable`, shown by its last characters, `tail`.
    ApiKey {
        variable: &'a str,
        tail: &'a str,
    },
    Trust {
        workspace: &'a Path,
        root: &'a TrustRoot,
        sets_environment: bool,
    },
    Settings(&'a [SettingsError]),
    Transfer(&'a str),
    /// Whether to add a folder `--add-dir` names to this Session's working directories.
    AddDirectory(&'a Path),
    /// Whether the instruction files may load these imports from outside the workspace.
    ExternalImports(&'a [PathBuf]),
    /// Whether to use the project `.mcp.json` server `name`.
    ProjectMcp(&'a str),
}

pub(super) fn fix_prompt(errors: &[SettingsError]) -> String {
    let mut text = String::from(
        "A settings file could not be read, so this session started without the settings in it. \
         Open the file, find what makes it invalid and correct that, keeping every setting it holds. \
         Then say what you changed.\n",
    );
    for error in errors {
        text.push_str(&format!(
            "\n- Settings ({}): {}",
            error.file.display(),
            view::settings_problem(error)
        ));
    }
    text
}

pub(super) enum Answer {
    Proceed,
    /// Whether to perform the action offered by the dialog.
    Approve(bool),
    /// The answer to the project MCP server dialog.
    Mcp(settings::McpChoice),
    /// Ends the shell and leaves the dialog as drawn.
    End(Ending),
    /// Ends the shell after erasing the dialog.
    Erase(Ending),
}

impl Dialog<'_> {
    pub(super) fn rows(&self, width: usize, focus: usize, armed: bool) -> Vec<String> {
        let mut rows = match self {
            Dialog::Bypass => view::bypass_dialog(width, focus, armed),
            Dialog::ApiKey { variable, tail } => {
                view::api_key_dialog(width, variable, tail, focus, armed)
            }
            Dialog::Trust {
                workspace,
                root,
                sets_environment,
            } => view::trust_dialog(width, workspace, root, *sets_environment, focus, armed),
            Dialog::Settings(error) => view::settings_dialog(width, error, focus, armed),
            Dialog::Transfer(provider) => vec![
                "─".repeat(width),
                format!(" Send conversation history to {provider}?"),
                format!(" {} Yes", if focus == 0 { "❯" } else { " " }),
                format!(" {} No", if focus == 1 { "❯" } else { " " }),
                if armed {
                    format!(" {}", view::CTRL_C_HINT)
                } else {
                    " Enter to select · Esc to cancel".into()
                },
            ],
            Dialog::AddDirectory(folder) => view::add_directory_dialog(width, folder, focus, armed),
            Dialog::ExternalImports(imports) => {
                view::external_imports_dialog(width, imports, focus, armed)
            }
            Dialog::ProjectMcp(name) => view::mcp_dialog(width, name, focus, armed),
        };
        rows.iter_mut().for_each(printable::visible);
        rows
    }

    pub(super) fn choices(&self) -> usize {
        match self {
            Dialog::Bypass | Dialog::ApiKey { .. } => 2,
            Dialog::Trust { .. } => 2,
            Dialog::Settings(_) => 3,
            Dialog::Transfer(_) | Dialog::AddDirectory(_) => 2,
            Dialog::ExternalImports(_) => 2,
            Dialog::ProjectMcp(_) => 3,
        }
    }

    /// The choice focused when the dialog opens: No, on the key dialog, and Continue on the
    /// project MCP dialog.
    pub(super) fn first_focus(&self) -> usize {
        match self {
            Dialog::ApiKey { .. } | Dialog::Transfer(_) => 1,
            Dialog::ProjectMcp(_) => 2,
            _ => 0,
        }
    }

    /// Whether Enter on the choice `focus` allows or starts something. The settings dialog opens on
    /// the offer to have the file fixed.
    fn allows(&self, focus: usize) -> bool {
        match self {
            Dialog::Settings(_) => focus != 1,
            _ => focus != self.first_focus(),
        }
    }

    /// What Enter on the focused choice does.
    fn choose(&self, focus: usize) -> Answer {
        match (self, focus) {
            (Dialog::Bypass, 1) => Answer::Proceed,
            (Dialog::Bypass, _) => Answer::End(quit(1)),
            (Dialog::ApiKey { .. }, focus) => Answer::Approve(focus == 0),
            (Dialog::Transfer(_), 0) => Answer::Proceed,
            (Dialog::Transfer(_), _) => Answer::Erase(quit(0)),
            (Dialog::Trust { .. }, 0) => declined(1),
            (Dialog::Trust { .. }, _) => Answer::Proceed,
            (Dialog::Settings(_), 0) => Answer::Approve(true),
            (Dialog::Settings(_), 1) => Answer::End(quit(1)),
            (Dialog::Settings(_), _) => Answer::Proceed,
            (Dialog::AddDirectory(_) | Dialog::ExternalImports(_), focus) => {
                Answer::Approve(focus == 1)
            }
            (Dialog::ProjectMcp(_), 0) => Answer::Mcp(settings::McpChoice::Use),
            (Dialog::ProjectMcp(_), 1) => Answer::Mcp(settings::McpChoice::UseAll),
            (Dialog::ProjectMcp(_), _) => Answer::Mcp(settings::McpChoice::Continue),
        }
    }

    /// Esc. On the key dialog it answers No, as the comparator's does (evidence
    /// 18f1a5d8-e815-4c7f-ae7a-705591405da2), and on the external imports dialog too
    /// (external-imports-dialog-120x40.json). On the project MCP dialog it rejects, as Continue
    /// does (tui-trusted). On the add-directory dialog it exits, as its hint says; what the
    /// comparator leaves then is not measured.
    fn escape(&self) -> Answer {
        match self {
            Dialog::ApiKey { .. } | Dialog::ExternalImports(_) => Answer::Approve(false),
            Dialog::Bypass => Answer::End(quit(0)),
            Dialog::Trust { .. } => declined(0),
            Dialog::Settings(_) => Answer::End(quit(1)),
            Dialog::ProjectMcp(_) => Answer::Mcp(settings::McpChoice::Continue),
            Dialog::Transfer(_) | Dialog::AddDirectory(_) => Answer::Erase(quit(0)),
        }
    }

    /// Ctrl+C twice. The comparator leaves the trust dialog on screen but erases the settings
    /// dialog and the key dialog, which then records no answer (evidence
    /// e589b20d-e9ad-4c97-970f-7129ef15f93b); the add-directory and external imports dialogs
    /// are erased too (not measured).
    fn interrupt(&self) -> Answer {
        match self {
            Dialog::Bypass => Answer::End(quit(1)),
            Dialog::ApiKey { .. } => Answer::Erase(quit(1)),
            Dialog::Trust { .. } => declined(1),
            Dialog::Settings(_) => Answer::Erase(quit(1)),
            Dialog::Transfer(_)
            | Dialog::AddDirectory(_)
            | Dialog::ExternalImports(_)
            | Dialog::ProjectMcp(_) => Answer::Erase(quit(1)),
        }
    }
}

/// Declining trust prints the not-trusted message; declining with status 1 also leaves a blank
/// row below the cursor, as the comparator does.
fn declined(code: u8) -> Answer {
    Answer::End(Ending {
        message: view::declined().into(),
        spare_row: code == 1,
        ..quit(code)
    })
}

/// The rule may scroll off the top in the shell. Every other row must
/// survive exactly as laid out, including the recipient and both choices.
pub(super) fn history_fits(rows: &[String], width: usize, available: usize) -> bool {
    available >= rows.len().saturating_sub(1)
        && rows
            .iter()
            .skip(1)
            .all(|row| !row.chars().any(char::is_control) && wrap::cells(row) <= width)
}

/// Draws a dialog below the cursor and waits for its answer. Proceeding or erasing erases the
/// dialog and leaves the cursor where it started; ending leaves the dialog and puts the cursor on
/// the blank row below it.
pub(super) fn ask(console: &mut Console, dialog: &Dialog) -> io::Result<Answer> {
    let width = usize::from(crossterm::terminal::size()?.0);
    let height = dialog.rows(width, 0, false).len() + 1;
    let viewport = Viewport::Inline(u16::try_from(height).unwrap_or(u16::MAX));
    let mut terminal =
        Terminal::with_options(backend().inline(console), TerminalOptions { viewport })?;
    ask_on(console, dialog, &mut terminal)
}

pub(super) fn ask_on(
    console: &mut Console,
    dialog: &Dialog,
    terminal: &mut Terminal<impl Backend<Error = io::Error>>,
) -> io::Result<Answer> {
    let answer = if matches!(dialog, Dialog::Transfer(_)) {
        ask_transfer(console, dialog, terminal)?
    } else {
        ask_with(console, &Boot::default(), dialog, |rows| {
            terminal.draw(|frame| {
                let lines: Vec<Line> = rows.into_iter().map(Line::raw).collect();
                frame.render_widget(Paragraph::new(lines), frame.area());
            })?;
            Ok(())
        })?
    };
    // A startup dialog's exit window belongs only to that dialog.
    console.dialog_interrupt = None;
    match answer {
        Answer::Proceed | Answer::Approve(_) | Answer::Mcp(_) | Answer::Erase(_) => {
            erase_inline(terminal)?
        }
        Answer::End(_) => {
            let area = terminal.get_frame().area();
            terminal.set_cursor_position((0, area.bottom().saturating_sub(1)))?;
        }
    }
    Ok(answer)
}

/// The first Ctrl+C of a start-up dialog while its hint is shown.
pub(super) fn hinted(console: &Console) -> Option<Instant> {
    let (pressed, hint) = console.dialog_interrupt?;
    hint.then_some(pressed)
}

/// Takes the hint of a first Ctrl+C away once the exit window is over.
pub(super) fn expire_hint(console: &mut Console) {
    if let Some((pressed, hint)) = &mut console.dialog_interrupt {
        *hint &= Instant::now() < *pressed + EXIT_WINDOW;
    }
}

/// Whether this Ctrl+C is the second within the exit window, by when the two arrived at the
/// console; the first arms it.
pub(super) fn second_press(console: &mut Console) -> bool {
    let at = console.last_read;
    (console.dialog_interrupt.replace((at, true)))
        .is_some_and(|(pressed, _)| at < pressed + EXIT_WINDOW)
}

pub(super) fn ask_with(
    console: &mut Console,
    boot: &Boot,
    dialog: &Dialog,
    mut draw: impl FnMut(Vec<String>) -> io::Result<()>,
) -> io::Result<Answer> {
    let mut focus = dialog.first_focus();
    let mut drawn = None;
    let answer = loop {
        let armed = hinted(console);
        let state = (focus, armed.is_some());
        if drawn != Some(state) {
            if drawn.is_none() {
                console.begin_prompt()?;
            }
            draw(dialog.rows(size()?.0, focus, armed.is_some()))?;
            if drawn.is_none() {
                console.first_frame()?;
            }
            drawn = Some(state);
        }
        let key = match boot.next(console, armed.map(|pressed| pressed + EXIT_WINDOW))? {
            None => {
                expire_hint(console);
                continue;
            }
            Some(Event::Input(Input::Key(key))) => key,
            Some(_) => continue,
        };
        // Startup transfers use ask_transfer. Here /resume is already in the shell.
        if key == Key::CtrlC && matches!(dialog, Dialog::Transfer(_)) {
            console.dialog_interrupt = Some((console.last_read, true));
            break dialog.escape();
        }
        if let Some(answer) = dialog_key(dialog, key, &mut focus, console) {
            break answer;
        }
    };
    Ok(answer)
}

fn ask_transfer(
    console: &mut Console,
    dialog: &Dialog,
    terminal: &mut Terminal<impl Backend<Error = io::Error>>,
) -> io::Result<Answer> {
    let mut focus = dialog.first_focus();
    let mut drawn = None;
    // Earlier resizes predate this dialog's first frame.
    console.take_resize();
    let mut history_size = None;
    let mut fits = true;
    let answer = loop {
        let armed = hinted(console);
        let state = (focus, armed.is_some());
        if drawn != Some(state) {
            let size = terminal.size()?;
            let rows = dialog.rows(usize::from(size.width), focus, armed.is_some());
            let previous = fits;
            terminal.draw(|frame| {
                let area = frame.area();
                // Inline starts at the rule. Check the actual viewport,
                // which may be shorter than the terminal.
                fits = history_fits(
                    &rows,
                    usize::from(area.width),
                    usize::from(area.height.saturating_sub(1)),
                );
                let lines: Vec<Line> = rows.into_iter().map(Line::raw).collect();
                frame.render_widget(Paragraph::new(lines), area);
            })?;
            if Some(size) != history_size || previous != fits {
                console.history_frame()?;
                history_size = Some(size);
            }
            drawn = Some(state);
        }
        // Poll a clipped dialog even without resize events from the Unix reader.
        let resize = (!fits).then(|| Instant::now() + std::time::Duration::from_millis(100));
        let deadline = armed.map(|pressed| pressed + EXIT_WINDOW);
        let event = console.next(deadline.into_iter().chain(resize).min())?;
        if event.is_none() {
            expire_hint(console);
        }
        let size = terminal.size()?;
        if console.take_resize()
            || Some(size) != history_size
            || matches!(event, Some(Event::Resize))
        {
            erase_inline(terminal)?;
            history_size = None;
            drawn = None;
            if !matches!(&event, Some(Event::Input(input)) if input.cancels()) {
                drop_event(console, &event);
                continue;
            }
        }
        let key = match event {
            Some(Event::Input(Input::Key(key))) if fits || matches!(key, Key::Esc | Key::CtrlC) => {
                key
            }
            _ => {
                drop_event(console, &event);
                continue;
            }
        };
        if let Some(answer) = dialog_key(dialog, key, &mut focus, console) {
            break answer;
        }
    };
    console.end_history();
    Ok(answer)
}

/// A key that the dialog could not take counts as lost.
fn drop_event(console: &mut Console, event: &Option<Event>) {
    if matches!(event, Some(Event::Input(input)) if input.types()) {
        console.lost = Some(console.read_by());
    }
}

pub(super) fn dialog_key(
    dialog: &Dialog,
    key: Key,
    focus: &mut usize,
    console: &mut Console,
) -> Option<Answer> {
    let choices = dialog.choices();
    let key = key.unbound();
    if key != Key::Enter && console.lost_in_one_go() {
        // Typed on in one go with the lost key: the pause after it has not begun.
        console.lost = Some(console.read_by());
    }
    match key {
        // Focus wraps from either end to the other.
        Key::Up => *focus = (*focus + choices - 1) % choices,
        Key::Down => *focus = (*focus + 1) % choices,
        // A key typed in one go with this one was lost: the focus may stand elsewhere than the
        // person left it.
        Key::Enter if dialog.allows(*focus) && console.lost_in_one_go() => console.held_back(),
        Key::Enter => return Some(dialog.choose(*focus)),
        Key::Esc => return Some(dialog.escape()),
        Key::CtrlC if second_press(console) => return Some(dialog.interrupt()),
        _ => {}
    }
    None
}
