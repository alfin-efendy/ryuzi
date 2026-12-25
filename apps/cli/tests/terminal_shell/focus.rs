use super::*;
use common::shell::{exit_by_ctrl_c_twice, post, wait_gone, Capture};
use serde_json::json;
use std::path::Path;

fn setup(name: &str) -> (Probe, Json) {
    let case = common::fixture("terminal/focus-view-120x40.json")["cases"][name].clone();
    let probe = Probe::new();
    probe.seed_profile(&[&probe.dir("ws")]);
    probe.write_settings(&case["settings"].to_text());
    if case["initialBriefTranscript"] == Json::Bool(true) {
        probe.edit_global_state(|state| state.push(("briefTranscript".into(), Json::Bool(true))));
    }
    (probe, case)
}

fn toggle(label: &str, expected: &str) -> Vec<Step> {
    vec![
        text(&format!("type-{label}"), "/focus"),
        keys(&format!("enter-{label}"), &["Enter"]),
        wait_for(label, expected),
    ]
}

fn screen(cap: &Capture, label: &str) -> String {
    (0..40)
        .map(|i| row(cap.screen(label), i))
        .collect::<Vec<_>>()
        .join("\n")
}

fn classic(name: &str) {
    let (probe, case) = setup(name);
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    steps.extend(toggle("toggle", "RYUZI_NO_FLICKER=1"));
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch(&probe.dir("ws"), SIZE, &steps);
    let rows = screen(&cap, "toggle");
    let Json::Object(recorded) = &case["launches"][0][2]["rows"] else {
        unreachable!()
    };
    // The comparator draws one message wrapped at the width (chunk-apeq4vjx.js, `focus`), so
    // the identity substitutions are made in the message before it is wrapped again.
    let message = recorded
        .iter()
        .map(|(_, value)| value.str())
        .skip_while(|row| *row != "❯ /focus")
        .skip(1)
        .map(|row| row[row.find(|c: char| c.is_alphabetic()).unwrap()..].to_owned())
        .collect::<Vec<_>>()
        .join(" ")
        .replace("Claude Code", PRODUCT)
        .replace("CLAUDE_CODE_", "RYUZI_");
    let mut expected = vec!["❯ /focus".to_owned()];
    for word in message.split(' ') {
        let first = expected.len() == 1;
        match expected.last_mut() {
            Some(last) if !first && last.chars().count() + 1 + word.chars().count() <= SIZE.0 => {
                last.push(' ');
                last.push_str(word);
            }
            _ => expected.push(format!(
                "{}{word}",
                if first { "  ⎿ \u{a0}" } else { "     " }
            )),
        }
    }
    let rows: Vec<&str> = rows.lines().collect();
    let at = rows.iter().position(|row| *row == "❯ /focus").unwrap();
    assert_eq!(rows[at..at + expected.len()], expected, "{name}: {rows:#?}");
    assert_eq!(
        probe
            .global_state()
            .get("briefTranscript")
            .unwrap_or(&Json::Null),
        &case["briefTranscript"]
    );
}

#[test]
#[ignore = "pseudo-console lane"]
fn classic_refuses() {
    classic("classic");
}

#[test]
#[ignore = "pseudo-console lane"]
fn classic_clears_saved_focus() {
    classic("classic-saved");
}

#[test]
#[ignore = "pseudo-console lane"]
fn classic_settings_advice() {
    classic("classic-focus");
    classic("both");
}

fn writes(probe: &Probe, mixed: bool, steps: Vec<Step>) -> Capture {
    let ws = probe.dir("ws");
    let write = |n: usize, content: &str| {
        tool_use_script(
            &format!("msg_write{n}"),
            &format!("toolu_write{n}"),
            "Write",
            &json!({"file_path": ws.join(format!("out{n}.txt")), "content": content}).to_string(),
        )
    };
    let mut scripts = if mixed {
        let edit = json!({
            "file_path": ws.join("out1.txt"),
            "old_string": "first",
            "new_string": "updated",
        });
        vec![
            write(1, "first"),
            write(2, "second"),
            text_script("msg_one", "DONE-1"),
            tool_use_script("msg_edit", "toolu_edit", "Edit", &edit.to_string()),
        ]
    } else {
        vec![
            write(1, "secret row\n"),
            text_script("msg_one", "DONE-1"),
            write(2, "secret row\n"),
        ]
    };
    scripts.push(text_script("msg_two", "DONE-2"));
    scripted(probe, &scripts, steps)
}

/// Launches in the workspace with the mock Provider answering each request with the next script.
fn scripted(probe: &Probe, scripts: &[String], mut steps: Vec<Step>) -> Capture {
    let root = probe.dir("mock");
    let model = "claude-opus-5-5";
    let mut args = vec!["--target-model".to_owned(), model.to_owned()];
    for (i, script) in scripts.iter().enumerate() {
        let path = root.join(format!("queue-{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    steps.extend(exit_by_ctrl_c_twice());
    probe.launch_with(
        &[],
        &probe.dir("ws"),
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", model.into()),
        ],
    )
}

fn turn(n: usize) -> Vec<Step> {
    vec![
        text(&format!("prompt{n}"), &format!("Write file {n}")),
        keys(&format!("send{n}"), &["Enter"]),
        wait_for(&format!("turn{n}"), &format!("DONE-{n}")),
    ]
}

fn first() -> Vec<Step> {
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    steps.extend(turn(1));
    steps
}

#[test]
#[ignore = "pseudo-console lane"]
fn write_round_trip() {
    let (probe, _) = setup("round");
    let mut steps = first();
    steps.extend(toggle("on", "Focus view enabled"));
    steps.extend(turn(2));
    steps.extend([
        keys("open", &["Ctrl+O"]),
        wait_for("detail", "Showing detailed transcript"),
        keys("close", &["Ctrl+O"]),
        wait_gone("back", "Showing detailed transcript"),
    ]);
    steps.extend(toggle("off", "Focus view disabled"));
    let cap = writes(&probe, false, steps);
    assert!(screen(&cap, "turn1").contains("● Write(out1.txt)"));
    for label in ["on", "turn2", "back"] {
        let rows = screen(&cap, label);
        let count = if label == "on" { 1 } else { 2 };
        assert_eq!(rows.matches("  Edited 1 file +2").count(), count, "{rows}");
        assert_eq!(
            rows.matches("1 message hidden (/focus to show)").count(),
            count,
            "{rows}"
        );
        assert!(!rows.contains("secret row"));
        for n in 1..=count {
            assert!(rows.contains(&format!("❯ Write file {n}")));
            assert!(rows.contains(&format!("● DONE-{n}")));
        }
    }
    for label in ["detail", "off"] {
        let rows = screen(&cap, label);
        assert_eq!(rows.matches("secret row").count(), 2, "{rows}");
        assert!(!rows.contains("message hidden"));
    }
    assert!(screen(&cap, "detail").contains(&format!(
        "● Write({})",
        probe.dir("ws").join("out1.txt").display()
    )));
    assert!(probe.global_state().get("briefTranscript").is_none());
}

#[test]
#[ignore = "pseudo-console lane"]
fn mixed_changes() {
    let (probe, _) = setup("mixed");
    let mut steps = first();
    steps.extend(toggle("on", "Focus view enabled"));
    steps.extend(turn(2));
    let cap = writes(&probe, true, steps);
    let rows = screen(&cap, "turn2");
    for expected in [
        "Edited 2 files +2",
        "3 messages hidden (/focus to show)",
        "Edited 1 file +1 -1",
    ] {
        assert!(rows.contains(expected), "{rows}");
    }
}

fn disable(probe: &Probe) {
    let mut steps = first();
    steps.extend(toggle("off", "Focus view disabled"));
    let cap = writes(probe, false, steps);
    assert!(screen(&cap, "turn1").contains("Edited 1 file +2"));
    assert!(screen(&cap, "off").contains("● Write(out1.txt)"));
    assert!(probe.global_state().get("briefTranscript").is_none());
}

#[test]
#[ignore = "pseudo-console lane"]
fn configured_focus() {
    let (probe, _) = setup("setting");
    disable(&probe);
}

#[test]
#[ignore = "pseudo-console lane"]
fn saved_focus() {
    let (probe, _) = setup("write");
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    steps.extend(toggle("on", "Focus view enabled"));
    steps.extend(exit_by_ctrl_c_twice());
    probe.launch(&probe.dir("ws"), SIZE, &steps);
    assert_eq!(
        probe.global_state().get("briefTranscript"),
        Some(&Json::Bool(true))
    );
    disable(&probe);
}

/// Read and Bash keep their summary rows in focus view and hide no message: `case` starts in
/// focus view and /focus turns it off (configured), or starts without it and /focus turns it on
/// (bash). `input` makes the call's input in the workspace.
fn keeps_summary(case: &str, tool: &str, input: impl Fn(&Path) -> Json, summary: &str) {
    let (probe, recorded) = setup(case);
    let scripts = [
        tool_use_script(
            "msg_tool",
            "toolu_tool",
            tool,
            &input(&probe.dir("ws")).to_text(),
        ),
        text_script("msg_one", "DONE-1"),
    ];
    let result = recorded["launches"][0][2]["rows"]["19"].str().to_owned();
    let mut steps = first();
    steps.extend(toggle("toggle", result.trim_start_matches("  ⎿ \u{a0}")));
    let cap = scripted(&probe, &scripts, steps);
    for label in ["turn1", "toggle"] {
        let rows = screen(&cap, label);
        assert!(rows.contains(&format!("\n  {summary}\n")), "{rows}");
        assert!(rows.contains("● DONE-1"), "{rows}");
        assert!(!rows.contains("hidden"), "{rows}");
    }
    assert!(screen(&cap, "toggle").contains(&result), "{result}");
    assert_eq!(
        probe
            .global_state()
            .get("briefTranscript")
            .unwrap_or(&Json::Null),
        &recorded["briefTranscript"]
    );
}

#[test]
#[ignore = "pseudo-console lane"]
fn reads_keep_their_summary() {
    let read = |ws: &Path| {
        let file = ws.join("sample.txt");
        fs::write(&file, "hidden result\n").unwrap();
        Json::parse(&json!({"file_path": file}).to_string())
    };
    keeps_summary("configured", "Read", read, "Read 1 file");
}

#[test]
#[ignore = "pseudo-console lane"]
fn shell_commands_keep_their_summary() {
    let bash = |_: &Path| Json::parse(r#"{"command":"seq 1 12","description":"Print numbers"}"#);
    keeps_summary("bash", "Bash", bash, "Ran 1 shell command");
}

const OTHER: &str = "terminal/grouped-other-tools-120x40.json";

/// The rows of `screen` from the prompt 'Step {tag}.' to its completion row: a running row's mark
/// as '{blink}', the completion row as what it says is hidden, and the model label's row without
/// its time.
fn step_rows(screen: &[String], tag: &str, home: &str) -> Vec<String> {
    let prompt = format!("❯ Step {tag}.");
    let start = screen.iter().position(|row| *row == prompt);
    let mut rows = Vec::new();
    for row in &screen[start.unwrap_or_else(|| panic!("no {prompt}: {screen:#?}"))..] {
        let spinner = row.starts_with(['·', '✢', '✳', '✶', '✻', '✽', '*']) && row.contains('…');
        if row.starts_with('─') || row == "{spinner}" || spinner {
            break;
        }
        if row.starts_with("✻ ") {
            let hidden = row.split(" · ").find(|part| part.contains(" hidden "));
            rows.push(format!("✻ {}", hidden.unwrap_or_default()));
            break;
        }
        let bare = row.strip_prefix("{blink}").unwrap_or(row);
        let bare = bare.trim_start_matches(['●', ' ']);
        rows.push(if bare.starts_with("Calling ") {
            format!("{{blink}}{bare}")
        } else if row.ends_with(" claude-opus-5-5") {
            "{label}".to_owned()
        } else {
            row.replace('\u{a0}', " ").replace(home, "<run>")
        });
    }
    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }
    rows
}

/// grouped-other-tools-120x40.json, focus: the summary of each prompt's calls while they run
/// and once they ended, what the completion row counts, and the calls in the detailed transcript.
/// The shell offers no ExitWorktree, so a second failed TaskStop takes its place under i2: the
/// adapter's replay (focus_calls.rs) has the recorded call and its detailed frame.
#[test]
#[ignore = "pseudo-console lane"]
fn calls_of_other_tools_are_summed_as_recorded() {
    let fixture = common::fixture(OTHER);
    let recorded = (fixture["variants"].array().iter())
        .find(|variant| variant["variant"].str() == "focus")
        .unwrap();
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(&recorded["settings"].to_text());
    fs::create_dir_all(ws.join(".ryuzi")).unwrap();
    fs::write(
        ws.join(".ryuzi/settings.local.json"),
        recorded["localSettings"].to_text(),
    )
    .unwrap();
    let sample = fixture["workspaceFiles"]["sample.txt"].str();
    fs::write(ws.join("sample.txt"), sample).unwrap();

    let model = "claude-opus-5-5";
    let root = probe.dir("mock");
    let folder = ws.display().to_string().replace('\\', "\\\\");
    let mut args = ["--target-model", model, "--manual-ticks"]
        .map(str::to_owned)
        .to_vec();
    // The events of each prompt's calls, and its reply.
    let mut prompts: Vec<(usize, &str)> = Vec::new();
    let mut events = 0;
    for (i, script) in fixture["scripts"]["focus"].array().iter().enumerate() {
        let reply = match script.get("toolUse") {
            Some(call) => {
                events += 6;
                let id = call["id"].str();
                let input = call["input"].to_text().replace("{workspace}", &folder);
                let (tool, input) = match call["name"].str() {
                    "ExitWorktree" => ("TaskStop", r#"{"task_id":"nothing7"}"#.to_owned()),
                    tool => (tool, input),
                };
                tool_use_script(&format!("msg_{id}"), id, tool, &input)
            }
            None => {
                let done = script["text"]["text"].str();
                prompts.push((std::mem::take(&mut events), done));
                text_script(script["text"]["id"].str(), done)
            }
        };
        let path = root.join(format!("queue-{i}.sse"));
        fs::write(&path, reply).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&root, &args);
    let tick = |n: usize| format!("{}/__mock/tick?n={n}", mock.base_url());
    let tags = ["i1", "i2", "i3", "i4"];
    // The rows that show while a reply is held. A Read shows the same row before the call
    // between the two reads as after it, so its frame is left to the adapter's replay.
    let running = [
        Some("Calling 1 tool…"),
        Some("Calling 2 tools…"),
        None,
        None,
    ];

    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    for ((tag, running), (events, done)) in tags.iter().zip(running).zip(&prompts) {
        steps.extend([
            post(&format!("{tag}-calls"), &tick(*events)),
            text(&format!("{tag}-type"), &format!("Step {tag}.")),
            keys(&format!("{tag}-send"), &["Enter"]),
        ]);
        steps.extend(running.map(|row| wait_for(&format!("{tag}-active"), row)));
        steps.extend([
            post(&format!("{tag}-release"), &tick(6)),
            wait_for(&format!("{tag}-done"), &format!("● {done}\n\n✻ ")),
            keys(&format!("{tag}-open"), &["Ctrl+O"]),
            wait_for(&format!("{tag}-detail"), "Showing detailed transcript"),
            keys(&format!("{tag}-close"), &["Ctrl+O"]),
            wait_gone(&format!("{tag}-closed"), "Showing detailed transcript"),
        ]);
    }
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", model.into()),
            ("RYUZI_ENABLE_TODO_TOOLS", "true".into()),
        ],
    );
    assert_eq!(cap.exit_code(), 0);

    let run = ws.parent().unwrap().display().to_string();
    for (tag, running) in tags.iter().zip(running) {
        for kind in ["active", "done", "detail"] {
            if kind == "active" && running.is_none() || (*tag, kind) == ("i2", "detail") {
                continue;
            }
            let label = format!("{tag}-{kind}");
            let snapshot = (recorded["snapshots"].array().iter())
                .find(|snapshot| snapshot["labels"].strings()[0] == label)
                .unwrap();
            let mut frame = vec![String::new(); SIZE.1];
            for (at, text) in fixture_rows(&snapshot["rows"], SIZE.0, "") {
                frame[at] = text;
            }
            let want = step_rows(&frame, tag, "<run>");
            let shown: Vec<String> = (0..SIZE.1).map(|at| row(cap.screen(&label), at)).collect();
            let mut got = step_rows(&shown, tag, &run);
            // The recorded rows end at row 33.
            if kind == "detail" {
                got.truncate(want.len());
            }
            assert_eq!(got, want, "{label}: {shown:#?}");
        }
    }
}
