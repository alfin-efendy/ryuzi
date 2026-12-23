//! Workflow orchestration (F12 R67, R68, R70; ticket f12-background-and-delegated-work/31):
//! whether workflows are on, the size a written workflow aims for and when a run's size is warned
//! about, the `ultracode` keyword, and the standing instruction of the `ultracode` setting, as
//! the comparator does them (chunk-2d8h3gy6.js, chunk-n6c43ec6.js `ee`, chunk-7efwbsvy.js `uQ`;
//! fixtures/background/workflow-switches-print.json, workflow-size-warning-120x40.json and
//! ultracode-120x40.json). The words the Model is sent are Ryuzi's (ADR 0025, ADR 0079).

use super::action::Content;
use super::retry::js_integer;
use super::session::Message;

/// The Models the `ultracode` setting works on. Only the one the recordings use (the ledger row
/// of R70 names the rest).
const ULTRACODE_MODELS: [&str; 1] = ["claude-opus-5-5"];

/// The agent and token caps of the size warning when nothing else sets them.
const WARNING_AGENTS: u64 = 25;
const WARNING_TOKENS: u64 = 1_500_000;
/// The tokens an agent is projected to use before the run's first agent started.
const PROJECTED_TOKENS: u64 = 70_000;

/// How many prompts pass before the standing instruction is repeated, in short.
const REPEAT_AFTER: usize = 10;

const KEYWORD: &str = "The user wrote the word \"ultracode\", which asks for orchestration on \
                       this turn: use the Workflow tool to carry out this request.";
const FULL: &str = "Ultracode is on for this Session. Use the Workflow tool to orchestrate every \
                    substantive task, at any effort level, and aim for the most thorough and \
                    correct result rather than the cheapest. Answer on your own only when a turn \
                    is conversation or trivial.";
const SPARSE: &str = "Ultracode remains on: orchestrate substantive tasks with the Workflow tool.";
const OFF: &str = "Ultracode is now off. The Workflow tool is used only on the usual request \
                   for it.";

/// The `workflowSizeGuideline` setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Small,
    Medium,
    Large,
    Unrestricted,
}

impl Size {
    pub fn parse(value: &str) -> Option<Size> {
        match value {
            "small" => Some(Size::Small),
            "medium" => Some(Size::Medium),
            "large" => Some(Size::Large),
            "unrestricted" => Some(Size::Unrestricted),
            _ => None,
        }
    }

    /// The size's name and the number of agents a workflow keeps under; none is no limit.
    fn limit(self) -> Option<(&'static str, u64)> {
        match self {
            Size::Small => Some(("small", 5)),
            Size::Medium => Some(("medium", 10)),
            Size::Large => Some(("large", 50)),
            Size::Unrestricted => None,
        }
    }
}

/// What the settings files and `--settings` say of workflows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Settings {
    pub disable_workflows: Option<bool>,
    pub enable_workflows: Option<bool>,
    pub size_guideline: Option<Size>,
    pub keyword_trigger: Option<bool>,
    pub ultracode: Option<bool>,
}

/// The settings and variables in force for a Session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Switches {
    /// Whether the Workflow tool and /workflows are offered.
    pub on: bool,
    /// The configured size guideline; none is the default.
    pub size: Option<Size>,
    keyword_trigger: bool,
    ultracode: bool,
    warning_agents: Option<u64>,
    warning_tokens: Option<u64>,
}

impl Default for Switches {
    fn default() -> Self {
        Switches::new(Settings::default(), |_| None)
    }
}

impl Switches {
    /// RYUZI_DISABLE_WORKFLOWS, RYUZI_WORKFLOWS, RYUZI_WORKFLOW_SIZE_WARNING_AGENTS and
    /// RYUZI_WORKFLOW_SIZE_WARNING_TOKENS, the comparator's CLAUDE_CODE_ variables of those names
    /// (ADR 0004), with `settings`. Any one of the four switches turns workflows off.
    pub fn new(settings: Settings, variable: impl Fn(&str) -> Option<String>) -> Self {
        let word = |name: &str| variable(name).map(|value| value.trim().to_ascii_lowercase());
        let disabled = matches!(
            word("RYUZI_DISABLE_WORKFLOWS").as_deref(),
            Some("1" | "true" | "yes" | "on")
        );
        let refused = matches!(
            word("RYUZI_WORKFLOWS").as_deref(),
            Some("0" | "false" | "no" | "off")
        );
        // As the comparator reads a whole number (chunk-9684av70.js `U.int`).
        let count = |name: &str| {
            word(name)
                .map(|value| js_integer(&value))
                .filter(|value| value.is_finite() && *value >= 1.0)
                .map(|value| value as u64)
        };
        Switches {
            on: !disabled
                && !refused
                && settings.disable_workflows != Some(true)
                && settings.enable_workflows != Some(false),
            size: settings.size_guideline,
            keyword_trigger: settings.keyword_trigger != Some(false),
            ultracode: settings.ultracode == Some(true),
            warning_agents: count("RYUZI_WORKFLOW_SIZE_WARNING_AGENTS"),
            warning_tokens: count("RYUZI_WORKFLOW_SIZE_WARNING_TOKENS"),
        }
    }

    /// What the Workflow tool's description says of the size; none for no guideline.
    pub fn guideline(&self) -> Option<String> {
        let (name, agents) = self.size.unwrap_or(Size::Medium).limit()?;
        let source = match self.size {
            None => "This Session uses the default size guideline for workflows",
            Some(_) => "The user configured a size guideline for workflows",
        };
        let change = match self.size {
            None => " The user can change or remove it with the workflowSizeGuideline setting.",
            Some(_) => "",
        };
        Some(format!(
            "{source}, {name}: keep a workflow under {agents} agents. It is advice, not a limit: \
             follow it unless the user's request calls for another scale.{change}"
        ))
    }

    /// Whether the `ultracode` setting is in force for a request to `model`.
    pub fn ultracode_on(&self, model: &str) -> bool {
        self.on && self.ultracode && ULTRACODE_MODELS.contains(&model)
    }

    /// Whether a run of `scheduled` agents, `started` of which started and used `tokens` so far,
    /// is warned about on a Session of `model`.
    pub fn large(&self, model: &str, (scheduled, started, tokens): (usize, usize, u64)) -> bool {
        if self.ultracode_on(model) {
            return false;
        }
        let scheduled = scheduled as u64;
        let guideline = self.size.and_then(Size::limit).map(|(_, agents)| agents);
        let agents = self.warning_agents.or(guideline).unwrap_or(WARNING_AGENTS);
        let cap = self.warning_tokens.unwrap_or(WARNING_TOKENS);
        let projected = match started as u64 {
            0 => PROJECTED_TOKENS.saturating_mul(scheduled),
            started => {
                let all = u128::from(tokens) * u128::from(scheduled);
                u64::try_from((all + u128::from(started) / 2) / u128::from(started))
                    .unwrap_or(u64::MAX)
            }
        };
        scheduled > agents || tokens.max(projected) > cap
    }

    /// The messages a Turn of `model` adds after its prompt, the last of the request's `messages`:
    /// what the keyword in `typed`, the line the user typed in the shell, asks for, and what the
    /// `ultracode` setting says now. The request's `environment` holds the first prompt's texts.
    pub fn notes(
        &self,
        messages: &[Message],
        environment: Option<&str>,
        typed: Option<&str>,
        model: &str,
    ) -> Vec<Message> {
        if !self.on {
            return Vec::new();
        }
        let prompt = messages.iter().rposition(is_prompt);
        let history = &messages[..prompt.unwrap_or(messages.len())];
        let keyword = (self.keyword_trigger && typed.is_some_and(has_keyword)).then_some(KEYWORD);
        keyword
            .into_iter()
            .chain(self.standing(history, environment, model))
            .map(|note| Message::System(note.to_owned()))
            .collect()
    }

    /// The standing instruction due after `history`: in full when none stands, in short once
    /// [`REPEAT_AFTER`] texts of the user followed the last one, and the note that it ended.
    fn standing(
        &self,
        history: &[Message],
        environment: Option<&str>,
        model: &str,
    ) -> Option<&'static str> {
        let in_environment =
            environment.is_some_and(|text| text.contains(FULL) || text.contains(SPARSE));
        let first = history.iter().position(is_typed);
        let mut prompts = 0;
        let mut stands = false;
        for (at, message) in history.iter().enumerate().rev() {
            match message {
                _ if in_environment && Some(at) == first => {
                    stands = true;
                    break;
                }
                Message::System(text) if text == FULL || text == SPARSE => {
                    stands = true;
                    break;
                }
                Message::System(text) if text == OFF => break,
                message => prompts += said(message),
            }
        }
        match (self.ultracode_on(model), stands) {
            (true, false) => Some(FULL),
            (true, true) => (prompts >= REPEAT_AFTER).then_some(SPARSE),
            (false, true) => Some(OFF),
            (false, false) => None,
        }
    }
}

/// Whether the environment message may follow `message`: the first of these is its prompt.
fn is_typed(message: &Message) -> bool {
    matches!(message, Message::User(_) | Message::ExpandedPrompt { .. })
}

/// Whether `message` is a prompt: one text, or several in blocks. A prompt's images are a message
/// of their own after it, and tool results answer a reply.
pub fn is_prompt(message: &Message) -> bool {
    match message {
        Message::UserBlocks(blocks) => matches!(blocks.first(), Some(Content::Text(_))),
        message => is_typed(message),
    }
}

/// How many texts of the user `message` holds, as the comparator counts them (chunk-apeq4vjx.js
/// `fVi`): each text of a prompt, but not a reminder or the caveat before a local command.
fn said(message: &Message) -> usize {
    match message {
        Message::UserBlocks(blocks) if is_prompt(message) => (blocks.iter())
            .filter(|block| {
                matches!(block, Content::Text(text)
                    if !text.starts_with("<system-reminder>")
                        && !text.starts_with("<local-command-caveat>"))
            })
            .count(),
        message => usize::from(is_typed(message)),
    }
}

/// Whether `text` is one [`Switches::notes`] adds.
pub fn is_note(text: &str) -> bool {
    [KEYWORD, FULL, SPARSE, OFF].contains(&text)
}

/// Whether `text` holds the word `ultracode` as an ask: in any case, a word of its own, not part
/// of a path, a flag or a file name, not asked about, not quoted or in brackets, and not in a
/// line that starts a command (chunk-n6c43ec6.js `ee`).
pub fn has_keyword(text: &str) -> bool {
    const WORD: &str = "ultracode";
    if text.starts_with('/') {
        return false;
    }
    let chars: Vec<char> = text.chars().collect();
    let letter = |at: usize| {
        chars
            .get(at)
            .is_some_and(|c| c.is_alphanumeric() || *c == '_')
    };
    // The spans that quotes and brackets enclose.
    let mut spans = Vec::new();
    let mut open: Option<(char, usize)> = None;
    for (at, &c) in chars.iter().enumerate() {
        let before = at > 0 && letter(at - 1);
        match open {
            Some(('[', _)) if c == '[' => open = Some(('[', at)),
            Some((opened, start)) => {
                if c == closing(opened).unwrap_or(opened) && !(opened == '\'' && letter(at + 1)) {
                    spans.push(start..at + 1);
                    open = None;
                }
            }
            None => {
                let opens = match c {
                    '<' => chars
                        .get(at + 1)
                        .is_some_and(|next| next.is_ascii_alphabetic() || *next == '/'),
                    '\'' => !before,
                    _ => closing(c).is_some(),
                };
                if opens {
                    open = Some((c, at));
                }
            }
        }
    }
    let ascii_word = |c: Option<&char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_');
    chars
        .windows(WORD.len())
        .enumerate()
        .any(|(start, window)| {
            let end = start + WORD.len();
            let before = start.checked_sub(1).and_then(|at| chars.get(at));
            let after = chars.get(end);
            window
                .iter()
                .zip(WORD.chars())
                .all(|(c, expected)| c.to_ascii_lowercase() == expected)
                && !ascii_word(before)
                && !ascii_word(after)
                && !spans.iter().any(|span| span.contains(&start))
                && !matches!(before, Some('/' | '\\' | '-'))
                && !matches!(after, Some('/' | '\\' | '-' | '?'))
                && !(after == Some(&'.') && letter(end + 1))
        })
}

/// What closes a span that `opened` opens.
fn closing(opened: char) -> Option<char> {
    match opened {
        '`' | '"' | '\'' => Some(opened),
        '<' => Some('>'),
        '{' => Some('}'),
        '[' => Some(']'),
        '(' => Some(')'),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::turn::reminder;
    use super::*;

    const MODEL: &str = "claude-opus-5-5";

    fn ultracode() -> Switches {
        let settings = Settings {
            ultracode: Some(true),
            ..Settings::default()
        };
        Switches::new(settings, |_| None)
    }

    fn text(text: &str) -> Content {
        Content::Text(text.into())
    }

    /// Several notifications told together, prompts queued together and a shell command are a
    /// message of blocks each (fixtures/background/print-concurrency-print.json, two-held).
    #[test]
    fn a_prompt_of_blocks_does_not_repeat_the_standing_instruction() {
        let mut messages = vec![Message::User("Go.".into())];
        messages.extend(ultracode().notes(&messages, None, None, MODEL));
        assert_eq!(messages[1..], [Message::System(FULL.into())]);
        messages.push(Message::Assistant("Started.".into()));
        messages.push(Message::UserBlocks(vec![
            text("One ended.\n"),
            text("Two ended."),
        ]));
        assert_eq!(ultracode().notes(&messages, None, None, MODEL), []);
        // Nor when the environment message holds it.
        messages.remove(1);
        let environment = format!("# Environment\n\n{FULL}");
        let notes = ultracode().notes(&messages, Some(&environment), None, MODEL);
        assert_eq!(notes, []);
    }

    /// The comparator counts each text of a prompt as a message of its own, and none it marks as
    /// its own words: a Stop hook's feedback (fixtures/extensions/stop-hook-stream-json-print.json,
    /// `isSynthetic`) or the caveat before a local command (chunk-apeq4vjx.js `fVi` and `A6e`).
    #[test]
    fn the_short_instruction_waits_for_ten_texts_of_the_user() {
        let after = |rounds: usize, between: &[Message]| {
            let mut messages = vec![Message::User("Go.".into()), Message::System(FULL.into())];
            for _ in 0..rounds {
                messages.push(Message::Assistant("Done.".into()));
                messages.extend(between.iter().cloned());
            }
            messages.push(Message::User("Next.".into()));
            ultracode().notes(&messages, None, None, MODEL)
        };
        let prompt = Message::User("More.".into());
        let hook = Message::UserBlocks(vec![text(&reminder("Stop hook feedback:\nGo on."))]);
        let queued = Message::UserBlocks(vec![text("One.\n"), text("Two.")]);
        let command = Message::UserBlocks(vec![
            text("<local-command-caveat>Not a request.</local-command-caveat>"),
            text("<bash-input>ls</bash-input>"),
            text("<bash-stdout></bash-stdout><bash-stderr></bash-stderr>"),
        ]);
        let short = [Message::System(SPARSE.into())];
        assert_eq!(after(9, std::slice::from_ref(&prompt)), []);
        assert_eq!(after(10, std::slice::from_ref(&prompt)), short);
        assert_eq!(after(9, &[prompt, hook]), []);
        for two in [queued, command] {
            assert_eq!(after(4, std::slice::from_ref(&two)), []);
            assert_eq!(after(5, &[two]), short);
        }
    }

    /// After a summary of the earlier conversation the first prompt left can hold the short form.
    #[test]
    fn the_short_instruction_in_the_environment_message_stands() {
        let messages = [
            Message::User("Go.".into()),
            Message::Assistant("Done.".into()),
            Message::User("Next.".into()),
        ];
        let environment = format!("Tools.\n\n{SPARSE}");
        let notes = ultracode().notes(&messages, Some(&environment), None, MODEL);
        assert_eq!(notes, []);
    }

    /// As the comparator reads a whole number (chunk-9684av70.js `U.int`): `2 agents` is 2.
    #[test]
    fn a_size_warning_variable_is_read_up_to_its_first_other_character() {
        for (value, warned) in [
            ("2", true),
            ("2 agents", true),
            ("3", false),
            ("two", false),
            (" 2", true),
            ("0", false),
            ("-2", false),
            ("", false),
        ] {
            let switches = Switches::new(Settings::default(), |name| {
                (name == "RYUZI_WORKFLOW_SIZE_WARNING_AGENTS").then(|| value.to_owned())
            });
            assert_eq!(switches.large(MODEL, (3, 0, 0)), warned, "{value}");
        }
    }
}
