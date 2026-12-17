//! The tool hooks of the shell's Turns: print mode's PreToolUse, PostToolUse and
//! PostToolUseFailure command hooks with the shell's Session in their input (ADR 0052;
//! fixtures/extensions/pretooluse-refusal-and-hooks-panel-120x40.json, launch hk-tty), and the
//! reason row of a call a rule or a hook denied.

use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex};

use regex::Regex;

use super::menu;
use crate::adapters::output::{history, journal};
use crate::application::hooks::{self, Hook, Input, Progress, PromptHooks};
use crate::application::retry::Interrupt;
use crate::domain::action::ToolUse;
use crate::domain::permission::Mode;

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
        let input = Input {
            session_id: &self.session,
            transcript_path: &self.transcript,
            cwd: &self.cwd,
            profile: &self.profile,
            hook: Hook::PreToolUse {
                prompt_id: &self.prompt_id,
                mode,
                effort: &self.effort,
                call,
                child,
            },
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
        commands.run(&input, interrupt, &mut report).ok()?.verdict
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
