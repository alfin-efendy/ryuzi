//! The settings' and plugins' command hooks of print mode and the
//! interactive shell (ADRs 0046 and 0052).
use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Child, ExitStatus, Stdio};
use std::sync::{LazyLock, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{
    journal::{self, Entrypoint},
    plugins, profile, safe_mode, settings, tools,
};
use crate::application::hooks::{
    AfterTool, Blocked, Completion, Context, Hook, Input, Outcome, Progress, PromptHooks,
    Responses, Verdict,
};
use crate::application::retry::Interrupt;
use crate::application::tools::{bash, Change, RunningShell};
use crate::domain::action::ToolUse;
use crate::domain::plugin::{name, Inventory, Scope, Source as PluginSource};
use crate::domain::session::Message;
use crate::domain::turn::{is_blank, is_whitespace};

#[derive(Clone)]
struct PluginEnv {
    root: String,
    data: std::path::PathBuf,
}

/// The older names of tools and the name each stands for in a matcher.
const OLDER_NAMES: [(&str, &str); 9] = [
    ("Task", "Agent"),
    ("KillShell", "TaskStop"),
    ("KillBash", "TaskStop"),
    ("ListPeers", "ListAgents"),
    ("Brief", "SendUserMessage"),
    ("ListMcpResources", "ListMcpResourcesTool"),
    ("ReadMcpResource", "ReadMcpResourceTool"),
    ("ReadMcpResourceDir", "ReadMcpResourceDirTool"),
    ("ProposeGoal", "SetGoal"),
];

/// The matcher of a group under a tool event, read as the comparator reads it.
#[derive(Clone)]
enum Matcher {
    Every,
    Names(Vec<String>),
    Pattern(regex::Regex),
    Nothing,
}

impl Matcher {
    /// `None` is an expression with look-around or a back-reference: the comparator tests
    /// it, the regex library cannot.
    fn parse(text: &str) -> Option<Self> {
        use regex_syntax::ast::{parse::Parser, ErrorKind};
        if matches!(text, "" | "*") {
            return Some(Self::Every);
        }
        if text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'|' | b',' | b' ' | b'-'))
        {
            let names: Vec<_> = text
                .split(['|', ','])
                .map(|name| name.trim_matches(' '))
                .filter(|name| !name.is_empty())
                .map(|name| {
                    let current = OLDER_NAMES.iter().find(|(older, _)| *older == name);
                    current.map_or(name, |(_, current)| current).to_owned()
                })
                .collect();
            return Some(if names.is_empty() {
                Self::Nothing
            } else {
                Self::Names(names)
            });
        }
        let text = rewrite_empty_classes(text);
        match Parser::new().parse(&text) {
            Err(error) => {
                let (before, rest) = text.split_at(error.span().start.offset);
                let untestable = match error.kind() {
                    ErrorKind::UnsupportedLookAround | ErrorKind::UnsupportedBackreference => true,
                    // A back-reference by name, which the library takes for an unknown escape.
                    ErrorKind::EscapeUnrecognized => rest.starts_with(r"\k<"),
                    _ => false,
                };
                // The first fault decides: the comparator compiles nothing after a group it
                // refuses, so such a text is not valid and nothing is told.
                if untestable && !refused_before(before) {
                    None
                } else {
                    Some(Self::Nothing)
                }
            }
            Ok(tree) if comparator_refuses(&tree) => Some(Self::Nothing),
            Ok(_) => Some(regex::Regex::new(&text).map_or(Self::Nothing, Self::Pattern)),
        }
    }

    /// A list holds whole names; an expression is tested anywhere in the name and then in
    /// each of the older names.
    fn fits<'a>(&self, name: &str, mut older: impl Iterator<Item = &'a str>) -> bool {
        match self {
            Self::Every => true,
            Self::Names(names) => names.iter().any(|listed| listed == name),
            Self::Pattern(pattern) => {
                pattern.is_match(name) || older.any(|name| pattern.is_match(name))
            }
            Self::Nothing => false,
        }
    }
}

/// The comparator closes a class at the first unescaped ']', even with no members.
/// The regex library takes that ']' for a member and allows nested classes.
fn rewrite_empty_classes(text: &str) -> String {
    let mut pattern = String::with_capacity(text.len());
    let mut chars = text.chars();
    let mut in_class = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                pattern.push(c);
                if let Some(escaped) = chars.next() {
                    pattern.push(escaped);
                }
            }
            '[' if chars.as_str().starts_with(']') => {
                chars.next();
                // Inside a class the '[' is a member and the ']' closes that class.
                pattern.push_str(if in_class { r"\[]" } else { r"[^\s\S]" });
                in_class = false;
            }
            '[' if chars.as_str().starts_with("^]") => {
                chars.next();
                chars.next();
                pattern.push_str(if in_class { r"\[^]" } else { r"[\s\S]" });
                in_class = false;
            }
            // Inside a class the comparator takes '[' for a member; the library would open
            // a nested class.
            '[' if in_class => pattern.push_str(r"\["),
            _ => {
                if c == '[' {
                    in_class = true;
                } else if c == ']' {
                    in_class = false;
                }
                pattern.push(c);
            }
        }
    }
    pattern
}

/// Whether an expression the regex library takes has syntax the comparator's engine refuses:
/// a flag group without a colon, as in `(?i)bash`, or a group named with `(?P<name>`.
fn comparator_refuses(tree: &regex_syntax::ast::Ast) -> bool {
    use regex_syntax::ast::{Ast, GroupKind};
    match tree {
        Ast::Flags(_) => true,
        Ast::Group(group) => {
            let named_with_p = matches!(
                group.kind,
                GroupKind::CaptureName {
                    starts_with_p: true,
                    ..
                }
            );
            named_with_p || comparator_refuses(&group.ast)
        }
        Ast::Repetition(repetition) => comparator_refuses(&repetition.ast),
        Ast::Alternation(alternation) => alternation.asts.iter().any(comparator_refuses),
        Ast::Concat(concat) => concat.asts.iter().any(comparator_refuses),
        _ => false,
    }
}

/// The same question as `comparator_refuses` for the part of an expression before a refusal
/// of the regex library, which has no syntax tree. Classes are read as the comparator's engine
/// reads them: a `[` inside a class opens nothing.
fn refused_before(before: &str) -> bool {
    let bytes = before.as_bytes();
    let (mut at, mut in_class) = (0, false);
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 1,
            b'[' => in_class = true,
            b']' => in_class = false,
            b'(' if !in_class && bytes.get(at + 1) == Some(&b'?') => {
                let group = &before[at + 2..];
                let after_flags =
                    group.trim_start_matches(|c: char| c.is_ascii_alphabetic() || c == '-');
                if group.starts_with('P') || after_flags.starts_with(')') {
                    return true;
                }
            }
            _ => {}
        }
        at += 1;
    }
    false
}

#[derive(Clone)]
struct Handler {
    matcher: Matcher,
    command: String,
    args: Option<Vec<String>>,
    timeout: Duration,
    plugin: Option<PluginEnv>,
}

#[derive(Default)]
pub struct Commands {
    startup: Vec<Handler>,
    resume: Vec<Handler>,
    clear: Vec<Handler>,
    prompt: Vec<Handler>,
    pre: Vec<Handler>,
    post: Vec<Handler>,
    failure: Vec<Handler>,
    stop: Vec<Handler>,
    invalid: Vec<(&'static str, String)>,
    bash: Option<std::path::PathBuf>,
    /// Whether the interactive shell runs the hooks, which their environment names.
    shell: bool,
    /// Whether `disableAllHooks` turned every hook off.
    disabled: bool,
    /// The folder of the launch, whose settings these hooks are.
    project: Option<std::path::PathBuf>,
}

#[derive(Clone, Copy)]
enum Source {
    User,
    Workspace(&'static str),
}

fn may_run_hooks(source: Source, trusted: bool) -> bool {
    match source {
        Source::User => true,
        Source::Workspace(_) => trusted,
    }
}

impl Source {
    fn read(self, workspace: &Path) -> Option<Value> {
        let file = match self {
            Self::User => settings::user_settings_file()?,
            Self::Workspace(file) => workspace.join(file),
        };
        serde_json::from_slice(&fs::read(file).ok()?).ok()
    }
}

fn command_count(settings: &Value) -> usize {
    [
        "SessionStart",
        "UserPromptSubmit",
        "PreToolUse",
        "PostToolUse",
        "PostToolUseFailure",
        "Stop",
    ]
    .into_iter()
    .filter_map(|event| settings["hooks"][event].as_array())
    .flatten()
    .flat_map(command_handlers)
    .count()
}

impl Commands {
    pub fn for_print(
        workspace: &Path,
        trusted: bool,
        loaded: &Inventory,
    ) -> (Self, Vec<(&'static str, usize)>) {
        Self::read(workspace, trusted, loaded, Entrypoint::Print)
    }

    /// The interactive shell reads the same settings and its inline plugins, with the
    /// shell's entrypoint in their environment
    /// (fixtures/extensions/user-and-flag-hooks-untrusted-120x40-and-print.json, hookEnvironment).
    pub fn for_shell(workspace: &Path, trusted: bool, loaded: &Inventory) -> Self {
        Self::read(workspace, trusted, loaded, Entrypoint::Shell).0
    }

    fn read(
        workspace: &Path,
        trusted: bool,
        loaded: &Inventory,
        entrypoint: Entrypoint,
    ) -> (Self, Vec<(&'static str, usize)>) {
        // settings-merge-print.json records both submit hooks but no source order.
        let files = [
            Source::User,
            Source::Workspace(settings::PROJECT_FILE),
            Source::Workspace(settings::LOCAL_FILE),
        ];
        let mut withheld = Vec::new();
        let empty = || Self {
            shell: entrypoint == Entrypoint::Shell,
            project: Some(workspace.to_path_buf()),
            ..Self::default()
        };
        // Safe mode runs no hook, and says nothing of those it leaves out.
        if safe_mode::on() {
            return (empty(), withheld);
        }
        let mut commands = empty();
        let mut disabled = false;
        for source in files {
            let Some(settings) = source.read(workspace) else {
                continue;
            };
            if !may_run_hooks(source, trusted) {
                if let Source::Workspace(file) = source {
                    withheld.push((file, command_count(&settings)));
                }
                continue;
            }
            // Inferred from ADR 0052, not recorded: an untrusted file cannot
            // disable or re-enable the user's hooks either.
            if let Some(value) = settings["disableAllHooks"].as_bool() {
                disabled = value;
            }
            commands.append(&settings, None);
        }
        if let Some(profile) = profile::data_dir() {
            for (plugin, file) in plugins::hook_files(loaded) {
                if !trusted && plugin.withheld() {
                    let source = match plugin.enabled.by {
                        Some(Scope::Local) => settings::LOCAL_FILE,
                        _ => settings::PROJECT_FILE,
                    };
                    if let Some((_, count)) = withheld.iter_mut().find(|(path, _)| *path == source)
                    {
                        *count += command_count(&file);
                    }
                    continue;
                }
                if disabled || (commands.shell && plugin.source != PluginSource::Inline) {
                    continue;
                }
                let folder = format!("{}-{}", plugin.name, plugin.source.suffix());
                if !name::is_plain_folder(&folder) {
                    continue;
                }
                commands.append(
                    &file,
                    Some(PluginEnv {
                        root: profile::project_key(&plugin.root),
                        data: plugins::plugins_dir(&profile).join("data").join(&folder),
                    }),
                );
            }
        }
        withheld.retain(|(_, count)| *count > 0);
        if disabled {
            return (
                Self {
                    disabled,
                    ..empty()
                },
                withheld,
            );
        }
        commands.resolve_shell();
        (commands, withheld)
    }

    fn append(&mut self, settings: &Value, plugin: Option<PluginEnv>) {
        for (event, source, handlers) in [
            ("SessionStart", Some("startup"), &mut self.startup),
            ("SessionStart", Some("resume"), &mut self.resume),
            ("SessionStart", Some("clear"), &mut self.clear),
            ("UserPromptSubmit", None, &mut self.prompt),
            ("PreToolUse", None, &mut self.pre),
            ("PostToolUse", None, &mut self.post),
            ("PostToolUseFailure", None, &mut self.failure),
            ("Stop", None, &mut self.stop),
        ] {
            for group in settings["hooks"][event].as_array().into_iter().flatten() {
                // The interactive shell takes inline shell commands only for SessionStart
                // and does not register plugin Stop handlers.
                let mut commands = command_handlers(group)
                    .filter(|h| match (self.shell, &plugin, event) {
                        (false, _, _) | (_, None, _) | (_, _, "SessionStart") => true,
                        (_, _, "Stop") => false,
                        _ => h.args.is_some(),
                    })
                    .peekable();
                if plugin.is_some() && commands.peek().is_none() {
                    continue;
                }
                if source.is_some_and(|name| !startup_matches(group.get("matcher"), name)) {
                    continue;
                }
                let matcher = match (event, group.get("matcher")) {
                    ("SessionStart" | "UserPromptSubmit" | "Stop", _) | (_, None) => Matcher::Every,
                    (_, Some(Value::String(text))) => match Matcher::parse(text) {
                        // The comparator says nothing about a group that fits no tool.
                        Some(Matcher::Nothing) => continue,
                        Some(matcher) => matcher,
                        None => {
                            self.invalid.push((event, text.clone()));
                            continue;
                        }
                    },
                    (_, Some(other)) => {
                        self.invalid.push((event, other.to_string()));
                        continue;
                    }
                };
                for mut handler in commands {
                    handler.matcher = matcher.clone();
                    handler.plugin = plugin.clone();
                    handlers.push(handler);
                }
            }
        }
    }

    fn after(&self, cwd: &Path, input: Value, interrupt: Interrupt) -> AfterTool {
        let Some(tool) = input["tool_name"].as_str() else {
            return Box::new(|_, _, _, _| Vec::new());
        };
        let matching = |handlers: &[Handler]| {
            handlers
                .iter()
                .filter(|h| h.matches(tool))
                .cloned()
                .collect::<Vec<_>>()
        };
        let success = matching(&self.post);
        let failure = matching(&self.failure);
        let bash = self.bash.clone();
        let entrypoint = self.entrypoint();
        let (cwd, launch) = (cwd.to_owned(), self.project.clone());
        Box::new(move |call, result, elapsed, mut report| {
            let (event, handlers) = match result {
                Completion::Failure(_) => ("PostToolUseFailure", failure),
                _ => ("PostToolUse", success),
            };
            if handlers.is_empty() {
                return Vec::new();
            }
            let input = post_input(input, call, result, elapsed);
            let stdin = format!("{input}\n");
            let mut notes = Vec::new();
            for handler in handlers {
                if interrupt.is_set() {
                    break;
                }
                let effort = input["effort"]["level"].as_str();
                let folders = folders(&cwd, launch.as_deref());
                let command = handler.command(bash.as_deref(), folders, effort, entrypoint);
                let output = handler.run(command, &stdin, &interrupt, false, &mut |progress| {
                    report(event, progress)
                });
                if let Some(output) = output.filter(|_| event == "PostToolUse") {
                    notes.extend(post_note(call, &handler.command, &output));
                }
            }
            notes
        })
    }

    fn entrypoint(&self) -> Entrypoint {
        match self.shell {
            true => Entrypoint::Shell,
            false => Entrypoint::Print,
        }
    }

    fn handlers(&self, hook: Hook<'_>) -> &[Handler] {
        match hook {
            Hook::SessionStart => &self.startup,
            Hook::SessionResume => &self.resume,
            Hook::SessionClear => &self.clear,
            Hook::UserPromptSubmit { .. } => &self.prompt,
            Hook::PreToolUse { .. } => &self.pre,
            Hook::Stop { .. } => &self.stop,
        }
    }

    fn resolve_shell(&mut self) {
        if [
            &self.startup,
            &self.resume,
            &self.clear,
            &self.prompt,
            &self.pre,
            &self.post,
            &self.failure,
            &self.stop,
        ]
        .into_iter()
        .flatten()
        .any(|h| h.args.is_none())
        {
            self.bash = tools::find_bash(|key| env::var(key).ok());
        }
    }
}

// posttooluse-other-tools-print.json and posttooluse-two-tool-calls-print.json.
// Replacing the event in place keeps it ahead of tool_name, as in PreToolUse.
fn post_input(
    mut input: Value,
    call: &ToolUse,
    result: Completion<'_>,
    elapsed: Duration,
) -> Value {
    input["tool_input"] = json!(call.input);
    if let Completion::Failure(error) = result {
        input["hook_event_name"] = json!("PostToolUseFailure");
        input["tool_use_id"] = json!(call.id);
        input["error"] = json!(error);
        input["is_interrupt"] = json!(false);
    } else {
        input["hook_event_name"] = json!("PostToolUse");
        input["tool_response"] = match result {
            Completion::Bash(run) => {
                bash::ran_record(call.text("command").unwrap_or_default(), run)
            }
            Completion::Background(started) => started.clone(),
            Completion::Text {
                content,
                start,
                count,
                total,
            } => json!({
                "type":"text","file":{"filePath":call.file_path(),"content":content,
                "numLines":count,"startLine":start,"totalLines":total}
            }),
            Completion::Notebook(cells) => json!({
                "type":"notebook","file":{"filePath":call.file_path(),"cells":cells}
            }),
            // Unrecorded. Only the type, path and size, never the picture's bytes.
            Completion::Image { media_type, size } => json!({
                "type":"image","file":{"type":media_type,"filePath":call.file_path(),"originalSize":size}
            }),
            Completion::Files { names, total } if call.name == "Glob" => json!({
                "filenames":names,"durationMs":elapsed.as_millis(),"numFiles":names.len(),
                "truncated":names.len()<total,"totalMatches":total,"countIsComplete":true
            }),
            Completion::Files { names, total } => json!({
                "mode":"files_with_matches","filenames":names,"numFiles":names.len(),"totalFiles":total
            }),
            // Unrecorded. The recorded Grep members, for the files with a match.
            Completion::Matches { mode, names } => json!({
                "mode":mode,"filenames":names,"numFiles":names.len(),"totalFiles":names.len()
            }),
            Completion::Change(change) => change_response(call, change),
            Completion::Failure(_) => unreachable!(),
        };
        input["tool_use_id"] = json!(call.id);
    }
    input["duration_ms"] = json!(elapsed.as_millis());
    input
}

fn change_response(call: &ToolUse, change: &Change) -> Value {
    let before = change.before.as_deref().map(String::from_utf8_lossy);
    let after = String::from_utf8_lossy(&change.after);
    if let Some(cell) = &change.cell {
        let original = before.unwrap_or_default();
        let notebook: Value =
            serde_json::from_str(original.trim_start_matches('\u{feff}')).unwrap_or_default();
        let kind = cell.old_cell_type.as_deref();
        let language = notebook
            .pointer("/metadata/language_info/name")
            .and_then(Value::as_str);
        return json!({
            "new_source":cell.new_source,"old_source":cell.old_source,
            "old_cell_type":kind,"cell_type":call.text("cell_type").or(kind),
            "language":language.unwrap_or("python"),"edit_mode":call.text("edit_mode").unwrap_or("replace"),
            "cell_id":cell.id,"error":"","notebook_path":call.file_path(),
            "original_file":original,"updated_file":after
        });
    }
    let patch = before
        .as_deref()
        .map_or_else(Vec::new, |original| patch(original, &after));
    if call.name == "Write" {
        let kind = if before.is_some() { "update" } else { "create" };
        json!({
            "type":kind,"filePath":call.file_path(),"content":after,
            "structuredPatch":patch,"originalFile":before,"userModified":false
        })
    } else {
        json!({
            "filePath":call.file_path(),"oldString":call.text("old_string"),
            "newString":call.text("new_string"),"originalFile":before,"structuredPatch":patch,
            "userModified":false,"replaceAll":call.input["replace_all"]
        })
    }
}

fn patch(before: &str, after: &str) -> Vec<Value> {
    use crate::domain::patch::{hunks, Kind};

    let mut added = 0;
    let mut removed = 0;
    let mut patch = Vec::new();
    for hunk in hunks(before, after) {
        let new_start = hunk.old_start + added - removed;
        let mut old_lines = 0;
        let mut new_lines = 0;
        let mut lines = Vec::new();
        for line in hunk.lines {
            old_lines += usize::from(line.kind != Kind::Added);
            new_lines += usize::from(line.kind != Kind::Removed);
            let prefix = match line.kind {
                Kind::Added => '+',
                Kind::Removed => '-',
                Kind::Context => ' ',
            };
            lines.push(format!("{prefix}{}", line.text));
        }
        patch.push(json!({
            "oldStart":hunk.old_start,"oldLines":old_lines,
            "newStart":new_start,"newLines":new_lines,"lines":lines
        }));
        added += new_lines;
        removed += old_lines;
    }
    patch
}

/// The members a Stop hook's input adds (fixtures/extensions/stop-hook-print.json,
/// hookRuns[].stdinJson). As the comparator's code reads, a reply of white space gives no last
/// message, and a background command's description and command keep their first 1000 units.
fn stop_input(stdin: &mut Value, active: bool, reply: &str, background: &[RunningShell]) {
    stdin["hook_event_name"] = json!("Stop");
    stdin["stop_hook_active"] = json!(active);
    let reply = reply.trim_matches(is_whitespace);
    if !reply.is_empty() {
        stdin["last_assistant_message"] = json!(reply);
    }
    let cut = |text: &str| {
        let kept = bash::utf16_prefix(text, 1000);
        match bash::utf16_len(text) - bash::utf16_len(kept) {
            0 => text.to_owned(),
            more => format!("{kept}\u{2026} [+{more} chars]"),
        }
    };
    stdin["background_tasks"] = background
        .iter()
        .map(|shell| {
            json!({
                "id":shell.id, "type":"shell", "status":"running",
                "description":cut(&shell.description), "command":cut(&shell.command)
            })
        })
        .collect();
    stdin["session_crons"] = json!([]);
}

fn post_note(call: &ToolUse, command: &str, output: &Output) -> Option<Message> {
    let name = format!("PostToolUse:{}", call.name);
    let text = match output.status.code()? {
        0 if !output.stdout_cut => {
            let json: Value = serde_json::from_slice(&output.stdout).ok()?;
            let specific = &json["hookSpecificOutput"];
            if specific["hookEventName"] != "PostToolUse" {
                return None;
            }
            let context = specific["additionalContext"]
                .as_str()
                .filter(|s| !s.is_empty())?;
            format!("{name} hook additional context: {context}")
        }
        2 if call.name == "Bash" && output.discarded == 0 && !output.stderr.is_empty() => {
            let stderr = std::str::from_utf8(&output.stderr).ok()?;
            format!("{name} hook blocking error from command: \"{command}\": [{command}]: {stderr}")
        }
        _ => return None,
    };
    Some(Message::System(text))
}

fn startup_matches(matcher: Option<&Value>, source: &str) -> bool {
    // session-start-matchers-print.json also records "start.*" matching startup.
    match matcher {
        None => true,
        Some(Value::String(pattern)) => {
            matches!(pattern.as_str(), "" | "*")
                || regex::Regex::new(&format!(r"\A(?:{pattern})\z"))
                    .is_ok_and(|re| re.is_match(source))
        }
        _ => false,
    }
}

fn command_handlers(group: &Value) -> impl Iterator<Item = Handler> + '_ {
    group["hooks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|handler| handler["type"] == "command")
        .filter_map(|handler| {
            Some(Handler {
                matcher: Matcher::Every,
                command: handler["command"].as_str()?.to_owned(),
                args: match handler.get("args") {
                    None => None,
                    Some(args) => Some(
                        args.as_array()?
                            .iter()
                            .map(|arg| arg.as_str().map(str::to_owned))
                            .collect::<Option<_>>()?,
                    ),
                },
                timeout: handler["timeout"]
                    .as_f64()
                    .and_then(|s| Duration::try_from_secs_f64(s).ok())
                    .unwrap_or(Duration::from_secs(600)),
                plugin: None,
            })
        })
}

/// The folder a hook of a Session that works in `cwd` runs in, and the project's, the launch's.
/// One that is gone, as a worktree may be, gives way to the other: a guard that cannot start would
/// let every call through.
fn folders<'a>(cwd: &'a Path, launch: Option<&'a Path>) -> (&'a Path, &'a Path) {
    let project = launch.filter(|folder| folder.is_dir()).unwrap_or(cwd);
    (if cwd.is_dir() { cwd } else { project }, project)
}

impl Handler {
    fn matches(&self, tool: &str) -> bool {
        let older = OLDER_NAMES
            .iter()
            .filter(|(_, current)| *current == tool)
            .map(|(older, _)| *older);
        self.matcher.fits(tool, older)
    }

    fn command(
        &self,
        bash: Option<&Path>,
        (cwd, project): (&Path, &Path),
        effort: Option<&str>,
        entrypoint: Entrypoint,
    ) -> std::process::Command {
        let project = profile::project_key(project);
        let mut paths = vec![("RYUZI_PROJECT_DIR", project.as_str())];
        let data;
        if let Some(plugin) = &self.plugin {
            data = profile::project_key(&plugin.data);
            paths.extend(plugins::environment(&plugin.root, &data));
        }
        let mut command = if let Some(args) = &self.args {
            // One pass: a path can itself contain dollar signs or placeholders.
            static PLACEHOLDER: LazyLock<regex::Regex> =
                LazyLock::new(|| regex::Regex::new(r"\$\{([A-Z_]+)\}").unwrap());
            let expand = |text: &str| {
                PLACEHOLDER
                    .replace_all(text, |caps: &regex::Captures<'_>| {
                        paths
                            .iter()
                            .find_map(|&(key, value)| (key == &caps[1]).then_some(value))
                            .unwrap_or(&caps[0])
                            .to_owned()
                    })
                    .into_owned()
            };
            let mut command = tools::child_command(Path::new(&expand(&self.command)), None);
            command.args(args.iter().map(|arg| expand(arg)));
            command
        } else {
            let mut command = tools::child_command(bash.expect("shell hooks require Bash"), None);
            command.args(["-c", &self.command]);
            command
        };
        command
            .current_dir(cwd)
            .env("RYUZI", "1")
            .env("RYUZI_ENTRYPOINT", entrypoint.name())
            .envs(paths)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(effort) = effort {
            command.env("RYUZI_EFFORT", effort);
        }
        command
    }

    fn run(
        &self,
        command: std::process::Command,
        stdin: &str,
        interrupt: &Interrupt,
        pre_tool: bool,
        report: &mut dyn FnMut(Progress<'_>),
    ) -> Option<Output> {
        report(Progress::Started);
        let ready = self
            .plugin
            .as_ref()
            .map_or(Ok(()), |plugin| fs::create_dir_all(&plugin.data));
        let exec = self.args.is_some() && ready.is_ok();
        let output = match ready.and_then(|()| {
            invoke(
                command,
                stdin.as_bytes(),
                self.timeout,
                interrupt,
                pre_tool.then_some(&mut *report as &mut dyn FnMut(Progress<'_>)),
            )
        }) {
            Ok(output) => output,
            Err(error) if exec && error.kind() == io::ErrorKind::NotFound => {
                report(Progress::Finished {
                    stdout: "",
                    stderr: &format!("{}: command not found\n", self.command),
                    exit_code: 127,
                    outcome: Outcome::Error,
                });
                return None;
            }
            Err(error) => {
                let timed_out = error.kind() == io::ErrorKind::TimedOut;
                let outcome = if timed_out || error.kind() == io::ErrorKind::Interrupted {
                    Outcome::Cancelled
                } else {
                    Outcome::Error
                };
                report(Progress::Finished {
                    stdout: "",
                    stderr: "",
                    exit_code: 1,
                    outcome,
                });
                if timed_out && pre_tool {
                    report(Progress::TimedOut);
                }
                return None;
            }
        };
        let exit_code = output.status.code().unwrap_or(1);
        let stderr = String::from_utf8_lossy(&output.stderr);
        report(Progress::Finished {
            stdout: &String::from_utf8_lossy(&output.stdout),
            stderr: &stderr,
            exit_code,
            outcome: if exit_code == 0 {
                Outcome::Success
            } else {
                Outcome::Error
            },
        });
        Some(output)
    }
}

/// Run in the trusted Workspace with the hook runner's process tree and bounded pipes.
pub fn status_line(
    command: &str,
    cwd: &Path,
    mut input: Value,
    account: Option<&super::plan::AccountUsage>,
    (columns, rows): (usize, usize),
    stop: &Interrupt,
) -> Option<String> {
    if let Some(limits) = account.and_then(|usage| usage.status_limits()) {
        input["rate_limits"] = limits;
    }
    let bash = tools::find_bash(|key| env::var(key).ok())?;
    let handler = Handler {
        matcher: Matcher::Every,
        command: command.to_owned(),
        args: None,
        timeout: Duration::from_secs(600),
        plugin: None,
    };
    let mut child = handler.command(
        Some(&bash),
        (cwd, cwd),
        input["effort"]["level"].as_str(),
        Entrypoint::Shell,
    );
    child
        .env("COLUMNS", columns.to_string())
        .env("LINES", rows.to_string())
        .env("RYUZI_PID", std::process::id().to_string())
        .env("RYUZI_SESSION_ATTENDED", "1")
        .env("RYUZI_CHILD_SESSION", "1");
    if let Some(id) = input["session_id"].as_str() {
        child.env("RYUZI_SESSION_ID", id);
    }
    let output = invoke(
        child,
        input.to_string().as_bytes(),
        handler.timeout,
        stop,
        None,
    )
    .ok()?;
    // Soi (chunk-apeq4vjx.js) trims each line and drops the blank ones.
    output.status.success().then(|| {
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    })
}

/// The `subagentStatusLine` command: the status line's runner without the terminal size or the
/// effort, cut at 5 s (chunk-7efwbsvy.js `Xht`, `HHo`). Its whole stdout when it exits with 0.
pub fn subagent_status_line(
    command: &str,
    cwd: &Path,
    input: &Value,
    stop: &Interrupt,
) -> Option<String> {
    // Settings commands have no owning plugin to supply these paths (VMe, ADR 0046).
    if [
        "${RYUZI_PLUGIN_ROOT}",
        "${RYUZI_PLUGIN_DATA}",
        "${CLAUDE_PLUGIN_ROOT}",
        "${CLAUDE_PLUGIN_DATA}",
    ]
    .iter()
    .any(|name| command.contains(name))
    {
        return None;
    }
    let bash = tools::find_bash(|key| env::var(key).ok())?;
    let handler = Handler {
        matcher: Matcher::Every,
        command: command.to_owned(),
        args: None,
        timeout: Duration::from_secs(5),
        plugin: None,
    };
    let mut child = handler.command(Some(&bash), (cwd, cwd), None, Entrypoint::Shell);
    child
        .env("RYUZI_PID", std::process::id().to_string())
        .env("RYUZI_SESSION_ATTENDED", "1")
        .env("RYUZI_CHILD_SESSION", "1");
    if let Some(id) = input["session_id"].as_str() {
        child.env("RYUZI_SESSION_ID", id);
    }
    let output = invoke(
        child,
        input.to_string().as_bytes(),
        handler.timeout,
        stop,
        None,
    )
    .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

impl PromptHooks for Commands {
    fn all_off(&self) -> bool {
        self.disabled
    }

    fn judges_prompts(&self) -> bool {
        !self.prompt.is_empty()
    }

    fn run(
        &mut self,
        input: &Input<'_>,
        interrupt: &Interrupt,
        report: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Responses, Blocked> {
        for (event, matcher) in self.invalid.drain(..) {
            report(Progress::InvalidMatcher(event, &matcher));
        }
        let mut responses = Responses::default();
        let startup = input.hook.session_source().is_some();
        let (tool, child) = match input.hook {
            Hook::PreToolUse { call, child, .. } => (Some(call), child),
            _ => (None, false),
        };
        if interrupt.is_set() {
            return Ok(responses);
        }
        // A sub-agent's rounds run PostToolUse after a completed Bash call only.
        let post_tool = tool.map(|call| call.name.as_str()).filter(|name| {
            *name == "Bash"
                || !child
                    && matches!(
                        *name,
                        "Write" | "Edit" | "Read" | "Glob" | "Grep" | "NotebookEdit"
                    )
        });
        let post_matches = |commands: &Self, shell_only: bool| {
            post_tool.is_some_and(|name| {
                let matches = |h: &Handler| h.matches(name) && (!shell_only || h.args.is_none());
                commands.post.iter().any(matches)
                    || !child && name == "Bash" && commands.failure.iter().any(matches)
            })
        };
        if self.bash.is_none()
            && (self.handlers(input.hook).iter().any(|h| h.args.is_none())
                || post_matches(self, true))
        {
            for handlers in [
                &mut self.startup,
                &mut self.resume,
                &mut self.clear,
                &mut self.prompt,
                &mut self.pre,
                &mut self.post,
                &mut self.failure,
                &mut self.stop,
            ] {
                handlers.retain(|h| h.args.is_some());
            }
            report(Progress::NoShell);
        }
        let handlers = self.handlers(input.hook);
        let post = post_matches(self, false);
        if handlers.is_empty() && !post {
            return Ok(responses);
        }
        let mut stdin = json!({
            "session_id":input.session_id,
            "transcript_path":input.transcript_path.to_string_lossy(),
            "cwd":input.cwd.to_string_lossy()
        });
        let env_dir = match input.hook {
            Hook::SessionStart | Hook::SessionResume | Hook::SessionClear => {
                stdin["hook_event_name"] = json!("SessionStart");
                stdin["source"] = json!(input.hook.session_source());
                let dir = input.profile.join("session-env").join(input.session_id);
                let _ = fs::create_dir_all(&dir);
                Some(dir)
            }
            Hook::UserPromptSubmit {
                prompt_id,
                mode,
                prompt,
            } => {
                stdin["prompt_id"] = json!(prompt_id);
                stdin["permission_mode"] = json!(mode.name());
                stdin["hook_event_name"] = json!("UserPromptSubmit");
                stdin["prompt"] = json!(prompt);
                None
            }
            Hook::PreToolUse {
                prompt_id,
                mode,
                effort,
                call,
                ..
            } => {
                stdin["prompt_id"] = json!(prompt_id);
                stdin["permission_mode"] = json!(mode.name());
                stdin["effort"] = json!({"level":effort});
                stdin["hook_event_name"] = json!("PreToolUse");
                stdin["tool_name"] = json!(call.name);
                if post {
                    responses.verdict.get_or_insert_default().after =
                        Some(self.after(input.cwd, stdin.clone(), interrupt.clone()));
                }
                stdin["tool_input"] = json!(call.input);
                stdin["tool_use_id"] = json!(call.id);
                None
            }
            Hook::Stop {
                prompt_id,
                mode,
                effort,
                active,
                reply,
                background,
            } => {
                stdin["prompt_id"] = json!(prompt_id);
                stdin["permission_mode"] = json!(mode.name());
                stdin["effort"] = json!({"level":effort});
                stop_input(&mut stdin, active, reply, background);
                None
            }
        };
        let stop = matches!(input.hook, Hook::Stop { .. });
        let mut ended = false;
        let effort = stdin["effort"]["level"].as_str();
        let stdin = format!("{stdin}\n");
        for (index, handler) in handlers.iter().enumerate() {
            if let Some(call) = tool {
                if !handler.matches(&call.name) {
                    continue;
                }
                responses
                    .verdict
                    .get_or_insert_default()
                    .before
                    .get_or_insert(Verdict::Pass);
            }
            if interrupt.is_set() {
                break;
            }
            let folders = folders(input.cwd, self.project.as_deref());
            let mut command =
                handler.command(self.bash.as_deref(), folders, effort, self.entrypoint());
            if let Some(dir) = &env_dir {
                command.env(
                    "RYUZI_ENV_FILE",
                    dir.join(format!("sessionstart-hook-{index}.sh")),
                );
            }
            let Some(output) = handler.run(command, &stdin, interrupt, tool.is_some(), report)
            else {
                continue;
            };
            let exit_code = output.status.code().unwrap_or(1);
            let stderr = String::from_utf8_lossy(&output.stderr);
            if let Some(call) = tool {
                let verdict = match exit_code {
                    2 => Verdict::Block(blocking_error(
                        input,
                        Some(&call.id),
                        &handler.command,
                        &stderr,
                        output.discarded,
                    )),
                    0 if !output.stdout_cut => tool_answer(&output.stdout, report),
                    _ => Verdict::Pass,
                };
                // A second allow without updatedInput keeps the first allow's change.
                // A later ask wins over allow (ha-two-hooks-a and ha-two-hooks-b,
                // measurement n98, evidence 70aa0bac). The rest of block > ask > allow
                // > pass and stopping only on block follow a reading of the comparator's
                // code. Ryuzi runs hooks in sequence. The hooks started together in
                // fixtures/extensions/pretooluse-two-hooks-and-timeout-print.json.
                let before = &mut responses.verdict.get_or_insert_default().before;
                match (&*before, verdict) {
                    (_, block @ Verdict::Block(_)) => {
                        *before = Some(block);
                        break;
                    }
                    (Some(Verdict::Ask(_)), _)
                    | (Some(Verdict::Allow(Some(_))), Verdict::Allow(None))
                    | (_, Verdict::Pass) => {}
                    (_, answer) => *before = Some(answer),
                }
                continue;
            }
            if stop {
                // Every handler runs, and each block is kept. A command that could not open
                // its script is a broken installation, not a block (a reading of the
                // comparator's code, as is the JSON answer).
                responses.stop_failed |= exit_code != 0;
                match exit_code {
                    2 if is_blank(&String::from_utf8_lossy(&output.stdout))
                        && missing_script(&stderr) => {}
                    2 => responses.blocks.push(blocking_error(
                        input,
                        None,
                        &handler.command,
                        &stderr,
                        output.discarded,
                    )),
                    0 if !output.stdout_cut => {
                        let (end, block) = stop_answer(&output.stdout, report);
                        ended |= end;
                        responses.stop_failed |= block.is_some();
                        responses.blocks.extend(block);
                    }
                    _ => {}
                }
                continue;
            }
            match exit_code {
                0 => responses.contexts.extend(
                    std::str::from_utf8(&output.stdout)
                        .ok()
                        .and_then(|text| context(text, startup)),
                ),
                2 if !startup => {
                    return Err(Blocked {
                        command: handler.command.clone(),
                        stderr: stderr.into_owned(),
                    })
                }
                _ => {}
            }
        }
        if ended || interrupt.is_set() {
            responses.blocks.clear();
        }
        Ok(responses)
    }
}

/// A handler's JSON answer, its system message shown.
fn answer(bytes: &[u8], report: &mut dyn FnMut(Progress<'_>)) -> Option<Value> {
    let json = serde_json::from_slice::<Value>(bytes).ok()?;
    if let Some(message) = json["systemMessage"].as_str() {
        report(Progress::Notice(message));
    }
    Some(json)
}

/// Whether a Stop handler's answer ends the Turn, and what it blocks the end with. The answer
/// is the standard output trimmed as the comparator trims it, which a JSON reader does not.
fn stop_answer(bytes: &[u8], report: &mut dyn FnMut(Progress<'_>)) -> (bool, Option<String>) {
    let trimmed = std::str::from_utf8(bytes).map(|text| text.trim_matches(is_whitespace));
    let Some(json) = trimmed
        .ok()
        .and_then(|text| answer(text.as_bytes(), report))
    else {
        return (false, None);
    };
    let reason = || match json["reason"].as_str() {
        Some(reason) if !reason.is_empty() => reason.to_owned(),
        _ => "Blocked by hook".to_owned(),
    };
    (
        json["continue"] == false,
        (json["decision"] == "block").then(reason),
    )
}

fn missing_script(stderr: &str) -> bool {
    let stderr = stderr.to_ascii_lowercase();
    stderr.contains("no such file") || stderr.contains("can't open")
}

fn tool_answer(bytes: &[u8], report: &mut dyn FnMut(Progress<'_>)) -> Verdict {
    let Some(json) = answer(bytes, report) else {
        return Verdict::Pass;
    };
    if json["decision"] == "block" {
        return Verdict::Block(json["reason"].as_str().unwrap_or_default().into());
    }
    let specific = &json["hookSpecificOutput"];
    if specific["hookEventName"] != "PreToolUse" {
        return Verdict::Pass;
    }
    let reason = || {
        specific["permissionDecisionReason"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    };
    match specific["permissionDecision"].as_str() {
        Some("deny") => Verdict::Block(reason()),
        Some("ask") => Verdict::Ask(reason()),
        Some("allow") => Verdict::Allow(specific.get("updatedInput").cloned()),
        _ => Verdict::Pass,
    }
}

/// The text of an exit 2. Past the limit it is cut, and the whole text is saved for the tool
/// call `id`.
fn blocking_error(
    input: &Input<'_>,
    id: Option<&str>,
    command: &str,
    stderr: &str,
    discarded: usize,
) -> String {
    let stderr = if stderr.is_empty() {
        "No stderr output"
    } else {
        stderr
    };
    let text = format!("[{command}]: {stderr}");
    // The 50,000-byte stderr case passes whole, including its command prefix.
    if bash::utf16_len(stderr) <= 50_000 && discarded == 0 {
        return text;
    }
    let head = bash::utf16_prefix(&text, 25_000);
    let tail = bash::utf16_suffix(&text, 25_000);
    let omitted = bash::utf16_len(&text) + discarded - 50_000;
    let mut result = format!("{head}\n\n... [{omitted} characters truncated] ...\n\n{tail}");
    // Never name a partial file as the full output. A tool ID is provider input.
    if let Some(id) = id.filter(|id| {
        discarded == 0
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    }) {
        let folder = journal::results_of(input.transcript_path);
        let digest = ring::digest::digest(&ring::digest::SHA256, text.as_bytes());
        let hash: String = digest.as_ref()[..16]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let path = folder.join(format!("hook-{id}-PreToolUse-{hash}-blockingError.txt"));
        if fs::create_dir_all(folder).is_ok()
            && fs::File::create_new(&path)
                .and_then(|mut file| file.write_all(text.as_bytes()))
                .is_ok()
        {
            result.push_str("\n\n");
            result.push_str(&bash::persisted(&path, bash::utf16_len(&text), &text));
        }
    }
    result
}

fn context(output: &str, startup: bool) -> Option<Context> {
    let text = output.trim();
    if text.is_empty() {
        return None;
    }
    if text.starts_with(['{', '[']) {
        let event = if startup {
            "SessionStart"
        } else {
            "UserPromptSubmit"
        };
        let json: Value = serde_json::from_str(text).ok()?;
        let specific = &json["hookSpecificOutput"];
        if specific["hookEventName"] != event {
            return None;
        }
        let additional = specific["additionalContext"].as_str()?;
        return (!additional.is_empty()).then(|| Context::Additional(additional.to_owned()));
    }
    let text = output
        .strip_suffix("\r\n")
        .or_else(|| output.strip_suffix('\n'))
        .unwrap_or(output);
    Some(Context::Success(text.to_owned()))
}

struct Tree {
    child: Child,
    #[cfg(windows)]
    job: tools::job::Job,
}

impl Tree {
    fn start(mut command: std::process::Command) -> io::Result<Self> {
        #[cfg(windows)]
        let job = {
            // Rust implicitly launches cmd.exe for batch files, incompatible with exec form.
            if Path::new(command.get_program())
                .extension()
                .is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("bat") || ext.eq_ignore_ascii_case("cmd")
                })
            {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            // A hook starts only in a job that ends its processes when Ryuzi itself ends.
            let Some(job) = tools::job::Job::strict() else {
                return Err(io::Error::other("no job for the hook's processes"));
            };
            tools::job::suspended_without_window(&mut command);
            job
        };
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let child = command.spawn()?;
        let tree = Self {
            child,
            #[cfg(windows)]
            job,
        };
        #[cfg(windows)]
        tree.job.start(&tree.child).map_err(io::Error::other)?;
        Ok(tree)
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        // Even a successful shell may have left a child holding one of the pipes.
        #[cfg(windows)]
        self.job.end();
        #[cfg(unix)]
        // SAFETY: process_group(0) made the child's PID its own group ID.
        unsafe {
            libc::killpg(self.child.id() as libc::pid_t, libc::SIGKILL);
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

const CAP: usize = 1 << 20;

struct Output {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    stdout_cut: bool,
    discarded: usize,
}

fn read(mut pipe: impl Read, buffer: &Mutex<Vec<u8>>) -> io::Result<usize> {
    let mut chunk = [0; 8192];
    let mut discarded = 0;
    loop {
        let n = match pipe.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        let mut bytes = buffer.lock().unwrap();
        let take = n.min(CAP - bytes.len());
        bytes.extend_from_slice(&chunk[..take]);
        discarded += n - take;
    }
    if discarded > 0 {
        let mut bytes = buffer.lock().unwrap();
        // Only the final code point can straddle the cap. Invalid bytes
        // earlier in the stream still get the usual lossy display.
        if let Some(start) = bytes.iter().rposition(|b| b & 0xc0 != 0x80) {
            if std::str::from_utf8(&bytes[start..]).is_err_and(|e| e.error_len().is_none()) {
                bytes.truncate(start);
            }
        }
    }
    Ok(discarded)
}

fn invoke(
    command: std::process::Command,
    input: &[u8],
    timeout: Duration,
    interrupt: &Interrupt,
    mut progress: Option<&mut dyn FnMut(Progress<'_>)>,
) -> io::Result<Output> {
    #[cfg(unix)]
    let signals = signals::during_hook()?;
    let start = Instant::now();
    let tree = Tree::start(command)?;
    // All three pipes must progress independently. Drop the tree *inside* the
    // scope, before joining even a writer stuck on a hook that never reads.
    let out = Mutex::new(Vec::new());
    let err = Mutex::new(Vec::new());
    let (status, stdout_cut, discarded) = thread::scope(|scope| {
        let mut tree = tree;
        let mut stdin = tree.child.stdin.take().unwrap();
        let stdout = tree.child.stdout.take().unwrap();
        let stderr = tree.child.stderr.take().unwrap();
        thread::Builder::new().spawn_scoped(scope, move || {
            let _ = stdin.write_all(input);
        })?;
        let stdout = thread::Builder::new().spawn_scoped(scope, || read(stdout, &out))?;
        let stderr = thread::Builder::new().spawn_scoped(scope, || read(stderr, &err))?;
        let mut last = (0, 0);
        let mut poll = 1;
        let status = loop {
            #[cfg(unix)]
            if signals.interrupted() {
                interrupt.set();
            }
            let remaining = timeout.saturating_sub(start.elapsed());
            if interrupt.is_set() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            if remaining.is_zero() {
                // A heartbeat due at the deadline is still written before the
                // cancellation (pretooluse-hook-bounds-and-json-print.json: 20 at 600 s).
                if let Some(report) = progress
                    .as_mut()
                    .filter(|_| poll % 30 == 0 && start.elapsed().as_secs() >= poll)
                {
                    report(Progress::Heartbeat(poll));
                }
                return Err(io::ErrorKind::TimedOut.into());
            }
            if let Some(status) = tree.child.try_wait()? {
                break status;
            }
            if let Some(report) = progress
                .as_mut()
                .filter(|_| start.elapsed().as_secs() >= poll)
            {
                let stdout = out.lock().unwrap();
                let stderr = err.lock().unwrap();
                if last != (stdout.len(), stderr.len()) {
                    last = (stdout.len(), stderr.len());
                    report(Progress::Output {
                        stdout: &String::from_utf8_lossy(&stdout),
                        stderr: &String::from_utf8_lossy(&stderr),
                    });
                }
                if poll % 30 == 0 {
                    report(Progress::Heartbeat(poll));
                }
                poll += 1;
            }
            thread::sleep(remaining.min(Duration::from_millis(10)));
        };
        drop(tree);
        Ok::<_, io::Error>((status, stdout.join().unwrap()? > 0, stderr.join().unwrap()?))
    })?;
    Ok(Output {
        status,
        stdout: out.into_inner().unwrap(),
        stderr: err.into_inner().unwrap(),
        stdout_cut,
        discarded,
    })
}

// A separate process group does not receive the terminal's interrupt. While
// the print thread owns a hook, let it reap the group before ending the run.
#[cfg(unix)]
mod signals {
    use std::io;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, OnceLock};

    use signal_hook::flag;

    struct Flags {
        idle: Arc<AtomicBool>,
        interrupted: Arc<AtomicBool>,
    }

    impl Flags {
        fn install() -> io::Result<Self> {
            let idle = Arc::new(AtomicBool::new(true));
            let interrupted = Arc::new(AtomicBool::new(false));
            for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGQUIT] {
                flag::register_conditional_default(signal, idle.clone())?;
                flag::register(signal, interrupted.clone())?;
            }
            Ok(Self { idle, interrupted })
        }
    }

    pub(super) struct Guard(&'static Flags);

    pub(super) fn during_hook() -> io::Result<Guard> {
        static FLAGS: OnceLock<io::Result<Flags>> = OnceLock::new();
        let flags = FLAGS
            .get_or_init(Flags::install)
            .as_ref()
            .map_err(io::Error::other)?;
        flags.interrupted.store(false, Ordering::SeqCst);
        flags.idle.store(false, Ordering::SeqCst);
        Ok(Guard(flags))
    }

    impl Guard {
        pub(super) fn interrupted(&self) -> bool {
            self.0.interrupted.load(Ordering::SeqCst)
        }
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            self.0.idle.store(true, Ordering::SeqCst);
        }
    }
}

#[cfg(any(test, feature = "testing"))]
impl Commands {
    pub(crate) fn from_settings(settings: &Value) -> Self {
        let mut commands = Self::default();
        commands.append(settings, None);
        commands.resolve_shell();
        commands
    }

    /// The hooks of `settings` as the interactive shell runs them.
    pub fn shell_from_settings(settings: &Value) -> Self {
        Self {
            shell: true,
            ..Self::from_settings(settings)
        }
    }

    /// As where no shell program was found.
    pub fn without_shell_program(mut self) -> Self {
        self.bash = None;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::domain::permission::Mode;
    use serde_json::json;
    use std::{fs, thread, time::Instant};

    // Check order as well as values. These are the fields the adapter
    // appends to the common session and prompt fields.
    fn stdin(name: &str, args: Value, completion: Completion<'_>) -> Value {
        let call = ToolUse {
            name: name.into(),
            id: "id".into(),
            input: args.as_object().unwrap().clone(),
        };
        let base = json!({"hook_event_name":"PreToolUse","tool_name":name});
        post_input(base, &call, completion, Duration::from_millis(7))
    }

    #[test]
    fn post_bash_success_and_failure() {
        let run = crate::application::tools::ShellRun::default();
        let args = json!({"command":"true"});
        let success = stdin("Bash", args, Completion::Bash(&run));
        assert_eq!(success.to_string(), json!({
            "hook_event_name":"PostToolUse","tool_name":"Bash","tool_input":{"command":"true"},
            "tool_response":{"stdout":"","stderr":"","interrupted":false,"isImage":false,"noOutputExpected":false},
            "tool_use_id":"id","duration_ms":7
        }).to_string());
        let failure = stdin(
            "Bash",
            json!({"command":"false"}),
            Completion::Failure("exit"),
        );
        assert_eq!(failure.to_string(), json!({
            "hook_event_name":"PostToolUseFailure","tool_name":"Bash","tool_input":{"command":"false"},
            "tool_use_id":"id","error":"exit","is_interrupt":false,"duration_ms":7
        }).to_string());
        // By the command alone, whatever it printed.
        for (command, output, expected) in [
            ("mkdir a", "", true),
            ("mkdir a && touch b", "made\n", true),
            ("mkdir a && echo b", "b\n", false),
            ("echo", "\n", false),
        ] {
            let run = crate::application::tools::ShellRun {
                output: output.into(),
                ..Default::default()
            };
            let input = stdin("Bash", json!({"command":command}), Completion::Bash(&run));
            assert_eq!(
                input["tool_response"]["noOutputExpected"], expected,
                "{command}"
            );
        }
    }

    #[test]
    fn post_read_and_search() {
        let args = json!({"file_path":"notes"});
        let text = Completion::Text {
            content: "one\n".into(),
            start: 1,
            count: 2,
            total: 2,
        };
        let read = stdin("Read", args.clone(), text);
        assert_eq!(read["tool_response"].to_string(), json!({
            "type":"text","file":{"filePath":"notes","content":"one\n","numLines":2,"startLine":1,"totalLines":2}
        }).to_string());
        let cells = json!([{"cellType":"code","source":"1","cell_id":"a","language":"python"}]);
        let notebook = stdin("Read", args, Completion::Notebook(cells.clone()));
        assert_eq!(
            notebook["tool_response"].to_string(),
            json!({
                "type":"notebook","file":{"filePath":"notes","cells":cells}
            })
            .to_string()
        );
        let files = || Completion::Files {
            names: vec!["a".into()],
            total: 1,
        };
        let glob = stdin("Glob", json!({"pattern":"*"}), files());
        assert_eq!(glob["tool_response"].to_string(), json!({
            "filenames":["a"],"durationMs":7,"numFiles":1,"truncated":false,"totalMatches":1,"countIsComplete":true
        }).to_string());
        let grep = stdin("Grep", json!({"pattern":"x"}), files());
        assert_eq!(
            grep["tool_response"].to_string(),
            json!({
                "mode":"files_with_matches","filenames":["a"],"numFiles":1,"totalFiles":1
            })
            .to_string()
        );
        for mode in ["content", "count"] {
            let matches = Completion::Matches {
                mode,
                names: vec!["a".into(), "b".into()],
            };
            let grep = stdin("Grep", json!({"pattern":"x","output_mode":mode}), matches);
            assert_eq!(
                grep["tool_response"].to_string(),
                json!({"mode":mode,"filenames":["a","b"],"numFiles":2,"totalFiles":2}).to_string()
            );
        }
        let image = Completion::Image {
            media_type: "image/png".into(),
            size: 67,
        };
        let read = stdin("Read", json!({"file_path":"dot.png"}), image);
        assert_eq!(
            read["tool_response"].to_string(),
            json!({"type":"image","file":{"type":"image/png","filePath":"dot.png","originalSize":67}})
                .to_string()
        );
    }

    #[test]
    fn post_file_changes() {
        let mut change = Change {
            path: "file".into(),
            before: None,
            after: b"uno\ntwo\n".to_vec(),
            cell: None,
        };
        let write = stdin(
            "Write",
            json!({"file_path":"file","content":"uno\ntwo\n"}),
            Completion::Change(&change),
        );
        assert_eq!(
            write["tool_response"].to_string(),
            json!({
                "type":"create","filePath":"file","content":"uno\ntwo\n","structuredPatch":[],
                "originalFile":null,"userModified":false
            })
            .to_string()
        );
        change.before = Some(b"one\ntwo\n".to_vec());
        let args =
            json!({"file_path":"file","old_string":"one","new_string":"uno","replace_all":false});
        let edit = stdin("Edit", args, Completion::Change(&change));
        assert_eq!(edit["tool_response"].to_string(), json!({
            "filePath":"file","oldString":"one","newString":"uno","originalFile":"one\ntwo\n",
            "structuredPatch":[{"oldStart":1,"oldLines":2,"newStart":1,"newLines":2,"lines":["-one","+uno"," two"]}],
            "userModified":false,"replaceAll":false
        }).to_string());
    }

    #[test]
    fn post_notebook_edit() {
        use crate::domain::notebook::{self, Edit, Operation};
        let original = r#"{"cells":[{"id":"a","source":"x","cell_type":"code"}]}"#;
        let edit = Edit {
            operation: Operation::Replace,
            cell_id: "a",
            cell_type: Some("code"),
            new_source: "y",
        };
        let (after, cell) = notebook::edit(original.as_bytes(), &edit, "").unwrap();
        let change = Change {
            path: "a.ipynb".into(),
            before: Some(original.as_bytes().to_vec()),
            after,
            cell: Some(Box::new(cell)),
        };
        let args = json!({"notebook_path":"a.ipynb","cell_id":"a","new_source":"y","cell_type":"code","edit_mode":"replace"});
        let input = stdin("NotebookEdit", args, Completion::Change(&change));
        assert_eq!(input["tool_response"].to_string(), json!({
            "new_source":"y","old_source":"x","old_cell_type":"code","cell_type":"code",
            "language":"python","edit_mode":"replace","cell_id":"a","error":"","notebook_path":"a.ipynb",
            "original_file":original,"updated_file":String::from_utf8(change.after).unwrap()
        }).to_string());
    }

    #[test]
    fn post_notebook_edit_by_position() {
        use crate::domain::notebook::{self, Edit, Operation};
        // Cells without IDs are named by position, as the edit finds them.
        let original = r##"{"cells":[{"source":"x","cell_type":"code"},{"source":"# t","cell_type":"markdown"}]}"##;
        let edit = Edit {
            operation: Operation::Replace,
            cell_id: "cell-1",
            cell_type: None,
            new_source: "# u",
        };
        let (after, cell) = notebook::edit(original.as_bytes(), &edit, "").unwrap();
        let change = Change {
            path: "a.ipynb".into(),
            before: Some(original.as_bytes().to_vec()),
            after,
            cell: Some(Box::new(cell)),
        };
        let args = json!({"notebook_path":"a.ipynb","cell_id":"cell-1","new_source":"# u"});
        let input = stdin("NotebookEdit", args, Completion::Change(&change));
        let response = &input["tool_response"];
        assert_eq!(response["old_cell_type"], "markdown");
        assert_eq!(response["cell_type"], "markdown");
        assert_eq!(response["old_source"], "# t");
        assert_eq!(response["cell_id"], "cell-1");
    }

    #[test]
    fn post_no_shell_warning_only_for_hooks_that_would_run() {
        let scratch = Scratch::new("hook-post-no-shell");
        let write = ToolUse {
            id: "id".into(),
            name: "Write".into(),
            input: Default::default(),
        };
        let mut notices = Vec::new();
        for child in [true, false] {
            let mut commands = Commands::from_settings(&json!({"hooks":{"PostToolUse":[
                {"matcher":"Write","hooks":[{"type":"command","command":"unused"}]}
            ]}}));
            commands.bash = None;
            let input = Input {
                session_id: "s",
                transcript_path: &scratch.0.join("s.jsonl"),
                cwd: &scratch.0,
                profile: &scratch.0,
                hook: Hook::PreToolUse {
                    prompt_id: "p",
                    mode: Mode::Default,
                    effort: "medium",
                    call: &write,
                    child,
                },
            };
            let mut shown = 0;
            let responses = commands
                .run(&input, &Interrupt::default(), &mut |progress| {
                    assert!(matches!(progress, Progress::NoShell));
                    shown += 1;
                })
                .unwrap();
            assert!(responses.verdict.is_none());
            // A sub-agent's Write runs no hook, so it keeps the handler.
            notices.push((shown, commands.post.len()));
        }
        assert_eq!(notices, [(0, 1), (1, 0)]);
    }

    #[test]
    fn post_without_a_tool_name_runs_no_hook() {
        let scratch = Scratch::new("hook-post-no-name");
        let commands = Commands::from_settings(&json!({"hooks":{"PostToolUse":[
            {"hooks":[{"type":"command","command":"echo ran > ran"}]}
        ]}}));
        let after = commands.after(&scratch.0, json!({}), Interrupt::default());
        let call = ToolUse {
            id: "id".into(),
            name: "Bash".into(),
            input: Default::default(),
        };
        let run = crate::application::tools::ShellRun::default();
        let notes = after(
            &call,
            Completion::Bash(&run),
            Duration::ZERO,
            Box::new(|_, _| {}),
        );
        assert!(notes.is_empty());
        assert!(!scratch.0.join("ran").exists());
    }

    fn tool_group(event: &str, matcher: Option<Value>) -> Commands {
        let mut group = json!({"hooks":[{"type":"command","command":"unused","args":[]}]});
        if let Some(matcher) = matcher {
            group["matcher"] = matcher;
        }
        Commands::from_settings(&json!({"hooks":{event:[group]}}))
    }

    fn fits(matcher: &str, tool: &str) -> bool {
        let commands = tool_group("PreToolUse", Some(json!(matcher)));
        commands.pre.iter().any(|h| h.matches(tool))
    }

    #[test]
    fn tool_matcher_lists_and_expressions() {
        // Measured on the comparator in one Turn that called Bash, Read, Glob and Agent; no
        // recording holds an expression. Left out are `Bash\z` and `[[:alpha:]]+`, which the
        // regex library reads otherwise than the comparator's engine.
        const TOOLS: [&str; 4] = ["Bash", "Read", "Glob", "Agent"];
        let unmatched = tool_group("PreToolUse", None);
        assert!(TOOLS
            .iter()
            .all(|tool| unmatched.pre.iter().any(|h| h.matches(tool))));
        let rows: [(&[&str], &[&str]); 8] = [
            (&["", "*", ".*", r"\w+"], &TOOLS),
            (
                &[
                    "Bash",
                    "^Bash$",
                    "Ba.",
                    "B.sh",
                    "ash$",
                    " Bash ",
                    "(?i:bash)",
                    "Bash|Rea",
                ],
                &["Bash"],
            ),
            (
                &["Bash, Read", "Bash|^Read$", "^(Bash|Read)$"],
                &["Bash", "Read"],
            ),
            (&["Bash,Glob"], &["Bash", "Glob"]),
            (&["Read|Glob", "Read|Gl.b"], &["Read", "Glob"]),
            (&["Read|", "Rea[d]"], &["Read"]),
            (&["Task", "^Task$", "Agent", "Tas."], &["Agent"]),
            (
                &[
                    "bash",
                    "Ba",
                    "Bash Read",
                    "|",
                    ",",
                    " ",
                    "[",
                    "(?i)bash",
                    "(?P<n>Bash)",
                    "mcp__.*",
                    "Bash(echo one)",
                    "Bash\n",
                    "Ba{",
                    "**",
                    "(?<=B)ash",
                    "^(?!Bash)",
                    r"(B)ash\1?",
                ],
                &[],
            ),
        ];
        let mut reported = Vec::new();
        for (matchers, expected) in rows {
            for matcher in matchers {
                let commands = tool_group("PreToolUse", Some(json!(matcher)));
                let fitted: Vec<_> = TOOLS
                    .into_iter()
                    .filter(|tool| commands.pre.iter().any(|h| h.matches(tool)))
                    .collect();
                assert_eq!(fitted, expected, "{matcher:?}");
                reported.extend(commands.invalid);
            }
        }
        // Only what the regex library cannot test is told; a text that is no valid expression
        // is passed over in silence, as the comparator passes over it.
        assert_eq!(
            reported,
            ["(?<=B)ash", "^(?!Bash)", r"(B)ash\1?"]
                .map(|matcher| ("PreToolUse", matcher.to_owned()))
        );
    }

    #[test]
    fn tool_matcher_empty_class() {
        for tool in ["Bash", "Read", "Write", "]"] {
            assert!(!fits("[]", tool));
        }
        assert!(fits("Bash|[]", "Bash"));
        assert!(!fits("Bash|[]", "Read"));
        assert!(!fits("[]a]", "a"));
        assert!(!fits("[]a]", "a]"));
    }

    #[test]
    fn tool_matcher_negated_empty_class() {
        for tool in ["Bash", "Read", "Write", "\n"] {
            assert!(fits("[^]", tool));
        }
        assert!(fits("^[^]{4}$", "Bash"));
        assert!(fits("^[^]{4}$", "Read"));
        assert!(!fits("^[^]{4}$", "Write"));
    }

    #[test]
    fn tool_matcher_literal_brackets() {
        assert!(fits(r"\[]", "x[]"));
        assert!(!fits(r"\[]", "["));
        assert!(fits(r"[\]]", "]"));
        assert!(!fits(r"[\]]", "["));
        assert!(fits("[a[]]", "a]"));
        assert!(fits("[a[]]", "[]"));
        assert!(!fits("[a[]]", "a"));
        assert!(fits("[a[b]", "["));
        assert!(fits("[a[b]", "b"));
        assert!(!fits("[a[b]", "c"));
        assert!(fits("[a[^]][^]", "^]x"));
        assert!(!fits("[a[^]][^]", "b]x"));
    }

    #[test]
    fn tool_matcher_empty_class_before_lookahead() {
        let matcher = "[^](?=ash)";
        let mut commands = tool_group("PreToolUse", Some(json!(matcher)));
        assert!(commands.pre.is_empty());
        let scratch = Scratch::new("hook-class-notice");
        let input = Input {
            session_id: "s",
            transcript_path: &scratch.0.join("s.jsonl"),
            cwd: &scratch.0,
            profile: &scratch.0,
            hook: Hook::SessionStart,
        };
        let mut notices = Vec::new();
        for _ in 0..2 {
            commands
                .run(&input, &Interrupt::default(), &mut |progress| {
                    if let Progress::InvalidMatcher(event, text) = progress {
                        notices.push((event, text.to_owned()));
                    }
                })
                .unwrap();
        }
        assert_eq!(notices, [("PreToolUse", matcher.to_owned())]);
        let refused = tool_group("PreToolUse", Some(json!("[^](?i)(?=ash)")));
        assert!(refused.pre.is_empty());
        assert!(refused.invalid.is_empty());
    }

    #[test]
    fn tool_matcher_refusals_inside_an_expression() {
        // Not measured on the comparator: decided from its expression language. A flag group
        // without a colon or a group named with `(?P<` makes the whole text not valid wherever
        // it stands, and before look-around or a back-reference it is the first fault.
        const TOOLS: [&str; 3] = ["Bash", "Read", "Glob"];
        let rows: [(&str, &[&str], bool); 17] = [
            ("Bash|(?i)read", &[], false),
            ("((?i)bash)", &[], false),
            ("(?:(?P<n>B))+ash", &[], false),
            ("(?:(?i)b)*Bash", &[], false),
            ("Bash|(?i:read)", &["Bash", "Read"], false),
            ("((?i:bash))", &["Bash"], false),
            ("(?:(?<n>B))+ash", &["Bash"], false),
            ("(?i)bash(?=x)", &[], false),
            (r"(?P<n>B)ash\1", &[], false),
            ("(B(?i)a)sh(?<!x)", &[], false),
            (r"(?P<n>B)ash\k<n>", &[], false),
            ("[a[b](?i)]ash(?=x)", &[], false),
            ("(?i:b)ash(?=x)", &[], true),
            (r"(?<n>B)ash\1", &[], true),
            ("[(?i)]ash(?=x)", &[], true),
            (r"\(?i\)(?=x)", &[], true),
            // A back-reference by name: the comparator runs it, the regex library cannot.
            (r"(?<t>B)ash\k<t>?", &[], true),
        ];
        for (matcher, expected, told) in rows {
            let commands = tool_group("PreToolUse", Some(json!(matcher)));
            let fitted: Vec<_> = TOOLS
                .into_iter()
                .filter(|tool| commands.pre.iter().any(|h| h.matches(tool)))
                .collect();
            assert_eq!(fitted, expected, "{matcher:?}");
            let reported = told.then(|| ("PreToolUse", matcher.to_owned()));
            assert_eq!(commands.invalid, Vec::from_iter(reported), "{matcher:?}");
        }
        // Another escape the regex library does not know stays a text that is not valid.
        assert!(tool_group("PreToolUse", Some(json!(r"Bash\k")))
            .invalid
            .is_empty());
        assert!(tool_group("PreToolUse", Some(json!(r"Bash\q<t>")))
            .invalid
            .is_empty());
    }

    #[test]
    fn tool_matcher_older_names() {
        for (older, current) in [
            ("Task", "Agent"),
            ("KillShell", "TaskStop"),
            ("KillBash", "TaskStop"),
            ("ListPeers", "ListAgents"),
            ("Brief", "SendUserMessage"),
            ("ListMcpResources", "ListMcpResourcesTool"),
            ("ReadMcpResource", "ReadMcpResourceTool"),
            ("ReadMcpResourceDir", "ReadMcpResourceDirTool"),
            ("ProposeGoal", "SetGoal"),
        ] {
            assert!(fits(older, current), "{older}");
            assert!(!fits(older, older), "{older}");
        }
        assert!(fits("KillShell|Read", "TaskStop"));
        assert!(fits("KillShell|Read", "Read"));
        assert!(fits("^Kill(Shell|Bash)$", "TaskStop"));
        // An expression is tested inside an older name too; a list holds whole names.
        assert!(fits("Bash.*", "Bash"));
        assert!(fits("Bash.*", "TaskStop"));
        assert!(fits("Bash", "Bash"));
        assert!(!fits("Bash", "TaskStop"));
        assert!(!fits("^Task$", "Bash"));
    }

    #[test]
    fn tool_matcher_names_of_a_server_tool() {
        for matcher in ["mcp__.*", "mcp__srv__.*", "__tool$"] {
            assert!(fits(matcher, "mcp__srv__tool"), "{matcher}");
            assert!(!fits(matcher, "Bash"), "{matcher}");
        }
        assert!(!fits("mcp__srv", "mcp__srv__tool"));
        assert!(fits("mcp__my-srv__tool", "mcp__my-srv__tool"));
        assert!(!fits("mcp__my-srv__tool", "mcp__my-srv__tool2"));
        assert!(!fits("mcp__my-srv__tool", "mcp__my-srv"));
        assert!(fits("__tool$", "mcp__my-srv__tool"));
    }

    #[test]
    fn tool_matcher_that_is_no_string() {
        for event in ["PreToolUse", "PostToolUse", "PostToolUseFailure"] {
            for matcher in [
                json!(7),
                json!(null),
                json!(true),
                json!(["Bash"]),
                json!({}),
            ] {
                let commands = tool_group(event, Some(matcher.clone()));
                assert!(commands.pre.is_empty(), "{event} {matcher}");
                assert!(commands.post.is_empty(), "{event} {matcher}");
                assert!(commands.failure.is_empty(), "{event} {matcher}");
                assert_eq!(commands.invalid, [(event, matcher.to_string())]);
            }
        }
    }

    #[test]
    fn tool_matcher_limits() {
        // Past the regex library's size limit, and past its nesting limit.
        let nested = format!("{}a{}", "(".repeat(300), ")".repeat(300));
        for matcher in [r"(?:\w{1000}){1000}", nested.as_str()] {
            let commands = tool_group("PreToolUse", Some(json!(matcher)));
            assert!(!commands.pre.iter().any(|h| h.matches("Bash")));
            assert!(commands.invalid.is_empty());
        }
        let names: Vec<_> = (0..2000).map(|i| format!("Tool{i}")).collect();
        assert!(fits(&names.join("|"), "Tool1999"));
        assert!(!fits(&names.join("|"), "Tool2000"));
    }

    #[test]
    fn hook_source_trust() {
        use crate::adapters::output::profile::project_key;
        use std::process::Command;

        // Exercise the real print trust lookup with an isolated profile. Never
        // change RYUZI_CONFIG_DIR in the process running the other unit tests.
        const EXPECTED: &str = "RYUZI_TEST_HOOK_TRUST";
        if let Ok(expected) = env::var(EXPECTED) {
            let workspace = env::current_dir().unwrap();
            let check = |path: &Path, expected: bool| {
                let (_, trusted) = crate::adapters::output::profile::print_trust(path);
                assert!(may_run_hooks(Source::User, trusted));
                for file in [settings::PROJECT_FILE, settings::LOCAL_FILE] {
                    assert_eq!(may_run_hooks(Source::Workspace(file), trusted), expected);
                }
            };
            check(&workspace, expected == "true");
            // Forward slashes name the same key. A spelling that changes the
            // print key must not broaden trust, even for the same directory.
            check(Path::new(&project_key(&workspace)), expected == "true");
            check(&workspace.join("child").join(".."), false);
            return;
        }
        let scratch = Scratch::new("hook-trust");
        let workspace = scratch.0.join("workspace");
        fs::create_dir_all(workspace.join("child")).unwrap();
        let state = scratch.0.join(".ryuzi.json");
        let check = |expected: bool| {
            let output = Command::new(env::current_exe().unwrap())
                .args(["--exact", thread::current().name().unwrap()])
                .current_dir(&workspace)
                .env("RYUZI_CONFIG_DIR", &scratch.0)
                .env(EXPECTED, expected.to_string())
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stdout)
            );
        };
        check(false); // no state file
        fs::create_dir(&state).unwrap();
        check(false); // cannot read a directory as a file
        fs::remove_dir(&state).unwrap();
        for (folder, accepted) in [(&workspace, false), (&scratch.0, true), (&workspace, true)] {
            let record =
                json!({"projects":{(project_key(folder)):{"hasTrustDialogAccepted":accepted}}});
            fs::write(&state, record.to_string()).unwrap();
            check(accepted && folder == &workspace);
        }
    }

    #[test]
    fn hook_pairs() {
        use crate::domain::action::ToolUse;
        let scratch = Scratch::new("hook-pairs");
        let input = Input {
            session_id: "s",
            transcript_path: &scratch.0.join("s.jsonl"),
            cwd: &scratch.0,
            profile: &scratch.0,
            hook: Hook::PreToolUse {
                prompt_id: "p",
                mode: Mode::Default,
                effort: "medium",
                call: &ToolUse {
                    id: "id".into(),
                    name: "Bash".into(),
                    input: Default::default(),
                },
                child: false,
            },
        };
        let handler = |answer: &str| {
            let mut output = json!({"hookEventName":"PreToolUse","permissionDecision":answer,
                "permissionDecisionReason":answer});
            if matches!(answer, "first" | "second") {
                output["permissionDecision"] = json!("allow");
                output["updatedInput"] = json!({"command":answer});
            }
            let body = json!({"hookSpecificOutput":output});
            json!({"type":"command","command":format!("printf '%s' '{body}'")})
        };
        let mut failures = Vec::new();
        for (first, second, expected) in [
            ("allow", "deny", "deny"),
            ("deny", "allow", "deny"),
            ("ask", "deny", "deny"),
            ("deny", "ask", "deny"),
            ("allow", "ask", "ask"),
            ("ask", "allow", "ask"),
            ("ask", "pass", "ask"),
            ("pass", "ask", "ask"),
            ("allow", "pass", "allow"),
            ("pass", "allow", "allow"),
            ("pass", "deny", "deny"),
            ("deny", "pass", "deny"),
            ("first", "allow", "first"),
            ("allow", "second", "second"),
            ("first", "second", "second"),
        ] {
            let mut commands = Commands::from_settings(&json!({"hooks":{"PreToolUse":[
                {"hooks":[handler(first), handler(second)]}
            ]}}));
            let mut started = 0;
            let responses = commands
                .run(&input, &Interrupt::default(), &mut |event| {
                    if matches!(event, Progress::Started) {
                        started += 1;
                    }
                })
                .unwrap();
            let actual = match &responses.verdict.as_ref().unwrap().before {
                Some(Verdict::Block(reason)) if reason == "deny" => "deny",
                Some(Verdict::Ask(reason)) if reason == "ask" => "ask",
                Some(Verdict::Allow(None)) => "allow",
                Some(Verdict::Allow(Some(value))) => value["command"].as_str().unwrap(),
                _ => "unexpected response",
            };
            if actual != expected || started != if first == "deny" { 1 } else { 2 } {
                failures.push(format!(
                    "{first} then {second}: {actual} after {started} hooks"
                ));
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    #[test]
    fn pre_tool_utf8_cut_after_an_invalid_byte() {
        let mut source = vec![b'x'; CAP - 1];
        source[0] = 0xff;
        source.extend_from_slice("🌙".as_bytes());
        let target = Mutex::new(Vec::new());
        read(source.as_slice(), &target).unwrap();
        assert_eq!(target.into_inner().unwrap().len(), CAP - 1);
    }

    #[test]
    fn pre_tool_drains_both_streams_and_keeps_one_mib_each() {
        let scratch = Scratch::new("hook-streams");
        fs::write(
            scratch.0.join("large.sh"),
            r#"
printf '%3145728s' ''
printf '%3145728s' '' >&2
exit 2
"#,
        )
        .unwrap();
        let bash = tools::find_bash(|key| env::var(key).ok()).unwrap();
        let mut command = tools::child_command(&bash, None);
        command
            .args(["-c", "bash large.sh"])
            .current_dir(&scratch.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let output = invoke(
            command,
            b"",
            Duration::from_secs(15),
            &Interrupt::default(),
            None,
        )
        .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert_eq!(
            (output.stdout.len(), output.stderr.len()),
            (1 << 20, 1 << 20)
        );
    }

    #[test]
    fn prompt_hook_bounds_in_seconds() {
        // pretooluse-hook-bounds-and-json-print.json, sleep660 and sleep8.
        let commands = Commands::from_settings(&json!({"hooks":{"UserPromptSubmit":[{"hooks":[
            {"type":"command","command":"sleep 660"},
            {"type":"command","command":"sleep 8","timeout":2}
        ]}]}}));
        assert_eq!(commands.prompt.len(), 2);
        assert_eq!(commands.prompt[0].timeout, Duration::from_secs(600));
        assert_eq!(commands.prompt[1].timeout, Duration::from_secs(2));
    }

    #[test]
    fn exec_program_and_empty_args() {
        let mut commands = Commands::default();
        commands.append(
            &json!({"hooks":{"SessionStart":[{"hooks":[{
                "type":"command", "command":"${CLAUDE_PLUGIN_ROOT}/bin/helper", "args":[]
            }]}]}}),
            Some(PluginEnv {
                root: "plugin ${RYUZI_PROJECT_DIR} `name`".into(),
                data: "data".into(),
            }),
        );
        let folder = Path::new("workspace");
        let command = commands.startup[0].command(None, (folder, folder), None, Entrypoint::Print);
        assert_eq!(
            command.get_program(),
            "plugin ${RYUZI_PROJECT_DIR} `name`/bin/helper"
        );
        assert_eq!(command.get_args().len(), 0);
    }

    #[test]
    fn hook_no_shell_only_once_for_runnable_commands() {
        let scratch = Scratch::new("hook-no-shell");
        let mut commands = Commands::from_settings(&json!({"hooks":{
            "SessionStart":[{"hooks":[{"type":"command","command":"unused"}]}],
            "UserPromptSubmit":[{"hooks":[{"type":"command","command":"unused"}]}]
        }}));
        commands.bash = None;
        let mut notices = 0;
        let prompt = Hook::UserPromptSubmit {
            prompt_id: "p",
            mode: Mode::Default,
            prompt: "test",
        };
        for hook in [Hook::SessionStart, prompt, prompt] {
            let input = Input {
                hook,
                session_id: "s",
                cwd: &scratch.0,
                profile: &scratch.0,
                transcript_path: &scratch.0.join("s.jsonl"),
            };
            let mut report = |progress: Progress<'_>| {
                assert!(matches!(progress, Progress::NoShell));
                notices += 1;
            };
            commands
                .run(&input, &Interrupt::default(), &mut report)
                .unwrap();
            Commands::default()
                .run(&input, &Interrupt::default(), &mut report)
                .unwrap();
        }
        assert_eq!(notices, 1);
        assert!(!scratch.0.join("session-env").exists());
    }

    fn stop_run(
        scratch: &Scratch,
        settings: &Value,
        reply: &str,
        background: &[RunningShell],
    ) -> Vec<String> {
        let input = Input {
            session_id: "s",
            transcript_path: &scratch.0.join("s.jsonl"),
            cwd: &scratch.0,
            profile: &scratch.0,
            hook: Hook::Stop {
                prompt_id: "p",
                mode: Mode::Default,
                effort: "medium",
                active: true,
                reply,
                background,
            },
        };
        Commands::from_settings(settings)
            .run(&input, &Interrupt::default(), &mut |_| {})
            .unwrap()
            .blocks
    }

    #[test]
    fn stop_stdin_members_in_order() {
        // stop-hook-print.json, hookRuns[].stdinJson, with a running background command.
        let scratch = Scratch::new("hook-stop-stdin");
        // A tool event drops a group whose matcher is no text; Stop takes no matcher.
        let settings = json!({"hooks":{"Stop":[{"matcher":7,"hooks":[
            {"type":"command","command":"cat >> input"}
        ]}]}});
        let shell = RunningShell {
            id: "b1".into(),
            description: "Wait".into(),
            command: "x".repeat(1200),
            started: Instant::now(),
            moved_at_timeout: None,
            monitor: false,
        };
        assert!(stop_run(&scratch, &settings, " First reply.\n", &[]).is_empty());
        assert!(stop_run(&scratch, &settings, " \n", &[shell]).is_empty());
        let common = json!({"session_id":"s","transcript_path":scratch.0.join("s.jsonl"),
            "cwd":scratch.0,"prompt_id":"p","permission_mode":"default",
            "effort":{"level":"medium"},"hook_event_name":"Stop","stop_hook_active":true});
        let mut first = common.clone();
        first["last_assistant_message"] = json!("First reply.");
        first["background_tasks"] = json!([]);
        first["session_crons"] = json!([]);
        let mut second = common;
        second["background_tasks"] = json!([{"id":"b1","type":"shell","status":"running",
            "description":"Wait","command":format!("{}\u{2026} [+200 chars]", "x".repeat(1000))}]);
        second["session_crons"] = json!([]);
        assert_eq!(
            fs::read_to_string(scratch.0.join("input")).unwrap(),
            format!("{first}\n{second}\n")
        );
    }

    #[test]
    fn stop_block_over_the_limit_is_cut_and_not_saved() {
        let scratch = Scratch::new("hook-stop-limit");
        let command = "printf '%60000s' '' >&2; exit 2";
        let settings = json!({"hooks":{"Stop":[{"hooks":[{"type":"command","command":command}]}]}});
        let blocks = stop_run(&scratch, &settings, "reply", &[]);
        let text = format!("[{command}]: {}", " ".repeat(60_000));
        let omitted = text.len() - 50_000;
        assert_eq!(
            blocks,
            [format!(
                "{}\n\n... [{omitted} characters truncated] ...\n\n{}",
                &text[..25_000],
                &text[text.len() - 25_000..]
            )]
        );
        assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 0);
    }

    #[test]
    fn stop_interrupt_leaves_no_block() {
        let scratch = Scratch::new("hook-stop-interrupt");
        let cwd = &scratch.0;
        let mut commands = Commands::from_settings(&json!({"hooks":{"Stop":[{"hooks":[
            {"type":"command","command":"echo first >&2; exit 2"},
            {"type":"command","command":"echo started > child; sleep 8","timeout":10}
        ]}]}}));
        let event = Input {
            session_id: "s",
            transcript_path: &cwd.join("s.jsonl"),
            cwd,
            profile: cwd,
            hook: Hook::Stop {
                prompt_id: "p",
                mode: Mode::Default,
                effort: "medium",
                active: false,
                reply: "reply",
                background: &[],
            },
        };
        let interrupt = Interrupt::default();
        let start = Instant::now();
        thread::scope(|s| {
            let hook = s.spawn(|| commands.run(&event, &interrupt, &mut |_| {}));
            while !cwd.join("child").exists()
                && !hook.is_finished()
                && start.elapsed() < Duration::from_secs(4)
            {
                thread::sleep(Duration::from_millis(10));
            }
            interrupt.set();
            assert!(hook.join().unwrap().unwrap().blocks.is_empty());
        });
        assert!(cwd.join("child").exists());
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn plugin_stop_commands_run_in_print_only() {
        let settings = json!({"hooks":{"Stop":[{"hooks":[
            {"type":"command","command":"helper","args":[]},
            {"type":"command","command":"helper"}
        ]}]}});
        for shell in [true, false] {
            let mut commands = Commands {
                shell,
                ..Default::default()
            };
            commands.append(
                &settings,
                Some(PluginEnv {
                    root: "plugin".into(),
                    data: "data".into(),
                }),
            );
            assert_eq!(commands.stop.len(), if shell { 0 } else { 2 });
        }
    }

    #[test]
    fn prompt_hook_interrupt_ends_sleeping_child() {
        let scratch = Scratch::new("hook-interrupt");
        let cwd = &scratch.0;
        fs::write(
            cwd.join("hook.sh"),
            "(echo started > child; sleep 2; echo survived > survivor) &\nsleep 8\n",
        )
        .unwrap();
        let mut commands = Commands::from_settings(&json!({"hooks":{"UserPromptSubmit":[{"hooks":[
            {"type":"command","command":"bash hook.sh","timeout":10}
        ]}]}}));
        let event = Input {
            session_id: "s",
            transcript_path: &cwd.join("s.jsonl"),
            cwd,
            profile: cwd,
            hook: Hook::UserPromptSubmit {
                prompt_id: "p",
                mode: Mode::Default,
                prompt: "hello",
            },
        };
        let interrupt = Interrupt::default();
        let start = Instant::now();
        thread::scope(|s| {
            let hook = s.spawn(|| commands.run(&event, &interrupt, &mut |_| {}));
            while !cwd.join("child").exists()
                && !hook.is_finished()
                && start.elapsed() < Duration::from_secs(4)
            {
                thread::sleep(Duration::from_millis(10));
            }
            interrupt.set();
            assert!(hook.join().unwrap().unwrap().contexts.is_empty());
        });
        assert!(cwd.join("child").exists());
        assert!(start.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(2200));
        assert!(!cwd.join("survivor").exists());
    }

    /// A worktree that someone else deletes does not switch off the hooks of the Session in it: a
    /// guard runs in the launch's folder then. Ryuzi's own: the comparator's process works in the
    /// worktree, and Windows deletes no such folder.
    #[test]
    fn a_hook_runs_in_the_launch_folder_once_the_sessions_is_gone() {
        use crate::domain::action::ToolUse;
        let scratch = Scratch::new("hook-gone");
        let gone = scratch.0.join("wt");
        let settings = json!({"hooks":{
            "PreToolUse":[{"hooks":[{"type":"command","command":"touch pre; echo GUARD >&2; exit 2"}]}],
            "PostToolUse":[{"hooks":[{"type":"command","command":"touch post"}]}]
        }});
        let mut commands = Commands {
            project: Some(scratch.0.clone()),
            ..Commands::from_settings(&settings)
        };
        let call = ToolUse {
            id: "id".into(),
            name: "Bash".into(),
            input: Default::default(),
        };
        let input = Input {
            session_id: "s",
            transcript_path: &scratch.0.join("s.jsonl"),
            cwd: &gone,
            profile: &scratch.0,
            hook: Hook::PreToolUse {
                prompt_id: "p",
                mode: Mode::Default,
                effort: "medium",
                call: &call,
                child: false,
            },
        };
        fs::create_dir(&gone).unwrap();
        let there = commands.run(&input, &Interrupt::default(), &mut |_| {});
        let after = there.unwrap().verdict.unwrap().after.unwrap();
        assert!(gone.join("pre").is_file());
        fs::remove_dir_all(&gone).unwrap();

        let run = crate::application::tools::ShellRun::default();
        let report = Box::new(|_: &str, _: Progress<'_>| {});
        after(&call, Completion::Bash(&run), Duration::ZERO, report);
        assert!(scratch.0.join("post").is_file());
        let verdict = commands.run(&input, &Interrupt::default(), &mut |_| {});
        let before = verdict.unwrap().verdict.unwrap().before;
        assert!(matches!(before, Some(Verdict::Block(why)) if why.contains("GUARD")));
        assert!(scratch.0.join("pre").is_file());
    }

    /// fixtures/extensions/user-and-flag-hooks-untrusted-120x40-and-print.json, hookEnvironment:
    /// a hook of the interactive shell sees the entrypoint `cli`, one of print mode `sdk-cli`.
    #[test]
    fn hook_entrypoint_of_the_shell_and_of_print() {
        use crate::domain::action::ToolUse;
        let scratch = Scratch::new("hook-entrypoint");
        let cwd = &scratch.0;
        let settings = json!({"hooks":{
            "PreToolUse":[{"matcher":"Bash","hooks":[
                {"type":"command","command":"printf '%s' \"$RYUZI_ENTRYPOINT\" > pre"}
            ]}],
            "PostToolUse":[{"matcher":"Bash","hooks":[
                {"type":"command","command":"printf '%s' \"$RYUZI_ENTRYPOINT\" > post"}
            ]}]
        }});
        let call = ToolUse {
            id: "id".into(),
            name: "Bash".into(),
            input: Default::default(),
        };
        let input = Input {
            session_id: "s",
            transcript_path: &cwd.join("s.jsonl"),
            cwd,
            profile: cwd,
            hook: Hook::PreToolUse {
                prompt_id: "p",
                mode: Mode::Default,
                effort: "medium",
                call: &call,
                child: false,
            },
        };
        for (mut commands, expected) in [
            (Commands::from_settings(&settings), "sdk-cli"),
            (Commands::shell_from_settings(&settings), "cli"),
        ] {
            let hooks = commands
                .run(&input, &Interrupt::default(), &mut |_| {})
                .unwrap()
                .verdict
                .unwrap();
            let run = crate::application::tools::ShellRun::default();
            (hooks.after.unwrap())(
                &call,
                Completion::Bash(&run),
                Duration::ZERO,
                Box::new(|_, _| {}),
            );
            for file in ["pre", "post"] {
                assert_eq!(fs::read_to_string(cwd.join(file)).unwrap(), expected);
            }
        }
    }

    /// The shell's constructor reads what print mode's reads, under the same trust rule
    /// (ADR 0052): the user's hooks always, the project's and the local settings' hooks of a
    /// trusted Workspace only, then the hooks of a plugin named at launch; `disableAllHooks`
    /// leaves none.
    #[test]
    fn shell_hooks_come_from_the_sources_print_reads() {
        use std::process::Command;

        // The user's settings file is found through RYUZI_CONFIG_DIR, which is never changed in
        // the process running the other unit tests.
        const CHILD: &str = "RYUZI_TEST_SHELL_HOOKS";
        if let Ok(disabled) = env::var(CHILD) {
            let workspace = env::current_dir().unwrap();
            let loaded = plugins::load(&workspace, &["plugin".into()], true);
            let names = |commands: &Commands| -> Vec<String> {
                commands.pre.iter().map(|h| h.command.clone()).collect()
            };
            let read = |trusted| {
                let commands = Commands::for_shell(&workspace, trusted, &loaded);
                let (print, _) = Commands::for_print(&workspace, trusted, &loaded);
                assert_eq!(names(&commands), names(&print));
                assert_eq!((commands.shell, print.shell), (true, false));
                (names(&commands), commands.post.len())
            };
            if disabled == "true" {
                assert_eq!(read(true), (Vec::new(), 0));
                return;
            }
            assert_eq!(
                read(true),
                (
                    ["user", "project", "local", "plugin"]
                        .map(String::from)
                        .to_vec(),
                    1
                )
            );
            assert_eq!(
                read(false),
                (["user", "plugin"].map(String::from).to_vec(), 1)
            );
            return;
        }
        let scratch = Scratch::new("hook-shell-sources");
        let workspace = scratch.0.join("workspace");
        let pre = |name: &str| json!({"hooks":{"PreToolUse":[{"hooks":[{"type":"command","command":name}]}]}});
        let mut user = pre("user");
        user["hooks"]["PostToolUse"] = json!([{"hooks":[{"type":"command","command":"after"}]}]);
        let plugin = workspace.join("plugin");
        fs::create_dir_all(workspace.join(".ryuzi")).unwrap();
        fs::create_dir_all(plugin.join(plugins::MANIFEST_FOLDER)).unwrap();
        fs::create_dir_all(plugin.join("hooks")).unwrap();
        fs::write(scratch.0.join("settings.json"), user.to_string()).unwrap();
        fs::write(
            workspace.join(settings::PROJECT_FILE),
            pre("project").to_string(),
        )
        .unwrap();
        fs::write(
            plugin.join(plugins::MANIFEST_FOLDER).join("plugin.json"),
            json!({"name":"plug"}).to_string(),
        )
        .unwrap();
        // An inline plugin's tool hook counts only with its arguments given.
        let mut inline = pre("plugin");
        inline["hooks"]["PreToolUse"][0]["hooks"][0]["args"] = json!([]);
        fs::write(plugin.join("hooks/hooks.json"), inline.to_string()).unwrap();
        for disabled in [false, true] {
            let mut local = pre("local");
            local["disableAllHooks"] = json!(disabled);
            fs::write(workspace.join(settings::LOCAL_FILE), local.to_string()).unwrap();
            let output = Command::new(env::current_exe().unwrap())
                .args(["--exact", thread::current().name().unwrap()])
                .current_dir(&workspace)
                .env("RYUZI_CONFIG_DIR", &scratch.0)
                .env(CHILD, disabled.to_string())
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stdout)
            );
        }
    }
}
