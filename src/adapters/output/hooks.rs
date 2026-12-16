//! Print mode's settings and inline plugin command hooks (ADRs 0046 and 0052).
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
    plugins, profile, settings, tools,
};
use crate::application::hooks::{
    AfterTool, Blocked, Context, Hook, Input, Outcome, Progress, PromptHooks, Responses, Verdict,
};
use crate::application::retry::Interrupt;
use crate::application::tools::bash;
use crate::domain::plugin::{name, Inventory};
use crate::domain::session::Message;

#[derive(Clone)]
struct PluginEnv {
    root: String,
    data: std::path::PathBuf,
}

#[derive(Clone)]
struct Handler {
    matcher: String,
    command: String,
    args: Option<Vec<String>>,
    timeout: Duration,
    plugin: Option<PluginEnv>,
}

#[derive(Default)]
pub struct Commands {
    startup: Vec<Handler>,
    prompt: Vec<Handler>,
    pre: Vec<Handler>,
    post: Vec<Handler>,
    invalid: Vec<(&'static str, String)>,
    bash: Option<std::path::PathBuf>,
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

impl Commands {
    pub fn for_print(
        workspace: &Path,
        trusted: bool,
        loaded: &Inventory,
    ) -> (Self, Vec<(&'static str, usize)>) {
        // settings-merge-print.json records both submit hooks but no source order.
        let files = [
            Source::User,
            Source::Workspace(settings::PROJECT_FILE),
            Source::Workspace(settings::LOCAL_FILE),
        ];
        let mut withheld = Vec::new();
        let mut commands = Self::default();
        let mut disabled = false;
        for source in files {
            let Some(settings) = source.read(workspace) else {
                continue;
            };
            if !may_run_hooks(source, trusted) {
                if let Source::Workspace(file) = source {
                    let count = [
                        "SessionStart",
                        "UserPromptSubmit",
                        "PreToolUse",
                        "PostToolUse",
                    ]
                    .into_iter()
                    .filter_map(|event| settings["hooks"][event].as_array())
                    .flatten()
                    .flat_map(command_handlers)
                    .count();
                    if count > 0 {
                        withheld.push((file, count));
                    }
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
        if disabled {
            return (Self::default(), withheld);
        }
        if let Some(profile) = profile::data_dir() {
            for (plugin, file) in plugins::inline_hooks(loaded) {
                let folder = format!("{}-inline", plugin.name);
                if !name::is_plain_folder(&folder) {
                    continue;
                }
                commands.append(
                    &file,
                    Some(PluginEnv {
                        root: profile::project_key(&plugin.root),
                        data: profile.join("plugins/data").join(&folder),
                    }),
                );
            }
        }
        commands.resolve_shell();
        (commands, withheld)
    }

    fn append(&mut self, settings: &Value, plugin: Option<PluginEnv>) {
        for (event, handlers) in [
            ("SessionStart", &mut self.startup),
            ("UserPromptSubmit", &mut self.prompt),
            ("PreToolUse", &mut self.pre),
            ("PostToolUse", &mut self.post),
        ] {
            for group in settings["hooks"][event].as_array().into_iter().flatten() {
                // Inline shell hooks are registered only for SessionStart.
                let mut commands = command_handlers(group)
                    .filter(|h| plugin.is_none() || event == "SessionStart" || h.args.is_some())
                    .peekable();
                if plugin.is_some() && commands.peek().is_none() {
                    continue;
                }
                let matcher = match (event, group.get("matcher")) {
                    ("SessionStart", source) if !startup_matches(source) => continue,
                    ("SessionStart" | "UserPromptSubmit", _) | (_, None) => "",
                    (_, Some(Value::String(text))) => text,
                    (_, Some(other)) => {
                        self.invalid.push((event, other.to_string()));
                        continue;
                    }
                };
                if !matches!(matcher, "" | "*")
                    && !matcher.split('|').all(|name| {
                        !name.is_empty()
                            && name
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                    })
                {
                    self.invalid.push((event, matcher.to_owned()));
                    continue;
                }
                for mut handler in commands {
                    handler.matcher = matcher.to_owned();
                    handler.plugin = plugin.clone();
                    handlers.push(handler);
                }
            }
        }
        // All three recordings cover only Bash for PostToolUse.
        self.post.retain(|handler| handler.matches("Bash"));
    }

    fn after(&self, cwd: &Path, mut input: Value, interrupt: Interrupt) -> AfterTool {
        let handlers = self.post.clone();
        let bash = self.bash.clone();
        let cwd = cwd.to_owned();
        Box::new(move |call, run, elapsed, mut report| {
            input["hook_event_name"] = json!("PostToolUse");
            input["tool_input"] = json!(call.input);
            // Ryuzi joins shell output, so stderr stays empty. noOutputExpected is true exactly when output is empty.
            // Only true without output (tool-use-hooks-print) and false with output (posttooluse-additional-context-print, user-tool-hook-inputs-and-matchers-print) are recorded.
            input["tool_response"] = json!({
                "stdout":run.output.trim_end_matches(['\n','\r']), "stderr":"",
                "interrupted":run.interrupted, "isImage":false,
                "noOutputExpected":run.output.trim().is_empty()
            });
            input["tool_use_id"] = json!(call.id);
            input["duration_ms"] = json!(elapsed.as_millis());
            let stdin = format!("{input}\n");
            let mut notes = Vec::new();
            for handler in handlers {
                if interrupt.is_set() {
                    break;
                }
                let command =
                    handler.command(bash.as_deref(), &cwd, input["effort"]["level"].as_str());
                // tool-use-hooks-print.json and posttooluse-additional-context-print.json
                // leave failures, timeouts, other exits and unrecognized output uncovered.
                // Run, ignore and continue, except for exit 2 recorded in
                // user-tool-hook-inputs-and-matchers-print.json (hk-post-block).
                if let Some(output) = handler.run(command, &stdin, &interrupt, false, &mut report) {
                    notes.extend(post_note(&handler.command, &output));
                }
            }
            notes
        })
    }

    fn handlers(&self, hook: Hook<'_>) -> &[Handler] {
        match hook {
            Hook::SessionStart => &self.startup,
            Hook::UserPromptSubmit { .. } => &self.prompt,
            Hook::PreToolUse { .. } => &self.pre,
        }
    }

    fn resolve_shell(&mut self) {
        if [&self.startup, &self.prompt, &self.pre, &self.post]
            .into_iter()
            .flatten()
            .any(|h| h.args.is_none())
        {
            self.bash = tools::find_bash(|key| env::var(key).ok());
        }
    }
}

fn post_note(command: &str, output: &Output) -> Option<Message> {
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
            format!("PostToolUse:Bash hook additional context: {context}")
        }
        2 if output.discarded == 0 && !output.stderr.is_empty() => {
            let stderr = std::str::from_utf8(&output.stderr).ok()?;
            format!("PostToolUse:Bash hook blocking error from command: \"{command}\": [{command}]: {stderr}")
        }
        _ => return None,
    };
    Some(Message::System(text))
}

fn startup_matches(matcher: Option<&Value>) -> bool {
    // session-start-matchers-print.json also records "start.*" matching startup.
    match matcher {
        None => true,
        Some(Value::String(pattern)) => {
            matches!(pattern.as_str(), "" | "*")
                || regex::Regex::new(&format!(r"\A(?:{pattern})\z"))
                    .is_ok_and(|re| re.is_match("startup"))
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
                matcher: String::new(),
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

impl Handler {
    fn matches(&self, tool: &str) -> bool {
        matches!(self.matcher.as_str(), "" | "*")
            || self.matcher.split('|').any(|name| name == tool)
    }

    fn command(
        &self,
        bash: Option<&Path>,
        cwd: &Path,
        effort: Option<&str>,
    ) -> std::process::Command {
        let project = profile::project_key(cwd);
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
            .env("RYUZI_ENTRYPOINT", Entrypoint::Print.name())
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

impl PromptHooks for Commands {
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
        let startup = matches!(input.hook, Hook::SessionStart);
        let tool = match input.hook {
            Hook::PreToolUse { call, .. } => Some(call),
            _ => None,
        };
        if interrupt.is_set() {
            return Ok(responses);
        }
        let bash_tool = tool.is_some_and(|call| call.name == "Bash");
        if self.bash.is_none()
            && (self.handlers(input.hook).iter().any(|h| h.args.is_none())
                || bash_tool && self.post.iter().any(|h| h.args.is_none()))
        {
            for handlers in [
                &mut self.startup,
                &mut self.prompt,
                &mut self.pre,
                &mut self.post,
            ] {
                handlers.retain(|h| h.args.is_some());
            }
            report(Progress::NoShell);
        }
        let handlers = self.handlers(input.hook);
        let post = bash_tool && !self.post.is_empty();
        if handlers.is_empty() && !post {
            return Ok(responses);
        }
        let mut stdin = json!({
            "session_id":input.session_id,
            "transcript_path":input.transcript_path.to_string_lossy(),
            "cwd":input.cwd.to_string_lossy()
        });
        let env_dir = match input.hook {
            Hook::SessionStart => {
                stdin["hook_event_name"] = json!("SessionStart");
                stdin["source"] = json!("startup");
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
        };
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
            let mut command = handler.command(self.bash.as_deref(), input.cwd, effort);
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
                        &call.id,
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
        Ok(responses)
    }
}

fn tool_answer(bytes: &[u8], report: &mut dyn FnMut(Progress<'_>)) -> Verdict {
    let Ok(json) = serde_json::from_slice::<Value>(bytes) else {
        return Verdict::Pass;
    };
    if let Some(message) = json["systemMessage"].as_str() {
        report(Progress::Notice(message));
    }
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

fn blocking_error(
    input: &Input<'_>,
    id: &str,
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
    if discarded == 0
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        let folder = journal::tool_results(input.profile, input.cwd, input.session_id);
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
            result.push_str(&bash::persisted(&path, &text, &text));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::domain::permission::Mode;
    use serde_json::json;
    use std::{fs, thread, time::Instant};

    impl Commands {
        fn from_settings(settings: &Value) -> Self {
            let mut commands = Self::default();
            commands.append(settings, None);
            commands.resolve_shell();
            commands
        }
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
                let (_, trusted) = crate::print_trust(path);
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
        let command = commands.startup[0].command(None, Path::new("workspace"), None);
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
}
