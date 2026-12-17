//! The hooks of the shell's Turns: print mode's command hooks with the shell's Session
//! in their input (ADR 0052;
//! fixtures/extensions/pretooluse-refusal-and-hooks-panel-120x40.json, launch hk-tty), and the
//! reason row of a call a rule or a hook denied.

use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex};

use regex::Regex;

use super::menu;
use crate::adapters::output::{history, journal};
use crate::application::hooks::{self, Hook, Input, Progress, PromptHooks};
use crate::application::retry::Interrupt;
use crate::application::tools::{self, Actions, Answer, Cancel, Effects, RunningShell};
use crate::domain::action::ToolUse;
use crate::domain::permission::Mode;
use crate::domain::session::Message;
use crate::domain::turn::{Reply, TurnError};

/// The hooks read at launch, shared with the thread that runs a Turn, and what their input
/// names of the Session: the profile folder, the Workspace folder and the Session's ID.
pub struct ToolHooks {
    commands: Arc<Mutex<dyn PromptHooks + Send>>,
    profile: PathBuf,
    workspace: PathBuf,
    session: String,
    told: Arc<Mutex<Told>>,
}

/// What keeps a configured hook from running: every notice the hooks gave since the launch,
/// and those the Session under way has still to be told. The hooks give each once; a new
/// Session, whose transcript starts without them, is told again at its first tool call.
#[derive(Default)]
struct Told {
    known: Vec<String>,
    due: Vec<String>,
    /// The first accepted prompt carries the SessionStart output.
    context: Option<Message>,
}

impl ToolHooks {
    pub fn new(
        commands: impl PromptHooks + Send + 'static,
        profile: PathBuf,
        workspace: PathBuf,
        session: &str,
    ) -> Self {
        Self {
            commands: Arc::new(Mutex::new(commands)),
            profile,
            workspace,
            session: session.to_owned(),
            told: Arc::default(),
        }
    }

    /// Names the Session the next Turns belong to. Another Session than before is told again
    /// what keeps a configured hook from running.
    pub(super) fn set_session(&mut self, id: &str) {
        if self.session != id {
            let mut told = self
                .told
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            told.due = told.known.clone();
        }
        self.session = id.to_owned();
    }

    /// The hooks of one Turn: every hook of the Turn gets the same fresh prompt ID, the
    /// Session's `transcript`, or where its journal would be when it keeps none, and the
    /// `effort` level in force for the Turn's Model, `medium` when none is set.
    pub(super) fn turn(&self, transcript: Option<PathBuf>, effort: Option<String>) -> Turn {
        Turn {
            commands: self.commands.clone(),
            told: self.told.clone(),
            transcript: transcript
                .unwrap_or_else(|| journal::path(&self.profile, &self.workspace, &self.session)),
            profile: self.profile.clone(),
            cwd: self.workspace.clone(),
            session: self.session.clone(),
            prompt_id: history::new_session_id(),
            effort: effort.unwrap_or_else(|| "medium".into()),
        }
    }
}

pub(super) struct Turn {
    commands: Arc<Mutex<dyn PromptHooks + Send>>,
    told: Arc<Mutex<Told>>,
    transcript: PathBuf,
    profile: PathBuf,
    cwd: PathBuf,
    session: String,
    prompt_id: String,
    effort: String,
}

impl Turn {
    pub(super) fn session_start(&self, hook: Hook<'_>, notice: &mut dyn FnMut(String)) {
        let context = self
            .run(hook, &Interrupt::default(), notice)
            .ok()
            .and_then(|response| hooks::context_message(response, hook));
        self.told.lock().unwrap_or_else(|p| p.into_inner()).context = context;
    }

    pub(super) fn submit(
        &self,
        prompt: &str,
        mode: Mode,
        interrupt: &Interrupt,
        notice: &mut dyn FnMut(String),
    ) -> Result<Vec<Message>, String> {
        let hook = Hook::UserPromptSubmit {
            prompt_id: &self.prompt_id,
            mode,
            prompt,
        };
        let response = self.run(hook, interrupt, notice).map_err(|block| {
            let reason = block.stderr.trim();
            if reason.is_empty() {
                "UserPromptSubmit hook blocked the prompt.".into()
            } else {
                format!("UserPromptSubmit hook error: {reason}")
            }
        })?;
        let mut session = self.told.lock().unwrap_or_else(|p| p.into_inner());
        Ok(session
            .context
            .take()
            .into_iter()
            .chain(hooks::context_message(response, hook))
            .collect())
    }

    fn stop(
        &self,
        mode: Mode,
        active: bool,
        reply: &str,
        background: &[RunningShell],
        interrupt: &Interrupt,
        notice: &mut dyn FnMut(String),
    ) -> Vec<String> {
        let hook = Hook::Stop {
            prompt_id: &self.prompt_id,
            mode,
            effort: &self.effort,
            active,
            reply,
            background,
        };
        self.run(hook, interrupt, notice)
            .map_or_else(|_| Vec::new(), |response| response.blocks)
    }

    /// Runs the PreToolUse hooks of `call` and prepares the hooks for its end, until
    /// `interrupt` stops them. Nothing of a hook's progress is drawn; `notice` gets what keeps
    /// a configured hook from running, once per Session.
    pub(super) fn before(
        &self,
        call: &ToolUse,
        mode: Mode,
        child: bool,
        interrupt: &Interrupt,
        notice: &mut dyn FnMut(String),
    ) -> Option<hooks::ToolHooks> {
        let hook = Hook::PreToolUse {
            prompt_id: &self.prompt_id,
            mode,
            effort: &self.effort,
            call,
            child,
        };
        self.run(hook, interrupt, notice).ok()?.verdict
    }

    fn run(
        &self,
        hook: Hook<'_>,
        interrupt: &Interrupt,
        notice: &mut dyn FnMut(String),
    ) -> Result<hooks::Responses, hooks::Blocked> {
        let input = Input {
            session_id: &self.session,
            transcript_path: &self.transcript,
            cwd: &self.cwd,
            profile: &self.profile,
            hook,
        };
        let told = || {
            self.told
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        };
        let due = std::mem::take(&mut told().due);
        due.into_iter().for_each(&mut *notice);
        let mut report = |progress: Progress<'_>| {
            if let Some(text) = progress.not_run() {
                told().known.push(text.clone());
                notice(text);
            }
        };
        let mut commands = self
            .commands
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        commands.run(&input, interrupt, &mut report)
    }
}

/// Only a user Turn runs Stop. As in print mode, a block adds the reminder to
/// the journal and continues with the same prompt ID and accumulated usage.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_turn<E: Effects>(
    actions: &mut Actions<E>,
    messages: &mut Vec<Message>,
    send: &mut dyn FnMut(tools::TurnRequest<'_>) -> Result<Reply, TurnError>,
    ask: &mut dyn FnMut(&ToolUse, tools::Inquiry<'_>) -> Answer,
    observe: &mut dyn FnMut(tools::Step<'_>, hooks::Meta),
    cancel: &Cancel,
    record: &mut tools::RecordMessage<'_>,
    hooks: Option<&Turn>,
    submitted: bool,
    notice: &mut dyn FnMut(String),
) -> Result<tools::Turn, TurnError> {
    let prompted = messages.len();
    let cap = super::super::stop_block_cap();
    let mut blocked = hooks::StopBlocks::default();
    let mut total: Option<Reply> = None;
    let mut denials = Vec::new();
    // Drop launches from an unfinished Turn only once, before any Stop continuations.
    actions.agents.discard_launches();
    loop {
        let mut turn = tools::run_with_hooks(
            actions,
            messages,
            send,
            ask,
            observe,
            cancel,
            record,
            &mut |call, mode, child| hooks?.before(call, mode, child, cancel.hooks(), notice),
        )?;
        let tool_round = turn.reply.requests > 1;
        if let Some(previous) = total.take() {
            turn.reply = previous.followed_by(turn.reply);
        }
        let blocks = match hooks {
            Some(hooks) if submitted && !turn.stopped && !cancel.stopped() => {
                actions.take_up_ends();
                hooks.stop(
                    actions.mode(),
                    blocked.active(),
                    &turn.reply.text,
                    &actions.shells().cloned().collect::<Vec<_>>(),
                    cancel.hooks(),
                    notice,
                )
            }
            _ => Vec::new(),
        };
        if !blocks.is_empty() {
            for block in &blocks {
                notice(hooks::stop_feedback(block));
            }
            let reminder = hooks::stop_reminder(&blocks);
            record(&reminder, None).map_err(|why| {
                TurnError::Failed(format!("the Session could not be recorded: {why}"))
            })?;
            turn.messages.push(reminder);
            if let Some(warning) = blocked.blocked(tool_round, cap) {
                notice(warning);
            } else {
                messages.extend(turn.messages);
                denials.extend(turn.denials);
                total = Some(turn.reply);
                continue;
            }
        }
        if blocked.active() {
            messages.extend(turn.messages);
            turn.messages = messages.split_off(prompted);
            denials.append(&mut turn.denials);
            turn.denials = denials;
        }
        return Ok(turn);
    }
}

/// How many UTF-16 units and how many columns a reason keeps.
const REASON_UNITS: usize = 800;
const REASON_COLUMNS: usize = 200;

/// The reason a refused call's row gives, from its result `content`, as the comparator derives
/// it (static reading of its bundle: `tp` in chunk-d6s07s7y.js, the expression `hsd` in
/// chunk-apeq4vjx.js, `Xa` in chunk-xprtf9ga.js): the trimmed result without the bracketed
/// command a hook's error names, when text follows it and no later bracket ends in a colon; its
/// first line; without terminal sequences and control characters, each run of white space one
/// space; cut to 800 UTF-16 units and then to 200 columns, the cut ending in '…'. A result
/// that leaves nothing gives no reason (fixtures/extensions/
/// pretooluse-refusal-and-hooks-panel-120x40.json, row 11).
pub(super) fn reason(content: &str) -> Option<String> {
    static COMMAND: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(PreToolUse:\S+ hook error: )\[(?:[^\[\]]|\[[^\[\]]*\])*\]: \s*").unwrap()
    });
    static SEQUENCE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\x1b(?:\[[0-9:;<=>?]*[ -/]*[@-~]|\][^\x07\x1b]*(?:\x07|\x1b\\)?)").unwrap()
    });
    static JOINERS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"[\p{Cf}\p{Zl}\p{Zp}\x{180B}-\x{180D}\x{180F}\x{FE00}-\x{FE0F}\x{E0100}-\x{E01EF}]+",
        )
        .unwrap()
    });
    let trimmed = content.trim();
    let text = match COMMAND.captures(trimmed) {
        Some(found) if !trimmed[found[0].len()..].contains("]: ") => {
            format!("{}{}", &found[1], &trimmed[found[0].len()..])
        }
        _ => trimmed.to_owned(),
    };
    let line = text.split('\n').next().unwrap_or_default();
    let line = SEQUENCE.replace_all(line, "");
    let line = JOINERS.replace_all(&line, " ");
    let plain: String = line
        .chars()
        .filter(|c| !matches!(c, '\0'..='\x08' | '\x0e'..='\x1f' | '\x7f'..='\u{9f}'))
        .collect();
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    if plain.is_empty() {
        return None;
    }
    let mut units = 0;
    let end = plain
        .char_indices()
        .find(|(_, c)| {
            units += c.len_utf16();
            units > REASON_UNITS
        })
        .map_or(plain.len(), |(at, _)| at);
    Some(menu::cut(&plain[..end], REASON_COLUMNS))
}

#[cfg(test)]
mod tests {
    use super::super::wrap;
    use super::*;

    #[test]
    fn reason_drops_the_bracketed_command_of_a_hook_error() {
        for (content, expected) in [
            (
                "PreToolUse:Bash hook error: [python hook.py]: PRE_BLOCK_GAMMA\r\n",
                "PreToolUse:Bash hook error: PRE_BLOCK_GAMMA",
            ),
            (
                "PreToolUse:Bash hook error: [sh -c 'test [a] = [b]']: no",
                "PreToolUse:Bash hook error: no",
            ),
            (
                "PreToolUse:Bash hook error: [guard]: path]: denied",
                "PreToolUse:Bash hook error: [guard]: path]: denied",
            ),
            (
                "PreToolUse:Bash hook error: [guard]: No stderr output",
                "PreToolUse:Bash hook error: No stderr output",
            ),
            (
                "PreToolUse:Bash hook error: [guard]:   ",
                "PreToolUse:Bash hook error: [guard]:",
            ),
            (
                "PreToolUse:Bash hook error: [a [b [c]]]: deep",
                "PreToolUse:Bash hook error: [a [b [c]]]: deep",
            ),
            (
                "PreToolUse:Bash hook error: R1",
                "PreToolUse:Bash hook error: R1",
            ),
            ("Other: [guard]: text", "Other: [guard]: text"),
        ] {
            assert_eq!(reason(content).as_deref(), Some(expected), "{content:?}");
        }
    }

    #[test]
    fn reason_keeps_one_plain_line_within_its_bounds() {
        assert_eq!(
            reason("PreToolUse:Bash hook error: [guard]: first\nsecond").as_deref(),
            Some("PreToolUse:Bash hook error: first")
        );
        assert_eq!(
            reason(" a\x07b \t c\u{200b}d\u{2028}e \x1b[31mred\x1b[0m \x1b]0;title\x07x ")
                .as_deref(),
            Some("ab c d e red x")
        );
        for blank in ["", " \r\n\t ", "\x07", "\u{200b}\n second line only"] {
            assert_eq!(reason(blank), None, "{blank:?}");
        }
        let long = reason(&"x".repeat(300)).unwrap();
        assert_eq!(long, format!("{}…", "x".repeat(199)));
        assert_eq!(wrap::cells(&long), 200);
        assert_eq!(reason(&"x".repeat(200)).unwrap(), "x".repeat(200));
        // 800 UTF-16 units first: 400 characters of two units each, then 200 columns.
        let wide = reason(&"🌙".repeat(500)).unwrap();
        assert_eq!(wide, format!("{}…", "🌙".repeat(99)));
        // A character that would cross the 800th unit is left out whole.
        let mixed = format!("{}{}", "x".repeat(799), "🌙");
        assert_eq!(reason(&mixed).unwrap(), format!("{}…", "x".repeat(199)));
    }
}
