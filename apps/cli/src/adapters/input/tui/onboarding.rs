//! The first-run screens a profile goes through before its first decision when it has not
//! completed onboarding: the theme picker, the dialog for each environment key not answered yet
//! and the security notes, each drawn on the main screen below the welcome rows in place of the
//! one before it (fixtures/terminal/first-run-120x40.json and first-run-80x24.json). The trust
//! dialog that follows erases them.

use std::io;
use std::time::{Instant, SystemTime};

use crossterm::style::{force_color_output, Colored};
use ratatui::backend::Backend;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::{Terminal, TerminalOptions, Viewport};

use super::building::approved_with;
use super::composer::EXIT_WINDOW;
use super::dialogs::{ask_with, expire_hint, hinted, second_press};
use super::joined::erase_inline;
use super::keybindings::{self, file::Profile as Bindings, Chords, Context, Resolved};
use super::keys::{Input, Key};
use super::powerup;
use super::shell::{backend, size};
use super::terminal::{Console, Event};
use super::theme::{read_customs, Decision, Picker, Theme};
use super::{glyphs, quit, view, wrap, Boot, Ending, EnvironmentKey};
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
    let mut terminal =
        Terminal::with_options(backend().inline(console), TerminalOptions { viewport })?;

    let screen = (header.as_slice(), width);
    let Some(chosen) = choose_theme(console, &mut terminal, screen, &mut theme, &mut picker)?
    else {
        return ended(&mut terminal);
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
            erase_inline(&mut terminal)?;
            return Ok(Some(ending));
        }
    }

    let notes = with_warning(security_notes());
    if !read_notes(console, &mut terminal, &header, &notes)? {
        return ended(&mut terminal);
    }
    console.dialog_interrupt = None;
    // The trust dialog starts where the first-run screens started, with them erased.
    erase_inline(&mut terminal)?;
    opening.complete_onboarding(view::VERSION)?;
    Ok(None)
}

/// The theme chosen in `picker`, drawn below the welcome rows of `screen` on its width, or none
/// when Ctrl+C was pressed twice.
pub(super) fn choose_theme(
    console: &mut Console,
    terminal: &mut Terminal<impl Backend<Error = io::Error>>,
    (header, width): (&[String], usize),
    theme: &mut Theme,
    picker: &mut Picker,
) -> io::Result<Option<String>> {
    let mut drawn = false;
    loop {
        if !drawn {
            console.begin_prompt()?;
        }
        // Crossterm suppresses even explicit diff colours under NO_COLOR. Override it for
        // this frame alone, restoring the prior setting even if the write failed.
        let disabled = Colored::ansi_color_disabled_memoized();
        force_color_output(true);
        let result = draw(
            terminal,
            header,
            picker.first_run_rows(width, theme),
            hinted(console).is_some(),
        );
        force_color_output(!disabled);
        result?;
        if !drawn {
            console.first_frame_shown()?;
            drawn = true;
        }
        let Some(key) = next_key(console)? else {
            continue;
        };
        if key == Key::CtrlC && second_press(console) {
            return Ok(None);
        }
        match picker.first_run_key(key) {
            Some(Decision::Choose(value)) => return Ok(Some(value)),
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
    }
}

/// Shows the security `notes` below `header` until an Enter typed once they were on the screen:
/// false when Ctrl+C was pressed twice.
pub(super) fn read_notes(
    console: &mut Console,
    terminal: &mut Terminal<impl Backend<Error = io::Error>>,
    header: &[String],
    notes: &[String],
) -> io::Result<bool> {
    let mut drawn = false;
    loop {
        if !drawn {
            console.begin_prompt()?;
        }
        draw(terminal, header, notes.to_vec(), hinted(console).is_some())?;
        if !drawn {
            console.first_frame_shown()?;
            drawn = true;
        }
        match next_key(console)? {
            Some(Key::Enter) => return Ok(true),
            Some(Key::CtrlC) if second_press(console) => return Ok(false),
            _ => {}
        }
    }
}

/// The step that offers the lessons after a repeated onboarding, below the welcome rows
/// (fixtures/terminal/powerup-120x40.json, c-step-tour and c-step-skip; chunk-dy3yh52n.js L).
/// Take the tour opens the power-ups list on the main screen until Esc closes it; Skip for now,
/// or Esc on the offer (the select's cancel, chunk-5evxgd5d.js Ts), goes on at once. `Some` ends
/// the shell: Ctrl+C twice exits with status 1. Both read the bindings profile, chords included
/// (list-bindings-120x40.json, offer-select).
pub(super) fn offer_step(console: &mut Console) -> io::Result<Option<Ending>> {
    let (width, height) = size()?;
    let header = welcome(width, height);
    let viewport = Viewport::Inline(u16::try_from(height).unwrap_or(u16::MAX));
    let mut terminal =
        Terminal::with_options(backend().inline(console), TerminalOptions { viewport })?;
    let mut keybindings = Bindings::in_profile();
    let mut chords = Chords::default();
    let screen = (header.as_slice(), width);
    let keys = (&mut keybindings, &mut chords);
    let Some(take) = take_tour(console, &mut terminal, screen, keys)? else {
        return ended(&mut terminal);
    };
    console.dialog_interrupt = None;
    if take {
        let mut panel = powerup::Panel::new(Instant::now(), Vec::new());
        loop {
            panel.bind(bindings(&mut keybindings));
            panel.advance(Instant::now());
            let mut rows = vec![String::new()];
            rows.extend(panel.rows(width));
            // On the main screen the list's upper rule is a dialog's rule (c-tour, row 1).
            rows[1] = "─".repeat(width);
            draw(&mut terminal, &[], rows, hinted(console).is_some())?;
            match next_key_by(console, panel.deadline())? {
                Some(Key::CtrlC) if second_press(console) => return ended(&mut terminal),
                Some(Key::CtrlC) | None => {}
                Some(key) => {
                    let table = bindings(&mut keybindings);
                    let kept = |binding: &keybindings::Binding| panel.keeps(binding);
                    let resolved = key.decoded().map_or(Resolved::Unbound, |decoded| {
                        let at = console.last_read;
                        chords.press_kept(table, panel.contexts(), decoded, at, &kept)
                    });
                    let closed = match resolved {
                        Resolved::Action { action, .. } => panel.act(action)?,
                        Resolved::Unbound => panel.key(key)?,
                        Resolved::Started | Resolved::Cancelled => false,
                    };
                    if closed {
                        break;
                    }
                }
            }
        }
        console.dialog_interrupt = None;
    }
    erase_inline(&mut terminal)?;
    Ok(None)
}

/// Whether the person takes the tour that the offer step shows, or none when Ctrl+C was pressed
/// twice.
pub(super) fn take_tour(
    console: &mut Console,
    terminal: &mut Terminal<impl Backend<Error = io::Error>>,
    (header, width): (&[String], usize),
    (keybindings, chords): (&mut Option<Bindings>, &mut Chords),
) -> io::Result<Option<bool>> {
    let mut focus = 0;
    let mut drawn = false;
    loop {
        let armed = hinted(console).is_some();
        if !drawn {
            console.begin_prompt()?;
        }
        draw(terminal, header, step_rows(width, focus), armed)?;
        if !drawn {
            console.first_frame_shown()?;
            drawn = true;
        }
        let Some(key) = next_key(console)? else {
            continue;
        };
        // Select accepts a numbered choice directly (chunk-mj5w9p1s.js ii). With just
        // two choices either direction toggles focus and a page reaches the end.
        let table = bindings(keybindings);
        let action = match key.decoded().map_or(Resolved::Unbound, |decoded| {
            chords.press(table, &[Context::Select], decoded, console.last_read)
        }) {
            Resolved::Started | Resolved::Cancelled => continue,
            Resolved::Action { action, .. } => Some(action),
            Resolved::Unbound => None,
        };
        match (key.folded_digit(), action) {
            (Key::Char('1'), _) => return Ok(Some(true)),
            (Key::Char('2'), _) | (_, Some("select:cancel")) => return Ok(Some(false)),
            (_, Some("select:accept")) => return Ok(Some(focus == 0)),
            (_, Some("select:previous" | "select:next")) => focus = 1 - focus,
            (_, Some("select:first" | "select:pageUp")) => focus = 0,
            (_, Some("select:last" | "select:pageDown")) => focus = 1,
            (Key::CtrlC, _) if second_press(console) => return Ok(None),
            _ => {}
        }
    }
}

/// The profile's bindings, after any change to its file, or the defaults without a profile.
fn bindings(file: &mut Option<Bindings>) -> &[keybindings::Binding] {
    match file {
        Some(file) => {
            file.refresh(SystemTime::now());
            file.bindings()
        }
        None => keybindings::table(),
    }
}

/// The offer's rows: the heading with the number of lessons the list shows (D18), the body in at
/// most 70 cells, and the two choices, one cell in with a blank row between the parts
/// (chunk-dy3yh52n.js L; c-notes-enter). The empty progress bar after the count is blank there
/// under NO_COLOR and is not drawn.
fn step_rows(width: usize, focus: usize) -> Vec<String> {
    let heading = format!(" {} 0/{}", powerup::HEADING, powerup::lesson_count());
    let mut rows = vec![heading, String::new()];
    let body = wrap::words(powerup::BODY, width.saturating_sub(1).clamp(1, 70));
    rows.extend(body.into_iter().map(|row| format!(" {row}")));
    rows.push(String::new());
    for (index, choice) in ["Take the tour", "Skip for now"].into_iter().enumerate() {
        let pointer = if index == focus {
            glyphs::glyphs().pointer
        } else {
            " "
        };
        rows.push(format!(" {pointer} {}. {choice}", index + 1));
    }
    rows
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
    terminal: &mut Terminal<impl Backend<Error = io::Error>>,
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

/// The next key, or none once the hint of a first Ctrl+C is over.
pub(super) fn next_key(console: &mut Console) -> io::Result<Option<Key>> {
    next_key_by(console, None)
}

/// As [`next_key`], and none at `tick` either, when a lesson's demo moves on.
fn next_key_by(console: &mut Console, tick: Option<Instant>) -> io::Result<Option<Key>> {
    loop {
        let until = hinted(console).map(|pressed| pressed + EXIT_WINDOW);
        match console.next(until.into_iter().chain(tick).min())? {
            None => {
                expire_hint(console);
                return Ok(None);
            }
            Some(Event::Input(Input::Key(key))) => return Ok(Some(key)),
            Some(_) => {}
        }
    }
}

/// Ctrl+C twice clears onboarding and restores the main screen.
fn ended(terminal: &mut Terminal<impl Backend<Error = io::Error>>) -> io::Result<Option<Ending>> {
    erase_inline(terminal)?;
    Ok(Some(quit(1)))
}
