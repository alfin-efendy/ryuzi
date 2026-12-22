//! The Cron tools' jobs in the interactive shell on a Windows pseudo console, driven through
//! `tools/conpty-capture` against the mock Provider (seam AS2, with the requests of AS3): the
//! replay of fixtures/background/cron-fire-120x40.json (F12 R73). A one-shot job whose minute
//! comes while the shell is idle runs its prompt as a Turn, shown as a row with its time, and the
//! list is then empty; a recurring job runs at two matches and stays listed. The test compares the
//! screen after the fire minute, not the second the job fires at.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, keys, row, sleep, text, wait_for, wait_for_within, Probe, Step, PRODUCT,
    VERSION,
};
use ryuzi_engine::adapters::output::process;
use ryuzi_engine::domain::cron;
use serde_json::Value;

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "claude-opus-5-5";

/// The recorded case `name`.
fn recorded(name: &str) -> Json {
    let fixture = common::fixture("background/cron-fire-120x40.json");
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
    /// answering the Model from `queue`.
    fn new(queue: &[String]) -> Shell {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        probe.write_settings("{\"theme\": \"auto\", \"disableAutoMode\": \"disable\"}\n");
        let root = probe.dir("mock");
        let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
        for (index, script) in queue.iter().enumerate() {
            let path = root.join(format!("queue-{}.sse", index + 1));
            fs::write(&path, script).unwrap();
            args.extend(["--queue-events".to_owned(), path.display().to_string()]);
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&root, &args);
        Shell { probe, ws, mock }
    }

    fn run(&self, steps: &[Step]) -> common::shell::Capture {
        let extra = [("ANTHROPIC_BASE_URL", self.mock.base_url())];
        self.probe
            .launch_with(&["--model", MODEL], &self.ws, SIZE, steps, &extra)
    }
}

/// The steps up to the scheduling reply.
fn schedule(reply: &str) -> Vec<Step> {
    vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("start-idle", 1000),
        text("type", "Schedule it."),
        keys("submit", &["Enter"]),
        wait_for("schedule", reply),
    ]
}

/// The steps that ask for the list and wait for `reply`.
fn list(reply: &str) -> Vec<Step> {
    vec![
        text("type-list", "List the jobs."),
        keys("submit-list", &["Enter"]),
        wait_for("list", reply),
    ]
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
    let steps = case["observed"]["steps"].array();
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
    steps.push(wait_for_within("fired", "FIRE-WORD-REPLY", wait));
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
/// next run.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_recurring_job_runs_at_each_match_and_stays_listed() {
    let case = recorded("fire-recurring");
    let shell = Shell::new(&queue(&case, ""));
    let mut steps = schedule("SCHEDULED-EVERY");
    steps.push(wait_for_within("tick1", "TICK-ONE-REPLY", 100_000));
    steps.push(wait_for_within("tick2", "TICK-TWO-REPLY", 100_000));
    steps.extend(list("LISTED-AFTER-TICKS"));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = shell.run(&steps);
    let id = job_id(capture.screen("schedule"));
    let screen = capture.screen("list");
    // The run times as the rows show them, read back from the rows themselves: each must be a
    // clock or a date and clock of this run; their order and count are the recording's.
    let shown = screen["rows"].strings();
    let fires = shown
        .iter()
        .filter_map(|line| line.strip_prefix("∷ Running scheduled task ("))
        .map(|rest| rest.trim_end().trim_end_matches(')').to_owned())
        .collect::<Vec<_>>();
    assert_eq!(fires.len(), 2, "{shown:#?}");
    // A next run reads 'h:mm AM' or 'h:mm PM'.
    let next = |line: &str| {
        let rest = line.split_once("next run ").unwrap().1;
        let end = rest.find(" AM").or_else(|| rest.find(" PM")).unwrap() + 3;
        rest[..end].to_owned()
    };
    let clocks = shown
        .iter()
        .filter(|line| line.contains("next run "))
        .map(|line| next(line))
        .collect::<Vec<_>>();
    assert_eq!(clocks.len(), 2, "{shown:#?}");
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
    let requests = model_requests(shell.mock);
    let fired = requests.iter().filter(|body| {
        let last = body["messages"].as_array().unwrap().last().unwrap();
        last["content"][0]["text"] == "Say the tick word."
    });
    assert_eq!(fired.count(), 2);
}
