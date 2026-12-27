//! `/background` (alias `/bg`), `/stop` and `/daemon` in the shell (ticket
//! f12-background-and-delegated-work/20), at seams AS2 (the shell and the attached Client on the
//! inbox Windows pseudo console) and AS4 (the profile, its service and its journals), against
//! tests/fixtures/background/slash-background-120x40.json, slash-stop-120x40.json and
//! slash-daemon-120x40.json, with Ryuzi's name (ADR 0003).
//!
//! The service a shell starts lives in the pseudo console's job, which ends with the capture, so
//! a test that looks at what the shell handed over looks while the capture still runs
//! ([`handed_over`]). The other tests start the service first, with a piped `--bg`.

use super::attach::Bench;
use super::*;
use common::json::Json;
use common::shell::{
    self, checkpoint, keys, row, sleep, text, wait_exit, wait_for, wait_gone, Capture, Step,
    PRODUCT,
};
use ryuzi_engine::adapters::output::daemon::{self, Profile};
use ryuzi_engine::domain::background::Notices;

#[path = "../common/mcp_peer.rs"]
pub(super) mod mcp_peer;

const OPEN: &str =
    include_str!("../../../../tests/fixtures/background/agent-view-open-120x40.json");
const BACKGROUND: &str =
    include_str!("../../../../tests/fixtures/background/slash-background-120x40.json");
const HOOK: &str =
    include_str!("../../../../tests/fixtures/background/slash-background-hook-120x40.json");
const STOP: &str = include_str!("../../../../tests/fixtures/background/slash-stop-120x40.json");
const DAEMON: &str = include_str!("../../../../tests/fixtures/background/slash-daemon-120x40.json");
const EXIT: &str =
    include_str!("../../../../tests/fixtures/background/exit-dialog-kinds-120x40.json");

const SIZE: (usize, usize) = (120, 40);

/// The rows the recording `fixture` shows at `label` of the launch `launch` of `scenario`, by
/// screen row, with Ryuzi's command name (ADR 0003).
fn recorded_rows(
    fixture: &str,
    scenario: &str,
    launch: usize,
    label: &str,
) -> Vec<(usize, String)> {
    let fixture: Value = serde_json::from_str(fixture).unwrap();
    let steps = &fixture["scenarios"][scenario]["launches"][launch]["steps"];
    let step = (steps.as_array().unwrap().iter())
        .find(|step| step["label"] == label)
        .unwrap_or_else(|| panic!("no step {scenario}/{launch}/{label}"));
    let mut rows: Vec<(usize, String)> = (step["rows"].as_object().unwrap().iter())
        .map(|(row, text)| (row.parse().unwrap(), ryuzi(text)))
        .collect();
    rows.sort_by_key(|(row, _)| *row);
    rows
}

/// The recorded row that starts with `start`.
fn recorded_row(rows: &[(usize, String)], start: &str) -> String {
    (rows.iter())
        .find(|(_, text)| text.starts_with(start))
        .unwrap_or_else(|| panic!("no recorded row {start:?} in {rows:?}"))
        .1
        .clone()
}

fn shown(screen: &Json) -> Vec<String> {
    (0..SIZE.1).map(|index| row(screen, index)).collect()
}

/// The screen holds a row equal to `text`; its index.
fn index_of(screen: &Json, text: &str) -> usize {
    let rows = shown(screen);
    (rows.iter().position(|shown| shown == text))
        .unwrap_or_else(|| panic!("no row {text:?} in\n{}", rows.join("\n")))
}

fn has_row(screen: &Json, text: &str) -> bool {
    shown(screen).iter().any(|shown| shown == text)
}

fn ready() -> Step {
    wait_for("composer", "? for shortcuts")
}

/// Types `prompt`, submits it and waits for `reply`.
fn turn(label: &str, prompt: &str, reply: &str) -> [Step; 3] {
    [
        text(&format!("{label}-type"), prompt),
        keys(&format!("{label}-enter"), &["Enter"]),
        wait_for(label, reply),
    ]
}

/// Types the slash command `line` and presses Enter.
fn slash(label: &str, line: &str) -> [Step; 2] {
    [
        text(&format!("{label}-type"), line),
        keys(&format!("{label}-enter"), &["Enter"]),
    ]
}

/// Waits until the shell shows that its Turn runs. The shell shows it before it sends the Turn's
/// request, which [`handed_over_once_asked`] waits for after this step.
fn running() -> Step {
    checkpoint(wait_for("running", "esc to interrupt"))
}

/// [`handed_over`], the steps after [`running`] written only once the mock has the shell's request.
fn handed_over_once_asked(
    bench: &Bench,
    args: &[&str],
    steps: Vec<Step>,
    mut check: impl FnMut(),
) -> (Capture, Owned) {
    handed_over_at(bench, args, steps, |label| match label {
        "running" => wait_for_value(Duration::from_secs(60), "the shell's request", || {
            (main_requests_of(bench) == 1).then_some(())
        }),
        "check" => check(),
        _ => {}
    })
}

/// Runs the shell with `args` through `steps`, which end it, then `check` while the pseudo
/// console, and with it a service the shell started, still lives.
fn handed_over(
    bench: &Bench,
    args: &[&str],
    steps: Vec<Step>,
    mut check: impl FnMut(),
) -> (Capture, Owned) {
    handed_over_at(bench, args, steps, |label| {
        if label == "check" {
            check();
        }
    })
}

/// [`handed_over`], which gives `at` the label of each step taken, the last one `check`.
fn handed_over_at(
    bench: &Bench,
    args: &[&str],
    mut steps: Vec<Step>,
    mut at: impl FnMut(&str),
) -> (Capture, Owned) {
    steps.push(wait_exit("gone"));
    steps.push(checkpoint(sleep("check", 10)));
    let mut owned = Owned {
        profile: bench.term.profile.clone(),
        recorded: Vec::new(),
        readers: Vec::new(),
    };
    let capture = bench.term.launch_observed(
        args,
        &bench.workspace,
        SIZE,
        &steps,
        &bench.extra(),
        |record| {
            let label = record["label"].str();
            if label != "check" {
                return at(label);
            }
            owned.record();
            at(label);
            owned.record();
        },
    );
    (capture, owned)
}

/// The short id the block on `screen` names.
fn short_on(screen: &Json) -> String {
    short_of(&row(screen, 0))
}

/// The one background Session `agents --json --all` lists, once it waits idle.
fn idle_session(bench: &Bench) -> Value {
    wait_for_value(
        Duration::from_secs(60),
        "an idle background Session",
        || {
            let entries = listed(bench, &["agents", "--json", "--all"]);
            (entries.into_iter())
                .find(|entry| entry["kind"] == "background" && entry["status"] == "idle")
        },
    )
}

fn wait_for_value<T>(limit: Duration, what: &str, check: impl FnMut() -> Option<T>) -> T {
    super::wait_for(limit, what, check)
}

fn listed(bench: &Bench, args: &[&str]) -> Vec<Value> {
    let run = bench.piped(args);
    assert_eq!(run.status.code(), Some(0), "{args:?}");
    serde_json::from_slice(&run.stdout).unwrap()
}

/// The text of the journal of `session`, once it holds `wanted`.
fn journal_with(bench: &Bench, session: &str, wanted: &str) -> String {
    wait_for_value(Duration::from_secs(60), wanted, || {
        bench
            .journal(session)
            .map(|(_, text)| text)
            .filter(|text| text.contains(wanted))
    })
}

/// The journals of the profile's Sessions but `session`'s.
fn other_journals(bench: &Bench, session: &str) -> Vec<String> {
    let projects = fs::read_dir(bench.term.profile.join("projects")).unwrap();
    projects
        .flatten()
        .flat_map(|project| fs::read_dir(project.path()).unwrap().flatten())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "jsonl"))
        .filter(|path| !path.ends_with(format!("{session}.jsonl")))
        .map(|path| fs::read_to_string(path).unwrap())
        .collect()
}

/// The texts of a request's user messages, system reminders left out, and of its assistant
/// messages.
fn conversation(request: &Value) -> Vec<(String, String)> {
    let mut said = Vec::new();
    for message in request["messages"].as_array().unwrap() {
        let role = message["role"].as_str().unwrap().to_owned();
        if role == "system" {
            continue;
        }
        let blocks = match &message["content"] {
            Value::String(text) => vec![text.clone()],
            content => (content.as_array().unwrap().iter())
                .filter_map(|block| block["text"].as_str().map(str::to_owned))
                .collect(),
        };
        for block in blocks {
            if !block.starts_with("<system-reminder>") {
                said.push((role.clone(), block));
            }
        }
    }
    said
}

fn said(role: &str, text: &str) -> (String, String) {
    (role.into(), text.into())
}

/// A mock whose target Model answers with `replies` in order, and every other request with `ok`.
pub(super) fn scripted(replies: &[&str], extra: &[&str]) -> Bench {
    let replies: Vec<String> = replies.iter().map(|reply| (*reply).to_owned()).collect();
    let extra: Vec<String> = extra.iter().map(|arg| (*arg).to_owned()).collect();
    Bench::with(move |_, folder| {
        let mut args = vec![
            "--target-model".to_owned(),
            MAIN_MODEL.to_owned(),
            "--reply".to_owned(),
            "ok".to_owned(),
        ];
        args.extend(extra);
        for (index, reply) in replies.iter().enumerate() {
            let path = folder.join(format!("reply-{index}.sse"));
            let script = common::mock::text_script(&format!("msg_{index}"), reply);
            fs::write(&path, script).unwrap();
            args.extend([
                "--queue-events".to_owned(),
                path.to_str().unwrap().to_owned(),
            ]);
        }
        args
    })
}

/// AC1 (slash-background-120x40.json, `idle`): after one Turn, `/background` prints the recorded
/// block on the main screen, ends the shell without a resume hint, and the service holds the
/// conversation, idle, as a new Session whose journal continues it; the shell's journal stays as it
/// was and no request is sent.
#[test]
fn background_hands_the_session_to_the_service() {
    let bench = scripted(&["HELLO-DONE"], &[]);
    let mut steps = vec![ready()];
    steps.extend(turn("hello", "Say hello.", "HELLO-DONE"));
    steps.extend(slash("bg", "/background"));
    let mut seen = None;
    let (capture, owned) = handed_over(&bench, &[], steps, || {
        let entry = idle_session(&bench);
        let short = entry["id"].as_str().unwrap().to_owned();
        let session = entry["sessionId"].as_str().unwrap().to_owned();
        let fork = journal_with(&bench, &session, "HELLO-DONE");
        seen = Some((
            entry,
            bench.job(&short),
            fork,
            other_journals(&bench, &session),
        ));
    });
    let gone = capture.screen("gone");
    assert_eq!(capture.exit_code(), 0);
    let short = short_on(gone);
    // The recorded block follows the hints' rule under the reference's name; Ryuzi's follows it
    // under its own (ADR 0003).
    let fixture: Value = serde_json::from_str(BACKGROUND).unwrap();
    let recorded = &fixture["scenarios"]["idle"]["launches"][0]["steps"][2]["rows"];
    let recorded: Vec<&str> = (0..5)
        .map(|row| recorded[row.to_string()].as_str().unwrap())
        .collect();
    assert_eq!(
        recorded.join("\n") + "\n",
        block("claude", "0c12c12c", None).replace("0c12c12c", "{short}")
    );
    let expected: Vec<(usize, String)> = (block("ryuzi", &short, None).lines())
        .map(str::to_owned)
        .enumerate()
        .collect();
    assert_eq!(gone["buffer"].str(), "main");
    shell::assert_screen(gone, &expected, "after /background");
    assert_eq!(gone["cursor"]["row"].integer(), 5);

    let (entry, job, fork, others) = seen.expect("the check ran");
    assert_eq!(entry["id"], short.as_str());
    assert_eq!(entry["name"], "Say hello.");
    assert_eq!(entry["state"], "blocked");
    assert_eq!(job["intent"], "Say hello.");
    assert_eq!(job["detail"], "HELLO-DONE");
    assert_eq!(job["needs"], "send a prompt to start");
    assert_eq!(job["interactiveLineage"], true);
    let flags = job["respawnFlags"].as_array().unwrap();
    let flags: Vec<&str> = flags.iter().map(|flag| flag.as_str().unwrap()).collect();
    assert_eq!(
        flags,
        [
            "--model",
            "anthropic::claude-opus-5-5",
            "--permission-mode",
            "default"
        ]
    );
    assert!(fork.contains("Say hello."), "{fork}");
    let [original] = &others[..] else {
        panic!("one journal besides the fork: {others:?}")
    };
    assert_eq!(original.matches("HELLO-DONE").count(), 1);
    assert!(!original.contains("/background"), "{original}");
    assert_eq!(main_requests_of(&bench), 1);
    owned.end();
}

fn main_requests_of(bench: &Bench) -> usize {
    main_requests(&bench.mock).len()
}

/// The job record takes the first prompt and the last reply from the conversation; a credential
/// Ryuzi holds is masked there as in the journal.
#[test]
fn a_handed_over_sessions_job_record_holds_no_credential() {
    let reply = format!("KEY-DONE {}", shell::DUMMY_KEY);
    let bench = scripted(&[&reply], &[]);
    let mut steps = vec![ready()];
    let prompt = format!("Keep {}", shell::DUMMY_KEY);
    steps.extend(turn("hello", &prompt, "KEY-DONE"));
    steps.extend(slash("bg", "/background"));
    let mut seen = None;
    let (_, owned) = handed_over(&bench, &[], steps, || {
        let entry = idle_session(&bench);
        seen = Some(bench.job(entry["id"].as_str().unwrap()));
    });
    let job = seen.expect("the check ran");
    assert!(
        job["intent"].as_str().unwrap().starts_with("Keep "),
        "{job}"
    );
    assert!(
        job["detail"].as_str().unwrap().starts_with("KEY-DONE"),
        "{job}"
    );
    assert!(!job.to_string().contains(shell::DUMMY_KEY), "{job}");
    owned.end();
}

/// AC2 (slash-background-120x40.json, `withPrompt`): `/bg <prompt>` hands the Session over and the
/// background Session sends the prompt after the original history, its reply in the same journal as
/// that history; the shell's journal never holds the prompt.
#[test]
fn bg_with_a_prompt_delivers_it_to_the_background_session() {
    let bench = scripted(&["HELLO-DONE", "FOLLOW-DONE"], &[]);
    let mut steps = vec![ready()];
    steps.extend(turn("hello", "Say hello.", "HELLO-DONE"));
    steps.extend(slash("bg", "/bg Follow up after the handoff."));
    let mut seen = None;
    let (capture, owned) = handed_over(&bench, &[], steps, || {
        let entry = idle_session(&bench);
        let session = entry["sessionId"].as_str().unwrap().to_owned();
        let fork = journal_with(&bench, &session, "FOLLOW-DONE");
        let job = bench.job(entry["id"].as_str().unwrap());
        seen = Some((entry, job, fork, other_journals(&bench, &session)));
    });
    let gone = capture.screen("gone");
    let short = short_on(gone);
    assert_eq!(row(gone, 0), format!("backgrounded · {short}"));
    assert_eq!(capture.exit_code(), 0);

    let (entry, job, fork, others) = seen.expect("the check ran");
    assert_eq!(entry["id"], short.as_str());
    assert_eq!(job["intent"], "Follow up after the handoff.");
    let [original] = &others[..] else {
        panic!("one journal besides the fork: {others:?}")
    };
    assert!(!original.contains("Follow up"), "{original}");
    for text in ["Say hello.", "HELLO-DONE", "Follow up after the handoff."] {
        assert!(fork.contains(text), "{text} in {fork}");
    }
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2);
    assert_eq!(
        conversation(&requests[1]),
        [
            said("user", "Say hello."),
            said("assistant", "HELLO-DONE"),
            said("user", "Follow up after the handoff."),
        ]
    );
    owned.end();
}

/// Edge (slash-background-120x40.json, `busy`): `/background` while the reply is awaited hands
/// the Session over at once, and the background Session asks again for the unanswered prompt.
#[test]
fn background_while_a_turn_runs_asks_again_in_the_background() {
    let bench = scripted(&["HELD-DONE", "SECOND-DONE"], &["--manual-ticks"]);
    let mut steps = vec![
        ready(),
        text("hello-type", "Say hello."),
        keys("hello-enter", &["Enter"]),
        running(),
    ];
    steps.extend(slash("bg", "/background"));
    let mut seen = None;
    let (capture, owned) = handed_over_once_asked(&bench, &[], steps, || {
        let session = wait_for_value(Duration::from_secs(60), "the background request", || {
            (main_requests(&bench.mock).len() == 2).then_some(())?;
            let entries = listed(&bench, &["agents", "--json", "--all"]);
            let entry = (entries.into_iter()).find(|entry| entry["kind"] == "background")?;
            Some(entry["sessionId"].as_str()?.to_owned())
        });
        // The held reply of the shell that left, then the background Session's.
        let fork = wait_for_value(Duration::from_secs(60), "the background reply", || {
            bench.mock.tick(6);
            bench
                .journal(&session)
                .map(|(_, text)| text)
                .filter(|text| text.contains("SECOND-DONE"))
        });
        seen = Some((fork, other_journals(&bench, &session)));
    });
    assert_eq!(
        row(capture.screen("gone"), 0),
        format!("backgrounded · {}", short_on(capture.screen("gone")))
    );
    let (fork, others) = seen.expect("the check ran");
    let requests = main_requests(&bench.mock);
    assert_eq!(conversation(&requests[1]), [said("user", "Say hello.")]);
    let [original] = &others[..] else {
        panic!("one journal besides the fork: {others:?}")
    };
    assert!(!original.contains("-DONE"), "{original}");
    assert!(!original.contains("interrupted"), "{original}");
    assert_eq!(fork.matches("\"Say hello.\"").count(), 1, "{fork}");
    assert!(!fork.contains("No response requested"), "{fork}");
    owned.end();
}

/// Edge (slash-background-120x40.json, `busyWithPrompt`): `/bg <prompt>` typed while a Turn runs
/// waits as a queued message; when the Turn ends, the Session is handed over and sent the prompt.
#[test]
fn bg_with_a_prompt_waits_for_the_running_turn() {
    let bench = scripted(&["HELD-DONE", "SECOND-DONE"], &["--manual-ticks"]);
    let mut steps = vec![
        ready(),
        text("hello-type", "Say hello."),
        keys("hello-enter", &["Enter"]),
        wait_for("running", "esc to interrupt"),
    ];
    steps.extend(slash("bg", "/bg Follow up after the handoff."));
    steps.push(wait_for("queued", "Queued"));
    steps.push(bench.tick("release", 6));
    let mut seen = None;
    let (capture, owned) = handed_over(&bench, &[], steps, || {
        let entry = wait_for_value(Duration::from_secs(60), "a background Session", || {
            let entries = listed(&bench, &["agents", "--json", "--all"]);
            (entries.into_iter()).find(|entry| entry["kind"] == "background")
        });
        let session = entry["sessionId"].as_str().unwrap().to_owned();
        let fork = wait_for_value(Duration::from_secs(60), "the background reply", || {
            bench.mock.tick(6);
            bench
                .journal(&session)
                .map(|(_, text)| text)
                .filter(|text| text.contains("SECOND-DONE"))
        });
        seen = Some(fork);
    });
    let queued = capture.screen("queued");
    let at = index_of(queued, "❯ /bg Follow up after the handoff.");
    assert!(
        row(queued, at + 1).starts_with("  ⎿  Queued"),
        "{}",
        row(queued, at + 1)
    );
    assert_eq!(capture.exit_code(), 0);
    let fork = seen.expect("the check ran");
    assert!(fork.contains("HELD-DONE"), "{fork}");
    assert_eq!(
        conversation(&main_requests(&bench.mock)[1]),
        [
            said("user", "Say hello."),
            said("assistant", "HELD-DONE"),
            said("user", "Follow up after the handoff."),
        ]
    );
    owned.end();
}

/// Edge (slash-background-120x40.json, `nothingYet`): before any prompt `/background`, and `/bg`
/// the same, say there is nothing to background; no service starts.
#[test]
fn nothing_is_backgrounded_before_a_prompt() {
    let bench = scripted(&[], &[]);
    let mut steps = vec![ready()];
    steps.extend(slash("background", "/background"));
    steps.push(wait_for("said", "Nothing to background"));
    steps.extend(slash("bg", "/bg"));
    steps.push(wait_for("again", "❯ /bg"));
    steps.extend(shell::exit_by_ctrl_c_twice());
    let capture = bench
        .term
        .launch_with(&[], &bench.workspace, SIZE, &steps, &bench.extra());
    let rows = recorded_rows(BACKGROUND, "nothingYet", 0, "bg-after1");
    let answer = recorded_row(&rows, "  ⎿");
    assert!(answer.ends_with("Nothing to background yet. Send a message first."));
    for (label, line) in [("said", "❯ /background"), ("again", "❯ /bg")] {
        let screen = capture.screen(label);
        let at = index_of(screen, line);
        assert_eq!(row(screen, at + 1), answer, "{label}");
    }
    assert!(!bench.term.profile.join("daemon.lock").exists());
    assert!(!bench.term.profile.join("jobs").exists());
    assert_eq!(main_requests_of(&bench), 0);
}

/// AC4 (the reference's launcher cannot be made to fail, so it is not measured): a service that
/// does not start leaves the Session and its journal with the shell, which says why in one row and
/// never claims to have backgrounded.
#[test]
fn a_service_that_does_not_start_leaves_the_session_in_the_terminal() {
    let bench = scripted(&["HELLO-DONE", "STILL-HERE"], &[]);
    let mut steps = vec![ready()];
    steps.extend(turn("hello", "Say hello.", "HELLO-DONE"));
    steps.extend(slash("bg", "/background"));
    steps.push(wait_for("failed", "Couldn't start the background service"));
    steps.extend(turn("still", "Are you here?", "STILL-HERE"));
    steps.extend(shell::exit_by_ctrl_c_twice());
    let mut extra = bench.extra();
    extra.push(("RYUZI_TEST_DAEMON_FAULT", "service".into()));
    let capture = bench
        .term
        .launch_with(&[], &bench.workspace, SIZE, &steps, &extra);
    let failed = capture.screen("failed");
    let at = index_of(failed, "❯ /background");
    // The result row of a command, its second space a no-break one.
    assert_eq!(
        row(failed, at + 1),
        "  ⎿ \u{a0}Couldn't start the background service: it exited with status 1 before it answered."
    );
    assert!(capture
        .screens()
        .all(|screen| { !shown(screen).iter().any(|row| row.contains("backgrounded")) }));
    assert_eq!(capture.exit_code(), 0);
    assert!(!bench.term.profile.join("jobs").exists());
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2);
    let projects = fs::read_dir(bench.term.profile.join("projects")).unwrap();
    let journals: Vec<String> = projects
        .flatten()
        .flat_map(|project| fs::read_dir(project.path()).unwrap().flatten())
        .filter(|entry| entry.path().extension().is_some_and(|kind| kind == "jsonl"))
        .map(|entry| fs::read_to_string(entry.path()).unwrap())
        .collect();
    let [journal] = &journals[..] else {
        panic!("one journal: {journals:?}")
    };
    assert!(journal.contains("STILL-HERE"), "{journal}");
}

/// The screen `label` of `case` in exit-dialog-kinds-120x40.json, by row.
pub(super) fn exit_rows(case: &str, label: &str) -> Vec<(usize, String)> {
    let fixture: Value = serde_json::from_str(EXIT).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let case = cases.iter().find(|c| c["name"] == case).unwrap();
    let screens = case["screens"].as_array().unwrap();
    let screen = screens.iter().find(|s| s["label"] == label).unwrap();
    let rows = screen["rows"].as_array().unwrap().iter();
    rows.map(|row| (row[0].as_u64().unwrap() as usize, ryuzi(&row[1])))
        .collect()
}

/// A Bench whose Model starts a background command and makes a job of every seven minutes, as
/// the recording's move-mix and move-cron do, and the steps up to the question at exit `asked`
/// how the steps do, with the focus on its second choice.
fn leaving_work(asked: Vec<Step>) -> (Bench, Vec<Step>) {
    let calls = [
        (
            "Bash",
            json!({"command": "sleep 300", "description": "Held shell",
                "run_in_background": true}),
        ),
        (
            "CronCreate",
            json!({"cron": "*/7 * * * *", "prompt": "Say the tick word."}),
        ),
    ];
    let bench = Bench::with(move |_, folder| {
        let mut args = ["--target-model", MAIN_MODEL, "--reply", "ok"]
            .map(str::to_owned)
            .to_vec();
        let mut scripts: Vec<String> = (calls.iter().enumerate())
            .map(|(n, (tool, input))| {
                let (message, call) = (format!("msg_call_{n}"), format!("toolu_exit_{n}"));
                common::mock::tool_use_script(&message, &call, tool, &input.to_string())
            })
            .collect();
        scripts.push(common::mock::text_script("msg_started", "STARTED-DONE"));
        for (index, script) in scripts.iter().enumerate() {
            let path = folder.join(format!("reply-{index}.sse"));
            fs::write(&path, script).unwrap();
            args.push("--queue-events".to_owned());
            args.push(path.to_str().unwrap().to_owned());
        }
        args
    });
    let mut steps = vec![ready()];
    steps.extend(turn("run", "Run it.", "STARTED-DONE"));
    steps.push(wait_for("shown", "1 shell"));
    steps.extend(asked);
    steps.push(wait_for("dialog", "3. Stay"));
    steps.push(keys("down", &["Down"]));
    steps.push(wait_for("focus", "❯ 2. Move to background and exit"));
    steps.push(keys("choose", &["Enter"]));
    (bench, steps)
}

const ALLOWED: [&str; 3] = ["--allowedTools", "Bash", "CronCreate"];

/// f12-background-and-delegated-work/86, AC2 and AC4 (exit-dialog-kinds-120x40.json, move-mix):
/// Ctrl+C twice over a background command and a job asks, and its second choice prints the block
/// and what could not go along, ends the shell and leaves the Session with the service.
#[test]
fn the_exit_question_moves_the_session_to_the_background() {
    let ask = shell::keys_apart("ask", &["Ctrl+C", "Ctrl+C"], 100);
    let (bench, steps) = leaving_work(vec![ask]);
    let mut seen = None;
    let (capture, owned) = handed_over(&bench, &ALLOWED, steps, || {
        let entry = idle_or_working(&bench);
        let session = entry["sessionId"].as_str().unwrap().to_owned();
        let fork = journal_with(&bench, &session, "STARTED-DONE");
        seen = Some((entry, fork));
    });
    let focus = capture.screen("focus");
    for (at, want) in [
        (28, "─".repeat(120)),
        (32, "  shell · Held shell".into()),
        (
            33,
            "  scheduled task · every 7 minutes · Say the tick word.".into(),
        ),
    ] {
        assert_eq!(row(focus, at), want);
    }
    for (at, want) in exit_rows("move-mix", "move-focus") {
        if at >= 35 {
            assert_eq!(row(focus, at), want);
        }
    }
    let gone = capture.screen("gone");
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(gone["buffer"].str(), "main");
    let short = short_on(gone);
    for (at, want) in block("ryuzi", &short, None).lines().enumerate() {
        assert_eq!(row(gone, at), want);
    }
    let recorded = exit_rows("move-mix", "move-exit");
    let last = recorded.last().unwrap();
    assert_eq!(last.0, 5);
    // The recorded shell's command and job go along; Ryuzi's end with it, as the Monitor does.
    let stopped = last.1.replace("1 monitor", "1 shell, 1 scheduled task");
    let stopped = stopped.replace(" was ", " were ");
    assert_eq!(row(gone, last.0), stopped);

    let (entry, fork) = seen.expect("the check ran");
    assert_eq!(entry["id"], short.as_str());
    assert_eq!(entry["name"], "Run it.");
    assert!(fork.contains("Run it."), "{fork}");
    owned.end();
}

/// The steps that move a command of shell mode to the background before any prompt.
fn shell_command_moved() -> Vec<Step> {
    vec![
        ready(),
        text("bang", "!"),
        text("command", "sleep 300"),
        keys("command-enter", &["Enter"]),
        wait_for("running", "Running… ("),
        keys("move", &["Ctrl+B"]),
        wait_for("moved", "1 shell · "),
    ]
}

/// exit-dialog-kinds-120x40.json, no-prompt: a command of shell mode moved to the background is
/// enough to offer the move, and the background Session's copy holds it.
#[test]
fn a_session_of_one_shell_command_can_be_moved() {
    let bench = scripted(&[], &[]);
    let mut steps = shell_command_moved();
    steps.extend([
        shell::keys_apart("ask", &["Ctrl+C", "Ctrl+C"], 100),
        wait_for("asked", "2. Move to background and exit"),
        keys("choose", &["2"]),
    ]);
    let mut seen = None;
    let (capture, owned) = handed_over(&bench, &[], steps, || {
        let entry = idle_session(&bench);
        let session = entry["sessionId"].as_str().unwrap();
        seen = Some((journal_with(&bench, session, "<bash-input>"), entry.clone()));
    });
    assert_eq!(capture.exit_code(), 0);
    let (fork, entry) = seen.expect("the check ran");
    assert_eq!(entry["id"], short_on(capture.screen("gone")).as_str());
    assert!(
        fork.contains("<bash-input>sleep 300</bash-input>"),
        "{fork}"
    );
    owned.end();
}

/// exit-dialog-kinds-120x40.json, hook-first-move: the move waits for no hook. The first prompt,
/// which a hook still looks at, is in no journal and nobody sends it. The copy holds the command
/// of shell mode before it, and the background Session asks about that and then tells that the
/// command ended with the shell.
#[test]
fn a_first_prompt_its_hook_looks_at_is_left_behind_at_exit() {
    let bench = scripted(&["BACKGROUND-DONE", "TOLD-DONE"], &[]);
    let hook = "touch held; until test -e go; do sleep 0.1; done";
    let hooks = json!({"hooks": {"UserPromptSubmit": [{"hooks": [
        {"type": "command", "command": hook}
    ]}]}});
    bench.term.write_settings(&hooks.to_string());
    let mut steps = shell_command_moved();
    steps.push(text("held-type", "HELD_PROMPT"));
    steps.push(keys("held-enter", &["Enter"]));
    steps.push(checkpoint(wait_for("held", "esc to interrupt")));
    steps.extend(slash("ask", "/exit"));
    steps.push(wait_for("asked", "2. Move to background and exit"));
    steps.push(keys("choose", &["2"]));
    let mut seen = None;
    let (capture, owned) = handed_over_at(&bench, &[], steps, |label| match label {
        "held" => wait_for_value(Duration::from_secs(60), "the hook", || {
            bench.workspace.join("held").exists().then_some(())
        }),
        "check" => {
            let entry = idle_or_working(&bench);
            let session = entry["sessionId"].as_str().unwrap().to_owned();
            let copy = journal_with(&bench, &session, "TOLD-DONE");
            seen = Some((copy, other_journals(&bench, &session)));
        }
        _ => {}
    });
    assert_eq!(capture.exit_code(), 0);
    let (copy, others) = seen.expect("the check ran");
    let [original] = &others[..] else {
        panic!("one journal besides the copy: {others:?}")
    };
    assert!(copy.contains("BACKGROUND-DONE"), "{copy}");
    for journal in [&copy, original] {
        assert!(
            journal.contains("<bash-input>sleep 300</bash-input>"),
            "{journal}"
        );
        assert!(!journal.contains("HELD_PROMPT"), "{journal}");
    }
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2);
    assert_eq!((told(&requests[0]).len(), told(&requests[1]).len()), (0, 1));
    for request in &requests {
        assert!(!request.to_string().contains("HELD_PROMPT"), "{request}");
    }
    owned.end();
}

/// f12-background-and-delegated-work/86, AC4 (exit-dialog-kinds-120x40.json, fail-daemon): when
/// no service takes the Session the shell exits as asked, with the reason under the hint that
/// resumes the Session. `/exit` asks as the keys do, under its own rule.
#[test]
fn an_exit_that_no_service_takes_says_how_to_resume() {
    let (bench, mut steps) = leaving_work(slash("ask", "/exit").into());
    steps.push(wait_exit("gone"));
    let mut extra = bench.extra();
    extra.push(("RYUZI_TEST_DAEMON_FAULT", "service".into()));
    let capture = (bench.term).launch_with(&ALLOWED, &bench.workspace, SIZE, &steps, &extra);
    let dialog = capture.screen("dialog");
    assert_eq!(row(dialog, 28), "▔".repeat(120));
    let gone = capture.screen("gone");
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(gone["buffer"].str(), "main");
    let recorded = exit_rows("fail-daemon", "move-exit");
    assert_eq!(row(gone, 1), recorded[0].1);
    let hint = row(gone, 2);
    assert!(
        hint.starts_with("ryuzi --allowedTools Bash CronCreate --resume "),
        "{hint}"
    );
    assert_eq!(
        row(gone, 3),
        "Couldn't start the background service: it exited with status 1 before it answered."
    );
    assert!(shown(gone).iter().all(|row| !row.contains("backgrounded")));
    assert!(!bench.term.profile.join("jobs").exists());
    let session = hint.rsplit(' ').next().unwrap();
    assert!(journal_with(&bench, session, "STARTED-DONE").contains("Run it."));
}

/// AC3 (slash-background-120x40.json, `idle` launches 2 to 4 and `attachedWithPrompt`):
/// `/background` in an attached Session leaves for the agent view, whose Enter returns to the
/// Session; a prompt given with it is not sent, and no second Session exists.
#[test]
fn background_in_an_attached_session_leaves_for_the_agent_view() {
    let (mut bench, short) = Bench::idle();
    let mut steps = vec![wait_for("attached", "READY_FOR_ATTACH")];
    steps.extend(slash("bg", "/background"));
    steps.push(wait_for("view", "enter to return"));
    steps.push(keys("return", &["Enter"]));
    steps.push(wait_for("returned", "❯ /background"));
    steps.extend(slash("again", "/bg Follow up again."));
    steps.push(wait_for("view-again", "enter to return"));
    steps.extend(shell::exit_by_ctrl_c_twice());
    let capture = bench.launch(&["attach", &short], &steps);
    let recorded = recorded_rows(BACKGROUND, "idle", 2, "again-after1");
    let footer = recorded_row(&recorded, "  enter to return");
    for label in ["view", "view-again"] {
        let view = capture.screen(label);
        assert_eq!(row(view, 39), footer, "{label}");
        let listed = shown(view).join("\n");
        assert!(listed.contains("ATTACH_TEST"), "{label}: {listed}");
        assert!(listed.contains("New sessions:"), "{label}: {listed}");
    }
    assert!(has_row(capture.screen("returned"), "❯ /background"));
    assert_eq!(capture.exit_code(), 0);
    bench.owned.record();
    let entries = listed(&bench, &["agents", "--json", "--all"]);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0]["id"], short.as_str());
    assert_eq!(
        fs::read_dir(bench.term.profile.join("jobs"))
            .unwrap()
            .count(),
        1
    );
    assert_eq!(main_requests_of(&bench), 1);
    bench.owned.end();
}

/// The agent view an attached Client left for keeps the Client (agent-view-open-120x40.json,
/// `attached`): Enter returns to the Session, and Ctrl+Z there brings the view back, where one
/// attached with `attach` ends its Client.
#[test]
fn the_view_an_attached_client_left_for_takes_it_back() {
    let (mut bench, short) = Bench::idle();
    let mut steps = vec![wait_for("attached", "READY_FOR_ATTACH")];
    steps.extend(slash("bg", "/background"));
    steps.extend([
        wait_for("view", "enter to return"),
        keys("return", &["Enter"]),
        wait_for("returned", "❯ /background"),
        keys("leave", &["Ctrl+Z"]),
        wait_for("after-ctrlz", "enter to return"),
    ]);
    steps.extend(shell::exit_by_ctrl_c_twice());
    let capture = bench.launch(&["attach", &short], &steps);
    assert_eq!(capture.exit_code(), 0);
    let recorded: Value = serde_json::from_str(OPEN).unwrap();
    let launches = recorded["launches"].as_array().unwrap();
    let attached = launches.iter().find(|of| of["label"] == "attached");
    let steps = attached.unwrap()["steps"].as_array().unwrap();
    for label in ["view", "after-ctrlz"] {
        let step = steps.iter().find(|step| step["label"] == label).unwrap();
        let screen = capture.screen(label);
        for index in ["5", "6", "8", "9", "12", "13", "39"] {
            let want = step["rows"][index].as_str().unwrap();
            assert_eq!(row(screen, index.parse().unwrap()), want, "{label}");
        }
        let session = row(screen, 10);
        assert!(session.starts_with("❯ ✻ ATTACH_TEST"), "{label}: {session}");
        shell::assert_shell_modes(screen, true, label);
    }
    bench.owned.record();
    assert_eq!(bench.session(&short).unwrap()["status"], "idle");
    assert_eq!(main_requests_of(&bench), 1);
    bench.owned.end();
}

/// AC5 (slash-stop-120x40.json, `idle`): `/stop` is listed in an attached Session; it stops the
/// Session, the Client says it has exited, its worker ends, and its job and journal are kept.
#[test]
fn stop_in_an_attached_session_stops_it_and_keeps_it() {
    let (bench, short) = Bench::idle();
    let session = bench.job(&short)["sessionId"].as_str().unwrap().to_owned();
    let steps = [
        wait_for("attached", "READY_FOR_ATTACH"),
        text("st", "/st"),
        wait_for("menu", "Stop this background session"),
        text("op", "op"),
        keys("stop", &["Enter"]),
        wait_exit("gone"),
    ];
    let capture = bench.launch(&["attach", &short], &steps);
    // The recorded matches in their order, /stop selected. The description column follows the
    // names a menu lists, which differ from the reference's.
    let words = |row: &str| row.split_whitespace().collect::<Vec<_>>().join(" ");
    let offered: Vec<String> = recorded_rows(STOP, "idle", 0, "menu-st")
        .iter()
        .filter(|(row, _)| (31..36).contains(row))
        .map(|(_, text)| words(&text.replace("Claude Code", PRODUCT)))
        .collect();
    let menu = shown(capture.screen("menu"));
    let matches: Vec<String> = menu[31..36].iter().map(|row| words(row)).collect();
    assert_eq!(matches, offered, "{}", menu.join("\n"));
    let gone = capture.screen("gone");
    let exited = recorded_row(&recorded_rows(STOP, "idle", 0, "stop-exit"), "Session ");
    assert_eq!(row(gone, 0), exited.replace("{short}", &short));
    assert_eq!(gone["buffer"].str(), "main");
    assert_eq!(capture.exit_code(), 0);
    assert!(listed(&bench, &["agents", "--json"]).is_empty());
    let all = listed(&bench, &["agents", "--json", "--all"]);
    assert_eq!(all[0]["state"], "stopped", "{all:?}");
    let job = bench.job(&short);
    assert_eq!(job["state"], "stopped");
    assert_eq!(job["detail"], "stopped from session");
    let (_, journal) = bench.journal(&session).expect("the journal is kept");
    assert!(journal.contains("READY_FOR_ATTACH"), "{journal}");
    assert!(journal.contains("/stop"), "{journal}");
    wait_for_value(Duration::from_secs(20), "the worker ends", || {
        (!bench
            .term
            .profile
            .join(format!("daemon/pty-pids/{short}.pid"))
            .exists())
        .then_some(())
    });
    bench.owned.end();
}

/// AC5 (slash-stop-120x40.json, `busy`): `/stop` while a Turn runs stops the Session at once.
#[test]
fn stop_while_a_turn_runs_stops_the_session() {
    let mut bench = scripted(&["HELD-DONE"], &["--manual-ticks"]);
    let short = bench.bg("ATTACH_TEST");
    bench.status(&short, "busy");
    let mut steps = vec![wait_for("running", "esc to interrupt")];
    steps.extend(slash("stop", "/stop"));
    steps.push(wait_exit("gone"));
    let capture = bench.launch(&["attach", &short], &steps);
    assert_eq!(
        row(capture.screen("gone"), 0),
        format!("Session {short} has exited.")
    );
    let job = bench.job(&short);
    assert_eq!(job["state"], "stopped");
    assert_eq!(job["detail"], "stopped from session");
    bench.owned.end();
}

/// AC5, retention (bg-worktree-permission.json `expected.stopWaiting`): a Session that works in a
/// worktree keeps it through `/stop`.
#[test]
fn stop_keeps_the_sessions_worktree() {
    let mut bench = scripted(&["READY_FOR_ATTACH"], &[]);
    let path = std::env::var_os("PATH").expect("PATH");
    let git = std::env::split_paths(&path)
        .find(|folder| folder.join("git.exe").is_file())
        .expect("git on PATH");
    let run = |args: &[&str]| {
        let status = Command::new(git.join("git.exe"))
            .args(args)
            .current_dir(&bench.workspace)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "NUL")
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    };
    run(&["init", "-q", "-b", "main"]);
    run(&[
        "-c",
        "user.name=Probe",
        "-c",
        "user.email=probe@example.invalid",
        "commit",
        "-q",
        "--allow-empty",
        "-m",
        "first",
    ]);
    let mut extra = bench.extra();
    let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    extra.push((
        "PATH",
        format!(r"{system}\System32;{system};{}", git.display()),
    ));
    let launched = bench.term.run_piped_with(
        &["--bg", "-w", "keepwt", "ATTACH_TEST"],
        &bench.workspace,
        &extra,
    );
    bench.owned.record();
    let short = short_of(&String::from_utf8(launched.stdout).unwrap());
    bench.status(&short, "idle");
    let worktree = bench.workspace.join(r".ryuzi\worktrees\keepwt");
    assert!(worktree.is_dir());
    let mut steps = vec![wait_for("attached", "READY_FOR_ATTACH")];
    steps.extend(slash("stop", "/stop"));
    steps.push(wait_exit("gone"));
    let capture = bench.launch(&["attach", &short], &steps);
    assert_eq!(
        row(capture.screen("gone"), 0),
        format!("Session {short} has exited.")
    );
    assert_eq!(bench.job(&short)["state"], "stopped");
    assert!(worktree.is_dir(), "the worktree is kept");
    bench.owned.end();
}

/// AC6, AC7 and AC9 (slash-stop-120x40.json `notBackground`, slash-daemon-120x40.json
/// `serviceRunning`): in a shell that is no background Session `/stop` and `/daemon` are unknown
/// commands, listed in no menu, and the service and its Session go on.
#[test]
fn stop_and_daemon_are_unknown_in_a_shell_while_a_service_runs() {
    let (mut bench, short) = Bench::idle();
    let lock = fs::read_to_string(bench.term.profile.join("daemon.lock")).unwrap();
    let mut steps = vec![ready()];
    steps.push(text("stop-type", "/stop"));
    steps.push(keys("stop-enter", &["Enter"]));
    steps.push(wait_for("stopped", "Unknown command: /stop"));
    steps.push(text("daemon-type", "/daemon"));
    steps.push(wait_for("menu", "No commands match"));
    steps.push(keys("daemon-enter", &["Enter"]));
    steps.push(wait_for("daemon", "Unknown command: /daemon"));
    steps.extend(shell::exit_by_ctrl_c_twice());
    let capture = bench.launch(&[], &steps);
    let plain = recorded_rows(STOP, "notBackground", 1, "stop-after1");
    // The row suggests /loop, the closest command this shell has.
    let unknown = recorded_row(&plain, "∷ Unknown command: /stop");
    assert!(
        has_row(capture.screen("stopped"), &unknown),
        "{}",
        shown(capture.screen("stopped")).join("\n")
    );
    let menu = recorded_rows(DAEMON, "serviceRunning", 0, "daemon-typed");
    let none = recorded_row(&menu, "  No commands match");
    assert!(has_row(capture.screen("menu"), &none));
    let daemon = recorded_rows(DAEMON, "serviceRunning", 0, "daemon-after1");
    let unknown = recorded_row(&daemon, "∷ Unknown command: /daemon");
    assert!(has_row(capture.screen("daemon"), &unknown));
    bench.owned.record();
    assert_eq!(
        fs::read_to_string(bench.term.profile.join("daemon.lock")).unwrap(),
        lock
    );
    let entries = listed(&bench, &["agents", "--json"]);
    assert!(
        entries.iter().any(|entry| entry["id"] == short.as_str()),
        "{entries:?}"
    );
    bench.owned.end();
}

/// AC8 (slash-daemon-120x40.json, `noService`): with no service `/daemon` is unknown, its words
/// named in a second notice, and it starts none.
#[test]
fn daemon_is_unknown_with_no_service_and_starts_none() {
    let bench = scripted(&[], &[]);
    let mut steps = vec![ready()];
    steps.extend(slash("daemon", "/daemon status"));
    steps.push(wait_for("daemon", "Args from unknown skill"));
    steps.extend(shell::exit_by_ctrl_c_twice());
    let capture = bench
        .term
        .launch_with(&[], &bench.workspace, SIZE, &steps, &bench.extra());
    let rows = recorded_rows(DAEMON, "noService", 0, "daemonargs-after1");
    for start in ["∷ Unknown command: /daemon", "∷ Args from unknown skill"] {
        let recorded = recorded_row(&rows, start);
        assert!(has_row(capture.screen("daemon"), &recorded), "{recorded}");
    }
    assert!(!bench.term.profile.join("daemon.lock").exists());
}

/// The permission mode the shell has goes with the Session, to the worker that takes it and to the
/// one that wakes it after a stop (slash-background-120x40.json `expected.job.respawnFlags`).
#[test]
fn a_backgrounded_sessions_permission_mode_survives_a_stop_and_a_wake() {
    let bench = scripted(&["HELLO-DONE"], &[]);
    let mut steps = vec![wait_for("composer", "plan mode on")];
    steps.extend(turn("hello", "Say hello.", "HELLO-DONE"));
    steps.extend(slash("bg", "/background"));
    let mut seen = None;
    let (capture, owned) = handed_over(&bench, &["--permission-mode", "plan"], steps, || {
        let short = idle_session(&bench)["id"].as_str().unwrap().to_owned();
        let first = wait_for_value(Duration::from_secs(60), "the first worker's screen", || {
            Some(text_of(&bench.console(&short))).filter(|text| text.contains("plan mode on"))
        });
        assert!(bench.piped(&["stop", &short]).status.success());
        let answer = bench.control(json!({"op": "wake", "short": short, "cols": 120, "rows": 40}));
        assert_eq!(answer["ok"], true, "{answer}");
        let woken = wait_for_value(Duration::from_secs(60), "the woken screen", || {
            // The footer is drawn after the conversation above it.
            Some(text_of(&bench.console(&short)))
                .filter(|text| text.contains("HELLO-DONE") && text.contains("plan mode on"))
        });
        seen = Some((first, woken));
    });
    assert_eq!(capture.exit_code(), 0);
    seen.expect("the check ran");
    owned.end();
}

/// A mock whose target Model calls Bash with `command`, then answers with `replies`.
fn calling(command: &str, replies: &[&str], extra: &[&str]) -> Bench {
    calling_after(None, bash(command), replies, extra)
}

/// The call of Bash with `command`.
fn bash(command: &str) -> (&'static str, Value) {
    let input = json!({"command": command, "description": "Wait and print"});
    ("Bash", input)
}

/// A mock whose target Model says `announced`, when given, before it calls `tool` with `input`,
/// then answers with `replies`.
fn calling_after(
    announced: Option<&str>,
    (tool, input): (&'static str, Value),
    replies: &[&str],
    extra: &[&str],
) -> Bench {
    let input = input.to_string();
    let replies: Vec<String> = replies.iter().map(|reply| (*reply).to_owned()).collect();
    let extra: Vec<String> = extra.iter().map(|arg| (*arg).to_owned()).collect();
    Bench::with(move |_, folder| {
        let mut args: Vec<String> = ["--target-model", MAIN_MODEL, "--reply", "ok"]
            .map(str::to_owned)
            .into();
        args.extend(extra);
        let mut call = common::mock::tool_use_script("msg_call", "toolu_slash", tool, &input);
        if let Some(text) = announced {
            // The text is the reply's first block: its three events come before the call's.
            let said = common::mock::text_script("msg_call", text);
            let said: Vec<&str> = said.split_inclusive("\n\n").collect();
            let second = call.replace(r#""index":0"#, r#""index":1"#);
            let (start, rest) = second.split_once("\n\n").unwrap();
            call = format!("{start}\n\n{}{rest}", said[1..4].concat());
        }
        let mut scripts = vec![call];
        for (index, reply) in replies.iter().enumerate() {
            scripts.push(common::mock::text_script(&format!("msg_{index}"), reply));
        }
        for (index, script) in scripts.into_iter().enumerate() {
            let path = folder.join(format!("reply-{index}.sse"));
            fs::write(&path, script).unwrap();
            args.extend([
                "--queue-events".to_owned(),
                path.to_str().unwrap().to_owned(),
            ]);
        }
        args
    })
}

/// The tool_use and tool_result blocks of a request, by their type.
fn tool_blocks(request: &Value) -> Vec<String> {
    (request["messages"].as_array().unwrap().iter())
        .filter_map(|message| message["content"].as_array())
        .flatten()
        .filter_map(|block| block["type"].as_str())
        .filter(|kind| kind.starts_with("tool_"))
        .map(str::to_owned)
        .collect()
}

/// Edge (slash-background-120x40.json, `busyTool`): `/background` while a call runs hands the
/// Session over at once; the call's command ends with the shell, and the background Session asks
/// again without the call. The shell's `--allowedTools` goes with it.
#[test]
fn background_while_a_call_runs_leaves_the_call_behind() {
    let bench = calling("ping -n 60 127.0.0.1", &["AFTER-TOOL"], &[]);
    let mut steps = vec![
        ready(),
        text("run-type", "Run it."),
        keys("run-enter", &["Enter"]),
        shell::wait_for("running", "ping -n 60"),
    ];
    steps.extend(slash("bg", "/background"));
    let mut seen = None;
    let (capture, owned) = handed_over(&bench, &["--allowedTools", "Bash"], steps, || {
        let entry = idle_or_working(&bench);
        let session = entry["sessionId"].as_str().unwrap().to_owned();
        let fork = journal_with(&bench, &session, "AFTER-TOOL");
        let job = bench.job(entry["id"].as_str().unwrap());
        seen = Some((job, fork, other_journals(&bench, &session)));
    });
    assert_eq!(capture.exit_code(), 0);
    let (job, fork, others) = seen.expect("the check ran");
    let requests = main_requests(&bench.mock);
    assert_eq!(conversation(&requests[1]), [said("user", "Run it.")]);
    assert_eq!(tool_blocks(&requests[1]), Vec::<String>::new());
    assert!(!fork.contains("toolu_slash"), "{fork}");
    let [original] = &others[..] else {
        panic!("one journal besides the fork: {others:?}")
    };
    assert!(original.contains("toolu_slash"), "{original}");
    assert!(!original.contains("tool_result"), "{original}");
    let flags = job["respawnFlags"].to_string();
    assert!(flags.contains("\"--allowedTools\",\"Bash\""), "{flags}");
    owned.end();
}

/// A Model often announces a call in the reply that makes it: `/background` while that call runs
/// leaves the whole reply behind, and the background Session asks again (chunk-5gvh4fmz.js `lPn`
/// and `CWr`).
#[test]
fn background_while_an_announced_call_runs_asks_again() {
    let command = "ping -n 60 127.0.0.1";
    let announced = Some("I will run it.");
    let bench = calling_after(announced, bash(command), &["AFTER-TOOL"], &[]);
    let mut steps = vec![
        ready(),
        text("run-type", "Run it."),
        keys("run-enter", &["Enter"]),
        shell::wait_for("running", command),
    ];
    steps.extend(slash("bg", "/background"));
    let mut seen = None;
    let (capture, owned) = handed_over(&bench, &["--allowedTools", "Bash"], steps, || {
        let entry = idle_or_working(&bench);
        let session = entry["sessionId"].as_str().unwrap().to_owned();
        seen = Some(journal_with(&bench, &session, "AFTER-TOOL"));
    });
    assert_eq!(capture.exit_code(), 0);
    let fork = seen.expect("the check ran");
    assert!(!fork.contains("I will run it."), "{fork}");
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2);
    assert_eq!(conversation(&requests[1]), [said("user", "Run it.")]);
    owned.end();
}

/// The background Session goes on with the Turn as the shell would have: the context its
/// UserPromptSubmit hook gave goes with the prompt again without another run of that hook, and
/// the Stop hook runs when the Turn ends.
#[test]
fn a_handed_over_turn_keeps_its_hooks() {
    let bench = scripted(&["HELD-DONE", "SECOND-DONE"], &["--manual-ticks"]);
    let hook = |command: &str| json!([{"hooks": [{"type": "command", "command": command}]}]);
    let hooks = json!({"hooks": {
        "UserPromptSubmit": hook("echo HOOK-CONTEXT; echo prompt >> hooks.txt"),
        "Stop": hook("echo stop >> hooks.txt"),
    }});
    bench.term.write_settings(&hooks.to_string());
    let mut steps = vec![
        ready(),
        text("hello-type", "Say hello."),
        keys("hello-enter", &["Enter"]),
        running(),
    ];
    steps.extend(slash("bg", "/background"));
    let (capture, owned) = handed_over_once_asked(&bench, &[], steps, || {
        let entry = idle_or_working(&bench);
        let session = entry["sessionId"].as_str().unwrap().to_owned();
        wait_for_value(Duration::from_secs(60), "the background reply", || {
            bench.mock.tick(6);
            let (_, text) = bench.journal(&session)?;
            text.contains("SECOND-DONE").then_some(())
        });
        idle_session(&bench);
    });
    assert_eq!(capture.exit_code(), 0);
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2);
    for (index, request) in requests.iter().enumerate() {
        let request = request.to_string();
        assert_eq!(
            request.matches("HOOK-CONTEXT").count(),
            1,
            "{index}: {request}"
        );
    }
    let ran = fs::read_to_string(bench.workspace.join("hooks.txt")).unwrap();
    assert_eq!(
        ran.split_whitespace().collect::<Vec<_>>(),
        ["prompt", "stop"]
    );
    owned.end();
}

/// `/background` while a UserPromptSubmit hook still looks at the prompt never waits for the hook
/// (slash-background-hook-120x40.json). With no prompt before this one there is nothing to
/// background: the notice row says so and the Turn goes on. A later prompt is left behind: no
/// journal holds it, nobody sends it, and the background Session waits for a prompt.
#[test]
fn background_leaves_a_prompt_behind_while_its_hook_looks_at_it() {
    let bench = scripted(&["FIRST-DONE", "SECOND-DONE"], &[]);
    let hook = "n=first; test -e first && n=second; touch $n;                 until test -e go-$n; do sleep 0.1; done; echo HOOK-CONTEXT";
    let hooks = json!({"hooks": {"UserPromptSubmit": [{"hooks": [
        {"type": "command", "command": hook}
    ]}]}});
    bench.term.write_settings(&hooks.to_string());
    let file = |name: &str| bench.workspace.join(name);
    let nothing = recorded_rows(HOOK, "firstPrompt", 0, "bg-after1");
    let nothing = recorded_row(&nothing, "        ");
    let mut steps = vec![
        ready(),
        text("hello-type", "Say hello."),
        keys("hello-enter", &["Enter"]),
        checkpoint(wait_for("first", "esc to interrupt")),
    ];
    steps.extend(slash("early", "/background"));
    steps.push(checkpoint(wait_for("nothing", &nothing)));
    steps.push(wait_for("hello", "FIRST-DONE"));
    steps.push(wait_gone("idle", "esc to interrupt"));
    steps.push(text("again-type", "Say it again."));
    steps.push(keys("again-enter", &["Enter"]));
    steps.push(checkpoint(wait_for("second", "esc to interrupt")));
    steps.extend(slash("bg", "/background"));
    let mut seen = None;
    let (capture, owned) = handed_over_at(&bench, &[], steps, |label| match label {
        "first" | "second" => wait_for_value(Duration::from_secs(60), "the hook", || {
            file(label).exists().then_some(())
        }),
        "nothing" => {
            assert_eq!(main_requests_of(&bench), 0);
            fs::write(file("go-first"), "").unwrap();
        }
        "check" => {
            let entry = idle_session(&bench);
            let session = entry["sessionId"].as_str().unwrap().to_owned();
            let copy = journal_with(&bench, &session, "FIRST-DONE");
            seen = Some((entry, copy, other_journals(&bench, &session)));
        }
        _ => {}
    });
    assert_eq!(capture.exit_code(), 0);
    let (entry, copy, others) = seen.expect("the check ran");
    let listed = recorded_rows(HOOK, "laterPrompt", 1, "out");
    for key in ["status", "state"] {
        let recorded = recorded_row(&listed, &format!("    \"{key}\""));
        let value = entry[key].as_str().unwrap();
        assert!(recorded.contains(&format!("\"{value}\"")), "{key}: {entry}");
    }
    let [original] = &others[..] else {
        panic!("one journal besides the copy: {others:?}")
    };
    for journal in [&copy, original] {
        assert!(journal.contains("HOOK-CONTEXT"), "{journal}");
        assert!(!journal.contains("Say it again."), "{journal}");
    }
    assert_eq!(main_requests_of(&bench), 1);
    owned.end();
}

/// `/background` while the reply to a finished call is awaited keeps the call and its result, and
/// the background Session asks for that reply again.
#[test]
fn background_after_a_call_keeps_its_result_and_asks_again() {
    let bench = calling(
        "echo KEPT-OUTPUT",
        &["HELD-DONE", "SECOND-DONE"],
        &["--manual-ticks"],
    );
    let mut steps = vec![
        ready(),
        text("run-type", "Run it."),
        keys("run-enter", &["Enter"]),
        bench.tick("call", 6),
        shell::wait_for("ran", "KEPT-OUTPUT"),
    ];
    steps.extend(slash("bg", "/background"));
    let mut seen = None;
    let (capture, owned) = handed_over(&bench, &["--allowedTools", "Bash"], steps, || {
        let entry = idle_or_working(&bench);
        let session = entry["sessionId"].as_str().unwrap().to_owned();
        let fork = wait_for_value(Duration::from_secs(60), "the background reply", || {
            bench.mock.tick(6);
            bench
                .journal(&session)
                .map(|(_, text)| text)
                .filter(|text| text.contains("SECOND-DONE"))
        });
        seen = Some(fork);
    });
    assert_eq!(capture.exit_code(), 0);
    let fork = seen.expect("the check ran");
    assert!(fork.contains("toolu_slash"), "{fork}");
    let requests = main_requests(&bench.mock);
    let last = requests.last().unwrap();
    assert_eq!(tool_blocks(last), ["tool_use", "tool_result"]);
    assert_eq!(conversation(last), [said("user", "Run it.")]);
    owned.end();
}

/// The one background Session the profile lists, once it does.
fn idle_or_working(bench: &Bench) -> Value {
    wait_for_value(Duration::from_secs(60), "a background Session", || {
        let entries = listed(bench, &["agents", "--json", "--all"]);
        (entries.into_iter()).find(|entry| entry["kind"] == "background")
    })
}

/// Ends the worker of `short` from outside, as a crash does, and waits for its replacement's
/// Session to wait at its prompt.
fn crash_and_restart(bench: &mut Bench, short: &str) {
    let old = bench.status(short, "idle")["pid"].clone();
    let roster = fs::read_to_string(bench.term.profile.join("daemon/roster.json")).unwrap();
    let roster: Value = serde_json::from_str(&roster).unwrap();
    let worker = &roster["workers"][short];
    let (pid, started) = (&worker["pid"], &worker["procStart"]);
    let pid = pid.as_u64().expect("the worker's id") as u32;
    assert!(processes::end_with(pid, started.as_u64().unwrap(), 0xC0DE));
    // The ended process leaves its registration behind.
    wait_for_value(Duration::from_secs(60), "the restarted Session", || {
        let entries = fs::read_dir(bench.term.profile.join("sessions")).ok()?;
        (entries.flatten())
            .filter_map(|entry| fs::read_to_string(entry.path()).ok())
            .filter_map(|text| serde_json::from_str::<Value>(&text).ok())
            .find(|record| {
                record["jobId"] == short && record["status"] == "idle" && record["pid"] != old
            })
    });
    bench.owned.record();
}

/// Attaches to `short`, sends `prompt` and returns the screen it opened with and the request the
/// Turn made.
fn asked(bench: &mut Bench, short: &str, prompt: &str) -> (Json, Value) {
    let mut steps = vec![wait_for("attached", "plan mode on")];
    steps.extend(slash("again", prompt));
    steps.push(keys("detach", &["Ctrl+Z"]));
    steps.push(wait_exit("gone"));
    let capture = bench.launch(&["attach", short], &steps);
    // The answer reads as the one before it, so the request tells that the prompt went out.
    let request = wait_for_value(Duration::from_secs(60), "the prompt's request", || {
        (main_requests(&bench.mock).into_iter().rev())
            .find(|request| conversation(request).contains(&said("user", prompt)))
    });
    bench.status(short, "idle");
    (capture.screen("attached").clone(), request)
}

/// A crashed worker of a handed-over Session comes back with the options its job keeps, the
/// shell's launch options and permission mode (slash-background-120x40.json
/// `expected.job.respawnFlags`; chunk-dmyq58fg.js `gt`, which restarts a Session with a journal
/// under its job's `respawnFlags`), also after a stop and a wake.
#[test]
fn a_restarted_handed_over_session_takes_the_shells_options_again() {
    let mut bench = Bench::new(&["--target-model", MAIN_MODEL, "--reply", "DONE-AGAIN"]);
    // The service starts outside the captures.
    let seed = bench.bg("SEED");
    bench.status(&seed, "idle");
    let args = [
        "--permission-mode",
        "plan",
        "--disallowedTools",
        "Bash",
        "--append-system-prompt",
        "APPENDED-RULE",
    ];
    let mut steps = vec![wait_for("composer", "plan mode on")];
    steps.extend(turn("hello", "Say hello.", "DONE-AGAIN"));
    steps.extend(slash("bg", "/background"));
    steps.push(wait_exit("gone"));
    let capture = bench.launch(&args, &steps);
    let short = short_on(capture.screen("gone"));
    bench.status(&short, "idle");

    let taken = |screen: &Json, request: &Value| {
        let rows = shown(screen).join("\n");
        assert!(rows.contains("plan mode on"), "{rows}");
        let system = request["system"].to_string();
        assert!(system.contains("APPENDED-RULE"), "{system}");
        let tools: Vec<&str> = (request["tools"].as_array().unwrap().iter())
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        assert!(tools.contains(&"Read"), "{tools:?}");
        assert!(!tools.contains(&"Bash"), "{tools:?}");
    };
    crash_and_restart(&mut bench, &short);
    let (screen, request) = asked(&mut bench, &short, "After the crash.");
    taken(&screen, &request);

    assert!(bench.piped(&["stop", &short]).status.success());
    let answer = bench.control(json!({"op": "wake", "short": short, "cols": 120, "rows": 40}));
    assert_eq!(answer["ok"], true, "{answer}");
    crash_and_restart(&mut bench, &short);
    let (screen, request) = asked(&mut bench, &short, "After the wake.");
    taken(&screen, &request);
    bench.owned.end();
}

/// Runs the shell with `args` through `steps`, leaves it for the agent view with Left, runs
/// `check` while the view shows, and ends the view. A call that waits for the file `release` in
/// the Workspace ends at the step `waits`.
fn left_for_the_view(
    bench: &Bench,
    args: &[&str],
    steps: Vec<Step>,
    more: Vec<Step>,
    mut check: impl FnMut(),
) -> (Capture, Owned) {
    left_for_the_view_at(bench, args, steps, more, |label| match label {
        "waits" => fs::write(bench.workspace.join("release"), "").unwrap(),
        "view" => check(),
        _ => {}
    })
}

/// [`left_for_the_view`], which gives `at` the label of each step taken, `view` once the view
/// shows.
fn left_for_the_view_at(
    bench: &Bench,
    args: &[&str],
    mut steps: Vec<Step>,
    more: Vec<Step>,
    mut at: impl FnMut(&str),
) -> (Capture, Owned) {
    steps.push(shell::quick(keys("left-key", &["Left"])));
    steps.extend(more);
    steps.push(checkpoint(wait_for("view", "enter to return")));
    steps.extend(shell::exit_by_ctrl_c_twice());
    let mut owned = Owned {
        profile: bench.term.profile.clone(),
        recorded: Vec::new(),
        readers: Vec::new(),
    };
    let capture = bench.term.launch_observed(
        args,
        &bench.workspace,
        SIZE,
        &steps,
        &bench.extra(),
        |record| {
            let label = record["label"].str();
            if label != "view" {
                return at(label);
            }
            owned.record();
            at(label);
            owned.record();
        },
    );
    assert_eq!(capture.exit_code(), 0);
    (capture, owned)
}

/// The row that says that a Left waits (agent-view-leaving-120x40.json).
const WAITS: &str = "∷ Backgrounding after the current tool finishes…";

/// agent-view-leaving-120x40.json, `ten-seconds`: Left while a Turn waits for its reply says that
/// it waits; after ten seconds the view opens all the same, and the background Session asks again
/// for the unanswered prompt.
#[test]
fn left_while_a_turn_runs_asks_again_in_the_background() {
    let bench = scripted(&["HELD-DONE", "SECOND-DONE"], &["--manual-ticks"]);
    let steps = vec![
        ready(),
        text("hello-type", "Say hello."),
        keys("hello-enter", &["Enter"]),
        wait_for("running", "esc to interrupt"),
    ];
    let more = vec![wait_for("waits", WAITS)];
    let mut seen = None;
    let (capture, owned) = left_for_the_view(&bench, &[], steps, more, || {
        let session = wait_for_value(Duration::from_secs(60), "the background request", || {
            (main_requests(&bench.mock).len() == 2).then_some(())?;
            let entries = listed(&bench, &["agents", "--json", "--all"]);
            let entry = (entries.into_iter()).find(|entry| entry["kind"] == "background")?;
            Some(entry["sessionId"].as_str()?.to_owned())
        });
        seen = Some(wait_for_value(
            Duration::from_secs(60),
            "the background reply",
            || {
                bench.mock.tick(6);
                let (_, text) = bench.journal(&session)?;
                text.contains("SECOND-DONE").then_some(text)
            },
        ));
    });
    let waited = capture.snapshot_time("view") - capture.snapshot_time("waits");
    assert!((9_000..30_000).contains(&waited), "waited for {waited} ms");
    let fork = seen.expect("the check ran");
    assert!(!fork.contains("HELD-DONE"), "{fork}");
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2);
    assert_eq!(conversation(&requests[1]), [said("user", "Say hello.")]);
    owned.end();
}

/// Leaves a shell with Left while a call of its Turn runs, once the steps `before` have passed;
/// the call ends when the shell says that it waits. The background Session's journal when it holds
/// the last of `replies`, and the requests.
fn left_in_a_call(before: &[Step], replies: &[&str]) -> (String, Vec<Value>) {
    let bench = calling("until test -f release; do sleep 0.1; done", replies, &[]);
    let mut steps = vec![
        ready(),
        text("run-type", "Run it."),
        keys("run-enter", &["Enter"]),
        wait_for("running", "until test -f release"),
    ];
    steps.extend_from_slice(before);
    let more = vec![shell::quick(wait_for("waits", WAITS))];
    let mut seen = None;
    let args = ["--allowedTools", "Bash"];
    let (_, owned) = left_for_the_view(&bench, &args, steps, more, || {
        let entry = idle_or_working(&bench);
        let session = entry["sessionId"].as_str().unwrap().to_owned();
        seen = Some(journal_with(&bench, &session, replies.last().unwrap()));
    });
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 1 + replies.len());
    assert_eq!(tool_blocks(&requests[1]), ["tool_use", "tool_result"]);
    assert_eq!(conversation(&requests[1]), [said("user", "Run it.")]);
    owned.end();
    (seen.expect("the check ran"), requests)
}

/// agent-view-actions-120x40.json, `shell-tool`: Left while a call runs says that it waits; once
/// the call has ended the view opens, and the background Session goes on with its result. The shell
/// sends no request after it.
#[test]
fn left_while_a_call_runs_takes_its_result_to_the_view() {
    let (fork, _) = left_in_a_call(&[], &["AFTER-TOOL"]);
    assert_eq!(fork.matches("\"tool_result\"").count(), 1, "{fork}");
}

/// agent-view-leaving-120x40.json, `queued-in-call`: a prompt that waits for the Turn goes along.
/// The background Session answers the Turn and then sends the prompt, once; the recorded one sends
/// it with the call's result.
#[test]
fn left_takes_a_waiting_prompt_to_the_background() {
    let mut before = slash("next", "NEXT_PROMPT").to_vec();
    before.push(wait_for("queued", "Press up to edit queued messages"));
    let (_, requests) = left_in_a_call(&before, &["AFTER-TOOL", "AFTER-NEXT"]);
    let expected = [
        said("user", "Run it."),
        said("assistant", "AFTER-TOOL"),
        said("user", "NEXT_PROMPT"),
    ];
    assert_eq!(conversation(&requests[2]), expected);
}

/// What only a request of the main conversation holds: a sub-agent is offered no workflows.
const MAIN: &str = r#""name":"Workflow""#;

/// A reply of the Model in [`playing`].
enum Reply {
    Words(&'static str),
    /// Calls of tools with their input.
    Calls(Vec<(&'static str, Value)>),
    /// To a sub-agent, which waits for it for good.
    Never,
}

/// A mock whose target Model answers with `replies`, in order, which are given the folder that
/// holds the Workspace, with `notes` and `private` beside it, each with `one.txt` and `two.txt`.
fn playing(replies: impl FnOnce(&Path) -> Vec<Reply>, extra: &[&str]) -> Bench {
    let extra: Vec<String> = extra.iter().map(|arg| (*arg).to_owned()).collect();
    Bench::with(move |workspace, folder| {
        let root = workspace.parent().unwrap();
        for held in ["notes", "private"] {
            fs::create_dir(root.join(held)).unwrap();
            for name in ["one", "two"] {
                let text = format!("{held}-{name}\n").to_uppercase();
                fs::write(root.join(held).join(format!("{name}.txt")), text).unwrap();
            }
        }
        let mut args = ["--target-model", MAIN_MODEL, "--reply", "ok"]
            .map(str::to_owned)
            .to_vec();
        args.extend(extra);
        for (index, reply) in replies(root).into_iter().enumerate() {
            let message = format!("msg_{index}");
            let script = match reply {
                Reply::Words(text) => {
                    let said = common::mock::text_script(&message, text);
                    format!("@match {MAIN}\n\n{said}")
                }
                Reply::Calls(calls) => {
                    let calls: Vec<[String; 3]> = (calls.into_iter().enumerate())
                        .map(|(n, (tool, input))| {
                            let id = format!("toolu_{index}_{n}");
                            [id, tool.to_owned(), input.to_string()]
                        })
                        .collect();
                    let calls: Vec<(&str, &str, &str)> = (calls.iter())
                        .map(|[id, tool, input]| (&id[..], &tool[..], &input[..]))
                        .collect();
                    let called = common::mock::tool_uses_script(&message, &calls);
                    format!("@match {MAIN}\n\n{called}")
                }
                Reply::Never => {
                    let never = folder.join("never");
                    let said = common::mock::text_script(&message, "NEVER");
                    format!("@unless {MAIN}\n@hold {}\n\n{said}", never.display())
                }
            };
            let path = folder.join(format!("reply-{index}.sse"));
            fs::write(&path, script).unwrap();
            args.push("--queue-events".to_owned());
            args.push(path.to_str().unwrap().to_owned());
        }
        args
    })
}

/// The requests of the main conversations in [`playing`].
fn conversations(bench: &Bench) -> Vec<Value> {
    (main_requests(&bench.mock).into_iter())
        .filter(|request| request["tools"].to_string().contains(MAIN))
        .collect()
}

/// The call that prints the file `name` of the folder `root` with a command.
fn cat(root: &Path, name: &str) -> Reply {
    let file = root.join(name).to_string_lossy().replace('\\', "/");
    let input = json!({"command": format!("cat {file}"), "description": "Show the note"});
    Reply::Calls(vec![("Bash", input)])
}

/// The call that reads the file `name` of the folder `root`.
fn read(root: &Path, name: &str) -> Reply {
    let input = json!({"file_path": root.join(name)});
    Reply::Calls(vec![("Read", input)])
}

/// The steps that allow the folder of the file a call reads for the Session, once the call asks.
fn allow_folder() -> [Step; 4] {
    [
        wait_for("asked", "2. Yes, allow reading from"),
        keys("option", &["Down"]),
        wait_for("option-focus", "❯ 2. Yes, allow reading from"),
        keys("allow", &["Enter"]),
    ]
}

/// The steps that add `folder` to the Session's working directories.
fn add_folder(folder: &Path) -> Vec<Step> {
    let mut steps = slash("add", &format!("/add-dir {}", folder.display())).to_vec();
    steps.extend([
        wait_for("add-asked", "Yes, add it"),
        keys("add-option", &["Down"]),
        wait_for("add-focus", "❯ Yes, add it"),
        keys("add-choose", &["Enter"]),
        wait_for("add-how-long", "❯ 1. Yes, for this session"),
        keys("add-session", &["Enter"]),
        wait_for("added", "as a working directory"),
    ]);
    steps
}

/// The text of the last tool result in `request`.
fn last_result(request: &Value) -> String {
    let messages = request["messages"].as_array().unwrap();
    let result = (messages.iter())
        .filter_map(|message| message["content"].as_array())
        .flatten()
        .rfind(|block| block["type"] == "tool_result")
        .expect("a tool result");
    match &result["content"] {
        Value::String(text) => text.clone(),
        blocks => blocks.to_string(),
    }
}

/// The short id of the one background Session once it asks for a permission.
fn asking_session(bench: &Bench) -> String {
    let limit = Duration::from_secs(60);
    wait_for_value(limit, "a background Session that asks", || {
        let entries = listed(bench, &["agents", "--json", "--all"]);
        (entries.into_iter())
            .find(|entry| entry["kind"] == "background" && entry["status"] == "waiting")
            .map(|entry| entry["id"].as_str().unwrap().to_owned())
    })
}

/// The screen of the Session `short`, once it shows `wanted`.
fn screen_with(bench: &Bench, short: &str, wanted: &str) -> String {
    wait_for_value(Duration::from_secs(60), wanted, || {
        Some(text_of(&bench.console(short))).filter(|text| text.contains(wanted))
    })
}

/// slash-background-state-120x40.json, `rule`: what the person allowed for the Session goes along
/// with `/background`, and no more. The note of the allowed folder is shown without a question,
/// the one of another folder is asked for.
#[test]
fn a_handed_over_session_keeps_a_rule_of_the_shell_and_asks_for_the_rest() {
    let bench = playing(
        |root| {
            vec![
                read(root, "notes/one.txt"),
                Reply::Words("STARTED-DONE"),
                read(root, "notes/two.txt"),
                cat(root, "private/one.txt"),
            ]
        },
        &[],
    );
    let mut steps = vec![ready()];
    steps.extend(slash("run", "Run it."));
    steps.extend(allow_folder());
    steps.push(wait_for("started", "STARTED-DONE"));
    steps.extend(slash("bg", "/background Run it again."));
    let mut seen = None;
    let (capture, owned) = handed_over(&bench, &[], steps, || {
        let short = asking_session(&bench);
        let screen = screen_with(&bench, &short, "Do you want to proceed?");
        seen = Some((conversations(&bench), screen));
    });
    assert_eq!(capture.exit_code(), 0);
    let (requests, screen) = seen.expect("the check ran");
    assert_eq!(requests.len(), 4, "{screen}");
    assert!(last_result(&requests[3]).contains("NOTES-TWO"));
    assert!(screen.contains("/private/one.txt"), "{screen}");
    owned.end();
}

/// slash-background-state-120x40.json, `folder`: so does a folder added for the Session, which the
/// background Session names to its Model. The rule for the command covers it in no other folder.
#[test]
fn a_handed_over_session_keeps_a_folder_of_the_shell_and_asks_for_the_rest() {
    let bench = playing(
        |root| {
            vec![
                Reply::Words("STARTED-DONE"),
                cat(root, "notes/two.txt"),
                cat(root, "private/one.txt"),
            ]
        },
        &[],
    );
    let notes = bench.workspace.with_file_name("notes");
    let mut steps = vec![ready()];
    steps.extend(add_folder(&notes));
    steps.extend(turn("run", "Run it.", "STARTED-DONE"));
    steps.extend(slash("bg", "/background Run it again."));
    let mut seen = None;
    let args = ["--allowedTools", "Bash(cat *)"];
    let (capture, owned) = handed_over(&bench, &args, steps, || {
        let short = asking_session(&bench);
        let screen = screen_with(&bench, &short, "Do you want to proceed?");
        seen = Some((conversations(&bench), screen));
    });
    assert_eq!(capture.exit_code(), 0);
    let (requests, screen) = seen.expect("the check ran");
    assert_eq!(requests.len(), 3, "{screen}");
    assert!(last_result(&requests[2]).contains("NOTES-TWO"));
    assert!(screen.contains("/private/one.txt"), "{screen}");
    let told = requests[1]["messages"].to_string() + &requests[1]["system"].to_string();
    let folder = notes.to_string_lossy().replace('\\', r"\\");
    assert!(told.contains(&format!(r"directories:\n  - {folder}")));
    owned.end();
}

/// slash-background-state-120x40.json, `effort`: the first request of the background Session asks
/// for the effort the person set in the shell for this Session only, and its job keeps it.
#[test]
fn a_handed_over_session_keeps_the_effort_of_the_shell() {
    let bench = scripted(&["STARTED-DONE", "AGAIN-DONE"], &[]);
    let mut steps = vec![ready()];
    steps.extend(slash("effort", "/effort max"));
    steps.push(wait_for(
        "set",
        "Set effort level to max (this session only)",
    ));
    steps.extend(turn("run", "Run it.", "STARTED-DONE"));
    steps.extend(slash("bg", "/background Run it again."));
    let mut seen = None;
    let (capture, owned) = handed_over(&bench, &[], steps, || {
        let entry = idle_session(&bench);
        let session = entry["sessionId"].as_str().unwrap();
        journal_with(&bench, session, "AGAIN-DONE");
        seen = Some(bench.job(entry["id"].as_str().unwrap()));
    });
    assert_eq!(capture.exit_code(), 0);
    let job = seen.expect("the check ran");
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2);
    for request in &requests {
        assert_eq!(request["output_config"]["effort"], "max", "{request}");
    }
    let model = "anthropic::claude-opus-5-5";
    let kept = json!([
        "--effort",
        "max",
        "--model",
        model,
        "--permission-mode",
        "default"
    ]);
    assert_eq!(job["respawnFlags"], kept);
    owned.end();
}

/// slash-background-state-120x40.json, `rule`, `folder` and `effort`: the job keeps what the
/// person set, so the Session has it again after a stop.
#[test]
fn a_woken_handed_over_session_keeps_what_the_person_set() {
    let mut bench = playing(
        |root| {
            vec![
                Reply::Words("SEED-DONE"),
                read(root, "notes/one.txt"),
                Reply::Words("STARTED-DONE"),
                read(root, "notes/two.txt"),
                read(root, "private/two.txt"),
                Reply::Words("WOKEN-DONE"),
            ]
        },
        &[],
    );
    // The service starts outside the captures.
    let seed = bench.bg("SEED");
    bench.status(&seed, "idle");
    let private = bench.workspace.with_file_name("private");
    let mut steps = vec![ready()];
    steps.extend(slash("effort", "/effort max"));
    steps.push(wait_for("set", "Set effort level to max"));
    steps.extend(add_folder(&private));
    steps.extend(slash("run", "Run it."));
    steps.extend(allow_folder());
    steps.push(wait_for("started", "STARTED-DONE"));
    steps.extend(slash("bg", "/background"));
    steps.push(wait_exit("gone"));
    let capture = bench.launch(&[], &steps);
    let short = short_on(capture.screen("gone"));
    bench.status(&short, "idle");

    assert!(bench.piped(&["stop", &short]).status.success());
    let answer = bench.control(json!({"op": "wake", "short": short, "cols": 120, "rows": 40}));
    assert_eq!(answer["ok"], true, "{answer}");
    let mut steps = vec![wait_for("attached", "STARTED-DONE")];
    steps.extend(turn("again", "Run it again.", "WOKEN-DONE"));
    steps.push(keys("detach", &["Ctrl+Z"]));
    steps.push(wait_exit("detached"));
    bench.launch(&["attach", &short], &steps);
    let requests = conversations(&bench);
    assert_eq!(requests.len(), 6);
    assert!(last_result(&requests[4]).contains("NOTES-TWO"));
    assert!(last_result(&requests[5]).contains("PRIVATE-TWO"));
    assert_eq!(requests[5]["output_config"]["effort"], "max");
    bench.owned.end();
}

/// The files below `folder` that hold `wanted`.
fn files_with(folder: &Path, wanted: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files_with(&path, wanted));
        } else if fs::read(&path)
            .is_ok_and(|bytes| String::from_utf8_lossy(&bytes).contains(wanted))
        {
            found.push(path);
        }
    }
    found
}

/// What the person set goes to the service over its control pipe. The one file that holds it then
/// is in the job's folder, and nobody but the user has access to it.
#[test]
fn what_the_person_set_is_in_no_file_others_can_read() {
    let bench = playing(
        |root| vec![read(root, "notes/one.txt"), Reply::Words("STARTED-DONE")],
        &[],
    );
    let private = bench.workspace.with_file_name("private");
    let mut steps = vec![ready()];
    steps.extend(add_folder(&private));
    steps.extend(slash("run", "Run it."));
    steps.extend(allow_folder());
    steps.push(wait_for("started", "STARTED-DONE"));
    steps.extend(slash("bg", "/background"));
    let mut seen = None;
    let (capture, owned) = handed_over(&bench, &[], steps, || {
        let short = idle_session(&bench)["id"].as_str().unwrap().to_owned();
        let job = bench.term.profile.join("jobs").join(&short);
        let folder = private.to_string_lossy().replace('\\', r"\\");
        let kept = job.join("carried.json");
        let access = std::process::Command::new("icacls").arg(&kept).output();
        seen = Some((
            files_with(&bench.term.profile, "/notes/**"),
            files_with(&job, &folder),
            String::from_utf8_lossy(&access.unwrap().stdout).into_owned(),
            kept,
        ));
    });
    assert_eq!(capture.exit_code(), 0);
    let (rules, folders, access, kept) = seen.expect("the check ran");
    assert_eq!(rules, folders);
    assert_eq!(folders, [kept]);
    // One entry, the user's, and none the folder gives.
    assert_eq!(access.matches(":(").count(), 1, "{access}");
    assert!(!access.contains("(I)"), "{access}");
    owned.end();
}

/// The calls that make two tasks and start the first.
fn two_tasks() -> [Reply; 2] {
    let task = |subject: &str| json!({"subject": subject, "description": "What it is about"});
    [
        Reply::Calls(vec![
            ("TaskCreate", task("The first task")),
            ("TaskCreate", task("The second task")),
        ]),
        Reply::Calls(vec![(
            "TaskUpdate",
            json!({"taskId": "1", "status": "in_progress"}),
        )]),
    ]
}

/// slash-background-state-120x40.json, `left`: Left takes the task list along, with what the
/// tasks have come to.
#[test]
fn left_takes_the_task_list_to_the_background() {
    let mut bench = playing(
        |_| {
            let waits = json!({
                "command": "until test -f release; do sleep 0.1; done",
                "description": "Wait for it",
            });
            let mut replies: Vec<Reply> = two_tasks().into();
            replies.extend([
                Reply::Calls(vec![("Bash", waits)]),
                Reply::Calls(vec![("TaskList", json!({}))]),
                Reply::Words("LISTED-DONE"),
            ]);
            replies
        },
        &[],
    );
    bench.more = vec![("RYUZI_ENABLE_TODO_TOOLS", "true".into())];
    let mut steps = vec![ready()];
    steps.extend(slash("run", "Run it."));
    steps.push(wait_for("running", "until test -f release"));
    let more = vec![shell::quick(wait_for("waits", WAITS))];
    let args = ["--allowedTools", "Bash"];
    let (_, owned) = left_for_the_view(&bench, &args, steps, more, || {
        let session = idle_or_working(&bench)["sessionId"].clone();
        journal_with(&bench, session.as_str().unwrap(), "LISTED-DONE");
    });
    let requests = conversations(&bench);
    assert_eq!(requests.len(), 5);
    let tasks: Value = serde_json::from_str(&last_result(&requests[4])).unwrap();
    let shown: Vec<(&str, &str)> = (tasks.as_array().unwrap().iter())
        .map(|task| (&task["subject"], &task["status"]))
        .map(|(subject, status)| (subject.as_str().unwrap(), status.as_str().unwrap()))
        .collect();
    assert_eq!(
        shown,
        [
            ("The first task", "in_progress"),
            ("The second task", "pending")
        ]
    );
    owned.end();
}

/// slash-background-state-120x40.json, `tasks`: `/background` leaves the task list behind.
#[test]
fn background_leaves_the_task_list_behind() {
    let mut bench = playing(
        |_| {
            let mut replies: Vec<Reply> = two_tasks().into();
            replies.extend([
                Reply::Words("STARTED-DONE"),
                Reply::Calls(vec![("TaskList", json!({}))]),
                Reply::Words("LISTED-DONE"),
            ]);
            replies
        },
        &[],
    );
    bench.more = vec![("RYUZI_ENABLE_TODO_TOOLS", "true".into())];
    let mut steps = vec![ready()];
    steps.extend(turn("run", "Run it.", "STARTED-DONE"));
    steps.extend(slash("bg", "/background List them."));
    let (capture, owned) = handed_over(&bench, &[], steps, || {
        let session = idle_session(&bench)["sessionId"].clone();
        journal_with(&bench, session.as_str().unwrap(), "LISTED-DONE");
    });
    assert_eq!(capture.exit_code(), 0);
    let requests = conversations(&bench);
    assert_eq!(requests.len(), 5);
    assert_eq!(last_result(&requests[4]), "[]");
    owned.end();
}

/// slash-background-state-120x40.json, `picture`: a picture pasted into the prompt of
/// `/background` goes along as its marker alone.
#[test]
fn background_sends_a_pasted_picture_as_its_marker() {
    let mut bench = scripted(&["STARTED-DONE", "AGAIN-DONE"], &[]);
    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/brand/mark.png");
    let first = shell::clipboard_stand_in().display();
    bench.more = vec![
        ("PATH", format!(r"{first};C:\Windows\System32;C:\Windows")),
        ("CLIPBOARD_STAND_IN", format!("image={}", picture.display())),
    ];
    let mut steps = vec![ready()];
    steps.extend(turn("run", "Run it.", "STARTED-DONE"));
    steps.extend([
        text("bg-type", "/background Look at this "),
        shell::quick(keys("paste", &["Alt+v"])),
        wait_for("pasted", "Look at this [Image #1]"),
        keys("bg-enter", &["Enter"]),
    ]);
    let (capture, owned) = handed_over(&bench, &[], steps, || {
        let session = idle_session(&bench)["sessionId"].clone();
        journal_with(&bench, session.as_str().unwrap(), "AGAIN-DONE");
    });
    assert_eq!(capture.exit_code(), 0);
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2);
    let last = conversation(&requests[1]).pop().unwrap();
    assert_eq!(last, said("user", "Look at this [Image #1]"));
    assert!(!requests[1].to_string().contains(r#""type":"image""#));
    owned.end();
}

/// The summary of a command or a monitor that ended with the shell.
const STOPPED: &str = "Background shell command didn't finish before the previous session ended";

/// The texts of the last user message of `request` that tell of ended work.
fn told(request: &Value) -> Vec<String> {
    let message = (request["messages"].as_array().unwrap().iter())
        .rfind(|message| message["role"] == "user")
        .unwrap();
    let texts: Vec<String> = match &message["content"] {
        Value::String(text) => vec![text.clone()],
        blocks => (blocks.as_array().unwrap().iter())
            .filter_map(|block| block["text"].as_str().map(str::to_owned))
            .collect(),
    };
    (texts.into_iter())
        .filter(|text| text.contains("<task-notification>"))
        .collect()
}

/// The journals of workflow runs in the folder of the Session `session`.
fn run_journals(bench: &Bench, session: &str) -> Vec<PathBuf> {
    let (journal, _) = bench.journal(session).expect("the Session's journal");
    let runs = journal.with_extension("").join("subagents/workflows");
    (fs::read_dir(runs).into_iter().flatten().flatten())
        .map(|run| run.path().join("journal.jsonl"))
        .filter(|journal| journal.is_file())
        .collect()
}

/// slash-background-state-120x40.json, `work` and `work-stops`: the background Session draws a
/// row for each piece of work that ended with the shell and tells its Model of it: of a command
/// in a Turn of its own, of the agents and workflows in one more, as a running Session tells of
/// their ends. The recorded command and sub-agent go on instead; Ryuzi's end with the shell.
#[test]
fn a_handed_over_session_is_told_of_the_work_that_ended_with_the_shell() {
    let script = "export const meta = { name: 'held-one', description: 'One held agent', \
                  phases: [{ title: 'Wait' }] };\nphase('Wait');\n\
                  return await agent('Hold on.', { label: 'held-agent' });\n";
    let bench = playing(
        |_| {
            let command = json!({"command": "sleep 300", "description": "Held shell",
                "run_in_background": true});
            let agent = json!({"description": "Held helper", "prompt": "Hold on.",
                "subagent_type": "general-purpose", "run_in_background": true});
            vec![
                Reply::Calls(vec![
                    ("Bash", command),
                    ("Agent", agent),
                    ("Workflow", json!({"script": script})),
                ]),
                Reply::Words("STARTED-DONE"),
                Reply::Never,
                Reply::Never,
                Reply::Words("TOLD-ONE"),
                Reply::Words("TOLD-TWO"),
            ]
        },
        &[],
    );
    let mut steps = vec![ready()];
    steps.extend(turn("run", "Run it.", "STARTED-DONE"));
    steps.extend(slash("bg", "/background"));
    let mut seen = None;
    let args = ["--allowedTools", "Bash", "Agent", "Workflow"];
    let (capture, owned) = handed_over(&bench, &args, steps, || {
        let entry = idle_or_working(&bench);
        let session = entry["sessionId"].as_str().unwrap();
        journal_with(&bench, session, "TOLD-TWO");
        let screen = screen_with(&bench, entry["id"].as_str().unwrap(), "TOLD-TWO");
        seen = Some((run_journals(&bench, session), screen));
    });
    assert_eq!(capture.exit_code(), 0);
    let (runs, screen) = seen.expect("the check ran");
    let requests = conversations(&bench);
    assert_eq!(requests.len(), 4, "{screen}");
    let (first, second) = (told(&requests[2]), told(&requests[3]));
    assert_eq!((first.len(), second.len()), (1, 2), "{first:?} {second:?}");
    let agent = "Background agent \"Held helper\" didn't finish before the previous session ended";
    let workflow = "Background workflow \"One held agent\" was checkpointed for the background \
                    fork but could not be resumed";
    for (told, summary, status) in [
        (&first[0], STOPPED, "stopped"),
        (&second[0], agent, "failed"),
        (&second[1], workflow, "failed"),
    ] {
        assert!(told.contains(&format!("<summary>{summary}")), "{told}");
        assert!(told.contains(&format!("<status>{status}</status>")));
        let shown = screen.replace('\n', " ");
        assert!(shown.contains(&format!("● {summary}")), "{screen}");
    }
    // The call it names can resume the run: the Session has what the run's agents gave.
    let [run] = &runs[..] else {
        panic!("{runs:?}");
    };
    let run = run.parent().unwrap().file_name().unwrap().to_str().unwrap();
    let resume = format!("resumeFromRunId: \"{run}\"");
    assert!(second[1].contains("Workflow({scriptPath: \""), "{second:?}");
    assert!(second[1].contains(&resume), "{second:?}");
    owned.end();
}

/// slash-background-state-120x40.json, `work-stops`: a monitor that ended with the shell gets its
/// row after the Turn of the prompt given with the command and no Turn of its own; the Model is
/// told of it with the request that follows.
#[test]
fn a_handed_over_session_is_told_of_a_monitor_with_the_next_request() {
    let bench = playing(
        |_| {
            let monitor = json!({"command": "sleep 300", "description": "Watch the log",
                "persistent": true});
            vec![
                Reply::Calls(vec![("ToolSearch", json!({"query": "select:Monitor"}))]),
                Reply::Calls(vec![("Monitor", monitor)]),
                Reply::Words("STARTED-DONE"),
                Reply::Words("AGAIN-DONE"),
                Reply::Words("NEXT-DONE"),
            ]
        },
        &[],
    );
    let mut steps = vec![ready()];
    steps.extend(turn("run", "Run it.", "STARTED-DONE"));
    steps.extend(slash("bg", "/background Run it again."));
    let mut seen = None;
    let args = ["--allowedTools", "Bash", "Monitor"];
    let (capture, owned) = handed_over(&bench, &args, steps, || {
        let short = idle_session(&bench)["id"].as_str().unwrap().to_owned();
        let screen = screen_with(&bench, &short, STOPPED);
        let before = conversations(&bench).len();
        let mut steps = vec![wait_for("attached", STOPPED)];
        steps.extend(turn("next", "Go on.", "NEXT-DONE"));
        steps.push(keys("detach", &["Ctrl+Z"]));
        steps.push(wait_exit("detached"));
        bench.launch(&["attach", &short], &steps);
        seen = Some((screen, before));
    });
    assert_eq!(capture.exit_code(), 0);
    let (screen, before) = seen.expect("the check ran");
    assert_eq!(before, 4, "{screen}");
    assert!(screen.find("AGAIN-DONE") < screen.find(STOPPED), "{screen}");
    let requests = conversations(&bench);
    assert!(!requests[3].to_string().contains(STOPPED));
    let next = requests[4]["messages"].to_string();
    assert!(next.contains(STOPPED), "{next}");
    assert!(next.find(STOPPED) < next.find("Go on."), "{next}");
    assert!(next.contains("<status>stopped</status>"), "{next}");
    owned.end();
}

/// The steps that ask for a reply whose words have come and which goes on.
fn words_come(bench: &Bench) -> Vec<Step> {
    // The events of a text reply up to its words.
    let tick = format!("{}/__mock/tick?n=3", bench.mock.base_url());
    let mut steps = slash("hello", "Say hello.").to_vec();
    steps.push(shell::post("words", &tick));
    // Only a whole block of words is drawn; the spinner counts them as they come.
    steps.push(wait_for("replying", "tokens)"));
    steps
}

/// slash-background-state-120x40.json, `cut`: `/background` once words of a reply had come asks
/// for the reply from its start, and the words are left behind.
#[test]
fn background_during_a_reply_asks_for_all_of_it_again() {
    let bench = scripted(&["FIRST-WORDS", "SECOND-DONE"], &["--manual-ticks"]);
    let mut steps = vec![ready()];
    steps.extend(words_come(&bench));
    steps.extend(slash("bg", "/background"));
    let (capture, owned) = handed_over(&bench, &[], steps, || {
        let session = idle_or_working(&bench)["sessionId"].clone();
        wait_for_value(Duration::from_secs(60), "the background reply", || {
            bench.mock.tick(6);
            let (_, text) = bench.journal(session.as_str().unwrap())?;
            text.contains("SECOND-DONE").then_some(())
        });
    });
    assert_eq!(capture.exit_code(), 0);
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2);
    assert_eq!(conversation(&requests[1]), [said("user", "Say hello.")]);
    assert!(!requests[1].to_string().contains("FIRST-WORDS"));
    owned.end();
}

/// agent-view-leaving-120x40.json, `words` (its case r-text): Left once words of a reply had
/// come hands them over, and the background Session asks its Model to go on from there.
#[test]
fn left_during_a_reply_goes_on_from_the_words_that_had_come() {
    let bench = scripted(&["FIRST-WORDS", "SECOND-DONE"], &["--manual-ticks"]);
    let mut steps = vec![ready()];
    steps.extend(words_come(&bench));
    let (_, owned) = left_for_the_view(&bench, &[], steps, Vec::new(), || {
        let session = idle_or_working(&bench)["sessionId"].clone();
        wait_for_value(Duration::from_secs(60), "the background reply", || {
            bench.mock.tick(6);
            let (_, text) = bench.journal(session.as_str().unwrap())?;
            text.contains("SECOND-DONE").then_some(())
        });
    });
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2);
    assert_eq!(conversation(&requests[1]), [said("user", "Say hello.")]);
    let messages = requests[1]["messages"].to_string();
    let (prompt, words) = (messages.find("Say hello."), messages.find("FIRST-WORDS"));
    assert!(words.is_some() && prompt < words, "{messages}");
    owned.end();
}

/// The steps that delete, in /permissions, the allow rule whose row starts with `rule`.
fn delete_rule(rule: &str) -> Vec<Step> {
    let mut steps = slash("rules", "/permissions").to_vec();
    steps.extend([
        wait_for("rules-open", "Add a new rule"),
        keys("rules-list", &["Down"]),
        keys("rules-first", &["Down"]),
        wait_for("rule", &format!("❯ {rule}")),
        keys("rule-enter", &["Enter"]),
        wait_for("rule-asked", "Delete allow rule?"),
        keys("rule-yes", &["Up"]),
        wait_for("rule-focus", "❯ Yes, delete"),
        keys("rule-delete", &["Enter"]),
        wait_gone("rule-gone", "Delete allow rule?"),
        keys("rules-close", &["Escape"]),
        wait_gone("rules-closed", "Add a new rule"),
    ]);
    steps
}

/// The steps that remove `folder`, the one added, from the Session's working directories.
fn remove_folder(folder: &Path) -> Vec<Step> {
    let mut steps = slash("folders", "/permissions").to_vec();
    steps.extend([
        wait_for("folders-open", "Add a new rule"),
        keys("folders-tab", &["Right", "Right", "Right"]),
        wait_for("folders-list", "Add directory…"),
        keys("folders-top", &["Down"]),
        keys("folders-first", &["Down"]),
        wait_for("folder", &format!("❯ {}", folder.display())),
        keys("folder-enter", &["Enter"]),
        wait_for("folder-asked", "no longer have access"),
        keys("folder-yes", &["Up"]),
        wait_for("folder-focus", "❯ Yes, remove"),
        keys("folder-remove", &["Enter"]),
        wait_gone("folder-gone", "no longer have access"),
        keys("folders-close", &["Escape"]),
        wait_gone("folders-closed", "Add directory…"),
    ]);
    steps
}

/// The steps that submit `prompt`, whose call asks, and refuse it.
fn refused(label: &str, prompt: &str) -> Vec<Step> {
    let question = "Do you want to proceed?";
    let mut steps = slash(label, prompt).to_vec();
    steps.extend([
        wait_for(&format!("{label}-asked"), question),
        keys(&format!("{label}-escape"), &["Escape"]),
        wait_gone(&format!("{label}-gone"), question),
    ]);
    steps
}

/// What the person takes back in the background Session stays taken back: a stop and a wake bring
/// neither the rules, that of the launch options among them, nor the folder again. The reference's
/// wake gives them again (slash-background-state-120x40.json, `removed`).
#[test]
fn what_is_taken_back_in_the_background_stays_so_after_a_wake() {
    let mut bench = playing(
        |root| {
            vec![
                Reply::Words("SEED-DONE"),
                read(root, "notes/one.txt"),
                Reply::Words("STARTED-DONE"),
                read(root, "notes/two.txt"),
                read(root, "private/two.txt"),
                Reply::Calls(vec![("Bash", json!({"command": "mkdir made"}))]),
            ]
        },
        &[],
    );
    // The service starts outside the captures.
    let seed = bench.bg("SEED");
    bench.status(&seed, "idle");
    let private = bench.workspace.with_file_name("private");
    let mut steps = vec![ready()];
    steps.extend(add_folder(&private));
    steps.extend(slash("run", "Run it."));
    steps.extend(allow_folder());
    steps.push(wait_for("started", "STARTED-DONE"));
    steps.extend(slash("bg", "/background"));
    steps.push(wait_exit("gone"));
    let capture = bench.launch(&["--allowedTools", "Bash(mkdir *)"], &steps);
    let short = short_on(capture.screen("gone"));
    bench.status(&short, "idle");
    let mut steps = vec![wait_for("attached", "STARTED-DONE")];
    steps.extend(delete_rule("Bash(mkdir *)"));
    steps.extend(delete_rule("Read(//"));
    steps.extend(remove_folder(&private));
    steps.push(keys("detach", &["Ctrl+Z"]));
    steps.push(wait_exit("detached"));
    bench.launch(&["attach", &short], &steps);

    assert!(bench.piped(&["stop", &short]).status.success());
    let answer = bench.control(json!({"op": "wake", "short": short, "cols": 120, "rows": 40}));
    assert_eq!(answer["ok"], true, "{answer}");
    let mut steps = vec![wait_for("woken", "STARTED-DONE")];
    steps.extend(refused("rule-again", "Show the note."));
    steps.extend(refused("folder-again", "Show the other."));
    steps.extend(refused("launch-again", "Make it."));
    steps.push(keys("detach", &["Ctrl+Z"]));
    steps.push(wait_exit("detached"));
    let capture = bench.launch(&["attach", &short], &steps);
    for (label, file) in [
        ("rule-again-asked", r"notes\two.txt"),
        ("folder-again-asked", r"private\two.txt"),
        ("launch-again-asked", "mkdir made"),
    ] {
        let rows = shown(capture.screen(label)).join("\n");
        assert!(rows.contains(file), "{label}: {rows}");
    }
    assert_eq!(conversations(&bench).len(), 6);
    bench.owned.end();
}

/// A rule of the launch options that the person deleted in the shell does not come again with them:
/// the background Session asks. The other rule goes along.
#[test]
fn a_rule_of_the_launch_deleted_in_the_shell_does_not_go_along() {
    let bench = playing(
        |_| {
            let call = |command: &str| Reply::Calls(vec![("Bash", json!({"command": command}))]);
            vec![
                Reply::Words("STARTED-DONE"),
                call("touch kept"),
                call("mkdir made"),
            ]
        },
        &[],
    );
    let mut steps = vec![ready()];
    steps.extend(turn("run", "Run it.", "STARTED-DONE"));
    steps.extend(delete_rule("Bash(mkdir *)"));
    steps.extend(slash("bg", "/background Run it again."));
    let mut screen = String::new();
    let args = ["--allowedTools", "Bash(mkdir *) Bash(touch *)"];
    let (capture, owned) = handed_over(&bench, &args, steps, || {
        screen = screen_with(&bench, &asking_session(&bench), "Do you want to proceed?");
    });
    assert_eq!(capture.exit_code(), 0);
    assert!(screen.contains("mkdir made"), "{screen}");
    let made = |name: &str| bench.workspace.join(name).exists();
    assert!(made("kept") && !made("made"));
    owned.end();
}

/// A task list longer than a mebibyte goes along whole.
#[test]
fn left_takes_a_long_task_list_along() {
    // Each of these characters takes six bytes of the state.
    let about = "\u{1}".repeat(180_000);
    let mut bench = playing(
        |_| {
            let task = json!({"subject": "The long task", "description": about});
            let waits = json!({
                "command": "until test -f release; do sleep 0.1; done",
                "description": "Wait for it",
            });
            let begun = json!({"taskId": "1", "status": "in_progress"});
            vec![
                Reply::Calls(vec![("TaskCreate", task)]),
                Reply::Calls(vec![("Bash", waits)]),
                Reply::Calls(vec![("TaskUpdate", begun)]),
                Reply::Words("LISTED-DONE"),
            ]
        },
        &[],
    );
    bench.more = vec![("RYUZI_ENABLE_TODO_TOOLS", "true".into())];
    let mut steps = vec![ready()];
    steps.extend(slash("run", "Run it."));
    steps.push(wait_for("running", "until test -f release"));
    let more = vec![shell::quick(wait_for("waits", WAITS))];
    let args = ["--allowedTools", "Bash"];
    let mut kept = None;
    let (_, owned) = left_for_the_view(&bench, &args, steps, more, || {
        let session = idle_or_working(&bench)["sessionId"].clone();
        let session = session.as_str().unwrap();
        journal_with(&bench, session, "LISTED-DONE");
        let file = bench.term.profile.join(format!("tasks/{session}/1.json"));
        kept = Some(serde_json::from_str::<Value>(&fs::read_to_string(file).unwrap()).unwrap());
    });
    let requests = conversations(&bench);
    assert_eq!(requests.len(), 4);
    let updated = last_result(&requests[3]);
    assert!(updated.starts_with("Updated task #1"), "{updated}");
    let kept = kept.expect("the check ran");
    assert_eq!(kept["status"], "in_progress");
    assert!(kept["description"] == about.as_str(), "the description");
    owned.end();
}

/// Left while the words of a reply come in: when that reply and its call end before the service
/// has taken the Session, the copy holds both, and the Model is not told that the words are lost.
#[test]
fn a_reply_that_ended_before_the_shell_was_left_is_not_told_of_as_lost() {
    let (replies, extra) = (["SECOND-DONE"], ["--manual-ticks"]);
    // A call that starts no process: the shell waits only some seconds for the service's word.
    let call = ("ToolSearch", json!({"query": "select:Monitor"}));
    let mut bench = calling_after(Some("FIRST-WORDS"), call, &replies, &extra);
    bench.more = vec![("RYUZI_TEST_DAEMON_FAULT", "before-ack".into())];
    let mut steps = vec![ready()];
    steps.extend(words_come(&bench));
    let more = vec![checkpoint(wait_for("moving", "Moving to the background…"))];
    let mut done = false;
    let (_, owned) = left_for_the_view_at(&bench, &[], steps, more, |label| match label {
        "moving" => {
            wait_for_value(Duration::from_secs(20), "the call's result", || {
                bench.mock.tick(6);
                let result = |text: &String| text.contains(r#""tool_result""#);
                other_journals(&bench, "").iter().any(result).then_some(())
            });
            fs::write(bench.term.profile.join("release"), "").unwrap();
        }
        "view" => {
            let session = idle_or_working(&bench)["sessionId"].clone();
            wait_for_value(Duration::from_secs(60), "the background reply", || {
                bench.mock.tick(6);
                let (_, text) = bench.journal(session.as_str().unwrap())?;
                text.contains("SECOND-DONE").then_some(())
            });
            done = true;
        }
        _ => {}
    });
    assert!(done);
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2);
    assert_eq!(tool_blocks(&requests[1]), ["tool_use", "tool_result"]);
    let messages = requests[1]["messages"].to_string();
    assert_eq!(messages.matches("FIRST-WORDS").count(), 1, "{messages}");
    assert!(!messages.contains("partial-reply"), "{messages}");
    owned.end();
}

/// slash-background-state-120x40.json, `work-stops`: the prompt given with the command comes
/// before the notices of ended work, also where it waits for the Session's tool servers.
#[test]
fn the_prompt_given_with_the_command_comes_before_the_notices() {
    let bench = playing(
        |_| {
            let command = json!({"command": "sleep 300", "description": "Held shell",
                "run_in_background": true});
            vec![
                Reply::Calls(vec![("Bash", command)]),
                Reply::Words("STARTED-DONE"),
                Reply::Words("AGAIN-DONE"),
                Reply::Words("TOLD-DONE"),
            ]
        },
        &[],
    );
    let servers = json!({"mcpServers": {"slow": {
        "command": mcp_peer::peer(), "args": ["--delay-list"],
    }}});
    fs::write(bench.workspace.join("servers.json"), servers.to_string()).unwrap();
    let mut steps = vec![ready()];
    steps.extend(turn("run", "Run it.", "STARTED-DONE"));
    steps.extend(slash("bg", "/background Run it again."));
    let args = ["--mcp-config", "servers.json", "--allowedTools", "Bash"];
    let (capture, owned) = handed_over(&bench, &args, steps, || {
        let session = idle_or_working(&bench)["sessionId"].clone();
        journal_with(&bench, session.as_str().unwrap(), "TOLD-DONE");
    });
    assert_eq!(capture.exit_code(), 0);
    let requests = conversations(&bench);
    assert_eq!(requests.len(), 4);
    let notices: Vec<usize> = requests.iter().map(|request| told(request).len()).collect();
    assert_eq!(notices, [0, 0, 0, 1]);
    assert!(requests[2].to_string().contains("Run it again."));
    owned.end();
}

/// The Session's process died once its journal held a notice of ended work, before the job's folder
/// said so: the next one does not tell it again.
#[test]
fn a_notice_told_before_a_crash_is_not_told_again() {
    let mut bench = playing(
        |_| {
            let command = json!({"command": "sleep 300", "description": "Held shell",
                "run_in_background": true});
            vec![
                Reply::Words("SEED-DONE"),
                Reply::Calls(vec![("Bash", command)]),
                Reply::Words("STARTED-DONE"),
                Reply::Words("TOLD-DONE"),
                Reply::Words("NEXT-DONE"),
            ]
        },
        &[],
    );
    // The service starts outside the captures.
    let seed = bench.bg("SEED");
    bench.status(&seed, "idle");
    let mut steps = vec![ready()];
    steps.extend(turn("run", "Run it.", "STARTED-DONE"));
    steps.extend(slash("bg", "/background"));
    steps.push(wait_exit("gone"));
    let capture = bench.launch(&["--allowedTools", "Bash"], &steps);
    let short = short_on(capture.screen("gone"));
    let session = bench.status(&short, "idle")["sessionId"].clone();
    journal_with(&bench, session.as_str().unwrap(), "TOLD-DONE");
    let profile = Profile::at(&bench.term.profile);
    let limit = Duration::from_secs(60);
    let mut left = wait_for_value(limit, "the notice to be used up", || {
        daemon::carried(&profile, &short).filter(|left| left.ended.is_empty())
    });
    let texts = told(&conversations(&bench)[3]);
    assert_eq!(texts.len(), 1);
    left.ended = vec![Notices { texts, asks: true }];
    daemon::keep_carried(&profile, &short, &left).unwrap();
    crash_and_restart(&mut bench, &short);
    let mut steps = vec![wait_for("attached", "TOLD-DONE")];
    steps.extend(turn("next", "Go on.", "NEXT-DONE"));
    steps.push(keys("detach", &["Ctrl+Z"]));
    steps.push(wait_exit("detached"));
    bench.launch(&["attach", &short], &steps);
    let requests = conversations(&bench);
    assert_eq!(requests.len(), 5);
    let messages = requests[4]["messages"].to_string();
    assert_eq!(messages.matches(STOPPED).count(), 1, "{messages}");
    bench.owned.end();
}
