//! Seams S3 and S4. Drive the shell through a pseudo console, then inspect the receiving
//! Provider, the workspace and the reopened Session (ADR 0026).
#![cfg(windows)]

mod common;

use common::mock::MockProvider;
use common::shell::{exit_by_ctrl_c_twice, keys, row, text, wait_for, Probe, PRODUCT, VERSION};
use std::fs;

const SIZE: (usize, usize) = (120, 40);

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn compact_skill_replay() {
    replay_skill(false);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn compact_skill_resume() {
    replay_skill(true);
}

fn replay_skill(resume: bool) {
    use common::shell::sleep;
    use serde_json::{json, Value};

    let fixture: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/extensions/skill-after-compact-120x40.json"
    ))
    .unwrap();
    let run = &fixture["launches"][1];
    assert_eq!(run["run"], 2);
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let file = probe.dir("ws/.ryuzi/skills/compact-skill").join("SKILL.md");
    let seed = fixture["contributions"]["workspace"][".claude/skills/compact-skill/SKILL.md"]
        .as_str()
        .unwrap();
    fs::write(&file, seed).unwrap();
    let events = probe.dir("mock").join("skill.sse");
    fs::write(
        &events,
        common::mock::tool_use_script(
            "msg_skill",
            "toolu_s2_c_1",
            "Skill",
            r#"{"skill":"compact-skill"}"#,
        ),
    )
    .unwrap();
    // Ryuzi sends no title requests and asks once for a tagged summary (ADR 0055).
    let mut scripts = vec![events];
    for reply in [
        "TURN1-DONE",
        "TURN2-DONE",
        "TURN3-DONE",
        "<summary>SUMMARY_EIGHT</summary>",
        "AFTER-COMPACT-DONE",
        "LATER",
    ] {
        let path = probe.dir("mock").join(format!("{}.sse", scripts.len()));
        fs::write(&path, common::mock::text_script("msg_reply", reply)).unwrap();
        scripts.push(path);
    }
    let queue = scripts
        .iter()
        .flat_map(|path| ["--queue-events", path.to_str().unwrap()])
        .collect::<Vec<_>>();
    let mock = MockProvider::start_with(&probe.dir("mock"), &queue);
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let prompt = |i: usize| run["steps"][i]["input"]["text"].as_str().unwrap();
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("ready", 1500),
        text("first", prompt(0)),
        keys("send1", &["Enter"]),
        wait_for("one", "TURN1-DONE"),
        keys("extra", &["Enter"]),
        text("second", prompt(2)),
        keys("send2", &["Enter"]),
        wait_for("two", "TURN2-DONE"),
        text("third", prompt(3)),
        keys("send3", &["Enter"]),
        wait_for("three", "TURN3-DONE"),
        text("compact", prompt(4)),
        sleep("settle", 500),
        keys("summarize", &["Enter"]),
        wait_for("summary", "Compacted (ctrl+o to see full summary)"),
        sleep("compacted", 1500),
        text("after", prompt(5)),
        keys("send4", &["Enter"]),
        wait_for("done", "AFTER-COMPACT-DONE"),
        sleep("afterward", 1500),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let first = probe.launch_with(&[], &ws, SIZE, &steps, &env);
    assert_eq!(first.exit_code(), 0);
    if resume {
        fs::write(&file, seed.replace("COMPACT_SKILL_BODY_MARKER", "CHANGED")).unwrap();
        let mut steps = vec![
            wait_for("restored", "AFTER-COMPACT-DONE"),
            text("next", "Continue."),
            keys("send", &["Enter"]),
            wait_for("later", "LATER"),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let reopened = probe.launch_with(&["--continue"], &ws, SIZE, &steps, &env);
        assert_eq!(reopened.exit_code(), 0);
    }
    let requests = mock.finish();
    let messages = |i: usize| {
        serde_json::from_str::<Value>(requests[i]["bodyUtf8"].str()).unwrap()["messages"].take()
    };
    let expected = &fixture["expected"]["requests"];
    let body = expected[1]["messages[3]"]["content"][1]["text"]
        .as_str()
        .unwrap()
        .replace("{ws}", ws.to_str().unwrap())
        .replace(".claude", ".ryuzi");
    assert_eq!(messages(1)[3]["content"][1]["text"], body);
    let original = messages(0);
    let listing = original[1]["content"][0]["text"]
        .as_str()
        .unwrap()
        .strip_suffix(common::SHELL_ANNOUNCEMENT)
        .unwrap();
    assert!(listing.contains("- compact-skill: COMPACT_SKILL_DESC"));
    let block = format!(
        "The conversation before this point was summarized. These skills were loaded in it, and their instructions still apply:\n\n\
         Skill: compact-skill\n\n{body}\n{listing}\
         The following deferred tools are available via ToolSearch. Their schemas are NOT loaded. Use ToolSearch with query \"select:<name>[,<name>...]\" to load tool schemas before calling them:\n\
         CronCreate\nCronDelete\nCronList\nEnterPlanMode\nEnterWorktree\nExitPlanMode\nExitWorktree\nMonitor\nNotebookEdit\nSendMessage\nTaskStop\nWebFetch\nWebSearch"
    );
    assert_eq!(requests.len(), 6 + usize::from(resume));
    if resume {
        assert_eq!(messages(6)[3]["content"], block);
        return;
    }
    let after = messages(5);
    let summary = after[0]["content"].as_str().unwrap();
    assert!(summary.contains("SUMMARY_EIGHT") && summary.contains("Skill"));
    assert!(!summary.contains("COMPACT_SKILL_BODY_MARKER"));
    let wire = &expected[6]["messages[4].content[0]"];
    assert_eq!(expected[6]["request"], 11);
    assert_eq!(
        after[3],
        json!({"role":wire["role"],"content":[
            {"type":wire["type"],"text":block,"cache_control":wire["cache_control"]}
        ]})
    );
    eprintln!(
        "Restored system block: {} characters",
        block.chars().count()
    );
    let rows = first.screen("compacted");
    assert_eq!(row(rows, 27), "❯ /compact");
    assert_eq!(row(rows, 28), "  ⎿  Compacted (ctrl+o to see full summary)");
    assert_eq!(row(rows, 29), run["steps"][4]["rows"]["29"]);
    for i in [30, 32] {
        assert_eq!(
            row(first.screen("afterward"), i),
            run["steps"][5]["rows"][i.to_string()]
        );
    }
}

/// The decorated classic launches of compact-classic-120x40.json: after `/compact` the screen
/// holds the header, the banner, the saved-file rows of Ryuzi's journal, the last reply where the
/// recording keeps it and the command, and what follows comes under them. A second `/compact`
/// leaves one banner, `/export` writes the entries the screen holds, and `/rewind` offers the
/// `/compact` command and what came after it, whose restore keeps the summary. The tool round of
/// an interrupted Turn stays as a last reply does.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_classic_renderer_replaces_the_compacted_turns() {
    let long = (1..=30)
        .map(|n| format!("Line {n:02}.\n\n"))
        .collect::<String>()
        + "Reply one.";
    let one = [
        ("one", "First prompt.", "Reply one."),
        ("two", "Second prompt.", "Reply two."),
    ];
    let compact = |line| ("compact", line, "Compacted (ctrl+o to see full summary)");
    let third = ("third", "Third prompt.", "Reply three.");
    let export = ("export", "/export first.txt", "Conversation exported to");
    let read = ("two", "Read notes.txt.", "Before the call.");
    // The Turn is interrupted once its call has run, while the next reply is awaited.
    let interrupted = ("interrupt", "Read notes.txt.", "{escape}");
    for (name, replies, typed) in [
        (
            "classic-instructions",
            vec![
                "Reply one.",
                "Reply two.",
                "<summary>SUMMARY-ONE</summary>",
                "Reply three.",
                "Reply four.",
            ],
            vec![
                one[0],
                one[1],
                compact("/compact Keep the outcome."),
                ("export", "/export after.txt", "Conversation exported to"),
                third,
                // /rewind up to its oldest entry and a restore of the conversation, after which
                // the draft is cleared.
                ("rewind", "{restore}", ""),
                ("fourth", "Fourth prompt.", "Reply four."),
            ],
        ),
        (
            "classic-plain",
            vec![
                "Reply one.",
                "Reply two.",
                "<summary>SUMMARY-ONE</summary>",
                "Reply three.",
                "<summary>SUMMARY-TWO</summary>",
                "Reply four.",
            ],
            vec![
                one[0],
                one[1],
                compact("/compact"),
                third,
                export,
                // "-": the step ends when the text has left the screen.
                ("compact2", "/compact", "-● Reply two."),
                ("fourth", "Fourth prompt.", "Reply four."),
            ],
        ),
        (
            "classic-long",
            vec![
                &long,
                "Reply two.",
                "<summary>SUMMARY-ONE</summary>",
                "Reply three.",
            ],
            vec![one[0], one[1], compact("/compact"), third],
        ),
        (
            "classic-one",
            vec!["Reply one.", "<summary>SUMMARY-ONE</summary>", "Reply two."],
            vec![
                one[0],
                compact("/compact"),
                export,
                ("third", "Third prompt.", "Reply two."),
            ],
        ),
        (
            "classic-three",
            vec![
                "Reply one.",
                "Reply two.",
                "Reply three.",
                "<summary>SUMMARY-ONE</summary>",
                "Reply four.",
            ],
            vec![
                one[0],
                one[1],
                ("three", "Third prompt.", "Reply three."),
                compact("/compact"),
                ("fourth", "Fourth prompt.", "Reply four."),
            ],
        ),
        (
            "classic-tool",
            vec![
                "Reply one.",
                "{read}",
                "Before the call.",
                "<summary>SUMMARY-ONE</summary>",
                "Reply three.",
            ],
            vec![one[0], read, compact("/compact"), third],
        ),
        (
            "classic-one-tool",
            vec![
                "{read}",
                "Before the call.",
                "<summary>SUMMARY-ONE</summary>",
                "Reply three.",
            ],
            vec![
                ("one", "Read notes.txt.", "Before the call."),
                compact("/compact"),
                third,
            ],
        ),
        (
            "classic-twice",
            vec![
                "Reply one.",
                "Reply two.",
                "<summary>SUMMARY-ONE</summary>",
                "<summary>SUMMARY-TWO</summary>",
                "Reply three.",
            ],
            vec![
                one[0],
                one[1],
                compact("/compact"),
                ("compact2", "/compact", "-● Reply two."),
                third,
            ],
        ),
        (
            "classic-interrupted",
            vec![
                "Reply one.",
                "{read}",
                "{held}",
                "<summary>SUMMARY-ONE</summary>",
                "Reply three.",
            ],
            vec![one[0], interrupted, compact("/compact"), third],
        ),
        (
            "classic-interrupted-one",
            vec![
                "{read}",
                "{held}",
                "<summary>SUMMARY-ONE</summary>",
                "Reply three.",
            ],
            vec![interrupted, compact("/compact"), third],
        ),
    ] {
        replay_classic(name, &replies, &typed);
    }
}

/// The launch `name` of compact-classic-120x40.json: each of `typed` is a snapshot's label, the
/// line sent and the text that ends the step, and `replies` the Model's, `{read}` standing for a
/// Read of notes.txt and `{held}` for a reply that does not come. The labels after `/compact` are
/// compared with the recording.
fn replay_classic(name: &str, replies: &[&str], typed: &[(&str, &str, &str)]) {
    use common::shell::{sleep, tree, wait_gone};
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/context/compact-classic-120x40.json"
    ))
    .unwrap();
    let recorded = fixture["launches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|launch| launch["name"] == name)
        .unwrap();
    let mut probe = Probe::new();
    // Deep enough that the journal's path is longer than a row, as the recorded one is.
    let profile = r"a-folder-deep-enough-to-wrap\profile";
    probe.profile = probe.dir(&format!(r"home\{profile}"));
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(r#"{"tui":"default"}"#);
    let notes = ws.join("notes.txt");
    fs::write(&notes, "TOOL-CONTENT\n").unwrap();
    let read = serde_json::json!({"file_path": notes}).to_string();
    let scripts: Vec<String> = replies
        .iter()
        .enumerate()
        .map(|(i, reply)| {
            let path = probe.dir("mock").join(format!("classic-{i}.sse"));
            let script = match *reply {
                "{read}" => common::mock::tool_use_script("read", "toolu_read", "Read", &read),
                "{held}" => {
                    let never = probe.dir("mock").join("never");
                    let reply = common::mock::text_script("held", "Never shown.");
                    format!("@hold {}\n\n{reply}", never.display())
                }
                reply => common::mock::text_script("reply", reply),
            };
            fs::write(&path, script).unwrap();
            path.display().to_string()
        })
        .collect();
    let queue: Vec<&str> = scripts
        .iter()
        .flat_map(|path| ["--queue-events", path.as_str()])
        .collect();
    let mock = MockProvider::start_with(&probe.dir("mock"), &queue);
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    // The snapshots from `/compact` on are compared.
    let mut compared = Vec::new();
    for (label, line, until) in typed {
        if *line == "{restore}" {
            steps.extend([
                text("type-rewind", "/rewind"),
                keys("send-rewind", &["Enter"]),
                wait_for("picker", "(current)"),
                keys("up", &["Up"; 3]),
                wait_for("up4", "❯ /compact Keep the outcome."),
                keys("choose", &["Enter"]),
                wait_for("choices", "Restore conversation"),
                keys("restore", &["Enter"]),
                wait_gone("restored", "Restore conversation"),
                sleep("confirm", 500),
                keys("clear", &["Ctrl+A", "Ctrl+K"]),
            ]);
            compared.extend(["up4", "confirm"]);
            continue;
        }
        if *label == "compact" || !compared.is_empty() {
            compared.push(*label);
        }
        steps.push(text(&format!("type-{label}"), line));
        steps.push(keys(&format!("send-{label}"), &["Enter"]));
        if *until == "{escape}" {
            steps.push(wait_for("called", "Reading 1 file"));
            steps.push(keys("escape", &["Esc"]));
        }
        steps.push(match until.strip_prefix('-') {
            Some(gone) => wait_gone(&format!("end-{label}"), gone),
            None if *until == "{escape}" => wait_for(&format!("end-{label}"), "Interrupted"),
            None => wait_for(&format!("end-{label}"), until),
        });
        steps.push(wait_gone(&format!("idle-{label}"), "esc to interrupt"));
        steps.push(sleep(label, 500));
    }
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(&[], &ws, SIZE, &steps, &env);
    assert_eq!(cap.exit_code(), 0, "{name}");
    let requests = mock.finish();
    assert_eq!(requests.len(), replies.len(), "{name}");
    // The restore of `/compact` leaves the summary at the start of what the Model is sent.
    if typed.iter().any(|(_, line, _)| *line == "{restore}") {
        let last = requests.last().unwrap()["bodyUtf8"].str();
        assert!(last.contains("SUMMARY-ONE") && last.contains("Fourth prompt."));
        assert!(!last.contains("First prompt.") && !last.contains("Third prompt."));
    }

    let root = probe.profile.join("projects");
    let journal = tree(&root)
        .into_iter()
        .find(|file| file.ends_with(".jsonl"))
        .unwrap();
    // The saved-file line wraps in a column two cells in that ends at the right edge.
    let saved = format!(
        "Earlier messages are saved in ~\\{profile}\\projects\\{}",
        journal.replace('/', "\\")
    );
    let saved: Vec<String> = saved
        .chars()
        .collect::<Vec<_>>()
        .chunks(SIZE.0 - 2)
        .map(|chunk| format!("  {}", chunk.iter().collect::<String>()))
        .collect();

    let banner = "∷ Conversation compacted (ctrl+o for the summary)";
    for label in compared {
        let snapshot = recorded["snapshots"]
            .as_array()
            .unwrap()
            .iter()
            .find(|snapshot| snapshot["label"] == label)
            .unwrap();
        let mut want = vec![String::new(); SIZE.1];
        for (at, line) in snapshot["rows"].as_object().unwrap() {
            let line = line.as_str().unwrap().replace("{assistantName}", PRODUCT);
            want[at.parse::<usize>().unwrap()] = line;
        }
        // The header's rows are Ryuzi's own logo, name and Model (ADR 0001).
        for (at, line) in common::shell::composer_header(0, SIZE.0, r"~\ws") {
            want[at] = match at {
                1 => format!("{line}   claude-opus-5-5 · API Usage Billing"),
                _ => line,
            };
        }
        if label == "up4" {
            // The entries the panel lists: its own rows are those of every renderer.
            let panel = |rows: Vec<String>| {
                let from = rows.iter().position(|line| line == "  Rewind").unwrap();
                let to = rows.iter().position(|line| line.ends_with("(current)"));
                rows[from..=to.unwrap()].to_vec()
            };
            let shown = (0..SIZE.1).map(|i| row(cap.screen(label), i)).collect();
            // Ryuzi's list holds no local command but `/compact` and `/clear`: the recorded
            // entry of the export and its two rows below are not in it.
            let mut want = panel(want);
            let export = want
                .iter()
                .position(|line| line == "    /export after.txt")
                .expect("the recorded export");
            want.drain(export..export + 3);
            assert_eq!(panel(shown), want, "{name} {label}");
            continue;
        }
        // The reference also names the file it read under the result; Ryuzi draws no such row.
        want.retain(|line| line != "  ⎿ \u{a0}Read notes.txt (1 line)");
        let at = want
            .iter()
            .position(|line| line == "  Earlier messages are saved in {transcriptPath}")
            .unwrap();
        want.splice(at..at + 2, saved.iter().cloned());
        let want = folded(want.into_iter());
        let shown = folded((0..SIZE.1).map(|i| row(cap.screen(label), i)));
        assert_eq!(shown.len(), want.len(), "{name} {label}: {shown:#?}");
        for (at, (shown_row, want)) in shown.iter().zip(&want).enumerate() {
            assert!(
                same_row(want, shown_row),
                "{name} {label} row {at}: {shown_row:?}, recorded {want:?}: {shown:#?}"
            );
        }
        assert_eq!(
            shown.iter().filter(|line| *line == banner).count(),
            1,
            "{name} {label}"
        );
    }
    let Some(exports) = recorded["exports"].as_object() else {
        return;
    };
    for (file, rows) in exports {
        // classic-plain's second export is not driven here.
        let Ok(written) = fs::read_to_string(ws.join(file)) else {
            assert_eq!((name, file.as_str()), ("classic-plain", "second.txt"));
            continue;
        };
        // The header aside: the entries, from the two blank rows above the banner.
        let history = "∷ Conversation compacted (ctrl+o for history)";
        let from_banner = |rows: Vec<String>| {
            let at = rows
                .iter()
                .position(|line| line == history)
                .unwrap_or_else(|| panic!("{name} {file}: no banner: {rows:#?}"));
            folded(rows.into_iter().skip(at - 2))
        };
        let want = from_banner(
            rows.as_array()
                .unwrap()
                .iter()
                .map(|line| line.as_str().unwrap().to_owned())
                .collect(),
        );
        let shown = from_banner(written.lines().map(str::to_owned).collect());
        assert_eq!(shown.len(), want.len(), "{name} {file}: {shown:#?}");
        for (shown_row, want) in shown.iter().zip(&want) {
            assert!(same_row(want, shown_row), "{name} {file}: {shown:#?}");
        }
    }
}

/// The fullscreen launches of compact-resume-120x40.json: a reopened Session shows every Turn, and
/// `/rewind` offers its last `/compact` and what came after it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_reopened_compacted_session_keeps_its_turns_in_fullscreen() {
    replay_reopened("fullscreen");
}

/// The classic launches of compact-resume-120x40.json: a reopened Session starts at its last
/// compaction, with the saved-file line of Ryuzi's journal.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_reopened_session_starts_at_its_last_compaction_in_the_classic_renderer() {
    replay_reopened("classic");
}

/// The same in the screen-reader mode, which the classic renderer draws.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_reopened_session_is_read_from_its_last_compaction() {
    replay_reopened("reader");
}

fn replay_reopened(renderer: &str) {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/context/compact-resume-120x40.json"
    ))
    .unwrap();
    let mut replayed = 0;
    for recorded in fixture["launches"].as_array().unwrap() {
        if recorded["name"].as_str().unwrap().starts_with(renderer) {
            replay_reopened_case(recorded, renderer);
            replayed += 1;
        }
    }
    assert_eq!(replayed, 4);
}

/// One recorded Session: a first run makes it, the second reopens it with `--continue` and lists
/// its `/rewind` points, the third reopens it with `--resume <id>`, restores the oldest point and
/// sends a prompt.
fn replay_reopened_case(recorded: &serde_json::Value, renderer: &str) {
    use common::shell::{sleep, tree, wait_gone};
    let name = recorded["name"].as_str().unwrap();
    let reader = renderer == "reader";
    let fullscreen = renderer == "fullscreen";
    let mut probe = Probe::new();
    // Deep enough that the journal's path is longer than a row, as the recorded one is.
    let profile = r"a-folder-deep-enough-to-wrap\profile";
    probe.profile = probe.dir(&format!(r"home\{profile}"));
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(&recorded["userSettings"].to_string());
    let mock = replying(&probe, &ws, &recorded["replies"]);
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let launch = |argv: &[&str], mut steps: Vec<common::shell::Step>| {
        let mut argv = argv.to_vec();
        if reader {
            argv.push("--ax-screen-reader");
        }
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(&argv, &ws, SIZE, &steps, &env);
        assert_eq!(capture.exit_code(), 0, "{name} {argv:?}");
        capture
    };
    let runs = recorded["runs"].as_array().unwrap();
    let replied = |n: usize| format!("Reply {}.", ["one", "two", "three", "four"][n - 1]);
    let compacted = "Compacted (ctrl+o to see full summary)";

    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    let (mut prompts, mut compactions) = (0, 0);
    for (i, line) in runs[0]["steps"].as_array().unwrap().iter().enumerate() {
        let line = line.as_str().unwrap().trim_matches('\'');
        steps.push(text(&format!("type-{i}"), line));
        steps.push(keys(&format!("send-{i}"), &["Enter"]));
        let end = format!("end-{i}");
        if line == "/compact" {
            compactions += 1;
            if compactions == 1 {
                steps.push(wait_for(&end, compacted));
            } else {
                // The first result is on the screen until the second summary has come.
                steps.push(wait_gone(&format!("sent-{i}"), "❯ /compact  <optional"));
                steps.push(sleep(&format!("asked-{i}"), 500));
                steps.push(wait_gone(&end, "Compacting conversation"));
            }
        } else {
            prompts += 1;
            steps.push(wait_for(&end, &replied(prompts)));
        }
        steps.push(wait_gone(&format!("idle-{i}"), "esc to interrupt"));
        steps.push(sleep(&format!("settle-{i}"), 500));
    }
    launch(&[], steps);
    let root = probe.profile.join("projects");
    let journal = tree(&root)
        .into_iter()
        .find(|file| file.ends_with(".jsonl"))
        .unwrap();
    let id = std::path::Path::new(&journal)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap();

    // The last row of the reopened conversation, and the oldest point offered.
    let last = match name.ends_with("-ended") {
        true => compacted.to_owned(),
        false => replied(prompts),
    };
    let oldest = match compactions {
        0 => "Third prompt.",
        _ => "/compact",
    };
    let listed = |label: &str| {
        vec![
            wait_for("composer", &last),
            sleep(label, 500),
            text("type-rewind", "/rewind"),
            keys("send-rewind", &["Enter"]),
            wait_for("rewind", "(current)"),
        ]
    };
    let mut steps = listed("continued");
    steps.extend([
        keys("escape", &["Esc"]),
        wait_gone("escaped", "(current)"),
        sleep("closed", 500),
    ]);
    let second = launch(&["--continue"], steps);
    let mut steps = listed("resumed");
    steps.push(keys("up", &["Up"; 6]));
    // The focus is no text in the screen-reader mode, whose recorded list is chosen by number.
    steps.push(match reader {
        true => sleep("oldest", 500),
        false => wait_for("oldest", &format!("  ❯ {oldest}")),
    });
    steps.extend([
        keys("choose", &["Enter"]),
        wait_for("choices", "Restore conversation"),
        // The digit chooses at once here.
        text("restore", "1"),
        wait_gone("chosen", "Restore conversation"),
        sleep("restored", 500),
        keys("clear", &["Ctrl+A", "Ctrl+K"]),
        text("type-later", "Later prompt."),
        keys("send-later", &["Enter"]),
        wait_for("replied", "Reply later."),
        wait_gone("idle-later", "esc to interrupt"),
        sleep("later", 500),
    ]);
    let third = launch(&["--resume", id], steps);

    let (indent, column) = if reader {
        ("", SIZE.0)
    } else {
        ("  ", SIZE.0 - 2)
    };
    let saved = format!(
        "Earlier messages are saved in ~\\{profile}\\projects\\{}",
        journal.replace('/', "\\")
    );
    let saved: Vec<String> = saved
        .chars()
        .collect::<Vec<_>>()
        .chunks(column)
        .map(|chunk| format!("{indent}{}", chunk.iter().collect::<String>()))
        .collect();
    for (capture, run) in [(&second, &runs[1]), (&third, &runs[2])] {
        for snapshot in run["snapshots"].as_array().unwrap() {
            let label = snapshot["label"].as_str().unwrap();
            // The confirmation is that of every point.
            if label == "choose" {
                continue;
            }
            let shown: Vec<String> = (0..SIZE.1).map(|i| row(capture.screen(label), i)).collect();
            let mut want = vec![String::new(); SIZE.1];
            for (at, line) in snapshot["rows"].as_object().unwrap() {
                want[at.parse::<usize>().unwrap()] = line.as_str().unwrap().to_owned();
            }
            let (shown, want) = if matches!(label, "rewind" | "oldest") {
                (offered(&shown), offered(&want))
            } else {
                // The header's rows are Ryuzi's own logo, name and Model (ADR 0001).
                let first = usize::from(fullscreen);
                let header = common::shell::composer_header(first, SIZE.0, r"~\ws");
                for (at, line) in header.into_iter().filter(|_| !reader) {
                    want[at] = match at - first {
                        1 => format!("{line}   claude-opus-5-5 · API Usage Billing"),
                        _ => line,
                    };
                }
                let words = "Earlier messages are saved in {transcriptPath}";
                if let Some(at) = want.iter().position(|line| line.trim_start() == words) {
                    want.splice(at..at + 2, saved.iter().cloned());
                }
                let product = format!("{PRODUCT} v{VERSION}");
                let ours = |line: String| {
                    let line = line
                        .replace("{productName} v{version}", &product)
                        .replace("Opus 5.5 ·", "claude-opus-5-5 ·")
                        .replace("claude: ", &format!("{}: ", common::shell::COMMAND))
                        .replace(" · ← for agents", "");
                    // Ryuzi's screen-reader mode reads no command's argument hint.
                    match line.strip_suffix(" <optional custom summarization instructions>") {
                        Some(draft) if reader => draft.to_owned(),
                        _ => line,
                    }
                };
                // The effort notice shows for a time after a launch.
                let kept = |line: &String| !line.starts_with("effort: ");
                (
                    folded(shown.into_iter().filter(kept)),
                    folded(want.into_iter().map(ours).filter(kept)),
                )
            };
            // Closing a panel leaves the classic screen where it was scrolled to: its rows are the
            // last ones of the recorded screen, which is drawn again from the top.
            let want = match label == "closed" && renderer == "classic" {
                true => want[want.len().saturating_sub(shown.len())..].to_vec(),
                false => want,
            };
            assert_eq!(
                shown.len(),
                want.len(),
                "{name} {label}: {shown:#?}, recorded {want:#?}"
            );
            for (at, (shown_row, want)) in shown.iter().zip(&want).enumerate() {
                let same = match want.starts_with("{pastVerb} for ") {
                    true => shown_row.contains(" for ") && shown_row.contains(" · done "),
                    false => same_row(want, shown_row),
                };
                assert!(
                    same,
                    "{name} {label} row {at}: {shown_row:?}, recorded {want:?}: {shown:#?}"
                );
            }
        }
    }

    // What the request after the restore holds, as recorded: the last summary and the kept reply.
    assert_last_request(&mock.finish(), &recorded["requests"], name);
}

/// A mock that gives the recorded `replies` in order. One that names a file is a Read call of it,
/// and `{held}` one that does not come.
fn replying(probe: &Probe, ws: &std::path::Path, replies: &serde_json::Value) -> MockProvider {
    let mut queue = Vec::new();
    for (i, reply) in replies.as_array().unwrap().iter().enumerate() {
        let reply = reply.as_str().unwrap();
        let full = reply.strip_suffix(" (its usage reports 190000 input tokens)");
        let reply = full.unwrap_or(reply);
        let mut script = match reply.strip_prefix("Read ") {
            Some(name) => {
                let file = ws.join(name);
                fs::write(&file, "TOOL-CONTENT\n").unwrap();
                let input = serde_json::json!({ "file_path": file }).to_string();
                common::mock::tool_use_script("read", &format!("toolu_{i}"), "Read", &input)
            }
            None if reply == "{held}" => {
                let never = probe.dir("mock").join("never");
                let reply = common::mock::text_script("held", "Never shown.");
                format!("@hold {}\n\n{reply}", never.display())
            }
            None => common::mock::text_script("reply", reply),
        };
        if full.is_some() {
            // Ryuzi compacts once the chosen window of 200000 tokens is reached.
            script = script.replace(r#""input_tokens":12"#, r#""input_tokens":200000"#);
            assert!(script.contains("200000"));
        }
        let path = probe.dir("mock").join(format!("reply-{i}.sse"));
        fs::write(&path, script).unwrap();
        queue.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let queue: Vec<&str> = queue.iter().map(String::as_str).collect();
    MockProvider::start_with(&probe.dir("mock"), &queue)
}

/// The last of the requests `received` holds the prompts, replies and summaries that the last one
/// `recorded` does, message by message.
fn assert_last_request(received: &[common::json::Json], recorded: &serde_json::Value, name: &str) {
    let recorded = recorded.as_array().unwrap();
    assert_eq!(received.len(), recorded.len(), "{name}");
    let sent = received.last().unwrap()["bodyUtf8"].str();
    let sent: serde_json::Value = serde_json::from_str(sent).unwrap();
    let marks: Vec<String> = ["First", "Second", "Third", "Fourth", "Later"]
        .map(|n| format!("{n} prompt."))
        .into_iter()
        .chain(["one", "two", "three", "four", "later"].map(|n| format!("Reply {n}.")))
        .chain(["SUMMARY-ONE", "SUMMARY-TWO"].map(str::to_owned))
        .collect();
    let sent: Vec<String> = sent["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|message| {
            let content = message["content"].to_string();
            let held = marks.iter().filter(|mark| content.contains(*mark));
            let held: Vec<&str> = held.map(String::as_str).collect();
            format!("{}: {}", message["role"].as_str().unwrap(), held.join(", "))
        })
        .filter(|line| !line.starts_with("system: "))
        .collect();
    let want: Vec<&str> = recorded
        .last()
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line.as_str().unwrap())
        .filter(|line| !line.starts_with("system: "))
        .collect();
    assert_eq!(sent, want, "{name}");
}

/// compact-reopen-edges-120x40.json: a Session that compacted between the rounds of a Turn is
/// reopened with the screen it had. In a Session that compacted automatically and in the reopened
/// one, `/rewind` offers the recorded prompts, and restoring the oldest gives the recorded screen
/// and request. The snapshots after `/tui` are not Ryuzi's, which keeps the conversation it shows.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_session_that_compacted_automatically_is_restored_and_reopened_as_recorded() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/context/compact-reopen-edges-120x40.json"
    ))
    .unwrap();
    let launches = fixture["launches"].as_array().unwrap();
    assert_eq!(launches.len(), 4);
    for recorded in launches {
        replay_automatic_case(recorded);
    }
}

fn replay_automatic_case(recorded: &serde_json::Value) {
    use common::shell::{sleep, tree, wait_gone};
    let name = recorded["name"].as_str().unwrap();
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(&recorded["userSettings"].to_string());
    let mock = replying(&probe, &ws, &recorded["replies"]);
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let say = |label: &str, line: &str, reply: &str| {
        vec![
            text(&format!("type-{label}"), line),
            keys(&format!("send-{label}"), &["Enter"]),
            wait_for(&format!("end-{label}"), reply),
            wait_gone(&format!("idle-{label}"), "esc to interrupt"),
            sleep(label, 500),
        ]
    };
    let list = || {
        vec![
            text("type-rewind", "/rewind"),
            keys("send-rewind", &["Enter"]),
            wait_for("rewind", "(current)"),
        ]
    };
    let close = || vec![keys("escape", &["Esc"]), wait_gone("escaped", "(current)")];
    let launch = |argv: &[&str], mut steps: Vec<common::shell::Step>| {
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(argv, &ws, SIZE, &steps, &env);
        assert_eq!(capture.exit_code(), 0, "{name} {argv:?}");
        capture
    };

    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    steps.extend(say("one", "First prompt.", "Reply one."));
    steps.extend(say("two", "Second prompt.", "Reply two."));
    steps.extend(say("third", "Third prompt.", "Reply three."));
    steps.extend(list());
    let restores = name.ends_with("-auto");
    if restores {
        let oldest = match name.starts_with("fullscreen") {
            true => "First prompt.",
            false => "Third prompt.",
        };
        steps.extend([
            keys("up", &["Up"; 6]),
            wait_for("oldest", &format!("  ❯ {oldest}")),
            keys("choose", &["Enter"]),
            wait_for("choices", "Restore conversation"),
            // The digit chooses at once here.
            text("restore", "1"),
            wait_gone("chosen", "Restore conversation"),
            sleep("restored", 500),
            keys("clear", &["Ctrl+A", "Ctrl+K"]),
        ]);
        steps.extend(say("later", "Later prompt.", "Reply later."));
    } else {
        steps.extend(close());
    }
    let first = launch(&[], steps);
    let last = if restores {
        "Reply later."
    } else {
        "Reply three."
    };
    let mut steps = vec![wait_for("composer", last), sleep("continued", 500)];
    steps.extend(list());
    steps.extend(close());
    let second = launch(&["--continue"], steps);

    let journal = tree(&probe.profile.join("projects"))
        .into_iter()
        .find(|file| file.ends_with(".jsonl"))
        .unwrap();
    let runs = recorded["runs"].as_array().unwrap();
    for (run, capture) in runs.iter().zip([&first, &second]) {
        for snapshot in run["snapshots"].as_array().unwrap() {
            let label = snapshot["label"].as_str().unwrap();
            if label.contains("switched") {
                continue;
            }
            let shown: Vec<String> = (0..SIZE.1).map(|i| row(capture.screen(label), i)).collect();
            let mut want = vec![String::new(); SIZE.1];
            for (at, line) in snapshot["rows"].as_object().unwrap() {
                want[at.parse::<usize>().unwrap()] = line.as_str().unwrap().to_owned();
            }
            if matches!(label, "rewind" | "oldest") {
                assert_eq!(offered(&shown), offered(&want), "{name} {label}");
                continue;
            }
            // The file that the reference attaches again, as in auto-compact-screen-120x40.json.
            want.retain(|line| line.trim_start_matches("  ⎿ \u{a0}") != "Read notes1.txt (1 line)");
            let shown = conversation(shown, &journal.replace('/', "\\"));
            let want = conversation(want, "{transcriptPathRest}");
            assert_eq!(shown, want, "{name} {label}");
        }
    }
    let received = mock.finish();
    if restores {
        assert_last_request(&received, &recorded["requests"], name);
    }
}

/// The entries the `/rewind` panel on the screen `rows` lists, without the numbers of the
/// recorded screen-reader list, which Ryuzi's does not have.
fn offered(rows: &[String]) -> Vec<String> {
    let from = rows.iter().position(|line| line.trim() == "Rewind");
    let from = from.unwrap_or_else(|| panic!("no panel: {rows:#?}"));
    let to = rows.iter().position(|line| line.ends_with("(current)"));
    rows[from..=to.expect("the list's last entry")]
        .iter()
        .map(|line| match line.split_once(". ") {
            Some((n, rest)) if n.parse::<u8>().is_ok() => rest.to_owned(),
            _ => line.clone(),
        })
        .collect()
}

/// The rows up to the last one that is not blank, an export's result folded into one row: its
/// path is the run's own and wraps with its length.
fn folded(rows: impl Iterator<Item = String>) -> Vec<String> {
    let export = "  ⎿ \u{a0}Conversation exported to";
    let mut out: Vec<String> = Vec::new();
    let mut in_export = false;
    for line in rows {
        // The launch's effort notice stays beside the footer for a time.
        let line = line.trim_end().trim_end_matches("◐ medium · /effort");
        let line = line.trim_end().to_owned();
        if in_export && line.starts_with("     ") {
            continue;
        }
        in_export = line.starts_with(export);
        out.push(match in_export {
            true => export.to_owned(),
            false => line,
        });
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// Whether `shown` is the recorded row `want`. A completion row's verb, seconds and clock are
/// the run's own.
fn same_row(want: &str, shown: &str) -> bool {
    match want.starts_with("✻ {pastVerb}") {
        true => shown.starts_with("✻ ") && shown.contains(" for ") && shown.contains(" · done "),
        false => want == shown,
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn memory_lists_only_loaded_sources_and_closes_without_dispatch() {
    let mut probe = Probe::new();
    // Use the home-relative profile from the fixture, independent of the test root's length.
    probe.profile = probe.dir(r"home\profile");
    let ws = probe.dir(r"home\repo\ws");
    probe.seed_profile(&[&ws]);
    let project = ws.join("AGENTS.md");
    fs::write(&project, "Project instructions.").unwrap();
    fs::write(probe.profile.join("AGENTS.md"), "User instructions.").unwrap();
    fs::write(
        probe.dir(r"home\repo\ws\.ryuzi\rules").join("layout.md"),
        "Keep tabs.",
    )
    .unwrap();
    fs::write(
        probe.dir(r"home\repo\ws\child").join("AGENTS.md"),
        "Child only.",
    )
    .unwrap();
    fs::write(
        probe.dir(r"home\other\.ryuzi\rules").join("outside.md"),
        "Private.",
    )
    .unwrap();
    let mock = MockProvider::start(&probe.dir("mock"), "Unused.");
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("memory", "/memory"),
        keys("open", &["Enter"]),
        wait_for("panel", "Project instructions"),
        keys("down", &["Down"]),
        wait_for("moved", "❯ Project instructions"),
        keys("close", &["Esc"]),
        wait_for("closed", "Closed memory"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let screen = probe.launch_with(
        &[],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ],
    );
    assert_eq!(screen.exit_code(), 0);
    let panel = (0..SIZE.1)
        .map(|i| row(screen.screen("panel"), i))
        .collect::<Vec<_>>()
        .join("\n");
    let rows = screen.screen("panel");
    assert_eq!(row(rows, 33), "  Memory");
    assert_eq!(
        row(rows, 35),
        "  ❯ User instructions      Saved in ~/profile/AGENTS.md"
    );
    assert_eq!(
        row(rows, 36),
        "    Project instructions   Saved in ./AGENTS.md"
    );
    assert_eq!(row(rows, 37), r"    .ryuzi\rules\layout.md");
    assert_eq!(
        row(rows, 39),
        "  ↑/↓ to navigate · Enter to select · Esc to close"
    );
    assert!(
        panel.contains("./AGENTS.md") && panel.contains(r".ryuzi\rules\layout.md"),
        "{panel}"
    );
    assert!(
        !panel.contains("outside.md") && !panel.contains("child"),
        "{panel}"
    );
    assert!(mock.finish().is_empty());
    assert_eq!(
        fs::read_to_string(project).unwrap(),
        "Project instructions."
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn long_memory_files_scroll_without_changing_the_source() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\long");
    probe.seed_profile(&[&ws]);
    let file = ws.join("AGENTS.md");
    let original = (1..=200)
        .map(|n| format!("Line {n:03}.\n"))
        .collect::<String>();
    fs::write(&file, &original).unwrap();
    let mock = MockProvider::start(&probe.dir("mock"), "Unused.");
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("memory", "/memory"),
        keys("open", &["Enter"]),
        wait_for("panel", "Project instructions"),
        keys("inspect", &["Enter"]),
        wait_for("first", "Line 001."),
        keys("advance", &["PageDown"]),
        wait_for("middle", "Line 030."),
        keys("end", &["End"]),
        wait_for("last", "Line 200."),
        keys("home", &["Home"]),
        wait_for("start", "Line 001."),
        keys("back", &["Esc"]),
        wait_for("list", "Enter to select"),
        keys("dismiss", &["Esc"]),
        wait_for("closed", "Closed memory"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let screen = probe.launch_with(
        &[],
        &ws,
        (80, 24),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    assert_eq!(screen.exit_code(), 0);
    for step in ["first", "middle", "last", "start"] {
        assert!(row(screen.screen(step), 23).contains("Esc to go back"));
    }
    assert_eq!(row(screen.screen("last"), 22), "  Line 200.");
    assert!(mock.finish().is_empty());
    assert_eq!(fs::read_to_string(file).unwrap(), original);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn compact_changes_future_requests_and_survives_a_restart() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\repo\ws");
    probe.seed_profile(&[&ws]);
    let file = ws.join("AGENTS.md");
    fs::write(&file, "Keep this workspace instruction.").unwrap();
    fs::write(
        probe.dir(r"home\other").join("AGENTS.md"),
        "Other project only.",
    )
    .unwrap();
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "reply:Reply one.",
            "--respond",
            "reply:Reply two.",
            "--respond",
            "reply:Here you go. <analysis>Scratch data.</analysis> <summary>Short version.</summary> End note.",
            "--respond",
            "reply:Reply three.",
            "--respond",
            "reply:Reply four.",
        ],
    );
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("first", "First prompt."),
        keys("send1", &["Enter"]),
        wait_for("one", "Reply one."),
        text("second", "Second prompt."),
        keys("send2", &["Enter"]),
        wait_for("two", "Reply two."),
        text("compact", "/compact Keep the outcome."),
        keys("summarize", &["Enter"]),
        wait_for("compacted", "Compacted (ctrl+o to see full summary)"),
        text("third", "Third prompt."),
        keys("send3", &["Enter"]),
        wait_for("three", "Reply three."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let first = probe.launch_with(&[], &ws, SIZE, &steps, &env);
    assert_eq!(first.exit_code(), 0);
    let compacted = first.screen("compacted");
    // compact-120x40 rows 22–23. The first prompt starts on row 6 here
    // instead of row 10 because the comparator's startup notice is absent.
    assert_eq!(row(compacted, 6), "❯ First prompt.");
    let drawn = (0..SIZE.1).map(|i| row(compacted, i)).collect::<Vec<_>>();
    // The fullscreen renderer keeps the earlier Turns and draws neither line of the classic one.
    assert!(
        !drawn
            .iter()
            .any(|line| line.contains("Conversation compacted")
                || line.contains("Earlier messages are saved in")),
        "{drawn:#?}"
    );
    assert_eq!(
        row(compacted, 18),
        "❯ /compact Keep the outcome.",
        "{drawn:#?}"
    );
    assert_eq!(
        row(compacted, 19),
        "  ⎿  Compacted (ctrl+o to see full summary)"
    );
    let mut steps = vec![
        wait_for("restored", "Reply three."),
        text("fourth", "Fourth prompt."),
        keys("send4", &["Enter"]),
        wait_for("four", "Reply four."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    assert_eq!(
        probe
            .launch_with(&["--continue"], &ws, SIZE, &steps, &env)
            .exit_code(),
        0
    );
    let received = mock.finish();
    let bodies = received
        .iter()
        .map(|r| serde_json::from_str::<serde_json::Value>(r["bodyUtf8"].str()).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(bodies.len(), 5);
    let compact = &bodies[2];
    assert_eq!(compact["model"], bodies[1]["model"]);
    assert_eq!(compact["tools"], bodies[1]["tools"]);
    let messages = compact["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 6);
    let roles = |body: &serde_json::Value| {
        body["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|message| message["role"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(compact["stream"], true);
    assert_eq!(
        roles(compact),
        ["user", "system", "assistant", "user", "assistant", "user"]
    );
    assert_eq!(
        &messages[..3],
        &bodies[1]["messages"].as_array().unwrap()[..3]
    );
    let mut prefix = serde_json::to_string(&messages[..3]).unwrap();
    assert_eq!(prefix.pop(), Some(']'));
    for request in &received[1..=2] {
        assert!(request["bodyUtf8"]
            .str()
            .contains(&format!(r#""messages":{prefix},"#)));
    }
    assert_eq!(messages[3]["content"], "Second prompt.");
    assert_eq!(
        messages[4]["content"][0]["cache_control"]["type"],
        "ephemeral"
    );
    assert!(messages[5]["content"]
        .as_str()
        .unwrap()
        .contains("\nKeep the outcome.\n"));
    assert_eq!(compact.to_string().matches("Keep the outcome.").count(), 1);
    assert_eq!(roles(&bodies[3]), ["user", "assistant", "user", "system"]);
    assert_eq!(
        roles(&bodies[4]),
        ["user", "assistant", "user", "system", "assistant", "user"]
    );
    for body in &bodies[3..] {
        let messages = &body["messages"];
        assert!(messages[0]["content"]
            .as_str()
            .unwrap()
            .contains("Here you go.  Summary:\nShort version. End note."));
        assert!(messages[0]["content"]
            .as_str()
            .unwrap()
            .contains("Full transcript: "));
        // Effort is a request option, so there is no effort-only system turn.
        assert!(messages[3].get("output_config").is_none());
        assert_eq!(messages[1]["content"][0]["text"], "Reply two.");
        let prompts = messages[2]["content"].to_string();
        assert!(
            prompts.contains("Keep this workspace instruction.")
                && prompts.contains("Third prompt.")
        );
        for excluded in [
            "First prompt.",
            "Reply one.",
            "Second prompt.",
            "Keep the outcome.",
            "Scratch data.",
            "Other project only.",
            "/compact",
        ] {
            assert!(!body.to_string().contains(excluded), "{excluded}");
        }
    }
    assert!(bodies[4].to_string().contains("Reply three."));
    let root = probe.profile.join("projects");
    let journal = common::shell::tree(&root)
        .into_iter()
        .find(|s| s.ends_with(".jsonl"))
        .unwrap();
    let kept = fs::read_to_string(root.join(journal)).unwrap();
    assert!(
        kept.contains("First prompt.")
            && kept.contains(r"Here you go.  Summary:\nShort version. End note.")
            && kept.contains("/compact Keep the outcome.")
    );
    let boundary = kept
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .find(|record| record["subtype"] == "compact_boundary")
        .unwrap();
    assert_eq!(boundary["compactMetadata"]["trigger"], "manual");
    assert!(boundary.get("trigger").is_none());
    assert!(!kept.contains("Scratch data."));
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        "Keep this workspace instruction."
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn context_counts_only_loaded_files_without_entering_a_turn() {
    let mut probe = Probe::new();
    probe.profile = probe.dir(r"home\profile");
    let ws = probe.dir(r"home\project\ctx");
    probe.seed_profile(&[&ws]);
    let sources = [
        (probe.profile.join("AGENTS.md"), "User file."),
        (probe.home.join(r"project\AGENTS.md"), "Parent file."),
        (ws.join("AGENTS.md"), "Count this file."),
        (
            probe.dir(r"home\project\ctx\.ryuzi\rules").join("style.md"),
            "Project rule.",
        ),
        (ws.join("AGENTS.local.md"), "Local file."),
    ];
    for (file, message) in &sources {
        fs::write(file, message).unwrap();
    }
    fs::write(
        probe.dir(r"home\profile\skills\example").join("SKILL.md"),
        "A local skill.",
    )
    .unwrap();
    fs::write(
        probe.dir(r"home\project\ctx\child").join("AGENTS.md"),
        "Child only.",
    )
    .unwrap();
    let mock = MockProvider::start(&probe.dir("mock"), "Unused.");
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("memory", "/memory"),
        keys("open", &["Enter"]),
        wait_for("panel", "Project instructions"),
        keys("esc", &["Esc"]),
        wait_for("closed", "Closed memory"),
        text("context", "/context"),
        keys("count-total", &["Enter"]),
        wait_for("collapsed", "/context all to expand"),
        text("context-all", "/context all"),
        keys("count", &["Enter"]),
        wait_for("counts", "AGENTS.md: 12 tokens"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &[],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ],
    );
    assert_eq!(cap.exit_code(), 0);
    let lines = |step| {
        (0..SIZE.1)
            .map(|i| row(cap.screen(step), i))
            .collect::<Vec<_>>()
    };
    let collapsed = lines("collapsed");
    let grid = [
        "     ⛀ ⛀ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶   Opus 5.5",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶   claude-opus-5-5",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶   96/400k tokens (<0.1%)",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶   Estimated tokens by category",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶   ⛁ System prompt: 36 (<0.1%)",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶   ⛁ Memory files: 60 (<0.1%)",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶   ⛶ Free space: 399.9k (100%)",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶",
        "",
        "     Reference window: 400k tokens",
        "",
    ];
    let summary = [
        "     5 memory files · 1 skill",
        "     /context all to expand",
    ];
    let expected = [grid.as_slice(), &summary].concat();
    assert!(
        collapsed
            .windows(expected.len())
            .any(|rows| rows == expected),
        "{collapsed:#?}"
    );
    let expanded = lines("counts");
    let expected = [
        "     Reference window: 400k tokens",
        "",
        "     Memory files · /memory",
        r"     ├ ~\profile\AGENTS.md: 12 tokens",
        r"     ├ ~\project\AGENTS.md: 12 tokens",
        "     ├ AGENTS.md: 12 tokens",
        r"     ├ .ryuzi\rules\style.md: 12 tokens",
        "     └ AGENTS.local.md: 12 tokens",
        "     5 memory files · 1 skill",
    ];
    assert!(
        expanded
            .windows(expected.len())
            .any(|rows| rows == expected),
        "{expanded:#?}"
    );
    let requests = mock.finish();
    assert!(requests
        .iter()
        .all(|r| r["path"].str() == "/v1/messages/count_tokens"));
    let bodies = requests
        .iter()
        .map(|r| r["bodyUtf8"].str())
        .collect::<Vec<_>>();
    for (_, source) in &sources {
        assert_eq!(
            bodies.iter().filter(|b| b.contains(source)).count(),
            1,
            "{source}"
        );
    }
    let mut counts = [0; 4];
    for body in &bodies {
        let request: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(request["model"], "claude-opus-5-5");
        assert_eq!(request["messages"].as_array().unwrap().len(), 1);
        assert_eq!(request["messages"][0]["role"], "user");
        let tools = request["tools"].as_array();
        let category = match tools.map_or(0, Vec::len) {
            0 if sources.iter().any(|(_, s)| body.contains(s)) => 0,
            0 if body.contains("foo") => 1,
            0 => 2,
            _ => {
                let names: Vec<_> = tools
                    .unwrap()
                    .iter()
                    .map(|tool| tool["name"].as_str().unwrap())
                    .collect();
                assert_eq!(names, common::SHELL_OFFERED);
                3
            }
        };
        counts[category] += 1;
    }
    assert_eq!(counts, [5, 1, 3, 1]);
    for excluded in ["Child only.", "Closed memory", "/memory", "/context all"] {
        assert!(!bodies.iter().any(|b| b.contains(excluded)), "{excluded}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn failed_compaction_http_keeps_history() {
    failed_compaction_exhaustion(false);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn failed_compaction_partial_sse_keeps_history() {
    failed_compaction_exhaustion(true);
}

fn failed_compaction_exhaustion(partial: bool) {
    let probe = Probe::new();
    let ws = probe.dir("home/work");
    probe.seed_profile(&[&ws]);
    let mock_dir = probe.dir("mock");
    let mut args = vec![
        "--respond",
        "reply:Original reply.",
        "--respond",
        "reply:Second reply.",
    ];
    let paths: Vec<_> = [
        common::mock::text_script("one", "Original reply."),
        common::mock::text_script("two", "Second reply."),
        {
            let start = common::mock::text_script("partial", "Unused");
            format!("{}event: error\ndata: {{\"type\":\"error\",\"error\":{{\"type\":\"invalid_request_error\",\"message\":\"SUMMARY-FAIL-MARKER\"}}}}\n\n", start.split("event: content_block_start").next().unwrap())
        },
        common::mock::text_script("after", "After reply."),
    ].iter().enumerate().map(|(i, script)| {
        let path = mock_dir.join(format!("queue-{i}.sse"));
        std::fs::write(&path, script).unwrap();
        path
    }).collect();
    if partial {
        args.extend(
            paths
                .iter()
                .flat_map(|path| ["--queue-events", path.to_str().unwrap()]),
        );
        args.extend(["--respond", "reply"]);
    }
    let failures = if partial { 5 } else { 10 };
    for _ in 0..failures {
        args.extend(["--respond", "status:400"]);
    }
    args.extend(["--respond", "reply:After reply."]);
    let mock = MockProvider::start_with(&mock_dir, &args);
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("first", "Original prompt."),
        keys("submit", &["Enter"]),
        wait_for("first reply", "Original reply."),
        text("second", "Second prompt."),
        keys("submit second", &["Enter"]),
        wait_for("second reply", "Second reply."),
        text("compact", "/compact"),
        keys("send", &["Enter"]),
        wait_for("failed", "Error during compaction"),
        text("next", "Next prompt."),
        keys("again", &["Enter"]),
        wait_for("next reply", "After reply."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &[],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ],
    );
    assert_eq!(cap.exit_code(), 0);
    let requests = mock.finish();
    assert_eq!(requests.len(), 3 + failures + usize::from(partial));
    assert!(requests[2..requests.len() - 1]
        .iter()
        .all(|r| r["bodyUtf8"].str().contains("Return a concise <summary>")));
    let next = requests.last().unwrap()["bodyUtf8"].str();
    assert!(next.contains("Original reply.") && next.contains("Second reply."));
    assert!(!next.contains("Return a concise <summary>"));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_incomplete_summary_leaves_the_original_history_intact() {
    // The default renderer is fullscreen.
    for settings in ["{}", r#"{"tui":"default"}"#] {
        incomplete_summary(settings);
    }
}

fn incomplete_summary(settings: &str) {
    let probe = Probe::new();
    let ws = probe.dir("home/work");
    probe.seed_profile(&[&ws]);
    probe.write_settings(settings);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "reply:Original reply.",
            "--respond",
            "reply:<analysis>Internal fragment.</analysis><summary>unfinished",
            "--respond",
            "reply:Next reply.",
        ],
    );
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("first", "Original prompt."),
        keys("submit", &["Enter"]),
        wait_for("first reply", "Original reply."),
        text("compact", "/compact"),
        keys("send", &["Enter"]),
        wait_for("failed", "No usable summary returned."),
        text("next", "Next prompt."),
        keys("again", &["Enter"]),
        wait_for("next reply", "Next reply."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &[],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ],
    );
    assert_eq!(cap.exit_code(), 0);
    let drawn = (0..SIZE.1)
        .map(|i| row(cap.screen("next reply"), i))
        .collect::<Vec<_>>();
    assert!(
        drawn.iter().any(|line| line == "❯ Original prompt.")
            && !drawn
                .iter()
                .any(|line| line.contains("Conversation compacted")),
        "{settings}: {drawn:#?}"
    );
    assert_eq!(
        cap.screen("next reply")["modes"]["alternateScreen"].bool(),
        settings == "{}",
        "{settings}: the renderer"
    );
    let requests = mock.finish();
    assert_eq!(requests.len(), 3);
    let next = requests[2]["bodyUtf8"].str();
    assert!(next.contains("Original prompt.") && next.contains("Original reply."));
    assert!(!next.contains("Internal fragment.") && !next.contains("unfinished"));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn empty_compaction_is_local_and_does_not_create_a_summary() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\empty");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "reply:Only reply.",
            "--respond",
            "reply:Next reply.",
        ],
    );
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("empty", "/compact"),
        keys("send", &["Enter"]),
        wait_for("empty-notice", "No messages to compact"),
        text("first", "First prompt."),
        keys("submit", &["Enter"]),
        wait_for("done", "Only reply."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let cap = probe.launch_with(&[], &ws, SIZE, &steps, &env);
    assert_eq!(cap.exit_code(), 0);
    let mut again = vec![
        wait_for("reopened", "No messages to compact"),
        text("next", "Second prompt."),
        keys("submit", &["Enter"]),
        wait_for("submitted", "Next reply."),
    ];
    again.extend(exit_by_ctrl_c_twice());
    let resumed = probe.launch_with(&["--continue"], &ws, SIZE, &again, &env);
    assert_eq!(resumed.exit_code(), 0);
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    let next = requests[1]["bodyUtf8"].str();
    assert!(
        next.contains("Second prompt.")
            && !next.contains("/compact")
            && !next.contains("No messages to compact")
    );
    let body = requests[0]["bodyUtf8"].str();
    assert!(body.contains("First prompt."));
    assert!(!body.contains("/compact"));
    let root = probe.profile.join("projects");
    let saved = common::shell::tree(&root)
        .into_iter()
        .filter(|file| file.ends_with(".jsonl"))
        .map(|file| fs::read_to_string(root.join(file)).unwrap())
        .collect::<String>();
    let entries = saved
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert!(entries
        .iter()
        .all(|entry| entry["subtype"] != "compact_boundary"));
    let notices = entries
        .iter()
        .filter(|e| e["subtype"] == "local_command" && e["line"] == "/compact")
        .collect::<Vec<_>>();
    assert_eq!(notices.len(), 1);
    assert_eq!(
        notices[0]["result"],
        serde_json::json!(["Error: No messages to compact"])
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn context_preserves_conversation_roles_without_local_commands() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\conversation");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Visible answer.");
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("first", "A distinct question."),
        keys("submit", &["Enter"]),
        wait_for("answer", "Visible answer."),
        text("count", "/context"),
        keys("send-count", &["Enter"]),
        wait_for("report", "/context all to expand"),
        text("expand", "/context all"),
        keys("send-expand", &["Enter"]),
        wait_for("expanded", "Memory files · /memory"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &[],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ],
    );
    assert_eq!(cap.exit_code(), 0);
    let requests = mock.finish();
    let history = requests
        .iter()
        .filter(|r| {
            r["path"].str() == "/v1/messages/count_tokens"
                && r["bodyUtf8"].str().contains("A distinct question.")
        })
        .collect::<Vec<_>>();
    assert_eq!(history.len(), 2);
    for r in history {
        let body = r["bodyUtf8"].str();
        assert!(!body.contains("/context"));
        let request: serde_json::Value = serde_json::from_str(body).unwrap();
        let messages = request["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0]["role"], "user");
        assert_eq!(messages[1]["role"], "assistant");
        assert!(messages[1]["content"]
            .to_string()
            .contains("Visible answer."));
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn compact_before_the_first_reopened_prompt_closes_a_killed_action_once() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\killed");
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    let action = root.join("action.sse");
    fs::write(
        &action,
        common::mock::tool_use_script(
            "msg_unfinished",
            "toolu_unfinished",
            "Bash",
            r#"{"command":"mkdir marker","description":"Create a marker directory"}"#,
        ),
    )
    .unwrap();
    let mock = MockProvider::start_with(
        &root,
        &[
            "--queue-events",
            action.to_str().unwrap(),
            "--reply",
            "<summary>Nothing was executed.</summary>",
        ],
    );
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let first = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("request", "First exchange."),
        keys("ask", &["Enter"]),
        wait_for("pending", "Do you want to proceed?"),
        common::shell::terminate("kill before consent"),
    ];
    assert_eq!(
        probe.launch_with(&[], &ws, SIZE, &first, &env).exit_code(),
        1
    );

    // An early kill can trigger classic fallback. Pin the renderer so this also
    // checks the interrupted transcript when a slower host had already disarmed it.
    probe.write_settings(r#"{"tui":"default"}"#);
    let mut second = vec![
        wait_for("restored call", "No result recorded for 1 call"),
        text("compact", "/compact"),
        keys("start", &["Enter"]),
        wait_for("done", "Compacted (ctrl+o to see full summary)"),
        text("after", "After compaction."),
        keys("send", &["Enter"]),
        wait_for("reply", "Nothing was executed."),
    ];
    second.extend(exit_by_ctrl_c_twice());
    assert_eq!(
        probe
            .launch_with(&["--continue"], &ws, SIZE, &second, &env)
            .exit_code(),
        0
    );

    let mut third = vec![
        wait_for("restored answer", "Nothing was executed."),
        text("later", "After restart."),
        keys("send", &["Enter"]),
        wait_for("submitted", "After restart."),
    ];
    third.extend(exit_by_ctrl_c_twice());
    assert_eq!(
        probe
            .launch_with(&["--continue"], &ws, SIZE, &third, &env)
            .exit_code(),
        0
    );
    let received = mock.finish();
    assert_eq!(received.len(), 4);
    let messages = |n: usize| {
        serde_json::from_str::<serde_json::Value>(received[n]["bodyUtf8"].str()).unwrap()
            ["messages"]
            .clone()
    };
    let before = messages(1).to_string();
    assert_eq!(before.matches("toolu_unfinished").count(), 2);
    assert_eq!(before.matches("No response requested.").count(), 1);
    let live = messages(2);
    let resumed = messages(3);
    assert_eq!(
        &live.as_array().unwrap()[..2],
        &resumed.as_array().unwrap()[..2]
    );
    for body in [live, resumed] {
        assert!(body[0]["content"]
            .as_str()
            .unwrap()
            .contains("Summary:\nNothing was executed."));
        assert_eq!(body[1]["content"][0]["text"], "No response requested.");
        let sent = body.to_string();
        assert!(!sent.contains("toolu_unfinished") && !sent.contains("First exchange."));
        assert_eq!(sent.matches("No response requested.").count(), 1);
    }
    assert!(!ws.join("marker").exists());
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn rewind_summarize_from_middle() {
    replay_summary("sum-from-middle", false);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn rewind_failed_helper_keeps_history() {
    replay_summary("sum-from-middle", true);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn rewind_summarize_up_to_middle() {
    replay_summary("sum-upto-middle", false);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn rewind_summarize_up_to_first() {
    replay_summary("sum-upto-first", false);
}

fn replay_summary(id: &str, fail: bool) {
    use common::shell::{keys_apart, sleep, tree};
    use serde_json::Value;
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/context/rewind-summarize-120x40.json"
    ))
    .unwrap();
    let case = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id)
        .unwrap();
    let seed = fixture["seed"].as_array().unwrap();
    let mut probe = Probe::new();
    probe.profile = probe.dir(r"home\profile");
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    let file = ws.join("notes.txt");
    fs::write(&file, "untouched").unwrap();
    let from = id == "sum-from-middle";
    let empty = case["helper"].is_null();
    let mut responses = vec![
        "--respond",
        "reply:ALPHA_REPLY_ONE",
        "--respond",
        "reply:BRAVO_REPLY_TWO",
        "--respond",
        "reply:CHARLIE_REPLY_THREE",
    ];
    let helper;
    if !empty {
        let summary = case["summaryText"].as_str().unwrap();
        helper = if fail {
            "reply:Malformed summary.".to_owned()
        } else {
            format!("reply:<summary>{summary}</summary>")
        };
        responses.extend(["--respond", &helper]);
    }
    responses.extend([
        "--respond",
        "reply:DELTA_REPLY_FOUR",
        "--respond",
        "reply:ECHO_REPLY",
    ]);
    let mock = MockProvider::start_with(&probe.dir("mock"), &responses);
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        (
            "ANTHROPIC_MODEL",
            case["model"].as_str().unwrap().to_owned(),
        ),
    ];
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    for i in [2, 4, 6] {
        let prompt = seed[if i == 2 { 0 } else { i - 1 }]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_str()
            .unwrap();
        let reply = seed[i][1].as_str().unwrap();
        steps.extend([
            text(prompt, prompt),
            keys("send", &["Enter"]),
            wait_for(reply, reply),
        ]);
    }
    steps.extend([
        text("draft", "DRAFT_IN_COMPOSER"),
        keys_apart("clear", &["Esc", "Esc"], 120),
        keys_apart("rewind", &["Esc", "Esc"], 120),
        wait_for("picker", "(current)"),
        keys("select", &vec!["Up"; case["up"].as_u64().unwrap() as usize]),
        wait_for(
            "selected",
            if empty {
                "❯ ALPHA_PROMPT_ONE"
            } else {
                "❯ BRAVO_PROMPT_TWO"
            },
        ),
        keys("confirm", &["Enter"]),
        wait_for("choices", "Restore conversation"),
    ]);
    for _ in 0..case["down"].as_u64().unwrap() {
        // An Enter read with Down predates the frame of the context field.
        steps.push(if fail {
            common::shell::raw("down", "\x1b[B\r")
        } else {
            keys("down", &["Down"])
        });
    }
    steps.extend([
        wait_for(
            "focus",
            if from {
                "from here: add context"
            } else {
                "up to here: add context"
            },
        ),
        text("context", case["context"].as_str().unwrap()),
        wait_for("typed", case["context"].as_str().unwrap()),
        keys("submit", &["Enter"]),
    ]);
    if fail {
        steps.extend([
            wait_for("failed", "No usable summary returned"),
            keys("close", &["Esc"]),
        ]);
    } else if empty {
        steps.extend([
            wait_for("error", "Nothing to summarize before"),
            keys("close", &["Esc"]),
            sleep("done", 200),
        ]);
    } else {
        steps.push(wait_for("done", "Summarized conversation"));
    }
    steps.push(keys("erase", &["Ctrl+U"]));
    steps.extend([
        text("delta", "DELTA_AFTER_SUM"),
        keys("send", &["Enter"]),
        wait_for("delta reply", "DELTA_REPLY_FOUR"),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let first = probe.launch_with(&[], &ws, SIZE, &steps, &env);
    assert_eq!(first.exit_code(), 0);
    let root = probe.profile.join("projects");
    let journal = root.join(
        tree(&root)
            .into_iter()
            .find(|s| s.ends_with(".jsonl"))
            .unwrap(),
    );
    let saved = fs::read_to_string(&journal).unwrap();
    assert!(!saved.contains("Malformed summary."));
    let boundaries: Vec<Value> = saved
        .lines()
        .map(|s| serde_json::from_str::<Value>(s).unwrap())
        .filter(|r| r["subtype"] == "compact_boundary")
        .collect();
    assert_eq!(boundaries.len(), usize::from(!fail && !empty));
    if let Some(boundary) = boundaries.first() {
        let chain: Vec<Value> = saved
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|record| record["uuid"].is_string())
            .take_while(|record| record["uuid"] != boundary["uuid"])
            .collect();
        let bravo = chain
            .iter()
            .find(|record| record["message"]["content"] == "BRAVO_PROMPT_TWO")
            .unwrap();
        assert_eq!(boundary["parentUuid"], chain.last().unwrap()["uuid"]);
        assert_eq!(boundary["rewind"]["cutUuid"], bravo["uuid"]);
        assert_eq!(boundary["compactMetadata"]["trigger"], "manual");
        assert!(boundary.get("trigger").is_none());
        assert_eq!(boundary["rewind"]["context"], case["context"]);
        assert_eq!(boundary["rewind"]["before"], !from);
        assert_eq!(boundary["rewind"]["count"], if from { 6 } else { 13 });
        // As in compact-120x40.json, the bundled prose is Ryuzi's own (ADR 0026).
        let summary = case["summaryText"].as_str().unwrap();
        let path = journal.to_str().unwrap().replace('/', "\\");
        assert_eq!(
            boundary["summary"],
            format!(
                "Earlier turns were condensed to make room for the rest of this Session.\n\n\
                 <system-reminder><tools-used-before-summary></tools-used-before-summary></system-reminder>\n\n\
                 Summary:\n{summary}\n\nFull transcript: {path}\n\n\
                 Continue the work without recapping."
            )
        );
    }
    assert_eq!(
        saved.contains(case["context"].as_str().unwrap()),
        !fail && !empty
    );
    let mut steps = vec![
        wait_for("resume", "DELTA_REPLY_FOUR"),
        text("echo", "ECHO_RESUME_PROBE"),
        keys("send", &["Enter"]),
        wait_for("reply", "ECHO_REPLY"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let second = probe.launch_with(
        &["--resume", journal.file_stem().unwrap().to_str().unwrap()],
        &ws,
        SIZE,
        &steps,
        &env,
    );
    assert_eq!(second.exit_code(), 0);
    assert_eq!(fs::read_to_string(file).unwrap(), "untouched");
    let rows = |screen: &common::json::Json| {
        (0..SIZE.1)
            .map(|i| row(screen, i).replace('\u{a0}', " "))
            .filter(|r| !r.trim().is_empty() && !r.contains(" ago)"))
            .collect::<Vec<_>>()
    };
    for label in ["focus", "typed", "error"] {
        if label == "error" && !empty {
            continue;
        }
        let actual = rows(first.screen(label));
        let expected = case[label].as_array().unwrap();
        assert_eq!(&actual[actual.len() - expected.len()..], expected);
    }
    if !fail {
        let done = rows(first.screen("done"));
        assert!(
            done.iter()
                .any(|row| row.trim() == case["hint"].as_str().unwrap()),
            "{done:?}"
        );
        assert_eq!(
            done.iter()
                .rev()
                .find(|r| r.starts_with('❯'))
                .unwrap()
                .trim_end(),
            case["composer"].as_str().unwrap()
        );
        for line in case["transcript"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|line| line.as_str().unwrap().contains("Summarized"))
        {
            assert!(done.iter().any(|r| r == line), "{line}: {done:?}");
        }
        // fixtures/context/rewind-summarize-120x40.json normalizes screens to nonblank
        // panel rows and selected transcript rows in order, NBSP as space, age and elapsed
        // rows omitted; row 35's timed launch effort notice is not among them.
        let reopened = rows(&common::shell::without_effort_notice(
            second.screen("resume"),
            "◐ medium · /effort",
        ));
        // The fixture excludes the three header rows, completion times, the
        // wrapped saved-transcript path and the composer.
        let mut actual = Vec::new();
        let mut path = String::new();
        for line in reopened.iter().skip(3).take_while(|r| !r.starts_with("──")) {
            if line.starts_with("✻ Worked for ") {
                continue;
            }
            if line.starts_with("  Earlier messages are saved in ") || !path.is_empty() {
                path.push_str(line.trim_start());
                if path.ends_with(".jsonl") {
                    path.clear();
                }
                continue;
            }
            actual.push(line.clone());
        }
        assert!(path.is_empty());
        assert_eq!(
            actual,
            *case["transcript"].as_array().unwrap(),
            "{reopened:?}"
        );
    }
    let mut expected = [2, 4, 6].map(|n| seed[..n].to_vec()).to_vec();
    if !empty {
        // rewind-summarize-120x40.json records placement, ADRs 0025 and 0026 govern wording.
        let mut helper = case["helper"].as_array().unwrap().clone();
        let instructions = &mut helper.last_mut().unwrap()[1];
        assert_eq!(instructions, "{instructions}");
        let scope = if from {
            "Condense the recent part of the conversation for the next turn: the messages after \
             the earlier context. The earlier context stays as it is and needs no summary."
        } else {
            "Condense this earlier part of the conversation for the next turn. The messages \
             after it are kept and will follow your summary."
        };
        let context = case["context"].as_str().unwrap();
        *instructions = Value::String(format!(
            "{scope} Preserve decisions, constraints, completed work and open requests. Do not call tools.\n\
             Additional instructions:\n{context}\nReturn a concise <summary>...</summary> section."
        ));
        expected.push(helper);
    }
    if fail {
        let mut next = seed.clone();
        next.push(serde_json::json!(["user", "DELTA_AFTER_SUM"]));
        expected.push(next.clone());
        next.extend([
            serde_json::json!(["assistant", "DELTA_REPLY_FOUR"]),
            serde_json::json!(["user", "ECHO_RESUME_PROBE"]),
        ]);
        expected.push(next);
    } else {
        expected.extend(["next", "resume"].map(|k| case[k].as_array().unwrap().clone()));
    }
    let received = mock.finish();
    assert_eq!(received.len(), expected.len());
    for (request, want) in received.iter().zip(expected) {
        let body: Value = serde_json::from_str(request["bodyUtf8"].str()).unwrap();
        assert_eq!(body["model"], case["model"]);
        let actual = body["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| {
                let mut parts = vec![m["role"].clone()];
                let blocks = match &m["content"] {
                    Value::String(s) if s.is_empty() => vec![],
                    Value::String(s) => vec![s.as_str()],
                    Value::Array(a) => a.iter().map(|b| b["text"].as_str().unwrap()).collect(),
                    _ => panic!(),
                };
                for block in blocks {
                    parts.push(Value::String(if block.starts_with("# Environment") {
                        "{environment}".into()
                    } else if block.starts_with("The following deferred tools are now available") {
                        "{deferred}".into()
                    } else if block.starts_with("<system-reminder>") {
                        "{reminder}".into()
                    } else if boundaries.first().is_some_and(|b| b["summary"] == block) {
                        "{summaryMessage}".into()
                    } else {
                        block.into()
                    }));
                }
                Value::Array(parts)
            })
            .collect::<Vec<_>>();
        assert_eq!(actual, want);
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn automatic_compaction_precedes_the_next_shell_request() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/context/auto-compact-print.json"
    ))
    .unwrap();
    for case in fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| case["mode"] == "tty")
    {
        automatic_compaction_shell_case(case);
    }
}

fn automatic_compaction_shell_case(case: &serde_json::Value) {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(&case["settings"].to_string());
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "reply:Reply one.",
            "--respond",
            "reply:Reply two.",
            "--respond",
            "reply:<summary>SUMMARY_MARKER</summary>",
            "--respond",
            "reply:Reply four.",
        ],
    );
    let mut env = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        (
            "ANTHROPIC_MODEL",
            case["requests"][0]["model"].as_str().unwrap().to_owned(),
        ),
    ];
    for (key, value) in case["env"].as_object().unwrap() {
        let key = match key.as_str() {
            "CLAUDE_CODE_AUTO_COMPACT_WINDOW" => "RYUZI_AUTO_COMPACT_WINDOW",
            "CLAUDE_CODE_MAX_CONTEXT_TOKENS" => "RYUZI_MAX_CONTEXT_TOKENS",
            "CLAUDE_AUTOCOMPACT_PCT_OVERRIDE" => "RYUZI_AUTOCOMPACT_PCT_OVERRIDE",
            "DISABLE_AUTO_COMPACT" => "DISABLE_AUTO_COMPACT",
            "DISABLE_COMPACT" => "DISABLE_COMPACT",
            other => panic!("unknown recorded variable {other}"),
        };
        env.push((key, value.as_str().unwrap().to_owned()));
    }
    let compacted = case["requests"]
        .as_array()
        .unwrap()
        .iter()
        .any(|request| request["kind"] == "summary");
    let prompt = "alpha ".repeat(case["promptRepeat"].as_u64().unwrap() as usize);
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("first", "One."),
        keys("send1", &["Enter"]),
        wait_for("one", "Reply one."),
        text("second", "Two."),
        keys("send2", &["Enter"]),
        wait_for("two", "Reply two."),
        common::shell::paste("third", &prompt),
        keys("send3", &["Enter"]),
        // The last reply: the exit is pressed once no Turn runs, whose Ctrl+C only stops it.
        wait_for(
            "last",
            if compacted {
                "Reply four."
            } else {
                "SUMMARY_MARKER"
            },
        ),
    ];
    steps.extend(common::shell::exit_when_idle());
    assert_eq!(
        probe.launch_with(&[], &ws, SIZE, &steps, &env).exit_code(),
        0
    );
    let received = mock.finish();
    let observed: Vec<_> = received
        .iter()
        .map(|request| {
            let body: serde_json::Value = serde_json::from_str(request["bodyUtf8"].str()).unwrap();
            let messages = body["messages"].as_array().unwrap();
            let last = messages.last().unwrap()["content"].to_string();
            let kind = if last.contains("Return a concise <summary>") {
                "summary"
            } else {
                "main"
            };
            (
                kind,
                messages[0]["content"]
                    .to_string()
                    .contains("SUMMARY_MARKER"),
                messages
                    .iter()
                    .any(|message| message["content"].to_string().contains("alpha alpha alpha")),
            )
        })
        .collect();
    let expected: Vec<_> = case["requests"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|request| request["kind"] != "title")
        .map(|request| {
            (
                request["kind"].as_str().unwrap(),
                request["startsWithSummary"].as_bool().unwrap(),
                request["includesPrompt"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(observed, expected, "{}", case["name"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn compact_after_read_restores_the_attachment_on_resume() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let file = ws.join("notes.txt");
    fs::write(&file, "TOOL-CONTENT").unwrap();
    let input = serde_json::json!({"file_path": file}).to_string();
    let scripts = [
        common::mock::text_script("early", "EARLY-REPLY"),
        common::mock::tool_use_script("read", "toolu_read", "Read", &input),
        common::mock::text_script("done", "TOOL-DONE"),
        common::mock::text_script("summary", "<summary>SUMMARY-MARKER</summary>"),
        common::mock::text_script("after", "AFTER-DONE"),
        common::mock::text_script("resume", "RESUME-DONE"),
    ];
    let paths: Vec<_> = scripts
        .iter()
        .enumerate()
        .map(|(i, script)| {
            let path = probe.dir("mock").join(format!("compact-{i}.sse"));
            fs::write(&path, script).unwrap();
            path
        })
        .collect();
    let queue: Vec<_> = paths
        .iter()
        .flat_map(|path| ["--queue-events", path.to_str().unwrap()])
        .collect();
    let mock = MockProvider::start_with(&probe.dir("mock"), &queue);
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("first", "EARLY-PROMPT"),
        keys("send1", &["Enter"]),
        wait_for("early", "EARLY-REPLY"),
        text("second", "Read notes.txt."),
        keys("send2", &["Enter"]),
        wait_for("done", "TOOL-DONE"),
        text("compact", "/compact"),
        keys("summarize", &["Enter"]),
        wait_for("compacted", "Compacted (ctrl+o to see full summary)"),
        text("third", "After compact."),
        keys("send3", &["Enter"]),
        wait_for("after", "AFTER-DONE"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    assert_eq!(
        probe.launch_with(&[], &ws, SIZE, &steps, &env).exit_code(),
        0
    );
    let mut steps = vec![
        wait_for("restored", "AFTER-DONE"),
        text("next", "After reopen."),
        keys("send", &["Enter"]),
        wait_for("resume", "RESUME-DONE"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    assert_eq!(
        probe
            .launch_with(&["--continue"], &ws, SIZE, &steps, &env)
            .exit_code(),
        0
    );
    let received = mock.finish();
    let bodies: Vec<serde_json::Value> = received
        .iter()
        .map(|r| serde_json::from_str(r["bodyUtf8"].str()).unwrap())
        .collect();
    assert_eq!(bodies.len(), 6);
    let summary = bodies[3]["messages"].to_string();
    assert!(summary.contains("EARLY-REPLY"));
    assert!(summary.contains("TOOL-CONTENT"));
    let summary_blocks: Vec<_> = bodies[3]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|message| message["content"].as_array())
        .flatten()
        .collect();
    assert!(summary_blocks
        .iter()
        .any(|block| block["type"] == "tool_use"
            && block["id"] == "toolu_read"
            && block["name"] == "Read"));
    assert!(summary_blocks
        .iter()
        .any(|block| block["type"] == "tool_result"
            && block["tool_use_id"] == "toolu_read"
            && block["content"].to_string().contains("TOOL-CONTENT")));
    assert!(
        !summary.contains("TOOL-DONE"),
        "preserved reply is outside summary input"
    );
    for body in &bodies[4..] {
        let messages = body["messages"].as_array().unwrap();
        let request = body["messages"].to_string();
        assert!(messages[0]["content"]
            .to_string()
            .contains("SUMMARY-MARKER"));
        assert_eq!(messages[1]["role"], "assistant");
        assert!(messages[1]["content"].to_string().contains("TOOL-DONE"));
        // followup/manual-tool request 8: the Read call in a user message of its own.
        assert_eq!(messages[2]["role"], "user");
        let call = messages[2]["content"].to_string();
        assert!(
            call.contains("The Read tool was called with this input:")
                && call.contains("notes.txt")
                && !call.contains("TOOL-CONTENT"),
            "restored call: {call}"
        );
        let blocks: Vec<_> = messages
            .iter()
            .filter(|message| message["role"] == "user")
            .filter_map(|message| message["content"].as_array())
            .flatten()
            .collect();
        assert!(
            blocks.iter().any(|block| block["type"] == "text"
                && block["text"]
                    .as_str()
                    .is_some_and(|text| text.contains("<system-reminder>")
                        && text.contains("The Read tool returned:")
                        && text.contains("TOOL-CONTENT"))),
            "restored attachment"
        );
        assert!(!request.contains("toolu_read"));
    }
}

/// auto-compact-screen-120x40.json: after a compaction that a prompt starts, one between the
/// rounds of a Turn and one whose summary is refused, each renderer shows the recorded rows.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_automatic_compaction_leaves_the_recorded_screen() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/context/auto-compact-screen-120x40.json"
    ))
    .unwrap();
    let launches = fixture["launches"].as_array().unwrap();
    assert_eq!(launches.len(), 12);
    let failed: Vec<_> = launches
        .iter()
        .filter(|launch| std::panic::catch_unwind(|| automatic_screen_case(launch)).is_err())
        .map(|launch| launch["name"].as_str().unwrap())
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}

fn automatic_screen_case(launch: &serde_json::Value) {
    use common::shell::{sleep, wait_gone};
    let name = launch["name"].as_str().unwrap();
    let (renderer, kind) = name.split_once('-').unwrap();
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    let mut settings = launch["userSettings"].clone();
    settings.as_object_mut().unwrap().remove("theme");
    probe.write_settings(&settings.to_string());
    let read = |n: usize| {
        let file = ws.join(format!("notes{n}.txt"));
        fs::write(&file, format!("TOOL-CONTENT-{n}\n")).unwrap();
        let input = serde_json::json!({ "file_path": file }).to_string();
        common::mock::tool_use_script("read", &format!("toolu_{n}"), "Read", &input)
    };
    let reply = |text| common::mock::text_script("reply", text);
    // The reported usage fills the window that the settings choose. The recording's 190000 tokens
    // already start a summary there; Ryuzi's starts at the window itself.
    let full = |script: String| {
        let filled = script.replace(r#""input_tokens":12"#, r#""input_tokens":200000"#);
        assert_ne!(filled, script);
        filled
    };
    let summary = || reply("<summary>SUMMARY-ONE</summary>");
    let [one, two, third, fourth] = [
        ("one", "First prompt.", "Reply one."),
        ("two", "Second prompt.", "Reply two."),
        ("third", "Third prompt.", "Reply three."),
        ("fourth", "Fourth prompt.", "Reply four."),
    ];
    let (scripts, typed) = match kind {
        "turns" => (
            vec![
                reply("Reply one."),
                full(reply("Reply two.")),
                summary(),
                reply("Reply three."),
                reply("Reply four."),
            ],
            vec![one, two, third, fourth],
        ),
        "tool" => (
            vec![
                reply("Reply one."),
                full(read(1)),
                summary(),
                reply("Reply two."),
                reply("Reply three."),
            ],
            vec![one, ("two", "Read notes1.txt.", "Reply two."), third],
        ),
        "rounds" => (
            vec![
                reply("Reply one."),
                read(1),
                full(read(2)),
                summary(),
                reply("Reply two."),
                reply("Reply three."),
            ],
            vec![one, ("two", "Read both files.", "Reply two."), third],
        ),
        "failed" => {
            let refused = std::iter::repeat_n("@status 400\n\n".to_owned(), 8);
            let mut scripts = vec![reply("Reply one."), full(reply("Reply two."))];
            scripts.extend(refused);
            scripts.push(reply("Reply three."));
            (scripts, vec![one, two, third])
        }
        other => panic!("unknown case {other}"),
    };
    let paths: Vec<String> = scripts
        .iter()
        .enumerate()
        .map(|(i, script)| {
            let path = probe.dir("mock").join(format!("automatic-{i}.sse"));
            fs::write(&path, script).unwrap();
            path.display().to_string()
        })
        .collect();
    let queue: Vec<&str> = paths
        .iter()
        .flat_map(|path| ["--queue-events", path.as_str()])
        .collect();
    let mock = MockProvider::start_with(&probe.dir("mock"), &queue);
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    for (label, line, until) in &typed {
        steps.extend([
            text(&format!("type-{label}"), line),
            keys(&format!("send-{label}"), &["Enter"]),
            wait_for(&format!("end-{label}"), until),
            wait_gone(&format!("idle-{label}"), "esc to interrupt"),
            sleep(label, 500),
        ]);
    }
    steps.extend(exit_by_ctrl_c_twice());
    let args: &[&str] = match renderer {
        "reader" => &["--ax-screen-reader"],
        _ => &[],
    };
    let cap = probe.launch_with(args, &ws, SIZE, &steps, &env);
    assert_eq!(cap.exit_code(), 0, "{name}");
    let requests = mock.finish();
    assert_eq!(requests.len(), scripts.len(), "{name}");

    let journal = common::shell::tree(&probe.profile.join("projects"))
        .into_iter()
        .find(|file| file.ends_with(".jsonl"))
        .unwrap();
    for (label, ..) in typed {
        let snapshot = launch["snapshots"]
            .as_array()
            .unwrap()
            .iter()
            .find(|snapshot| snapshot["label"] == label);
        let Some(snapshot) = snapshot else {
            assert_eq!((kind, label), ("failed", "one"));
            continue;
        };
        let mut want = vec![String::new(); SIZE.1];
        for (at, line) in snapshot["rows"].as_object().unwrap() {
            let line = line.as_str().unwrap();
            want[at.parse::<usize>().unwrap()] = match line.strip_prefix("claude: ") {
                Some(said) => format!("ryuzi: {said}"),
                None => line.to_owned(),
            };
        }
        // The reference names a file it attaches again under the reads. Ryuzi attaches none
        // between rounds and draws no such row.
        want.retain(|line| line.trim_start_matches("  ⎿ \u{a0}") != "Read notes1.txt (1 line)");
        let shown = (0..SIZE.1).map(|i| row(cap.screen(label), i)).collect();
        let shown = conversation(shown, &journal.replace('/', "\\"));
        let want = conversation(want, "{transcriptPathRest}");
        assert_eq!(shown, want, "{name} {label}");
    }
}

/// The rows between the header and the composer without the blank ones at the end. The saved-file
/// line, which wraps with its path's length, is one row; its path ends in `journal`. A completion
/// row's verb, seconds and clock are the run's own.
fn conversation(rows: Vec<String>, journal: &str) -> Vec<String> {
    let header = rows.iter().position(|line| line.ends_with(r"\ws")).unwrap();
    let mut rows = rows
        .into_iter()
        .skip(header + 1)
        .take_while(|line| !line.starts_with("───") && line != "manual mode on");
    let words = "Earlier messages are saved in ";
    let mut out: Vec<String> = Vec::new();
    while let Some(line) = rows.next() {
        if line.trim_start().starts_with(words) {
            let mut path = line;
            while !path.ends_with(journal) {
                path.push_str(rows.next().expect("the rest of the path").trim_start());
            }
            out.push(words.to_owned());
        } else if line.contains(" for ") && line.contains(" · done ") {
            out.push("{completion}".to_owned());
        } else {
            // The launch's effort notice stands over the fullscreen composer for a time.
            let line = line.trim_end_matches("◐ medium · /effort").trim_end();
            out.push(line.to_owned());
        }
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// compact-detail-120x40.json: Ctrl+O after a compaction shows the summary under its label where
/// the recording has it, with the Turns that each renderer keeps, and Ctrl+O again leaves the
/// screen as it was.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_detailed_transcript_shows_a_compacted_conversation_as_recorded() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/context/compact-detail-120x40.json"
    ))
    .unwrap();
    let launches = fixture["launches"].as_array().unwrap();
    assert_eq!(launches.len(), 14);
    let failed: Vec<_> = launches
        .iter()
        .filter(|launch| std::panic::catch_unwind(|| detailed_case(launch)).is_err())
        .map(|launch| launch["name"].as_str().unwrap())
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}

const DETAILED: &str = "Showing detailed transcript";
const LABEL: &str = "● Compact summary";

fn detailed_case(recorded: &serde_json::Value) {
    use common::shell::{sleep, tree, wait_gone};
    let name = recorded["name"].as_str().unwrap();
    let classic = recorded["renderer"] == "classic";
    let coloured = name.ends_with("-colours");
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(&recorded["userSettings"].to_string());
    let mock = replying(&probe, &ws, &recorded["replies"]);
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ("COLORTERM", "truecolor".to_owned()),
    ];
    let launch = |argv: &[&str], steps: &[common::shell::Step]| {
        let unset: &[&str] = if coloured { &["NO_COLOR"] } else { &[] };
        let capture = probe.launch_unsetting(argv, &ws, SIZE, steps, (&env, unset));
        assert_eq!(capture.exit_code(), 0, "{name} {argv:?}");
        capture
    };
    let snapshots = recorded["snapshots"].as_array().unwrap();
    let labels: Vec<&str> = snapshots
        .iter()
        .map(|snapshot| snapshot["label"].as_str().unwrap())
        .collect();
    // The snapshot of the short screen that Ctrl+O leaves; the coloured launches have none.
    let before = match labels[0] {
        "detail" => "before",
        label => label,
    };

    let mut argv: &[&str] = &[];
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    let (mut prompts, mut compactions) = (0, 0);
    for (i, line) in recorded["lines"].as_array().unwrap().iter().enumerate() {
        let line = line.as_str().unwrap();
        let end = format!("end-{i}");
        if line == "{reopen}" {
            steps.extend(exit_by_ctrl_c_twice());
            launch(&[], &steps);
            argv = &["--continue"];
            steps = vec![wait_for(&end, "Reply three.")];
            continue;
        }
        if line == "{escape}" {
            steps.extend([keys("escape", &["Esc"]), wait_for(&end, "Interrupted")]);
            continue;
        }
        steps.push(text(&format!("type-{i}"), line));
        steps.push(keys(&format!("send-{i}"), &["Enter"]));
        if line == "Read notes.txt." {
            // The next reply is held: Escape follows.
            steps.push(wait_for(&end, "Reading "));
            steps.push(sleep(&format!("read-{i}"), 500));
            continue;
        }
        if line != "/compact" {
            let reply = ["one", "two", "three", "four"][prompts];
            prompts += 1;
            steps.push(wait_for(&end, &format!("Reply {reply}.")));
        } else if compactions == 0 {
            compactions += 1;
            steps.push(wait_for(&end, "Compacted (ctrl+o to see full summary)"));
        } else {
            // The first result is on the screen until the second summary has come.
            steps.push(wait_gone(&format!("sent-{i}"), "❯ /compact  <optional"));
            steps.push(sleep(&format!("asked-{i}"), 500));
            steps.push(wait_gone(&end, "Compacting conversation"));
        }
        steps.push(wait_gone(&format!("idle-{i}"), "esc to interrupt"));
    }
    steps.extend([
        sleep(before, 500),
        keys("open", &["Ctrl+O"]),
        wait_for("opened", DETAILED),
        sleep("detail", 500),
    ]);
    for up in ["up1", "up2", "up3"].iter().filter(|_| !classic) {
        steps.extend([keys(&format!("key-{up}"), &["PageUp"]), sleep(up, 500)]);
    }
    steps.extend([
        keys("key-all", &["Ctrl+E"]),
        sleep("all", 500),
        keys("close", &["Ctrl+O"]),
        wait_gone("closed", DETAILED),
        sleep("back", 500),
    ]);
    if labels.last() == Some(&"third") {
        steps.extend([
            text("type-third", "Third prompt."),
            keys("send-third", &["Enter"]),
            wait_for("end-third", "Reply three."),
            wait_gone("idle-third", "esc to interrupt"),
            sleep("third", 500),
        ]);
    }
    steps.extend(exit_by_ctrl_c_twice());
    let cap = launch(argv, &steps);
    mock.finish();
    let journal = tree(&probe.profile.join("projects"))
        .into_iter()
        .find(|file| file.ends_with(".jsonl"))
        .unwrap()
        .replace('/', "\\");

    // What Ctrl+O sent to the scrollback stands above the screen it left.
    let recorded_rows = |label: &str| {
        let snapshot = snapshots.iter().find(|s| s["label"] == label).unwrap();
        let mut rows: Vec<String> = match (label, snapshot["scrolledOff"].as_array()) {
            ("detail", Some(lines)) => lines
                .iter()
                .map(|line| line.as_str().unwrap().to_owned())
                .collect(),
            _ => Vec::new(),
        };
        let above = rows.len();
        rows.resize(above + SIZE.1, String::new());
        for (at, line) in snapshot["rows"].as_object().unwrap() {
            let line = line.as_str().unwrap().replace("{assistantName}", PRODUCT);
            rows[above + at.parse::<usize>().unwrap()] = line;
        }
        rows
    };
    let shown_rows = |label: &str| {
        let mut rows: Vec<String> = Vec::new();
        if label == "detail" {
            for step in ["open", "opened", "detail"] {
                rows.extend(cap.scrolled(step));
            }
        }
        rows.extend((0..SIZE.1).map(|i| row(cap.screen(label), i)));
        rows
    };
    let footer = |rows: &[String]| {
        let footer = rows.iter().rfind(|row| row.contains(DETAILED)).cloned();
        footer.unwrap_or_else(|| panic!("{name}: no footer: {rows:#?}"))
    };

    // The fullscreen footer names only the keys that Ryuzi has, in every detailed transcript.
    let same_footer = |shown: String, want: String| match classic {
        true => assert_eq!(shown, want, "{name}"),
        false => {
            assert_eq!(shown, format!("  {DETAILED} · ctrl+o to toggle"), "{name}");
            assert!(want.starts_with(&shown), "{name}: {want}");
        }
    };

    // The whole detailed transcript.
    let (mut want, mut shown) = (recorded_rows("detail"), shown_rows("detail"));
    if coloured {
        // One screen was recorded, whose rows above the first prompt are scrolled off.
        for rows in [&mut want, &mut shown] {
            let first = rows.iter().position(|row| row == "❯ First prompt.");
            rows.drain(..first.unwrap_or(0));
        }
    } else if !classic {
        for up in ["up1", "up2", "all"] {
            want = merged(recorded_rows(up), want);
        }
        for up in ["up1", "up2", "up3"] {
            shown = merged(shown_rows(up), shown);
        }
    }
    same_footer(footer(&shown), footer(&want));
    let (shown, want) = (detailed_rows(shown), detailed_rows(want));
    assert!(want.iter().any(|row| row == LABEL), "{name}: {want:#?}");
    assert_eq!(shown, want, "{name} detail");
    if coloured {
        assert_label_styles(cap.screen("detail"), &snapshots[0], name);
        return;
    }

    let (shown, want) = (shown_rows("all"), recorded_rows("all"));
    same_footer(footer(&shown), footer(&want));
    for label in labels {
        if label != before && !matches!(label, "back" | "third") {
            continue;
        }
        assert_eq!(
            conversation(shown_rows(label), &journal),
            conversation(recorded_rows(label), "{transcriptPathRest}"),
            "{name} {label}"
        );
    }
    // Neither Ctrl+E nor the way back sends a row to the scrollback.
    for step in ["key-all", "all", "close", "closed", "back"] {
        let scrolled = cap.scrolled(step);
        assert!(scrolled.is_empty(), "{name} {step}: {scrolled:#?}");
    }
}

/// The label's row on `screen` and the one under it have the styles of the recorded `snapshot`.
fn assert_label_styles(screen: &common::json::Json, snapshot: &serde_json::Value, name: &str) {
    let recorded = |at: usize| {
        snapshot["rows"][at.to_string()]
            .as_str()
            .unwrap_or_default()
    };
    let from = (0..SIZE.1).find(|&at| recorded(at) == LABEL).unwrap();
    let at = (0..SIZE.1).find(|&at| row(screen, at) == LABEL).unwrap();
    for offset in [0, 1] {
        let mut want = vec![String::new(); SIZE.0];
        let runs = &snapshot["styles"][(from + offset).to_string()];
        for run in runs.as_array().unwrap() {
            let [start, end] = [0, 1].map(|i| run[i].as_u64().unwrap() as usize);
            // A blank cell's style does not show.
            for (cell, shown) in recorded(from + offset).chars().enumerate() {
                if (start..end).contains(&cell) && !shown.is_whitespace() {
                    want[cell] = run[2].as_str().unwrap().to_owned();
                }
            }
        }
        let shown = common::shell::cell_styles(screen, at + offset);
        assert_eq!(shown, want, "{name} +{offset}");
    }
}

/// The rows of two screens of one transcript, the lower one's from where the upper one ends. The
/// composer's rule, the blank row over it and what is under it are the lower one's. The top row of
/// the lower one can be blank where the recording cut a command from its result.
fn merged(upper: Vec<String>, lower: Vec<String>) -> Vec<String> {
    let mut rows: Vec<String> = upper
        .into_iter()
        .take_while(|row| !row.starts_with("───"))
        .collect();
    assert_eq!(rows.pop().as_deref(), Some(""));
    let lower = &lower[usize::from(lower[0].is_empty())..];
    let shared = (1..=rows.len().min(lower.len()))
        .rev()
        .find(|n| rows[rows.len() - n..] == lower[..*n]);
    let shared = shared.unwrap_or_else(|| panic!("no shared rows: {rows:#?} {lower:#?}"));
    rows.extend_from_slice(&lower[shared..]);
    rows
}

/// The entries of a detailed transcript, from under the header to the composer's rule. Of a
/// summary only the rows from its heading to the end of the scripted text stay, since Ryuzi's own
/// prose stands round them; what is the run's own, such as a time or a path, is one word.
fn detailed_rows(rows: Vec<String>) -> Vec<String> {
    let header = rows.iter().rposition(|row| row.ends_with(r"~\ws"));
    let mut rows = rows
        .into_iter()
        .skip(header.map_or(0, |at| at + 1))
        .take_while(|row| !row.starts_with("───"))
        .peekable();
    let mut out: Vec<String> = Vec::new();
    while let Some(row) = rows.next() {
        if row == LABEL {
            out.push(row);
            // Every row of the summary is five cells in, the first one behind its mark.
            let first = rows.next().unwrap();
            let first = first.strip_prefix("  ⎿ \u{a0}").expect("the mark");
            let mut summary = vec![first.to_owned()];
            let inside = |row: &String| {
                row.is_empty() || row.starts_with("     ") && !row.ends_with("claude-opus-5-5")
            };
            while let Some(row) = rows.next_if(inside) {
                summary.push(row.get(5..).unwrap_or_default().to_owned());
            }
            let blank = summary.iter().rev().take_while(|row| row.is_empty());
            let blank = blank.count();
            let from = summary.iter().position(|row| row == "Summary:");
            // Ryuzi's own prose may go on behind the text, on its last row.
            let ends = |row: &&String| {
                ["SUMMARY-END", "SUMMARY-ONE", "SUMMARY-TWO"].contains(&row.as_str())
            };
            let to = summary.iter().position(|row| ends(&row));
            let (Some(from), Some(to)) = (from, to) else {
                panic!("not the scripted summary: {summary:#?}");
            };
            out.extend_from_slice(&summary[from..=to]);
            out.extend(std::iter::repeat_n(String::new(), blank));
        } else if row
            .trim_start()
            .starts_with("Earlier messages are saved in")
        {
            out.push("{saved}".to_owned());
            while rows.next_if(|row| !row.is_empty()).is_some() {}
        } else if row.starts_with("     ") && row.ends_with("claude-opus-5-5") {
            out.push("{time}".to_owned());
        } else if row.starts_with("✻ ") && row.contains(" · done ") {
            out.push("{completion}".to_owned());
        } else if let Some((_, file)) = row.rsplit_once(r"\notes") {
            out.push(format!("● Read(notes{file}"));
        } else {
            out.push(row);
        }
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// compact-detail-edges-120x40.json: a compaction between the rounds of a Turn stands above the
/// last round, live and reopened, and the classic renderer sends as many rows of a transcript
/// longer than the screen to the scrollback as recorded, each time Ctrl+O or Ctrl+E changes it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_long_detailed_transcript_scrolls_as_recorded() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/context/compact-detail-edges-120x40.json"
    ))
    .unwrap();
    let launches = fixture["launches"].as_array().unwrap();
    assert_eq!(launches.len(), 6);
    let failed: Vec<_> = launches
        .iter()
        .filter(|launch| std::panic::catch_unwind(|| detailed_edge(launch)).is_err())
        .map(|launch| launch["name"].as_str().unwrap())
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}

fn detailed_edge(recorded: &serde_json::Value) {
    use common::shell::{resize, sleep, wait_gone};
    let name = recorded["name"].as_str().unwrap();
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(&recorded["userSettings"].to_string());
    let mock = replying(&probe, &ws, &recorded["replies"]);
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let replies = recorded["replies"].as_array().unwrap().iter();
    let mut ends = replies
        .map(|reply| reply.as_str().unwrap().lines().last().unwrap())
        .filter(|reply| !reply.starts_with("Read ") && !reply.ends_with("</summary>"));
    let mut send = |label: &str, line: &str| {
        let end = match line {
            "/compact" => "Compacted (ctrl+o to see full summary)",
            _ => ends.next().unwrap(),
        };
        [
            text(&format!("type-{label}"), line),
            keys(&format!("send-{label}"), &["Enter"]),
            wait_for(&format!("end-{label}"), end),
            wait_gone(&format!("idle-{label}"), "esc to interrupt"),
        ]
    };
    let fullscreen = recorded["renderer"] == "fullscreen";
    let compacted = !["classic-long", "classic-many"].contains(&name);
    let mut lines = recorded["lines"].as_array().unwrap().iter();
    for (i, snapshots) in recorded["snapshots"].as_array().unwrap().iter().enumerate() {
        let snapshots = snapshots.as_array().unwrap();
        let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
        if i == 0 {
            let sent = lines.by_ref().map(|line| line.as_str().unwrap());
            for (n, line) in sent
                .take_while(|line| !["{reopen}", "Third prompt."].contains(line))
                .enumerate()
            {
                steps.extend(send(&n.to_string(), line));
            }
        } else {
            steps.push(wait_for("reopened", "Reply two."));
        }
        // The steps that lead to each snapshot: what they send to the scrollback is the snapshot's.
        let mut own: Vec<(&str, Vec<String>)> = Vec::new();
        for (n, snapshot) in snapshots.iter().enumerate() {
            let label = snapshot["label"].as_str().unwrap();
            let (key, seen) = (format!("key-{label}"), format!("seen-{label}"));
            let from = steps.len();
            match label.trim_end_matches(|c: char| c.is_ascii_digit()) {
                _ if n == 0 => {}
                "detail" => steps.extend([keys(&key, &["Ctrl+O"]), wait_for(&seen, DETAILED)]),
                "back" => steps.extend([keys(&key, &["Ctrl+O"]), wait_gone(&seen, DETAILED)]),
                "all" | "fewer" => steps.push(keys(&key, &["Ctrl+E"])),
                "up" => steps.push(keys(&key, &["PageUp"])),
                "resized" => steps.push(resize(&key, 100, 30)),
                "third" => steps.extend(send("third", "Third prompt.")),
                _ => unreachable!("{label}"),
            }
            let names = match (label, steps.len() - from) {
                ("third", _) => ["type-", "send-", "end-", "idle-", ""]
                    .map(|own| format!("{own}third"))
                    .to_vec(),
                (_, 0) => vec![label.to_owned()],
                (_, 1) => vec![key, label.to_owned()],
                _ => vec![key, seen, label.to_owned()],
            };
            own.push((label, names));
            steps.push(sleep(label, 700));
        }
        steps.extend(exit_by_ctrl_c_twice());
        let argv: &[&str] = if i == 0 { &[] } else { &["--continue"] };
        let cap = probe.launch_with(argv, &ws, SIZE, &steps, &env);
        assert_eq!(cap.exit_code(), 0, "{name} {i}");
        let shown = |label: &str| -> Vec<String> {
            let screen = cap.screen(label);
            let rows = screen["rows"].array().len();
            (0..rows).map(|at| row(screen, at)).collect()
        };
        let want = |snapshot: &serde_json::Value| {
            let mut screen = vec![String::new(); SIZE.1];
            for (at, row) in snapshot["rows"].as_object().unwrap() {
                let row = row.as_str().unwrap().replace("{assistantName}", PRODUCT);
                screen[at.parse::<usize>().unwrap()] = row;
            }
            screen
        };

        for ((label, steps), snapshot) in own.iter().zip(snapshots).skip(1) {
            let above: Vec<String> = steps.iter().flat_map(|step| cap.scrolled(step)).collect();
            let recorded_above = snapshot["scrolledOff"].as_array();
            let recorded_above: Vec<String> = recorded_above
                .into_iter()
                .flatten()
                .map(|line| line.as_str().unwrap().to_owned())
                .collect();
            let count = match (name, *label) {
                // The reference counts a Turn's completion row among the thirty messages that the
                // detailed transcript shows at first. Ryuzi does not, and shows five Turns more.
                ("classic-many", "detail") => 2,
                ("classic-many", _) => 0,
                // One blank row, which only the reference's own redraw leaves.
                ("classic-tall", "back4") => 0,
                // The reference's own words round the summary take five rows more.
                _ if compacted && label.starts_with("detail") => {
                    recorded_above.len().saturating_sub(5)
                }
                _ => recorded_above.len(),
            };
            assert_eq!(above.len(), count, "{name} {i} {label}: {above:#?}");
            if name == "classic-many" || label.starts_with("up") {
                continue;
            }

            let (mut rows, mut recorded_rows) = (shown(label), want(snapshot));
            if fullscreen && *label == "detail" {
                let at = |up: &str| own.iter().position(|(label, _)| *label == up).unwrap();
                for up in ["up1", "up2", "up3"] {
                    rows = merged(shown(up), rows);
                    recorded_rows = merged(want(&snapshots[at(up)]), recorded_rows);
                }
            } else {
                rows.splice(..0, above);
                recorded_rows.splice(..0, recorded_above);
            }
            // With the file of the round before the compaction, which only the reference's next
            // request carries, the reference also draws its row.
            let file = "Read notes1.txt (1 line)";
            recorded_rows.retain(|row| row.trim_start_matches("  ⎿ \u{a0}") != file);
            let (rows, recorded_rows) = (detailed_rows(rows), detailed_rows(recorded_rows));
            // A long transcript is compared from where both show it.
            let shared = rows.len().min(recorded_rows.len());
            assert!(shared > 10, "{name} {i} {label}: {rows:#?}");
            if !name.ends_with("-tall") {
                assert_eq!(
                    rows.len(),
                    recorded_rows.len(),
                    "{name} {i} {label}: {rows:#?}"
                );
            }
            assert_eq!(
                rows[rows.len() - shared..],
                recorded_rows[recorded_rows.len() - shared..],
                "{name} {i} {label}"
            );
        }
    }
    mock.finish();
}
