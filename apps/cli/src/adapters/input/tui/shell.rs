//! The Shell implementation: the composer, the conversation and the screen they are drawn on, and
//! how the shell acts on the composer's effects until it ends.

use std::io::{self, Stdout};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::Terminal;

use super::background_exit::Asked;
use super::boot::{count_offer, Boot};
use super::building::{shown_folder, Housekeeping};
use super::cancellation::{Action, Cancellation, Dismiss};
use super::composer::{self, Composer, Effect, Resume};
use super::conversation::{self, Conversation, HandedOff, PromptFrame};
use super::dialogs::{ask_with, history_fits, Answer, Dialog};
use super::grouped;
use super::joined::{draw_frame, erase, Joined};
use super::keybindings::{file::Profile, Context, Resolved};
use super::keys::{Input, Key, Mouse, MouseAction, Name};
use super::menu::Menu;
use super::option_clicks::Clicked;
use super::printable;
use super::question::Route;
use super::result_clicks::{Hover, Target};
use super::selection::{self, Cell, Selection};
use super::skills::{Invocation, Refusal as CommandRefusal, Skills, Update};
use super::spelling::Spelling;
use super::status_line::{self, StatusLine};
use super::subagent_line::SubagentLine;
use super::terminal::{self, Console, Event};
use super::theme;
use super::view::{self, DraftView, Entries, Entry, Frame};
use super::wheel::{self, Wheel};
use super::worktree_exit::{self, Parting};
use super::{
    diff_panel, draft, editor, export, fullscreen_offer, help, hooks_panel, plugin_panel, quit,
    reader, resume, skill_panel, terminal_setup, wrap, yes_no, Ending,
};
use crate::adapters::input::cli;
use crate::adapters::input::debug::command as debug_command;
use crate::adapters::input::session::{self as sessions, Opened};
use crate::adapters::output::frame_timing::{self, Phases};
use crate::adapters::output::{
    clipboard, commands, daemon, files, history, process, profile, safe_mode, settings,
};
use crate::application::assembly::Grants;
use crate::application::hooks::Hook;
use crate::application::tools::bash::AfterMove;
use crate::domain::batch;
use crate::domain::command::Catalog;
use crate::domain::looping;
use crate::domain::permission::{self, Mode, Source};
use crate::domain::renderer::{self, Renderer};
use crate::domain::session::Entrypoint;
use crate::domain::statusline;
use crate::domain::worktree::{self, leaving::Leaving};

/// How long 'Pending wakeup cancelled' stands: it still showed 7.2 s after the key and was gone
/// 8 s after it (fixtures/background/loop-120x40.json, tty-esc).
const WAKE_UP_CANCELLED: Duration = Duration::from_secs(8);

/// The rows a shell that ends with a kept Session prints below what it left on screen: how to
/// resume it, with Ryuzi's command (fixtures/terminal/exit-paths.json,
/// sessions/interactive-forks-and-ids-120x40.json). The cursor ends on the row after them. The
/// command repeats the launch's options `flags` ([`cli::resume_flags`]); options with a `/` or a
/// `.` only when the whole command fits the screen's `columns` (chunk-w5hzhzjk.js, static
/// reading; evidence 4f6d4244-58bb-4f89-8879-73d36f3bbe7c, batch r: `--plugin-dir ./pd` repeated,
/// a path that makes the command wider than 120 columns not, and options without either
/// repeated in a command of 123 columns). It names the Session's `worktree`
/// (fixtures/background/worktree-resume-120x40.json), with the short options or not at all when
/// the command is wider than the screen (chunk-w5hzhzjk.js, static reading).
pub(super) fn resume_hint(
    session: &str,
    flags: &str,
    worktree: Option<&str>,
    columns: usize,
) -> Vec<String> {
    let repeating = format!("{} {flags}", view::COMMAND);
    let fits = repeating.len() + " --resume ".len() + session.len() <= columns;
    let command = match !flags.is_empty() && (!flags.contains(['/', '.']) || fits) {
        true => repeating,
        false => view::COMMAND.to_owned(),
    };
    let named = worktree.and_then(|name| {
        [("--worktree", "--resume"), ("-w", "-r")]
            .map(|(tree, resume)| format!("{command} {tree} \"{name}\" {resume} {session}"))
            .into_iter()
            .find(|command| command.len() <= columns)
    });
    vec![
        "Resume this session with:".to_owned(),
        named.unwrap_or_else(|| format!("{command} --resume {session}")),
    ]
}

pub(super) const WAIT_FOR_OPERATION: &str = "Wait for the current operation to finish.";

/// The composer, the conversation and what they need to act on their effects.
pub(super) struct Shell<'a> {
    /// Only the first composer frame of the launch posts the startup notice.
    pub(super) first_composer: bool,
    /// Cell counts from the classic announcement through the composer, until the first Turn.
    pub(super) announcement_layout: Option<(usize, Vec<usize>)>,
    /// The width of the classic frame that holds printed rows, the index of their first entry,
    /// and the cells of the frame's rows.
    pub(super) held_layout: Option<(usize, usize, Vec<usize>)>,
    /// How many rows the detailed transcript had when the classic renderer opened it.
    pub(super) detailed_rows: usize,
    pub(super) session_data: Option<PathBuf>,
    pub(super) plugin_failures: Arc<[crate::domain::plugin::Failure]>,
    pub(super) plugin_hooks: Vec<settings::hooks::Hook>,
    pub(super) workspace: PathBuf,
    /// Whether the person trusts it: the shell opens after that question.
    pub(super) trusted: bool,
    /// The worktree `-w` took the launch to, as long as it is the Workspace.
    pub(super) launched_into: Option<worktree::Session>,
    pub(super) shown: String,
    pub(super) session: String,
    pub(super) permissions: permission::Launch,
    /// The --add-dir folders in approval order, separate from saved settings.
    pub(super) approved: Vec<PathBuf>,
    /// The launch's options that the exit's resume command repeats.
    pub(super) resume_flags: String,
    pub(super) composer: Composer,
    pub(super) skills: Option<Skills>,
    pub(super) conversation: Conversation,
    pub(super) export: Option<export::Dialog>,
    pub(super) cancellation: Cancellation,
    /// Run at the first submitted prompt, then gone.
    pub(super) housekeeping: Option<Housekeeping>,
    pub(super) queue: Queue,
    /// The notices and command results shown above the composer.
    pub(super) transcript: Entries,
    /// The information notice under the header: the folders the launch started without.
    pub(super) info: Option<String>,
    /// How many rows the fullscreen transcript is scrolled up from its bottom.
    pub(super) scroll: usize,
    pub(super) anchor: Option<view::ScrollAnchor>,
    pub(super) panel_scroll: usize,
    /// The screen's size for the rest of the keys of one read. Asking takes round trips to the
    /// console host, and on a busy machine each waits its turn: a line written at once took
    /// seconds to show when every key asked.
    pub(super) read_size: Option<(usize, usize)>,
    pub(super) list_start: Option<usize>,
    /// The pointer over the options of an open prompt or dialog.
    pub(super) pointer: super::option_hover::Pointer,
    pub(super) boot: &'a mut Boot,
    /// The terminal title and progress state, written once the composer runs.
    pub(super) status: Option<terminal::Status>,
    pub(super) status_line: Option<StatusLine>,
    /// Where the status line comes from, while the shell runs.
    pub(super) status_files: Option<status_line::Files>,
    /// The screen-reader mode's state, when it is on.
    pub(super) reader: Option<Reader>,
    /// Where the decorated renderer shows the caret.
    pub(super) caret: reader::Caret,
    pub(super) subagent_line: Option<SubagentLine>,
    /// The images pasted this launch, removed when it ends.
    pub(super) images: clipboard::StoredImages,
    /// Spell checking of the draft, off until the composer runs.
    pub(super) spelling: Spelling,
    /// A background Session's registration, which follows whether the Session is busy.
    pub(super) registration: Option<daemon::Registration>,
    /// The transcript text selected with the mouse.
    pub(super) selection: Selection,
    pub(super) links: super::reply_links::Links,
    /// The grouped rows a click opened.
    pub(super) expanded: super::result_clicks::Expanded,
    /// The message under the header of the last frame drawn, which a mouse report's rows are
    /// read against.
    pub(super) drawn_message: Option<&'static str>,
    /// The screen cell, as row and column, of a press on the draft's text while the button is
    /// held there: a release on it is a click.
    pub(super) draft_press: Option<(usize, usize)>,
    /// The screen cell, as row and column, of a press of the right button not yet released.
    pub(super) right_press: Option<(usize, usize)>,
    /// Reads the text a right click pastes; a test puts its own clipboard here.
    pub(super) clipboard_text: fn() -> Option<String>,
    /// Asks git what the Session's worktree holds as the person leaves; a test says so itself.
    pub(super) see_worktree: fn(&worktree::Session) -> worktree::leaving::Seen,
    /// The warnings of the workflow folders above the Workspace that were not read and of the
    /// workflows whose names no command can have, under the composer for this launch
    /// ([`super::workflow_warning`]).
    pub(super) workflow_warnings: Vec<String>,
    /// The open panel of /diff, above the composer.
    pub(super) diff: Option<diff_panel::Panel>,
    /// What /diff shows in the fullscreen renderer, beside the transcript.
    pub(super) side: diff_panel::side::Side,
}

/// What the screen-reader mode keeps between frames: the digits typed into a numbered prompt,
/// the permission mode and plan dialog of the last frame, whose change it announces, a key that
/// ends the startup quiet, and when it can draw again.
pub(super) struct Reader {
    settings: reader::Settings,
    digits: String,
    /// The answer line of an open question of two answers, since its first frame.
    yes_no: Option<yes_no::Prompt>,
    mode: Option<Mode>,
    plan_open: bool,
    keyed: bool,
    deadline: Option<Instant>,
}

impl Reader {
    pub(super) fn new(settings: reader::Settings) -> Reader {
        Reader {
            settings,
            digits: String::new(),
            yes_no: None,
            mode: None,
            plan_open: false,
            keyed: false,
            deadline: None,
        }
    }
}

pub(super) type Queue = std::collections::VecDeque<Effect>;

enum Bound {
    Input(Input),
    Command(String),
    /// The running Turn stops as Esc stops it, wherever the footer's pointer is.
    Stop,
}

/// What running a key's action did.
enum Ran {
    /// Its effect ran; the key goes no further.
    Done,
    /// The handler of this key is the action's effect.
    Key(Key),
    /// The running Turn stops ([`Bound::Stop`]).
    Stop,
    /// The handlers get this input in the key's place.
    Input(Input),
    /// The action has no effect here.
    Nothing,
    /// Its effect is the shell's; the key goes no further.
    Effect(Effect),
}

/// A queued command separates batches. Never send through it.
pub(super) fn waiting_prompts(queue: &Queue) -> Vec<draft::Draft> {
    queue.iter().map_while(queued_prompt).collect()
}

/// The prompt that `effect` sends, if it is one.
pub(super) fn queued_prompt(effect: &Effect) -> Option<draft::Draft> {
    match effect {
        Effect::Submit(line) => Some(line.clone()),
        _ => None,
    }
}

/// Where the composer is drawn.
pub(super) enum Screen<B: Backend<Error = io::Error>> {
    Fullscreen(Box<Terminal<B>>),
    /// Inline on the main screen; the number of rows the frame took when last drawn, with the
    /// cursor on the row below it.
    Classic(usize),
    /// The screen-reader mode's flat lines on the main screen.
    Reader(Box<reader::Writer>),
}

/// A drawn screen: what the composer showed and the message under the header.
pub(super) struct Drawing<B: Backend<Error = io::Error> = Joined<CrosstermBackend<Stdout>>> {
    pub(super) screen: Screen<B>,
    pub(super) message: Option<&'static str>,
    pub(super) shown: Option<Shown>,
}

impl<B: Backend<Error = io::Error>> Drawing<B> {
    fn invalidate(&mut self) -> io::Result<()> {
        self.shown = None;
        // A shrink and restore can erase cells ratatui considers unchanged.
        if let Screen::Fullscreen(terminal) = &mut self.screen {
            erase(terminal)?;
        }
        Ok(())
    }

    fn size(&self) -> io::Result<(usize, usize)> {
        match &self.screen {
            Screen::Fullscreen(terminal) => {
                let size = terminal.size()?;
                Ok((usize::from(size.width), usize::from(size.height)))
            }
            Screen::Classic(_) | Screen::Reader(_) => size(),
        }
    }
}

/// What a frame showed, to leave the screen alone when nothing changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Shown {
    size: (usize, usize),
    transcript: usize,
    /// The completion row that counts what runs, which changes with it.
    counted: Option<String>,
    /// How often the viewed sub-agent's conversation was laid out again.
    agent_view: u64,
    draft: DraftView,
    menu: Option<Menu>,
    notice: Option<String>,
    footer: Option<String>,
    status_rows: Vec<ratatui::text::Line<'static>>,
    shortcuts: bool,
    model: Option<String>,
    startup: Option<String>,
    spinner: Option<String>,
    tip: Option<String>,
    waiting: bool,
    pub(super) panel: Option<Vec<String>>,
    panel_cursor: Option<(usize, usize)>,
    panel_inverse: Option<(usize, usize, usize)>,
    mark: Option<super::option_hover::Mark>,
    detailed: bool,
    show_all: bool,
    scroll: usize,
    scroll_test: Option<bool>,
    group: Option<view::Laid>,
    live: Option<view::Live>,
    /// The whole seconds a command typed in shell mode has run, whose row changes with them.
    shell: Option<u64>,
    colours: theme::Colours,
    bar: Option<String>,
    plain_code: bool,
    panel_styles: Vec<theme::Span>,
    selection: Option<selection::Placement>,
    opened: Vec<usize>,
    hover: Hover,
    diff: Option<diff_panel::Boxed>,
    side: usize,
    beside: Option<diff_panel::beside::Drawn>,
}

impl Shell<'_> {
    fn toggle_focus(&mut self, line: String) {
        let prefs = &mut self.conversation.preferences;
        let classic = self.composer.classic;
        let configured = prefs.mode == settings::transcript::ViewMode::Focus;
        let advice = "Focus view needs the fullscreen renderer. Run /tui fullscreen to switch (this restarts and resumes your session), or set RYUZI_NO_FLICKER=1 and restart.";
        let result = if classic && configured {
            vec![format!(
                r#"Focus view is set by "viewMode": "focus" in settings.json — remove it there and restart Ryuzi to turn it off. {advice}"#
            )]
        } else if classic && !prefs.focus {
            vec![advice.into()]
        } else {
            prefs.focus = !prefs.focus;
            if let Some(path) = profile::state_file() {
                let _ = profile::update_object(&path, |state| {
                    if prefs.focus {
                        state.insert("briefTranscript".into(), true.into());
                    } else {
                        state.remove("briefTranscript");
                    }
                });
            }
            if classic {
                vec![format!("Focus view disabled. {advice}")]
            } else if prefs.focus {
                vec!["Focus view enabled".into()]
            } else {
                vec!["Focus view disabled".into()]
            }
        };
        self.transcript.push(Entry::Submitted { line, result });
    }

    pub(super) fn can_resume(&self) -> bool {
        self.queue.is_empty() && !self.checking_skills() && self.conversation.can_resume()
    }

    fn refuse_busy(&mut self, line: String) {
        self.transcript.push(Entry::Submitted {
            line,
            result: vec![WAIT_FOR_OPERATION.into()],
        });
    }

    #[cfg(test)]
    pub(super) fn input(
        &mut self,
        input: Input,
        now: Instant,
        width: usize,
        height: usize,
    ) -> Vec<Effect> {
        self.read_input(None, input, now, width, height)
    }

    /// Acts on `input` at `now` on a screen `width` columns wide and `height` rows high, and
    /// returns the effects that read or write outside the shell. A panel and the detailed
    /// transcript take keys before the composer, and a paste does not reach the draft they hide:
    /// the key panel takes it. PageUp, PageDown and Ctrl+End move the transcript.
    pub(super) fn read_input(
        &mut self,
        before_prompt: Option<u64>,
        input: Input,
        now: Instant,
        width: usize,
        height: usize,
    ) -> Vec<Effect> {
        let dialog = self.dismissal();
        let testing = self.conversation.scroll_test().is_some();
        let detailed = self.conversation.detailed();
        let viewed = self.conversation.viewed_agent().map(str::to_owned);
        // The person typed a key when it was read, however late the shell comes to it.
        let read = self.composer.key_read.unwrap_or(now) + self.conversation.read_late;
        let effects = self.dispatch(before_prompt, input, now, width, height);
        self.follow_draft(read);
        self.follow_agent_view(viewed.as_deref());
        if dialog != self.dismissal() {
            self.cancellation = Cancellation::default();
        }
        self.conversation.forget_dialog();
        self.conversation.count_running(&mut self.transcript);
        self.follow_options(self.panel_width(width), height);
        // What was typed for a question that this input closed answers no other one.
        if self.conversation.yes_no().is_none() {
            if let Some(state) = &mut self.reader {
                state.yes_no = None;
            }
        }
        // The detailed transcript and back closes what clicks opened
        // (fixtures/terminal/result-clicks-120x40.json, ctrlo).
        if detailed != self.conversation.detailed() {
            self.expanded.clear();
        }
        // Closing /scroll-speed brings the transcript back to its bottom, under the dialog's row
        // (fixtures/terminal/wheel-scroll-120x40.json, ruler close).
        if testing && self.conversation.scroll_test().is_none() {
            self.scroll = 0;
            self.anchor = None;
        }
        effects
    }

    /// Notes at `now` whether the draft changed, by a key or by what came back into it.
    fn follow_draft(&mut self, now: Instant) {
        let draft = self.composer.draft().chars();
        self.conversation.typing.follow(draft, now);
    }

    /// Lays the viewed sub-agent's conversation out again if it changed, and, when another view
    /// than `before` is open or none, starts at its bottom with nothing a click opened. Whether
    /// the screen changes.
    fn follow_agent_view(&mut self, before: Option<&str>) -> bool {
        if before != self.conversation.viewed_agent() {
            self.expanded.clear();
            self.scroll = 0;
            self.anchor = None;
        }
        self.conversation.refresh_agent_view()
    }

    #[expect(
        clippy::cognitive_complexity,
        reason = "Offers one input to all that may take it, in order of priority, from Vim and the bindings down to the composer."
    )]
    fn dispatch(
        &mut self,
        before_prompt: Option<u64>,
        input: Input,
        now: Instant,
        width: usize,
        height: usize,
    ) -> Vec<Effect> {
        let read = self.composer.key_read.take().unwrap_or(now);
        let pointing = matches!(
            input,
            Input::Key(Key::Mouse(_) | Key::WheelUp | Key::WheelDown)
        );
        if !pointing {
            let by = read + self.conversation.read_late;
            self.conversation.last_key = Some(by);
            if self.conversation.release_unsettled(read) {
                self.conversation.input_went_past(&input, by);
                return Vec::new();
            }
        }
        // With Vim on, INSERT and both visual modes take a pressed Esc before a running Turn
        // and its other stop paths; Ctrl+C, which stops a Turn as Esc does, is not theirs
        // (chunk-7efwbsvy.js `NCe` and `pvo`; fixtures/terminal/vim-turn-keys-120x40.json).
        let vim_escape = input == Input::Key(Key::Esc) && self.composer.vim_editing();
        let interrupts = matches!(input, Input::Key(Key::CtrlC | Key::CtrlD));
        let bound = self.bind(input, before_prompt, read, now, width, height);
        let stops = matches!(bound, Ok(Bound::Stop));
        let mut input = match bound {
            Ok(Bound::Input(input)) => input,
            Ok(Bound::Stop) => Input::Key(Key::Esc),
            Ok(Bound::Command(name)) => {
                self.composer.has_session_store = self.session_data.is_some();
                let effects = self.composer.bound_command(&name);
                return self.composer_effects(effects, false, false, now);
            }
            Err(effects) => return effects,
        };
        // Whether the input names the option it chooses, wherever the focus is.
        let mut named = false;
        if let Input::Key(Key::Mouse(mouse)) = input {
            // A right click enters the clipboard's text as a paste does.
            let after_prompt = before_prompt.is_none().then_some(read);
            match self.mouse(mouse, read, after_prompt, now, width, height) {
                Some(entered) => {
                    self.composer.cancel_chord();
                    named = true;
                    input = entered;
                }
                None => return Vec::new(),
            }
        }
        if self.composer.searching() && self.export.is_none() && !self.conversation.modal() {
            self.composer.search_input(input, now);
            return Vec::new();
        }
        let panel = self.export.is_some() || self.conversation.panel_open();
        if input == Input::Key(Key::CtrlC)
            && (self.conversation.powerup_open() || self.conversation.moves_out())
        {
            return Vec::new();
        }
        if input == Input::Key(Key::CtrlC)
            && self.dismissal().is_none()
            && self.export.is_none()
            && !self.conversation.local_interrupt()
        {
            if self.conversation.prompt_owns_interrupt(before_prompt) {
                return Vec::new();
            }
            // A draft is cleared before the background agents are stopped
            // (fixtures/background/draft-interrupt-120x40.json, agent-*-late).
            let clears = !panel && !self.composer.draft().is_empty();
            // A press at the idle prompt that cancels the pending wake-up keeps the draft and does
            // not count toward the exit (fixtures/background/loop-lifetime-120x40.json, ctrl-c and
            // ctrl-c-draft). Without a draft the same press stops the background agents
            // (draft-interrupt-120x40.json, wakeagent-one-late and wakeagent-none-late).
            if !panel && !self.conversation.busy() && self.cancel_wake_up(now) {
                if !clears {
                    self.conversation.stop_agents(&mut self.transcript);
                }
                return Vec::new();
            }
            // A press that stops the background agents says how to exit
            // (fixtures/background/second-interrupt-120x40.json).
            let modal = panel || (!clears && self.conversation.agents_running());
            if self.composer.interrupt(read, modal) {
                // The press before it cleared a draft and left them at work, and no text was
                // typed since (draft-interrupt-120x40.json, agent-one-pair and agent-one-retype).
                if !panel && !clears {
                    self.conversation.stop_agents(&mut self.transcript);
                }
                if self.ask_exit(None) {
                    return Vec::new();
                }
                return vec![Effect::Exit];
            } else if self.conversation.exit_on_interrupt() {
                return Vec::new();
            } else if panel {
                input = Input::Key(Key::Esc);
            } else if !clears && self.conversation.stop_agents(&mut self.transcript) {
                return Vec::new();
            }
        }
        self.conversation.summary_notice = None;
        self.sync_effort_levels();
        if self.export.is_some() {
            // The dialog covers an open prompt, which takes keys again from its next frame on.
            self.conversation.renderer_changed();
        }
        if !input.cancels() {
            // A key for the /rewind panel was routed as the console gave it.
            let routed = self.conversation.rewind_open()
                || self.conversation.route_input(&input, before_prompt, read);
            if !routed || (before_prompt.is_some() && input == Input::Key(Key::CtrlB)) {
                return Vec::new();
            }
        }
        if let Some(state) = self.reader.as_mut() {
            // A key ends the startup quiet.
            state.keyed = true;
            // A question of two answers takes them on its answer line; an interrupt closes it as
            // it closes the decorated dialog (screen-reader-yes-no-120x40.json).
            if self.conversation.yes_no().is_none() {
                state.yes_no = None;
            } else if !interrupts && yes_no::takes(&input) {
                // Nothing read before the question was on the screen answers it.
                let Some(prompt) = (state.yes_no.as_mut()).filter(|p| !p.unseen_at(read)) else {
                    return Vec::new();
                };
                let late = self.conversation.read_late;
                let answer = match input {
                    Input::Key(key) => {
                        let more = self.composer.typing();
                        prompt.key(key, yes_no::Press { read, late, more })
                    }
                    _ => {
                        prompt.paste(read, late);
                        None
                    }
                };
                input = Input::Key(match answer {
                    Some(true) => {
                        self.conversation.focus_on_yes();
                        named = true;
                        Key::Enter
                    }
                    Some(false) => Key::Esc,
                    None => return Vec::new(),
                });
                state.yes_no = None;
            }
            // A numbered prompt takes digits on its answer line and answers with them on Enter;
            // Enter alone does nothing (fixtures/terminal/screen-reader-120x40.json, ask and
            // answer-1).
            if let (Some(_), Input::Key(key)) = (self.conversation.numbered_panel(), &input) {
                // A text field that has the focus takes its digit, Backspace and Enter first;
                // Enter on an empty one sends nothing (chunk-yvcsrpsf.js, `L$e`).
                let field = self.conversation.focused_field().map(str::is_empty);
                match key.folded_digit() {
                    Key::Enter if field == Some(true) => return Vec::new(),
                    Key::Char(_) | Key::Backspace | Key::Enter if field.is_some() => {
                        state.digits.clear();
                    }
                    Key::Char(digit) if digit.is_ascii_digit() => {
                        state.digits.push(digit);
                        return Vec::new();
                    }
                    Key::Backspace => {
                        state.digits.pop();
                        return Vec::new();
                    }
                    Key::Enter => {
                        let digits = std::mem::take(&mut state.digits);
                        match digits
                            .parse::<u32>()
                            .ok()
                            .and_then(|n| char::from_digit(n, 10))
                        {
                            Some(digit) if digit != '0' => input = Input::Key(Key::Char(digit)),
                            _ => return Vec::new(),
                        }
                    }
                    Key::Esc => state.digits.clear(),
                    _ => {}
                }
            }
        }
        if !named && self.conversation.holds_back(&input, read) {
            return Vec::new();
        }
        match &input {
            // What stops a Turn is not a key of what else is open.
            Input::Key(key) if !stops && self.diff_key(key, width, height) => return Vec::new(),
            Input::Paste(_) => self.leave_side(),
            _ => {}
        }
        if input.paging() {
            let Input::Key(key) = input else {
                unreachable!()
            };
            if self.composer.classic {
                if matches!(key, Key::WheelUp | Key::WheelDown) {
                    return Vec::new();
                }
            } else if self.page(key, read, width, height) {
                return Vec::new();
            }
        } else {
            self.panel_scroll = 0;
            self.list_start = None;
        }
        if let Some(mut dialog) = self.export.take() {
            match dialog.input(input, &self.folder()) {
                None => self.export = Some(dialog),
                Some(export::Choice::Result(result)) => self.export_result(dialog.line, result),
                Some(export::Choice::Clipboard) => {
                    self.export_clipboard(dialog.line, process::copy_to_clipboard);
                }
                Some(export::Choice::Save { path, overwrite }) => {
                    let result = self.export_to(&path, overwrite);
                    if !overwrite
                        && matches!(&result, Err(e) if e.kind() == io::ErrorKind::AlreadyExists)
                    {
                        dialog.overwrite(path);
                        self.export = Some(dialog);
                    } else {
                        self.finish_export(dialog.line, &path, result);
                    }
                }
            }
            return Vec::new();
        }
        if let Some(skills) = &self.skills {
            skills.input(now);
        }
        let shortcut_room = view::has_footer_row(1, height);
        if !self.conversation.modal() && self.composer.shortcut_input(&input, shortcut_room) {
            return Vec::new();
        }
        let empty = self.composer.draft().is_empty();
        if !stops && self.conversation.background_input(&input, empty, now) {
            return Vec::new();
        }
        if input == Input::Key(Key::CtrlG) && self.conversation.reviewed_script().is_some() {
            return vec![Effect::EditScript];
        }
        if input == Input::Key(Key::CtrlG) {
            if let Some(dialog) = self.conversation.plan_dialog() {
                return match dialog.editor_path() {
                    Some(_) => vec![Effect::EditPlan],
                    None => Vec::new(),
                };
            }
        }
        let across = self.panel_width(width);
        match input {
            Input::Key(Key::CtrlG) if self.conversation.on_other() => {
                return vec![Effect::EditDraft]
            }
            // It leaves the mode or ends a waiting visual command; only NORMAL's Esc stops it.
            Input::Key(Key::Esc) if vim_escape && !self.conversation.modal() => {}
            Input::Key(key)
                if self.conversation.key(
                    key,
                    read,
                    (across, height),
                    &mut self.transcript,
                    &mut self.queue,
                    &mut self.composer,
                ) =>
            {
                self.conversation
                    .finish_model_pick(&mut self.transcript, &mut self.composer);
                if self.conversation.exit_confirmed() {
                    return vec![Effect::Exit];
                }
                if self.conversation.move_chosen() {
                    let waiting = self.waiting_in_a_pause();
                    self.conversation
                        .move_out(&waiting, &self.session, &self.workspace);
                    return Vec::new();
                }
                match self.conversation.offer_answer.take() {
                    Some(fullscreen_offer::Answer::Try) => return vec![Effect::TryFullscreen],
                    // Esc and `Not now` count the offer as seen for good.
                    Some(fullscreen_offer::Answer::NotNow) => {
                        count_offer(|seen| seen.max(renderer::OFFER_SEEN_LIMIT));
                    }
                    None => {}
                }
                if let Some(id) = self.conversation.resume.take() {
                    if self.checking_skills()
                        || !self.conversation.can_resume()
                        || self.queue.iter().any(|e| !matches!(e, Effect::Submit(_)))
                    {
                        self.refuse_busy("/rewind".into());
                        return Vec::new();
                    }
                    return vec![Effect::Resume(Resume::Previous(id))];
                }
                if let Some(prompt) = self.conversation.restored_prompt.take() {
                    self.composer.restore_prompt(&prompt);
                    self.scroll = 0;
                    return vec![Effect::Redraw];
                }
                if std::mem::take(&mut self.conversation.workflow_saved) {
                    if let Some(skills) = &self.skills {
                        skills.refresh();
                    }
                }
                if let Some(invocation) = self.conversation.take_approved_command() {
                    if let Some(skills) = &mut self.skills {
                        skills.check(invocation, true);
                    }
                }
                return Vec::new();
            }
            // Left before any text leaves the Session for the agent view; in a draft it moves the
            // cursor (fixtures/background/agent-view-actions-120x40.json, `empty` and `idle`).
            Input::Key(Key::Left)
                if self.composer.draft().is_empty() && self.conversation.opens_agents() =>
            {
                self.leave_for_agents(read);
                return Vec::new();
            }
            Input::Key(key @ (Key::PageUp | Key::PageDown | Key::CtrlEnd)) => {
                self.page(key, now, width, height);
                return Vec::new();
            }
            Input::Key(Key::BackTab) => {
                self.conversation.cycle_mode();
                self.conversation
                    .typing
                    .hold(read + self.conversation.read_late);
                return Vec::new();
            }
            Input::Paste(text) if self.conversation.modal() => {
                self.conversation.paste(&text);
                return Vec::new();
            }
            // Up and Ctrl+P take the queued prompts back on the draft's first row, before the
            // history (chunk-vd2jpngb.js `Dr`; fixtures/terminal/suggestion-queue-keys-120x40.json).
            // A draft Ctrl+C cleared comes back before them (chunk-7efwbsvy.js `q0`).
            Input::Key(Key::Up | Key::CtrlP)
                if self.has_prompts()
                    && !self.composer.brings_cleared_back()
                    && self.composer.up_reaches_history(view::text_width(width)) =>
            {
                self.recall_waiting();
                return Vec::new();
            }
            Input::Key(Key::Esc) if self.conversation.withdraw_sign_in(&mut self.transcript) => {
                self.cancel_wake_up(now);
                self.drain_queue(now);
                return Vec::new();
            }
            Input::Key(Key::Esc | Key::SendNow) if self.conversation.stopping() => {
                return Vec::new()
            }
            // Submit the draft through the composer before replacing the running Turn.
            Input::Key(Key::SendNow) if !self.composer.draft().is_empty() => {}
            Input::Key(key @ (Key::Esc | Key::SendNow))
                if self.conversation.turn_running() && self.turn_waits() =>
            {
                if key == Key::Esc {
                    self.cancel_wake_up(now);
                }
                self.send_waiting(key == Key::Esc, now);
                return Vec::new();
            }
            Input::Key(Key::SendNow) => return Vec::new(),
            // Esc before any reply content withdraws the Turn and gives its prompt back to the
            // composer.
            Input::Key(Key::Esc) if self.conversation.busy() => {
                if !self.composer.draft().is_empty() {
                    self.conversation.keep_prompt_on_stop();
                }
                if let Some((prompt, invocation)) = self.conversation.withdraw(&mut self.transcript)
                {
                    self.composer
                        .restore(prompt, invocation.map(|invocation| invocation.command));
                }
                self.cancel_wake_up(now);
                self.drain_queue(now);
                return Vec::new();
            }
            // Esc at an idle, empty prompt cancels the pending wake-up; in shell mode it is the
            // composer's, which it leaves (fixtures/background/loop-120x40.json, tty-esc).
            Input::Key(Key::Esc)
                if !self.composer.shell_mode()
                    && self.composer.draft().is_empty()
                    && self.cancel_wake_up(now) =>
            {
                return Vec::new();
            }
            _ => {}
        }
        let send_now = input == Input::Key(Key::SendNow);
        if send_now {
            input = Input::Key(Key::Enter);
        }
        let ctrl_c = input == Input::Key(Key::CtrlC);
        self.composer.has_session_store = self.session_data.is_some();
        let commands = self
            .composer
            .handle_read(input, read, now, view::text_width(width), height);
        self.composer_effects(commands, ctrl_c, send_now, now)
    }

    fn composer_effects(
        &mut self,
        commands: Vec<Effect>,
        ctrl_c: bool,
        send_now: bool,
        now: Instant,
    ) -> Vec<Effect> {
        self.leave_launch_worktree(false);
        let mut effects = Vec::new();
        for effect in commands {
            // Queued commands separate batches by their position. Remember
            // that position for commands which run immediately as well.
            if matches!(
                effect,
                Effect::Usage
                    | Effect::Status
                    | Effect::Model { .. }
                    | Effect::Permissions { .. }
                    | Effect::AddDirectory { .. }
                    | Effect::TerminalSetup(_)
                    | Effect::Keybindings(_)
                    | Effect::Focus(_)
                    | Effect::Workflows
                    | Effect::Switch(..)
                    | Effect::Transcript(_)
            ) {
                self.conversation.command_at(self.queue.len());
            }
            match effect {
                Effect::Exit if ctrl_c && self.ask_exit(None) => {}
                // Another account ends the wait of a Turn whose Provider's are used up (ADR 0101).
                Effect::Login { provider, line }
                    if self.conversation.paused() && !self.conversation.signing_in() =>
                {
                    self.conversation
                        .login(&provider, line, &mut self.transcript)
                }
                Effect::Transcript(entry) => {
                    self.conversation.end_leave();
                    self.transcript.push(entry)
                }
                Effect::Focus(line) => self.toggle_focus(line),
                // Without a prompt it does not wait for a running Turn or for queued messages,
                // which stay behind (fixtures/background/slash-background-120x40.json, `busy`
                // and `busyWithQueuedPrompt`); with one it takes its turn. While the Turn waits
                // for an account to be usable again neither waits, and the queued prompts go
                // along, unless something queued before a prompt would be lost (ADR 0101).
                Effect::Background { line, prompt }
                    if prompt.is_empty()
                        || self.conversation.paused() && self.lost().is_none()
                        || (self.queue.is_empty() && self.can_drain()) =>
                {
                    self.background(line, &prompt)
                }
                Effect::Stop(line) => self.conversation.stop_session(line, &mut self.transcript),
                Effect::Resume(Resume::Picker(line) | Resume::Argument { line, .. })
                    if !self.can_resume() =>
                {
                    self.refuse_busy(line)
                }
                Effect::Clear(line) | Effect::Export { line, .. } | Effect::Rename(line, _)
                    if self.conversation.busy()
                        || self.checking_skills()
                        || !self.queue.is_empty() =>
                {
                    self.refuse_busy(line)
                }
                Effect::Export { line, filename } => self.export(line, &filename),
                Effect::Rename(line, name) => {
                    let result = self.conversation.rename(&line, name);
                    self.transcript.push(Entry::Submitted { line, result });
                    self.scroll = 0;
                }
                Effect::Usage | Effect::Status => {
                    let snapshot = self.conversation.status_snapshot(
                        &self.workspace,
                        &self.session,
                        self.session_data.as_deref(),
                        now,
                    );
                    if matches!(effect, Effect::Usage) {
                        self.conversation
                            .show_usage(snapshot, self.composer.has_effort_notice());
                    } else {
                        self.conversation.show_status(snapshot);
                    }
                }
                Effect::Model { selector, line }
                    if self.queue.is_empty()
                        && !self.checking_skills()
                        && !self.conversation.operation_pending() =>
                {
                    self.conversation
                        .model(&selector, line, &mut self.transcript)
                }
                // A line typed in a teammate's view goes to that teammate
                // (fixtures/background/team-in-process-120x40.json, t-view `sent`).
                Effect::Submit(prompt) if self.conversation.viewed_teammate().is_some() => {
                    self.conversation.message_teammate(prompt.request());
                }
                Effect::Submit(prompt) if self.queue.is_empty() && self.can_drain() => {
                    self.begin_submission();
                    self.conversation.submit(prompt, now, &mut self.transcript)
                }
                Effect::Shell(command) if self.queue.is_empty() && self.can_drain() => {
                    self.run_shell(command, now)
                }
                Effect::Diff(line) if self.diff_at_once() => self.toggle_diff(line),
                Effect::Submit(_)
                | Effect::Shell(_)
                | Effect::SubmitCommand(_)
                | Effect::ReloadSkills(_)
                | Effect::Effort { .. }
                | Effect::Color { .. }
                | Effect::Compact { .. }
                | Effect::Context { .. }
                | Effect::Memory
                | Effect::Theme
                | Effect::ScrollSpeed
                | Effect::Help(..)
                | Effect::PluginPanel(_)
                | Effect::Hooks
                | Effect::Tasks
                | Effect::Diff(_)
                | Effect::ListAgents(_)
                | Effect::Subtask { .. }
                | Effect::Background { .. }
                | Effect::Mcp
                | Effect::Powerup
                | Effect::SkillPanel(_)
                | Effect::Rewind
                | Effect::Login { .. }
                | Effect::Logout { .. }
                | Effect::Model { .. } => self.queue.push_back(effect),
                // At once, also while a Turn runs.
                Effect::Workflows => self.conversation.show_workflows(),
                // The housekeeping runs at the first submitted line, a command's included
                // (fixtures/settings/permissions-panel-flows-120x40.json, delete-project-ask).
                Effect::Permissions { line } => {
                    self.housekeep();
                    self.conversation.permissions(line)
                }
                Effect::TerminalSetup(line) => {
                    let result = terminal_setup::run_here();
                    self.transcript.push(Entry::Submitted { line, result });
                    self.scroll = 0;
                }
                Effect::AddDirectory { path, line } => {
                    self.housekeep();
                    self.conversation
                        .add_directory(&path, line, &mut self.transcript)
                }
                Effect::Switch(target, command) => {
                    if self.set_renderer(target) {
                        self.conversation.renderer_changed();
                    }
                    // The relaunch and the result of /tui naming the running renderer both show
                    // the transcript's bottom (fixtures/terminal/scroll-bindings-120x40.json,
                    // switch).
                    self.scroll = 0;
                    self.anchor = None;
                    effects.push(Effect::Switch(target, command));
                }
                effect => effects.push(effect),
            }
        }
        if send_now && self.conversation.turn_running() && self.turn_waits() {
            self.send_waiting(false, now);
        }
        self.drain_queue(now);
        effects
    }

    /// Cancels the pending wake-up of a dynamic /loop and says so, as an Esc or a Ctrl+C that
    /// stops a Turn or finds the prompt idle does. Whether there was a wake-up.
    fn cancel_wake_up(&mut self, now: Instant) -> bool {
        let cancelled = self.conversation.cancel_wake_ups();
        if cancelled {
            self.composer
                .post_key_notice("Pending wakeup cancelled", now, WAKE_UP_CANCELLED);
        }
        cancelled
    }

    fn send_waiting(&mut self, interrupted: bool, now: Instant) {
        self.begin_submission();
        self.conversation
            .send_now(&mut self.queue, interrupted, now, &mut self.transcript);
        self.drain_queue(now);
    }

    /// Whether what waits first is a prompt or a command that starts a Turn, which Esc and
    /// Ctrl+X Ctrl+S send in place of the running one.
    fn turn_waits(&self) -> bool {
        let first = self.queue.front();
        matches!(first, Some(Effect::Submit(_) | Effect::SubmitCommand(_)))
    }

    fn dismissal(&self) -> Option<Dismiss> {
        match &self.export {
            Some(export) => export.dismissal(),
            None => self.conversation.dialog_action(),
        }
    }

    /// Shared dialogs take Confirmation ahead of panel fallbacks. The composer
    /// and Transcript regain their contexts as soon as the dialog closes. Both fullscreen views
    /// also use Scroll.
    fn focused_contexts(&self) -> Vec<Context> {
        let mut focused = vec![Context::Global];
        if self.dismissal().is_some() {
            focused.push(Context::Confirmation);
        } else if self.export.is_none() && !self.conversation.modal() && self.composer.searching() {
            focused.push(Context::HistorySearch);
        } else if self.export.is_none() && !self.conversation.modal() {
            focused.push(Context::Chat);
            if self.composer.list_open() {
                focused.push(Context::Autocomplete);
            }
            if self.conversation.turn_running() {
                focused.push(Context::Task);
            }
            if self.side_open() {
                focused.push(Context::DiffPanel);
            }
            if self.side_focused() {
                focused.push(Context::Pane);
            }
        } else if self.export.is_none()
            && !self.conversation.panel_open()
            && self.conversation.detailed()
        {
            focused.push(Context::Transcript);
            // There Ctrl+B turns a page, and Ctrl+X Ctrl+B moves the running command.
            if self.conversation.turn_running() {
                focused.push(Context::Task);
            }
        }
        if !self.composer.classic
            && (focused.contains(&Context::Chat) || focused.contains(&Context::Transcript))
        {
            focused.push(Context::Scroll);
        }
        // The /powerup list is a Select in a dialog, a lesson the dialog alone (powerup.rs).
        if let Some(contexts) = self
            .conversation
            .powerup_contexts()
            .filter(|_| self.export.is_none())
        {
            for context in contexts {
                if !focused.contains(context) {
                    focused.push(*context);
                }
            }
        }
        focused
    }

    /// Reads `input` through the key action table (keybindings.rs) before any handler: runs the
    /// effect of the action the focused contexts bind the key to, and returns the input the
    /// handlers get or the command the key is bound to, or else the shell's effects. A key whose
    /// action has no effect here goes on to its own handler, as in the reference
    /// (chunk-b91r404j.js); a key that starts, ends or completes a chord goes no further
    /// (fixtures/terminal/key-chords-120x40.json). A paste ends a waiting chord.
    fn bind(
        &mut self,
        input: Input,
        before_prompt: Option<u64>,
        read: Instant,
        now: Instant,
        width: usize,
        height: usize,
    ) -> Result<Bound, Vec<Effect>> {
        let Input::Key(key) = input else {
            self.composer.cancel_chord();
            return Ok(Bound::Input(input));
        };
        let Some(decoded) = key.decoded() else {
            return Ok(Bound::Input(input));
        };
        // A key with no key of its own reaches no handler.
        let pass = |key: Key| match key {
            Key::Other(_) => Err(Vec::new()),
            key => Ok(Bound::Input(Input::Key(key.unbound()))),
        };
        let mut focused = self.focused_contexts();
        let agent_asks = self.export.is_none() && self.conversation.agent_asks();
        // The /powerup panel's chords are its own (list-bindings-120x40.json, select:accept).
        if !focused.contains(&Context::Chat) && !self.conversation.powerup_open() && !agent_asks {
            self.composer.cancel_chord();
        }
        // Ctrl+C copies a selection and clears it, and arms no exit
        // (fixtures/terminal/mouse-selection-120x40.json).
        let plain_ctrl_c = decoded.ctrl && !decoded.shift && !decoded.meta;
        if self.selection.shown() && plain_ctrl_c && decoded.name == Name::Char('c') {
            self.interrupt_selection(now);
            return Err(Vec::new());
        }
        // The question dialog reads its keys through the bindings profile: the Select keys of
        // its options and, in the Other input, the image paste key and, with images, the
        // Attachments keys (chunk-mj5w9p1s.js `bt`, `svt`; question-attachments-120x40.json,
        // question-bindings-120x40.json). The paste reads only an image there: without one it
        // does nothing. A key read before the dialog's first frame is not the dialog's.
        let table = self.composer.key_table();
        let route = (self.conversation.reads_key(before_prompt))
            .then(|| self.conversation.question_action(table, key, read));
        if let Some(route) = route.flatten() {
            match route {
                Route::Key(key) => return Ok(Bound::Input(Input::Key(key))),
                Route::Paste => {
                    if let clipboard::Clipboard::Image(bytes) = clipboard::read() {
                        let number = self.composer.next_paste();
                        let image = clipboard::image(&bytes);
                        self.conversation.paste_question_image(number, image);
                    }
                }
                Route::Attachments(action) => self.conversation.question_attachments(action),
                Route::Spent => {}
            }
            return Err(Vec::new());
        }
        // The dialog is read first: the resolved binding borrows the composer's table.
        let dialog = self.dismissal();
        // The /powerup panel reads the bindings profile and passes over the actions it does
        // not run (list-bindings-120x40.json); its hints name the keys the profile binds.
        let resolved = match self.conversation.powerup() {
            Some(panel) if self.export.is_none() => {
                panel.bind(self.composer.key_table());
                self.composer
                    .bind_kept(&focused, decoded, read, &|binding| panel.keeps(binding))
            }
            // Of the composer's keys a sub-agent's question leaves the stop chord.
            _ if agent_asks => {
                focused.push(Context::Chat);
                self.composer
                    .bind_kept(&focused, decoded, read, &|binding| {
                        binding.context != Context::Chat
                            || binding.action.as_deref() == Some("chat:killAgents")
                    })
            }
            _ => self.composer.bind(&focused, decoded, read),
        };
        if self.selection.shown()
            && !selection::kept_by(decoded)
            && !matches!(
                resolved,
                Resolved::Action {
                    action: "selection:copy",
                    ..
                }
            )
        {
            self.selection.clear();
        }
        if let Some(dialog) = dialog {
            let action = match resolved {
                Resolved::Action { action, .. } => Action::from_binding(action),
                Resolved::Unbound if key == Key::Esc => return Err(Vec::new()),
                _ => None,
            };
            match action {
                Some(Action::Exit) if !matches!(dialog, Dismiss::Switch | Dismiss::Question) => {}
                Some(action) => {
                    return self
                        .cancellation
                        .resolve(dialog, action, read)
                        .map(|key| Bound::Input(Input::Key(key)))
                        .ok_or_else(Vec::new);
                }
                None => {}
            }
        }
        match resolved {
            Resolved::Started | Resolved::Cancelled => Err(Vec::new()),
            Resolved::Unbound => pass(key),
            Resolved::Action { action, .. }
                if self.selection.shown() && action.starts_with("selection:extend") =>
            {
                let action = action.to_owned();
                let (_, frame) = self.frame(None, width, height);
                if let Some((rows, limit)) = frame.scroll_bounds(width, height) {
                    let first = frame.scroll_start(limit);
                    if let Some(next) = self.selection.extend(&action, first, rows, limit) {
                        if first != next {
                            self.set_scroll(limit - next, limit);
                        }
                    }
                }
                Err(Vec::new())
            }
            // Page keys and wheel events also serve panels and keep their existing route.
            Resolved::Action { action, .. }
                if focused.contains(&Context::Scroll)
                    && action.starts_with("scroll:")
                    && !Input::Key(key).paging() =>
            {
                let action = action.to_owned();
                self.scroll_transcript(&action, width, height);
                Err(Vec::new())
            }
            Resolved::Action { action, chord } => {
                if let Some(command) = action.strip_prefix("command:") {
                    return Ok(Bound::Command(command.to_owned()));
                }
                let action = action.to_owned();
                match self.run_action(&action, key, chord, read, now) {
                    Ran::Done => Err(Vec::new()),
                    Ran::Effect(effect) => Err(vec![effect]),
                    Ran::Key(bound) => pass(bound),
                    Ran::Stop => Ok(Bound::Stop),
                    Ran::Input(input) => Ok(Bound::Input(input)),
                    Ran::Nothing if chord => Err(Vec::new()),
                    Ran::Nothing => pass(key),
                }
            }
        }
    }

    /// The effect of `app:interrupt`, bound to `key`.
    fn interrupt(&mut self, key: Key, chord: bool, read: Instant, now: Instant) -> Ran {
        let other = chord || key.handler() != Key::CtrlC;
        if self.export.is_some() || self.conversation.panel_open() {
            return Ran::Key(Key::CtrlC);
        }
        // The detailed transcript and the history search are left by their own actions, which
        // Ctrl+C is bound to there; this one does nothing
        // (fixtures/background/draft-interrupt-120x40.json, transcript-none-rebound and
        // agent-search-rebound).
        if self.conversation.detailed() || self.composer.searching() {
            return Ran::Done;
        }
        let busy = self.conversation.busy();
        let stops = busy && !self.conversation.stopping();
        // What the changes of /diff have marked is no reason to let a Turn run on.
        if !stops && self.side_interrupt() {
            return Ran::Done;
        }
        // In an agent's view the press is that agent's alone, and closes the view; beside a
        // running Turn it is the Turn's too. It arms no exit (draft-interrupt-120x40.json,
        // viewed-*-late and viewedturn-*-late; team-interrupt-120x40.json, t-ctrl-c).
        let viewed = self.conversation.interrupt_viewed();
        // A running Turn is stopped as Esc stops it, and the press does not arm the exit;
        // with a draft waiting, the Turn keeps its prompt and shows its interruption row
        // (fixtures/terminal/ctrlc-during-turn-120x40.json). A compaction and a command of
        // shell mode are stopped alike (fixtures/background/exit-dialog-kinds-120x40.json,
        // compacting and shell-mode-ctrlc). Otherwise, also while a stopped Turn still winds
        // down (fixtures/background/second-interrupt-120x40.json), and as the second press
        // after one that armed the exit (a dialog's), the double press.
        if stops && (viewed || other || !self.composer.exit_armed(read)) {
            return Ran::Stop;
        }
        if !viewed && !other {
            return Ran::Key(Key::CtrlC);
        }
        // Another key bound to it, with no Turn to stop, cancels the pending wake-up and, with
        // no draft, stops the background agents. It clears no draft and has no part in the double
        // press, which are Ctrl+C's own (draft-interrupt-120x40.json, *-rebound).
        if !busy {
            self.cancel_wake_up(now);
        }
        if !viewed && self.composer.draft().is_empty() {
            self.conversation.stop_agents(&mut self.transcript);
        }
        Ran::Done
    }

    /// The effect of `action`, bound to `key`: the handler of the key it is run as, or its own.
    fn run_action(
        &mut self,
        action: &str,
        key: Key,
        chord: bool,
        read: Instant,
        now: Instant,
    ) -> Ran {
        if self
            .conversation
            .powerup_action(action, &mut self.transcript)
        {
            return Ran::Done;
        }
        if self.export.is_none() && !self.conversation.modal() && self.side_action(action) {
            return Ran::Done;
        }
        Ran::Key(match action {
            // The keys of the changes beside the transcript, which reads them itself.
            "abovePrompt:next" => Key::Tab,
            "abovePrompt:previous" => Key::BackTab,
            "abovePrompt:press" => Key::Enter,
            "abovePrompt:leave" => Key::Esc,
            "pane:scrollUp" => Key::Up,
            "pane:scrollDown" => Key::Down,
            "pane:pageUp" => Key::PageUp,
            "pane:pageDown" => Key::PageDown,
            "pane:top" => Key::Home,
            "pane:bottom" => Key::End,
            "app:interrupt" => return self.interrupt(key, chord, read, now),
            "app:exit" => Key::CtrlD,
            "app:toggleTranscript" => Key::CtrlO,
            // Ctrl+C, Esc and q leave the detailed transcript, with the draft kept and no exit
            // armed (draft-interrupt-120x40.json, transcript*). The reference's cancel keys are
            // inactive on its transcript screen (chunk-7efwbsvy.js), so a running Turn runs on.
            "transcript:toggleShowAll" if self.composer.classic => {
                self.conversation.show_all = !self.conversation.show_all;
                return Ran::Done;
            }
            "transcript:exit" => {
                self.conversation.leave_detailed();
                return Ran::Done;
            }
            "chat:cancel" => Key::Esc,
            "autocomplete:dismiss" => {
                self.composer.dismiss_list(read, now);
                return Ran::Done;
            }
            "chat:cycleMode" => Key::BackTab,
            "chat:submit" | "chat:queueSubmit" => Key::Enter,
            // With text to submit, keep Ctrl+Enter's existing draft handler.
            "chat:sendNow" if !chord && !self.composer.draft().is_empty() => Key::Enter,
            "chat:sendNow" => Key::SendNow,
            "chat:newline" => Key::Newline,
            "chat:externalEditor" => Key::CtrlG,
            "history:previous" | "autocomplete:previous" => Key::Up,
            "history:next" | "autocomplete:next" => Key::Down,
            "autocomplete:accept" => Key::Tab,
            "task:background" => Key::CtrlB,
            // The history search, while the composer has the keys
            // (fixtures/terminal/composer-history-search-keys-120x40.json). Esc and Tab, both
            // `historySearch:accept`, keep their own handlers: Esc leaves the draft as it was
            // and Tab uses the selected prompt. Enter uses it too and sends nothing.
            "history:search" if self.export.is_none() && !self.conversation.modal() => {
                self.composer.open_search();
                return Ran::Done;
            }
            "historySearch:next" => {
                self.composer.search_older();
                return Ran::Done;
            }
            "historySearch:cycleScope" => {
                self.composer.search_scope();
                return Ran::Done;
            }
            "historySearch:cancel" => {
                self.composer.search_cancel();
                return Ran::Done;
            }
            "historySearch:execute" => {
                self.composer.search_accept(now);
                return Ran::Done;
            }
            // fixtures/terminal/composer-stash-replacement-120x40.json and
            // composer-undo-steps-120x40.json.
            "chat:stash" => {
                self.composer.stash(now);
                return Ran::Done;
            }
            "chat:undo" => {
                self.composer.undo(now);
                return Ran::Done;
            }
            "chat:imagePaste" => return self.paste_image(now),
            // One handler for both keys in the reference: it forces a redraw of the whole screen
            // and leaves the draft as it is (chunk-7efwbsvy.js,
            // fixtures/terminal/composer-clear-keys-120x40.json).
            "chat:clearInput" | "chat:clearScreen" => return Ran::Effect(Effect::ForceRedraw),
            // The picker /model opens (fixtures/terminal/composer-model-key-120x40.json).
            "chat:modelPicker" => {
                if self.queue.is_empty()
                    && !self.checking_skills()
                    && !self.conversation.operation_pending()
                {
                    self.conversation.open_model_picker_by_key();
                }
                return Ran::Done;
            }
            // With no background agent running, a notice for 2 s; a running shell is none and
            // keeps running (chunk-7efwbsvy.js, fixtures/terminal/key-chords-120x40.json and
            // kill-agents-120x40.json). Otherwise the first chord asks for another press, and a
            // second one inside its window stops the agents as Ctrl+C does (F12 R7). A running
            // Turn changes nothing of this and keeps running (background-controls-120x40.json).
            "chat:killAgents" => {
                if !self.conversation.agents_running() {
                    self.composer.post_key_notice(
                        "No background agents running",
                        now,
                        std::time::Duration::from_secs(2),
                    );
                } else if self.composer.confirm_kill_agents(read, now) {
                    self.conversation.stop_agents_by_chord(&mut self.transcript);
                }
                return Ran::Done;
            }
            // The Scroll context's keys of a selection; with none shown, the key goes on to its
            // handler (fixtures/terminal/mouse-selection-120x40.json).
            "selection:copy" if self.selection.shown() => {
                self.copy_selection(now);
                return Ran::Done;
            }
            _ => return Ran::Nothing,
        })
    }

    /// A plain click still belongs to the draft, a result, the jump pill or an option of an open
    /// prompt or dialog, which takes none read before its frame (`after_prompt` is `read`, when
    /// the event was read, for a later one).
    /// Text selection spans the entire fullscreen frame, even under a dialog. Returns the input
    /// the event stands for: a paste, or the Enter that chooses a clicked option.
    fn mouse(
        &mut self,
        mouse: Mouse,
        read: Instant,
        after_prompt: Option<Instant>,
        now: Instant,
        width: usize,
        height: usize,
    ) -> Option<Input> {
        let cell = (mouse.row, mouse.column);
        if mouse.action != MouseAction::Move {
            self.pointer.other_report(cell);
        }
        // The right button acts in both renderers and under both mouse variables, which only
        // keep a terminal from reporting it (fixtures/terminal/right-click-120x40.json, classic,
        // mouse-off and clicks-off).
        match mouse.action {
            MouseAction::RightPress => {
                self.right_press = Some((mouse.row, mouse.column));
                self.selection.other_press();
                return None;
            }
            MouseAction::RightRelease => return self.right_release(mouse),
            // The left button's press and release drop the right one's press
            // (chunk-jejvrp4j.js `pendingPastePress`).
            MouseAction::Press | MouseAction::Release => self.right_press = None,
            _ => {}
        }
        // Without clicks a terminal reports no motion, and one that comes all the same still marks
        // the option under it (fixtures/terminal/option-hover-120x40.json, theme-clicksoff).
        let clicks = terminal::mouse_mode() != terminal::MouseMode::Scroll;
        if self.composer.classic
            || !clicks && mouse.action != MouseAction::Move
            || width == 0
            || height == 0
        {
            return None;
        }
        let beside = (self.side_cells(width) > 0)
            .then(|| self.mouse_frame(width, height).beside_rows(width, height))
            .flatten();
        if self.side_mouse(beside, mouse, width) {
            if mouse.action == MouseAction::Move && clicks {
                self.expanded.hover.update(None);
            }
            return None;
        }
        // A selection begun on the changes beside the transcript goes on over the rest.
        let aside = match mouse.action {
            MouseAction::Press => self.in_side(beside, cell, width),
            _ => self.selection.held() && self.selection.beside,
        };
        let frame = self.mouse_frame(width, height);
        let view = frame.transcript_view(width, height)?;
        let target = (frame.target(&view, width, height, mouse)).filter(|_| !aside);
        if mouse.action == MouseAction::Move {
            let row = frame.panel_row(mouse.row, height);
            if clicks {
                self.expanded.hover.update(target);
            }
            self.point_at(cell, row, read, (self.panel_width(width), height));
            return None;
        }
        let draft = (frame.draft_cell(width, height, mouse.row, mouse.column)).filter(|_| !aside);
        // The jump pill lies over the row under it.
        let clicks_text = mouse.action == MouseAction::Release && !aside;
        let link = (clicks_text && target != Some(Target::Jump))
            .then(|| {
                let at = (mouse.row, mouse.column);
                frame.link_at(&view, (width, height), at, &self.conversation)
            })
            .flatten();
        let option = (self.export.is_none() && !aside)
            .then(|| frame.panel_row(mouse.row, height))
            .flatten()
            .map(|row| {
                let (first, tall) = self.option_rows(self.panel_width(width), height);
                (row + first, tall)
            });
        let view = match aside {
            true => (view.0, 0, 0),
            false => view,
        };
        let (_, skipped, shown) = &view;
        let cell = Cell {
            row: mouse.row.min(height - 1),
            column: mouse.column.min(width - 1),
        };
        let at = selection::View {
            skipped: *skipped,
            shown: *shown,
        };
        let below = mouse.row >= *shown;
        let screen = (width, height);
        let word = if self.selection.needs_word(mouse.action, cell, now) {
            frame.word_row(&view, screen, mouse.row, cell.column)
        } else {
            Default::default()
        };
        self.draft_mouse(mouse, draft, width);
        match mouse.action {
            MouseAction::Move | MouseAction::RightPress | MouseAction::RightRelease => {
                unreachable!()
            }
            MouseAction::Press => {
                self.expanded.pressed_on_selection = self.selection.shown();
                self.selection.copy_on_select = profile::copy_on_select();
                self.selection.activating = mouse.activation;
                let inset = self.conversation.selection_inset(
                    mouse.row.saturating_sub(*shown),
                    mouse.column,
                    width,
                    height - *shown,
                );
                // Text beside other text is selected without it.
                let border = width - self.side_cells(width);
                let columns = match (aside, beside.is_some_and(|rows| mouse.row < rows)) {
                    (true, _) => (border + 1, width),
                    (false, true) => (inset, border - inset),
                    (false, false) => (inset, width.saturating_sub(inset)),
                };
                self.selection.beside = aside;
                self.selection.start(cell, at, now, screen, columns, word);
            }
            MouseAction::Drag => self.selection.motion(cell, at, word),
            MouseAction::Release => {
                let pressed = self.selection.held();
                if self.selection.release(at) && self.selection.copy_on_select != Some(false) {
                    let text = self.selected_text();
                    if !text.trim().is_empty() {
                        self.copy_selected(&text, true, now);
                        self.selection.copied = Some(text);
                    }
                }
                // A release that selected nothing is a click (chunk-jejvrp4j.js).
                if pressed && !self.selection.shown() && aside {
                    let on = self.in_side(beside, (mouse.row, mouse.column), width);
                    // One that brought the window to the front presses nothing here either.
                    let on = on && !self.selection.activating;
                    if let Some(rows) = beside.filter(|_| on) {
                        if self.click_side(rows, (mouse.row, mouse.column), width) {
                            // The next press there is a first click, not one that selects.
                            self.selection.other_press();
                        }
                    }
                } else if pressed && !self.selection.shown() {
                    // A click whose press brought the window to the front chooses no option
                    // and opens no link (window-activation-clicks-120x40.json).
                    let activating = self.selection.activating;
                    let across = self.panel_width(width);
                    let clicked = match option {
                        Some((row, height)) => {
                            let read = after_prompt.filter(|_| !activating);
                            self.conversation.click_option(
                                (row, mouse.column),
                                (across, height),
                                read,
                                &mut self.composer,
                                &mut self.transcript,
                            )
                        }
                        None => Clicked::Nothing,
                    };
                    // An option takes the click before a link its words show, also when it
                    // drops it (chunk-jejvrp4j.js `handleMouseEvent`, "unhandled";
                    // fixtures/terminal/option-label-urls-120x40.json).
                    match clicked {
                        // A click on a link passes through an openable result, which it
                        // neither opens nor closes, and only Ctrl or Alt open the link
                        // (chunk-95501bc6.js `Xx`; fixtures/terminal/url-clicks-120x40.json).
                        Clicked::Nothing => {
                            if let Some(url) = link {
                                if mouse.ctrl_or_alt && !activating {
                                    self.links.click(url, now);
                                }
                                return None;
                            }
                        }
                        // The next press there is a first click.
                        Clicked::Stray => self.selection.other_press(),
                        // As a key does.
                        Clicked::Taken => {
                            self.panel_scroll = 0;
                            self.list_start = None;
                        }
                        Clicked::Enter => return Some(Input::Key(Key::Enter)),
                    }
                    match target.filter(|_| !below) {
                        Some(Target::Result(entry)) => {
                            self.click_result(entry, now, (width, height))
                        }
                        Some(Target::Jump) if !self.expanded.pressed_on_selection => {
                            self.expanded.hover.update(None);
                            self.set_scroll(0, 0);
                        }
                        _ => {}
                    }
                }
            }
        }
        if self.selection.shown() {
            self.links.cancel();
            self.expanded.cancel();
        }
        None
    }

    /// The right button's release. Within one cell of its press it is a right click, which
    /// clears a shown selection and otherwise gives the clipboard's text to paste, except in
    /// VS Code's terminal (chunk-jejvrp4j.js `pasteOnButtonRelease`). Wherever it is released,
    /// it ends a held drag (fixtures/terminal/right-click-120x40.json, held-after).
    fn right_release(&mut self, mouse: Mouse) -> Option<Input> {
        let pressed = self.right_press.take();
        self.selection.stop_extending();
        let (row, column) = pressed?;
        if row.abs_diff(mouse.row) > 1 || column.abs_diff(mouse.column) > 1 {
            return None;
        }
        if self.selection.shown() {
            self.selection.clear();
            return None;
        }
        if terminal::in_vscode() {
            return None;
        }
        (self.clipboard_text)().map(Input::Paste)
    }

    /// A report on the draft's text, at the draft's row and text column `draft` (R81): a press
    /// there and a release on the same cell are a click, which puts the cursor at the character
    /// under it; a press moved off its cell is a drag and moves nothing
    /// (fixtures/terminal/draft-clicks-120x40.json, drag). A drag selects text without moving the cursor.
    fn draft_mouse(&mut self, mouse: Mouse, draft: Option<(usize, usize)>, width: usize) {
        let cell = Some((mouse.row, mouse.column));
        match mouse.action {
            MouseAction::Press => self.draft_press = cell.filter(|_| draft.is_some()),
            MouseAction::Drag if self.draft_press != cell => self.draft_press = None,
            MouseAction::Move
            | MouseAction::Drag
            | MouseAction::RightPress
            | MouseAction::RightRelease => {}
            MouseAction::Release => {
                if let (true, Some((row, column))) = (self.draft_press.take() == cell, draft) {
                    self.composer
                        .click_draft(row, column, view::text_width(width));
                }
            }
        }
    }

    /// A double click can open a result before the next draw. Copy from
    /// the layout that supplied the selected word (result-clicks, seq and mixed).
    pub(super) fn selected_text(&self) -> String {
        let (width, height) = self.selection.screen;
        self.mouse_frame(width, height)
            .selected_text((width, height))
    }

    /// Copies the selection and clears it: Ctrl+Shift+C and Cmd+C (`selection:copy`).
    fn copy_selection(&mut self, now: Instant) {
        let text = self.selected_text();
        self.selection.clear();
        if !text.is_empty() {
            self.copy_selected(&text, false, now);
        }
    }

    /// Ctrl+C with a selection: one copied on release is cleared and its notice shown again,
    /// without another write; any other is copied as `selection:copy` copies it.
    fn interrupt_selection(&mut self, now: Instant) {
        match self.selection.copied.take() {
            Some(text) => {
                self.selection.clear();
                self.copy_notice(&text, false, now);
            }
            None => self.copy_selection(now),
        }
    }

    /// Writes `text` to the clipboard and shows its notice: the one way a selection is copied, on
    /// release (`automatic`) and by a key.
    fn copy_selected(&mut self, text: &str, automatic: bool, now: Instant) {
        // The notice is the same when the write fails, as the comparator's native copy shows it.
        let _ = process::copy_to_clipboard(text);
        self.copy_notice(text, automatic, now);
    }

    /// The notice of a copy: an automatic one while `copyOnSelect` is not set also says how to
    /// turn it off, on the first few of a Session, and shows longer.
    fn copy_notice(&mut self, text: &str, automatic: bool, now: Instant) {
        let mut notice = selection::copied(text);
        let mut period = selection::PLAIN_NOTICE;
        if automatic
            && self.selection.copy_on_select.is_none()
            && self.selection.hinted < selection::HINTED_COPIES
        {
            self.selection.hinted += 1;
            notice.push_str(selection::AUTO_COPY_HINT);
            period = selection::HINTED_NOTICE;
        }
        self.composer.post_key_notice(notice, now, period);
    }

    /// The image paste key (fixtures/terminal/image-paste-120x40.json): the clipboard's image
    /// goes into the draft as a chip and is stored for the Session, its text is pasted as a
    /// paste is, and with neither the notice row says so.
    fn paste_image(&mut self, now: Instant) -> Ran {
        match clipboard::read() {
            clipboard::Clipboard::Image(bytes) => {
                let (workspace, session) = (&self.workspace, &self.session);
                let images = &mut self.images;
                self.composer.paste_image(now, |number| draft::PastedImage {
                    number,
                    image: Arc::new(clipboard::image(&bytes)),
                    source: images
                        .store(workspace, session, number, &bytes)
                        .map(|path| path.display().to_string()),
                });
                Ran::Done
            }
            clipboard::Clipboard::Text(text) => Ran::Input(Input::Paste(text)),
            clipboard::Clipboard::Nothing => {
                // The notice gets its full second after both clipboard commands finish.
                self.composer.post_no_image(Instant::now());
                Ran::Done
            }
        }
    }

    pub(super) fn sync_effort_levels(&mut self) {
        let levels = self.conversation.effort_levels();
        self.composer.set_effort_levels(levels);
        if let Some(notice) = self.conversation.take_effort_notice() {
            self.composer.post_effort(Some(notice));
        }
    }

    pub(super) fn checking_skills(&self) -> bool {
        self.skills.as_ref().is_some_and(|skills| skills.pending)
    }

    fn can_drain(&self) -> bool {
        !self.conversation.queue_paused && self.can_send()
    }

    /// Whether a Turn may start: the Session has its tool servers, nothing runs and nothing else
    /// has the keys.
    fn can_send(&self) -> bool {
        self.conversation
            .mcp_startup
            .as_ref()
            .is_none_or(|(startup, _)| !startup.waits_for_inventory())
            && !self.conversation.busy()
            && !self.conversation.modal()
            && self.conversation.departure.is_none()
            && !self.checking_skills()
    }

    /// Runs `/background`, typed as `line` with `prompt`.
    fn background(&mut self, line: String, prompt: &str) {
        self.begin_submission();
        let waiting = self.waiting_in_a_pause();
        let notice = self.conversation.background(
            line,
            prompt,
            &waiting,
            &self.session,
            &self.workspace,
            &mut self.transcript,
        );
        if let Some(notice) = notice {
            // Recorded up for more than 6.5 s, and gone by the Turn's end 8.4 s after the command.
            let period = std::time::Duration::from_secs(8);
            self.composer
                .post_key_notice(notice, Instant::now(), period);
        }
    }

    /// Runs `command`, typed in shell mode, sending its output to the Model at once unless
    /// respondToBashCommands is false.
    fn run_shell(&mut self, command: String, now: Instant) {
        let respond = settings::terminal_settings(&self.workspace).respond_to_bash;
        self.scroll = 0;
        self.conversation
            .run_shell(command, respond, now, &mut self.transcript);
    }

    pub(super) fn drain_queue(&mut self, now: Instant) {
        while self.can_drain() {
            if matches!(self.queue.front(), Some(Effect::Submit(_))) {
                self.begin_submission();
                self.conversation
                    .submit_waiting(&mut self.queue, now, &mut self.transcript);
                break;
            }
            let Some(effect) = self.queue.pop_front() else {
                break;
            };
            match effect {
                Effect::Shell(command) => self.run_shell(command, now),
                Effect::Effort { level, line } => {
                    self.conversation.effort(&level, line, &mut self.transcript)
                }
                Effect::Color { line, color } => {
                    self.conversation.color(line, &color, &mut self.transcript)
                }
                Effect::Compact { line, args } => {
                    self.conversation.compact(line, &args, &mut self.transcript)
                }
                Effect::Context { line, all } => {
                    let count = self.skills.as_ref().map_or(0, |skills| {
                        skills.catalog.reloadable_prompts().values().sum()
                    });
                    self.conversation
                        .context(line, all, count, &mut self.transcript)
                }
                Effect::Memory => self.conversation.show_memory(),
                Effect::Theme => self.conversation.show_theme(),
                // The dialog opens at the transcript's bottom, its scroll test under it.
                Effect::ScrollSpeed => {
                    self.scroll = 0;
                    self.anchor = None;
                    self.conversation.show_scroll_speed(&self.transcript);
                }
                Effect::Help(commands, classic) => self.conversation.show_help(help::Panel::new(
                    commands,
                    view::SHORTCUTS,
                    classic,
                )),
                Effect::PluginPanel(line) => {
                    self.conversation.show_plugins(plugin_panel::Panel::open(
                        line,
                        &self.workspace,
                        self.session_data.as_deref(),
                        self.plugin_failures.clone(),
                    ))
                }
                Effect::Tasks => self.conversation.show_tasks(now),
                Effect::Diff(line) => self.toggle_diff(line),
                Effect::ListAgents(line) => {
                    self.conversation.list_agents(line, &mut self.transcript)
                }
                Effect::Subtask { line, task } => {
                    self.conversation.subtask(line, &task, &mut self.transcript)
                }
                Effect::Background { line, prompt } => self.background(line, &prompt),
                Effect::Hooks => {
                    let mut hooks =
                        settings::hooks::read(&self.workspace, self.session_data.as_deref());
                    hooks.extend_from_slice(&self.plugin_hooks);
                    self.conversation.show_hooks(hooks_panel::Panel::new(hooks));
                }
                Effect::Mcp => self.conversation.show_mcp(&self.workspace),
                Effect::Powerup => {
                    self.conversation.show_powerup();
                    if let Some(panel) = self.conversation.powerup() {
                        panel.bind(self.composer.key_table());
                    }
                }
                Effect::SkillPanel(entries) => self
                    .conversation
                    .show_skills(skill_panel::Panel::new(entries)),
                Effect::Rewind => self.conversation.show_rewind(),
                // The bundled prompt commands, which have no file.
                Effect::SubmitCommand(invocation) if invocation.command.file.is_none() => {
                    match invocation.command.name.as_str() {
                        batch::NAME | looping::NAME | statusline::NAME => {
                            self.run_bundled(invocation, now)
                        }
                        _ => self.debug(invocation, now),
                    }
                }
                Effect::SubmitCommand(invocation) => {
                    if let Some(skills) = &mut self.skills {
                        skills.check(invocation, false);
                    }
                }
                Effect::ReloadSkills(line) => {
                    if let Some(skills) = &mut self.skills {
                        skills.reload(line);
                    }
                }
                Effect::Login { provider, line } => {
                    self.conversation
                        .login(&provider, line, &mut self.transcript)
                }
                Effect::Logout { provider, line } => {
                    self.conversation
                        .logout(&provider, line, &mut self.transcript)
                }
                Effect::Model { selector, line } => {
                    self.conversation
                        .model(&selector, line, &mut self.transcript)
                }
                _ => unreachable!("only conversation commands enter the queue"),
            }
        }
    }

    pub(super) fn resume_panel(&self, drawing: &mut Drawing, rows: Vec<String>) -> io::Result<()> {
        let (width, height) = size()?;
        let (_, mut frame) = self.frame(drawing.message, width, height);
        frame.panel = Some(rows);
        match &mut drawing.screen {
            Screen::Fullscreen(terminal) => {
                draw_frame(terminal, |area| area.render_widget(&frame, area.area()))?;
            }
            Screen::Classic(drawn) => {
                let held = self.release_held(&frame, width);
                rewrite_inline(drawn, &held, &view::classic_frame(width, height, &frame))?;
            }
            Screen::Reader(_) => {}
        }
        Ok(())
    }

    fn pick_session(
        &mut self,
        console: &mut Console,
        drawing: &mut Drawing,
        line: &str,
    ) -> io::Result<Option<Opened>> {
        let store = sessions::shell_store(&self.workspace);
        // The picker reads the profile's bindings as the composer does, on a copy of its own.
        let mut keybindings = self
            .composer
            .keybindings
            .as_ref()
            .and_then(|_| Profile::in_profile());
        let choice = resume::choose_masked(
            console,
            resume::Picker {
                boot: self.boot,
                workspace: &self.workspace,
                project: store
                    .as_ref()
                    .map(|store| (store, self.conversation.credential_mask())),
                current: Some(&self.session),
                keybindings: keybindings.as_mut(),
                query: None,
            },
            |saved| self.conversation.preview_model(saved),
            |rows, cursor| resume::draw(self, drawing, rows, cursor),
        )?;
        let selected = choice
            .zip(store)
            .map(|(saved, store)| sessions::open_selected(&store, saved));
        let result = match selected {
            Some(Ok(opened)) => return Ok(Some(opened)),
            Some(Err(why)) => vec![why],
            None => vec!["Resume cancelled".into()],
        };
        self.conversation.command(line, &result);
        self.transcript.push(Entry::Submitted {
            line: line.into(),
            result,
        });
        self.scroll = 0;
        Ok(None)
    }

    pub(super) fn resume(
        &mut self,
        source: Resume,
        console: &mut Console,
        drawing: &mut Drawing,
    ) -> io::Result<bool> {
        let picked = match &source {
            Resume::Picker(line) => self.pick_session(console, drawing, line)?,
            Resume::Previous(_) | Resume::Argument { .. } => None,
        };
        self.resume_selected(source, picked, |shell, dialog| {
            ask_with(console, shell.boot, dialog, |rows| {
                shell.resume_panel(drawing, rows)
            })
        })
    }

    pub(super) fn resume_selected(
        &mut self,
        source: Resume,
        picked: Option<Opened>,
        ask: impl FnOnce(&Self, &Dialog) -> io::Result<Answer>,
    ) -> io::Result<bool> {
        let mut opened = match &source {
            Resume::Picker(_) => match picked {
                Some(opened) => opened,
                None => return Ok(false),
            },
            Resume::Previous(id) | Resume::Argument { value: id, .. } => {
                match sessions::try_open_in(
                    self.session_data.clone(),
                    &cli::Reopen::Resume(id.clone()),
                    Entrypoint::Shell,
                    true,
                    &self.workspace,
                    None,
                ) {
                    Ok(opened) => opened,
                    Err(refusal) => {
                        let why = match refusal {
                            sessions::Refusal::NoSuchTitle(value) => {
                                format!("No conversation found with session title: {value}")
                            }
                            _ => sessions::refused(&refusal),
                        };
                        self.transcript
                            .extend(why.lines().map(|row| Entry::Notice(row.into())));
                        self.scroll = 0;
                        return Ok(matches!(source, Resume::Previous(_)));
                    }
                }
            }
        };
        // Keep the old writer until the selected journal is locked, read
        // and approved. Declining drops just the candidate's writer.
        if let Some(provider) = self.conversation.transfer_target(&opened.reopened) {
            if !matches!(ask(self, &Dialog::Transfer(provider))?, Answer::Proceed) {
                return Ok(false);
            }
        }
        match source {
            Resume::Picker(_) | Resume::Argument { .. } => {
                opened.recorder.mark_resumed();
                self.leave_launch_worktree(true);
                let grants = Grants {
                    entrypoint: Entrypoint::Shell,
                    workspace: &self.workspace,
                    launch: &self.permissions,
                    approved: &self.approved,
                    trusted: self.trusted,
                };
                (self.conversation).resume_picked(&grants, opened.reopened.saved_mode);
            }
            Resume::Previous(_) => {
                self.recall_waiting();
                self.conversation.reset_session();
            }
        }
        self.clear_discovered_skills();
        view::set_max_prose_width(settings::max_prose_width(&self.workspace));
        let notice = (self.conversation).back_to_worktree(&mut opened, &self.workspace);
        self.shown = self.conversation.place(shown_folder(&self.folder()));
        self.session = opened.id;
        self.composer.forget_cleared(None);
        self.conversation.set_session_id(&self.session);
        self.transcript = self
            .conversation
            .open_journal(opened.recorder, &opened.reopened);
        self.transcript.extend(notice);
        self.conversation
            .session_start(Hook::SessionResume, &mut self.transcript);
        if let Some((_, records)) = &mut self.conversation.mcp_startup {
            *records = opened.reopened.records;
        }
        self.side.reopened(self.conversation.journal_path());
        self.scroll = 0;
        Ok(true)
    }

    pub(super) fn clear(&mut self, line: String) -> bool {
        let opened = sessions::open_in(
            self.session_data.clone(),
            &cli::Reopen::New,
            Entrypoint::Shell,
            true,
            &self.workspace,
            None,
        )
        .and_then(|mut opened| {
            opened.recorder.protect(self.conversation.credential_mask());
            opened
                .recorder
                .bind_recipient(self.conversation.recipient(true).as_deref());
            opened.recorder.checkpoint_command(&line)?;
            Ok(opened)
        });
        match opened {
            Ok(opened) => {
                let previous = self
                    .conversation
                    .session_kept()
                    .then(|| self.session.clone());
                view::set_max_prose_width(settings::max_prose_width(&self.workspace));
                self.session = opened.id;
                self.composer.forget_cleared(None);
                self.conversation.set_session_id(&self.session);
                self.conversation.clear(opened.recorder);
                self.clear_discovered_skills();
                self.conversation.previous = previous;
                self.conversation.command_point(line.clone(), 0);
                self.transcript.clear();
                self.transcript.push(Entry::Submitted {
                    line,
                    result: Vec::new(),
                });
                self.conversation
                    .session_start(Hook::SessionClear, &mut self.transcript);
                self.side.cleared(self.conversation.journal_path());
                self.scroll = 0;
                true
            }
            Err(error) => {
                self.transcript.push(Entry::Submitted {
                    line,
                    result: vec![format!("Couldn't clear conversation: {error}")],
                });
                false
            }
        }
    }

    /// Once the Session left the worktree of `-w`, or `/resume` opens `another`, the Workspace is
    /// the folder the shell was started in (worktree-resume-120x40.json, away-w to away-w-gone).
    fn leave_launch_worktree(&mut self, another: bool) {
        let left = self.launched_into.take_if(|launched| {
            let entered = self.conversation.worktree();
            another || entered.is_none_or(|entered| entered.path != launched.path)
        });
        if let Some(launched) = left {
            self.workspace = launched.original;
            self.trusted = profile::workspace_trusted(&self.workspace);
            self.conversation.launch_from(&self.workspace);
            if let Some(files) = &self.status_files {
                files.follow(self.trusted.then(|| self.workspace.clone()));
            }
        }
    }

    /// The folder the Session works in: the worktree it is in, or else the launch's folder.
    pub(super) fn folder(&self) -> PathBuf {
        let entered = self.conversation.worktree();
        entered.map_or_else(|| self.workspace.clone(), |entered| entered.path)
    }

    fn export(&mut self, line: String, filename: &str) {
        if filename.is_empty() {
            let mask = self.conversation.credential_mask();
            self.export = Some(export::Dialog::new(line, &self.transcript, mask));
            return;
        }
        match export::path(&self.folder(), filename) {
            Ok(path) => {
                let result = self.export_to(&path, false);
                self.finish_export(line, &path, result);
            }
            Err(error) => self.export_result(line, export::failed(&error)),
        }
    }

    pub(super) fn export_content(&self) -> String {
        let model = self.conversation.model_label();
        let mask = self.conversation.credential_mask();
        view::export(&self.shown, model.as_deref(), &self.transcript, mask)
    }

    pub(super) fn export_to(&self, path: &Path, overwrite: bool) -> io::Result<()> {
        export::save(path, &self.export_content(), overwrite)
    }

    pub(super) fn export_clipboard(
        &mut self,
        line: String,
        copy: impl FnOnce(&str) -> io::Result<()>,
    ) {
        let result = match copy(&self.export_content()) {
            Ok(()) => "Conversation copied to clipboard.".to_owned(),
            Err(error) => export::failed(&error),
        };
        self.export_result(line, result);
    }

    fn finish_export(&mut self, line: String, path: &Path, result: io::Result<()>) {
        let result = match result {
            Ok(()) => format!("Conversation exported to {}", path.display()),
            Err(error) => export::failed(&error),
        };
        self.export_result(line, result);
    }

    fn export_result(&mut self, line: String, result: String) {
        let mask = self.conversation.credential_mask();
        let line = view::export_text(&line, mask);
        let result = vec![view::export_text(&result, mask)];
        self.conversation.command(&line, &result);
        self.transcript.push(Entry::Submitted { line, result });
        self.scroll = 0;
    }

    /// The bundled /debug prompt uses this Session's log, including on subsequent invocations.
    fn debug(&mut self, invocation: Invocation, now: Instant) {
        let just_enabled = self.conversation.debug_log.is_none();
        if just_enabled {
            self.conversation.debug_log = debug_command::SessionLog::start(&self.session);
        }
        let Some(log) = &self.conversation.debug_log else {
            self.transcript.extend(
                self.composer
                    .unknown_command(invocation.typed(), &invocation.args),
            );
            return;
        };
        let body = debug_command::text(&debug_command::Prompt {
            just_enabled,
            log: &log.path,
            issue: &invocation.args,
            settings: [Source::User, Source::Project, Source::Local]
                .map(|source| settings::source_file(&self.workspace, source)),
        });
        let metadata = commands::tags(&invocation.command.name, &invocation.args);
        self.begin_submission();
        self.conversation
            .submit_command(invocation, metadata, body, now, &mut self.transcript);
    }

    /// The bundled /loop, whose instruction its arguments and the user's loop.md choose
    /// (fixtures/background/loop-120x40.json, loop-lifetime-print.json), and /batch, whose
    /// prompt depends on whether the folder the Session works in is in a git repository
    /// (batch-command-120x40.json), and /statusline (terminal/statusline-setup-120x40.json).
    fn run_bundled(&mut self, invocation: Invocation, now: Instant) {
        let body = match invocation.command.name.as_str() {
            batch::NAME => {
                let folder = self.conversation.moved_folder();
                let folder = folder.as_deref().unwrap_or(&self.workspace);
                batch::expansion(&invocation.args, files::repository_root(folder).is_some())
            }
            statusline::NAME => match safe_mode::by() {
                Some(by) => statusline::refusal(by.way_out()),
                None => statusline::prompt(&invocation.args),
            },
            _ => {
                let persistent = self.conversation.persistent_loops();
                let tasks = || self.conversation.loop_tasks();
                looping::expansion(&invocation.args, persistent, tasks)
            }
        };
        let metadata = commands::tags(&invocation.command.name, &invocation.args);
        self.begin_submission();
        self.conversation
            .submit_command(invocation, metadata, body, now, &mut self.transcript);
    }

    fn begin_submission(&mut self) {
        self.scroll = 0;
        self.housekeep();
    }

    /// Runs the housekeeping of the first submitted line, once.
    fn housekeep(&mut self) {
        if let Some(housekeeping) = self.housekeeping.take() {
            housekeeping();
        }
    }

    fn clear_discovered_skills(&mut self) {
        if let Some(skills) = &mut self.skills {
            if !skills.catalog.discovered().is_empty() {
                skills.catalog.clear_discovered();
                self.composer
                    .set_catalog(skills.catalog.clone(), Instant::now());
            }
        }
    }

    /// Replaces the catalog and reports the name changes since the previous load.
    fn refresh_skills(&mut self, fresh: Catalog, line: Option<String>, now: Instant) {
        let Some(skills) = &mut self.skills else {
            return;
        };
        let fresh = self.conversation.refresh_skills(fresh);
        let result = line.map(|line| Entry::Submitted {
            line,
            result: vec![Self::reload_result(&skills.catalog, &fresh)],
        });
        if fresh != skills.catalog {
            self.composer.set_catalog(fresh.clone(), now);
            skills.catalog = fresh;
        }
        self.transcript.extend(result);
    }

    fn reload_result(old: &Catalog, fresh: &Catalog) -> String {
        let old = old.reloadable_prompts();
        let new = fresh.reloadable_prompts();
        let count: usize = new.values().sum();
        let added: usize = new
            .iter()
            .filter(|(name, _)| !old.contains_key(*name))
            .map(|(_, count)| count)
            .sum();
        let removed: usize = old
            .iter()
            .filter(|(name, _)| !new.contains_key(*name))
            .map(|(_, count)| count)
            .sum();
        let changes = match (added, removed) {
            (0, 0) if safe_mode::on() => {
                "none added or removed; custom skills are disabled in safe mode".to_owned()
            }
            (0, 0) => "none added or removed".to_owned(),
            (added, 0) => format!("{added} added"),
            (0, removed) => format!("{removed} removed"),
            (added, removed) => format!("{added} added, {removed} removed"),
        };
        let noun = if count == 1 { "skill" } else { "skills" };
        format!("Reloaded skills: {count} {noun} available ({changes}).")
    }

    fn scroll_transcript(&mut self, action: &str, width: usize, height: usize) {
        let (_, frame) = self.frame(None, width, height);
        let Some((rows, limit)) = frame.scroll_bounds(width, height) else {
            return;
        };
        let offset = limit - frame.scroll_start(limit);
        // A full page keeps one row of overlap (transcript-keys-120x40.json).
        let full = rows.saturating_sub(1);
        // The page actions move as PageUp and PageDown do, also when bound to other keys
        // (chunk-7efwbsvy.js `IB`; scroll-bindings-120x40.json, bound-fs).
        let page = (rows / 2).max(1);
        let offset = match action {
            "scroll:top" => limit,
            "scroll:bottom" => 0,
            "scroll:lineUp" => offset.saturating_add(1).min(limit),
            "scroll:lineDown" => offset.saturating_sub(1),
            "scroll:halfPageUp" => offset.saturating_add(rows / 2).min(limit),
            "scroll:halfPageDown" => offset.saturating_sub(rows / 2),
            "scroll:fullPageUp" => offset.saturating_add(full).min(limit),
            "scroll:fullPageDown" => offset.saturating_sub(full),
            "scroll:pageUp" => offset.saturating_add(page).min(limit),
            "scroll:pageDown" => offset.saturating_sub(page),
            _ => offset,
        };
        self.set_scroll(offset, limit);
    }

    fn set_scroll(&mut self, offset: usize, limit: usize) {
        let entries = self
            .anchor
            .filter(|_| self.scroll > 0)
            .map_or_else(|| self.entry_count(), |anchor| anchor.entries);
        self.scroll = offset;
        self.anchor = (offset > 0 && !self.conversation.detailed()).then_some(view::ScrollAnchor {
            first: limit - offset,
            entries,
        });
    }

    /// How many entries the transcript has, or the viewed sub-agent's conversation in its place.
    fn entry_count(&self) -> usize {
        match self.conversation.viewed_agent() {
            Some(_) => self.conversation.agent_entries(false).len(),
            None => self.transcript.len(),
        }
    }

    /// PageUp and PageDown move the fullscreen transcript by half its rows, PageUp no further
    /// than its top; Ctrl+End goes back to its bottom (fixtures/terminal/reply-rendering-120x40.json,
    /// reply-rendering-80x24.json and three-prompts-120x40.json).
    fn page(&mut self, key: Key, read: Instant, width: usize, height: usize) -> bool {
        let (_, frame) = self.frame(None, width, height);
        // While /scroll-speed is open the wheel scrolls the transcript above it.
        let panel = frame.panel.is_some() && frame.scroll_test.is_none();
        let Some((rows, limit)) = frame.scroll_bounds(width, height) else {
            let across = self.panel_width(width);
            let Some(full) = self.conversation.list_rows(across, self.composer.classic) else {
                return false;
            };
            let limit = full.len().saturating_sub(height);
            let visible = frame.panel.as_deref().unwrap_or_default();
            if limit == 0 || (self.list_start.is_none() && full == visible) {
                return false;
            }
            let first = self.list_start.unwrap_or_else(|| {
                let focus =
                    |rows: &[String]| rows.iter().position(|s| s.contains('❯')).unwrap_or(0);
                focus(&full).saturating_sub(focus(visible))
            });
            self.list_start = key.scroll(first, height, limit);
            return true;
        };
        // The classic renderer has no transcript view to page: its keys leave the fullscreen
        // view's offset alone (fixtures/terminal/scroll-bindings-120x40.json, switch).
        if self.composer.classic && !panel {
            return false;
        }
        let start = frame.scroll_start(limit);
        // A notch moves the rows the wheel's speed and acceleration give
        // (fixtures/terminal/wheel-scroll-120x40.json).
        let moved = match key {
            Key::WheelUp | Key::WheelDown if !panel => {
                process::report_wheel_read(read);
                let rows = self.conversation.wheel.rows(key == Key::WheelUp, read);
                Some(if key == Key::WheelUp {
                    start.min(limit).saturating_sub(rows)
                } else {
                    start.saturating_add(rows).min(limit)
                })
            }
            _ => key.scroll(start, rows, limit),
        };
        let offset = limit - moved.unwrap_or(limit);
        if panel {
            self.panel_scroll = offset;
        } else {
            self.set_scroll(offset, limit);
        }
        true
    }

    /// Takes the running Turn's events at `now`, reporting whether any were taken. Once nothing
    /// the user sent waits, a background Session tells of the work that ended with its shell, and
    /// a Cron job that came due runs.
    pub(super) fn tick(&mut self, now: Instant) -> bool {
        let took = self.poll(now, false);
        self.drain_queue(now);
        let told = self.tell_ended(now);
        let fired = self.fire_scheduled(now);
        self.conversation.count_running(&mut self.transcript);
        fired || told || took
    }

    /// Tells of ended work ([`Conversation::tell_ended`]), but not before what the user queued,
    /// unless that queue is paused.
    fn tell_ended(&mut self, now: Instant) -> bool {
        let queued = !self.queue.is_empty() && !self.conversation.queue_paused;
        if queued || !self.can_send() {
            return false;
        }
        let told = self.conversation.tell_ended(now, &mut self.transcript);
        if told {
            self.composer.cancel_chord();
        }
        told
    }

    /// Runs a due Cron job, but not before what the user queued, unless that queue is paused, nor
    /// while the skill the user named is still read, whose Turn starts when it was.
    fn fire_scheduled(&mut self, now: Instant) -> bool {
        let queued = !self.queue.is_empty() && !self.conversation.queue_paused;
        if queued || self.checking_skills() {
            return false;
        }
        let fired = self.conversation.fire_scheduled(now, &mut self.transcript);
        if fired {
            self.composer.cancel_chord();
        }
        fired
    }

    pub(super) fn poll(&mut self, now: Instant, input_pending: bool) -> bool {
        self.links.expire(now);
        self.expire_results(now);
        let expired = !input_pending && self.cancellation.expire(now);
        let running = self.conversation.turn_running();
        if let Some(done) = self.conversation.poll_stop(
            now,
            &mut self.transcript,
            &mut self.queue,
            &mut self.composer,
        ) {
            self.composer.cancel_chord();
            // The event loop waits for no longer than these ask it to.
            self.poll_diff();
            return done;
        }
        let viewed = self.conversation.viewed_agent().map(str::to_owned);
        self.conversation.set_classic(self.composer.classic);
        let took =
            self.conversation
                .poll(now, &mut self.transcript, &mut self.queue, input_pending)
                || expired;
        for at in self.conversation.take_inserted() {
            // While a sub-agent is viewed, what clicks opened and the scroll position are its own.
            if viewed.is_none() {
                self.expanded.insert(at);
                if let Some(anchor) = &mut self.anchor {
                    anchor.entries += usize::from(at < anchor.entries);
                }
            }
        }
        // The export dialog keeps its keys: a question about another Provider waits for it.
        let asks = self.export.is_none() && self.conversation.poll_release(now, input_pending);
        let took = took || asks;
        // What the viewed sub-agent did since the last frame, or that its view closed.
        let took = self.follow_agent_view(viewed.as_deref()) || took;
        if let Some(mut draft) = self.conversation.blocked_draft.take() {
            if !self.composer.draft().is_empty() {
                draft = draft::Draft::join(&[draft, self.composer.draft().clone()]);
            }
            self.composer.restore(draft, None);
        }
        if let Some(prompt) = self.conversation.restored_prompt.take() {
            self.composer.restore_prompt(&prompt);
            self.scroll = 0;
        }
        if let Some(command) = self.conversation.restored_shell.take() {
            self.composer.restore_shell(&command);
            self.scroll = 0;
        }
        self.tick_agents();
        self.tick_skills(now);
        self.poll_diff();
        // The /powerup panel waits for its own chords (list-bindings-120x40.json).
        let panel_chord = self.conversation.powerup_open();
        if (self.conversation.modal() && !panel_chord)
            || running != self.conversation.turn_running()
        {
            self.composer.cancel_chord();
        }
        took
    }

    /// Enters the oldest line the person replied from the agent view as one typed here
    /// (agent-view-leaving-120x40.json, `commands-idle` and `commands-busy`). It waits while
    /// something else has the keys, since a command could take the place of a question.
    fn enter_reply(&mut self, now: Instant) -> Option<Vec<Effect>> {
        if self.export.is_some() || self.conversation.modal() || self.composer.searching() {
            return None;
        }
        let reply = self.conversation.take_reply()?;
        Some(self.reply(&reply, now))
    }

    pub(super) fn reply(&mut self, reply: &str, now: Instant) -> Vec<Effect> {
        self.composer.has_session_store = self.session_data.is_some();
        // A prompt is the Session's, also while the view of a teammate is open here.
        let (prompts, effects): (Vec<_>, Vec<_>) = (self.composer.entered(reply, now).into_iter())
            .partition(|effect| matches!(effect, Effect::Submit(_)));
        self.queue.extend(prompts);
        self.composer_effects(effects, false, false, now)
    }

    /// Whether Up has something to take back from the queue.
    pub(super) fn has_prompts(&self) -> bool {
        self.queue
            .iter()
            .any(|effect| matches!(effect, Effect::Submit(_) | Effect::SubmitCommand(_)))
    }

    /// Takes the waiting prompts back into the draft, and with them the commands that start a
    /// Turn (fixtures/background/batch-command-120x40.json, busy-up and busy-up-both).
    fn recall_waiting(&mut self) {
        let queue = &mut self.queue;
        let mut prompts = Vec::new();
        queue.retain_mut(|effect| match effect {
            Effect::Submit(line) => {
                prompts.push(std::mem::take(line));
                false
            }
            Effect::SubmitCommand(invocation) => {
                prompts.push(invocation.line.as_str().into());
                false
            }
            _ => true,
        });
        if !prompts.is_empty() {
            self.conversation.recalled_prompts();
            self.conversation.queue_paused = false;
            self.composer.take_back(&prompts);
        }
    }

    /// The @ list offers the agents the last prompt took up ([`Conversation::submit`]).
    fn tick_agents(&mut self) {
        if let Some(agents) = self.conversation.take_fresh_agents() {
            self.composer.set_agents(agents);
        }
    }

    fn tick_skills(&mut self, now: Instant) {
        while let Some(update) = self.skills.as_mut().and_then(Skills::update) {
            match update {
                Update::Catalog(fresh, line) => self.refresh_skills(fresh, line, now),
                Update::Checked {
                    invocation,
                    transfer,
                    expanded,
                } => {
                    if transfer {
                        self.conversation.answer_command_transfer(expanded.is_ok());
                    }
                    match expanded {
                        Ok((metadata, body)) => {
                            self.begin_submission();
                            self.conversation.submit_command(
                                invocation,
                                metadata,
                                body,
                                now,
                                &mut self.transcript,
                            );
                        }
                        Err(CommandRefusal::Missing) => {
                            self.transcript.extend(
                                self.composer
                                    .unknown_command(invocation.typed(), &invocation.args),
                            );
                        }
                        Err(CommandRefusal::Replaced) => {
                            self.transcript.extend(Composer::replaced_command(
                                invocation.typed(),
                                &invocation.args,
                            ));
                        }
                    }
                }
            }
        }
    }

    /// The shell's ending when the user exits: status 0, and how to resume the Session once its
    /// journal keeps it, on a screen `columns` wide; a Session that kept nothing gets no hint
    /// (fixtures/terminal/exit-paths.json).
    pub(super) fn exit(&self, columns: usize) -> Ending {
        self.ending(self.conversation.own_worktree(), columns)
    }

    fn ending(&self, worktree: Option<String>, columns: usize) -> Ending {
        let (session, flags) = (&self.session, &self.resume_flags);
        Ending {
            message: match self.conversation.session_kept() {
                true => resume_hint(session, flags, worktree.as_deref(), columns),
                false => Vec::new(),
            },
            ..quit(0)
        }
    }

    /// Asks about the work that ends with the shell, `typed` being the line of the command that
    /// ends it. Whether there is any to ask about.
    fn ask_exit(&mut self, typed: Option<String>) -> bool {
        let by_command = typed.is_some();
        // Typed while something runs, the command leaves no line
        // (exit-dialog-kinds-120x40.json, busy-slash-stay, compacting and classic-busy).
        let line = typed.filter(|_| !self.conversation.busy());
        let (asked, printed) = match (self.composer.classic, by_command) {
            // The classic renderer prints the command above the question.
            (true, _) => (Asked::Classic, line.clone()),
            (_, true) => (Asked::ByCommand, None),
            (_, false) => (Asked::ByKey, None),
        };
        let asks = self.conversation.ask_background_exit(asked, line);
        let result = Vec::new();
        let printed = printed.map(|line| Entry::Submitted { line, result });
        self.transcript.extend(printed.filter(|_| asks));
        asks
    }

    /// The ending once the service answered a handoff: under the block of the Session it holds or
    /// as the agent view, or with the reason under the resume hint where the person had chosen to
    /// exit (fixtures/background/exit-dialog-kinds-120x40.json, fail-daemon).
    pub(super) fn handed_off(&self, answer: HandedOff, columns: usize) -> Ending {
        match answer {
            HandedOff::Block(block) => Ending {
                block: Some(block),
                ..quit(0)
            },
            HandedOff::View(short) => Ending {
                agents: Some(short),
                ..quit(0)
            },
            HandedOff::Failed(reason) => {
                let mut ending = self.exit(columns);
                ending.message.push(reason);
                ending
            }
        }
    }

    /// The ending when the person leaves, `typed` being the line of the command that said so.
    /// There is none while the shell asks about the work that ends with it, or what becomes of
    /// the Session's worktree (fixtures/background/worktree-shell-120x40.json). A background
    /// Session leaves its worktree to its job.
    pub(super) fn leave(&mut self, typed: Option<String>, columns: usize) -> Option<Ending> {
        let ending = self.exit(columns);
        let worktree = self.conversation.worktree();
        let Some(session) = worktree.filter(|_| !self.conversation.hosted) else {
            let asks = !self.conversation.hosted && self.ask_exit(typed);
            return (!asks).then_some(ending);
        };
        let parting = if self.conversation.worktree_exit_open() {
            // Ctrl+C twice at the question ends the shell without an answer: the worktree stays
            // locked and the Session in it (worktree-resume-120x40.json, ctrlc).
            let Some(answer) = self.conversation.worktree_answer() else {
                return Some(ending);
            };
            answer
        } else {
            let see = || (self.see_worktree)(&session);
            let named = self.conversation.session_name.as_deref();
            match worktree::leaving::leaving(&session, see, named) {
                Leaving::Left => Parting::Left,
                Leaving::Gone => Parting::Gone,
                Leaving::Remove(standing) => Parting::Removed {
                    told: Some(standing),
                    asked: false,
                },
                Leaving::Ask(question) => {
                    let classic = self.composer.classic;
                    let upper = typed.is_some() && !classic;
                    // The classic renderer prints the command above the question.
                    let (printed, typed) = match classic {
                        true => (typed, None),
                        false => (None, typed),
                    };
                    let result = Vec::new();
                    let printed = printed.map(|line| Entry::Submitted { line, result });
                    self.transcript.extend(printed);
                    let dialog = worktree_exit::Dialog::open(question, typed, upper);
                    self.conversation.ask_worktree_exit(dialog);
                    return None;
                }
            }
        };
        // The Session is in no worktree from now on (kept, w, path).
        self.conversation.end_stay();
        let ending = match &parting {
            Parting::Removed { .. } => self.ending(None, columns),
            _ => ending,
        };
        Some(Ending {
            worktree: Some((session, parting)),
            ..ending
        })
    }

    pub(super) fn input_step<T>(
        &mut self,
        now: Instant,
        dispatch: impl FnOnce(&mut Self) -> T,
    ) -> T {
        // A key belongs to the pending screen that was drawn before next().
        if self.conversation.rewind_open() && self.conversation.busy() {
            let effects = dispatch(self);
            self.tick(now);
            effects
        } else {
            // Poll before the key, but leave waiting prompts until the whole read is handled.
            self.poll(now, true);
            dispatch(self)
        }
    }

    /// [`Conversation::history_frame`], but for a question that the screen-reader mode asks with y
    /// and n: its prompt refuses early keys and pastes itself, where the consent read drops them
    /// unseen (fixtures/terminal/screen-reader-yes-no-120x40.json, switch-window and
    /// switch-paste).
    fn history_frame(&self) -> Option<PromptFrame> {
        let prompted = self.reader.is_some() && self.conversation.yes_no().is_some();
        self.conversation.history_frame().filter(|_| !prompted)
    }

    pub(super) fn console_input(
        &mut self,
        console: &Console,
        input: Input,
        now: Instant,
        width: usize,
        height: usize,
    ) -> Vec<Effect> {
        let cancel = input.cancels();
        let earlier = console.before_prompt().then_some(console.input_frame);
        self.conversation.read_late = console.read_late;
        if let Some(at) = console.lost {
            self.conversation.key_went_past(at);
        }
        if !cancel
            && self.conversation.rewind_open()
            && !(self.conversation).route_input(&input, earlier, console.last_read)
        {
            return Vec::new();
        }
        if let Some(frame) = self.history_frame() {
            if !cancel
                && (console.before_prompt()
                    || frame == PromptFrame::Pending
                    || (frame == PromptFrame::Clipped && !input.paging()))
            {
                (self.conversation).input_went_past(&input, console.read_by());
                return Vec::new();
            }
        }
        self.composer.key_read = Some(console.last_read);
        let at = if input == Input::Key(Key::CtrlC) {
            console.last_read
        } else {
            now
        };
        // A wheel turned over a panel moves its rows before a click of the same read.
        let reports = matches!(input, Input::Key(Key::Mouse(_)))
            || input.paging() && self.conversation.panel_open();
        if console.queued() && reports && self.expanded.batch.is_none() {
            let opened = self.expanded.opened().to_vec();
            self.expanded.batch = Some((opened, self.scroll, self.panel_scroll));
        }
        if matches!(input, Input::Key(Key::WheelUp | Key::WheelDown)) {
            self.side.pointer = console.wheel().or(self.side.pointer);
        }
        let effects = self.take_console_input(earlier, console.typing(), input, at, width, height);
        if console.read_complete() {
            self.conversation.finish_move(AfterMove::Continue);
            self.tick(now);
        }
        effects
    }

    pub(super) fn take_console_input(
        &mut self,
        before_prompt: Option<u64>,
        typing: bool,
        input: Input,
        now: Instant,
        width: usize,
        height: usize,
    ) -> Vec<Effect> {
        self.composer.set_typing(typing);
        self.read_input(before_prompt, input, now, width, height)
    }

    /// Ownership of prompt input transfers only after the writer has published
    /// the frame. A queued batch can postpone the transfer.
    pub(super) fn publish_prompt(
        &mut self,
        publish: impl FnOnce(&mut Self) -> io::Result<Option<u64>>,
    ) -> io::Result<()> {
        if let Some(frame) = publish(self)? {
            // The reader can have written only the cursor park, or still be holding the
            // previous frame. Keep routing earlier keys to the composer until the redraw.
            if self
                .reader
                .as_ref()
                .is_some_and(|state| state.deadline.is_some())
            {
                return Ok(());
            }
            self.conversation.drawn_at(frame, Instant::now());
        }
        Ok(())
    }

    pub(super) fn draw_prompt(
        &mut self,
        console: &mut Console,
        drawing: &mut Drawing<impl Backend<Error = io::Error>>,
    ) -> io::Result<()> {
        if let Some(previous) = self.history_frame() {
            console.cancel_prompt_wait();
            if console.take_resize() {
                drawing.invalidate()?;
            }
            let last_size = drawing.shown.as_ref().map(|shown| shown.size);
            self.draw(drawing)?;
            let shown = drawing.shown.as_ref().unwrap();
            let (width, height) = shown.size;
            // Classic leaves the cursor on a blank line below the panel.
            let spare = usize::from(matches!(drawing.screen, Screen::Classic(_)));
            let fits = shown
                .panel
                .as_ref()
                .is_some_and(|rows| history_fits(rows, width, height.saturating_sub(spare)));
            let frame = if fits {
                PromptFrame::Visible
            } else {
                PromptFrame::Clipped
            };
            if previous != frame || last_size != Some(shown.size) {
                console.history_frame()?;
                self.conversation.prompt_frame(frame);
            }
            console.history_clicks = self.conversation.takes_clicks();
            self.conversation.dialog_drawn(Instant::now());
        } else {
            let first = self.conversation.prompt_shown() == Some(false);
            self.publish_prompt(|shell| {
                console
                    .redraw_prompt(first, || {
                        // A covering panel may have opened and closed within one batch.
                        drawing.shown = None;
                        shell.draw(drawing).map(|_| ())
                    })
                    .map(|drawn| drawn.then_some(console.frame))
            })?;
        }
        Ok(())
    }

    /// Draw and handle one event. The outer loop applies effects that need
    /// the real console or persistent state.
    pub(super) fn read_effects(
        &mut self,
        console: &mut Console,
        drawing: &mut Drawing<impl Backend<Error = io::Error>>,
        first: &mut bool,
    ) -> io::Result<Option<(usize, Vec<Effect>)>> {
        if let Some((at, _)) = console.dialog_interrupt.take() {
            if self.composer.interrupt(at, true) {
                return Ok(Some((drawing.size()?.0, vec![Effect::Exit])));
            }
        }
        let draft = self.composer.draft();
        self.spelling.set_active(!self.composer.shell_mode());
        self.spelling.follow(
            &draft.text(),
            draft.cursor(),
            &draft.paste_spans(),
            Instant::now(),
        );
        // Keys read in one batch, such as text typed in one write, are drawn once, after the
        // last: the menu a '/' would open is not drawn for a whole command line, and a
        // permission prompt the Turn opens during the batch takes none of its keys.
        let now = Instant::now();
        self.follow_draft(now);
        self.conversation.show_waiting_prompt(now);
        self.conversation.question_bindings(&mut self.composer);
        if self.conversation.modal() {
            if !self.conversation.powerup_open() {
                self.composer.cancel_chord();
            }
        } else if console.take_resize() {
            self.composer.cancel_chord();
        }
        if self.export.is_none()
            && (self.conversation.undrawn_prompt() || self.history_frame().is_some())
        {
            self.draw_prompt(console, drawing)?;
            if self.history_frame().is_some() {
                *first = false;
            }
        } else {
            console.cancel_prompt_wait();
            if *first || !console.queued() {
                if self.draw(drawing)? {
                    console.progress_drawn()?;
                }
                self.conversation.dialog_drawn(Instant::now());
                if *first {
                    console.first_frame()?;
                    *first = false;
                }
            }
        }
        if let Some(registration) = &mut self.registration {
            if let Some(name) = self.conversation.take_job_name() {
                registration.rename(&name);
            }
            let asking = self.conversation.asking();
            registration.update(self.conversation.busy(), asking, &self.session);
            if let Some(folder) = self.conversation.moved_folder() {
                registration.moved_to(&folder);
            }
            self.conversation.note_restarted();
            self.conversation.note_mode(Instant::now());
            self.conversation.note_wake_up(Instant::now());
            self.conversation.note_carried(Instant::now());
        }
        // After the frame: the title follows the Session's name and the running Turn.
        if let Some(status) = &mut self.status {
            let name = self.conversation.session_title.as_deref();
            let now = Instant::now();
            status.update(
                name.unwrap_or(view::PRODUCT),
                self.conversation.busy(),
                self.conversation.asking(),
                self.conversation.asks_in_view(now),
                now,
            )?;
        }
        let deadline = [
            self.composer.deadline(),
            self.cancellation.deadline(),
            self.conversation.deadline(Instant::now()),
            self.departure_due(),
            self.status.as_ref().and_then(terminal::Status::deadline),
            self.status_line.as_ref().and_then(StatusLine::deadline),
            self.reader.as_ref().and_then(|reader| reader.deadline),
            self.subagent_line.as_ref().and_then(SubagentLine::deadline),
            self.spelling.deadline(Instant::now()),
            self.links.deadline(),
            self.expanded.deadline(),
            self.diff_deadline(Instant::now()),
        ]
        .into_iter()
        .flatten()
        .min();
        // A batch of mouse reports ends with its read, also when the read's last inputs were
        // dropped or taken before they reached the console's handler.
        if !console.queued() {
            self.expanded.batch = None;
            self.read_size = None;
        }
        let event = self.boot.next(console, deadline)?;
        let now = Instant::now();
        // The keys that a consent panel drops do not come here.
        if self.conversation.history_frame().is_some() {
            self.conversation.last_key = Some(console.read_by());
        }
        // A lone ESC can still cancel the summary, even if a wake or an
        // earlier key in the same read reaches us before the hold expires.
        let defer_summary = self.conversation.rewind_open()
            && self.conversation.operation_pending()
            && !self.conversation.undrawn_prompt()
            && console.holding_escape();
        if !defer_summary && !matches!(event, Some(Event::Input(_))) {
            if console.read_complete() {
                self.tick(now);
            } else {
                self.poll(now, true);
            }
        }
        match event {
            None => self.composer.expire(now),
            Some(Event::Resize) => {
                self.composer.cancel_chord();
                if self.history_frame().is_some() {
                    drawing.invalidate()?;
                } else {
                    drawing.shown = None;
                }
                self.conversation.resized();
                self.conversation.turn_redrawn(now);
            }
            Some(Event::Input(input)) => {
                let escape_for_turn = self.conversation.turn_running()
                    && !self.conversation.modal()
                    && !self.composer.list_open()
                    && !self.composer.shortcuts
                    && self.export.is_none()
                    && !self.composer.vim_editing()
                    && input == Input::Key(Key::Esc);
                let dispatch = |shell: &mut Self| {
                    if escape_for_turn && !shell.conversation.turn_running() {
                        shell.drain_queue(now);
                        return Ok(None);
                    }
                    // A dialog's key acts on the size the screen has now.
                    let known = shell
                        .read_size
                        .take()
                        .filter(|_| !shell.conversation.modal() && shell.history_frame().is_none());
                    let (width, height) = match known {
                        Some(size) => size,
                        None => drawing.size()?,
                    };
                    shell.read_size = console.queued().then_some((width, height));
                    if !input.cancels()
                        && shell.history_frame().is_some()
                        && (console.take_resize()
                            || drawing.shown.as_ref().map(|s| s.size) != Some((width, height)))
                    {
                        (shell.conversation).input_went_past(&input, console.read_by());
                        drawing.invalidate()?;
                        return Ok(None);
                    }
                    let effects = shell.console_input(console, input, now, width, height);
                    if shell.history_frame().is_none() {
                        console.end_history();
                    }
                    Ok(Some((width, effects)))
                };
                return if defer_summary {
                    dispatch(self)
                } else {
                    self.input_step(now, dispatch)
                };
            }
        }
        Ok(None)
    }

    /// Runs the composer until it exits.
    #[expect(
        clippy::cognitive_complexity,
        reason = "Prepares the whole shell once, from its screen, status line and watched files to its settings, spelling, wheel and history, then runs its loop, which draws, waits and carries out each effect until an exit or a hand-off."
    )]
    pub(super) fn run(
        &mut self,
        console: &mut Console,
        renderer: Renderer,
        picked: bool,
        mut initial_prompt: Option<String>,
    ) -> io::Result<Ending> {
        // The offer of a trial of the fullscreen renderer is forced by its variable only: Ryuzi has
        // no hosted flag that offers it otherwise (fixtures/terminal/fullscreen-offer-120x40.json).
        // Its impression is counted as it opens.
        let forced = std::env::var("RYUZI_FORCE_FULLSCREEN_UPSELL").ok();
        if renderer::offers_fullscreen(forced.as_deref()) {
            count_offer(renderer::seen_after_impression);
            self.conversation.offer_fullscreen();
        }
        let mut drawing = self.open(console, renderer, None)?;
        // On launch the restored entries have never been printed on the classic
        // screen. Switching renderers later keeps the current transcript position.
        self.transcript.print_to(0);
        let mut first = picked;
        // Before the settings are read, so that no change falls in between.
        let files = status_line::Files::watch(self.workspace.clone(), console.waker());
        self.status_files = Some(files);
        let terminal_settings = settings::terminal_settings(&self.workspace);
        // Shell::run starts only after the Workspace trust dialog has been accepted.
        self.composer.keybindings =
            profile::data_dir().map(|dir| Profile::open(dir.join("keybindings.json")));
        self.status_line = terminal_settings.status_line.map(StatusLine::new);
        let kept = (self.skills.as_ref())
            .and_then(|s| super::workflow_warning::take_names(s.catalog.kept_from_workflows()));
        self.workflow_warnings = (super::workflow_warning::take(&self.workspace).into_iter())
            .chain(kept)
            .collect();
        self.subagent_line = terminal_settings
            .subagent_status_line
            .map(SubagentLine::new);
        self.spelling = Spelling::new(&settings::spellcheck());
        self.conversation.title_from_rename = terminal_settings.title_from_rename;
        // A value in a settings file's env wins over the shell's, as the reference applies those
        // values over its environment (fixtures/terminal/wheel-scroll-120x40.json, persisted).
        self.conversation.wheel = Wheel::here(
            settings::settings_variable(&self.workspace, wheel::VARIABLE)
                .or_else(|| std::env::var(wheel::VARIABLE).ok()),
            terminal_settings.wheel_acceleration,
        );
        self.status = Some(terminal::Status::start(
            terminal_settings.progress_bar,
            &self.workspace,
        )?);
        // The history file's shell commands complete a shell draft
        // (fixtures/terminal/composer-shell-tab-and-silent-120x40.json, tab).
        self.composer
            .set_shell_commands(history::shell_commands(&self.workspace));
        loop {
            let rewinding = self.conversation.rewind_open();
            let input = if let Some(prompt) = initial_prompt.take() {
                let (width, height) = drawing.size()?;
                self.composer.restore_prompt(&prompt);
                let effects =
                    self.read_input(None, Input::Key(Key::Enter), Instant::now(), width, height);
                Some((width, effects))
            } else if let Some(effects) = self.enter_reply(Instant::now()) {
                Some((drawing.size()?.0, effects))
            } else {
                self.read_effects(console, &mut drawing, &mut first)?
            };
            if let Some((width, effects)) = input {
                let mut typed = None;
                for effect in effects {
                    match effect {
                        Effect::History(text) => {
                            typed = Some(text.text());
                            let _ = history::append(
                                &text.text(),
                                text.pastes(),
                                &self.workspace,
                                &self.session,
                            );
                        }
                        Effect::BackslashReturn => {
                            let _ = profile::record_backslash_return();
                        }
                        Effect::Exit => {
                            let command = typed.take();
                            if let Some(ending) = self.leave(command.clone(), width) {
                                if let Some((_, parting)) = &ending.worktree {
                                    self.clear_classic(&mut drawing, command)?;
                                    if matches!(parting, Parting::Removed { .. }) {
                                        self.conversation.leave_work();
                                    }
                                }
                                return Ok(ending);
                            }
                        }
                        Effect::Keybindings(line) => {
                            let result = match &mut self.composer.keybindings {
                                Some(file) => file.edit(|path| editor::open(console, path)),
                                None => {
                                    vec!["Couldn't open keybindings.json: no profile directory"
                                        .into()]
                                }
                            };
                            self.transcript.push(Entry::Submitted { line, result });
                            self.scroll = 0;
                            drawing.invalidate()?;
                        }
                        // A queued Ctrl+C retained across the editor handoff is no
                        // longer a cancel when rebound to chat:externalEditor.
                        Effect::EditDraft if console.before_cutoff() => continue,
                        Effect::EditDraft if self.conversation.edit_other(console) => {
                            drawing.invalidate()?
                        }
                        Effect::EditDraft
                        | Effect::EditPlan
                        | Effect::EditScript
                        | Effect::Clear(_)
                        | Effect::Resume(_)
                        | Effect::Redraw
                        | Effect::ForceRedraw => {
                            let force_redraw = effect == Effect::ForceRedraw;
                            if force_redraw {
                                drawing.invalidate()?;
                            }
                            if effect == Effect::EditDraft {
                                let text = self.composer.draft().text();
                                let result = editor::edit_draft(console, &text);
                                self.composer.edited(result, Instant::now());
                                drawing.invalidate()?;
                            } else if effect == Effect::EditPlan {
                                let Some(dialog) = self.conversation.plan_dialog() else {
                                    continue;
                                };
                                let Some(path) = dialog.editor_path() else {
                                    continue;
                                };
                                let result = editor::edit(console, path);
                                dialog.edited(result, Instant::now());
                                drawing.invalidate()?;
                            } else if effect == Effect::EditScript {
                                let Some(script) = self.conversation.reviewed_script() else {
                                    continue;
                                };
                                let script = script.to_owned();
                                match editor::edit_script(console, &script) {
                                    Ok(edited) => self.conversation.script_edited(&edited),
                                    Err(why) => self.transcript.push(Entry::Notice(why)),
                                }
                                drawing.invalidate()?;
                            } else if let Effect::Resume(source) = effect {
                                let picker = !matches!(source, Resume::Previous(_));
                                let switched = self.resume(source, console, &mut drawing)?;
                                drawing.shown = None;
                                first = picker || !switched;
                                if picker && matches!(drawing.screen, Screen::Fullscreen(_)) {
                                    self.composer.post_effort(None);
                                }
                                if !switched {
                                    continue;
                                }
                            } else if let Effect::Clear(line) = effect {
                                if !self.clear(line) {
                                    continue;
                                }
                            }
                            drawing.shown = None;
                            if matches!(drawing.screen, Screen::Classic(_)) {
                                // Classic redraw keys repaint from home without erasing the screen.
                                if force_redraw {
                                    terminal::write("\x1b[H")?;
                                } else {
                                    terminal::write("\x1b[2J\x1b[H")?;
                                }
                                drawing = self.open(console, Renderer::Classic, drawing.message)?;
                                self.transcript.print_to(0);
                            }
                        }
                        Effect::Switch(target, command) => {
                            drawing = self.switch(console, drawing, target, &command)?;
                        }
                        Effect::TryFullscreen => drawing = self.try_fullscreen(console, drawing)?,
                        // The shell's own effects were taken in `input`.
                        Effect::Transcript(_)
                        | Effect::Submit(_)
                        | Effect::Shell(_)
                        | Effect::Effort { .. }
                        | Effect::Compact { .. }
                        | Effect::Context { .. }
                        | Effect::Memory
                        | Effect::Theme
                        | Effect::ScrollSpeed
                        | Effect::Help(..)
                        | Effect::Usage
                        | Effect::Status
                        | Effect::PluginPanel(_)
                        | Effect::Hooks
                        | Effect::Tasks
                        | Effect::Workflows
                        | Effect::Diff(_)
                        | Effect::ListAgents(_)
                        | Effect::Subtask { .. }
                        | Effect::Background { .. }
                        | Effect::Stop(_)
                        | Effect::Mcp
                        | Effect::Powerup
                        | Effect::SkillPanel(_)
                        | Effect::Rewind
                        | Effect::Rename(..)
                        | Effect::Color { .. }
                        | Effect::Export { .. }
                        | Effect::SubmitCommand(_)
                        | Effect::ReloadSkills(_)
                        | Effect::Login { .. }
                        | Effect::Logout { .. }
                        | Effect::Model { .. }
                        | Effect::Permissions { .. }
                        | Effect::Focus(_)
                        | Effect::TerminalSetup(_)
                        | Effect::AddDirectory { .. } => {}
                    }
                }
            }
            // A completed summary or compaction replaces rows already printed above the inline
            // frame.
            let compacted = self.conversation.take_reprint();
            if (compacted || rewinding && self.conversation.summary_notice.is_some())
                && matches!(drawing.screen, Screen::Classic(_))
            {
                terminal::write("\x1b[2J\x1b[H")?;
                drawing = self.open(console, Renderer::Classic, drawing.message)?;
                self.transcript.print_to(0);
            }
            // Such as the @ list's notice that its index could not be read.
            self.transcript.extend(self.composer.take_notices());
            if let Some(answer) = self.departed(Instant::now()) {
                return Ok(self.handed_off(answer, drawing.size()?.0));
            }
        }
    }

    /// Takes the frame of the classic renderer off the main screen as a person leaves a worktree:
    /// the answered question, or the composer with the `command` that asked nothing, which stays
    /// in its place (worktree-shell-120x40.json, classic-dirty-keep and classic-w-clean). The
    /// cursor is on the row below the command then.
    fn clear_classic(&self, drawing: &mut Drawing, command: Option<String>) -> io::Result<()> {
        let Screen::Classic(drawn) = &mut drawing.screen else {
            return Ok(());
        };
        let (width, height) = size()?;
        let (_, frame) = self.frame(drawing.message, width, height);
        let mut held = self.release_held(&frame, width);
        if self.conversation.worktree_exit_open() {
            rewrite_inline(drawn, &held, &[])?;
        } else if let Some(command) = command {
            held.extend(view::echo(&command));
            rewrite_inline(drawn, &held, &[])?;
        } else {
            return Ok(());
        }
        terminal::write("\x1b[A")
    }

    /// Opens `renderer`: the alternate screen for the fullscreen one, after recording this
    /// launch in the boot record; the header printed on the main screen for the classic one. What
    /// the classic renderer has printed stays noted until a fullscreen drawing takes its place: a
    /// trial that fails goes back to it.
    fn open(
        &mut self,
        console: &mut Console,
        renderer: Renderer,
        message: Option<&'static str>,
    ) -> io::Result<Drawing> {
        if let Some(reader) = &self.reader {
            // The banner is the first line; the frame waits below it for the startup quiet
            // (fixtures/terminal/screen-reader-120x40.json, firstWritten).
            console.start_inline()?;
            terminal::write(&format!(
                "\x1b[?25h{}
",
                reader.settings.banner()
            ))?;
            let writer = reader::Writer::new(reader.settings, Instant::now(), size()?);
            return Ok(Drawing {
                screen: Screen::Reader(Box::new(writer)),
                message,
                shown: None,
            });
        }
        let screen = match renderer {
            Renderer::Fullscreen => {
                self.boot.arm();
                console.enter_alternate()?;
                Screen::Fullscreen(Box::new(Terminal::new(backend())?))
            }
            Renderer::Classic => {
                console.start_inline()?;
                let (width, _) = size()?;
                let mut text = String::new();
                let model = self.conversation.model_label();
                let startup = self.conversation.startup();
                let header = view::classic_header(
                    width,
                    &self.shown,
                    message,
                    model.as_deref(),
                    self.info.as_deref(),
                    startup.as_deref(),
                    self.conversation.announcement.as_deref(),
                );
                self.announcement_layout = self
                    .conversation
                    .announcement
                    .as_ref()
                    .filter(|_| self.transcript.is_empty())
                    .map(|_| (width, Vec::new()));
                for row in header {
                    text.push_str(&row);
                    text.push_str("\r\n");
                }
                terminal::write(&text)?;
                self.transcript.print_to(self.transcript.len());
                Screen::Classic(0)
            }
        };
        Ok(Drawing {
            screen,
            message,
            shown: None,
        })
    }

    /// /tui: records the renderer in the user settings and switches to it. /tui fullscreen
    /// also clears the strikes and turns fullscreen back on.
    fn switch(
        &mut self,
        console: &mut Console,
        drawing: Drawing,
        target: Renderer,
        command: &str,
    ) -> io::Result<Drawing> {
        let _ = settings::set_user_renderer(target);
        if target == Renderer::Fullscreen {
            let _ = profile::change_boot_record(|record| record.reset());
        }
        match (drawing.screen, target) {
            (Screen::Fullscreen(terminal), Renderer::Classic) => {
                drop(terminal);
                console.leave_alternate()?;
                self.boot.end();
                // The comparator relaunches itself here and prints the resumed conversation below
                // its header (fixtures/terminal/scroll-bindings-120x40.json, switch).
                let drawing = self.open(console, Renderer::Classic, Some(view::CLASSIC_ON))?;
                self.transcript.print_to(0);
                Ok(drawing)
            }
            (Screen::Classic(mut drawn), Renderer::Fullscreen) => {
                // The comparator relaunches itself here. The main screen keeps its last classic
                // frame: the command echoed above the emptied composer, and a blank row below the
                // cursor, as its exit and the new process's start leave it; the input modes are
                // reset there and set again below the frame
                // (fixtures/terminal/kept-classic-frame-after-tui.json).
                let (width, height) = size()?;
                let (_, mut frame) = self.frame(drawing.message, width, height);
                frame.spinner = Some("· Working…".into());
                frame.footer = self.mode_footer(width, true);
                let rows = view::classic_frame(width, height, &frame);
                let mut above = self.release_held(&frame, width);
                above.extend(view::echo(command));
                rewrite_inline(&mut drawn, &above, &rows)?;
                console.reset_modes()?;
                terminal::write(terminal::SPARE_ROW)?;
                console.set_modes()?;
                let drawing =
                    self.open(console, Renderer::Fullscreen, Some(view::FULLSCREEN_ON))?;
                self.transcript.print_to(0);
                Ok(drawing)
            }
            // /tui naming the renderer that is running stays in it and says so
            // (fixtures/terminal/tui-noops-120x40.json).
            (screen, _) => {
                let name = match target {
                    Renderer::Fullscreen => "fullscreen",
                    Renderer::Classic => "classic",
                };
                self.transcript.push(view::already_using(command, name));
                Ok(Drawing { screen, ..drawing })
            }
        }
    }

    /// Whether `target` is another renderer than before. The changes of /diff then close, as with
    /// the relaunch that the reference makes of the switch.
    fn set_renderer(&mut self, target: Renderer) -> bool {
        let changed = self.composer.set_renderer(target);
        if changed {
            self.diff = None;
            self.side.retired();
        }
        changed
    }

    /// `Yes, try it` on the fullscreen offer. The comparator relaunches itself with the trial
    /// (`RYUZI_TUI_TRIAL` under Ryuzi's name): the offer stays on the main screen, the input modes
    /// are reset and set again below it, and the renderer chosen after the new boot check
    /// draws from the row below the offer: the classic header and
    /// composer, or the fullscreen renderer with the switch message, as a trial
    /// (fixtures/terminal/fullscreen-offer-120x40.json, launches b and b-trial).
    fn try_fullscreen(&mut self, console: &mut Console, drawing: Drawing) -> io::Result<Drawing> {
        // The forced offer can also appear in fullscreen. Retire our own pending entry
        // before checking again with the same process id.
        if matches!(drawing.screen, Screen::Fullscreen(_)) {
            self.boot.cancel_trial();
        }
        let target = self.boot.start_trial();
        if let Screen::Fullscreen(terminal) = drawing.screen {
            if target == Renderer::Fullscreen {
                self.boot.arm();
                return Ok(Drawing {
                    screen: Screen::Fullscreen(terminal),
                    shown: None,
                    message: Some(view::FULLSCREEN_ON),
                });
            }
            drop(terminal);
            console.leave_alternate()?;
            self.set_renderer(target);
            self.conversation.renderer_changed();
            return self.open(console, target, None);
        }
        let opened = console
            .reset_modes()
            .and_then(|()| console.set_modes())
            .and_then(|()| {
                let message = (target == Renderer::Fullscreen).then_some(view::FULLSCREEN_ON);
                self.open(console, target, message)
            });
        if let Err(error) = &opened {
            // On a failed restart the reference saves the choice for next time (dco).
            let notice = if target == Renderer::Fullscreen
                && settings::set_user_renderer(target).is_ok()
            {
                count_offer(|seen| seen.max(renderer::OFFER_SEEN_LIMIT));
                format!("Couldn't switch renderers — {error}. The setting was saved; restart {} to apply it.", view::PRODUCT)
            } else {
                format!("Couldn't switch renderers — {error}.")
            };
            self.transcript.push(Entry::Notice(notice));
        }
        self.finish_trial(console, drawing, opened)
    }

    fn finish_trial(
        &mut self,
        console: &mut Console,
        mut previous: Drawing,
        opened: io::Result<Drawing>,
    ) -> io::Result<Drawing> {
        if let Ok(drawing) = opened {
            if matches!(drawing.screen, Screen::Fullscreen(_)) {
                self.set_renderer(Renderer::Fullscreen);
                self.conversation.renderer_changed();
                self.transcript.print_to(0);
            }
            return Ok(drawing);
        }
        self.boot.cancel_trial();
        if console.alternate {
            console.leave_alternate()?;
        }
        console.reset_modes()?;
        console.set_modes()?;
        console.start_inline()?;
        previous.shown = None;
        Ok(previous)
    }

    /// What the composer shows on a screen `width` columns wide and `height` rows high, and its
    /// frame.
    pub(super) fn frame(
        &self,
        message: Option<&'static str>,
        width: usize,
        height: usize,
    ) -> (Shown, Frame<'_>) {
        self.frame_at(message, width, height, Instant::now())
    }

    /// [`Self::frame`] as it is drawn at `now`.
    #[expect(
        clippy::cognitive_complexity,
        reason = "Gathers all that one frame shows, where a panel, a search, a list or a sub-agent's view each decides what else has room."
    )]
    pub(super) fn frame_at(
        &self,
        message: Option<&'static str>,
        width: usize,
        height: usize,
        now: Instant,
    ) -> (Shown, Frame<'_>) {
        let mut plan = None;
        // What the transcript has of the width, and what the panel under it.
        let column = width - self.side_cells(width);
        let across = self.panel_width(width);
        let (panel, panel_cursor, panel_inverse) = match &self.export {
            Some(dialog) => {
                let (rows, cursor) = dialog.rows(width);
                (Some(rows), cursor, None)
            }
            None => (
                self.conversation
                    .panel_rows(across, height, self.composer.classic, &mut plan),
                self.conversation.panel_cursor(across, height),
                self.conversation.panel_inverse(across),
            ),
        };
        // The history search takes the place of the draft and its footer
        // (fixtures/terminal/composer-history-search-120x40.json).
        let search = match (&panel, self.composer.search_rows(width, now)) {
            (None, Some((rows, cursor))) => Some((rows, cursor)),
            _ => None,
        };
        let (panel, panel_cursor, panel_inverse) = match search {
            Some((rows, cursor)) => (Some(rows), Some(cursor), None),
            None => (panel, panel_cursor, panel_inverse),
        };
        let list = self.list_start.and_then(|start| {
            Some((
                start,
                self.conversation.list_rows(across, self.composer.classic)?,
            ))
        });
        let (mut panel, panel_cursor, panel_inverse) = match list {
            Some((start, rows)) => {
                let start = start.min(rows.len().saturating_sub(height));
                let rows = rows.into_iter().skip(start).take(height).collect();
                let inverse =
                    panel_inverse.and_then(|(y, x, n)| Some((y.checked_sub(start)?, x, n)));
                let cursor = panel_cursor.and_then(|(y, x)| Some((y.checked_sub(start)?, x)));
                (Some(rows), cursor, inverse)
            }
            _ => (panel, panel_cursor, panel_inverse),
        };
        let mut panel_styles = match &self.export {
            Some(_) => Vec::new(),
            None => self.conversation.panel_styles(across),
        };
        if let Some(rows) = &mut panel {
            // A panel hides nothing of the text it shows. The help panel draws its selected tab
            // itself, and its list's entries have passed [`printable`].
            if !self.conversation.help_open() {
                rows.iter_mut().for_each(printable::visible);
            }
            let hint = if let Some(dialog) = self.dismissal() {
                self.cancellation.hint(dialog)
            } else if self.conversation.exit_dialog_open() {
                self.composer.interrupt_hint()
            } else {
                if let Some(hint) = self.composer.interrupt_hint() {
                    rows.push(hint.to_owned());
                }
                None
            };
            let title = (rows.iter().position(|row| row == super::peer_review::TITLE))
                .filter(|_| self.conversation.reviewing());
            if let (Some(hint), Some(index)) = (hint, title) {
                let room = width.saturating_sub(1 + super::peer_review::TITLE.len());
                rows[index].push_str(&format!("{:>room$}", hint.trim_start()));
            } else if let (Some(hint), Some(index)) =
                (hint, rows.iter().rposition(|row| !row.is_empty()))
            {
                rows[index] = hint.to_owned();
                panel_styles.retain(|(row, ..)| *row != index);
                if let Some(palette) = self.conversation.colours().panel_palette() {
                    panel_styles.push((index, 2, hint.len(), palette.secondary));
                }
            }
            if let Some(name) = self.conversation.name_under_question() {
                if across > 4 && rows.len() < height {
                    rows.push(view::named_rule(across, &printable::line(name)));
                }
            }
        }
        // A viewed sub-agent's conversation stands in the transcript's place.
        let mut viewed_entries: (&[Entry], &[view::Revision]) = Default::default();
        let focus = !self.composer.classic && self.conversation.preferences.focus;
        let live = match focus
            && !self.conversation.detailed()
            && self.conversation.agent_view().is_none()
        {
            true => self.conversation.live(now),
            false => None,
        };
        let mut group = if self.composer.classic {
            self.conversation
                .classic_group(now, column, self.transcript.last())
        } else if live.is_some_and(|live| live.call == view::LiveCall::Other) {
            // The summary counts the call.
            None
        } else {
            self.conversation.group(now, column, self.transcript.last())
        };
        let mut placeholder = self.conversation.placeholder();
        let mut queued = false;
        for effect in &self.queue {
            let line = match effect {
                // A queued command typed in shell mode is drawn as it will run
                // (fixtures/terminal/composer-shell-mode-120x40.json, cx-bang-busy).
                Effect::Shell(command) => {
                    queued = true;
                    let rows = group.get_or_insert_default();
                    if !rows.is_empty() {
                        rows.push(String::new());
                    }
                    rows.append(
                        Entry::Shell {
                            line: command.clone(),
                            result: Vec::new(),
                        }
                        .laid(column, false, false),
                    );
                    continue;
                }
                Effect::Submit(line) => line.echo(),
                // Show the queued menu command without exposing login arguments
                // or treating it as a prompt for the model.
                Effect::Login { line, .. } if line == "/login" => line.clone(),
                Effect::Background { line, .. } | Effect::Diff(line) => line.clone(),
                // fixtures/background/batch-command-120x40.json, busy.
                Effect::SubmitCommand(invocation) => invocation.line.clone(),
                _ => continue,
            };
            queued = true;
            let rows = group.get_or_insert_default();
            if !rows.is_empty() {
                rows.push(String::new());
            }
            rows.append(view::queued_rows(line, column));
        }
        if queued && self.conversation.mcp_startup.is_none() {
            placeholder = Some("Press up to edit queued messages");
            if panel.is_none() {
                group
                    .get_or_insert_default()
                    .push("  ⎿  Queued · ctrl+x ctrl+s to send now".into());
            }
        }
        // The cells a selection leaves out of these rows are those their glyphs and indents say,
        // in a waiting prompt too.
        if let Some(rows) = &mut group {
            rows.copying.gutters.clear();
        }
        let agent = self.conversation.agent_view();
        let mut agent_hint = None;
        let mut agent_head = None;
        let mut spinner = self.conversation.spinner(now);
        let mut tip = self.conversation.tip();
        if let Some((row, under)) = self.conversation.pause_rows(column) {
            (spinner, tip) = (Some(row), under);
        }
        if let Some(task) = agent {
            if let Some(child) = &task.launched {
                let name = self.conversation.viewed_name().unwrap_or(&child.kind);
                let name = conversation::web_permission_text(name, false);
                agent_hint = Some(format!("Message @{name}…"));
                let rows = self.conversation.agent_spinner(now);
                (spinner, tip) = rows.map_or((None, None), |(row, tip)| (Some(row), tip));
                let detailed = self.conversation.detailed();
                let verbose = detailed || self.verbose();
                let running = self.conversation.agent_running(now, column, verbose);
                let (running, counted) = running.map_or((None, false), |(r, c)| (Some(r), c));
                let entries = self.conversation.agent_entries(counted);
                agent_head = self.conversation.teammate_head(column);
                // The classic renderer prints its own transcript above the frame, so the view
                // is drawn under it, but for the detailed one, which replaces all of it.
                if self.composer.classic && !detailed {
                    let mut rows = agent_head.take().unwrap_or_default();
                    for entry in entries {
                        if !rows.is_empty() {
                            rows.push(String::new());
                        }
                        rows.append(entry.laid(width, verbose, true));
                    }
                    if let Some(running) = running {
                        rows.push(String::new());
                        rows.append(running);
                    }
                    group = Some(rows);
                } else {
                    viewed_entries = (entries, self.conversation.agent_entries_revisions());
                    group = running;
                }
            }
        }
        let waiting = panel.is_none() && self.conversation.question_waits(now);
        if waiting {
            (spinner, tip) = (None, None);
        }
        let colours = self.conversation.colours();
        let (misspelled, misspelled_style) = match colours.error() {
            Some(error) => {
                let draft = self.composer.draft();
                let mut style = self.spelling.style(error);
                if colours.level == theme::Level::Palette256 {
                    style.fg = style.fg.map(theme::palette_256);
                }
                let ranges =
                    self.spelling
                        .misspelled(&draft.text(), draft.cursor(), &draft.paste_spans());
                (ranges, style)
            }
            None => Default::default(),
        };
        let scroll_test = self.conversation.scroll_test();
        let mut status_rows: Vec<_> = self
            .status_line
            .as_ref()
            .map(|line| line.rows(width, height, self.conversation.colours()))
            .unwrap_or_default();
        for warning in &self.workflow_warnings {
            let warning = printable::line(warning.clone());
            status_rows.extend(super::workflow_warning::rows(&warning, width));
        }
        if let Some(attached) = &self.conversation.attached {
            status_rows.push(view::cut(&attached.row(), width).into());
        }
        // What a running Turn shows of tools and files passes the filter the transcript's
        // entries pass ([`printable`]).
        for rows in [&mut group, &mut agent_head].into_iter().flatten() {
            rows.rows.iter_mut().for_each(printable::row);
        }
        for text in [&mut spinner, &mut tip].into_iter().flatten() {
            printable::row(text);
        }
        let mut shown = Shown {
            status_rows,
            size: (width, height),
            transcript: self.transcript.len(),
            counted: conversation::counted_row(&self.transcript).map(|(_, row)| row.to_owned()),
            agent_view: self.conversation.agent_view_revision(),
            draft: DraftView::new(self.composer.draft(), width)
                .with_shell(self.composer.shell_mode(), self.composer.shell_suggestion())
                .with_selection(self.composer.draft(), width, self.composer.vim_selection())
                .with_hint(self.composer.hint())
                .with_history(self.composer.history_label())
                .with_name(self.conversation.shown_name().map(printable::line))
                .with_placeholder(agent_hint.as_deref().or(placeholder))
                .with_misspelled(self.composer.draft(), width, &misspelled, misspelled_style),
            menu: self.composer.menu(),
            notice: self
                .conversation
                .summary_notice
                .map(str::to_owned)
                .or_else(|| self.composer.notice())
                .or_else(|| {
                    let said = self.conversation.dismissal()?;
                    Some(view::cut(&said, column.saturating_sub(4)))
                })
                .or_else(|| self.conversation.teammate_notice())
                .map(printable::line),
            footer: self.prefilled(
                self.composer
                    .footer()
                    .map(|hint| self.over_agent_rows(hint, width))
                    .or_else(|| {
                        // fixtures/terminal/composer-shell-mode-120x40.json, bang-mode.
                        self.composer
                            .shell_mode()
                            .then(|| "  ! for shell mode".to_owned())
                    })
                    .or_else(|| self.mode_footer(width, false))
                    .or_else(|| self.interrupt_hint().map(str::to_owned)),
            ),
            shortcuts: self.composer.shortcuts,
            model: self.conversation.model_label(),
            startup: self.conversation.startup().map(printable::line),
            spinner,
            tip,
            waiting,
            scroll: if panel.is_some() && scroll_test.is_none() {
                self.panel_scroll
            } else {
                self.scroll
            },
            scroll_test,
            panel,
            panel_cursor,
            panel_inverse,
            mark: None,
            detailed: self.conversation.detailed(),
            show_all: self.conversation.show_all,
            group,
            live,
            shell: self.conversation.shell_seconds(now),
            colours: self.conversation.colours(),
            bar: self.conversation.session_color.clone(),
            plain_code: self.conversation.plain_code(),
            panel_styles,
            selection: self.selection.placement(),
            opened: self.expanded.opened().to_vec(),
            hover: self.expanded.hover,
            diff: None,
            side: self.side_cells(width),
            beside: None,
        };
        // Without a copy on release, the footer says how to copy a selection
        // (fixtures/terminal/mouse-selection-120x40.json, false).
        if self.selection.shown() && self.selection.copy_on_select == Some(false) {
            if let Some(footer) = shown.footer.as_mut() {
                footer.push_str(selection::COPY_HINT);
            }
        }
        // A sub-agent its call named is titled as a teammate is
        // (fixtures/background/subagent-row-ends-120x40.json, resume-named-run-1).
        shown.draft.agent = agent.map(|task| {
            let title = match self.conversation.viewed_name() {
                Some(name) => format!("@{name}"),
                None => task.shell.description.clone(),
            };
            conversation::web_permission_text(&title, false).into_owned()
        });
        let (transcript, revisions) = if agent.is_some() {
            viewed_entries
        } else {
            let drawn = &self.transcript[..self.drawn_entries()];
            (drawn, self.transcript.revisions())
        };
        let mut frame = Frame {
            workspace: &self.shown,
            head: agent_head,
            message,
            transcript,
            draft: shown.draft.clone(),
            menu: shown.menu.clone(),
            notice: shown.notice.clone(),
            footer: shown.footer.clone(),
            run_selected: self.conversation.run_selected(),
            status_rows: shown.status_rows.clone(),
            shortcuts: shown.shortcuts.then_some(view::SHORTCUTS),
            model: shown.model.clone(),
            info: self.info.clone().map(printable::line),
            startup: shown.startup.clone(),
            announcement: self.conversation.announcement.clone().map(printable::line),
            hidden_notices: (self.conversation.hidden_notices().into_iter())
                .map(printable::line)
                .collect(),
            spinner: shown.spinner.clone(),
            tip: shown.tip.clone(),
            waiting: shown.waiting,
            panel: shown.panel.clone(),
            plan,
            panel_cursor: shown.panel_cursor,
            panel_inverse: shown.panel_inverse,
            mark: None,
            detailed: shown.detailed,
            show_all: shown.show_all,
            focus,
            live: shown.live,
            verbose: self.verbose(),
            scroll: shown.scroll,
            anchor: self
                .anchor
                .filter(|_| self.scroll > 0 && shown.panel.is_none() && !shown.detailed),
            group: shown.group.clone(),
            colours: shown.colours,
            bar: shown.bar.clone(),
            plain_code: shown.plain_code,
            panel_styles: shown.panel_styles.clone(),
            selection: shown.selection,
            scroll_test: shown.scroll_test,
            opened: shown.opened.clone(),
            hover: shown.hover,
            layout: Some(view::KeptLayout {
                cache: &self.expanded.layout,
                entries: &revisions[..transcript.len()],
            }),
            diff: None,
            side: shown.side,
            beside: None,
            panel_beside: across < width,
        };
        shown.diff = self.diff_rows(&frame, width, height);
        frame.diff.clone_from(&shown.diff);
        shown.beside = self.side_drawn(&frame, width, height);
        frame.beside.clone_from(&shown.beside);
        shown.mark = self.mark(&frame, across, height);
        frame.mark.clone_from(&shown.mark);
        (shown, frame)
    }

    /// Whether the view mode shows each call's result: verbose, unless focus view is on.
    fn verbose(&self) -> bool {
        self.conversation.preferences.mode == settings::transcript::ViewMode::Verbose
            && !self.conversation.preferences.focus
    }

    /// The entries from which on the classic renderer, having printed the first `printed`, keeps
    /// the transcript in the redrawable frame, because they still change: the completion row that
    /// counts what runs (exit-dialog-kinds-120x40.json, classic-idle), and under it a command typed
    /// in shell mode, which gets its output only at its end (own-colours-120x40.json,
    /// bang-classic), or the group ending the transcript, which can grow until the next call
    /// incorporates it or it ends: printed before, the same read would stand there twice
    /// (grouped-bash, c4-active-2). The detailed transcript is redrawn whole.
    fn held_from(&self, printed: usize, detailed: bool) -> impl Iterator<Item = usize> {
        let counted = conversation::counted_row(&self.transcript).map(|(at, _)| at);
        let last = self.transcript.last();
        let grows = matches!(last, Some(Entry::Group(members)) if !grouped::silent(members))
            && self.conversation.turn_running()
            && !self.conversation.folding(last);
        let changing = (self.conversation.user_shell_entry())
            .or_else(|| grows.then(|| self.transcript.len() - 1));
        let held = [counted, changing].into_iter().flatten();
        held.filter(move |at| !detailed && printed <= *at)
    }

    /// The rows of the entries held in the frame, which the next one leaves out: they are printed
    /// for good.
    fn release_held(&self, frame: &Frame<'_>, width: usize) -> Vec<String> {
        let held = self.held_from(self.transcript.printed(), frame.detailed);
        let Some(at) = held.min() else {
            return Vec::new();
        };
        self.transcript.print_to(self.transcript.len());
        let entries = self.transcript[at..].iter().filter(|e| prints(e));
        let rows = |entry| classic_rows(&conversation::settled(entry), width, frame);
        entries.flat_map(rows).collect()
    }

    /// How many transcript entries are drawn: all but a group that the running call joins, which
    /// that call's rows stand for until the group ends (fixtures/terminal/grouped-bash-120x40.json,
    /// m4-active). The classic renderer prints the group once it ended.
    fn drawn_entries(&self) -> usize {
        let open = self.conversation.folding(self.transcript.last());
        self.transcript.len() - usize::from(open)
    }

    /// `footer` under the notice of a prefilled draft, on the row below the draft's lower rule
    /// (fixtures/terminal/prefill-at-launch-120x40.json). The classic renderer's notice was not
    /// recorded, and it shows none.
    fn prefilled(&self, footer: Option<String>) -> Option<String> {
        match (self.composer.prefill_notice(), footer) {
            (Some(notice), Some(footer)) if !self.composer.classic => {
                Some(format!("  {notice}\n{footer}"))
            }
            (_, footer) => footer,
        }
    }

    /// The footer's hint while a Turn runs with an empty draft: Esc interrupts it; with a draft
    /// the comparator leaves it out (fixtures/terminal/retry-before-stream-120x40.json,
    /// esc-with-draft-120x40.json and draft-during-retry-wait-120x40.json), and where Vim takes
    /// Esc (fixtures/terminal/vim-turn-keys-120x40.json).
    fn interrupt_hint(&self) -> Option<&'static str> {
        (self.conversation.busy()
            && self.composer.draft().is_empty()
            && !self.composer.vim_editing())
        .then_some("  esc to interrupt")
    }

    /// The exit hint of a Ctrl+C takes the mode row alone: the rows under it stay, as the
    /// sub-agents' do (fixtures/background/second-interrupt-120x40.json, agent-background-pair).
    /// A workflow run's rows stay the same way, which is not recorded.
    fn over_agent_rows(&self, hint: &str, width: usize) -> String {
        let footer = self.mode_footer(width, false).unwrap_or_default();
        match footer.split_once('\n') {
            Some((_, rows)) if self.composer.interrupt_hint().is_some() => {
                format!("{hint}\n{rows}")
            }
            _ => hint.to_owned(),
        }
    }

    /// The mode label stays with a draft (fixtures/authorization/turn-keys-120x40.json,
    /// k-early-1). Only an empty draft shows hints, with Esc while a Turn runs
    /// (fixtures/authorization/mode-cycle-no-auto-120x40.json,
    /// settings/permission-default-mode-and-bypass-120x40.json,
    /// terminal/classic-stream-and-esc-120x40.json).
    /// With Vim on, the indicator of every mode but NORMAL comes first
    /// (fixtures/terminal/vim-modes-120x40.json); the other permission modes' rows with it were
    /// not recorded. Where Vim takes Esc, the row leaves out `esc to interrupt`
    /// (fixtures/terminal/vim-turn-keys-120x40.json, chunk-7efwbsvy.js `escapeStopsTurn`).
    fn mode_footer(&self, width: usize, switching: bool) -> Option<String> {
        let indicator = self
            .composer
            .vim_indicator()
            .filter(|_| !self.status_line.as_ref().is_some_and(StatusLine::hide_vim));
        let empty = self.composer.draft().is_empty();
        let taken = self.composer.vim_editing();
        let mode = self.conversation.mode();
        let mut footer = if switching && mode == Mode::Default && empty && !taken {
            "  ⏸ manual mode on · esc to interrupt".to_owned()
        } else {
            self.conversation
                .shell_footer(mode, empty, width, switching)
        };
        let elsewhere = self.diff.is_some() || self.side_focused();
        if self.status_line.is_some() || mode != Mode::Default || elsewhere {
            footer = footer.replacen(" · ? for shortcuts", "", 1);
        }
        if taken {
            footer = footer.replacen(" · esc to interrupt", "", 1);
        }
        Some(composer::indicated(&footer, indicator))
    }

    /// The flat lines of an open question on a screen `width` columns wide and `height` rows high,
    /// and the caret's line and column among them: a question of a call reads its own, and one of
    /// two answers is `frame`'s panel read with y and n.
    pub(super) fn reader_question(
        &self,
        frame: &Frame,
        width: usize,
        height: usize,
    ) -> Option<(Vec<String>, (usize, usize))> {
        let asked = self.conversation.yes_no().zip(frame.panel.as_ref());
        let Some((question, panel)) = asked else {
            return self.conversation.reader_question();
        };
        // The dialog is laid out so wide that it wraps nothing: the flat lines are wrapped on the
        // screen's own width.
        const UNWRAPPED: usize = 1 << 14;
        let mut rows = (self.conversation)
            .panel_rows(UNWRAPPED, height, self.composer.classic, &mut None)
            .unwrap_or_default();
        rows.iter_mut().for_each(printable::visible);
        let options = self.conversation.options(UNWRAPPED, height);
        // Its footer as drawn can hold the hint of a first Ctrl+C.
        let drawn = self.conversation.options(width, height);
        let last = (0..=1).filter_map(|option| drawn.row_of(option)).max();
        let footer = last.and_then(|last| panel.get(last + 1..));
        let unasked = yes_no::Prompt::default();
        let prompt = (self.reader.as_ref()).and_then(|state| state.yes_no.as_ref());
        Some(yes_no::lines(
            question,
            &rows,
            &options,
            footer.unwrap_or_default(),
            prompt.unwrap_or(&unasked),
        ))
    }

    /// The frame written at `now` shows the open question of two answers, if there is one: its
    /// answer line takes keys from its first frame on.
    pub(super) fn question_drawn(&mut self, now: Instant) {
        let question = self.conversation.yes_no();
        if let Some(state) = &mut self.reader {
            match question {
                Some(question) => {
                    let first = || yes_no::Prompt::drawn(now, question.window);
                    state.yes_no.get_or_insert_with(first);
                }
                None => state.yes_no = None,
            }
        }
    }

    /// Draws the composer when anything it shows changed. The screen then shows any open panel,
    /// which takes keys from then on: a permission prompt opened by the Turn's events, which the
    /// loop takes just before the key it read, never takes a key read before it was drawn.
    /// Returns true on the first frame showing the current command's Ctrl+B hint.
    pub(super) fn draw(
        &mut self,
        drawing: &mut Drawing<impl Backend<Error = io::Error>>,
    ) -> io::Result<bool> {
        self.draw_with(drawing, size, rewrite_inline)
    }

    #[expect(
        clippy::cognitive_complexity,
        reason = "One redraw for the fullscreen, classic and screen reader renderers, each with its own work before and after writing."
    )]
    pub(super) fn draw_with(
        &mut self,
        drawing: &mut Drawing<impl Backend<Error = io::Error>>,
        mut size: impl FnMut() -> io::Result<(usize, usize)>,
        rewrite_inline: impl FnOnce(&mut usize, &[String], &[String]) -> io::Result<()>,
    ) -> io::Result<bool> {
        let started = Instant::now();
        self.sync_effort_levels();
        self.conversation.count_running(&mut self.transcript);
        let (width, height) = match drawing.screen {
            Screen::Fullscreen(_) => drawing.size()?,
            Screen::Classic(_) | Screen::Reader(_) => size()?,
        };
        self.before_draw(width);
        // A panel replaces the composer. Launch dialogs don't spend its ten seconds.
        if self.export.is_some() || self.conversation.modal() {
            self.composer.post_effort(None);
        } else if self.first_composer {
            self.first_composer = false;
            self.composer.post_effort(self.conversation.effort_notice());
        }
        if let Some(config) = (self.status_files.as_ref()).and_then(status_line::Files::changed) {
            self.status_line = StatusLine::renewed(self.status_line.take(), config);
        }
        if let Some(mut line) = self.status_line.take() {
            line.update(self, (width, height));
            self.status_line = Some(line);
        }
        if let Some(mut line) = self.subagent_line.take() {
            line.update(self, width);
            self.conversation.decorate_agents(line.decorations());
            self.subagent_line = Some(line);
        }
        self.drawn_message = drawing.message;
        let (mut shown, frame) = self.frame(drawing.message, width, height);
        // The flat lines also show what the frame leaves out: the typed digits and the
        // announcements, which the writer compares itself.
        if drawing.shown.as_ref() == Some(&shown) && !matches!(drawing.screen, Screen::Reader(_)) {
            return Ok(false);
        }
        let built = started.elapsed();
        let mut rendered = Duration::ZERO;
        let mut offered = false;
        let mut painted = (width, height);
        let writing = Instant::now();
        match &mut drawing.screen {
            Screen::Fullscreen(terminal) => {
                let caret = self.caret;
                let dialog = frame.panel.is_some();
                let drawn = draw_frame(terminal, |area| {
                    let rendering = Instant::now();
                    let rect = area.area();
                    painted = (usize::from(rect.width), usize::from(rect.height));
                    area.render_widget(&frame, rect);
                    if let reader::Caret::Terminal { on_choices } = caret {
                        if let Some(at) = terminal_cursor(area.buffer_mut(), dialog, on_choices) {
                            area.set_cursor_position(at);
                        }
                    }
                    rendered = rendering.elapsed();
                })?;
                let links = frame.reply_links(drawn.buffer);
                if !links.is_empty() {
                    terminal::write(&format!("\x1b7{links}\x1b8"))?;
                }
                // A menu, small screen or scroll position can hide the group's last row.
                let hint = match self.conversation.detailed() {
                    true => conversation::MOVE_CHORD_HINT,
                    false => conversation::MOVE_HINT,
                };
                if shown
                    .group
                    .as_ref()
                    .and_then(|rows| rows.last())
                    .is_some_and(|row| row == hint)
                    && drawn.buffer.content.chunks(width.max(1)).any(|row| {
                        row.iter()
                            .take(hint.len())
                            .flat_map(|cell| cell.symbol().chars())
                            .eq(hint.chars())
                    })
                {
                    offered = self.conversation.move_drawn();
                }
                self.conversation.footer.draw_links(drawn.buffer)?;
                self.boot.drawn(Instant::now());
            }
            Screen::Classic(drawn) => {
                // New transcript entries are printed above the frame, a blank row after each.
                let printed_before = self.transcript.printed();
                let was_detailed = drawing.shown.as_ref().is_some_and(|last| last.detailed);
                let switching = was_detailed != frame.detailed;
                let mut printed = if switching {
                    view::classic_header(
                        width,
                        frame.workspace,
                        frame.message,
                        frame.model.as_deref(),
                        frame.info.as_deref(),
                        frame.startup.as_deref(),
                        frame.announcement.as_deref(),
                    )
                } else {
                    Vec::new()
                };
                let rendering = Instant::now();
                let (scrolled, mut rows) = match frame.detailed && frame.panel.is_none() {
                    true => view::classic_detailed(width, height, &frame),
                    false => (Vec::new(), view::classic_frame(width, height, &frame)),
                };
                // Rows that scrolled off the screen cannot be redrawn: what does not fit above the
                // frame is printed, and once printed it stays above the frame. A command typed in
                // shell mode would then never show its output: it waits with what stands under it,
                // of which the frame shows the last rows that fit.
                let already = if switching { 0 } else { printed_before };
                let typed = self.conversation.user_shell_entry();
                let mut pending = self
                    .held_from(already, frame.detailed)
                    .map(|at| {
                        let entries = self.transcript[at..].iter().filter(|e| prints(e));
                        let rows = entries.flat_map(|entry| classic_rows(entry, width, &frame));
                        (at, rows.collect::<Vec<_>>())
                    })
                    .find(|(at, held)| held.len() + rows.len() < height || typed == Some(*at));
                if let Some((_, held)) = &mut pending {
                    let over = (held.len() + rows.len() + 1).saturating_sub(height);
                    held.drain(..over.min(held.len()));
                }
                let entry_count = (pending.as_ref()).map_or(self.drawn_entries(), |(at, _)| *at);
                let entries = match (was_detailed, frame.detailed) {
                    (false, true) => &self.transcript[..printed_before],
                    (true, true) => &[][..],
                    (true, false) => &self.transcript[..entry_count],
                    (false, false) => {
                        &self.transcript[printed_before.min(entry_count)..entry_count]
                    }
                };
                // What joined an entry after it was printed goes under it, over the blank row
                // printed after the entry.
                if !was_detailed && !frame.detailed && printed_before <= entry_count {
                    let last = self.transcript[..printed_before].last();
                    let late = last.and_then(|last| view::late(last, self.transcript.joined()));
                    if let Some(late) = late {
                        *drawn += 1;
                        printed.extend(classic_rows(&late, width, &frame));
                    }
                }
                for entry in entries.iter().filter(|entry| prints(entry)) {
                    // A call's own error goes under what precedes it, over the blank row printed
                    // after that.
                    if matches!(entry, Entry::CallError { .. })
                        && !frame.detailed
                        && printed.pop().is_none()
                        && !switching
                        && printed_before > 0
                    {
                        *drawn += 1;
                    }
                    printed.extend(classic_rows(&conversation::settled(entry), width, &frame));
                }
                let holds = pending.is_some();
                if let Some((_, held)) = pending {
                    rows.splice(..0, held);
                }
                // The detailed frame replaces even the rows already printed above the draft. One
                // of the two transcripts takes the other's place row by row from the bottom: only
                // the rows it has more, of those the screen does not hold, go to the scrollback
                // (fixtures/context/compact-detail-edges-120x40.json, classic-long, classic-many
                // and classic-tall).
                let screen = height.saturating_sub(1);
                let mut replaced = None;
                let mut detailed_rows = self.detailed_rows;
                if frame.detailed {
                    let before = *drawn + printed.len();
                    *drawn = before.min(screen);
                    printed = scrolled;
                    if switching {
                        replaced = Some(before);
                        detailed_rows = printed.len() + rows.len();
                    } else {
                        printed.clear();
                    }
                } else if switching {
                    replaced = Some(detailed_rows);
                }
                if let Some(before) = replaced {
                    let all = printed.len() + rows.len();
                    let written = screen + all.saturating_sub(before.max(screen));
                    printed.drain(..all.saturating_sub(written).min(printed.len()));
                }
                self.conversation.footer.link_inline(&mut rows);
                rendered = rendering.elapsed();
                // The console wraps the rows of a frame when it narrows, and the held row at its
                // top would stay above the new one. Once printed for good it is out of the frame.
                if let Some((previous, at, cells)) = &self.held_layout {
                    if *previous > width && *at == printed_before && !switching {
                        *drawn = cells.iter().map(|n| n.div_ceil(width.max(1)).max(1)).sum();
                    }
                }
                let held = holds.then(|| {
                    let cells = rows.iter().map(|row| shown_cells(row)).collect();
                    (width, entry_count, cells)
                });
                let mut layout = None;
                if let Some((previous, cells)) = &self.announcement_layout {
                    let mut notice = view::announcement_rows(frame.announcement.as_deref(), width);
                    notice.push(String::new());
                    if *previous != width && !cells.is_empty() {
                        // Conhost reflows the old rows before we can repaint. Include the
                        // announcement in this rewrite, above the composer's new frame.
                        *drawn = cells.iter().map(|n| n.div_ceil(width.max(1)).max(1)).sum();
                        printed.splice(..0, notice.iter().cloned());
                    }
                    if self.transcript.is_empty() {
                        let cells = notice
                            .iter()
                            .chain(&rows)
                            .map(|row| wrap::cells(row.trim_end()))
                            .collect();
                        layout = Some((width, cells));
                    }
                }
                rewrite_inline(drawn, &printed, &rows)?;
                // Classic has no second layout pass, but the console may
                // have resized while the inline rows were being written.
                if let Some(plan) = &frame.plan {
                    painted = size()?;
                    if painted != (width, height) {
                        plan.rendered(0, painted.0, painted.1);
                    }
                }
                self.announcement_layout = layout;
                self.held_layout = held;
                self.detailed_rows = detailed_rows;
                self.transcript.print_to(entry_count);
            }
            Screen::Reader(writer) => {
                let numbered = self.conversation.numbered_panel();
                let draft = self.composer.draft();
                let before: String = draft.chars()[..draft.cursor()].iter().collect();
                let digits = self
                    .reader
                    .as_ref()
                    .map_or("", |state| state.digits.as_str());
                let extra = reader::Extra {
                    live: self.conversation.reader_live(
                        Instant::now(),
                        width,
                        self.transcript.last(),
                    ),
                    digits,
                    permission: numbered == Some(true),
                    draft: (draft.text(), before),
                    question: self.reader_question(&frame, width, height),
                    plan: self.conversation.reader_plan(),
                };
                let rendering = Instant::now();
                let (lines, caret) = reader::lines(&frame, &extra, width);
                rendered = rendering.elapsed();
                // Every line of the plan dialog is written, so its choices take keys.
                if let Some(plan) = &frame.plan {
                    plan.rendered(0, width, height);
                }
                let mode = self.conversation.mode();
                let plan_open = numbered == Some(false);
                if let Some(state) = self.reader.as_mut() {
                    if std::mem::take(&mut state.keyed) {
                        writer.end_quiet();
                        let ended = writer.end_announcements(Instant::now());
                        if !ended.is_empty() {
                            terminal::write(&ended)?;
                        }
                    }
                    // A new permission mode is announced below the frame; the one a plan's
                    // approval sets is held there.
                    if state.mode.is_some_and(|before| before != mode) {
                        writer.announce(format!("[{}]", mode_name(mode)), state.plan_open);
                    }
                    state.mode = Some(mode);
                    state.plan_open = plan_open;
                    // The question asks from here on: its answer can come before the write returns.
                    let asked = Instant::now();
                    let render = writer.render(lines, caret, (width, height), asked);
                    state.deadline = render.until;
                    if !render.text.is_empty() {
                        terminal::write(&render.text)?;
                    }
                    // A frame that the writer still holds asks nothing yet.
                    if render.until.is_none() {
                        self.question_drawn(asked);
                    }
                }
            }
        }
        if self.history_frame().is_some() {
            shown.size = painted;
        }
        drawing.shown = (painted == shown.size).then_some(shown);
        frame_timing::record(&Phases {
            total: started.elapsed(),
            renderer: built + rendered,
            write: writing.elapsed().saturating_sub(rendered),
        });
        Ok(offered)
    }
}

/// Whether the classic renderer prints `entry` outside the detailed transcript.
fn prints(entry: &Entry) -> bool {
    match entry {
        Entry::Summary(_) | Entry::Summarized(_) | Entry::ToolError(_) | Entry::Folded(_) => false,
        Entry::Group(members) => !grouped::silent(members),
        _ => true,
    }
}

/// The rows the classic renderer writes of `entry`, and the blank one after it.
fn classic_rows(entry: &Entry, width: usize, frame: &Frame<'_>) -> Vec<String> {
    let mut rows = match entry {
        Entry::Reply { text, .. } => {
            view::classic_reply_rows(text, width, frame.colours, frame.plain_code)
        }
        Entry::Submitted { .. } | Entry::SlashPrompt { .. } => {
            view::classic_submitted_rows(entry, width, frame.verbose, frame.colours)
        }
        _ => view::classic_entry_rows(entry, width, frame.verbose, frame.colours.level),
    };
    rows.push(String::new());
    rows
}

/// Whether a sub-agent's view opens with the row that names where its task came from:
/// unless RYUZI_SUBAGENT_HISTORY turns it off (`0`, `false`, `no` or `off`).
pub(super) fn subagent_history() -> bool {
    let value = std::env::var("RYUZI_SUBAGENT_HISTORY").unwrap_or_default();
    !matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "0" | "false" | "no" | "off"
    )
}

/// The mode as an announcement names it: the mode row's words without its key hint.
fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Default => "manual mode on",
        Mode::AcceptEdits => "accept edits on",
        Mode::Plan => "plan mode on",
        Mode::BypassPermissions => "bypass permissions on",
        Mode::DontAsk => "don't ask on",
    }
}

/// Where the terminal's cursor stands in a decorated frame `buffer`: on the draft's drawn cursor
/// cell, which then loses its inverse video, or with a prompt open on its chosen option's pointer
/// when `on_choices`, and nowhere otherwise (fixtures/terminal/screen-reader-120x40.json, the
/// accessibility and native-cursor launches).
fn terminal_cursor(
    buffer: &mut ratatui::buffer::Buffer,
    dialog: bool,
    on_choices: bool,
) -> Option<(u16, u16)> {
    let area = buffer.area;
    let cells = (area.top()..area.bottom())
        .rev()
        .flat_map(|y| (area.left()..area.right()).rev().map(move |x| (x, y)));
    if dialog {
        if !on_choices {
            return None;
        }
        return (area.top()..area.bottom()).rev().find_map(|y| {
            let x = (area.left()..area.right()).find(|x| buffer[(*x, y)].symbol() != " ")?;
            (buffer[(x, y)].symbol() == "❯").then_some((x, y))
        });
    }
    let reversed = ratatui::style::Modifier::REVERSED;
    let (x, y) = cells
        .into_iter()
        .find(|at| buffer[*at].modifier.contains(reversed))?;
    let cell = &mut buffer[(x, y)];
    cell.modifier.remove(reversed);
    Some((x, y))
}

/// The cells that `row` takes on the screen, without its styles and links.
fn shown_cells(row: &str) -> usize {
    let mut parts = row.split('\x1b');
    let mut text = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        // A style ends at its letter; a link's address at the escape before a backslash.
        let shown = match part.strip_prefix('[') {
            Some(style) => style.split_once(|c: char| c.is_ascii_alphabetic()),
            None => part.split_once('\\'),
        };
        text.push_str(shown.map_or("", |(_, shown)| shown));
    }
    wrap::cells(text.trim_end())
}

/// Rewrites a classic frame of `drawn` rows, which ends above the cursor, as `printed`, rows that
/// stay above the frame from then on, and the frame's new `rows`. The cursor ends on the row below
/// them, and `drawn` becomes the frame's new height.
fn rewrite_inline(drawn: &mut usize, printed: &[String], rows: &[String]) -> io::Result<()> {
    let mut text = String::new();
    if *drawn > 0 {
        text.push_str(&format!("\x1b[{drawn}A"));
    }
    text.push('\r');
    for row in printed.iter().chain(rows) {
        text.push_str("\x1b[2K");
        text.push_str(row);
        text.push_str("\r\n");
    }
    if printed.len() + rows.len() < *drawn {
        text.push_str("\x1b[J");
    }
    *drawn = rows.len();
    terminal::write(&text)
}

/// The screen's columns and rows.
pub(super) fn size() -> io::Result<(usize, usize)> {
    // Scripted consoles also run in test processes without a terminal.
    #[cfg(test)]
    if !std::io::IsTerminal::is_terminal(&io::stdout()) {
        return Ok((120, 40));
    }
    let (width, height) = crossterm::terminal::size()?;
    Ok((usize::from(width), usize::from(height)))
}

/// The console's backend, which clears what the console draws of a joined emoji past its cells.
pub(super) fn backend() -> Joined<CrosstermBackend<Stdout>> {
    Joined::new(CrosstermBackend::new(io::stdout()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rows_cells_leave_out_its_styles_and_links() {
        let row = "\x1b[2m──\x1b[0m \x1b]8;;http://a.b\x1b\\link\x1b]8;;\x1b\\ 漢\x1b[7m \x1b[27m";
        assert_eq!(shown_cells(row), 10);
    }

    #[test]
    fn failed_trial_returns_to_the_classic_composer() {
        let mut boot = Boot::default();
        let (mut shell, _) = super::super::tests::history_shell(&mut boot, false);
        shell.composer.set_renderer(Renderer::Classic);
        let mut console = terminal::scripted("");
        console.alternate = true;
        let previous = Drawing {
            screen: Screen::Classic(12),
            message: None,
            shown: None,
        };
        let failed = Err(io::Error::other("alternate screen unavailable"));
        let drawing = shell.finish_trial(&mut console, previous, failed).unwrap();
        assert!(!console.alternate);
        assert!(matches!(drawing.screen, Screen::Classic(12)));
        assert!(drawing.shown.is_none());
        assert!(shell.composer.classic);
    }

    /// The classic drawing that a failed trial goes back to still has every entry printed; a
    /// fullscreen drawing prints none.
    #[test]
    fn a_failed_trial_prints_no_entry_again() {
        let mut boot = Boot::default();
        let (mut shell, _) = super::super::tests::history_shell(&mut boot, false);
        shell.composer.set_renderer(Renderer::Classic);
        shell.transcript.push(Entry::Row("printed".into()));
        shell.transcript.print_to(1);
        let mut console = terminal::scripted("");
        let previous = || Drawing {
            screen: Screen::Classic(12),
            message: None,
            shown: None,
        };
        // Whether the screen opens here or not, the trial goes on to fail.
        let failed = shell.open(&mut console, Renderer::Fullscreen, None);
        let failed = failed.and(Err(io::Error::other("alternate screen unavailable")));
        shell
            .finish_trial(&mut console, previous(), failed)
            .unwrap();
        assert_eq!(shell.transcript.printed(), 1);
        let fullscreen = ratatui::TerminalOptions {
            viewport: ratatui::Viewport::Fixed(ratatui::layout::Rect::new(0, 0, 120, 40)),
        };
        let opened = Drawing {
            screen: Screen::Fullscreen(Box::new(
                Terminal::with_options(backend(), fullscreen).unwrap(),
            )),
            ..previous()
        };
        let drawing = shell.finish_trial(&mut console, previous(), Ok(opened));
        assert!(matches!(drawing.unwrap().screen, Screen::Fullscreen(_)));
        assert_eq!(shell.transcript.printed(), 0);
    }
}
