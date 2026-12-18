//! The composer between keys: the draft, the windows in which a second Ctrl+C, Ctrl+D or Esc
//! acts, the timed hints, the command menu, a command's choices and the @ list it offers, and
//! the commands it runs before a Turn exists. Timings follow fixtures/terminal/exit-paths.json,
//! composer-editing-120x40.json and lone-esc-hold-120x40.json; the lists follow
//! fixtures/discovery (slash-menu-120x40.json, filter-and-help.json, aliases.json,
//! esc-in-filtered-menu.json, unknown-command.json, argument-commands.json,
//! mention-list-80x24.json, mention-list-git-commits-120x40.json, menu-keys-120x40.json,
//! mention-keys-120x40.json and agent-mentions-120x40.json). Submitting a draft that is not a
//! command, and the commands Ryuzi does not run yet, wait for M2 (ADR 0007).

use std::env;
use std::fmt::Debug;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use super::draft::Draft;
use super::keys::{Input, Key};
use super::mentions::{self, Token};
use super::menu::{self, Item, Menu};
use super::skills::Invocation;
use super::view::Entry;
use crate::domain::agent::Agent;
use crate::domain::command::{self, Catalog, Command, Found, Listing};
use crate::domain::mention::{self, Suggestion};
use crate::domain::renderer::Renderer;
use crate::domain::secret;

/// What a lone '/' submitted with the menu closed adds to the transcript.
const COMMAND_FORM: &str = "❯ Commands are in the form /command [args]";

/// A second Ctrl+C, or Ctrl+D on an empty draft, within this time of the first exits.
pub const EXIT_WINDOW: Duration = Duration::from_millis(800);
/// A second Esc within this time of the first clears the draft.
const ESC_WINDOW: Duration = Duration::from_millis(800);
/// The editor hint shows this long after the draft gets its second line.
const EDITOR_HINT: Duration = Duration::from_secs(5);
/// The effort notice shows this long after its first frame or a picker posts it.
const EFFORT_NOTICE: Duration = Duration::from_secs(10);
/// The paste hint shows this long after a paste becomes a placeholder.
const PASTE_HINT: Duration = Duration::from_secs(8);
/// A paste longer than this many characters becomes a placeholder.
const PASTE_LIMIT: usize = 800;
/// A paste with more line breaks than this becomes a placeholder, and also one with more than
/// the screen's rows less this many.
const PASTE_BREAKS: usize = 2;
const PASTE_ROWS_KEPT: usize = 10;
/// While the index is read, the composer looks for it this often at first,
const INDEX_POLL: Duration = Duration::from_millis(10);
/// for this long after the read starts,
const INDEX_FAST: Duration = Duration::from_secs(1);
/// and then this often, so that a read that never ends does not keep the shell busy.
const INDEX_SLOW_POLL: Duration = Duration::from_millis(200);
/// What the transcript says when the worker reading the index ends without it. Ryuzi's own
/// words: the comparator has no such failure to compare with.
const INDEX_FAILED: &str = "The @ list could not read the Workspace's files.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExitKey {
    CtrlC,
    CtrlD,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resume {
    /// The command line that opened the Session picker.
    Picker(String),
    Argument {
        line: String,
        value: String,
    },
    /// The Session ID selected in the rewind dialog after /clear.
    Previous(String),
}

/// What a key asks of the shell besides a new frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Adds this text to the prompt history.
    History(Draft),
    /// A trailing backslash and Enter inserted a newline.
    BackslashReturn,
    EditDraft,
    EditPlan,
    Exit,
    /// Switches to this renderer, run by this command.
    Switch(Renderer, String),
    /// Adds this entry to the transcript.
    Transcript(Entry),
    /// Submits this prompt.
    Submit(Draft),
    Effort {
        level: String,
        line: String,
    },
    Memory,
    Help(Vec<menu::HelpCommand>, bool),
    Usage,
    Status,
    PluginPanel(String),
    Hooks,
    Tasks,
    Mcp,
    SkillPanel(Vec<super::skill_panel::Skill>),
    Rewind,
    Resume(Resume),
    Rename(String, String),
    Redraw,
    Context {
        line: String,
        all: bool,
    },
    Compact {
        line: String,
        args: String,
    },
    /// Clears the Session's history and starts a new Session.
    Clear(String),
    /// Exports the transcript, with an explicit file name or a dialog.
    Export {
        line: String,
        filename: String,
    },
    /// Submits a bundled prompt or a Markdown contribution after checking its source.
    SubmitCommand(Invocation),
    ReloadSkills(String),
    /// `/login <provider>`, typed as `line`.
    Login {
        provider: String,
        line: String,
    },
    /// `/logout <provider>`, or bare `/logout` with `provider` empty, typed as `line`.
    Logout {
        provider: String,
        line: String,
    },
    /// `/model <selector>`, typed as `line`.
    Model {
        selector: String,
        line: String,
    },
    /// `/permissions`, typed as `line`.
    Permissions {
        line: String,
    },
    /// `/add-dir <path>`, or bare `/add-dir` with `path` empty, typed as `line`.
    AddDirectory {
        path: String,
        line: String,
    },
}

/// The open list and what it was made from. Nothing is selected until Down or Up when the list
/// says so.
#[derive(Debug, Clone)]
enum List {
    Commands {
        found: Vec<Found>,
        selected: Option<usize>,
    },
    /// The draft names no command.
    NoMatch,
    Mentions {
        token: Token,
        suggestions: Vec<Suggestion>,
        selected: Option<usize>,
    },
    /// The values the argument of the command in the draft takes, narrowed by what is typed.
    Choices {
        choices: Vec<&'static str>,
        described: bool,
        narrowed: bool,
        selected: Option<usize>,
    },
}

/// The description column of described choices, as /effort's rows record it: four cells for the
/// marker, then a 12-cell name column (fixtures/discovery/argument-rows-and-hidden-commands-120x40.json).
const CHOICE_COLUMN: usize = 16;

/// Where the @ list finds paths. The shell gives the composer the Workspace's files.
pub trait Paths: Debug + Send + Sync {
    /// The entries a bare '@' lists.
    fn top_level(&self) -> Vec<String>;
    /// The index a query searches; it may take a while in a large Workspace.
    fn index(&self) -> mention::Index;
}

/// The index of the @ list: not read yet, being read on a worker thread since `started` and
/// last looked for at `looked`, or read.
#[derive(Debug)]
enum Reading {
    Idle,
    Pending {
        receiver: Receiver<mention::Index>,
        started: Instant,
        looked: Instant,
    },
    Done(mention::Index),
}

/// What looking for the index found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    /// Nothing new: not being read, already read, or still being read.
    Nothing,
    /// The index has arrived.
    Arrived,
    /// The worker ended without it; the index stays empty.
    Failed,
}

/// The source of the @ list's paths, and the index a query searches, read on a worker thread
/// that the first '@' starts, so that no key waits for it. A query before the index is read
/// finds only agents; the composer makes its list again when the index arrives.
#[derive(Debug)]
struct Files {
    source: Arc<dyn Paths>,
    index: Reading,
}

impl Files {
    /// Starts reading the index at `now`, the first time.
    fn start(&mut self, now: Instant) {
        if !matches!(self.index, Reading::Idle) {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let source = Arc::clone(&self.source);
        let worker = thread::Builder::new()
            .name("mention-index".into())
            .spawn(move || sender.send(source.index()));
        self.index = match worker {
            Ok(_) => Reading::Pending {
                receiver,
                started: now,
                looked: now,
            },
            Err(_) => Reading::Done(self.source.index()),
        };
    }

    /// Takes the index at `now` if the worker has read it.
    fn poll(&mut self, now: Instant) -> Look {
        let Reading::Pending {
            receiver, looked, ..
        } = &mut self.index
        else {
            return Look::Nothing;
        };
        let (index, look) = match receiver.try_recv() {
            Ok(index) => (index, Look::Arrived),
            Err(TryRecvError::Empty) => {
                *looked = now;
                return Look::Nothing;
            }
            Err(TryRecvError::Disconnected) => (mention::Index::default(), Look::Failed),
        };
        self.index = Reading::Done(index);
        look
    }

    /// When to look for the index next while it is being read: soon after the last look in the
    /// read's first second, less often after it.
    fn next_look(&self) -> Option<Instant> {
        let Reading::Pending {
            started, looked, ..
        } = &self.index
        else {
            return None;
        };
        let period = match looked.saturating_duration_since(*started) < INDEX_FAST {
            true => INDEX_POLL,
            false => INDEX_SLOW_POLL,
        };
        Some(*looked + period)
    }

    #[cfg(test)]
    fn pending(&self) -> bool {
        matches!(self.index, Reading::Pending { .. })
    }
}

#[derive(Debug, Default)]
pub struct Composer {
    draft: Draft,
    pub(super) shortcuts: bool,
    exit: Option<(ExitKey, Instant)>,
    // The footer can expire while a second interrupt is queued on the reader.
    last_ctrl_c: Option<Instant>,
    esc: Option<Instant>,
    empty_esc: Option<Instant>,
    editor_hint: Option<Instant>,
    effort_notice: Option<(Instant, String)>,
    bypass_notice: Option<Instant>,
    /// The placeholder of the last long paste, and when it was pasted.
    paste_hint: Option<(usize, Instant)>,
    /// Last number issued this launch, including placeholders since removed or expanded.
    pastes: usize,
    catalog: Catalog,
    /// The launch configured at least one MCP server.
    mcp_configured: bool,
    /// Leave a typed resume target editable when there is no session store.
    pub(super) has_session_store: bool,
    /// The Active Model's effort levels, which `/effort` draws rows for.
    effort_levels: Vec<String>,
    completed_prompt: Option<CompletedPrompt>,
    replaced_prompt: Option<CompletedPrompt>,
    pub(super) classic: bool,
    /// The command menu's description column, from the names the renderer's catalog lists.
    column: usize,
    files: Option<Files>,
    /// Notices for the transcript that the shell has not taken yet.
    notices: Vec<Entry>,
    /// The agents the @ list offers.
    agents: Vec<Agent>,
    list: Option<List>,
    /// Esc closed the list; it stays closed until the draft's text changes.
    dismissed: bool,
    /// An edit ended the armed clearing by drawing an argument list again; Esc closing that list
    /// arms clearing again.
    redrawn_clearing: bool,
    /// The texts this composer added to the history, oldest first: what Up recalls. The same
    /// text as the last is not added again. History from earlier launches is not measured and
    /// not recalled.
    history: Vec<Draft>,
    /// The history entry shown in place of the draft.
    browsing: Option<Browse>,
    /// More characters typed in the same write follow the next key.
    typing: bool,
    /// The draft's text before the characters of the write being typed, whose list is made
    /// after the last of them.
    owed: Option<String>,
}

/// A history entry shown in place of the draft: its place counted from the newest (1), its
/// text, and the draft to come back to.
#[derive(Debug)]
struct Browse {
    index: usize,
    entry: String,
    saved: Option<Draft>,
    saved_completion: Option<CompletedPrompt>,
}

/// The contribution selected by Tab, kept until the draft's command token changes.
#[derive(Debug)]
struct CompletedPrompt {
    typed: String,
    command: Command,
}

impl Composer {
    /// A composer that offers the commands of `catalog` and the paths of `paths`.
    pub fn new(catalog: Catalog, paths: Option<Box<dyn Paths>>) -> Composer {
        Composer {
            column: listed_column(&catalog),
            catalog,
            files: paths.map(|source| Files {
                source: Arc::from(source),
                index: Reading::Idle,
            }),
            ..Composer::default()
        }
    }

    /// The composer, offering `agents` in the @ list too.
    pub fn with_agents(self, agents: Vec<Agent>) -> Composer {
        Composer { agents, ..self }
    }

    /// Whether this launch configured any MCP server; without one `/mcp` keeps its old answer.
    pub fn set_mcp_configured(&mut self, configured: bool) {
        self.mcp_configured = configured;
    }

    /// The Active Model's effort levels, which `/effort` offers rows for.
    pub fn set_effort_levels(&mut self, levels: Vec<String>) {
        if self.effort_levels == levels {
            return;
        }
        self.effort_levels = levels;
        self.refresh_effort_choices();
    }

    /// Recomputes an open `/effort` choice list after the Active Model's levels change, keeping
    /// the selected row's value. A closed or dismissed list stays closed; other lists and the
    /// hint stay as they are.
    fn refresh_effort_choices(&mut self) {
        if self.dismissed {
            return;
        }
        let text = self.draft.text();
        let Some((name, _)) = text.strip_prefix('/').and_then(|rest| rest.split_once(' ')) else {
            return;
        };
        if self
            .command_for_draft(name)
            .is_none_or(|command| command.name != "effort")
        {
            return;
        }
        let Some(List::Choices {
            choices: was,
            selected,
            ..
        }) = &self.list
        else {
            return;
        };
        let (was, selected) = (was.clone(), *selected);
        let due = self.choices(&text);
        self.list = match due {
            Some(List::Choices {
                choices,
                described,
                narrowed,
                ..
            }) => {
                let selected = selected.map(|at| {
                    was.get(at)
                        .and_then(|value| choices.iter().position(|choice| *choice == *value))
                        .unwrap_or(0)
                });
                Some(List::Choices {
                    choices,
                    described,
                    narrowed,
                    selected,
                })
            }
            _ => None,
        };
    }

    /// Rebuilds the open menu when disk contributions change. Old rows index the old catalog,
    /// so recover the highlighted contribution before replacing either.
    pub fn set_catalog(&mut self, mut catalog: Catalog, now: Instant) {
        catalog.set_classic(self.classic);
        self.column = listed_column(&catalog);
        let selected = match self.list.take() {
            Some(List::Commands { found, selected }) => selected.map(|at| {
                let row = &found[at];
                CompletedPrompt {
                    typed: self.typed(row),
                    command: self.catalog.get(row.index).clone(),
                }
            }),
            Some(List::NoMatch) => None,
            list => {
                self.list = list;
                self.catalog = catalog;
                return;
            }
        };
        self.catalog = catalog;
        self.refresh(true, now);
        if let Some(old) = selected {
            let retained = match &self.list {
                Some(List::Commands { found, .. }) => self.row_for(found, &old),
                _ => None,
            };
            if let Some(List::Commands { selected, .. }) = &mut self.list {
                *selected = retained;
            }
            if retained.is_none() && old.command.file.is_some() {
                self.replaced_prompt = Some(old);
            }
        }
    }

    fn row_for(&self, found: &[Found], prompt: &CompletedPrompt) -> Option<usize> {
        found.iter().position(|row| {
            prompt.command.same_entry(self.catalog.get(row.index))
                && prompt.typed == self.typed(row)
        })
    }

    pub(super) fn interrupt(&mut self, read: Instant, modal: bool) -> bool {
        if self.last_ctrl_c.is_some_and(|at| read < at + EXIT_WINDOW) {
            self.last_ctrl_c = None;
            self.exit = None;
            return true;
        }
        self.last_ctrl_c = Some(read);
        if modal {
            self.exit = Some((ExitKey::CtrlC, read));
        }
        false
    }

    pub fn draft(&self) -> &Draft {
        &self.draft
    }

    /// The shortcuts footer gets first refusal on composer input, even before
    /// Escape can interrupt a running Turn. Other keys keep their usual handling.
    pub(super) fn shortcut_input(&mut self, input: &Input, has_room: bool) -> bool {
        if !has_room && *input == Input::Key(Key::Char('?')) {
            self.shortcuts = false;
            return false;
        }
        if self.shortcuts {
            if *input == Input::Key(Key::Down) {
                return true;
            }
            self.shortcuts = false;
            return matches!(
                input,
                Input::Key(Key::Char('?') | Key::Esc | Key::Backspace | Key::Enter)
            );
        }
        if *input == Input::Key(Key::Char('?')) && self.draft.is_empty() {
            self.empty_esc = None;
            self.exit = None;
            self.shortcuts = true;
            return true;
        }
        false
    }

    /// A withdrawn Turn's `prompt` comes back as the draft, the cursor at its end; a draft typed
    /// meanwhile stays instead.
    pub fn restore(&mut self, prompt: impl Into<Draft>, command: Option<Command>) {
        if self.draft.is_empty() {
            self.draft = prompt.into();
            self.completed_prompt = command.and_then(|command| {
                let typed = self
                    .draft
                    .text()
                    .strip_prefix('/')?
                    .split_whitespace()
                    .next()?
                    .to_owned();
                Some(CompletedPrompt { typed, command })
            });
        }
    }

    /// Complete a bare command so its argument hint follows the draft
    /// (rewind-edges-120x40.json, clearrestore).
    pub fn restore_prompt(&mut self, prompt: &str) {
        if prompt
            .strip_prefix('/')
            .and_then(|name| self.catalog.find(name))
            .is_some()
        {
            self.restore(format!("{prompt} ").as_str(), None);
        } else {
            self.restore(prompt, None);
        }
    }

    /// Offers the commands of `renderer` and reports whether the renderer changed.
    pub fn set_renderer(&mut self, renderer: Renderer) -> bool {
        let previous = self.classic;
        self.classic = renderer == Renderer::Classic;
        self.catalog.set_classic(self.classic);
        self.column = listed_column(&self.catalog);
        self.list = None;
        self.classic != previous
    }

    /// Whether more characters typed in the same write follow the next key. Text typed in one
    /// write is one change, as the comparator reads it: the list is made again after its last
    /// character, from the list open before the write (evidence
    /// c248d0ad-740f-4286-9035-b8d30907ff42, atopen2120).
    pub fn set_typing(&mut self, more: bool) {
        self.typing = more;
    }

    /// Acts on `input` at `now`, on a screen `rows` high whose draft wraps at `width` cells.
    pub fn handle(&mut self, input: Input, now: Instant, width: usize, rows: usize) -> Vec<Effect> {
        self.expire(now);
        if input != Input::Key(Key::Esc) {
            self.empty_esc = None;
        }
        let lines = self.draft.lines();
        let before = self.draft.text();
        let held = std::mem::take(&mut self.typing) && matches!(input, Input::Key(Key::Char(_)));
        let replacement = self.replaced_prompt.take();
        let (effects, refresh) = match (input, replacement) {
            (Input::Key(Key::Enter), Some(old)) => {
                let history = vec![Effect::History(format!("/{}", old.typed).as_str().into())];
                (
                    self.run(&old.command, &old.typed, "", history)
                        .unwrap_or_default(),
                    true,
                )
            }
            (Input::Key(Key::Tab), Some(old)) => {
                self.draft.set(&format!("/{} ", old.typed), true);
                self.completed_prompt = Some(old);
                (Vec::new(), true)
            }
            (Input::Key(key), old) => {
                if !matches!(key, Key::Up | Key::Down)
                    || !matches!(self.list, Some(List::Commands { .. }))
                {
                    self.replaced_prompt = old;
                }
                match self.list_key(key, now) {
                    Some(taken) => taken,
                    None => (self.key(key, now, width), true),
                }
            }
            (Input::Paste(text), old) => {
                self.replaced_prompt = old;
                self.paste(&text, now, rows);
                (Vec::new(), true)
            }
        };
        if refresh && held {
            self.owed.get_or_insert(before);
        } else if refresh {
            let before = self.owed.take().unwrap_or(before);
            let edited = self.draft.text() != before;
            if edited {
                self.replaced_prompt = None;
                self.dismissed = false;
            }
            self.refresh(edited, now);
            self.end_clearing_for_redrawn_list(edited);
        }
        self.update_hints(lines, now);
        effects
            .into_iter()
            .filter(|effect| match effect {
                Effect::History(text) if self.history.last() == Some(text) => false,
                Effect::History(text) => {
                    self.history.push(text.clone());
                    true
                }
                _ => true,
            })
            .collect()
    }

    pub fn edited(&mut self, result: Result<String, String>, now: Instant) {
        self.expire(now);
        let text = match result {
            Ok(text) => text,
            Err(message) => {
                self.notices.push(Entry::Notice(message));
                return;
            }
        };
        let lines = self.draft.lines();
        self.draft.edited(&text);
        self.replaced_prompt = None;
        self.dismissed = false;
        self.browsing = None;
        self.paste_hint = None;
        self.refresh(true, now);
        self.end_clearing_for_redrawn_list(true);
        self.update_hints(lines, now);
    }

    /// An edit that draws an argument list again ends the armed clearing. No recording shows Esc
    /// on an argument list; after that redraw, the Esc that closes the list arms clearing as an
    /// ordinary first Esc does, with its prompt drawn, and the following Esc clears. An ordinary
    /// draft's hold is not changed.
    fn end_clearing_for_redrawn_list(&mut self, edited: bool) {
        if !matches!(self.list, Some(List::Choices { .. })) {
            self.redrawn_clearing = false;
            return;
        }
        if edited && self.esc.take().is_some() {
            self.redrawn_clearing = true;
        }
    }

    fn update_hints(&mut self, lines: usize, now: Instant) {
        let editor = self.editor_hint;
        match self.draft.lines() {
            1 => self.editor_hint = None,
            _ if lines == 1 => self.editor_hint = Some(now),
            _ => {}
        }
        if self.editor_hint != editor {
            self.restart_effort(now);
        }
        // The paste hint ends with its placeholder: cleared, deleted or edited.
        let text = self.draft.text();
        self.paste_hint = self
            .paste_hint
            .take()
            .filter(|(number, _)| self.draft.pastes().any(|(id, _)| id == *number));
        if self.completed_prompt.as_ref().is_some_and(|completion| {
            text.strip_prefix('/')
                .and_then(|line| line.split_whitespace().next())
                .is_none_or(|name| name != completion.typed)
        }) {
            self.completed_prompt = None;
        }
        // A cleared draft, by Ctrl+C, Esc twice or a command, leaves the history.
        if text.is_empty() {
            self.browsing = None;
        }
    }

    fn key(&mut self, key: Key, now: Instant, width: usize) -> Vec<Effect> {
        let draft = &mut self.draft;
        match key {
            Key::CtrlC => {
                if self.exit.is_some_and(|(key, _)| key == ExitKey::CtrlC) {
                    self.exit = None;
                    return vec![Effect::Exit];
                }
                // The Esc window, and its notice, run out on their own.
                draft.clear();
                self.exit = Some((ExitKey::CtrlC, now));
            }
            Key::CtrlD if !draft.is_empty() => draft.delete(),
            Key::CtrlD => {
                if self.exit.is_some_and(|(key, _)| key == ExitKey::CtrlD) {
                    return vec![Effect::Exit];
                }
                self.exit = Some((ExitKey::CtrlD, now));
            }
            // Esc on an empty draft draws nothing, also while a second Ctrl+C or Ctrl+D would
            // exit; on a draft typed after Ctrl+C within the Esc window it is the second press
            // (fixtures/terminal/esc-window-ctrlc-120x40.json).
            // rewind-picker-open-cancel-120x40.json: no hint on the first press.
            Key::Esc if draft.is_empty() => {
                if self.exit.is_none() && self.empty_esc.replace(now).is_some() {
                    self.empty_esc = None;
                    return vec![Effect::Rewind];
                }
            }
            Key::Esc if self.esc.is_some() => {
                let text = draft.snapshot(false, false);
                draft.clear();
                self.esc = None;
                self.restart_effort(now);
                return vec![Effect::History(text)];
            }
            Key::Esc => {
                self.esc = Some(now);
                self.restart_effort(now);
            }
            Key::Enter => return self.enter(),
            Key::Newline => draft.insert("\n"),
            Key::CtrlG => return vec![Effect::EditDraft],
            Key::Char(c) => draft.insert(c.encode_utf8(&mut [0; 4])),
            Key::CtrlU => {
                let start = draft.chars()[..draft.cursor()]
                    .iter()
                    .rposition(|&c| c == '\n')
                    .map_or(0, |i| i + 1);
                draft.replace_before_cursor(start, "");
            }
            Key::Backspace => draft.backspace(),
            Key::Delete => draft.delete(),
            Key::Left => draft.left(),
            Key::Right => draft.right(),
            Key::Up => {
                if !draft.up(width) {
                    self.history_up();
                }
            }
            Key::Down => {
                if !draft.down(width) {
                    self.history_down();
                }
            }
            Key::Home => draft.home(width),
            Key::End => draft.end(width),
            Key::Meta('b') => draft.word_left(),
            Key::Meta('f') => draft.word_right(),
            Key::Meta('d') => draft.delete_word_after(),
            Key::MetaBackspace => draft.delete_word_before(),
            Key::MetaEnter => draft.insert("\n"),
            // meta-p opens the model picker, which waits for the Active Model (ADR 0018). The
            // shell takes Shift+Tab before the composer, for the mode cycle.
            Key::Tab
            | Key::BackTab
            | Key::CtrlHome
            | Key::CtrlEnd
            | Key::PageUp
            | Key::PageDown
            | Key::WheelUp
            | Key::WheelDown
            | Key::CtrlP
            | Key::CtrlR
            | Key::CtrlN
            | Key::CtrlA
            | Key::CtrlB
            | Key::CtrlO
            | Key::SendNow
            | Key::Meta(_) => {}
        }
        Vec::new()
    }

    /// Up on the draft's first row: the next older entry of this launch's history in place of the
    /// draft, with the cursor at its end; the draft is kept to come back to.
    fn history_up(&mut self) {
        let index = self.browsing.as_ref().map_or(0, |browse| browse.index) + 1;
        let Some(entry) = self
            .history
            .len()
            .checked_sub(index)
            .map(|at| &self.history[at])
        else {
            return;
        };
        // Paste recall is unmeasured. Keep the original spans and text with each history entry.
        let entry = entry.clone();
        let completion = self.completed_prompt.take();
        let (saved, saved_completion) = match self.browsing.take() {
            Some(browse) => (browse.saved, browse.saved_completion),
            None => (
                (!self.draft.text().trim().is_empty()).then(|| self.draft.clone()),
                completion,
            ),
        };
        self.draft = entry;
        self.browsing = Some(Browse {
            index,
            saved,
            saved_completion,
            entry: self.draft.text(),
        });
    }

    /// Down on the draft's last row while an entry is shown: the next newer entry, or the kept
    /// draft after the newest, with the cursor at its start.
    fn history_down(&mut self) {
        let Some(browse) = self.browsing.take() else {
            return;
        };
        self.completed_prompt = None;
        if browse.index == 1 {
            self.completed_prompt = browse.saved_completion;
            self.draft = browse.saved.unwrap_or_default();
            self.draft.rewind();
            return;
        }
        let index = browse.index - 1;
        self.draft = self.history[self.history.len() - index].clone();
        self.draft.rewind();
        self.browsing = Some(Browse {
            index,
            entry: self.draft.text(),
            ..browse
        });
    }

    /// The label of the upper rule while a history entry is shown unedited: its place counted
    /// from the oldest, of all (fixtures/terminal/composer-keys-queued-120x40.json).
    pub fn history_label(&self) -> Option<String> {
        let browse = self.browsing.as_ref()?;
        let total = self.history.len();
        (self.draft.text() == browse.entry)
            .then(|| format!("History {}/{total}", total + 1 - browse.index))
    }

    /// The keys an open list takes: Up and Down move its selection and wrap, Tab completes, Enter
    /// chooses and Esc closes it. Returns the effects, and whether the list is to be made again
    /// from the draft; `None` when the list does not take the key. The no-match row takes no key:
    /// Esc there arms and clears as with the list closed, and the row stays.
    fn list_key(&mut self, key: Key, now: Instant) -> Option<(Vec<Effect>, bool)> {
        let narrowed = matches!(
            self.list.as_ref(),
            Some(List::Choices { narrowed: true, .. })
        );
        if narrowed && key != Key::Esc {
            return None;
        }
        let down = key == Key::Down;
        match (key, self.list.as_mut()?) {
            (_, List::NoMatch) => None,
            // No recording shows Esc on an argument list; a closed list follows the command
            // menu's recorded Esc (fixtures/discovery/esc-in-filtered-menu.json). A list an edit
            // redrew after ending armed clearing arms it again here, as an ordinary first Esc does.
            (Key::Esc, _) => {
                self.list = None;
                self.dismissed = true;
                if self.redrawn_clearing {
                    self.redrawn_clearing = false;
                    self.esc = Some(now);
                }
                Some((Vec::new(), false))
            }
            (Key::Up | Key::Down, List::Commands { found, selected }) => {
                *selected = Some(step(*selected, found.len(), down));
                Some((Vec::new(), false))
            }
            (
                Key::Up | Key::Down,
                List::Mentions {
                    suggestions,
                    selected,
                    ..
                },
            ) => {
                *selected = Some(step(*selected, suggestions.len(), down));
                Some((Vec::new(), false))
            }
            (
                Key::Up | Key::Down,
                List::Choices {
                    choices, selected, ..
                },
            ) => {
                *selected = Some(step(*selected, choices.len(), down));
                Some((Vec::new(), false))
            }
            // Tab inserts the selected choice, or the first, with no space after it.
            (
                Key::Tab,
                List::Choices {
                    choices, selected, ..
                },
            ) => {
                let choice = choices[selected.unwrap_or(0)];
                self.draft.insert(choice);
                Some((Vec::new(), true))
            }
            // Tab completes the first result when neither a row nor a draft completion is held.
            (Key::Tab, List::Commands { found, selected }) => {
                if let Some(prompt) = self.completed_prompt.as_ref().filter(|prompt| {
                    selected.is_none() && self.draft.text().strip_prefix('/') == Some(&prompt.typed)
                }) {
                    self.draft.set(&format!("/{} ", prompt.typed), true);
                    return Some((Vec::new(), true));
                }
                let found = found[selected.unwrap_or(0)].clone();
                let typed = self.typed(&found);
                self.draft.clear();
                self.draft.insert(&format!("/{typed} "));
                let command = self.catalog.get(found.index);
                self.completed_prompt = command.file.as_ref().map(|_| CompletedPrompt {
                    typed,
                    command: command.clone(),
                });
                Some((Vec::new(), true))
            }
            (
                Key::Enter,
                List::Commands {
                    found,
                    selected: Some(at),
                },
            ) => {
                let found = found[*at].clone();
                Some((self.choose(found), false))
            }
            (Key::Tab, List::Mentions { .. }) => Some(self.complete_mention(true)),
            (Key::Enter, List::Mentions { selected, .. }) if selected.is_some() => {
                Some(self.complete_mention(false))
            }
            _ => None,
        }
    }

    /// Enter on a menu entry: runs the command, or, for one Ryuzi does not run yet, leaves its
    /// name in the draft with the menu closed.
    fn choose(&mut self, found: Found) -> Vec<Effect> {
        let command = self.catalog.get(found.index).clone();
        // The /plugin menu offers "plugins" even on an exact match. Keep
        // the submitted spelling for history and the Session echo.
        if command.name == "plugin"
            && command.file.is_none()
            && command_query(&self.draft.text())
                .is_some_and(|name| self.command_for_draft(name) == Some(&command))
        {
            return self.enter();
        }
        let typed = self.typed(&found);
        let history = vec![Effect::History(format!("/{typed}").as_str().into())];
        if let Some(effects) = self.run(&command, &typed, "", history) {
            return effects;
        }
        self.draft.clear();
        self.draft.insert(&format!("/{}", command.name));
        self.list = None;
        self.dismissed = true;
        Vec::new()
    }

    /// What Tab completes and Enter runs for a menu entry: the alias it shows (evidence 72a1d676,
    /// atab120), unless a user or project command has that name, and its command's name
    /// otherwise. The exception keeps the draft naming the entry's command; it was read from the
    /// reference and is not measured.
    fn typed(&self, found: &Found) -> String {
        let command = self.catalog.get(found.index);
        match &found.alias {
            Some(alias) if self.catalog.find(alias) == Some(command) => alias.clone(),
            _ => command.name.clone(),
        }
    }

    /// Tab or Enter in the @ list. Tab replaces the query with the suggestions' longest common
    /// prefix when that is longer, and keeps the list; otherwise the selected suggestion, or the
    /// first, replaces the query, followed by a space: a path, or an agent's label in quotes.
    fn complete_mention(&mut self, tab: bool) -> (Vec<Effect>, bool) {
        let Some(List::Mentions {
            token,
            suggestions,
            selected,
        }) = self.list.take()
        else {
            return (Vec::new(), false);
        };
        let prefix = mentions::common_prefix(&suggestions);
        if tab && prefix.chars().count() > token.query.chars().count() {
            let text = match token.quoted {
                true => prefix,
                false => mentions::replacement(&prefix, false),
            };
            self.draft.replace_before_cursor(token.start, &text);
            let (chars, cursor) = (self.draft.chars(), self.draft.cursor());
            self.list = mentions::token(chars, cursor)
                .or_else(|| mentions::continued(chars, cursor))
                .map(|token| List::Mentions {
                    token,
                    suggestions,
                    selected,
                });
            return (Vec::new(), false);
        }
        let chosen = suggestions[selected.unwrap_or(0)].text();
        let text = match token.quoted {
            true => format!("{chosen}\" "),
            false => mentions::replacement(&chosen, true),
        };
        self.draft.replace_before_cursor(token.start, &text);
        (Vec::new(), true)
    }

    /// Makes the list again from the draft: the command menu while the draft is '/' and a word,
    /// a command's choices while it is the command's name and a space, the @ list while the
    /// cursor ends an @ token, or, while the @ list is open, a word it goes on listing for. A
    /// selection is kept when the list is the same, unless the text was `edited`. `now` is when.
    fn refresh(&mut self, edited: bool, now: Instant) {
        let old = self.list.take();
        if self.dismissed {
            return;
        }
        let text = self.draft.text();
        let open = matches!(old, Some(List::Mentions { .. }));
        // A trailing space keeps a partial name's matches (/he ), but an
        // exact command owns the space for its choices or argument hint.
        let query = command_query(&text).or_else(|| {
            let name = command_query(text.strip_suffix(' ')?)?;
            (!name.is_empty() && self.command_for_draft(name).is_none()).then_some(name)
        });
        let list = match query {
            Some(query) => self.commands(query),
            None => match self.choices(&text) {
                Some(choices) => Some(choices),
                None => match mentions::token(self.draft.chars(), self.draft.cursor()) {
                    Some(token) => self.mentions(token, now),
                    // An empty word, as after a bare '@', closes the list.
                    None if open => {
                        match mentions::continued(self.draft.chars(), self.draft.cursor()) {
                            Some(token) if !token.query.is_empty() => self.mentions(token, now),
                            _ => None,
                        }
                    }
                    None => None,
                },
            },
        };
        self.list = match (list, old) {
            (
                Some(List::Commands { found, .. }),
                Some(List::Commands {
                    found: was,
                    selected,
                }),
            ) if !edited && found == was => Some(List::Commands { found, selected }),
            (
                Some(List::Mentions {
                    token, suggestions, ..
                }),
                Some(List::Mentions {
                    suggestions: was,
                    selected,
                    ..
                }),
            ) if !edited => {
                let selected =
                    selected.and_then(|at| suggestions.iter().position(|s| *s == was[at]));
                Some(List::Mentions {
                    token,
                    suggestions,
                    selected,
                })
            }
            (
                Some(List::Choices {
                    choices,
                    described,
                    narrowed,
                    selected: _,
                }),
                Some(List::Choices {
                    choices: was,
                    selected,
                    ..
                }),
            ) if !edited && choices == was => Some(List::Choices {
                choices,
                described,
                narrowed,
                selected,
            }),
            (list, _) => list,
        };
    }

    /// The command menu for `query`, which is to be a name: the first match is selected when the
    /// query leads it, and nothing otherwise.
    fn commands(&self, query: &str) -> Option<List> {
        if !command::is_name(query) {
            return None;
        }
        let found = match query.is_empty() {
            true => self.catalog.listed(),
            false => self.catalog.search(query),
        };
        match found.first() {
            Some(first) => {
                let selected = if self.replaced_prompt.is_some() {
                    None
                } else if let Some(prompt) = self
                    .completed_prompt
                    .as_ref()
                    .filter(|prompt| prompt.typed == query)
                {
                    self.row_for(&found, prompt)
                } else {
                    command::leads(self.catalog.get(first.index), query).then_some(0)
                };
                Some(List::Commands { selected, found })
            }
            None => (!query.is_empty()).then_some(List::NoMatch),
        }
    }

    /// The choices of the command the draft names, narrowed by the start of an argument word,
    /// with the cursor at the end of the draft.
    fn choices(&self, text: &str) -> Option<List> {
        if self.draft.cursor() != text.chars().count() {
            return None;
        }
        let rest = text.strip_prefix('/')?;
        let (name, query) = rest.split_once(' ')?;
        if name.is_empty() || query.contains(char::is_whitespace) {
            return None;
        }
        let command = self.command_for_draft(name)?;
        let available = command.choices_for(&self.effort_levels);
        if available.contains(&query) {
            return None;
        }
        let choices: Vec<&'static str> = available
            .into_iter()
            .filter(|choice| choice.starts_with(query))
            .collect();
        if choices.is_empty() {
            return None;
        }
        let described = choices
            .iter()
            .any(|choice| command.choice_description(choice).is_some());
        Some(List::Choices {
            choices,
            described,
            narrowed: !query.is_empty(),
            selected: None,
        })
    }

    /// The @ list for `token`: a bare '@' lists the launch folder's entries and the agents, a
    /// query the paths of the index and the agents that match it. The first '@' starts reading
    /// the index at `now`.
    fn mentions(&mut self, token: Token, now: Instant) -> Option<List> {
        let files = self.files.as_mut()?;
        files.start(now);
        if files.poll(now) == Look::Failed {
            self.notices.push(Entry::Notice(INDEX_FAILED.into()));
        }
        let files = self.files.as_ref()?;
        let suggestions = match (token.query.is_empty(), &files.index) {
            (true, _) => mention::listing(files.source.top_level(), &self.agents),
            (false, Reading::Done(index)) => {
                mention::suggestions(index, &self.agents, &token.query)
            }
            (false, _) => {
                mention::suggestions(&mention::Index::default(), &self.agents, &token.query)
            }
        };
        (!suggestions.is_empty()).then_some(List::Mentions {
            token,
            suggestions,
            selected: None,
        })
    }

    /// Enter after a backslash replaces it with a newline. Enter on a command runs it; on an
    /// unknown one it adds a notice to the transcript, with the name it most likely meant, and
    /// another with its arguments; on a lone '/' the form of a command. Both clear the draft and
    /// keep its line in the history as typed, without its trailing spaces, unless the text after
    /// '/' holds secret-like text (fixtures/discovery/history-line-as-typed-120x40.json,
    /// slash-args-row-120x40.json). The shell queues prompts while a Turn runs.
    fn enter(&mut self) -> Vec<Effect> {
        if self.draft.before_cursor() == Some('\\') {
            self.draft.backspace();
            self.draft.insert("\n");
            return vec![Effect::BackslashReturn];
        }
        let typed = self.draft.text();
        let text = typed.trim();
        let Some(line) = text.strip_prefix('/').filter(|line| !line.starts_with('/')) else {
            if text.is_empty() {
                return Vec::new();
            }
            // A leading line break survives in the request, but not in the
            // transcript (keys-before-question-120x40.json, text).
            let prompt = self.draft.snapshot(!typed.starts_with('\n'), true);
            self.draft.clear();
            return vec![Effect::History(prompt.clone()), Effect::Submit(prompt)];
        };
        let history: Vec<Effect> = match secret::holds(line) {
            true => Vec::new(),
            false => vec![Effect::History(self.draft.snapshot(false, true))],
        };
        if line.is_empty() {
            self.draft.clear();
            let form = Effect::Transcript(Entry::Row(COMMAND_FORM.into()));
            return history.into_iter().chain([form]).collect();
        }
        let (name, args) = match line.split_once(char::is_whitespace) {
            Some((name, args)) => (name, args.trim()),
            None => (line, ""),
        };
        if name.is_empty() {
            return Vec::new();
        }
        let command = self.command_for_draft(name).cloned();
        match command {
            Some(command) => self.run(&command, name, args, history).unwrap_or_default(),
            None => {
                let mut effects = history;
                effects.extend(
                    self.unknown_command(name, args)
                        .into_iter()
                        .map(Effect::Transcript),
                );
                self.draft.clear();
                effects
            }
        }
    }

    pub(super) fn unknown_command(&self, name: &str, args: &str) -> Vec<Entry> {
        let notice = match self.catalog.suggest(name).filter(|meant| meant != name) {
            Some(meant) => format!("Unknown command: /{name}. Did you mean /{meant}?"),
            None => format!("Unknown command: /{name}"),
        };
        Self::command_notice(notice, "unknown skill", args)
    }

    pub(super) fn replaced_command(name: &str, args: &str) -> Vec<Entry> {
        Self::command_notice(
            format!("/{name} changed. Select it again to run it."),
            &format!("/{name}"),
            args,
        )
    }

    fn command_notice(notice: String, from: &str, args: &str) -> Vec<Entry> {
        let mut entries = vec![Entry::Notice(notice)];
        if !args.is_empty() {
            entries.push(Entry::Notice(format!(
                "Args from {from}: {}",
                secret::masked(args)
            )));
        }
        entries
    }

    /// Runs `command`, typed as `typed` with `args`, after the `history` effects that keep the
    /// line; `None` for a command Ryuzi does not run yet. The transcript shows the line as
    /// '/name args'. A command that only serves the comparator's vendor-hosted service adds a
    /// notice that it is not available (ADR 0038, ADR 0022), followed by its arguments, with
    /// secret-like text replaced, when the comparator never lists it; a value outside a
    /// command's choices is refused under the line (evidence
    /// ce804774-6b60-4c80-8277-94b3ffea864b, spaces120; fixtures/discovery/
    /// slash-args-row-120x40.json).
    fn run(
        &mut self,
        command: &Command,
        typed: &str,
        args: &str,
        history: Vec<Effect>,
    ) -> Option<Vec<Effect>> {
        let line = match args.is_empty() {
            true => format!("/{typed}"),
            false => format!("/{typed} {args}"),
        };
        let mut effects = history;
        if command.hosted() {
            let notice = format!("/{} is not available in Ryuzi.", command.name);
            effects.push(Effect::Transcript(Entry::Notice(notice)));
            // The comparator's refusal of a command it never lists names the arguments in a
            // second notice, as for an unknown name.
            if command.listing() == Listing::Never && !args.is_empty() {
                let notice = format!("Args from /{typed}: {}", secret::masked(args));
                effects.push(Effect::Transcript(Entry::Notice(notice)));
            }
            self.draft.clear();
            self.list = None;
            return Some(effects);
        }
        if let Some(refusal) = command.refusal(args) {
            self.draft.clear();
            self.list = None;
            effects.push(Effect::Transcript(Entry::Submitted {
                line,
                result: vec![refusal],
            }));
            return Some(effects);
        }
        let effect = match (command.name.as_str(), args) {
            _ if command.file.is_some() || command.name == "debug" => {
                Effect::SubmitCommand(Invocation {
                    command: command.clone(),
                    args: args.to_owned(),
                    line: line.clone(),
                })
            }
            ("memory", _) => Effect::Memory,
            ("help", "") => Effect::Help(menu::help_commands(&self.catalog), self.classic),
            ("usage", "") => Effect::Usage,
            ("status", "") => Effect::Status,
            ("plugin", "") => Effect::PluginPanel(line.clone()),
            ("tasks", "") => {
                effects.clear();
                self.effort_notice = None;
                Effect::Tasks
            }
            ("hooks", "") => {
                effects.clear(); // Browsing hooks leaves no history file.
                self.effort_notice = None;
                Effect::Hooks
            }
            ("mcp", "") if self.mcp_configured => {
                effects.clear(); // Browsing MCP servers leaves no history file.
                self.effort_notice = None;
                Effect::Mcp
            }
            ("skills", "") => {
                effects.clear(); // Read-only, including the on-disk command history.
                Effect::SkillPanel(super::skills::panel_entries(&self.catalog))
            }
            ("rewind", _) => Effect::Rewind,
            ("resume", "") => Effect::Resume(Resume::Picker(line.clone())),
            ("resume", value) if self.has_session_store => Effect::Resume(Resume::Argument {
                line: line.clone(),
                value: value.to_owned(),
            }),
            ("rename", name) => Effect::Rename(line.clone(), name.to_owned()),
            ("context", args) => Effect::Context {
                line: line.clone(),
                all: args == "all",
            },
            ("compact", args) => Effect::Compact {
                line: line.clone(),
                args: args.to_owned(),
            },
            ("reload-skills", _) => Effect::ReloadSkills(line.clone()),
            ("exit", _) => Effect::Exit,
            ("clear", "") => Effect::Clear(line.clone()),
            ("export", filename) => Effect::Export {
                line: line.clone(),
                filename: filename.to_owned(),
            },
            ("tui", "classic") => Effect::Switch(Renderer::Classic, line.clone()),
            ("tui", "fullscreen") => Effect::Switch(Renderer::Fullscreen, line.clone()),
            ("login" | "connect", provider) => Effect::Login {
                provider: provider.to_owned(),
                line: line.clone(),
            },
            ("logout", provider) => Effect::Logout {
                provider: provider.to_owned(),
                line: line.clone(),
            },
            ("effort", level) => Effect::Effort {
                level: level.to_owned(),
                line: line.clone(),
            },
            ("model", selector) => Effect::Model {
                selector: selector.to_owned(),
                line: line.clone(),
            },
            ("permissions", _) => Effect::Permissions { line: line.clone() },
            ("add-dir", path) => Effect::AddDirectory {
                path: path.to_owned(),
                line: line.clone(),
            },
            _ => return None,
        };
        self.draft.clear();
        self.list = None;
        effects.push(effect);
        Some(effects)
    }

    /// The open list as the view draws it. A user's or project's command shows where it comes
    /// from after its description, and the description column follows the listed names.
    pub fn menu(&self) -> Option<Menu> {
        match self.list.as_ref()? {
            List::Commands { found, selected } => Some(Menu::Commands {
                items: found
                    .iter()
                    .map(|found| {
                        let command = self.catalog.get(found.index);
                        let label = match &found.alias {
                            Some(alias) => format!("/{} ({alias})", command.name),
                            None => format!("/{}", command.name),
                        };
                        let description = menu::description(command);
                        Item { label, description }
                    })
                    .collect(),
                selected: *selected,
                column: self.column,
            }),
            List::NoMatch => Some(Menu::NoMatch(self.draft.text())),
            List::Mentions {
                suggestions,
                selected,
                ..
            } => Some(Menu::Mentions {
                suggestions: suggestions.clone(),
                selected: *selected,
            }),
            List::Choices {
                choices,
                described,
                selected,
                ..
            } => Some(if *described {
                let text = self.draft.text();
                let command = text
                    .strip_prefix('/')
                    .and_then(|rest| rest.split_once(' '))
                    .map(|(name, _)| name)
                    .and_then(|name| self.command_for_draft(name));
                Menu::Commands {
                    items: choices
                        .iter()
                        .map(|choice| Item {
                            label: (*choice).to_owned(),
                            description: command
                                .and_then(|command| command.choice_description(choice))
                                .unwrap_or_default()
                                .to_owned(),
                        })
                        .collect(),
                    selected: *selected,
                    column: CHOICE_COLUMN,
                }
            } else {
                Menu::Choices {
                    choices: choices.iter().map(|choice| (*choice).to_owned()).collect(),
                    selected: *selected,
                }
            }),
        }
    }

    /// The argument hint shown after the draft while it is a command's name and one space, as
    /// Tab leaves it.
    pub fn hint(&self) -> Option<String> {
        let text = self.draft.text();
        let name = text.strip_prefix('/')?.strip_suffix(' ')?;
        if name.is_empty() || name.contains(char::is_whitespace) {
            return None;
        }
        self.command_for_draft(name)?.hint.clone()
    }

    fn command_for_draft(&self, name: &str) -> Option<&Command> {
        self.completed_prompt
            .as_ref()
            .filter(|completion| completion.typed == name)
            .map(|completion| &completion.command)
            .or_else(|| self.catalog.find(name))
    }

    /// Inserts a paste, or a placeholder for it when it is long. A paste of the last placeholder's
    /// text, while that placeholder is the draft's highest-numbered, expands it in place instead,
    /// the cursor after the text, with or without the hint showing
    /// (fixtures/terminal/second-paste-expand-120x40.json).
    fn paste(&mut self, text: &str, now: Instant, rows: usize) {
        let text = normalize_paste(text, true);
        if self.draft.expand_repeat(self.pastes, &text) {
            return;
        }
        let breaks = text.matches('\n').count();
        let most = PASTE_BREAKS.min(rows.saturating_sub(PASTE_ROWS_KEPT));
        if text.chars().count() <= PASTE_LIMIT && breaks <= most {
            self.draft.insert(&text);
            return;
        }
        self.pastes += 1;
        self.draft.insert_paste(self.pastes, breaks, text);
        self.paste_hint = Some((self.pastes, now));
    }

    /// Ends the windows and hints whose time is over, and makes the list again when the index
    /// it waited for has arrived.
    pub fn expire(&mut self, now: Instant) {
        let look = self
            .files
            .as_mut()
            .map_or(Look::Nothing, |files| files.poll(now));
        if look == Look::Failed {
            self.notices.push(Entry::Notice(INDEX_FAILED.into()));
        }
        // Mid-write, the list is made after the write's last character.
        if look != Look::Nothing && self.owed.is_none() {
            self.refresh(false, now);
        }
        let over = |since: Option<Instant>, period| since.filter(|since| now < *since + period);
        self.bypass_notice = self.bypass_notice.filter(|end| now < *end);
        self.exit = self.exit.filter(|(_, since)| now < *since + EXIT_WINDOW);
        self.esc = over(self.esc, ESC_WINDOW);
        self.empty_esc = over(self.empty_esc, ESC_WINDOW);
        self.editor_hint = over(self.editor_hint, EDITOR_HINT);
        if self
            .effort_notice
            .as_ref()
            .is_some_and(|(end, _)| now >= *end)
        {
            self.effort_notice = None;
        }
        self.paste_hint = self
            .paste_hint
            .take()
            .filter(|(_, since)| now < *since + PASTE_HINT);
    }

    /// The notices the composer has for the transcript, oldest first; taking them empties the
    /// queue.
    pub fn take_notices(&mut self) -> Vec<Entry> {
        std::mem::take(&mut self.notices)
    }

    /// When the next window or hint ends.
    pub fn deadline(&self) -> Option<Instant> {
        [
            self.exit.map(|(_, since)| since + EXIT_WINDOW),
            self.esc.map(|since| since + ESC_WINDOW),
            self.editor_hint.map(|since| since + EDITOR_HINT),
            self.bypass_notice,
            self.effort_notice.as_ref().map(|(end, _)| *end),
            self.paste_hint
                .as_ref()
                .map(|(_, since)| *since + PASTE_HINT),
            self.files.as_ref().and_then(Files::next_look),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// The disabled notice precedes the effort indicator on row 35. The
    /// snapshots bracket its timeout between 6.5 and 9.9 seconds.
    pub fn bypass_disabled(&mut self) {
        self.bypass_notice = Some(Instant::now() + Duration::from_secs(8));
    }

    /// The launch or a picker can post a timed effort notice; a panel clears it.
    pub fn post_effort(&mut self, effort: Option<String>) {
        self.effort_notice = effort.map(|text| (Instant::now() + EFFORT_NOTICE, text));
    }

    pub(super) fn has_effort_notice(&self) -> bool {
        self.effort_notice.is_some()
    }

    /// Immediate hints give an unexpired notice a fresh timeout when the last hint
    /// ends, including when a key dismisses it early (slash-menu-120x40.json).
    fn restart_effort(&mut self, now: Instant) {
        if let Some((end, _)) = &mut self.effort_notice {
            let esc = self.esc.map(|since| since + ESC_WINDOW);
            let editor = self.editor_hint.map(|since| since + EDITOR_HINT);
            *end = esc.max(editor).unwrap_or(now) + EFFORT_NOTICE;
        }
    }

    pub(super) fn interrupt_hint(&self) -> Option<&'static str> {
        matches!(self.exit, Some((ExitKey::CtrlC, _))).then_some("  Press Ctrl-C again to exit")
    }

    /// The hint on the left of the footer row.
    pub fn footer(&self) -> Option<&'static str> {
        match self.exit {
            Some((ExitKey::CtrlC, _)) => self.interrupt_hint(),
            Some((ExitKey::CtrlD, _)) => Some("  Press Ctrl-D again to exit"),
            None => self.paste_hint.as_ref().map(|_| "  paste again to expand"),
        }
    }

    /// The notice on the right: above the draft in the fullscreen renderer, at the end of the
    /// footer row in the classic one.
    pub fn notice(&self) -> Option<String> {
        if self.esc.is_some() {
            return Some("esc again to clear".into());
        }
        if self.bypass_notice.is_some() {
            return Some("Bypass permissions mode was disabled by settings".into());
        }
        self.editor_hint
            .map(|_| format!("ctrl+g to edit in {}", editor_name()))
            .or_else(|| self.effort_notice.as_ref().map(|(_, text)| text.clone()))
    }
}

/// The description column of the command menu, from the names `catalog` lists unfiltered.
fn listed_column(catalog: &Catalog) -> usize {
    let labels: Vec<String> = catalog
        .listed()
        .iter()
        .map(|found| format!("/{}", catalog.get(found.index).name))
        .collect();
    menu::column(labels.iter().map(String::as_str))
}

/// The query of the command menu: what follows a leading '/' in a draft without whitespace.
fn command_query(text: &str) -> Option<&str> {
    let query = text.strip_prefix('/')?;
    (!query.contains(char::is_whitespace)).then_some(query)
}

/// The next or previous of `count` entries after `at`, wrapping at either end; with nothing
/// selected, the first or the last.
fn step(at: Option<usize>, count: usize, down: bool) -> usize {
    match (at, down) {
        (Some(at), true) => (at + 1) % count,
        (Some(at), false) => (at + count - 1) % count,
        (None, true) => 0,
        (None, false) => count - 1,
    }
}

/// Normalizes pasted text before insertion: strips ANSI/C1 escape sequences and control
/// characters (chunk-jejvrp4j.js `eW`, chunk-v9kwstek.js `hr`/`Zl`), expands tabs to four spaces
/// (chunk-7efwbsvy.js `NC`), and either normalizes CR/CRLF line breaks to LF (`multiline`) or
/// removes them.
pub(super) fn normalize_paste(text: &str, multiline: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for next in chars.by_ref() {
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                }
                Some(']' | 'P' | 'X' | '^' | '_') => {
                    chars.next();
                    while let Some(next) = chars.next() {
                        if next == '\x07' {
                            break;
                        }
                        if next == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\u{9b}' => {
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
            '\u{90}' | '\u{98}' | '\u{9d}'..='\u{9f}' => {
                while let Some(next) = chars.next() {
                    if matches!(next, '\x07' | '\u{9c}') {
                        break;
                    }
                    if next == '\x1b' && chars.peek() == Some(&'\\') {
                        chars.next();
                        break;
                    }
                }
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                if multiline {
                    out.push('\n');
                }
            }
            '\n' => {
                if multiline {
                    out.push('\n');
                }
            }
            '\t' => out.push_str("    "),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// The name of the editor ctrl+g would open.
pub(super) fn editor_name() -> String {
    command_name(&editor_command())
}

pub(super) fn editor_command() -> String {
    selected_editor(
        env::var("VISUAL").ok(),
        env::var("EDITOR").ok(),
        if cfg!(windows) {
            "start /wait notepad"
        } else {
            "vi"
        },
    )
}

fn selected_editor(visual: Option<String>, editor: Option<String>, fallback: &str) -> String {
    let values = [visual, editor];
    values
        .iter()
        .flatten()
        .map(String::as_str)
        .map(trimmed)
        .find(|value| !value.is_empty())
        .unwrap_or(fallback)
        .to_owned()
}

#[cfg(test)]
fn named_editor(visual: Option<String>, editor: Option<String>) -> String {
    // The name fixtures exercise the Windows fallback on every test host.
    command_name(&selected_editor(visual, editor, "start /wait notepad"))
}

/// The editor command is VISUAL, trimmed, if that is not empty, else EDITOR so, else
/// 'start /wait notepad', as the comparator reads both variables
/// (fixtures/terminal/editor-name-trim-and-ide-keys-120x40.json). Its name comes from the IDE
/// table by the whole command (fixtures/terminal/editor-ide-name-hint-120x40.json); else from
/// a table by the whole command, lowercased; else by the base name of its first space-separated
/// word, lowercased; else it is that lowercased base name with its first letter capitalized, or
/// the whole command so when it has no base name (fixtures/terminal/editor-name-hint-120x40.json).
pub(super) fn command_name(command: &str) -> String {
    const IDES: [(&str, &str); 18] = [
        ("cursor", "Cursor"),
        ("windsurf", "Devin Desktop"),
        ("vscode", "VS Code"),
        ("intellij", "IntelliJ IDEA"),
        ("pycharm", "PyCharm"),
        ("webstorm", "WebStorm"),
        ("phpstorm", "PhpStorm"),
        ("rubymine", "RubyMine"),
        ("clion", "CLion"),
        ("goland", "GoLand"),
        ("rider", "Rider"),
        ("datagrip", "DataGrip"),
        ("appcode", "AppCode"),
        ("dataspell", "DataSpell"),
        ("aqua", "Aqua"),
        ("gateway", "Gateway"),
        ("fleet", "Fleet"),
        ("androidstudio", "Android Studio"),
    ];
    const NAMES: [(&str, &str); 12] = [
        ("code", "VS Code"),
        ("cursor", "Cursor"),
        ("windsurf", "Devin Desktop"),
        ("antigravity", "Antigravity"),
        ("vi", "Vim"),
        ("vim", "Vim"),
        ("nano", "nano"),
        ("notepad", "Notepad"),
        ("start /wait notepad", "Notepad"),
        ("emacs", "Emacs"),
        ("subl", "Sublime Text"),
        ("atom", "Atom"),
    ];
    let look_up = |key: &str| {
        NAMES
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, shown)| shown)
    };
    if let Some((_, shown)) = IDES.iter().find(|(key, _)| *key == command) {
        return (*shown).to_owned();
    }
    if let Some(shown) = look_up(&command.to_lowercase()) {
        return (*shown).to_owned();
    }
    let first = command.split(' ').next().unwrap_or_default();
    let base = Path::new(first)
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .filter(|name| !name.is_empty());
    let capitalized = |text: &str| {
        let mut chars = text.chars();
        chars
            .next()
            .map(|c| c.to_uppercase().chain(chars).collect())
            .unwrap_or_default()
    };
    match base {
        Some(base) => look_up(&base).map_or_else(|| capitalized(&base), |shown| (*shown).into()),
        None => capitalized(&command.to_lowercase()),
    }
}

/// `value` without the whitespace at either end that JavaScript's trim removes, as the comparator
/// trims what it reads from the environment: Unicode's white space but U+0085, and U+FEFF
/// (fixtures/terminal/editor-name-trim-and-ide-keys-120x40.json measured U+FEFF and U+00A0
/// trimmed and U+0085 kept).
fn trimmed(value: &str) -> &str {
    value.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::command::Origin;
    use std::sync::{Arc, Condvar, Mutex};
    use std::thread;

    const WIDTH: usize = 116;

    fn fresh() -> Composer {
        Composer::new(Catalog::new(Vec::new(), Vec::new(), false), None)
    }
    const ROWS: usize = 40;

    fn press(composer: &mut Composer, key: Key, at: Instant) -> Vec<Effect> {
        composer.handle(Input::Key(key), at, WIDTH, ROWS)
    }

    fn typed(composer: &mut Composer, text: &str, at: Instant) {
        for c in text.chars() {
            press(composer, Key::Char(c), at);
        }
    }

    #[test]
    fn ctrl_c_clears_the_draft_and_a_second_within_the_window_exits() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "draft", start);
        assert!(press(&mut composer, Key::CtrlC, start).is_empty());
        assert!(composer.draft().is_empty());
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
        let later = start + Duration::from_millis(900);
        composer.expire(later);
        assert_eq!(composer.footer(), None);
        assert!(press(&mut composer, Key::CtrlC, later).is_empty());
        let exit = press(
            &mut composer,
            Key::CtrlC,
            later + Duration::from_millis(300),
        );
        assert_eq!(exit, [Effect::Exit]);
    }

    #[test]
    fn ctrl_d_deletes_forward_in_a_draft_and_exits_from_an_empty_one() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "draft", start);
        press(&mut composer, Key::Home, start);
        press(&mut composer, Key::CtrlD, start);
        assert_eq!(composer.draft().text(), "raft");
        assert_eq!(composer.footer(), None);
        press(&mut composer, Key::CtrlC, start);
        press(&mut composer, Key::CtrlD, start);
        assert_eq!(composer.footer(), Some("  Press Ctrl-D again to exit"));
        assert_eq!(press(&mut composer, Key::CtrlD, start), [Effect::Exit]);
    }

    #[test]
    fn esc_twice_clears_the_draft_into_the_history() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "draft text", start);
        assert!(press(&mut composer, Key::Esc, start).is_empty());
        assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
        // A key between the two does not end the window.
        typed(&mut composer, "b", start);
        assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
        let effects = press(&mut composer, Key::Esc, start + Duration::from_millis(500));
        assert_eq!(effects, [Effect::History("draft textb".into())]);
        assert!(composer.draft().is_empty());
    }

    #[test]
    fn esc_does_nothing_in_the_exit_window_or_on_an_empty_draft() {
        let start = Instant::now();
        let mut composer = fresh();
        press(&mut composer, Key::Esc, start);
        assert_eq!(composer.notice(), None);
        press(&mut composer, Key::CtrlC, start);
        press(&mut composer, Key::Esc, start);
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
        assert_eq!(press(&mut composer, Key::CtrlC, start), [Effect::Exit]);
    }

    #[test]
    fn ctrl_c_leaves_the_esc_window_to_run_out() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "draft text", start);
        press(&mut composer, Key::Esc, start);
        press(
            &mut composer,
            Key::CtrlC,
            start + Duration::from_millis(400),
        );
        assert!(composer.draft().is_empty());
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
        assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
        composer.expire(start + Duration::from_millis(810));
        assert_eq!(composer.notice(), None);
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
    }

    #[test]
    fn the_editor_hint_starts_with_a_second_line_and_ends_with_it() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "a", start);
        press(&mut composer, Key::Newline, start);
        assert!(composer.notice().is_some());
        // A further line does not restart it.
        let later = start + Duration::from_secs(3);
        press(&mut composer, Key::Newline, later);
        composer.expire(start + Duration::from_millis(5100));
        assert_eq!(composer.notice(), None);
        // Back to one line and down again, it starts over.
        press(&mut composer, Key::Backspace, later);
        press(&mut composer, Key::Backspace, later);
        press(&mut composer, Key::Newline, later);
        assert!(composer.notice().is_some());
        press(&mut composer, Key::Backspace, later);
        assert_eq!(composer.notice(), None);
    }

    #[test]
    fn a_trailing_backslash_and_enter_insert_a_newline() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "two\\", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [Effect::BackslashReturn]
        );
        assert_eq!(composer.draft().text(), "two\n");
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [Effect::History("two".into()), Effect::Submit("two".into())]
        );
        assert!(composer.draft().is_empty());
    }

    #[test]
    fn enter_submits_a_nonempty_prompt_to_the_shell() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "  Say hello. ", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("Say hello.".into()),
                Effect::Submit("Say hello.".into())
            ]
        );
        typed(&mut composer, "   ", start);
        assert!(press(&mut composer, Key::Enter, start).is_empty());
    }

    #[test]
    fn commands_run_on_enter_and_are_kept_in_the_history() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/tui classic", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/tui classic".into()),
                Effect::Switch(Renderer::Classic, "/tui classic".into())
            ]
        );
        assert!(composer.draft().is_empty());
        typed(&mut composer, "/exit", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [Effect::History("/exit".into()), Effect::Exit]
        );
    }

    #[test]
    fn a_typed_command_keeps_its_line_in_the_history_as_typed() {
        // Evidence ce804774-6b60-4c80-8277-94b3ffea864b, spaces120: with two spaces after the
        // name, the comparator's history.jsonl keeps '/color  mauve' and '/upgrade  now' as typed,
        // as it keeps an unknown name's line, while its transcript shows '❯ /color mauve'. Under
        // its refusal of /upgrade, a command it never lists, it adds the arguments in a second
        // notice.
        let start = Instant::now();
        let mut composer = fresh();
        let enter = |composer: &mut Composer, text: &str| {
            typed(composer, text, start);
            press(composer, Key::Enter, start)
        };
        let notice = |text: &str| Effect::Transcript(Entry::Notice(text.into()));
        assert_eq!(
            enter(&mut composer, "/color  mauve"),
            [
                Effect::History("/color  mauve".into()),
                Effect::Transcript(Entry::Submitted {
                    line: "/color mauve".into(),
                    result: vec!["\"mauve\" isn't an available color. Options: red, blue, green, yellow, purple, orange, pink, cyan, default".into()],
                }),
            ]
        );
        assert_eq!(
            enter(&mut composer, "/upgrade  now"),
            [
                Effect::History("/upgrade  now".into()),
                notice("/upgrade is not available in Ryuzi."),
                notice("Args from /upgrade: now"),
            ]
        );
        assert_eq!(
            enter(&mut composer, "/upgrade"),
            [
                Effect::History("/upgrade".into()),
                notice("/upgrade is not available in Ryuzi."),
            ]
        );
        // A hosted command the comparator lists and runs gives only ADR 0038's line.
        assert_eq!(
            enter(&mut composer, "/radio  extra   spaces"),
            [
                Effect::History("/radio  extra   spaces".into()),
                notice("/radio is not available in Ryuzi."),
            ]
        );
        assert_eq!(
            enter(&mut composer, "/tui  classic"),
            [
                Effect::History("/tui  classic".into()),
                Effect::Switch(Renderer::Classic, "/tui classic".into()),
            ]
        );
        assert!(composer.draft().is_empty());
        // fixtures/discovery/history-line-as-typed-120x40.json: leading spaces stay in the
        // history line, trailing ones do not.
        assert_eq!(
            enter(&mut composer, "  /tui fullscreen  "),
            [
                Effect::History("  /tui fullscreen".into()),
                Effect::Switch(Renderer::Fullscreen, "/tui fullscreen".into()),
            ]
        );
        assert_eq!(
            enter(&mut composer, "  /nosuch  x  "),
            [
                Effect::History("  /nosuch  x".into()),
                notice("Unknown command: /nosuch"),
                notice("Args from unknown skill: x"),
            ]
        );
    }

    /// The comparator's off-for-setup commands besides /logout (fixtures/discovery/
    /// slash-args-row-120x40.json, launches 2 to 5).
    const OFF_FOR_SETUP: [&str; 27] = [
        "advisor",
        "artifact-capabilities",
        "artifact-diagramming",
        "artifacts",
        "autofix-pr",
        "chrome",
        "claude-in-chrome",
        "design",
        "design-login",
        "design-sync",
        "desktop",
        "import",
        "install-github-app",
        "install-slack-app",
        "privacy-settings",
        "rate-limit-options",
        "remote-control",
        "remote-env",
        "schedule",
        "skill-doctor",
        "slides",
        "teleport",
        "ultrareview",
        "upgrade",
        "usage-credits",
        "voice",
        "web-setup",
    ];

    #[test]
    fn each_refusal_names_its_arguments_with_secrets_masked() {
        // slash-args-row-120x40.json: every off-for-setup name typed with an argument is refused
        // (ADR 0038 gives Ryuzi's line in place of the reason) and the arguments follow, ends
        // trimmed and secret-like text replaced. A line that holds a secret is kept out of the
        // history.
        let start = Instant::now();
        let mut composer = fresh();
        let enter = |composer: &mut Composer, text: &str| {
            typed(composer, text, start);
            press(composer, Key::Enter, start)
        };
        let notice = |text: &str| Effect::Transcript(Entry::Notice(text.into()));
        for name in OFF_FOR_SETUP {
            assert_eq!(
                enter(&mut composer, &format!("/{name} x")),
                [
                    Effect::History(format!("/{name} x").as_str().into()),
                    notice(&format!("/{name} is not available in Ryuzi.")),
                    notice(&format!("Args from /{name}: x")),
                ],
                "/{name}"
            );
            assert_eq!(
                enter(&mut composer, &format!("/{name}")),
                [
                    Effect::History(format!("/{name}").as_str().into()),
                    notice(&format!("/{name} is not available in Ryuzi.")),
                ],
                "/{name}"
            );
        }
        let key = ["sk-ant-", "PROBE0FAKE0TOKEN0000"].concat();
        let github = ["ghp_", "PROBE0FAKE0TOKEN0000000000"].concat();
        let aws = ["AKIA", "PROBEFAKE0000000"].concat();
        for (arguments, shown) in [
            (key.clone(), "<token>"),
            ("Bearer PROBE0FAKE0TOKEN00".to_string(), "Bearer <token>"),
            (github, "<token>"),
            (aws, "<token>"),
            (format!("key={key} rest"), "key=<token> rest"),
        ] {
            assert_eq!(
                enter(&mut composer, &format!("/upgrade {arguments}")),
                [
                    notice("/upgrade is not available in Ryuzi."),
                    notice(&format!("Args from /upgrade: {shown}")),
                ],
                "{arguments}"
            );
        }
        assert_eq!(
            enter(&mut composer, "/upgrade sk-short"),
            [
                Effect::History("/upgrade sk-short".into()),
                notice("/upgrade is not available in Ryuzi."),
                notice("Args from /upgrade: sk-short"),
            ]
        );
        assert_eq!(
            enter(&mut composer, &format!("/design {key}")),
            [
                notice("/design is not available in Ryuzi."),
                notice("Args from /design: <token>"),
            ]
        );
        assert_eq!(
            enter(&mut composer, &format!("/nosuch {key}")),
            [
                notice("Unknown command: /nosuch"),
                notice("Args from unknown skill: <token>"),
            ]
        );
        // The name is looked up in its own case, and a hidden name is never suggested.
        assert_eq!(
            enter(&mut composer, "/Upgrade x"),
            [
                Effect::History("/Upgrade x".into()),
                notice("Unknown command: /Upgrade"),
                notice("Args from unknown skill: x"),
            ]
        );
        assert_eq!(
            enter(&mut composer, "/upgrade   a  b  "),
            [
                Effect::History("/upgrade   a  b".into()),
                notice("/upgrade is not available in Ryuzi."),
                notice("Args from /upgrade: a  b"),
            ]
        );
        // A hidden exact-name built-in typed with an argument gets no arguments row.
        let hidden = enter(&mut composer, "/agents now");
        assert!(
            !hidden.iter().any(|effect| matches!(
                effect,
                Effect::Transcript(Entry::Notice(text)) if text.starts_with("Args from")
            )),
            "{hidden:?}"
        );
    }

    #[test]
    fn an_index_worker_that_fails_is_reported_and_the_wait_backs_off() {
        // Wave 8 finding 7: a worker that ends without an index leaves a notice, and while the
        // read is pending the composer looks for it every 10 ms only at first.
        #[derive(Debug)]
        struct Failing;
        impl Paths for Failing {
            fn top_level(&self) -> Vec<String> {
                Vec::new()
            }
            fn index(&self) -> mention::Index {
                panic!("the probe's index fails")
            }
        }
        #[derive(Debug)]
        struct Hung(Arc<(Mutex<bool>, Condvar)>);
        impl Paths for Hung {
            fn top_level(&self) -> Vec<String> {
                Vec::new()
            }
            fn index(&self) -> mention::Index {
                let (lock, released) = &*self.0;
                let mut done = lock.lock().unwrap();
                while !*done {
                    done = released.wait(done).unwrap();
                }
                mention::Index::default()
            }
        }
        let start = Instant::now();
        let catalog = || Catalog::new(Vec::new(), Vec::new(), false);
        let mut composer = Composer::new(catalog(), Some(Box::new(Failing)));
        typed(&mut composer, "@x", start);
        let mut notices = Vec::new();
        for step in 1..200 {
            composer.expire(start + Duration::from_millis(10 * step));
            notices.extend(composer.take_notices());
            if !notices.is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            notices,
            [Entry::Notice(
                "The @ list could not read the Workspace's files.".into()
            )]
        );
        assert_eq!(composer.take_notices(), []);
        assert_eq!(composer.deadline(), None);

        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let mut composer = Composer::new(catalog(), Some(Box::new(Hung(Arc::clone(&gate)))));
        typed(&mut composer, "@x", start);
        composer.expire(start);
        assert_eq!(composer.deadline(), Some(start + INDEX_POLL));
        let later = start + Duration::from_secs(5);
        composer.expire(later);
        let wait = composer.deadline().unwrap() - later;
        assert!(wait > INDEX_POLL, "{wait:?}");
        let (lock, released) = &*gate;
        *lock.lock().unwrap() = true;
        released.notify_all();
    }

    #[test]
    fn long_pastes_become_numbered_placeholders() {
        let start = Instant::now();
        let mut composer = fresh();
        let paste = |composer: &mut Composer, text: &str| {
            composer.handle(Input::Paste(text.into()), start, WIDTH, ROWS);
        };
        paste(&mut composer, &"x".repeat(800));
        assert_eq!(composer.draft().text().len(), 800);
        assert_eq!(composer.footer(), None);
        paste(&mut composer, "a\rb\rc");
        assert!(composer.draft().text().ends_with("a\nb\nc"));
        composer = fresh();
        paste(&mut composer, &"x".repeat(801));
        paste(&mut composer, "1\r2\r3\r4\r5");
        assert_eq!(
            composer.draft().text(),
            "[Pasted text #1][Pasted text #2 +4 lines]"
        );
        assert_eq!(composer.footer(), Some("  paste again to expand"));
        // On a short screen fewer line breaks make a placeholder.
        composer = fresh();
        composer.handle(Input::Paste("a\rb".into()), start, WIDTH, 10);
        assert_eq!(composer.draft().text(), "[Pasted text #1 +1 lines]");
    }

    #[test]
    fn paste_numbers_follow_the_launch_and_only_live_spans_have_contents() {
        let now = Instant::now();
        let mut composer = fresh();
        let paste = |c: &mut Composer, s: &str| {
            c.handle(Input::Paste(s.into()), now, WIDTH, ROWS);
        };
        let p = "one\n2\n3\n4";
        let q = "two\n2\n3\n4";
        paste(&mut composer, &p.replace('\n', "\r"));
        paste(&mut composer, q);
        assert_eq!(
            composer.draft().pastes().collect::<Vec<_>>(),
            [(1, p), (2, q)]
        );
        press(&mut composer, Key::Backspace, now);
        assert_eq!(composer.draft().pastes().collect::<Vec<_>>(), [(1, p)]);
        paste(&mut composer, p);
        assert_eq!(
            composer.draft().pastes().collect::<Vec<_>>(),
            [(1, p), (3, p)]
        );
        paste(&mut composer, p);
        assert_eq!(composer.draft().pastes().collect::<Vec<_>>(), [(1, p)]);
        press(&mut composer, Key::CtrlC, now);
        paste(&mut composer, q);
        assert_eq!(composer.draft().pastes().collect::<Vec<_>>(), [(4, q)]);
        press(&mut composer, Key::Home, now);
        paste(&mut composer, "[Pasted text #4 +3 lines]");
        press(&mut composer, Key::Delete, now);
        assert_eq!(composer.draft().pastes().count(), 0);
        assert_eq!(composer.draft().request(), "[Pasted text #4 +3 lines]");
    }

    #[test]
    fn paste_history_down_restores_a_pending_paste_and_edits_follow_it() {
        let now = Instant::now();
        let mut composer = fresh();
        composer.handle(Input::Paste("a\nb\nc\nd".into()), now, WIDTH, ROWS);
        press(&mut composer, Key::Enter, now);
        composer.handle(Input::Paste("1\n2\n3\n4".into()), now, WIDTH, ROWS);
        press(&mut composer, Key::Up, now);
        assert_eq!(composer.draft().pastes().next(), Some((1, "a\nb\nc\nd")));
        press(&mut composer, Key::Down, now);
        assert_eq!(composer.draft().pastes().next(), Some((2, "1\n2\n3\n4")));
        composer.edited(Ok("  x[Pasted text #2 +3 lines]z  ".into()), now);
        let effects = press(&mut composer, Key::Enter, now);
        let [Effect::History(history), Effect::Submit(prompt)] = &effects[..] else {
            panic!("{effects:?}")
        };
        assert_eq!(history.text(), "x[Pasted text #2 +3 lines]z");
        assert_eq!(prompt.echo(), "x\n1\n2\n3\n4\nz");
    }

    #[test]
    fn the_paste_hint_ends_when_its_placeholder_leaves_the_draft() {
        let start = Instant::now();
        let mut composer = fresh();
        composer.handle(Input::Paste("1\r2\r3\r4".into()), start, WIDTH, ROWS);
        typed(&mut composer, " and more", start);
        assert_eq!(composer.footer(), Some("  paste again to expand"));
        // Ctrl+C clears the draft: the exit hint shows, then nothing.
        press(&mut composer, Key::CtrlC, start);
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
        composer.expire(start + Duration::from_millis(900));
        assert_eq!(composer.footer(), None);
    }

    fn selected(composer: &Composer) -> Option<String> {
        match composer.menu()? {
            Menu::Commands {
                items, selected, ..
            } => selected.map(|at| items[at].label.clone()),
            Menu::Mentions {
                suggestions,
                selected,
            } => selected.map(|at| suggestions[at].text()),
            Menu::Choices { choices, selected } => selected.map(|at| choices[at].clone()),
            Menu::NoMatch(draft) => Some(format!("no match for {draft}")),
        }
    }

    #[test]
    fn the_description_column_follows_the_listed_names_only() {
        // Four cells, the longest '/name' the unfiltered menu lists, three cells: 23 for the
        // built-in ones ('/auto-mode-setup', slash-menu-120x40.json), 28 with the project command
        // '/frontend:forms:field' (project-commands-120x40.json). A hidden command such as
        // '/workflow-launch-exec' (21 cells) leaves it, also while an exact query lists it
        // (ADR 0038, evidence 72a1d676 hidden120).
        let start = Instant::now();
        let column = |composer: &Composer| match composer.menu() {
            Some(Menu::Commands { column, .. }) => column,
            other => panic!("no command menu: {other:?}"),
        };
        let mut composer = fresh();
        typed(&mut composer, "/", start);
        assert_eq!(column(&composer), 23);
        typed(&mut composer, "workflow-launch-exec", start);
        assert_eq!(
            selected(&composer).as_deref(),
            Some("/workflow-launch-exec")
        );
        assert_eq!(column(&composer), 23);
        let project = Command {
            name: "frontend:forms:field".into(),
            description: "Project".into(),
            aliases: Vec::new(),
            hint: None,
            origin: Origin::Project,
            fullscreen_only: false,
            file: None,
        };
        let catalog = Catalog::new(Vec::new(), vec![project], false);
        let mut composer = Composer::new(catalog, None);
        typed(&mut composer, "/", start);
        assert_eq!(column(&composer), 28);
    }

    #[test]
    fn the_menu_follows_the_draft_and_wraps() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/", start);
        assert_eq!(selected(&composer).as_deref(), Some("/add-dir"));
        press(&mut composer, Key::Up, start);
        assert_eq!(selected(&composer).as_deref(), Some("/team-onboarding"));
        press(&mut composer, Key::Down, start);
        assert_eq!(selected(&composer).as_deref(), Some("/add-dir"));
        typed(&mut composer, "qui", start);
        assert_eq!(selected(&composer).as_deref(), Some("/exit (quit)"));
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [Effect::History("/quit".into()), Effect::Exit]
        );
    }

    #[test]
    fn esc_closes_the_menu_until_the_text_changes() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/he", start);
        press(&mut composer, Key::Left, start);
        assert_eq!(selected(&composer).as_deref(), Some("/help"));
        assert!(press(&mut composer, Key::Esc, start).is_empty());
        assert_eq!(composer.menu(), None);
        assert_eq!(composer.notice(), None);
        press(&mut composer, Key::Right, start);
        assert_eq!(composer.menu(), None);
        typed(&mut composer, "x", start);
        assert_eq!(selected(&composer).as_deref(), Some("no match for /hex"));
    }

    #[test]
    fn esc_on_the_no_match_row_arms_a_clear_that_the_row_hides() {
        // The comparator keeps the row, and a second Esc within the window clears the draft
        // (evidence 53c4d5d6, ma120 and macl120).
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/zzq", start);
        assert!(press(&mut composer, Key::Esc, start).is_empty());
        assert_eq!(composer.menu(), Some(Menu::NoMatch("/zzq".into())));
        assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
        let later = start + Duration::from_millis(150);
        assert_eq!(
            press(&mut composer, Key::Esc, later),
            [Effect::History("/zzq".into())]
        );
        assert!(composer.draft().is_empty());
        assert_eq!(composer.menu(), None);
    }

    #[test]
    fn a_fuzzy_only_match_selects_nothing_until_up_or_down() {
        // No name, alias or part of one starts with the query (evidence 53c4d5d6, mb120 and
        // mbcl120).
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/rene", start);
        let Some(Menu::Commands {
            items,
            selected: first,
            ..
        }) = composer.menu()
        else {
            panic!("no menu for /rene");
        };
        assert_eq!(first, None);
        assert!(items.len() > 1);
        press(&mut composer, Key::Up, start);
        assert_eq!(
            selected(&composer),
            items.last().map(|item| item.label.clone())
        );
        press(&mut composer, Key::Down, start);
        assert_eq!(selected(&composer), Some(items[0].label.clone()));
        composer = fresh();
        typed(&mut composer, "/helx", start);
        assert_eq!(selected(&composer), None);
        press(&mut composer, Key::Tab, start);
        assert_eq!(composer.draft().text(), "/help ");
        // A prefix, an alias and a part still select the first match.
        composer = fresh();
        typed(&mut composer, "/rese", start);
        assert_eq!(selected(&composer).as_deref(), Some("/clear (reset)"));
    }

    #[test]
    fn enter_with_nothing_selected_submits_the_draft_and_suggests_a_name() {
        // '/hel', Down, 'x', Enter in the comparator (evidence c3e1fd9c, dismiss120).
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/hel", start);
        press(&mut composer, Key::Down, start);
        typed(&mut composer, "x", start);
        assert_eq!(selected(&composer), None);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/helx".into()),
                Effect::Transcript(Entry::Notice(
                    "Unknown command: /helx. Did you mean /help?".into()
                ))
            ]
        );
        assert!(composer.draft().is_empty());
    }

    #[test]
    fn a_second_slash_opens_no_menu() {
        // Evidence c3e1fd9c, slash120 and slashcl120, with a user command /deploy.
        let start = Instant::now();
        let deploy = Command {
            name: "deploy".into(),
            description: "Deploy".into(),
            aliases: Vec::new(),
            hint: None,
            origin: Origin::User,
            fullscreen_only: false,
            file: None,
        };
        let catalog = Catalog::new(vec![deploy], Vec::new(), false);
        let mut composer = Composer::new(catalog, None);
        typed(&mut composer, "/dep", start);
        assert_eq!(selected(&composer).as_deref(), Some("/deploy"));
        press(&mut composer, Key::Home, start);
        typed(&mut composer, "/", start);
        assert_eq!(composer.draft().text(), "//dep");
        assert_eq!(composer.menu(), None);
        press(&mut composer, Key::Delete, start);
        press(&mut composer, Key::Right, start);
        typed(&mut composer, "/", start);
        assert_eq!(composer.draft().text(), "/d/ep");
        assert_eq!(composer.menu(), None);
    }

    fn probe_prompt(name: &str, path: &str, skill: bool, origin: Origin) -> Command {
        use crate::domain::command::PromptFile;

        Command {
            name: name.into(),
            description: path.into(),
            aliases: Vec::new(),
            hint: None,
            origin,
            fullscreen_only: false,
            file: Some(PromptFile {
                path: path.into(),
                skill,
                user_invocable: true,
                model_invocable: true,
            }),
        }
    }

    #[test]
    fn enter_chooses_the_highlighted_prompt_after_backspacing_a_tab_completion() {
        let start = Instant::now();
        let first = probe_prompt("probe-x", "commands/probe-x.md", false, Origin::Project);
        let next = probe_prompt("probe-xyz", "commands/probe-xyz.md", false, Origin::Project);
        let catalog = Catalog::new(vec![], vec![first, next.clone()], false);
        for key in [Key::Enter, Key::Tab] {
            let mut composer = Composer::new(catalog.clone(), None);
            typed(&mut composer, "/probe-x", start);
            press(&mut composer, Key::Tab, start);
            press(&mut composer, Key::Backspace, start);
            press(&mut composer, Key::Down, start);
            composer.set_catalog(catalog.clone(), start);
            assert_eq!(selected(&composer).as_deref(), Some("/probe-xyz"));

            if key == Key::Tab {
                press(&mut composer, Key::Tab, start);
                assert_eq!(composer.draft().text(), "/probe-xyz ");
            }
            let effects = press(&mut composer, Key::Enter, start);
            assert!(
                effects.iter().any(|effect| matches!(
                    effect, Effect::SubmitCommand(Invocation { command, .. }) if command == &next
                )),
                "{effects:?}"
            );
        }
    }

    #[test]
    fn a_missing_tab_completion_requires_navigation_to_select_its_replacement() {
        let start = Instant::now();
        let command = probe_prompt("probe-x", "commands/probe-x.md", false, Origin::Project);
        let skill = probe_prompt("probe-x", "skills/probe-x/SKILL.md", true, Origin::Project);
        let catalog = |command| Catalog::new(vec![], vec![command], false);
        for navigate in [false, true] {
            let mut composer = Composer::new(catalog(command.clone()), None);
            typed(&mut composer, "/probe-x", start);
            press(&mut composer, Key::Tab, start);
            composer.set_catalog(catalog(skill.clone()), start);
            press(&mut composer, Key::Backspace, start);
            assert_eq!(selected(&composer), None);

            let expected = if navigate {
                press(&mut composer, Key::Down, start);
                &skill
            } else {
                &command
            };
            press(&mut composer, Key::Tab, start);
            let effects = press(&mut composer, Key::Enter, start);
            assert!(
                effects.iter().any(|effect| matches!(
                    effect, Effect::SubmitCommand(Invocation { command, .. }) if command == expected
                )),
                "{effects:?}"
            );
        }
    }

    #[test]
    fn repeated_catalog_refreshes_and_cursor_motion_keep_a_replaced_prompt_unselected() {
        let start = Instant::now();
        let command = probe_prompt("probe-x", "commands/probe-x.md", false, Origin::Project);
        let skill = probe_prompt("probe-x", "skills/probe-x/SKILL.md", true, Origin::Project);
        let catalog = |command| Catalog::new(vec![], vec![command], false);
        let mut composer = Composer::new(catalog(command.clone()), None);
        typed(&mut composer, "/probe-x", start);
        composer.set_catalog(catalog(skill.clone()), start);
        assert_eq!(selected(&composer), None);

        for key in [Key::Left, Key::Home, Key::Right, Key::End] {
            press(&mut composer, key, start);
            composer.set_catalog(catalog(skill.clone()), start);
            assert_eq!(selected(&composer), None, "{key:?}");
        }
        let effects = press(&mut composer, Key::Enter, start);
        assert!(effects.iter().any(|effect| matches!(
            effect, Effect::SubmitCommand(Invocation { command: selected, .. }) if selected == &command
        )), "{effects:?}");
    }

    #[test]
    fn a_catalog_refresh_does_not_choose_a_replacement_for_a_selected_prompt() {
        let start = Instant::now();
        let command = probe_prompt(
            "deploy-prod",
            "commands/deploy-prod.md",
            false,
            Origin::Project,
        );
        let skill = probe_prompt(
            "deploy-prod",
            "skills/deploy-prod/SKILL.md",
            true,
            Origin::Project,
        );
        let catalog = |command| Catalog::new(Vec::new(), vec![command], false);
        let mut composer = Composer::new(catalog(command.clone()), None);
        typed(&mut composer, "/deploy-prod", start);
        assert_eq!(selected(&composer).as_deref(), Some("/deploy-prod"));

        composer.set_catalog(catalog(skill.clone()), start);
        let effects = press(&mut composer, Key::Enter, start);
        assert!(
            effects.iter().any(|effect| matches!(
                effect, Effect::SubmitCommand(Invocation { command: selected, .. }) if selected == &command
            )),
            "{effects:?}"
        );

        typed(&mut composer, "/deploy-prod", start);
        let effects = press(&mut composer, Key::Enter, start);
        assert!(
            effects.iter().any(|effect| matches!(
                effect, Effect::SubmitCommand(Invocation { command: selected, .. }) if selected == &skill
            )),
            "{effects:?}"
        );
    }

    #[test]
    fn wiring_removed_names_receive_the_standard_unknown_command_notices() {
        for (name, operands) in [
            ("account", ["", "openai work", "list"]),
            ("combo", ["", "openai work", "list"]),
            ("models", ["", "openai", "unavailable --test-all"]),
            ("test", ["", "openai work", "list"]),
            ("setup", ["x", "openai work", "list"]),
        ] {
            for args in operands {
                let start = Instant::now();
                let mut composer = fresh();
                let line = format!("/{name} {args}").trim_end().to_owned();
                let mut expected = vec![Effect::History(line.as_str().into())];
                expected.extend(
                    composer
                        .unknown_command(name, args)
                        .into_iter()
                        .map(Effect::Transcript),
                );
                typed(&mut composer, &line, start);
                assert_eq!(press(&mut composer, Key::Enter, start), expected, "{line}");
            }
        }
    }

    #[test]
    fn wiring_led_filters_replay_the_selected_row_and_menu() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/discovery/no-match-row-and-unled-filters-120x40.json"
        ))
        .unwrap();
        let steps = fixture["launches"][1]["steps"].as_array().unwrap();
        let start = Instant::now();
        for (query, sequence) in [("/setup", &steps[..3]), ("/mode-s", &steps[3..6])] {
            let mut composer = fresh();
            let mut rows = [""; 5];
            assert_eq!(sequence[0]["input"]["text"], query);
            written(&mut composer, query, start);
            for step in sequence {
                for key in step["input"]["keys"].as_array().into_iter().flatten() {
                    let key = match key.as_str().unwrap() {
                        "Down" => Key::Down,
                        "Up" => Key::Up,
                        other => panic!("unexpected key {other}"),
                    };
                    press(&mut composer, key, start);
                }
                for (i, row) in rows.iter_mut().enumerate() {
                    if let Some(text) = step["rowsChanged"][(31 + i).to_string()].as_str() {
                        *row = text;
                    }
                }
                // Omit the bundled /doctor skill and move descriptions from column 32 to 23.
                let expected: Vec<_> = rows
                    .iter()
                    .filter(|row| !row.is_empty() && !row.contains("{bundledSkillDescription"))
                    .map(|row| row.replacen(&" ".repeat(32 - 23), "", 1))
                    .collect();
                let focus = step["selected"].as_str().unwrap();
                let mut window = vec![String::new(); 5 - expected.len()];
                window.extend(expected);
                assert_eq!(menu_window(&composer), window, "{query}");
                assert_eq!(selected(&composer).as_deref(), Some(focus));
            }
            let mut exact = fresh();
            written(&mut exact, sequence[0]["selected"].as_str().unwrap(), start);
            assert_eq!(
                press(&mut composer, Key::Enter, start),
                press(&mut exact, Key::Enter, start)
            );
            assert_eq!(composer.draft().text(), exact.draft().text());
        }
    }

    #[test]
    fn wiring_menu_and_help_list_both_local_commands() {
        let mut composer = fresh();
        typed(&mut composer, "/", Instant::now());
        let Some(Menu::Commands { items, .. }) = composer.menu() else {
            panic!()
        };
        let help = menu::help_commands(&composer.catalog);
        let recorded: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/discovery/argument-hints-and-tie-order-120x40.json"
        ))
        .unwrap();
        // The first recorded list walks the unfiltered menu, then starts the aliases at /reset.
        let mut names: Vec<_> = recorded["launches"][0]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|step| step["input"]["text"].as_str().unwrap().trim())
            .take_while(|name| *name != "/reset")
            .collect();
        let config = names.iter().position(|name| *name == "/config").unwrap();
        names.insert(config + 1, "/connect");
        // The bundled /debug skill, the one Ryuzi ships, sorts first among the prompt commands
        // (fixtures/terminal/debug-command-120x40.json).
        let init = names.iter().position(|name| *name == "/init").unwrap();
        names.insert(init, "/debug");
        assert!(items
            .iter()
            .map(|item| item.label.as_str())
            .eq(names.iter().copied()));
        names.sort_unstable();
        assert!(help.iter().map(|row| row.item.label.as_str()).eq(names));
        for (name, description) in [
            ("/connect", "Connect a Provider and manage its accounts"),
            ("/model", "Choose a Model, its effort or a Combo"),
        ] {
            let item = Item {
                label: name.into(),
                description: description.into(),
            };
            assert!(items.contains(&item));
            assert!(help.iter().any(|row| !row.custom && row.item == item));
        }
    }

    #[test]
    fn a_contributed_command_runs_after_dismissing_the_menu() {
        let start = Instant::now();
        let command = probe_prompt("test", "commands/test.md", false, Origin::User);
        let catalog = Catalog::new(vec![command.clone()], Vec::new(), false);
        let mut composer = Composer::new(catalog, None);
        typed(&mut composer, "/test", start);
        press(&mut composer, Key::Esc, start);
        let effects = press(&mut composer, Key::Enter, start);
        assert!(
            effects.iter().any(|effect| matches!(
                effect, Effect::SubmitCommand(Invocation { command: selected, .. }) if selected == &command
            )),
            "{effects:?}"
        );
    }

    #[test]
    fn reset_credit_is_an_unknown_command() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/reset-credit", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/reset-credit".into()),
                Effect::Transcript(Entry::Notice("Unknown command: /reset-credit".into()))
            ]
        );
    }

    #[test]
    fn quota_is_an_unknown_command() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/quota openai x", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/quota openai x".into()),
                Effect::Transcript(Entry::Notice(
                    "Unknown command: /quota. Did you mean /quit?".into()
                )),
                Effect::Transcript(Entry::Notice("Args from unknown skill: openai x".into()))
            ]
        );
    }

    #[test]
    fn an_unknown_command_with_arguments_adds_them_in_a_second_notice() {
        // evidence 53c4d5d6, md120.
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/nosuch foo bar", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/nosuch foo bar".into()),
                Effect::Transcript(Entry::Notice("Unknown command: /nosuch".into())),
                Effect::Transcript(Entry::Notice("Args from unknown skill: foo bar".into()))
            ]
        );
        typed(&mut composer, "/hlep foo", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start)[1..],
            [
                Effect::Transcript(Entry::Notice(
                    "Unknown command: /hlep. Did you mean /help?".into()
                )),
                Effect::Transcript(Entry::Notice("Args from unknown skill: foo".into()))
            ]
        );
    }

    #[test]
    fn the_history_skips_a_draft_equal_to_the_last_one_kept() {
        // The comparator in one session (evidence c3e1fd9c, dup120): '/he' cleared twice,
        // '/xyzzy' submitted twice and '/he' cleared once more keep '/he', '/xyzzy', '/he'.
        let start = Instant::now();
        let mut composer = fresh();
        let mut kept = Vec::new();
        let mut keep = |effects: Vec<Effect>| {
            kept.extend(effects.into_iter().filter_map(|effect| match effect {
                Effect::History(text) => Some(text.text()),
                _ => None,
            }));
        };
        for (text, keys) in [
            ("/he", &[Key::Esc, Key::Esc, Key::Esc][..]),
            ("/he", &[Key::Esc, Key::Esc, Key::Esc]),
            ("/xyzzy", &[Key::Enter]),
            ("/xyzzy", &[Key::Enter]),
            ("/he", &[Key::Esc, Key::Esc, Key::Esc]),
        ] {
            typed(&mut composer, text, start);
            for key in keys {
                keep(press(&mut composer, *key, start));
            }
            assert!(composer.draft().is_empty(), "{text}");
        }
        assert_eq!(kept, ["/he", "/xyzzy", "/he"]);
    }

    #[test]
    fn tab_completes_a_command_and_shows_its_hint() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/he", start);
        press(&mut composer, Key::Tab, start);
        assert_eq!(composer.draft().text(), "/help ");
        assert_eq!(composer.menu(), None);
        assert_eq!(composer.hint().as_deref(), Some("[command]"));
        typed(&mut composer, "x", start);
        assert_eq!(composer.hint(), None);
    }

    #[test]
    fn tab_on_an_entry_shown_with_its_alias_completes_the_alias() {
        // The comparator completes the alias the entry shows, and shows its command's hint
        // (evidence 72a1d676, atab120 and args120).
        let start = Instant::now();
        for (query, draft, hint) in [
            ("/rese", "/reset ", Some("[name]")),
            ("/qu", "/quit ", None),
            ("/bg", "/bg ", Some("[prompt]")),
            ("/plu", "/plugins ", None),
            ("/sett", "/settings ", Some("[key=value]")),
            (
                "/continue",
                "/continue ",
                Some("[session ID or search term]"),
            ),
            ("/he", "/help ", Some("[command]")),
        ] {
            let mut composer = fresh();
            typed(&mut composer, query, start);
            press(&mut composer, Key::Tab, start);
            assert_eq!(composer.draft().text(), draft, "{query}");
            assert_eq!(composer.hint().as_deref(), hint, "{query}");
        }
    }

    #[test]
    fn an_alias_that_names_another_command_completes_the_entrys_own_name() {
        // A user command named 'new' takes that name from /clear's alias, so Tab on
        // '/clear (new)' completes '/clear ', which runs the entry it was on.
        let start = Instant::now();
        let new = Command {
            name: "new".into(),
            description: "Start something new".into(),
            aliases: Vec::new(),
            hint: None,
            origin: Origin::User,
            fullscreen_only: false,
            file: None,
        };
        let catalog = Catalog::new(vec![new], Vec::new(), false);
        let mut composer = Composer::new(catalog, None);
        typed(&mut composer, "/new", start);
        assert_eq!(selected(&composer).as_deref(), Some("/new"));
        press(&mut composer, Key::Down, start);
        assert_eq!(selected(&composer).as_deref(), Some("/clear (new)"));
        press(&mut composer, Key::Tab, start);
        assert_eq!(composer.draft().text(), "/clear ");
    }

    #[test]
    fn a_name_typed_in_other_capitals_with_the_menu_closed_is_unknown() {
        // '/EXIT', Esc and Enter in the comparator (evidence 72a1d676, case120).
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/EXIT", start);
        press(&mut composer, Key::Esc, start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/EXIT".into()),
                Effect::Transcript(Entry::Notice("Unknown command: /EXIT".into()))
            ]
        );
        typed(&mut composer, "/Clera", start);
        press(&mut composer, Key::Esc, start);
        assert_eq!(
            press(&mut composer, Key::Enter, start)[1],
            Effect::Transcript(Entry::Notice(
                "Unknown command: /Clera. Did you mean /clear?".into()
            ))
        );
        // With the menu open the filter ignores case and Enter runs the selected command.
        typed(&mut composer, "/EXIT", start);
        assert_eq!(selected(&composer).as_deref(), Some("/exit"));
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [Effect::History("/exit".into()), Effect::Exit]
        );
    }

    #[test]
    fn a_command_run_from_the_menu_closes_it() {
        // '/login', Enter and Esc in the comparator leave an empty composer with no menu
        // (evidence 18f1a5d8, login-menu-cancel).
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/login", start);
        assert_eq!(selected(&composer).as_deref(), Some("/login"));
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/login".into()),
                Effect::Login {
                    provider: String::new(),
                    line: "/login".into()
                }
            ]
        );
        assert_eq!(composer.draft().text(), "");
        assert_eq!(composer.menu(), None);
    }

    #[test]
    fn unknown_commands_and_a_lone_slash_leave_a_notice() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/nosuchcommand", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/nosuchcommand".into()),
                Effect::Transcript(Entry::Notice("Unknown command: /nosuchcommand".into()))
            ]
        );
        typed(&mut composer, "/", start);
        press(&mut composer, Key::Esc, start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/".into()),
                Effect::Transcript(Entry::Row(COMMAND_FORM.into()))
            ]
        );
        // /he now opens Help (fixtures/discovery/filter-and-help.json, step 9).
        // An unimplemented command still leaves its name with the menu closed.
        typed(&mut composer, "/the", start);
        assert!(press(&mut composer, Key::Enter, start).is_empty());
        assert_eq!(composer.draft().text(), "/theme");
        assert_eq!(composer.menu(), None);
    }

    #[test]
    fn without_commands_every_name_is_unknown() {
        let start = Instant::now();
        let mut composer = Composer::new(Catalog::default(), None);
        typed(&mut composer, "/", start);
        assert_eq!(composer.menu(), None);
        typed(&mut composer, "exit", start);
        assert_eq!(selected(&composer).as_deref(), Some("no match for /exit"));
        assert_eq!(
            press(&mut composer, Key::Enter, start)[1],
            Effect::Transcript(Entry::Notice("Unknown command: /exit".into()))
        );
    }

    /// Paths for the @ list without a Workspace on disk.
    #[derive(Debug)]
    struct Listed(Vec<&'static str>);

    impl Paths for Listed {
        fn top_level(&self) -> Vec<String> {
            self.0
                .iter()
                .filter(|path| !path.trim_end_matches('\\').contains('/'))
                .map(|path| path.to_string())
                .collect()
        }

        fn index(&self) -> mention::Index {
            mention::Index::new(self.0.iter().map(|path| path.to_string()).collect())
        }
    }

    #[test]
    fn the_mention_list_completes_a_prefix_then_a_path() {
        let start = Instant::now();
        let paths = Listed(vec![
            "src/app\\",
            "src/app/main.rs",
            "src/app/util.rs",
            "src\\",
            "src/lib.rs",
        ]);
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let mut composer = Composer::new(catalog, Some(Box::new(paths)));
        typed(&mut composer, "@", start);
        assert_eq!(
            composer.menu(),
            Some(Menu::Mentions {
                suggestions: vec![Suggestion::Path("src\\".into())],
                selected: None
            })
        );
        indexed(&mut composer);
        press(&mut composer, Key::Backspace, start);
        typed(&mut composer, "look @app", start);
        assert_eq!(selected(&composer), None);
        press(&mut composer, Key::Up, start);
        assert_eq!(selected(&composer).as_deref(), Some("src/app/util.rs"));
        press(&mut composer, Key::Tab, start);
        assert_eq!(composer.draft().text(), "look @src/app");
        assert_eq!(selected(&composer).as_deref(), Some("src/app/util.rs"));
        press(&mut composer, Key::Enter, start);
        assert_eq!(composer.draft().text(), "look @src/app/util.rs ");
        assert_eq!(composer.menu(), None);
    }

    /// Paths whose index waits until the test opens its gate, as reading a large Workspace
    /// takes a while.
    #[derive(Debug)]
    struct Gated(Arc<(Mutex<bool>, Condvar)>);

    impl Paths for Gated {
        fn top_level(&self) -> Vec<String> {
            Vec::new()
        }

        fn index(&self) -> mention::Index {
            let (open, opened) = &*self.0;
            let closed = open.lock().unwrap();
            let wait = Duration::from_secs(5);
            drop(
                opened
                    .wait_timeout_while(closed, wait, |open| !*open)
                    .unwrap(),
            );
            mention::Index::new(vec!["README.md".into()])
        }
    }

    #[test]
    fn the_first_query_does_not_wait_for_the_index() {
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let mut composer = Composer::new(catalog, Some(Box::new(Gated(gate.clone()))));
        let start = Instant::now();
        typed(&mut composer, "@READ", start);
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "the first query waited for the index"
        );
        assert_eq!(composer.menu(), None, "no file rows before the index");
        assert!(
            composer.deadline().is_some(),
            "the composer polls for the index"
        );
        let (open, opened) = &*gate;
        *open.lock().unwrap() = true;
        opened.notify_all();
        let until = Instant::now() + Duration::from_secs(5);
        while composer.menu().is_none() && Instant::now() < until {
            thread::sleep(Duration::from_millis(10));
            composer.expire(Instant::now());
        }
        assert_eq!(
            composer.menu(),
            Some(Menu::Mentions {
                suggestions: vec![Suggestion::Path("README.md".into())],
                selected: None
            })
        );
    }

    /// Waits for the index the first '@' started reading.
    fn indexed(composer: &mut Composer) {
        let until = Instant::now() + Duration::from_secs(5);
        while composer.files.as_ref().is_some_and(Files::pending) && Instant::now() < until {
            thread::sleep(Duration::from_millis(1));
            composer.expire(Instant::now());
        }
        assert!(!composer.files.as_ref().is_some_and(Files::pending));
    }

    /// Types `text` in one write: each key but the last is followed by more of the write.
    fn written(composer: &mut Composer, text: &str, at: Instant) {
        let count = text.chars().count();
        for (index, c) in text.chars().enumerate() {
            composer.set_typing(index + 1 < count);
            press(composer, Key::Char(c), at);
        }
    }

    /// A composer over a README.md and src\app\, with its index read and `draft` typed in one
    /// write.
    fn written_over_paths(draft: &str, start: Instant) -> Composer {
        let paths = Listed(vec![
            "README.md",
            "src\\",
            "src\\app\\",
            "src\\app\\main.rs",
        ]);
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let mut composer = Composer::new(catalog, Some(Box::new(paths)));
        typed(&mut composer, "@", start);
        indexed(&mut composer);
        press(&mut composer, Key::Backspace, start);
        written(&mut composer, draft, start);
        composer
    }

    fn readme() -> Option<Menu> {
        Some(Menu::Mentions {
            suggestions: vec![Suggestion::Path("README.md".into())],
            selected: None,
        })
    }

    #[test]
    fn an_at_word_typed_in_one_write_goes_on_listing_while_the_list_is_open() {
        // Evidence c248d0ad-740f-4286-9035-b8d30907ff42, atopen2120 and gitwt120: with the @
        // list open, '@READ' typed in one write lists the paths for 'READ', though its '@'
        // follows a path; typed with no list open it lists nothing.
        let start = Instant::now();
        for open in ["@src\\app\\", "@src"] {
            let mut composer = written_over_paths(open, start);
            assert!(composer.menu().is_some(), "{open}");
            written(&mut composer, "@READ", start);
            assert_eq!(composer.menu(), readme(), "{open}@READ");
            press(&mut composer, Key::Down, start);
            press(&mut composer, Key::Enter, start);
            assert_eq!(composer.draft().text(), format!("{open}@README.md "));
        }
        let composer = written_over_paths("@src\\app\\@READ", start);
        assert_eq!(composer.menu(), None);
        let composer = written_over_paths("x@src", start);
        assert_eq!(composer.menu(), None);
    }

    #[test]
    fn a_bare_at_sign_after_a_path_closes_the_list() {
        // Evidence c248d0ad, atopen2120: '@' typed alone after '@src\app\' closes the list, and
        // so does '@src\app\@' typed in one write; the next key does not open it again.
        let start = Instant::now();
        let mut composer = written_over_paths("@src\\app\\", start);
        written(&mut composer, "@", start);
        assert_eq!(composer.menu(), None);
        written(&mut composer, "R", start);
        assert_eq!(composer.menu(), None);
        let composer = written_over_paths("@src\\app\\@", start);
        assert_eq!(composer.menu(), None);
    }

    #[test]
    fn a_word_typed_in_one_write_after_a_space_lists_without_an_at_sign() {
        // A static reading of the comparator's word rule, not measured: with the list open, a
        // space and a word typed in one write list the paths for the word, and the chosen path
        // replaces the word with no '@'. A space typed alone closes the list.
        let start = Instant::now();
        let mut composer = written_over_paths("@src", start);
        written(&mut composer, " READ", start);
        assert_eq!(composer.menu(), readme());
        press(&mut composer, Key::Down, start);
        press(&mut composer, Key::Enter, start);
        assert_eq!(composer.draft().text(), "@src README.md ");
        let mut composer = written_over_paths("@src", start);
        written(&mut composer, " ", start);
        assert_eq!(composer.menu(), None);
    }

    /// Feeds `text` through the key parser, as the console sends it.
    fn feed(composer: &mut Composer, text: &str, at: Instant) -> Vec<Effect> {
        let inputs = super::super::keys::Parser::default().push(text);
        inputs
            .into_iter()
            .flat_map(|input| composer.handle(input, at, WIDTH, ROWS))
            .collect()
    }

    #[test]
    #[cfg(windows)]
    fn the_editor_is_named_by_the_table_or_its_base_name() {
        // fixtures/terminal/editor-name-hint-120x40.json.
        let name = |visual: Option<&str>, editor: Option<&str>| {
            named_editor(visual.map(Into::into), editor.map(Into::into))
        };
        assert_eq!(name(None, None), "Notepad");
        assert_eq!(name(Some("code"), None), "VS Code");
        assert_eq!(name(None, Some("vim")), "Vim");
        assert_eq!(name(Some("nano"), Some("vim")), "nano");
        assert_eq!(
            name(
                Some(r#""C:\Program Files\Microsoft VS Code\bin\code.cmd" --wait"#),
                None
            ),
            "Program"
        );
        assert_eq!(name(None, Some(r"C:\Tools\Helix\hx.exe")), "Hx.exe");
        assert_eq!(name(Some(""), Some("emacs")), "Emacs");
        assert_eq!(name(Some("  Code  "), None), "VS Code");
        assert_eq!(name(Some(r"C:\bin\subl.exe -w"), None), "Subl.exe");
        assert_eq!(name(Some(r"C:\Tools\HX.EXE"), None), "Hx.exe");
        assert_eq!(name(Some(r"C:\bin\Subl"), None), "Sublime Text");
    }

    #[test]
    fn an_ide_command_is_named_from_the_ide_table_first() {
        // fixtures/terminal/editor-ide-name-hint-120x40.json: the whole command, exactly.
        let name = |visual: Option<&str>, editor: Option<&str>| {
            named_editor(visual.map(Into::into), editor.map(Into::into))
        };
        assert_eq!(name(Some("vscode"), None), "VS Code");
        assert_eq!(name(None, Some("intellij")), "IntelliJ IDEA");
        assert_eq!(name(Some("androidstudio"), None), "Android Studio");
        assert_eq!(name(None, Some("goland")), "GoLand");
        assert_eq!(name(Some("cursor"), None), "Cursor");
        // In other letter case, or with arguments, it is not found there.
        assert_eq!(name(Some("IntelliJ"), None), "Intellij");
        assert_eq!(name(Some("pycharm --wait"), None), "Pycharm");
    }

    #[test]
    fn visual_and_editor_are_trimmed_and_a_blank_one_is_unset() {
        // The comparator trims VISUAL and EDITOR when it reads them, and a blank value is unset
        // (fixtures/terminal/editor-name-trim-and-ide-keys-120x40.json).
        let name = |visual: Option<&str>, editor: Option<&str>| {
            named_editor(visual.map(Into::into), editor.map(Into::into))
        };
        assert_eq!(name(Some("vscode "), None), "VS Code");
        assert_eq!(name(Some(" intellij"), None), "IntelliJ IDEA");
        assert_eq!(name(Some("   "), Some("intellij")), "IntelliJ IDEA");
        assert_eq!(name(None, Some("androidstudio  ")), "Android Studio");
        assert_eq!(name(Some("\t\r\n"), Some(" ")), "Notepad");
        assert_eq!(name(Some(" pycharm --wait "), None), "Pycharm");
        // JavaScript's trim: U+FEFF goes and U+0085 stays.
        assert_eq!(name(Some("\u{feff}vscode\u{3000}"), None), "VS Code");
        assert_eq!(name(Some("vscode\u{85}"), None), "Vscode\u{85}");
        assert_eq!(name(Some("code\u{85}"), None), "Code\u{85}");
    }

    /// The hint row of a two-line draft at 120x40 whose notice is `notice`, as the fullscreen
    /// frame draws it: its text without the blank cells around it, and its first and last drawn
    /// cells.
    fn hint_row(notice: &str) -> (String, usize, usize) {
        use super::super::view::{DraftView, Frame};
        use ratatui::buffer::Buffer;
        use ratatui::layout::Rect;
        use ratatui::widgets::Widget;
        let area = Rect::new(0, 0, 120, 40);
        let mut buffer = Buffer::empty(area);
        let mut text = Draft::default();
        text.insert("a\n");
        let frame = Frame {
            workspace: "w",
            draft: DraftView::new(&text, 120),
            notice: Some(notice.into()),
            ..Default::default()
        };
        (&frame).render(area, &mut buffer);
        let row: String = (0..120u16).map(|x| buffer[(x, 34)].symbol()).collect();
        let drawn: Vec<usize> = (0..120u16)
            .filter(|x| buffer[(*x, 34)].symbol() != " ")
            .map(usize::from)
            .collect();
        (row.trim().to_owned(), drawn[0], drawn[drawn.len() - 1])
    }

    #[test]
    fn every_case_of_the_trim_and_ide_key_fixture() {
        // fixtures/terminal/editor-name-trim-and-ide-keys-120x40.json: each case's variables give
        // its hint, laid out to end at its cells. U+0085 is not trimmed, takes no cell and is not
        // drawn; a VISUAL of U+0085 alone hides EDITOR.
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/terminal/editor-name-trim-and-ide-keys-120x40.json"
        ))
        .unwrap();
        let cases = fixture["cases"].as_array().unwrap();
        let keys = fixture["ideKeys"].as_array().unwrap();
        assert_eq!((cases.len(), keys.len()), (10, 15));
        for case in cases.iter().chain(keys) {
            let variable = |name: &str| {
                case["env"]
                    .get(name)
                    .and_then(|v| v.as_str())
                    .map(String::from)
            };
            let context = format!("{}", case["env"]);
            let name = named_editor(variable("VISUAL"), variable("EDITOR"));
            let (shown, first, last) = hint_row(&format!("ctrl+g to edit in {name}"));
            assert_eq!(shown, case["hint"].as_str().unwrap(), "{context}");
            let cells = case["cells"].as_array().unwrap();
            let cells = (
                cells[0].as_u64().unwrap() as usize,
                cells[1].as_u64().unwrap() as usize,
            );
            assert_eq!((first, last), cells, "{context}");
        }
    }

    #[test]
    fn meta_tab_and_capitals_change_nothing() {
        // fixtures/terminal/esc-key-pairs-more-keys-120x40.json, withinHold.
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "hello world", start);
        for pair in [
            "\x1b\t", "\x1bB", "\x1bD", "\x1bF", "\x1bP", "\x1b5", "\x1bt",
        ] {
            assert!(feed(&mut composer, pair, start).is_empty(), "{pair:?}");
            assert_eq!(composer.draft().text(), "hello world", "{pair:?}");
            assert_eq!(composer.draft().cursor(), 11, "{pair:?}");
            assert_eq!(composer.notice(), None, "{pair:?}");
        }
    }

    #[test]
    fn meta_d_and_meta_backspace_in_the_middle_of_a_draft() {
        // fixtures/terminal/esc-key-pairs-more-keys-120x40.json, kp-mid.
        let start = Instant::now();
        let cases = [
            (9, "\x1bd", "hello bra new world", 9),
            (9, "\x1b\x7f", "hello ve new world", 6),
            (6, "\x1bd", "hello  new world", 6),
            (6, "\x1b\x7f", "brave new world", 0),
            (11, "\x1bd", "hello brave world", 11),
            (11, "\x1b\x7f", "hello  new world", 6),
        ];
        for (rights, pair, text, cursor) in cases {
            let mut composer = fresh();
            typed(&mut composer, "hello brave new world", start);
            press(&mut composer, Key::Home, start);
            for _ in 0..rights {
                press(&mut composer, Key::Right, start);
            }
            feed(&mut composer, pair, start);
            assert_eq!(composer.draft().text(), text, "{rights} {pair:?}");
            assert_eq!(composer.draft().cursor(), cursor, "{rights} {pair:?}");
            assert_eq!(composer.notice(), None, "{rights} {pair:?}");
        }
    }

    #[test]
    fn esc_on_a_draft_typed_after_an_armed_exit_runs_beside_it() {
        // fixtures/terminal/esc-after-armed-exit-120x40.json.
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        for (arm, hint) in [
            (Key::CtrlD, "  Press Ctrl-D again to exit"),
            (Key::CtrlC, "  Press Ctrl-C again to exit"),
        ] {
            let armed = || {
                let mut composer = fresh();
                press(&mut composer, arm, start);
                typed(&mut composer, "abc", at(110));
                assert_eq!(composer.footer(), Some(hint));
                composer
            };
            // esc2: the hint beside the exit hint, then the clear into history.
            let mut composer = armed();
            assert!(press(&mut composer, Key::Esc, at(250)).is_empty());
            assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
            assert_eq!(composer.footer(), Some(hint));
            assert_eq!(composer.draft().text(), "abc");
            let effects = press(&mut composer, Key::Esc, at(500));
            assert_eq!(effects, [Effect::History("abc".into())]);
            assert_eq!(composer.notice(), None);
            assert_eq!(composer.footer(), Some(hint));
            // again: Ctrl+D with the draft deletes nothing; Ctrl+C exits.
            for esc in [true, false] {
                let mut composer = armed();
                if esc {
                    press(&mut composer, Key::Esc, at(250));
                }
                let effects = press(&mut composer, arm, at(500));
                match arm {
                    Key::CtrlC => assert_eq!(effects, [Effect::Exit]),
                    _ => {
                        assert!(effects.is_empty());
                        assert_eq!(composer.draft().text(), "abc");
                    }
                }
            }
            // none: each window ends on its own, the exit hint first.
            let mut composer = armed();
            press(&mut composer, Key::Esc, at(250));
            composer.expire(at(810));
            assert_eq!(composer.footer(), None);
            assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
            composer.expire(at(1060));
            assert_eq!(composer.notice(), None);
            assert_eq!(composer.draft().text(), "abc");
        }
    }

    /// The pastes P, Q and R of second-paste-expand-120x40.json: `count` lines '{prefix} one'
    /// on, with CR breaks.
    fn pasted(prefix: &str, count: usize) -> String {
        let lines: Vec<String> = ["one", "two", "three", "four", "five"][..count]
            .iter()
            .map(|n| format!("{prefix} {n}"))
            .collect();
        lines.join("\r")
    }

    #[test]
    fn a_repeated_paste_expands_the_last_placeholder_in_place() {
        // fixtures/terminal/second-paste-expand-120x40.json, ph2-same.
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let (p, q, r) = (pasted("pasted", 5), pasted("other", 5), pasted("third", 4));
        let mut composer = fresh();
        let paste = |composer: &mut Composer, text: &str, ms| {
            composer.handle(Input::Paste(text.into()), at(ms), WIDTH, ROWS);
        };
        typed(&mut composer, "ab ", start);
        paste(&mut composer, &p, 0);
        assert_eq!(composer.draft().text(), "ab [Pasted text #1 +4 lines]");
        assert_eq!(composer.footer(), Some("  paste again to expand"));
        paste(&mut composer, &p, 700);
        let expanded_p = "ab pasted one\npasted two\npasted three\npasted four\npasted five";
        assert_eq!(composer.draft().text(), expanded_p);
        assert_eq!(composer.draft().cursor(), expanded_p.chars().count());
        assert_eq!(composer.footer(), None);
        paste(&mut composer, &q, 1700);
        assert_eq!(
            composer.draft().text(),
            format!("{expanded_p}[Pasted text #2 +4 lines]")
        );
        assert_eq!(composer.footer(), Some("  paste again to expand"));
        paste(&mut composer, &q, 2200);
        let expanded_q =
            format!("{expanded_p}other one\nother two\nother three\nother four\nother five");
        assert_eq!(composer.draft().text(), expanded_q);
        paste(&mut composer, &r, 2700);
        assert_eq!(
            composer.draft().text(),
            format!("{expanded_q}[Pasted text #3 +3 lines]")
        );
        // The hint ends on its own after 8 s; the placeholder stays.
        composer.expire(at(11_800));
        assert_eq!(composer.footer(), None);
        assert!(composer
            .draft()
            .text()
            .ends_with("[Pasted text #3 +3 lines]"));
        let effects = press(&mut composer, Key::Enter, at(11_900));
        let [Effect::History(history), Effect::Submit(prompt)] = &effects[..] else {
            panic!("{effects:?}")
        };
        let third = "third one\nthird two\nthird three\nthird four";
        assert_eq!(history.pastes().collect::<Vec<_>>(), [(3, third)]);
        assert_eq!(prompt.echo(), format!("{expanded_q}\n{third}"));
        let sent = prompt.request();
        let id = &sent.split_once("<pasted_content id=\"").unwrap().1[..4];
        assert_eq!(sent, format!("{expanded_q}\n\n<pasted_content id=\"{id}\">\n{third}\n</pasted_content id=\"{id}\">\n"));
    }

    #[test]
    fn a_repeat_expands_only_the_last_placeholder_while_it_is_the_highest() {
        // fixtures/terminal/second-paste-expand-120x40.json, ph2-diff and ph2-late.
        let start = Instant::now();
        let (p, q) = (pasted("pasted", 5), pasted("other", 5));
        let paste = |composer: &mut Composer, text: &str, at: Instant| {
            composer.handle(Input::Paste(text.into()), at, WIDTH, ROWS);
        };
        let mut composer = fresh();
        typed(&mut composer, "ab ", start);
        paste(&mut composer, &p, start);
        paste(&mut composer, &q, start);
        // P equals #1's text, but the last placeholder pasted is #2.
        paste(&mut composer, &p, start);
        assert_eq!(
            composer.draft().text(),
            "ab [Pasted text #1 +4 lines][Pasted text #2 +4 lines][Pasted text #3 +4 lines]"
        );
        paste(&mut composer, &p, start);
        let expanded = "ab [Pasted text #1 +4 lines][Pasted text #2 +4 lines]pasted one\n\
                        pasted two\npasted three\npasted four\npasted five";
        assert_eq!(composer.draft().text(), expanded);
        assert_eq!(composer.footer(), None);
        // Q equals #2's text, but the last placeholder pasted, #3, is gone.
        paste(&mut composer, &q, start);
        assert_eq!(
            composer.draft().text(),
            format!("{expanded}[Pasted text #4 +4 lines]")
        );

        // ph2-late: the repeat expands after the hint has ended, in place, not at the cursor.
        let mut composer = fresh();
        typed(&mut composer, "ab ", start);
        paste(&mut composer, &p, start);
        let late = start + Duration::from_secs(9);
        composer.expire(late);
        assert_eq!(composer.footer(), None);
        paste(&mut composer, &p, late);
        let expanded = "ab pasted one\npasted two\npasted three\npasted four\npasted five";
        assert_eq!(composer.draft().text(), expanded);
        typed(&mut composer, " x", late);
        paste(&mut composer, &q, late);
        typed(&mut composer, " y", late);
        assert_eq!(composer.footer(), Some("  paste again to expand"));
        paste(&mut composer, &q, late);
        let expanded =
            format!("{expanded} xother one\nother two\nother three\nother four\nother five");
        assert_eq!(composer.draft().text(), format!("{expanded} y"));
        assert_eq!(composer.draft().cursor(), expanded.chars().count());
        assert_eq!(composer.footer(), None);
    }

    #[test]
    fn meta_keys_delete_words_and_insert_a_newline() {
        // fixtures/terminal/esc-key-pairs-120x40.json, one key.
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "hello world", start);
        feed(&mut composer, "\x1b\x7f", start);
        assert_eq!(composer.draft().text(), "hello ");
        assert_eq!(composer.draft().cursor(), 6);
        typed(&mut composer, "world", start);
        for meta in ["\x1bf", "\x1bd"] {
            feed(&mut composer, meta, start);
            assert_eq!(composer.draft().text(), "hello world");
            assert_eq!(composer.notice(), None);
        }
        feed(&mut composer, "\x1bb", start);
        feed(&mut composer, "\x1bd", start);
        assert_eq!(composer.draft().text(), "hello ");
        typed(&mut composer, "world", start);
        assert!(feed(&mut composer, "\x1b\r", start).is_empty());
        assert_eq!(composer.draft().text(), "hello world\n");
        // The editor's name follows this process's VISUAL and EDITOR; the names themselves are
        // the_editor_is_named_by_the_table_or_its_base_name's.
        assert_eq!(
            composer.notice(),
            Some(format!("ctrl+g to edit in {}", editor_name()))
        );
    }

    #[test]
    fn an_esc_on_a_new_draft_in_the_esc_window_clears_it_after_ctrl_c() {
        // fixtures/terminal/esc-window-ctrlc-120x40.json, escwin-new.
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut composer = fresh();
        typed(&mut composer, "draft one", start);
        press(&mut composer, Key::Esc, start);
        press(&mut composer, Key::CtrlC, at(214));
        typed(&mut composer, "two", at(351));
        assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
        let effects = press(&mut composer, Key::Esc, at(460));
        assert_eq!(effects, [Effect::History("two".into())]);
        assert!(composer.draft().is_empty());
        assert_eq!(composer.notice(), None);
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
        // A third Esc on the empty draft draws nothing.
        composer.expire(at(1566));
        assert!(press(&mut composer, Key::Esc, at(1566)).is_empty());
        assert_eq!(composer.notice(), None);
    }

    #[test]
    fn up_on_the_first_row_recalls_the_history_and_down_restores_the_draft() {
        // fixtures/terminal/composer-keys-queued-120x40.json, keys-first-row.
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "earlier entry", start);
        press(&mut composer, Key::Esc, start);
        press(&mut composer, Key::Esc, start);
        typed(&mut composer, "line one", start);
        press(&mut composer, Key::Newline, start);
        typed(&mut composer, "line two", start);
        press(&mut composer, Key::Up, start);
        assert_eq!(composer.draft().cursor(), 8);
        press(&mut composer, Key::Up, start);
        assert_eq!(composer.draft().text(), "earlier entry");
        assert_eq!(composer.draft().cursor(), 13);
        press(&mut composer, Key::Up, start);
        assert_eq!(composer.draft().text(), "earlier entry");
        press(&mut composer, Key::Down, start);
        assert_eq!(composer.draft().text(), "line one\nline two");
        assert_eq!(composer.draft().cursor(), 0);
        press(&mut composer, Key::Down, start);
        press(&mut composer, Key::Down, start);
        assert_eq!(composer.draft().cursor(), 9);
        press(&mut composer, Key::CtrlHome, start);
        press(&mut composer, Key::CtrlEnd, start);
        assert_eq!(composer.draft().cursor(), 9);
    }

    fn argument_fixture() -> serde_json::Value {
        serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/discovery/argument-rows-and-hidden-commands-120x40.json"
        ))
        .unwrap()
    }

    fn recorded_steps(fixture: &serde_json::Value, labels: &[&str]) -> Vec<serde_json::Value> {
        let launch = fixture["launches"]
            .as_array()
            .unwrap()
            .iter()
            .find(|launch| launch["name"].as_str() == Some("launch 2: argument rows after Tab"))
            .unwrap();
        let steps = launch["steps"].as_array().unwrap();
        labels
            .iter()
            .map(|label| {
                steps
                    .iter()
                    .find(|step| step["label"].as_str() == Some(*label))
                    .unwrap_or_else(|| panic!("no step {label}"))
                    .clone()
            })
            .collect()
    }

    /// Rows 31 to 35 of the fullscreen frame the view draws at 120x40.
    fn menu_window(composer: &Composer) -> Vec<String> {
        use super::super::view::{DraftView, Frame};
        use ratatui::buffer::Buffer;
        use ratatui::layout::Rect;
        use ratatui::widgets::Widget;
        let area = Rect::new(0, 0, 120, 40);
        let mut buffer = Buffer::empty(area);
        let frame = Frame {
            workspace: "w",
            draft: DraftView::new(composer.draft(), 120)
                .with_hint(composer.hint())
                .with_history(composer.history_label()),
            menu: composer.menu(),
            notice: composer.notice(),
            footer: composer.footer().map(str::to_owned),
            ..Default::default()
        };
        (&frame).render(area, &mut buffer);
        (31..=35u16)
            .map(|y| {
                (0..120u16)
                    .map(|x| buffer[(x, y)].symbol().to_owned())
                    .collect::<String>()
                    .trim_end_matches(' ')
                    .to_owned()
            })
            .collect()
    }

    /// The draft's typed cells from a recording, before the bracketed hint it draws after them.
    fn recorded_draft(step: &serde_json::Value) -> String {
        let column = step["drawnCursor"]["column"].as_u64().unwrap() as usize;
        step["draft"]
            .as_str()
            .unwrap()
            .chars()
            // The recording has a bracketed hint after `/effort `; Ryuzi draws none there, by
            // decision.
            .take(column - 2)
            .collect()
    }

    fn replay_recording(steps: &[serde_json::Value]) {
        replay_recording_for(steps, &[]);
    }

    fn replay_recording_for(steps: &[serde_json::Value], effort_levels: &[&str]) {
        let start = Instant::now();
        let mut composer = fresh();
        composer.set_effort_levels(effort_levels.iter().map(|level| (*level).into()).collect());
        let mut rows = vec![String::new(); 5];
        for step in steps {
            let label = step["label"].as_str().unwrap();
            let input = &step["input"];
            if let Some(text) = input["text"].as_str() {
                written(&mut composer, text, start);
            }
            for key in input["keys"].as_array().into_iter().flatten() {
                let key = match key.as_str().unwrap() {
                    "Tab" => Key::Tab,
                    "Down" => Key::Down,
                    "Up" => Key::Up,
                    other => panic!("unexpected key {other} in {label}"),
                };
                press(&mut composer, key, start);
            }
            if let Some(changed) = step["rowsChanged"].as_object() {
                for (row, text) in changed {
                    if let Ok(row) = row.parse::<usize>() {
                        if (31..=35).contains(&row) {
                            rows[row - 31] = text.as_str().unwrap().to_owned();
                        }
                    }
                }
            }
            assert_eq!(
                composer.draft().text(),
                recorded_draft(step),
                "{label}: draft"
            );
            if let Some(cursor) = step.get("drawnCursor").filter(|cursor| !cursor.is_null()) {
                let row = cursor["row"].as_u64().unwrap() as usize;
                let column = cursor["column"].as_u64().unwrap() as usize;
                let drawn = super::super::view::DraftView::new(composer.draft(), 120);
                assert_eq!(
                    (37 + drawn.cursor.0, drawn.cursor.1),
                    (row, column),
                    "{label}: cursor"
                );
            }
            if label == "aeff1" {
                // aeff1 has no frame to compare: the recording's command menu for '/eff' holds
                // bundled skills Ryuzi does not ship and its own description column, so only
                // draft and selection are compared.
                assert_eq!(
                    selected(&composer).as_deref(),
                    step["selected"].as_str(),
                    "{label}: selected"
                );
            } else {
                assert_eq!(menu_window(&composer), rows, "{label}: rows");
            }
        }
    }

    #[test]
    fn effort_argument_rows_replay_the_recording() {
        // fixtures/discovery/argument-rows-and-hidden-commands-120x40.json, steps 36 to 41.
        let fixture = argument_fixture();
        replay_recording_for(
            &recorded_steps(
                &fixture,
                &["aeff1", "aeff2", "aeff3", "aeff4", "aeff5", "aeff6"],
            ),
            &["low", "medium", "high", "xhigh"],
        );
    }

    #[test]
    fn color_argument_rows_narrow_to_the_typed_prefix() {
        // fixtures/discovery/argument-rows-and-hidden-commands-120x40.json, steps 76 and 77.
        let fixture = argument_fixture();
        replay_recording(&recorded_steps(&fixture, &["cq1", "cq2"]));
    }

    #[test]
    fn a_partial_color_argument_ignores_tab() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/color p", start);
        assert!(press(&mut composer, Key::Tab, start).is_empty());
        assert_eq!(composer.draft().text(), "/color p");
        assert_eq!(selected(&composer), None);
        assert_eq!(
            composer.menu(),
            Some(Menu::Choices {
                choices: vec!["purple".into(), "pink".into()],
                selected: None,
            })
        );
    }

    #[test]
    fn a_partial_color_argument_keeps_history_navigation() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "hello", start);
        press(&mut composer, Key::Enter, start);
        assert_eq!(composer.draft().text(), "");
        typed(&mut composer, "/color p", start);
        assert_eq!(composer.draft().text(), "/color p");
        assert_eq!(
            menu_window(&composer),
            ["", "", "", "    purple", "    pink"].map(String::from)
        );
        press(&mut composer, Key::Up, start);
        assert_eq!(composer.draft().text(), "hello");
        assert_eq!(composer.menu(), None);
        press(&mut composer, Key::Down, start);
        assert_eq!(composer.draft().text(), "/color p");
    }

    #[test]
    fn effort_level_changes_leave_other_lists_untouched() {
        let start = Instant::now();
        let paths = Listed(vec!["README.md"]);
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let mut composer = Composer::new(catalog, Some(Box::new(paths)));
        composer.restore("@", None);
        assert_eq!(composer.draft().text(), "@");
        assert_eq!(composer.menu(), None);
        let before = format!("{:?}", composer.list);
        composer.set_effort_levels(vec!["low".into(), "high".into()]);
        assert_eq!(format!("{:?}", composer.list), before);
        assert_eq!(composer.menu(), None);
        // The general refresh this draft would have had from a level change gives a mention list.
        composer.refresh(false, start);
        assert!(matches!(composer.menu(), Some(Menu::Mentions { .. })));
    }

    #[test]
    fn paste_normalizes_tabs_ansi_and_controls() {
        let start = Instant::now();
        let mut composer = fresh();
        composer.handle(
            Input::Paste("a\tb\x1b[31mc\x1bd\x07e\x03f\0g\r\nh\ri".into()),
            start,
            WIDTH,
            ROWS,
        );
        assert_eq!(composer.draft().text(), "a    bcdefg\nh\ni");
    }
}
