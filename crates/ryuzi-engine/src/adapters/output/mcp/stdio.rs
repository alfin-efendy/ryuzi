//! Starting a configured peer and keeping its process tree for the lifetime of its pipes.

use std::env;
use std::fs;
use std::io::{self, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Stdio};
use std::sync::{Arc, LazyLock, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use regex::Regex;

use super::{Error, StdioConfig};
use crate::adapters::output::{plugins, profile, tools};
use crate::domain::plugin::Plugin;
use crate::domain::secret;
use tools::job;

const STDERR_LIMIT: usize = 2_000;

pub(super) fn reason(error: &Error) -> String {
    match error {
        Error::Timeout => format!(
            "connection timed out after {}ms",
            super::START_LIMIT.as_millis()
        ),
        Error::Failed(reason) | Error::StdioTimeout(reason) | Error::StdioClosed(reason) => {
            reason.clone()
        }
        Error::Rpc(error) => {
            let message = error["message"].as_str().unwrap_or("missing message");
            match error["code"].as_i64() {
                Some(code) => format!("JSON-RPC error {code}: {message}"),
                None => format!("JSON-RPC error: {message}"),
            }
        }
        Error::Http(_) => String::new(),
    }
}

pub(super) fn clean<'a>(text: &str, values: impl Iterator<Item = &'a str>) -> String {
    mask_text(text, values, 0)
}

// Mark spans in the original text so one replacement cannot hide the start
// of another secret. The raw lookbehind is context only, never printable.
fn mask_text<'a>(text: &str, values: impl Iterator<Item = &'a str>, hidden: usize) -> String {
    static USER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)[a-z][a-z0-9+.-]*://([^\s/?#]*)@").unwrap());
    static QUERY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)[a-z][a-z0-9+.-]*://[^\s?#]*\?([^\s"']*)"#).unwrap());
    static CREDENTIAL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)(?:\bx-api-key["']?\s*[:=]\s*["']?|\b(?:basic|bearer|token)\s+|\b(?:token|access_token|api_key|apikey|key|secret|password)=["']?)([^\s"'<>]+)"#)
            .unwrap()
    });
    static ESCAPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"%[a-fA-F0-9]{2}").unwrap());
    let mut masked = vec![false; text.len()];
    masked[..text.ceil_char_boundary(hidden)].fill(true);
    let normalized = ESCAPE.replace_all(text, |m: &regex::Captures| m[0].to_ascii_uppercase());
    // Short configured values (fewer than four characters) stay literal.
    for value in values.filter(|v| v.chars().count() >= 4) {
        for (at, _) in text.match_indices(value) {
            masked[at..at + value.len()].fill(true);
        }
        let encoded: String = form_urlencoded::byte_serialize(value.as_bytes()).collect();
        if encoded == value && !value.contains('*') {
            continue;
        }
        let percent = encoded
            .replace('+', "%20")
            .replace("%7E", "~")
            .replace('*', "%2A");
        for pattern in [&encoded, &percent] {
            for (at, _) in normalized.match_indices(pattern) {
                masked[at..at + pattern.len()].fill(true);
            }
        }
    }
    for rule in [&*USER, &*QUERY, &*CREDENTIAL] {
        for captures in rule.captures_iter(text) {
            masked[captures.get(1).unwrap().range()].fill(true);
        }
    }
    for range in secret::masked_ranges(text) {
        masked[range].fill(true);
    }
    let mut out = String::new();
    for (i, ch) in text.char_indices() {
        if !masked[i] {
            out.push(if ch.is_control() { ' ' } else { ch });
        } else if i == 0 || !masked[i - 1] {
            out.push_str("<token>");
        }
    }
    out
}

pub(super) fn record(name: &str, error: &Error) {
    with_log_directory(|dir| log_failure(dir, name, error));
}

pub(super) fn log_truncation(reason: &str) {
    with_log_directory(|dir| write_log(dir, &format!("MCP {reason}")));
}

fn with_log_directory(write: impl FnOnce(&Path) -> io::Result<()>) {
    #[cfg(test)]
    let scratch = profile::tests::Scratch::new("mcp-diagnostics");
    #[cfg(test)]
    let dir = Some(scratch.0.clone());
    #[cfg(not(test))]
    let dir = crate::adapters::output::temporary::directory();
    if let Some(dir) = dir {
        let _ = write(&dir);
    }
}

fn rotate(entries: impl IntoIterator<Item = io::Result<fs::DirEntry>>) -> io::Result<()> {
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^mcp-[0-9]+-[0-9]+\.log$").unwrap());
    let mut logs = Vec::new();
    for entry in entries {
        let entry = match entry {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            other => other?,
        };
        if !entry.file_name().to_str().is_some_and(|n| NAME.is_match(n)) {
            continue;
        }
        let path = entry.path();
        // One lookup checks type and timestamp without following symlinks.
        match path.symlink_metadata() {
            Ok(meta) if meta.is_file() => logs.push((meta.modified()?, path)),
            Ok(_) => (),
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        }
    }
    logs.sort_unstable();
    let excess = logs.len().saturating_sub(20);
    for (_, path) in logs.into_iter().take(excess) {
        if let Err(error) = fs::remove_file(path) {
            if error.kind() != io::ErrorKind::NotFound {
                return Err(error);
            }
        }
    }
    Ok(())
}

// Keep print mode quiet. Never include the launch environment or RPC error data.
pub(super) fn log_failure(dir: &Path, name: &str, error: &Error) -> io::Result<()> {
    let reason = clean(&reason(error), std::iter::empty());
    let name = clean(name, std::iter::empty());
    write_log(dir, &format!("MCP server {name:?} failed: {reason:?}"))
}

fn write_log(dir: &Path, message: &str) -> io::Result<()> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    write_log_at(dir, message, stamp)
}

fn write_log_at(dir: &Path, message: &str, mut stamp: u128) -> io::Result<()> {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    fs::create_dir_all(dir)?;
    if !dir.symlink_metadata()?.is_dir() {
        return Err(io::Error::other("Invalid MCP log directory"));
    }
    let mut options = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.write(true).create_new(true);
    let mut file = loop {
        let path = dir.join(format!("mcp-{}-{stamp}.log", std::process::id()));
        match options.open(path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => stamp += 1,
            other => break other?,
        }
    };
    writeln!(file, "{message}")?;
    drop(file);
    rotate(fs::read_dir(dir)?)
}

impl StdioConfig {
    fn launch_config(&self, plugin: Option<&Plugin>) -> Result<Self, Error> {
        let Some(plugin) = plugin else {
            return self.expanded(|name| env::var(name).ok());
        };
        // A hook can create this directory. The server receives the path only.
        let data = profile::data_dir()
            .map(|profile| plugins::plugins_dir(&profile))
            .ok_or_else(|| Error::Failed("No plugin data directory".into()))?
            .join("data")
            .join(format!("{}-inline", plugin.name));
        let root = profile::project_key(&plugin.root);
        let data = profile::project_key(&data);
        let paths = plugins::environment(&root, &data);
        let mut config = self.expanded(|name| {
            paths
                .iter()
                .find_map(|&(key, value)| (key == name).then(|| value.to_owned()))
                .or_else(|| env::var(name).ok())
        })?;
        for (key, value) in paths {
            config.env.insert(key.into(), value.into());
        }
        Ok(config)
    }

    fn expanded(&self, var: impl Fn(&str) -> Option<String>) -> Result<Self, Error> {
        let expand = |value: &String| {
            let mut rest = value.as_str();
            let mut expanded = String::new();
            while let Some((prefix, after)) = rest.split_once("${") {
                let Some((expression, tail)) = after.split_once('}') else {
                    break;
                };
                expanded.push_str(prefix);
                let (name, fallback) = match expression.split_once(":-") {
                    Some((name, default)) => (name, Some(default)),
                    None => (expression, None),
                };
                let value = var(name)
                    .or_else(|| fallback.map(str::to_owned))
                    .ok_or_else(|| Error::Failed(format!("Unset environment variable: {name}")))?;
                expanded.push_str(&value);
                rest = tail;
            }
            expanded.push_str(rest);
            Ok::<_, Error>(expanded)
        };
        Ok(Self {
            command: expand(&self.command)?,
            args: self.args.iter().map(expand).collect::<Result<_, _>>()?,
            env: self
                .env
                .iter()
                .map(|(name, value)| Ok((name.clone(), expand(value)?)))
                .collect::<Result<_, Error>>()?,
        })
    }
}

#[derive(Default)]
struct StderrTail {
    bytes: Vec<u8>,
    hidden: usize,
    in_credential: bool,
}

impl StderrTail {
    fn push(&mut self, bytes: &[u8], context: usize) {
        self.bytes.extend_from_slice(bytes);
        let capacity = STDERR_LIMIT + context;
        if self.bytes.len() <= 2 * capacity {
            return;
        }
        let cut = self.bytes.len() - capacity;
        // A URL or credential may itself exceed the entire buffer. Remember
        // whether the discarded bytes started a word that must stay hidden.
        static OPEN: LazyLock<regex::bytes::Regex> = LazyLock::new(|| {
            regex::bytes::Regex::new(r#"(?i-u)(?:://|\bx-api-key["']?\s*[:=]\s*|\b(?:basic|bearer|token)\s+|\b(?:token|access_token|api_key|apikey|key|secret|password)=)\S*\z"#).unwrap()
        });
        let boundary = cut + context;
        self.in_credential = (self.in_credential
            && !self.bytes[self.hidden..boundary]
                .iter()
                .any(u8::is_ascii_whitespace))
            || OPEN.is_match(&self.bytes[..boundary]);
        self.bytes.drain(..cut);
        self.hidden = context;
    }

    fn masked(&self, values: &[String]) -> String {
        let text = String::from_utf8_lossy(&self.bytes);
        // A partial last character in the prefix counts once, just like the
        // complete character in the retained text. Hide it in full.
        let prefix = String::from_utf8_lossy(&self.bytes[..self.hidden]);
        let mut hidden = text
            .char_indices()
            .nth(prefix.chars().count())
            .map_or(text.len(), |(offset, _)| offset);
        if self.in_credential {
            hidden += text[hidden..]
                .find(char::is_whitespace)
                .unwrap_or(text.len() - hidden);
        }
        let masked = mask_text(&text, values.iter().map(String::as_str), hidden);
        masked[masked.ceil_char_boundary(masked.len().saturating_sub(STDERR_LIMIT))..].into()
    }
}

pub(super) struct Process {
    child: Mutex<Child>,
    pub(super) step: Arc<Mutex<String>>,
    values: Vec<String>,
    stderr: Arc<Mutex<StderrTail>>,
    drain: Option<thread::JoinHandle<()>>,
    #[cfg(windows)]
    job: job::Job,
}

pub(super) fn start(
    config: &StdioConfig,
    workspace: &Path,
    plugin: Option<&Plugin>,
) -> Result<(Process, BufReader<ChildStdout>, ChildStdin), Error> {
    let config = config.launch_config(plugin)?;
    let mut command =
        tools::child_command(Path::new(&config.command), env::var("HOME").ok().as_deref());
    command
        .args(config.args)
        .envs(&config.env)
        .current_dir(workspace)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    let job = {
        let job = job::Job::strict()
            .ok_or_else(|| Error::Failed("Could not create MCP server job".into()))?;
        job::suspended_without_window(&mut command);
        job
    };
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn()?;
    #[cfg(windows)]
    if let Err(reason) = job.start(&child) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Error::Failed(reason));
    }
    let reader = BufReader::new(child.stdout.take().unwrap());
    let writer = child.stdin.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let tail = Arc::new(Mutex::new(StderrTail::default()));
    let mut process = Process {
        child: Mutex::new(child),
        step: Arc::new(Mutex::new("launch".into())),
        values: config.env.into_values().collect(),
        stderr: tail.clone(),
        drain: None,
        #[cfg(windows)]
        job,
    };
    // Reserve 8 KiB for URL/header syntax and up to three bytes per
    // configured byte for percent escapes, beyond the visible tail.
    let context = 8192 + 3 * process.values.iter().map(String::len).max().unwrap_or(0);
    process.drain = Some(thread::Builder::new().spawn(move || {
        let mut buf = [0; 8192];
        loop {
            let n = match stderr.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            };
            tail.lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(&buf[..n], context);
        }
    })?);
    Ok((process, reader, writer))
}

impl Process {
    pub(super) fn clean(&self, text: &str) -> String {
        clean(text, self.values.iter().map(String::as_str))
    }

    pub(super) fn mask(&self, error: Error) -> Error {
        match error {
            Error::Rpc(error) => {
                Error::Failed(self.clean(error["message"].as_str().unwrap_or("MCP request failed")))
            }
            Error::Failed(text) => Error::Failed(self.clean(&text)),
            other => other,
        }
    }

    fn child(&self) -> std::sync::MutexGuard<'_, Child> {
        self.child.lock().unwrap_or_else(|e| e.into_inner())
    }

    // stdout can close just before exit. Allow the status and last stderr write to
    // arrive, but a descendant can keep stderr open indefinitely. Sample before
    // closing stdin or terminating the job so our cleanup cannot supply the status.
    pub(super) fn failure(&self, error: Error, deadline: Instant) -> Error {
        let step = self.step.lock().unwrap_or_else(|e| e.into_inner());
        let until = deadline.min(Instant::now() + Duration::from_millis(100));
        self.wait_until(until);
        while self.drain.as_ref().is_some_and(|d| !d.is_finished()) && Instant::now() < until {
            thread::sleep(Duration::from_millis(2));
        }
        let status = match self.child().try_wait() {
            Ok(Some(status)) => match status.code() {
                Some(code) => format!("exit code {code}"),
                None => status.to_string(),
            },
            Ok(None) => "still running".into(),
            Err(e) => format!("exit status unavailable: {e}"),
        };
        let stderr = self
            .stderr
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .masked(&self.values);
        let reason: String = self.clean(&reason(&error)).chars().take(512).collect();
        let message = format!("{step}: {reason} ({status}), stderr: {stderr}");
        if error == Error::Timeout {
            Error::StdioTimeout(message)
        } else if matches!(error, Error::StdioClosed(_)) {
            Error::StdioClosed(message)
        } else {
            Error::Failed(message)
        }
    }

    fn wait_until(&self, deadline: Instant) {
        while let Ok(None) = self.child().try_wait() {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            thread::sleep(remaining.min(Duration::from_millis(10)));
        }
    }

    pub(super) fn reap(self: Arc<Self>, builder: thread::Builder) {
        let _ = builder.spawn(move || drop(self));
    }

    /// Waits a moment for the server to end at its closed input, then ends it and what it started.
    pub(super) fn finish(&self) {
        self.wait_until(Instant::now() + Duration::from_millis(300));
        // The peer may have exited on EOF and left a descendant running.
        self.end_tree();
        self.wait_until(Instant::now() + Duration::from_millis(600));
    }

    pub(super) fn end_tree(&self) {
        #[cfg(windows)]
        self.job.end();
        #[cfg(unix)]
        {
            let group = self.child().id() as libc::pid_t;
            let _ = job::end_group(group);
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.finish();
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::io::{self, Write};
    use std::process::{Command, Stdio};
    use std::thread;
    use std::time::{Duration, Instant};

    use serde_json::{json, Value};

    use super::*;
    use crate::adapters::output::{mcp::Peer, process, profile::tests::Scratch};
    use crate::application::tools::mcp::{Answer, Tasks};

    #[test]
    fn plugin_paths_expand_under_both_names() {
        let plugin = Plugin {
            name: "probe".into(),
            source: crate::domain::plugin::Source::Inline,
            root: "plugin folder".into(),
            version: None,
            commands: vec![],
            agents: vec![],
            hooks: 0,
            servers: 1,
            enabled: Default::default(),
        };
        let entry = StdioConfig {
            command: "${CLAUDE_PLUGIN_ROOT}/server".into(),
            args: vec![
                "${CLAUDE_PLUGIN_DATA}".into(),
                "${RYUZI_PLUGIN_ROOT}".into(),
            ],
            env: [(
                "TEST".into(),
                "${CLAUDE_PLUGIN_ROOT}:${RYUZI_PLUGIN_DATA}".into(),
            )]
            .into(),
        };
        let config = entry.launch_config(Some(&plugin)).unwrap();
        let data = profile::project_key(
            &profile::data_dir()
                .unwrap()
                .join("plugins/data/probe-inline"),
        );
        assert_eq!(config.command, "plugin folder/server");
        assert_eq!(config.args, [data.as_str(), "plugin folder"]);
        assert_eq!(config.env["TEST"], format!("plugin folder:{data}"));
        for prefix in ["RYUZI", "CLAUDE"] {
            assert_eq!(
                config.env[&format!("{prefix}_PLUGIN_ROOT")],
                "plugin folder"
            );
            assert_eq!(config.env[&format!("{prefix}_PLUGIN_DATA")], data);
        }
    }

    #[test]
    fn configuration_expands_arguments_and_environment() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/protocols/mcp-stdio-environment-print.json"
        ))
        .unwrap();
        let probe = &fixture["peer"]["config"]["mcpServers"]["probe"];
        let config = StdioConfig {
            command: "${PROBE_VAR}/server".into(),
            args: serde_json::from_value(probe["args"].clone()).unwrap(),
            env: serde_json::from_value(probe["env"].clone()).unwrap(),
        };
        let expanded = config
            .expanded(|name| {
                fixture["comparatorEnvironment"][name]
                    .as_str()
                    .map(String::from)
            })
            .unwrap();
        assert_eq!(expanded.command, "alpha/server");
        assert_eq!(expanded.args[3..], ["alpha", "fallback"]);
        assert_eq!(expanded.env["PROBE_ENV"], "alpha");
    }

    fn server(mode: &str) -> StdioConfig {
        StdioConfig {
            command: env::current_exe().unwrap().to_str().unwrap().into(),
            args: vec![
                "--exact".into(),
                concat!(module_path!(), "::child")
                    .split_once("::")
                    .unwrap()
                    .1
                    .into(),
                "--nocapture".into(),
                "--quiet".into(),
            ],
            env: [
                ("MCP_TEST_MODE".into(), mode.into()),
                ("HOME".into(), "configured".into()),
                ("ANTHROPIC_API_KEY".into(), "dummy".into()),
            ]
            .into(),
        }
    }

    #[test]
    fn missing_variable_prevents_start() {
        let scratch = Scratch::new("mcp-unset");
        let mut config = server("normal");
        config
            .env
            .insert("TEST".into(), "${RYUZI_MCP_TEST_UNSET}".into());
        let result = Peer::connect(&config, &scratch.0, None);
        assert!(
            matches!(result, Err(Error::Failed(s)) if s.starts_with("launch:") && s.contains("RYUZI_MCP_TEST_UNSET"))
        );
        assert!(!scratch.0.join("started").exists());
    }

    #[cfg(windows)]
    fn check_window() {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetConsoleWindow() -> *mut std::ffi::c_void;
        }
        // SAFETY: GetConsoleWindow takes no arguments and returns a borrowed handle.
        assert!(unsafe { GetConsoleWindow() }.is_null());
    }

    // Re-enter just this test in Cargo's test executable. Its stdout is the peer's pipe.
    #[test]
    fn child() {
        let Ok(mode) = env::var("MCP_TEST_MODE") else {
            return;
        };
        #[cfg(windows)]
        check_window();
        if mode == "descendant" {
            thread::sleep(Duration::from_secs(5));
            return;
        }
        if mode == "late-stall" {
            // As a server that a loaded computer starts late.
            thread::sleep(Duration::from_secs(1));
        }
        fs::write("started", std::process::id().to_string()).unwrap();
        if matches!(mode.as_str(), "cut" | "final-cut") {
            let offset: usize = env::var("OFFSET").unwrap().parse().unwrap();
            let value = env::var("SECRET").unwrap();
            // The last write crosses twice the drain capacity. A long URL
            // collapses during masking, exposing any surviving raw suffix.
            let capacity = STDERR_LIMIT + 8192 + 3 * value.len();
            let (cut, prefix) = if mode == "cut" {
                (capacity, " https://host/?")
            } else {
                (STDERR_LIMIT, " ")
            };
            let last = " done!!";
            let padding = "q".repeat(cut + offset - value.len() - prefix.len() - last.len());
            let first = "x".repeat(20480 - cut - offset);
            let text = format!("{first}{value}{prefix}{padding}{last}");
            io::stderr().write_all(text.as_bytes()).unwrap();
            std::process::exit(25);
        }
        if matches!(
            mode.as_str(),
            "slow-modern" | "restart-legacy" | "exit-on-init"
        ) {
            let mut attempts = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open("attempts")
                .unwrap();
            writeln!(attempts, "start").unwrap();
            if attempts.metadata().unwrap().len() > 6 {
                if mode == "slow-modern" {
                    thread::sleep(Duration::from_millis(3200));
                }
                discovery_peer(if mode == "restart-legacy" {
                    "legacy"
                } else {
                    "modern"
                });
                return;
            }
            let mut requests = io::stdin().lines();
            assert!(requests
                .next()
                .unwrap()
                .unwrap()
                .contains("server/discover"));
            assert!(requests.next().unwrap().unwrap().contains("initialize"));
            if mode != "exit-on-init" {
                println!(
                    "{}",
                    json!({"id":"server-discover-probe-1","result":{
                    "supportedVersions":["2026-07-28"],"capabilities":{"tools":{}}}})
                );
                // Stay alive so only the late discovery can trigger the restart.
                let _ = requests.next();
            }
            eprintln!("legacy peer stopped");
            std::process::exit(18);
        }
        if matches!(
            mode.as_str(),
            "modern" | "version-error" | "legacy" | "silent" | "late" | "asking"
        ) {
            discovery_peer(&mode);
            return;
        }
        if let Some(mode) = mode.strip_prefix("list-changed:") {
            list_changed_peer(mode);
            return;
        }
        if let Some(end) = mode.strip_prefix("tasks:") {
            tasks_peer(end);
            return;
        }
        if mode == "calls" {
            calls_peer();
            return;
        }
        io::stderr().write_all(&vec![b'x'; 256 * 1024]).unwrap();
        let mut descendant = None;
        for line in io::stdin().lines() {
            let request: Value = serde_json::from_str(&line.unwrap()).unwrap();
            let id = &request["id"];
            let result = match request["method"].as_str().unwrap() {
                "server/discover" if mode == "strict" => {
                    eprintln!("expected initialize first");
                    std::process::exit(17);
                }
                "server/discover" if matches!(mode.as_str(), "delay" | "stubborn") => continue,
                "server/discover" => json!({}),
                "initialize" => {
                    if mode == "delay" {
                        thread::sleep(Duration::from_millis(100));
                    }
                    if mode == "stubborn" {
                        let config = server("descendant");
                        let mut cmd = Command::new(config.command);
                        #[cfg(windows)]
                        {
                            use std::os::windows::process::CommandExt;
                            cmd.creation_flags(0x08000000);
                        }
                        let child = cmd
                            .args(config.args)
                            .envs(config.env)
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .spawn()
                            .unwrap();
                        fs::write("descendant", child.id().to_string()).unwrap();
                        descendant = Some(child);
                    }
                    json!({"protocolVersion":if mode == "unsupported" {"1999-01-01"} else {"2025-11-25"},
                           "capabilities":{"tools":{}},"serverInfo":{"name":"test","version":"1"}})
                }
                "notifications/initialized" => continue,
                "tools/list" if mode == "oversize" => {
                    io::stdout()
                        .write_all(&vec![b'x'; 16 * 1024 * 1024 + 1])
                        .unwrap();
                    return;
                }
                "tools/list" if mode == "long-url" => {
                    eprintln!(
                        "https://example.com/path?{}hidden-end last",
                        "x".repeat(100_000)
                    );
                    std::process::exit(25);
                }
                "tools/list" if mode == "secrets" => {
                    eprintln!(
                        "{} https://bob:p4ss@host/path?token=xyz {}",
                        env::var("HOME").unwrap(),
                        "a".repeat(1940)
                    );
                    std::process::exit(24);
                }
                "tools/list" if mode == "flood" => {
                    println!("{}", json!({"id":id,"result":{"tools":[]}}));
                    for _ in 0..8192 {
                        println!(
                            "{}",
                            json!({"method":"notifications/message","params":{"data":"noise"}})
                        );
                    }
                    continue;
                }
                "tools/list" if mode == "large" => {
                    json!({"tools":[{"name":"large","description":"x".repeat(500_000),"inputSchema":{}}]})
                }
                "tools/list" if mode == "crash" => {
                    if request["params"]["cursor"] == "next" {
                        eprintln!("fatal\x1b\tBearer abcdefgh12345678\nlast line");
                        std::process::exit(23);
                    }
                    json!({"tools":[], "nextCursor":"next"})
                }
                "tools/list" if matches!(mode.as_str(), "stall" | "late-stall") => {
                    io::stdout().write_all(&vec![b' '; 500_000]).unwrap();
                    io::stdout().flush().unwrap();
                    eprintln!("waiting for newline");
                    fs::write("stalled", std::process::id().to_string()).unwrap();
                    thread::sleep(Duration::from_secs(if mode == "stall" { 10 } else { 60 }));
                    return;
                }
                "tools/list" if mode == "ready" => {
                    fs::write("ready", std::process::id().to_string()).unwrap();
                    json!({"tools":[]})
                }
                "tools/list" if mode.starts_with("offer:") => {
                    json!({"tools":[{"name":&mode[6..],"inputSchema":{}}]})
                }
                "tools/list" if mode == "mixed" => {
                    json!({"tools":[{},{"name":42},{"name":"ok","inputSchema":true}]})
                }
                "tools/list" => json!({"tools":[]}),
                "tools/call" if mode == "tool-error" => {
                    json!({"isError":true,"content":[{"type":"text","text":"configured https://user:pass@host/path?private"}]})
                }
                "tools/call" if mode == "pings" => {
                    let id = "p".repeat(8192);
                    for _ in 0..100 {
                        println!("{}", json!({"method":"ping","id":id}));
                    }
                    thread::sleep(Duration::from_secs(10));
                    return;
                }
                "tools/call" => {
                    json!({"content":[env::var("HOME").unwrap(), env::var_os("RYUZI_TEST_ROOT"),
                    env::var("ANTHROPIC_API_KEY").unwrap() == "dummy"]})
                }
                method => panic!("{method}"),
            };
            println!("{}", json!({"jsonrpc":"2.0","id":id,"result":result}));
        }
        fs::write("eof", "").unwrap();
        if let Some(mut child) = descendant {
            child.wait().unwrap();
        }
    }

    fn discovery_peer(mode: &str) {
        let modern = matches!(mode, "modern" | "version-error" | "asking");
        let tools = match mode {
            "asking" => json!({"listChanged":true}),
            _ => json!({}),
        };
        let mut log = fs::File::create("requests").unwrap();
        let mut asked = None;
        for line in io::stdin().lines() {
            let line = line.unwrap();
            writeln!(log, "{line}").unwrap();
            let request: Value = serde_json::from_str(&line).unwrap();
            let id = &request["id"];
            let method = request["method"].as_str().unwrap();
            if method == "notifications/cancelled" {
                continue;
            }
            if modern {
                if method == "initialize" {
                    std::process::exit(0);
                }
                let meta = &request["params"]["_meta"];
                assert_eq!(
                    meta["io.modelcontextprotocol/protocolVersion"],
                    "2026-07-28"
                );
                assert!(meta["io.modelcontextprotocol/clientCapabilities"].is_object());
                assert_eq!(meta["io.modelcontextprotocol/clientInfo"]["name"], "ryuzi");
            }
            let result = match method {
                "server/discover" if matches!(mode, "silent" | "late") => continue,
                "server/discover" if mode == "legacy" || mode == "version-error" => {
                    let error = if modern {
                        json!({"code":-32022,"message":"Unsupported version",
                            "data":{"supported":["2099-01-01","2026-07-28"],"requested":"2026-07-28"}})
                    } else {
                        json!({"code":-32601,"message":"Method not found"})
                    };
                    println!("{}", json!({"jsonrpc":"2.0","id":id,"error":error}));
                    continue;
                }
                "server/discover" => json!({
                    "supportedVersions":["2099-01-01","2026-07-28"],"capabilities":{"tools":tools},
                    "instructions":"Use echo for text.","resultType":"complete",
                    "_meta":{"io.modelcontextprotocol/serverInfo":{"name":"Echo","version":"3"}}
                }),
                "initialize" => {
                    if mode == "late" {
                        println!(
                            "{}",
                            json!({"jsonrpc":"2.0","id":"server-discover-probe-1",
                            "error":{"code":-32601,"message":"Method not found"}})
                        );
                    }
                    json!({"protocolVersion":"2025-11-25","capabilities":{"tools":{}},
                        "serverInfo":{"name":"Echo","version":"1"}})
                }
                "notifications/initialized" => continue,
                "tools/list" if modern && request["params"].get("cursor").is_none() => {
                    json!({"tools":[],"nextCursor":"more"})
                }
                "tools/list" => match asked.take() {
                    None => json!({"tools":[{"name":"echo","inputSchema":{}}]}),
                    Some(call) => {
                        let tools = json!([{"name":"late","inputSchema":{}}]);
                        println!(
                            "{}",
                            json!({"jsonrpc":"2.0","id":id,"result":{"tools":tools}})
                        );
                        thread::sleep(Duration::from_secs(1));
                        let question = json!({"method":"elicitation/create","params":{}});
                        let result = json!({"resultType":"input_required","inputRequests":{"color":question}});
                        println!("{}", json!({"jsonrpc":"2.0","id":call,"result":result}));
                        continue;
                    }
                },
                // Says that its tools changed, asks a second after they were listed again, and
                // never answers the call made again.
                "tools/call" if mode == "asking" => {
                    if request["params"].get("inputResponses").is_none() {
                        asked = Some(id.clone());
                        let changed = "notifications/tools/list_changed";
                        println!("{}", json!({"jsonrpc":"2.0","method":changed}));
                    }
                    continue;
                }
                "tools/call" => json!({"content":[{"type":"text","text":"hello 1"}]}),
                _ => panic!("{method}"),
            };
            println!("{}", json!({"jsonrpc":"2.0","id":id,"result":result}));
        }
    }

    /// The peer of fixtures/protocols/mcp-stdio-list-changed-print.json in `mode` `declared` or
    /// `undeclared`: after answering tools/call it says its tool list changed, and lists `late`
    /// from its second list on and `later` from its third. Every method it receives goes to the
    /// file `requests`, and `eof` when its input closes. Two modes misbehave after the first call
    /// only: `flood` sends 10,000 notifications once the listing after the first has reached it,
    /// and answers that listing when Ryuzi has answered a ping sent after them, so after reading
    /// them all; `silent` never answers a listing after the first; `closing` ends, closing its
    /// output, when the second call arrives. `unanswering` never answers a call. `broken` is as
    /// `closing`, and once started again it tells so in the file `again` and ends without an
    /// answer when the file `go` is there. `deaf` closes its input before it answers the first
    /// call, and waits to be ended.
    fn list_changed_peer(mode: &str) {
        if mode == "broken" && Path::new("requests").exists() {
            let mut options = fs::OpenOptions::new();
            let mut again = options.create(true).append(true).open("again").unwrap();
            writeln!(again, "started").unwrap();
            wait_for_peer_within(Duration::from_secs(20), || Path::new("go").exists());
            return;
        }
        if mode == "stuck" && Path::new("requests").exists() && !Path::new("go").exists() {
            // Started again: it answers nothing, and the end of its input does not end it.
            fs::write("again", std::process::id().to_string()).unwrap();
            thread::sleep(Duration::from_secs(60));
            return;
        }
        let mut log = fs::File::create("requests").unwrap();
        let note = json!({"jsonrpc":"2.0","method":"notifications/tools/list_changed"});
        let (mut lists, mut calls) = (0, 0);
        let mut lines = io::stdin().lines();
        while let Some(line) = lines.next() {
            let request: Value = serde_json::from_str(&line.unwrap()).unwrap();
            let method = request["method"].as_str().unwrap();
            writeln!(log, "{method}").unwrap();
            let id = &request["id"];
            let answer = |result: Value| json!({"jsonrpc":"2.0","id":id,"result":result});
            let replies = match method {
                "server/discover" => {
                    let error = json!({"code":-32601,"message":"Method not found"});
                    vec![json!({"jsonrpc":"2.0","id":id,"error":error})]
                }
                "initialize" => vec![answer(json!({"protocolVersion":"2025-11-25",
                    "capabilities":{"tools":{"listChanged":mode != "undeclared"}},
                    "serverInfo":{"name":"probe","version":"1.0.0"}}))],
                "tools/list" => {
                    lists += 1;
                    if mode == "silent" && lists > 1 {
                        continue;
                    }
                    if mode == "flood" && lists == 2 {
                        let mut flood = format!("{note}\n").repeat(10_000);
                        flood.push_str(&format!(
                            "{}\n",
                            json!({"jsonrpc":"2.0","id":"flood","method":"ping"})
                        ));
                        io::stdout().write_all(flood.as_bytes()).unwrap();
                        io::stdout().flush().unwrap();
                        for line in lines.by_ref() {
                            let reply: Value = serde_json::from_str(&line.unwrap()).unwrap();
                            if reply["id"] == "flood" {
                                break;
                            }
                        }
                    }
                    let names = ["echo", "late", "later"];
                    let tools: Vec<_> = names[..lists.min(3)]
                        .iter()
                        .map(|name| json!({"name":name,"inputSchema":{}}))
                        .collect();
                    vec![answer(json!({ "tools": tools }))]
                }
                "tools/call" if mode == "unanswering" => continue,
                "tools/call" => {
                    calls += 1;
                    if matches!(mode, "closing" | "stuck" | "broken") && calls == 2 {
                        break;
                    }
                    let content = json!([{"type":"text","text":"ECHO:one"}]);
                    let mut replies = vec![answer(json!({ "content": content }))];
                    #[cfg(unix)]
                    if mode == "deaf" {
                        // SAFETY: nothing reads the standard input after this.
                        unsafe { libc::close(0) };
                        io::stdout()
                            .write_all(format!("{}\n", replies[0]).as_bytes())
                            .unwrap();
                        io::stdout().flush().unwrap();
                        thread::sleep(Duration::from_secs(60));
                        return;
                    }
                    if calls == 1 || matches!(mode, "declared" | "undeclared") {
                        replies.push(note.clone());
                    }
                    replies
                }
                _ => continue,
            };
            let text: String = replies.iter().map(|reply| format!("{reply}\n")).collect();
            io::stdout().write_all(text.as_bytes()).unwrap();
            io::stdout().flush().unwrap();
        }
        writeln!(log, "eof").unwrap();
    }

    const TASKS: &str = "io.modelcontextprotocol/tasks";

    /// A 2026-07-28 peer that makes a Task `task-1` of a call that declares the Tasks
    /// extension, polled every 250 ms, and ends it at the second tasks/get as `end` says:
    /// `done`, `tool-error`, `failed`, `cancelled`, `input` (it asks for input), `working`
    /// (it never ends) or `unanswering` (the call is never answered). `failed-status` and
    /// `cancelled-status` say why in the Task's status; `paused`, `bare` and `text` answer the
    /// second tasks/get with a status, a result and an answer that no Task has. `deaf` never
    /// answers tasks/get or tasks/cancel, `rude` never tasks/cancel, and `busy` never a call that
    /// declares no Tasks. `asleep` reads nothing more once called. `code:<n>` answers the first
    /// tasks/get with the error `n`, `flaky` the first seven with one, `lost` each, and `id:<id>`
    /// names the Task `id`. Every line it receives goes to the file `requests`.
    fn tasks_peer(end: &str) {
        let mut log = fs::File::create("requests").unwrap();
        let task = end.strip_prefix("id:").unwrap_or("task-1");
        let code: Option<i64> = match end {
            "lost" | "flaky" => Some(-32000),
            end => end.strip_prefix("code:").map(|code| code.parse().unwrap()),
        };
        let mut polls = 0;
        for line in io::stdin().lines() {
            let line = line.unwrap();
            writeln!(log, "{line}").unwrap();
            let request: Value = serde_json::from_str(&line).unwrap();
            let id = &request["id"];
            let params = &request["params"];
            let declared = &params["_meta"]["io.modelcontextprotocol/clientCapabilities"];
            let declared = declared["extensions"][TASKS].is_object();
            let content = json!([{"type":"text","text":"slow done: one"}]);
            let result = match request["method"].as_str().unwrap() {
                "server/discover" => json!({"resultType":"complete",
                    "supportedVersions":["2026-07-28"],
                    "capabilities":{"tools":{},"extensions":{TASKS:{}}},
                    "_meta":{"io.modelcontextprotocol/serverInfo":{"name":"peer","version":"1"}}}),
                "tools/list" => json!({"tools":[{"name":"echo","inputSchema":{}}]}),
                "tools/call" if end == "unanswering" => continue,
                "tools/call" if end == "asleep" => {
                    thread::sleep(Duration::from_secs(30));
                    return;
                }
                "tools/call" if declared => json!({"resultType":"task","taskId":task,
                    "status":"working","pollIntervalMs":250}),
                "tools/call" if end == "busy" => continue,
                "tools/call" => json!({ "content": content }),
                "tasks/get" if end == "deaf" => continue,
                "tasks/get" => {
                    assert_eq!(params["taskId"], task);
                    assert!(declared);
                    polls += 1;
                    let failing = match end {
                        "lost" => usize::MAX,
                        "flaky" => 7,
                        _ => 1,
                    };
                    if let Some(code) = code.filter(|_| polls <= failing) {
                        let error = json!({"code":code,"message":"not now"});
                        println!("{}", json!({"jsonrpc":"2.0","id":id,"error":error}));
                        continue;
                    }
                    let ended = match end {
                        _ if polls < 2 => json!({"status":"working"}),
                        "failed-status" => json!({"status":"failed",
                            "statusMessage":"out of paper"}),
                        "cancelled-status" => json!({"status":"cancelled",
                            "statusMessage":"the operator ended it"}),
                        "paused" => json!({"status":"paused"}),
                        "bare" => json!({"status":"completed","result":"slow done"}),
                        "text" => {
                            println!("{}", json!({"jsonrpc":"2.0","id":id,"result":"working"}));
                            continue;
                        }
                        "done" => json!({"status":"completed","result":{"content":content}}),
                        "tool-error" => json!({"status":"completed",
                            "result":{"content":content,"isError":true}}),
                        "failed" => json!({"status":"failed",
                            "error":{"code":-32603,"message":"slow broke: one"}}),
                        "cancelled" => json!({"status":"cancelled"}),
                        "input" => json!({"status":"input_required"}),
                        "working" | "rude" | "busy" => json!({"status":"working"}),
                        _ => json!({"status":"completed","result":{"content":content}}),
                    };
                    let mut state = json!({"resultType":"complete","taskId":task});
                    state
                        .as_object_mut()
                        .unwrap()
                        .extend(ended.as_object().unwrap().clone());
                    state
                }
                "tasks/cancel" if matches!(end, "deaf" | "rude") => continue,
                "tasks/cancel" => json!({"resultType":"complete"}),
                _ => continue,
            };
            println!("{}", json!({"jsonrpc":"2.0","id":id,"result":result}));
        }
    }

    /// A peer that answers a call by its text, as `ECHO:<text>`: `hold` never, `one` only after
    /// it answered `two`, and any other at once; at `quit` it ends. Every line it receives goes to
    /// the file `requests`, to which a server that is started again adds its own.
    fn calls_peer() {
        let mut options = fs::OpenOptions::new();
        let mut log = options.create(true).append(true).open("requests").unwrap();
        let mut first = None;
        for line in io::stdin().lines() {
            let line = line.unwrap();
            writeln!(log, "{line}").unwrap();
            let request: Value = serde_json::from_str(&line).unwrap();
            let id = &request["id"];
            let answer = |id: &Value, result: Value| {
                println!("{}", json!({"jsonrpc":"2.0","id":id,"result":result}));
            };
            let echo = |id: &Value, text: &str| {
                let text = format!("ECHO:{text}");
                answer(id, json!({"content":[{"type":"text","text":text}]}));
            };
            match request["method"].as_str().unwrap() {
                "server/discover" => answer(id, json!({})),
                "initialize" => answer(
                    id,
                    json!({"protocolVersion":"2025-11-25","capabilities":{"tools":{}},
                        "serverInfo":{"name":"probe","version":"1.0.0"}}),
                ),
                "tools/list" => answer(id, json!({"tools":[{"name":"echo","inputSchema":{}}]})),
                "tools/call" => match request["params"]["arguments"]["text"].as_str().unwrap() {
                    "hold" => {}
                    "one" => first = Some(id.clone()),
                    "quit" => return,
                    text => {
                        echo(id, text);
                        if let Some(id) = first.take_if(|_| text == "two") {
                            echo(&id, "one");
                        }
                    }
                },
                _ => {}
            }
        }
    }

    /// The requests a [`tasks_peer`] or a [`calls_peer`] received.
    fn requests(scratch: &Scratch) -> Vec<Value> {
        let log = fs::read_to_string(scratch.0.join("requests")).unwrap_or_default();
        log.lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    }

    fn sent<'a>(requests: &'a [Value], method: &str) -> Vec<&'a Value> {
        requests.iter().filter(|r| r["method"] == method).collect()
    }

    fn declares_tasks(request: &Value) -> bool {
        let capabilities =
            &request["params"]["_meta"]["io.modelcontextprotocol/clientCapabilities"];
        capabilities["extensions"][TASKS].is_object()
    }

    fn tasks_client(end: &str, scratch: &Scratch) -> crate::adapters::output::mcp::Client {
        crate::adapters::output::mcp::Client::start(
            Default::default(),
            vec![("probe".into(), server(&format!("tasks:{end}")))],
            vec![],
            &scratch.0,
            "cli",
            &mut Vec::new(),
        )
    }

    fn next(answers: &std::sync::mpsc::Receiver<Answer>) -> Answer {
        answers
            .recv_timeout(Duration::from_secs(10))
            .expect("an answer")
    }

    fn apart(
        client: &mut crate::adapters::output::mcp::Client,
        cancel: &crate::application::tools::Cancel,
        tasks: Tasks,
    ) -> std::sync::mpsc::Receiver<Answer> {
        use crate::application::tools::mcp::Mcp;
        let started = client.start_call("probe", "echo", &echo_call("t1"), cancel, tasks);
        started.expect("the call runs apart")
    }

    /// bg-mcp-task-tty-120x40.json, slow-modern-tasks: the call declares the extension; the
    /// server's Task is told at once with its ID and poll, then asked for with tasks/get, which
    /// declares it too, the first time at once and then after each poll; its end is the result.
    #[test]
    fn a_server_task_is_told_at_once_then_followed_to_its_end() {
        let scratch = Scratch::new("mcp-task-done");
        let mut client = tasks_client("done", &scratch);
        let cancel = Default::default();
        let started = Instant::now();
        let answers = apart(&mut client, &cancel, Tasks::Apart);
        let Answer::Task(task) = next(&answers) else {
            panic!("no task")
        };
        assert_eq!(
            (task.id.as_str(), task.poll),
            ("task-1", Duration::from_millis(250))
        );
        let result = done(next(&answers)).unwrap();
        assert!(
            started.elapsed() >= Duration::from_millis(250),
            "a poll apart"
        );
        assert_eq!(
            result.content,
            [json!({"type":"text","text":"slow done: one"})]
        );
        assert!(!result.is_error);
        let requests = requests(&scratch);
        assert!(declares_tasks(sent(&requests, "tools/call")[0]));
        let polls = sent(&requests, "tasks/get");
        assert_eq!(polls.len(), 2);
        assert!(polls.iter().all(|poll| declares_tasks(poll)));
        assert_eq!(polls[0]["params"]["taskId"], "task-1");
        assert!(sent(&requests, "tasks/cancel").is_empty());
    }

    /// An inline Task is followed as part of the call and only its end is told (task-bg-off);
    /// without Tasks the call declares none (tasks-off).
    #[test]
    fn an_inline_task_tells_only_its_end_and_no_tasks_declares_none() {
        let scratch = Scratch::new("mcp-task-inline");
        let mut client = tasks_client("done", &scratch);
        let answers = apart(&mut client, &Default::default(), Tasks::Inline);
        assert_eq!(done(next(&answers)).unwrap().content.len(), 1);
        assert_eq!(sent(&requests(&scratch), "tasks/get").len(), 2);

        let scratch = Scratch::new("mcp-task-off");
        let mut client = tasks_client("done", &scratch);
        let answers = apart(&mut client, &Default::default(), Tasks::Off);
        assert_eq!(done(next(&answers)).unwrap().content.len(), 1);
        let requests = requests(&scratch);
        assert!(!declares_tasks(sent(&requests, "tools/call")[0]));
        assert!(sent(&requests, "tasks/get").is_empty());
    }

    /// The ends the recording shows: a tool error (task-tool-error), a failed Task
    /// (task-failed), a cancelled one (task-cancelled); the last two also with why in the Task's
    /// status message (chunk-ag3qv0ee.js, read from the source). A Task that asks for input, which
    /// Ryuzi cannot give yet (ticket 61), is cancelled and fails.
    #[test]
    fn a_server_task_ends_as_its_status_says() {
        for end in [
            "tool-error",
            "failed",
            "failed-status",
            "cancelled",
            "cancelled-status",
            "input",
        ] {
            let scratch = Scratch::new(&format!("mcp-task-{end}"));
            let mut client = tasks_client(end, &scratch);
            let answers = apart(&mut client, &Default::default(), Tasks::Inline);
            match (end, next(&answers)) {
                ("tool-error", Answer::Done(Ok(result))) => assert!(result.is_error),
                ("failed", Answer::Done(Err(why))) => assert_eq!(why, "slow broke: one"),
                ("failed-status", Answer::Done(Err(why))) => assert_eq!(why, "out of paper"),
                ("cancelled", Answer::Cancelled(why)) => {
                    assert_eq!(why, "The server cancelled its task of this call");
                }
                ("cancelled-status", Answer::Cancelled(why)) => {
                    assert_eq!(why, "the operator ended it");
                }
                ("input", Answer::Done(Err(why))) => {
                    assert!(why.contains("input"), "{why}");
                    wait_for_peer(|| sent(&requests(&scratch), "tasks/cancel").len() == 1);
                }
                (end, other) => panic!("{end}: {other:?}"),
            }
        }
    }

    /// Stopping a followed Task cancels it on the server with tasks/cancel (task-stop), unless
    /// the Session leaves it there (task-exit-stop).
    #[test]
    fn stopping_a_followed_task_cancels_it_unless_it_is_left() {
        for left in [false, true] {
            let scratch = Scratch::new(&format!("mcp-task-stop-{left}"));
            let mut client = tasks_client("working", &scratch);
            let cancel = crate::application::tools::Cancel::default();
            let answers = apart(&mut client, &cancel, Tasks::Apart);
            let Answer::Task(task) = next(&answers) else {
                panic!("no task")
            };
            wait_for_peer(|| !sent(&requests(&scratch), "tasks/get").is_empty());
            task.left.store(left, std::sync::atomic::Ordering::SeqCst);
            cancel.stop();
            assert!(done(next(&answers)).is_err());
            if !left {
                wait_for_peer(|| !sent(&requests(&scratch), "tasks/cancel").is_empty());
            }
            let requests = requests(&scratch);
            let cancels = sent(&requests, "tasks/cancel");
            assert_eq!(cancels.len(), usize::from(!left), "{left}");
            assert!(cancels.iter().all(|c| c["params"]["taskId"] == "task-1"));
            // A stop that comes while a question is out also gives that question up, unless the
            // Task is left. The call, answered with its Task, is never given up.
            let questions = sent(&requests, "tasks/get");
            for gave_up in sent(&requests, "notifications/cancelled") {
                let id = &gave_up["params"]["requestId"];
                assert!(!left && questions.iter().any(|asked| asked["id"] == *id));
            }
        }
    }

    /// A server that answers neither tasks/get nor tasks/cancel holds no stop up, whether its
    /// Task is told or part of the call: tasks/cancel is sent without waiting for its answer
    /// (chunk-ag3qv0ee.js, read from the source). A Task that is left is told nothing, not even
    /// that the open question is given up.
    #[test]
    fn a_followed_task_ends_at_its_cancel_without_the_servers_answer() {
        for (end, tasks, left) in [
            ("deaf", Tasks::Inline, false),
            ("deaf", Tasks::Apart, false),
            ("deaf", Tasks::Apart, true),
            ("rude", Tasks::Inline, false),
        ] {
            let scratch = Scratch::new(&format!("mcp-task-{end}-{tasks:?}-{left}"));
            let mut client = tasks_client(end, &scratch);
            let cancel = crate::application::tools::Cancel::default();
            let answers = apart(&mut client, &cancel, tasks);
            if tasks == Tasks::Apart {
                let Answer::Task(task) = next(&answers) else {
                    panic!("no task")
                };
                task.left.store(left, std::sync::atomic::Ordering::SeqCst);
            }
            // A `rude` server's second question comes after the poll the cancel falls in.
            wait_for_peer(|| !sent(&requests(&scratch), "tasks/get").is_empty());
            cancel.stop();
            let limit = Duration::from_secs(5);
            let stopped = answers.recv_timeout(limit).expect("the cancel is seen");
            assert_eq!(done(stopped).unwrap_err(), "MCP call cancelled");
            drop(client);
            let requests = requests(&scratch);
            let cancels = sent(&requests, "tasks/cancel");
            assert_eq!(cancels.len(), usize::from(!left), "{end} {tasks:?}");
            assert!(cancels.iter().all(|cancel| declares_tasks(cancel)));
            let given_up = sent(&requests, "notifications/cancelled").len();
            assert_eq!(given_up, usize::from(end == "deaf" && !left), "{end}");
        }
    }

    /// While another call to the same server is unanswered, a Task's stop still ends at once and
    /// tells the server.
    #[test]
    fn a_followed_task_is_cancelled_while_another_call_holds_the_pipe() {
        use crate::application::tools::{mcp::Mcp, Cancel};
        let scratch = Scratch::new("mcp-task-busy");
        let mut client = tasks_client("busy", &scratch);
        let (cancel, other) = (Cancel::default(), Cancel::default());
        let answers = apart(&mut client, &cancel, Tasks::Inline);
        wait_for_peer(|| !sent(&requests(&scratch), "tasks/get").is_empty());
        let held = client.start_call("probe", "echo", &echo_call("t2"), &other, Tasks::Off);
        wait_for_peer(|| sent(&requests(&scratch), "tools/call").len() == 2);
        cancel.cancel();
        let limit = Duration::from_secs(5);
        let stopped = answers.recv_timeout(limit).expect("the cancel is seen");
        assert!(done(stopped).is_err());
        wait_for_peer(|| !sent(&requests(&scratch), "tasks/cancel").is_empty());
        let held = held.unwrap();
        assert!(held.try_recv().is_err(), "the other call goes on");
        other.cancel();
        assert!(done(next(&held)).is_err());
        let requests = requests(&scratch);
        let mut ids: Vec<_> = (requests.iter())
            .filter_map(|request| request.get("id").map(Value::to_string))
            .collect();
        let count = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), count, "no request ID is used twice");
    }

    /// An answer about a Task that no Task has ends it instead of asking for ever, and the server
    /// is asked to cancel it (chunk-ag3qv0ee.js, read from the source).
    #[test]
    fn an_answer_about_a_task_that_cannot_be_read_ends_it() {
        for end in ["paused", "bare", "text"] {
            let scratch = Scratch::new(&format!("mcp-task-{end}"));
            let mut client = tasks_client(end, &scratch);
            let answers = apart(&mut client, &Default::default(), Tasks::Inline);
            let limit = Duration::from_secs(5);
            let ended = answers.recv_timeout(limit).expect("the Task ends");
            let why = done(ended).unwrap_err();
            assert!(why.contains("could not be read"), "{end}: {why}");
            wait_for_peer(|| !sent(&requests(&scratch), "tasks/cancel").is_empty());
            assert_eq!(sent(&requests(&scratch), "tasks/get").len(), 2, "{end}");
        }
    }

    /// A question about a Task followed as part of its call that a server answers with an error
    /// that may pass is asked again, up to five times in a row; any other error ends it at once.
    /// Neither cancels it (chunk-ag3qv0ee.js, and `x2o` of chunk-5fbtktph.js; read from the
    /// source).
    #[test]
    fn a_question_about_a_task_is_asked_again_after_a_passing_error() {
        for (end, ends, asked) in [
            ("code:-32603", true, 2),
            ("code:-32050", true, 2),
            ("code:-32003", false, 1),
            ("code:-32602", false, 1),
            ("lost", false, 5),
        ] {
            let scratch = Scratch::new(&format!("mcp-task-{}", end.replace(':', "")));
            let mut client = tasks_client(end, &scratch);
            let answers = apart(&mut client, &Default::default(), Tasks::Inline);
            match done(next(&answers)) {
                Ok(_) => assert!(ends, "{end}"),
                Err(why) => assert!(!ends && why.contains("not now"), "{end}: {why}"),
            }
            let requests = requests(&scratch);
            assert_eq!(sent(&requests, "tasks/get").len(), asked, "{end}");
            assert!(sent(&requests, "tasks/cancel").is_empty(), "{end}");
        }
    }

    /// A Task followed in the background outlasts more failures: it is asked about until none was
    /// answered for five minutes (here three seconds), also when the server does not know its ID.
    /// An error that is neither ends it at once (chunk-7meashx7.js `qs`, read from the source).
    #[test]
    fn a_background_task_is_asked_about_through_five_minutes_of_failures() {
        for (end, ends, least, most) in [
            ("flaky", true, 8, 8),
            ("code:-32602", true, 2, 2),
            ("code:-32601", false, 1, 1),
            ("lost", false, 7, 20),
        ] {
            let scratch = Scratch::new(&format!("mcp-task-told-{}", end.replace(':', "")));
            let mut client = tasks_client(end, &scratch);
            let answers = apart(&mut client, &Default::default(), Tasks::Apart);
            assert!(matches!(next(&answers), Answer::Task(_)), "{end}");
            match done(next(&answers)) {
                Ok(_) => assert!(ends, "{end}"),
                Err(why) => assert!(!ends && why.contains("not now"), "{end}: {why}"),
            }
            let requests = requests(&scratch);
            let asked = sent(&requests, "tasks/get").len();
            assert!((least..=most).contains(&asked), "{end}: {asked}");
            assert!(sent(&requests, "tasks/cancel").is_empty(), "{end}");
        }
    }

    /// A Task's ID is 1 to 1024 printable characters without a space (chunk-j3jw9afn.js, read
    /// from the source).
    #[test]
    fn a_server_tasks_id_is_up_to_1024_printable_characters() {
        for (name, id, taken) in [
            ("most", "t".repeat(1024), true),
            ("more", "t".repeat(1025), false),
            ("space", "a b".into(), false),
        ] {
            let scratch = Scratch::new(&format!("mcp-task-id-{name}"));
            let mut client = tasks_client(&format!("id:{id}"), &scratch);
            let answers = apart(&mut client, &Default::default(), Tasks::Apart);
            match next(&answers) {
                Answer::Task(task) => assert!(taken && task.id == id, "{name}"),
                Answer::Done(Err(why)) => assert!(!taken, "{name}: {why}"),
                other => panic!("{name}: {other:?}"),
            }
        }
    }

    /// A server that does not see its input close, as one at work on a slow call may not, is
    /// ended when it is disabled while that call runs apart, and the call says so.
    #[test]
    fn a_disabled_server_ends_under_a_call_apart() {
        use crate::adapters::output::mcp::Startup;
        let scratch = Scratch::new("mcp-task-disabled");
        let (mut startup, _shutdown) =
            Startup::begin(vec![("probe".into(), server("tasks:asleep"))], &scratch.0);
        let mut ready = None;
        wait_for_peer(|| {
            ready = startup.poll();
            ready.is_some()
        });
        let (mut client, _) = ready.unwrap();
        let answers = apart(&mut client, &Default::default(), Tasks::Apart);
        wait_for_peer(|| !sent(&requests(&scratch), "tools/call").is_empty());
        client.started_servers()[0].disable();
        let limit = Duration::from_secs(5);
        let ended = answers.recv_timeout(limit).expect("the server ended");
        assert_eq!(done(ended).unwrap_err(), "MCP server closed its output");
    }

    /// A call apart that is stopped, as the shell's x stops a moved call, says the operation was
    /// aborted (stop); one that its Turn's interrupt cancels says what any cancelled call says
    /// (esc).
    #[test]
    fn a_stopped_call_apart_says_the_operation_was_aborted() {
        let aborted = "AbortError: The operation was aborted.";
        for (stop, reason) in [(true, aborted), (false, "AbortError: user-cancel")] {
            let scratch = Scratch::new(&format!("mcp-task-abort-{stop}"));
            let mut client = tasks_client("unanswering", &scratch);
            let cancel = crate::application::tools::Cancel::default();
            let answers = apart(&mut client, &cancel, Tasks::Apart);
            wait_for_peer(|| !sent(&requests(&scratch), "tools/call").is_empty());
            match stop {
                true => cancel.stop(),
                false => cancel.cancel(),
            }
            assert!(done(next(&answers)).is_err());
            wait_for_peer(|| !sent(&requests(&scratch), "notifications/cancelled").is_empty());
            let requests = requests(&scratch);
            let told = sent(&requests, "notifications/cancelled");
            assert_eq!(told[0]["params"]["reason"], reason);
        }
    }

    /// The shell's servers, started in the background, run their calls apart too.
    #[test]
    fn the_shells_server_call_runs_apart() {
        use crate::adapters::output::mcp::Startup;
        let scratch = Scratch::new("mcp-task-shell");
        let (mut startup, _shutdown) =
            Startup::begin(vec![("probe".into(), server("tasks:done"))], &scratch.0);
        let mut ready = None;
        wait_for_peer(|| {
            ready = startup.poll();
            ready.is_some()
        });
        let (mut client, _) = ready.unwrap();
        assert!(
            declares_tasks(&requests(&scratch)[0]),
            "the probe declares it"
        );
        let answers = apart(&mut client, &Default::default(), Tasks::Inline);
        assert_eq!(done(next(&answers)).unwrap().content.len(), 1);
    }

    fn methods(scratch: &Scratch) -> Vec<String> {
        fs::read_to_string(scratch.0.join("requests"))
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// The names of the tools a listing after a change stored, not yet taken up by a call.
    fn relisted(peer: &Peer) -> Option<Vec<String>> {
        slot(peer).names()
    }

    fn slot(peer: &Peer) -> &super::super::Relisted {
        let super::super::Transport::Stdio { protocol, .. } = &peer.transport else {
            unreachable!();
        };
        &protocol.io.shared.relisted
    }

    /// A list stored before the server closed its output is not taken up by the call it did not
    /// answer, and a list stored after that is dropped too.
    #[test]
    fn a_server_that_closed_its_output_gives_no_new_tools() {
        let scratch = Scratch::new("mcp-list-closing");
        let (mut peer, _) =
            Peer::connect(&server("list-changed:closing"), &scratch.0, None).unwrap();
        peer.call_tool("echo", json!({"text":"one"}), "t1").unwrap();
        wait_for_peer(|| relisted(&peer).is_some());
        assert!(peer.call_tool("echo", json!({"text":"two"}), "t2").is_err());
        assert!(peer.relisted.is_none());
        assert!(relisted(&peer).is_none());
        slot(&peer).store(Vec::new());
        assert!(relisted(&peer).is_none());
        assert_eq!(
            methods(&scratch)[4..],
            ["tools/call", "tools/list", "tools/call", "eof"]
        );
    }

    /// fixtures/protocols/mcp-stdio-list-changed-print.json: the notification after the call's
    /// answer gets tools/list at once, and the call that it followed does not take the new list
    /// up; a later call does. A server that declared false gets no tools/list.
    #[test]
    fn a_list_change_after_the_answer_is_taken_up_by_the_next_call() {
        for declared in [true, false] {
            let scratch = Scratch::new("mcp-list-changed");
            let capability = if declared { "declared" } else { "undeclared" };
            let mode = format!("list-changed:{capability}");
            let (mut peer, tools) = Peer::connect(&server(&mode), &scratch.0, None).unwrap();
            assert_eq!(tools.len(), 1);
            let call = || json!({"text":"one"});
            assert_eq!(
                peer.call_tool("echo", call(), "t1").unwrap().content,
                [json!({"type":"text","text":"ECHO:one"})]
            );
            assert!(peer.relisted.is_none());
            let mut expected = [
                "server/discover",
                "initialize",
                "notifications/initialized",
                "tools/list",
                "tools/call",
            ]
            .map(str::to_owned)
            .to_vec();
            if declared {
                expected.push("tools/list".into());
                wait_for_peer(|| relisted(&peer).is_some());
            } else {
                thread::sleep(Duration::from_millis(300));
            }
            assert_eq!(methods(&scratch), expected);
            peer.call_tool("echo", call(), "t2").unwrap();
            let relisted = peer
                .relisted
                .take()
                .map(|tools| tools.into_iter().map(|tool| tool.name).collect::<Vec<_>>());
            assert_eq!(
                relisted,
                declared.then(|| vec!["echo".into(), "late".into()])
            );
        }
    }

    /// 10,000 notifications while a listing after a change runs lead to one more listing, not
    /// one each: the flag holds at most one, and nothing grows with them.
    #[test]
    fn a_flood_of_list_changes_gets_at_most_one_more_listing() {
        let scratch = Scratch::new("mcp-list-flood");
        let (mut peer, _) = Peer::connect(&server("list-changed:flood"), &scratch.0, None).unwrap();
        peer.call_tool("echo", json!({"text":"one"}), "t1").unwrap();
        // The third list names `later`: once it is stored, every notification has been read.
        wait_for_peer(|| relisted(&peer).is_some_and(|names| names.len() == 3));
        peer.call_tool("echo", json!({"text":"two"}), "t2").unwrap();
        assert_eq!(
            methods(&scratch)[4..],
            ["tools/call", "tools/list", "tools/list", "tools/call"]
        );
    }

    /// A server that never answers the listing after its change: the next call is sent beside it
    /// and answered at once. At the end the server's input is closed at once and it ends on its
    /// own, as with no listing outstanding.
    #[test]
    fn an_unanswered_listing_holds_neither_a_call_nor_the_end() {
        let scratch = Scratch::new("mcp-list-silent");
        let (mut peer, _) =
            Peer::connect(&server("list-changed:silent"), &scratch.0, None).unwrap();
        peer.call_tool("echo", json!({"text":"one"}), "t1").unwrap();
        wait_for_peer(|| methods(&scratch).len() == 6);
        let start = Instant::now();
        let answer = peer.call_tool("echo", json!({"text":"two"}), "t2").unwrap();
        let call = start.elapsed();
        assert_eq!(answer.content, [json!({"type":"text","text":"ECHO:one"})]);
        assert!(peer.relisted.is_none());
        let start = Instant::now();
        drop(peer);
        let end = start.elapsed();
        eprintln!("stdio: next call {call:?}, end {end:?}");
        assert!(call < Duration::from_secs(2), "{call:?}");
        assert!(end < Duration::from_secs(2), "{end:?}");
        assert_eq!(
            methods(&scratch)[4..],
            ["tools/call", "tools/list", "tools/call", "eof"]
        );
    }

    /// A client whose one server `probe` is the list-changed peer in `mode`.
    fn probe_client(mode: &str, scratch: &Scratch) -> crate::adapters::output::mcp::Client {
        let probe = server(&format!("list-changed:{mode}"));
        crate::adapters::output::mcp::Client::start(
            Default::default(),
            vec![("probe".into(), probe)],
            vec![],
            &scratch.0,
            "cli",
            &mut Vec::new(),
        )
    }

    /// The result a call that ran apart ended with.
    fn done(answer: Answer) -> Result<crate::application::tools::mcp::CallResult, String> {
        match answer {
            Answer::Done(result) => result,
            other => panic!("{other:?}"),
        }
    }

    fn echo_call(id: &str) -> crate::domain::action::ToolUse {
        crate::domain::action::ToolUse {
            id: id.into(),
            name: "mcp__probe__echo".into(),
            input: [("text".into(), json!("one"))].into_iter().collect(),
        }
    }

    /// Makes the call `id` apart and gives what it answered within five seconds.
    fn answer_apart(
        client: &mut crate::adapters::output::mcp::Client,
        id: &str,
    ) -> Result<crate::application::tools::mcp::CallResult, String> {
        use crate::application::tools::mcp::Mcp;
        let cancel = crate::application::tools::Cancel::default();
        let answer = client.start_call("probe", "echo", &echo_call(id), &cancel, Tasks::Off);
        let limit = Duration::from_secs(5);
        done(answer.unwrap().recv_timeout(limit).expect("an answer"))
    }

    /// A call that runs apart keeps the server's bookkeeping as any other call does: a server
    /// that closed its output is started again by the next call
    /// (fixtures/protocols/mcp-client-faults-print.json, the call after `exit`).
    #[test]
    fn a_call_apart_restarts_a_server_that_closed_its_output() {
        let scratch = Scratch::new("mcp-apart-closing");
        let mut client = probe_client("closing", &scratch);
        assert!(answer_apart(&mut client, "t1").is_ok());
        assert!(answer_apart(&mut client, "t2").is_err());
        let third = answer_apart(&mut client, "t3").map(|reply| reply.content);
        assert_eq!(third, Ok(vec![json!({"type":"text","text":"ECHO:one"})]));
    }

    /// A write can fail before the end of the server's output is read: the server closed its
    /// input first, or both at once. It is started again all the same.
    #[cfg(unix)]
    #[test]
    fn a_server_that_takes_no_more_input_is_started_again() {
        let scratch = Scratch::new("mcp-apart-deaf");
        let mut client = probe_client("deaf", &scratch);
        assert!(answer_apart(&mut client, "t1").is_ok());
        assert!(answer_apart(&mut client, "t2").is_err());
        let third = answer_apart(&mut client, "t3").map(|reply| reply.content);
        assert_eq!(third, Ok(vec![json!({"type":"text","text":"ECHO:one"})]));
    }

    /// The process of a [`list_changed_peer`] that is `stuck`, once it was started again. The next
    /// start tells its own.
    fn started_again(scratch: &Scratch) -> u32 {
        let (told, mut server) = (scratch.0.join("again"), None);
        wait_for_peer_within(Duration::from_secs(20), || {
            let id = fs::read_to_string(&told).ok();
            server = id.and_then(|id| id.parse().ok());
            server.is_some()
        });
        fs::remove_file(told).unwrap();
        server.unwrap()
    }

    /// A call that finds its server closed starts it again apart, so that the other conversations
    /// can use the client meanwhile. Another call that needs the server waits for the same start
    /// up to its own cancel, and starts the server itself when the first call is cancelled: the
    /// first call's cancel takes no answer from it.
    #[test]
    fn a_server_that_is_started_again_holds_up_nobody_else() {
        use crate::application::tools::{mcp::Mcp, Cancel};
        let scratch = Scratch::new("mcp-restart-beside");
        let mut client = probe_client("stuck", &scratch);
        assert!(answer_apart(&mut client, "t1").is_ok());
        assert!(answer_apart(&mut client, "t2").is_err());
        let cancels = [(); 4].map(|()| Cancel::default());
        let mut start = |id, cancel| {
            let began = Instant::now();
            let call = echo_call(id);
            let answer = client.start_call("probe", "echo", &call, cancel, Tasks::Off);
            // The start itself has thirty seconds.
            let held = began.elapsed();
            assert!(held < Duration::from_secs(5), "{held:?}");
            answer.unwrap()
        };
        let first = start("t3", &cancels[0]);
        let server = started_again(&scratch);
        let (second, third) = (start("t4", &cancels[1]), start("t5", &cancels[2]));
        cancels[1].cancel();
        assert_eq!(done(next(&second)).unwrap_err(), "MCP call cancelled");
        assert!(first.try_recv().is_err() && !process::gone(server));
        cancels[0].cancel();
        assert_eq!(done(next(&first)).unwrap_err(), "MCP call cancelled");
        wait_for_peer(|| process::gone(server));
        let server = started_again(&scratch);
        assert!(third.try_recv().is_err());
        let fourth = start("t6", &cancels[3]);
        fs::write(scratch.0.join("go"), "").unwrap();
        cancels[2].cancel();
        assert_eq!(done(next(&third)).unwrap_err(), "MCP call cancelled");
        wait_for_peer(|| process::gone(server));
        let answer = fourth.recv_timeout(Duration::from_secs(20));
        assert!(done(answer.expect("an answer")).is_ok());
    }

    /// Calls that need a closed server at the same time start it again once, and the calls after
    /// them go to that server.
    #[test]
    fn calls_that_need_a_closed_server_start_it_again_once() {
        use crate::application::tools::{mcp::Mcp, Cancel};
        let scratch = Scratch::new("mcp-restart-once");
        let mut client = calls_client(&scratch);
        let cancel = Cancel::default();
        let mut start = |id, text| {
            let call = text_call(id, text);
            let answer = client.start_call("probe", "echo", &call, &cancel, Tasks::Off);
            answer.unwrap()
        };
        assert!(answered_text(&start("t1", "quit")).is_err());
        let (second, third) = (start("t2", "a"), start("t3", "b"));
        assert_eq!(answered_text(&second), Ok(json!("ECHO:a")));
        assert_eq!(answered_text(&third), Ok(json!("ECHO:b")));
        assert_eq!(answered_text(&start("t4", "c")), Ok(json!("ECHO:c")));
        assert_eq!(sent(&requests(&scratch), "initialize").len(), 2);
    }

    /// Calls that wait for a closed server which cannot start again share the one attempt and its
    /// failure. That stands for the calls after them too, also for one its caller waits for: the
    /// comparator keeps a stdio server's failed connection as it keeps a good one
    /// (chunk-bh762e2f.js `Mn` and `Fo`; read from the source, not recorded).
    #[test]
    fn calls_that_need_a_server_which_cannot_start_share_one_attempt() {
        use crate::application::tools::{mcp::Mcp, Cancel};
        let scratch = Scratch::new("mcp-restart-broken");
        let mut client = probe_client("broken", &scratch);
        assert!(answer_apart(&mut client, "t1").is_ok());
        assert!(answer_apart(&mut client, "t2").is_err());
        let starts = || {
            let told = fs::read_to_string(scratch.0.join("again")).unwrap_or_default();
            told.lines().count()
        };
        let cancel = Cancel::default();
        let calls = ["t3", "t4", "t5"].map(|id| {
            let call = client.start_call("probe", "echo", &echo_call(id), &cancel, Tasks::Off);
            call.unwrap()
        });
        wait_for_peer_within(Duration::from_secs(20), || starts() == 1);
        fs::write(scratch.0.join("go"), "").unwrap();
        let limit = Duration::from_secs(20);
        let whys = calls.map(|call| done(call.recv_timeout(limit).expect("an answer")));
        let whys = whys.map(|failed| failed.unwrap_err());
        let one = starts();
        assert!(whys.iter().all(|why| *why == whys[0]), "{whys:?}");
        assert_eq!(answer_apart(&mut client, "t6").unwrap_err(), whys[0]);
        let waited_for = client.call_with_cancel("probe", "echo", &echo_call("t7"), &cancel);
        assert_eq!(waited_for.unwrap_err(), whys[0]);
        assert_eq!((one, starts()), (1, 1));
    }

    /// The Turn's end ends the wait for a server that is started again and does not answer, for
    /// a call its caller waits for as for one that runs apart, and leaves nothing of that server
    /// behind. The next call starts it once more.
    #[test]
    fn a_stopped_turn_ends_the_wait_for_a_server_started_again() {
        use crate::application::tools::{mcp::Mcp, Cancel};
        for runs_apart in [false, true] {
            let scratch = Scratch::new("mcp-restart-stop");
            let again = scratch.0.join("again");
            let mut client = probe_client("stuck", &scratch);
            assert!(answer_apart(&mut client, "t1").is_ok());
            assert!(answer_apart(&mut client, "t2").is_err());
            for id in ["t3", "t4"] {
                let turn = Cancel::default();
                let stop = {
                    let (turn, again) = (turn.clone(), again.clone());
                    thread::spawn(move || {
                        let mut server: Option<u32> = None;
                        wait_for_peer_within(Duration::from_secs(20), || {
                            let id = fs::read_to_string(&again).ok();
                            server = id.and_then(|id| id.parse().ok());
                            server.is_some()
                        });
                        turn.stop();
                        (server.unwrap(), Instant::now())
                    })
                };
                let reply = if runs_apart {
                    let answer =
                        client.start_call("probe", "echo", &echo_call(id), &turn, Tasks::Off);
                    let limit = Duration::from_secs(25);
                    done(answer.unwrap().recv_timeout(limit).expect("an answer"))
                } else {
                    client.call_with_cancel("probe", "echo", &echo_call(id), &turn)
                };
                let (server, stopped) = stop.join().unwrap();
                // The start itself has thirty seconds.
                let waited = stopped.elapsed();
                assert!(waited < Duration::from_secs(5), "{waited:?}");
                assert_eq!(reply.unwrap_err(), "MCP call cancelled");
                wait_for_peer(|| process::gone(server));
                fs::remove_file(&again).unwrap();
            }
        }
    }

    /// The tools a server listed again are taken up by the next call that runs apart, and told
    /// after its answer
    /// (fixtures/protocols/mcp-http-sse-response-and-list-changed-print.json cases[1]).
    #[test]
    fn a_call_apart_takes_up_a_list_change() {
        use crate::application::tools::mcp::Mcp;
        let scratch = Scratch::new("mcp-apart-list");
        let mut client = probe_client("declared", &scratch);
        answer_apart(&mut client, "t1").unwrap();
        assert!(client.take_added().is_empty());
        wait_for_peer(|| relisted(&client.peers["probe"]).is_some());
        answer_apart(&mut client, "t2").unwrap();
        assert_eq!(client.take_added(), ["mcp__probe__late"]);
        assert_eq!(client.servers()[0].tools.len(), 2);
    }

    /// A call that is cancelled before it is sent is given up, and the server never gets it.
    #[test]
    fn a_call_apart_that_is_cancelled_at_its_start_is_never_sent() {
        use crate::application::tools::{mcp::Mcp, Cancel};
        let scratch = Scratch::new("mcp-apart-pipe");
        let mut client = probe_client("unanswering", &scratch);
        let (first, second) = (Cancel::default(), Cancel::default());
        let mut start =
            |id, cancel| client.start_call("probe", "echo", &echo_call(id), cancel, Tasks::Off);
        let held = start("t1", &first).unwrap();
        wait_for_peer(|| methods(&scratch).contains(&"tools/call".into()));
        second.cancel();
        let waiting = start("t2", &second).unwrap();
        let limit = Duration::from_secs(5);
        let given_up = done(waiting.recv_timeout(limit).expect("the cancel is seen"));
        assert_eq!(given_up.unwrap_err(), "MCP call cancelled");
        assert!(held.try_recv().is_err(), "the first call goes on");
        first.cancel();
        assert!(done(held.recv_timeout(limit).unwrap()).is_err());
        wait_for_peer(|| methods(&scratch).contains(&"notifications/cancelled".into()));
        assert_eq!(
            methods(&scratch)[4..],
            ["tools/call", "notifications/cancelled"]
        );
    }

    /// Beside a call that runs apart, a call its caller waits for (a sub-agent's in print mode)
    /// is given up at its cancel too, and the server is told of that call alone.
    #[test]
    fn a_call_beside_a_call_apart_is_given_up_at_its_cancel() {
        use crate::application::tools::{mcp::Mcp, Cancel};
        let scratch = Scratch::new("mcp-apart-other");
        let mut client = probe_client("unanswering", &scratch);
        let (first, second) = (Cancel::default(), Cancel::default());
        let held = client.start_call("probe", "echo", &echo_call("t1"), &first, Tasks::Off);
        wait_for_peer(|| methods(&scratch).contains(&"tools/call".into()));
        let (send, answer) = std::sync::mpsc::channel();
        let cancel = second.clone();
        let waiting = thread::spawn(move || {
            let reply = client.call_with_cancel("probe", "echo", &echo_call("t2"), &cancel);
            let _ = send.send(reply.map(|reply| reply.content));
            client
        });
        let count = |method: &str| methods(&scratch).iter().filter(|m| *m == method).count();
        wait_for_peer(|| count("tools/call") == 2);
        assert!(answer.try_recv().is_err(), "it waits for its answer");
        second.cancel();
        let given_up = answer.recv_timeout(Duration::from_secs(5));
        let given_up = given_up.expect("the cancel is seen");
        assert_eq!(given_up.unwrap_err(), "MCP call cancelled");
        assert!(held.unwrap().try_recv().is_err(), "the first call goes on");
        wait_for_peer(|| count("notifications/cancelled") > 0);
        assert_eq!(count("notifications/cancelled"), 1);
        first.cancel();
        drop(waiting.join().unwrap());
    }

    /// A client whose one server `probe` is the [`calls_peer`].
    fn calls_client(scratch: &Scratch) -> crate::adapters::output::mcp::Client {
        crate::adapters::output::mcp::Client::start(
            Default::default(),
            vec![("probe".into(), server("calls"))],
            vec![],
            &scratch.0,
            "sdk-cli",
            &mut Vec::new(),
        )
    }

    fn text_call(id: &str, text: &str) -> crate::domain::action::ToolUse {
        let mut call = echo_call(id);
        call.input.insert("text".into(), json!(text));
        call
    }

    /// Starts the call `id` with `text` apart, once the server has it: where its answer comes,
    /// and the number of its request.
    fn start_text(
        client: &mut crate::adapters::output::mcp::Client,
        scratch: &Scratch,
        (id, text): (&str, &str),
        cancel: &crate::application::tools::Cancel,
    ) -> (std::sync::mpsc::Receiver<Answer>, Value) {
        use crate::application::tools::mcp::Mcp;
        let answer = client.start_call("probe", "echo", &text_call(id, text), cancel, Tasks::Off);
        let mut number = Value::Null;
        wait_for_peer(|| {
            let requests = requests(scratch);
            let calls = sent(&requests, "tools/call");
            let call = (calls.iter()).find(|c| c["params"]["_meta"]["ryuzi/toolUseId"] == id);
            number = call.map_or(Value::Null, |call| call["id"].clone());
            !number.is_null()
        });
        (answer.unwrap(), number)
    }

    /// The text a call that ran apart was answered with, within five seconds.
    fn answered_text(answer: &std::sync::mpsc::Receiver<Answer>) -> Result<Value, String> {
        let answer = answer.recv_timeout(Duration::from_secs(5));
        done(answer.expect("an answer")).map(|reply| reply.content[0]["text"].clone())
    }

    /// mcp-move-servers-print.json, stdio-reverse: a call is sent while an earlier one waits, and
    /// each is answered with its own answer, also when the server answers the later one first.
    #[test]
    fn calls_that_wait_together_are_each_answered_in_the_servers_order() {
        let scratch = Scratch::new("mcp-calls-reverse");
        let mut client = calls_client(&scratch);
        let cancel = Default::default();
        let (first, _) = start_text(&mut client, &scratch, ("t1", "one"), &cancel);
        let (held, _) = start_text(&mut client, &scratch, ("t2", "hold"), &cancel);
        assert!(first.try_recv().is_err(), "the first call waits");
        let (second, _) = start_text(&mut client, &scratch, ("t3", "two"), &cancel);
        assert_eq!(answered_text(&second), Ok(json!("ECHO:two")));
        assert_eq!(answered_text(&first), Ok(json!("ECHO:one")));
        assert!(
            held.try_recv().is_err(),
            "no other call's answer reaches it"
        );
    }

    /// mcp-move-servers-print.json, stdio-beside and stdio-child: a call that its caller waits
    /// for, as a sub-agent's in print mode, is answered while a moved one never is.
    #[test]
    fn a_waited_for_call_is_answered_beside_a_moved_one() {
        use crate::application::tools::mcp::Mcp;
        let scratch = Scratch::new("mcp-calls-beside");
        let mut client = calls_client(&scratch);
        let moved = crate::application::tools::Cancel::default();
        let (held, _) = start_text(&mut client, &scratch, ("t1", "hold"), &moved);
        let (send, answer) = std::sync::mpsc::channel();
        let waiting = thread::spawn(move || {
            let call = text_call("t2", "quick");
            let reply = client.call_with_cancel("probe", "echo", &call, &Default::default());
            let _ = send.send(reply.map(|reply| reply.content[0]["text"].clone()));
            client
        });
        let reply = answer.recv_timeout(Duration::from_secs(5));
        moved.cancel();
        assert_eq!(reply, Ok(Ok(json!("ECHO:quick"))));
        assert!(done(next(&held)).is_err());
        drop(waiting.join().unwrap());
    }

    /// mcp-move-servers-120x40.json, stdio-stop-one: the stop of one call cancels it alone, by
    /// its own number, and a call beside it is answered later.
    #[test]
    fn the_stop_of_one_call_cancels_that_call_alone() {
        use crate::application::tools::Cancel;
        let scratch = Scratch::new("mcp-calls-stop");
        let mut client = calls_client(&scratch);
        let (stop, other) = (Cancel::default(), Cancel::default());
        let (first, _) = start_text(&mut client, &scratch, ("t1", "one"), &other);
        let (stopped, number) = start_text(&mut client, &scratch, ("t2", "hold"), &stop);
        stop.stop();
        let cancelled = Err("MCP call cancelled".to_owned());
        assert_eq!(answered_text(&stopped), cancelled);
        assert!(first.try_recv().is_err(), "the other call goes on");
        let (second, _) = start_text(&mut client, &scratch, ("t3", "two"), &other);
        assert_eq!(answered_text(&second), Ok(json!("ECHO:two")));
        assert_eq!(answered_text(&first), Ok(json!("ECHO:one")));
        let requests = requests(&scratch);
        let told = sent(&requests, "notifications/cancelled");
        assert_eq!(told.len(), 1);
        assert_eq!(told[0]["params"]["requestId"], number);
    }

    /// mcp-move-servers-print.json, stdio-quit: a server that ends fails every call that waits
    /// for it. Its next call starts it again, once: what the failed calls leave does not end the
    /// new server.
    #[test]
    fn a_server_that_ends_fails_every_waiting_call() {
        let scratch = Scratch::new("mcp-calls-quit");
        let mut client = calls_client(&scratch);
        let cancel = Default::default();
        let (first, _) = start_text(&mut client, &scratch, ("t1", "hold"), &cancel);
        let (second, _) = start_text(&mut client, &scratch, ("t2", "one"), &cancel);
        let (third, _) = start_text(&mut client, &scratch, ("t3", "quit"), &cancel);
        for answer in [first, second, third] {
            let closed = Err("MCP server closed its output".to_owned());
            assert_eq!(answered_text(&answer), closed);
        }
        for id in ["t4", "t5"] {
            let (answer, _) = start_text(&mut client, &scratch, (id, "quick"), &cancel);
            assert_eq!(answered_text(&answer), Ok(json!("ECHO:quick")));
        }
        assert_eq!(sent(&requests(&scratch), "initialize").len(), 2);
    }

    #[test]
    fn discovery_can_go_unanswered() {
        check_discovery("silent");
        check_discovery("late");
    }

    #[test]
    fn discovery_selects_the_wire_protocol() {
        for mode in ["modern", "version-error", "legacy"] {
            check_discovery(mode);
        }
    }

    /// A call that is made again after its server asked has the call's whole time once more, and
    /// at its timeout the server is told that this last request is cancelled, not the one it
    /// answered (chunk-841v65wt.js `qu`; read from the source, not recorded). The tools listed
    /// again before the answer that asked are taken up all the same.
    #[test]
    fn a_timeout_after_a_question_cancels_the_last_request() {
        use crate::adapters::output::mcp::Client;
        use crate::application::tools::mcp::Mcp;
        let scratch = Scratch::new("mcp-asking-timeout");
        let limit = Duration::from_secs(3);
        let mut client = Client::start(
            Default::default(),
            vec![("probe".into(), server("asking"))],
            vec![],
            &scratch.0,
            "sdk-cli",
            &mut Vec::new(),
        );
        let probe = client.peers.get_mut("probe").unwrap();
        probe.launch.as_mut().unwrap().timeout = Some(limit);
        let start = Instant::now();
        let answer = client.call("probe", "echo", &echo_call("t1")).unwrap();
        let waited = start.elapsed();
        assert!(answer.is_error);
        let text = answer.content[0]["text"].as_str().unwrap();
        assert!(text.ends_with("timed out after 3s"), "{text}");
        assert!(waited >= limit + Duration::from_secs(1), "{waited:?}");
        let sent = || -> Vec<Value> {
            let log = fs::read_to_string(scratch.0.join("requests")).unwrap();
            let lines = log.split_inclusive('\n');
            lines
                .filter(|line| line.ends_with('\n'))
                .map(|line| serde_json::from_str(line).unwrap())
                .collect()
        };
        let of = |method: &str| -> Vec<Value> {
            let sent = sent().into_iter();
            sent.filter(|message| message["method"] == method).collect()
        };
        wait_for_peer(|| !of("notifications/cancelled").is_empty());
        let (calls, cancelled) = (of("tools/call"), of("notifications/cancelled"));
        assert_eq!((calls.len(), cancelled.len()), (2, 1));
        assert_ne!(calls[0]["id"], calls[1]["id"]);
        assert_eq!(cancelled[0]["params"]["requestId"], calls[1]["id"]);
        assert_eq!(client.take_added(), ["mcp__probe__late"]);
    }

    fn check_discovery(mode: &str) {
        use crate::adapters::output::mcp::{tests::legacy_requests, Client};
        use crate::application::tools::mcp::Mcp;
        let scratch = Scratch::new(&format!("mcp-discovery-{mode}"));
        let mut notices = Vec::new();
        let mut client = Client::start(
            Default::default(),
            vec![("configured".into(), server(mode))],
            vec![],
            &scratch.0,
            "cli",
            &mut notices,
        );
        assert!(notices.is_empty(), "{mode}: {notices:?}");
        assert_eq!(client.started_servers()[0].tools, ["echo"]);
        let entry = &client.servers()[0];
        let info = &client.peers["configured"].info;
        if mode == "modern" {
            assert_eq!(entry.display_name.as_deref(), Some("Echo"));
            assert_eq!(entry.instructions.as_deref(), Some("Use echo for text."));
            assert_eq!(info.version, "3");
            assert_eq!(info.capabilities, json!({"tools":{}}));
        } else if mode == "version-error" {
            assert_eq!(entry.display_name.as_deref(), Some("configured"));
            assert_eq!(info.protocol_version, "2026-07-28");
        }
        let call = crate::domain::action::ToolUse {
            id: "toolu_c11_000001".into(),
            name: "mcp__configured__echo".into(),
            input: [("text".into(), json!("hello 1"))].into_iter().collect(),
        };
        let result = client.call("configured", "echo", &call).unwrap();
        assert_eq!(result.content[0]["text"], "hello 1");
        let actual = fs::read_to_string(scratch.0.join("requests")).unwrap();
        let expected = legacy_requests();
        if matches!(mode, "legacy" | "silent" | "late") {
            assert_eq!(actual, expected);
            return;
        }
        let probe: Value = serde_json::from_str(expected.lines().next().unwrap()).unwrap();
        let meta = &probe["params"]["_meta"];
        let mut call_meta = json!({"ryuzi/toolUseId":call.id,"progressToken":2});
        call_meta
            .as_object_mut()
            .unwrap()
            .extend(meta.as_object().unwrap().clone());
        let frames = [
            probe.clone(),
            json!({"method":"tools/list","params":{"_meta":meta},"jsonrpc":"2.0","id":0}),
            json!({"method":"tools/list","params":{"cursor":"more","_meta":meta},"jsonrpc":"2.0","id":1}),
            json!({"method":"tools/call","params":{"name":"echo","arguments":call.input,"_meta":call_meta},"jsonrpc":"2.0","id":2}),
        ];
        assert_eq!(
            actual,
            frames.iter().map(|v| format!("{v}\n")).collect::<String>()
        );
    }

    fn pid(scratch: &Scratch, file: &str) -> u32 {
        fs::read_to_string(scratch.0.join(file))
            .unwrap()
            .parse()
            .unwrap()
    }

    fn wait_for_peer(condition: impl FnMut() -> bool) {
        wait_for_peer_within(Duration::from_secs(3), condition);
    }

    fn wait_for_peer_within(limit: Duration, mut condition: impl FnMut() -> bool) {
        let limit = Instant::now() + limit;
        while !condition() {
            assert!(
                Instant::now() < limit,
                "peer did not reach the expected state"
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn stalled_peer(scratch: &Scratch) -> u32 {
        let mut pid = None;
        wait_for_peer(|| {
            pid = fs::read_to_string(scratch.0.join("stalled"))
                .ok()
                .and_then(|text| text.parse().ok());
            pid.is_some()
        });
        let pid = pid.unwrap();
        assert!(!process::gone(pid));
        pid
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn mcp_poll_without_timer() {
        use crate::adapters::output::mcp::Startup;
        let scratch = Scratch::new("mcp-no-timer");
        let deadline = Instant::now() + Duration::from_secs(10);
        // A stack larger than the user address space forces the timer spawn to fail.
        let (mut startup, _shutdown) = Startup::begin_until(
            vec![("slow".into(), server("stall"))],
            &scratch.0,
            deadline,
            thread::Builder::new().stack_size(1 << 60),
        );
        let pid = stalled_peer(&scratch);
        assert!(startup.poll().is_none());
        // The marker file and stderr travel independently. Trigger the deadline
        // only after the drain has actually received the diagnostic.
        wait_for_peer(|| {
            let process = startup.pending[0]
                .slot
                .lock()
                .unwrap()
                .process
                .upgrade()
                .unwrap();
            let ready = process
                .stderr
                .lock()
                .unwrap()
                .bytes
                .ends_with(b"waiting for newline\n");
            ready
        });
        // Exercise poll before the worker's own receive deadline fires.
        startup.deadline = Instant::now();
        assert!(!process::gone(pid));
        let (client, notices) = startup.poll().unwrap();
        assert!(client.peers.is_empty());
        assert_eq!(notices.len(), 1);
        assert!(
            notices[0].contains("tools/list page 1: connection timed out after 30000ms"),
            "{notices:?}"
        );
        assert!(notices[0].contains("waiting for newline"));
        wait_for_peer(|| process::gone(pid));
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn colliding_worker_expires_without_timer() {
        use crate::adapters::output::mcp::Startup;
        let scratch = Scratch::new("mcp-colliding-stall");
        let (mut startup, _shutdown) = Startup::begin_until(
            vec![
                ("same".into(), server("ready")),
                ("same".into(), server("stall")),
            ],
            &scratch.0,
            Instant::now() + Duration::from_secs(10),
            thread::Builder::new().stack_size(1 << 60),
        );
        let pid = stalled_peer(&scratch);
        wait_for_peer(|| startup.pending[0].worker.as_ref().unwrap().is_finished());
        startup.deadline = Instant::now();
        let (client, notices) = startup.poll().unwrap();
        assert!(client.peers.contains_key("same"));
        assert!(notices[0].contains("already has that name"));
        wait_for_peer(|| process::gone(pid));
    }

    #[test]
    fn mcp_stop_waits_for_start() {
        use crate::adapters::output::mcp::{start_in_slot, stop, Slot};
        use std::sync::mpsc;
        let scratch = Scratch::new("mcp-stop");
        let workspace = scratch.0.clone();
        let slot = Slot::default();
        let worker = slot.clone();
        let (entered, starting) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        let start = thread::spawn(move || {
            start_in_slot(&worker, Instant::now() + Duration::from_secs(5), || {
                let (process, reader, writer) = super::start(&server("normal"), &workspace, None)?;
                entered.send(process.child().id()).unwrap();
                resume.recv_timeout(Duration::from_secs(5)).unwrap();
                Ok((process, (reader, writer)))
            })
        });
        let pid = starting.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(!process::gone(pid));
        let (done, stopped) = mpsc::channel();
        let closer = thread::spawn(move || {
            stop(&slot);
            done.send(()).unwrap();
        });
        let early = stopped.recv_timeout(Duration::from_millis(150));
        release.send(()).unwrap();
        // Keep both pipes and the Process alive so neither EOF nor Drop can end the peer.
        let (process, _pipes) = start.join().unwrap().unwrap();
        closer.join().unwrap();
        assert_eq!(early, Err(mpsc::RecvTimeoutError::Timeout));
        let process = std::sync::Arc::try_unwrap(process).ok().unwrap();
        wait_for_peer(|| process.child().try_wait().unwrap().is_some());
        assert!(process::gone(pid));
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn failed_reaper_spawn_still_reaps() {
        let scratch = Scratch::new("mcp-reaper");
        let (process, _reader, _writer) = start(&server("normal"), &scratch.0, None).unwrap();
        let pid = process.child().id();
        process.end_tree();
        Arc::new(process).reap(thread::Builder::new().stack_size(1 << 60));
        assert!(process::gone(pid));
    }

    #[test]
    #[cfg(unix)]
    fn the_end_of_a_server_ends_what_it_starts_at_that_moment() {
        use crate::adapters::output::tools::job::tests::{assert_ended, starting, STARTING};
        let scratch = Scratch::new("mcp-starting");
        let config = StdioConfig {
            command: "/bin/sh".into(),
            args: vec!["-c".into(), STARTING.into()],
            env: Default::default(),
        };
        let (process, _reader, _writer) = start(&config, &scratch.0, None).unwrap();
        let group = starting(&scratch.0);
        process.end_tree();
        wait_for_peer(|| process.child().try_wait().unwrap().is_some());
        assert_ended(group);
    }

    #[test]
    fn mcp_shutdown_ends_stalled_peer() {
        use crate::adapters::output::mcp::Startup;
        let scratch = Scratch::new("mcp-shutdown");
        let (_startup, shutdown) =
            Startup::begin(vec![("slow".into(), server("stall"))], &scratch.0);
        let pid = stalled_peer(&scratch);
        drop(shutdown);
        wait_for_peer(|| process::gone(pid));
    }

    #[test]
    fn mcp_deadline_without_poll() {
        // A loaded computer can start the servers after a short deadline, which then has no stalled
        // server to end: the test starts them once more with a longer one.
        assert!(
            [4, 30].into_iter().any(deadline_ends_a_stalled_peer),
            "the servers did not write their pids"
        );
    }

    /// Whether both servers wrote their pids in time for a deadline `seconds` from now. If they
    /// did, checks that it ends the stalled one without a poll.
    fn deadline_ends_a_stalled_peer(seconds: u64) -> bool {
        use crate::adapters::output::mcp::Startup;
        let scratch = Scratch::new("mcp-deadline");
        let deadline = Instant::now() + Duration::from_secs(seconds);
        let (mut startup, _shutdown) = Startup::begin_until(
            vec![
                ("slow".into(), server("late-stall")),
                ("fast".into(), server("ready")),
            ],
            &scratch.0,
            deadline,
            thread::Builder::new(),
        );
        let written = |file: &str| -> Option<u32> {
            let text = fs::read_to_string(scratch.0.join(file)).ok()?;
            text.parse().ok()
        };
        let (stalled, ready) = loop {
            if let (Some(stalled), Some(ready)) = (written("stalled"), written("ready")) {
                break (stalled, ready);
            }
            // The last second is for the answer of the server that is ready.
            if Instant::now() + Duration::from_secs(1) >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(10));
        };
        assert!(!process::gone(stalled));
        thread::sleep(deadline.saturating_duration_since(Instant::now()));
        // The stalled server ends by itself 60 s after it wrote its pid, later than this wait.
        wait_for_peer_within(Duration::from_secs(20), || process::gone(stalled));
        assert!(!process::gone(ready));
        let (client, notices) = startup.poll().unwrap();
        assert_eq!(notices.len(), 1);
        assert!(
            notices[0].contains("tools/list page 1: connection timed out after 30000ms"),
            "{notices:?}"
        );
        assert!(notices[0].contains("waiting for newline"));
        assert!(client.peers.contains_key("fast"));
        true
    }

    #[test]
    fn mcp_plain_prefix_wins_in_either_order() {
        use crate::adapters::output::mcp::Client;
        for names in [["plugin:x:y", "plugin_x_y"], ["plugin_x_y", "plugin:x:y"]] {
            let winner = Scratch::new("mcp-prefix");
            let loser = Scratch::new("mcp-prefix-loser");
            let mut notices = Vec::new();
            let entries = names.into_iter().map(|name| {
                let workspace = if name == "plugin_x_y" {
                    &winner.0
                } else {
                    &loser.0
                };
                (
                    name.to_string(),
                    "dynamic",
                    Some(move |_: &mut super::super::Refused| {
                        Peer::connect(&server("offer:echo"), workspace, None)
                    }),
                )
            });
            let client = Client::assemble(entries, "cli", &mut notices);
            assert!(client.peers.contains_key("plugin_x_y"));
            assert!(!client.peers.contains_key("plugin:x:y"));
            assert!(winner.0.join("started").exists());
            assert!(!loser.0.join("started").exists());
        }
    }

    #[test]
    fn mcp_first_server_owns_a_colliding_full_name() {
        use crate::adapters::output::mcp::Client;
        use crate::application::tools::mcp::Mcp;

        let scratch = Scratch::new("mcp-collision");
        let mut notices = Vec::new();
        let mut client = Client::start(
            Default::default(),
            vec![
                ("a".into(), server("offer:b__c")),
                ("a__b".into(), server("offer:c")),
            ],
            vec![],
            &scratch.0,
            "cli",
            &mut notices,
        );
        let servers = client.servers();
        assert_eq!(servers[0].tools[0].name, "b__c");
        assert!(servers[1].display_name.is_some());
        assert!(servers[1].tools.is_empty());
        let call = crate::domain::action::ToolUse {
            id: "test".into(),
            name: "mcp__a__b__c".into(),
            input: Default::default(),
        };
        assert!(client.call("a", "b__c", &call).is_ok());
        assert!(client.call("a__b", "c", &call).is_err());
        assert_eq!(
            notices,
            [
                r#"MCP tool "c" of server "a__b" is not offered: "mcp__a__b__c" is already a tool of "a"."#
            ]
        );
    }

    #[test]
    fn close_delivers_eof_to_a_hidden_peer_in_the_workspace() {
        let scratch = Scratch::new("mcp-close");
        let (mut peer, tools) = Peer::connect(&server("normal"), &scratch.0, None).unwrap();
        assert_eq!(peer.info.name, "test");
        assert!(tools.is_empty());
        let result = peer.call_tool("env", json!({}), "t").unwrap();
        assert_eq!(
            json!(result.content),
            json!(["configured", env::var_os("RYUZI_TEST_ROOT"), true])
        );
        peer.close();
        assert!(scratch.0.join("eof").exists());
        assert!(process::gone(pid(&scratch, "started")));
    }

    #[test]
    fn delayed_peer_receives_eof_only_after_close() {
        let scratch = Scratch::new("mcp-delay");
        let (peer, _) = Peer::connect(&server("delay"), &scratch.0, None).unwrap();
        assert!(!scratch.0.join("eof").exists());
        peer.close();
        assert!(scratch.0.join("eof").exists());
    }

    #[test]
    fn late_discovery_restarts_only_once() {
        for mode in ["slow-modern", "restart-legacy"] {
            let scratch = Scratch::new("mcp-late");
            let result = Peer::connect(&server(mode), &scratch.0, None);
            assert_eq!(
                fs::read_to_string(scratch.0.join("attempts")).unwrap(),
                "start\nstart\n"
            );
            if mode == "restart-legacy" {
                let failure = reason(&result.err().unwrap());
                assert!(failure.contains("Expected modern MCP discovery after restart"));
            } else {
                let (peer, tools) = result.unwrap();
                assert_eq!(peer.info.protocol_version, "2026-07-28");
                assert_eq!(tools[0].name, "echo");
            }
        }
    }

    #[test]
    fn exit_after_unanswered_probe_fails_without_restart() {
        let scratch = Scratch::new("mcp-exit");
        let start = Instant::now();
        let result = Peer::connect(&server("exit-on-init"), &scratch.0, None);
        assert!(start.elapsed() < super::super::PROBE_LIMIT + Duration::from_secs(2));
        assert_eq!(
            fs::read_to_string(scratch.0.join("attempts")).unwrap(),
            "start\n"
        );
        let failure = reason(&result.err().unwrap());
        for part in ["initialize", "exit code 18", "legacy peer stopped"] {
            assert!(failure.contains(part), "{failure}");
        }
    }

    #[test]
    fn unread_ping_answers_close_the_peer() {
        let scratch = Scratch::new("mcp-pings");
        let (mut peer, _) = Peer::connect(&server("pings"), &scratch.0, None).unwrap();
        let err = peer.call_tool("env", json!({}), "t").unwrap_err();
        assert!(reason(&err).contains("queue full"), "{err:?}");
        wait_for_peer(|| process::gone(pid(&scratch, "started")));
        let super::super::Transport::Stdio { protocol, .. } = &peer.transport else {
            unreachable!();
        };
        wait_for_peer(|| {
            protocol.io.writer.worker.is_finished() && protocol.io.reader.is_finished()
        });
        let err = peer.call_tool("env", json!({}), "t").unwrap_err();
        assert!(reason(&err).contains("closed"));
    }

    #[test]
    fn notification_flood_during_large_call() {
        let scratch = Scratch::new("mcp-flood");
        let (mut peer, _) = Peer::connect(&server("flood"), &scratch.0, None).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = thread::spawn(move || {
            let result = peer.call_tool("env", json!({"data":"a".repeat(500_000)}), "t");
            let _ = tx.send(result);
        });
        rx.recv_timeout(Duration::from_secs(6)).unwrap().unwrap();
        worker.join().unwrap();
    }

    #[test]
    fn tool_failure_text_masks_configured_values_and_urls() {
        let scratch = Scratch::new("mcp-tool-error");
        let (mut peer, _) = Peer::connect(&server("tool-error"), &scratch.0, None).unwrap();
        let result = peer.call_tool("env", json!({}), "t").unwrap();
        assert!(result.is_error);
        assert_eq!(
            result.content[0]["text"],
            "<token> https://<token>@host/path?<token>"
        );
    }

    #[test]
    fn oversized_line_fails_peer() {
        let scratch = Scratch::new("mcp-limit");
        let error = Peer::connect(&server("oversize"), &scratch.0, None)
            .err()
            .unwrap();
        assert!(reason(&error).contains("16 MiB"), "{error:?}");
    }

    #[test]
    fn shell_reports_masked_failure() {
        use crate::adapters::output::mcp::Startup;
        let scratch = Scratch::new("mcp-shell-error");
        let (mut startup, _shutdown) =
            Startup::begin(vec![("peer".into(), server("secrets"))], &scratch.0);
        let mut notices = Vec::new();
        wait_for_peer(|| {
            if let Some((_, messages)) = startup.poll() {
                notices = messages;
                return true;
            }
            false
        });
        let reason = &notices[0];
        assert!(
            reason.contains("tools/list page 1")
                && reason.contains("exit code 24")
                && reason.contains("host/path"),
            "{reason}"
        );
        for private in ["configured", "bob", "p4ss", "xyz"] {
            assert!(!reason.contains(private));
        }
    }

    #[test]
    fn long_query_does_not_escape_the_tail_buffer() {
        let scratch = Scratch::new("mcp-long-query");
        let error = Peer::connect(&server("long-url"), &scratch.0, None)
            .err()
            .unwrap();
        assert!(!reason(&error).contains("hidden-end"));
        assert!(reason(&error).contains("last"));
    }

    #[test]
    fn stderr_masks_domain_secrets_across_the_hidden_boundary() {
        for (prefix, value) in [
            ("sk-ant-api03-", "SECRET12345678901234567890"),
            (" Authorization: SECR", "ET12345678901234567890"),
            (" eyaaaaaaaaaa.", "bbbbbbbbbb.cccccccccc"),
        ] {
            let mut tail = StderrTail::default();
            let padding = "z".repeat(STDERR_LIMIT - value.len());
            let text = format!(
                "{}{}{prefix}{value}{padding}",
                "x".repeat(10194),
                "y".repeat(8192 - prefix.len())
            );
            tail.push(text.as_bytes(), 8192);
            assert_eq!(tail.hidden, 8192);
            assert_eq!(tail.masked(&[]), "<token>");
        }
    }

    #[test]
    fn stderr_invalid_utf8_keeps_the_drained_query_hidden() {
        let scratch = Scratch::new("mcp-invalid");
        for first in [2077, 2173] {
            let mut tail = StderrTail::default();
            let mut bytes = format!("{}https://host/?", "x".repeat(10170)).into_bytes();
            bytes.extend([0xff; 6000]);
            let url = |n| format!("https://host/?{}", "q".repeat(n));
            bytes.extend(
                format!("LEAKED_SECRET {} {} done", url(first), url(4154 - first)).as_bytes(),
            );
            assert_eq!(bytes.len(), 20386);
            tail.push(&bytes, 8192);
            let text = tail.masked(&[]);
            assert!(text.ends_with(" done") && !text.contains("LEAKED_SECRET"));
            log_failure(&scratch.0, "peer", &Error::Failed(text)).unwrap();
        }
        for log in fs::read_dir(&scratch.0).unwrap() {
            assert!(!fs::read_to_string(log.unwrap().path())
                .unwrap()
                .contains("LEAKED_SECRET"));
        }
    }

    #[test]
    fn stderr_hides_the_whole_character_at_a_split_boundary() {
        for ch in ['é', '界', '🍎'] {
            let mut tail = StderrTail::default();
            let mut bytes = vec![0xff; 10194 + 8191];
            bytes.extend(format!("{ch}visible https://host/?").as_bytes());
            bytes.resize(20386, b'.');
            tail.push(&bytes, 8192);
            assert!(tail.masked(&[]).starts_with("<token>visible"));
        }
    }

    #[test]
    fn masks_configured_values_across_drain_and_tail_cuts() {
        let scratch = Scratch::new("mcp-cut");
        let value = "QQQQQQQQQQQQQ";
        for mode in ["cut", "final-cut"] {
            let dir = scratch.0.join(mode);
            for offset in 0..=value.len() {
                let mut config = server(mode);
                config.env.insert("OFFSET".into(), offset.to_string());
                config.env.insert("SECRET".into(), value.into());
                let failure = Peer::connect(&config, &scratch.0, None).err().unwrap();
                let text = reason(&failure);
                assert!(
                    text.contains("done!!") && !text.contains('Q'),
                    "offset {offset}: {text}"
                );
                log_failure(&dir, "peer", &failure).unwrap();
            }
            for file in fs::read_dir(dir).unwrap() {
                assert!(!fs::read_to_string(file.unwrap().path())
                    .unwrap()
                    .contains('Q'));
            }
        }
    }

    #[test]
    fn clean_masks_credentials_urls_and_assignments() {
        assert_eq!(
            clean(
                "界 sk-ant-api03-SECRET1234567890 ok",
                std::iter::once("api03")
            ),
            "界 <token> ok"
        );
        for key in [
            "ToKeN",
            "access_token",
            "api_key",
            "APIKEY",
            "key",
            "secret",
            "Password",
        ] {
            let text = format!("{key}=hidden");
            assert_eq!(clean(&text, std::iter::empty()), format!("{key}=<token>"));
        }
        assert_eq!(
            clean("a%2Fb%2Bc a%2fb%2bc 123", ["a/b+c", "123"].into_iter()),
            "<token> <token> 123"
        );
        for private in [
            "env-private",
            "https://alice:passwd@host/path?query-secret",
            "Bearer abcdefgh12345678",
            "Basic YWJjZGVm",
            "X-Api-Key: hidden",
            "Authorization: Token hidden",
            "xoxb-1234567890123456",
        ] {
            let masked = clean(private, std::iter::once("env-private"));
            for leaked in [
                "private", "alice", "passwd", "secret", "123456", "YWJj", "hidden",
            ] {
                assert!(!masked.contains(leaked), "{private}");
            }
        }
    }

    #[test]
    fn rotation_continues_after_an_entry_vanishes() {
        let scratch = Scratch::new("mcp-vanished");
        for i in 0..23 {
            fs::write(scratch.0.join(format!("mcp-1-{i}.log")), "").unwrap();
        }
        let entries: Vec<_> = fs::read_dir(&scratch.0).unwrap().collect();
        fs::remove_file(entries[0].as_ref().unwrap().path()).unwrap();
        rotate(entries).unwrap();
        assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 20);
    }

    #[test]
    fn same_tick_failures_get_separate_logs() {
        let scratch = Scratch::new("mcp-tick");
        for message in ["first", "second"] {
            write_log_at(&scratch.0, message, 42).unwrap();
        }
        let mut logs: Vec<_> = fs::read_dir(&scratch.0)
            .unwrap()
            .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
            .collect();
        logs.sort();
        assert_eq!(logs, ["first\n", "second\n"]);
    }

    #[test]
    fn rotates_only_own_failure_logs() {
        let scratch = Scratch::new("mcp-logs");
        let dir = &scratch.0;
        for name in [
            "mcp-other.txt",
            "mcp-other.log",
            "mcp-1-2-3.log",
            "mcp--2.log",
            "other.log",
            "mcp-1-2.log.bak",
            "mcp-0-0.log",
        ] {
            fs::write(dir.join(name), "old").unwrap();
        }
        fs::create_dir(dir.join("mcp-3-4.log")).unwrap();
        for _ in 0..23 {
            log_failure(dir, "peer", &Error::Timeout).unwrap();
            thread::sleep(Duration::from_millis(2));
        }
        assert!(!dir.join("mcp-0-0.log").exists());
        assert_eq!(fs::read_dir(dir).unwrap().count(), 27);
    }

    #[test]
    fn half_megabyte_tools_line_survives_the_pipe() {
        let scratch = Scratch::new("mcp-large");
        let (_peer, tools) = Peer::connect(&server("large"), &scratch.0, None).unwrap();
        assert_eq!(tools[0].description.as_ref().unwrap().len(), 500_000);
    }

    #[test]
    fn partial_tools_line_times_out_before_cleanup() {
        let scratch = Scratch::new("mcp-partial");
        let deadline = Instant::now() + Duration::from_secs(2);
        let result = Peer::connect_until(&server("stall"), &scratch.0, None, deadline);
        let Err(Error::StdioTimeout(reason)) = result else {
            panic!("expected a stdio timeout");
        };
        assert!(reason.contains("tools/list page 1"));
        assert!(reason.contains("still running"));
        assert!(reason.contains("waiting for newline"));
        wait_for_peer(|| process::gone(pid(&scratch, "stalled")));
    }

    #[test]
    fn failure_log_keeps_the_step_exit_status_and_masked_stderr_tail() {
        for (mode, step, status, last) in [
            (
                "strict",
                "initialize",
                "exit code 17",
                "expected initialize first",
            ),
            ("crash", "tools/list page 2", "exit code 23", "last line"),
        ] {
            let scratch = Scratch::new("mcp-crash");
            let error = Peer::connect(&server(mode), &scratch.0, None)
                .err()
                .unwrap();
            let dir = scratch.0.join("logs");
            log_failure(&dir, mode, &error).unwrap();
            let path = fs::read_dir(dir).unwrap().next().unwrap().unwrap().path();
            let log = fs::read_to_string(path).unwrap();
            assert!(
                log.contains(step) && log.contains(status) && log.contains(last),
                "{log}"
            );
            assert_eq!(log.lines().count(), 1);
            assert!(!log.contains("abcdefgh") && !log.contains("\\u{1b}"));
            if mode == "crash" {
                assert!(log.contains("fatal  Bearer <token> last line"));
            }
            assert!((1900..2000).contains(&log.matches('x').count()));
        }
    }

    #[test]
    fn failure_log_identifies_the_server_without_dumping_rpc_data() {
        let scratch = Scratch::new("mcp-log");
        let error = Error::Rpc(json!({"code":-32602,"message":"bad input","data":"private"}));
        log_failure(&scratch.0, "peer", &error).unwrap();
        let path = fs::read_dir(&scratch.0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let text = fs::read_to_string(path).unwrap();
        assert!(text.contains("peer") && text.contains("bad input"));
        assert!(!text.contains("private"));
    }

    #[test]
    fn invalid_names_do_not_hide_valid_tools() {
        use crate::adapters::output::mcp::Client;
        let scratch = Scratch::new("mcp-mixed");
        let mut notices = Vec::new();
        let client = Client::start(
            Default::default(),
            vec![("mixed".into(), server("mixed"))],
            vec![],
            &scratch.0,
            "sdk-cli",
            &mut notices,
        );
        assert_eq!(client.started_servers()[0].tools, ["ok"]);
        assert!(notices[0].contains("skipped 2 tools without a name"));
    }

    #[test]
    fn rejected_connection_also_closes_stdin() {
        let scratch = Scratch::new("mcp-rejected");
        assert!(Peer::connect(&server("unsupported"), &scratch.0, None).is_err());
        assert!(scratch.0.join("eof").exists());
        assert!(process::gone(pid(&scratch, "started")));
    }

    #[test]
    fn drop_ends_a_peer_and_its_descendant_after_the_eof_grace_period() {
        let scratch = Scratch::new("mcp-drop");
        let (peer, _) = Peer::connect(&server("stubborn"), &scratch.0, None).unwrap();
        let parent = pid(&scratch, "started");
        let descendant = pid(&scratch, "descendant");
        assert!(!process::gone(parent) && !process::gone(descendant));
        let start = Instant::now();
        drop(peer);
        let elapsed = start.elapsed();
        assert!(scratch.0.join("eof").exists());
        assert!(process::gone(parent));
        // Ryuzi waits for its own child only, so the ended descendant can take a moment to go.
        // The limit is below the five seconds after which it ends by itself.
        wait_for_peer_within(Duration::from_secs(2), || process::gone(descendant));
        // They were ended after the grace period, not waited for: the descendant lives five seconds.
        assert!(
            (Duration::from_millis(300)..Duration::from_secs(4)).contains(&elapsed),
            "{elapsed:?}"
        );
    }
}
