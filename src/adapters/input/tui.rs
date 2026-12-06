//! The interactive shell (seam S2). The decisions that open a Workspace are drawn inline on the
//! main screen, where the shell's first output starts; the composer opens in the alternate screen
//! once they are made. Only Up, Down, Enter, Esc and Ctrl+C are handled yet.

mod terminal;
mod view;
mod wrap;

use std::env;
use std::fs;
use std::io::{self, Stdout};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use ratatui::backend::CrosstermBackend;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::{Terminal, TerminalOptions, Viewport};

use crate::application::workspace::{Opening, Profile};
use crate::domain::workspace::{Decision, SettingsError};
use terminal::{next_key, Console, Key};
use view::Composer;

/// A second Ctrl+C within this time of the first exits.
const EXIT_WINDOW: Duration = Duration::from_millis(800);

/// How the shell ends: its exit status, the lines printed below what it left on screen, and
/// whether a blank row stays below the cursor after them.
struct Ending {
    code: u8,
    message: Vec<String>,
    spare_row: bool,
}

/// Runs the shell in the console that stdin and stdout are attached to.
pub fn run<P: Profile>(opening: Opening<P>) -> ExitCode {
    create_temporary_directory();
    let ended = Console::open().and_then(|mut console| {
        let ending = session(&mut console, opening)?;
        console.close(&ending.message, ending.spare_row)?;
        Ok(ending.code)
    });
    match ended {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("{}: {error}", view::COMMAND);
            ExitCode::FAILURE
        }
    }
}

fn session<P: Profile>(console: &mut Console, mut opening: Opening<P>) -> io::Result<Ending> {
    let workspace = opening.workspace().to_string_lossy().into_owned();
    while let Some(decision) = opening.next_decision() {
        let dialog = match &decision {
            Decision::Trust { sets_environment } => Dialog::Trust {
                workspace: &workspace,
                sets_environment: *sets_environment,
            },
            Decision::InvalidSettings(error) => Dialog::Settings(error),
        };
        match ask(&dialog)? {
            Answer::Proceed if matches!(decision, Decision::Trust { .. }) => opening.trust()?,
            Answer::Proceed => {}
            Answer::End(ending) | Answer::Erase(ending) => return Ok(ending),
        }
    }
    let home = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    let shown = view::shown_workspace(opening.workspace(), home.as_deref());
    composer(console, &shown)
}

/// A decision on screen.
enum Dialog<'a> {
    Trust {
        workspace: &'a str,
        sets_environment: bool,
    },
    Settings(&'a SettingsError),
}

enum Answer {
    Proceed,
    /// Ends the shell and leaves the dialog as drawn.
    End(Ending),
    /// Ends the shell after erasing the dialog.
    Erase(Ending),
}

impl Dialog<'_> {
    fn rows(&self, width: usize, focus: usize, armed: bool) -> Vec<String> {
        match self {
            Dialog::Trust {
                workspace,
                sets_environment,
            } => view::trust_dialog(width, workspace, *sets_environment, focus, armed),
            Dialog::Settings(error) => view::settings_dialog(width, error, focus, armed),
        }
    }

    fn choices(&self) -> usize {
        match self {
            Dialog::Trust { .. } => 2,
            Dialog::Settings(_) => 3,
        }
    }

    /// What Enter on the focused choice does; `None` when it does nothing yet.
    fn choose(&self, focus: usize) -> Option<Answer> {
        match (self, focus) {
            (Dialog::Trust { .. }, 0) => Some(declined(1)),
            (Dialog::Trust { .. }, _) => Some(Answer::Proceed),
            // Fixing with the assistant submits a Turn, which needs a Provider (ADR 0007).
            (Dialog::Settings(_), 0) => None,
            (Dialog::Settings(_), 1) => Some(Answer::End(quit(1))),
            (Dialog::Settings(_), _) => Some(Answer::Proceed),
        }
    }

    fn escape(&self) -> Answer {
        match self {
            Dialog::Trust { .. } => declined(0),
            Dialog::Settings(_) => Answer::End(quit(1)),
        }
    }

    /// Ctrl+C twice. The comparator leaves the trust dialog on screen but erases the settings
    /// dialog.
    fn interrupt(&self) -> Answer {
        match self {
            Dialog::Trust { .. } => declined(1),
            Dialog::Settings(_) => Answer::Erase(quit(1)),
        }
    }
}

/// Declining trust prints the not-trusted message; declining with status 1 also leaves a blank
/// row below the cursor, as the comparator does.
fn declined(code: u8) -> Answer {
    Answer::End(Ending {
        code,
        message: view::declined().into(),
        spare_row: code == 1,
    })
}

fn quit(code: u8) -> Ending {
    Ending {
        code,
        message: Vec::new(),
        spare_row: false,
    }
}

/// Draws a dialog below the cursor and waits for its answer. Proceeding or erasing erases the
/// dialog and leaves the cursor where it started; ending leaves the dialog and puts the cursor on
/// the blank row below it.
fn ask(dialog: &Dialog) -> io::Result<Answer> {
    let width = usize::from(crossterm::terminal::size()?.0);
    let height = dialog.rows(width, 0, false).len() + 1;
    let viewport = Viewport::Inline(u16::try_from(height).unwrap_or(u16::MAX));
    let mut terminal = Terminal::with_options(backend(), TerminalOptions { viewport })?;
    let choices = dialog.choices();
    let mut focus = 0;
    let mut armed: Option<Instant> = None;
    let answer = loop {
        let rows = dialog.rows(width, focus, armed.is_some());
        terminal.draw(|frame| {
            let lines: Vec<Line> = rows.into_iter().map(Line::raw).collect();
            frame.render_widget(Paragraph::new(lines), frame.area());
        })?;
        match next_key(armed.map(|pressed| pressed + EXIT_WINDOW))? {
            None => armed = None,
            // Focus wraps from either end to the other.
            Some(Key::Up) => focus = (focus + choices - 1) % choices,
            Some(Key::Down) => focus = (focus + 1) % choices,
            Some(Key::Enter) => {
                if let Some(answer) = dialog.choose(focus) {
                    break answer;
                }
            }
            Some(Key::Esc) => break dialog.escape(),
            Some(Key::CtrlC) if armed.is_some() => break dialog.interrupt(),
            Some(Key::CtrlC) => armed = Some(Instant::now()),
        }
    };
    match answer {
        Answer::Proceed | Answer::Erase(_) => terminal.clear()?,
        Answer::End(_) => {
            let area = terminal.get_frame().area();
            terminal.set_cursor_position((0, area.bottom().saturating_sub(1)))?;
        }
    }
    Ok(answer)
}

/// The composer in the alternate screen, until Ctrl+C is pressed twice.
fn composer(console: &mut Console, workspace: &str) -> io::Result<Ending> {
    console.enter_alternate()?;
    let mut terminal = Terminal::new(backend())?;
    let mut armed: Option<Instant> = None;
    loop {
        terminal.draw(|frame| {
            let composer = Composer {
                workspace,
                armed: armed.is_some(),
            };
            frame.render_widget(composer, frame.area());
        })?;
        match next_key(armed.map(|pressed| pressed + EXIT_WINDOW))? {
            None => armed = None,
            Some(Key::CtrlC) if armed.is_some() => break,
            Some(Key::CtrlC) => armed = Some(Instant::now()),
            Some(_) => {}
        }
    }
    Ok(Ending {
        code: 0,
        message: Vec::new(),
        spare_row: false,
    })
}

fn backend() -> CrosstermBackend<Stdout> {
    CrosstermBackend::new(io::stdout())
}

/// Ryuzi's temporary directory, where the comparator keeps its own (ADR 0004, ADR 0015). It is
/// left in place, empty, as the comparator leaves `claude/`.
fn create_temporary_directory() {
    let _ = fs::create_dir_all(env::temp_dir().join("ryuzi"));
}
