//! What Enter does to the draft: a prompt submitted, a command run or refused, an unknown name
//! noticed, and the open list as the view draws it.

use super::*;

/// What /agents prints: the comparator's notice in Ryuzi's identity, with Ryuzi's agent folders.
const AGENTS_REMOVED: &[&str] = &[
    "The /agents wizard has been removed.",
    "",
    "Ask Ryuzi to create or update subagents for you (e.g. \"create a code-reviewer subagent that ...\"),",
    "or edit the files directly:",
    "  • .ryuzi/agents/       (this project)",
    "  • ~/.ryuzi/agents/     (all projects)",
];

/// Whether the history leaves `line` out, as `add` and `keepClearedDraft` ask `vln`
/// (chunk-n6c43ec6.js, chunk-z9jryxrj.js): a pasted text of it holds a secret, or it is a '/' or
/// '!' line whose text does. The typed text of an ordinary prompt is kept.
pub(super) fn kept_out(line: &Draft) -> bool {
    line.pastes().any(|(_, text)| secret::holds(text))
        || line
            .text()
            .trim()
            .strip_prefix(['/', '!'])
            .is_some_and(secret::holds)
}

impl Composer {
    /// A Chat command shortcut runs the catalog entry without submitting the user's draft.
    pub(in super::super) fn bound_command(&mut self, name: &str) -> Vec<Effect> {
        let Some(command) = self.catalog.find(name).cloned() else {
            return Vec::new();
        };
        let draft = std::mem::take(&mut self.draft);
        let effects = self.run(&command, name, "", Vec::new()).unwrap_or_default();
        self.draft = draft;
        effects
    }

    /// Enter after a backslash replaces it with a newline. Enter on a command runs it; on an
    /// unknown one it adds a notice to the transcript, with the name it most likely meant, and
    /// another with its arguments; on a lone '/' the form of a command. Both clear the draft and
    /// keep its line in the history as typed, without its trailing spaces, unless it holds
    /// secret-like text ([`kept_out`]; fixtures/discovery/history-line-as-typed-120x40.json,
    /// slash-args-row-120x40.json). The shell queues prompts while a Turn runs.
    pub(super) fn enter(&mut self, now: Instant) -> Vec<Effect> {
        if self.draft.before_cursor() == Some('\\') {
            self.draft.backspace();
            self.draft.insert("\n");
            return vec![Effect::BackslashReturn];
        }
        if let Some(held) = self.clean_prompt(now) {
            return held;
        }
        self.enter_line()
    }

    /// Enters `line`, which the person replied from the agent view, as a line typed here: a
    /// prompt, a command, or after a '!' one for the shell. The draft and its mode stay, and what
    /// the line leaves of itself, as a command Ryuzi does not run does, goes before it.
    pub(in super::super) fn entered(&mut self, line: &str, now: Instant) -> Vec<Effect> {
        let command = line.strip_prefix('!');
        let shell = std::mem::replace(&mut self.shell, command.is_some());
        let draft = std::mem::replace(&mut self.draft, command.unwrap_or(line).into());
        let effects = self.enter_line();
        let left = std::mem::replace(&mut self.draft, draft);
        self.shell = shell;
        if !left.is_empty() {
            self.take_back(&[left]);
        }
        self.keep_history(effects, now)
    }

    /// Does what the draft's line asks for.
    fn enter_line(&mut self) -> Vec<Effect> {
        let typed = self.draft.text();
        let text = typed.trim();
        // A shell draft goes to the history with its '!' and runs as a command; the composer
        // leaves shell mode (fixtures/terminal/composer-shell-mode-120x40.json, cx-bang).
        if self.shell {
            if text.is_empty() {
                return Vec::new();
            }
            let command = text.to_owned();
            self.draft.clear();
            self.shell = false;
            return vec![
                Effect::History(format!("!{command}").as_str().into()),
                Effect::Shell(command),
            ];
        }
        let Some(line) = text
            .strip_prefix('/')
            .filter(|line| !self.sent_as_prompt(line))
        else {
            if text.is_empty() {
                return Vec::new();
            }
            // A leading line break survives in the request, but not in the
            // transcript (keys-before-question-120x40.json, text).
            let prompt = self.draft.snapshot(!typed.starts_with('\n'), true);
            self.draft.clear();
            return vec![Effect::History(prompt.clone()), Effect::Submit(prompt)];
        };
        let history = vec![Effect::History(self.draft.snapshot(false, true))];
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

    /// Whether the text after a leading '/' goes to the Model as a prompt, as the comparator
    /// decides once no command matched (`Nxc`, chunk-7ret7g8y.js, `if(!e8e(h))return W()`):
    /// the name, up to the first white space, fails `e8e`, or the path `/name` exists
    /// (`stat(g)` there).
    fn sent_as_prompt(&self, line: &str) -> bool {
        let name = line.split(char::is_whitespace).next().unwrap_or_default();
        if name.is_empty() || self.command_for_draft(name).is_some() {
            return false;
        }
        // `e8e` (chunk-pavy8kfk.js): /^[a-zA-Z0-9_][a-zA-Z0-9:_-]*$/.
        let command_name = name.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '_' | '-'));
        !command_name
            || self
                .files
                .as_ref()
                .is_some_and(|files| files.source.exists(&format!("/{name}")))
    }

    pub(in super::super) fn unknown_command(&self, name: &str, args: &str) -> Vec<Entry> {
        let notice = match self.catalog.suggest(name).filter(|meant| meant != name) {
            Some(meant) => format!("Unknown command: /{name}. Did you mean /{meant}?"),
            None => format!("Unknown command: /{name}"),
        };
        Self::command_notice(notice, "unknown skill", args)
    }

    pub(in super::super) fn replaced_command(name: &str, args: &str) -> Vec<Entry> {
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
    pub(super) fn run(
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
            _ if command.file.is_some()
                || matches!(
                    command.name.as_str(),
                    "batch" | "debug" | "loop" | "statusline"
                ) =>
            {
                // The Model reads the arguments, so they hold a pasted text itself, not the
                // placeholder that stands for it here.
                let draft = self.draft.unfolded();
                let args = match draft.trim().split_once(char::is_whitespace) {
                    Some((_, whole)) if !args.is_empty() => whole.trim(),
                    // A pasted text of blanks alone is no argument.
                    _ => "",
                };
                Effect::SubmitCommand(Invocation {
                    command: command.clone(),
                    args: args.to_owned(),
                    line: match args {
                        "" => format!("/{typed}"),
                        _ => format!("/{typed} {args}"),
                    },
                })
            }
            ("memory", _) => Effect::Memory,
            ("powerup", "") => Effect::Powerup,
            ("theme", "") => Effect::Theme,
            // The dialog takes no arguments and opens with any (chunk-8zjhzam1.js `call`).
            ("scroll-speed", _) => Effect::ScrollSpeed,
            ("help", "") => Effect::Help(menu::help_commands(&self.catalog), self.classic),
            ("usage", "") => Effect::Usage,
            ("status", "") => Effect::Status,
            ("plugin", "") => Effect::PluginPanel(line.clone()),
            ("tasks", "") => {
                effects.clear();
                self.effort_notice = None;
                Effect::Tasks
            }
            ("workflows", _) => Effect::Workflows,
            ("diff", _) => Effect::Diff(line.clone()),
            ("list-agents", _) => Effect::ListAgents(line.clone()),
            // Another process takes the prompt, so it goes with its pasted text, not the
            // placeholders that stand for it here.
            ("background", prompt) => Effect::Background {
                line: line.clone(),
                prompt: match self.draft.echo().split_once(char::is_whitespace) {
                    Some((_, pasted)) if !prompt.is_empty() => pasted.trim().to_owned(),
                    _ => prompt.to_owned(),
                },
            },
            // Listed only in a background Session's shell.
            ("stop", _) => Effect::Stop(line.clone()),
            ("subtask", task) => Effect::Subtask {
                line: line.clone(),
                task: task.to_owned(),
            },
            // The removed command's notice, without its last row, which links the comparator's
            // documentation (fixtures/background/agents-command-with-project-agent-120x40.json,
            // agents-open; ADR 0005, ADR 0023).
            ("agents", _) => Effect::Transcript(Entry::Submitted {
                line: line.clone(),
                result: AGENTS_REMOVED.iter().map(|row| row.to_string()).collect(),
            }),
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
                Effect::SkillPanel(super::super::skills::panel_entries(&self.catalog))
            }
            ("rewind", _) => Effect::Rewind,
            ("resume", "") => Effect::Resume(Resume::Picker(line.clone())),
            ("resume", value) if self.has_session_store => Effect::Resume(Resume::Argument {
                line: line.clone(),
                value: value.to_owned(),
            }),
            ("rename", name) => Effect::Rename(line.clone(), name.to_owned()),
            ("color", color) => Effect::Color {
                line: line.clone(),
                color: match color {
                    // Without a name the comparator draws one of its colours at random
                    // (prompt-bar-colour-120x40.json, noArgument).
                    "" => {
                        use std::hash::{BuildHasher, RandomState};
                        let colours: Vec<&str> = command
                            .choices()
                            .iter()
                            .copied()
                            .filter(|choice| *choice != "default")
                            .collect();
                        let drawn = RandomState::new().hash_one(Instant::now());
                        colours[(drawn % colours.len() as u64) as usize].to_owned()
                    }
                    color => color.to_owned(),
                },
            },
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
            ("focus", "") => Effect::Focus(line.clone()),
            ("tui", "") => {
                let renderer = if self.classic {
                    "classic"
                } else {
                    "fullscreen"
                };
                Effect::Transcript(Entry::Submitted {
                    line: line.clone(),
                    result: vec![format!(
                        "Current renderer: {renderer}. Usage: /tui <classic|fullscreen>"
                    )],
                })
            }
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
            ("terminal-setup", _) => Effect::TerminalSetup(line.clone()),
            ("keybindings", _) => Effect::Keybindings(line.clone()),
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
            List::Emoji {
                matches, selected, ..
            } => Some(Menu::Choices {
                choices: matches
                    .iter()
                    .map(|(name, glyph)| format!("{glyph}   :{name}:"))
                    .collect(),
                selected: Some(*selected),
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
}
