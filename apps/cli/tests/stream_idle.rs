//! A main request whose reply stops arriving (dogfood finding 26): the client closes the request
//! after the comparator's limits and handles it as the comparator does (f05-turns-and-streaming
//! R13, ADR 0009). Before message_start the same request is sent again at once, byte for byte,
//! with no retry notice, and a second stall sends it once without streaming; a response head that
//! never arrives is retried like a lost connection; once the message has started the Turn ends
//! once with the comparator's message and is not re-sent. Print mode against `tools/mock-provider`
//! (seams S1 and S3), with the limits shortened by the testing build's variables.

mod common;

use std::io::Read;
use std::process::{Child, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use common::json::Json;
use common::mock::{self, MockProvider};
use common::FreshDirs;

const DUMMY_KEY: &str = "sk-ant-mock-not-a-real-key";
const MODEL: &str = "claude-opus-5-5";
/// The testing build's stand-ins for the idle limit after the response head and for the wait for
/// the head itself, in ms.
const IDLE: (&str, &str) = ("RYUZI_TEST_STREAM_IDLE_MS", "500");
const HEAD: (&str, &str) = ("RYUZI_TEST_RESPONSE_HEAD_MS", "500");
/// How long a run may take before the test calls it hung.
const HUNG: Duration = Duration::from_secs(30);
const STREAM_JSON: [&str; 4] = ["-p", "--output-format", "stream-json", "--verbose"];

/// One finished run: its streams and exit status, and the main requests the mock received.
struct Run {
    stdout: String,
    stderr: String,
    code: Option<i32>,
    requests: Vec<Json>,
}

impl Run {
    /// Runs `argv` with `Say hello.` on stdin against the mock started with `--target-model`,
    /// `--reply Hello world.` and `mock` (`{dir}` in them and in `files` is the harness
    /// directory, where `files` are written first), after releasing `ticks` held events; fails if
    /// the run does not end.
    fn new(argv: &[&str], mock: &[&str], files: &[(&str, &str)], ticks: usize) -> Run {
        let dirs = FreshDirs::new();
        let harness = dirs.harness().to_string_lossy().into_owned();
        for (name, content) in files {
            let content = content.replace("{dir}", &harness);
            std::fs::write(dirs.harness().join(name), content).unwrap();
        }
        let mut args = vec!["--target-model", MODEL, "--reply", "Hello world."];
        let mock: Vec<String> = mock
            .iter()
            .map(|arg| arg.replace("{dir}", &harness))
            .collect();
        args.extend(mock.iter().map(String::as_str));
        let provider = MockProvider::start_with(dirs.harness(), &args);
        if ticks > 0 {
            provider.tick(ticks);
        }
        let mut child = dirs
            .command(argv)
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", MODEL)
            .env("ANTHROPIC_BASE_URL", provider.base_url())
            .env(IDLE.0, IDLE.1)
            .env(HEAD.0, HEAD.1)
            .envs(dirs.git_guard())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("launch the packaged binary");
        {
            use std::io::Write;
            let _ = child.stdin.take().unwrap().write_all(b"Say hello.\n");
        }
        let (stdout, stderr, code) = wait(&mut child, &provider);
        let requests = provider
            .finish_log()
            .into_iter()
            .filter(|record| {
                record["type"].str() == "request" && record["path"].str() == "/v1/messages"
            })
            .collect();
        Run {
            stdout,
            stderr,
            code,
            requests,
        }
    }

    fn bodies(&self) -> Vec<Json> {
        self.requests
            .iter()
            .map(|request| Json::parse(request["bodyUtf8"].str()))
            .collect()
    }

    /// The stdout records' kinds: `type`, then `/subtype` where there is one.
    fn kinds(&self) -> Vec<String> {
        self.stdout
            .lines()
            .map(Json::parse)
            .map(|record| match record.get("subtype") {
                Some(subtype) => format!("{}/{}", record["type"].str(), subtype.str()),
                None => record["type"].str().to_owned(),
            })
            .collect()
    }

    /// The text of the stream-json result record.
    fn result(&self) -> String {
        let last = self.stdout.lines().last().expect("a result record");
        Json::parse(last)["result"].str().to_owned()
    }
}

/// Reads the child's streams to their ends and waits for it, killing it and failing once it has
/// run for [`HUNG`].
fn wait(child: &mut Child, provider: &MockProvider) -> (String, String, Option<i32>) {
    let read = |mut stream: Box<dyn Read + Send>| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stream.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        })
    };
    let stdout = read(Box::new(child.stdout.take().unwrap()));
    let stderr = read(Box::new(child.stderr.take().unwrap()));
    let until = Instant::now() + HUNG;
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() > until {
            let _ = child.kill();
            let _ = child.wait();
            let requests = provider
                .log()
                .iter()
                .filter(|record| record["type"].str() == "request")
                .count();
            panic!(
                "the run never ended: {requests} requests in {}s, stdout {:?}",
                HUNG.as_secs(),
                stdout.join().unwrap()
            );
        }
        thread::sleep(Duration::from_millis(20));
    };
    (
        stdout.join().unwrap(),
        stderr.join().unwrap(),
        status.code(),
    )
}

/// The first request again: the same target, headers in the same order and body, byte for byte.
fn assert_same_request(request: &Json, first: &Json) {
    for key in ["target", "headers", "bodyUtf8"] {
        assert_eq!(request[key], first[key], "{key} changed");
    }
}

/// A stream whose head arrives and then nothing is closed at the idle limit and sent again at
/// once, the same request byte for byte, with no retry record; when the second attempt stalls
/// too, the request goes once without streaming and the Turn takes its reply (the comparator's
/// `stalled` case, chunk-apeq4vjx.js; tests/fixtures/terminal/stall-row-120x40.json records the
/// identical second request).
#[test]
fn a_stream_with_no_event_is_sent_again_and_then_without_streaming() {
    let run = Run::new(&STREAM_JSON, &["--manual-ticks"], &[], 0);
    assert_eq!(
        (run.stderr.as_str(), run.code),
        ("", Some(0)),
        "{}",
        run.stdout
    );
    assert_eq!(
        run.kinds(),
        ["system/init", "assistant", "result/success"],
        "{}",
        run.stdout
    );
    assert_eq!(run.result(), "Hello world.");
    assert_eq!(run.requests.len(), 3, "{:?}", run.requests);
    assert_same_request(&run.requests[1], &run.requests[0]);
    let bodies = run.bodies();
    assert!(bodies[0]["stream"].bool());
    assert!(!bodies[2]["stream"].bool());
}

/// A response head that never arrives ends the attempt at the limit for the head, and the
/// request is sent again, byte for byte, after the retry rules' wait.
#[test]
fn a_response_head_that_never_arrives_is_sent_again() {
    let held = format!(
        "@hold {{dir}}/never\n\n{}",
        mock::text_script("msg_held", "Never sent.")
    );
    let run = Run::new(
        &STREAM_JSON,
        &["--queue-events", "{dir}/held.sse"],
        &[("held.sse", &held)],
        0,
    );
    assert_eq!(
        (run.stderr.as_str(), run.code),
        ("", Some(0)),
        "{}",
        run.stdout
    );
    assert_eq!(
        run.kinds(),
        [
            "system/init",
            "system/api_retry",
            "assistant",
            "result/success"
        ],
        "{}",
        run.stdout
    );
    assert_eq!(run.result(), "Hello world.");
    assert_eq!(run.requests.len(), 2, "{:?}", run.requests);
    assert_same_request(&run.requests[1], &run.requests[0]);
}

/// Once the message has started, a stream that stops arriving ends the Turn once and is not sent
/// again (ADR 0009), with the comparator's message: that the response stopped arriving once a
/// content block has streamed, that it stalled before a response was produced when only
/// message_start had (chunk-apeq4vjx.js, `keepPartial`; the watchdog run of
/// tests/fixtures/terminal/stall-after-block-120x40.json). Text output prints it with exit 1.
#[test]
fn a_stream_that_stops_after_the_message_started_ends_the_turn_once() {
    let cases = [
        (
            3,
            "API Error: The response stopped arriving. The response above may be incomplete.",
        ),
        (
            1,
            "API Error: The response stalled before a response was produced. Try again.",
        ),
    ];
    for (ticks, message) in cases {
        let text = Run::new(&["-p"], &["--manual-ticks"], &[], ticks);
        assert_eq!(text.stdout, format!("{message}\n"), "{ticks}");
        assert_eq!((text.stderr.as_str(), text.code), ("", Some(1)), "{ticks}");
        assert_eq!(text.requests.len(), 1, "{ticks}: sent again");

        let run = Run::new(&STREAM_JSON, &["--manual-ticks"], &[], ticks);
        assert_eq!((run.stderr.as_str(), run.code), ("", Some(1)), "{ticks}");
        assert_eq!(
            run.kinds(),
            ["system/init", "assistant", "result/success"],
            "{ticks}: {}",
            run.stdout
        );
        assert_eq!(run.result(), message, "{ticks}");
        assert_eq!(run.requests.len(), 1, "{ticks}: sent again");
    }
}
