//! The hooks of the shell's Turns: print mode's command hooks with the shell's Session
//! in their input (ADR 0052;
//! fixtures/extensions/pretooluse-refusal-and-hooks-panel-120x40.json, launch hk-tty), which the
//! engine's Turn driver runs, and the reason row of a call a rule or a hook denied.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use super::menu;
use crate::adapters::output::{history, journal};
use crate::application::driver::{SessionHooks, SessionStarted, TurnHooks};
use crate::application::hooks::{Hook, PromptHooks};
use crate::application::tools::SharedJudgement;

/// The hooks read at launch, shared with the Turns the engine's Turn driver runs
/// ([`SessionHooks`]), and where a Session that keeps no journal would keep it.
pub struct ToolHooks(SessionHooks);

impl ToolHooks {
    pub fn new(
        commands: impl PromptHooks + Send + 'static,
        profile: PathBuf,
        workspace: PathBuf,
        session: &str,
    ) -> Self {
        Self(SessionHooks::new(commands, profile, workspace, session))
    }

    /// The hooks run where `judgement` says the Session works.
    pub(super) fn following(self, judgement: SharedJudgement) -> Self {
        Self(self.0.following(judgement))
    }

    /// The launch's folder is `workspace` from now on.
    pub(super) fn set_workspace(&mut self, workspace: &Path) {
        self.0.set_workspace(workspace);
    }

    /// Names the Session the next Turns belong to. Another Session than before is told again
    /// what keeps a configured hook from running.
    pub(super) fn set_session(&mut self, id: &str) {
        self.0.set_session(id);
    }

    /// The hooks of one Turn: every hook of the Turn gets the same fresh prompt ID, the
    /// Session's `transcript`, or where its journal would be when it keeps none, and the
    /// `effort` level in force for the Turn's Model, `medium` when none is set.
    pub(super) fn turn(&self, transcript: Option<PathBuf>, effort: Option<String>) -> TurnHooks {
        self.0.turn(
            self.transcript(transcript),
            history::new_session_id(),
            effort,
        )
    }

    /// Runs the SessionStart hooks of `hook`'s source through the Session call, with the
    /// Session's `transcript`, or where its journal would be when it keeps none.
    pub(super) fn session_start(
        &self,
        transcript: Option<PathBuf>,
        hook: Hook<'_>,
    ) -> SessionStarted {
        self.0.session_start(self.transcript(transcript), hook)
    }

    fn transcript(&self, transcript: Option<PathBuf>) -> PathBuf {
        transcript.unwrap_or_else(|| {
            journal::path(self.0.profile(), self.0.workspace(), self.0.session())
        })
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
