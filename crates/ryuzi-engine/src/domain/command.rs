//! The commands the composer offers after '/': the built-in ones, with the comparator's names,
//! aliases and argument hints and its descriptions in Ryuzi's identity (ADR 0001), and the
//! user's and the project's own; their order in the menu and the ranking of a filter
//! (fixtures/discovery/slash-menu-120x40.json, filter-and-help.json, aliases.json,
//! user-commands-120x40.json, project-commands-120x40.json). The description column is laid out
//! in the TUI (`menu::column`).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use super::fuzzy::{self, Pattern, Text};
use super::turn;
use super::workflow_command::NamedWorkflow;

/// Where a command comes from, which decides its group in the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// A built-in command that runs in the shell.
    Local,
    /// A built-in command that sends a prompt; listed after the user's and the project's.
    Prompt,
    /// A Markdown file in the profile's commands folder.
    User,
    /// A Markdown file in a project commands folder.
    Project,
    /// A plugin's command or skill; listed among the built-in prompt ones
    /// (fixtures/discovery/plugin-contributions-120x40.json).
    Plugin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub name: String,
    pub description: String,
    pub aliases: Vec<String>,
    /// What Tab shows after the completed name.
    pub hint: Option<String>,
    pub origin: Origin,
    /// Listed only in the fullscreen renderer.
    pub fullscreen_only: bool,
    pub file: Option<PromptFile>,
}

/// A prompt contribution can be invoked only while its file remains available to the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptFile {
    pub path: PathBuf,
    pub skill: bool,
    pub user_invocable: bool,
    pub model_invocable: bool,
    /// The named workflow the command runs, for one whose prompt is made from its `meta` (F12
    /// R80); `path` is then its script's file.
    pub workflow: Option<Arc<NamedWorkflow>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillError {
    Unknown,
    Disabled,
}

/// The instructions and declaration read from one snapshot of a contribution.
pub struct SkillPrompt {
    pub body: String,
    pub declares_tools: bool,
}

/// How the menu lists a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listing {
    /// In the unfiltered menu and in any filter that matches it.
    Listed,
    /// Only for a query that is exactly its name, in any case.
    Exact,
    /// Never: known only when typed in full.
    Never,
}

impl Command {
    /// Whether this is the same menu entry after a catalog refresh.
    pub fn same_entry(&self, other: &Command) -> bool {
        self.name == other.name
            && self.origin == other.origin
            && match (&self.file, &other.file) {
                (Some(old), Some(new)) => old.path == new.path && old.skill == new.skill,
                (None, None) => true,
                _ => false,
            }
    }

    /// How the menu lists the command: the built-in hidden ones of [`HIDDEN`] and [`UNLISTED`]
    /// as the comparator lists them (ADR 0038), every other as listed.
    pub fn listing(&self) -> Listing {
        if self.file.as_ref().is_some_and(|file| !file.user_invocable) {
            return Listing::Never;
        }
        let name = self.name.as_str();
        match self.origin {
            Origin::Local if HIDDEN.iter().any(|(hidden, _)| *hidden == name) => Listing::Exact,
            Origin::Local if UNLISTED.contains(&name) => Listing::Never,
            _ => Listing::Listed,
        }
    }

    /// Whether the built-in command only serves the comparator's vendor-hosted service, so that
    /// Ryuzi reports it not available when it runs (ADR 0038, ADR 0022).
    pub fn hosted(&self) -> bool {
        let name = self.name.as_str();
        self.origin == Origin::Local && (HOSTED.contains(&name) || UNLISTED.contains(&name))
    }

    /// The values the command's argument takes, which the menu lists after the command's name
    /// and a space (fixtures/discovery/argument-commands.json,
    /// argument-rows-and-hidden-commands-120x40.json).
    pub fn choices(&self) -> &'static [&'static str] {
        match (self.origin, self.name.as_str()) {
            (Origin::Local, "color") => &COLOR_CHOICES,
            (Origin::Local, "effort") => &EFFORT_CHOICES,
            _ => &[],
        }
    }

    /// The values the command's argument lists now: `/color`'s fixed choices, or `/effort`'s
    /// recorded levels that the Active Model has, in the recorded order.
    pub fn choices_for(&self, effort_levels: &[String]) -> Vec<&'static str> {
        match (self.origin, self.name.as_str()) {
            (Origin::Local, "color") => COLOR_CHOICES.to_vec(),
            (Origin::Local, "effort") => EFFORT_CHOICES
                .iter()
                .copied()
                .filter(|choice| effort_levels.iter().any(|level| level.as_str() == *choice))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The description a choice row shows for `value`, when the command describes its choices.
    pub fn choice_description(&self, value: &str) -> Option<&'static str> {
        match (self.origin, self.name.as_str()) {
            (Origin::Local, "effort") => EFFORT_DESCRIPTIONS
                .iter()
                .find(|(level, _)| *level == value)
                .map(|(_, description)| *description),
            _ => None,
        }
    }

    /// Why the command refuses `args`: a value outside /color's choices, in its words
    /// (argument-commands.json). Other commands with choice rows handle their own arguments.
    pub fn refusal(&self, args: &str) -> Option<String> {
        if (self.origin, self.name.as_str()) != (Origin::Local, "color") {
            return None;
        }
        let choices = self.choices();
        if args.is_empty() || choices.contains(&args) {
            return None;
        }
        Some(format!(
            "\"{args}\" isn't an available color. Options: {}",
            choices.join(", ")
        ))
    }
}

const COLOR_CHOICES: [&str; 9] = [
    "red", "blue", "green", "yellow", "purple", "orange", "pink", "cyan", "default",
];
const EFFORT_CHOICES: [&str; 4] = ["low", "medium", "high", "xhigh"];
const EFFORT_DESCRIPTIONS: [(&str, &str); 4] = [
    (
        "low",
        "Quick, straightforward implementation with minimal overhead",
    ),
    (
        "medium",
        "Balanced approach with standard implementation and testing",
    ),
    (
        "high",
        "Comprehensive implementation with extensive testing and documentation",
    ),
    (
        "xhigh",
        "Deeper reasoning than high, just below maximum (on supported models)",
    ),
];
const COLORS: &str = "[red|blue|green|yellow|purple|orange|pink|cyan|default]";

/// The built-in commands the comparator lists only for their exact name (evidence 72a1d676,
/// case hidden120), with its descriptions in Ryuzi's identity: the assistant's name and its
/// agents folder (ADR 0005), and the hosted plan named neutrally (ADR 0022).
const HIDDEN: &[(&str, &str)] = &[
    ("agents", "(removed) Ask Ryuzi to create/manage subagents, or edit .ryuzi/agents/"),
    ("heapdump", "Dump the JS heap to the Desktop; on Linux with no Desktop folder, the home directory"),
    ("pro-trial-expired", "Options shown when the hosted plan trial has ended"),
    ("workflow-launch-exec", "Execute a server-launched workflow handoff (workflow_launch event sessions only)"),
    ("__remote-workflow", "Run the workflow script delivered in this session environment (server-launched sessions only)"),
    ("sandbox", "◯ sandbox disabled (⏎ to configure)"),
];

/// The built-in commands the comparator never lists and refuses when typed in full, for want of
/// its vendor's subscription, first-party API, nonessential traffic or feature flags: its
/// off-for-setup table without /logout, which is Ryuzi's own (ADR 0035)
/// (fixtures/discovery/slash-args-row-120x40.json, unavailable-commands.json). Each serves the
/// vendor's hosted service, so each is not available in Ryuzi (ADR 0038).
const UNLISTED: [&str; 27] = [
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

/// The built-in commands that are bundled skills in the comparator, outside its table of built-in
/// commands, so that a project's workflow can have their names (`loop` in
/// fixtures/background/workflow-commands-print.json, p-names).
const BUNDLED_SKILLS: [&str; 11] = [
    "artifact-capabilities",
    "artifact-diagramming",
    "batch",
    "claude-in-chrome",
    "debug",
    "design",
    "design-sync",
    "loop",
    "schedule",
    "slides",
    "web-setup",
];

/// The listed built-in commands that only serve the comparator's vendor-hosted service.
const HOSTED: [&str; 3] = ["feedback", "mobile", "radio"];

/// The built-in commands in the comparator's registry order, which breaks ties in a filter:
/// name, description, aliases, argument hint, origin. Descriptions that name the active model
/// leave it out until M2 (ADR 0018), and /effort has no hint until then, since the comparator's
/// lists the model's effort levels; spans that name the vendor's hosted service or accounts are
/// neutral or Ryuzi's (ADR 0038).
const BUILT_INS: &[(&str, &str, &[&str], &str, Origin)] = &[
    // The comparator's bundled /debug skill, a prompt command
    // (fixtures/terminal/debug-command-120x40.json); its prompt is Ryuzi's own. Bundled skills
    // register before the built-in commands, which their place in a filter's ties shows
    // (fixtures/discovery/menu-keys-80x24.json, '/he').
    ("debug", "Turn on debug logging and investigate problems", &[], "[issue description]", Origin::Prompt),
    // The bundled /batch, which registers between the two (fixtures/background/
    // batch-command-print.json, the init record); its prompt is Ryuzi's own.
    (super::batch::NAME, super::batch::DESCRIPTION, &[], "<instruction>", Origin::Prompt),
    // The bundled /loop (fixtures/background/loop-print.json); its prompt and description are
    // Ryuzi's own. Its place among the bundled skills is not recorded.
    (super::looping::NAME, super::looping::DESCRIPTION, &[], "[interval] [prompt]", Origin::Prompt),
    ("add-dir", "Add a working directory", &[], "<path>", Origin::Local),
    ("auto-mode-setup", "Teach auto mode about your environment", &[], "", Origin::Local),
    ("autocompact", "Set how full the context gets before auto-summarizing", &[], "[auto|<tokens>]", Origin::Local),
    ("fork", "Copy this conversation into a new background session and keep working here", &[], "[prompt]", Origin::Local),
    ("subtask", "Send a subagent off with your full context; its result comes back here", &[], "<task>", Origin::Local),
    ("branch", "Create a branch of the current conversation at this point", &[], "[name]", Origin::Local),
    ("btw", "Ask a side question without interrupting Ryuzi", &[], "[question]", Origin::Local),
    ("cd", "Move this session to a new working directory", &[], "<path>", Origin::Local),
    ("clear", "Start a new session with empty context; loops carry over, and the old one stays in /resume", &["reset", "new"], "[name]", Origin::Local),
    ("color", "Set the prompt bar color for this session", &[], COLORS, Origin::Local),
    ("compact", "Free up context by summarizing the conversation so far", &[], "<optional custom summarization instructions>", Origin::Local),
    ("config", "Open settings", &["settings"], "[key=value]", Origin::Local),
    ("output-style", "List output styles or switch to one", &[], "[style]", Origin::Local),
    ("copy", "Copy the last response to clipboard (/copy 2 for the one before)", &[], "", Origin::Local),
    ("connect", "Connect a Provider and manage its accounts", &[], "", Origin::Local),
    ("context", "Show what fills the context", &[], "[all]", Origin::Local),
    ("diff", "Toggle the diff panel showing uncommitted changes", &[], "", Origin::Local),
    ("background", "Send this session to the background and free the terminal", &["bg"], "[prompt]", Origin::Local),
    ("effort", "Set the model's effort level", &[], "", Origin::Local),
    ("exit", "Exit the CLI", &["quit"], "", Origin::Local),
    ("fast", "Toggle fast mode", &[], "[on|off]", Origin::Local),
    ("focus", "Toggle focus view: just your prompt, summary, and response", &[], "", Origin::Local),
    ("help", "Show help and available commands", &[], "[command]", Origin::Local),
    ("ide", "Manage IDE integrations and show status", &[], "[open]", Origin::Local),
    ("init", "Initialize a new AGENTS.md file with codebase documentation", &[], "", Origin::Prompt),
    ("keybindings", "Open your keyboard shortcuts file", &[], "", Origin::Local),
    ("mcp", "Manage MCP servers", &[], "[reconnect|enable|disable (<server>|all)]", Origin::Local),
    ("memory", "Inspect loaded instruction files", &[], "", Origin::Local),
    ("mobile", "Show QR code to download the hosted mobile app", &["ios", "android"], "", Origin::Local),
    ("model", "Choose a Model, its effort or a Combo", &[], "[model]", Origin::Local),
    ("plugin", "Manage Ryuzi plugins", &["plugins", "marketplace"], "", Origin::Local),
    ("release-notes", "View release notes", &[], "", Origin::Local),
    ("reload-plugins", "Activate pending plugin changes in the current session", &[], "[--force]", Origin::Local),
    ("reload-skills", "Pick up skills added or changed on disk during this session", &[], "", Origin::Local),
    ("rename", "Rename the current conversation", &["name"], "[name]", Origin::Local),
    ("resume", "Resume a previous session", &["continue"], "[session ID or search term]", Origin::Local),
    ("skills", "List available skills", &[], "", Origin::Local),
    ("status", "Show version, account, model, MCP servers, and setup warnings", &[], "", Origin::Local),
    // Its prompt is Ryuzi's own (fixtures/terminal/statusline-setup-120x40.json).
    (super::statusline::NAME, "Set up the status line", &[], "", Origin::Prompt),
    ("stickers", "Check Ryuzi sticker availability", &[], "", Origin::Local),
    ("theme", "Change the theme", &[], "", Origin::Local),
    ("tui", "Set the terminal UI renderer (classic | fullscreen)", &[], "[classic|fullscreen]", Origin::Local),
    ("feedback", "Send feedback to the hosted service or report a bug", &[], "[report]", Origin::Local),
    ("bug", "Report a bug or share your session", &["share"], "[report]", Origin::Local),
    ("rewind", "Restore earlier code, conversation, or both", &["checkpoint", "undo"], "", Origin::Local),
    ("terminal-setup", "Check terminal setup (Shift+Enter already works in Windows Terminal 1.25 or later)", &[], "", Origin::Local),
    ("scroll-speed", "Adjust mouse wheel scroll speed", &[], "", Origin::Local),
    ("usage", "Show session cost, plan usage, and activity stats", &["cost", "stats"], "", Origin::Local),
    ("insights", "Generate a report analyzing your Ryuzi sessions", &[], "", Origin::Prompt),
    ("recap", "Generate a one-line session recap now", &[], "", Origin::Local),
    ("permissions", "Manage allow and deny tool permission rules", &["allowed-tools"], "", Origin::Local),
    ("plan", "Turn on plan mode or view the plan", &[], "[open|<description>]", Origin::Local),
    ("powerup", "Learn Ryuzi features in short lessons", &[], "", Origin::Local),
    ("goal", "Set a goal Ryuzi checks before stopping", &[], "[<condition> | clear]", Origin::Local),
    ("hooks", "View hook configurations for tool events", &[], "", Origin::Local),
    ("export", "Export this session to a file or clipboard", &[], "[filename]", Origin::Local),
    ("login", "Switch Provider accounts", &[], "", Origin::Local),
    ("logout", "Sign out from your Provider account", &[], "", Origin::Local),
    ("list-agents", "List subagents, teammates, and other Ryuzi sessions you can message", &["peers"], "", Origin::Local),
    ("tasks", "View and manage this session's background work", &["bashes"], "", Origin::Local),
    ("workflows", "Browse running and completed workflows", &[], "", Origin::Local),
    ("team-onboarding", "Help teammates ramp on Ryuzi with a guide from your usage", &[], "", Origin::Prompt),
    ("radio", "Listen to the hosted lo-fi radio", &[], "", Origin::Local),
];

/// The built-in commands, in registry order, then the hidden ones.
pub fn built_ins() -> Vec<Command> {
    let hidden = HIDDEN
        .iter()
        .copied()
        .chain(UNLISTED.iter().map(|name| (*name, "")))
        .map(|(name, description)| (name, description, &[][..], "", Origin::Local));
    BUILT_INS
        .iter()
        .copied()
        .chain(hidden)
        .map(|(name, description, aliases, hint, origin)| Command {
            name: name.into(),
            description: description.into(),
            aliases: aliases.iter().map(|alias| (*alias).into()).collect(),
            hint: (!hint.is_empty()).then(|| hint.into()),
            origin,
            fullscreen_only: name == "scroll-speed",
            file: None,
        })
        .collect()
}

/// A command in a filtered list, with its first alias that the query starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub index: usize,
    pub alias: Option<String>,
}

/// The commands a launch offers, in registry order: the user's, the project's, then the
/// built-in ones.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    all: Vec<Command>,
    /// Model-invocable files counted by /reload-skills, before menu precedence.
    reloadable_prompts: HashMap<String, usize>,
    /// The commands the current renderer offers.
    commands: Vec<Command>,
    /// Project skills appended by Reads during this Session.
    discovered: usize,
    /// The user-invocable workflows' names, and the projects' that built-in names keep out.
    workflows: Vec<String>,
    kept_from_workflows: Vec<String>,
}

impl Catalog {
    /// The catalog keeps one contributed prompt per name. Directory skills have precedence,
    /// then the user's source, then the project folders in the order they were read.
    pub fn new(user: Vec<Command>, project: Vec<Command>, classic: bool) -> Catalog {
        let mut names = HashSet::new();
        let mut all: Vec<_> = user.into_iter().chain(project).collect();
        let mut reloadable_prompts = HashMap::new();
        for command in &all {
            if command
                .file
                .as_ref()
                .is_some_and(|file| file.model_invocable)
            {
                *reloadable_prompts.entry(command.name.clone()).or_default() += 1;
            }
        }
        // Directory skills load before legacy commands, which are registered by name. Of one
        // name the user's and then the nearest project folder's has precedence.
        let skill = |command: &Command| command.file.as_ref().is_some_and(|file| file.skill);
        all.sort_by(|a, b| match (skill(a), skill(b)) {
            (false, false) => by_name(&a.name, &b.name),
            (a, b) => b.cmp(&a),
        });
        all.retain(|command| names.insert(command.name.clone()));
        all.extend(
            built_ins().into_iter().filter(|command| {
                command.origin != Origin::Prompt || !names.contains(&command.name)
            }),
        );
        let mut catalog = Catalog {
            all,
            reloadable_prompts,
            commands: Vec::new(),
            discovered: 0,
            workflows: Vec::new(),
            kept_from_workflows: Vec::new(),
        };
        catalog.set_classic(classic);
        catalog
    }

    /// The catalog with the commands, skills and workflows of the launch's plugins added after
    /// the others.
    pub fn with_plugins(mut self, commands: Vec<Command>) -> Catalog {
        let mut names: HashSet<_> = self
            .all
            .iter()
            .map(|command| command.name.clone())
            .collect();
        let reserved: HashSet<_> = self
            .all
            .iter()
            .flat_map(|command| {
                std::iter::once(command.name.as_str())
                    .chain(command.aliases.iter().map(String::as_str))
            })
            .collect();
        let added: Vec<_> = commands
            .into_iter()
            .filter_map(|mut command| {
                if !names.insert(command.name.clone()) {
                    return None;
                }
                command
                    .aliases
                    .retain(|alias| !reserved.contains(alias.as_str()));
                Some(command)
            })
            .collect();
        let runs = |command: &&Command| {
            let file = command.file.as_ref();
            file.is_some_and(|file| file.workflow.is_some() && file.user_invocable)
        };
        (self.workflows).extend(
            added
                .iter()
                .filter(runs)
                .map(|command| command.name.clone()),
        );
        self.all.extend(added.iter().cloned());
        self.commands.extend(added);
        self
    }

    /// The catalog with the commands of the named workflows, registered after the files' and
    /// before the built-in ones (chunk-apeq4vjx.js `ZTs`). A command or a skill of a file keeps
    /// its name. A project's workflow gets no command for a built-in command's name or alias,
    /// but takes a bundled skill's place (fixtures/background/workflow-commands-120x40.json,
    /// t-names).
    pub fn with_workflows(mut self, workflows: Vec<Command>) -> Catalog {
        let built_ins = built_ins();
        let reserved: HashSet<&str> = (built_ins.iter())
            .filter(|command| !BUNDLED_SKILLS.contains(&command.name.as_str()))
            .flat_map(|command| std::iter::once(&command.name).chain(&command.aliases))
            .map(String::as_str)
            .chain(["stop"])
            .collect();
        let files: HashSet<String> = (self.all.iter())
            .filter(|command| command.file.is_some())
            .map(|command| command.name.clone())
            .collect();
        for workflow in workflows {
            let name = workflow.name.clone();
            let plain = plain_name(&name);
            if workflow.origin == Origin::Project && reserved.contains(plain.as_str()) {
                if !self.kept_from_workflows.contains(&plain) {
                    self.kept_from_workflows.push(plain);
                }
                continue;
            }
            let file = workflow.file.as_ref();
            if file.is_some_and(|file| file.user_invocable) {
                self.workflows.push(name.clone());
            }
            if file.is_some_and(|file| file.model_invocable) {
                *self.reloadable_prompts.entry(name.clone()).or_default() += 1;
            }
            if files.contains(&name) {
                continue;
            }
            for commands in [&mut self.all, &mut self.commands] {
                commands.retain(|c| {
                    !(c.file.is_none() && c.origin == Origin::Prompt && c.name == name)
                });
                let at = commands.iter().position(|command| command.file.is_none());
                commands.insert(at.unwrap_or(commands.len()), workflow.clone());
            }
        }
        self
    }

    /// The names of the user-invocable workflows, those a command of a file shadows included.
    pub fn workflows(&self) -> &[String] {
        &self.workflows
    }

    /// The built-in commands' names that projects' workflows have, which get no command.
    pub fn kept_from_workflows(&self) -> &[String] {
        &self.kept_from_workflows
    }

    /// The catalog of a background Session's shell, which offers `/stop` as well, registered
    /// after `/background` (chunk-apeq4vjx.js `fleetBackground`, chunk-t1ea5qt1.js;
    /// fixtures/background/slash-stop-120x40.json). No other shell has the command.
    pub fn in_background_session(mut self) -> Catalog {
        let stop = Command {
            name: "stop".into(),
            description: "Stop this background session; transcript and worktree are kept".into(),
            aliases: Vec::new(),
            hint: None,
            origin: Origin::Local,
            fullscreen_only: false,
            file: None,
        };
        for commands in [&mut self.all, &mut self.commands] {
            let listed =
                |command: &Command| command.name == "stop" && command.origin == Origin::Local;
            if !commands.iter().any(listed) {
                let after = (commands.iter())
                    .position(|command| {
                        command.name == "background" && command.origin == Origin::Local
                    })
                    .map_or(commands.len(), |at| at + 1);
                commands.insert(after, stop.clone());
            }
        }
        self
    }

    /// Gives the built-in command `name` this description, as the menu describes
    /// `/terminal-setup` for the terminal the shell runs in.
    pub fn describe(&mut self, name: &str, description: &str) {
        for command in self.all.iter_mut().chain(self.commands.iter_mut()) {
            if command.name == name && command.origin == Origin::Local && command.file.is_none() {
                command.description = description.to_owned();
            }
        }
    }

    /// The catalog without the built-in command `name`: /loop is not offered with the Cron tools
    /// off, nor /workflows with workflows off.
    pub fn without(mut self, name: &str) -> Catalog {
        let built_in = |command: &Command| command.name == name && command.file.is_none();
        self.all.retain(|command| !built_in(command));
        self.commands.retain(|command| !built_in(command));
        self
    }

    /// Offers the commands of the classic renderer, or of the fullscreen one.
    pub fn set_classic(&mut self, classic: bool) {
        self.set_terminal(classic, false);
    }

    /// The fullscreen wheel command is disabled in JetBrains terminals as well
    /// (chunk-apeq4vjx.js, scroll-speed).
    pub fn set_terminal(&mut self, classic: bool, jetbrains: bool) {
        self.commands = self
            .all
            .iter()
            .filter(|command| !(classic && command.fullscreen_only))
            .filter(|command| {
                !(jetbrains && command.fullscreen_only && command.name == "scroll-speed")
            })
            .cloned()
            .collect();
    }

    pub fn reloadable_prompts(&self) -> &HashMap<String, usize> {
        &self.reloadable_prompts
    }

    /// Keep every existing resolution, including commands hidden from the slash menu.
    pub fn add_discovered(&mut self, skills: Vec<Command>) -> &[Command] {
        let start = self.all.len();
        for skill in skills {
            if self.all.iter().any(|c| c.name == skill.name) {
                continue;
            }
            if skill.file.as_ref().is_some_and(|f| f.model_invocable) {
                self.reloadable_prompts.insert(skill.name.clone(), 1);
            }
            self.commands.push(skill.clone());
            self.all.push(skill);
        }
        self.discovered += self.all.len() - start;
        &self.all[start..]
    }

    pub fn discovered(&self) -> &[Command] {
        &self.all[self.all.len() - self.discovered..]
    }

    pub fn clear_discovered(&mut self) {
        for skill in self.all.drain(self.all.len() - self.discovered..) {
            self.reloadable_prompts.remove(&skill.name);
        }
        self.commands
            .truncate(self.commands.len() - self.discovered);
        self.discovered = 0;
    }

    /// Contributed prompts in registration order, after name precedence.
    pub fn prompt_files(&self) -> impl Iterator<Item = (&str, &PromptFile)> {
        self.all
            .iter()
            .filter_map(|command| Some((command.name.as_str(), command.file.as_ref()?)))
    }

    /// Directory skills after name precedence, including those hidden from the menu.
    pub fn skills(&self) -> impl Iterator<Item = &Command> {
        self.all
            .iter()
            .filter(|command| command.file.as_ref().is_some_and(|file| file.skill))
    }

    pub fn get(&self, index: usize) -> &Command {
        &self.commands[index]
    }

    /// Every command in menu order: the built-in local ones, the user's, the project's, then the
    /// built-in prompt ones with the plugins', each group in ASCII order of the names.
    pub fn listed(&self) -> Vec<Found> {
        let mut listed = Vec::new();
        let groups: [&[Origin]; 4] = [
            &[Origin::Local],
            &[Origin::User],
            &[Origin::Project],
            &[Origin::Prompt, Origin::Plugin],
        ];
        for origins in groups {
            let mut group: Vec<usize> = (0..self.commands.len())
                .filter(|index| {
                    let command = &self.commands[*index];
                    origins.contains(&command.origin) && command.listing() == Listing::Listed
                })
                .collect();
            group.sort_by(|a, b| self.commands[*a].name.cmp(&self.commands[*b].name));
            listed.extend(group.into_iter().map(|index| Found { index, alias: None }));
        }
        listed
    }

    /// The command named `name`, or one of whose aliases it is, in the same case: a filter ignores
    /// case, but a name typed with the menu closed does not (evidence 72a1d676, case120).
    pub fn find(&self, name: &str) -> Option<&Command> {
        self.commands.iter().find(|command| {
            command.file.as_ref().is_none_or(|file| file.user_invocable)
                && (command.name == name || command.aliases.iter().any(|a| a == name))
        })
    }

    /// Resolve only contributed names. Keep disabled files distinguishable from missing ones
    /// so the tool can tell the Model when the user must invoke a command.
    pub fn model_prompt(&self, name: &str) -> Result<&Command, SkillError> {
        let command = self.all.iter().find(|c| c.name == name && c.file.is_some());
        // The bundled /batch is the user's alone (fixtures/background/batch-command-print.json,
        // batch-skill), and so is /statusline (chunk-apeq4vjx.js, `disableModelInvocation`).
        let own = [super::batch::NAME, super::statusline::NAME];
        if command.is_none() && own.contains(&name) {
            return Err(SkillError::Disabled);
        }
        let command = command.ok_or(SkillError::Unknown)?;
        if command
            .file
            .as_ref()
            .is_some_and(|file| file.model_invocable)
        {
            Ok(command)
        } else {
            Err(SkillError::Disabled)
        }
    }

    /// The skill that a definition of the agent type `kind` names `name`, among those the Model
    /// can load: the one of that name, else that of the type's own plugin, else the first of any
    /// plugin (chunk-4zpg8dzx.js, `Ji`, read from source).
    pub fn preloaded(&self, name: &str, kind: &str) -> Option<&Command> {
        let loads = |command: &&Command| {
            let file = command.file.as_ref();
            file.is_some_and(|file| file.model_invocable)
        };
        let named = |name: &str| self.all.iter().filter(loads).find(|c| c.name == name);
        let own = kind
            .split_once(':')
            .filter(|(plugin, _)| !plugin.is_empty());
        named(name)
            .or_else(|| named(&format!("{}:{name}", own?.0)))
            .or_else(|| {
                let end = format!(":{name}");
                (self.all.iter().filter(loads)).find(|command| command.name.ends_with(&end))
            })
    }

    pub fn skill_listing(&self) -> String {
        let mut listing = String::new();
        for command in &self.all {
            if command
                .file
                .as_ref()
                .is_some_and(|file| file.model_invocable)
            {
                if listing.is_empty() {
                    listing.push_str("The Skill tool can load these skills:\n");
                }
                listing.push_str(&format!("\n- {}: {}", command.name, command.description));
                let workflow = command.file.as_ref().and_then(|f| f.workflow.as_deref());
                if let Some(when) = workflow.and_then(|workflow| workflow.when_to_use.as_ref()) {
                    listing.push_str(&format!(" - {when}"));
                }
            }
        }
        listing
    }

    /// The commands that match `query`, best first.
    pub fn search(&self, query: &str) -> Vec<Found> {
        let query = query.trim().to_lowercase();
        let items: Vec<Vec<Text>> = self.commands.iter().map(keys).collect();
        let pattern = Pattern::new(&query, 0.3);
        let mut rows: Vec<Row> = fuzzy::search(&items, &pattern)
            .into_iter()
            .map(|(index, score)| Row {
                index,
                bucket: (score * 10.0).floor() as i64,
                hits: 0,
            })
            .collect();
        let bare: Vec<char> = query.chars().filter(|c| alphanumeric(*c)).collect();
        if !bare.is_empty() {
            let matched: HashSet<usize> = rows.iter().map(|row| row.index).collect();
            for (index, command) in self.commands.iter().enumerate() {
                if matched.contains(&index) {
                    continue;
                }
                let hits = word_hits(&description_text(searched(command)), &bare);
                if hits > 0 {
                    rows.push(Row {
                        index,
                        bucket: 10,
                        hits,
                    });
                }
            }
        }
        let rank = |row: &Row| {
            let command = &self.commands[row.index];
            let name = command.name.to_lowercase();
            let aliases: Vec<String> = command.aliases.iter().map(|a| a.to_lowercase()).collect();
            let prefix = |text: &str| match text.starts_with(&query) {
                true => text.chars().count(),
                false => usize::MAX,
            };
            (
                u8::from(name != query),
                u8::from(!aliases.contains(&query)),
                prefix(&name),
                aliases
                    .iter()
                    .find(|alias| alias.starts_with(&query))
                    .map_or(usize::MAX, |alias| alias.chars().count()),
                row.bucket,
                -(row.hits as i64),
            )
        };
        rows.retain(|row| {
            let command = &self.commands[row.index];
            match command.listing() {
                Listing::Listed => true,
                Listing::Exact => command.name.to_lowercase() == query,
                Listing::Never => false,
            }
        });
        rows.sort_by_key(|row| rank(row));
        rows.into_iter()
            .map(|row| Found {
                index: row.index,
                alias: self.commands[row.index]
                    .aliases
                    .iter()
                    .find(|alias| alias.to_lowercase().starts_with(&query))
                    .cloned(),
            })
            .collect()
    }
}

impl Catalog {
    /// The name or alias an unknown `name` most likely meant: the nearest within
    /// [`SUGGESTION_EDITS`] edits, the first in registry order between equals, a command's name
    /// before its aliases.
    pub fn suggest(&self, name: &str) -> Option<String> {
        let name: Vec<char> = name.chars().collect();
        let mut best: Option<(usize, &str)> = None;
        let words = self
            .commands
            .iter()
            .filter(|command| command.listing() == Listing::Listed)
            .flat_map(|command| {
                std::iter::once(command.name.as_str())
                    .chain(command.aliases.iter().map(String::as_str))
            });
        for word in words {
            let word_chars: Vec<char> = word.chars().collect();
            let Some(edits) = distance(&name, &word_chars, SUGGESTION_EDITS) else {
                continue;
            };
            if best.is_none_or(|(least, _)| edits < least) {
                best = Some((edits, word));
            }
        }
        best.map(|(_, word)| word.to_owned())
    }
}

/// The order in which commands of files and workflows are registered and listed (the
/// comparator's `localeCompare`): letters without regard to case first, with an underscore
/// before a hyphen, then lower case before upper case.
pub(crate) fn by_name(a: &str, b: &str) -> Ordering {
    let lower = |text: &str| text.to_lowercase().replace('_', "!");
    let upper = |text: &str| text.chars().filter(|c| c.is_uppercase()).count();
    (lower(a).cmp(&lower(b)))
        .then_with(|| upper(a).cmp(&upper(b)))
        .then_with(|| a.cmp(b))
}

/// `name` as it is compared with the built-in commands' names: in lower case, without spaces and
/// characters that do not show (chunk-de30x3em.js `$u`).
fn plain_name(name: &str) -> String {
    name.chars()
        .filter(|c| !turn::is_whitespace(*c) && !turn::is_control_or_format(*c))
        .collect::<String>()
        .to_lowercase()
}

/// The most edits between an unknown name and the one it suggests.
const SUGGESTION_EDITS: usize = 2;

/// The characters other than letters and digits a command's name can hold.
const NAME_MARKS: &str = ".:-_";

/// The characters that split a name into parts.
const SEPARATORS: [char; 3] = [':', '_', '-'];

/// Whether `text`, the word after '/', can name a command: ASCII letters, digits and
/// [`NAME_MARKS`] only.
pub fn is_name(text: &str) -> bool {
    text.chars()
        .all(|c| c.is_ascii_alphanumeric() || NAME_MARKS.contains(c))
}

/// Whether `query` leads `command`, so that a filter selects it at once: an empty query, or one
/// that, without [`SEPARATORS`], starts the command's name or an alias, or the rest of either
/// from one of its parts, ignoring case.
pub fn leads(command: &Command, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    let wanted: String = query.split(SEPARATORS).collect();
    if wanted.is_empty() {
        return false;
    }
    std::iter::once(&command.name)
        .chain(&command.aliases)
        .any(|word| {
            let word = word.to_lowercase();
            let parts: Vec<&str> = word
                .split(SEPARATORS)
                .filter(|part| !part.is_empty())
                .collect();
            (0..parts.len()).any(|at| parts[at..].concat().starts_with(&wanted))
        })
}

/// The edits, counting a swap of two neighbours as one, that turn `a` into `b`; `None` when
/// that is more than `most`.
fn distance(a: &[char], b: &[char], most: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > most {
        return None;
    }
    let mut table = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in table.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in table[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut edits = (table[i - 1][j] + 1)
                .min(table[i][j - 1] + 1)
                .min(table[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                edits = edits.min(table[i - 2][j - 2] + 1);
            }
            table[i][j] = edits;
        }
    }
    let edits = table[a.len()][b.len()];
    (edits <= most).then_some(edits)
}

struct Row {
    index: usize,
    bucket: i64,
    hits: usize,
}

/// The weighted texts of a command: its name (3), its display name (2), the parts of its name
/// split at ':', '_' and '-' when there are several (2), and its aliases (2). Lists are added
/// last first, as the comparator's index adds them.
fn keys(command: &Command) -> Vec<Text> {
    let text = |text: &str, weight: f64| Text {
        text: text.into(),
        weight,
    };
    let mut texts = vec![text(&command.name, 3.0), text(&command.name, 2.0)];
    let parts: Vec<&str> = command
        .name
        .split([':', '_', '-'])
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() > 1 {
        texts.extend(parts.iter().rev().map(|part| text(part, 2.0)));
    }
    texts.extend(command.aliases.iter().rev().map(|alias| text(alias, 2.0)));
    texts
}

/// The description a filter searches: the menu's, but for a bundled skill whose description
/// differs from its menu row. The comparator searches /debug's longer description, so that '/he'
/// lists it (fixtures/discovery/menu-and-mention-list-60x20.json, the '/he' window).
fn searched(command: &Command) -> &str {
    match (command.origin, command.name.as_str()) {
        (Origin::Prompt, "debug") => {
            "Enable debug logging for this session and help diagnose issues"
        }
        (Origin::Prompt, super::batch::NAME) => super::batch::SEARCHED,
        _ => &command.description,
    }
}

fn alphanumeric(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit()
}

/// The lower-cased description, followed by each compound word in it (such as
/// 'auto-summarizing') with its separators removed.
fn description_text(description: &str) -> String {
    let lower: Vec<char> = description.to_lowercase().chars().collect();
    let mut text: String = lower.iter().collect();
    let mut at = 0;
    while at <= lower.len() {
        match compound_at(&lower, at) {
            Some(end) => {
                let word: String = lower[at..end]
                    .iter()
                    .filter(|c| alphanumeric(**c))
                    .collect();
                text.push(' ');
                text.push_str(&word);
                at = end.max(at + 1);
            }
            None => at += 1,
        }
    }
    text
}

/// The end of a compound word that starts at `at`, where a word starts at the beginning of the
/// text or after a character that is not a lower-case letter or digit (which the match keeps).
fn compound_at(text: &[char], at: usize) -> Option<usize> {
    if at == 0 {
        if let Some(end) = compound_body(text, 0) {
            return Some(end);
        }
    }
    match text.get(at) {
        Some(c) if !alphanumeric(*c) => compound_body(text, at + 1),
        _ => None,
    }
}

/// Letters or digits, then one or more runs of separators (neither alphanumeric nor space)
/// each followed by letters or digits.
fn compound_body(text: &[char], start: usize) -> Option<usize> {
    let run = |from: usize, keep: &dyn Fn(char) -> bool| {
        text[from..].iter().take_while(|c| keep(**c)).count()
    };
    let first = run(start, &|c| alphanumeric(c));
    if first == 0 {
        return None;
    }
    let mut end = start + first;
    let mut groups = 0;
    loop {
        let separators = run(end, &|c| !alphanumeric(c) && !c.is_whitespace());
        if separators == 0 {
            break;
        }
        let word = run(end + separators, &|c| alphanumeric(c));
        if word == 0 {
            break;
        }
        end += separators + word;
        groups += 1;
    }
    (groups > 0).then_some(end)
}

/// The distinct words of `text` that start with `query` at a word boundary.
fn word_hits(text: &str, query: &[char]) -> usize {
    let text: Vec<char> = text.chars().collect();
    let mut words = HashSet::new();
    let mut at = 0;
    while at + query.len() <= text.len() {
        if text[at..at + query.len()] != *query {
            at += 1;
            continue;
        }
        let mut end = at + query.len();
        while end < text.len() && alphanumeric(text[end]) {
            end += 1;
        }
        if at == 0 || !alphanumeric(text[at - 1]) {
            words.insert(text[at..end].iter().collect::<String>());
        }
        at = end;
    }
    words.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(catalog: &Catalog, found: &[Found]) -> Vec<String> {
        found
            .iter()
            .map(|found| {
                let name = &catalog.get(found.index).name;
                match &found.alias {
                    Some(alias) => format!("{name} ({alias})"),
                    None => name.clone(),
                }
            })
            .collect()
    }

    fn user(name: &str, description: &str) -> Command {
        Command {
            name: name.into(),
            description: description.into(),
            aliases: Vec::new(),
            hint: None,
            origin: Origin::User,
            fullscreen_only: false,
            file: None,
        }
    }

    #[test]
    fn skill_model_lookup_uses_file_precedence_independent_of_the_menu() {
        let mut profile = user("twin", "Profile");
        profile.file = Some(PromptFile {
            path: "twin/SKILL.md".into(),
            skill: true,
            user_invocable: false,
            model_invocable: true,
            workflow: None,
        });
        let mut project = profile.clone();
        project.origin = Origin::Project;
        project.description = "Project".into();
        let catalog = Catalog::new(vec![profile.clone()], vec![project], false);
        assert!(catalog.find("twin").is_none());
        assert_eq!(catalog.model_prompt("twin"), Ok(&profile));
        assert_eq!(catalog.model_prompt("help"), Err(SkillError::Unknown));
        assert_eq!(catalog.model_prompt("/twin"), Err(SkillError::Unknown));
    }

    /// A definition finds a skill by its whole name first, then in the plugin of its own type,
    /// then in any plugin, and only among those the Model can load.
    #[test]
    fn a_definition_finds_a_skill_by_its_name_then_in_a_plugin() {
        let skill = |name: &str, model_invocable: bool| {
            let mut skill = user(name, "Described");
            skill.file = Some(PromptFile {
                path: format!("{name}/SKILL.md").into(),
                skill: true,
                user_invocable: true,
                model_invocable,
                workflow: None,
            });
            skill
        };
        let known = vec![
            skill("other:check", true),
            skill("own:check", true),
            skill("own:plain", true),
            skill("plain", true),
            skill("own:manual", true),
            skill("manual", false),
            skill("person", false),
        ];
        let catalog = Catalog::new(known, Vec::new(), false);
        let found = |name: &str, kind: &str| {
            let found = catalog.preloaded(name, kind);
            found.map(|command| command.name.clone())
        };
        for (name, kind, skill) in [
            ("plain", "own:type", Some("plain")),
            ("check", "own:type", Some("own:check")),
            ("check", "type", Some("other:check")),
            ("check", "third:type", Some("other:check")),
            ("own:check", "type", Some("own:check")),
            ("manual", "type", Some("own:manual")),
            ("person", "type", None),
            ("eck", "type", None),
            ("help", "type", None),
            ("", "type", None),
        ] {
            assert_eq!(found(name, kind).as_deref(), skill, "{name} for {kind}");
        }
    }

    #[test]
    fn skill_listing_keeps_complete_descriptions_and_omits_user_only_files() {
        let mut prompts = Vec::new();
        let mut expected = "The Skill tool can load these skills:\n".to_owned();
        for n in 0..=40 {
            let name = format!("bulk-{n:02}");
            let description = format!("BULK_{n:02} {}wz", "word ".repeat(78));
            let mut command = user(&name, &description);
            command.file = Some(PromptFile {
                path: format!("{name}/SKILL.md").into(),
                skill: true,
                user_invocable: false,
                model_invocable: n != 0,
                workflow: None,
            });
            prompts.push(command);
            if n != 0 {
                expected.push_str(&format!("\n- {name}: {description}"));
            }
        }
        let catalog = Catalog::new(prompts, Vec::new(), false);
        assert_eq!(catalog.model_prompt("bulk-00"), Err(SkillError::Disabled));
        assert_eq!(catalog.skill_listing(), expected);
        assert!(Catalog::default().skill_listing().is_empty());
        // The bundled /batch and /statusline are the user's alone, and no skill listing names them.
        for name in ["batch", "statusline"] {
            let catalog = Catalog::default();
            let found = catalog.model_prompt(name).map(|it| &it.name);
            assert_eq!(found, Err(SkillError::Disabled), "{name}");
        }
        assert_eq!(
            Catalog::default().model_prompt("batches"),
            Err(SkillError::Unknown)
        );
    }

    #[test]
    fn counts_include_contributions_shadowed_by_skill_and_source_precedence() {
        let contribution = |path: &str, origin, skill, model_invocable| Command {
            origin,
            file: Some(PromptFile {
                path: path.into(),
                skill,
                user_invocable: true,
                model_invocable,
                workflow: None,
            }),
            ..user("probe", "Probe contribution.")
        };
        let user_command = contribution("user/commands/probe.md", Origin::User, false, true);
        let user_skill = contribution("user/skills/probe/SKILL.md", Origin::User, true, false);
        let near_skill = contribution("near/skills/probe/SKILL.md", Origin::Project, true, true);
        let far_skill = contribution("far/skills/probe/SKILL.md", Origin::Project, true, true);
        let near_command = contribution("near/commands/probe.md", Origin::Project, false, true);

        for (user, project, winner, count) in [
            (
                vec![user_command.clone()],
                vec![near_command.clone()],
                &user_command,
                2,
            ),
            (
                vec![user_command.clone()],
                vec![near_skill.clone(), far_skill.clone()],
                &near_skill,
                3,
            ),
            (
                vec![user_command.clone(), user_skill.clone()],
                vec![near_skill.clone()],
                &user_skill,
                2,
            ),
            (
                vec![],
                vec![near_command.clone(), near_skill.clone(), far_skill.clone()],
                &near_skill,
                3,
            ),
        ] {
            let catalog = Catalog::new(user, project, false);
            assert_eq!(catalog.find("probe"), Some(winner));
            assert_eq!(catalog.reloadable_prompts()["probe"], count);
            assert_eq!(names(&catalog, &catalog.search("probe")), ["probe"]);
        }
    }

    /// A workflow's command as a lookup gives it, its description naming it.
    fn flow(name: &str, origin: Origin, when_to_use: Option<&str>) -> Command {
        let workflow = NamedWorkflow {
            name: name.into(),
            description: format!("Marker {name}"),
            when_to_use: when_to_use.map(str::to_owned),
            phases: Vec::new(),
        };
        let file = PathBuf::from(format!("{name}.js"));
        workflow.command(origin, file, true)
    }

    /// A Markdown command, or a skill, of a user's or a project's folder.
    fn contributed(name: &str, origin: Origin, skill: bool) -> Command {
        Command {
            name: name.into(),
            description: format!("File {name}"),
            aliases: Vec::new(),
            hint: None,
            origin,
            fullscreen_only: false,
            file: Some(PromptFile {
                path: PathBuf::from(format!("{name}.md")),
                skill,
                user_invocable: true,
                model_invocable: true,
                workflow: None,
            }),
        }
    }

    fn is_workflow(command: &Command) -> bool {
        command.file.as_ref().is_some_and(|f| f.workflow.is_some())
    }

    /// The names of the commands of `origin` the unfiltered menu lists, with a '*' after a
    /// workflow's.
    fn group(catalog: &Catalog, origin: Origin) -> Vec<String> {
        (catalog.listed().into_iter())
            .map(|found| catalog.get(found.index))
            .filter(|command| command.origin == origin)
            .map(|command| {
                let mark = if is_workflow(command) { "*" } else { "" };
                format!("{}{mark}", command.name)
            })
            .collect()
    }

    /// F12 R80 (fixtures/background/workflow-commands-120x40.json, t-menu and t-names): a
    /// workflow's command is listed with its source's commands; a command or a skill of a file
    /// keeps its name; a project's workflow gets none for a built-in command's name or alias, but
    /// for a bundled skill's; a user's is listed before the built-in command of its name.
    #[test]
    fn workflows_take_their_places_among_the_commands() {
        let catalog = Catalog::new(
            vec![contributed("own58", Origin::User, false)],
            vec![
                contributed("cmd58", Origin::Project, false),
                contributed("clash58", Origin::Project, false),
                contributed("skill58", Origin::Project, true),
            ],
            false,
        )
        .with_workflows(vec![
            flow("clash58", Origin::Project, None),
            flow("debug", Origin::Project, None),
            flow("flow58", Origin::Project, None),
            flow("help", Origin::Project, None),
            flow("quit", Origin::Project, None),
            flow("skill58", Origin::Project, None),
            flow("status", Origin::User, None),
            flow("user58", Origin::User, None),
        ]);

        assert_eq!(
            group(&catalog, Origin::User),
            ["own58", "status*", "user58*"]
        );
        assert_eq!(
            group(&catalog, Origin::Project),
            ["clash58", "cmd58", "debug*", "flow58*", "skill58"]
        );
        assert!(!group(&catalog, Origin::Prompt).contains(&"debug".to_owned()));
        assert!(group(&catalog, Origin::Local).contains(&"status".to_owned()));
        assert!(is_workflow(catalog.find("status").unwrap()));
        assert!(is_workflow(catalog.find("debug").unwrap()));
        assert!(!is_workflow(catalog.find("help").unwrap()));
        assert_eq!(catalog.find("quit").unwrap().name, "exit");
        assert_eq!(catalog.kept_from_workflows(), ["help", "quit"]);
        assert_eq!(
            catalog.workflows(),
            ["clash58", "debug", "flow58", "skill58", "status", "user58"]
        );
        let first = catalog.get(catalog.search("status")[0].index);
        assert!(is_workflow(first), "{}", first.description);
    }

    /// A plugin's workflow comes after the custom ones, among the plugin's commands, and leaves
    /// the name of a custom one to it (decision D17; ADR 0097).
    #[test]
    fn a_plugins_workflow_is_listed_after_the_custom_ones() {
        let build =
            |name: &str| crate::domain::plugin::command("p", flow(name, Origin::Plugin, None));
        let catalog = Catalog::new(Vec::new(), Vec::new(), false)
            .with_workflows(vec![flow("p:taken", Origin::Project, None)])
            .with_plugins(vec![build("build"), build("taken")]);
        assert_eq!(catalog.workflows(), ["p:taken", "p:build"]);
        assert_eq!(group(&catalog, Origin::Project), ["p:taken*"]);
        assert_eq!(group(&catalog, Origin::Plugin), ["p:build*"]);
        assert_eq!(catalog.find("p:taken").unwrap().origin, Origin::Project);
    }

    /// A built-in command's name is one in another letter case or with characters that do not
    /// show as well, and the warning names each once, as the built-in command is named
    /// (chunk-apeq4vjx.js `L_e`, `namesKeptFromWorkflows`; chunk-de30x3em.js `$u`).
    #[test]
    fn a_projects_workflow_cannot_dress_up_a_built_in_name() {
        let catalog = Catalog::new(Vec::new(), Vec::new(), false).with_workflows(vec![
            flow("Help", Origin::Project, None),
            flow("he\u{200b}lp", Origin::Project, None),
            flow("QUIT", Origin::Project, None),
            flow("Debug", Origin::Project, None),
            flow("Status", Origin::User, None),
        ]);
        assert_eq!(catalog.kept_from_workflows(), ["help", "quit"]);
        assert_eq!(group(&catalog, Origin::Project), ["Debug*"]);
        assert_eq!(group(&catalog, Origin::User), ["Status*"]);
    }

    /// Names the comparator gives bundled skills, which this setup does not register, are free
    /// for a workflow, unlike those of its built-in command table (chunk-n9vwwz42.js;
    /// chunk-apeq4vjx.js `pfd` and `L_e`).
    #[test]
    fn a_projects_workflow_takes_a_bundled_skills_name() {
        let catalog = Catalog::new(Vec::new(), Vec::new(), false).with_workflows(vec![
            flow("design", Origin::Project, None),
            flow("schedule", Origin::Project, None),
            flow("teleport", Origin::Project, None),
        ]);
        assert_eq!(catalog.kept_from_workflows(), ["teleport"]);
        assert_eq!(group(&catalog, Origin::Project), ["design*", "schedule*"]);
        assert!(is_workflow(catalog.find("schedule").unwrap()));
    }

    /// The Markdown commands of every source are registered by name, after the skills, so equal
    /// matches of a filter come in that order (fixtures/background/workflow-commands-120x40.json,
    /// t-menu, q58; chunk-apeq4vjx.js `hqi`). Of one name the user's still wins.
    #[test]
    fn commands_of_files_are_registered_by_name_whatever_their_source() {
        let catalog = Catalog::new(
            vec![
                contributed("own58", Origin::User, false),
                contributed("twin58", Origin::User, false),
            ],
            vec![
                contributed("cmd58", Origin::Project, false),
                contributed("skill58", Origin::Project, true),
                contributed("twin58", Origin::Project, false),
            ],
            false,
        );
        let registered: Vec<&str> = catalog.prompt_files().map(|(name, _)| name).collect();
        assert_eq!(registered, ["skill58", "cmd58", "own58", "twin58"]);
        assert_eq!(catalog.find("twin58").unwrap().origin, Origin::User);
    }

    /// /reload-skills counts each contribution, a workflow that a file's command stands for
    /// included, as it counts two files of one name (chunk-wgycgjk1.js `Ibe`; the /skills panel
    /// of t-panels lists both).
    #[test]
    fn a_workflow_behind_a_command_is_counted_too() {
        let catalog = Catalog::new(
            Vec::new(),
            vec![contributed("clash58", Origin::Project, false)],
            false,
        )
        .with_workflows(vec![flow("clash58", Origin::Project, None)]);
        assert_eq!(catalog.reloadable_prompts()["clash58"], 2);
    }

    /// A name with a space or an '@' gets no command for the user, though the Model may load it,
    /// and a built-in workflow that disables Model selection is the user's alone
    /// (workflow-commands-print.json, p-words, p-skill-words and p-skill-deep).
    #[test]
    fn a_workflows_name_and_definition_decide_who_may_run_it() {
        let stand_in = NamedWorkflow {
            name: "deep-research".into(),
            description: "Stand-in".into(),
            when_to_use: None,
            phases: Vec::new(),
        };
        let catalog = Catalog::new(Vec::new(), Vec::new(), false).with_workflows(vec![
            stand_in.command(Origin::Prompt, PathBuf::new(), false),
            flow("two words58", Origin::Project, None),
            flow("at@58", Origin::Project, None),
            flow("isolate\u{2066}58", Origin::Project, None),
            flow("tag\u{e0041}58", Origin::Project, None),
        ]);

        for hidden in [
            "two words58",
            "at@58",
            "isolate\u{2066}58",
            "tag\u{e0041}58",
        ] {
            assert_eq!(catalog.find(hidden), None);
            assert!(catalog.model_prompt(hidden).is_ok(), "{hidden}");
            assert!(!catalog.workflows().contains(&hidden.to_owned()));
        }
        assert!(catalog
            .search("58")
            .iter()
            .all(|found| !is_workflow(catalog.get(found.index))));
        assert!(catalog.find("deep-research").is_some());
        assert_eq!(
            catalog.model_prompt("deep-research"),
            Err(SkillError::Disabled)
        );
        assert!(!catalog.skill_listing().contains("deep-research"));
    }

    /// The Skill tool's listing names the files' prompts first, then the workflows, each with
    /// when it applies (workflow-commands-print.json, p-flow, `listing`).
    #[test]
    fn the_listing_tells_when_a_workflow_applies() {
        let catalog = Catalog::new(
            vec![contributed("own58", Origin::User, false)],
            Vec::new(),
            false,
        )
        .with_workflows(vec![
            flow("flow58", Origin::Project, Some("Use it then.")),
            flow("plain58", Origin::Project, None),
        ]);

        let listing = catalog.skill_listing();
        let rows: Vec<&str> = listing
            .lines()
            .filter(|row| row.starts_with("- "))
            .collect();
        assert_eq!(
            rows,
            [
                "- own58: File own58",
                "- flow58: Marker flow58 - Use it then.",
                "- plain58: Marker plain58",
            ]
        );
    }

    #[test]
    fn the_menu_lists_local_then_user_then_project_then_prompt_commands() {
        let project = Command {
            origin: Origin::Project,
            ..user("build", "Build the probe workspace.")
        };
        let catalog = Catalog::new(vec![user("deploy", "Deploy")], vec![project], false);
        let listed = names(&catalog, &catalog.listed());
        assert_eq!(listed.len(), 68);
        assert!(!listed.iter().any(|name| name == "models"));
        assert_eq!(listed[..3], ["add-dir", "auto-mode-setup", "autocompact"]);
        assert_eq!(listed[58..61], ["workflows", "deploy", "build"]);
        assert_eq!(
            listed[61..],
            [
                "batch",
                "debug",
                "init",
                "insights",
                "loop",
                "statusline",
                "team-onboarding"
            ]
        );
        let classic = Catalog::new(Vec::new(), Vec::new(), true);
        assert_eq!(classic.listed().len(), 65);
        // loop-print.json, loop-cron-off: with the Cron tools off /loop is not offered; a file
        // of that name stays.
        let file = Command {
            file: Some(PromptFile {
                path: "commands/loop.md".into(),
                skill: false,
                user_invocable: true,
                model_invocable: false,
                workflow: None,
            }),
            ..user("loop", "The user's own")
        };
        let without = Catalog::new(Vec::new(), Vec::new(), false).without("loop");
        assert_eq!(without.find("loop"), None);
        // Every built-in but that one.
        assert_eq!(without.listed().len(), 65);
        let own = Catalog::new(vec![file.clone()], Vec::new(), false).without("loop");
        assert_eq!(own.find("loop"), Some(&file));
    }

    #[test]
    fn a_filter_ranks_names_aliases_and_description_words() {
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let search = |query: &str| names(&catalog, &catalog.search(query));
        assert_eq!(
            search("he"),
            [
                "help",
                "theme",
                "rewind",
                "tasks",
                "debug",
                "fork",
                "subtask",
                "team-onboarding"
            ]
        );
        assert_eq!(search("new"), ["clear (new)", "fork", "cd", "init"]);
        assert_eq!(search("qui"), ["exit (quit)"]);
        assert_eq!(search("exit"), ["exit", "context"]);
        assert_eq!(
            search("mo")[..4],
            ["model", "mobile", "auto-mode-setup", "memory"]
        );
        assert_eq!(search("model")[0], "model");
        assert!(!search("models").iter().any(|name| name == "models"));
        assert_eq!(search("rese")[0], "clear (reset)");
        assert_eq!(search("ren"), ["rename", "tui"]);
        assert_eq!(search("quit"), ["exit (quit)"]);
        assert!(search("nosuchcommand").is_empty());
        assert!(search("hxe").is_empty());
    }

    /// filter-tie-order-classic-120x40.json: every filter that lists /batch, whose description
    /// it finds by words the menu row does not have, and where among the built-in commands.
    #[test]
    fn a_filter_finds_batch_by_its_longer_description() {
        let recorded: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/discovery/filter-tie-order-classic-120x40.json"
        ))
        .unwrap();
        let catalog = Catalog::new(Vec::new(), Vec::new(), true);
        let mut filters = Vec::new();
        for step in recorded["launches"][0]["steps"].as_array().unwrap() {
            let Some(rows) = step["rowsChanged"].as_object() else {
                continue;
            };
            let mut rows: Vec<(usize, &str)> = (rows.iter())
                .filter_map(|(row, text)| {
                    let text = text.as_str()?.trim_start_matches([' ', '❯']);
                    let name = text.split(' ').next()?.strip_prefix('/')?;
                    Some((row.parse().ok()?, name))
                })
                .collect();
            rows.sort();
            let Some(at) = rows.iter().position(|(_, name)| *name == "batch") else {
                continue;
            };
            let query = step["draft"].as_str().unwrap().strip_prefix('/').unwrap();
            let found = names(&catalog, &catalog.search(query));
            let place = |wanted: &str| {
                let mut found = found.iter().map(|name| name.split(' ').next().unwrap());
                found.position(|name| name == wanted)
            };
            let batch = place("batch").unwrap_or_else(|| panic!("/{query}: {found:?}"));
            for (n, (_, name)) in rows.iter().enumerate() {
                // The other bundled skills and the commands Ryuzi words itself aside.
                let same = catalog
                    .find(name)
                    .is_some_and(|c| c.origin == Origin::Local);
                if let Some(other) = place(name).filter(|_| same && n != at) {
                    assert_eq!(other < batch, n < at, "/{query}: /{name}, {found:?}");
                }
            }
            filters.push(query);
        }
        assert_eq!(
            filters,
            ["pl", "ex", "ch", "ag", "pr", "wo", "ba", "th", "ac", "the", "res"]
        );
    }

    #[test]
    fn user_and_project_commands_are_filtered_with_the_built_in_ones() {
        let project = |name: &str| Command {
            origin: Origin::Project,
            ..user(name, "Project")
        };
        let catalog = Catalog::new(
            vec![
                user("aaa-probe", "Probe command whose name sorts first"),
                user("deploy", "Deploy the probe build to a target"),
                user("review-pr", "Review a pull request (user copy)"),
                user("zz-plain", "Summarize the probe notes in one paragraph."),
            ],
            vec![
                project("build"),
                project("frontend:component"),
                project("frontend:forms:field"),
                project("review-pr"),
            ],
            false,
        );
        let search = |query: &str| names(&catalog, &catalog.search(query));
        assert_eq!(search("dep"), ["deploy"]);
        assert_eq!(search("zz"), ["zz-plain"]);
        assert_eq!(search("rev"), ["review-pr"]);
        assert_eq!(
            search("front"),
            ["frontend:component", "frontend:forms:field"]
        );
        assert_eq!(
            search("frontend:f"),
            ["frontend:forms:field", "frontend:component"]
        );
        let listed = names(&catalog, &catalog.listed());
        assert_eq!(
            listed[57..66],
            [
                "usage",
                "workflows",
                "aaa-probe",
                "deploy",
                "review-pr",
                "zz-plain",
                "build",
                "frontend:component",
                "frontend:forms:field"
            ]
        );
    }

    #[test]
    fn a_user_command_hides_the_project_command_of_its_name() {
        let project = Command {
            origin: Origin::Project,
            ..user("review-pr", "Project copy")
        };
        let catalog = Catalog::new(vec![user("review-pr", "User copy")], vec![project], false);
        let found = catalog.search("rev");
        assert_eq!(found.len(), 1);
        assert_eq!(catalog.get(found[0].index).description, "User copy");
        assert_eq!(catalog.find("quit").map(|c| c.name.as_str()), Some("exit"));
    }

    #[test]
    fn a_typed_name_names_a_command_only_in_its_own_case() {
        // '/EXIT' with the menu closed is an unknown command in the comparator (evidence
        // 72a1d676, case120).
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let named = |name: &str| catalog.find(name).map(|command| command.name.as_str());
        assert_eq!(named("exit"), Some("exit"));
        assert_eq!(named("quit"), Some("exit"));
        assert_eq!(named("EXIT"), None);
        assert_eq!(named("Quit"), None);
    }

    #[test]
    fn only_a_word_of_name_characters_after_the_slash_opens_the_menu() {
        // A second '/' opens no menu (evidence of the wave 7 parity check, slash120).
        assert!(is_name(""));
        assert!(is_name("frontend:forms_f.1-x"));
        assert!(!is_name("/dep"));
        assert!(!is_name("d/dep"));
        assert!(!is_name("é"));
    }

    #[test]
    fn a_query_leads_when_a_name_or_alias_or_their_end_from_a_part_starts_with_it() {
        let catalog = Catalog::new(
            vec![user("probe-command-with-a-long-name", "Long")],
            Vec::new(),
            false,
        );
        let leads_with = |name: &str, query: &str| leads(catalog.find(name).unwrap(), query);
        assert!(leads_with("help", "he"));
        assert!(leads_with("help", " HEL "));
        assert!(leads_with("clear", "rese"));
        assert!(leads_with("probe-command-with-a-long-name", "probe-c"));
        assert!(leads_with("probe-command-with-a-long-name", "command-w"));
        assert!(leads_with("probe-command-with-a-long-name", "longname"));
        assert!(!leads_with("help", "helx"));
        assert!(!leads_with("rename", "rene"));
        assert!(!leads_with("probe-command-with-a-long-name", "probe-ce"));
        assert!(!leads_with("help", "-"));
    }

    #[test]
    fn an_unknown_name_suggests_the_nearest_name_or_alias() {
        // Measured in the comparator (evidence 53c4d5d6, md120): within two edits, the
        // nearest; between equals, the first in registry order, a command's name before its
        // aliases.
        let catalog = Catalog::new(vec![user("zz-plain", "Plain")], Vec::new(), false);
        let suggest = |name: &str| catalog.suggest(name);
        assert_eq!(suggest("helx").as_deref(), Some("help"));
        assert_eq!(suggest("hlep").as_deref(), Some("help"));
        assert_eq!(suggest("qiut").as_deref(), Some("quit"));
        assert_eq!(suggest("claer").as_deref(), Some("clear"));
        assert_eq!(suggest("exot").as_deref(), Some("exit"));
        assert_eq!(suggest("stat").as_deref(), Some("stats"));
        assert_eq!(suggest("ab").as_deref(), Some("cd"));
        assert_eq!(suggest("zzz-plain").as_deref(), Some("zz-plain"));
        assert_eq!(suggest("nosuch"), None);
        assert_eq!(suggest("xyzzyq"), None);
        assert_eq!(Catalog::default().suggest("help"), None);
    }

    #[test]
    fn hints_and_aliases_are_the_comparators() {
        // Every built-in name and alias typed with a space, and every alias as a filter, in the
        // comparator (evidence 53c4d5d6, hints120).
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let hint = |name: &str| catalog.find(name).and_then(|command| command.hint.clone());
        assert_eq!(
            hint("resume").as_deref(),
            Some("[session ID or search term]")
        );
        assert_eq!(
            hint("continue").as_deref(),
            Some("[session ID or search term]")
        );
        assert_eq!(hint("auto-mode-setup"), None);
        assert_eq!(hint("focus"), None);
        assert_eq!(hint("share").as_deref(), Some("[report]"));
        let named = |alias: &str| catalog.find(alias).map(|command| command.name.as_str());
        assert_eq!(named("share"), Some("bug"));
        assert_eq!(names(&catalog, &catalog.search("share"))[0], "bug (share)");
    }

    #[test]
    fn a_filtered_entry_shows_the_first_alias_the_query_starts_even_when_its_name_does_too() {
        // The comparator's classic filters for '/pl' and '/b' (evidence 53c4d5d6, letters).
        let catalog = Catalog::new(Vec::new(), Vec::new(), true);
        assert_eq!(
            names(&catalog, &catalog.search("pl")),
            [
                "plan",
                "plugin (plugins)",
                "reload-plugins",
                "batch",
                "usage"
            ]
        );
        assert_eq!(
            names(&catalog, &catalog.search("b"))[..5],
            ["btw", "bug", "batch", "branch", "background (bg)"]
        );
        assert_eq!(names(&catalog, &catalog.search("he"))[0], "help");
    }

    #[test]
    fn compound_words_are_added_without_separators() {
        assert_eq!(
            description_text("Set how full the context gets before auto-summarizing"),
            "set how full the context gets before auto-summarizing autosummarizing"
        );
        assert_eq!(word_hits("copy this here and here, help", &['h', 'e']), 2);
    }

    #[test]
    fn hidden_commands_are_listed_only_for_their_exact_name() {
        // ADR 0038, evidence 72a1d676 (hidden120) and unavailable-commands.json.
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let search = |query: &str| names(&catalog, &catalog.search(query));
        assert_eq!(search("agents")[0], "agents");
        assert_eq!(search("AGENTS")[0], "agents");
        assert!(!search("agent").contains(&"agents".to_string()));
        assert_eq!(search("heapdump"), ["heapdump"]);
        assert!(search("upgrade").is_empty());
        let listed = names(&catalog, &catalog.listed());
        for hidden in [
            "agents",
            "heapdump",
            "sandbox",
            "__remote-workflow",
            "upgrade",
        ] {
            assert!(!listed.contains(&hidden.to_string()), "{hidden} is listed");
        }
        assert_eq!(catalog.suggest("heapdum"), None);
        assert_eq!(catalog.suggest("upgrad"), None);
        let upgrade = catalog.find("upgrade").unwrap();
        assert_eq!(
            (upgrade.listing(), upgrade.hosted()),
            (Listing::Never, true)
        );
        assert!(catalog.find("feedback").unwrap().hosted());
        assert!(!catalog.find("login").unwrap().hosted());
        assert_eq!(catalog.find("extra-usage"), None);
    }

    #[test]
    fn the_off_for_setup_names_are_never_listed_and_serve_the_hosted_service() {
        // fixtures/discovery/slash-args-row-120x40.json: the comparator refuses each of these
        // names, typed in full, for want of its vendor's subscription, first-party API,
        // nonessential traffic or feature flags (a static reading of its table), and never lists
        // them. Ryuzi gives ADR 0038's line for each; /logout is Ryuzi's own (ADR 0035).
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let listed = names(&catalog, &catalog.listed());
        for name in [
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
        ] {
            let command = catalog.find(name).unwrap_or_else(|| panic!("/{name}"));
            assert_eq!(
                (command.listing(), command.hosted()),
                (Listing::Never, true)
            );
            let found = names(&catalog, &catalog.search(name));
            assert!(!found.contains(&name.to_string()), "/{name} in {found:?}");
            assert!(!listed.contains(&name.to_string()), "/{name}");
        }
        // Hidden /design stays out. Listed /debug is two edits away.
        assert_eq!(catalog.suggest("desig").as_deref(), Some("debug"));
        assert!(!catalog.find("logout").unwrap().hosted());
        assert_eq!(catalog.find("Upgrade"), None);
    }

    #[test]
    fn effort_lists_its_accepted_levels_and_commands_without_choices_list_none() {
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let effort = catalog.find("effort").unwrap();
        assert_eq!(
            effort.choices(),
            ["low", "medium", "high", "xhigh"].as_slice()
        );
        assert!(catalog.find("theme").unwrap().choices().is_empty());
    }

    #[test]
    fn color_lists_its_choices_and_refuses_others() {
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let color = catalog.find("color").unwrap();
        assert_eq!(
            color.hint.as_deref(),
            Some(format!("[{}]", color.choices().join("|")).as_str())
        );
        assert_eq!(color.refusal("red"), None);
        assert_eq!(color.refusal(""), None);
        assert_eq!(
            color.refusal("mauve").as_deref(),
            Some("\"mauve\" isn't an available color. Options: red, blue, green, yellow, purple, orange, pink, cyan, default")
        );
        assert!(catalog.find("theme").unwrap().choices().is_empty());
    }

    /// slash-stop-120x40.json: a background Session's shell has `/stop`; no other shell does.
    #[test]
    fn stop_is_a_command_of_a_background_session_only() {
        let plain = Catalog::new(Vec::new(), Vec::new(), false);
        assert!(plain.find("stop").is_none());
        let background = plain.in_background_session();
        let stop = background.find("stop").expect("/stop");
        assert_eq!(
            stop.description,
            "Stop this background session; transcript and worktree are kept"
        );
        assert_eq!(stop.listing(), Listing::Listed);
    }
}
