//! The decisions of a background Session's launch that need no I/O (ADR 0089): how a cold
//! background service starts, a Session's short id, the launch request a Client hands the service
//! and the durable job record the service keeps for it, and what `agents --json` and `stop` make of
//! the profile's jobs and registrations.

use std::collections::BTreeSet;

use serde_json::{json, Value};

/// How the first `--bg` of a profile starts the background service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColdStart {
    /// A service that lives only while it serves background Sessions.
    Transient,
    /// Offer to install a persistent service first.
    Ask,
}

/// `RYUZI_DAEMON_COLD_START` when it is `transient` or `ask`, then the `daemonColdStart` setting,
/// then transient: the order of the reference's `Psi` (chunk-5kmbjrwz.js), in which any other
/// value of the variable is passed over and only a setting of `ask` asks.
pub fn cold_start(variable: Option<&str>, setting: Option<&str>) -> ColdStart {
    match (variable, setting) {
        (Some("transient"), _) => ColdStart::Transient,
        (Some("ask"), _) | (_, Some("ask")) => ColdStart::Ask,
        _ => ColdStart::Transient,
    }
}

/// The short id of the Session `session_id` names: its first 8 characters, which `--bg` prints
/// and the job's folder is named by (fixtures/background/bg-launch-piped.json, `shortId`).
pub fn short_id(session_id: &str) -> &str {
    session_id.get(..8).unwrap_or(session_id)
}

/// The detail of a job started without a prompt (chunk-fhsb242g.js).
pub const IDLE_DETAIL: &str = "(idle — send a prompt to start)";
/// The detail of a job whose Session is starting its first Turn.
const STARTING_DETAIL: &str = "starting…";

/// Where a launch request comes from (chunk-06334fgv.js, the dispatch's `source`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// `--bg` on the command line: the Client prints its block and exits before the Session's
    /// first request (fixtures/background/bg-launch-piped.json).
    Shell,
    /// A prompt the agent view dispatches: the view stays open, the Session runs at once and its
    /// job's detail is the prompt (fixtures/background/agent-view-dispatch-120x40.json).
    View,
}

impl Source {
    /// The request's name for the source, the reference's (`shell`, `fleet`).
    pub fn name(self) -> &'static str {
        match self {
            Source::Shell => "shell",
            Source::View => "fleet",
        }
    }
}

/// A Client's request that the background service start a Session: its id, its Workspace, the
/// prompt of its first Turn, if any, the Session options it starts with, in order, and where it
/// comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub session_id: String,
    pub workspace: String,
    pub prompt: Option<String>,
    pub options: Vec<String>,
    /// When the Client made the request, in milliseconds since the epoch.
    pub created_at: u64,
    pub source: Source,
}

impl Launch {
    pub fn short(&self) -> &str {
        short_id(&self.session_id)
    }

    /// The arguments the Session's process starts with: its id, its options and its prompt. A
    /// prompt that starts like an option follows `--`, so the Session's process takes it as the
    /// prompt and never as an option.
    pub fn arguments(&self) -> Vec<String> {
        let mut arguments = vec!["--session-id".to_owned(), self.session_id.clone()];
        arguments.extend(self.options.iter().cloned());
        if let Some(prompt) = &self.prompt {
            if prompt.starts_with('-') {
                arguments.push("--".to_owned());
            }
            arguments.push(prompt.clone());
        }
        arguments
    }

    /// The request as the control pipe carries it.
    pub fn to_json(&self) -> Value {
        json!({
            "proto": 1,
            "short": self.short(),
            "sessionId": self.session_id,
            "cwd": self.workspace,
            "prompt": self.prompt,
            "options": self.options,
            "createdAt": self.created_at,
            "source": self.source.name(),
        })
    }

    /// Whether the service holds the acknowledged Session until the Client has exited: only a
    /// `--bg` Client exits before the first request; the agent view stays open.
    pub fn waits_for_client(&self) -> bool {
        self.source == Source::Shell
    }

    /// The request `value` carries, or why the service refuses it.
    pub fn from_json(value: &Value) -> Result<Launch, String> {
        let text = |key: &str| value[key].as_str().map(str::to_owned);
        let session_id = text("sessionId").filter(|id| is_session_id(id));
        let Some(session_id) = session_id else {
            return Err("the request names no valid session id".into());
        };
        if value["proto"] != 1 || text("short").as_deref() != Some(short_id(&session_id)) {
            return Err("the request's protocol or short id does not match".into());
        }
        let workspace = text("cwd")
            .filter(|cwd| !cwd.is_empty())
            .ok_or("the request names no working directory")?;
        let prompt = match &value["prompt"] {
            Value::Null => None,
            Value::String(prompt) => Some(prompt.clone()),
            _ => return Err("the request's prompt is not text".into()),
        };
        let options = match value["options"].as_array() {
            Some(options) => options
                .iter()
                .map(|option| option.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
                .ok_or("the request's options are not text")?,
            None => return Err("the request has no options list".into()),
        };
        let source = match value["source"].as_str() {
            Some("fleet") => Source::View,
            _ => Source::Shell,
        };
        Ok(Launch {
            session_id,
            workspace,
            prompt,
            options,
            created_at: value["createdAt"].as_u64().unwrap_or_default(),
            source,
        })
    }

    /// The durable record of the job the service accepted at `now`: its id, its Session, its
    /// Workspace, its times and its state. A job without a prompt waits idle for one; one the agent
    /// view dispatched shows its prompt as its detail.
    pub fn job(&self, now: u64) -> Value {
        let idle = self.prompt.is_none();
        let detail = match (&self.prompt, self.source) {
            (None, _) => IDLE_DETAIL,
            (Some(prompt), Source::View) => prompt.as_str(),
            (Some(_), Source::Shell) => STARTING_DETAIL,
        };
        json!({
            "short": self.short(),
            "sessionId": self.session_id,
            "resumeSessionId": self.session_id,
            "daemonShort": self.short(),
            "cwd": self.workspace,
            "template": "bg",
            "backend": "daemon",
            "intent": self.prompt.as_deref().unwrap_or_default(),
            "name": null,
            "state": "working",
            "detail": detail,
            "tempo": if idle { "blocked" } else { "active" },
            "createdAt": self.created_at,
            "updatedAt": now,
        })
    }
}

/// Whether `directory` is `filter` or lies below it, as `agents --cwd` keeps a Session
/// (chunk-2jcy6e18.js `u`): the relative path from `filter` to `directory` is neither absolute,
/// as it is on another drive, nor led by a `..` component. Both are Windows paths, compared
/// without regard to case or separator.
pub fn within(filter: &str, directory: &str) -> bool {
    let (filter_root, filter) = resolved(filter);
    let (root, directory) = resolved(directory);
    root == filter_root && directory.starts_with(&filter)
}

/// A Windows path's root and its components, as `path.win32.resolve` leaves them: either
/// separator, `.` dropped, `..` taking back the component before it, and the case folded, as
/// `path.win32.relative` compares them.
fn resolved(path: &str) -> (String, Vec<String>) {
    let path = path.replace('/', r"\").to_lowercase();
    let (root, rest) = match path.strip_prefix(r"\\") {
        // A share: `\\server\share` is the root.
        Some(share) => {
            let mut parts = share.splitn(3, '\\');
            let server = parts.next().unwrap_or_default();
            let name = parts.next().unwrap_or_default();
            (
                format!(r"\\{server}\{name}"),
                parts.next().unwrap_or_default().to_owned(),
            )
        }
        None => match path.split_once(':') {
            Some((drive, rest)) if drive.len() == 1 => (format!("{drive}:"), rest.to_owned()),
            _ => (String::new(), path),
        },
    };
    let mut components: Vec<String> = Vec::new();
    for part in rest.split('\\') {
        match part {
            "" | "." => {}
            ".." => {
                components.pop();
            }
            part => components.push(part.to_owned()),
        }
    }
    (root, components)
}

/// Only 8 lowercase hexadecimal digits name a job (chunk-06334fgv.js `Fe`).
pub(crate) fn is_short(short: &str) -> bool {
    short.len() == 8
        && short
            .bytes()
            .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

/// The short ids among `shorts` that start with `prefix`: the jobs `stop <id>` may mean.
pub fn matching<'a>(shorts: impl IntoIterator<Item = &'a str>, prefix: &str) -> Vec<String> {
    (shorts.into_iter())
        .filter(|short| is_short(short))
        .filter(|short| short.starts_with(prefix))
        .map(str::to_owned)
        .collect()
}

/// Whether the job `job` has ended and nothing runs for it (chunk-fhsb242g.js `Fu`).
pub fn settled(job: &Value) -> bool {
    matches!(job["state"].as_str(), Some("done" | "failed" | "stopped")) && job["tempo"] != "active"
}

/// The job `job` once it is stopped at `now` (chunk-06334fgv.js, the stop handler's write, and
/// chunk-fhsb242g.js `Usn`): stopped and idle, with nothing it waited for, its first terminal
/// time kept and its last one `now`.
pub fn stopped(job: &Value, now: u64) -> Value {
    let mut job = job.clone();
    if let Some(record) = job.as_object_mut() {
        for key in ["needs", "block", "inFlight"] {
            record.remove(key);
        }
        record.insert("state".into(), "stopped".into());
        record.insert("detail".into(), "stopped".into());
        record.insert("tempo".into(), "idle".into());
        record.insert("updatedAt".into(), now.into());
        if record.get("firstTerminalAt").is_none_or(Value::is_null) {
            record.insert("firstTerminalAt".into(), now.into());
        }
        record.insert("lastTerminalAt".into(), now.into());
    }
    job
}

/// How long a job may wait for its first worker before a listing reads it as failed
/// (chunk-fhsb242g.js `nn`).
const STARTING_FOR: u64 = 5_000;

/// The job `job` as a listing reads it (chunk-fhsb242g.js `KLn`): one that has not ended, that no
/// worker holds and that is five seconds old or more is read as failed, or as blocked when it
/// waited for a prompt.
fn read_as(job: &Value, held: bool, now: u64) -> Value {
    let young = (job["createdAt"].as_u64()).is_some_and(|at| now.saturating_sub(at) < STARTING_FOR);
    if settled(job) || held || young {
        return job.clone();
    }
    let mut job = job.clone();
    if job["state"] == "blocked" {
        job["tempo"] = "blocked".into();
    } else {
        job["state"] = "failed".into();
        job["tempo"] = "idle".into();
    }
    job
}

/// The state a listing gives a job whose Session, if any, has `status` (chunk-2jcy6e18.js `A`).
fn state_of(job: &Value, status: Option<&str>) -> &'static str {
    if status == Some("busy") {
        return "working";
    }
    if settled(job) {
        return match job["state"].as_str() {
            Some("done") => "done",
            Some("failed") => "failed",
            _ => "stopped",
        };
    }
    if job["tempo"] == "blocked" || status == Some("waiting") {
        return "blocked";
    }
    "working"
}

/// A registration's status as a listing gives it (chunk-2jcy6e18.js `g`).
fn status_of(status: &str) -> &'static str {
    match status {
        "idle" => "idle",
        "waiting" => "waiting",
        _ => "busy",
    }
}

/// The directory a job belongs to (chunk-fhsb242g.js `X6e`): where it started, or the folder
/// above its worktree under `.ryuzi\worktrees` (ADR 0005), or its own.
fn job_directory(job: &Value) -> &str {
    if let Some(origin) = job["originCwd"]
        .as_str()
        .filter(|origin| !origin.is_empty())
    {
        return origin;
    }
    let cwd = job["cwd"].as_str().unwrap_or_default();
    let marker = |at: usize| {
        let rest = &cwd.as_bytes()[at..];
        let separator = |c: u8| c == b'/' || c == b'\\';
        rest.len() > 17
            && separator(rest[0])
            && &rest[1..7] == b".ryuzi"
            && separator(rest[7])
            && &rest[8..17] == b"worktrees"
            && separator(rest[17])
    };
    match (1..cwd.len()).find(|at| cwd.is_char_boundary(*at) && marker(*at)) {
        Some(at) => &cwd[..at],
        None => cwd,
    }
}

/// A name as a listing shows it (chunk-wpg1dt0m.js `Sr`): without terminal escapes, with each run
/// of whitespace one space, trimmed.
pub fn shown(name: &str) -> String {
    let mut plain = String::new();
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' | '\u{9b}' => {
                if c == '\u{9b}' || chars.next_if_eq(&'[').is_some() {
                    for next in chars.by_ref() {
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                } else if chars.next_if_eq(&']').is_some() {
                    while let Some(next) = chars.next() {
                        if next == '\u{7}'
                            || (next == '\u{1b}' && chars.next_if_eq(&'\\').is_some())
                        {
                            break;
                        }
                    }
                } else {
                    chars.next();
                }
            }
            c => plain.push(c),
        }
    }
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text of `value`, when it is a non-empty string.
fn text(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.is_empty())
}

/// The members a listed Session takes from its registration after its name: its status, and
/// what it waits for while it waits (chunk-2jcy6e18.js).
fn add_status(entry: &mut serde_json::Map<String, Value>, registration: &Value) {
    let Some(status) = text(&registration["status"]) else {
        return;
    };
    entry.insert("status".into(), status_of(status).into());
    if status == "waiting" {
        if let Some(waiting) = registration.get("waitingFor").filter(|value| truthy(value)) {
            entry.insert("waitingFor".into(), waiting.clone());
        }
    }
}

/// Whether JavaScript would take `value` as true.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(text) => !text.is_empty(),
        _ => true,
    }
}

/// What `agents --json` lists (chunk-2jcy6e18.js `N`): each job of `jobs` (its short id and its
/// record), with the live registration `registrations` holds for it, then each live
/// registration that belongs to no job, kept by `filter`, sorted by `startedAt`. `live` holds the
/// jobs a worker runs; `all` adds the jobs that have ended. `now` is the time of the listing.
pub fn listed(
    jobs: &[(String, Value)],
    registrations: &[Value],
    live: &BTreeSet<String>,
    filter: Option<&str>,
    all: bool,
    now: u64,
) -> Vec<Value> {
    let kept = |directory: &str| filter.is_none_or(|filter| within(filter, directory));
    let mut sessions = std::collections::BTreeMap::new();
    for registration in registrations {
        if let Some(job) = (registration["kind"] == "bg")
            .then(|| text(&registration["jobId"]))
            .flatten()
        {
            sessions.insert(job, registration);
        }
    }
    let mut entries = Vec::new();
    let mut listed_pids = Vec::new();
    for (id, job) in jobs {
        let session = sessions.get(id.as_str()).copied();
        let job = read_as(job, live.contains(id) || session.is_some(), now);
        if let Some(session) = session {
            listed_pids.push(session["pid"].clone());
        }
        if !kept(job_directory(&job)) {
            continue;
        }
        let status = session.and_then(|session| session["status"].as_str());
        let state = state_of(&job, status);
        if !all && session.is_none() && !matches!(state, "working" | "blocked") {
            continue;
        }
        let from = |key: &str| {
            session
                .map(|session| &session[key])
                .filter(|v| !v.is_null())
        };
        let name = (from("name").or_else(|| {
            ["name", "displayIntent", "intent"]
                .iter()
                .map(|key| &job[*key])
                .find(|value| !value.is_null())
        }))
        .and_then(Value::as_str)
        .map(shown)
        .unwrap_or_default();
        let mut entry = serde_json::Map::new();
        if let Some(session) = session {
            entry.insert("pid".into(), session["pid"].clone());
        }
        entry.insert("id".into(), id.as_str().into());
        entry.insert("cwd".into(), from("cwd").unwrap_or(&job["cwd"]).clone());
        entry.insert("kind".into(), "background".into());
        entry.insert(
            "startedAt".into(),
            from("startedAt").unwrap_or(&job["createdAt"]).clone(),
        );
        entry.insert(
            "sessionId".into(),
            from("sessionId").unwrap_or(&job["sessionId"]).clone(),
        );
        if !name.is_empty() {
            entry.insert("name".into(), name.into());
        }
        if let Some(session) = session {
            add_status(&mut entry, session);
        }
        entry.insert("state".into(), state.into());
        entries.push(Value::Object(entry));
    }
    for registration in registrations {
        let kind = match registration["kind"].as_str() {
            Some("interactive") => "interactive",
            Some("bg") if !truthy(&registration["jobId"]) => "background",
            _ => continue,
        };
        let cwd = registration["cwd"].as_str().unwrap_or_default();
        if listed_pids.contains(&registration["pid"])
            || registration.get("parkedJobId").is_some()
            || !kept(cwd)
        {
            continue;
        }
        let mut entry = serde_json::Map::new();
        entry.insert("pid".into(), registration["pid"].clone());
        entry.insert("cwd".into(), registration["cwd"].clone());
        entry.insert("kind".into(), kind.into());
        if let Some(started) = registration.get("startedAt") {
            entry.insert("startedAt".into(), started.clone());
        }
        if truthy(&registration["sessionId"]) {
            entry.insert("sessionId".into(), registration["sessionId"].clone());
        }
        let name = registration["name"].as_str().map(shown).unwrap_or_default();
        if !name.is_empty() {
            entry.insert("name".into(), name.into());
        }
        add_status(&mut entry, registration);
        entries.push(Value::Object(entry));
    }
    let start = |entry: &Value| entry["startedAt"].as_f64().unwrap_or(0.0);
    entries.sort_by(|a, b| start(a).total_cmp(&start(b)));
    entries
}

/// Whether `value` is a Session id: a UUID in lowercase hexadecimal digits.
fn is_session_id(value: &str) -> bool {
    let lengths: Vec<usize> = value.split('-').map(str::len).collect();
    lengths == [8, 4, 4, 4, 12]
        && value
            .chars()
            .all(|c| c == '-' || c.is_ascii_digit() || ('a'..='f').contains(&c))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// chunk-5kmbjrwz.js `Psi`: the variable's two values win over the setting, any other value
    /// of it leaves the setting in force, and only a setting of `ask` asks.
    #[test]
    fn the_variable_comes_before_the_setting_and_transient_is_the_default() {
        assert_eq!(cold_start(None, None), ColdStart::Transient);
        assert_eq!(cold_start(Some("ask"), Some("transient")), ColdStart::Ask);
        assert_eq!(
            cold_start(Some("transient"), Some("ask")),
            ColdStart::Transient
        );
        assert_eq!(cold_start(Some("persistent"), Some("ask")), ColdStart::Ask);
        assert_eq!(cold_start(Some(""), None), ColdStart::Transient);
        assert_eq!(cold_start(None, Some("ask")), ColdStart::Ask);
        assert_eq!(cold_start(None, Some("transient")), ColdStart::Transient);
        assert_eq!(cold_start(None, Some("never")), ColdStart::Transient);
    }

    fn launch(prompt: Option<&str>) -> Launch {
        Launch {
            session_id: "0c12c12c-1111-4222-8333-c12c12c00001".into(),
            workspace: r"D:\probe root\ws".into(),
            prompt: prompt.map(str::to_owned),
            options: vec![],
            created_at: 7,
            source: Source::Shell,
        }
    }

    /// agent-view-dispatch-120x40.json: the job the view dispatches is `working` with its prompt
    /// as its detail at once (`profileTimeline`, the first record of `{short}`), and its Session
    /// runs while the view stays open; a `--bg` job starts as `starting…` (bg-launch-piped.json)
    /// after its Client has exited. The request names the source as the reference does.
    #[test]
    fn a_launch_from_the_agent_view_shows_its_prompt_and_waits_for_no_client() {
        let view = Launch {
            source: Source::View,
            ..launch(Some("AVD_CTRLC_PROMPT"))
        };
        let job = view.job(9);
        assert_eq!(job["state"], "working");
        assert_eq!(job["detail"], "AVD_CTRLC_PROMPT");
        assert_eq!(job["tempo"], "active");
        assert!(!view.waits_for_client());
        assert_eq!(view.to_json()["source"], "fleet");
        assert_eq!(Launch::from_json(&view.to_json()).unwrap(), view);
        let shell = launch(Some("AVD_CTRLC_PROMPT"));
        assert_eq!(shell.job(9)["detail"], STARTING_DETAIL);
        assert!(shell.waits_for_client());
        assert_eq!(shell.to_json()["source"], "shell");
        assert_eq!(Launch::from_json(&shell.to_json()).unwrap(), shell);
    }

    #[test]
    fn a_request_survives_the_pipe_with_its_quotes_and_spaces() {
        let sent = launch(Some(r#"Say "hello" to C:\Program Files\a & b."#));
        let received = Launch::from_json(&sent.to_json()).unwrap();
        assert_eq!(received, sent);
        assert_eq!(
            received.arguments(),
            [
                "--session-id",
                "0c12c12c-1111-4222-8333-c12c12c00001",
                r#"Say "hello" to C:\Program Files\a & b."#
            ]
        );
    }

    #[test]
    fn a_prompt_that_looks_like_an_option_follows_a_double_dash() {
        assert_eq!(
            launch(Some("--model sonnet")).arguments(),
            [
                "--session-id",
                "0c12c12c-1111-4222-8333-c12c12c00001",
                "--",
                "--model sonnet"
            ]
        );
        assert_eq!(launch(Some("Say -p hello.")).arguments().len(), 3);
    }

    #[test]
    fn a_request_without_a_prompt_starts_an_idle_job() {
        let request = launch(None);
        assert_eq!(request.arguments().len(), 2);
        let job = request.job(9);
        assert_eq!(job["detail"], IDLE_DETAIL);
        assert_eq!(job["intent"], "");
        assert_eq!(job["tempo"], "blocked");
        assert_eq!(job["short"], "0c12c12c");
        assert_eq!(job["updatedAt"], 9);
    }

    /// chunk-2jcy6e18.js `u`: `path.relative(filter, directory)` must be neither absolute nor
    /// led by a `..` component; Windows compares without regard to case or separator.
    #[test]
    fn a_cwd_filter_keeps_its_folder_and_the_folders_below_it() {
        let ws = r"D:\run\ws";
        assert!(within(ws, ws));
        assert!(within(r"D:\run", ws), "the parent");
        assert!(within(r"D:\", ws), "the drive's root");
        assert!(within(r"d:\RUN\WS", ws), "another letter case");
        assert!(
            within("D:/run/ws/", ws),
            "forward slashes and a trailing one"
        );
        assert!(within(r"D:\run\.\ws\sub\..", ws), "dots resolved");
        assert!(
            !within(r"D:\run\ws\sub", ws),
            "a folder inside the Workspace"
        );
        assert!(
            !within(r"D:\run\ws-sib", ws),
            "a sibling with the same start"
        );
        assert!(!within(r"D:\other", ws), "an unrelated folder");
        assert!(
            !within(r"C:\", ws),
            "another drive: an absolute relative path"
        );
        assert!(
            !within(r"C:\run\ws", ws),
            "the same folders on another drive"
        );
        assert!(
            within(ws, r"D:\run\ws\..x\y"),
            "a first component that only starts with two dots"
        );
        assert!(
            !within(ws, r"D:\run\ws\..\ws-sib"),
            "a directory that leaves"
        );
        let share = r"\\server\share\run";
        assert!(within(r"\\SERVER\SHARE\run\", share));
        assert!(within(r"\\server\share", share));
        assert!(within(share, "//Server/share/run/sub/../child/"));
        assert!(!within(share, r"\\server\share\run\..\other"));
        assert!(!within(share, r"\\server\other\run"));
        assert!(!within(share, r"\\other\share\run"));
        assert!(!within(share, ws));
    }

    /// chunk-06334fgv.js `Fe`: the job folders named by 8 lowercase hexadecimal digits that start
    /// with the given text.
    #[test]
    fn stop_takes_every_job_whose_id_starts_with_the_text() {
        let shorts = [
            "0c12c12c", "0c12dead", "abcdef01", "ABCDEF02", "0c12c12", "notes",
        ];
        assert_eq!(matching(shorts, "0c12"), ["0c12c12c", "0c12dead"]);
        assert_eq!(matching(shorts, "0c12c12c"), ["0c12c12c"]);
        assert_eq!(matching(shorts, "abc"), ["abcdef01"]);
        assert!(matching(shorts, "ABCDEF02").is_empty());
        assert!(matching(shorts, "deadbeef").is_empty());
        assert!(matching(shorts, "0c12c12c-1111").is_empty());
    }

    /// chunk-fhsb242g.js `Fu` and the stop handler's write: an ended job whose tempo is not
    /// active is settled; a stopped job keeps its first terminal time and its other members.
    #[test]
    fn a_stopped_job_is_settled_and_keeps_its_record() {
        let job = launch(Some("Say hello.")).job(9);
        assert!(!settled(&job));
        let stopped = stopped(&job, 20);
        assert!(settled(&stopped));
        for (key, value) in [
            ("state", json!("stopped")),
            ("detail", json!("stopped")),
            ("tempo", json!("idle")),
            ("updatedAt", json!(20)),
            ("firstTerminalAt", json!(20)),
            ("lastTerminalAt", json!(20)),
            ("intent", json!("Say hello.")),
            ("createdAt", json!(7)),
        ] {
            assert_eq!(stopped[key], value, "{key}");
        }
        let again = super::stopped(&stopped, 30);
        assert_eq!(
            (&again["firstTerminalAt"], &again["lastTerminalAt"]),
            (&json!(20), &json!(30))
        );
        for (state, tempo, ended) in [
            ("done", "idle", true),
            ("failed", "idle", true),
            ("stopped", "active", false),
            ("working", "idle", false),
            ("crashed", "idle", false),
        ] {
            let job = json!({"state": state, "tempo": tempo});
            assert_eq!(settled(&job), ended, "{job}");
        }
    }

    const ID: &str = "0c12c12c-1111-4222-8333-c12c12c00001";
    const WS: &str = r"D:\run\ws";

    fn job(state: &str, tempo: &str) -> (String, Value) {
        let mut job = launch(Some("Say hello.")).job(1_000);
        job["cwd"] = WS.into();
        job["createdAt"] = 1_000.into();
        job["state"] = state.into();
        job["tempo"] = tempo.into();
        ("0c12c12c".to_owned(), job)
    }

    fn bg(pid: u32, status: &str) -> Value {
        json!({"pid": pid, "sessionId": ID, "cwd": WS, "startedAt": 1_500, "kind": "bg",
            "jobId": "0c12c12c", "name": "Say hello.", "status": status})
    }

    fn live(shorts: &[&str]) -> BTreeSet<String> {
        shorts.iter().map(|short| (*short).to_owned()).collect()
    }

    fn text(entries: &[Value]) -> String {
        serde_json::to_string(entries).unwrap()
    }

    /// agents-list-piped.json `expected.running`: a running job with its Session's registration
    /// lists the Session's pid, start, status and name, in the recorded member order.
    #[test]
    fn a_running_job_lists_its_sessions_registration() {
        let jobs = [job("working", "active")];
        let listed = listed(
            &jobs,
            &[bg(41, "busy")],
            &live(&["0c12c12c"]),
            None,
            false,
            9_000,
        );
        assert_eq!(
            text(&listed),
            format!(
                r#"[{{"pid":41,"id":"0c12c12c","cwd":{ws},"kind":"background","startedAt":1500,"sessionId":"{ID}","name":"Say hello.","status":"busy","state":"working"}}]"#,
                ws = json!(WS)
            )
        );
        let idle = super::listed(&jobs, &[bg(41, "idle")], &live(&[]), None, true, 9_000);
        assert_eq!(
            (&idle[0]["status"], &idle[0]["state"]),
            (&json!("idle"), &json!("working"))
        );
    }

    /// agents-list-piped.json `expected.stopped` and `expected.exitedOnItsOwn`: without a
    /// registration a job has no pid and no status and starts at its creation; a stopped one is
    /// listed only with --all, one a worker still holds stays working.
    #[test]
    fn a_job_without_a_session_lists_its_own_record() {
        let stopped = [job("stopped", "idle")];
        assert!(listed(&stopped, &[], &live(&[]), None, false, 9_000).is_empty());
        assert_eq!(
            text(&listed(&stopped, &[], &live(&[]), None, true, 9_000)),
            format!(
                r#"[{{"id":"0c12c12c","cwd":{ws},"kind":"background","startedAt":1000,"sessionId":"{ID}","name":"Say hello.","state":"stopped"}}]"#,
                ws = json!(WS)
            )
        );
        let held = [job("working", "active")];
        for all in [false, true] {
            let listed = listed(&held, &[], &live(&["0c12c12c"]), None, all, 9_000);
            assert_eq!(listed.len(), 1);
            assert_eq!(listed[0]["state"], "working");
            assert!(listed[0].get("pid").is_none() && listed[0].get("status").is_none());
        }
    }

    /// chunk-fhsb242g.js `KLn`: a job no worker holds, five seconds or more after its creation,
    /// is read as failed; a younger one is still starting.
    #[test]
    fn a_job_nobody_holds_is_read_as_failed_after_five_seconds() {
        let jobs = [job("working", "active")];
        let at = |now| listed(&jobs, &[], &live(&[]), None, true, now);
        assert_eq!(at(5_999)[0]["state"], "working");
        assert_eq!(at(6_000)[0]["state"], "failed");
        assert!(listed(&jobs, &[], &live(&[]), None, false, 6_000).is_empty());
    }

    /// agents-list-piped.json `expected.idleWithoutPrompt` and chunk-2jcy6e18.js `A` and
    /// `waitingFor`: a blocked job or a waiting Session is blocked; a waiting Session lists what
    /// it waits for.
    #[test]
    fn a_blocked_job_or_a_waiting_session_is_blocked() {
        let jobs = [job("working", "blocked")];
        let listed = listed(&jobs, &[bg(41, "idle")], &live(&[]), None, false, 9_000);
        assert_eq!(
            (&listed[0]["status"], &listed[0]["state"]),
            (&json!("idle"), &json!("blocked"))
        );
        let mut waiting = bg(41, "waiting");
        waiting["waitingFor"] = "permission".into();
        let jobs = [job("working", "active")];
        let listed = super::listed(&jobs, &[waiting], &live(&[]), None, false, 9_000);
        assert_eq!(listed[0]["status"], "waiting");
        assert_eq!(listed[0]["waitingFor"], "permission");
        assert_eq!(listed[0]["state"], "blocked");
        let other = super::listed(&jobs, &[bg(41, "starting")], &live(&[]), None, false, 9_000);
        assert_eq!(other[0]["status"], "busy");
    }

    /// chunk-2jcy6e18.js, the second loop: a registration that belongs to no job is listed with
    /// its kind, unless it is parked, of another kind, or its process is a job's Session.
    #[test]
    fn a_session_without_a_job_is_listed_by_its_registration() {
        let interactive = json!({"pid": 7, "sessionId": ID, "cwd": WS, "startedAt": 500,
            "kind": "interactive", "status": "idle"});
        let listed = listed(
            &[],
            std::slice::from_ref(&interactive),
            &live(&[]),
            None,
            false,
            9_000,
        );
        assert_eq!(
            text(&listed),
            format!(
                r#"[{{"pid":7,"cwd":{ws},"kind":"interactive","startedAt":500,"sessionId":"{ID}","status":"idle"}}]"#,
                ws = json!(WS)
            )
        );
        let mut parked = interactive.clone();
        parked["parkedJobId"] = "0c12c12c".into();
        let mut daemon = interactive.clone();
        daemon["kind"] = "daemon".into();
        let mut unjobbed = bg(8, "idle");
        unjobbed.as_object_mut().unwrap().remove("jobId");
        let mut twin = interactive.clone();
        twin["pid"] = 41.into();
        let jobs = [job("working", "active")];
        let listed = super::listed(
            &jobs,
            &[bg(41, "idle"), parked, daemon, unjobbed, twin],
            &live(&[]),
            None,
            false,
            9_000,
        );
        let kinds: Vec<_> = listed
            .iter()
            .map(|entry| (&entry["pid"], &entry["kind"]))
            .collect();
        assert_eq!(
            kinds,
            [
                (&json!(41), &json!("background")),
                (&json!(8), &json!("background"))
            ]
        );
        assert!(listed[1].get("id").is_none());
    }

    /// chunk-2jcy6e18.js: entries sorted by `startedAt`, names with their whitespace folded and
    /// left out when empty, and the --cwd filter applied to jobs and registrations alike.
    #[test]
    fn a_listing_is_filtered_sorted_and_named() {
        let interactive = json!({"pid": 7, "sessionId": ID, "cwd": r"D:\run\other",
            "startedAt": 2_000, "kind": "interactive", "name": " my\n  session\t", "status": "busy"});
        let mut jobs = vec![job("working", "active")];
        jobs[0].1["intent"] = "".into();
        let listed = listed(
            &jobs,
            std::slice::from_ref(&interactive),
            &live(&["0c12c12c"]),
            None,
            false,
            9_000,
        );
        assert_eq!(listed[0]["startedAt"], 1_000);
        assert!(listed[0].get("name").is_none());
        assert_eq!(listed[1]["name"], "my session");
        let filtered = super::listed(
            &jobs,
            &[interactive],
            &live(&["0c12c12c"]),
            Some(r"D:\run\ws"),
            false,
            9_000,
        );
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0]["id"], "0c12c12c");
        assert!(super::listed(
            &jobs,
            &[],
            &live(&["0c12c12c"]),
            Some(r"D:\run\ws-sib"),
            true,
            9_000
        )
        .is_empty());
    }

    #[test]
    fn a_request_whose_short_id_is_not_its_sessions_is_refused() {
        let mut value = launch(Some("x")).to_json();
        value["short"] = "deadbeef".into();
        assert!(Launch::from_json(&value).is_err());
        let mut value = launch(Some("x")).to_json();
        value["sessionId"] = "0C12C12C-1111-4222-8333-C12C12C00001".into();
        assert!(Launch::from_json(&value).is_err());
    }
}
