//! AS2 and AS4 for fixtures/terminal/status-line-120x40.json and
//! fixtures/terminal/subagent-status-line-120x40.json. The agents hint belongs to the footer ticket.
#![cfg(windows)]
mod common;

use common::json::Json;
use common::mock::{text_script, MockProvider};
use common::shell::{
    cell_styles, exit_by_ctrl_c_twice, exit_when_idle, keys, observe_text, row, sleep, text,
    wait_exit, wait_for, wait_for_within, wait_gone, Capture, Probe, Step, VERSION,
};
use serde_json::{json, Value};
use std::{fs, path::Path};

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/terminal/status-line-120x40.json"
    ))
    .unwrap()
}

fn launch(name: &str, body: &str, mut steps: Vec<Step>) -> (Capture, Vec<Value>) {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mut settings = recorded()["expected"]["cases"][name]["settings"].clone();
    settings["statusLine"]["command"] = json!("bash line.sh");
    let script = format!(
        r#"input=$(cat)
printf '%s\n' "$input" >> calls
n=$(wc -l < calls)
{body}
"#
    );
    fs::write(ws.join("line.sh"), script).unwrap();
    if name == "four" {
        fs::create_dir_all(ws.join(".ryuzi")).unwrap();
        fs::write(ws.join(".ryuzi/settings.json"), settings.to_string()).unwrap();
    } else {
        probe.write_settings(&settings.to_string());
    }
    let mock = MockProvider::start(&probe.dir("mock"), "TURN-DONE");
    steps.extend(exit_by_ctrl_c_twice());
    let args = ["--model", "claude-opus-5-5"];
    let env = [("ANTHROPIC_BASE_URL", mock.base_url())];
    let cap = if name.ends_with("-ansi") {
        probe.launch_coloured(&args, &ws, (120, 40), &steps, &env)
    } else {
        probe.launch_with(&args, &ws, (120, 40), &steps, &env)
    };
    let calls: Vec<Value> = fs::read_to_string(ws.join("calls"))
        .unwrap_or_default()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert!(!calls.is_empty(), "{name} did not run the command");
    assert_eq!(Path::new(calls[0]["cwd"].as_str().unwrap()), ws);
    assert!(!ws.join("stale").exists());
    (cap, calls)
}

const LINE: &str = r#"echo "LINE-$n off -""#;

#[test]
#[ignore = "pseudo-console lane"]
fn status_line_session_turn_permission_and_model() {
    let (cap, calls) = launch(
        "one",
        r#"
test "$RYUZI" = 1 && test -n "$RYUZI_SESSION_ID" && test -n "$RYUZI_PROJECT_DIR" && test -n "$RYUZI_ENTRYPOINT" || exit 1
case "$input" in
  *claude-sonnet-5-5*) echo MODEL-CHANGED;;
  *prompt_cache*) echo TOKENS-RECEIVED;;
  *) echo "LINE-$n off -";;
esac"#,
        vec![
            wait_for("initial", "LINE-1 off -"),
            keys("permission", &["Shift+Tab"]),
            wait_for("changed", "LINE-2 off -"),
            text("type", "Say done."),
            keys("submit", &["Enter"]),
            wait_for("turn", "TURN-DONE"),
            wait_for("tokens", "TOKENS-RECEIVED"),
            text("model", "/model claude-sonnet-5-5"),
            keys("switch", &["Enter"]),
            keys("confirm", &["Enter"]),
            wait_for("new", "MODEL-CHANGED"),
        ],
    );
    assert_eq!(row(cap.screen("initial"), 38), "  LINE-1 off -");
    assert_eq!(row(cap.screen("initial"), 39), "  ⏸ manual mode on");
    let first = &calls[0];
    let fixture = recorded();
    let reference = &fixture["expected"]["cases"]["one"]["calls"][0]["stdin"];
    let fields = |v: &Value| {
        v.as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(fields(first), fields(reference));
    assert_eq!(first["version"], VERSION);
    assert_eq!(
        first["model"],
        json!({"id":"claude-opus-5-5","display_name":"claude-opus-5-5"})
    );
    assert!(first["transcript_path"]
        .as_str()
        .unwrap()
        .ends_with(&format!("{}.jsonl", first["session_id"].as_str().unwrap())));
    assert_eq!(
        first["workspace"],
        json!({"project_dir":first["cwd"],"current_dir":first["cwd"],"added_dirs":[]})
    );
    for k in [
        "effort",
        "output_style",
        "thinking",
        "exceeds_200k_tokens",
        "fast_mode",
        "context_window",
    ] {
        assert_eq!(first[k], reference[k], "{k}");
    }
    assert_eq!(fields(&first["cost"]), fields(&reference["cost"]));
    assert!(first["cost"]["total_duration_ms"].is_number());
    assert!(calls[1].get("permission_mode").is_none());
    let reply = calls
        .iter()
        .find(|v| v.get("prompt_cache").is_some())
        .unwrap();
    assert!(reply["prompt_id"].is_string());
    assert_eq!(reply["prompt_cache"]["requests"], 1);
    assert_eq!(
        fields(&reply["prompt_cache"]),
        fields(&fixture["expected"]["cases"]["one"]["calls"][2]["stdin"]["prompt_cache"])
    );
    let ctx = &reply["context_window"];
    assert!(ctx["total_input_tokens"].as_u64().unwrap() > 0);
    assert_eq!(
        ctx["current_usage"]["input_tokens"],
        ctx["total_input_tokens"]
    );
    assert_eq!(
        ctx["current_usage"]["output_tokens"],
        ctx["total_output_tokens"]
    );
    assert_eq!(calls.last().unwrap()["model"]["id"], "claude-sonnet-5-5");
}

#[test]
#[ignore = "pseudo-console lane"]
fn status_line_padding_lines_and_truncation() {
    let fixture = recorded();
    for name in [
        "zero",
        "four",
        "two",
        "color",
        "classic",
        "color-ansi",
        "classic-ansi",
    ] {
        let body = match name {
            "zero" | "four" => LINE,
            "two" => "echo LINE-$n off -; echo SECOND ROW",
            _ => {
                r#"echo LINE-$n off -; printf '\033[31mSCARLET\033[0m '; printf 'abcdefghij%.0s' {1..13}"#
            }
        };
        let (cap, _) = launch(name, body, vec![wait_for("ready", "LINE-1 off -")]);
        let screen = cap.screen("ready");
        let case = &fixture["expected"]["cases"][name];
        for (i, s) in case["snapshots"][0]["rows"].as_object().unwrap() {
            let i = i.parse::<usize>().unwrap();
            if s.as_str().unwrap().contains("mode on") {
                continue;
            }
            assert_eq!(row(screen, i), s.as_str().unwrap(), "{name} row {i}");
            if s.as_str().unwrap().contains("SCARLET") {
                let styles = cell_styles(screen, i);
                assert_eq!(styles[6], if name.ends_with("-ansi") { "fg=1" } else { "" });
                assert_eq!(
                    styles[14],
                    if name.ends_with("-ansi") {
                        "fg=#999999"
                    } else {
                        ""
                    }
                );
            }
        }
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn status_line_vim_indicator_and_stdin() {
    for name in ["hidden", "vim", "shown"] {
        let (cap, calls) = launch(
            name,
            r#"echo "MODE-$n""#,
            vec![
                wait_for("insert", "MODE-1"),
                text("draft", "abc"),
                keys("esc", &["Escape"]),
                wait_for("normal", "MODE-2"),
                keys("v", &["v"]),
                wait_for("visual", "MODE-3"),
                keys("V", &["V"]),
                wait_for("lines", "MODE-4"),
            ],
        );
        for (i, (step, mode)) in [
            ("insert", "INSERT"),
            ("normal", "NORMAL"),
            ("visual", "VISUAL"),
            ("lines", "VISUAL LINE"),
        ]
        .iter()
        .enumerate()
        {
            assert_eq!(calls[i]["vim"], json!({"mode":mode}));
            let indicator = if name == "hidden" || *mode == "NORMAL" {
                String::new()
            } else {
                format!("-- {mode} -- ")
            };
            assert_eq!(
                row(cap.screen(step), 39),
                format!("  {indicator}⏸ manual mode on")
            );
        }
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn status_line_refresh_interval() {
    let (cap, _) = launch(
        "refresh",
        LINE,
        vec![
            wait_for("one", "LINE-1"),
            wait_for("two", "LINE-2"),
            wait_for("three", "LINE-3"),
        ],
    );
    let delta = cap.snapshot_time("three") - cap.snapshot_time("two");
    assert!((700..=1600).contains(&delta), "{delta} ms");
    let (_, calls) = launch(
        "invalid",
        LINE,
        vec![
            wait_for("ready", "LINE-1"),
            observe_text("second", "LINE-2", 1800),
        ],
    );
    assert_eq!(calls.len(), 1);
}

#[test]
#[ignore = "pseudo-console lane"]
fn status_line_aborts_slow_command() {
    let (cap, calls) = launch(
        "cancel",
        r#"if test "$n" = 1; then sleep 5; touch stale; fi; echo LINE-$n off -"#,
        vec![
            wait_for("start", "manual mode on"),
            sleep("running", 1500),
            keys("change", &["Shift+Tab"]),
            wait_for("new", "LINE-2 off -"),
            sleep("end", 5000),
        ],
    );
    assert_eq!(calls.len(), 2);
    assert_eq!(row(cap.screen("end"), 38), "  LINE-2 off -");
}

#[test]
#[ignore = "pseudo-console lane"]
fn status_line_requires_trust_and_enabled_hooks() {
    for trusted in [true, false] {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&if trusted { vec![ws.as_path()] } else { vec![] });
        probe.write_settings(&json!({"disableAllHooks":trusted,"statusLine":{"type":"command","command":"touch ran; echo RAN-MARKER"}}).to_string());
        let mut steps = vec![
            wait_for(
                "ready",
                if trusted {
                    "manual mode on"
                } else {
                    "Accessing workspace:"
                },
            ),
            observe_text("ran", "RAN-MARKER", 1500),
        ];
        if trusted {
            steps.extend(exit_by_ctrl_c_twice())
        } else {
            steps.extend([keys("reject", &["Esc"]), wait_exit("exit")])
        }
        probe.launch(&ws, (120, 40), &steps);
        assert!(!ws.join("ran").exists());
    }
}

/// Soi (chunk-apeq4vjx.js) trims each output line and drops the blank ones.
#[test]
fn status_line_output_lines_are_trimmed() {
    use ryuzi_engine::adapters::output::hooks;
    use ryuzi_engine::application::retry::Interrupt;
    let probe = Probe::new();
    let output = hooks::status_line(
        r"printf '\n  first  \n\n   \n\tsecond\n\n'",
        &probe.dir("ws"),
        json!({}),
        None,
        (120, 40),
        &Interrupt::default(),
    );
    assert_eq!(output.as_deref(), Some("first\nsecond"));
}

#[test]
fn status_line_usage_windows_are_independent() {
    use ryuzi_engine::adapters::output::{hooks, plan::AccountUsage};
    use ryuzi_engine::application::retry::Interrupt;
    let probe = Probe::new();
    let ws = probe.dir("ws");
    for (session, weekly) in [(false, false), (true, false), (false, true), (true, true)] {
        let account = AccountUsage::new("anthropic", "Home", true).with_row(&json!({
            "session":session.then(||json!({"used":14.86,"reset":4102444800_u64})),
            "weekly":weekly.then(||json!({"used":70.2,"reset":4102531200_u64})),
            "extra_usage":true
        }));
        let output = hooks::status_line(
            "cat",
            &ws,
            json!({}),
            Some(&account),
            (120, 40),
            &Interrupt::default(),
        )
        .unwrap();
        let input: Value = serde_json::from_str(&output).unwrap();
        let mut expected = json!({});
        if session {
            expected["rate_limits"]["five_hour"] =
                json!({"used_percentage":14.9,"resets_at":4102444800_u64});
        }
        if weekly {
            expected["rate_limits"]["seven_day"] =
                json!({"used_percentage":70.2,"resets_at":4102531200_u64});
        }
        assert_eq!(input, expected);
    }
}

fn subagent_recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/terminal/subagent-status-line-120x40.json"
    ))
    .unwrap()
}

/// `script`, whose reply waits until the file `hold` exists.
fn held_until(hold: &Path, script: &str) -> String {
    format!("@hold {}\n\n{script}", hold.display())
}

/// A text reply of `pieces` deltas: at one mock event every 300 ms, a sub-agent held that long.
fn held_text(message: &str, pieces: usize) -> String {
    let script = text_script(message, "held");
    let events: Vec<&str> = script.split_terminator("\n\n").collect();
    let mut held = events[..2].to_vec();
    held.extend(std::iter::repeat_n(events[2], pieces));
    held.extend(&events[3..]);
    held.iter().map(|event| format!("{event}\n\n")).collect()
}

/// The recording's queue (fixtures/terminal/subagent-status-line-120x40.json `queue`): one reply
/// with both Agent calls, LAUNCHED, the two sub-agents and the two notifications. The launching
/// Turn's next request alone takes LAUNCHED: the sub-agents' first requests leave at the same
/// time and can reach the mock before it. The mock sends an event every 300 ms, so the sub-agent
/// that takes the first held reply ends about 12 s before the other.
fn agents_mock(dir: &Path) -> MockProvider {
    let replies = [
        held_text("first", 20),
        held_text("second", 60),
        text_script("notified-1", "NOTIFIED-ONE"),
        text_script("notified-2", "NOTIFIED-TWO"),
    ];
    agents_mock_with(dir, replies, &["--tick-ms", "300"])
}

/// [`agents_mock`] with other `replies` for the sub-agents and the notifications, and the mock's
/// `options`.
fn agents_mock_with(dir: &Path, replies: [String; 4], options: &[&str]) -> MockProvider {
    let fixture = subagent_recorded();
    let calls = fixture["queue"][0]["calls"].as_array().unwrap();
    let event = |data: Value| {
        format!(
            "event: {}\ndata: {data}\n\n",
            data["type"].as_str().unwrap()
        )
    };
    let mut two = event(
        json!({"type":"message_start","message":{"id":"two","type":"message",
        "role":"assistant","model":"{{model}}","content":[],"stop_reason":null,
        "stop_sequence":null,"usage":{"input_tokens":12,"output_tokens":1}}}),
    );
    for (index, call) in calls.iter().enumerate() {
        two.push_str(&event(json!({"type":"content_block_start","index":index,
            "content_block":{"type":"tool_use","id":call["id"],"name":call["name"],"input":{}}})));
        two.push_str(&event(json!({"type":"content_block_delta","index":index,
            "delta":{"type":"input_json_delta","partial_json":call["input"].to_string()}})));
        two.push_str(&event(json!({"type":"content_block_stop","index":index})));
    }
    two.push_str(&event(
        json!({"type":"message_delta","delta":{"stop_reason":"tool_use",
        "stop_sequence":null},"usage":{"output_tokens":5}}),
    ));
    two.push_str(&event(json!({"type":"message_stop"})));
    let launched = format!(
        "@match {LAUNCHED_AGENT}\n\n{}",
        text_script("launched", "LAUNCHED")
    );
    let scripts = [two, launched].into_iter().chain(replies);
    let mut args = vec!["--reply".to_owned(), "ok".to_owned()];
    args.extend(options.iter().map(|&option| option.to_owned()));
    args.extend(["--target-model".to_owned(), "claude-opus-5-5".to_owned()]);
    for (i, script) in scripts.enumerate() {
        let file = dir.join(format!("queue-{i}.sse"));
        fs::write(&file, script).unwrap();
        args.extend([
            "--queue-events".to_owned(),
            file.to_string_lossy().into_owned(),
        ]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    MockProvider::start_with(dir, &args)
}

/// What the launch result of a background sub-agent opens with: the Agent tool's result, in the
/// launching Turn's next request and in none of a sub-agent's own.
const LAUNCHED_AGENT: &str = "Async agent launched successfully.";

/// The launching Turn's next request takes LAUNCHED and each sub-agent a held reply, whichever
/// reaches the mock first. A sub-agent's first request that arrived 45 ms before the Turn's took
/// LAUNCHED and left the Turn a held reply, still running at the exit pair (gate flake: Ctrl+C exit
/// while sub-agents run).
#[test]
fn agents_mock_answers_each_request_whichever_arrives_first() {
    let probe = Probe::new();
    let mock = agents_mock(&probe.dir("mock"));
    let user = |text: &str| json!([{"role":"user","content":text}]);
    let result = format!("{LAUNCHED_AGENT}\nagentId: a0123456789abcdef");
    let launched = json!([{"role":"user","content":[{"type":"tool_result",
        "tool_use_id":"toolu_f31_a","content":result}]}]);
    let texts = [
        user("Run two agents."),
        user("Say ALPHA."),
        user("Say BETA."),
        launched,
    ]
    .map(|messages| mock.ask(messages).1);
    assert_eq!(texts, ["", "held", "held", "LAUNCHED"]);
}

/// The recording's command (`commandFile`) in Bash: per call a line that is not JSON, an unknown
/// id, then for each Task in reverse order a line without content, STALE and its DECO line.
const SUB_SH: &str = r#"input=$(cat)
printf '%s\n' "$input" >> calls
date +%s%3N >> times
n=$(wc -l < calls)
echo "this is not json"
echo '{"id":"ghost-task","content":"GHOST-ROW"}'
ids=$(printf '%s' "$input" | grep -o '"id":"[^"]*"' | sed 's/^"id":"//; s/"$//')
labels=$(printf '%s' "$input" | grep -o '"label":"[^"]*"' | sed 's/^"label":"//; s/"$//')
paste -d '|' <(printf '%s\n' "$ids") <(printf '%s\n' "$labels") | tac | while IFS='|' read -r id label; do
  echo "{\"id\":\"$id\"}"
  echo "{\"id\":\"$id\",\"content\":\"STALE\"}"
  text="DECO-$n $label"
  case $label in Beta*) text="$text $(printf '0123456789%.0s' {1..12})";; esac
  echo "{\"id\":\"$id\",\"content\":\"$text\"}"
done
echo "$n" >> ended
"#;

/// The calls of [`SUB_SH`] so far: what each read, and when it started.
fn calls_of(ws: &Path) -> (Vec<Value>, Vec<i64>) {
    let lines = |name: &str| fs::read_to_string(ws.join(name)).unwrap_or_default();
    // A line without its end is still being written.
    let whole = |text: &str| -> Vec<String> {
        text.split_inclusive('\n')
            .filter_map(|line| line.strip_suffix('\n').map(str::to_owned))
            .collect()
    };
    let calls = whole(&lines("calls"));
    let times = whole(&lines("times"));
    (
        (calls.iter().map(|call| serde_json::from_str(call).unwrap())).collect(),
        times
            .iter()
            .map(|time| time.trim().parse().unwrap())
            .collect(),
    )
}

/// The statuses of the Tasks a call read, sorted.
fn statuses(call: &Value) -> Vec<&str> {
    let tasks = call["tasks"].as_array().unwrap().iter();
    let mut statuses: Vec<&str> = tasks.map(|task| task["status"].as_str().unwrap()).collect();
    statuses.sort_unstable();
    statuses
}

/// Whether two calls in a row started as far apart as the clock says: every 5 s, but for the time
/// each took to start. On a busy machine only some do.
fn clock_seen(times: &[i64]) -> bool {
    times
        .windows(2)
        .any(|two| (3_500..=9_000).contains(&(two[1] - two[0])))
}

/// Waits until `seen` holds for the calls so far. The limit only ends a hang.
fn wait_for_calls(ws: &Path, what: &str, seen: impl Fn(&[Value], &[i64]) -> bool) {
    let started = std::time::Instant::now();
    loop {
        let (calls, times) = calls_of(ws);
        if seen(&calls, &times) {
            return;
        }
        assert!(
            started.elapsed() < std::time::Duration::from_secs(60),
            "no call {what}: {times:?} {:?}",
            calls.iter().map(statuses).collect::<Vec<_>>()
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// The rows under the panel's `● main` row.
fn agent_rows(screen: &Json) -> Vec<String> {
    let rows: Vec<String> = (0..40).map(|i| row(screen, i)).collect();
    rows.iter()
        .position(|r| r == "  ● main")
        .map(|main| {
            rows[main + 1..]
                .iter()
                .take_while(|r| !r.is_empty())
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

/// AS2 and AS4 for fixtures/terminal/subagent-status-line-120x40.json `main` and `classic`: two
/// held Tasks, then one and none, in both renderers.
#[test]
#[ignore = "pseudo-console lane"]
fn subagent_status_line_rows_follow_each_task() {
    let fixture = subagent_recorded();
    let cases = &fixture["expected"]["cases"];
    let snapshot = |case: &str, after: &str| -> Vec<String> {
        cases[case]["snapshots"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["after"] == after)
            .unwrap()["rows"]
            .as_object()
            .unwrap()
            .values()
            .map(|r| r.as_str().unwrap().to_owned())
            .collect()
    };
    for case in ["main", "classic"] {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        let mut settings = cases[case]["settings"].clone();
        settings["subagentStatusLine"]["command"] = json!("bash sub.sh");
        probe.write_settings(&settings.to_string());
        fs::write(ws.join("sub.sh"), SUB_SH).unwrap();
        // Each reply comes once the rows and the calls before it were seen, however long the
        // command takes: the first sub-agent's after `two`, the second's after `one`, and the
        // last once a call has read both as ended.
        let dir = probe.dir("mock");
        let [first, second, last] = ["first", "second", "last"].map(|name| dir.join(name));
        let replies = [
            held_until(&first, &text_script("first", "held")),
            held_until(&second, &text_script("second", "held")),
            text_script("notified-1", "NOTIFIED-ONE"),
            held_until(&last, &text_script("notified-2", "NOTIFIED-TWO")),
        ];
        let mock = agents_mock_with(&dir, replies, &[]);
        let mut steps = vec![
            wait_for("composer", "manual mode on"),
            text("prompt", "Run two agents."),
            keys("send", &["Enter"]),
            wait_for("two", "Beta task 0123456789"),
            wait_for("notified", "NOTIFIED-ONE"),
            wait_for("one", "◯ DECO-"),
            wait_for("both", "NOTIFIED-TWO"),
            wait_gone("none", "● main"),
        ];
        steps.extend(exit_when_idle());
        let env = [("ANTHROPIC_BASE_URL", mock.base_url())];
        let args = ["--model", "claude-opus-5-5"];
        let cap = probe.launch_observed(&args, &ws, (120, 40), &steps, &env, |record| match record
            ["label"]
            .str()
        {
            "two" => fs::write(&first, "").unwrap(),
            "one" => {
                wait_for_calls(&ws, "read one ended and one running", |calls, times| {
                    let one = |call| statuses(call) == ["completed", "running"];
                    calls.iter().any(one) && clock_seen(times)
                });
                fs::write(&second, "").unwrap();
                wait_for_calls(&ws, "read both ended", |calls, _| {
                    let ended = |call| statuses(call) == ["completed", "completed"];
                    calls.last().is_some_and(ended)
                });
                fs::write(&last, "").unwrap();
            }
            _ => {}
        });
        assert_eq!(cap.exit_code(), 0, "{case}");
        // D17 excludes the recorded notice at startup and while the panel is open.
        for screen in ["composer", "two", "one"] {
            assert!(
                !(0..40).any(|i| row(cap.screen(screen), i).contains("deprecated")),
                "{case} {screen}"
            );
        }
        // Both rows from one call: the last valid line per id, the long one cut to 114 cells.
        let two = snapshot(case, "two");
        assert!(two.contains(&"  ● main".to_owned()));
        let expected: Vec<String> = two
            .iter()
            .filter(|r| r.contains("◯ DECO-1"))
            .cloned()
            .collect();
        let rows = agent_rows(cap.screen("two"));
        let n = call_shown(&rows[0]);
        let of_call = |n: &str| {
            let rows = expected.iter();
            rows.map(|r| numbered(r, n)).collect::<Vec<_>>()
        };
        assert_eq!(rows, of_call(&n), "{case} two");
        // And from the first one that ended: a slow one's rows are soon the next one's.
        let (mut calls, mut times) = calls_of(&ws);
        // A call between the launches of the two reads one Task, and its rows are dropped.
        let alone = calls.iter().take_while(|call| statuses(call).len() == 1);
        let alone = alone.count();
        calls.drain(..alone);
        times.drain(..alone);
        let ended = fs::read_to_string(ws.join("ended")).unwrap();
        let mut ended = ended.lines().map(|n| n.trim().parse::<usize>().unwrap());
        let shown = format!("DECO-{} Alpha task", ended.find(|n| *n > alone).unwrap());
        assert!(cap.output_time_of(&shown, 0).is_some(), "{case}: {shown}");
        // The panel follows the footer row and a blank row, with the notice beside or under
        // the footer row and not after the panel.
        let rows: Vec<String> = (0..40).map(|i| row(cap.screen("two"), i)).collect();
        let main = rows.iter().position(|r| r == "  ● main").unwrap();
        assert_eq!(rows[main - 1], "", "{case}");
        assert!(rows[main - 2].starts_with("  ⏸ manual mode on"), "{case}");
        assert!(rows[main + 3..].iter().all(String::is_empty), "{case}");
        // One Task left: its row alone, with the content of a later call.
        let one = agent_rows(cap.screen("one"));
        assert_eq!(one.len(), 1, "{case} one: {one:?}");
        assert!(
            of_call(&call_shown(&one[0])).contains(&one[0]),
            "{case} one: {one:?}"
        );
        // None left: the panel is gone.
        assert!(agent_rows(cap.screen("none")).is_empty(), "{case} none");
        assert!(!(0..40).any(|i| row(cap.screen("none"), i).contains("◯ DECO")));
        if case == "classic" {
            continue;
        }
        let recorded = cases[case]["calls"].as_array().unwrap();
        let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
        let first = &calls[0];
        assert_eq!(keys(first), keys(&recorded[0]["stdin"]));
        assert_eq!(first["columns"], recorded[0]["stdin"]["columns"]);
        assert_eq!(Path::new(first["cwd"].as_str().unwrap()), ws);
        assert!(first["prompt_id"].is_string());
        assert!(first["transcript_path"]
            .as_str()
            .unwrap()
            .ends_with(&format!("{}.jsonl", first["session_id"].as_str().unwrap())));
        // The fixture masks ids in launch order. Map them once and follow each id across calls.
        assert_ne!(first["tasks"][0]["id"], first["tasks"][1]["id"]);
        let last_recorded = &recorded.last().unwrap()["stdin"]["tasks"];
        for reference in 0..2 {
            let ours = &first["tasks"][reference];
            let theirs = &recorded[0]["stdin"]["tasks"][reference];
            let label = &theirs["label"];
            assert_eq!(keys(ours), keys(theirs), "{label}");
            for k in [
                "type",
                "agentType",
                "status",
                "description",
                "label",
                "model",
                "contextWindowSize",
                "tokenCount",
                "tokenSamples",
            ] {
                assert_eq!(ours[k], theirs[k], "{label} {k}");
            }
            assert_eq!(Path::new(ours["cwd"].as_str().unwrap()), ws);
            let id = ours["id"].as_str().unwrap().strip_prefix('a').unwrap();
            assert_eq!(id.len(), 16);
            assert!(id.bytes().all(|b| b.is_ascii_hexdigit()));
            let start = ours["startTime"].as_i64().unwrap();
            assert!((times[0] - start).abs() < 60_000, "{start} {}", times[0]);
            let ended = last_recorded
                .as_array()
                .unwrap()
                .iter()
                .find(|t| t["id"] == theirs["id"])
                .unwrap();
            for call in &calls {
                let task = call["tasks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|t| t["id"] == ours["id"])
                    .unwrap();
                assert_eq!(task["label"], *label);
                assert_eq!(task["startTime"], start);
                let expected = if task["status"] == "completed" {
                    ended
                } else {
                    theirs
                };
                assert_eq!(task["status"], expected["status"]);
                assert_eq!(task["tokenCount"], expected["tokenCount"]);
            }
        }
        assert!(calls
            .iter()
            .all(|c| c["tasks"].as_array().unwrap().len() == 2));
        // Two running, then one, then none: ended Tasks stay with their status and tokens.
        assert!(calls
            .iter()
            .any(|c| statuses(c) == ["completed", "running"]));
        let last = calls.last().unwrap();
        assert_eq!(statuses(last), ["completed", "completed"]);
        // The clock: 300 ms after the second Task and every 5 s after it, but none while one runs.
        // The command reads the time once started, so a call can only seem later than it was due.
        assert!(times.len() >= 3, "{times:?}");
        assert!(clock_seen(&times), "{times:?}");
        let tasks = first["tasks"].as_array().unwrap().iter();
        let begun = tasks.map(|t| t["startTime"].as_i64().unwrap()).max();
        for (at, time) in times.iter().enumerate() {
            let due = begun.unwrap() + if at == 0 { 300 } else { 5_000 * at as i64 };
            assert!(*time >= due, "call {at} before {due}: {times:?}");
        }
    }
}

/// The number of the call whose content the agent row `row` shows.
fn call_shown(row: &str) -> String {
    let (_, content) = row.split_once("◯ DECO-").expect("a decorated row");
    content.chars().take_while(char::is_ascii_digit).collect()
}

/// The recorded agent row `row` of the first call as call `n` draws it: a content that was cut is
/// cut at the same cell.
fn numbered(row: &str, n: &str) -> String {
    let numbered = row.replace("DECO-1 ", &format!("DECO-{n} "));
    let Some(cut) = numbered.strip_suffix('…') else {
        return numbered;
    };
    let kept = row.chars().count() - 1;
    format!("{}…", cut.chars().take(kept).collect::<String>())
}

fn agent_panel(command: &str, steps: Vec<Step>) -> (Probe, Capture) {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(
        &json!({"subagentStatusLine":{"type":"command","command":"bash sub.sh"}}).to_string(),
    );
    fs::write(ws.join("sub.sh"), command).unwrap();
    let mock = agents_mock(&probe.dir("mock"));
    let mut run = vec![
        wait_for("composer", "manual mode on"),
        text("prompt", "Run two agents."),
        keys("send", &["Enter"]),
        wait_for_within("two", "DECO-1 Beta task", 30_000),
    ];
    run.extend(steps);
    run.extend(exit_when_idle());
    let env = [("ANTHROPIC_BASE_URL", mock.base_url())];
    let cap = probe.launch_with(&["--model", "claude-opus-5-5"], &ws, (120, 40), &run, &env);
    assert_eq!(cap.exit_code(), 0);
    (probe, cap)
}

#[test]
#[ignore = "pseudo-console lane"]
fn subagent_status_line_empty_content_hides_only_that_row_until_refresh() {
    let command = SUB_SH.replace(
        "case $label in Beta*)",
        "case $label in Alpha*) text='' ;; Beta*)",
    );
    let (_probe, cap) = agent_panel(
        &format!("{command}if ((n > 1)); then exit 3; fi\n"),
        vec![
            wait_for_within("fallback", "general-purpose  Alpha task", 10_000),
            wait_gone("cleared", "◯ DECO-"),
            wait_for_within("ended", "NOTIFIED-TWO", 30_000),
        ],
    );
    let two = agent_rows(cap.screen("two"));
    assert_eq!(two.len(), 1, "{two:?}");
    assert!(two[0].starts_with("  ◯ DECO-1 Beta task"));
    assert_eq!(agent_rows(cap.screen("cleared")).len(), 2);
}

#[test]
#[ignore = "pseudo-console lane"]
fn subagent_status_line_stopping_the_focused_agent_ends_its_running_status() {
    let (probe, cap) = agent_panel(
        SUB_SH,
        vec![
            keys("focus", &["Down", "Down"]),
            wait_for("focused", "❯ ◯ DECO-1 Alpha task"),
            text("stop", "x"),
            wait_gone("removed", "◯ DECO-1 Alpha task"),
            wait_for_within("next", "DECO-2 Beta task", 10_000),
            // Beta still runs: its end starts a Turn, which a pair written then would stop.
            wait_for_within("ended", "NOTIFIED-ONE", 30_000),
        ],
    );
    let focused = subagent_recorded()["expected"]["cases"]["focus"]["snapshots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["after"] == "focused")
        .unwrap()["rows"]["38"]
        .as_str()
        .unwrap()
        .replace("DECO-2", "DECO-1");
    assert_eq!(agent_rows(cap.screen("focused"))[0], focused);
    // The stopped one keeps its row, which the command goes on decorating.
    let next = agent_rows(cap.screen("next"));
    assert_eq!(next.len(), 2, "{next:?}");
    assert!(next[0].starts_with("❯ ◯ DECO-2 Alpha task"), "{next:?}");
    let calls = fs::read_to_string(probe.dir("ws").join("calls")).unwrap();
    let calls: Vec<Value> = calls
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    let stopped = &calls[0]["tasks"][0]["id"];
    assert_eq!(calls[0]["tasks"][0]["label"], "Alpha task");
    let tasks = calls[1]["tasks"].as_array().unwrap();
    let task = tasks.iter().find(|task| task["id"] == *stopped).unwrap();
    assert_eq!(task["status"], "killed");
}

#[test]
fn subagent_status_line_skips_commands_requiring_a_plugin_directory() {
    use ryuzi_engine::adapters::output::hooks::subagent_status_line;
    use ryuzi_engine::application::retry::Interrupt;
    let probe = Probe::new();
    let ws = probe.dir("ws");
    for name in [
        "RYUZI_PLUGIN_ROOT",
        "RYUZI_PLUGIN_DATA",
        "CLAUDE_PLUGIN_ROOT",
        "CLAUDE_PLUGIN_DATA",
    ] {
        let command = format!("touch ran; echo \"${{{name}}}\"");
        subagent_status_line(&command, &ws, &json!({"tasks":[]}), &Interrupt::default());
        assert!(!ws.join("ran").exists(), "{name}");
    }
}

/// `GMe` and `VMe`: no call with all hooks off, nor in a workspace that is not trusted.
#[test]
#[ignore = "pseudo-console lane"]
fn subagent_status_line_requires_trust_and_enabled_hooks() {
    for trusted in [true, false] {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&if trusted { vec![ws.as_path()] } else { vec![] });
        let command = r#"touch ran; echo '{"id":"x","content":"RAN"}'"#;
        probe.write_settings(
            &json!({"disableAllHooks":trusted,
                "subagentStatusLine":{"type":"command","command":command}})
            .to_string(),
        );
        let mock = agents_mock(&probe.dir("mock"));
        let mut steps = vec![wait_for(
            "ready",
            if trusted {
                "manual mode on"
            } else {
                "Accessing workspace:"
            },
        )];
        if trusted {
            steps.extend([
                text("prompt", "Run two agents."),
                keys("send", &["Enter"]),
                wait_for_within("rows", "general-purpose  Beta task", 30_000),
                observe_text("ran", "RAN", 1500),
                wait_for_within("ended", "NOTIFIED-TWO", 30_000),
            ]);
            steps.extend(exit_when_idle())
        } else {
            steps.extend([keys("reject", &["Esc"]), wait_exit("exit")])
        }
        let env = [("ANTHROPIC_BASE_URL", mock.base_url())];
        let args = ["--model", "claude-opus-5-5"];
        probe.launch_with(&args, &ws, (120, 40), &steps, &env);
        assert!(!ws.join("ran").exists(), "trusted {trusted}");
    }
}

/// `Xht`: the whole output of a command that exits with 0, nothing otherwise; cut at 5 s; no
/// terminal size or effort in its environment.
#[test]
fn subagent_status_line_runner() {
    use ryuzi_engine::adapters::output::hooks::subagent_status_line;
    use ryuzi_engine::application::retry::Interrupt;
    let probe = Probe::new();
    let ws = probe.dir("ws");
    let run = |command: &str| {
        subagent_status_line(command, &ws, &json!({"tasks":[]}), &Interrupt::default())
    };
    assert_eq!(run(r"printf 'a\n\n  b\n'").as_deref(), Some("a\n\n  b\n"));
    assert_eq!(run("cat").as_deref(), Some(r#"{"tasks":[]}"#));
    assert_eq!(run("echo FAILED-ROW; exit 3"), None);
    assert_eq!(
        run(r#"echo "${LINES-none} ${RYUZI_EFFORT-none} $RYUZI""#).as_deref(),
        Some("none none 1\n")
    );
    let started = std::time::Instant::now();
    assert_eq!(run("sleep 8; echo late"), None);
    assert!(started.elapsed() < std::time::Duration::from_secs(7));
}
