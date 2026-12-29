//! The composer's types: its timings and limits, what a key asks of the shell, the open list,
//! and the @ list's paths and the index read for it.

use std::fmt::Debug;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use super::super::draft::Draft;
use super::super::mentions::Token;
use super::super::menu;
use super::super::skills::Invocation;
use super::super::view::Entry;
use crate::domain::command::Found;
use crate::domain::mention::{self, Suggestion};
use crate::domain::renderer::Renderer;

/// What a lone '/' submitted with the menu closed adds to the transcript.
pub(super) const COMMAND_FORM: &str = "❯ Commands are in the form /command [args]";

/// A second Ctrl+C, or Ctrl+D on an empty draft, within this time of the first exits.
pub const EXIT_WINDOW: Duration = Duration::from_millis(800);
/// A second Esc within this time of the first clears the draft.
pub(in super::super) const ESC_WINDOW: Duration = Duration::from_millis(800);
/// The editor hint shows this long after the draft gets its second line.
pub(super) const EDITOR_HINT: Duration = Duration::from_secs(5);
/// The effort notice shows this long after its first frame or a picker posts it.
pub(super) const EFFORT_NOTICE: Duration = Duration::from_secs(10);
/// A chord's timeout notice shows this long (chunk-b91r404j.js, `timeoutMs:3000`;
/// fixtures/terminal/key-chords-120x40.json).
pub(super) const CHORD_NOTICE: Duration = Duration::from_secs(3);
/// A second stop chord at most this long after the one that asked for it stops the background
/// agents, and the question shows this long (chunk-7efwbsvy.js, `Prt=3000`).
pub(super) const KILL_AGENTS_WINDOW: Duration = Duration::from_secs(3);
/// What the first stop chord asks (chunk-7efwbsvy.js, `kill-agents-confirm`;
/// fixtures/terminal/kill-agents-120x40.json).
pub(super) const KILL_AGENTS_CONFIRM: &str = "Press ctrl+x ctrl+k again to stop background agents";
/// The notice of the image paste key with nothing to paste shows this long (chunk-7efwbsvy.js,
/// `timeoutMs:1000`; fixtures/terminal/image-paste-120x40.json, empty: 997 ms).
pub(super) const NO_IMAGE_NOTICE: Duration = Duration::from_millis(1000);
/// The paste hint shows this long after a paste becomes a placeholder.
pub(super) const PASTE_HINT: Duration = Duration::from_secs(8);
/// A paste longer than this many characters becomes a placeholder.
pub(super) const PASTE_LIMIT: usize = 800;
/// A paste with more line breaks than this becomes a placeholder, and also one with more than
/// the screen's rows less this many.
pub(super) const PASTE_BREAKS: usize = 2;
pub(super) const PASTE_ROWS_KEPT: usize = 10;
/// While the index is read, the composer looks for it this often at first,
pub(super) const INDEX_POLL: Duration = Duration::from_millis(10);
/// for this long after the read starts,
const INDEX_FAST: Duration = Duration::from_secs(1);
/// and then this often, so that a read that never ends does not keep the shell busy.
const INDEX_SLOW_POLL: Duration = Duration::from_millis(200);
/// What the transcript says when the worker reading the index ends without it. Ryuzi's own
/// words: the comparator has no such failure to compare with.
pub(super) const INDEX_FAILED: &str = "The @ list could not read the Workspace's files.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExitKey {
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
    /// Edit the script of the open Workflow review.
    EditScript,
    Exit,
    Focus(String),
    /// Switches to this renderer, run by this command.
    Switch(Renderer, String),
    /// `Yes, try it` on the fullscreen offer: the trial of the fullscreen renderer.
    TryFullscreen,
    /// Adds this entry to the transcript.
    Transcript(Entry),
    /// Submits this prompt.
    Submit(Draft),
    /// Runs this command, typed in shell mode.
    Shell(String),
    Effort {
        level: String,
        line: String,
    },
    Memory,
    /// Opens the theme picker of /theme.
    Theme,
    /// Opens the /scroll-speed dialog.
    ScrollSpeed,
    Help(Vec<menu::HelpCommand>, bool),
    Usage,
    Status,
    PluginPanel(String),
    Hooks,
    Tasks,
    /// /workflows: opens the panel of the Session's workflow runs at once.
    Workflows,
    /// /diff: its line.
    Diff(String),
    /// /list-agents: its line.
    ListAgents(String),
    /// /background: its line and its prompt, empty when none was given.
    Background {
        line: String,
        prompt: String,
    },
    /// /stop in a background Session: its line.
    Stop(String),
    /// /subtask: its line and its task, empty when none was given.
    Subtask {
        line: String,
        task: String,
    },
    Mcp,
    Powerup,
    SkillPanel(Vec<super::super::skill_panel::Skill>),
    Rewind,
    Resume(Resume),
    Rename(String, String),
    /// /color: its line and the colour it sets.
    Color {
        line: String,
        color: String,
    },
    Redraw,
    /// Ctrl+L and Cmd+K: the whole screen is written again; the draft and the Session stay.
    ForceRedraw,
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
    /// `/terminal-setup`, typed as `line`.
    TerminalSetup(String),
    /// Opens the profile's keybindings file in the editor.
    Keybindings(String),
    /// `/add-dir <path>`, or bare `/add-dir` with `path` empty, typed as `line`.
    AddDirectory {
        path: String,
        line: String,
    },
}

/// The open list and what it was made from. Nothing is selected until Down or Up when the list
/// says so.
#[derive(Debug, Clone)]
pub(super) enum List {
    Commands {
        found: Vec<Found>,
        selected: Option<usize>,
    },
    Emoji {
        start: usize,
        matches: Vec<(&'static str, &'static str)>,
        selected: usize,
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
pub(super) const CHOICE_COLUMN: usize = 16;

/// Where the @ list finds paths. The shell gives the composer the files of the folder the Session
/// works in.
pub trait Paths: Debug + Send + Sync {
    /// The folder the paths are read from now.
    fn folder(&self) -> PathBuf {
        PathBuf::new()
    }
    /// The entries a bare '@' lists.
    fn top_level(&self) -> Vec<String>;
    /// The index a query searches; it may take a while in a large Workspace.
    fn index(&self) -> mention::Index;
    /// Whether something is at `path`, which a submitted line that names no command starts with.
    fn exists(&self, path: &str) -> bool {
        std::path::Path::new(path).exists()
    }
}

/// The index of the @ list: not read yet, being read on a worker thread since `started` and
/// last looked for at `looked`, or read.
#[derive(Debug)]
pub(super) enum Reading {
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
pub(super) enum Look {
    /// Nothing new: not being read, already read, or still being read.
    Nothing,
    /// The index has arrived.
    Arrived,
    /// The worker ended without it; the index stays empty.
    Failed,
}

/// The source of the @ list's paths, and the index of `folder` a query searches, read on a worker
/// thread that the first '@' there starts, so that no key waits for it. A query before the index
/// is read finds only agents; the composer makes its list again when the index arrives.
#[derive(Debug)]
pub(super) struct Files {
    pub(super) source: Arc<dyn Paths>,
    pub(super) index: Reading,
    pub(super) folder: PathBuf,
}

impl Files {
    /// Starts reading the index at `now`, the first time and after a move to another folder.
    pub(super) fn start(&mut self, now: Instant) {
        let folder = self.source.folder();
        if !matches!(self.index, Reading::Idle) && self.folder == folder {
            return;
        }
        self.folder = folder;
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
    pub(super) fn poll(&mut self, now: Instant) -> Look {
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
    pub(super) fn next_look(&self) -> Option<Instant> {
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
    pub(super) fn pending(&self) -> bool {
        matches!(self.index, Reading::Pending { .. })
    }
}
