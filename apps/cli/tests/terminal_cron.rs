//! The Cron tools' jobs in the interactive shell on a Windows pseudo console, driven through
//! `tools/conpty-capture` against the mock Provider (seam AS2, with the requests of AS3): the
//! replay of fixtures/background/cron-fire-120x40.json (F12 R73). A one-shot job whose minute
//! comes while the shell is idle runs its prompt as a Turn, shown as a row with its time, and the
//! list is then empty; a recurring job runs at two matches and stays listed. The test compares the
//! screen after the fire minute, not the second the job fires at. Beside it the replay of
//! cron-durable-120x40.json: a job that an earlier Session saved runs in a new shell, and one
//! that came with a repository once its folder is trusted.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;
use std::process::Command;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, forward, keys, keys_apart, observe_text, row, sleep, text, tree,
    wait_exit, wait_for, wait_for_within, wait_gone, Probe, Step, PRODUCT, VERSION,
};
use ryuzi_engine::adapters::output::process;
use ryuzi_engine::domain::cron;
use serde_json::{json, Value};

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "claude-opus-5-5";

/// The recorded case `name` of a job that its own Session runs.
fn recorded(name: &str) -> Json {
    case_of("background/cron-fire-120x40.json", name)
}

/// The recorded case `name` of durable jobs.
fn durable(name: &str) -> Json {
    case_of("background/cron-durable-120x40.json", name)
}

fn case_of(fixture: &str, name: &str) -> Json {
    let fixture = common::fixture(fixture);
    let cases = fixture["cases"].array();
    cases
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap()
        .clone()
}

/// The case's scripted replies as the mock's queue, a one-shot CronCreate's cron set to
/// `pinned`.
fn queue(case: &Json, pinned: &str) -> Vec<String> {
    let replies = case["scriptedReplies"].array();
    let scripts = replies.iter().enumerate();
    scripts
        .map(|(n, reply)| {
            let message = format!("msg_cron_{n}");
            match reply.get("toolUse") {
                Some(call) => {
                    let mut input: Value = serde_json::from_str(&call["input"].to_text()).unwrap();
                    if input["recurring"] == false {
                        input["cron"] = pinned.into();
                    }
                    tool_use_script(
                        &message,
                        call["id"].str(),
                        call["name"].str(),
                        &input.to_string(),
                    )
                }
                None => text_script(&message, reply["text"].str()),
            }
        })
        .collect()
}

/// A shell launch of a recorded case: its probe, workspace and mock.
struct Shell {
    probe: Probe,
    ws: std::path::PathBuf,
    mock: MockProvider,
}

impl Shell {
    /// The workspace trusted, manual mode as recorded (`disableAutoMode`), and the mock
    /// answering the Model from `queue`, `{ws}` in it the workspace.
    fn new(queue: &[String]) -> Shell {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        probe.write_settings("{\"theme\": \"auto\", \"disableAutoMode\": \"disable\"}\n");
        let root = probe.dir("mock");
        let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
        for (index, script) in queue.iter().enumerate() {
            let path = root.join(format!("queue-{}.sse", index + 1));
            fs::write(&path, script.replace("{ws}", &forward(&ws))).unwrap();
            args.extend(["--queue-events".to_owned(), path.display().to_string()]);
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&root, &args);
        Shell { probe, ws, mock }
    }

    fn run(&self, steps: &[Step]) -> common::shell::Capture {
        self.run_with(&[], steps)
    }

    fn run_with(&self, args: &[&str], steps: &[Step]) -> common::shell::Capture {
        let extra = [("ANTHROPIC_BASE_URL", self.mock.base_url())];
        let args = [&["--model", MODEL], args].concat();
        self.probe.launch_with(&args, &self.ws, SIZE, steps, &extra)
    }

    /// Makes the workspace a git repository whose one commit holds all that is in it.
    fn commit(&self) {
        let who = ["user.name=Probe", "user.email=probe@example.invalid"];
        let commit = ["-c", who[0], "-c", who[1], "commit", "-q", "-m", "Add it"];
        for args in [&["init", "-q", "-b", "main"][..], &["add", "-A"], &commit] {
            let mut git = Command::new("git");
            git.args(args).current_dir(&self.ws);
            for home in ["HOME", "USERPROFILE"] {
                git.env(home, &self.probe.home);
            }
            let status = git.env("GIT_CONFIG_NOSYSTEM", "1").status().unwrap();
            assert!(status.success(), "git {args:?}");
        }
    }
}

/// Saves the jobs a case starts with in the workspace, as an earlier Session left them.
fn save_jobs(shell: &Shell, case: &Json) {
    let seed = case["seed"][".claude/scheduled_tasks.json"].to_text();
    let mut seed: Value = serde_json::from_str(&seed).unwrap();
    let now = process::now_ms() as i64;
    let (hour, minute) = (now - 3_600_000, now / 60_000 * 60_000);
    let project = shell.ws.display().to_string();
    for task in seed["tasks"].as_array_mut().unwrap() {
        for (member, masked, value) in [
            ("createdAt", "{seed - 3600 s}", json!(hour)),
            (
                "lastFiredAt",
                "{the whole minute before the seed}",
                json!(minute),
            ),
            ("createdInProject", "{ws}", json!(project)),
        ] {
            if let Some(member) = task.get_mut(member) {
                assert_eq!(*member, masked);
                *member = value;
            }
        }
    }
    let folder = shell.ws.join(".ryuzi");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("scheduled_tasks.json"), seed.to_string()).unwrap();
}

/// Waits at most `timeout_ms` for a Turn's `reply`, and then for the end of that Turn, which can
/// come a while after its reply: the snapshot `label` is of the idle shell.
fn replied(label: &str, reply: &str, timeout_ms: u64) -> [Step; 2] {
    [
        wait_for_within(&format!("{label} reply"), reply, timeout_ms),
        wait_gone(label, "Working…"),
    ]
}

/// The steps up to the scheduling reply.
fn schedule(reply: &str) -> Vec<Step> {
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("start-idle", 1000),
        text("type", "Schedule it."),
        keys("submit", &["Enter"]),
    ];
    steps.extend(replied("schedule", reply, 20_000));
    steps
}

/// The steps that ask for the list and wait for `reply`.
fn list(reply: &str) -> Vec<Step> {
    let mut steps = vec![
        text("type-list", "List the jobs."),
        keys("submit-list", &["Enter"]),
    ];
    steps.extend(replied("list", reply, 20_000));
    steps
}

/// The recorded rows of step `label` between the prompt and the composer, with what a run
/// changes written in: the cron the recording pinned as `cron`, `{id1}` as `id`, `{clock}` and
/// `{fireTime}` by `clocks` and `fires` in order. Completion rows, whose verbs and times are
/// observations, are left out.
fn rows(
    case: &Json,
    label: &str,
    cron_text: (&str, &str),
    id: &str,
    clocks: &[String],
    fires: &[String],
) -> Vec<(usize, String)> {
    // The step of the last launch, where a case has more than one.
    let observed = &case["observed"];
    let steps = match observed.get("launches") {
        Some(launches) => launches.array().last().unwrap()["steps"].array(),
        None => observed["steps"].array(),
    };
    let step = steps
        .iter()
        .find(|step| step["label"].str() == label)
        .unwrap();
    let Json::Object(rows) = &step["rows"] else {
        panic!("no rows in {label}")
    };
    let (mut clocks, mut fires) = (clocks.iter(), fires.iter());
    rows.iter()
        .map(|(at, text)| (at.parse::<usize>().unwrap(), text.str().to_owned()))
        .filter(|(at, text)| (6..36).contains(at) && !text.starts_with("✻ "))
        .map(|(at, text)| {
            let mut text = text.replace(cron_text.0, cron_text.1).replace("{id1}", id);
            while text.contains("{clock}") {
                text = text.replacen("{clock}", clocks.next().unwrap(), 1);
            }
            while text.contains("{fireTime}") {
                text = text.replacen("{fireTime}", fires.next().unwrap(), 1);
            }
            (at, text)
        })
        .collect()
}

/// The screen's rows at `expected`'s places, and every other row between the prompt and the
/// composer that is not a completion row blank.
fn assert_rows(screen: &Json, expected: &[(usize, String)], label: &str) {
    for at in 6..36 {
        let shown = row(screen, at);
        match expected.iter().find(|(row, _)| *row == at) {
            Some((_, text)) => assert_eq!(&shown, text, "{label} row {at}"),
            None => assert!(
                shown.is_empty() || shown.starts_with("✻ "),
                "{label} row {at}: {shown}"
            ),
        }
    }
}

/// The ID the CronCreate row of `screen` names after `Scheduled `.
fn job_id(screen: &Json) -> String {
    let rows = screen["rows"].strings();
    let line = rows
        .iter()
        .find_map(|line| line.split_once("Scheduled "))
        .unwrap_or_else(|| panic!("no Scheduled row: {rows:#?}"))
        .1;
    let id = line.split(' ').next().unwrap().to_owned();
    assert!(
        id.len() == 8 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
        "{id}"
    );
    id
}

/// The bodies of the requests the Model got.
fn model_requests(mock: MockProvider) -> Vec<Value> {
    mock.finish()
        .iter()
        .map(|record| serde_json::from_str::<Value>(record["bodyUtf8"].str()).unwrap())
        .filter(|body| body["model"] == MODEL)
        .collect()
}

/// The local time `at` (milliseconds since the Unix epoch) as the shell's rows show a next run.
fn clock(at: i64) -> String {
    cron::clock_at(
        at as f64,
        process::now_ms() as i64,
        &process::local_offset_ms,
    )
}

/// The local time `at` as the fired row shows it.
fn fire_time(at: i64) -> String {
    cron::shown(at as f64, &process::local_offset_ms)
}

/// The first whole local minute at least 30 seconds ahead that is not :00 or :30, and the cron
/// that pins it.
fn target() -> (i64, String) {
    let now = process::now_ms() as i64 + 30_000;
    let mut at = (now / 60_000 + 1) * 60_000;
    let local = |at: i64| at + process::local_offset_ms(at);
    while (local(at) / 60_000) % 30 == 0 {
        at += 60_000;
    }
    (at, cron::pinning(at, &process::local_offset_ms))
}

/// cron-fire-120x40.json, fire-once: the job's row names its ID and next run; at its minute an
/// idle shell shows '∷ Running scheduled task (…)', sends the prompt as the user's text and shows
/// the reply; the list then has no job.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_one_shot_job_runs_its_prompt_at_its_minute() {
    let case = recorded("fire-once");
    let (at, pinned) = target();
    let shell = Shell::new(&queue(&case, &pinned));
    let wait = (at - process::now_ms() as i64).max(0) as u64 + 60_000;
    let mut steps = schedule("SCHEDULED-ONCE");
    steps.extend(replied("fired", "FIRE-WORD-REPLY", wait));
    steps.extend(list("LISTED-AFTER-FIRE"));
    steps.extend(exit_by_ctrl_c_twice());
    // As the row of the creation shows it, which is before any midnight the wait crosses.
    let clocks = [clock(at)];
    let capture = shell.run(&steps);
    let recorded_cron = {
        let steps = case["observed"]["steps"].array();
        let step = steps.iter().find(|step| step["label"].str() == "schedule");
        let line = step.unwrap()["rows"]["8"].str().to_owned();
        let inner = line.split_once('(').unwrap().1;
        inner.split_once(':').unwrap().0.to_owned()
    };
    let id = job_id(capture.screen("schedule"));
    let fires = [fire_time(at)];
    for label in ["fired", "list"] {
        let expected = rows(
            &case,
            label,
            (&recorded_cron, &pinned),
            &id,
            &clocks,
            &fires,
        );
        assert_rows(capture.screen(label), &expected, label);
    }
    // The fired Turn's request ends with the prompt as the user's text, and the list's result
    // is the empty list.
    let requests = model_requests(shell.mock);
    let fired = requests
        .iter()
        .find(|body| {
            let last = body["messages"].as_array().unwrap().last().unwrap();
            last["content"][0]["text"] == "Say the fire word."
        })
        .expect("the fired prompt was sent");
    let last = fired["messages"].as_array().unwrap().last().unwrap();
    assert_eq!(last["role"], "user");
    assert_eq!(last["content"].as_array().unwrap().len(), 1);
    let listed = requests.last().unwrap();
    let result = listed["messages"].as_array().unwrap().last().unwrap();
    assert_eq!(result["content"][0]["content"], "No scheduled jobs.");
}

/// cron-fire-120x40.json, fire-recurring: a job of every minute runs its prompt at two matches,
/// each shown with its time, and the list still shows it, recurring and session-only, with its
/// next run. Leaving the shell asks about it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_recurring_job_runs_at_each_match_and_stays_listed() {
    let case = recorded("fire-recurring");
    let shell = Shell::new(&queue(&case, ""));
    let mut steps = schedule("SCHEDULED-EVERY");
    steps.extend(replied("tick1", "TICK-ONE-REPLY", 100_000));
    steps.extend(replied("tick2", "TICK-TWO-REPLY", 100_000));
    steps.extend(list("LISTED-AFTER-TICKS"));
    steps.extend([
        keys_apart("ask", &["Ctrl+C", "Ctrl+C"], 100),
        wait_for("exit-2", "3. Stay"),
        keys("choose", &["1"]),
        wait_exit("gone"),
    ]);
    let capture = shell.run(&steps);
    assert_eq!(capture.exit_code(), 0);
    let recorded = case["observed"]["steps"].array();
    let asked = (recorded.iter())
        .find(|step| step["label"].str() == "exit-2")
        .unwrap();
    for at in 28..SIZE.1 {
        let want = asked["rows"].get(&at.to_string());
        let want = want.map_or(String::new(), |text| {
            text.str().replace("{rule120}", &"─".repeat(SIZE.0))
        });
        assert_eq!(row(capture.screen("exit-2"), at), want, "row {at}");
    }
    let id = job_id(capture.screen("schedule"));
    let screen = capture.screen("list");
    let (fires, clocks) = times(screen);
    assert_eq!((fires.len(), clocks.len()), (2, 2), "{screen:?}");
    // The job runs at two matches, a minute apart.
    assert_ne!(fires[0], fires[1]);
    let expected = rows(
        &case,
        "list",
        ("* * * * *", "* * * * *"),
        &id,
        &clocks,
        &fires,
    );
    assert_rows(screen, &expected, "list");
    // Two fired Turns sent the prompt as the user's text.
    assert_eq!(fired(&model_requests(shell.mock), TICK), 2);
}

/// The run times and the next runs `screen` shows, read back from the rows themselves: each must
/// be a clock or a date and clock of this run; their order and count are the recording's.
fn times(screen: &Json) -> (Vec<String>, Vec<String>) {
    let shown = screen["rows"].strings();
    let fires = shown
        .iter()
        .filter_map(|line| line.strip_prefix("∷ Running scheduled task ("))
        .map(|rest| rest.trim_end().trim_end_matches(')').to_owned());
    // A next run reads 'h:mm AM' or 'h:mm PM'.
    let next = |rest: &str| {
        let end = rest.find(" AM").or_else(|| rest.find(" PM")).unwrap() + 3;
        rest[..end].to_owned()
    };
    let clocks = shown
        .iter()
        .filter_map(|line| line.split_once("next run "))
        .map(|(_, rest)| next(rest));
    (fires.collect(), clocks.collect())
}

/// The prompt of the recorded every-minute jobs.
const TICK: &str = "Say the tick word.";

/// How many requests end with a job's `prompt` as a text of the user's, which stands after the
/// reminders in a Session's first message.
fn fired(requests: &[Value], prompt: &str) -> usize {
    let ends = requests.iter().filter(|body| {
        let mut messages = body["messages"].as_array().unwrap().iter().rev();
        let last = messages.find(|message| message["role"] == "user").unwrap();
        let mut texts = last["content"].as_array().into_iter().flatten();
        texts.any(|block| block["text"] == prompt)
    });
    ends.count()
}

/// cron-durable-120x40.json, recurring: a new shell runs the job of every minute that an earlier
/// Session saved at its next two matches, with the rows of a job of its own, and lists it with
/// its next run. It holds the workspace's lock meanwhile and gives it up when it exits.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_recurring_job_of_an_earlier_session_runs_in_a_new_shell() {
    let case = durable("recurring");
    let shell = Shell::new(&queue(&case, ""));
    save_jobs(&shell, &case);
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    steps.extend(replied("tick1", "TICK-ONE-REPLY", 100_000));
    steps.extend(replied("tick2", "TICK-TWO-REPLY", 100_000));
    steps.extend(list("LISTED-JOBS"));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = shell.run(&steps);
    let screen = capture.screen("list");
    let (fires, clocks) = times(screen);
    assert_eq!((fires.len(), clocks.len()), (2, 1), "{screen:?}");
    assert_ne!(fires[0], fires[1]);
    for label in ["tick2", "list"] {
        let expected = rows(&case, label, ("", ""), "", &clocks, &fires);
        assert_rows(capture.screen(label), &expected, label);
    }
    let folder = shell.ws.join(".ryuzi");
    let left: Value =
        serde_json::from_slice(&fs::read(folder.join("scheduled_tasks.json")).unwrap()).unwrap();
    assert!(left["tasks"][0]["lastFiredAt"].as_i64().unwrap() % 60_000 != 0);
    assert!(!folder.join("scheduled_tasks.lock").exists());
    let requests = model_requests(shell.mock);
    assert_eq!(fired(&requests, TICK), 2);
    let listed = requests.last().unwrap()["messages"].as_array().unwrap();
    let text = listed.last().unwrap()["content"][0]["content"].as_str();
    let start = "00000101 \u{2014} Every minute (recurring), next run ";
    assert!(text.unwrap().starts_with(start), "{text:?}");
}

/// cron-durable-120x40.json, demo: a durable job that one shell's Model makes runs in the next
/// shell opened on the workspace, once the first one ended.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_durable_job_runs_in_the_shell_after_the_one_that_made_it() {
    let case = durable("demo");
    let shell = Shell::new(&queue(&case, ""));
    let mut steps = schedule("SAVED-JOB");
    steps.extend(exit_by_ctrl_c_twice());
    let made = shell.run(&steps);
    assert!(times(made.screen("schedule")).0.is_empty());
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    steps.extend(replied("tick1", "TICK-ONE-REPLY", 100_000));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = shell.run(&steps);
    let screen = capture.screen("tick1");
    let expected = rows(&case, "tick1", ("", ""), "", &[], &times(screen).0);
    assert_rows(screen, &expected, "tick1");
    assert_eq!(fired(&model_requests(shell.mock), TICK), 1);
}

/// cron-durable-120x40.json, repo-untrusted: a job that came with a git repository, as a person
/// wrote it, does not run before the user trusts the folder. While the trust dialog is open, and
/// after a No, nothing was asked of the Model, written or locked; after a Yes the job runs at
/// once, in the mode the shell started in.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_repositorys_job_runs_only_once_its_folder_is_trusted() {
    let case = durable("repo-untrusted");
    let shell = Shell::new(&queue(&case, ""));
    shell.probe.seed_profile(&[]);
    save_jobs(&shell, &case);
    shell.commit();
    let folder = shell.ws.join(".ryuzi");
    let saved = || fs::read(folder.join("scheduled_tasks.json")).unwrap();
    let before = saved();
    let edits = ["--permission-mode", "acceptEdits"];
    let declined = shell.run_with(
        &edits,
        &[
            wait_for("trust", "Accessing workspace:"),
            observe_text("runs", "Running scheduled task", 2_000),
            keys("no", &["Enter"]),
            wait_exit("exit"),
        ],
    );
    assert!(!declined.waited("runs"));
    assert_eq!(tree(&folder), ["scheduled_tasks.json"]);
    assert_eq!(saved(), before);
    assert!(!shell.ws.join("made.txt").exists());
    let mut steps = vec![
        wait_for("trust", "Accessing workspace:"),
        keys("down", &["Down"]),
        wait_for("yes", "❯ Yes, I trust this folder"),
        keys("accept", &["Enter"]),
    ];
    steps.extend(replied("start", "REPO-JOB-REPLY", 20_000));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = shell.run_with(&edits, &steps);
    let screen = capture.screen("start");
    let expected = rows(&case, "start", ("", ""), "", &[], &times(screen).0);
    assert_rows(screen, &expected, "start");
    assert_eq!(fs::read(shell.ws.join("made.txt")).unwrap(), b"made\n");
    // The second launch's Turn alone: one request for the prompt, one with the Write's result.
    let requests = model_requests(shell.mock);
    let ran = fired(&requests, "Say the repository word.");
    assert_eq!((requests.len(), ran), (2, 1));
}
