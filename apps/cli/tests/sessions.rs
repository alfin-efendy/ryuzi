//! Print mode: the Session journal's durable records, reopening a Session after a kill or
//! a torn write without repeating an Action, the exclusive writer, and the `-c` and `--resume`
//! paths, checked against fixtures with the packaged binary and `tools/mock-provider`
//! (seams S1, S3 and S4). The journal is Ryuzi's own storage (ADR 0010, part 4): its records are
//! compared by what they hold, their order and their chain, not by the comparator's record kinds.

mod common;

use std::env;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use common::json::{quote, Json};
#[cfg(windows)]
use common::mock::tool_use_script;
use common::mock::MockProvider;
use common::FreshDirs;

/// The dummy key the adapter is given.
const DUMMY_KEY: &str = "sk-ant-mock-not-a-real-key";
/// The Model the fixtures' requests name, given through `ANTHROPIC_MODEL` (ADR 0020).
const MODEL: &str = "claude-opus-5-5";
/// The result a reopened Session gives an Action whose start was recorded without a result
/// (fixtures/sessions/print-killed-action.json `interruptedToolResult`).
#[cfg(windows)]
const UNKNOWN_OUTCOME: &str = "[Tool call interrupted: the session ended before this call's \
                               result was recorded, so its outcome is unknown. Check whether it \
                               took effect before relying on it or running it again.]";
/// The reply that closes a Turn the journal left unanswered.
const NO_RESPONSE: &str = "No response requested.";
/// The killed Action's command: a counted harmless effect, then a wait.
#[cfg(windows)]
const COUNT_AND_WAIT: &str = "echo started >> counter.txt && ping -n 30 127.0.0.1";
#[cfg(windows)]
const TOOL_USE_ID: &str = "toolu_c06w8_000001";

/// One profile shared by the steps of a case, with the workspace `ws-a` (the fresh workspace)
/// and a second empty workspace `ws-b` beside it.
struct Profile {
    dirs: FreshDirs,
    ws_b: PathBuf,
    endpoint: std::cell::OnceCell<String>,
}

/// A finished step: its output and the requests its mock received.
struct Step {
    output: Output,
    requests: Vec<Json>,
}

impl Step {
    fn stdout(&self) -> &str {
        std::str::from_utf8(&self.output.stdout).expect("UTF-8 stdout")
    }

    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.output.stderr).into_owned()
    }

    fn code(&self) -> Option<i32> {
        self.output.status.code()
    }

    /// The JSON result on stdout.
    fn result(&self) -> Json {
        let line = self.stdout().strip_suffix('\n').expect("a final LF");
        Json::parse(line)
    }

    /// Asserts a successful JSON result naming `session` with `reply`, and returns nothing more.
    fn assert_answered(&self, session: &str, reply: &str) {
        assert_eq!(self.code(), Some(0), "stderr: {}", self.stderr());
        assert_eq!(self.stderr(), "");
        let result = self.result();
        assert_eq!(result["session_id"].str(), session);
        assert_eq!(result["result"].str(), reply);
        assert_eq!(result["num_turns"].integer(), 1);
        assert!(!result["is_error"].bool());
    }

    /// The messages of the only request, each as a summary line.
    fn messages(&self) -> Vec<String> {
        assert_eq!(self.requests.len(), 1, "one request");
        messages(&self.requests[0])
    }
}

/// How Ryuzi's attribution reminder starts: the context block that opens the first prompt's
/// message in a workspace without instruction files or a repository (ADR 0044).
const ATTRIBUTION: &str = "<system-reminder>\nCommit and pull request attribution:";

/// The messages a logged request sent, each as a summary line, without Ryuzi's context: the
/// attribution reminder and the environment message are left out (ADR 0044).
fn messages(request: &Json) -> Vec<String> {
    let body = Json::parse(request["bodyUtf8"].str());
    body["messages"]
        .array()
        .iter()
        .filter(|message| {
            !(message["role"].str() == "system"
                && summary(message).starts_with("system: # Environment"))
        })
        .map(summary)
        .collect()
}

/// A message as `role: block | block`: text as it is, a tool use as `tool_use {id} {name}`, a
/// tool result as `tool_result {id} error={is_error} {content}`; the attribution reminder is left
/// out.
fn summary(message: &Json) -> String {
    let blocks: Vec<String> = match &message["content"] {
        Json::String(text) => vec![text.clone()],
        content => content
            .array()
            .iter()
            .filter(|block| !matches!(block.get("text"), Some(text) if text.str().starts_with(ATTRIBUTION)))
            .map(block_summary)
            .collect(),
    };
    format!("{}: {}", message["role"].str(), blocks.join(" | "))
}

fn block_summary(block: &Json) -> String {
    match block["type"].str() {
        "text" => block["text"].str().to_owned(),
        "tool_use" => format!("tool_use {} {}", block["id"].str(), block["name"].str()),
        "tool_result" => {
            let flag = match (block.get("outcome"), block.get("is_error")) {
                (Some(outcome), _) => outcome.str().to_owned(),
                (None, Some(error)) => format!("error={}", error.bool()),
                (None, None) => "error=none".to_owned(),
            };
            format!(
                "tool_result {} {flag} {}",
                block["tool_use_id"].str(),
                block["content"].str()
            )
        }
        other => other.to_owned(),
    }
}

impl Profile {
    fn new() -> Profile {
        let dirs = FreshDirs::new();
        let ws_b = dirs.harness().join("ws-b");
        fs::create_dir(&ws_b).unwrap();
        Profile {
            dirs,
            ws_b,
            endpoint: Default::default(),
        }
    }

    fn ws_a(&self) -> &Path {
        &self.dirs.workspace
    }

    /// The profile directory (`RYUZI_CONFIG_DIR`).
    fn config(&self) -> &Path {
        self.dirs.dir("config")
    }

    /// The packaged binary with `argv` in `cwd`, pointed at `mock`, with an empty stdin,
    /// with stdout and stderr piped, and with the minimal system `PATH` the fixtures ran with
    /// (without git), where the Action's `ping` is found.
    fn command(&self, cwd: &Path, argv: &[&str], mock: &MockProvider) -> Command {
        let mut command = self.dirs.command(argv);
        let system = env::var_os("SystemRoot").map(|root| Path::new(&root).join("System32"));
        if let Some(system) = system {
            command.env("PATH", system);
        }
        command
            .current_dir(cwd)
            .env("RYUZI_CONFIG_DIR", self.config())
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", MODEL)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .envs(self.dirs.git_guard())
            .stdin(common::stdin_for(b""))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    /// A reopened Session must reach the original endpoint, including its port.
    fn mock(&self, args: &[&str]) -> MockProvider {
        let address = self.endpoint.get().map_or("127.0.0.1:0", String::as_str);
        let mock =
            MockProvider::start_with(self.dirs.harness(), &[args, &["--addr", address]].concat());
        self.endpoint
            .get_or_init(|| format!("127.0.0.1:{}", mock.port()));
        mock
    }

    /// Runs `argv` in `cwd` against a mock started with `mock_args`, to its end.
    fn step(&self, cwd: &Path, argv: &[&str], mock_args: &[&str]) -> Step {
        self.step_with(cwd, argv, mock_args, |_| {})
    }

    /// Runs `argv` in `cwd` against a mock started with `mock_args`, to its end, with the command
    /// as `adjust` leaves it.
    fn step_with(
        &self,
        cwd: &Path,
        argv: &[&str],
        mock_args: &[&str],
        adjust: impl FnOnce(&mut Command),
    ) -> Step {
        let mock = self.mock(mock_args);
        let mut command = self.command(cwd, argv, &mock);
        adjust(&mut command);
        let output = command.output().expect("run");
        assert_eq!(self.dirs.ssh_log(), "", "git tried ssh");
        let requests = mock.finish();
        // The mock's log is appended by each mock of the profile; keep each step's own.
        let _ = fs::remove_file(self.dirs.harness().join("mock.jsonl"));
        Step { output, requests }
    }

    /// Runs `argv` in `cwd` against a mock answering every request with `reply`.
    fn answer(&self, cwd: &Path, argv: &[&str], reply: &str) -> Step {
        self.step(cwd, argv, &["--reply", reply])
    }

    /// Creates a one-turn Session in ws-a ('First prompt.', 'Reply one.') and returns its ID.
    fn create(&self) -> String {
        let step = self.answer(
            self.ws_a(),
            &["-p", "First prompt.", "--output-format", "json"],
            "Reply one.",
        );
        assert_eq!(step.code(), Some(0), "stderr: {}", step.stderr());
        step.result()["session_id"].str().to_owned()
    }

    /// The project folder of the workspace `cwd` in the profile.
    fn project(&self, cwd: &Path) -> PathBuf {
        self.config().join("projects").join(project_key(cwd))
    }

    /// The journal of Session `id` made in `cwd`.
    fn journal(&self, cwd: &Path, id: &str) -> PathBuf {
        self.project(cwd).join(format!("{id}.jsonl"))
    }

    /// The entries of the profile's `projects` folder.
    fn projects(&self) -> Vec<String> {
        common::entries_of(&self.config().join("projects"))
    }
}

/// The project key of a working directory: its absolute path with every character outside
/// A-Z, a-z and 0-9 replaced by '-' (fixtures/sessions/print-create.json `projectKey`).
fn project_key(cwd: &Path) -> String {
    cwd.to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// CRC-32 (IEEE 802.3, reflected), the checksum each journal record carries (ADR 0010).
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// The record a journal line holds, after checking that its last member is the checksum of the
/// record without it: `{...,"crc":"xxxxxxxx"}`. `None` for a line that fails the check.
fn checked(line: &str) -> Option<Json> {
    const TAIL: usize = r#","crc":"00000000"}"#.len();
    let start = line.len().checked_sub(TAIL)?;
    let tail = line.get(start..)?;
    let hex = tail.strip_prefix(r#","crc":""#)?.strip_suffix(r#""}"#)?;
    let body = format!("{}}}", &line[..start]);
    (u32::from_str_radix(hex, 16).ok()? == crc32(body.as_bytes())).then(|| Json::parse(line))
}

/// A journal's bytes, checked as the fixture's encoding says: UTF-8 without BOM, every line
/// ended by LF and none by CR.
fn journal_text(path: &Path) -> String {
    let bytes = fs::read(path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(!bytes.starts_with(&[0xEF, 0xBB, 0xBF]), "a BOM");
    assert!(!bytes.contains(&b'\r'), "a CR");
    let text = String::from_utf8(bytes).expect("UTF-8");
    assert!(text.ends_with('\n'), "a final LF");
    text
}

/// The records of a journal whose every line passes its check.
fn records(path: &Path) -> Vec<Json> {
    journal_text(path)
        .lines()
        .map(|line| checked(line).unwrap_or_else(|| panic!("a damaged line: {line}")))
        .collect()
}

/// A record as a summary line: a message as `summary` writes it, a synthetic reply marked as
/// such, any other record by its type and subtype.
fn record_summary(record: &Json) -> String {
    match record["type"].str() {
        "user" | "assistant" => {
            let message = &record["message"];
            let synthetic = message
                .get("model")
                .is_some_and(|model| model.str() == "<synthetic>");
            let line = summary(message);
            match synthetic {
                true => line.replacen("assistant:", "assistant (synthetic):", 1),
                false => line,
            }
        }
        other => format!("{other}: {}", record["subtype"].str()),
    }
}

/// Asserts that every record names `session` and that the records with a uuid form one chain,
/// each one's parent the record with a uuid before it, the first one's none.
fn assert_chain(records: &[Json], session: &str) {
    let mut previous: Option<String> = None;
    for record in records {
        assert_eq!(record["sessionId"].str(), session, "{}", record.to_text());
        let Some(uuid) = record.get("uuid") else {
            continue;
        };
        let parent = record["parentUuid"].to_text();
        match &previous {
            None => assert_eq!(parent, "null", "{}", record.to_text()),
            Some(previous) => assert_eq!(parent, quote(previous), "{}", record.to_text()),
        }
        previous = Some(uuid.str().to_owned());
    }
}

/// Whether `id` is a UUID of version 4.
fn is_uuid_v4(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    let lengths: Vec<usize> = groups.iter().map(|group| group.len()).collect();
    lengths == [8, 4, 4, 4, 12]
        && id.chars().all(|c| c == '-' || c.is_ascii_hexdigit())
        && groups[2].starts_with('4')
        && matches!(groups[3].as_bytes()[0], b'8' | b'9' | b'a' | b'b')
}

/// Waits for `child` to exit within `limit`, and kills it and fails if it does not.
fn wait_within(child: &mut Child, limit: Duration) -> Output {
    let until = Instant::now() + limit;
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > until {
            let _ = child.kill();
            panic!("the process did not exit within {limit:?}");
        }
        thread::sleep(Duration::from_millis(20));
    }
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    if let Some(mut out) = child.stdout.take() {
        out.read_to_end(&mut stdout).unwrap();
    }
    if let Some(mut err) = child.stderr.take() {
        err.read_to_end(&mut stderr).unwrap();
    }
    Output {
        status: child.wait().unwrap(),
        stdout,
        stderr,
    }
}

/// Waits until `done` holds, for at most `limit`.
fn wait_until(limit: Duration, what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + limit;
    while !done() {
        assert!(Instant::now() < until, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(50));
    }
}

/// fixtures/sessions/print-create.json: one print run creates one Session, named by one fresh
/// UUID v4 in the JSON result, every record and the journal's name, under the working
/// directory's project key in the profile. The journal holds the prompt, then the reply, as one
/// chain of checksummed records, and nothing else is left in the projects folder.
#[test]
fn print_creates_one_session_named_by_its_id() {
    let profile = Profile::new();
    let step = profile.answer(
        profile.ws_a(),
        &["-p", "First prompt.", "--output-format", "json"],
        "Reply one.",
    );
    let id = step.result()["session_id"].str().to_owned();
    assert!(is_uuid_v4(&id), "{id}");
    step.assert_answered(&id, "Reply one.");
    assert_eq!(step.messages(), ["user: First prompt."]);
    let key = project_key(profile.ws_a());
    assert_eq!(
        profile.projects(),
        [format!("{key}/"), format!("{key}/{id}.jsonl")]
    );
    let records = records(&profile.journal(profile.ws_a(), &id));
    let summaries: Vec<String> = records.iter().map(record_summary).collect();
    assert_eq!(summaries, ["user: First prompt.", "assistant: Reply one."]);
    assert_chain(&records, &id);
    assert_eq!(
        records[0]["cwd"].str(),
        profile.ws_a().to_string_lossy(),
        "the prompt's working directory"
    );
    assert_eq!(records[0]["entrypoint"].str(), "sdk-cli");
    assert!(profile.dirs.entries("workspace").is_empty());
}

/// fixtures/sessions/print-torn-record-variants.json (`recordKeys.nextUser`) and
/// print-prompt-permission-mode.json: the prompt records carry the Session's mode.
#[test]
fn print_records_the_permission_mode_with_each_prompt() {
    let mut modes = Vec::new();
    for args in [&[][..], &["--permission-mode", "acceptEdits"][..]] {
        let profile = Profile::new();
        let mut argv = vec!["-p", "hello", "--output-format", "json"];
        argv.extend_from_slice(args);
        let step = profile.answer(profile.ws_a(), &argv, "Hello.");
        let id = step.result()["session_id"].str().to_owned();
        step.assert_answered(&id, "Hello.");
        let kept = records(&profile.journal(profile.ws_a(), &id));
        let prompt = kept
            .iter()
            .find(|record| record_summary(record) == "user: hello")
            .expect("the prompt record");
        modes.push(
            prompt
                .get("permissionMode")
                .map(|mode| mode.str().to_owned()),
        );
    }
    assert_eq!(modes, [Some("default".into()), Some("acceptEdits".into())]);
}

#[test]
fn environment_recipient_is_scoped_to_one_session_and_rebound_for_its_fork() {
    let profile = Profile::new();
    let parent = profile.answer(
        profile.ws_a(),
        &["-p", "First prompt.", "--output-format", "json"],
        "Parent reply.",
    );
    let parent_id = parent.result()["session_id"].str().to_owned();
    let parent_path = profile.journal(profile.ws_a(), &parent_id);
    let before = fs::read(&parent_path).unwrap();
    let parent_records = records(&parent_path);
    let original = parent_records[0]["recipient"].str();
    let child = profile.answer(
        profile.ws_a(),
        &[
            "--resume",
            &parent_id,
            "--fork-session",
            "-p",
            "Child prompt.",
            "--output-format",
            "json",
        ],
        "Child reply.",
    );
    let child_id = child.result()["session_id"].str().to_owned();
    let child_path = profile.journal(profile.ws_a(), &child_id);
    let child_records = records(&child_path);
    let rebound = child_records[0]["recipient"].str();
    assert_ne!(
        original, rebound,
        "the recipient was linkable across Sessions"
    );
    assert!(original.starts_with("env-v2:") && rebound.starts_with("env-v2:"));
    assert!(child_records
        .iter()
        .all(|record| record["recipient"].str() == rebound));
    assert_eq!(fs::read(&parent_path).unwrap(), before);
    let resume_id = if cfg!(windows) {
        child_id.to_ascii_uppercase()
    } else {
        child_id.clone()
    };
    let continued = profile.answer(
        profile.ws_a(),
        &["--resume", &resume_id, "-p", "Continue child."],
        "Continued.",
    );
    assert_eq!(continued.code(), Some(0), "{}", continued.stderr());
    assert_eq!(
        continued.messages(),
        [
            "user: First prompt.",
            "assistant: Parent reply.",
            "user: Child prompt.",
            "assistant: Child reply.",
            "user: Continue child."
        ]
    );
    let child_contents = fs::read(&child_path).unwrap();
    let key = profile.config().join("session-binding.key");
    assert_eq!(fs::metadata(&key).unwrap().len(), 32);
    fs::write(key, b"malformed key").unwrap();
    let denied = profile.answer(
        profile.ws_a(),
        &["--resume", &child_id, "-p", "Denied."],
        "Unused.",
    );
    assert_eq!(denied.code(), Some(1), "{}", denied.stderr());
    assert!(denied.stderr().contains("requires confirmation"));
    assert!(denied.requests.is_empty());
    assert_eq!(fs::read(&child_path).unwrap(), child_contents);
}

#[test]
#[cfg(windows)]
fn print_history_stays_with_the_saved_account_revision() {
    let profile = Profile::new();
    let mock = profile.mock(&["--reply", "Reply."]);
    let run = |args: &[&str], input: &str| {
        let mut child = profile
            .command(profile.ws_a(), args, &mock)
            .env_remove("ANTHROPIC_API_KEY")
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        Step {
            output,
            requests: vec![],
        }
    };
    let work = "dummy-work-key";
    let personal = "dummy-personal-key";
    for (label, key) in [("work", work), ("personal", personal)] {
        let step = run(&["auth", "login", "anthropic", "--account", label], key);
        assert_eq!(step.code(), Some(0), "{}", step.stderr());
    }
    let first = run(&["-p", "Private.", "--output-format", "json"], "");
    assert_eq!(first.code(), Some(0), "{}", first.stderr());
    let id = first.result()["session_id"].str().to_owned();
    let journal = profile.journal(profile.ws_a(), &id);
    let refuse = |args: &[&str]| {
        let before = journal_text(&journal);
        assert!(!before.contains(work) && !before.contains(personal));
        let step = run(args, "");
        assert_eq!(step.code(), Some(1), "{}", step.stderr());
        assert!(step.stdout().is_empty());
        assert!(step.stderr().contains("anthropic"), "{}", step.stderr());
        assert_eq!(journal_text(&journal), before);
    };
    refuse(&["--resume", &id, "--account", "personal", "-p", "Denied."]);
    let before = journal_text(&journal);
    let changed_endpoint = profile
        .command(profile.ws_a(), &["--resume", &id, "-p", "Denied."], &mock)
        .env_remove("ANTHROPIC_API_KEY")
        .env("ANTHROPIC_BASE_URL", format!("{}/other", mock.base_url()))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(changed_endpoint.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&changed_endpoint.stderr).contains("requires confirmation"));
    assert_eq!(journal_text(&journal), before);
    assert!(run(&["auth", "use", "anthropic", "personal"], "")
        .output
        .status
        .success());
    refuse(&["-c", "-p", "Denied."]);
    refuse(&["-c", "--no-session-persistence", "-p", "Denied."]);
    refuse(&["-c", "--fork-session", "-p", "Denied."]);
    refuse(&[
        "-c",
        "--fork-session",
        "--no-session-persistence",
        "-p",
        "Denied.",
    ]);
    assert!(run(&["auth", "rename", "anthropic", "work", "office"], "")
        .output
        .status
        .success());
    let resume = ["-c", "--account", "office", "-p", "Allowed."];
    let step = run(&resume, "");
    assert_eq!(step.code(), Some(0), "{}", step.stderr());
    assert!(run(
        &[
            "auth",
            "login",
            "anthropic",
            "--account",
            "office",
            "--replace"
        ],
        work
    )
    .output
    .status
    .success());
    refuse(&resume);
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        messages(&requests[1]),
        ["user: Private.", "assistant: Reply.", "user: Allowed."]
    );
}

#[test]
fn print_refuses_unbound_legacy_and_shell_history_before_dispatch() {
    for entrypoint in ["sdk-cli", "cli"] {
        let profile = Profile::new();
        let id = profile.create();
        let journal = profile.journal(profile.ws_a(), &id);
        let mut unbound = String::new();
        for line in journal_text(&journal).lines() {
            let mut record: serde_json::Value = serde_json::from_str(line).unwrap();
            let fields = record.as_object_mut().unwrap();
            fields.remove("crc");
            fields.remove("recipient");
            record["entrypoint"] = entrypoint.into();
            let body = record.to_string();
            unbound.push_str(&format!(
                "{},\"crc\":\"{:08x}\"}}\n",
                &body[..body.len() - 1],
                crc32(body.as_bytes())
            ));
        }
        fs::write(&journal, &unbound).unwrap();
        assert_eq!(records(&journal).len(), 2);
        let step = profile.answer(profile.ws_a(), &["-c", "-p", "Denied."], "Unused.");
        assert_eq!(step.code(), Some(1), "{}", step.stderr());
        assert!(step.stderr().contains("confirmation"));
        assert!(step.stdout().is_empty() && step.requests.is_empty());
        assert_eq!(journal_text(&journal), unbound);
    }
}

/// Settings that let the Bash call run in print mode without a prompt, as the fixture's
/// profile did.
#[cfg(windows)]
fn allow_bash(profile: &Profile) {
    fs::write(
        profile.config().join("settings.json"),
        r#"{"permissions":{"allow":["Bash"]}}"#,
    )
    .unwrap();
}

/// fixtures/sessions/print-killed-action.json step 1: the run is ended with TerminateProcess
/// 1.5 s after the Action's counted effect appears. Returns the Session's ID.
#[cfg(windows)]
fn kill_during_action(profile: &Profile) -> String {
    allow_bash(profile);
    let input = format!(
        "{{\"command\": {}, \"description\": \"Count and wait\"}}",
        quote(COUNT_AND_WAIT)
    );
    let script = profile.dirs.harness().join("tool-use.sse");
    fs::write(
        &script,
        tool_use_script("msg_c06w8_000001", TOOL_USE_ID, "Bash", &input),
    )
    .unwrap();
    let mock = profile.mock(&["--queue-events", &script.to_string_lossy()]);
    let argv = ["-p", "Count and wait.", "--output-format", "json"];
    let mut child = profile
        .command(profile.ws_a(), &argv, &mock)
        .spawn()
        .expect("launch");
    let counter = profile.ws_a().join("counter.txt");
    wait_until(Duration::from_secs(20), "counter.txt", || counter.exists());
    thread::sleep(Duration::from_millis(1500));
    child.kill().expect("end the process with TerminateProcess");
    let output = child.wait_with_output().unwrap();
    assert_eq!(profile.dirs.ssh_log(), "", "git tried ssh");
    assert_eq!(output.stdout, b"", "nothing on stdout before the kill");
    assert_eq!(output.stderr, b"", "nothing on stderr before the kill");
    assert_eq!(mock.finish().len(), 1, "one request before the kill");
    let _ = fs::remove_file(profile.dirs.harness().join("mock.jsonl"));
    let projects = profile.projects();
    let file = projects
        .iter()
        .find(|entry| entry.ends_with(".jsonl"))
        .expect("a journal");
    let name = file.rsplit('/').next().unwrap();
    name.trim_end_matches(".jsonl").to_owned()
}

/// A Session whose Bash call started a background command, its journal keeping the start's
/// object beside the result text (fixtures/background/bg-start-1-print.json, expected.journal),
/// reopens with `--resume` and then with `-c`, and each next request sends the call's result
/// text as the first run sent it.
#[test]
#[cfg(windows)]
fn print_reopens_a_session_whose_bash_call_started_a_background_command() {
    let profile = Profile::new();
    allow_bash(&profile);
    let call = "toolu_bg_000001";
    let input = r#"{"command": "echo BG", "description": "Start it", "run_in_background": true}"#;
    let script = profile.dirs.harness().join("background.sse");
    fs::write(
        &script,
        tool_use_script("msg_bg_000001", call, "Bash", input),
    )
    .unwrap();
    let argv = [
        "-p",
        "Start it.",
        "--output-format",
        "stream-json",
        "--verbose",
    ];
    let step = profile.step(
        profile.ws_a(),
        &argv,
        &["--queue-events", &script.to_string_lossy()],
    );
    assert_eq!(step.code(), Some(0), "stderr: {}", step.stderr());
    let last = Json::parse(step.stdout().lines().last().unwrap());
    let id = last["session_id"].str().to_owned();
    let sent_result = |request: &Json| {
        let body = Json::parse(request["bodyUtf8"].str());
        body["messages"]
            .array()
            .iter()
            .filter(|message| matches!(message["content"], Json::Array(_)))
            .flat_map(|message| message["content"].array().to_vec())
            .find(|block| block.get("tool_use_id").map(Json::str) == Some(call))
            .map(|block| block["content"].str().to_owned())
            .expect("the start's result")
    };
    let sent = sent_result(&step.requests[1]);
    assert!(sent.starts_with("Command running in background with ID: b"));
    let kept = records(&profile.journal(profile.ws_a(), &id))
        .into_iter()
        .find_map(|record| record.get("toolUseResult").cloned())
        .expect("the start's object");
    assert!(sent.contains(kept["backgroundTaskId"].str()));
    assert!(sent.contains(kept["backgroundOutputPath"].str()));
    for argv in [
        &["--resume", &id, "-p", "Next.", "--output-format", "json"][..],
        &["-c", "-p", "Last.", "--output-format", "json"][..],
    ] {
        let step = profile.answer(profile.ws_a(), argv, "Done.");
        step.assert_answered(&id, "Done.");
        assert_eq!(sent_result(&step.requests[0]), sent, "{argv:?}");
    }
}

/// The counted effect's lines.
#[cfg(windows)]
fn counter(profile: &Profile) -> String {
    fs::read_to_string(profile.ws_a().join("counter.txt")).unwrap()
}

/// fixtures/sessions/print-killed-action.json step 1: the reply holding the tool use is durable
/// before the Action runs, and a run killed during the Action leaves no result for it.
#[test]
#[cfg(windows)]
fn print_records_an_actions_start_before_it_runs_and_no_result_when_killed() {
    let profile = Profile::new();
    let id = kill_during_action(&profile);
    assert_eq!(counter(&profile), "started\n");
    let records = records(&profile.journal(profile.ws_a(), &id));
    let summaries: Vec<String> = records.iter().map(record_summary).collect();
    assert_eq!(
        summaries,
        [
            "user: Count and wait.".to_owned(),
            format!("assistant: tool_use {TOOL_USE_ID} Bash"),
        ]
    );
    assert_chain(&records, &id);
    let call = &records[1]["message"]["content"][0];
    assert_eq!(call["input"]["command"].str(), COUNT_AND_WAIT);
}

/// The request history after the reopened killed Action, as the comparator sends it.
#[cfg(windows)]
fn reopened_history() -> Vec<String> {
    vec![
        "user: Count and wait.".to_owned(),
        format!("assistant: tool_use {TOOL_USE_ID} Bash"),
        format!("user: tool_result {TOOL_USE_ID} error=true {UNKNOWN_OUTCOME}"),
        format!("assistant: {NO_RESPONSE}"),
    ]
}

/// fixtures/sessions/print-killed-action.json steps 2 and 3, in both orders: the first run that
/// reopens the Session gives the unanswered Action the unknown outcome and closes its Turn with
/// 'No response requested.', sends both and does not run the Action again; the records before
/// the kill stay unchanged, the repair is written once, and the dead writer's lock is taken over
/// and gone after a clean exit.
#[test]
#[cfg(windows)]
fn print_reopens_a_killed_action_with_its_outcome_unknown_and_never_runs_it_again() {
    for continue_first in [true, false] {
        let profile = Profile::new();
        let id = kill_during_action(&profile);
        let journal = profile.journal(profile.ws_a(), &id);
        let before = journal_text(&journal);
        let lock = profile.project(profile.ws_a()).join(format!("{id}.lock"));
        assert!(lock.exists(), "the killed writer's lock is left behind");
        let by_id = ["--resume", id.as_str()];
        let (second, third): (&[&str], &[&str]) = match continue_first {
            true => (&["-c"], &by_id),
            false => (&by_id, &["-c"]),
        };

        let argv = [second, &["-p", "Next prompt.", "--output-format", "json"]].concat();
        let step = profile.answer(profile.ws_a(), &argv, "Reply two.");
        step.assert_answered(&id, "Reply two.");
        let mut history = reopened_history();
        history.push("user: Next prompt.".into());
        assert_eq!(step.messages(), history, "continue first: {continue_first}");
        let body = Json::parse(step.requests[0]["bodyUtf8"].str());
        // The environment message follows the first prompt (ADR 0044).
        assert_eq!(
            body["messages"][3]["content"][0].to_text(),
            format!(
                r#"{{"type":"tool_result","content":{},"is_error":true,"tool_use_id":"{TOOL_USE_ID}"}}"#,
                quote(UNKNOWN_OUTCOME)
            )
        );
        assert_eq!(
            counter(&profile),
            "started\n",
            "the Action did not run again"
        );
        assert!(!lock.exists(), "a clean exit removes the lock");
        let after = journal_text(&journal);
        assert!(
            after.starts_with(&before),
            "the records before the kill are kept"
        );
        let records = records(&journal);
        let summaries: Vec<String> = records.iter().map(record_summary).collect();
        assert_eq!(
            summaries[2..],
            [
                format!("user: tool_result {TOOL_USE_ID} unknown {UNKNOWN_OUTCOME}"),
                format!("assistant (synthetic): {NO_RESPONSE}"),
                "user: Next prompt.".to_owned(),
                "assistant: Reply two.".to_owned(),
            ]
        );
        assert_chain(&records, &id);

        let argv = [third, &["-p", "Third prompt.", "--output-format", "json"]].concat();
        let step = profile.answer(profile.ws_a(), &argv, "Reply three.");
        step.assert_answered(&id, "Reply three.");
        history.extend(["assistant: Reply two.".into(), "user: Third prompt.".into()]);
        assert_eq!(step.messages(), history);
        assert_eq!(counter(&profile), "started\n");
        let records = self::records(&journal);
        let summaries: Vec<String> = records.iter().map(record_summary).collect();
        assert_eq!(
            summaries[6..],
            ["user: Third prompt.", "assistant: Reply three."],
            "no new synthetic record"
        );
        assert_chain(&records, &id);
    }
}

/// A run killed while its reply is held, before any reply record: the next run takes over the
/// dead writer's lock and closes the unanswered Turn once (ADR 0010's takeover after the owner is
/// verified dead).
#[test]
fn print_takes_over_a_session_whose_writer_died() {
    let profile = Profile::new();
    let id = profile.create();
    let mock = profile.mock(&["--manual-ticks"]);
    let argv = ["-c", "-p", "Held prompt.", "--output-format", "json"];
    let mut held = profile
        .command(profile.ws_a(), &argv, &mock)
        .spawn()
        .unwrap();
    wait_until(Duration::from_secs(20), "the held request", || {
        mock.log()
            .iter()
            .any(|record| record["type"].str() == "request")
    });
    held.kill().unwrap();
    let _ = held.wait();
    drop(mock);
    let _ = fs::remove_file(profile.dirs.harness().join("mock.jsonl"));

    let step = profile.answer(
        profile.ws_a(),
        &[
            "--resume",
            &id,
            "-p",
            "After the kill.",
            "--output-format",
            "json",
        ],
        "Reply three.",
    );
    step.assert_answered(&id, "Reply three.");
    assert_eq!(
        step.messages(),
        [
            "user: First prompt.".to_owned(),
            "assistant: Reply one.".to_owned(),
            "user: Held prompt.".to_owned(),
            format!("assistant: {NO_RESPONSE}"),
            "user: After the kill.".to_owned(),
        ]
    );
    let journal = profile.journal(profile.ws_a(), &id);
    let records = records(&journal);
    let summaries: Vec<String> = records.iter().map(record_summary).collect();
    assert_eq!(
        summaries,
        [
            "user: First prompt.".to_owned(),
            "assistant: Reply one.".to_owned(),
            "user: Held prompt.".to_owned(),
            format!("assistant (synthetic): {NO_RESPONSE}"),
            "user: After the kill.".to_owned(),
            "assistant: Reply three.".to_owned(),
        ]
    );
    assert_chain(&records, &id);
    let key = project_key(profile.ws_a());
    assert_eq!(
        profile.projects(),
        [format!("{key}/"), format!("{key}/{id}.jsonl")],
        "no lock is left after a clean exit"
    );
}

/// fixtures/sessions/print-torn-record.json: a journal whose reply record was cut with no LF,
/// with or without a garbage tail, while no Ryuzi ran. Both orders find the Session; the torn
/// reply is not sent and a synthetic reply closes its Turn, with the prompt as its parent; the
/// torn bytes stay, an LF ends them before the next record, and the third run adds no synthetic
/// record.
#[test]
fn print_reopens_a_torn_last_record_as_the_comparator_does() {
    for garbage in [false, true] {
        for continue_first in [true, false] {
            let case = format!("garbage {garbage}, continue first {continue_first}");
            let profile = Profile::new();
            let id = profile.create();
            let journal = profile.journal(profile.ws_a(), &id);
            let text = journal_text(&journal);
            let lines: Vec<&str> = text.lines().collect();
            assert_eq!(lines.len(), 2, "{case}");
            let reply = lines[1];
            let mut torn = format!("{}\n", lines[0]).into_bytes();
            torn.extend_from_slice(&reply.as_bytes()[..reply.len() / 2]);
            if garbage {
                torn.extend_from_slice(&[0u8; 32]);
                torn.extend_from_slice(b"#garbage tail, not JSON#");
            }
            fs::write(&journal, &torn).unwrap();

            let by_id = ["--resume", id.as_str()];
            let (second, third): (&[&str], &[&str]) = match continue_first {
                true => (&["-c"], &by_id),
                false => (&by_id, &["-c"]),
            };
            let argv = [second, &["-p", "Second prompt.", "--output-format", "json"]].concat();
            let step = profile.answer(profile.ws_a(), &argv, "Reply two.");
            step.assert_answered(&id, "Reply two.");
            let mut history = vec![
                "user: First prompt.".to_owned(),
                format!("assistant: {NO_RESPONSE}"),
                "user: Second prompt.".to_owned(),
            ];
            assert_eq!(step.messages(), history, "{case}");
            let bytes = fs::read(&journal).unwrap();
            assert!(bytes.starts_with(&torn), "{case}: the torn bytes are kept");
            assert_eq!(bytes[torn.len()], b'\n', "{case}: an LF ends the torn line");
            let appended = String::from_utf8(bytes[torn.len() + 1..].to_vec()).unwrap();
            let records: Vec<Json> = appended
                .lines()
                .map(|line| checked(line).expect("a valid appended record"))
                .collect();
            let summaries: Vec<String> = records.iter().map(record_summary).collect();
            assert_eq!(
                summaries,
                [
                    format!("assistant (synthetic): {NO_RESPONSE}"),
                    "user: Second prompt.".to_owned(),
                    "assistant: Reply two.".to_owned(),
                ],
                "{case}"
            );
            let prompt = checked(lines[0]).unwrap();
            assert_eq!(
                records[0]["parentUuid"].str(),
                prompt["uuid"].str(),
                "{case}: the synthetic reply follows the last whole record"
            );

            let argv = [third, &["-p", "Third prompt.", "--output-format", "json"]].concat();
            let step = profile.answer(profile.ws_a(), &argv, "Reply three.");
            step.assert_answered(&id, "Reply three.");
            history.extend(["assistant: Reply two.".into(), "user: Third prompt.".into()]);
            assert_eq!(step.messages(), history, "{case}");
            let bytes = fs::read(&journal).unwrap();
            assert!(
                bytes.starts_with(&torn),
                "{case}: the torn line is unchanged"
            );
            let appended = String::from_utf8(bytes[torn.len() + 1..].to_vec()).unwrap();
            let summaries: Vec<String> = appended
                .lines()
                .map(|line| record_summary(&checked(line).unwrap()))
                .collect();
            assert_eq!(
                summaries[3..],
                ["user: Third prompt.", "assistant: Reply three."],
                "{case}"
            );
            let key = project_key(profile.ws_a());
            assert_eq!(
                profile.projects(),
                [format!("{key}/"), format!("{key}/{id}.jsonl")],
                "{case}: no backup, lock or side file"
            );
        }
    }
}

/// fixtures/sessions/print-concurrent-writers.json, as a deliberate difference (ADR 0010, part
/// 4): while one run owns the Session mid-Turn, a second `--resume` or `-c` run sends nothing,
/// appends nothing and exits 1 naming the Session and its owner. The owner finishes alone, and
/// the next `-c` sends one linear history.
#[test]
fn print_refuses_a_second_writer_while_the_first_owns_the_session() {
    for by_id in [true, false] {
        let profile = Profile::new();
        let id = profile.create();
        let open: Vec<&str> = match by_id {
            true => vec!["--resume", &id],
            false => vec!["-c"],
        };
        let mock = profile.mock(&["--manual-ticks"]);
        let argv = [&open[..], &["-p", "Prompt A.", "--output-format", "json"]].concat();
        let mut first = profile
            .command(profile.ws_a(), &argv, &mock)
            .spawn()
            .unwrap();
        wait_until(Duration::from_secs(20), "the first request", || {
            mock.log()
                .iter()
                .any(|record| record["type"].str() == "request")
        });
        let journal = profile.journal(profile.ws_a(), &id);
        let owned = fs::read(&journal).unwrap();

        let argv = [&open[..], &["-p", "Prompt B.", "--output-format", "json"]].concat();
        let mut second = profile
            .command(profile.ws_a(), &argv, &mock)
            .spawn()
            .unwrap();
        let refused = wait_within(&mut second, Duration::from_secs(20));
        assert_eq!(refused.status.code(), Some(1), "by id: {by_id}");
        assert_eq!(refused.stdout, b"");
        assert_eq!(
            String::from_utf8_lossy(&refused.stderr),
            format!(
                "Error: Session {id} is open in another Ryuzi process ({}). Wait for it to \
                 finish, or continue in that process.\n",
                first.id()
            )
        );
        assert_eq!(fs::read(&journal).unwrap(), owned, "nothing appended");

        mock.tick(100);
        let output = wait_within(&mut first, Duration::from_secs(20));
        assert_eq!(output.status.code(), Some(0));
        let requests = mock.finish();
        let _ = fs::remove_file(profile.dirs.harness().join("mock.jsonl"));
        assert_eq!(requests.len(), 1, "the refused run sent nothing");
        assert_eq!(
            messages(&requests[0]),
            [
                "user: First prompt.",
                "assistant: Reply one.",
                "user: Prompt A."
            ]
        );

        let step = profile.answer(
            profile.ws_a(),
            &["-c", "-p", "After both.", "--output-format", "json"],
            "Reply three.",
        );
        step.assert_answered(&id, "Reply three.");
        assert_eq!(
            step.messages(),
            [
                "user: First prompt.",
                "assistant: Reply one.",
                "user: Prompt A.",
                "assistant: Mock reply.",
                "user: After both.",
            ]
        );
        let records = records(&journal);
        assert_chain(&records, &id);
        assert!(records
            .iter()
            .all(|record| !record.to_text().contains("Prompt B.")));
    }
}

/// fixtures/sessions/print-continue.json: `-c` continues the working directory's newest Session
/// in place with the full history; in a workspace with none it silently starts a new one; a
/// later `-c` in the first workspace continues its own Session, and the other stays unchanged.
#[test]
fn print_continues_the_working_directorys_newest_session() {
    let profile = Profile::new();
    let s1 = profile.create();
    let journal_a = profile.journal(profile.ws_a(), &s1);

    let step = profile.answer(
        profile.ws_a(),
        &["-c", "-p", "Second prompt.", "--output-format", "json"],
        "Reply two.",
    );
    step.assert_answered(&s1, "Reply two.");
    assert_eq!(
        step.messages(),
        [
            "user: First prompt.",
            "assistant: Reply one.",
            "user: Second prompt."
        ]
    );
    let summaries: Vec<String> = records(&journal_a).iter().map(record_summary).collect();
    assert_eq!(
        summaries[2..],
        ["user: Second prompt.", "assistant: Reply two."]
    );

    let step = profile.answer(
        &profile.ws_b,
        &["-c", "-p", "Third prompt.", "--output-format", "json"],
        "Reply three.",
    );
    let s2 = step.result()["session_id"].str().to_owned();
    assert_ne!(s2, s1);
    assert!(is_uuid_v4(&s2));
    step.assert_answered(&s2, "Reply three.");
    assert_eq!(step.messages(), ["user: Third prompt."]);
    let a_before = fs::read(&journal_a).unwrap();
    let journal_b = profile.journal(&profile.ws_b, &s2);
    let summaries: Vec<String> = records(&journal_b).iter().map(record_summary).collect();
    assert_eq!(
        summaries,
        ["user: Third prompt.", "assistant: Reply three."]
    );

    let step = profile.answer(
        profile.ws_a(),
        &["-c", "-p", "Fourth prompt.", "--output-format", "json"],
        "Reply four.",
    );
    step.assert_answered(&s1, "Reply four.");
    assert_eq!(
        step.messages(),
        [
            "user: First prompt.",
            "assistant: Reply one.",
            "user: Second prompt.",
            "assistant: Reply two.",
            "user: Fourth prompt.",
        ]
    );
    let b_after = records(&journal_b);
    assert_eq!(b_after.len(), 2, "S2 unchanged");
    assert!(fs::read(&journal_a).unwrap().starts_with(&a_before));
    let records = records(&journal_a);
    assert_eq!(records.len(), 6);
    assert_chain(&records, &s1);
    let key_a = project_key(profile.ws_a());
    let key_b = project_key(&profile.ws_b);
    let mut expected = vec![
        format!("{key_a}/"),
        format!("{key_a}/{s1}.jsonl"),
        format!("{key_b}/"),
        format!("{key_b}/{s2}.jsonl"),
    ];
    expected.sort();
    assert_eq!(profile.projects(), expected);
}

/// fixtures/sessions/print-resume.json: `--resume <id>` continues that Session from any
/// workspace, appending to its original journal; an unknown UUID and a value that is not a UUID
/// are refused with one stderr line, exit 1 and empty stdout, also with JSON output, before any
/// request and without a file change; the same holds in a fresh profile.
#[test]
fn print_resumes_a_session_by_id_from_any_workspace_and_refuses_unknown_values() {
    let profile = Profile::new();
    let s1 = profile.create();
    let journal = profile.journal(profile.ws_a(), &s1);
    let step = profile.answer(
        profile.ws_a(),
        &[
            "--resume",
            &s1,
            "-p",
            "Second prompt.",
            "--output-format",
            "json",
        ],
        "Reply two.",
    );
    step.assert_answered(&s1, "Reply two.");
    assert_eq!(
        step.messages(),
        [
            "user: First prompt.",
            "assistant: Reply one.",
            "user: Second prompt."
        ]
    );

    let unknown = "0f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3b";
    let refusals: [(&[&str], String); 4] = [
        (
            &["--resume", unknown, "-p", "Third prompt."],
            format!("No conversation found with session ID: {unknown}\n"),
        ),
        (
            &[
                "--resume",
                unknown,
                "-p",
                "Third prompt.",
                "--output-format",
                "json",
            ],
            format!("No conversation found with session ID: {unknown}\n"),
        ),
        (
            &["--resume", "not-a-session", "-p", "Third prompt."],
            not_a_session("not-a-session"),
        ),
        (
            &[
                "--resume",
                "not-a-session",
                "-p",
                "Third prompt.",
                "--output-format",
                "json",
            ],
            not_a_session("not-a-session"),
        ),
    ];
    let before = profile.projects();
    let bytes = fs::read(&journal).unwrap();
    for (argv, stderr) in &refusals {
        let step = profile.answer(profile.ws_a(), argv, "Unused reply.");
        assert_eq!(step.code(), Some(1), "{argv:?}");
        assert_eq!(step.stdout(), "", "{argv:?}");
        assert_eq!(step.stderr(), *stderr, "{argv:?}");
        assert!(step.requests.is_empty(), "{argv:?}");
        assert_eq!(profile.projects(), before, "{argv:?}");
        assert_eq!(fs::read(&journal).unwrap(), bytes, "{argv:?}");
    }

    let step = profile.answer(
        &profile.ws_b,
        &[
            "--resume",
            &s1,
            "-p",
            "Fifth prompt.",
            "--output-format",
            "json",
        ],
        "Reply five.",
    );
    step.assert_answered(&s1, "Reply five.");
    assert_eq!(
        step.messages(),
        [
            "user: First prompt.",
            "assistant: Reply one.",
            "user: Second prompt.",
            "assistant: Reply two.",
            "user: Fifth prompt.",
        ]
    );
    let records = records(&journal);
    let summaries: Vec<String> = records.iter().map(record_summary).collect();
    assert_eq!(
        summaries[4..],
        ["user: Fifth prompt.", "assistant: Reply five."]
    );
    assert_eq!(records[4]["cwd"].str(), profile.ws_b.to_string_lossy());
    assert_chain(&records, &s1);
    assert!(
        !profile.project(&profile.ws_b).exists(),
        "no journal under ws-b's key"
    );

    for (argv, stderr) in [
        (
            vec!["--resume", unknown, "-p", "First prompt."],
            format!("No conversation found with session ID: {unknown}\n"),
        ),
        (
            vec!["--resume", "not-a-session", "-p", "First prompt."],
            not_a_session("not-a-session"),
        ),
    ] {
        let fresh = Profile::new();
        let step = fresh.answer(fresh.ws_a(), &argv, "Unused reply.");
        assert_eq!(step.code(), Some(1), "{argv:?}");
        assert_eq!(step.stdout(), "");
        assert_eq!(step.stderr(), stderr);
        assert!(step.requests.is_empty());
        assert!(fresh.dirs.entries("config").is_empty(), "{argv:?}");
        assert!(fresh.dirs.entries("workspace").is_empty());
    }
}

/// The refusal of a `--resume` value that is neither a UUID nor a session title, with Ryuzi's
/// command name (ADR 0001).
fn not_a_session(value: &str) -> String {
    format!(
        "Error: --resume requires a valid session ID or session title when used with --print. \
         Usage: ryuzi -p --resume <session-id|title>. Provided value \"{value}\" is not a UUID \
         and does not match any session title.\n"
    )
}

// Named Sessions, an ID chosen at launch, a run that keeps nothing, and the Model each Turn
// was sent to (fixtures/sessions/print-session-id.json, print-no-persistence.json,
// print-resume-by-title.json; ADR 0008, ADR 0036).

impl Profile {
    /// Every journal the profile holds, as `{projectKey}/{name}`, in name order.
    fn journals(&self) -> Vec<String> {
        let mut found = Vec::new();
        let Ok(projects) = fs::read_dir(self.config().join("projects")) else {
            return found;
        };
        for project in projects.flatten() {
            let Ok(files) = fs::read_dir(project.path()) else {
                continue;
            };
            for file in files.flatten() {
                let name = file.file_name().to_string_lossy().into_owned();
                if name.ends_with(".jsonl") {
                    found.push(format!("{}/{name}", project.file_name().to_string_lossy()));
                }
            }
        }
        found.sort();
        found
    }
}

/// Asserts a refusal: exit 1, nothing on stdout, `stderr` and no request.
fn assert_refused(step: &Step, stderr: &str) {
    assert_eq!(step.code(), Some(1), "stderr: {}", step.stderr());
    assert_eq!(step.stdout(), "");
    assert_eq!(step.stderr(), stderr);
    assert!(step.requests.is_empty(), "a request was sent");
}

/// Fixtures print-fork and print-session-id: a chosen fork and a fork of that fork copy the
/// message chain, retaining the request's original Session, and leave both parents intact.
#[test]
fn print_forks_keep_the_original_request_ancestry() {
    let profile = Profile::new();
    let parent = profile.create();
    let parent_file = profile.journal(profile.ws_a(), &parent);
    let before = fs::read(&parent_file).unwrap();
    let child = "7d8e9f0a-1b2c-4d3e-8f4a-5b6c7d8e9f0a";
    let step = profile.answer(
        profile.ws_a(),
        &[
            "--resume",
            &parent,
            "--fork-session",
            "--session-id",
            child,
            "-p",
            "Second prompt.",
            "--output-format",
            "json",
        ],
        "Reply two.",
    );
    step.assert_answered(child, "Reply two.");
    assert_eq!(
        step.messages(),
        [
            "user: First prompt.",
            "assistant: Reply one.",
            "user: Second prompt."
        ]
    );

    let child_file = profile.journal(profile.ws_a(), child);
    let child_records = records(&child_file);
    assert_chain(&child_records, child);
    for (copy, original) in child_records.iter().zip(records(&parent_file)) {
        for field in ["uuid", "parentUuid", "timestamp", "type", "message"] {
            assert_eq!(copy[field], original[field], "{field}");
        }
        match copy["type"].str() {
            "user" => {
                assert!(is_uuid_v4(copy["promptId"].str()));
                assert_eq!(copy["promptId"], child_records[2]["promptId"]);
            }
            "assistant" => assert_eq!(copy["requestSessionId"].str(), parent),
            _ => assert!(copy.get("requestSessionId").is_none()),
        }
    }
    let child_before = fs::read(&child_file).unwrap();
    let continued = profile.answer(
        profile.ws_a(),
        &[
            "-c",
            "--no-session-persistence",
            "-p",
            "Continue newest.",
            "--output-format",
            "json",
        ],
        "Continued.",
    );
    continued.assert_answered(child, "Continued.");
    assert_eq!(
        continued.messages(),
        [
            "user: First prompt.",
            "assistant: Reply one.",
            "user: Second prompt.",
            "assistant: Reply two.",
            "user: Continue newest."
        ]
    );
    assert_eq!(fs::read(&child_file).unwrap(), child_before);
    let step = profile.answer(
        profile.ws_a(),
        &[
            "-c",
            "--fork-session",
            "-p",
            "Third prompt.",
            "--output-format",
            "json",
        ],
        "Reply three.",
    );
    assert_eq!(step.code(), Some(0), "stderr: {}", step.stderr());
    let grandchild = step.result()["session_id"].str().to_owned();
    assert!(is_uuid_v4(&grandchild));
    assert_ne!(grandchild, parent);
    assert_ne!(grandchild, child);
    let grandchild_records = records(&profile.journal(profile.ws_a(), &grandchild));
    assert_chain(&grandchild_records, &grandchild);
    let requests: Vec<_> = grandchild_records
        .iter()
        .filter(|record| record["type"].str() == "assistant")
        .map(|record| record.get("requestSessionId").map(Json::str))
        .collect();
    assert_eq!(requests, [Some(parent.as_str()), Some(child), None]);
    assert_eq!(fs::read(&parent_file).unwrap(), before);
    assert_eq!(fs::read(&child_file).unwrap(), child_before);

    let refusal = profile.answer(
        profile.ws_a(),
        &[
            "--resume",
            &parent,
            "--fork-session",
            "--session-id",
            child,
            "-p",
            "A prompt.",
        ],
        "Unused.",
    );
    assert_refused(
        &refusal,
        &format!("Error: Session ID {child} is already in use.\n"),
    );
    assert_eq!(fs::read(&child_file).unwrap(), child_before);

    let refusal = profile.answer(
        &profile.ws_b,
        &["--resume", &parent, "--fork-session", "-p", "A prompt."],
        "Unused.",
    );
    assert_refused(
        &refusal,
        &format!("Error: Session {parent} is in another workspace. Run the fork there.\n"),
    );
    assert!(!profile.project(&profile.ws_b).exists());
    assert_eq!(fs::read(&parent_file).unwrap(), before);
}

#[test]
fn print_fork_without_a_source_starts_a_new_session() {
    let profile = Profile::new();
    let parent = profile.create();
    let parent_file = profile.journal(profile.ws_a(), &parent);
    let before = fs::read(&parent_file).unwrap();
    let chosen = "7d8e9f0a-1b2c-4d3e-8f4a-5b6c7d8e9f0a";
    for (flags, chosen_id) in [
        (&["--fork-session"][..], None),
        (
            &["--fork-session", "--session-id", chosen][..],
            Some(chosen),
        ),
    ] {
        let mut args = flags.to_vec();
        args.extend(["-p", "Fresh prompt.", "--output-format", "json"]);
        let step = profile.answer(profile.ws_a(), &args, "Fresh reply.");
        assert_eq!(step.code(), Some(0), "{}", step.stderr());
        let id = step.result()["session_id"].str().to_owned();
        assert!(is_uuid_v4(&id));
        assert_ne!(id, parent);
        if let Some(chosen_id) = chosen_id {
            assert_eq!(id, chosen_id);
        }
        step.assert_answered(&id, "Fresh reply.");
        assert_eq!(step.messages(), ["user: Fresh prompt."]);
        let fresh = records(&profile.journal(profile.ws_a(), &id));
        assert_chain(&fresh, &id);
        assert!(fresh
            .iter()
            .all(|row| row.get("requestSessionId").is_none()));
    }
    assert_eq!(fs::read(parent_file).unwrap(), before);
}

/// fixtures/sessions/print-session-id.json steps 1-4, 6 and 7, and its fresh-profile negatives:
/// `--session-id` names the new Session, its journal and every record; an ID the working
/// directory's project already holds, a value that is not a UUID, and `--session-id` with `-c` or
/// `--resume` are refused before any request; another workspace accepts the same ID, and an
/// uppercase ID is kept as given. Step 5 needs `--fork-session`.
#[test]
fn print_session_id_names_the_new_session_and_is_refused_when_taken_or_invalid() {
    let profile = Profile::new();
    let u = "3b9c2f4e-8a1d-4c6b-9e7f-1a2b3c4d5e6f";
    let v = "7d8e9f0a-1b2c-4d3e-8f4a-5b6c7d8e9f0a";
    let upper = "C1D2E3F4-A5B6-4C7D-8E9F-0A1B2C3D4E5F";
    let json = ["--output-format", "json"];
    let argv = |head: &[&'static str], prompt: &'static str| -> Vec<&'static str> {
        let mut argv = head.to_vec();
        argv.extend(["-p", prompt]);
        argv.extend(json);
        argv
    };
    let step = profile.answer(
        profile.ws_a(),
        &argv(&["--session-id", u], "First prompt."),
        "Reply one.",
    );
    step.assert_answered(u, "Reply one.");
    let journal = profile.journal(profile.ws_a(), u);
    let kept = records(&journal);
    assert_chain(&kept, u);
    let before = fs::read(&journal).unwrap();

    let in_use = format!("Error: Session ID {u} is already in use.\n");
    let step = profile.answer(
        profile.ws_a(),
        &argv(&["--session-id", u], "Second prompt."),
        "Unused.",
    );
    assert_refused(&step, &in_use);
    let invalid = "Error: Invalid session ID. Must be a valid UUID.\n";
    let step = profile.answer(
        profile.ws_a(),
        &argv(&["--session-id", "not-a-uuid"], "Second prompt."),
        "Unused.",
    );
    assert_refused(&step, invalid);
    let fork = "Error: --session-id with --continue or --resume also needs --fork-session.\n";
    let step = profile.answer(
        profile.ws_a(),
        &argv(&["--session-id", v, "--resume", u], "Second prompt."),
        "Unused.",
    );
    assert_refused(&step, fork);
    assert_eq!(fs::read(&journal).unwrap(), before, "the journal changed");

    let step = profile.answer(
        &profile.ws_b,
        &argv(&["--session-id", u], "Fourth prompt."),
        "Reply four.",
    );
    step.assert_answered(u, "Reply four.");
    assert_eq!(
        step.messages(),
        ["user: Fourth prompt."],
        "no history from ws-a"
    );
    assert_eq!(
        fs::read(&journal).unwrap(),
        before,
        "ws-a's journal changed"
    );
    assert!(profile.journal(&profile.ws_b, u).is_file());

    let step = profile.answer(
        profile.ws_a(),
        &argv(&["--session-id", upper], "Fifth prompt."),
        "Reply five.",
    );
    step.assert_answered(upper, "Reply five.");
    let key_a = project_key(profile.ws_a());
    assert!(
        profile
            .journals()
            .contains(&format!("{key_a}/{upper}.jsonl")),
        "{:?}",
        profile.journals()
    );
    assert_chain(&records(&profile.journal(profile.ws_a(), upper)), upper);

    for (head, stderr) in [
        (vec!["--session-id", "not-a-uuid"], invalid),
        (vec!["--session-id", u, "-c"], fork),
    ] {
        let fresh = Profile::new();
        let mut argv = head.clone();
        argv.extend(["-p", "First prompt."]);
        let step = fresh.answer(fresh.ws_a(), &argv, "Unused.");
        assert_refused(&step, stderr);
        assert!(fresh.journals().is_empty(), "{head:?}");
    }
}

/// fixtures/sessions/print-no-persistence.json: `--no-session-persistence` reports a fresh
/// Session ID and keeps no journal, so a later `-c` starts a new Session; with `-c` it reads the
/// saved Session and writes nothing to it, so the next `-c` does not see that Turn.
#[test]
fn print_without_persistence_reports_an_id_and_keeps_nothing() {
    let profile = Profile::new();
    let json = ["--output-format", "json"];
    let run = |head: &[&str], prompt: &str, reply: &str| {
        let mut argv = head.to_vec();
        argv.extend(["-p", prompt]);
        argv.extend(json);
        profile.answer(profile.ws_a(), &argv, reply)
    };
    let step = run(&["--no-session-persistence"], "First prompt.", "Reply one.");
    let s1 = step.result()["session_id"].str().to_owned();
    step.assert_answered(&s1, "Reply one.");
    assert!(is_uuid_v4(&s1), "{s1}");
    assert!(profile.journals().is_empty(), "{:?}", profile.journals());

    let step = run(&["-c"], "Second prompt.", "Reply two.");
    let s2 = step.result()["session_id"].str().to_owned();
    step.assert_answered(&s2, "Reply two.");
    assert_ne!(s2, s1, "nothing was kept to continue");
    assert_eq!(step.messages(), ["user: Second prompt."]);
    let journal = profile.journal(profile.ws_a(), &s2);
    let before = fs::read(&journal).unwrap();

    let step = run(
        &["--no-session-persistence", "-c"],
        "Third prompt.",
        "Reply three.",
    );
    step.assert_answered(&s2, "Reply three.");
    assert_eq!(
        step.messages(),
        [
            "user: Second prompt.",
            "assistant: Reply two.",
            "user: Third prompt."
        ]
    );
    assert_eq!(fs::read(&journal).unwrap(), before, "the Turn was written");
    assert!(!journal.with_extension("lock").exists(), "a lock was left");

    let step = run(&["-c"], "Fourth prompt.", "Reply four.");
    step.assert_answered(&s2, "Reply four.");
    assert_eq!(
        step.messages(),
        [
            "user: Second prompt.",
            "assistant: Reply two.",
            "user: Fourth prompt."
        ],
        "the unsaved Turn is missing"
    );
    let key_a = project_key(profile.ws_a());
    assert_eq!(profile.journals(), [format!("{key_a}/{s2}.jsonl")]);
}

/// The refusal of print `--resume` without a value (fixtures/sessions/print-resume-by-title.json
/// steps 10 and 11), with Ryuzi's command name.
const RESUME_NEEDS_VALUE: &str = "Error: --resume requires a valid session ID or session title \
                                  when used with --print. Usage: ryuzi -p --resume \
                                  <session-id|title>\n";

/// fixtures/sessions/print-resume-by-title.json: `--name` titles a print Session; `--resume`
/// finds a title in the working directory's project as a whole, ignoring case and surrounding
/// spaces; several matches are listed newest first with their modification times; a part of a
/// title, a title from another workspace and `--resume` without a value are refused before any
/// request.
#[test]
fn print_resumes_a_session_by_its_whole_title_in_the_project() {
    let profile = Profile::new();
    let json = ["--output-format", "json"];
    let named = |prompt: &str, title: &str, reply: &str| {
        let mut argv = vec!["-p", prompt, "--name", title];
        argv.extend(json);
        let step = profile.answer(profile.ws_a(), &argv, reply);
        assert_eq!(step.code(), Some(0), "stderr: {}", step.stderr());
        step.result()["session_id"].str().to_owned()
    };
    let s1 = named("First prompt.", "Alpha title", "Reply one.");
    let s2 = named("Second prompt.", "Shared title", "Reply two.");
    thread::sleep(Duration::from_millis(50));
    let s3 = named("Third prompt.", "Shared title", "Reply three.");
    let titled = records(&profile.journal(profile.ws_a(), &s1));
    assert_chain(&titled, &s1);
    assert!(
        titled.iter().any(|record| record
            .get("title")
            .is_some_and(|t| t.str() == "Alpha title")),
        "no title record"
    );

    let mut history = vec![
        "user: First prompt.".to_owned(),
        "assistant: Reply one.".to_owned(),
    ];
    for (value, prompt, reply) in [
        ("Alpha title", "Fourth prompt.", "Reply four."),
        ("ALPHA title", "Fifth prompt.", "Reply five."),
        ("  Alpha title  ", "Sixth prompt.", "Reply six."),
    ] {
        let mut argv = vec!["--resume", value, "-p", prompt];
        argv.extend(json);
        let step = profile.answer(profile.ws_a(), &argv, reply);
        step.assert_answered(&s1, reply);
        let mut expected = history.clone();
        expected.push(format!("user: {prompt}"));
        let messages = step.messages();
        assert_eq!(
            messages.iter().filter(|m| !m.contains(NO_RESPONSE)).count(),
            expected.len(),
            "{value:?}: {messages:?}"
        );
        assert_eq!(messages.last(), expected.last(), "{value:?}");
        history.extend([format!("user: {prompt}"), format!("assistant: {reply}")]);
    }

    let before: Vec<Vec<u8>> = [&s1, &s2, &s3]
        .iter()
        .map(|id| fs::read(profile.journal(profile.ws_a(), id)).unwrap())
        .collect();
    let step = profile.answer(
        profile.ws_a(),
        &["--resume", "Alpha", "-p", "Seventh prompt."],
        "Unused.",
    );
    assert_refused(&step, &not_a_session("Alpha"));
    let mut argv = vec!["--resume", "Shared title", "-p", "Seventh prompt."];
    argv.extend(json);
    let step = profile.answer(profile.ws_a(), &argv, "Unused.");
    assert_eq!(step.code(), Some(1));
    assert_eq!(step.stdout(), "");
    assert!(step.requests.is_empty());
    let stderr = step.stderr();
    let lines: Vec<&str> = stderr.lines().collect();
    assert_eq!(
        lines[0],
        "Error: --resume \"Shared title\" matches 2 sessions. Pass one of these session IDs to \
         disambiguate:"
    );
    assert_eq!(lines.len(), 3, "{stderr}");
    assert!(stderr.ends_with(")\n"));
    let listed: Vec<(&str, &str)> = lines[1..]
        .iter()
        .map(|line| {
            let line = line.strip_prefix("  ").expect("two spaces");
            let (id, modified) = line.split_once("  (modified ").expect("its time");
            (id, modified.strip_suffix(')').expect("a parenthesis"))
        })
        .collect();
    assert_eq!([listed[0].0, listed[1].0], [s3.as_str(), s2.as_str()]);
    for (_, modified) in &listed {
        let bytes = modified.as_bytes();
        assert_eq!(bytes.len(), 24, "{modified}");
        assert!(modified.ends_with('Z') && bytes[10] == b'T' && bytes[19] == b'.');
    }
    assert!(listed[0].1 >= listed[1].1, "newest first");

    for argv in [
        vec!["-p", "Eighth prompt.", "--resume"],
        vec!["--resume", "-p", "Ninth prompt."],
    ] {
        let step = profile.answer(profile.ws_a(), &argv, "Unused.");
        assert_refused(&step, RESUME_NEEDS_VALUE);
    }
    let step = profile.answer(
        &profile.ws_b,
        &["--resume", "Alpha title", "-p", "Tenth prompt."],
        "Unused.",
    );
    assert_refused(&step, &not_a_session("Alpha title"));
    let after: Vec<Vec<u8>> = [&s1, &s2, &s3]
        .iter()
        .map(|id| fs::read(profile.journal(profile.ws_a(), id)).unwrap())
        .collect();
    assert!(before == after, "a refusal changed a journal");
}

/// Restoration over settings is read in chunk-rh5zq3bb.js (u$t, X, f$t), not measured.
#[test]
fn print_reopens_with_the_recorded_model_before_settings() {
    let profile = Profile::new();
    let id = profile.create();
    fs::write(
        profile.config().join("settings.json"),
        r#"{"model":"anthropic::saved"}"#,
    )
    .unwrap();
    for args in [
        &["--resume", &id, "-p", "Second."][..],
        &["-c", "-p", "Third."],
    ] {
        let step = profile.step_with(profile.ws_a(), args, &["--reply", "Reply."], |command| {
            command.env_remove("ANTHROPIC_MODEL");
        });
        assert_eq!(step.code(), Some(0), "{}", step.stderr());
        assert_eq!(step.requests.len(), 1);
        assert_eq!(
            Json::parse(step.requests[0]["bodyUtf8"].str())["model"].str(),
            MODEL
        );
    }
}

/// A Turn's prompt record names the Provider-qualified Model it was sent to, and a print run
/// whose Model's Provider is not the one the reopened Session last sent to is refused with ADR
/// 0010's headless consent line before anything is sent (ADR 0008, ADR 0036).
#[test]
fn print_keeps_a_reopened_sessions_provider() {
    let profile = Profile::new();
    let id = profile.create();
    let journal = profile.journal(profile.ws_a(), &id);
    let kept = records(&journal);
    let prompt = kept
        .iter()
        .find(|record| record["type"].str() == "user")
        .expect("a prompt record");
    assert_eq!(prompt["model"].str(), format!("anthropic::{MODEL}"));

    // The same Session, as if its last Turn had gone to another Provider.
    let rerouted = reroute(&journal);
    let step = profile.answer(profile.ws_a(), &["-c", "-p", "Second prompt."], "Unused.");
    assert_refused(
        &step,
        &format!(
            "Error: Sending this conversation to Anthropic (anthropic::{MODEL}) needs your \
             confirmation, which a non-interactive run cannot give. Nothing was sent.\n"
        ),
    );
    assert_eq!(journal_text(&journal), rerouted, "the journal changed");
}

/// Rewrites the journal at `journal` as if the Turns it sent to `anthropic::{MODEL}` had gone to
/// `openai::gpt-5.5`, each changed record with its checksum recomputed, and returns its new text.
fn reroute(journal: &Path) -> String {
    let from = format!("\"model\":\"anthropic::{MODEL}\"");
    let rerouted: String = journal_text(journal)
        .lines()
        .map(|line| {
            if !line.contains(&from) {
                return format!("{line}\n");
            }
            let body = line[..line.len() - r#","crc":"00000000"}"#.len()]
                .replace(&from, "\"model\":\"openai::gpt-5.5\"");
            let body = format!("{body}}}");
            format!(
                "{},\"crc\":\"{:08x}\"}}\n",
                &body[..body.len() - 1],
                crc32(body.as_bytes())
            )
        })
        .collect();
    fs::write(journal, &rerouted).unwrap();
    rerouted
}

/// A print run whose Model's Provider has no access has no Active Model, so a reopened Session's
/// route is not judged and the dispatch check refuses the prompt as before, with print mode's
/// not-logged-in answer (fixtures/print/input-and-value-errors.json): exit 1, the line on stdout,
/// nothing on stderr, no request and no journal change, whether the Session's last Turn went to
/// the run's Provider or to another one.
#[test]
fn print_without_access_is_not_logged_in_whatever_the_reopened_route() {
    let profile = Profile::new();
    let id = profile.create();
    let journal = profile.journal(profile.ws_a(), &id);
    let without_key = || {
        let argv = ["-c", "-p", "Second prompt."];
        profile.step_with(profile.ws_a(), &argv, &["--reply", "Unused."], |command| {
            command.env_remove("ANTHROPIC_API_KEY");
        })
    };
    let assert_not_logged_in = |step: &Step, kept: &str| {
        assert_eq!(step.code(), Some(1), "stderr: {}", step.stderr());
        assert_eq!(step.stdout(), "Not logged in · Please run /login\n");
        assert_eq!(step.stderr(), "");
        assert!(step.requests.is_empty(), "a request was sent");
        assert_eq!(journal_text(&journal), kept, "the journal changed");
    };
    let kept = journal_text(&journal);
    assert_not_logged_in(&without_key(), &kept);
    let rerouted = reroute(&journal);
    assert_not_logged_in(&without_key(), &rerouted);
}

/// The shell's refusals of `--no-session-persistence` and of a `--session-id` that is not a UUID
/// (fixtures/sessions/interactive-forks-and-ids-120x40.json, launch 6) are given on a terminal
/// only (tests/terminal_sessions.rs). With stdout piped and no `-p`, the comparator runs a launch
/// as print mode (fixtures/cli/hidden-options.json, `nonInteractive`), which a launch without
/// `-p` does not do yet: it stays unsupported, with nothing sent or kept, even with a prompt on
/// stdin.
#[test]
fn shell_session_options_with_piped_streams_stay_unsupported() {
    let profile = Profile::new();
    let mock = MockProvider::start(profile.dirs.harness(), "Unused.");
    for argv in [
        &["--no-session-persistence"][..],
        &["--session-id", "not-a-uuid"],
    ] {
        for stdin in ["", "First prompt."] {
            let mut child = profile
                .command(profile.ws_a(), argv, &mock)
                .stdin(Stdio::piped())
                .spawn()
                .expect("launch");
            let mut input = child.stdin.take().unwrap();
            input.write_all(stdin.as_bytes()).unwrap();
            drop(input);
            let output = child.wait_with_output().expect("wait");
            let context = format!("{argv:?} with stdin {stdin:?}");
            assert_eq!(output.status.code(), Some(1), "{context}");
            assert_eq!(output.stdout, b"", "{context}");
            assert_eq!(
                String::from_utf8_lossy(&output.stderr),
                "ryuzi: unsupported invocation\n",
                "{context}"
            );
        }
    }
    assert!(mock.finish().is_empty(), "a request was sent");
    assert!(profile.journals().is_empty());
}

#[test]
fn print_preserves_the_live_turn_and_masks_known_keys_in_the_journal_and_on_resume() {
    let profile = Profile::new();
    let workspace = profile.ws_a();
    let prompt = format!("Test input {DUMMY_KEY}.");
    let reply = format!("Test output {DUMMY_KEY}.");
    let first = profile.answer(
        workspace,
        &["-p", &prompt, "--output-format", "json"],
        &reply,
    );
    let id = first.result()["session_id"].str().to_owned();
    first.assert_answered(&id, &reply);
    assert!(first.requests[0]["bodyUtf8"].str().contains(&prompt));
    let file = profile.journal(workspace, &id);
    let before = fs::read_to_string(&file).unwrap();
    assert!(!before.contains(DUMMY_KEY));
    assert!(before.contains("Test input <token>.") && before.contains("Test output <token>."));
    let resumed = profile.answer(
        workspace,
        &[
            "-p",
            "After restart.",
            "--resume",
            &id,
            "--output-format",
            "json",
        ],
        "Done.",
    );
    resumed.assert_answered(&id, "Done.");
    let replay = resumed.requests[0]["bodyUtf8"].str();
    assert!(!replay.contains(DUMMY_KEY));
    assert!(replay.contains("Test input <token>.") && replay.contains("Test output <token>."));
    assert!(fs::read_to_string(&file).unwrap().starts_with(&before));
}
