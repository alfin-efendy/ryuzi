use super::{policy::start_mode, wildcard};
use crate::domain::proactivity;
use std::path::{Path, PathBuf};

/// A permission mode. Ryuzi offers these five, and no auto mode (ADR 0025).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Default,
    AcceptEdits,
    Plan,
    DontAsk,
    BypassPermissions,
}

impl Mode {
    /// The mode a `--permission-mode` value or a `defaultMode` setting names; `manual` is help's
    /// name for `default` (fixtures/settings/permission-default-mode-print.json).
    pub fn parse(value: &str) -> Option<Mode> {
        Some(match value {
            "default" | "manual" => Mode::Default,
            "acceptEdits" => Mode::AcceptEdits,
            "plan" => Mode::Plan,
            "dontAsk" => Mode::DontAsk,
            "bypassPermissions" => Mode::BypassPermissions,
            _ => return None,
        })
    }

    /// The mode's name in records.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Default => "default",
            Mode::AcceptEdits => "acceptEdits",
            Mode::Plan => "plan",
            Mode::DontAsk => "dontAsk",
            Mode::BypassPermissions => "bypassPermissions",
        }
    }

    /// Whether the mode allows more than `other` (chunk-4z78tg5j.js `W_`).
    pub fn widens(self, other: Mode) -> bool {
        let rank = |mode| match mode {
            Mode::Plan => 0,
            Mode::Default | Mode::DontAsk => 1,
            Mode::AcceptEdits => 2,
            Mode::BypassPermissions => 3,
        };
        rank(self) > rank(other)
    }
}

/// The permission mode a `--agents` definition names for the sub-agents of its type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclaredMode {
    Mode(Mode),
    /// `auto`, which Ryuzi does not have (ADR 0025).
    Auto,
}

impl DeclaredMode {
    pub fn parse(value: &str) -> Option<DeclaredMode> {
        match value {
            "auto" => Some(DeclaredMode::Auto),
            value => Mode::parse(value).map(DeclaredMode::Mode),
        }
    }

    /// The mode the sub-agent runs in when the conversation that starts it is in `session`: the
    /// one named, while that conversation is in default or dontAsk. In any other mode it keeps
    /// that one, as it does when the definition names bypassPermissions, which only a Session in
    /// that mode gives, or a mode Ryuzi does not have (fixtures/background/agent-modes-print.json,
    /// foreground; chunk-4zpg8dzx.js, `es` and `zl`; chunk-4z78tg5j.js, `$Gn`; chunk-apeq4vjx.js,
    /// `cei`).
    pub fn within(self, session: Mode) -> Mode {
        match (session, self) {
            (_, DeclaredMode::Auto | DeclaredMode::Mode(Mode::BypassPermissions)) => session,
            (Mode::Default | Mode::DontAsk, DeclaredMode::Mode(named)) => named,
            (Mode::Plan | Mode::AcceptEdits | Mode::BypassPermissions, _) => session,
        }
    }
}

/// Where a rule comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// `--allowedTools` or `--disallowedTools`.
    CliArg,
    User,
    Project,
    Local,
    /// A grant the user gave at a prompt for the rest of the Session.
    Session,
    /// What the command that started the Turn may do unasked, until the next Turn starts
    /// (fixtures/terminal/statusline-setup-120x40.json).
    Command,
}

/// The list a rule belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Allow,
    Ask,
    Deny,
}

impl Kind {
    /// The kind as the settings files and the /permissions panel name it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Allow => "allow",
            Kind::Ask => "ask",
            Kind::Deny => "deny",
        }
    }
}

/// A permission rule: a tool's name, and what its parentheses hold, if anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub tool: String,
    pub content: Option<String>,
}

impl Rule {
    /// `Tool` or `Tool(content)`. Empty parentheses and `(*)` name the whole tool. A tool
    /// server's tool is `mcp__<server>__<tool>`; `mcp__<server>` and `mcp__<server>__*` name
    /// the whole server, `mcp__*` and `mcp__*__*` every server.
    pub fn parse(text: &str) -> Option<Rule> {
        let text = text.trim();
        let (tool, content) = match text.split_once('(') {
            Some((tool, rest)) => (tool.trim(), Some(rest.strip_suffix(')')?)),
            None => (text, None),
        };
        let name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '*');
        if tool.is_empty() || !tool.chars().all(name) {
            return None;
        }
        // Neither MCP names nor patterns take parentheses, even empty ones or (*).
        if content.is_some() && (tool.starts_with("mcp__") || tool.contains('*')) {
            return None;
        }
        Some(Rule {
            tool: tool.to_owned(),
            content: content
                .filter(|content| !content.is_empty() && *content != "*")
                .map(str::to_owned),
        })
    }

    /// The rules of a `--allowedTools` or `--disallowedTools` value: separated by commas or
    /// spaces outside parentheses. Text that is not a rule is left out.
    pub fn list(value: &str) -> Vec<Rule> {
        let mut rules = Vec::new();
        let mut depth = 0usize;
        let mut current = String::new();
        for c in value.chars() {
            match c {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                ',' | ' ' if depth == 0 => {
                    rules.extend(Rule::parse(&current));
                    current.clear();
                    continue;
                }
                _ => {}
            }
            current.push(c);
        }
        rules.extend(Rule::parse(&current));
        rules
    }

    /// The rule as a settings file writes it.
    pub fn text(&self) -> String {
        match &self.content {
            Some(content) => format!("{}({content})", self.tool),
            None => self.tool.clone(),
        }
    }
}

/// The permission settings of one source: its rule lists, its default mode and whether it
/// disables bypassPermissions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceSettings {
    pub allow: Vec<Rule>,
    pub deny: Vec<Rule>,
    pub ask: Vec<Rule>,
    /// `permissions.defaultMode`: `Some(None)` for a value that names a mode Ryuzi does not
    /// offer (`auto`, ADR 0025).
    pub default_mode: Option<Option<Mode>>,
    pub disable_bypass: bool,
    /// `permissions.additionalDirectories`, as written.
    pub directories: Vec<String>,
}

/// The command line's permissions and the local settings file's status at launch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Launch {
    /// Whether Git lists the Workspace's local settings file in its index.
    pub local_tracked: bool,
    /// `--dangerously-skip-permissions`.
    pub skip: bool,
    /// Offer bypass in the interactive cycle without selecting it.
    pub allow_skip: bool,
    /// A disable from an explicit settings argument.
    pub disable_bypass: bool,
    /// Consent verified by the shell at startup, never supplied by an option.
    pub bypass_confirmed: bool,
    /// `--permission-mode`.
    pub mode: Option<Mode>,
    /// `--proactivity`.
    pub proactivity: Option<proactivity::Level>,
    /// The mode the agent view carried to a Session it dispatched
    /// (`--inherit-permission-mode`), used only when nothing else names one.
    pub inherited: Option<Mode>,
    /// `--allowedTools` and `--disallowedTools`.
    pub allow: Vec<Rule>,
    pub deny: Vec<Rule>,
    /// `--add-dir`, as written.
    pub directories: Vec<String>,
}

impl Launch {
    pub fn bypass_disabled(&self, sources: &[(Source, &SourceSettings)]) -> bool {
        self.disable_bypass || sources.iter().any(|(_, s)| s.disable_bypass)
    }

    /// The mode `--proactivity` starts the Session in where the launch names none. It stands over
    /// the settings' default mode and a reopened journal's saved mode.
    pub fn level_mode(&self) -> Option<Mode> {
        let named = self.skip || self.mode.is_some();
        self.proactivity.filter(|_| !named)?.start_mode()
    }

    /// Drops the level where the variables `var` turn the levels off, and says whether the launch
    /// then starts in the default mode in the place of `ask`, as if it named that mode
    /// (chunk-8wnzpmd9.js `wl`; proactivity-120x40.json, tty-disable).
    pub fn settle_proactivity(&mut self, var: impl Fn(&str) -> Option<String>) -> bool {
        if !proactivity::turned_off(var) {
            return false;
        }
        let asked = self.level_mode() == Some(Mode::Default);
        self.proactivity = None;
        if asked {
            self.mode = Some(Mode::Default);
        }
        asked
    }

    pub fn requests_bypass(&self, sources: &[(Source, &SourceSettings)]) -> bool {
        start_mode(self, sources, false) == Mode::BypassPermissions
    }

    /// Before trust, neither the shared file nor a tracked local file can grant access.
    pub fn accepts_grants(&self, source: Source, trusted: bool) -> bool {
        match source {
            Source::Project => trusted,
            Source::Local => trusted || !self.local_tracked,
            _ => true,
        }
    }
}

/// Why a typed allow cannot settle a path. Only measured refusals
/// change the message shown for an otherwise unanswered question.
#[derive(Debug, PartialEq, Eq)]
pub enum HookBlock {
    Ordinary,
    Write(PathBuf),
    Sensitive(PathBuf),
    Symlink { path: PathBuf, target: PathBuf },
}

/// The server name in the advertised tool name. Distinct configured names
/// can have the same spelling after normalization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpServer<'a> {
    Unique(&'a str),
    Ambiguous(&'a str),
}

/// A call as the policy judges it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call<'a> {
    /// A shell command.
    Bash(&'a str),
    /// A change to a file by the tool named, Write or Edit, at a resolved path.
    Edit {
        tool: &'a str,
        path: &'a Path,
    },
    /// A read of a file at a resolved path.
    Read(&'a Path),
    Skill {
        name: &'a str,
        description: &'a str,
        declares_tools: bool,
        /// A named workflow's command, whose description the dialog draws behind a rule.
        workflow: bool,
    },
    /// A fetch of the named host.
    WebFetch(&'a str),
    WebSearch,
    ToolSearch,
    /// A stop of a background command the Session holds.
    TaskStop,
    /// A Workflow call: with the name it runs, or with an inline script only.
    Workflow {
        name: Option<&'a str>,
    },
    Mcp {
        name: &'a str,
        server: McpServer<'a>,
        /// Whether the server says that the tool only reads. It counts in plan mode alone.
        read_only: bool,
    },
}

/// The decision for one call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow(Grant),
    Deny(Denial),
    Ask(Ask),
}

/// Why a call may run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grant {
    /// An allow rule from this source.
    Rule(Source),
    /// The permission mode.
    Mode,
    /// The interactive Session's own plan file.
    PlanFile,
    /// A read inside a working directory.
    Workspace,
    /// A workflow script a Session saved.
    SavedScript,
}

/// Why a call is refused without asking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Denial {
    /// Loading a skill that declares tools needs a person's approval.
    Skill(String),
    SkillRule,
    /// A deny rule matches a part of this command.
    Command(String),
    /// A file rule denies a redirection. Report the command and the rule's source.
    Redirection {
        command: String,
        source: Source,
    },
    /// A deny rule matches the file.
    Path,
    /// A Read deny rule matches the file a Write or an Edit would change.
    ReadRule,
    /// A deny rule matches the fetch's host.
    Domain(String),
    /// Plan mode refuses a change to this file.
    Plan(PathBuf),
    /// dontAsk mode refuses what would need approval.
    DontAsk,
    /// A recursive forced removal of this folder, the working directory or one of its
    /// ancestors ([`super::dangerous_removal`]).
    DangerousRemoval(PathBuf),
    /// A deny rule names the workflow this Workflow call runs by name.
    WorkflowRule(String),
    /// A deny rule covers this tool of a tool server.
    ServerRule,
}

/// What a call needs approval for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// An ask rule matches.
    Rule,
    Mcp,
    Skill {
        description: String,
        workspace: PathBuf,
        declares_tools: bool,
        workflow: bool,
    },
    ToolSearch {
        rule: Rule,
        source: Source,
        workspace: PathBuf,
    },
    /// A command that changes files in the working directories: its name, the first path it
    /// changes, as judged and as the approval shows it, and the Session's working directories.
    ShellPath {
        command: String,
        path: PathBuf,
        shown: String,
        working: Vec<PathBuf>,
    },
    /// A command that reads or changes files outside every working directory: its name, the
    /// first outside path as judged and as shown, and the Session's working directories.
    ShellOutside {
        command: String,
        path: PathBuf,
        shown: String,
        working: Vec<PathBuf>,
    },
    /// A path traverses a component that may be a link.
    ShellTraversal,
    /// The first part of a pipeline that reads outside the working directories.
    OutsidePipe(String),
    EnvChdir(String),
    FindAction(String),
    /// A `cp` or `mv` (the name is given) with an option: an option may name a path the path
    /// check does not see, so the command is asked about whatever its paths are.
    ShellFlags(String),
    UnclearArithmetic,
    SuspiciousPath(PathBuf),
    /// A command no rule allows, with the part that needs approval.
    Command(String),
    /// A change to this file.
    Edit(PathBuf),
    /// A read of this file outside the working directories.
    Read(PathBuf),
    /// Only explicit permission can release the query (ADR 0053).
    WebSearch(PathBuf),
    /// A fetch of this host, optionally matched by an ask rule.
    WebFetch {
        host: String,
        rule: Option<(Rule, Source)>,
    },
    /// EnterWorktree's move into a folder outside the repository's `.ryuzi/worktrees`, or
    /// ExitWorktree's removal of work: the question's text, which is also the text of the
    /// refusal where nobody can be asked.
    Worktree(String),
    /// A workflow script to review before it runs.
    Workflow,
}

impl Rule {
    /// Only the tool part of an MCP allow rule may contain a star.
    pub fn valid_for(&self, kind: Kind) -> bool {
        kind != Kind::Allow
            || !self.tool.contains('*')
            || self
                .tool
                .strip_prefix("mcp__")
                .and_then(|rest| rest.split_once("__"))
                .is_some_and(|(server, tool)| {
                    !server.is_empty() && !server.contains('*') && !tool.is_empty()
                })
    }

    /// Rules with content always name their built-in tool literally.
    pub(super) fn names_builtin(&self, name: &str, kind: Kind) -> bool {
        self.tool == name || self.covers(name, None, kind)
    }

    /// Deny and ask patterns match the full name. An allow pattern must name
    /// the tool's unique owner before it can match the rest of the name.
    pub fn covers(&self, name: &str, server: Option<McpServer<'_>>, kind: Kind) -> bool {
        if self.content.is_some() || !self.valid_for(kind) {
            return false;
        }
        if kind != Kind::Allow && self.tool.contains('*') {
            if self.tool.starts_with("mcp__plugin_*_") {
                return wildcard(&self.tool.to_ascii_lowercase(), &name.to_ascii_lowercase());
            }
            if wildcard(&self.tool, name) {
                return true;
            }
        }
        let Some(rest) = name.strip_prefix("mcp__") else {
            return self.tool == name;
        };
        if self.tool == name && !self.tool.contains('*') {
            return kind != Kind::Allow || server.is_some();
        }
        let Some(named) = self.tool.strip_prefix("mcp__") else {
            return false;
        };
        if kind == Kind::Allow {
            let Some(McpServer::Unique(owner)) = server else {
                return false;
            };
            // A bare name containing "__" can grant only the exact tool above.
            // A server whose name contains "__" takes the explicit "__*" form.
            if !named.contains('*') {
                return !named.is_empty() && !named.contains("__") && named == owner;
            }
            let prefix = format!("{owner}__");
            let Some(tool) = rest.strip_prefix(&prefix) else {
                return false;
            };
            // `mcp__S__*` names the whole server S. Read as a pattern it also allows the
            // tools of the server it starts with: `mcp__ts__x__*` allows `x__echo` of `ts`
            // (measurement server-rules, case p-allow-nested).
            if named.strip_suffix("__*") == Some(owner) {
                return true;
            }
            return named
                .strip_prefix(&prefix)
                .is_some_and(|pattern| wildcard(pattern, tool));
        }

        // A deny or ask covers both the owner and every name continuing the
        // server prefix (measurement server-rules, case n-deny-short).
        let named = named.strip_suffix("__*").unwrap_or(named);
        if named.is_empty() {
            return false;
        }
        named == "*"
            || matches!(server, Some(McpServer::Unique(o) | McpServer::Ambiguous(o)) if o == named)
            // A comparison with another rule can name the server itself.
            || (server.is_none() && rest == named)
            || rest.strip_prefix(named).is_some_and(|s| s.starts_with("__"))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::rule;
    use super::*;

    /// The mode a sub-agent runs in, for each mode of the conversation that starts it and each
    /// mode its definition names (fixtures/background/agent-modes-print.json, foreground, where
    /// auto is not available).
    #[test]
    fn a_definitions_mode_counts_in_a_session_in_default_or_dont_ask_alone() {
        use Mode::{AcceptEdits, BypassPermissions, Default, DontAsk, Plan};
        // In the order of the definition's mode: default, acceptEdits, plan, dontAsk,
        // bypassPermissions, auto.
        for (session, modes) in [
            (
                Default,
                [Default, AcceptEdits, Plan, DontAsk, Default, Default],
            ),
            // A definition can name a mode that asks again.
            (
                DontAsk,
                [Default, AcceptEdits, Plan, DontAsk, DontAsk, DontAsk],
            ),
            (Plan, [Plan; 6]),
            (AcceptEdits, [AcceptEdits; 6]),
            (BypassPermissions, [BypassPermissions; 6]),
        ] {
            let named = [
                "default",
                "acceptEdits",
                "plan",
                "dontAsk",
                "bypassPermissions",
                "auto",
            ];
            for (named, mode) in named.into_iter().zip(modes) {
                let declared = DeclaredMode::parse(named).unwrap();
                assert_eq!(declared.within(session), mode, "{named} in {session:?}");
            }
        }
        assert_eq!(
            DeclaredMode::parse("manual"),
            Some(DeclaredMode::Mode(Default))
        );
        for unknown in ["", "Default", "bubble", "null"] {
            assert_eq!(DeclaredMode::parse(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn rules_parse_a_tool_and_its_content() {
        assert_eq!(
            Rule::parse("Bash(mkdir marker)"),
            Some(Rule {
                tool: "Bash".into(),
                content: Some("mkdir marker".into())
            })
        );
        assert_eq!(rule("Bash").content, None);
        assert_eq!(rule("Bash()").content, None);
        assert_eq!(rule("Bash(*)").content, None);
        assert_eq!(Rule::parse("Bash(open"), None);
        assert_eq!(Rule::parse(""), None);
        assert_eq!(rule(" Edit(src/**) ").text(), "Edit(src/**)");
        assert_eq!(
            Rule::list("Bash(mkdir marker), Edit Read(~/x y/*)"),
            [
                rule("Bash(mkdir marker)"),
                rule("Edit"),
                rule("Read(~/x y/*)")
            ]
        );
    }

    #[test]
    fn modes_parse_with_manual_for_default_and_without_auto() {
        assert_eq!(Mode::parse("manual"), Some(Mode::Default));
        assert_eq!(Mode::parse("default"), Some(Mode::Default));
        assert_eq!(Mode::parse("acceptEdits"), Some(Mode::AcceptEdits));
        assert_eq!(Mode::parse("auto"), None);
        assert_eq!(Mode::parse("yolo"), None);
    }

    #[test]
    fn tool_name_patterns_allow_only_on_the_named_server() {
        let echo = "mcp__ts__echo";
        let owner = Some(McpServer::Unique("ts"));
        for pattern in ["mcp__ts__e*o", "mcp__ts__ec*", "mcp__ts__*"] {
            let allow = rule(pattern);
            assert!(allow.valid_for(Kind::Allow));
            assert!(allow.covers(echo, owner, Kind::Allow));
            assert!(!allow.covers(echo, None, Kind::Allow));
            assert!(!allow.covers(echo, Some(McpServer::Ambiguous("ts")), Kind::Allow));
            assert!(!allow.covers(echo, Some(McpServer::Unique("tu")), Kind::Allow));
            assert!(!allow.covers("mcp__tu__echo", owner, Kind::Allow));
            assert!(!allow.covers("Bash", None, Kind::Allow));
        }
        assert!(!rule("mcp__ts__f*").covers(echo, owner, Kind::Allow));
        // p-allow-nested: the whole-server form of `ts__x` is also a pattern over the tools of `ts`.
        let nested = rule("mcp__ts__x__*");
        let inner = "mcp__ts__x__echo";
        assert!(nested.covers(inner, owner, Kind::Allow));
        assert!(nested.covers(inner, Some(McpServer::Unique("ts__x")), Kind::Allow));
        assert!(!nested.covers(inner, Some(McpServer::Ambiguous("ts")), Kind::Allow));
        assert!(!nested.covers(echo, owner, Kind::Allow));
        for pattern in [
            "mcp__*",
            "mcp__*__*",
            "mcp__t*__echo",
            "mcp____*",
            "Ba*",
            "*",
        ] {
            let allow = rule(pattern);
            assert!(!allow.valid_for(Kind::Allow));
            assert!(!allow.covers(echo, owner, Kind::Allow));
            assert!(!allow.covers("Bash", None, Kind::Allow));
        }
    }

    #[test]
    fn a_rule_names_a_whole_tool_server() {
        for text in [
            "mcp__peer",
            "mcp__peer__*",
            "mcp__a__b__*",
            "mcp__*",
            "mcp__*__*",
            // p-settings-deny, p-deny-server, p-deny-two, p-deny-builtin and p-deny-anything.
            "mcp__peer__ec*",
            "mcp__pe*",
            "mcp__*__echo",
            "mcp____*",
            "mcp__peer__**",
            "Bash*",
            "*",
        ] {
            let parsed = rule(text);
            assert_eq!((parsed.tool.as_str(), &parsed.content), (text, &None));
            assert_eq!(parsed.text(), text);
        }
        for text in [
            "mcp__peer(*)",
            "mcp__peer()",
            "mcp__peer__echo(*)",
            "mcp__peer__*(x)",
            "Ba*(git *)",
            "Ba*()",
            "Ba*(*)",
            "mcp__ts__ech?",
        ] {
            assert_eq!(Rule::parse(text), None, "{text}");
        }
        assert_eq!(
            Rule::list("mcp__peer, mcp__peer__* mcp__* Bash(git *) mcp__peer(*)"),
            ["mcp__peer", "mcp__peer__*", "mcp__*", "Bash(git *)"].map(rule)
        );
    }
}
