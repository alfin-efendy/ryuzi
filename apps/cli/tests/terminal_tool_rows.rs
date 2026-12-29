//! Tool call rows wider than the screen, on a 120x40 pseudo console, against
//! fixtures/terminal/tool-call-rows-wide-120x40.json (f02-terminal-interaction R15), and the
//! grouped row counting Bash reads, searches and listings against
//! fixtures/terminal/grouped-bash-120x40.json (R79), and a click that opens and closes a grouped
//! row in place against fixtures/terminal/result-clicks-120x40.json (R80), and where the later
//! rows of a wrapped call row and command echo start against
//! fixtures/terminal/wrapped-rows-120x40.json (R15, R22), and the rows TaskStop has of its own against
//! fixtures/terminal/own-tool-rows-120x40.json (R79).
#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, tool_uses_script, MockProvider};
use common::shell::{
    cell_styles, exit_by_ctrl_c_twice, fixture_rows, forward, inverse_runs, keys, observe_text,
    post, quick, raw, row, rows_text, sleep, text, wait_for, wait_for_rows, wait_for_within,
    wait_gone, Capture, Probe, Step, PRODUCT, VERSION,
};
use std::fs;
use std::path::Path;

const MODEL: &str = "claude-opus-5-5";
const FIXTURE: &str = "terminal/tool-call-rows-wide-120x40.json";

fn variant<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["variants"]
        .array()
        .iter()
        .find(|v| v["variant"].str() == name)
        .unwrap_or_else(|| panic!("no variant {name}"))
}

fn snapshot<'a>(variant: &'a Json, label: &str) -> &'a Json {
    variant["snapshots"]
        .array()
        .iter()
        .find(|s| s["labels"].strings().iter().any(|l| l == label))
        .unwrap_or_else(|| panic!("no snapshot {label}"))
}

/// Compares rows `from..to` of `screen` with the recording's rows: a row the recording does not
/// list is blank, '{blink}' is either state of the call's mark, and a completion row is compared
/// up to its random verb.
fn assert_recorded(screen: &Json, recorded: &Json, (from, to): (usize, usize), context: &str) {
    let expected = fixture_rows(&recorded["rows"], 120, "");
    for at in from..to {
        let want = expected
            .iter()
            .find(|(index, _)| *index == at)
            .map_or("", |(_, text)| text.as_str());
        let actual = row(screen, at);
        if let Some(rest) = want.strip_prefix("{blink}") {
            assert!(
                actual == format!("● {rest}") || actual == format!("  {rest}"),
                "{context}: row {at}: expected {want:?}, got {actual:?}"
            );
        } else if want.starts_with("✻ {pastVerb}") {
            assert!(actual.starts_with("✻ "), "{context}: row {at}: {actual:?}");
        } else {
            assert_eq!(actual, want, "{context}: row {at}");
        }
    }
}

fn queue(probe: &Probe, name: &str, script: String) -> String {
    let path = probe.dir("mock").join(format!("{name}.sse"));
    fs::write(&path, script).unwrap();
    path.display().to_string()
}

fn workspace(probe: &Probe) -> std::path::PathBuf {
    let ws = probe.home.join("ws");
    fs::create_dir_all(&ws).unwrap();
    probe.seed_profile(&[&ws]);
    ws
}

fn input(fixture: &Json, script: &str, ws: &Path) -> String {
    let input = &fixture["scripts"][script]["toolUse"]["input"];
    input.to_text().replace(
        "{workspace}",
        &ws.display().to_string().replace('\\', "\\\\"),
    )
}

/// A Read of a 150-character path with wide characters: its 'Reading' row and the row after '⎿'
/// break by cell across the whole width, a wide character that does not fit the last cell starts
/// the next row, and the call collapses to 'Read 1 file' once the reply ends.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_wide_read_call_wraps_as_recorded() {
    let fixture = common::fixture(FIXTURE);
    let recorded = variant(&fixture, "read-wide");
    let probe = Probe::new();
    let ws = workspace(&probe);
    let call = input(&fixture, "read-wide-queue-1", &ws);
    let file = Json::parse(&call)["file_path"].str().to_owned();
    fs::create_dir_all(Path::new(&file).parent().unwrap()).unwrap();
    fs::write(&file, "line one\nline two\n").unwrap();
    let read = queue(
        &probe,
        "read",
        tool_use_script("msg_f0223_r1", "toolu_f0223_r1", "Read", &call),
    );
    let done = queue(&probe, "done", text_script("msg_f0223_r2", "READ-DONE"));
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--target-model",
            MODEL,
            "--manual-ticks",
            "--queue-events",
            &read,
            "--queue-events",
            &done,
        ],
    );
    // The call's six events go at once; the reply after it is held while its rows are read.
    mock.tick(6);
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "Read the file."),
        keys("send", &["Enter"]),
        wait_for("read-running-2", "Reading"),
        post("release", &format!("{}/__mock/tick?n=100", mock.base_url())),
        wait_for("read-done", "READ-DONE"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
        ],
    );
    for label in ["read-running-2", "read-done"] {
        assert_recorded(
            capture.screen(label),
            snapshot(recorded, label),
            (6, 34),
            label,
        );
    }
    assert_eq!(capture.exit_code(), 0);
}

/// A Bash call of a 150-character command with wide characters, refused at its permission
/// prompt: the row after '⎿  $' breaks by cell and continues five cells in, both while the prompt
/// is open and once the call is refused.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_wide_bash_call_refused_at_its_prompt_wraps_as_recorded() {
    let fixture = common::fixture(FIXTURE);
    let recorded = variant(&fixture, "bash-wide-refused");
    let probe = Probe::new();
    let ws = workspace(&probe);
    let call = input(&fixture, "bash-wide-refused-queue-1", &ws);
    let bash = queue(
        &probe,
        "bash",
        tool_use_script("msg_f0223_b1", "toolu_f0223_b1", "Bash", &call),
    );
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &["--target-model", MODEL, "--queue-events", &bash],
    );
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "Make the folder."),
        keys("send", &["Enter"]),
        wait_for("bash-prompt", "Do you want"),
        keys("refuse", &["Escape"]),
        wait_for("bash-refused", "Did not run 1 call"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
        ],
    );
    // Rows 24 to 33 of the open prompt are the permission prompt's own layout (F08).
    assert_recorded(
        capture.screen("bash-prompt"),
        snapshot(recorded, "bash-prompt"),
        (6, 24),
        "bash-prompt",
    );
    assert_recorded(
        capture.screen("bash-refused"),
        snapshot(recorded, "bash-refused"),
        (6, 34),
        "bash-refused",
    );
    assert_eq!(capture.exit_code(), 0);
}

/// A Glob and a Grep that ran collapse to the group row of searches in every permission mode, as
/// the comparator groups them by tool (chunk-xghz0rbr.js, `isSearchOrReadCommand`): in acceptEdits
/// and in bypassPermissions (--yolo) as in the default mode (grep-glob-default-mode-120x40.json)
/// and as a Grep in acceptEdits (turn-keys-120x40.json, s-grep-accept), not as 'Ran 1 call'
/// (dogfood finding 2026-12-22 22:05).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn searches_collapse_to_their_group_in_every_mode() {
    let accept = ["--permission-mode", "acceptEdits"];
    let yolo = ["--yolo"];
    for (args, mode) in [
        (&accept[..], "accept edits on"),
        (&yolo[..], "bypass permissions on"),
    ] {
        let probe = Probe::new();
        let ws = workspace(&probe);
        fs::write(ws.join("notes.txt"), "alpha\n").unwrap();
        let glob = queue(
            &probe,
            "glob",
            tool_use_script("msg_s1", "toolu_s1", "Glob", r#"{"pattern":"*.txt"}"#),
        );
        let grep = queue(
            &probe,
            "grep",
            tool_use_script("msg_s2", "toolu_s2", "Grep", r#"{"pattern":"alpha"}"#),
        );
        let done = queue(&probe, "done", text_script("msg_s3", "SEARCH-DONE"));
        let mock = MockProvider::start_with(
            &probe.dir("mock"),
            &[
                "--target-model",
                MODEL,
                "--queue-events",
                &glob,
                "--queue-events",
                &grep,
                "--queue-events",
                &done,
            ],
        );
        let mut steps = match mode {
            "bypass permissions on" => vec![
                wait_for("warning", "Yes, I accept"),
                keys("down", &["Down"]),
                wait_for("focus", "❯ Yes, I accept"),
                keys("yes", &["Enter"]),
            ],
            _ => Vec::new(),
        };
        steps.extend([
            wait_for("composer", mode),
            text("prompt", "Search."),
            keys("send", &["Enter"]),
            quick(wait_for("reply", "SEARCH-DONE")),
            wait_for("done", "  Searched for 2 patterns"),
        ]);
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(
            args,
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", MODEL.into()),
            ],
        );
        let done = capture.screen("done");
        let screen = (0..40)
            .map(|at| row(done, at))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            screen.contains("  Searched for 2 patterns"),
            "{mode}:\n{screen}"
        );
        assert!(!screen.contains("Ran 1 call"), "{mode}:\n{screen}");
        assert_eq!(capture.exit_code(), 0);
    }
    yolo_read_edit_and_write_rows_are_the_recorded_ones();
}

/// The rows finished Read, Edit and Write calls leave under --yolo. The Read and the Edit are the
/// turn of permission-default-mode-first-prompt-120x40.json's screen bypassDone (case
/// user-bypassPermissions): a Bash call and the Read, folded into one group row, then the Edit's
/// call, result and diff rows.
fn yolo_read_edit_and_write_rows_are_the_recorded_ones() {
    let settings = common::fixture("settings/permission-default-mode-first-prompt-120x40.json");
    let recorded = fixture_rows(&settings["screens"]["bypassDone"]["rows"], 120, "");
    // The recording writes the finished Edit's mark as '{blinkDot}'.
    let turn: Vec<(usize, String)> = (8..=15)
        .map(|at| {
            let want = recorded.iter().find(|(index, _)| *index == at);
            let want = want.map_or("", |(_, text)| text.as_str());
            (at, want.replace("{blinkDot}", "●"))
        })
        .collect();
    yolo_turn("Run the checks.", "Done.", &turn, |ws| {
        let notes = ws.join("notes.txt");
        fs::write(&notes, "alpha\n").unwrap();
        vec![
            (
                "Bash",
                serde_json::json!({"command":"mkdir c09-marker","description":"Make the marker"}),
            ),
            ("Read", serde_json::json!({"file_path":notes})),
            (
                "Edit",
                serde_json::json!({"file_path":notes,"old_string":"alpha","new_string":"beta"}),
            ),
        ]
    });

    // The rows of a Write under bypassPermissions, recorded in that mode.
    let kinds = common::fixture("terminal/bypass-write-120x40.json");
    let before = kinds["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == "short")
        .and_then(|case| {
            case["steps"]
                .array()
                .iter()
                .find(|step| step["label"].str() == "before")
        })
        .expect("the recorded short Write");
    let write: Vec<(usize, String)> = before["rows"]
        .array()
        .iter()
        .map(|pair| (pair[0].integer() as usize, pair[1].str().to_owned()))
        .filter(|(at, _)| (8..=12).contains(at))
        .collect();
    assert_eq!(write.len(), 5);
    yolo_turn("Run it.", "CASE-DONE", &write, |ws| {
        let content = "line 00\nline 01\nline 02\n";
        vec![(
            "Write",
            serde_json::json!({"file_path":ws.join("note.txt"),"content":content}),
        )]
    });
}

/// Runs one turn under --yolo, one reply for each of `calls` and then `done`, and compares `rows`
/// of the finished turn's screen.
fn yolo_turn(
    prompt: &str,
    done: &str,
    rows: &[(usize, String)],
    calls: impl FnOnce(&Path) -> Vec<(&'static str, serde_json::Value)>,
) {
    let probe = Probe::new();
    let ws = workspace(&probe);
    let mut scripts: Vec<String> = calls(&ws)
        .into_iter()
        .enumerate()
        .map(|(index, (tool, input))| {
            tool_use_script(
                &format!("msg_y{index}"),
                &format!("toolu_y{index}"),
                tool,
                &input.to_string(),
            )
        })
        .collect();
    scripts.push(text_script("msg_end", done));
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    for (index, script) in scripts.into_iter().enumerate() {
        args.push("--queue-events".into());
        args.push(queue(&probe, &format!("yolo-{index}"), script));
    }
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let mut steps = vec![
        wait_for("warning", "Yes, I accept"),
        keys("down", &["Down"]),
        wait_for("focus", "❯ Yes, I accept"),
        keys("yes", &["Enter"]),
        wait_for("composer", "bypass permissions on"),
        text("prompt", prompt),
        keys("send", &["Enter"]),
        quick(wait_for("reply", done)),
        wait_for_rows("done", rows, 40),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--yolo"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
        ],
    );
    mock.finish();
    for (at, want) in rows {
        assert_eq!(&row(capture.screen("done"), *at), want, "--yolo row {at}");
    }
    assert_eq!(capture.exit_code(), 0);
}

const GROUPED: &str = "terminal/grouped-bash-120x40.json";

/// One prompt of a grouped-bash variant: its text, how many tool calls answer it, the title its
/// last call's row shows while the held reply waits, the held reply's text, and a call row of the
/// detailed transcript.
struct Prompt {
    tag: &'static str,
    text: &'static str,
    calls: usize,
    title: &'static str,
    done: &'static str,
    detail: &'static str,
}

/// The steps of `prompts`: each prompt's calls are released, its active rows taken once the last
/// call's title shows, the held reply released, the collapsed rows taken, then the detailed
/// transcript (Ctrl+O) and the rows after closing it.
fn grouped_steps(mock: &MockProvider, prompts: &[Prompt]) -> Vec<Step> {
    let tick = |n: usize| format!("{}/__mock/tick?n={n}", mock.base_url());
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    for p in prompts {
        let tag = p.tag;
        steps.extend([
            post(&format!("{tag}-calls"), &tick(6 * p.calls)),
            text(&format!("{tag}-type"), p.text),
            keys(&format!("{tag}-send"), &["Enter"]),
            wait_for(&format!("{tag}-active-2"), p.title),
            post(&format!("{tag}-release"), &tick(6)),
            // The completion row comes a moment after the reply.
            wait_for(&format!("{tag}-done"), &format!("● {}\n\n✻ ", p.done)),
            keys(&format!("{tag}-open"), &["Ctrl+O"]),
            wait_for(&format!("{tag}-detail"), p.detail),
            keys(&format!("{tag}-close"), &["Ctrl+O"]),
            wait_gone(&format!("{tag}-closed"), p.detail),
        ]);
    }
    steps.extend(exit_by_ctrl_c_twice());
    steps
}

/// The differences of rows 6 to 32 of `screen` from a grouped-bash snapshot, read at the vertical
/// shift of at most two rows that leaves the fewest: the rows under the transcript, a tip under the
/// spinner and the detailed transcript's last rows, are other requirements' and move it. '{blink}'
/// is either state of the call's mark, '{spinner}' and Ryuzi's spinner row are not compared, a
/// completion row is compared up to its random verb, '{time}' is the local time of the detailed
/// transcript's model label and '<run>' the probe's home.
fn grouped_differences(screen: &Json, recorded: &Json, home: &str) -> Vec<String> {
    let expected = fixture_rows(&recorded["rows"], 120, "");
    let spinner = |text: &str| text.contains("… (") && text.ends_with(" tokens)");
    let at_shift = |shift: isize| {
        let mut differences = Vec::new();
        for at in 6..=32 {
            let want = expected
                .iter()
                .find(|(index, _)| *index == at)
                .map_or("", |(_, text)| text.as_str());
            let actual = row(screen, at.saturating_add_signed(shift)).replace(home, "<run>");
            let same = if let Some(rest) = want.strip_prefix("{blink}") {
                actual == format!("● {rest}") || actual == format!("  {rest}")
            } else if want == "{spinner}" || (want.is_empty() && spinner(&actual)) {
                true
            } else if want.starts_with("✻ {pastVerb}") {
                actual.starts_with("✻ ")
            } else if want.contains("{time}") {
                let time: Vec<&str> = actual.split_whitespace().take(2).collect();
                actual == want.replace("{time}", &time.join(" "))
            } else {
                actual == want
            };
            if !same {
                differences.push(format!(
                    "row {at} (shift {shift}): expected {want:?}, got {actual:?}"
                ));
            }
        }
        differences
    };
    (-2..=2)
        .map(at_shift)
        .min_by_key(Vec::len)
        .unwrap_or_default()
}

// Both mixed recordings fit Search(pattern: "needle", path: "<run>\ws\sample.txt")
// on one row. The usual probe suffix can push the closing parenthesis past column 120.
fn group_probe(name: &str) -> Probe {
    if name == "mixed" {
        Probe::with_short_home()
    } else {
        Probe::new()
    }
}

/// Launches a grouped-bash variant against the mock with its scripts, Bash allowed by the local
/// settings and sample.txt in the workspace; returns the capture, the mock's requests and the
/// probe's home as the screen spells it.
fn grouped_run(fixture: &Json, name: &str, prompts: &[Prompt]) -> (Capture, Vec<Json>, String) {
    let probe = group_probe(name);
    let ws = workspace(&probe);
    if name == "classic" {
        probe.write_settings(r#"{"theme":"auto","tui":"default"}"#);
    }
    fs::write(
        ws.join("sample.txt"),
        fixture["workspaceFiles"]["sample.txt"].str(),
    )
    .unwrap();
    fs::create_dir_all(ws.join(".ryuzi")).unwrap();
    fs::write(
        ws.join(".ryuzi/settings.local.json"),
        r#"{"permissions":{"allow":["Bash"]}}"#,
    )
    .unwrap();
    let workspace = ws.display().to_string().replace('\\', "\\\\");
    let mut args = vec![
        "--target-model".to_owned(),
        MODEL.to_owned(),
        "--manual-ticks".to_owned(),
    ];
    for (index, script) in fixture["scripts"][name].array().iter().enumerate() {
        let events = match script.get("toolUse") {
            Some(call) => tool_use_script(
                &format!("msg_{}", call["id"].str()),
                call["id"].str(),
                call["name"].str(),
                &call["input"].to_text().replace("{workspace}", &workspace),
            ),
            None => text_script(script["text"]["id"].str(), script["text"]["text"].str()),
        };
        args.push("--queue-events".into());
        args.push(queue(&probe, &format!("{name}-{index}"), events));
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&probe.dir("mock"), &args);
    let steps = grouped_steps(&mock, prompts);
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
        ],
    );
    let home = probe.home.display().to_string();
    (capture, mock.finish(), home)
}

/// The tool results the requests carry, each once in the order first sent: each call's ID and
/// whether it failed, and its output. Check the calls themselves against the scripts too.
fn assert_results(requests: &[Json], fixture: &Json, name: &str, home: &str) {
    let calls: Vec<&Json> = fixture["scripts"][name]
        .array()
        .iter()
        .filter_map(|script| script.get("toolUse"))
        .collect();
    let mut seen = Vec::new();
    let workspace = format!(r"{home}\ws");
    let failed = |block: &Json| matches!(block.get("is_error"), Some(Json::Bool(true)));
    let mut sent: Vec<(String, bool, String)> = Vec::new();
    for request in requests {
        let body = Json::parse(request["bodyUtf8"].str());
        let Some(messages) = body.get("messages") else {
            continue;
        };
        for message in messages.array() {
            let Json::Array(content) = &message["content"] else {
                continue;
            };
            for block in content {
                if block["type"].str() == "tool_use" {
                    let id = block["id"].str();
                    if !seen.iter().any(|s| s == id) {
                        let want = calls[seen.len()];
                        assert_eq!(block["id"], want["id"]);
                        assert_eq!(block["name"], want["name"]);
                        let input = block["input"]
                            .to_text()
                            .replace(&workspace.replace('\\', "\\\\"), "{workspace}");
                        assert_eq!(Json::parse(&input), want["input"], "{name}: {id}");
                        seen.push(id.to_owned());
                    }
                    continue;
                }
                if block["type"].str() != "tool_result" {
                    continue;
                }
                let id = block["tool_use_id"].str();
                if sent.iter().any(|(seen, ..)| seen == id) {
                    continue;
                }
                let text = match &block["content"] {
                    Json::Array(parts) => parts.iter().map(|p| p["text"].str()).collect(),
                    other => other.str().to_owned(),
                };
                sent.push((id.to_owned(), failed(block), text));
            }
        }
    }
    let recorded: Vec<&Json> = variant(fixture, name)["toolResults"]
        .array()
        .iter()
        .flat_map(Json::array)
        .collect();
    assert_eq!(seen.len(), calls.len(), "{name}: calls");
    assert_eq!(sent.len(), recorded.len(), "{name}: results");
    for ((id, error, text), want) in sent.iter().zip(recorded) {
        assert_eq!(id, want["tool_use_id"].str(), "{name}");
        assert_eq!(*error, failed(want), "{name}: {id}");
        assert_eq!(
            text.replace(home, "<run>"),
            want["content"].str(),
            "{name}: {id}"
        );
    }
}

/// Checks the active, collapsed, detailed and closed rows of each prompt of a grouped-bash
/// variant. A failure lists every differing row with the whole screen.
fn assert_prompts(capture: &Capture, recorded: &Json, prompts: &[Prompt], home: &str) {
    let mut failures = Vec::new();
    for p in prompts {
        for kind in ["active-2", "done", "detail", "closed"] {
            let label = format!("{}-{kind}", p.tag);
            let screen = capture.screen(&label);
            let differences = grouped_differences(screen, snapshot(recorded, &label), home);
            if !differences.is_empty() {
                let rows: Vec<String> = (0..40)
                    .map(|at| format!("{at:2}|{}", row(screen, at).replace(home, "<run>")))
                    .collect();
                failures.push(format!(
                    "{label}:\n{}\n{}",
                    differences.join("\n"),
                    rows.join("\n")
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// fixtures/terminal/grouped-bash-120x40.json, singles: `cat sample.txt`, `grep needle
/// sample.txt`, `ls` and `printf hello`, each in a prompt of its own, show their description while
/// the reply after them is held (the search with no row under it), then collapse to 'Read 1
/// file', 'Searched for 1 pattern', 'Listed 1 directory' and 'Ran 1 shell command'; Ctrl+O shows
/// each command with its output.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn bash_reads_searches_and_listings_collapse_as_recorded() {
    let fixture = common::fixture(GROUPED);
    let prompts = [
        Prompt {
            tag: "p1",
            text: "Step one.",
            calls: 1,
            title: "Showing the sample",
            done: "ONE-DONE",
            detail: "Bash(cat sample.txt)",
        },
        Prompt {
            tag: "p2",
            text: "Step two.",
            calls: 1,
            title: "Finding the needle",
            done: "TWO-DONE",
            detail: "Bash(grep needle sample.txt)",
        },
        Prompt {
            tag: "p3",
            text: "Step three.",
            calls: 1,
            title: "Listing the folder",
            done: "THREE-DONE",
            detail: "Bash(ls)",
        },
        Prompt {
            tag: "p4",
            text: "Step four.",
            calls: 1,
            title: "Printing a word",
            done: "FOUR-DONE",
            detail: "Bash(printf hello)",
        },
    ];
    let (capture, requests, home) = grouped_run(&fixture, "singles", &prompts);
    let recorded = variant(&fixture, "singles");
    assert_prompts(&capture, recorded, &prompts, &home);
    assert_results(&requests, &fixture, "singles", &home);
    assert_eq!(capture.exit_code(), 0);
}

/// fixtures/terminal/grouped-bash-120x40.json, mixed: a read piped to a search counts as a
/// search, a read followed by an unrelated command as a shell command, a failed read as a read
/// that failed; Bash and native Read and Grep calls in replies of their own fold into 'Searched
/// for 2 patterns, read 1 file, listed 1 directory', drawn as the last call's rows alone while the
/// group is active.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mixed_commands_and_consecutive_calls_collapse_as_recorded() {
    let fixture = common::fixture(GROUPED);
    let prompts = [
        Prompt {
            tag: "m1",
            text: "Mix one.",
            calls: 1,
            title: "Finding the needle",
            done: "PIPE-DONE",
            detail: "Bash(cat sample.txt | grep needle)",
        },
        Prompt {
            tag: "m2",
            text: "Mix two.",
            calls: 1,
            title: "Showing and make",
            done: "AND-DONE",
            detail: "Bash(cat sample.txt && mkdir made)",
        },
        Prompt {
            tag: "m3",
            text: "Mix three.",
            calls: 1,
            title: "Showing a missing file",
            done: "FAIL-DONE",
            detail: "Bash(cat missing.txt)",
        },
        Prompt {
            tag: "m4",
            text: "Mix four.",
            calls: 5,
            title: "Listing the folder",
            done: "MIX-DONE",
            detail: "Bash(ls)",
        },
    ];
    let (capture, requests, home) = grouped_run(&fixture, "mixed", &prompts);
    let recorded = variant(&fixture, "mixed");
    assert_results(&requests, &fixture, "mixed", &home);
    assert_prompts(&capture, recorded, &prompts, &home);
    assert_eq!(capture.exit_code(), 0);
}

/// fixtures/terminal/grouped-bash-120x40.json, boundaries: `printf hello` between two reads stays
/// in the group ('Read 2 files, ran 1 shell command'), and a failed read, a native Read and a Bash
/// search fold into 'Searched for 1 pattern, read 1 file · 1 failed'; while that group is active
/// the search's row shows the Read's file under its title.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_group_keeps_its_boundaries_as_recorded() {
    let fixture = common::fixture(GROUPED);
    let prompts = [
        Prompt {
            tag: "g1",
            text: "Group one.",
            calls: 3,
            title: "Showing the first line",
            done: "RAN-DONE",
            detail: "Bash(head -1 sample.txt)",
        },
        Prompt {
            tag: "g2",
            text: "Group two.",
            calls: 3,
            title: "Finding the needle",
            done: "FAILMIX-DONE",
            detail: "Bash(grep needle sample.txt)",
        },
    ];
    let (capture, requests, home) = grouped_run(&fixture, "boundaries", &prompts);
    let recorded = variant(&fixture, "boundaries");
    assert_prompts(&capture, recorded, &prompts, &home);
    assert_results(&requests, &fixture, "boundaries", &home);
    assert_eq!(capture.exit_code(), 0);
}

/// In classic, a plain shell command splits the counted runs even while the reply is held.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn classic_bash_groups_match_the_recorded_runs() {
    let fixture = common::fixture(GROUPED);
    let recorded = variant(&fixture, "classic");
    let prompts = [
        ("c1", "Step one.", 1, "Reading 1 file…", "ONE-DONE"),
        ("c2", "Step two.", 1, "Searching for 1 pattern…", "TWO-DONE"),
        ("c3", "Step three.", 1, "Bash(printf hello)", "THREE-DONE"),
        ("c4", "Step four.", 4, "listing 1 directory…", "MIX-DONE"),
    ]
    .map(|(tag, text, calls, title, done)| Prompt {
        tag,
        text,
        calls,
        title,
        done,
        detail: "Showing detailed transcript",
    });
    let (capture, requests, home) = grouped_run(&fixture, "classic", &prompts);
    assert_results(&requests, &fixture, "classic", &home);
    for prompt in &prompts {
        for kind in ["active-2", "done", "detail", "closed"] {
            let label = format!("{}-{kind}", prompt.tag);
            let screen = capture.screen(&label);
            let rows = fixture_rows(&snapshot(recorded, &label)["rows"], 120, "");
            let echo = format!("❯ {}", prompt.text);
            let start = rows.iter().find(|(_, text)| text == &echo).unwrap().0;
            let actual = (0..40)
                .find(|&at| row(screen, at) == echo)
                .unwrap_or_else(|| panic!("{label}: missing {echo}"));
            // Compare the call rows between the prompt and the spinner or reply, including gaps.
            for offset in 1..40 - start {
                let want = rows
                    .iter()
                    .find(|(i, _)| *i == start + offset)
                    .map_or("", |(_, text)| text.as_str());
                if want == "{spinner}" || want.contains("{time}") || want.contains(prompt.done) {
                    break;
                }
                let got = row(screen, actual + offset).replace(&home, "<run>");
                if let Some(rest) = want.strip_prefix("{blink}") {
                    assert!(
                        got == format!("● {rest}") || got == format!("  {rest}"),
                        "{label} offset {offset}: expected {want:?}, got {got:?}"
                    );
                } else {
                    assert_eq!(got, want, "{label} offset {offset}");
                }
            }
        }
    }
    assert_eq!(capture.exit_code(), 0);
}

const CLICKS: &str = "terminal/result-clicks-120x40.json";

/// One input of a result-clicks case and the screens recorded after it: its last screen's rows
/// (a step marked 'same' repeats the rows before), inverse cells and clipboard writes, and the
/// rows of its first snapshot.
struct Clicked {
    label: String,
    input: Json,
    /// The milliseconds from the input before, as recorded.
    since: Option<i64>,
    rows: Vec<String>,
    first: Vec<String>,
    inverse: Vec<(usize, usize, usize)>,
    writes: Vec<String>,
}

fn clicks_case<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"))
}

/// The case's rows before its first input, and each input with the screens after it.
fn clicked(case: &Json) -> (Vec<String>, Vec<Clicked>) {
    let mut rows = vec![String::new(); 40];
    let mut start = Vec::new();
    let mut inputs: Vec<Clicked> = Vec::new();
    for step in case["steps"].array() {
        if let Some(listed) = step.get("rows") {
            rows = vec![String::new(); 40];
            for (at, text) in fixture_rows(listed, 120, "") {
                rows[at] = text;
            }
        }
        let inverse = step["inverse"]
            .array()
            .iter()
            .map(|run| {
                let at = |i: usize| run[i].integer() as usize;
                (at(0), at(1), at(2))
            })
            .collect();
        match (step.get("input"), inputs.last_mut()) {
            (Some(input), _) => inputs.push(Clicked {
                label: step["label"].str().to_owned(),
                input: input.clone(),
                since: step.get("sinceMs").map(Json::integer),
                rows: rows.clone(),
                first: rows.clone(),
                inverse,
                writes: step["writes"].strings(),
            }),
            (None, Some(last)) => {
                last.rows = rows.clone();
                last.inverse = inverse;
            }
            (None, None) => start = rows.clone(),
        }
    }
    (start, inputs)
}

/// Whether a recorded row is the comparator's own header, with its logo and name.
fn header_row(text: &str) -> bool {
    text.contains("Claude Code v")
        || text.contains("API Usage Billing")
        || text
            .chars()
            .any(|c| matches!(c, '▐' | '▛' | '▜' | '▝' | '▘' | '▀'))
}

/// Whether a recorded row is compared: the comparator's header rows and the detailed
/// transcript's footer are other requirements'.
fn compared(text: &str) -> bool {
    !header_row(text) && !text.starts_with("  Showing detailed transcript")
}

/// The rows of `screen` that differ from the `recorded` rows ([`compared`]): '{completion}' is a
/// completion row with any verb, '{stamp}' a reply's clock and '<run>' the probe's home. The
/// effort notice of the launch's first seconds, at the end of the notice row or of the classic
/// footer, is not compared.
fn click_differences(screen: &Json, recorded: &[String], home: &str) -> Vec<String> {
    let mut differences = Vec::new();
    for (at, want) in recorded.iter().enumerate() {
        if !compared(want) {
            continue;
        }
        let actual = row(screen, at).replace(home, "<run>");
        let actual = match actual.strip_suffix("◐ medium · /effort") {
            Some(rest) => rest.trim_end_matches(' ').to_owned(),
            None => actual,
        };
        let same = if want == "{completion}" {
            actual.starts_with("✻ ")
        } else if let Some((_, model)) = want.split_once("{stamp} ") {
            actual.ends_with(&format!(" {model}"))
        } else {
            &actual == want
        };
        if !same {
            differences.push(format!("row {at}: expected {want:?}, got {actual:?}"));
        }
    }
    differences
}

/// How long the notice of a copy that names /config shows.
const COPY_NOTICE_MS: i64 = 4000;

/// The wait for the screen an input leaves: a row that changed to text the screen before did not
/// show (not required, so that a failure lists the screens), the text a changed row no longer
/// shows, or else a pause longer than a click's close, or shorter when the recording sent the next
/// input `next` milliseconds later.
fn wait_after(label: &str, before: &[String], after: &[String], next: Option<i64>) -> Step {
    let plain = |text: &str| !text.contains('{') && compared(text) && !text.trim().is_empty();
    let changed: Vec<usize> = (6..40).filter(|&at| before[at] != after[at]).collect();
    if let Some(&at) = changed
        .iter()
        .find(|&&at| plain(&after[at]) && !before.contains(&after[at]))
    {
        return observe_text(label, &rows_text(&[(at, after[at].clone())], 40), 5000);
    }
    if let Some(&at) = changed
        .iter()
        .find(|&&at| plain(&before[at]) && !after.contains(&before[at]))
    {
        return wait_gone(label, before[at].trim());
    }
    // A click's close comes 250 ms after it (fixtures/terminal/result-clicks-120x40.json, seq
    // close-200 and close-300): a screen that must not change is read after that, unless the
    // recording's next input came sooner (double: open-2 165 ms after open-1).
    match next {
        Some(next) if next < 400 => sleep(label, 100),
        _ => sleep(label, 400),
    }
}

/// What a result-clicks replay saw: the capture, the recorded inputs, the clipboard writes, the
/// mock's requests and the probe's home.
type Replayed = (Capture, Vec<Clicked>, Vec<String>, Vec<Json>, String);

/// Replays a result-clicks case: the prompts against the case's scripted replies, the draft, and
/// each recorded input, reading the screen it leaves.
fn clicks_run(fixture: &Json, name: &str) -> Replayed {
    let case = clicks_case(fixture, name);
    let probe = group_probe(name);
    let ws = workspace(&probe);
    probe.write_settings(&case["settings"].to_text());
    fs::write(
        ws.join("sample.txt"),
        fixture["workspaceFiles"]["sample.txt"].str(),
    )
    .unwrap();
    fs::create_dir_all(ws.join(".ryuzi")).unwrap();
    fs::write(
        ws.join(".ryuzi/settings.local.json"),
        fixture["localSettings"].to_text(),
    )
    .unwrap();
    let workspace = ws.display().to_string().replace('\\', "\\\\");
    let replies = &fixture["replies"];
    let reply = |text: &str| match text {
        "{long}" => replies["long"].str().to_owned(),
        "{tall}" => replies["tall"].str().to_owned(),
        "{fenced}" => replies["fenced"].str().to_owned(),
        other => other.to_owned(),
    };
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    let mut answers = Vec::new();
    for (index, script) in case["scripts"].array().iter().enumerate() {
        let events = match script.get("toolUse") {
            Some(call) => tool_use_script(
                &format!("msg_{}", call["id"].str()),
                call["id"].str(),
                call["name"].str(),
                &call["input"].to_text().replace("{workspace}", &workspace),
            ),
            None => {
                let text = reply(script["text"]["text"].str());
                // The scroll case's first reply wraps across three screen rows.
                let last = text.lines().last().unwrap().trim();
                answers.push(if last.len() > 120 {
                    last.split_whitespace().last().unwrap().to_owned()
                } else {
                    last.to_owned()
                });
                text_script(script["text"]["id"].str(), &text)
            }
        };
        args.push("--queue-events".into());
        args.push(queue(&probe, &format!("{name}-{index}"), events));
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&probe.dir("mock"), &args);
    let log = probe.dir("clipboard").join("writes.jsonl");
    fs::write(&log, "").unwrap();
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    for (index, prompt) in case["prompts"].strings().iter().enumerate() {
        steps.extend([
            text(&format!("prompt-{index}"), prompt),
            keys(&format!("send-{index}"), &["Enter"]),
            wait_for(
                &format!("reply-{index}"),
                &format!("{}\n\n✻ ", answers[index]),
            ),
        ]);
    }
    if let Some(draft) = case.get("draft").filter(|draft| **draft != Json::Null) {
        steps.push(text("draft", draft["text"].str()));
        let names = draft["keys"].strings();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        steps.push(keys("draft-keys", &names));
    }
    let (start, inputs) = clicked(case);
    let mut before = start;
    for (index, input) in inputs.iter().enumerate() {
        let label = &input.label;
        let sent = format!("{label} input");
        // Presses the recording sent more than 500 ms apart are not one more click of the press
        // before (chunk-jejvrp4j.js `GJt`).
        if input.input.get("raw").is_some() && input.since.is_none_or(|since| since >= 500) {
            steps.push(sleep(&format!("{label} pause"), 500));
        }
        steps.push(match input.input.get("raw") {
            Some(seq) => quick(raw(&sent, seq.str())),
            None => {
                let names = input.input["keys"].strings();
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                quick(keys(&sent, &names))
            }
        });
        // The recorded close is read about 100 ms after its click, before its 250 ms are over.
        if label.starts_with("close-") {
            steps.push(sleep(&format!("{label} early"), 100));
        }
        let next = inputs.get(index + 1).and_then(|next| next.since);
        steps.push(wait_after(label, &before, &input.rows, next));
        before = input.rows.clone();
    }
    steps.extend(exit_by_ctrl_c_twice());
    let mut extra = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.into()),
        ("CLIPBOARD_STAND_IN_LOG", log.to_string_lossy().into_owned()),
    ];
    if let Json::Object(env) = &case["env"] {
        for (key, value) in env {
            let key = match key.as_str() {
                "CLAUDE_CODE_DISABLE_MOUSE_CLICKS" => "RYUZI_DISABLE_MOUSE_CLICKS",
                other => panic!("no Ryuzi name for {other}"),
            };
            extra.push((key, value.str().to_owned()));
        }
    }
    let args = &["--permission-mode", "default"];
    let capture = if name == "colour" {
        probe.launch_coloured(args, &ws, (120, 40), &steps, &extra)
    } else {
        probe.launch_with(args, &ws, (120, 40), &steps, &extra)
    };
    let writes = fs::read_to_string(log)
        .unwrap()
        .lines()
        .map(|line| Json::parse(line)["stdin"].str().to_owned())
        .collect();
    let home = probe.home.display().to_string();
    (capture, inputs, writes, mock.finish(), home)
}

/// The tool results the requests carry, each once in the order first sent, against the case's.
fn assert_click_results(requests: &[Json], case: &Json, home: &str) {
    let mut sent: Vec<(String, String)> = Vec::new();
    for request in requests {
        let body = Json::parse(request["bodyUtf8"].str());
        let Some(messages) = body.get("messages") else {
            continue;
        };
        for message in messages.array() {
            let Json::Array(content) = &message["content"] else {
                continue;
            };
            for block in content {
                if block["type"].str() != "tool_result" {
                    continue;
                }
                let id = block["tool_use_id"].str().to_owned();
                if sent.iter().any(|(seen, _)| *seen == id) {
                    continue;
                }
                let text = match &block["content"] {
                    Json::Array(parts) => parts.iter().map(|p| p["text"].str()).collect(),
                    other => other.str().to_owned(),
                };
                sent.push((id, text.replace(home, "<run>")));
            }
        }
    }
    let recorded: Vec<(String, String)> = case["toolResults"]
        .array()
        .iter()
        .map(|result| {
            (
                result["tool_use_id"].str().to_owned(),
                result["content"].str().to_owned(),
            )
        })
        .collect();
    assert_eq!(sent, recorded, "{}", case["name"].str());
}

/// Replays `name` and compares, after each input, the rows and the inverse cells, and at the end
/// the clipboard writes and the tool results.
fn assert_clicks(name: &str) {
    let fixture = common::fixture(CLICKS);
    let case = clicks_case(&fixture, name);
    let (capture, inputs, writes, requests, home) = clicks_run(&fixture, name);
    let mut failures = Vec::new();
    let mut recorded_writes = Vec::new();
    // When the last copy was asked for, and the rows recorded with its notice.
    let mut copied: Option<(i64, String)> = None;
    for input in &inputs {
        let label = &input.label;
        let screen = capture.screen(label);
        let mut expected = input.rows.clone();
        if let Some((at, notice)) = &copied {
            // The recording's next inputs came while the notice showed, for 4 s. A busy machine
            // can take longer to them.
            let over = capture.snapshot_time(label) - at >= COPY_NOTICE_MS;
            if over && expected[35] == *notice && row(screen, 35).trim().is_empty() {
                expected[35] = String::new();
            }
        }
        if !input.writes.is_empty() {
            let at = capture.input_times(&format!("{label} input"))[0];
            copied = Some((at, input.rows[35].clone()));
        }
        let mut differences = click_differences(screen, &expected, &home);
        recorded_writes.extend(input.writes.iter().cloned());
        let actual = inverse_runs(screen);
        if actual != input.inverse {
            differences.push(format!(
                "inverse: expected {:?}, got {actual:?}",
                input.inverse
            ));
        }
        if label.starts_with("close-") {
            differences.extend(
                click_differences(
                    capture.screen(&format!("{label} early")),
                    &input.first,
                    &home,
                )
                .into_iter()
                .map(|difference| format!("early: {difference}")),
            );
        }
        if !differences.is_empty() {
            let rows: Vec<String> = (0..40)
                .map(|at| format!("{at:2}|{}", row(screen, at).replace(&home, "<run>")))
                .collect();
            failures.push(format!(
                "{name} {label}:\n{}\n{}",
                differences.join("\n"),
                rows.join("\n")
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    assert_eq!(writes, recorded_writes, "{name}: clipboard writes");
    assert_click_results(&requests, case, &home);
    assert_eq!(capture.exit_code(), 0);
}

/// fixtures/terminal/result-clicks-120x40.json, seq: a click on 'Ran 1 shell command' opens the
/// call and its twelve result rows in place with a blank row under them; a click inside them closes
/// it 250 ms later; blank cells, the blank row under the group and the reply open nothing.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_click_opens_and_closes_a_grouped_call_as_recorded() {
    assert_clicks("seq");
}

/// result-clicks, double: a double click with 150 ms between its clicks opens a group and selects
/// the word of its opened row, which is copied; the group stays open until a later click.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_double_click_opens_a_group_and_selects_its_word_as_recorded() {
    assert_clicks("double");
}

/// result-clicks, ctrlo: the detailed transcript and back closes every opened group, a click in
/// the detailed transcript opens nothing, and the draft and its cursor stay.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_detailed_transcript_closes_opened_groups_as_recorded() {
    assert_clicks("ctrlo");
}

/// result-clicks, drag: a drag over an opened group selects and copies its rows and leaves it open.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_drag_on_an_opened_group_selects_and_keeps_it_open_as_recorded() {
    assert_clicks("drag");
}

/// result-clicks, mixed: a group of five calls opens past the screen's bottom and moves the rows
/// above it up; a one-call read opens and closes on its own.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_group_of_calls_and_a_single_read_open_as_recorded() {
    assert_clicks("mixed");
}

/// result-clicks, replies: reply text, a short reply and a fenced block open nothing; the group
/// above them opens and moves them up.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn replies_open_nothing_and_move_under_an_opened_group_as_recorded() {
    assert_clicks("replies");
}

/// result-clicks, vars-clicks and classic: with clicks off, and in the classic renderer, a click
/// opens nothing.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn clicks_off_and_the_classic_renderer_open_nothing_as_recorded() {
    assert_clicks("vars-clicks");
    assert_clicks("classic");
}

/// The opened call takes the recorded background through both blank rows and loses it on close.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_opened_group_has_the_recorded_colours() {
    let fixture = common::fixture(CLICKS);
    let case = clicks_case(&fixture, "colour");
    let (capture, _, writes, requests, home) = clicks_run(&fixture, "colour");
    for label in ["open", "close"] {
        let screen = capture.screen(label);
        let recorded = case["steps"]
            .array()
            .iter()
            .find(|step| step["label"].str() == format!("{label}-late"))
            .unwrap();
        let group = |snapshot: &Json| {
            snapshot["styles"]
                .array()
                .iter()
                .filter(|run| (7..=21).contains(&run[0].integer()))
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(group(screen), group(recorded), "{label}");
    }
    assert!(writes.is_empty());
    assert_click_results(&requests, case, &home);
    assert_eq!(capture.exit_code(), 0);
}

/// The four wheel inputs move the group past a wrapped reply. The pinned prompt stays put
/// across both clicks while the rows below the group move.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_scrolled_group_opens_and_closes_in_place_as_recorded() {
    assert_clicks("scroll");
}

// See result-hover-120x40.json. The input and expected runs come from the same recording.
const HOVER: &str = "terminal/result-hover-120x40.json";

fn pointer_step<'a>(case: &'a Json, label: &str) -> &'a Json {
    case["steps"]
        .array()
        .iter()
        .find(|s| s["label"].str() == label)
        .unwrap()
}

fn pointer_input(case: &Json, label: &str) -> Step {
    raw(
        &format!("send-{label}"),
        pointer_step(case, label)["action"]["raw"].str(),
    )
}

fn pointer_styles(screen: &Json, y: i64) -> Vec<Json> {
    screen["styles"]
        .array()
        .iter()
        .filter(|s| s[0].integer() == y)
        .cloned()
        .collect()
}

fn pointer_run(name: &str, steps: impl FnOnce(&Json, &MockProvider, &mut Vec<Step>)) -> Capture {
    let fixture = common::fixture(HOVER);
    let case = clicks_case(&fixture, name);
    let probe = Probe::new();
    let ws = workspace(&probe);
    probe.write_settings(r#"{"theme":"auto"}"#);
    fs::create_dir_all(ws.join(".ryuzi")).unwrap();
    fs::write(
        ws.join(".ryuzi/settings.local.json"),
        r#"{"permissions":{"allow":["Read","Write"]}}"#,
    )
    .unwrap();
    let mut scripts = Vec::new();
    let (prompt, done) = match name {
        "group" | "edges" => {
            for f in ["sample", "other"] {
                let file = ws.join(format!("{f}.txt"));
                fs::write(&file, "alpha\nneedle one\nbeta\n").unwrap();
                scripts.push(tool_use_script(
                    &format!("msg_{f}"),
                    &format!("toolu_{f}"),
                    "Read",
                    &serde_json::json!({"file_path":file}).to_string(),
                ));
            }
            ("Read both.", "READ-DONE".to_string())
        }
        "single" => {
            let content: String = (0..25).map(|n| format!("line {n:02}\n")).collect();
            scripts.push(tool_use_script(
                "msg_write",
                "toolu_write",
                "Write",
                &serde_json::json!({"file_path":ws.join("new.txt"),"content":content}).to_string(),
            ));
            ("Write lines.", "WRITE-DONE".to_string())
        }
        _ => (
            "Show rows.",
            (1..=70)
                .map(|i| format!("Row{i:03} sierra tango"))
                .collect::<Vec<_>>()
                .join("\n"),
        ),
    };
    scripts.push(text_script("msg_done", &done));
    let ticks = scripts.len() * 6;
    scripts.push(text_script(
        "msg_next",
        if name == "group" {
            "BUSY-DONE"
        } else {
            "NEW-DONE"
        },
    ));
    let mut args = vec![
        "--target-model".to_string(),
        MODEL.into(),
        "--manual-ticks".into(),
    ];
    for (i, script) in scripts.into_iter().enumerate() {
        args.extend([
            "--queue-events".into(),
            queue(&probe, &format!("pointer-{i}"), script),
        ]);
    }
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let mut actions = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        post(
            "replies",
            &format!("{}/__mock/tick?n={ticks}", mock.base_url()),
        ),
        text("prompt", prompt),
        keys("submit", &["Enter"]),
        wait_for("ready", &format!("{}\n\n✻ ", done.lines().last().unwrap())),
    ];
    steps(case, &mock, &mut actions);
    actions.extend(exit_by_ctrl_c_twice());
    let size = if name == "narrow" {
        (80, 24)
    } else {
        (120, 40)
    };
    let capture = probe.launch_coloured(
        &["--permission-mode", "default"],
        &ws,
        size,
        &actions,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
            (
                "CLIPBOARD_STAND_IN_LOG",
                probe.dir("clipboard").join("writes").display().to_string(),
            ),
        ],
    );
    mock.finish();
    assert_eq!(capture.exit_code(), 0);
    capture
}

// A draft character after the motion is a draw barrier for a colour-only change.
fn hover_step(case: &Json, label: &str, draft: &str, actions: &mut Vec<Step>) {
    actions.extend([
        pointer_input(case, label),
        text(&format!("mark-{label}"), draft),
        wait_for(label, draft),
    ]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn pointer_hover_and_leave_on_a_read_group() {
    let fixture = common::fixture(HOVER);
    let case = clicks_case(&fixture, "group");
    let labels = ["text", "text-off", "space", "blank"];
    let capture = pointer_run("group", |case, _, steps| {
        for label in labels {
            hover_step(case, label, &format!("mark-{label}!"), steps);
        }
    });
    for label in labels {
        assert_eq!(
            pointer_styles(capture.screen(label), 8),
            pointer_styles(pointer_step(case, label), 8),
            "{label}"
        );
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn pointer_blank_closes_and_a_click_during_a_turn_opens() {
    let capture = pointer_run("group", |case, mock, steps| {
        steps.extend([
            pointer_input(case, "blank-click"),
            pointer_input(case, "open"),
            wait_for("opened", "Read 3 lines"),
            pointer_input(case, "close-empty"),
            wait_for("closed", "Read 2 files"),
            text("wait", "Wait."),
            keys("send", &["Enter"]),
            wait_for("busy", "❯ Wait."),
            pointer_input(case, "while-running"),
            wait_for("running", "Read 3 lines"),
            post("finish", &format!("{}/__mock/tick?n=6", mock.base_url())),
            wait_for("done", "BUSY-DONE"),
        ]);
    });
    assert_eq!(row(capture.screen("closed"), 8), "  Read 2 files");
    assert!(row(capture.screen("running"), 8).contains("Read("));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn pointer_release_cell_and_padding() {
    let capture = pointer_run("edges", |case, _, steps| {
        steps.extend([
            pointer_input(case, "split"),
            wait_for("split", "Read 3 lines"),
            pointer_input(case, "pad"),
            wait_for("pad", "Read 2 files"),
            pointer_input(case, "inside-space"),
            wait_for("inside", "Read 3 lines"),
            pointer_input(case, "close-text"),
            wait_for("closed", "Read 2 files"),
        ]);
    });
    assert_eq!(row(capture.screen("closed"), 8), "  Read 2 files");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn pointer_truncated_write_opens_and_closes() {
    let capture = pointer_run("single", |case, _, steps| {
        hover_step(case, "single", "marker", steps);
        steps.extend([
            pointer_input(case, "single-click"),
            wait_for("expanded", "line 24"),
            pointer_input(case, "empty"),
            wait_for("folded", "… +15 lines"),
        ]);
    });
    let fixture = common::fixture(HOVER);
    let case = clicks_case(&fixture, "single");
    for y in [9, 12, 20] {
        assert_eq!(
            pointer_styles(capture.screen("single"), y),
            pointer_styles(pointer_step(case, "single"), y)
        );
    }
    assert!(row(capture.screen("expanded"), 29).contains("line 24"));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn pointer_jump_on_text_padding_and_after_selection() {
    for (name, y) in [("pill", 34), ("narrow", 18)] {
        let capture = pointer_run(name, |case, _, steps| {
            steps.extend([pointer_input(case, "up"), wait_for("up", "Jump to bottom")]);
            hover_step(case, "pill", "marker", steps);
            hover_step(case, "off", "leave", steps);
            steps.extend([
                pointer_input(case, "jump"),
                wait_for("jump", "Row070"),
                pointer_input(case, "up2"),
                wait_for("up2", "Jump to bottom"),
                pointer_input(case, "jump-pad"),
                wait_for("bottom", "Row070"),
                pointer_input(case, "up3"),
                wait_for("up3", "Jump to bottom"),
                pointer_input(case, "select"),
                common::shell::wait_for_inverse("selected", 3, 4),
                pointer_input(case, "selected-click"),
                wait_for("again", "Jump to bottom"),
            ]);
        });
        let fixture = common::fixture(HOVER);
        let case = clicks_case(&fixture, name);
        for label in ["up", "pill", "off"] {
            assert_eq!(
                pointer_styles(capture.screen(label), y),
                pointer_styles(pointer_step(case, label), y),
                "{label}"
            );
        }
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn pointer_jump_with_new_messages() {
    for (name, click) in [("pill", "new-jump"), ("newpad", "new-pad")] {
        let capture = pointer_run(name, |case, mock, steps| {
            steps.extend([
                text("second", "Again."),
                keys("send", &["Enter"]),
                wait_for("pending", "❯ Again."),
                pointer_input(case, "scroll-live"),
                wait_for("held", "Jump to bottom"),
                post("finish", &format!("{}/__mock/tick?n=6", mock.base_url())),
                wait_for("new", "1 new message"),
            ]);
            if name == "pill" {
                hover_step(case, "new-over", "marker", steps);
            }
            steps.extend([pointer_input(case, click), wait_for("bottom", "NEW-DONE")]);
        });
        assert!(!row(capture.screen("bottom"), 34).contains("new message"));
    }
}

// Stock result-kinds-120x40.json. The result itself supplies the draw barrier for each
// transition. An inert click is followed by a draft change so it too crosses a redraw.
mod result_kinds {
    use super::*;
    use serde_json::json;

    /// The rows of a recorded step that are compared, with the folder the recording names
    /// `<run>` still under that name.
    fn compared_rows(step: &Json) -> Vec<(usize, String)> {
        step["rows"]
            .array()
            .iter()
            .map(|pair| (pair[0].integer() as usize, pair[1].str().to_owned()))
            .filter(|(_, want)| {
                want.starts_with("  ⎿ ")
                    || want.starts_with("     ")
                        && !want.contains("{stamp}")
                        && !want.contains("/effort")
                    || want.starts_with("● ") && want.contains('(')
                    || want.starts_with("  Read 1")
                    || want.starts_with("  Ran 1")
                    || want.starts_with("! ")
            })
            .collect()
    }

    /// The characters of the recording's `<run>`, as [`replay`] pads a shorter test folder.
    const RUN: usize = 77;

    /// Compares the call that `rows` show, from its head to its result's end, without its row
    /// breaks: a test folder with a longer path than the recording's breaks them elsewhere.
    fn assert_unbroken(screen: &Json, rows: &[(usize, String)], folder: &str, context: &str) {
        let unbroken = |rows: Vec<String>| rows.concat().replace(' ', "");
        let drawn = (rows[0].0..40)
            .map(|at| row(screen, at))
            .take_while(|text| !text.is_empty());
        let want = rows.iter().map(|(_, text)| text.replace("<run>", folder));
        assert_eq!(
            unbroken(drawn.collect()),
            unbroken(want.collect()),
            "{context}"
        );
    }

    /// The styles of the screen row that shows the recorded row `y`, a call's head or the first
    /// row of its result, under the number `y`: a head broken by a long path moves the result.
    fn moved_styles(screen: &Json, y: i64, result: bool) -> Vec<Json> {
        let at = match result {
            true => (y..40)
                .find(|&at| row(screen, at as usize).starts_with("  ⎿ "))
                .expect("a result row"),
            false => y,
        };
        let mut runs = pointer_styles(screen, at);
        for run in &mut runs {
            if let Json::Array(run) = run {
                run[0] = Json::Number(y as f64);
            }
        }
        runs
    }

    fn replay(name: &str, closed: &str, opened: Option<&str>) {
        let fixture = common::fixture("terminal/result-kinds-120x40.json");
        let case = clicks_case(&fixture, name);
        let probe = Probe::new();
        // The recorded run's folder put the Workspace path of the missing file's error on a
        // row of its own ("missing", rows 9 and 10). A shorter test root keeps the path on the
        // row before, so the Workspace stands in a folder that makes its path 80 characters
        // long, which wraps as recorded. Rows read that folder as <run>.
        let run = match (RUN - 1).checked_sub(probe.home.display().to_string().chars().count()) {
            Some(pad) if pad > 0 => probe.home.join("p".repeat(pad)),
            _ => probe.home.clone(),
        };
        let ws = run.join("ws");
        fs::create_dir_all(&ws).unwrap();
        probe.seed_profile(&[&ws]);
        let path = ws.join("note.txt");
        if matches!(name, "over" | "edit" | "long" | "huge" | "error") {
            fs::write(&path, "old\n").unwrap();
        }
        if name == "classic" {
            probe.write_settings(r#"{"theme":"auto","tui":"default"}"#);
        }
        fs::create_dir_all(ws.join(".ryuzi")).unwrap();
        fs::write(
            ws.join(".ryuzi/settings.local.json"),
            r#"{"permissions":{"allow":["Read","Edit","Write","Bash"]}}"#,
        )
        .unwrap();
        let mut scripts = Vec::new();
        if name == "fail" {
            scripts.push(text_script("msg_before", "READY-FIRST"));
        }
        if name == "shell" {
            scripts.push(text_script("msg_shell", "SHELL-DONE"));
            scripts.push(text_script("msg_tail", "TAIL-DONE"));
        } else {
            let (tool, input) = match name {
                "fail" => ("Bash", json!({"command":"seq 1 20; exit 1"})),
                "missing" => ("Read", json!({"file_path":path})),
                "error" | "edit" | "long" | "huge" => {
                    let n = match name {
                        "long" => 60,
                        "huge" => 4001,
                        _ => 1,
                    };
                    let old = if name == "error" {
                        (0..15)
                            .map(|i| format!("absent {i:02}"))
                            .collect::<Vec<_>>()
                            .join("\n")
                    } else {
                        "old".into()
                    };
                    let new = if name == "error" {
                        "new".into()
                    } else {
                        (0..n)
                            .map(|i| format!("fresh {i:04}"))
                            .collect::<Vec<_>>()
                            .join("\n")
                    };
                    (
                        "Edit",
                        json!({"file_path":path,"old_string":old,"new_string":new}),
                    )
                }
                _ => {
                    let n = match name {
                        "short" => 3,
                        "over" => 12,
                        _ => 60,
                    };
                    let content = if name == "wide" {
                        format!("{}\n", "x".repeat(109)).repeat(6)
                    } else {
                        (0..n).map(|i| format!("line {i:02}\n")).collect()
                    };
                    ("Write", json!({"file_path":path,"content":content}))
                }
            };
            scripts.push(tool_use_script(
                "msg_call",
                "toolu_call",
                tool,
                &input.to_string(),
            ));
            scripts.push(text_script("msg_end", "CASE-DONE"));
        }
        let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
        for (i, script) in scripts.into_iter().enumerate() {
            args.extend([
                "--queue-events".into(),
                queue(&probe, &format!("kinds-{i}"), script),
            ]);
        }
        let mock = MockProvider::start_with(
            &probe.dir("mock"),
            &args.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
        if name == "fail" {
            steps.extend([
                text("ready", "Ready."),
                keys("go", &["Enter"]),
                wait_for("first", "READY-FIRST\n\n✻ "),
            ]);
        }
        if name == "shell" {
            steps.extend([
                text("bang", "!"),
                text("one", "seq 1 20"),
                keys("go", &["Enter"]),
                wait_for("last", "SHELL-DONE\n\n✻ "),
                text("again", "!"),
                text("two", "echo tail"),
            ]);
        } else {
            steps.push(text("prompt", "Run it."));
        }
        let done = if name == "shell" {
            "TAIL-DONE"
        } else {
            "CASE-DONE"
        };
        steps.extend([
            keys("submit", &["Enter"]),
            wait_for("before", &format!("{done}\n\n✻ ")),
            pointer_input(case, "send-first-click"),
        ]);
        if let Some(opened) = opened {
            steps.push(wait_for("first-click", opened));
        } else {
            steps.extend([
                text("mark", "probe-one"),
                wait_for("first-click", "probe-one"),
            ]);
        }
        // Break the double-press sequence on an empty cell outside the result. The two
        // recorded reports can now run even less than 500 ms apart on a fast host.
        steps.extend([
            raw("blank", "\x1b[<0;119;35M\x1b[<0;119;35m"),
            pointer_input(case, "send-second-click"),
        ]);
        if opened.is_some() {
            steps.push(wait_for("second-click", closed));
        } else {
            steps.extend([
                text("mark-again", "-two"),
                wait_for("second-click", "probe-one-two"),
            ]);
        }
        steps.extend([
            keys("details", &["Ctrl+O"]),
            wait_for("detail", "Showing detailed transcript"),
            keys("return", &["Ctrl+O"]),
            wait_gone("back", "Showing detailed transcript"),
        ]);
        if opened.is_none() {
            steps.extend([
                keys("clear", &["Ctrl+U"]),
                wait_gone("cleared", "probe-one-two"),
            ]);
        }
        // Each compared step's snapshot also waits for the rows compared on it.
        let folder = run.display().to_string();
        // Only the missing file's call is compared in a folder with a path longer than recorded.
        let longer = name == "missing" && folder.chars().count() > RUN;
        for recorded in case["steps"].array() {
            let label = recorded["label"].str();
            if label.starts_with("send-") {
                continue;
            }
            let at = steps
                .iter()
                .position(|step| step.label() == label)
                .unwrap_or_else(|| panic!("no step {label}"));
            let mut rows = compared_rows(recorded);
            if longer && rows.iter().any(|(_, text)| text.contains("<run>")) {
                // The result's text up to the folder, wherever its row breaks after it.
                let (_, text) = &rows[1];
                let wait = wait_for(label, text);
                steps.splice(at..=at, [common::shell::acting(steps[at].clone()), wait]);
                continue;
            }
            // A row that names the test folder is left out of the wait: the others are drawn in
            // the same frame.
            if rows.iter().any(|(_, text)| !text.contains("<run>")) {
                rows.retain(|(_, text)| !text.contains("<run>"));
            }
            for (_, text) in &mut rows {
                *text = text.replace("<run>", &folder);
            }
            let waits = common::shell::drawn_rows(steps.remove(at), &rows, 40);
            steps.splice(at..at, waits);
        }
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_coloured(
            &["--permission-mode", "default"],
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", MODEL.into()),
                (
                    "CLIPBOARD_STAND_IN_LOG",
                    probe.dir("clipboard").join("writes").display().to_string(),
                ),
            ],
        );
        mock.finish();
        assert_eq!(capture.exit_code(), 0);
        for step in case["steps"].array() {
            let label = step["label"].str();
            if label.starts_with("send-") {
                continue;
            }
            let screen = capture.screen(label);
            if label == "first-click" {
                let rows: &[i64] = match name {
                    "sixty" | "huge" => &[9, 30],
                    "fail" | "missing" => &[8, 9],
                    "error" => &[8, 9, 10],
                    "shell" => &[2, 3, 7],
                    _ => &[],
                };
                for &y in rows {
                    let styles = match longer {
                        true => moved_styles(screen, y, y == 9),
                        false => pointer_styles(screen, y),
                    };
                    assert_eq!(styles, pointer_styles(step, y), "{name} row {y}");
                }
            }
            let compared = compared_rows(step);
            if longer && compared.iter().any(|(_, want)| want.contains("<run>")) {
                assert_unbroken(screen, &compared, &folder, &format!("{name} {label}"));
                continue;
            }
            let mut checked = 0;
            for (at, want) in compared {
                let actual = row(screen, at).replace(&folder, "<run>");
                assert_eq!(actual, want, "{name} {label} row {at}");
                checked += 1;
            }
            assert!(checked > 0);
        }
    }

    #[test]
    #[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
    fn short_write_ignores_clicks() {
        replay("short", "line 02", None);
    }

    #[test]
    #[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
    fn long_write_opens_by_click_and_ctrl_o() {
        replay("sixty", "… +50 lines", Some("line 59"));
    }

    #[test]
    #[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
    fn classic_write_opens_only_in_detail() {
        replay("classic", "… +50 lines", None);
    }

    #[test]
    #[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
    fn overwrite_keeps_its_hunks() {
        replay("over", "+line 11", None);
    }

    #[test]
    #[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
    fn short_edit_keeps_its_hunks() {
        replay("edit", "+fresh 0000", None);
    }

    #[test]
    #[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
    fn long_edit_keeps_its_hunks() {
        replay("long", "+fresh 0059", None);
    }

    #[test]
    #[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
    fn large_patch_opens_and_closes() {
        replay("huge", "… +4002 lines", Some("fresh 4000"));
    }

    #[test]
    #[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
    fn missing_read_opens_as_a_group() {
        replay("missing", "Read 1 file", Some("Error: File does not exist"));
    }

    #[test]
    #[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
    fn failed_edit_opens_its_full_error() {
        replay("error", "Couldn't edit file", Some("absent 14"));
    }

    #[test]
    #[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
    fn wrapped_write_opens_and_closes() {
        replay("wide", "… +1 line", Some("6 xxxxxxxxxxxx"));
    }

    #[test]
    #[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
    fn failed_bash_after_text_still_groups() {
        replay("fail", "Ran 1 shell command", Some("Error: Exit code 1"));
    }

    #[test]
    #[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
    fn earlier_shell_output_opens_and_closes() {
        replay("shell", "… +17 lines", Some("     20"));
    }
}

// fixtures/terminal/replayed-results-120x40.json: the Session of a file call reopened with
// --resume, in both renderers and across /tui.
#[path = "common/replayed.rs"]
mod replayed;

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_resumed_short_write() {
    replayed::replay("short", &["resume", "classic"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_resumed_long_write() {
    replayed::replay("sixty", &["resume", "classic"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_resumed_overwrite() {
    replayed::replay("over", &["resume", "classic"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_resumed_short_edit() {
    replayed::replay("edit", &["resume", "classic"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_resumed_large_edit() {
    replayed::replay("huge", &["resume", "classic"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_resumed_failed_edit() {
    replayed::replay("error", &["resume", "classic"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_resumed_wrapped_write() {
    replayed::replay("wide", &["resume", "classic"]);
}

// The same recording's focus view: what its summary counts, live and reopened, and a click on it.

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_focus_summary_of_a_write_over_a_file() {
    replayed::replay("focus-over", &["live", "resumed"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_focus_summary_of_an_edit_that_shares_lines() {
    replayed::replay("focus-shared", &["live", "resumed"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_focus_summary_of_a_failed_edit() {
    replayed::replay("focus-refused", &["live", "resumed"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_focus_summary_of_an_edit_that_removes_lines() {
    replayed::replay("focus-removed", &["live", "resumed"]);
}

const MISSING: &str = "terminal/missing-tool-after-change-120x40.json";

/// The rows of a recorded screen above the composer's rule, each row listed or blank, without the
/// effort notice of the launch's first seconds.
fn transcript_rows_of(step: &Json) -> Vec<String> {
    let mut rows = vec![String::new(); 40];
    for (at, text) in fixture_rows(&step["rows"], 120, "") {
        rows[at] = text;
    }
    let end = rows
        .iter()
        .position(|row| row.starts_with("────"))
        .unwrap_or(40);
    rows.truncate(end);
    for row in &mut rows {
        if row.ends_with("◐ medium · /effort") {
            row.clear();
        }
    }
    rows
}

/// Replays a missing-tool case: the prompt against the case's scripted replies, then each recorded
/// input, and compares the transcript's rows after each with the recording's.
fn assert_missing_tool(name: &str) -> (Json, Capture) {
    let fixture = common::fixture(MISSING);
    let case = clicks_case(&fixture, name).clone();
    let probe = Probe::new();
    let ws = workspace(&probe);
    probe.write_settings(&case["settings"].to_text());
    fs::write(
        ws.join("old.txt"),
        fixture["workspaceFiles"]["old.txt"].str(),
    )
    .unwrap();
    let workspace = ws.display().to_string().replace('\\', "\\\\");
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    for (index, script) in case["scripts"].array().iter().enumerate() {
        let events = match script.get("toolUse") {
            Some(call) => tool_use_script(
                &format!("msg_{}", call["id"].str()),
                call["id"].str(),
                call["name"].str(),
                &call["input"].to_text().replace("{workspace}", &workspace),
            ),
            None => text_script(script["text"]["id"].str(), script["text"]["text"].str()),
        };
        args.push("--queue-events".into());
        args.push(queue(&probe, &format!("{name}-{index}"), events));
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&probe.dir("mock"), &args);
    let recorded = case["steps"].array();
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "Change the file."),
        keys("send", &["Enter"]),
        wait_for("turn", "TURN-DONE\n\n✻ "),
    ];
    let mut before = transcript_rows_of(&recorded[0]);
    for step in &recorded[1..] {
        let label = step["label"].str();
        let sent = format!("{label} input");
        let input = &step["input"];
        steps.push(match input.get("raw") {
            Some(seq) => quick(raw(&sent, seq.str())),
            None => {
                let names = input["keys"].strings();
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                quick(keys(&sent, &names))
            }
        });
        let mut after = transcript_rows_of(step);
        after.resize(40, String::new());
        before.resize(40, String::new());
        steps.push(wait_after(label, &before, &after, None));
        before = after;
    }
    // Ctrl+C in the detailed transcript only leaves it.
    let last = recorded.last().unwrap()["label"].str();
    if last.starts_with("detailed") {
        steps.push(keys("leave", &["Escape"]));
        steps.push(wait_gone("left", "Showing detailed transcript"));
    }
    steps.extend(exit_by_ctrl_c_twice());
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.into()),
    ];
    let launch = &["--permission-mode", "acceptEdits"];
    let capture = if name == "write-click-colour" {
        probe.launch_coloured(launch, &ws, (120, 40), &steps, &extra)
    } else {
        probe.launch_with(launch, &ws, (120, 40), &steps, &extra)
    };
    mock.finish();
    let home = probe.home.display().to_string();
    let mut failures = Vec::new();
    for step in recorded {
        let label = step["label"].str();
        let screen = capture.screen(label);
        let differences = click_differences(screen, &transcript_rows_of(step), &home);
        if !differences.is_empty() {
            let rows: Vec<String> = (0..40)
                .map(|at| format!("{at:2}|{}", row(screen, at).replace(&home, "<run>")))
                .collect();
            failures.push(format!(
                "{name} {label}:\n{}\n{}",
                differences.join("\n"),
                rows.join("\n")
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    assert_eq!(capture.exit_code(), 0);
    (case, capture)
}

/// fixtures/terminal/missing-tool-after-change-120x40.json, write and two: the error of each
/// missing tool stands under the Write's preview, and the detailed transcript shows the whole file
/// with the errors under it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_missing_tools_error_stays_under_a_write_in_the_detailed_transcript() {
    assert_missing_tool("write");
    assert_missing_tool("two");
}

/// missing-tool-after-change, edit: the same after an Edit.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_missing_tools_error_stays_under_an_edit_in_the_detailed_transcript() {
    assert_missing_tool("edit");
}

/// missing-tool-after-change, write-click, write-click-error and edit-click: a click opens the
/// Write with the error under the opened box, a click on the error opens nothing, and the Edit,
/// which shows its whole diff, has nothing to open.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_click_opens_the_change_above_a_missing_tools_error_as_recorded() {
    assert_missing_tool("write-click");
    assert_missing_tool("write-click-error");
    assert_missing_tool("edit-click");
}

/// missing-tool-after-change, write-click-colour: the opened box takes its background through the
/// blank row after the file, and the error under it takes none.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_opened_changes_background_stops_above_a_missing_tools_error() {
    let (case, capture) = assert_missing_tool("write-click-colour");
    let step = &case["steps"].array()[1];
    let mut painted: Vec<i64> = capture.screen("open")["styles"]
        .array()
        .iter()
        .filter(|run| run[3].str().contains("bg=#464646"))
        .map(|run| run[0].integer())
        .collect();
    painted.dedup();
    let recorded: Vec<i64> = step["painted"].array().iter().map(Json::integer).collect();
    assert_eq!(painted, recorded);
}

/// missing-tool-after-change, write-classic and edit-classic: the classic renderer keeps the
/// expand hint on the preview's '+N lines' row, above the error.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_classic_renderer_shows_a_missing_tools_error_after_a_change_as_recorded() {
    assert_missing_tool("write-classic");
    assert_missing_tool("edit-classic");
}

const OTHER: &str = "terminal/grouped-other-tools-120x40.json";

/// Whether `row` ends the transcript: the spinner, the task panel, the composer's rule, the
/// detailed transcript's footer or the launch's effort notice over the composer.
fn ends_transcript(row: &str) -> bool {
    row.starts_with(['·', '✢', '✳', '✶', '✻', '✽', '*']) && row.contains('…')
        || row == "{spinner}"
        || row.starts_with('─')
        || row.starts_with("  Showing detailed")
        || row.starts_with("  ⎿  ◻")
        || (row.contains('/') && row.ends_with(" done") && row.contains(" task"))
        || (row.starts_with("    ") && row.ends_with(" · /effort"))
}

/// The transcript rows of `screen`, from its first row or, `from_prompt`, its first prompt echo
/// down to the row that [`ends_transcript`], in the words both sides share: a call's mark drawn
/// in either blink state, a completion row without its verb and times, the model label's row
/// without its time and the probe's home as '<run>'. The text of an InputValidationError is the
/// engine's own, so its rows are cut to the first row's prefix.
fn transcript_block(screen: &[String], from_prompt: bool, home: &str) -> Vec<String> {
    const INVALID: &str = "  ⎿  Error: InputValidationError: ";
    let label = |row: &str| row.starts_with("     ") && row.ends_with(" claude-opus-5-5");
    let continued = |row: &str| row.starts_with("     ") && !label(row);
    let start = match from_prompt {
        true => screen
            .iter()
            .position(|row| row.starts_with("❯ Step "))
            .unwrap_or(0),
        false => 0,
    };
    let rows: Vec<String> = screen[start..]
        .iter()
        .take_while(|row| !ends_transcript(row))
        .map(|row| {
            let row = row.replace('\u{a0}', " ").replace(home, "<run>");
            if label(&row) {
                "{time}".to_owned()
            } else if row.starts_with("✻ ") {
                "✻ {done}".to_owned()
            } else if let Some(rest) = row
                .strip_prefix("{blink}")
                .or_else(|| row.strip_prefix("  ").filter(|r| r.starts_with("Reading ")))
            {
                format!("● {rest}")
            } else {
                row
            }
        })
        .collect();
    let mut block: Vec<String> = Vec::new();
    let mut at = 0;
    while at < rows.len() {
        if rows[at].starts_with(INVALID) {
            block.push(INVALID.to_owned());
            at += 1;
            while rows[at..]
                .iter()
                .find(|row| !row.is_empty())
                .is_some_and(|row| continued(row))
            {
                at += 1;
            }
            continue;
        }
        // The end of an error whose first row has scrolled off.
        if !(block.is_empty() && (rows[at].is_empty() || continued(&rows[at]))) {
            block.push(rows[at].clone());
        }
        at += 1;
    }
    while block.last().is_some_and(String::is_empty) {
        block.pop();
    }
    block
}

fn recorded_block(snapshot: &Json) -> Vec<String> {
    let mut screen = vec![String::new(); 40];
    for (at, text) in fixture_rows(&snapshot["rows"], 120, "") {
        screen[at] = text;
    }
    let first = screen.iter().position(|row| !row.is_empty()).unwrap_or(0);
    transcript_block(&screen[first..], false, "<run>")
}

/// Whether `got`, a transcript_block of Ryuzi's screen, is what `frame` recorded.
fn shows_recorded(frame: &Json, got: &[String]) -> bool {
    let want = recorded_block(frame);
    // A fullscreen recording's rows end at row 33, so a transcript that fills it may go on.
    let rows = fixture_rows(&frame["rows"], 120, "");
    let cut =
        rows.iter().any(|(at, _)| *at == 33) && !rows.iter().any(|(_, row)| ends_transcript(row));
    got.ends_with(&want) || cut && got.windows(want.len()).any(|window| window == want)
}

/// A frame whose recorded rows end inside the transcript may go on below them; one that ends at
/// its spinner or the task panel may not, although those fill row 33 too.
#[test]
fn a_replayed_frame_goes_on_only_where_its_recording_is_cut() {
    let fixture = common::fixture(OTHER);
    for (name, label, cut) in [
        ("one", "a1-active", false),
        ("one", "a2-done", false),
        ("two", "b3-active", false),
        ("fails", "c2-detail", true),
    ] {
        let frame = snapshot(variant(&fixture, name), label);
        let mut got = recorded_block(frame);
        assert!(shows_recorded(frame, &got), "{name} {label}");
        got.extend([String::new(), "  Ran 1 call".to_owned()]);
        assert_eq!(shows_recorded(frame, &got), cut, "{name} {label}");
    }
}

/// One prompt of a grouped-other-tools variant: its tag, the events of the replies that call
/// tools, and the held reply's text.
struct Turn {
    tag: String,
    events: usize,
    done: String,
}

/// Replays a grouped-other-tools variant: its settings, local settings, workspace files and
/// scripts, one prompt per recorded tag; returns how each recorded screen, other than `skip`,
/// differs from Ryuzi's, and how a call failed or succeeded other than as recorded.
fn replay_other(name: &str, skip: &[&str]) -> Vec<String> {
    let fixture = common::fixture(OTHER);
    let recorded = variant(&fixture, name);
    let probe = Probe::new();
    let ws = workspace(&probe);
    probe.write_settings(&recorded["settings"].to_text());
    fs::create_dir_all(ws.join(".ryuzi/skills/probe-skill")).unwrap();
    fs::write(
        ws.join(".ryuzi/settings.local.json"),
        recorded["localSettings"].to_text(),
    )
    .unwrap();
    let Json::Object(files) = &fixture["workspaceFiles"] else {
        panic!("workspaceFiles is not an object")
    };
    for (path, content) in files {
        fs::write(ws.join(path.replace(".claude/", ".ryuzi/")), content.str()).unwrap();
    }

    let folder = ws.display().to_string().replace('\\', "\\\\");
    let tags: Vec<String> = recorded["snapshots"]
        .array()
        .iter()
        .flat_map(|s| s["labels"].strings())
        .filter_map(|label| label.strip_suffix("-active").map(str::to_owned))
        .collect();
    let mut turns: Vec<Turn> = Vec::new();
    let mut events = 0;
    let mut args = vec![
        "--target-model".to_owned(),
        MODEL.to_owned(),
        "--manual-ticks".to_owned(),
    ];
    for (index, script) in fixture["scripts"][name].array().iter().enumerate() {
        let calls: Vec<&Json> = match (script.get("toolUse"), script.get("toolUses")) {
            (Some(call), _) => vec![call],
            (None, Some(calls)) => calls.array().iter().collect(),
            (None, None) => Vec::new(),
        };
        let calls: Vec<(&str, &str, String)> = calls
            .iter()
            .map(|call| {
                let tool = call["name"].str();
                let mut input = call["input"].to_text().replace("{workspace}", &folder);
                // The comparator creates a task without a subject; Ryuzi requires one, and the
                // screen of a created task shows neither.
                if tool == "TaskCreate" && call["input"].get("subject").is_none() {
                    input = input.replacen('{', r#"{"subject":"No subject","#, 1);
                }
                (call["id"].str(), tool, input)
            })
            .collect();
        let calls: Vec<(&str, &str, &str)> = calls
            .iter()
            .map(|(id, tool, input)| (*id, *tool, input.as_str()))
            .collect();
        let reply = match calls[..] {
            [] => {
                let done = script["text"]["text"].str().to_owned();
                let tag = tags[turns.len()].clone();
                turns.push(Turn { tag, events, done });
                events = 0;
                text_script(script["text"]["id"].str(), script["text"]["text"].str())
            }
            [(id, tool, input)] => {
                events += 6;
                tool_use_script(&format!("msg_{id}"), id, tool, input)
            }
            _ => {
                events += 3 + 3 * calls.len();
                tool_uses_script(&format!("msg_{}", calls[0].0), &calls)
            }
        };
        args.push("--queue-events".into());
        args.push(queue(&probe, &format!("{name}-{index}"), reply));
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&probe.dir("mock"), &args);

    let tick = |n: usize| format!("{}/__mock/tick?n={n}", mock.base_url());
    let has = |label: &str| {
        recorded["snapshots"]
            .array()
            .iter()
            .any(|s| s["labels"].strings().iter().any(|l| l == label))
    };
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    for Turn { tag, events, done } in &turns {
        steps.extend([
            post(&format!("{tag}-calls"), &tick(*events)),
            text(&format!("{tag}-type"), &format!("Step {tag}.")),
            keys(&format!("{tag}-send"), &["Enter"]),
        ]);
        // The held reply shows nothing: the calls have run once their last row shows, and a
        // call that leaves no row has only its time.
        let active = recorded_block(snapshot(recorded, &format!("{tag}-active")));
        let last = active.last().cloned().unwrap_or_default();
        if !last.starts_with('❯') {
            let seen = last.trim_start_matches(['●', ' ']);
            steps.push(observe_text(&format!("{tag}-seen"), seen, 8000));
        }
        steps.extend([
            sleep(&format!("{tag}-active"), 2500),
            post(&format!("{tag}-release"), &tick(6)),
            wait_for(&format!("{tag}-done"), &format!("● {done}\n\n✻ ")),
        ]);
        if has(&format!("{tag}-detail")) {
            steps.extend([
                keys(&format!("{tag}-open"), &["Ctrl+O"]),
                wait_for(&format!("{tag}-detail"), "Showing detailed transcript"),
                keys(&format!("{tag}-close"), &["Ctrl+O"]),
                wait_gone(&format!("{tag}-closed"), "Showing detailed transcript"),
            ]);
        }
    }
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
            ("RYUZI_ENABLE_TODO_TOOLS", "true".into()),
        ],
    );
    assert_eq!(capture.exit_code(), 0, "{name}");

    let home = probe.home.display().to_string();
    let mut differences = Vec::new();
    for Turn { tag, .. } in &turns {
        for kind in ["active", "done", "detail"] {
            let label = format!("{tag}-{kind}");
            if !has(&label) || skip.contains(&label.as_str()) {
                continue;
            }
            let frame = snapshot(recorded, &label);
            let want = recorded_block(frame);
            let screen: Vec<String> = (0..40).map(|at| row(capture.screen(&label), at)).collect();
            let from_prompt = want.first().is_some_and(|row| row.starts_with("❯ Step "));
            let got = transcript_block(&screen, from_prompt, &home);
            if !shows_recorded(frame, &got) {
                differences.push(format!(
                    "{name} {label}:\n  recorded:\n{}\n  Ryuzi:\n{}",
                    want.join("\n"),
                    got.join("\n")
                ));
            }
        }
    }

    // An error's text is the recorded one, but for an InputValidationError, whose text is the
    // engine's own.
    let error = |text: &str| match text.contains("InputValidationError: ") {
        true => "InputValidationError".to_owned(),
        false => text.to_owned(),
    };
    let mut failed: Vec<(String, Option<String>)> = Vec::new();
    for request in mock.finish() {
        let body = Json::parse(request["bodyUtf8"].str());
        for message in body.get("messages").map_or(&[][..], |m| m.array()) {
            let Json::Array(content) = &message["content"] else {
                continue;
            };
            for block in content {
                if block["type"].str() != "tool_result" {
                    continue;
                }
                let id = block["tool_use_id"].str();
                if !failed.iter().any(|(seen, _)| seen == id) {
                    let is_error = matches!(block.get("is_error"), Some(Json::Bool(true)));
                    let text = is_error.then(|| error(block["content"].str()));
                    failed.push((id.to_owned(), text));
                }
            }
        }
    }
    let mut expected: Vec<(String, Option<String>)> = recorded["toolResults"]
        .array()
        .iter()
        .map(|result| {
            let id = result["tool_use_id"].str();
            // 'fails c3' updates a task that does not exist, which the comparator runs and Ryuzi
            // refuses; neither screen shows it.
            let text = match id {
                "toolu_f02119_c5" => Some("Task #99 not found".to_owned()),
                _ => matches!(result.get("is_error"), Some(Json::Bool(true)))
                    .then(|| error(result["content"].str())),
            };
            (id.to_owned(), text)
        })
        .collect();
    failed.sort();
    expected.sort();
    if failed != expected {
        differences.push(format!(
            "{name}: results failed {failed:?}, recorded {expected:?}"
        ));
    }
    differences
}

fn assert_replays(variants: &[(&str, &[&str])]) {
    let differences: Vec<String> = variants
        .iter()
        .flat_map(|(name, skip)| replay_other(name, skip))
        .collect();
    assert!(differences.is_empty(), "{}", differences.join("\n\n"));
}

/// Task calls that succeed leave no row and no count, alone or beside a Read, in the composer and
/// detailed views; the classic detailed transcript names each (R79, ticket 119).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_task_call_leaves_no_row_as_recorded() {
    assert_replays(&[
        ("one", &[]),
        ("classic", &[]),
        ("two", &[]),
        ("classic-two", &[]),
    ]);
}

/// A Task call still running leaves the group before it drawn as running.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_running_task_call_leaves_the_group_as_recorded() {
    assert_replays(&[("running", &[]), ("classic-running", &[])]);
}

/// A Task call refused for its input says 'Invalid tool parameters', in full in the detailed
/// transcript.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_invalid_task_call_says_so_as_recorded() {
    // 'fails c2-active' draws the Turn's second group as 'Reading 1 file…', which is not about
    // Task calls (ledger R79).
    assert_replays(&[
        ("fails", &["c2-active"]),
        ("failalone", &[]),
        ("classic-fails", &[]),
    ]);
}

/// A call of a tool a bare deny rule removes says there is no such tool.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_denied_tools_call_says_so_as_recorded() {
    assert_replays(&[
        ("denied", &[]),
        ("classic-denied", &[]),
        ("denied-others", &[]),
    ]);
}

/// A Skill call that is unknown or refused by a rule has its own row and reason.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_refused_skill_call_says_why_as_recorded() {
    assert_replays(&[
        ("skill", &[]),
        ("classic-skill", &[]),
        ("skilldeny", &[]),
        ("classic-skilldeny", &[]),
    ]);
}

/// The classic renderer prints a Read that follows a Task call with no call of a group before it:
/// the Task call draws nothing, and nothing printed for it may stand for the Read.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_read_after_a_task_call_alone_is_printed_by_the_classic_renderer() {
    let probe = Probe::new();
    let ws = workspace(&probe);
    probe.write_settings(r#"{"theme":"auto","tui":"default"}"#);
    fs::write(ws.join("sample.txt"), "alpha\n").unwrap();
    let file = ws.join("sample.txt").display().to_string();
    let list = queue(
        &probe,
        "list",
        tool_use_script("msg_t1", "toolu_t1", "TaskList", "{}"),
    );
    let read = queue(
        &probe,
        "read",
        tool_use_script(
            "msg_t2",
            "toolu_t2",
            "Read",
            &format!(r#"{{"file_path":"{}"}}"#, file.replace('\\', "\\\\")),
        ),
    );
    let done = queue(&probe, "done", text_script("msg_t3", "AFTER-DONE"));
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--target-model",
            MODEL,
            "--queue-events",
            &list,
            "--queue-events",
            &read,
            "--queue-events",
            &done,
        ],
    );
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "List and read."),
        keys("send", &["Enter"]),
        wait_for("done", "● AFTER-DONE\n\n✻ "),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
            ("RYUZI_ENABLE_TODO_TOOLS", "true".into()),
        ],
    );
    let screen = (0..40)
        .map(|at| row(capture.screen("done"), at))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        screen.contains("❯ List and read.\n\n  Read 1 file (ctrl+o to expand)\n\n● AFTER-DONE"),
        "{screen}"
    );
    assert_eq!(capture.exit_code(), 0);
}

const WRAPPED: &str = "terminal/wrapped-rows-120x40.json";

fn wrapped_case<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"))
}

/// The rows of one call or echo among `rows`: from the first that starts with `head`, as far as
/// they follow each other without a blank row and no result starts.
fn block(rows: &[(usize, String)], head: &str) -> Vec<String> {
    let from = (rows.iter())
        .position(|(_, text)| text.starts_with(head))
        .unwrap_or_else(|| panic!("no row starts {head:?} in {rows:#?}"));
    let first = rows[from].0;
    (rows[from..].iter().enumerate())
        .take_while(|(i, (at, text))| *at == first + i && !text.starts_with("  ⎿"))
        .map(|(_, (_, text))| text.clone())
        .collect()
}

fn recorded_rows(snapshot: &Json) -> Vec<(usize, String)> {
    let Json::Object(rows) = &snapshot["rows"] else {
        panic!("no rows");
    };
    let mut rows: Vec<(usize, String)> = (rows.iter())
        .map(|(at, text)| (at.parse().unwrap(), text.str().to_owned()))
        .collect();
    rows.sort();
    rows
}

fn drawn_rows(screen: &Json, ws: &str) -> Vec<(usize, String)> {
    (0..40)
        .map(|at| (at, row(screen, at).replace(ws, "<run>\\ws")))
        .filter(|(_, text)| !text.is_empty())
        .collect()
}

/// A workspace as long as the recording's, so that a path wraps at the recorded cells, with a
/// /probe command and Bash and Read allowed.
fn wrapped_workspace(probe: &Probe, case: &Json) -> String {
    let home = probe.dir("home").display().to_string().replace('/', "\\");
    let run = case["runCells"].integer() as usize;
    let folder = (run + 2)
        .checked_sub(home.len())
        .filter(|&length| length > 0)
        .unwrap_or_else(|| panic!("{home} is too long for a workspace {} long", run + 3));
    let ws = format!("{home}\\{}", "w".repeat(folder));
    fs::create_dir_all(format!("{ws}\\.ryuzi\\commands")).unwrap();
    fs::write(
        format!("{ws}\\.ryuzi\\settings.local.json"),
        r#"{"permissions":{"allow":["Bash","Read"]}}"#,
    )
    .unwrap();
    fs::write(
        format!("{ws}\\.ryuzi\\commands\\probe.md"),
        "Probe $ARGUMENTS\n",
    )
    .unwrap();
    probe.seed_profile(&[Path::new(&ws)]);
    if case["name"].str().ends_with("-classic") {
        probe.write_settings(r#"{"theme":"auto","tui":"default"}"#);
    } else {
        probe.write_settings(r#"{"theme":"auto"}"#);
    }
    ws
}

/// One Turn of the recorded calls `kind`, its group opened by a click in the fullscreen
/// renderer, then the detailed transcript. Each call of `heads` breaks and indents as recorded on
/// each of those screens.
fn wrapped_calls(kind: &str, renderer: &str, heads: &[&str]) {
    let fixture = common::fixture(WRAPPED);
    let case = wrapped_case(&fixture, &format!("{kind}-{renderer}"));
    let probe = Probe::with_short_home();
    let ws = wrapped_workspace(&probe, case);
    let folder = Json::String(ws.clone()).to_text();
    fs::write(format!("{ws}\\read-{}.txt", "n".repeat(100)), "one\ntwo\n").unwrap();
    let mut queued = Vec::new();
    for (i, call) in fixture["toolUses"][kind].array().iter().enumerate() {
        let input = call["input"].to_text();
        let input = input.replace("{workspace}", folder.trim_matches('"'));
        let script = tool_use_script(
            &format!("msg_{i}"),
            &format!("toolu_{i}"),
            call["name"].str(),
            &input,
        );
        queued.push(queue(&probe, &format!("call{i}"), script));
    }
    queued.push(queue(&probe, "done", text_script("msg_done", "CALLS-DONE")));
    let mut args = vec!["--target-model", MODEL];
    for script in &queued {
        args.extend(["--queue-events", script]);
    }
    let mock = MockProvider::start_with(&probe.dir("mock"), &args);
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "Run them."),
        keys("send", &["Enter"]),
        wait_for("reply", "CALLS-DONE"),
        wait_for("run", " · done "),
    ];
    let opened = kind == "calls" && renderer == "full";
    if opened {
        steps.push(raw("click", "\x1b[<0;5;9M\x1b[<0;5;9m"));
        steps.push(wait_for("opened", "● Bash("));
    }
    steps.push(keys("ctrl-o", &["Ctrl+O"]));
    steps.push(wait_for("detailed", "Showing detailed transcript"));
    steps.push(keys("back", &["Ctrl+O"]));
    steps.push(wait_gone("closed", "Showing detailed transcript"));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        Path::new(&ws),
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    let mut labels = vec!["detailed"];
    if opened {
        labels.push("opened");
    } else if renderer == "classic" {
        labels.push("run");
    }
    for label in labels {
        let drawn = drawn_rows(capture.screen(label), &ws);
        let recorded = recorded_rows(&case["snapshots"][label]);
        for head in heads {
            // The classic renderer counts a call that only reads until the detailed transcript.
            let starts = |rows: &[(usize, String)]| rows.iter().any(|(_, r)| r.starts_with(head));
            if !starts(&recorded) {
                assert!(!starts(&drawn), "{label}: {head}");
                continue;
            }
            let (drawn, recorded) = (block(&drawn, head), block(&recorded, head));
            assert_eq!(drawn, recorded, "{label}: {head}");
        }
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn wrapped_call_rows_start_as_recorded_in_the_fullscreen_renderer() {
    wrapped_calls(
        "calls",
        "full",
        &["● Bash(: tri", "● Bash(: two", "● Read(", "● Bash(: first"],
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn wrapped_call_rows_start_as_recorded_in_the_classic_renderer() {
    wrapped_calls(
        "calls",
        "classic",
        &["● Bash(: tri", "● Bash(: two", "● Read(", "● Bash(: first"],
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_wrapped_reading_command_and_a_failed_one_start_as_recorded() {
    wrapped_calls("more", "full", &["● Bash(cat ", "● Bash(: err"]);
    wrapped_calls("more", "classic", &["● Bash(cat ", "● Bash(: err"]);
}

/// Each line of `inputs` submitted in turn. Each echo of `heads` takes the recorded rows, there
/// and in the detailed transcript; in a coloured case its background takes the recorded cells.
fn wrapped_echoes(name: &str, inputs: &[String], waits: &[&str], heads: &[&str]) {
    let fixture = common::fixture(WRAPPED);
    let case = wrapped_case(&fixture, name);
    let probe = Probe::with_short_home();
    let ws = wrapped_workspace(&probe, case);
    let skill = queue(&probe, "skill", text_script("msg_s", "SKILL-DONE"));
    let prompt = queue(&probe, "prompt", text_script("msg_p", "PROMPT-DONE"));
    let path = queue(&probe, "path", text_script("msg_n", "PATH-DONE"));
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--target-model",
            MODEL,
            "--queue-events",
            &skill,
            "--queue-events",
            &prompt,
            "--queue-events",
            &path,
        ],
    );
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    for (i, (input, wait)) in inputs.iter().zip(waits).enumerate() {
        for (j, line) in input.split('\n').enumerate() {
            if j > 0 {
                steps.push(keys(&format!("newline-{i}-{j}"), &["Ctrl+J"]));
            }
            steps.push(text(&format!("type-{i}-{j}"), line));
        }
        steps.push(quick(keys(&format!("submit-{i}"), &["Enter"])));
        steps.push(wait_for(&format!("shown-{i}"), wait));
    }
    let coloured = name.starts_with("colour");
    let last = format!("shown-{}", inputs.len() - 1);
    if !coloured {
        steps.push(keys("ctrl-o", &["Ctrl+O"]));
        steps.push(wait_for("detailed", "Showing detailed transcript"));
        steps.push(keys("back", &["Ctrl+O"]));
        steps.push(wait_gone("closed", "Showing detailed transcript"));
    }
    steps.extend(exit_by_ctrl_c_twice());
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ];
    let (cwd, size) = (Path::new(&ws), (120, 40));
    let capture = match coloured {
        true => probe.launch_coloured(&[], cwd, size, &steps, &extra),
        false => probe.launch_with(&[], cwd, size, &steps, &extra),
    };
    assert_eq!(capture.exit_code(), 0);
    let screens = match coloured {
        true => vec![(last.as_str(), "lines")],
        false => vec![(last.as_str(), "pathlike"), ("detailed", "detailed")],
    };
    for (label, recorded_label) in screens {
        let screen = capture.screen(label);
        let drawn = drawn_rows(screen, &ws);
        let snapshot = &case["snapshots"][recorded_label];
        let recorded = recorded_rows(snapshot);
        for head in heads {
            let expected = block(&recorded, head);
            assert_eq!(block(&drawn, head), expected, "{label}: {head}");
            if !coloured {
                continue;
            }
            let at = |rows: &[(usize, String)]| {
                rows.iter()
                    .find(|(_, text)| text.starts_with(head))
                    .unwrap()
                    .0
            };
            let (first, from) = (at(&drawn), at(&recorded));
            for offset in 0..expected.len() {
                let painted: Vec<bool> = cell_styles(screen, first + offset)
                    .iter()
                    .map(|style| style.contains("bg=#373737"))
                    .collect();
                let mut cells = vec![false; 120];
                for run in snapshot["styles"].array() {
                    if run[0].integer() as usize == from + offset {
                        let (a, b) = (run[1].integer() as usize, run[2].integer() as usize);
                        cells[a..b].fill(run[3].str().contains("bg=#373737"));
                    }
                }
                assert_eq!(painted, cells, "{label}: {head} row {offset}");
            }
        }
    }
}

/// The long option, the custom command, the typed prompt and the prompt that starts with a path
/// which names no file, sent as typed.
fn long_echoes(name: &str) {
    let fixture = common::fixture(WRAPPED);
    let inputs = fixture["inputs"]["echo"].strings()[1..5].to_vec();
    wrapped_echoes(
        name,
        &inputs,
        &["q. Options", "SKILL-DONE", "PROMPT-DONE", "PATH-DONE"],
        &["❯ /effort qqq", "❯ /probe", "❯ pro01", "❯ /nodir"],
    );
}

fn coloured_echoes(name: &str) {
    let fixture = common::fixture(WRAPPED);
    let inputs = fixture["inputs"]["colour"].strings();
    wrapped_echoes(
        name,
        &inputs,
        &["auto, ultracode", "SKILL-DONE"],
        &["❯ /effort zzz", "❯ /probe"],
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn wrapped_command_echoes_start_as_recorded_in_the_fullscreen_renderer() {
    long_echoes("echo-full");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn wrapped_command_echoes_start_as_recorded_in_the_classic_renderer() {
    long_echoes("echo-classic");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_wrapped_command_echo_keeps_the_recorded_background() {
    coloured_echoes("colour-full");
    coloured_echoes("colour-classic");
}

const OWN: &str = "terminal/own-tool-rows-120x40.json";

/// A PreToolUse hook that holds a TaskStop call, then gives it the ID of the last background
/// command the transcript names, which the mock cannot know when its queue is written.
const HOLD_AND_FILL: &str = r#"input=$(cat)
sleep 4
transcript=$(printf '%s' "$input" | sed -e 's/.*"transcript_path": *"//' -e 's/".*//' -e 's/\\\\/\\/g')
id=$(grep -o 'in background with ID: b[a-z0-9]*' "$(cygpath -u "$transcript")" | tail -n 1 | sed 's/.*ID: //')
printf '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","updatedInput":{"task_id":"%s"}}}' "$id"
"#;

/// The rows of `screen` from the last prompt down.
fn from_prompt(screen: &[String]) -> &[String] {
    let prompt = |row: &String| row.starts_with("❯ Step ") || row.starts_with("you: Step ");
    let at = screen.iter().rposition(prompt);
    &screen[at.unwrap_or_else(|| panic!("no prompt in {screen:#?}"))..]
}

/// Compares the prompt and the call under it with the recorded frame `label`: every row down to
/// the reply or the spinner, and no result or state that the frame does not have.
fn assert_own_rows(capture: &Capture, recorded: &Json, label: &str, context: &str) {
    let mut frame = vec![String::new(); 40];
    for (at, text) in fixture_rows(&snapshot(recorded, label)["rows"], 120, "") {
        frame[at] = text;
    }
    let ends = |row: &&String| !row.contains("-DONE") && !row.starts_with('{');
    let label_row = |row: &str| row.trim_start().starts_with("{time}");
    let mut want: Vec<&String> = from_prompt(&frame).iter().take_while(ends).collect();
    while want
        .last()
        .is_some_and(|row| row.is_empty() || label_row(row))
    {
        want.pop();
    }
    assert!(want.len() > 1, "{context} {label}: no call recorded");
    let screen: Vec<String> = (0..40).map(|at| row(capture.screen(label), at)).collect();
    let got = from_prompt(&screen);
    let shown: Vec<&String> = got.iter().take(want.len()).collect();
    assert_eq!(shown, want, "{context} {label}: {got:#?}");
    let next = got[want.len()].trim_start();
    assert!(
        !next.starts_with('⎿') && !["Running…", "Waiting…", "Done"].contains(&next),
        "{context} {label}: {next:?} under the call"
    );
}

/// Replays `name`, a variant of [`OWN`] that stops a task in its last prompt, in its renderer.
fn replay_stop(name: &str) {
    let fixture = common::fixture(OWN);
    let recorded = variant(&fixture, name);
    let probe = Probe::new();
    let ws = workspace(&probe);
    // An unknown task's ID stays as the recording gives it.
    let stops = !name.ends_with("unknown");
    let matcher = if stops { "TaskStop" } else { "none" };
    let hook = probe.dir("harness").join("fill.sh");
    fs::write(&hook, HOLD_AND_FILL).unwrap();
    probe.write_settings(&recorded["settings"].to_text());
    fs::create_dir_all(ws.join(".ryuzi")).unwrap();
    fs::write(
        ws.join(".ryuzi/settings.local.json"),
        format!(
            r#"{{"permissions":{{"allow":["Bash","TaskStop"]}},"hooks":{{"PreToolUse":[{{"matcher":"{matcher}","hooks":[{{"type":"command","command":"bash '{}'"}}]}}]}}}}"#,
            forward(&hook)
        ),
    )
    .unwrap();

    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    args.push("--manual-ticks".into());
    let mut replies = Vec::new();
    for (index, reply) in fixture["scripts"][name].array().iter().enumerate() {
        let script = match reply.get("toolUse") {
            Some(call) => {
                let id = call["id"].str();
                let input = call["input"].to_text();
                tool_use_script(&format!("msg_{id}"), id, call["name"].str(), &input)
            }
            None => {
                let words = reply["text"]["text"].str();
                replies.push(words.to_owned());
                text_script(reply["text"]["id"].str(), words)
            }
        };
        args.push("--queue-events".into());
        args.push(queue(&probe, &format!("{name}-{index}"), script));
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&probe.dir("mock"), &args);
    let tick = |n: usize| format!("{}/__mock/tick?n={n}", mock.base_url());

    let reader = name.starts_with("reader-");
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    if stops {
        steps.extend([
            post("start-calls", &tick(12)),
            text("start-type", "Step a1."),
            keys("start-send", &["Enter"]),
            wait_for("start-done", " · done "),
        ]);
    }
    let tag = if stops { "a2" } else { "d1" };
    steps.extend([
        post("calls", &tick(6)),
        text("type", &format!("Step {tag}.")),
        keys("send", &["Enter"]),
    ]);
    if stops {
        steps.push(wait_for(&format!("{tag}-running"), "Stop Task"));
    }
    let ended = if stops {
        "sleep 120 · stopped"
    } else {
        "Error: No task found with ID: nothing9"
    };
    steps.extend([
        wait_for_within(&format!("{tag}-active"), ended, 20_000),
        post("release", &tick(6)),
        wait_for(&format!("{tag}-done"), replies.last().unwrap()),
        keys("open", &["Ctrl+O"]),
        wait_for(&format!("{tag}-detail"), "Showing detailed transcript"),
        keys("close", &["Ctrl+O"]),
        wait_gone("closed", "Showing detailed transcript"),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let mut launch = vec!["--permission-mode", "default"];
    launch.extend(reader.then_some("--ax-screen-reader"));
    let capture = probe.launch_with(
        &launch,
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
        ],
    );
    assert_eq!(capture.exit_code(), 0, "{name}");
    let frames = ["running", "active", "done", "detail"];
    for frame in frames.iter().filter(|frame| stops || **frame != "running") {
        assert_own_rows(&capture, recorded, &format!("{tag}-{frame}"), name);
    }
}

/// A TaskStop of a running command is named while it runs and says what it stopped (R79).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_stopped_command_has_its_own_rows_as_recorded() {
    for name in ["stop", "classic-stop", "reader-stop"] {
        replay_stop(name);
    }
}

/// A TaskStop of a task that does not exist is named over its error (R79).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_failed_stop_has_its_own_rows_as_recorded() {
    for name in ["unknown", "classic-unknown", "reader-unknown"] {
        replay_stop(name);
    }
}
