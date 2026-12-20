//! The first-run screens a profile goes through before its first decision when it has not
//! completed onboarding: the theme picker, the dialog for each environment key not answered yet
//! and the security notes, each drawn on the main screen below the welcome rows in place of the
//! one before it (fixtures/terminal/first-run-120x40.json and first-run-80x24.json). The trust
//! dialog that follows erases them.

use std::io;
use std::time::Instant;

use crossterm::style::{force_color_output, Colored};
use ratatui::backend::Backend;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::{Terminal, TerminalOptions, Viewport};

use super::building::approved_with;
use super::composer::EXIT_WINDOW;
use super::dialogs::ask_with;
use super::keys::{Input, Key};
use super::shell::{backend, size};
use super::terminal::{Console, Event};
use super::theme::{read_customs, Decision, Picker, Theme};
use super::{quit, view, Boot, Ending, EnvironmentKey};
use crate::adapters::output::settings;
use crate::application::workspace::{Opening, Profile};

/// The welcome art shows on a screen at least `ART_COLUMNS` wide and `ART_ROWS` tall, as the
/// comparator's (chunk-2zyft11c.js: "c=58,y=c+1,_=30"): at 120x40, not at 80x24.
const ART_COLUMNS: usize = 59;
const ART_ROWS: usize = 30;

/// Ryuzi's mark, fifteen rows tall, in quarter blocks from `assets/brand/mark-dark.svg`, where the
/// comparator draws its own art (ADR 0003).
const ART: [&str; 15] = [
    "         █████▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄███▙▖",
    "         █████████████████████████████████████▙",
    "         ▐██████████████████████████████████████",
    "                                     ▗▟██████▛▀",
    "                                    ▄███████▀",
    "                    ▗             ▄███████▀",
    "                  ▄▟██▙▄        ▄███████▀",
    "                 ▀███████▄▖   ▄███████▀",
    "                   ▀▜██████▙▄███████▀",
    "                     ▝▜███████████▀",
    "                        ▀███████▙",
    "                          ▀███████▄",
    "                            ▜███████▖",
    "                             ▝▜█████▀",
    "                               ▀█▛▀",
];

/// The theme checked on a first launch whose settings name none (first-run-120x40.json, row 22).
const FIRST_THEME: &str = "auto";

/// The comparator's security documentation, which the security notes print as text, as the bypass
/// dialog does (ADR 0023 leaves the row to this screen).
const SECURITY_URL: &str = "https://code.claude.com/docs/en/security";

/// Goes through the first-run screens and records that onboarding was completed. `Some` ends the
/// shell: Ctrl+C twice on a screen exits with status 1.
pub(super) fn run<P: Profile>(
    console: &mut Console,
    opening: &mut Opening<P>,
    keys: &[EnvironmentKey],
) -> io::Result<Option<Ending>> {
    opening.start_onboarding()?;
    let (width, height) = size()?;
    let header = welcome(width, height);
    let current = settings::user_theme().unwrap_or_else(|| FIRST_THEME.into());
    let mut theme = Theme::from_environment(Some(current))
        .with_syntax_setting(settings::user_syntax_highlighting_disabled())
        .with_customs(read_customs());
    let mut picker = Picker::new(&theme, String::new());
    // Reserve the hint's blank line and text, bottom padding and the cursor row.
    let tallest = (header.len() + picker.first_run_rows(width, &theme).len() + 4).min(height);
    let viewport = Viewport::Inline(u16::try_from(tallest).unwrap_or(u16::MAX));
    let mut terminal = Terminal::with_options(backend(), TerminalOptions { viewport })?;

    let mut drawn = false;
    let chosen = loop {
        // Crossterm suppresses even explicit diff colours under NO_COLOR. Override it for
        // this frame alone, restoring the prior setting even if the write failed.
        let disabled = Colored::ansi_color_disabled_memoized();
        force_color_output(true);
        let result = draw(
            &mut terminal,
            &header,
            picker.first_run_rows(width, &theme),
            console.dialog_interrupt.is_some(),
        );
        force_color_output(!disabled);
        result?;
        if !drawn {
            console.first_frame()?;
            drawn = true;
        }
        let Some(key) = next_key(console)? else {
            continue;
        };
        if key == Key::CtrlC && second_press(console) {
            return ended(&mut terminal);
        }
        match picker.first_run_key(key) {
            Some(Decision::Choose(value)) => break value,
            Some(Decision::ToggleSyntax) => {
                if let Some(disabled) = theme.toggle_syntax() {
                    if let Err(error) = settings::set_user_syntax_highlighting_disabled(disabled) {
                        use crate::adapters::input::debug;
                        debug::log(
                            debug::Level::Error,
                            &format!(
                                "Could not save syntax highlighting to user settings: {error}"
                            ),
                        );
                    }
                }
            }
            _ => {}
        }
    };
    console.dialog_interrupt = None;
    // The first launch saves the theme it was shown, the default one too (first-run-120x40.json,
    // the third step's files).
    let warning = settings::set_user_theme(&chosen)
        .err()
        .map(|error| format!(" Couldn't save Theme: {error}"));
    let with_warning = |mut rows: Vec<String>| {
        if let Some(warning) = &warning {
            rows.extend([String::new(), warning.clone()]);
        }
        rows
    };

    for key in keys {
        let answered = approved_with(console, key, |console, dialog| {
            ask_with(console, &Boot::default(), dialog, |rows| {
                draw(&mut terminal, &header, with_warning(rows), false)
            })
        })?;
        console.dialog_interrupt = None;
        if let Err(ending) = answered {
            terminal.clear()?;
            return Ok(Some(ending));
        }
    }

    loop {
        draw(
            &mut terminal,
            &header,
            with_warning(security_notes()),
            console.dialog_interrupt.is_some(),
        )?;
        match next_key(console)? {
            Some(Key::Enter) => break,
            Some(Key::CtrlC) if second_press(console) => return ended(&mut terminal),
            _ => {}
        }
    }
    console.dialog_interrupt = None;
    // The trust dialog starts where the first-run screens started, with them erased.
    terminal.clear()?;
    opening.complete_onboarding(view::VERSION)?;
    Ok(None)
}

/// The rows above every first-run screen: the welcome line, the art where it fits, and a blank
/// row.
fn welcome(width: usize, height: usize) -> Vec<String> {
    let mut rows = vec![format!("Welcome to {} v{}", view::PRODUCT, view::VERSION)];
    if width >= ART_COLUMNS && height >= ART_ROWS {
        rows.extend(ART.iter().map(|row| (*row).to_owned()));
    }
    rows.push(String::new());
    rows
}

/// The security notes, as the comparator words them with Ryuzi's name (first-run-120x40.json,
/// the sixth step).
fn security_notes() -> Vec<String> {
    let name = view::PRODUCT;
    vec![
        " Security notes:".into(),
        String::new(),
        format!(" 1. {name} can make mistakes."),
        format!("    You're responsible for {name}'s actions and should always"),
        "    review them, especially when running code.".into(),
        String::new(),
        " 2. Due to prompt injection risks, only use it with code you trust".into(),
        format!("    Learn more: {SECURITY_URL}"),
        String::new(),
        " Press Enter to continue".into(),
    ]
}

/// Draws `rows` below `header`; the rows of the screen before them that they do not cover are
/// erased.
fn draw(
    terminal: &mut Terminal<impl Backend>,
    header: &[String],
    rows: Vec<impl Into<Line<'static>>>,
    armed: bool,
) -> io::Result<()> {
    terminal.draw(|frame| {
        let mut lines: Vec<_> = header.iter().cloned().map(Line::raw).collect();
        lines.extend(rows.into_iter().map(Into::into));
        if armed {
            // The padded hint scrolls the welcome line away at 120x40 (c-step-skip, launch 2).
            lines.extend([
                Line::default(),
                Line::raw(format!(" {}", view::CTRL_C_HINT)),
            ]);
            let overflow = (lines.len() + 2).saturating_sub(usize::from(frame.area().height));
            lines.drain(..overflow.min(lines.len()));
        }
        frame.render_widget(Paragraph::new(lines), frame.area());
    })?;
    Ok(())
}

/// The next key, keeping a first Ctrl+C armed only for the exit window.
fn next_key(console: &mut Console) -> io::Result<Option<Key>> {
    loop {
        let armed = console.dialog_interrupt;
        match console.next(armed.map(|pressed| pressed + EXIT_WINDOW))? {
            None => {
                console.dialog_interrupt =
                    armed.filter(|pressed| Instant::now() < *pressed + EXIT_WINDOW);
                return Ok(None);
            }
            Some(Event::Input(Input::Key(key))) => return Ok(Some(key)),
            Some(_) => {}
        }
    }
}

/// Whether this Ctrl+C is the second within the exit window; the first arms it.
fn second_press(console: &mut Console) -> bool {
    let at = console.last_read;
    console
        .dialog_interrupt
        .replace(at)
        .is_some_and(|pressed| at < pressed + EXIT_WINDOW)
}

/// Ctrl+C twice clears onboarding and restores the main screen.
fn ended(terminal: &mut Terminal<impl Backend>) -> io::Result<Option<Ending>> {
    terminal.clear()?;
    Ok(Some(quit(1)))
}
