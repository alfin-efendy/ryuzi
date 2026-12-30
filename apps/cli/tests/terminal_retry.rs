//! The retry engine on a Windows pseudo console, driven through `tools/conpty-capture` (seam S2,
//! with the loopback mock as the Provider, S3): print mode's notices and final message on a
//! terminal stderr (fixtures/print/retry-notice-terminal-stderr.json); the shell's display after
//! the last attempt (fixtures/terminal/x-should-retry-120x40.json and
//! rate-limit-unified-429-120x40.json); and Esc withdrawing a Turn before its first event or during
//! a wait (fixtures/terminal/esc-before-first-event-120x40.json and
//! esc-during-retry-wait-120x40.json).
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::env;
use std::fs;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use common::json::Json;
use common::mock::MockProvider;
use common::shell::{
    assert_drawn_cursor, assert_rows, assert_screen, keys, quick, row, sleep, text, wait_exit,
    wait_exit_within, wait_for, wait_for_within, Capture, Probe, Step, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "claude-opus-5-5";
/// The composer's prompt, '❯' and a no-break space.
const PROMPT: &str = "❯\u{a0}";
const RESEND: &str = "Resend your message to try again";

/// Starts the mock answering `MODEL`'s requests with `plans` in order.
fn mock(probe: &Probe, plans: &[&str]) -> MockProvider {
    let mut args = vec!["--reply", "ok", "--target-model", MODEL];
    for plan in plans {
        args.extend(["--respond", plan]);
    }
    MockProvider::start_with(&probe.dir("mock"), &args)
}

/// The variables that point a launch at `mock` with `MODEL`.
fn provider(mock: &MockProvider) -> [(&'static str, String); 2] {
    [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ]
}

/// The request bodies the mock received.
fn bodies(requests: &[Json]) -> Vec<String> {
    requests
        .iter()
        .map(|request| request["bodyUtf8"].str().to_owned())
        .collect()
}

/// Runs print mode as `cmd.exe /d /c` runs a batch file on a pseudo console of 120x40: stdout
/// redirected to a file, stdin and stderr the console. Returns the capture and the file's text.
fn print_under_cmd(probe: &Probe, mock: &MockProvider) -> (Capture, String) {
    let workspace = probe.dir("ws");
    let out = probe.dir("out");
    let stdout = out.join("stdout.txt");
    let batch = probe.dir("batch").join("run.cmd");
    let binary = env!("CARGO_BIN_EXE_ryuzi").replace('/', "\\");
    fs::write(
        &batch,
        format!(
            "@\"{binary}\" -p \"Say hello.\" > \"{}\"\r\n@exit /b %ERRORLEVEL%\r\n",
            stdout.display()
        ),
    )
    .unwrap();
    let system_root = env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let cmd = format!(r"{system_root}\System32\cmd.exe");
    let batch = batch.to_string_lossy().into_owned();
    let capture = probe.launch_program(
        &cmd,
        &["/d", "/c", &batch],
        &workspace,
        SIZE,
        &[wait_exit_within("exit", 30_000)],
        &provider(mock),
    );
    let written = fs::read_to_string(&stdout).unwrap();
    (capture, written)
}

/// fixtures/print/retry-notice-terminal-stderr.json (evidence
/// 5d437463-f5b5-4284-8e18-85c590e08275): with stderr on the console and stdout in a file, 529
/// twice writes nothing to the console; 500 four times writes one notice, 'API error · retrying in
/// 5s · attempt 4 of 10', before the fourth wait; three 529s write the final message to the
/// console as well as to the file, wrapped by the console at 120 columns, and exit 1.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn print_mode_tells_a_terminal_stderr_about_long_waits_and_the_failure() {
    let fixture = common::fixture("print/retry-notice-terminal-stderr.json");
    for variant in fixture["variants"].array() {
        let name = variant["variant"].str();
        let plans: Vec<String> = variant["providerPlan"]
            .strings()
            .into_iter()
            .map(|plan| match plan.parse::<u16>() {
                Ok(status) => format!("status:{status}"),
                Err(_) => plan,
            })
            .collect();
        let plans: Vec<&str> = plans.iter().map(String::as_str).collect();
        let probe = Probe::new();
        let mock = mock(&probe, &plans);
        let (capture, stdout) = print_under_cmd(&probe, &mock);
        let host_port = format!("127.0.0.1:{}", mock.port());
        let expected = &variant["expected"];
        let substitute = |text: &str| text.replace("{mockHostPort}", &host_port);
        assert_eq!(
            stdout,
            substitute(expected["stdoutFileUtf8"].str()),
            "{name}"
        );
        assert_eq!(
            capture.exit_code(),
            expected["exitCode"].integer(),
            "{name}"
        );
        let rows: Vec<(usize, String)> = match &expected["consoleRows"] {
            Json::Array(rows) => rows
                .iter()
                .enumerate()
                .map(|(index, text)| (index, substitute(text.str())))
                .collect(),
            none => {
                assert_eq!(none.str(), "none");
                Vec::new()
            }
        };
        let last = capture.screens().last().unwrap();
        assert_screen(last, &rows, name);
        let requests = mock.finish();
        assert_eq!(
            requests.len() as i64,
            expected["providerRequests"].integer(),
            "{name}"
        );
        let bodies = bodies(&requests);
        assert!(bodies.iter().all(|body| *body == bodies[0]), "{name}");
        probe.assert_no_provider_request();
    }
}

/// The steps that send `prompt` once the composer is idle.
fn send(prompt: &str) -> Vec<Step> {
    vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("idle", 400),
        text("prompt", prompt),
        sleep("typed", 400),
        quick(keys("send", &["Enter"])),
    ]
}

fn exit_steps() -> [Step; 3] {
    [
        keys("exit-1", &["Ctrl+C"]),
        keys("exit-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ]
}

/// MEASURED-failed.md, f-live and t-live. Check the adapter's actual block boundaries.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn failed_turn_wire_blocks() {
    for read in [false, true] {
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let dir = probe.dir("mock");
        let queue = dir.join("base.sse");
        fs::write(&queue, common::mock::text_script("msg_base", "BASE_REPLY")).unwrap();
        let mut args = vec![
            "--target-model",
            MODEL,
            "--queue-events",
            queue.to_str().unwrap(),
            "--respond",
            "reply",
        ];
        let call = dir.join("read.sse");
        if read {
            let file = workspace.join("notes.txt");
            fs::write(&file, "SEEDED_NOTE").unwrap();
            let input = serde_json::json!({"file_path":file});
            fs::write(
                &call,
                common::mock::tool_use_script("msg_read", "toolu_read", "Read", &input.to_string()),
            )
            .unwrap();
            args.extend([
                "--queue-events",
                call.to_str().unwrap(),
                "--respond",
                "reply",
            ]);
        }
        args.extend([
            "--respond",
            "status:400;x-should-retry=false",
            "--respond",
            "reply:DONE_REPLY",
        ]);
        let mock = MockProvider::start_with(&dir, &args);
        let mut steps = send("BASE_PROMPT");
        steps.extend([
            wait_for("base", "BASE_REPLY"),
            text("first", "FAIL_A"),
            keys("submit-a", &["Enter"]),
            wait_for("failed", "API Error: 400"),
            text("next", "NEXT_B"),
            keys("submit-b", &["Enter"]),
            wait_for("answered", "DONE_REPLY"),
        ]);
        steps.extend(exit_steps());
        let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &provider(&mock));
        assert_eq!(capture.exit_code(), 0);
        let bodies = bodies(&mock.finish());
        assert_eq!(bodies.len(), 3 + usize::from(read));
        let body = bodies.last().unwrap();
        let request: serde_json::Value = serde_json::from_str(body).unwrap();
        let messages = request["messages"].as_array().unwrap();
        let last = messages.last().unwrap();
        assert_eq!(last["role"], "user");
        let blocks = last["content"].as_array().unwrap();
        assert_eq!(blocks.len(), 2, "{body}");
        if read {
            assert_eq!(blocks[0]["type"], "tool_result");
            assert_eq!(blocks[0]["tool_use_id"], "toolu_read");
            assert!(blocks[0].to_string().contains("SEEDED_NOTE"));
        } else {
            assert_eq!(blocks[0]["text"], "FAIL_A");
        }
        assert_eq!(blocks[1]["text"], "NEXT_B");
        assert_eq!(body.matches("FAIL_A").count(), 1);
        assert!(!body.contains("API Error") && !body.contains("No response requested."));
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn resume_mode_after_turn_error() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = mock(&probe, &["status:400;x-should-retry=false"]);
    let env = provider(&mock);
    let id = "3b9c2f4e-8a1d-4c6b-9e7f-1a2b3c4d5e6f";
    let mut steps = send("FAIL_A");
    steps.push(wait_for("failed", "API Error: 400"));
    steps.extend(exit_steps());
    let first = probe.launch_with(
        &["--session-id", id, "--permission-mode", "acceptEdits"],
        &workspace,
        SIZE,
        &steps,
        &env,
    );
    assert_eq!(first.exit_code(), 0);
    let projects = probe.profile.join("projects");
    let journal = common::shell::tree(&projects)
        .into_iter()
        .find(|file| file.ends_with(&format!("{id}.jsonl")))
        .unwrap();
    let raw = fs::read_to_string(projects.join(journal)).unwrap();
    let rows: Vec<serde_json::Value> = raw
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let prompt = rows.iter().find(|row| row["type"] == "user").unwrap();
    assert_eq!(prompt["permissionMode"], "acceptEdits");
    assert!(rows.iter().any(|row| row["type"] == "turn-error"));

    let mut steps = vec![wait_for("resumed", "API Error: 400")];
    steps.extend(exit_steps());
    let second = probe.launch_with(&["--resume", id], &workspace, SIZE, &steps, &env);
    assert_eq!(second.exit_code(), 0);
    assert!(row(second.screen("resumed"), 39).contains("accept edits on"));
    assert_eq!(mock.finish().len(), 1);
}

/// fixtures/terminal/x-should-retry-120x40.json (evidence
/// e1aafdea-1234-40a7-b0db-df8d9cd13af2): a 429 or a 500 marked `x-should-retry: false` ends the
/// Turn after one request with the comparator's notice under the prompt; after the 500 the
/// composer says to send the prompt again, after the 429, which the comparator takes as an
/// account limit, it stays empty.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_failure_not_to_retry_shows_its_notice_and_the_placeholder_it_calls_for() {
    let gateway =
        |port: u16| format!("  If it persists, check your inference gateway (127.0.0.1:{port}).");
    for (status, wait, composer) in [
        (500, RESEND, format!("{PROMPT}{RESEND}")),
        (429, "Request rejected (429)", PROMPT.to_owned()),
    ] {
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let plan = format!("status:{status};x-should-retry=false");
        let mock = mock(&probe, &[&plan, "reply:Hello world."]);
        let mut steps = send("Say hello.");
        steps.extend([wait_for("failed", wait), sleep("settled", 600)]);
        steps.extend(exit_steps());
        let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &provider(&mock));
        let context = format!("{status} with x-should-retry: false");
        assert_eq!(capture.exit_code(), 0, "{context}");
        // fixtures/terminal/x-should-retry-120x40.json types its first prompt 12.5 s after
        // the composer's first frame, after the launch effort notice had expired; this test
        // reads the settled screen inside those ten seconds.
        let screen =
            common::shell::without_effort_notice(capture.screen("settled"), "◐ medium · /effort");
        let notice = match status {
            500 => vec![
                "∷ API Error: 500 Internal server error. This is a server-side issue, usually \
                 temporary — try again in a moment."
                    .to_owned(),
                gateway(mock.port()),
            ],
            _ => {
                vec!["∷ API Error: Request rejected (429) · mock-provider: rate limited".to_owned()]
            }
        };
        let mut rows = vec![(6, "❯ Say hello.".to_owned()), (7, String::new())];
        rows.extend(
            notice
                .iter()
                .enumerate()
                .map(|(n, text)| (8 + n, text.clone())),
        );
        rows.extend([
            (8 + notice.len(), String::new()),
            (34, String::new()),
            (35, String::new()),
            (37, composer),
        ]);
        assert_rows(&screen, &rows, &context);
        assert_drawn_cursor(&screen, 37, 2, &context);
        assert_eq!(mock.finish().len(), 1, "{context}");
        probe.assert_no_provider_request();
    }
}

/// fixtures/terminal/rate-limit-unified-429-120x40.json, persistent-429 (evidence
/// 7b6ae6cf-5760-4be1-8d81-27e7832f6548): a 429 that names the five-hour limit counts down each
/// wait under that name; after the eleventh the comparator's notice is under the prompt and the
/// composer says to send the prompt again. The waits take about three minutes.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_persistent_rate_limit_ends_with_the_notice_and_the_resend_placeholder() {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let reset = (now / 3600 + 2) * 3600;
    let plan = format!(
        "status:429;anthropic-ratelimit-unified-status=rejected;\
         anthropic-ratelimit-unified-reset={reset};\
         anthropic-ratelimit-unified-representative-claim=five_hour"
    );
    let mut plans = vec![plan.as_str(); 11];
    plans.push("reply:Hello world.");
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = mock(&probe, &plans);
    let mut steps = send("Say hello.");
    steps.extend([
        quick(wait_for("first-wait", "attempt 1/10")),
        wait_for_within("failed", RESEND, 260_000),
        sleep("settled", 600),
    ]);
    steps.extend(exit_steps());
    let started = Instant::now();
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &provider(&mock));
    assert_eq!(capture.exit_code(), 0);
    let first = row(capture.screen("first-wait"), 34);
    assert!(
        first.starts_with("✻ 5-hour limit reached · retrying in ")
            && first.ends_with(" · attempt 1/10"),
        "{first:?}"
    );
    let screen = capture.screen("settled");
    assert_rows(
        screen,
        &[
            (6, "❯ Say hello.".into()),
            (7, String::new()),
            (
                8,
                "∷ API Error: Request rejected (429) · mock-provider: rate limited".into(),
            ),
            (9, String::new()),
            (34, String::new()),
            (35, String::new()),
            (37, format!("{PROMPT}{RESEND}")),
        ],
        "after the eleventh 429",
    );
    assert_drawn_cursor(screen, 37, 2, "after the eleventh 429");
    let requests = mock.finish();
    assert_eq!(requests.len(), 11, "took {:?}", started.elapsed());
    let bodies = bodies(&requests);
    assert!(bodies.iter().all(|body| *body == bodies[0]));
    probe.assert_no_provider_request();
}

/// Releases `ticks` held events once the mock has received `requests` requests, from a thread of
/// its own, while the launch runs.
fn tick_after(mock: &MockProvider, requests: usize, ticks: usize) -> impl FnOnce() + Send + '_ {
    move || {
        let until = Instant::now() + Duration::from_secs(60);
        while mock
            .log()
            .iter()
            .filter(|record| record["type"].str() == "request")
            .count()
            < requests
        {
            if Instant::now() > until {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        thread::sleep(Duration::from_millis(500));
        mock.tick(ticks);
    }
}

/// fixtures/terminal/esc-before-first-event-120x40.json (evidence
/// 6a9f3d16-23ca-4746-9489-4c5397e71368): Esc while the request is held before its first event
/// withdraws the Turn: the prompt row leaves the screen and the prompt comes back to the composer
/// with the drawn cursor after it; Enter sends it again, the same request, and the reply follows.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn esc_before_the_first_event_withdraws_the_turn_on_the_pseudo_console() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--reply",
            "ok",
            "--target-model",
            MODEL,
            "--manual-ticks",
            "--respond",
            "reply:Hello world.",
            "--respond",
            "reply:Second answer.",
        ],
    );
    let mut steps = send("First prompt.");
    steps.extend([
        sleep("held", 1500),
        keys("esc", &["Esc"]),
        sleep("withdrawn", 1500),
        keys("resend", &["Enter"]),
        wait_for("answered", "Second answer."),
        sleep("settled", 600),
    ]);
    steps.extend(exit_steps());
    let capture = thread::scope(|scope| {
        scope.spawn(tick_after(&mock, 2, 7));
        probe.launch_with(&[], &workspace, SIZE, &steps, &provider(&mock))
    });
    assert_eq!(capture.exit_code(), 0);
    let screen = capture.screen("withdrawn");
    assert_rows(
        screen,
        &[
            (6, String::new()),
            (34, String::new()),
            (37, format!("{PROMPT}First prompt.")),
        ],
        "withdrawn",
    );
    assert_drawn_cursor(screen, 37, 15, "withdrawn");
    assert_rows(
        capture.screen("settled"),
        &[
            (6, "❯ First prompt.".into()),
            (8, "● Second answer.".into()),
            (37, PROMPT.into()),
        ],
        "answered",
    );
    let log = mock.finish_log();
    let first = log
        .iter()
        .find(|record| record["type"].str() == "request")
        .unwrap()["seq"]
        .integer();
    // The client closed the held request before the mock wrote any of its events.
    assert!(!log
        .iter()
        .any(|record| record["type"].str() == "event" && record["seq"].integer() == first));
    let requests: Vec<Json> = log
        .into_iter()
        .filter(|record| record["type"].str() == "request")
        .collect();
    let bodies = bodies(&requests);
    assert_eq!(bodies.len(), 2);
    assert_eq!(bodies[1], bodies[0]);
    probe.assert_no_provider_request();
}

/// fixtures/terminal/esc-during-retry-wait-120x40.json (evidence
/// d6407e41-aa8f-49d6-a3cf-2fe6d7abc973): Esc in the wait after the second 529 withdraws the Turn
/// in the same way and cancels the pending retry; Enter sends the prompt again, the same request,
/// and the reply follows.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn esc_during_a_retry_wait_withdraws_the_turn_on_the_pseudo_console() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = mock(&probe, &["status:529", "status:529", "reply:Hello world."]);
    let mut steps = send("First prompt.");
    steps.extend([
        quick(wait_for("second-wait", "attempt 2/10")),
        quick(keys("esc", &["Esc"])),
        sleep("withdrawn", 2500),
        keys("resend", &["Enter"]),
        wait_for("answered", "Hello world."),
        sleep("settled", 600),
    ]);
    steps.extend(exit_steps());
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &provider(&mock));
    assert_eq!(capture.exit_code(), 0);
    assert!(row(capture.screen("second-wait"), 34).starts_with("✻ API error · retrying in "));
    let screen = capture.screen("withdrawn");
    assert_rows(
        screen,
        &[
            (6, String::new()),
            (34, String::new()),
            (37, format!("{PROMPT}First prompt.")),
        ],
        "withdrawn",
    );
    assert_drawn_cursor(screen, 37, 15, "withdrawn");
    assert_rows(
        capture.screen("settled"),
        &[
            (6, "❯ First prompt.".into()),
            (8, "● Hello world.".into()),
            (37, PROMPT.into()),
        ],
        "answered",
    );
    // Two requests before Esc and one after Enter: the pending retry was not sent.
    let bodies = bodies(&mock.finish());
    assert_eq!(bodies.len(), 3);
    assert!(bodies.iter().all(|body| *body == bodies[0]));
    probe.assert_no_provider_request();
}
