//! The conversation in the shell (ADR 0001, the original product design "Routing, access and
//! consent"): `/connect` (also `/login`) and `/model` (ADR 0061), the consent panel a
//! transfer of history waits on, and submitted prompts, each run by the engine's Turn driver on
//! its own thread while the spinner runs, with the reply drawn once its text block ends
//! (fixtures/terminal/stream-two-chunks-120x40.json). Wording without a comparator equivalent is
//! Ryuzi's own.

mod background;
mod clicks;
mod hand_over;
mod job;
mod key_handling;
mod list_agents;
mod login;
mod loops;
mod own_calls;
mod panels;
mod peers;
mod permission_rows;
mod picker;
mod poll;
mod running;
mod spinner;
mod subagent_view;
mod submit;
mod subtask;
mod summarize;
mod teammates;
mod usage;
mod user_shell;
mod workflow_browser;
mod workflow_review;
mod workflows;

#[cfg(test)]
mod sign_in;

use std::hash::{BuildHasher, RandomState};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, TryLockError};
use std::thread;
use std::time::{Duration, Instant};

use super::connect::{self, accounts as account_panel};
use super::draft::Draft;
use super::effort_panel;
use super::grouped::{self, Folded};
use super::hooks_panel;
use super::keys::Key;
use super::mcp_panel;
use super::option_clicks::{Clicked, Options, SETTLE};
use super::permissions::{AddDir, Host, Permissions, View};
use super::plan::{entry_rows, Dialog as PlanDialog, Entering};
use super::plugin_panel;
use super::question::Dialog;
use super::reader;
use super::rewind::{Decision, Picker, Point};
use super::skills::Invocation;
use super::status::{self, Tab};
use super::theme::{read_customs, Colours, Picker as ThemePicker, Theme};
use super::tool_hooks::{self, ToolHooks};
use super::view::{self, Entry, Laid};
use super::wrap;
use crate::adapters::input::{accounts, combos, debug, failure, selection};
use crate::adapters::output::assembly::Disk;
use crate::adapters::output::catalog::{codex_account, go::Model as GoModel, Effort};
use crate::adapters::output::credentials::{Change, Protected};
use crate::adapters::output::plan::AccountUsage;
use crate::adapters::output::settings::transcript::{Preferences, ViewMode};
use crate::adapters::output::settings::ModelEdit;
use crate::adapters::output::{enrollment, mcp, plan, process, themes};
use crate::application::assembly::{self, CommandOutput, Grants, SessionActions};
use crate::application::chat::{
    replacement, AutomaticSummary, BareLogout, Chat, Credential, Delta, LoginError, LogoutError,
    Outgoing, PromptCompaction, Source, TitleRequests, TitleRoute, USER_INTERRUPT,
};
use crate::application::driver::{
    self, Handoff, Interrupted, PromptFailure, ReplyUsage, SharedRecorder, TurnLog,
};
use crate::application::hooks::Hook;
use crate::application::policy::{Editor, Files, NotSaved};
use crate::application::retry::{Interrupt, Retrying};
use crate::application::session::{MessageDetail, Recorder};
use crate::application::tools::{
    self, bash, messaging, Actions, Answer, Cancel, Effects, Offer, Question, Report, INTERRUPTED,
    REJECTED,
};
use crate::domain::action::{Content, Outcome, ToolResult, ToolUse};
use crate::domain::context::{Attachment, Mentioned};
use crate::domain::journal::{self, ModeOrigin, Record, Reopened, RewindSummary, SavedMode};
use crate::domain::model::ModelRef;
use crate::domain::notebook;
use crate::domain::patch::{self, Hunk, Kind};
use crate::domain::permission::{self, Ask, Mode, Places, Rule};
use crate::domain::session::{Choice, Denied, Entrypoint, Message};
use crate::domain::turn::counting::{self, Counting, Following, Note, Shown};
pub use crate::domain::turn::duration;
use crate::domain::turn::{self, is_blank, Connection, TurnError};
use panels::{status_account_kind, PanelHost};
use permission_rows::{
    changed_lines, content_rows, denied_rows, diff_rows, from_root, permission_rows_from,
    preview_hunks, prompt_cursor, quoted, search_summary, written_rows, CHOICE_INDENT,
};
pub(super) use permission_rows::{command_rows, web_permission_text, DIFF_INDENT};
use running::{
    call_error, join, leave, message_rows, no_such_task, refuse, resend_may_cure, search_error,
    single_bash, tool_marker, worked_row, Active, Call, CallContext, McpTool, McpTools, Phase,
    Progress, Running, Stop, Wait, INTERRUPTION, STILL_RUNNING,
};
pub(super) use running::{MOVE_CHORD_HINT, MOVE_HINT};
use usage::{plan_rows, read_plan, CreditPicker, PlanReply, PlanUsage, SessionUsage};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PromptFrame {
    Pending,
    Clipped,
    Visible,
}

/// The Actions a Session's Turns run, shared with the thread that runs a Turn.
pub type SharedActions = Arc<Mutex<Actions<Box<dyn Effects + Send>>>>;
pub(super) type Turns = driver::Handle<Box<dyn Effects + Send>>;
pub(super) use submit::TURNS;

fn transcript_path(journal: &SharedRecorder) -> Option<std::path::PathBuf> {
    journal
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .transcript_path()
}

/// The entry the classic renderer's screen starts with after a compaction: it names the journal's
/// file, when there is one, and the /rewind point of the `/compact` `command`.
fn compacted_entry(
    journal: Option<&SharedRecorder>,
    places: Option<&Places>,
    command: Option<usize>,
) -> Entry {
    let home = places.and_then(|p| p.home.as_deref());
    let path = journal.and_then(transcript_path);
    Entry::Compacted {
        path: path.map(|path| super::view::shown_workspace(&path, home)),
        command,
    }
}

/// Saves a rule a prompt's second choice allows from now on, in the local settings of the folder
/// the Session works in.
pub type SaveRule = Box<dyn FnMut(&Rule)>;

/// The spinner's frames, played forward then back as the comparator plays its own on terminals
/// other than Ghostty (static reading of its bundle; the frame is normalized in
/// fixtures/terminal/stream-two-chunks-120x40.json), one every [`SPIN`], a period of Ryuzi's own.
const SPINNER: [char; 12] = ['·', '✢', '*', '✶', '✻', '✽', '✽', '✻', '✶', '*', '✢', '·'];
pub(super) const SPIN: Duration = Duration::from_millis(120);
/// How long a Turn runs before the spinner shows its elapsed seconds with no reply text yet, as
/// the comparator's did (evidence 4732bd02-3b6b-4d20-b5b0-cdd6bd633eed, claude-b-stream-one-line
/// run 2; its bundle's spinner, static reading).
const TIMER: Duration = Duration::from_millis(16_000);
/// How often the shell looks for a running Turn's events.
const POLL: Duration = Duration::from_millis(40);
/// The longest wait between two looks at the clock while a Cron job waits for its time.
const SCHEDULED_LOOK: Duration = Duration::from_secs(1);
/// How often a running group's first cells blink: Ryuzi's own period, as the fixture does not
/// compare it (fixtures/terminal/thinking-and-tool-blocks-120x40.json; evidence
/// 133a55e3-7f2b-4e4f-b50d-34051c932a2f).
const BLINK: Duration = Duration::from_millis(500);
/// The spinner's glyph under `prefersReducedMotion`, which also holds a running group's first
/// cells still (fixtures/terminal/reduced-motion-120x40.json).
const STILL: char = '●';

/// The spinner shared by a running Turn and its row in the agent view.
pub(super) fn spinner_frame(elapsed: Duration, reduced_motion: bool) -> char {
    if reduced_motion {
        return STILL;
    }
    let frame = (elapsed.as_millis() / SPIN.as_millis()) as usize % SPINNER.len();
    SPINNER[frame]
}

/// A spinner row: the glyph and `verb`, then in brackets the elapsed time, the token `count`
/// where there is one, and `note`. With neither, the time shows once it is past [`TIMER`].
fn spinner_row(
    glyph: char,
    verb: &str,
    elapsed: Duration,
    count: Option<String>,
    note: &str,
) -> String {
    let mut row = format!("{glyph} {verb}…");
    if let Some(count) = count {
        row.push_str(&format!(" ({} · {count}{note})", duration(elapsed)));
    } else if !note.is_empty() || elapsed > TIMER {
        row.push_str(&format!(" ({}{note})", duration(elapsed)));
    }
    row
}

/// What a spinner row says of the Model's thinking: words that change as it goes on, then how
/// long it took in whole seconds (fixtures/terminal/spinner-token-count-120x40.json).
fn thinking_note(note: Option<Note>) -> String {
    let words = match note {
        None => return String::new(),
        Some(Note::Thought(took)) => {
            let seconds = (took.as_millis() + 500) / 1_000;
            return format!(" · thought for {}s", seconds.max(1));
        }
        Some(Note::Thinks(so_far)) => match so_far.as_secs() {
            0..10 => "thinking",
            10..20 => "still thinking",
            20..30 => "thinking more",
            30..45 => "thinking some more",
            _ => "deep in thought",
        },
    };
    format!(" · {words}")
}

/// A running group's first two cells, `shown` after it was first drawn: blinking between '● '
/// and two spaces every [`BLINK`], or held at '● ' when `still`.
fn bullet(shown: Duration, still: bool) -> &'static str {
    if still || (shown.as_millis() / BLINK.as_millis()).is_multiple_of(2) {
        "● "
    } else {
        "  "
    }
}
/// The composer's placeholder after a key the Provider refused, and after a server error or a
/// connection that failed (fixtures/terminal/error-401-120x40.json, connection-error-120x40.json).
const FIX_KEY: &str = "Once fixed, resend your message";
const RESEND: &str = "Resend your message to try again";

/// The settings file whose `model` setting decides the default for new sessions, when it is the
/// local or the project file, and that setting: /model names it when it pins another Model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub file: String,
    pub model: String,
}

/// Saves a selection as the `model` user setting, the default for new sessions, or says why it
/// was not saved.
pub type Save =
    Box<dyn FnMut(crate::adapters::output::settings::ModelEdit<'_>) -> Result<(), String>>;
/// Reads what a prompt's mentions attach from the folder the Session works in.
pub type Attach = Box<dyn Fn(&str, &std::path::Path) -> Mentioned>;

pub struct Conversation {
    /// Whether a background worker hosts this Session, even while a Client is attached.
    pub(super) hosted: bool,
    /// The short id of that worker's job.
    pub(super) job: Option<String>,
    /// What this background Session asks about itself after its Turns.
    job_reports: job::JobReports,
    /// The launch options a Session handed over with `/background` takes.
    pub(super) relaunch: Vec<String>,
    pub(super) session_name: Option<String>,
    /// The colour /color set for the composer's rules, none for the theme's own.
    pub(super) session_color: Option<String>,
    pub(super) session_title: Option<String>,
    /// Only Sessions created by this launch ask for titles.
    generate_titles: bool,
    /// The Session's title requests, which outlive the Turn that asked.
    titles: TitleRequests,
    /// A title that arrived during a Turn, recorded once the Turn has ended.
    unrecorded_title: Option<String>,
    /// `terminalTitleFromRename`: whether `/rename` names the terminal title too.
    pub(super) title_from_rename: bool,
    /// The mouse wheel's speed and acceleration, which /scroll-speed changes.
    pub(super) wheel: super::wheel::Wheel,
    chat: Chat,
    pub(super) memory: super::memory::Memory,
    effort: Effort,
    picker: picker::State,
    operation: Option<Operation>,
    #[cfg(test)]
    sign_in_file: Option<std::path::PathBuf>,
    #[cfg(test)]
    pub(super) sign_in_browser: Option<(Sender<String>, Option<u16>)>,
    redemption: Option<thread::JoinHandle<()>>,
    warned_billing: Vec<&'static str>,
    /// The OpenCode Go sign-in this Session had no access with at launch or lost to a
    /// revocation. Without access, no other saved default counts as in use.
    go_lost: Option<Credential>,
    usage: SessionUsage,
    /// A refused batch stays editable until Up takes it back.
    pub(super) queue_paused: bool,
    running: Option<Running>,
    /// The Turn driver of the Session: its owner thread runs every Turn.
    turns: Turns,
    /// Escape returns the draft immediately, but the worker may still own the recorder.
    interrupted: Vec<thread::JoinHandle<()>>,
    panel: Option<Panel>,
    /// When the frame that first showed the open prompt was published.
    prompt_appeared: Option<Instant>,
    /// The command's dialog with options to click, and when a frame first showed it.
    dialog_shown: Option<(clicks::Dialogue, Instant)>,
    powerup_start: Instant,
    /// The prompts a restore can go back to, oldest first.
    points: Vec<Point>,
    /// Checkpoints written for Turns that never entered this Session's history.
    omitted: Vec<usize>,
    /// How many prompts were started on this journal, the next [`Point::index`].
    prompts: usize,
    /// The last /loop wake-up's row, under which a later quiet tick folds.
    tick: Option<loops::Tick>,
    pub(super) restored_prompt: Option<String>,
    /// A command typed in shell mode that runs.
    user_shell: Option<user_shell::UserShell>,
    /// The command Esc stopped, to come back as a shell draft.
    pub(super) restored_shell: Option<String>,
    pub(super) blocked_draft: Option<Draft>,
    pub(super) summary_notice: Option<&'static str>,
    /// Whether the classic renderer draws the Session: a compaction then replaces the Turns that
    /// are no longer sent.
    classic: bool,
    /// Whether rows the classic renderer has printed were replaced, so it prints them again.
    reprint: bool,
    /// The answer to the fullscreen offer, until the shell acts on it.
    pub(super) offer_answer: Option<super::fullscreen_offer::Answer>,
    /// What this Session's inbox for local peers brought, when it has one.
    peers: Option<peers::Desk>,
    pub(super) previous: Option<String>,
    pub(super) resume: Option<String>,
    approved_command: Option<Invocation>,
    pub(super) debug_log: Option<debug::command::SessionLog>,
    /// The notice under the header naming the file the Session's Model came from, while that
    /// Model is the Session's: its ID and the notice.
    origin: Option<(String, String)>,
    /// The company announcement shown under the header for the launch.
    pub(super) announcement: Option<String>,
    /// The notice under the header that only the detailed transcript shows.
    pub(super) hidden_notice: Option<String>,
    /// The notice naming the tmux session the shell runs in.
    tmux: Option<String>,
    /// Why the launch's configured Model named no Model, which a prompt is refused with until a
    /// Model is selected (ADR 0036).
    launch_error: Option<String>,
    /// The launch's resolved fallback stays on its original Provider.
    fallback: Option<ModelRef>,
    pin: Option<Pin>,
    save: Save,
    detailed: bool,
    pub(super) show_all: bool,
    pub(super) preferences: Preferences,
    /// `prefersReducedMotion`: the spinner's glyph and a running group's first cells stay still.
    reduced_motion: bool,
    /// The screen-reader mode draws the conversation, whose calls group as it groups them.
    flat: bool,
    /// The composer's placeholder after the last Turn failed, until the next prompt.
    placeholder: Option<&'static str>,
    /// The Actions Turns run, with what saves a prompt's lasting rule; none when the shell
    /// offers no tools.
    actions: Option<(SharedActions, SaveRule)>,
    /// Command hooks of the current Session and its Turns.
    pub(super) hooks: Option<ToolHooks>,
    mcp: McpTools,
    /// The /mcp panel uses the same profile file as the saved server declarations.
    pub(super) mcp_state: Option<std::path::PathBuf>,
    started_servers: Vec<mcp::StartedServer>,
    // Retain the current journal chain until ToolSearch can see the server inventory.
    pub(super) mcp_startup: Option<(mcp::Startup, Vec<Record>)>,
    pub(super) footer: super::footer::Footer,
    agents: background::Agents,
    /// The workflow runs shown (F12 R66).
    workflows: workflows::Workflows,
    /// Last snapshot before a Turn takes the Actions lock.
    footer_shells: Vec<tools::RunningShell>,
    /// As `footer_shells`, the MCP calls moved to the background.
    footer_mcp: Vec<tools::mcp_task::McpRow>,
    /// The rows of the calls the person stopped, to show under the next prompt.
    stop_rows: Vec<String>,
    shell_focus: bool,
    /// The places the Actions judge calls against when the shell opened, which a call's rows
    /// name its file from.
    places: Option<Places>,
    /// The Session's journal, which records each Turn as it runs (ADR 0010, part 4); none when
    /// the Session is not kept.
    journal: Option<SharedRecorder>,
    /// Reads what a submitted prompt's mentions attach; none attaches nothing.
    attach: Option<Attach>,
    /// The footer's mode and the policy shared with the running Turn. The Turn
    /// holds the Actions lock while waiting for replies, but not this one.
    judgement: tools::SharedJudgement,
    /// The Session's policy and working directories as the /permissions panel and /add-dir show
    /// and change them, with the settings files they save changes in; none without Actions.
    policy: Option<Editor>,
    /// The spinner tip picked when the last Turn ended, which the next Turns draw.
    picked_tip: Option<spinner::Tip>,
    /// The theme the frame is drawn in, and the setting /theme saves.
    theme: Theme,
}

/// Background provider work that can be dismissed without saving a late result.
struct Operation {
    worker: thread::JoinHandle<()>,
    started: Instant,
    line: String,
    status: String,
    interrupt: Interrupt,
    result: Receiver<Result<OperationResult, String>>,
    automatic: Option<Waiting>,
}

/// What an automatic compaction goes before.
enum Waiting {
    /// A prompt the user sent.
    Prompt(Box<AutomaticSubmission>),
    /// The prompt of a Cron job or a wake-up that came due.
    Job(loops::Scheduled),
}

struct AutomaticSubmission {
    submission: Submission,
    invocation: Option<Invocation>,
    mentioned: Mentioned,
    now: Instant,
}

enum OperationResult {
    Compacted(String),
    Automatic(AutomaticSummary),
    Summarized(RewindSummary),
    Context {
        counts: crate::application::chat::Counts,
        skills: usize,
        all: bool,
    },
    Login(String, String, Credential, Option<Vec<GoModel>>),
}

fn resolve_points(points: &mut [Point], reopened: &Reopened, recorder: &Recorder) {
    for point in points {
        let record = recorder.checkpoints()[point.index];
        point.history = reopened.starts.get(&record).copied();
    }
}

/// The transcript of a reopened Session, drawn from the `records` its journal kept as it was
/// shown live: each prompt; each reply's visible text; a call that ran, collapsed to its row; a
/// denied or refused call; a call the user interrupted, or whose result the journal never got,
/// with 'No result recorded for 1 call', its command and the interruption; and each finished
/// Turn's completion row (fixtures/sessions/killed-action-continue-120x40.json,
/// esc-interrupt-resume-120x40.json, resume-picker-and-continue-120x40.json). What the Session
/// owed and wrote later, such as 'No response requested.', is not shown. A call's file is shown as
/// `places` show it.
fn transcript(
    records: &[Record],
    places: Option<&Places>,
    mcp: &McpTools,
    recorder: &Recorder,
    points: &mut Vec<Point>,
    agent: Option<subagent_view::Run<'_>>,
) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut calls = Vec::new();
    let unrecorded = |calls: &mut Vec<Call>, entries: &mut Vec<Entry>| {
        for call in calls.drain(..) {
            let left = match call.tool == tools::plan::ENTER.name {
                true => entry_rows(Entering::Interrupted),
                false => Entry::Rows(call.stopped("No result recorded for 1 call")),
            };
            refuse(left, call.expanded_title(), entries);
        }
    };
    let mut checkpoints = recorder
        .checkpoints()
        .iter()
        .copied()
        .enumerate()
        .peekable();
    let mut turn = None;
    for (at, record) in records.iter().enumerate() {
        if let Record::Prompt { model, .. } = record {
            turn = Some((entries.len(), super::resume::model_id(model)));
        }
        if let Some((index, _)) = checkpoints.next_if(|&(_, position)| position == at) {
            // /compact checkpoints its summary immediately before the command.
            let source = if matches!(record, Record::Message(Message::Summary(_))) {
                records.get(at + 1).unwrap_or(record)
            } else {
                record
            };
            let line = match source {
                Record::Prompt {
                    message: Message::User(line) | Message::ExpandedPrompt { line, .. },
                    ..
                }
                | Record::Command { line, .. } => Some(line.clone()),
                Record::Prompt {
                    message: Message::UserBlocks(blocks),
                    ..
                } => {
                    let line: String = blocks
                        .iter()
                        .filter_map(|block| match block {
                            Content::Text(text) if text != USER_INTERRUPT => Some(text.as_str()),
                            _ => None,
                        })
                        .collect();
                    (!line.is_empty()).then_some(line)
                }
                _ => None,
            };
            if let Some(line) = line {
                points.push(Point {
                    line,
                    sent: Instant::now(),
                    history: None,
                    transcript: entries.len(),
                    index,
                });
            }
        }
        match record {
            Record::RewindSummary(boundary) => super::rewind::show_summary(
                &mut entries,
                points,
                boundary,
                recorder.checkpoints(),
                recorder.transcript_path().as_deref(),
                places.and_then(|p| p.home.as_deref()),
            ),
            Record::Message(Message::Summary(summary)) => {
                entries.push(Entry::Summary(summary.clone()))
            }
            Record::Message(
                Message::User(prompt) | Message::ExpandedPrompt { line: prompt, .. },
            )
            | Record::Prompt {
                message: Message::User(prompt) | Message::ExpandedPrompt { line: prompt, .. },
                ..
            } => {
                unrecorded(&mut calls, &mut entries);
                if agent.as_ref().is_some_and(|run| run.mate) {
                    entries.extend(teammates::received(prompt));
                    continue;
                }
                // The note on missed jobs, which no row showed.
                if crate::domain::cron::is_missed_note(prompt) {
                    continue;
                }
                // What a team sent the lead shows as its rows did when it came.
                if let Some(shown) = teammates::mail_entries(prompt) {
                    entries.extend(shown);
                    continue;
                }
                // The two marks are at the start of the text and exclude each other: another
                // Session's message is framed, so one that quotes a run's notice stays a message.
                if let Some(entry) = peers::replayed(prompt) {
                    entries.extend(entry);
                    continue;
                }
                // A command's record holds its expansion beside its line, a prompt's only itself.
                let typed = matches!(
                    record,
                    Record::Message(Message::User(_))
                        | Record::Prompt {
                            message: Message::User(_),
                            ..
                        }
                );
                entries.push(told_row(prompt).unwrap_or_else(|| {
                    let line = prompt.clone();
                    match typed {
                        true => Entry::prompt(line, Vec::new()),
                        false => Entry::Submitted {
                            line,
                            result: Vec::new(),
                        },
                    }
                }));
            }
            Record::Prompt {
                message: Message::UserBlocks(blocks),
                ..
            } => {
                unrecorded(&mut calls, &mut entries);
                for (i, block) in blocks.iter().enumerate() {
                    if let Content::Text(text) = block {
                        if let Some(entry) = peers::replayed(text) {
                            entries.extend(entry);
                        } else if let Some(row) = told_row(text) {
                            // Ends told together are a block each.
                            entries.push(row);
                        } else if i == 0 && text == USER_INTERRUPT && blocks.len() > 1 {
                            entries.push(Entry::Row(format!("∷ {INTERRUPTION}")));
                        } else {
                            let line = if i + 1 < blocks.len() {
                                text.strip_suffix('\n').unwrap_or(text)
                            } else {
                                text
                            };
                            entries.push(Entry::prompt(line.into(), Vec::new()));
                        }
                    }
                }
            }
            Record::Message(Message::Assistant(text)) if !is_blank(text) => {
                entries.push(Entry::reply(text.clone()));
            }
            Record::Message(Message::AssistantBlocks(blocks)) => {
                for block in blocks {
                    match block {
                        Content::Text(text) if !is_blank(text) => {
                            entries.push(Entry::reply(text.clone()));
                        }
                        Content::Thinking {
                            thinking,
                            took: Some(took),
                            ..
                        } => join(Folded::thought(thinking.clone(), *took), &mut entries),
                        Content::ToolUse(call) => {
                            let mut shown = Call::streaming(call.name.clone(), Instant::now(), mcp);
                            shown.describe(call, places);
                            shown.phase = Phase::Running;
                            let kept = agent.as_ref().and_then(|run| run.changes.get(&call.id));
                            shown.change = kept.cloned().or_else(|| {
                                let point = points.last()?;
                                recorder.recorded_change(point.index, call)
                            });
                            calls.push(shown);
                        }
                        _ => {}
                    }
                }
            }
            Record::PlanResult {
                message: Message::UserBlocks(blocks),
                review,
            } => {
                if let Some(Content::ToolResult(result)) = blocks.first() {
                    calls.retain(|call| call.id != result.tool_use_id);
                    super::plan::replay(review, places, &mut entries);
                }
            }
            Record::PlanWrite(Message::UserBlocks(blocks), _) => {
                if let Some(Content::ToolResult(result)) = blocks.first() {
                    calls.retain(|call| call.id != result.tool_use_id);
                    entries.push(Entry::Rows(vec![
                        "● Updated plan".into(),
                        "  ⎿ \u{a0}/plan to preview".into(),
                    ]));
                }
            }
            Record::PlanWrite(..)
            | Record::PlanInterruption(_)
            | Record::PlanExit { .. }
            | Record::PermissionMode { .. }
            | Record::PlanResult { .. } => {}
            Record::Message(Message::UserBlocks(blocks))
            | Record::InvalidResultFlags {
                message: Message::UserBlocks(blocks),
                ..
            } => {
                for block in blocks {
                    if let Content::Text(text) = block {
                        if text == USER_INTERRUPT {
                            entries.push(Entry::Row(format!("∷ {INTERRUPTION}")));
                        }
                        if let Some(prompt) = tools::delivered_prompt(text) {
                            entries.push(Entry::prompt(prompt.to_owned(), Vec::new()));
                        }
                        entries.extend(peers::replayed(text).flatten());
                    }
                    let Content::ToolResult(result) = block else {
                        continue;
                    };
                    let Some(index) = calls.iter().position(|call| call.id == result.tool_use_id)
                    else {
                        continue;
                    };
                    let mut call = calls.remove(index);
                    if call.tool == "ToolSearch" && result.content != tools::CANCELLED {
                        search_error(&result.content, &mut entries);
                        continue;
                    }
                    if call.tool == tools::wakeup::NAME {
                        continue;
                    }
                    if messaging::is_tool(&call.tool) {
                        let ran = match result.outcome {
                            Outcome::Ran(_) => Some(true),
                            Outcome::NotRun if result.content.starts_with("<tool_use_error>") => {
                                Some(false)
                            }
                            _ => None,
                        };
                        if let Some(rows) = message_rows(&call.tool, ran, &result.content) {
                            entries.extend(rows.map(Entry::Refusal));
                            continue;
                        }
                    }
                    if let Some(titles) = call.workflow() {
                        let failed = match result.outcome {
                            Outcome::Ran(failed) => Some(failed == Some(true)),
                            _ => None,
                        };
                        entries.push(workflows::reopened(titles, failed, &result.content));
                        continue;
                    }
                    if call.tool == tools::plan::ENTER.name {
                        // A separate tool marker follows both No and an ordinary Escape
                        // before the question. Replacement can leave no tool marker at all.
                        let entering = match (result.outcome, result.content.as_str()) {
                            (Outcome::Ran(None | Some(false)), _) => Entering::Entered,
                            (Outcome::NotRun, REJECTED)
                                if tool_marker(records, at + 1).is_some() =>
                            {
                                Entering::Declined
                            }
                            (Outcome::NotRun, REJECTED | tools::CANCELLED) => Entering::Interrupted,
                            (Outcome::NotRun, _) => {
                                let report = Report::Refused;
                                super::plan::error(&report, &result.content, &mut entries);
                                continue;
                            }
                            _ => Entering::Interrupted,
                        };
                        entries.push(entry_rows(entering));
                        continue;
                    }
                    // As live, but for a move into or out of a worktree that succeeded: the
                    // journal keeps no record of where it went.
                    let own = match result.outcome {
                        Outcome::Ran(failed) => Some((
                            Report::Ran {
                                grant: permission::Grant::Workspace,
                                shell: None,
                                change: None,
                            },
                            failed == Some(true),
                        )),
                        Outcome::NotRun if result.content.starts_with("<tool_use_error>") => {
                            Some((Report::Refused, false))
                        }
                        _ => None,
                    };
                    if let Some(entry) = own.and_then(|(report, failed)| {
                        call.own_entry(&report, &result.content, failed)
                    }) {
                        entries.push(entry);
                        continue;
                    }
                    // As live: a refused Skill call says why, and a Task call, or one of a tool a
                    // rule removed, leaves no row of its own.
                    if result.outcome == Outcome::NotRun {
                        let report = match result.content.starts_with("<tool_use_error>") {
                            true => Report::Refused,
                            false => Report::Denied,
                        };
                        if let Some(entry) = call.refused_skill(&report, &result.content) {
                            entries.push(entry);
                            continue;
                        }
                        let task = grouped::is_task(&call.tool);
                        if task && no_such_task(&result.content) {
                            call.record_run(&mut entries);
                            continue;
                        }
                        if task || call.removed_by_rule(&result.content) {
                            if let Some(entry) = call_error(&result.content) {
                                entries.push(entry);
                                continue;
                            }
                        }
                    }
                    if matches!(result.outcome, Outcome::Ran(None | Some(false))) {
                        if let (Some(header), Some(change)) = (call.header(), call.change.take()) {
                            // The Session's count of changed lines is of what ran since it opened.
                            let mut uncounted = SessionUsage::new();
                            entries.push(call.changed(header, &change, &mut uncounted));
                            continue;
                        }
                    }
                    // A Write or an Edit that was refused, as it showed live. The journal keeps no
                    // report, so the result's text tells a refusal from a denial or a rejection.
                    if result.outcome == Outcome::NotRun
                        && matches!(call.tool.as_str(), "Write" | "Edit")
                        && tools::refused_change(&call.tool, &result.content)
                    {
                        if let Some(header) = call.header() {
                            entries.push(call.not_changed(header, &result.content));
                            continue;
                        }
                    }
                    match result.outcome {
                        Outcome::Ran(failed) => {
                            call.failed = failed == Some(true);
                            call.keep_result(&result.content);
                            call.record_run(&mut entries);
                        }
                        Outcome::NotRun if result.content != REJECTED => {
                            refuse(Entry::Rows(call.not_run()), None, &mut entries);
                        }
                        Outcome::NotRun => {
                            let left = match tool_marker(records, at) {
                                None => Entry::Rows(call.not_run()),
                                Some(_) if call.tool == "Read" || call.pattern.is_some() => {
                                    call.rejected_read()
                                }
                                Some(Phase::Running) => {
                                    Entry::Rows(call.stopped("No result recorded for 1 call"))
                                }
                                Some(_) => Entry::Rows(call.stopped("Did not run 1 call")),
                            };
                            refuse(left, call.expanded_title(), &mut entries);
                        }
                        Outcome::Unknown => {
                            let left = Entry::Rows(call.stopped("No result recorded for 1 call"));
                            refuse(left, call.expanded_title(), &mut entries);
                        }
                    }
                }
            }
            Record::Command { line, result } => entries.push(Entry::Submitted {
                line: line.clone(),
                result: result.clone(),
            }),
            Record::PicturesRemoved { notice, .. } => {
                entries.push(Entry::Notice(notice.clone()));
            }
            Record::TurnEnded { elapsed_ms, clock } => {
                unrecorded(&mut calls, &mut entries);
                if let Some((start, id)) = turn.take() {
                    // The journal keeps the completion clock for the whole Turn.
                    let clock = if clock.len() == 7 && clock.ends_with("M") {
                        format!("0{clock}")
                    } else {
                        clock.clone()
                    };
                    for entry in &mut entries[start..] {
                        if let Entry::Reply { label, .. } = entry {
                            *label = Some(format!("{clock} {id}"));
                        }
                    }
                }
                let elapsed = Duration::from_millis(*elapsed_ms);
                entries.push(Entry::Row(worked_row(elapsed, clock)));
            }
            Record::Message(Message::Assistant(_) | Message::System(_) | Message::Attached(_))
            | Record::QueuedRefusal
            | Record::NoResponse
            | Record::InvalidResultFlags { .. }
            | Record::Prompt { .. }
            | Record::Title(_)
            | Record::AiTitle(_) => {}
            Record::TurnError { text, status, .. } => {
                show_error(&mut entries, *status, text.clone())
            }
        }
    }
    match agent.and_then(|run| run.pending) {
        Some(pending) => pending.append(&mut calls),
        None => unrecorded(&mut calls, &mut entries),
    }
    entries
}

/// The row a reopened Session shows for the notification `prompt`, or none for any other prompt.
fn told_row(prompt: &str) -> Option<Entry> {
    let ended = workflows::ended_row(prompt).map(Entry::Wrapped);
    ended.or_else(|| Some(Entry::Row(format!("● {}", bash::summary_of(prompt)?))))
}

/// A refused key belongs under the prompt (fixtures/terminal/error-401-120x40.json).
/// Stream errors keep their detail row. Other failures are API notices.
fn show_error(entries: &mut Vec<Entry>, status: Option<u16>, text: String) {
    if status == Some(401) {
        if let Some(Entry::Submitted { result, .. } | Entry::SlashPrompt { result, .. }) = entries
            .iter_mut()
            .rev()
            .find(|entry| matches!(entry, Entry::Submitted { .. } | Entry::SlashPrompt { .. }))
        {
            result.push(text);
        }
    } else if text.starts_with("  ⎿ ") {
        entries.push(Entry::Row(text));
    } else {
        entries.push(Entry::Notice(text));
    }
}

/// Render saved records without installing a journal or restoring history into a live chat.
pub(super) fn preview(records: &[Record]) -> Vec<Entry> {
    let recorder = Recorder::new(Box::new(crate::application::session::Unsaved));
    transcript(
        records,
        None,
        &McpTools::new(),
        &recorder,
        &mut Vec::new(),
        None,
    )
}

/// What a tool's group row counts: shell commands for Bash, calls otherwise.
fn noun(tool: &str) -> &'static str {
    match tool {
        "Bash" => "shell command",
        _ => "call",
    }
}

/// A description's first word in its -ing form, as the comparator's group row shows a running
/// call ('Create a marker directory' as 'Creating a marker directory', 'Print a marker' as
/// 'Printing a marker', 'Ping the loopback address …' as 'Pinging …'): a final silent e is
/// dropped and a final consonant after a single vowel of a short word is doubled. Verbs beyond
/// these measured ones follow the same English rules.
pub(super) fn gerund(description: &str) -> String {
    let (word, rest) = description
        .split_once(' ')
        .map_or((description, ""), |(word, rest)| (word, rest));
    let original: Vec<char> = word.chars().collect();
    let lower: Vec<char> = word.to_lowercase().chars().collect();
    let vowel = |c: char| "aeiou".contains(c);
    let vowels = lower.iter().filter(|c| vowel(**c)).count();
    let keep = |count: usize| original[..count].iter().collect::<String>();
    let stem = match lower.as_slice() {
        [.., 'i', 'e'] if original.len() == lower.len() => format!("{}y", keep(lower.len() - 2)),
        [.., a, 'e'] if !matches!(a, 'e' | 'o' | 'y') && lower.len() > 2 => {
            keep(original.len() - 1)
        }
        [.., a, b, c]
            if vowels == 1 && !vowel(*a) && vowel(*b) && !vowel(*c) && !"wxy".contains(*c) =>
        {
            format!("{word}{}", original[original.len() - 1])
        }
        _ => word.to_owned(),
    };
    match rest {
        "" => format!("{stem}ing"),
        rest => format!("{stem}ing {rest}"),
    }
}

enum Event {
    /// A compaction between the Turn's rounds left this summary and kept the round that the
    /// Model's message starts.
    Compacted(String, Option<Message>),
    Delta(Delta),
    AgentReply(String, Vec<String>),
    /// A call needs approval; the answer goes back on the sender.
    Ask(ToolUse, Question, Sender<Answer>),
    Collect(Dialog),
    Plan(tools::plan::Approval, Sender<Answer>),
    /// The call with this ID is about to run.
    Running(String),
    /// The result and report belong to the same tool-use block, even for a refusal; `hook`
    /// says that a PreToolUse hook blocked the call.
    Answered {
        id: String,
        report: Report,
        content: String,
        failed: bool,
        hook: bool,
    },
    /// What keeps a configured tool hook from running, told once.
    Notice(String),
    /// The read that ran attached these files, named relative to the working directory.
    Loaded(String, Vec<String>),
    /// A TaskStop call ended a background command; the background commands still running.
    Stopped(Vec<tools::RunningShell>),
    TakePrompts(Handoff),
    /// The prompt was blocked or could not be recorded.
    Unrecorded(PromptFailure),
    /// The Turn ended: with the shell's Actions, the Turn and the messages it added.
    End {
        launch: Option<Arc<Outgoing>>,
        result: Result<Option<tools::Turn>, TurnError>,
        request_failed: bool,
    },
}

/// The events of the engine's Turn driver as the shell draws them: a sub-agent's reply with the
/// rows of its calls, AskUserQuestion's questions as their dialog, and a Stop hook's feedback and
/// warning as notices. The shell draws nothing of the stream's parts, a request's start, a
/// foreground sub-agent's print records, a fallback, a hook's progress (R19 withdrawn) or print
/// mode's notification of a Stop hook's error.
impl Event {
    pub(super) fn shown(event: driver::Event) -> Option<Self> {
        Some(match event {
            // An automatic compaction's failure shows nothing (chunk-apeq4vjx.js, Dyo).
            driver::Event::Requesting
            | driver::Event::Replied(_)
            | driver::Event::StopHookError
            | driver::Event::CompactionStarted
            | driver::Event::CompactionFinished(Err(_))
            | driver::Event::Part(_)
            | driver::Event::AgentStarted(_)
            | driver::Event::AgentPart(_)
            | driver::Event::AgentAnswered(..)
            | driver::Event::Fallback(_)
            | driver::Event::ToolUseSummary { .. }
            | driver::Event::Hook(_) => return None,
            driver::Event::CompactionFinished(Ok(boundary)) => {
                Event::Compacted(boundary.summary?, boundary.reply)
            }
            driver::Event::StopBlock(text)
            | driver::Event::StopCapped(text)
            | driver::Event::Reminded(text)
            | driver::Event::PicturesRemoved(text) => Event::Notice(text),
            driver::Event::Delta(delta) => Event::Delta(delta),
            driver::Event::AccountRefused(line, _) => Event::Delta(Delta::AccountRefused(line)),
            driver::Event::AgentReply(text, content) => Event::AgentReply(
                text,
                content.iter().filter_map(Call::agent_progress).collect(),
            ),
            driver::Event::Ask(call, question, reply) => Event::Ask(call, question, reply),
            driver::Event::Collect(items, reply) => Event::Collect(Dialog::new(&items, reply)),
            driver::Event::Plan(approval, reply) => Event::Plan(approval, reply),
            driver::Event::Running(id) => Event::Running(id),
            driver::Event::Answered {
                id,
                report,
                content,
                failed,
                hook,
                called,
            } => Event::Answered {
                id,
                content: if matches!(report, Report::Ran { .. })
                    && matches!(
                        called.call.name.as_str(),
                        "Read" | "Bash" | "Grep" | "Glob" | "Monitor" | "SendMessage" | "TaskStop"
                    ) {
                    called.result.content
                } else {
                    content
                },
                report,
                failed,
                hook,
            },
            driver::Event::Notice(text) => Event::Notice(text),
            driver::Event::Loaded(id, files) => Event::Loaded(id, files),
            driver::Event::Stopped(stopped) => Event::Stopped(stopped.running),
            // The shell's Actions take up no end within a Turn and tell no start, and only print
            // mode tells a sub-agent's progress.
            driver::Event::Began(_)
            | driver::Event::Ended(_)
            | driver::Event::Delegated(_)
            | driver::Event::Progress(_) => return None,
            driver::Event::TakePrompts(reply) => Event::TakePrompts(reply),
            driver::Event::Unrecorded(why) => Event::Unrecorded(why),
            driver::Event::End {
                launch,
                result,
                request_failed,
                ..
            } => Event::End {
                launch,
                result,
                request_failed,
            },
        })
    }
}

/// A file change prompt's choice that switches the Session to acceptEdits.
const ACCEPT_EDITS: &str = "Yes, and switch to accept edits (auto-approve file edits and common \
                            file commands) for this session";

/// The permission prompt: the call, what it is asked with, its file as the header names it, the
/// line diff its preview draws, worked out once as it opens rather than at each frame, the
/// focused choice, how many Downs past the last choice have not been undone by an Up yet, whether
/// a frame has shown it, the inputs Tab made of Yes and of No (Tab to amend), each with its own
/// words, and where the answer goes.
struct Prompt {
    mcp: Option<Arc<McpTool>>,
    call: ToolUse,
    search: Option<String>,
    question: Question,
    file: String,
    hunks: Vec<Hunk>,
    focus: usize,
    past: usize,
    drawn: bool,
    description_expanded: bool,
    amend: [Option<Amend>; 2],
    /// A Workflow call's review.
    workflow: Option<Box<workflow_review::Review>>,
    reply: Sender<Answer>,
}

/// The input Tab makes of Yes or No: the words typed and the cursor's place in them, in
/// characters.
#[derive(Default)]
struct Amend {
    words: String,
    at: usize,
}

impl Amend {
    /// The byte the cursor is at.
    fn byte(&self) -> usize {
        self.words
            .char_indices()
            .nth(self.at)
            .map_or(self.words.len(), |(byte, _)| byte)
    }

    /// Adds `c` at the cursor, which moves past it.
    fn insert(&mut self, c: char) {
        self.words.insert(self.byte(), c);
        self.at += 1;
    }

    /// Removes the character before the cursor, if there is one.
    fn backspace(&mut self) {
        if self.at > 0 {
            self.at -= 1;
            self.words.remove(self.byte());
        }
    }
}

impl Prompt {
    /// The choices: Yes, the second choice its offer gives, and No. Ryuzi has no auto-mode choice
    /// (ADR 0025). The second choice names the rule it saves, the directory it adds (the
    /// command's path, or the folder that holds a path not made yet), or the switch to
    /// acceptEdits (fixtures/authorization/bash-repeat-approval-120x40.json,
    /// prompt-digits-and-mode-cycle-120x40.json).
    fn choices(&self) -> Vec<String> {
        if self.call.name == tools::plan::ENTER.name {
            return super::plan::ENTER_CHOICES.map(str::to_owned).to_vec();
        }
        if let Some(review) = &self.workflow {
            return review
                .choices()
                .into_iter()
                .map(|(_, label)| label)
                .collect();
        }
        let second = match &self.question.offer {
            Offer::Directory(dir) => Some(format!(
                "Yes, and always allow access to {} from this project",
                dir.display()
            )),
            Offer::Rule(_) if self.mcp.is_some() => Some("Yes, and don't ask again for".into()),
            Offer::Rule(rule) => Some(match &self.question.ask {
                Ask::Skill { workspace, .. } => format!(
                    "Yes, and don't ask again for {} in {}",
                    web_permission_text(rule.content.as_deref().unwrap_or_default(), false),
                    web_permission_text(&workspace.to_string_lossy(), false)
                ),
                Ask::ToolSearch { workspace, .. } => format!(
                    "Yes, and don't ask again for ToolSearch commands in {}",
                    web_permission_text(&workspace.to_string_lossy(), false)
                ),
                Ask::WebSearch(workspace) => format!(
                    "Yes, and don't ask again for Web Search commands in {}",
                    web_permission_text(&workspace.to_string_lossy(), false)
                ),
                Ask::WebFetch { host, .. } => format!("Yes, and don't ask again for {host}"),
                _ => format!(
                    "Yes, and don\u{2019}t ask again for: {}",
                    rule.content.as_deref().unwrap_or_default()
                ),
            }),
            Offer::AcceptEditsFromPlan | Offer::AcceptEdits => Some(ACCEPT_EDITS.to_owned()),
            // fixtures/authorization/edit-write-remaining-120x40.json, the outside Write.
            Offer::AcceptEditsIn(dir) => Some(format!(
                "{ACCEPT_EDITS}; Yes, and always allow access to {} for this session",
                dir.display()
            )),
            // fixtures/settings/add-dir-120x40-and-print.json, writeOutsideAddedDir.
            Offer::SessionFolder(dir) => Some(format!(
                "Yes, and always allow access to {} for this session",
                dir.display()
            )),
            Offer::ReadFolder(dir) => Some(format!(
                "Yes, allow reading from {} during this session",
                permission::posix_path(dir)
            )),
            Offer::Nothing => None,
        };
        let mut choices = vec!["Yes".to_owned()];
        if let Some(mut label) = second {
            if self.file_shortcut() {
                label.push_str(" (shift+tab)");
            }
            choices.push(label);
        }
        let no = if self.call.name == "WebFetch" {
            "No, and tell Ryuzi what to do differently (esc)"
        } else {
            "No"
        };
        choices.push(no.to_owned());
        choices
    }

    fn file_shortcut(&self) -> bool {
        if self.call.name == "NotebookEdit" {
            return self.question.offer == Offer::AcceptEdits;
        }
        matches!(self.call.name.as_str(), "Write" | "Edit")
            && matches!(
                self.question.offer,
                Offer::AcceptEdits
                    | Offer::AcceptEditsFromPlan
                    | Offer::AcceptEditsIn(_)
                    | Offer::SessionFolder(_)
            )
    }

    /// The Bash rule is edited at its end (edit-saved-bash-rule-120x40.json).
    fn is_rule(&self, index: usize) -> bool {
        index == 1 && self.call.name == "Bash" && matches!(self.question.offer, Offer::Rule(_))
    }

    /// Whether Tab turns choice `index` into an input for the user's words: Yes and No do
    /// (fixtures/authorization/bash-prompt-amend-120x40.json), on the WebSearch prompt too
    /// (web-tools-120x40.json: its hint offers Tab on choices 1 and 3). The WebFetch prompt has
    /// plain choices and no hint row (the same fixture; the comparator's Fetch dialog passes
    /// its choices no feedback input, chunk-7efwbsvy.js). EnterPlanMode's question has plain
    /// choices too.
    fn amendable(&self, index: usize) -> bool {
        if let Some(review) = &self.workflow {
            use workflow_review::Choice;
            return matches!(review.choice(index), Some(Choice::Yes | Choice::No));
        }
        !matches!(self.call.name.as_str(), "WebFetch" | "EnterPlanMode")
            && (index == 0 || index + 1 == self.choices().len())
    }

    /// Whether choice `index` is the plain Yes: the first one, but for a Workflow review whose
    /// emptied script cannot be approved.
    fn is_yes(&self, index: usize) -> bool {
        match &self.workflow {
            Some(review) => review.choice(index) == Some(workflow_review::Choice::Yes),
            None => index == 0,
        }
    }

    /// Where the input of choice `index` is kept: Yes and No each have their own.
    fn slot(&self, index: usize) -> Option<usize> {
        self.amendable(index)
            .then(|| usize::from(!self.is_yes(index)))
    }

    /// The input of choice `index`, if Tab opened one there.
    fn input(&self, index: usize) -> Option<&Amend> {
        self.amend[self.slot(index)?].as_ref()
    }

    /// Moves the focus to choice `to`. The input left behind stays open with its words, and
    /// closes if it holds none (the comparator measured on the Bash prompt, 2026-12-14, ticket
    /// 34; its bundle, chunk-kjvk014p.js, handleFocus, tests the trimmed words).
    fn focus_on(&mut self, to: usize) {
        if let Some(slot) = self.slot(self.focus).filter(|_| to != self.focus) {
            if self.amend[slot]
                .as_ref()
                .is_some_and(|input| input.words.trim().is_empty())
            {
                self.amend[slot] = None;
            }
        }
        self.focus = to;
    }

    /// The label of choice `index` while it is an input: its word, a comma, and the words typed
    /// or the placeholder; and how many cells come before the words. The placeholders of the
    /// generic tool prompt, which asks about a WebSearch, have no 'and' (the comparator's bundle,
    /// chunk-kjvk014p.js: 'tell Claude what to do next', 'tell Claude what to do differently';
    /// not measured on a screen).
    fn amend_label(&self, index: usize, words: &str) -> (String, usize) {
        let (word, placeholder) = match self.is_yes(index) {
            // A Workflow review's Yes says what it runs (workflow-shell-120x40.json,
            // r-inline-amend-yes).
            true if self.workflow.is_some() => ("Yes, run it", "tell Ryuzi what to do next"),
            true => ("Yes", "tell Ryuzi what to do next"),
            false => ("No", "tell Ryuzi what to do differently"),
        };
        let and = match self.call.name.as_str() {
            "WebSearch" | "Workflow" => "",
            _ => "and ",
        };
        let shown = match words.is_empty() {
            true => format!("{and}{placeholder}"),
            false => words.to_owned(),
        };
        (format!("{word}, {shown}"), word.len() + 2)
    }

    /// The key hint: Tab to amend is offered while Yes or No has focus and is not an input yet,
    /// whether or not the other one is.
    fn hint(&self) -> &'static str {
        match self.input(self.focus).is_none() && self.amendable(self.focus) {
            true => " Esc to cancel · Tab to amend",
            false => " Esc to cancel",
        }
    }
}

#[test]
fn account_selection_asks_before_sharing_history() {
    use crate::adapters::output::credentials::Memory;
    let mut chat = Chat::new(Vec::new(), Box::new(Memory::default()));
    chat.restore(vec![Message::User("previous".into())]);
    let mut conversation = Conversation::new(chat, None, Box::new(|_| Ok(())));
    let key = Credential::api_key("synthetic");
    assert!(conversation
        .choose_saved("/connect", "openai", "personal", key, None)
        .is_none());
    assert!(matches!(
        conversation.panel,
        Some(Panel::Account { confirm: false, .. })
    ));
    let mut transcript = Vec::new();
    conversation.key(
        Key::Enter,
        Instant::now(),
        (120, 40),
        &mut transcript,
        &mut Default::default(),
        &mut Default::default(),
    );
    assert!(!conversation.modal());
    assert!(
        matches!(&transcript[0], Entry::Submitted { result, .. } if result == &["Account unchanged."])
    );
}

#[test]
fn resume_waits_for_cancelled_operation() {
    use crate::adapters::output::credentials::Memory;
    let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
    let mut conversation = Conversation::new(chat, None, Box::new(|_| Ok(())));
    let (release, held) = mpsc::channel();
    conversation.start_operation("/compact".into(), String::new(), move |_| {
        let _ = held.recv();
        Ok(OperationResult::Compacted("Late result".into()))
    });
    let mut transcript = Vec::new();
    conversation.withdraw(&mut transcript);
    assert!(!conversation.busy());
    assert!(!conversation.can_resume());
    release.send(()).unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    while !conversation.can_resume() {
        assert!(Instant::now() < until);
        thread::yield_now();
    }
    conversation.poll_operation(&mut transcript);
    assert_eq!(transcript.len(), 1);
}

/// A compaction between a Turn's rounds is automatic: its failure shows nothing in the shell
/// (chunk-apeq4vjx.js, Dyo is skipped for an automatic compaction).
#[test]
fn a_failed_compaction_between_rounds_shows_no_notice() {
    assert!(Event::shown(driver::Event::CompactionFinished(Err(
        "API Error: 400 SUMMARY-FAIL-MARKER".into()
    )))
    .is_none());
}

#[test]
fn a_disconnected_count_worker_leaves_a_local_notice_and_no_turn() {
    use crate::adapters::output::credentials::Memory;
    use crate::adapters::output::journal::{Entrypoint, Writer};
    use crate::adapters::output::profile::tests::Scratch;
    let scratch = Scratch::new("stopped-count");
    let path = scratch.0.join("session.jsonl");
    let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
    let mut conversation = Conversation::new(chat, None, Box::new(|_| Ok(())));
    let writer = Writer::create(path.clone(), &scratch.0, Entrypoint::Shell);
    conversation.install_recorder(Recorder::new(Box::new(writer)));
    let (tx, result) = mpsc::channel();
    drop(tx);
    conversation.operation = Some(Operation {
        worker: thread::spawn(|| {}),
        started: Instant::now(),
        line: "/context".into(),
        status: String::new(),
        interrupt: Interrupt::default(),
        result,
        automatic: None,
    });
    conversation.poll_operation(&mut Vec::new());
    drop(conversation);
    let (_, saved) = Writer::open(path, &scratch.0, Entrypoint::Shell).unwrap();
    assert_eq!(
        saved,
        [Record::Command {
            line: "/context".into(),
            result: vec!["Operation stopped.".into()]
        }]
    );
}

#[test]
fn antigravity_listing_updates_bare_model_resolution() {
    use crate::adapters::output::{antigravity::Antigravity, credentials::Memory};
    let store = Memory::default().with("antigravity", Credential::api_key("synthetic"));
    let mut chat = Chat::new(vec![Arc::new(Antigravity::new())], Box::new(store));
    chat.login("antigravity").unwrap();
    assert!(chat.resolve("listed").is_err());
    let mut conversation = Conversation::new(chat, None, Box::new(|_| Ok(())));
    conversation.script_catalogs(|_, _| Some(vec!["antigravity::listed".into()]));
    conversation.open_model_picker();
    let until = Instant::now() + Duration::from_secs(5);
    while !conversation.poll_catalogs() {
        assert!(Instant::now() < until);
        thread::yield_now();
    }
    assert_eq!(
        conversation.chat.resolve("listed").unwrap().provider,
        "antigravity"
    );
    assert!(conversation.chat.resolve("unlisted").is_err());
}

/// Keep the draft for withdrawal and the journal's original spelling separate from the
/// request. The same expansion survives a transfer confirmation.
struct Submission {
    draft: Draft,
    request: Message,
    recorded: Message,
}

/// The prompt `message` with `notice` as a text of its own before it.
fn behind(notice: String, message: Message) -> Message {
    match message {
        Message::User(text) => Message::ExpandedPrompt {
            line: text.clone(),
            metadata: notice,
            body: text,
        },
        Message::ExpandedPrompt {
            line,
            metadata,
            body,
        } => Message::ExpandedPrompt {
            line,
            metadata: format!("{notice}\n{metadata}"),
            body,
        },
        Message::UserBlocks(mut blocks) => {
            blocks.insert(0, Content::Text(notice));
            Message::UserBlocks(blocks)
        }
        other => other,
    }
}

/// What stands in the composer's place.
enum Panel {
    Background(super::background_panel::Panel),
    BackgroundExit(super::background_exit::Dialog),
    WorktreeExit(super::worktree_exit::Dialog),
    /// The offer of a trial of the fullscreen renderer.
    Offer(super::fullscreen_offer::Offer),
    Status {
        panel: Box<status::Panel>,
        plans: Vec<PlanUsage>,
        picker: Option<CreditPicker>,
        first_frame: Option<u64>,
        notify_on_close: bool,
    },
    Rewind(Picker),
    Memory(super::memory::Browser),
    Help(super::help::Panel),
    Powerup(super::powerup::Panel),
    Plugins(plugin_panel::Panel),
    Skills(super::skill_panel::Panel),
    ModelPicker(super::model_picker::Picker),
    Effort(effort_panel::Panel),
    ScrollSpeed(super::wheel::Dialog),
    Theme(super::theme::Picker),
    Hooks(hooks_panel::Panel),
    Workflows(workflow_browser::Browser),
    Mcp(mcp_panel::Panel),
    /// `/background` while the service takes the Session.
    Backgrounding(hand_over::Backgrounding),
    Transfer {
        drawn: PromptFrame,
        submission: Box<Submission>,
        invocation: Option<Invocation>,
        destination: String,
        confirm: bool,
        waiting: Option<(usize, bool)>,
    },
    Accounts(Box<account_panel::Panel>),
    Account {
        drawn: PromptFrame,
        choice: Option<account_panel::Choice>,
        just_saved: bool,
        go_models: Option<Vec<GoModel>>,
        line: String,
        provider: String,
        label: String,
        key: Credential,
        confirm: bool,
    },
    /// The permission prompt of a call that needs approval.
    Permission(Box<Prompt>),
    Collect(Box<Dialog>),
    Plan(PlanDialog),
    Switch(Switch),
    /// The one Provider panel: the Provider list and its sign-in screens.
    Connect(connect::Panel),
    /// Masked key entry for the typed `/login PROVIDER LABEL` form.
    Key {
        label: String,
        line: String,
        provider: String,
        name: String,
        secret: String,
    },
    /// The /permissions panel, opened by the command `line`.
    Permissions {
        panel: Box<Permissions>,
        line: String,
    },
    /// The /add-dir dialogs, opened by the command `line`.
    AddDir {
        dialog: AddDir,
        line: String,
    },
    /// The review of a held message from another Session.
    PeerReview(Box<super::peer_review::Review>),
}

enum SwitchReason {
    Cache,
    Transfer { name: String, messages: usize },
}

struct Switch {
    drawn: PromptFrame,
    reason: SwitchReason,
    target: ModelRef,
    line: String,
    selector: String,
    focus: usize,
}

impl Conversation {
    pub fn operation_pending(&self) -> bool {
        self.operation.is_some()
    }

    pub fn command_at(&mut self, position: usize) {
        if let Some(running) = &mut self.running {
            running.before_command.get_or_insert(position);
        }
    }

    pub fn recalled_prompts(&mut self) {
        if let Some(running) = &mut self.running {
            if let Some(limit) = &mut running.before_command {
                *limit = 0;
            }
        }
    }

    pub fn usage_open(&self) -> bool {
        matches!(&self.panel, Some(Panel::Status { panel, .. }) if panel.tab == Tab::Usage)
    }

    fn context_notice(&self, line: String, notice: String, transcript: &mut Vec<Entry>) {
        let result = vec![notice];
        self.command(&line, &result);
        transcript.push(Entry::Submitted { line, result });
    }

    pub fn context(&mut self, line: String, all: bool, skills: usize, transcript: &mut Vec<Entry>) {
        let inspection = match self.chat.inspection() {
            Ok(inspection) => inspection,
            Err(denied) => {
                self.context_notice(line, selection::denied(&denied), transcript);
                return;
            }
        };
        let files = self
            .memory
            .files
            .iter()
            .map(|file| file.text.clone())
            .collect::<Vec<_>>();
        self.start_operation(line, "Counting tokens…".into(), move |stop| {
            inspection
                .count(files, &stop)
                .map(|counts| OperationResult::Context {
                    counts,
                    all,
                    skills,
                })
                .map_err(|error| failure::reason(&error).into_owned())
        });
    }

    pub fn show_rewind(&mut self) {
        let mut all = self
            .journal
            .as_ref()
            .map(|j| j.lock().unwrap_or_else(|e| e.into_inner()).changes())
            .unwrap_or_default();
        let changes = self
            .points
            .iter()
            .map(|point| {
                all.get_mut(point.index)
                    .map(std::mem::take)
                    .unwrap_or_default()
            })
            .collect();
        self.panel = Some(Panel::Rewind(Picker::new(self.previous.clone(), changes)));
    }

    /// Says which renderer draws the Session.
    pub(super) fn set_classic(&mut self, classic: bool) {
        self.classic = classic;
    }

    /// Whether the classic screen is to be printed again, once.
    pub(super) fn take_reprint(&mut self) -> bool {
        std::mem::take(&mut self.reprint)
    }

    /// Local command checkpoints remain outside Conversation History (ADR 0013,
    /// ADR 0027, rewind-edges-120x40.json).
    pub fn command_point(&mut self, line: String, transcript: usize) {
        self.points.push(Point {
            line,
            sent: Instant::now(),
            history: Some(0),
            transcript,
            index: self.prompts,
        });
        self.prompts += 1;
    }

    pub fn show_memory(&mut self) {
        self.panel = Some(Panel::Memory(Default::default()));
    }

    /// Only Enter on a complete command initiates the summary. The helper sees
    /// the active route and tools, but its response cannot execute a tool.
    pub fn compact(&mut self, line: String, args: &str, transcript: &mut Vec<Entry>) {
        let outgoing = match self.chat.compaction(args) {
            Ok(Some(request)) => request,
            Ok(None) => {
                self.context_notice(line, "Error: No messages to compact".into(), transcript);
                return;
            }
            Err(denied) => {
                let reason = if denied == Denied::AwaitingPrompt {
                    "Submit a prompt before compacting this Session.".into()
                } else {
                    selection::denied(&denied)
                };
                self.context_notice(line, reason, transcript);
                return;
            }
        };
        let path = self.journal.as_ref().and_then(|journal| {
            journal
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .transcript_path()
        });
        self.start_operation(line, "Compacting conversation…".into(), move |stop| {
            let reply = outgoing
                .run(&mut |_| {}, &stop)
                .map_err(|error| format!("Error during compaction: {}", failure::reason(&error)))?;
            crate::domain::context::summary_message(
                &reply.text,
                path.as_deref(),
                &outgoing.request.messages,
            )
            .map(OperationResult::Compacted)
            .ok_or_else(|| "No usable summary returned. The conversation is unchanged.".into())
        });
    }

    fn start_operation(
        &mut self,
        line: String,
        status: String,
        work: impl FnOnce(Interrupt) -> Result<OperationResult, String> + Send + 'static,
    ) {
        let (tx, result) = mpsc::channel();
        let interrupt = Interrupt::default();
        let cancel = interrupt.clone();
        let worker = thread::spawn(move || {
            let _ = tx.send(work(cancel));
        });
        self.operation = Some(Operation {
            worker,
            started: Instant::now(),
            line,
            status,
            interrupt,
            result,
            automatic: None,
        });
    }

    fn operation_failure(&self, line: &str, reason: &str) -> String {
        let message = reason.to_owned();
        if matches!(
            line.split_whitespace().next(),
            Some("/compact" | "/context")
        ) {
            self.command(line, std::slice::from_ref(&message));
        }
        message
    }

    #[cfg(test)]
    pub(super) fn queue_completed_operation(&mut self) {
        let operation = self.operation.as_mut().unwrap();
        let reply = operation
            .result
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        let (tx, rx) = mpsc::channel();
        assert!(tx.send(reply).is_ok());
        operation.result = rx;
    }

    fn poll_operation(&mut self, transcript: &mut Vec<Entry>) {
        let Some(op) = self.operation.as_ref() else {
            return;
        };
        let response = match op.result.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Operation stopped.".into()),
            Ok(response) => response,
        };
        if op.automatic.is_some() {
            let op = self.operation.take().unwrap();
            let mut pending = op.automatic.unwrap();
            if let Ok(OperationResult::Automatic(summary)) = response {
                let mut recorder = self
                    .journal
                    .as_ref()
                    .map(|journal| journal.lock().unwrap_or_else(|p| p.into_inner()));
                if let Some(recorder) = &mut recorder {
                    recorder.protect(self.chat.credential_mask());
                }
                let reply = journal::shown_reply(self.chat.history()).cloned();
                let saved = summary.apply(
                    &mut self.chat,
                    recorder.as_deref_mut(),
                    op.started.elapsed(),
                );
                drop(recorder);
                match saved {
                    Ok((summary, _)) => {
                        self.compact_reads();
                        if self.classic {
                            let waits = match &pending {
                                Waiting::Job(scheduled) => scheduled.row,
                                Waiting::Prompt(_) => transcript.len(),
                            };
                            let compacted =
                                compacted_entry(self.journal.as_ref(), self.places.as_ref(), None);
                            let start = super::rewind::replace_compacted(
                                transcript,
                                &mut self.points,
                                compacted,
                                summary,
                                reply.as_ref(),
                                waits,
                            );
                            if let Waiting::Job(scheduled) = &mut pending {
                                let row = scheduled.row - start + super::rewind::COMPACTED_HEAD;
                                self.move_tick(scheduled.row, row);
                                scheduled.row = row;
                            }
                            self.reprint = true;
                        } else {
                            transcript.push(Entry::Summary(summary));
                        }
                        for point in &mut self.points {
                            point.history = None;
                        }
                        self.omitted.clear();
                    }
                    Err(why) => {
                        transcript.push(Entry::Notice(format!("Could not save the summary: {why}")))
                    }
                }
            }
            match pending {
                Waiting::Prompt(pending) => self.submit_prepared(
                    pending.submission,
                    pending.invocation,
                    pending.mentioned,
                    pending.now,
                    transcript,
                ),
                Waiting::Job(scheduled) => {
                    self.send_scheduled(scheduled, op.started, transcript);
                }
            }
            return;
        }
        let result = match response {
            Ok(OperationResult::Summarized(boundary)) => {
                self.operation = None;
                if let Err(reason) = self.finish_summary(boundary, transcript) {
                    if let Some(Panel::Rewind(picker)) = &mut self.panel {
                        picker.summary_failure(reason);
                    }
                }
                return;
            }
            Err(error) => {
                if let Some(Panel::Rewind(picker)) = &mut self.panel {
                    if picker.pending {
                        self.operation = None;
                        picker.summary_failure(error);
                        return;
                    }
                }
                if let Some(Panel::Connect(panel)) = &mut self.panel {
                    panel.browser_failed(error);
                    self.operation = None;
                    return;
                }
                self.operation_failure(&op.line, &error)
            }
            Ok(OperationResult::Context {
                counts,
                all,
                skills,
            }) => {
                let result = self.memory.usage(counts, all, self.chat.active(), skills);
                self.record(|recorder| recorder.command(&op.line, &result));
                result.join("\n")
            }
            Ok(OperationResult::Automatic(_)) => {
                unreachable!("an automatic summary has a pending prompt")
            }
            Ok(OperationResult::Compacted(summary)) => {
                let mut journal = self
                    .journal
                    .as_ref()
                    .map(|j| j.lock().unwrap_or_else(|p| p.into_inner()));
                if let Some(recorder) = &mut journal {
                    recorder.protect(self.credential_mask());
                    if let Err(why) = recorder.message_with(
                        &Message::Summary(summary.clone()),
                        MessageDetail::Compaction(self.chat.compaction_metadata(
                            &summary,
                            false,
                            op.started.elapsed(),
                            0,
                        )),
                    ) {
                        let line = self.operation.take().unwrap().line;
                        transcript.push(Entry::Submitted {
                            line,
                            result: vec![format!("Could not save the summary: {why}")],
                        });
                        return;
                    }
                }
                let mut result = vec!["Compacted (ctrl+o to see full summary)".to_owned()];
                let reply = journal::shown_reply(self.chat.history()).cloned();
                let names = self.chat.compact(summary.clone());
                if !names.is_empty() {
                    result.push(format!("Skills restored ({})", names.join(", ")));
                }
                if let Some(recorder) = &mut journal {
                    if let Err(why) = recorder.command(&op.line, &result) {
                        transcript
                            .push(Entry::Notice(format!("Could not save the command: {why}")));
                    }
                }
                drop(journal);
                self.compact_reads();
                // The classic renderer's screen starts here; the fullscreen one keeps the Turns
                // and reads the summary after them.
                if self.classic {
                    let compacted = compacted_entry(
                        self.journal.as_ref(),
                        self.places.as_ref(),
                        self.journal.is_some().then_some(self.prompts),
                    );
                    let end = transcript.len();
                    super::rewind::replace_compacted(
                        transcript,
                        &mut self.points,
                        compacted,
                        summary.clone(),
                        reply.as_ref(),
                        end,
                    );
                    self.reprint = true;
                }
                if self.journal.is_some() {
                    self.command_point(op.line.clone(), transcript.len());
                }
                for point in &mut self.points {
                    point.history = None;
                }
                self.omitted.clear();
                if !self.classic {
                    transcript.push(Entry::Summary(summary));
                }
                result.join("\n")
            }
            Ok(OperationResult::Login(provider, label, key, go_models)) => {
                let line = self.operation.take().unwrap().line;
                if matches!(self.panel, Some(Panel::Connect(_))) {
                    self.panel = None;
                }
                self.complete_sign_in(&provider, &label, key, go_models, line, transcript);
                return;
            }
        };
        let line = self.operation.take().unwrap().line;
        transcript.push(Entry::Submitted {
            line,
            result: result.lines().map(str::to_owned).collect(),
        });
    }

    pub(super) fn open_accounts(&mut self, provider: &str) {
        let line = match &self.panel {
            Some(Panel::Connect(panel)) => panel.line.clone(),
            _ => "/login".into(),
        };
        let mut panel =
            account_panel::Panel::new(&self.chat, provider, &self.sign_in_store(), line);
        if matches!(&self.panel, Some(Panel::Connect(p)) if p.adding) {
            panel.focus_add();
        }
        self.panel = Some(Panel::Accounts(Box::new(panel)));
    }

    fn account_key(&mut self, key: Key, transcript: &mut Vec<Entry>) {
        use account_panel::Action;
        let mut store = self.sign_in_store();
        let Some(Panel::Accounts(panel)) = &mut self.panel else {
            return;
        };
        let action = panel.key(key, &mut self.chat, &mut store);
        let provider = panel.provider.clone();
        match action {
            Action::Stay => {}
            Action::Back | Action::Add => {
                let line = panel.line.clone();
                let mut connect = connect::Panel::open(self.connect_providers(), line);
                connect.return_from_accounts(&provider, matches!(action, Action::Add));
                self.panel = Some(Panel::Connect(connect));
            }
            Action::Removed { id, route_removed } => {
                if provider == "openai" {
                    self.effort.forget_codex(&id);
                }
                if route_removed {
                    self.switch_catalog(&provider, None);
                    self.settle();
                }
            }
            Action::Use(label, credential, choice) => {
                let line = panel.line.clone();
                self.panel = None;
                if let Some(result) =
                    self.choose_saved(&line, &provider, &label, credential, Some(choice))
                {
                    transcript.push(Entry::Submitted {
                        line,
                        result: vec![result],
                    });
                }
            }
        }
    }

    fn activate_account(
        &mut self,
        p: &str,
        label: &str,
        key: Credential,
        choice: Option<account_panel::Choice>,
    ) -> String {
        let scope = choice.map(|choice| choice.scope);
        let environment = scope == Some(account_panel::Scope::Environment);
        if choice.is_some()
            && !environment
            && !self.sign_in_store().named(p, label).is_ok_and(|current| {
                current.account_id == key.account_id && current.revision == key.revision
            })
        {
            return "Saved accounts changed. Choose an account again.".into();
        }
        let id = key.account_id.clone();
        let account = codex_account(&key).map(str::to_owned);
        let login = if environment {
            self.chat.select_environment(p)
        } else {
            self.chat.select_account(p, label, key)
        };
        match login {
            Ok(_) => {
                self.switch_catalog(p, account.as_deref());
                if choice.is_none() || self.chat.active().is_some_and(|model| model.provider == p) {
                    self.effort.clear();
                }
                self.settle();
                if environment {
                    return format!("Using the {p} environment key for this Session.");
                }
                if scope == Some(account_panel::Scope::Default) {
                    let mut store = self.sign_in_store();
                    if store.named(p, label).is_ok_and(|key| key.account_id == id)
                        && store.change(p, Change::Use(label)).is_ok()
                    {
                        return format!("Using {p} account {label}. Saved as the default.");
                    }
                    return format!(
                        "Using {p} account {label} for this Session. Could not save the default."
                    );
                }
                format!("Using {p} account {label} for this Session.")
            }
            Err(_) if environment => format!("Could not use the {p} environment key."),
            Err(_) if choice.is_some() => format!("Could not use {p} account {label}."),
            Err(e) => login_failed(e),
        }
    }

    #[cfg(all(test, windows))]
    pub(super) fn selected_account(&self, provider: &str) -> Option<&str> {
        self.chat.selected_account(provider)
    }

    #[cfg(test)]
    pub(super) fn use_saved_account(&mut self, key: Credential) {
        let result = self.choose_saved("/connect", "anthropic", "work", key, None);
        assert_eq!(
            result.as_deref(),
            Some("Using anthropic account work for this Session.")
        );
    }

    #[cfg(test)]
    pub(super) fn ask_about_saved_account(&mut self) {
        assert!(self
            .choose_saved(
                "/connect",
                "openai",
                "work",
                Credential::api_key("synthetic"),
                None,
            )
            .is_none());
    }

    fn choose_saved(
        &mut self,
        line: &str,
        provider: &str,
        label: &str,
        key: Credential,
        choice: Option<account_panel::Choice>,
    ) -> Option<String> {
        let same = choice.is_some_and(|c| c.scope != account_panel::Scope::Environment)
            && !self.chat.is_combo()
            && self.chat.active().is_some_and(|m| m.provider == provider)
            && self
                .chat
                .credential(provider)
                .is_ok_and(|current| current.is_some_and(|(old, _)| old == key));
        if self.chat.history().is_empty() || same {
            return Some(self.activate_account(provider, label, key, choice));
        }
        self.panel = Some(Panel::Account {
            drawn: PromptFrame::Pending,
            choice,
            just_saved: false,
            go_models: None,
            line: line.into(),
            provider: provider.into(),
            label: label.into(),
            key,
            confirm: false,
        });
        None
    }

    #[cfg(test)]
    pub fn new(chat: Chat, pin: Option<Pin>, save: Save) -> Conversation {
        Self::with_turns(chat, pin, save, Turns::new(TURNS))
    }

    pub(super) fn with_turns(
        chat: Chat,
        pin: Option<Pin>,
        save: Save,
        turns: Turns,
    ) -> Conversation {
        let go_lost = Self::launch_go_account(&chat);
        Conversation {
            hosted: false,
            job: None,
            job_reports: Default::default(),
            relaunch: Vec::new(),
            chat,
            memory: Default::default(),
            effort: Effort::default(),
            picker: Default::default(),
            operation: None,
            #[cfg(test)]
            sign_in_file: None,
            #[cfg(test)]
            sign_in_browser: None,
            redemption: None,
            warned_billing: Vec::new(),
            go_lost,
            usage: SessionUsage::new(),
            queue_paused: false,
            running: None,
            interrupted: Vec::new(),
            turns,
            panel: None,
            prompt_appeared: None,
            dialog_shown: None,
            powerup_start: Instant::now(),
            points: Vec::new(),
            omitted: Vec::new(),
            prompts: 0,
            tick: None,
            restored_prompt: None,
            user_shell: None,
            restored_shell: None,
            blocked_draft: None,
            summary_notice: None,
            classic: false,
            reprint: false,
            offer_answer: None,
            peers: None,
            previous: None,
            resume: None,
            approved_command: None,
            debug_log: None,
            origin: None,
            announcement: None,
            hidden_notice: None,
            tmux: None,
            launch_error: None,
            fallback: None,
            pin,
            save,
            detailed: false,
            show_all: false,
            preferences: Preferences::default(),
            reduced_motion: false,
            flat: false,
            placeholder: None,
            actions: None,
            hooks: None,
            mcp: McpTools::new(),
            started_servers: Vec::new(),
            mcp_state: None,
            mcp_startup: None,
            footer: super::footer::Footer::default(),
            agents: background::Agents::default(),
            workflows: Default::default(),
            footer_shells: Vec::new(),
            footer_mcp: Vec::new(),
            stop_rows: Vec::new(),
            shell_focus: false,
            places: None,
            journal: None,
            session_name: None,
            session_color: None,
            session_title: None,
            generate_titles: false,
            titles: TitleRequests::default(),
            unrecorded_title: None,
            title_from_rename: true,
            wheel: Default::default(),
            attach: None,
            judgement: Default::default(),
            policy: None,
            picked_tip: None,
            theme: Theme::default(),
        }
    }

    /// The permission mode the footer shows.
    pub fn mode(&self) -> Mode {
        tools::judged(&self.judgement).shell_mode()
    }

    /// The worktree the Session is in, if it is in one.
    pub(super) fn worktree(&self) -> Option<crate::domain::worktree::Session> {
        tools::judged(&self.judgement).worktree.clone()
    }

    /// The folder the Session works in, which EnterWorktree and ExitWorktree move.
    pub(super) fn moved_folder(&self) -> Option<std::path::PathBuf> {
        let judged = tools::judged(&self.judgement);
        judged.places.root().map(std::path::Path::to_path_buf)
    }

    pub(super) fn refresh_skills(&self, catalog: super::Catalog) -> super::Catalog {
        tools::judged(&self.judgement).set_skills(catalog).clone()
    }

    /// Shift+Tab in the composer: the default mode, acceptEdits and plan mode in turn, with no
    /// auto step and nothing drawn for it (fixtures/authorization/mode-cycle-no-auto-120x40.json,
    /// ADR 0041's owner edit); dontAsk goes to the default mode and is not offered again
    /// (fixtures/settings/permission-default-mode-and-bypass-120x40.json). Even
    /// during a Turn the next call sees the change (turn-keys-120x40.json).
    pub fn cycle_mode(&mut self) {
        let mut judged = tools::judged(&self.judgement);
        let mode = match judged.shell_mode() {
            Mode::Default => Mode::AcceptEdits,
            Mode::AcceptEdits => Mode::Plan,
            Mode::Plan if judged.policy.bypass_available => Mode::BypassPermissions,
            Mode::Plan | Mode::DontAsk | Mode::BypassPermissions => Mode::Default,
        };
        judged.cycle_by_key(mode);
        drop(judged);
        // The prompt is written asynchronously. A key just after Enter must
        // follow it in the journal even if the worker has not started yet.
        if self.running.is_some() {
            let _ = self.turns.recorded();
        }
        self.record_mode(mode, ModeOrigin::Key);
    }

    fn record_mode(&self, mode: Mode, origin: ModeOrigin) {
        self.record(|journal| {
            if journal.kept() {
                journal.append(Record::PermissionMode { mode, origin })?;
            }
            Ok(())
        });
    }

    pub fn with_effort(mut self, effort: Effort) -> Self {
        self.effort = effort;
        self
    }

    pub(super) fn with_fallback(mut self, fallback: Option<ModelRef>) -> Self {
        self.fallback = fallback;
        self
    }

    /// Attaches what a submitted prompt's mentions name, as `attach` reads it.
    pub fn with_attach(mut self, attach: Attach) -> Conversation {
        self.attach = Some(attach);
        self
    }

    pub(super) fn recipient(&self, persist: bool) -> Option<String> {
        let active = self.chat.active()?;
        super::sessions::recipient(
            &self.chat,
            &active.provider,
            |name| std::env::var(name).ok(),
            persist,
        )
    }

    pub(super) fn set_session_id(&mut self, id: &str) {
        self.debug_log = None;
        id.clone_into(&mut self.job_reports.open);
        self.chat.set_session_id(id);
        if let Some(hooks) = &mut self.hooks {
            hooks.set_session(id);
        }
    }

    pub(super) fn credential_mask(&self) -> &crate::application::chat::CredentialMask {
        self.chat.credential_mask()
    }

    pub(super) fn preview_model(&self, saved: &Reopened) -> Option<String> {
        super::resume::preview_model(&self.chat, None, saved)
    }

    /// A launch can select a different account, endpoint or Provider than the journal.
    pub(super) fn transfer_target(&self, reopened: &Reopened) -> Option<&str> {
        if reopened.history.is_empty() {
            return None;
        }
        // Ask about the Combo as it will start, before discarding the current
        // responder. The concrete account still needs consent on dispatch.
        if let Some(provider) = self.chat.initial_combo_provider() {
            return Some(provider);
        }
        let active = self.chat.active()?;
        let changed_provider = reopened
            .route
            .as_deref()
            .and_then(|route| route.split_once("::"))
            .is_some_and(|(provider, _)| provider != active.provider);
        // Mixed or legacy history has no common binding. A matching Provider name
        // alone is insufficient to identify an account and endpoint.
        let changed_account = !crate::adapters::output::journal::matches_recipient(
            reopened,
            self.recipient(false).as_deref(),
            true,
        );
        (changed_provider || changed_account).then_some(active.provider.as_str())
    }

    /// Like print mode a launch only runs startup for a new Session. An interactive
    /// /resume has its own source after the selection is approved.
    pub(super) fn open_launch(&mut self, recorder: Recorder, reopened: &Reopened) -> Vec<Entry> {
        let mut rows = self.open_journal(recorder, reopened);
        if reopened.id.is_none() {
            self.generate_titles = true;
            self.session_start(Hook::SessionStart, &mut rows);
        }
        rows
    }

    /// Records Turns in `recorder`, the Session's journal. A reopened Session's history, which
    /// `reopened` read back, is restored for the next prompt, after the launch selected its Model,
    /// and its transcript is returned, drawn as it was shown live with the places
    /// [`Conversation::with_actions`] gave.
    pub fn open_journal(&mut self, recorder: Recorder, reopened: &Reopened) -> Vec<Entry> {
        self.session_name = reopened
            .records
            .iter()
            .rev()
            .find_map(journal::renamed)
            .map(str::to_owned);
        // A relaunch with --continue draws the colour again (prompt-bar-colour-120x40.json,
        // continue).
        self.session_color = reopened
            .records
            .iter()
            .rev()
            .find_map(journal::colored)
            .filter(|color| *color != "default")
            .map(str::to_owned);
        self.session_title = journal::title(&reopened.records).map(str::to_owned);
        if let Some((actions, _)) = &self.actions {
            let mut actions = actions.lock().unwrap_or_else(|p| p.into_inner());
            // A switch still holds the old writer here. /clear installs directly
            // because it can leave a background command running.
            if self.journal.is_some() {
                actions.leave_session();
            }
            actions.reopen_tools(reopened);
        }
        if !reopened.history.is_empty() {
            if self.transfer_target(reopened).is_some() {
                self.chat.protect_transfer();
            }
            self.chat.restore_journal(reopened);
        }
        self.footer.rehydrate(&reopened.history);
        let mut points = Vec::new();
        let rows = transcript(
            &reopened.records,
            self.places.as_ref(),
            &self.mcp,
            &recorder,
            &mut points,
            None,
        );
        resolve_points(&mut points, reopened, &recorder);
        let prompts = recorder.checkpoints().len();
        self.install_recorder(recorder);
        self.prompts = prompts;
        self.points = points;
        rows
    }

    /// Runs the SessionStart hooks of `hook`'s source through the Session call; their notices
    /// join `rows`. The shell goes on when one blocks.
    pub(super) fn session_start(&self, hook: Hook<'_>, rows: &mut Vec<Entry>) {
        if let Some(hooks) = &self.hooks {
            let transcript = self.journal.as_ref().and_then(transcript_path);
            let started = hooks.session_start(transcript, hook);
            rows.extend(started.notices.into_iter().map(Entry::Notice));
        }
    }

    fn install_recorder(&mut self, recorder: Recorder) {
        // A fork reads its parent's records but writes its own journal.
        let session = recorder
            .transcript_path()
            .map(|path| crate::adapters::output::journal::session_of(&path));
        let journal = Arc::new(Mutex::new(recorder));
        assembly::bind_recorder(
            &journal,
            &self.chat,
            true,
            self.recipient(false).as_deref(),
            &mut self.turns,
            CommandOutput::Journal(session.as_deref()),
        );
        self.journal = Some(journal);
        // A journal counts its prompts from when it is installed.
        self.points.clear();
        self.omitted.clear();
        self.prompts = 0;
    }

    /// Switches to a fresh journal after /clear has been recorded there.
    pub fn clear(&mut self, recorder: Recorder) {
        // A workflow run goes on through /clear, as a background command does, with its row
        // and its agents' questions.
        let workflows = std::mem::take(&mut self.workflows);
        self.reset_session();
        self.workflows = workflows;
        self.workflows.forget_ended();
        self.generate_titles = true;
        self.install_recorder(recorder);
        self.name_conversation();
    }

    /// A picker selection starts with the same grants as a launch of that Session: the Session
    /// call builds them for `grants` by the picker's rules and `saved`, the selected journal's
    /// saved mode, from the settings as they are now.
    pub(super) fn resume_picked(&mut self, grants: &Grants<'_>, saved: Option<SavedMode>) {
        if let Some((actions, _)) = &self.actions {
            actions.resume_picked(grants, saved, &Disk, &Disk);
        }
        self.resumed();
    }

    /// As [`Conversation::resume_picked`], with the grants given as they are.
    #[cfg(test)]
    pub fn resume_session(
        &mut self,
        policy: permission::Policy,
        places: Places,
        service: tools::web_search::Service,
    ) {
        if let Some((actions, _)) = &self.actions {
            let mut actions = actions.lock().unwrap_or_else(|e| e.into_inner());
            let mode = policy.mode;
            actions.restore_permissions(policy, places, service);
            actions.set_shell_mode(mode);
        }
        self.resumed();
    }

    /// What a picker selection resets once its grants are set.
    fn resumed(&mut self) {
        self.reset_session();
        self.chat.reset_combo();
        self.chat.refresh_tool_reminders();
    }

    pub fn reset_session(&mut self) {
        self.warned_billing
            .retain(|warning| *warning != accounts::GO_WARNING);
        self.footer.clear();
        self.session_name = None;
        self.job_reports.leave_conversation();
        self.session_color = None;
        self.session_title = None;
        self.generate_titles = false;
        // The new Session is told nothing of the calls stopped in the one left.
        self.stop_rows.clear();
        self.footer_mcp.clear();
        self.titles = TitleRequests::default();
        self.unrecorded_title = None;
        self.agents.reset_finished();
        self.agents.managed = false;
        self.workflows.clear();
        if let Some((_, records)) = &mut self.mcp_startup {
            records.clear();
        }
        self.usage = SessionUsage::new();
        self.previous = None;
        if let Some(desk) = &mut self.peers {
            desk.forget_notices();
        }
        self.chat.restore(Vec::new());
        if let Some((actions, _)) = &self.actions {
            let mut actions = actions.lock().unwrap_or_else(|e| e.into_inner());
            actions.clear_session();
            // The folders granted or added since the last environment message stay working
            // directories, and the history that announced them is gone: the new Session's
            // message names them.
            let places = actions.places();
            if let Some(root) = places.root() {
                self.chat
                    .set_environment(&crate::adapters::output::instructions::environment(
                        root,
                        &actions.advertised(),
                    ));
            }
            self.places = Some(places);
        }
        self.placeholder = None;
    }

    /// Whether the Session's name is its terminal title (`terminalTitleFromRename`): such a
    /// Session asks for no title, and takes none that arrives after the naming
    /// (chunk-7efwbsvy.js `_runImpl`).
    fn named(&self) -> bool {
        self.title_from_rename && self.session_name.is_some()
    }

    /// Records the title that arrived, once no Turn writes the journal.
    fn record_title(&mut self) {
        if let Some(title) = self.unrecorded_title.take() {
            self.record(|journal| journal.append(Record::AiTitle(title)));
        }
    }

    pub(super) fn rename(&mut self, line: &str, name: String) -> Vec<String> {
        if name.is_empty() {
            let reason = if self.chat.history().is_empty() {
                "Couldn't generate a name: no conversation yet. Usage: /rename <name>"
            } else {
                "Usage: /rename <name>"
            };
            return vec![reason.into()];
        }
        let result = vec![format!("Session renamed to: {name}")];
        if let Err(error) = self.try_record(|journal| {
            journal.append(Record::Title(name.clone()))?;
            journal.command(line, &result)
        }) {
            return vec![format!("Couldn't rename session: {error}")];
        }
        self.session_name = Some(name.clone());
        if self.title_from_rename {
            self.session_title = Some(name);
        }
        result
    }

    /// Sets the composer's rules to `color`, a name of /color's list or `default` for the theme's
    /// own, and records it with the command `line` (prompt-bar-colour-120x40.json).
    pub(super) fn color(&mut self, line: String, color: &str, transcript: &mut Vec<Entry>) {
        let result = vec![match color {
            "default" => "Session color reset to default".to_owned(),
            _ => format!("Session color set to: {color}"),
        }];
        self.command(&line, &result);
        self.session_color = (color != "default").then(|| color.to_owned());
        transcript.push(Entry::Submitted { line, result });
    }

    pub fn command(&self, line: &str, result: &[String]) {
        self.record(|journal| journal.command(line, result));
    }

    /// Whether the Session's journal keeps a record of it, which a later launch can resume.
    pub fn session_kept(&self) -> bool {
        self.journal
            .as_ref()
            .is_some_and(|journal| journal.try_lock().is_ok_and(|journal| journal.kept()))
    }

    /// Writes to the journal what `record` writes once the Turn's thread has ended; a failure
    /// leaves the journal as the thread left it, which a reopened Session reads as such.
    fn record(&self, record: impl FnOnce(&mut Recorder) -> Result<(), String>) {
        let _ = self.try_record(record);
    }

    fn try_record(
        &self,
        record: impl FnOnce(&mut Recorder) -> Result<(), String>,
    ) -> Result<(), String> {
        if let Some(journal) = &self.journal {
            let mut journal = journal
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            journal.protect(self.credential_mask());
            if !journal.kept() {
                journal.bind_recipient(self.recipient(true).as_deref());
            }
            record(&mut journal)?;
        }
        Ok(())
    }

    /// Runs Turns with `actions`, whose tools each prompt's request offers, and saves a
    /// prompt's lasting rule with `save_rule`.
    pub fn with_actions(mut self, actions: SharedActions, save_rule: SaveRule) -> Conversation {
        if let Ok(mut shared) = actions.lock() {
            self.chat.offer(&shared);
            shared.set_task_tools(self.chat.model_id(), |key| std::env::var(key).ok());
            shared.set_plan_profile(crate::adapters::output::profile::data_dir());
            self.places = Some(shared.places());
            let launch = shared.mode();
            shared.set_shell_mode(launch);
            // Whether a one-shot job was missed is decided as the shell opens, not once its first
            // Turn ended.
            shared.look_for_jobs(process::now_ms() as i64);
            self.judgement = shared.judgement();
            self.workflows
                .follow(shared.launched_workflows(), shared.orchestration());
            #[cfg(test)]
            self.turns.orchestrate(shared.orchestration());
        }
        #[cfg(test)]
        self.turns.set_test_actions(actions.clone());
        self.actions = Some((actions, save_rule));
        self
    }

    /// The tool hooks of the Turn about to start, with the Session's transcript and the effort
    /// level in force for its Model.
    fn turn_hooks(&self) -> Option<driver::TurnHooks> {
        let hooks = self.hooks.as_ref()?;
        let transcript = self.journal.as_ref().and_then(transcript_path);
        let effort = self
            .chat
            .active()
            .and_then(|model| self.effort.level(&model.provider, &model.id).ok().flatten());
        Some(hooks.turn(transcript, effort))
    }

    /// Draws the spinner and running groups without motion (`prefersReducedMotion`).
    pub fn with_reduced_motion(mut self, reduced: bool) -> Conversation {
        self.reduced_motion = reduced;
        self
    }

    /// The screen-reader mode draws the conversation: its calls group as that mode groups them.
    pub fn read_flat(&mut self) {
        self.flat = true;
    }

    /// Shows and changes the Actions' policy and working directories in the /permissions panel
    /// and /add-dir, saving the changes in `files`, which also tell what a typed folder is. It
    /// takes the Actions [`Conversation::with_actions`] gave.
    pub fn with_files(mut self, files: Box<dyn Files>) -> Conversation {
        if self.actions.is_some() {
            self.policy = Some(Editor::new(self.judgement.clone(), files));
        }
        self
    }

    /// Whether a held message from another Session is reviewed.
    pub(super) fn reviewing(&self) -> bool {
        matches!(self.panel, Some(Panel::PeerReview(_)))
    }

    /// The places the Actions judge calls against now.
    #[cfg(test)]
    pub fn places(&self) -> Option<Places> {
        let working = self.policy.as_ref()?.working();
        Some(Places {
            working,
            home: self.places.as_ref()?.home.clone(),
        })
    }

    /// Shows one of `announcements` under the header, drawn at random
    /// (fixtures/terminal/company-announcements-120x40.json).
    pub fn with_announcement(mut self, announcements: &[String]) -> Conversation {
        if !announcements.is_empty() {
            let drawn = RandomState::new().hash_one(Instant::now()) as usize;
            self.announcement = Some(announcements[drawn % announcements.len()].clone());
        }
        self
    }

    /// Offers the lessons in a notice that only the detailed transcript shows
    /// (fixtures/terminal/powerup-120x40.json, b-banner).
    pub fn with_powerup_banner(mut self, offered: bool) -> Conversation {
        if offered {
            self.hidden_notice = Some(super::powerup::BANNER.to_owned());
        }
        self
    }

    /// Adds the notice of the tmux session that the variables `var` reads name
    /// (fixtures/background/tmux-hints-120x40.json).
    pub fn with_tmux(mut self, var: impl Fn(&str) -> Option<String>) -> Conversation {
        self.tmux = super::tmux::notice(var);
        self
    }

    /// Adds the notice under the header that the Session's Model came from `file`.
    pub fn with_origin(mut self, file: &str) -> Conversation {
        self.origin = self.chat.model_id().map(|id| {
            let text = format!("Using {id} (from {file}) · /model");
            (id.to_owned(), text)
        });
        self
    }

    /// The colours the frame is drawn with: the previewed theme's while the theme picker is
    /// open, else the saved theme's, at the launch's colour level.
    pub fn colours(&self) -> Colours {
        let preview = match &self.panel {
            Some(Panel::Theme(picker)) => picker.previewed(),
            _ => None,
        };
        self.theme.colours(preview)
    }

    /// A background Session's own screen has true colours (Theme::of_background_session).
    pub(super) fn draw_as_background_session(&mut self) {
        self.theme = std::mem::take(&mut self.theme).of_background_session();
    }

    /// Takes the way to the agent view out of the footer.
    pub(super) fn turn_off_agent_view(&mut self) {
        self.agents.view_off = true;
    }

    /// Draws the frame in `theme`.
    pub fn with_theme(mut self, theme: Theme) -> Conversation {
        self.theme = theme;
        self
    }

    /// Whether code is drawn without syntax highlighting.
    pub fn plain_code(&self) -> bool {
        self.theme.syntax().off()
    }

    /// Opens the /scroll-speed dialog, with its scroll test above it while the Session holds
    /// fewer than 20 of the reference's messages (chunk-8zjhzam1.js `showDemoRuler`).
    pub fn show_scroll_speed(&mut self, transcript: &[Entry]) {
        let terminal =
            super::wheel::terminal(|name| std::env::var(name).ok(), std::env::consts::OS);
        let ruler = super::wheel::messages(transcript) < 20;
        self.panel = Some(Panel::ScrollSpeed(super::wheel::Dialog::open(
            &self.wheel,
            terminal,
            ruler,
        )));
    }

    /// While /scroll-speed is open: whether its scroll test stands under the transcript, which
    /// the wheel then scrolls.
    pub fn scroll_test(&self) -> Option<bool> {
        match &self.panel {
            Some(Panel::ScrollSpeed(dialog)) => Some(dialog.ruler),
            _ => None,
        }
    }

    /// /theme: the theme picker over the composer, with the custom themes of the profile's
    /// themes folder as it holds them now.
    pub fn show_theme(&mut self) {
        self.theme.set_customs(read_customs());
        let folder =
            themes::folder().map_or_else(String::new, |folder| folder.display().to_string());
        self.panel = Some(Panel::Theme(ThemePicker::new(&self.theme, folder)));
    }

    /// Keeps `error`, why the launch's configured Model named no Model, for the prompts submitted
    /// before a Model is selected.
    pub fn with_launch_error(mut self, error: Option<String>) -> Conversation {
        self.launch_error = error;
        self
    }

    /// After a selection or an access change: the origin notice stays only while its Model is the
    /// Session's, and the launch error only while there is no Model.
    fn settle(&mut self) {
        self.effort.switch(self.chat.active());
        let model = self.chat.model_id();
        if self
            .origin
            .as_ref()
            .is_some_and(|(id, _)| Some(id.as_str()) != model)
        {
            self.origin = None;
        }
        if model.is_some() {
            self.launch_error = None;
        }
    }

    /// Whether a Turn is running.
    pub fn busy(&self) -> bool {
        self.running.is_some() || self.operation.is_some() || self.user_shell.is_some()
    }

    /// A finished task stays in Actions until its notification starts a Turn, also when its
    /// notification waits in their queue.
    pub fn can_resume(&self) -> bool {
        !self.busy()
            && !self.modal()
            && self.interrupted.iter().all(thread::JoinHandle::is_finished)
            && self.turns.interrupted_ended()
            && self.notification_pending() == Some(false)
    }

    fn track_interrupted(&mut self, worker: thread::JoinHandle<()>) {
        self.interrupted.retain(|worker| !worker.is_finished());
        self.interrupted.push(worker);
    }

    pub fn turn_running(&self) -> bool {
        self.running.is_some()
    }

    /// Whether the consent panel or the detailed transcript stands in the composer's place, so
    /// that nothing reaches the hidden draft.
    pub fn modal(&self) -> bool {
        self.panel.is_some() || self.detailed
    }

    pub fn plan_dialog(&mut self) -> Option<&mut PlanDialog> {
        match &mut self.panel {
            Some(Panel::Plan(dialog)) => Some(dialog),
            _ => None,
        }
    }

    /// Opens the offer of a trial of the fullscreen renderer in the composer's place.
    pub(super) fn offer_fullscreen(&mut self) {
        self.panel = Some(Panel::Offer(Default::default()));
    }

    /// Once published, these prompts keep their own answer keys. An interrupt
    /// read before publication still belongs to the running Turn.
    pub(super) fn prompt_owns_interrupt(&self) -> bool {
        matches!(
            self.panel,
            Some(Panel::Permission(_) | Panel::Collect(_) | Panel::Plan(_))
        ) && !self.undrawn_prompt()
    }

    pub(super) fn dialog_action(&self) -> Option<super::cancellation::Dismiss> {
        use super::cancellation::Dismiss::*;
        match self.panel.as_ref()? {
            Panel::Offer(_) | Panel::Effort(_) | Panel::PeerReview(_) => Some(Cancel),
            Panel::Switch(_) => Some(Switch),
            Panel::Theme(picker) if picker.on_list() => Some(Cancel),
            Panel::Rewind(picker) if !picker.exit_on_interrupt() => Some(Cancel),
            Panel::Background(_) => Some(Close),
            Panel::Help(_)
            | Panel::Plugins(_)
            | Panel::Skills(_)
            | Panel::Status { picker: None, .. } => Some(Close),
            Panel::Memory(browser) if browser.on_list() => Some(Close),
            Panel::ModelPicker(picker) if picker.on_list() => Some(Close),
            Panel::Hooks(panel) => Some(if panel.detail { Back } else { Close }),
            Panel::Workflows(panel) => {
                let back = panel.goes_back(&self.workflows.seen());
                Some(if back { Back } else { Close })
            }
            Panel::Mcp(panel) => panel.dismissal(),
            Panel::Permissions { panel, .. } => panel.dismissal(),
            _ => None,
        }
    }

    pub(super) fn local_interrupt(&self) -> bool {
        match &self.panel {
            Some(Panel::Theme(picker)) => !picker.on_list(),
            Some(Panel::Permissions { panel, .. }) => panel.editing(),
            _ => false,
        }
    }

    pub(super) fn exit_on_interrupt(&self) -> bool {
        self.exit_dialog_open()
            || matches!(&self.panel, Some(Panel::Rewind(picker)) if picker.exit_on_interrupt())
    }

    pub(super) fn background_exit_open(&self) -> bool {
        matches!(self.panel, Some(Panel::BackgroundExit(_)))
    }

    /// Whether the person is asked about what the end of the Session takes with it.
    pub(super) fn exit_dialog_open(&self) -> bool {
        self.background_exit_open() || self.worktree_exit_open()
    }

    pub(super) fn panel_open(&self) -> bool {
        self.panel.is_some()
    }

    /// A key can precede the latest frame even if the console delivers it afterwards.
    pub fn route_input(&mut self, input: &super::Input, before_prompt: Option<u64>) -> bool {
        if let Some(Panel::Status {
            panel, first_frame, ..
        }) = &self.panel
        {
            if panel.tab == Tab::Usage {
                return first_frame
                    .is_some_and(|first| before_prompt.is_none_or(|read| read >= first));
            }
        }
        let early = before_prompt.is_some() || self.undrawn_prompt();
        if let Some(Panel::Plan(dialog)) = &self.panel {
            let after_first = dialog
                .first_frame
                .is_some_and(|first| before_prompt.is_none_or(|read| read >= first));
            if dialog.edits_feedback(input) {
                return after_first;
            }
            if after_first {
                return !early && (dialog.visible.get() || *input == super::Input::Key(Key::CtrlG));
            }
        }
        if early {
            self.defer_prompt();
        }
        true
    }

    /// Whether a call's permission prompt is open, or its answer is not Yes and the Turn has not
    /// taken it yet.
    pub fn asking(&self) -> bool {
        matches!(self.panel, Some(Panel::Permission(_)))
            || self
                .running
                .as_ref()
                .and_then(|running| running.call.as_ref())
                .is_some_and(|call| call.phase == Phase::Asking)
    }

    pub fn rewind_open(&self) -> bool {
        matches!(self.panel, Some(Panel::Rewind(_)))
    }

    /// Whether the open panel answers with a numbered choice: a permission prompt, whose lines
    /// above its question the screen-reader mode quotes, or the plan and exit dialogs. The
    /// fullscreen offer is no such panel: the reference reads it as a y/n question
    /// (chunk-yvcsrpsf.js `U4i`), which Ryuzi lacks.
    pub fn numbered_panel(&self) -> Option<bool> {
        match &self.panel {
            Some(Panel::Permission(prompt)) if prompt.call.name != tools::plan::ENTER.name => {
                Some(true)
            }
            Some(Panel::Plan(_) | Panel::BackgroundExit(_) | Panel::WorktreeExit(_)) => Some(false),
            _ => None,
        }
    }

    /// The words of the text field that has the focus in a numbered prompt: a permission
    /// choice's words or the plan's feedback.
    pub fn focused_field(&self) -> Option<&str> {
        match &self.panel {
            Some(Panel::Permission(prompt)) => match &prompt.question.offer {
                Offer::Rule(rule) if prompt.is_rule(prompt.focus) => rule.content.as_deref(),
                _ => prompt.input(prompt.focus).map(|input| input.words.as_str()),
            },
            Some(Panel::Plan(dialog)) => dialog.focused_feedback(),
            _ => None,
        }
    }

    /// What the running Turn does as the screen-reader mode reads it, in the calls' order: the open
    /// group; a command that ran, as the transcript will hold it; a call by its name,
    /// `Bash (mkdir made)`, with its state: `Waiting…` until it runs, `Running…` and `Done`
    /// (fixtures/terminal/thinking-with-calls-120x40.json, reader-worded; screen-reader-120x40.json;
    /// screen-reader-questions-and-groups-120x40.json, b2-active and o1-active). A call with a row
    /// of its own says no state (own-tool-rows-120x40.json, the reader variants).
    pub fn reader_live(
        &self,
        now: Instant,
        width: usize,
        previous: Option<&Entry>,
    ) -> Vec<reader::Live> {
        let Some(running) = &self.running else {
            return Vec::new();
        };
        let mut live = Vec::new();
        let ran = running.call.as_ref().filter(|call| {
            call.phase == Phase::Ran && call.tool == "Bash" && call.kind().is_none()
        });
        if let Some(call) = ran {
            let mut entries = Vec::new();
            call.record_run(&mut entries);
            live.extend(entries.into_iter().map(reader::Live::Ended));
        }
        let group = self.active_group(now, width, previous);
        let grouped = group.is_some();
        live.extend(group.map(|(rows, failed)| reader::Live::Group(rows.rows, failed)));
        // A call with a row of its own is read by its name also while a hook holds it.
        let held = || running.pending.iter().rev().find(|call| call.own.is_some());
        let call = (running.call.as_ref().or_else(held))
            .filter(|_| ran.is_none())
            .filter(|call| !(grouped && call.counted().is_some()))
            .filter(|call| !(call.phase == Phase::Streaming && call.tool == "Bash"));
        let mut waiting = false;
        if let Some(call) = call {
            let state = match call.phase {
                _ if call.own.is_some() => Some(String::new()),
                Phase::Running => {
                    let time = call.progress(now, &running.cancel);
                    let time = time.map(|(time, count)| format!("  ({time}{count})"));
                    waiting = true;
                    Some(format!("Running…{}", time.unwrap_or_default()))
                }
                Phase::Ran => Some("Done".to_owned()),
                Phase::Streaming | Phase::Stopped | Phase::Asking | Phase::PlanEntered => {
                    waiting = true;
                    Some("Waiting…".to_owned())
                }
                Phase::Declined => None,
            };
            live.extend(state.map(|state| reader::Live::Call(call.reader_name(), state)));
        }
        for call in running.pending.iter().filter(|call| call.alone()) {
            let state = if waiting { "Waiting…" } else { "Running…" };
            waiting = true;
            live.push(reader::Live::Call(call.reader_name(), state.to_owned()));
        }
        let moves = (running.call.as_ref()).is_some_and(|c| c.offers_move(now, &running.cancel));
        if moves {
            live.push(reader::Live::Offer(MOVE_HINT.trim_start()));
        }
        live
    }

    /// The flat lines of an open question in the screen-reader mode and the caret's column on
    /// the last; the dialog then takes its keys as the mode reads them.
    pub fn reader_question(&self) -> Option<(Vec<String>, usize)> {
        match &self.panel {
            Some(Panel::Collect(dialog)) => {
                dialog.reader.set(true);
                Some(dialog.reader_lines())
            }
            _ => None,
        }
    }

    pub fn undrawn_prompt(&self) -> bool {
        match &self.panel {
            Some(Panel::Rewind(picker)) => !picker.drawn,
            Some(Panel::Permission(prompt)) => !prompt.drawn,
            Some(Panel::PeerReview(review)) => !review.drawn,
            Some(Panel::Collect(dialog)) => !dialog.drawn,
            Some(Panel::Status { first_frame, .. }) => first_frame.is_none(),
            Some(Panel::Plan(dialog)) => !dialog.drawn,
            _ => matches!(
                self.history_frame(),
                Some(PromptFrame::Pending | PromptFrame::Clipped)
            ),
        }
    }

    /// A transfer decision suspends the submission or selection. Unlike a
    /// running Turn's question, it has no composer to defer input to.
    pub fn history_frame(&self) -> Option<PromptFrame> {
        match &self.panel {
            Some(Panel::Transfer { drawn, .. } | Panel::Account { drawn, .. }) => Some(*drawn),
            Some(Panel::Switch(switch)) => Some(switch.drawn),
            _ => None,
        }
    }

    /// Keys read before a question dialog's new page has been drawn and published are dropped
    /// instead of deferred to the composer. Ryuzi's own rule until the comparator is measured
    /// for cross-page keys.
    pub fn dropping_page_input(&self, before_prompt: bool) -> bool {
        matches!(
            &self.panel,
            Some(Panel::Collect(dialog)) if dialog.page_changed && (!dialog.drawn || before_prompt)
        )
    }

    /// Input already read belongs to the composer. Put the question back in
    /// the waiting slot in case that input opens a panel or withdraws the Turn.
    pub(super) fn defer_prompt(&mut self) {
        if matches!(
            self.panel,
            Some(Panel::Permission(_) | Panel::Collect(_) | Panel::Plan(_))
        ) {
            if self.agents.asking.is_some() || self.running.is_none() {
                self.agents.deferred = self.panel.take();
            } else if let (Some(running), Some(prompt)) = (&mut self.running, self.panel.take()) {
                running.waiting = Some(prompt);
            }
        }
    }

    /// A /tui command read before the old frame may have deferred its question.
    pub fn renderer_changed(&mut self) {
        Self::set_drawn(self.panel.as_mut(), PromptFrame::Pending);
        Self::set_drawn(
            self.running.as_mut().and_then(|r| r.waiting.as_mut()),
            PromptFrame::Pending,
        );
    }

    fn set_drawn(panel: Option<&mut Panel>, value: PromptFrame) {
        match panel {
            Some(Panel::Permission(prompt)) => prompt.drawn = value == PromptFrame::Visible,
            Some(Panel::PeerReview(review)) => review.drawn = value == PromptFrame::Visible,
            Some(Panel::Collect(dialog)) => dialog.drawn = value == PromptFrame::Visible,
            Some(Panel::Transfer { drawn, .. } | Panel::Account { drawn, .. }) => *drawn = value,
            Some(Panel::Switch(switch)) => switch.drawn = value,
            Some(Panel::Plan(dialog)) => {
                dialog.invalidate();
                dialog.covered = true;
            }
            Some(Panel::Status { first_frame, .. }) => *first_frame = None,
            _ => {}
        }
    }

    pub fn show_waiting_prompt(&mut self) {
        if self.panel.is_some() {
            // Earlier input can open a panel over an already drawn question.
            // Once it closes, the question needs a new frame to take keys, a background
            // agent's too.
            Self::set_drawn(self.agents.deferred.as_mut(), PromptFrame::Pending);
            Self::set_drawn(
                self.running.as_mut().and_then(|r| r.waiting.as_mut()),
                PromptFrame::Pending,
            );
        } else {
            self.panel = self
                .agents
                .deferred
                .take()
                .or_else(|| self.running.as_mut().and_then(|r| r.waiting.take()))
                .and_then(|panel| match panel {
                    Panel::Permission(prompt)
                        if prompt.question.mode_revision
                            != tools::judged(&self.judgement).mode_revision =>
                    {
                        self.agents.asking = None;
                        let _ = prompt.reply.send(Answer::Recheck);
                        None
                    }
                    Panel::Plan(dialog)
                        if dialog.mode_revision()
                            != tools::judged(&self.judgement).mode_revision =>
                    {
                        dialog.recheck();
                        None
                    }
                    panel => Some(panel),
                });
        }
    }

    #[cfg(test)]
    pub fn drawn(&mut self) {
        self.drawn_at(1, Instant::now());
    }

    /// Record the publication that transferred input to this prompt at `now`.
    pub fn drawn_at(&mut self, frame: u64, now: Instant) {
        // The plan dialog is drawn anew when it scrolls; that is not the prompt appearing.
        let appears = match &self.panel {
            Some(Panel::Permission(prompt)) => !prompt.drawn,
            Some(Panel::Collect(dialog)) => !dialog.drawn,
            Some(Panel::Plan(dialog)) => dialog.first_frame.is_none() || dialog.covered,
            _ => false,
        };
        if appears {
            self.prompt_appeared = Some(now);
        }
        self.dialog_drawn(now);
        match &mut self.panel {
            Some(Panel::Rewind(picker)) => picker.drawn = true,
            Some(Panel::Permission(prompt)) => prompt.drawn = true,
            Some(Panel::PeerReview(review)) => review.drawn = true,
            Some(Panel::Collect(dialog)) => dialog.drawn = true,
            Some(Panel::Plan(dialog)) => {
                dialog.first_frame.get_or_insert(frame);
                dialog.covered = false;
                dialog.drawn = true;
            }
            Some(Panel::Status { first_frame, .. }) => {
                first_frame.get_or_insert(frame);
            }
            _ => {}
        }
    }

    pub fn prompt_frame(&mut self, frame: PromptFrame) {
        Self::set_drawn(self.panel.as_mut(), frame);
    }

    /// The first frame offering Ctrl+B for this call has reached the terminal.
    pub fn move_drawn(&mut self) -> bool {
        self.running
            .as_mut()
            .and_then(|r| r.call.as_mut())
            .is_some_and(|call| {
                call.tool == "Bash"
                    && call.phase == Phase::Running
                    && !std::mem::replace(&mut call.move_drawn, true)
            })
    }

    /// Publish the ordered decision once, including a trailing Escape held by the parser.
    pub fn finish_move(&mut self, after: bash::AfterMove) -> bool {
        let Some(running) = &mut self.running else {
            return false;
        };
        let Some(call) = &mut running.call else {
            return false;
        };
        if !std::mem::take(&mut call.move_pending) {
            return false;
        }
        if after == bash::AfterMove::Interrupt {
            return running.cancel.try_background(&call.id, after);
        }
        running.cancel.background(&call.id, after);
        true
    }

    /// When the shell next looks for a running Turn's events, or for the end of a background
    /// command that runs, or for a queued notification to start its Turn.
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        if matches!(self.panel, Some(Panel::Backgrounding(_))) {
            return Some(now + POLL);
        }
        let demo = match &self.panel {
            Some(Panel::Powerup(panel)) => panel.deadline(),
            _ => None,
        };
        if let Some(Panel::Plan(dialog)) = &self.panel {
            if let Some(until) = dialog.editor_deadline().filter(|until| *until > now) {
                return Some(until.min(now + POLL));
            }
        }
        // A title request outlives its Turn, and its reply renames the terminal.
        if self.picker.reloading()
            || self.titles.is_open()
            || self.job_reports.is_open()
            || self.mcp_startup.is_some()
            || self.notification_pending() != Some(false)
            // A teammate's row, its messages and its questions come from its own thread.
            || !self.agents.mates.is_empty()
            || self.agents.mates.deadline(now).is_some()
        {
            return Some(now + POLL);
        }
        if self.busy()
            || matches!(&self.panel, Some(Panel::Accounts(panel)) if panel.checking())
            || matches!(&self.panel, Some(Panel::Status { plans, .. })
                if self.redemption.is_some() || plans.iter().any(|plan| plan.pending.is_some()))
        {
            return Some(now + POLL);
        }
        self.usage
            .dismissed_until
            .filter(|until| *until > now)
            .into_iter()
            .chain(demo)
            .chain(self.peers_deadline(now))
            .chain(self.scheduled_deadline(now))
            .chain(self.agents.deadline())
            .chain(self.workflows.deadline(now))
            .chain(self.workflows.dismissed_until.filter(|until| *until > now))
            // The open panel follows the runs that go on.
            .chain(self.workflows_followed().then(|| now + POLL))
            .min()
    }

    /// Whether each Provider has a credential, saved or from the environment.
    #[cfg(test)]
    pub fn access_sources(&self) -> Vec<bool> {
        self.chat
            .access()
            .iter()
            .map(|access| matches!(access.source, Ok(Some(_))))
            .collect()
    }

    /// The effort notice for the Active Model: none when it has no effort levels or no level
    /// chosen (the session choice, the saved level or the listing default), else its current
    /// level.
    pub(super) fn effort_notice(&self) -> Option<String> {
        if self.chat.is_combo() {
            return None;
        }
        let model = self.chat.active()?;
        if self
            .effort
            .levels(&model.provider, &model.id)
            .choices
            .is_empty()
        {
            return None;
        }
        let level = self.effort.level(&model.provider, &model.id).ok()??;
        Some(super::model_picker::notice(&level))
    }

    /// Header row 2's label for the Session's Model.
    pub fn model_label(&self) -> Option<String> {
        let id = self.chat.model_id()?;
        let billing = self.chat.billing().map(view::billing).unwrap_or_default();
        if let Some(level) = self
            .chat
            .active()
            .filter(|_| !self.chat.is_combo())
            .and_then(|model| {
                self.effort
                    .selected(&model.provider, id)
                    .or_else(|| self.effort.saved(&model.provider, id))
            })
        {
            return Some(view::model_label(
                &format!("{id} with {level} effort"),
                billing,
            ));
        }
        Some(view::model_label(id, billing))
    }

    /// The notice under the header. The tmux notice takes the place only when no other
    /// information notice holds it: the announcement and the Model's origin go first.
    pub fn startup(&self) -> Option<String> {
        match &self.origin {
            Some((_, text)) => Some(text.clone()),
            None => self.tmux.clone().filter(|_| self.announcement.is_none()),
        }
    }

    /// The notices under the header that only the detailed transcript shows.
    pub fn hidden_notices(&self) -> Vec<String> {
        let crowded = self.origin.is_some() || self.announcement.is_some();
        (self.tmux.iter().filter(|_| crowded))
            .chain(&self.hidden_notice)
            .cloned()
            .collect()
    }

    pub fn detailed(&self) -> bool {
        self.detailed
    }

    /// Closes the detailed transcript.
    pub(super) fn leave_detailed(&mut self) {
        self.detailed = false;
        self.show_all = false;
    }

    /// The spinner row of a running Turn at `now`: the frame and verb, and once a reply counts
    /// for a token the elapsed time and what the Turn's replies come to, on its way there
    /// ([`Shown`]; `prefersReducedMotion` has it stand while a reply comes,
    /// [`Progress::standing`]). Before, the elapsed time alone once
    /// [`TIMER`] has passed or the Model thinks.
    pub fn spinner(&self, now: Instant) -> Option<String> {
        if let Some(op) = &self.operation {
            return Some(op.status.clone());
        }
        let running = self.running.as_ref()?;
        #[cfg(test)]
        let now = running.fixed_now.unwrap_or(now);
        // During a wait before a retry, the retry row takes the spinner's place.
        if let Some(wait) = &running.wait {
            return Some(wait.row(now));
        }
        let (now, tokens) = match self.reduced_motion {
            true => running.progress.standing(now),
            false => (now, running.progress.tokens(now)),
        };
        // A test's clock that stands still runs no count.
        #[cfg(test)]
        let tokens = match running.fixed_now {
            Some(_) => running.progress.counted(),
            None => tokens,
        };
        let elapsed = now.saturating_duration_since(running.started);
        let glyph = spinner_frame(elapsed, self.reduced_motion);
        let note = thinking_note(running.progress.thinking.note(now));
        let count = (tokens > 0).then(|| format!("↓ {} tokens", workflows::thousands(tokens)));
        let verb = &running.look.verb;
        Some(spinner_row(glyph, verb, elapsed, count, &note))
    }

    /// The tip row under the spinner row: the tip picked when the last Turn ended, or the /btw
    /// tip when the Turn's look allows it and the Turn was older than [`spinner::TIP_AFTER`]
    /// when its rows were last drawn again; none while a retry row takes the spinner's place.
    pub fn tip(&self) -> Option<String> {
        if self.operation.is_some() {
            return None;
        }
        let running = self
            .running
            .as_ref()
            .filter(|running| running.wait.is_none())?;
        let age = running.redrawn.saturating_duration_since(running.started);
        spinner::tip_row(&running.look, self.picked_tip.as_ref(), age)
    }

    /// The screen was resized at `now`, which draws the running Turn's rows again.
    pub fn turn_redrawn(&mut self, now: Instant) {
        if let Some(running) = &mut self.running {
            running.redrawn = now;
        }
    }

    /// Whether the running Turn's rows stand for the group ending the transcript, whose last
    /// entry is `last`: while a call of it runs or ran last (fixtures/terminal/
    /// grouped-bash-120x40.json, m4-active and g1-active), and while thinking is what it holds
    /// (thinking-with-calls-120x40.json). The detailed transcript draws it in its place.
    pub fn folding(&self, last: Option<&Entry>) -> bool {
        let (Some(running), Some(Entry::Group(members))) = (&self.running, last) else {
            return false;
        };
        if self.opened() {
            return false;
        }
        match running.shown_call() {
            Some(call) if call.kind() == Some(grouped::Kind::Unshown) => false,
            // One that asks too (thinking-with-calls-120x40.json, main-asks).
            Some(call) if matches!(call.phase, Phase::Asking | Phase::Running | Phase::Ran) => {
                call.kind().is_some()
            }
            Some(call) => {
                call.counted().is_some()
                    && (members.iter().all(Folded::is_thought) || running.begun())
            }
            None => running.thinks(last),
        }
    }

    /// Whether each call and thinking of a group is drawn by itself: in the detailed transcript,
    /// and in the verbose view mode outside the focus view. The screen reader reads a running
    /// group as one call in both.
    fn opened(&self) -> bool {
        !self.flat
            && (self.detailed
                || self.preferences.mode == ViewMode::Verbose && !self.preferences.focus)
    }

    /// The running Turn as the focus view's summary needs it.
    pub(super) fn live(&self, now: Instant) -> Option<view::Live> {
        let running = self.running.as_ref()?;
        let shown = now.saturating_duration_since(running.started);
        let call = running.shown_call().filter(|_| !self.usage_open());
        Some(view::Live {
            blink: bullet(shown, self.reduced_motion),
            call: call.map_or(view::LiveCall::None, Call::live),
        })
    }

    pub fn classic_group(
        &self,
        now: Instant,
        width: usize,
        previous: Option<&Entry>,
    ) -> Option<Laid> {
        if !self.usage_open() && !self.opened() {
            if let Some((rows, _)) = self.active_group(now, width, previous) {
                return Some(rows);
            }
        }
        self.group(now, width, previous)
    }

    /// The open group and the commands after it as the classic renderer draws them, and whether a
    /// call of it failed: each run of its thinking, reads and searches is one row that counts it,
    /// which ends once a command after it runs, and each other command stands by itself
    /// (fixtures/terminal/thinking-with-calls-120x40.json, classic-worded; the screen reader reads
    /// its commands apart, reader-worded). None where no such call is shown, or one asks.
    fn active_group(
        &self,
        now: Instant,
        width: usize,
        previous: Option<&Entry>,
    ) -> Option<(Laid, bool)> {
        enum Part<'a> {
            Run(Vec<Folded>, Option<String>),
            Command(&'a Call),
        }
        let running = self.running.as_ref()?;
        let calls: Vec<&Call> = (running
            .call
            .iter()
            .chain(&running.pending)
            .chain(&running.coming))
        .filter(|call| call.shows_running())
        .take_while(|call| {
            (call.counted().is_some() || call.alone())
                && !matches!(call.phase, Phase::Asking | Phase::Declined)
        })
        .collect();
        if calls.is_empty() && (running.call.is_some() || !running.thinks(previous)) {
            return None;
        }
        let open = match previous {
            Some(Entry::Group(members)) if self.folding(previous) => members.clone(),
            _ => Vec::new(),
        };
        let hint = running.group_hint.clone().filter(|_| !open.is_empty());
        let mut parts = vec![Part::Run(open, hint)];
        for call in &calls {
            if call.alone() && !call.rests() {
                if call.phase != Phase::Streaming && !self.flat {
                    parts.push(Part::Command(call));
                }
                continue;
            }
            if matches!(parts.last(), Some(Part::Command(_))) {
                parts.push(Part::Run(Vec::new(), None));
            }
            let Some(Part::Run(members, hint)) = parts.last_mut() else {
                unreachable!("a run is last")
            };
            match call.rests() {
                true => members.extend(call.members()),
                false => members.extend(call.counted()),
            }
            if let Some(target) = call.group_hint() {
                *hint = Some(target);
            }
        }
        let since = (calls.last()).map_or(running.redrawn, |call| call.started());
        let blink = bullet(now.saturating_duration_since(since), self.reduced_motion);
        let mut rows = Laid::default();
        let (mut waiting, mut failed) = (false, false);
        for (at, part) in parts.iter().enumerate() {
            let runs = |part: &Part| matches!(part, Part::Command(c) if c.phase == Phase::Running);
            let part = match part {
                Part::Run(members, _) if members.is_empty() => continue,
                Part::Run(members, _) if parts[at + 1..].iter().any(runs) => {
                    grouped::rows(members, width, false, true).into()
                }
                Part::Run(members, hint) => {
                    let (shown, active) = grouped::classic_active(members, width, blink);
                    let mut shown = Laid::from(shown);
                    failed |= members.iter().any(|member| member.failed);
                    let thinking = (running.thinking.as_ref())
                        .filter(|_| members.iter().any(Folded::is_thought))
                        .and_then(|thinking| thinking.rows(now, width));
                    match (thinking, hint) {
                        _ if !active => {}
                        (Some(thinking), _) => shown.append(thinking),
                        (None, Some(hint)) => {
                            shown.append(running::wrapped(&format!("  ⎿  {hint}"), 5, width));
                        }
                        (None, None) => {}
                    }
                    shown
                }
                Part::Command(call) => {
                    let still = self.reduced_motion;
                    let cancel = &running.cancel;
                    let opened = call.opened_rows(now, width, cancel, still, waiting, Some(3));
                    waiting = true;
                    opened.unwrap_or_default()
                }
            };
            if !rows.is_empty() {
                rows.push(String::new());
            }
            rows.append(part);
        }
        if let Some(call) = &running.call {
            call.push_after(&mut rows, width);
            if !self.flat && call.offers_move(now, &running.cancel) {
                rows.push(MOVE_HINT.to_owned());
            }
        }
        (!rows.is_empty()).then_some((rows, failed))
    }

    /// The rows of what the running Turn does on a screen `width` columns wide at `now`, whose
    /// transcript ends with `last`: those of its call; or, while thinking is all its open group
    /// holds, from the block's stop until the text block after it stops, how long the Model came
    /// to it, which goes on until other content comes, and the thinking's text
    /// (fixtures/terminal/thinking-with-calls-120x40.json; spinner-token-count-120x40.json,
    /// other-thinking).
    pub fn group(&self, now: Instant, width: usize, last: Option<&Entry>) -> Option<Laid> {
        if self.usage_open() {
            return self.spinner(now).map(|row| vec![row].into());
        }
        let running = self.running.as_ref()?;
        if self.opened() {
            return self.opened_group(running, now, width);
        }
        let still = self.reduced_motion;
        let mut counts = running.counts(last);
        // The focus view shows no thinking's text (thinking-with-calls-120x40.json, focus-worded).
        let thought = || {
            let thinking = running.thinking.as_ref();
            (thinking.filter(|_| !self.preferences.focus))
                .and_then(|thinking| thinking.rows(now, width))
        };
        let Some(call) = running.shown_call() else {
            let thinking = (running.thinking.as_ref()).filter(|_| running.thinks(last))?;
            let since = now.saturating_duration_since(thinking.stopped);
            if running.progress.thinking.going_on() {
                counts.think(since);
            }
            let title = format!("{}{}…", bullet(since, still), counts.words(true));
            let mut rows = Laid::from(vec![title]);
            rows.append(thought().unwrap_or_default());
            return Some(rows);
        };
        let mut writes = running
            .pending
            .iter()
            .filter(|c| c.tool == "Write")
            .peekable();
        let batch = matches!(
            (call.phase, call.tool.as_str()),
            (Phase::Asking, "Write") | (Phase::Running, "Bash")
        ) && writes.peek().is_some();
        let rows_for = |call: &Call, batch| {
            let thinking = (call.counted().is_some() && counts.thinks())
                .then(thought)
                .flatten();
            call.rows(Active {
                now,
                width,
                cancel: &running.cancel,
                batch,
                still,
                hosted: self.hosted,
                counts,
                begun: running.begun(),
                thinking,
            })
        };
        let mut rows = rows_for(call, batch);
        if batch {
            // The move shortcut belongs below the whole group.
            let hint = rows.rows.pop_if(|row| row == MOVE_HINT);
            for next in writes {
                rows.push(String::new());
                rows.append(rows_for(next, false));
            }
            rows.rows.extend(hint);
        }
        call.push_after(&mut rows, width);
        Some(rows)
    }

    /// What `running` does, each call by itself: the one that ran last as the transcript will hold
    /// it, with what came after it, then the one that runs and those that wait
    /// (fixtures/terminal/thinking-with-calls-120x40.json, main-worded-detail and verbose-worded).
    fn opened_group(&self, running: &Running, now: Instant, width: usize) -> Option<Laid> {
        let mut parts: Vec<Laid> = Vec::new();
        let mut waiting = false;
        for call in running.call.iter().chain(&running.pending) {
            if call.rests() {
                let mut entries = Vec::new();
                call.record_run(&mut entries);
                for left in &call.after {
                    leave(left.clone(), &mut entries);
                }
                parts.extend(entries.iter().map(|entry| entry.laid(width, true, false)));
                continue;
            }
            let streams = call.phase == Phase::Streaming;
            if !call.shows_running() || self.detailed && streams {
                continue;
            }
            // Its tool alone, until its block stopped (thinking-with-calls-120x40.json,
            // verbose-worded).
            if streams && call.counted().is_some() {
                parts.push(vec![format!("● {}", call.tool)].into());
                continue;
            }
            let still = self.reduced_motion;
            let opened = call.opened_rows(now, width, &running.cancel, still, waiting, None);
            waiting |= call.phase != Phase::Asking;
            parts.push(opened.unwrap_or_else(|| {
                call.rows(Active {
                    now,
                    width,
                    cancel: &running.cancel,
                    batch: false,
                    still,
                    hosted: self.hosted,
                    counts: running.counts(None),
                    begun: true,
                    thinking: None,
                })
            }));
        }
        // The detailed transcript shows no call before its block stopped.
        if let Some(call) = running.coming.as_ref().filter(|_| !self.detailed) {
            parts.push(vec![format!("● {}", call.tool)].into());
        }
        let mut laid = Laid::default();
        for part in parts.into_iter().filter(|part| !part.is_empty()) {
            if !laid.is_empty() {
                laid.push(String::new());
            }
            laid.append(part);
        }
        if (running.call.as_ref()).is_some_and(|call| call.offers_move(now, &running.cancel)) {
            let hint = match self.detailed {
                true => MOVE_CHORD_HINT,
                false => MOVE_HINT,
            };
            laid.push(hint.to_owned());
        }
        (!laid.is_empty()).then_some(laid)
    }
}

/// The result row of a login that failed.
pub fn login_failed(error: LoginError) -> String {
    match error {
        LoginError::UnknownProvider(id) => format!("Unknown provider: {id}"),
        LoginError::NoCredential(name) => format!("No credential for {name}"),
        LoginError::Failed { name, reason } => format!("Login to {name} failed: {reason}"),
        LoginError::Unreadable { name, reason } => {
            format!("Couldn't read your saved {name} key: {reason}")
        }
    }
}

/// A login closed before it was done: the command and 'Login interrupted', as the comparator's
/// Esc on its login menu (fixtures/access/login-menu-cancel-120x40.json).
fn interrupted(line: String, transcript: &mut Vec<Entry>) {
    transcript.push(Entry::Submitted {
        line,
        result: vec!["Login interrupted".into()],
    });
}

#[cfg(test)]
mod tests {
    use super::permission_rows::{command_rows, permission_rows};
    use super::*;
    use crate::adapters::input::accounts::subscriptions;
    use crate::adapters::output::credentials::{Account, Memory};
    use crate::adapters::output::plan::render_account_usage;
    use crate::domain::permission::Ask;
    use std::path::PathBuf;

    #[test]
    fn a_reopened_session_replays_a_peers_rows_and_a_runs_end_row() {
        use crate::domain::cross_session;
        let message = "<cross-session-message from-name=\"beta\" from-mode=\"prompting\">\nHi\n\
                       </cross-session-message>";
        // Another Session's message that quotes a run's end is still a message.
        let ended = format!(
            "<system-reminder>\n{}\n\n<task-notification>\n\
             <summary>Dynamic workflow \"W\" completed</summary>\n\
             </task-notification>\n</system-reminder>",
            tools::workflow::NOTICE
        );
        let idle = format!("{}\"beta\" is idle now.", cross_session::NOTICE);
        let records: Vec<Record> = [
            cross_session::framed(message, false),
            idle,
            ended.clone(),
            cross_session::framed(&ended, false),
        ]
        .into_iter()
        .map(|prompt| Record::Message(Message::User(prompt)))
        .collect();
        let rows = preview(&records);
        assert_eq!(
            rows[..2],
            [
                Entry::PeerMessage {
                    name: "beta".into(),
                    summary: None,
                    body: "Hi".into()
                },
                Entry::Wrapped("● Dynamic workflow \"W\" completed".into()),
            ]
        );
        assert!(matches!(rows[2..], [Entry::PeerMessage { .. }]), "{rows:?}");
    }

    #[test]
    fn leading_rename_does_not_select_the_shell_request_path() {
        let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
        let mut view = Conversation::new(chat, None, Box::new(|_| Ok(())));
        view.chat
            .append_local(Message::UserBlocks(vec![Content::Text(
                "<command-name>/rename</command-name>".into(),
            )]));
        assert!(!view.only_local_commands());
    }

    #[test]
    fn combo_shell_keeps_one_refusal_notice_after_an_answer() {
        use crate::adapters::output::recording::Recording;
        use crate::application::combo::parse_combos;
        let (first, gate) = Recording::new("openai", "OpenAI", &["one"], Some("one")).scripted(
            vec![],
            Some(TurnError::Answered(Box::new(turn::Answer {
                status: 403,
                account_refused: true,
                message: "Verify your account\nto continue.".into(),
                ..Default::default()
            }))),
        );
        drop(gate);
        let first = first.shared();
        let second = Recording::new("anthropic", "Anthropic", &["two"], Some("two"))
            .replying(&["done"])
            .shared();
        let mut chat = Chat::new(
            vec![first.clone(), second.clone()],
            Box::new(Memory::default()),
        );
        let settings = serde_json::json!({"combos":{"team":{"strategy":"priority","targets":[
            {"provider":"openai","account":"a","model":"one"},
            {"provider":"anthropic","account":"b","model":"two"}
        ]}}});
        let combo = parse_combos(&settings).unwrap().remove("team").unwrap();
        let mut key = Credential::api_key("a");
        key.account_label = Some("office".into());
        chat.select_combo(combo, vec![key, Credential::api_key("b")])
            .unwrap();
        let mut view = Conversation::new(chat, None, Box::new(|_| Ok(())));
        let now = Instant::now();
        let mut transcript = Vec::new();
        view.submit("hello".into(), now, &mut transcript);
        while view.turn_running() {
            assert!(now.elapsed() < Duration::from_secs(5));
            view.poll(now, &mut transcript, &mut Default::default(), false);
            thread::yield_now();
        }
        assert_eq!(first.keys(), ["a"]);
        assert_eq!(second.keys(), ["b"]);
        assert_eq!(
            transcript
                .iter()
                .filter(|entry| matches!(entry, Entry::Notice(line)
            if line == "OpenAI account office refused: Verify your account to continue."))
                .count(),
            1
        );
    }

    fn open_usage(view: &mut Conversation, now: Instant, plans: Vec<PlanUsage>) {
        let snapshot = view.status_snapshot(std::path::Path::new("."), "", None, now);
        view.open_status(snapshot, Tab::Usage, plans, false);
    }

    fn usage_panel() -> Conversation {
        let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
        Conversation::new(chat, None, Box::new(|_| Ok(())))
    }

    fn account(label: &str, method: &'static str) -> Account {
        Account {
            label: label.into(),
            id: format!("private-{label}"),
            method,
            default: false,
        }
    }

    #[test]
    fn plan_usage_skips_api_keys_and_orders_accounts_by_label() {
        let api = account("key", "api_key");
        assert!(subscriptions("openai", vec![api.clone()]).is_empty());
        let accounts = subscriptions(
            "openai",
            vec![account("work", "plan"), api, account("Home", "plan")],
        );
        assert_eq!(accounts.len(), 2);
        assert_eq!(accounts[0].label, "Home");
        assert_eq!(accounts[1].label, "work");

        let mut view = usage_panel();
        let now = Instant::now();
        view.show_usage(
            view.status_snapshot(std::path::Path::new("."), "", None, now),
            true,
        );
        let rows = panel_content(&view);
        let mut expected = view.usage.rows(now);
        expected.extend([String::new(), "  ←/→ to switch · Esc to close".into()]);
        assert_eq!(rows[3..], expected);
        assert!(view.deadline(now).is_none());
    }

    fn reading(label: &str, used: u64, offer: Option<String>) -> AccountUsage {
        let mut account = AccountUsage::new("openai", label, false).with_row(&serde_json::json!({
            "at": std::time::UNIX_EPOCH.elapsed().unwrap().as_secs(), "session":{"used":used}
        }));
        if let Some(choice) = offer {
            account.choices.push(plan::ResetCredit {
                choice,
                granted: None,
                expires: None,
            });
        }
        account
    }

    fn usage_key(view: &mut Conversation, key: Key) {
        view.key(
            key,
            Instant::now(),
            (120, 40),
            &mut Vec::new(),
            &mut Default::default(),
            &mut Default::default(),
        );
        view.drawn();
    }

    fn panel_content(view: &Conversation) -> Vec<String> {
        let mut rows = view.panel(120).unwrap();
        while rows.last().is_some_and(String::is_empty) {
            rows.pop();
        }
        rows
    }

    fn wait_for_usage(view: &mut Conversation) -> Vec<String> {
        let now = Instant::now();
        view.drawn();
        while view.deadline(now).is_some() {
            assert!(now.elapsed() < Duration::from_secs(5));
            view.poll(now, &mut Vec::new(), &mut Default::default(), false);
            thread::yield_now();
        }
        panel_content(view)
    }

    #[cfg(windows)]
    #[test]
    fn plan_usage_reads_fresh_rows_after_an_expired_grant_is_renewed() {
        use crate::adapters::output::{credentials::Dpapi, profile::tests::Scratch};
        use serde_json::json;

        let scratch = Scratch::new("usage-renewal");
        let mut store = Protected::at(Some(scratch.0.join("credentials.json")), Dpapi);
        let expired = Credential::oauth(
            json!({
                "plan_provider": "anthropic",
                "client_id": "9d1c250a-e61b-44d9-88ed-5944d1962f5e",
                "scope": "user:inference",
                "access_token": "synthetic-expired",
                "refresh_token": "synthetic-refresh",
                "expires_at": 1,
            }),
            None,
        )
        .unwrap();
        store
            .change("anthropic", Change::Add("Home", &expired, false))
            .unwrap();
        let saved = store.named("anthropic", "Home").unwrap();
        let plan = PlanUsage::start(
            AccountUsage::new("anthropic", "Home", true),
            move |_, stop| {
                // Script a completed rotation while the panel still holds the expired grant.
                store
                    .update_authorization("anthropic", &saved, |grant| {
                        grant.insert("access_token".into(), json!("synthetic-renewed"));
                        grant.insert("expires_at".into(), json!(u64::MAX));
                    })
                    .unwrap();
                read_plan(
                    &store,
                    AccountUsage::new("anthropic", "Home", true),
                    &saved,
                    stop,
                    |account, key, _| {
                        assert!(key.secret() == "synthetic-renewed");
                        Ok(account.with_row(&json!({"session":{"used":30}})))
                    },
                )
            },
        );
        let mut view = usage_panel();
        open_usage(&mut view, Instant::now(), vec![plan]);
        assert!(wait_for_usage(&mut view)
            .iter()
            .any(|row| row.contains("30% used")));
    }

    #[test]
    fn plan_usage_redeems_only_on_second_enter_then_reads_again() {
        const WINDOW: &str = "Primary · 25% used";
        const CREDIT: &str =
            "Codex rate limits (5 hour + weekly) · available · granted unknown · expires unknown";
        let (tx, calls) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        let wait = Mutex::new(wait);
        let applied = std::sync::atomic::AtomicBool::new(false);
        let main = thread::current().id();
        let plan = PlanUsage::start(
            AccountUsage::new("openai", "Work.A", true),
            move |choice, stop| {
                assert_ne!(thread::current().id(), main);
                assert!(!stop.is_set());
                tx.send(choice.map(str::to_owned)).unwrap();
                if choice.is_some() {
                    wait.lock()
                        .unwrap()
                        .recv_timeout(Duration::from_secs(5))
                        .unwrap();
                    applied.store(true, std::sync::atomic::Ordering::Relaxed);
                    Ok(PlanReply::Redeemed("Reset credit applied.".into()))
                } else if applied.load(std::sync::atomic::Ordering::Relaxed) {
                    Ok(PlanReply::Reading(reading("Work.A", 0, None)))
                } else {
                    Ok(PlanReply::Reading(reading(
                        "Work.A",
                        25,
                        Some("offer".into()),
                    )))
                }
            },
        );
        let mut view = usage_panel();
        open_usage(&mut view, Instant::now(), vec![plan]);
        let rest = wait_for_usage(&mut view);
        assert_eq!(calls.try_recv().unwrap(), None);
        assert_eq!(
            &rest[11..],
            [
                "  openai subscription · Work.A",
                &format!("  {WINDOW}"),
                &format!("    1. {CREDIT}"),
                "",
                "  ←/→ to switch · r to redeem a reset credit · Esc to close"
            ]
        );
        usage_key(&mut view, Key::Char('r'));
        let pick = panel_content(&view);
        assert_eq!(
            &pick[1..],
            [
                "  Plan usage",
                "  openai subscription · Work.A",
                &format!("  ❯ 1. {CREDIT}"),
                "",
                "  Enter to redeem · Esc to go back"
            ]
        );
        usage_key(&mut view, Key::Enter);
        assert_eq!(
            &panel_content(&view)[4..],
            [
                "  Redeem this reset credit for Work.A? It cannot be undone.",
                "",
                "  Enter to confirm · Esc to go back"
            ]
        );
        usage_key(&mut view, Key::Esc);
        assert_eq!(panel_content(&view), pick);
        usage_key(&mut view, Key::Esc);
        assert_eq!(panel_content(&view), rest);
        assert!(calls.try_recv().is_err());
        for key in [Key::Char('r'), Key::Char('1'), Key::Enter, Key::Enter] {
            usage_key(&mut view, key);
        }
        assert_eq!(
            calls
                .recv_timeout(Duration::from_secs(5))
                .unwrap()
                .as_deref(),
            Some("offer")
        );
        for key in [Key::Char('r'), Key::Enter, Key::Enter] {
            usage_key(&mut view, key);
        }
        assert_eq!(
            &panel_content(&view)[1..],
            [
                "  Plan usage",
                "  openai subscription · Work.A",
                "    redeeming…",
                "",
                "  Esc to go back"
            ]
        );
        usage_key(&mut view, Key::Esc);
        assert!(view.usage_open());
        release.send(()).unwrap();
        let done = wait_for_usage(&mut view);
        assert_eq!(calls.try_recv().unwrap(), None);
        assert!(calls.try_recv().is_err());
        assert_eq!(
            &done[12..],
            [
                "  Primary · 0% used",
                "    Reset credit applied.",
                "",
                "  ←/→ to switch · r to refresh · Esc to close"
            ]
        );
        usage_key(&mut view, Key::Char('r'));
        assert_eq!(wait_for_usage(&mut view), done);
        assert_eq!(calls.try_recv().unwrap(), None);
    }

    #[test]
    fn plan_usage_selects_across_accounts_and_preserves_a_redeem_error() {
        let mut view = usage_panel();
        let plans = ["Home", "Work.B"].map(|label| {
            PlanUsage::start(
                AccountUsage::new("openai", label, false),
                move |choice, _| {
                    if let Some(choice) = choice {
                        assert_eq!(choice, "Work.B-offer");
                        return Err("Cannot verify reset credit.".into());
                    }
                    Ok(PlanReply::Reading(reading(
                        label,
                        50,
                        Some(format!("{label}-offer")),
                    )))
                },
            )
        });
        open_usage(&mut view, Instant::now(), plans.into());
        wait_for_usage(&mut view);
        usage_key(&mut view, Key::Char('r'));
        for (key, number) in [(Key::Down, 2), (Key::Up, 1), (Key::Char('2'), 2)] {
            usage_key(&mut view, key);
            assert!(view
                .panel(120)
                .unwrap()
                .iter()
                .any(|line| line.starts_with(&format!("  ❯ {number}."))));
        }
        usage_key(&mut view, Key::Enter);
        assert!(view
            .panel(120)
            .unwrap()
            .iter()
            .any(|line| line.contains("for Work.B?")));
        usage_key(&mut view, Key::Enter);
        assert!(wait_for_usage(&mut view).contains(&"    Cannot verify reset credit.".into()));
    }

    #[test]
    fn plan_usage_keeps_saved_windows_on_failure() {
        for stale in [false, true] {
            let saved = AccountUsage::new("openai", "Work.A", true).with_row(&serde_json::json!({
                "at": std::time::UNIX_EPOCH.elapsed().unwrap().as_secs(),
                "session":{"used":25}, "stale":stale, "credits":{"has_credits":true,"unlimited":true},
                "additional":[{"name":"Fast requests","session":{"used":10}}]
            }));
            let mut plan = PlanUsage::start(saved, |_, _| Err("private error".into()));
            let now = Instant::now();
            while !plan.poll() {
                assert!(now.elapsed() < Duration::from_secs(5));
                thread::yield_now();
            }
            assert_eq!(
                render_account_usage(&plan.account, false),
                [
                    "openai subscription · Work.A",
                    "Last usage (stale)",
                    "Primary · 25% used",
                    "Fast requests primary · 10% used",
                    "Credits: unlimited"
                ]
            );
        }
    }

    #[test]
    fn plan_usage_draws_saved_windows_before_fresh_answers_and_hides_errors() {
        let mut view = usage_panel();
        let now = Instant::now();
        let first = PlanUsage::start(reading("Work.A", 10, None), |_, _| {
            Ok(PlanReply::Reading(
                AccountUsage::new("openai", "Work.A", true).with_row(&serde_json::json!({
                    "at": std::time::UNIX_EPOCH.elapsed().unwrap().as_secs(),
                    "plan":"plus", "session":{"used":25}, "weekly":{"used":40},
                    "additional":[{"name":"Fast requests","session":{"used":10}}],
                    "credits":{"has_credits":true,"balance":"12.50"}
                })),
            ))
        });
        let second = PlanUsage::start(AccountUsage::new("antigravity", "home", false), |_, _| {
            Err("private error".into())
        });
        open_usage(&mut view, now, vec![first, second]);
        let mut transcript = Vec::new();
        let mut queue = Default::default();
        view.poll(now, &mut transcript, &mut queue, false);
        let initial = view.panel(120).unwrap();
        assert!(initial.iter().any(|row| row.contains("10% used")));
        assert!(initial.iter().any(|row| row.contains("loading…")));
        assert!(view.deadline(now).is_some());
        view.drawn();
        while view.deadline(now).is_some() {
            assert!(now.elapsed() < Duration::from_secs(5));
            view.poll(now, &mut transcript, &mut queue, false);
            thread::yield_now();
        }
        let rows = panel_content(&view);
        assert_eq!(
            &rows[10..],
            [
                "",
                "  openai subscription · Work.A · plus",
                "  Primary · 25% used",
                "  Secondary · 40% used",
                "  Fast requests primary · 10% used",
                "  Credits: 12.50",
                "",
                "  antigravity subscription · home",
                "  unavailable",
                "",
                "  ←/→ to switch · r to refresh · Esc to close",
            ]
        );
        assert!(view.panel(32).unwrap()[10..]
            .iter()
            .all(|row| wrap::cells(row) <= 32));
        assert!(transcript.is_empty());
    }

    #[test]
    fn usage_tabs_redraw_independently_and_scroll_while_an_account_is_pending() {
        let mut view = usage_panel();
        let now = Instant::now();
        let snapshot = view.status_snapshot(std::path::Path::new("."), "", None, now);
        let first = || {
            PlanUsage::start(AccountUsage::new("openai", "Home", false), |_, _| {
                Ok(PlanReply::Reading(reading("Home", 15, None)))
            })
        };
        let (release, wait) = mpsc::channel();
        let wait = Mutex::new(wait);
        let second = PlanUsage::start(AccountUsage::new("openai", "Work", true), move |_, _| {
            wait.lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5))
                .unwrap();
            Ok(PlanReply::Reading(reading("Work", 32, None)))
        });
        view.open_status(snapshot.clone(), Tab::Status, vec![first(), second], false);
        usage_key(&mut view, Key::Right);
        usage_key(&mut view, Key::Tab);
        while !panel_content(&view)
            .iter()
            .any(|row| row.contains("15% used"))
        {
            assert!(now.elapsed() < Duration::from_secs(5));
            view.poll(now, &mut Vec::new(), &mut Default::default(), false);
            thread::yield_now();
        }
        assert!(panel_content(&view).contains(&"  loading…".into()));
        let top = view.panel_at(120, 12).unwrap();
        for _ in 0..20 {
            usage_key(&mut view, Key::Down);
        }
        let bottom = view.panel_at(120, 12).unwrap();
        assert_eq!(top[1], bottom[1]);
        assert!(bottom.contains(&"  loading…".into()));
        usage_key(&mut view, Key::Left);
        assert!(!view.usage_open());
        release.send(()).unwrap();
        usage_key(&mut view, Key::Right);
        let from_status = wait_for_usage(&mut view);
        assert!(from_status.contains(&"  Primary · 32% used".into()));
        usage_key(&mut view, Key::Esc);
        assert!(!view.modal());

        let second = PlanUsage::start(AccountUsage::new("openai", "Work", true), |_, _| {
            Ok(PlanReply::Reading(reading("Work", 32, None)))
        });
        view.open_status(snapshot, Tab::Usage, vec![first(), second], false);
        assert_eq!(wait_for_usage(&mut view), from_status);
    }

    #[test]
    fn plan_usage_escape_interrupts_and_a_late_result_cannot_reach_a_reopened_panel() {
        let mut view = usage_panel();
        let (started, stop) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        let (finished, done) = mpsc::channel();
        let wait = Mutex::new(wait);
        let plan = PlanUsage::start(
            AccountUsage::new("anthropic", "home", true),
            move |_, interrupt| {
                started.send(interrupt.clone()).unwrap();
                wait.lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap();
                finished.send(()).unwrap();
                Ok(PlanReply::Reading(AccountUsage::new(
                    "anthropic",
                    "home",
                    true,
                )))
            },
        );
        let now = Instant::now();
        open_usage(&mut view, now, vec![plan]);
        view.drawn();
        let interrupt = stop.recv_timeout(Duration::from_secs(5)).unwrap();
        let mut transcript = Vec::new();
        let mut queue = Default::default();
        view.key(
            Key::Esc,
            Instant::now(),
            (120, 40),
            &mut transcript,
            &mut queue,
            &mut Default::default(),
        );
        assert!(!view.modal());
        assert!(interrupt.is_set());
        view.show_usage(
            view.status_snapshot(std::path::Path::new("."), "", None, now),
            true,
        );
        view.drawn();
        let before = view.panel(120);
        release.send(()).unwrap();
        done.recv_timeout(Duration::from_secs(5)).unwrap();
        view.poll(now, &mut transcript, &mut queue, false);
        assert_eq!(view.panel(120), before);
        assert!(transcript.is_empty());
    }

    #[test]
    fn waiting_q_slash_counted_model_row() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/sessions/waiting-prompts-120x40.json"
        ))
        .unwrap();
        let case = fixture["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["id"] == "q-slash")
            .unwrap();
        let mut usage = SessionUsage::new();
        usage.models.insert(
            "claude-haiku-5-5".into(),
            turn::Usage {
                input_tokens: 12,
                output_tokens: 5,
                ..Default::default()
            },
        );
        for rows in [&case["held"], &case["steps"][0]["rows"]] {
            let measured = rows["11"].as_str().unwrap();
            assert_eq!(
                usage.rows(Instant::now())[6],
                measured.replace("($0.0000)", "(cost unavailable)")
            );
        }
    }

    /// eti: the totals are the last reply's context, its input counted with both cache counts.
    #[test]
    fn status_context_window_is_the_last_reply() {
        let mut view = usage_panel();
        for (input, output, created, read) in [(10, 4, 30, 0), (7, 9, 20, 100)] {
            view.usage.add(ReplyUsage {
                model: "claude-opus-5-5".into(),
                tokens: turn::Usage {
                    input_tokens: input,
                    output_tokens: output,
                    cache_creation_input_tokens: created,
                    cache_read_input_tokens: read,
                    ..Default::default()
                },
                elapsed: Duration::ZERO,
            });
        }
        let window = &view.status_input()["context_window"];
        assert_eq!(window["total_input_tokens"], 127);
        assert_eq!(window["total_output_tokens"], 9);
        assert_eq!(
            window["current_usage"],
            serde_json::json!({"input_tokens":7,"output_tokens":9,
                "cache_creation_input_tokens":20,"cache_read_input_tokens":100})
        );
    }

    /// Mws: the share counts the input with both cache counts and leaves the output out.
    #[test]
    fn status_context_share_leaves_out_the_output() {
        let last = |input, output, created, read| turn::ContextUsage {
            input_tokens: input,
            output_tokens: output,
            cache_creation_input_tokens: created,
            cache_read_input_tokens: read,
        };
        let share = |usage, size| {
            let window = super::usage::context_window(Some(usage), Some(size));
            (
                window["used_percentage"].clone(),
                window["remaining_percentage"].clone(),
            )
        };
        assert_eq!(share(last(7, 9, 20, 100), 1000), (13.into(), 87.into()));
        assert_eq!(share(last(0, 0, 0, 0), 1000), (0.into(), 100.into()));
        assert_eq!(share(last(900, 500, 0, 0), 1000), (90.into(), 10.into()));
    }

    /// A Bash prompt for `command` offering `offer`, with `focus` on a choice from 0.
    fn prompt(command: &str, offer: Offer, focus: usize) -> Prompt {
        let input = serde_json::json!({
            "command": command,
            "description": "Run the long probe command"
        });
        let serde_json::Value::Object(input) = input else {
            unreachable!()
        };
        let (reply, _) = mpsc::channel();
        Prompt {
            mcp: None,
            search: None,
            call: ToolUse {
                id: "t1".into(),
                name: "Bash".into(),
                input,
            },
            question: Question {
                mode_revision: 0,
                ask: Ask::Rule,
                offer,
                change: None,
                workflow: None,
            },
            file: String::new(),
            hunks: Vec::new(),
            focus,
            past: 0,
            drawn: true,
            description_expanded: false,
            amend: [None, None],
            workflow: None,
            reply,
        }
    }

    fn check_mcp_frame(width: u16, height: u16) {
        let stem = format!("Run{}", "x".repeat(291));
        let server = tools::mcp::Server {
            name: format!("Srv{}END", "s".repeat(294)),
            source: "dynamic",
            display_name: None,
            instructions: None,
            tools: ["ABC123", "DEF456", "GHI789"]
                .map(|end| tools::mcp::Tool {
                    name: format!("{stem}{end}"),
                    title: (end == "GHI789").then(|| "Friendly".into()),
                    description: Some("d".repeat(400)),
                    input_schema: Default::default(),
                })
                .into(),
        };
        let mut inventory = McpTool::inventory(std::slice::from_ref(&server), &Places::default());
        for tool in &server.tools {
            let name = server.full_name(tool);
            let raw = &tool.name;
            let mut prompt = prompt(raw, Offer::Rule(Rule::parse(&name).unwrap()), 0);
            prompt.question.ask = Ask::Mcp;
            prompt.call.name = name.clone();
            prompt.mcp = inventory.remove(&name);
            for focus in [0, 1, 2] {
                prompt.focus = focus;
                let frame = view::Frame {
                    panel: Some(permission_rows(&prompt, width.into(), height.into())),
                    panel_cursor: prompt_cursor(&prompt, width.into(), height.into()),
                    ..Default::default()
                };
                let (rows, inverse) = view::tests::drawn(&frame, width, height);
                let text = rows.join("\n");
                let identifies = |row: &str| {
                    row.contains("Srv")
                        && row.contains("END — Run")
                        && row.contains(&raw[294..])
                        && row.matches('…').count() >= 2
                };
                assert!(
                    rows.iter()
                        .any(|row| identifies(row) && row.ends_with(": (MCP)")),
                    "{text}"
                );
                let save = text
                    .split_once("2. Yes, and don't ask again")
                    .unwrap()
                    .1
                    .split_once("3. No")
                    .unwrap()
                    .0;
                assert!(identifies(save) && !save.contains("Friendly"), "{text}");
                if tool.title.is_some() {
                    assert!(text.contains("Friendly"), "{text}");
                }
                if focus == 2 {
                    assert_eq!(inverse.len(), 1, "{text}");
                }
                for part in [
                    "Do you want to proceed?",
                    "1. Yes",
                    "2. Yes, and don't ask again",
                    "3. No",
                    prompt.hint(),
                ] {
                    assert!(text.contains(part), "missing {part} in {text}");
                }
                prompt.amend = [0, 1].map(|_| {
                    Some(Amend {
                        words: raw.clone(),
                        at: raw.len(),
                    })
                });
            }
        }
    }

    #[test]
    fn mcp_titled_tool_keeps_its_name() {
        let server = tools::mcp::Server {
            name: "Srv-long-END".into(),
            source: "dynamic",
            display_name: None,
            instructions: None,
            tools: vec![tools::mcp::Tool {
                name: "get.file-123".into(),
                title: Some("Friendly".into()),
                description: None,
                input_schema: Default::default(),
            }],
        };
        let name = server.full_name(&server.tools[0]);
        let mut prompt = prompt("", Offer::Rule(Rule::parse(&name).unwrap()), 1);
        prompt.question.ask = Ask::Mcp;
        prompt.mcp = McpTool::inventory(&[server], &Places::default()).remove(&name);
        prompt.call.name = name;
        let rows = permission_rows(&prompt, 120, 40);
        assert!(rows.iter().any(|row| row
            .contains("2. Yes, and don't ask again for Srv-long-END — get.file-123 commands")));
        prompt.question.offer = Offer::Nothing;
        let rows = permission_rows(&prompt, 27, 20);
        let heading = rows
            .iter()
            .find_map(|row| row.strip_suffix(": (MCP)"))
            .unwrap();
        let (server, tool) = heading.trim_start().split_once(" — ").unwrap();
        for (label, head, tail) in [(server, "Srv", "END"), (tool, "get", "123")] {
            assert_eq!(wrap::cells(label), 8);
            assert!(
                label.starts_with(head) && label.ends_with(tail),
                "{heading}"
            );
        }
    }

    #[test]
    fn mcp_frame_120x40() {
        check_mcp_frame(120, 40);
    }

    #[test]
    fn mcp_frame_80x24() {
        check_mcp_frame(80, 24);
    }

    #[test]
    fn mcp_frame_40x20() {
        check_mcp_frame(40, 20);
    }

    /// `call` alone in its group.
    fn active<'a>(
        call: &Call,
        now: Instant,
        cancel: &'a Cancel,
        still: bool,
        hosted: bool,
    ) -> Active<'a> {
        let mut counts = grouped::Counts::default();
        counts.add(call.counted().iter());
        Active {
            now,
            width: 120,
            cancel,
            batch: false,
            still,
            hosted,
            counts,
            begun: false,
            thinking: None,
        }
    }

    #[test]
    fn mcp_call_time_excludes_permission_wait() {
        let start = Instant::now();
        let mut call = Call::streaming("mcp__probe__echo".into(), start, &McpTools::new());
        call.server = Some("probe".into());
        call.phase = Phase::Asking;
        let row = |call: &Call, seconds| {
            let now = start + Duration::from_secs(seconds);
            call.rows(active(call, now, &Cancel::default(), false, false))[0].replacen('●', " ", 1)
        };
        assert_eq!(row(&call, 1), "  Calling probe…");
        assert_eq!(row(&call, 12), "  Calling probe…");
        call.begin_execution(start + Duration::from_secs(12));
        assert_eq!(row(&call, 12), "  Calling probe…");
        assert_eq!(row(&call, 24), "  Calling probe · 12s…");
    }

    /// A background Session has no headline, while its call waits or runs: its only classifier
    /// surface is `bg` (chunk-zq5ajjkk.js `zhc`, `Ghc`), so the active group shows its count and
    /// then its time (chunk-d6s07s7y.js `dR`, no `Wf`; bg-worktree-permission.json attach row 8:
    /// '{blinkGlyph} Running 1 shell command…'). An interactive Session keeps the description's
    /// -ing form (fixtures/authorization/bash-prompt-deny-120x40.json).
    #[test]
    fn a_hosted_sessions_bash_row_shows_its_count() {
        let start = Instant::now();
        let mut call = Call::streaming("Bash".into(), start, &McpTools::new());
        let input = serde_json::json!({
            "command": "mkdir marker",
            "description": "Create a marker directory"
        });
        let serde_json::Value::Object(input) = input else {
            unreachable!()
        };
        let id = "toolu_c12_bash01";
        let use_ = ToolUse {
            id: id.into(),
            name: "Bash".into(),
            input,
        };
        call.describe(&use_, None);
        let cancel = Cancel::default();
        let row = |call: &Call, hosted| {
            let now = start + Duration::from_secs(3);
            call.rows(active(call, now, &cancel, true, hosted))[0].clone()
        };
        for phase in [Phase::Asking, Phase::Running] {
            call.phase = phase;
            assert_eq!(row(&call, false), "● Creating a marker directory");
            assert_eq!(row(&call, true), "● Running 1 shell command…", "{phase:?}");
        }
        *cancel.foreground() = Some(crate::application::tools::bash::Foreground {
            call: id.to_owned(),
            started: start,
            lines: 0,
            requested: None,
        });
        assert_eq!(row(&call, false), "● Creating a marker directory · 3s");
        assert_eq!(row(&call, true), "● Running 1 shell command · 3s…");
    }

    /// The row and result of a search in the screen-reader mode's detailed transcript.
    fn read_search(tool: &str, content: &str, failed: bool) -> (String, Vec<String>) {
        let mut call = Call::streaming(tool.into(), Instant::now(), &McpTools::new());
        let serde_json::Value::Object(input) = serde_json::json!({"pattern": "*.ts"}) else {
            unreachable!()
        };
        let use_ = ToolUse {
            id: "toolu_search".into(),
            name: tool.into(),
            input,
        };
        call.describe(&use_, None);
        call.flat = true;
        call.failed = failed;
        call.phase = Phase::Ran;
        call.keep_result(content);
        let mut entries = Vec::new();
        call.record_run(&mut entries);
        let [Entry::Group(members)] = &entries[..] else {
            panic!("a search joins a group");
        };
        assert_eq!(members[0].failed, failed);
        members[0].detail.clone().expect("a row to reveal")
    }

    /// Only a command that failed loses its C1 sequences whole; output that starts as an error's
    /// row does stays output (fixtures/terminal/control-characters-120x40.json,
    /// `outputAndFileRows` and `toolErrors`).
    #[test]
    fn output_that_says_error_keeps_the_text_after_a_c1_introducer() {
        let content = "Error: none\nc1csi[a\u{9b}31mb]c1csi";
        for (failed, shown) in [(false, "c1csi[a31mb]c1csi"), (true, "c1csi[ab]c1csi")] {
            let mut call = Call::streaming("Bash".into(), Instant::now(), &McpTools::new());
            call.describe(&prompt("cat x", Offer::Nothing, 0).call, None);
            call.failed = failed;
            call.phase = Phase::Ran;
            call.keep_result(content);
            let mut entries = Vec::new();
            call.record_run(&mut entries);
            let rows = entries[0].transcript_rows(120, true, false);
            assert!(
                rows.iter().any(|row| row.trim_start() == shown),
                "failed {failed}: {rows:#?}"
            );
        }
    }

    /// The screen-reader mode counts the files a Glob found and names each of them, as the
    /// reference does (chunk-d6s07s7y.js, `Mg` and `qd`: `numFiles` over `filenames`): a name in
    /// parentheses is a file, and the notices of a cut and of a timed-out search are none.
    #[test]
    fn a_reader_glob_counts_its_files_without_the_notices() {
        let stopped = "The search stopped before it finished, most likely at its time limit, so \
                       these results are incomplete: more matches may exist. Search a more \
                       specific path or pattern.";
        let cut = "(Showing 100 of 120 matching files; 20 more are not listed. Narrow the \
                   pattern or path to see the rest.)";
        for (content, shown) in [
            ("No files found".to_owned(), vec!["Found 0 files"]),
            ("a.ts".to_owned(), vec!["Found 1 file", "a.ts"]),
            (
                "(shop)/page.ts\na.ts".to_owned(),
                vec!["Found 2 files", "(shop)/page.ts", "a.ts"],
            ),
            (
                format!("a.ts\nb.ts\n{cut}"),
                vec!["Found 2 files", "a.ts", "b.ts"],
            ),
            (
                format!("{stopped}\n\na.ts\nb.ts"),
                vec!["Found 2 files", "a.ts", "b.ts"],
            ),
        ] {
            let (row, result) = read_search("Glob", &content, false);
            assert_eq!(row, "● Search(pattern: \"*.ts\")");
            assert_eq!(result, shown, "{content}");
        }
    }

    /// A failed search keeps its error for the screen-reader mode's detailed transcript, as the
    /// failed Read of screen-reader-details-120x40.json (missing) does.
    #[test]
    fn a_reader_search_that_failed_keeps_its_error() {
        for tool in ["Grep", "Glob"] {
            let error = "<tool_use_error>Directory does not exist: gone.</tool_use_error>";
            let (row, result) = read_search(tool, error, true);
            assert_eq!(row, "● Search(pattern: \"*.ts\")");
            assert_eq!(result, ["Error: Directory does not exist: gone."]);
        }
    }

    fn check_mcp_rows(keys: usize, value_size: usize, description_size: usize) {
        let name = "mcp__probe__echo";
        let mut prompt = prompt("", Offer::Rule(Rule::parse(name).unwrap()), 0);
        prompt.question.ask = Ask::Mcp;
        prompt.call.name = name.into();
        prompt.call.input = (0..keys)
            .map(|i| {
                (
                    format!("key{i}"),
                    serde_json::Value::String("x".repeat(value_size)),
                )
            })
            .collect();
        prompt.mcp = Some(Arc::new(McpTool {
            server: "probe".into(),
            name: "Echo".into(),
            title: None,
            description: "d".repeat(description_size),
            workspace: "workspace".into(),
        }));
        let start = Instant::now();
        let rows = permission_rows(&prompt, 56, 16);
        assert!(rows.len() <= 16, "{} rows", rows.len());
        let text = rows.join("\n");
        for part in [
            "Do you want to proceed?",
            "1. Yes",
            "2. Yes, and don't ask again",
            "3. No",
            prompt.hint(),
        ] {
            assert!(text.contains(part), "{text}");
        }
        // A guard against work that grows faster than the input, not a speed test: a quadratic pass
        // over a 1 MiB description or value takes minutes. One second failed a debug build under the
        // parallel suite's load (1.09 s on 2026-12-20), so the bound leaves room for a busy machine.
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn mcp_many_keys() {
        check_mcp_rows(10_000, 1, 10);
    }

    #[test]
    fn mcp_large_value() {
        check_mcp_rows(1, 1 << 20, 10);
    }

    #[test]
    fn mcp_large_description() {
        check_mcp_rows(1, 1, 1 << 20);
    }

    /// The rule '{w1} {w2} *' of prompt-choice-wrap-120x40-80x24.json, its words `w1` and `w2`
    /// characters long.
    fn rule(w1: usize, w2: usize) -> (String, String, Offer) {
        let w1 = format!("c08wrap-{}", "a".repeat(w1 - 8));
        let w2 = format!("sub-{}", "b".repeat(w2 - 4));
        let rule = Rule::parse(&format!("Bash({w1} {w2} *)")).unwrap();
        (w1, w2, Offer::Rule(rule))
    }

    /// The rows of choice 2, from its first row to the row before choice 3, and the cursor cell
    /// as a row counted from choice 2's first and a column, on a screen 40 rows high.
    fn second_choice(prompt: &Prompt, width: usize) -> (Vec<String>, Option<(usize, usize)>) {
        let rows = permission_rows(prompt, width, 40);
        let first = rows
            .iter()
            .position(|row| row.starts_with("   2. ") || row.starts_with(" ❯ 2. "))
            .unwrap();
        let last = rows.iter().position(|row| row.contains("3. ")).unwrap();
        let cursor = prompt_cursor(prompt, width, 40).map(|(row, column)| (row - first, column));
        (rows[first..last].to_vec(), cursor)
    }

    /// fixtures/authorization/prompt-choice-wrap-120x40-80x24.json, the rule cases: unfocused,
    /// the label wraps at words in the label column six cells in; focused, the rule is an input
    /// laid out from column 36 to the edge, wrapped there with its cursor cell after the text, a
    /// word longer than the column broken at its edge, and a text that exactly fills the column
    /// kept to one row ending in '…' with no cursor cell.
    #[test]
    fn the_rule_choice_wraps_as_a_label_and_as_an_input() {
        let label = "2. Yes, and don\u{2019}t ask again for:";
        let pad = " ".repeat(36);
        // rule83 at 120x40: one row either way; the cursor cell is the last column.
        let (w1, w2, offer) = rule(40, 40);
        let (rows, cursor) = second_choice(&prompt("x", offer.clone(), 0), 120);
        assert_eq!(rows, [format!("   {label} {w1} {w2} *")]);
        assert_eq!(cursor, None);
        let (rows, cursor) = second_choice(&prompt("x", offer, 1), 120);
        assert_eq!(rows, [format!(" ❯ {label} {w1} {w2} *")]);
        assert_eq!(cursor, Some((0, 119)));
        // rule84: two rows unfocused; focused it exactly fills the input's column.
        let (w1, w2, offer) = rule(40, 41);
        let (rows, _) = second_choice(&prompt("x", offer.clone(), 0), 120);
        assert_eq!(
            rows,
            [format!("   {label} {w1} {w2}"), "      *".to_owned()]
        );
        let (rows, cursor) = second_choice(&prompt("x", offer, 1), 120);
        assert_eq!(rows, [format!(" ❯ {label} {w1} {w2} …")]);
        assert_eq!(cursor, None);
        // rule85: the input wraps '*' to column 36 of a second row.
        let (w1, w2, offer) = rule(41, 41);
        let (rows, cursor) = second_choice(&prompt("x", offer, 1), 120);
        assert_eq!(rows, [format!(" ❯ {label} {w1} {w2}"), format!("{pad}*")]);
        assert_eq!(cursor, Some((1, 37)));
        // rule100 at 120 columns.
        let (w1, w2, offer) = rule(48, 49);
        let (rows, _) = second_choice(&prompt("x", offer.clone(), 0), 120);
        assert_eq!(rows, [format!("   {label} {w1}"), format!("      {w2} *")]);
        let (rows, cursor) = second_choice(&prompt("x", offer.clone(), 1), 120);
        assert_eq!(rows, [format!(" ❯ {label} {w1}"), format!("{pad}{w2} *")]);
        assert_eq!(cursor, Some((1, 87)));
        // rule100 at 80 columns: words alone on their rows unfocused; focused, the 44-cell column
        // breaks each word too long for it at its edge.
        let (rows, _) = second_choice(&prompt("x", offer.clone(), 0), 80);
        assert_eq!(
            rows,
            [
                format!("   {label}"),
                format!("      {w1}"),
                format!("      {w2} *")
            ]
        );
        let (rows, cursor) = second_choice(&prompt("x", offer, 1), 80);
        assert_eq!(
            rows,
            [
                format!(" ❯ {label} c08wrap-{}", "a".repeat(36)),
                format!("{pad}{} sub-{}", "a".repeat(4), "b".repeat(35)),
                format!("{pad}{} *", "b".repeat(10)),
            ]
        );
        assert_eq!(cursor, Some((2, 48)));
        // rule44 at 80 columns.
        let (w1, w2, offer) = rule(20, 21);
        let (rows, _) = second_choice(&prompt("x", offer.clone(), 0), 80);
        assert_eq!(
            rows,
            [format!("   {label} {w1} {w2}"), "      *".to_owned()]
        );
        let (rows, cursor) = second_choice(&prompt("x", offer, 1), 80);
        assert_eq!(rows, [format!(" ❯ {label} {w1} {w2} …")]);
        assert_eq!(cursor, None);
    }

    /// The same fixture's folder cases: a folder longer than the label column starts on the
    /// label's first row and breaks at its edge; at 80 columns the label wraps at words around
    /// the folder (bash80-L30, -L36 and -L44). The folder choice is not an input: no cursor.
    #[test]
    fn the_folder_choice_wraps_at_words_and_breaks_a_long_folder() {
        let label = "2. Yes, and always allow access to";
        let folder = PathBuf::from(format!(r"D:\{}\ws\{}", "p".repeat(27), "d".repeat(80)));
        let text = folder.display().to_string();
        assert_eq!(text.chars().count(), 114);
        let offer = Offer::Directory(folder);
        let (rows, cursor) = second_choice(&prompt("mkdir -p x", offer, 1), 120);
        assert_eq!(
            rows,
            [
                format!(" ❯ {label} {}", &text[..81]),
                format!("      {} from this project", &text[81..]),
            ]
        );
        assert_eq!(cursor, None);
        for (root, rows) in [
            (30, vec![" from", "      this project"]),
            (36, vec!["", "      from this project"]),
        ] {
            let ws = format!(r"D:\{}\ws", "p".repeat(root - 3));
            let offer = Offer::Directory(PathBuf::from(&ws));
            let (shown, _) = second_choice(&prompt("mkdir marker", offer, 0), 80);
            assert_eq!(
                shown,
                [format!("   {label} {ws}{}", rows[0]), rows[1].to_owned()]
            );
        }
        let ws = format!(r"D:\{}\ws", "p".repeat(41));
        let offer = Offer::Directory(PathBuf::from(&ws));
        let (shown, _) = second_choice(&prompt("mkdir marker", offer, 0), 80);
        assert_eq!(
            shown,
            [
                format!("   {label}"),
                format!("      {ws} from this project")
            ]
        );
    }

    #[test]
    fn bash_command_rows_follow_the_recorded_gutter() {
        assert_eq!(command_rows("mkdir marker", 120), [" mkdir marker"]);
        let ascii50 = format!("mkdir {}", "x".repeat(44));
        assert_eq!(command_rows(&ascii50, 120), [format!(" {ascii50}")]);
        let ascii89 = format!("mkdir {}", "x".repeat(83));
        assert_eq!(command_rows(&ascii89, 120), [format!(" │ {ascii89}")]);
        let wide50 = format!("mkdir {}", "界".repeat(44));
        assert_eq!(command_rows(&wide50, 120), [format!(" │ {wide50}")]);
        let ascii131 = format!("mkdir {}", "x".repeat(125));
        assert_eq!(
            command_rows(&ascii131, 120),
            [
                format!(" │ mkdir {}", "x".repeat(110)),
                format!(" │ {}", "x".repeat(15))
            ]
        );
        assert_eq!(
            command_rows("mkdir marker\nmkdir other", 120),
            [" │ mkdir marker", " │ mkdir other"]
        );
    }
}
