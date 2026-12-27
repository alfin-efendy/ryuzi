//! The terminal title and the progress sequences on a Windows pseudo console, driven through
//! `tools/conpty-capture` and compared with fixtures/terminal/title-and-progress-120x40.json
//! (seam S2): the title at launch, on `/rename` under `terminalTitleFromRename`, its frames while
//! a Turn runs and at exit, none at all under `RYUZI_DISABLE_TERMINAL_TITLE`, and the OSC 9;4
//! strings of each terminal the recording names under `terminalProgressBarEnabled`.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{tool_use_script, MockProvider};
use common::shell::{
    acting, checkpoint, keys, post, quick, sleep, text, wait_for, wait_gone, Capture, Probe, Step,
    COMMAND, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
/// Ryuzi's title glyph in place of the reference's ✳ (ADR 0082).
const GLYPH: &str = "▜";
/// The Turn's title frames, as the reference writes them.
const FRAMES: [char; 2] = ['◐', '◑'];
/// The recording holds each Turn's reply 12000 ms after its request arrives.
const HOLD_MS: u64 = 12_000;
/// A launch whose recording shows nothing that a long Turn would add holds it this long.
const SHORT_HOLD_MS: u64 = 5_000;
/// The time of one Turn frame. Every gap in the recording lies in 945-983 ms. That each frame
/// comes at its time is proved on a clock the test moves (tui/terminal.rs,
/// `the_title_frames_alternate_every_960_ms`); here none may come before it.
const FRAME_MS: i64 = 960;
const REPLY: &str = "TITLE-TURN-DONE";
const RENAMED: &str = "Beta name";
const PROMPT: &str = "Say hi.";

fn fixture() -> Json {
    common::fixture("terminal/title-and-progress-120x40.json")
}

fn launch<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["launches"]
        .array()
        .iter()
        .find(|launch| launch["name"].str() == name)
        .unwrap_or_else(|| panic!("no launch {name}"))
}

/// A recorded title in Ryuzi's words: the product and command names of ADR 0003 and the title
/// glyph of ADR 0082.
fn ours(title: &str) -> String {
    title
        .replace('✳', GLYPH)
        .replace("{productName}", PRODUCT)
        .replace("{command}", COMMAND)
}

fn is_frame(title: &str) -> bool {
    title.starts_with(FRAMES)
}

/// The steps to the composer with `draft` typed. The first title is due 80 ms after the first
/// frame and written after a frame, before the next key is read: once a second key is drawn the
/// launch's titles are out, however slow the machine.
fn opened(draft: &str) -> Vec<Step> {
    let (first, rest) = draft.split_at(1);
    vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("settled", 1500),
        text("first-key", first),
        wait_for("first-drawn", &format!("\u{a0}{first}")),
        text("rest", rest),
        wait_for("start", &format!("\u{a0}{draft}")),
    ]
}

/// The recorded launch `spec` replayed: the composer, `/rename Beta name` when the recording
/// renames, a Turn held `hold_ms` from the spinner on, and Ctrl+C twice.
fn replay(spec: &Json, hold_ms: u64) -> Capture {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(&spec["userSettings"].to_text());
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--reply",
            "ok",
            "--manual-ticks",
            "--target-model",
            "claude-opus-5-5",
            "--respond",
            &format!("reply:{REPLY}"),
        ],
    );
    let mut extra = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let Json::Object(env) = &spec["env"] else {
        panic!("env is an object")
    };
    for (name, value) in env {
        let name: &'static str = match name.as_str() {
            // ADR 0004: the comparator's variable under Ryuzi's name.
            "CLAUDE_CODE_DISABLE_TERMINAL_TITLE" => "RYUZI_DISABLE_TERMINAL_TITLE",
            "TERM_PROGRAM" => "TERM_PROGRAM",
            "TERM_PROGRAM_VERSION" => "TERM_PROGRAM_VERSION",
            "ConEmuANSI" => "ConEmuANSI",
            // The harness's own value stays.
            "WT_SESSION" if value.str() == "{wtSession}" => continue,
            "WT_SESSION" => "WT_SESSION",
            other => panic!("no mapping for {other}"),
        };
        extra.push((name, value.str().to_owned()));
    }
    let steps = spec["steps"].strings();
    let renames = steps.iter().any(|step| step == "rename");
    let rename = format!("/rename {RENAMED}");
    let mut launch = opened(if renames { &rename } else { PROMPT });
    if renames {
        launch.extend([
            acting(keys("rename-enter", &["Enter"])),
            wait_for("renamed", &format!("Session renamed to: {RENAMED}")),
            // The new title is written after that frame, before the next key is read.
            text("prompt", PROMPT),
            wait_for("rename", &format!("\u{a0}{PROMPT}")),
        ]);
    }
    launch.extend([
        // The spinner keeps the output busy: no wait for quiet output while the Turn is held.
        quick(keys("send", &["Enter"])),
        sleep("hold", hold_ms),
        quick(post(
            "release",
            &format!("{}/__mock/tick?n=100", mock.base_url()),
        )),
        // The reply is drawn before the Turn ends.
        wait_for("reply", REPLY),
        wait_gone("done", "esc to interrupt"),
        sleep("after", 1500),
    ]);
    launch.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &workspace, SIZE, &launch, &extra);
    let main = mock
        .finish()
        .into_iter()
        .filter(|request| {
            Json::parse(request["bodyUtf8"].str())["model"].str() == "claude-opus-5-5"
        })
        .count();
    assert_eq!(main, 1, "{}: one main request", spec["name"].str());
    capture
}

/// Compares titles written one after the other: on a loaded machine the console host leaves out
/// one that the next replaces at once, so `seen` has those of `recorded` in their order, and the
/// last.
fn assert_passed_on(seen: &[String], recorded: &[String], context: &str) {
    let mut rest = recorded.iter();
    assert!(
        seen.iter().all(|title| rest.any(|next| next == title)) && seen.last() == recorded.last(),
        "{context}: {seen:?}, recorded {recorded:?}"
    );
}

fn shown_frames(turn: &Json) -> Vec<String> {
    assert!(turn["alternates"].bool());
    ours_all(&turn["frameTitles"])
}

/// The Turn's title `frames`, with the times they came: the recorded two in turn from the first
/// one on, none before its time since `from`. A starved shell, or a console host that passes on
/// only the last title, leaves frames out; without a loss the frames are one [`FRAME_MS`] apart.
fn assert_frames(frames: &[(i64, &str)], from: i64, turn: &Json, name: &str) {
    let shown = shown_frames(turn);
    let (at, first) = frames.first().unwrap_or_else(|| panic!("{name}: no frame"));
    let lost = usize::from(*first != shown[0]);
    assert!(
        lost == 0 || at - from >= FRAME_MS,
        "{name}: the first of {frames:?}"
    );
    for (index, (at, title)) in frames.iter().enumerate() {
        assert_eq!(
            *title,
            shown[(index + lost) % 2],
            "{name}: frame {index} of {frames:?}"
        );
        assert!(
            at - from >= (index + lost) as i64 * FRAME_MS,
            "{name}: frame {index} only {} ms after {from}: {frames:?}",
            at - from
        );
    }
}

/// The title changes and the titles of `spec`'s `expect` member, in Ryuzi's words.
fn assert_titles(capture: &Capture, spec: &Json) {
    let name = spec["name"].str();
    let expect = &spec["expect"];
    let titles = capture.titles();
    let start = capture.snapshot_time("start");
    let sent = capture.input_times("send")[0];
    let after = capture.snapshot_time("after");
    let mut launch: Vec<String> = titles
        .iter()
        .filter(|(at, _)| *at < start)
        .map(|(_, title)| title.clone())
        .collect();
    // The console host can tell its own title, the executable's path, before the first write.
    let written = expect["launchTitles"].strings() != ["{executable}"];
    if written && launch.first().is_some_and(|title| title.ends_with(".exe")) {
        launch.remove(0);
    }
    let at_start = capture.screen("start")["title"].str();
    if !written {
        // No title is ever written: the console host's own title, the executable's path, stays.
        assert!(at_start.ends_with(".exe"), "{name}: {at_start}");
        for (_, title) in &titles {
            assert_eq!(title, at_start, "{name}: a title was written");
        }
        assert_eq!(
            capture.screen("after-console-close")["title"].str(),
            at_start,
            "{name}: exit"
        );
        assert_eq!(expect["titleAfterExit"].str(), "{executable}");
        assert!(expect["exitTitles"].array().is_empty());
        assert_eq!(expect["turns"][0]["frames"].integer(), 0);
        return;
    }
    let recorded: Vec<String> = expect["launchTitles"]
        .strings()
        .iter()
        .map(|title| ours(title))
        .collect();
    assert_passed_on(&launch, &recorded, &format!("{name}: launch titles"));
    assert_eq!(at_start, ours(expect["titleAfterStart"].str()), "{name}");
    if let Some(renamed) = expect.get("titleAfterRename") {
        assert_eq!(
            capture.screen("rename")["title"].str(),
            ours(renamed.str()),
            "{name}: after /rename"
        );
    }

    // The Turn: a frame when it starts, the two frames in turn, the idle title when it ends.
    let turn = &expect["turns"][0];
    let changes: Vec<&(i64, String)> = titles
        .iter()
        .filter(|(at, _)| *at >= sent && *at < after)
        .collect();
    let frames: Vec<(i64, &str)> = changes
        .iter()
        .take_while(|(_, title)| is_frame(title))
        .map(|(at, title)| (*at, title.as_str()))
        .collect();
    assert_eq!(ours(turn["firstFrame"].str()), shown_frames(turn)[0]);
    assert_frames(&frames, sent, turn, name);
    let rest: Vec<&String> = changes[frames.len()..].iter().map(|(_, t)| t).collect();
    assert_eq!(rest, [&ours(turn["end"].str())], "{name}: after the Turn");

    let exit: Vec<String> = titles
        .iter()
        .filter(|(at, _)| *at >= after)
        .map(|(_, title)| title.clone())
        .collect();
    assert_eq!(exit, expect["exitTitles"].strings(), "{name}: exit titles");
    assert_eq!(
        capture.screen("after-console-close")["title"].str(),
        expect["titleAfterExit"].str(),
        "{name}"
    );
}

/// The OSC 9 strings of `spec`'s `expect` member, each in the part of the launch it was written in.
fn assert_progress(capture: &Capture, spec: &Json) {
    let name = spec["name"].str();
    let expect = &spec["expect"];
    let start = capture.snapshot_time("start");
    let after = capture.snapshot_time("after");
    let written: Vec<(String, &str)> = capture
        .osc("9")
        .into_iter()
        .map(|(at, payload)| {
            let phase = if at < start {
                "launch"
            } else if at < after {
                "turn"
            } else {
                "exit"
            };
            (payload, phase)
        })
        .collect();
    let recorded: Vec<(String, &str)> = expect["osc9"]
        .strings()
        .into_iter()
        .zip(expect["osc9Phases"].array().iter().map(Json::str))
        .collect();
    assert_eq!(
        written,
        recorded,
        "{name}: OSC 9 at {:?}, the Turn sent at {} ms, its reply released at {} ms",
        capture.osc("9"),
        capture.input_times("send")[0],
        capture.snapshot_time("hold")
    );
}

/// The launches of the recording that write the progress sequence again during a Turn or show it
/// does not: these hold the Turn as long as the recording did.
fn hold_of(spec: &Json) -> u64 {
    let turn_strings = spec["expect"]["osc9Phases"]
        .array()
        .iter()
        .filter(|phase| phase.str() == "turn")
        .count();
    if turn_strings > 0 || spec["name"].str() == "rename, terminalTitleFromRename unset" {
        HOLD_MS
    } else {
        SHORT_HOLD_MS
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_title_follows_rename_and_the_title_variable() {
    let fixture = fixture();
    for name in [
        "rename, terminalTitleFromRename unset",
        "rename, terminalTitleFromRename true",
        "rename, terminalTitleFromRename false",
        "title variable set",
    ] {
        let spec = launch(&fixture, name);
        let capture = replay(spec, hold_of(spec));
        assert_titles(&capture, spec);
        assert_progress(&capture, spec);
        assert_eq!(capture.exit_code(), spec["exitCode"].integer(), "{name}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn progress_follows_the_terminal_and_the_setting() {
    let fixture = fixture();
    for spec in fixture["launches"].array() {
        // The progress launches name their terminal through WT_SESSION among others.
        if spec["env"].get("WT_SESSION").is_none() {
            continue;
        }
        let capture = replay(spec, hold_of(spec));
        assert_progress(&capture, spec);
        assert_titles(&capture, spec);
        assert_eq!(capture.exit_code(), 0, "{}", spec["name"].str());
    }
}

/// The Bash call the recording's permission questions ask about.
fn asked_call() -> String {
    tool_use_script(
        "msg_title_ask",
        "toolu_title_ask",
        "Bash",
        r#"{"command":"mkdir made","description":"Make a folder"}"#,
    )
}

/// A launch of a recorded permission question: the composer, the prompt whose reply calls Bash,
/// the question held as long as the recording held it, then `answer` and Ctrl+C twice. The mock
/// holds every reply until a step releases it.
fn ask(spec: &Json, answer: impl FnOnce(&str) -> Vec<Step>) -> Capture {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let call = asked_call();
    let script = probe.dir("mock").join("ask.sse");
    std::fs::write(&script, &call).unwrap();
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--reply",
            REPLY,
            "--manual-ticks",
            "--target-model",
            "claude-opus-5-5",
            "--queue-events",
            script.to_str().unwrap(),
        ],
    );
    let events = call
        .split("\n\n")
        .filter(|event| !event.trim().is_empty())
        .count();
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let mut steps = opened("Run it.");
    steps.extend([
        quick(keys("send", &["Enter"])),
        quick(post(
            "call",
            &format!("{}/__mock/tick?n={events}", mock.base_url()),
        )),
        wait_for("question", "Do you want to proceed?"),
        sleep("asked", spec["observed"]["askedMs"].integer() as u64),
    ]);
    steps.extend(answer(&mock.base_url()));
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let argv = spec["argv"].strings();
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    let capture = probe.launch_with(&args, &workspace, SIZE, &steps, &extra);
    assert_eq!(capture.exit_code(), spec["exitCode"].integer());
    assert!(capture.osc("9").is_empty());
    capture
}

/// The title changes from `from` to before `to`, in milliseconds from start.
fn titles_between(capture: &Capture, from: i64, to: i64) -> Vec<String> {
    capture
        .titles()
        .into_iter()
        .filter(|(at, _)| (from..to).contains(at))
        .map(|(_, title)| title)
        .collect()
}

fn ours_all(titles: &Json) -> Vec<String> {
    titles.strings().iter().map(|title| ours(title)).collect()
}

/// Up to the question's answer: the launch titles, the Turn's first frame, then the idle title
/// once the question is drawn, unchanged while it waits.
fn assert_asked(capture: &Capture, expect: &Json) {
    let start = capture.snapshot_time("start");
    let sent = capture.input_times("send")[0];
    let asked = capture.snapshot_time("question");
    let answered = capture.input_times("answer")[0];
    assert_passed_on(
        &titles_between(capture, 0, start),
        &ours_all(&expect["launchTitles"]),
        "launch",
    );
    assert_eq!(
        titles_between(capture, sent, asked),
        ours_all(&expect["turnTitles"]),
        "until the question"
    );
    assert_eq!(
        capture.screen("question")["title"].str(),
        ours(expect["titleWhileAsked"].str())
    );
    assert_eq!(
        titles_between(capture, asked, answered),
        ours_all(&expect["titlesWhileAsked"]),
        "asked"
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_title_rests_while_a_permission_prompt_waits() {
    let fixture = fixture();
    let spec = launch(&fixture, "a permission question");
    let expect = &spec["expect"];
    let capture = ask(spec, |_| {
        vec![keys("answer", &["Esc"]), sleep("after", 1500)]
    });
    assert_asked(&capture, expect);
    // Esc is No: the Turn ends without another frame.
    let answered = capture.input_times("answer")[0];
    let after = capture.snapshot_time("after");
    assert_eq!(
        titles_between(&capture, answered, after),
        Vec::<String>::new()
    );
    assert_eq!(
        capture.screen("after")["title"].str(),
        ours(expect["titleAfterAnswer"].str())
    );
    assert_eq!(
        titles_between(&capture, after, i64::MAX),
        ours_all(&expect["exitTitles"])
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_frames_start_again_after_a_yes() {
    let fixture = fixture();
    let spec = launch(&fixture, "a permission question answered Yes");
    let expect = &spec["expect"];
    let observed = &spec["observed"];
    let frames_seen = observed["framesAfterYes"].integer() as u64;
    let capture = ask(spec, |base| {
        vec![
            quick(keys("answer", &["Enter"])),
            // The recording held the reply after Yes until its frames had run this long.
            sleep("frames", frames_seen * 960),
            quick(post("reply", &format!("{base}/__mock/tick?n=100"))),
            wait_for("done", REPLY),
            sleep("after", 1500),
        ]
    });
    assert_asked(&capture, expect);
    let answered = capture.input_times("answer")[0];
    let after = capture.snapshot_time("after");
    let titles = capture.titles();
    let changes: Vec<(i64, &str)> = titles
        .iter()
        .filter(|(at, _)| (answered..after).contains(at))
        .map(|(at, title)| (*at, title.as_str()))
        .collect();
    let again = &expect["afterYes"];
    let ((_, end), frames) = changes.split_last().expect("titles after Yes");
    assert_eq!(*end, ours(again["end"].str()));
    assert_eq!(ours(again["firstFrame"].str()), shown_frames(again)[0]);
    assert_frames(frames, answered, again, "after Yes");
    assert_eq!(
        titles_between(&capture, after, i64::MAX),
        ours_all(&expect["exitTitles"])
    );
}

const MAIN: &str = "claude-opus-5-5";
const HELPER: &str = "claude-haiku-5-5";
const JSON_TITLE: &str = r#"{"title": "Alpha JSON title"}"#;

fn title_env(mock: &MockProvider) -> [(&'static str, String); 3] {
    [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MAIN.into()),
        ("ANTHROPIC_SMALL_FAST_MODEL", HELPER.into()),
    ]
}

fn submit(prompt: &str, reply: &str) -> [Step; 4] {
    [
        text("prompt", prompt),
        wait_for("typed", prompt),
        keys("send", &["Enter"]),
        wait_for("reply", reply),
    ]
}

fn create(probe: &Probe, mock: &MockProvider, prompt: &str, reply: &str) -> Capture {
    let ws = probe.dir(r"home\ws-a");
    probe.seed_profile(&[&ws]);
    let mut steps = vec![wait_for("ready", MAIN)];
    steps.extend(submit(prompt, reply));
    steps.push(wait_for("done", " · done "));
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &ws, SIZE, &steps, &title_env(mock));
    assert_eq!(capture.exit_code(), 0);
    capture
}

fn titles_on_disk(probe: &Probe) -> Vec<String> {
    let projects = probe.profile.join("projects");
    let mut titles = Vec::new();
    for file in common::shell::tree(&projects)
        .iter()
        .filter(|f| f.ends_with(".jsonl"))
    {
        for line in std::fs::read_to_string(projects.join(file))
            .unwrap()
            .lines()
        {
            let record = Json::parse(line);
            if record["type"].str() == "ai-title" {
                assert!(file.ends_with(&format!("{}.jsonl", record["sessionId"].str())));
                titles.push(record["aiTitle"].str().to_owned());
            }
        }
    }
    titles
}

/// Waits until a Session file of the running shell holds an `ai-title` record.
fn wait_for_title_record(probe: &Probe) {
    let projects = probe.profile.join("projects");
    let recorded = |file: &String| {
        let text = std::fs::read_to_string(projects.join(file));
        text.is_ok_and(|text| text.contains(r#""type":"ai-title""#))
    };
    let started = std::time::Instant::now();
    while !common::shell::tree(&projects).iter().any(recorded) {
        assert!(started.elapsed().as_secs() < 20, "no ai-title record");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

fn models(mock: &MockProvider) -> Vec<String> {
    mock.log()
        .iter()
        .filter(|r| r["type"].str() == "request")
        .map(|r| Json::parse(r["bodyUtf8"].str())["model"].str().to_owned())
        .collect()
}

/// For multi-prompt launches compare counts per prompt. After the first
/// journal write, the two concurrent requests can reach loopback in either order.
fn assert_prompt_pairs(mock: MockProvider, prompts: &[&str]) {
    let requests = mock.finish();
    assert_eq!(requests.len(), prompts.len() * 2);
    for (pair, prompt) in requests.as_chunks::<2>().0.iter().zip(prompts) {
        let mut models = Vec::new();
        for request in pair {
            let body = Json::parse(request["bodyUtf8"].str());
            models.push(body["model"].str().to_owned());
            assert!(body["messages"].to_text().contains(prompt));
        }
        models.sort();
        assert_eq!(models, [HELPER, MAIN]);
    }
}

fn alpha(probe: &Probe) -> (MockProvider, Capture) {
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--reply",
            JSON_TITLE,
            "--target-model",
            MAIN,
            "--respond",
            "reply:Alpha reply.",
            "--respond",
            "reply:Print reply.",
        ],
    );
    let capture = create(probe, &mock, "Alpha topic.", "Alpha reply.");
    (mock, capture)
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_on_the_tab_and_in_the_journal_only() {
    use common::shell::{assert_screen, fixture_rows, row};
    let fixture = common::fixture("sessions/title-reply-json-120x40.json");
    let steps = &fixture["launches"][0]["steps"];
    let probe = Probe::new();
    let (mock, capture) = alpha(&probe);
    let screen = capture.screen("done");
    // No four-row auto mode notice (ADR 0025).
    for (index, expected) in fixture_rows(&steps[0]["rows"], SIZE.0, "") {
        let actual = row(screen, index - 4);
        if expected.contains("{verb}") {
            assert!(
                actual.starts_with("✻ ") && actual.contains(" for 0s · done "),
                "{actual}"
            );
        } else {
            assert_eq!(actual, expected);
        }
    }
    let id = probe.history()[0]["sessionId"].str().to_owned();
    let hint: Vec<_> = fixture_rows(&steps[1]["mainScreenRows"], SIZE.0, "")
        .into_iter()
        .map(|(n, text)| (n, text.replace("claude", COMMAND).replace("{S1}", &id)))
        .collect();
    assert_screen(capture.screen("after-exit"), &hint, "resume hint");
    for screen in capture.screens() {
        assert!((0..40).all(|n| !row(screen, n).contains("Alpha JSON title")));
    }
    assert_eq!(screen["title"].str(), ours(steps[0]["terminalTitle"].str()));
    let titles = titles_on_disk(&probe);
    assert!(!titles.is_empty() && titles.iter().all(|t| t == "Alpha JSON title"));
    assert_eq!(models(&mock), [HELPER, MAIN]);
    let requests = mock.finish();
    let helper = Json::parse(requests[0]["bodyUtf8"].str());
    assert!(helper
        .get("tools")
        .is_none_or(|tools| tools.array().is_empty()));
    let messages = helper["messages"].array();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["role"].str(), "user");
    let content = messages[0]["content"].to_text();
    assert!(content.contains("Alpha topic.") && content.contains("title"));
    assert!(!content.contains("<session>"));
    probe.assert_no_provider_request();
}

fn picker(probe: &Probe, mock: &MockProvider) -> Capture {
    let capture = probe.launch_with(
        &["--resume"],
        &probe.dir(r"home\ws-a"),
        SIZE,
        &[
            wait_for("list", "rename · Esc to close"),
            keys("close", &["Esc"]),
            common::shell::wait_exit("exit"),
        ],
        &title_env(mock),
    );
    assert_eq!(capture.exit_code(), 1);
    capture
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_names_the_picker_row() {
    use common::shell::{fixture_rows, row};
    let fixture = common::fixture("sessions/title-reply-json-120x40.json");
    let step = &fixture["launches"][1]["steps"][0];
    let probe = Probe::new();
    let (mock, _) = alpha(&probe);
    let capture = picker(&probe, &mock);
    let screen = capture.screen("list");
    assert_eq!(
        screen["title"].str(),
        step["terminalTitle"].str().replace("claude", COMMAND)
    );
    for (index, expected) in fixture_rows(&step["rows"], SIZE.0, "") {
        let actual = row(screen, index);
        if expected.contains("{age}") {
            let (age, size) = actual.split_once(" · HEAD · ").unwrap();
            assert!(age.trim() == "now" || age.ends_with(" ago"));
            assert!(size.strip_suffix("KB").unwrap().parse::<f64>().is_ok());
        } else {
            assert_eq!(actual, expected);
        }
    }
    assert_eq!(models(&mock).len(), 2);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_matches_print_resume() {
    let fixture = common::fixture("sessions/title-reply-json-120x40.json");
    let launch = &fixture["launches"][2];
    let probe = Probe::new();
    let (mock, _) = alpha(&probe);
    let id = probe.history()[0]["sessionId"].str().to_owned();
    let args = launch["argv"].strings();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let other = MockProvider::start(&probe.dir("other"), "Unused.");
    let denied = probe.run_piped_with(&args, &probe.dir(r"home\ws-a"), &title_env(&other));
    assert!(!denied.status.success());
    assert!(String::from_utf8_lossy(&denied.stderr).contains("requires confirmation"));
    assert!(other.finish().is_empty());
    let output = probe.run_piped_with(&args, &probe.dir(r"home\ws-a"), &title_env(&mock));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        launch["expected"]["stderrUtf8"].str()
    );
    assert!(output.status.success());
    let result = Json::parse(std::str::from_utf8(&output.stdout).unwrap());
    assert_eq!(result["session_id"].str(), id);
    assert_eq!(result["result"].str(), "Print reply.");
    assert_eq!(result["num_turns"].integer(), 1);
    assert_eq!(models(&mock), [HELPER, MAIN, MAIN]);
    let again = probe.run_piped_with(
        &["--resume", "Alpha JSON title", "-p", "Again."],
        &probe.dir(r"home\ws-a"),
        &title_env(&mock),
    );
    assert!(
        again.status.success(),
        "{}",
        String::from_utf8_lossy(&again.stderr)
    );
    let messages = Json::parse(mock.finish()[2]["bodyUtf8"].str())["messages"].to_text();
    for text in ["Alpha topic.", "Alpha reply.", "Print after title."] {
        assert!(messages.contains(text));
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_plain_text_leaves_the_last_prompts_in_the_picker() {
    let fixture = common::fixture("sessions/resume-picker-and-continue-120x40.json");
    let probe = Probe::new();
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--reply",
            "ok",
            "--target-model",
            MAIN,
            "--respond",
            "reply:Alpha reply.",
            "--respond",
            "reply:Bravo reply.",
        ],
    );
    for topic in ["Alpha", "Bravo"] {
        let capture = create(
            &probe,
            &mock,
            &format!("{topic} topic."),
            &format!("{topic} reply."),
        );
        assert_eq!(
            capture.screen("done")["title"].str(),
            format!("{GLYPH} {PRODUCT}")
        );
    }
    assert!(titles_on_disk(&probe).is_empty());
    let list = picker(&probe, &mock);
    let rows = &fixture["launches"][2]["steps"][0]["rows"];
    for n in [7, 10] {
        assert_eq!(
            common::shell::row(list.screen("list"), n),
            rows[n.to_string().as_str()].str()
        );
    }
    assert_prompt_pairs(mock, &["Alpha topic.", "Bravo topic."]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_error_leaves_the_turn_alone() {
    unsuccessful_title("--respond");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_held_reply_does_not_hold_the_turn() {
    unsuccessful_title("--manual-ticks");
}

fn unsuccessful_title(plan: &str) {
    let probe = Probe::new();
    let mut args = vec!["--reply", "Alpha reply.", "--target-model", HELPER, plan];
    if plan == "--respond" {
        args.push("status:400");
    }
    let mock = MockProvider::start_with(&probe.dir("mock"), &args);
    let capture = create(&probe, &mock, "Alpha topic.", "Alpha reply.");
    assert_eq!(
        capture.screen("done")["title"].str(),
        format!("{GLYPH} {PRODUCT}")
    );
    assert!(titles_on_disk(&probe).is_empty());
    assert_eq!(models(&mock), [HELPER, MAIN], "{plan}");
    if plan == "--respond" {
        assert!(mock
            .log()
            .iter()
            .any(|r| r["type"].str() == "response" && r["status"].integer() == 400));
    }
}

/// resume-picker-and-continue, interactive-forks-and-ids and clear-and-export, 120x40.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_requests_follow_only_prompts_in_new_sessions() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws-a");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--reply",
            "ok",
            "--target-model",
            MAIN,
            "--respond",
            "reply:Alpha reply.",
            "--respond",
            "reply:Bravo reply.",
            "--respond",
            "reply:Charlie reply.",
        ],
    );
    let env = title_env(&mock);
    let mut steps = vec![wait_for("composer", MAIN)];
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    probe.launch_with(&[], &ws, SIZE, &steps, &env);
    assert!(models(&mock).is_empty());

    let mut steps = vec![wait_for("composer", MAIN)];
    steps.extend(submit("Alpha topic.", "Alpha reply."));
    steps.extend(submit("Bravo topic.", "Bravo reply."));
    steps.extend([
        text("clear", "/clear"),
        keys("new", &["Enter"]),
        wait_gone("cleared", "Bravo reply."),
    ]);
    steps.extend(submit("Charlie topic.", "Charlie reply."));
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &ws, SIZE, &steps, &env);
    assert_eq!(capture.exit_code(), 0);
    assert_prompt_pairs(mock, &["Alpha topic.", "Bravo topic.", "Charlie topic."]);
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_requests_skip_reopens_and_forks() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws-a");
    let mock = MockProvider::start_with(
        &probe.dir("seed"),
        &[
            "--target-model",
            MAIN,
            "--respond",
            "reply:Alpha reply.",
            "--respond",
            "reply:Continued 1.",
            "--respond",
            "reply:Continued 2.",
            "--respond",
            "reply:Continued 3.",
            "--respond",
            "reply:Continued 4.",
            "--respond",
            "reply:Continued 5.",
        ],
    );
    create(&probe, &mock, "Alpha topic.", "Alpha reply.");
    let history = probe.history();
    let id = history[0]["sessionId"].str();
    for (index, args) in [
        vec!["--continue"],
        vec!["--resume", id],
        vec!["--continue", "--fork-session"],
        vec!["--resume", id, "--fork-session"],
        vec!["--resume"],
    ]
    .iter()
    .enumerate()
    {
        let before = models(&mock).len();
        let mut steps = Vec::new();
        if args == &["--resume"] {
            steps.extend([
                wait_for("picker", "Resume session"),
                keys("pick", &["Enter"]),
            ]);
        }
        steps.push(wait_for("restored", "Alpha reply."));
        let n = index + 1;
        steps.extend(submit(&format!("More {n}."), &format!("Continued {n}.")));
        steps.extend(common::shell::exit_by_ctrl_c_twice());
        let capture = probe.launch_with(args, &ws, SIZE, &steps, &title_env(&mock));
        assert_eq!(capture.exit_code(), 0);
        assert_eq!(models(&mock)[before..], [MAIN], "{args:?}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_replaces_the_product_during_the_first_turn() {
    let fixture = fixture();
    let spec = launch(&fixture, "a generated Session topic");
    let expect = &spec["expect"];
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(&spec["userSettings"].to_text());
    let dir = probe.dir("mock");
    // ConPTY may coalesce two title writes in one paint. Release the first
    // helper only after the harness has captured the running Turn.
    let release = dir.join("release");
    let title = dir.join("title.sse");
    let events = common::mock::text_script("title", JSON_TITLE);
    let gate = release.display();
    std::fs::write(&title, format!("@match {HELPER}\n@hold {gate}\n\n{events}")).unwrap();
    let script = |name: &str| {
        let file = dir.join(format!("{name}.sse"));
        let events = common::mock::text_script(name, &format!("{REPLY}-{name}"));
        std::fs::write(
            &file,
            format!("@match {MAIN}\n@delay {HOLD_MS}\n\n{events}"),
        )
        .unwrap();
        file
    };
    let mock = MockProvider::start_with(
        &dir,
        &[
            "--reply",
            JSON_TITLE,
            "--queue-events",
            title.to_str().unwrap(),
            "--queue-events",
            script("first").to_str().unwrap(),
            "--queue-events",
            script("second").to_str().unwrap(),
        ],
    );
    let mut steps = vec![wait_for("composer", MAIN), sleep("start", 1500)];
    for (name, prompt) in [("first", "Alpha topic."), ("second", "Say more.")] {
        steps.extend([
            text("topic", prompt),
            wait_for("draft", prompt),
            quick(keys(name, &["Enter"])),
            quick(wait_for(&format!("{name} running"), "esc to interrupt")),
            sleep(&format!("{name} frame"), 120),
            wait_for(&format!("{name} reply"), &format!("{REPLY}-{name}")),
            sleep(&format!("{name} end"), 1500),
        ]);
    }
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = probe.launch_observed(&[], &ws, SIZE, &steps, &title_env(&mock), |record| {
        if record["label"].str() == "first frame" {
            std::fs::write(&release, "").unwrap();
        }
    });
    assert_eq!(capture.exit_code(), spec["exitCode"].integer());
    assert_eq!(
        titles_between(&capture, 0, capture.snapshot_time("start")),
        ours_all(&expect["launchTitles"])
    );
    assert_eq!(
        capture.screen("start")["title"].str(),
        ours(expect["titleAfterStart"].str())
    );
    for turn in expect["turns"].array() {
        let name = turn["turn"].str();
        let changes = titles_between(
            &capture,
            capture.input_times(name)[0],
            capture.snapshot_time(&format!("{name} end")),
        );
        let (end, frames) = changes.split_last().unwrap();
        assert_eq!(end, &ours(turn["end"].str()));
        assert_eq!(frames[0], ours(turn["firstFrame"].str()));
        let mut shown = ours_all(&turn["frameTitles"]);
        let alternating = if turn["alternates"].bool() {
            frames
        } else {
            // The first ◐ changes its name before the glyph starts alternating.
            assert_eq!(shown.remove(1), frames[0]);
            &frames[1..]
        };
        assert!(alternating.len() >= 3);
        for (index, frame) in alternating.iter().enumerate() {
            assert_eq!(frame, &shown[index % 2], "{name}: {frames:?}");
        }
    }
    assert_eq!(
        titles_between(&capture, capture.snapshot_time("second end"), i64::MAX),
        ours_all(&expect["exitTitles"])
    );
    assert_eq!(
        capture.screen("after-console-close")["title"].str(),
        expect["titleAfterExit"].str()
    );
    // The first prompt's title ends the asking: the second sends no title request
    // (title-cadence-120x40.json, two-titled).
    let models = models(&mock);
    assert_eq!(models, [HELPER, MAIN, MAIN]);
    let asked = mock.finish()[0]["bodyUtf8"].str().to_owned();
    assert!(asked.contains("Alpha topic."));
}

/// A Session on a Combo whose first target refuses asks the target that answered for its title,
/// though that reply also ends its only Turn (f06/R16). The reference has no Combos.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_on_a_combo_is_asked_of_the_target_that_answered() {
    const REFUSING: &str = "gpt-refusing";
    const ANSWERING: &str = "gpt-answering";
    const KEY: &str = "sk-proj-synthetic-combo-title-0123456789";
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws-a");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--reply",
            JSON_TITLE,
            "--respond",
            "status:429;x-should-retry=false",
            "--respond",
            "reply:Alpha reply.",
        ],
    );
    let env = [("OPENAI_BASE_URL", mock.openai_base_url())];
    probe.save_key(&ws, "openai", "OpenAI", KEY, &env);
    let targets = [REFUSING, ANSWERING].map(|model| format!("openai:default:{model}"));
    let set = probe.run_piped_with(
        &["combo", "set", "team", "priority", &targets[0], &targets[1]],
        &ws,
        &env,
    );
    assert!(
        set.status.success(),
        "{}",
        String::from_utf8_lossy(&set.stderr)
    );
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    steps.extend(submit("Alpha topic.", "Alpha reply."));
    // The title request follows the reply: the exit is typed once its answer is recorded, and the
    // shell names the terminal after it before it takes another key.
    steps.push(checkpoint(wait_for("done", " · done ")));
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let args = ["--model", "combo::team"];
    let capture = probe.launch_observed(&args, &ws, SIZE, &steps, &env, |record| {
        if record["label"].str() == "done" {
            wait_for_title_record(&probe);
        }
    });
    assert_eq!(capture.exit_code(), 0);
    let requests = mock.finish();
    let sent: Vec<(String, bool)> = requests
        .iter()
        .filter(|r| r["path"].str() == "/v1/chat/completions")
        .map(|r| {
            let body = r["bodyUtf8"].str();
            assert!(body.contains("Alpha topic."));
            let model = Json::parse(body)["model"].str().to_owned();
            (model, body.contains(TITLE_REQUEST))
        })
        .collect();
    let expected = [(REFUSING, false), (ANSWERING, false), (ANSWERING, true)];
    assert_eq!(
        sent,
        expected.map(|(model, title)| (model.to_owned(), title))
    );
    let mut titles = capture.titles();
    titles.retain(|(_, title)| !title.is_empty());
    assert_eq!(
        titles.last().unwrap().1,
        format!("{GLYPH} Alpha JSON title")
    );
    assert_eq!(titles_on_disk(&probe), ["Alpha JSON title"]);
    probe.assert_no_provider_request();
}

/// The words of Ryuzi's title request (ADR 0025), which the mock matches.
const TITLE_REQUEST: &str = "Name this conversation";

/// A title without the frame or the idle glyph before it.
fn title_name(title: &str) -> &str {
    let glyph = |c| FRAMES.contains(&c) || c == '✳' || GLYPH.starts_with(c);
    match title.strip_prefix(glyph) {
        Some(rest) => rest.trim_start(),
        None => title,
    }
}

/// The prompt each title request of the mock's log carries, in the order they arrived.
fn title_prompts(mock: &MockProvider) -> Vec<String> {
    mock.log()
        .iter()
        .filter(|r| r["type"].str() == "request")
        .filter_map(|r| {
            let body = Json::parse(r["bodyUtf8"].str());
            let content = &body["messages"].array()[0]["content"];
            let prompt = match content {
                Json::String(text) => text.clone(),
                blocks => blocks.array()[0].get("text")?.str().to_owned(),
            };
            if !prompt.starts_with(TITLE_REQUEST) {
                return None;
            }
            assert_eq!(body["model"].str(), HELPER);
            Some(prompt.split_once("User prompt:\n").unwrap().1.to_owned())
        })
        .collect()
}

/// The title request prompts a recorded step shows. The reference repeats a refused request at
/// once without one of its beta headers, which is one request of the Session.
fn asked(step: &Json) -> Vec<String> {
    let mut prompts = step["titleRequests"].strings();
    prompts.dedup();
    prompts
}

/// One case of title-cadence-120x40.json replayed: its inputs, the title at each step, the title
/// requests sent by then and the `ai-title` records left.
fn replay_cadence(fixture: &Json, name: &str) {
    let spec = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(&spec["userSettings"].to_text());
    std::fs::write(ws.join("notes.txt"), "synthetic notes\n").unwrap();
    let dir = probe.dir("mock");
    let mut args = vec![
        "--reply".to_owned(),
        r#"{"title": "Unscripted title"}"#.to_owned(),
    ];
    let mut queue = |file: String, script: String| {
        let path = dir.join(file);
        std::fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    };
    let mut title_gates = Vec::new();
    for (index, reply) in spec["titleReplies"].array().iter().enumerate() {
        let mut directives = format!("@match {TITLE_REQUEST}\n");
        if reply.get("heldMs").is_some() {
            let gate = dir.join(format!("title-gate-{index}"));
            directives += &format!("@hold {}\n", gate.display());
            title_gates.push(gate);
        }
        let text = match reply.get("status") {
            Some(status) => {
                directives += &format!("@status {}\n", status.integer());
                ""
            }
            None => reply["text"].str(),
        };
        let events = common::mock::text_script("title", text);
        queue(
            format!("title-{index}.sse"),
            format!("{directives}\n{events}"),
        );
    }
    let main_gate = dir.join("main-gate");
    // The recordings that hold the first main reply.
    let holds_main = ["held-esc", "queued", "queued-two", "queued-absorbed"].contains(&name);
    let steps_of = || spec["launches"].array().iter().flat_map(Json::array);
    let mains: usize = steps_of()
        .map(|step| step["mainRequests"].array().len())
        .sum();
    let answer = |n: usize| format!("ANSWER-{n}.");
    // A tool call takes the first reply of the joined Turn, and Esc leaves one unread.
    for n in 1..=mains + 1 {
        let mut directives = format!("@unless {TITLE_REQUEST}\n");
        if n == 1 && holds_main {
            directives += &format!("@hold {}\n", main_gate.display());
        }
        let events = if n == 1 && name == "queued-absorbed" {
            let notes = ws.join("notes.txt").display().to_string();
            let input = format!(r#"{{"file_path":"{}"}}"#, notes.replace('\\', "\\\\"));
            tool_use_script("msg_read", "toolu_read", "Read", &input)
        } else {
            common::mock::text_script(&format!("main-{n}"), &answer(n))
        };
        queue(format!("main-{n}.sse"), format!("{directives}\n{events}"));
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&dir, &args);
    let mut extra = title_env(&mock).to_vec();
    if spec["env"]
        .get("CLAUDE_CODE_DISABLE_TERMINAL_TITLE")
        .is_some()
    {
        // ADR 0004: the comparator's variable under Ryuzi's name.
        extra.push(("RYUZI_DISABLE_TERMINAL_TITLE", "1".into()));
    }

    // The number of the last main reply asked for, a tool call or a withdrawn one included.
    let mut answered = 0;
    let mut expected: Vec<String> = Vec::new();
    let mut main_held = holds_main;
    let launches = spec["launches"].array();
    for (number, recorded) in launches.iter().enumerate() {
        let mut steps = vec![
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            sleep("start", 500),
        ];
        // The step whose record releases each gate, and what each step shows.
        let mut releases: Vec<(String, std::path::PathBuf)> = Vec::new();
        let mut checkpoints: Vec<(String, String, Vec<String>, bool)> = Vec::new();
        let mut last = "start".to_owned();
        for step in recorded.array() {
            let label = step["step"].str();
            if label == "start" || label == "exit" {
                continue;
            }
            let inputs = step["input"].array();
            let mut released = false;
            if inputs.is_empty() {
                // The recording waited here for what it had held.
                if number + 1 == launches.len() {
                    for gate in title_gates.drain(..) {
                        releases.push((last.clone(), gate));
                    }
                }
                if main_held && name != "held-esc" {
                    releases.push((last.clone(), main_gate.clone()));
                    main_held = false;
                    released = true;
                }
            }
            let typed = inputs.first().and_then(|input| input.get("text"));
            let typed = typed.map(Json::str);
            for (i, input) in inputs.iter().enumerate() {
                let id = format!("{label} {i}");
                if let Some(typed) = input.get("text").map(Json::str) {
                    steps.push(text(&id, typed));
                    steps.push(wait_for(&format!("{id} typed"), typed.trim()));
                }
                let pressed = input.get("keys").map(Json::strings).unwrap_or_default();
                for key in &pressed {
                    let key = if key == "Escape" { "Esc" } else { key };
                    let send = keys(&format!("{id} {key}"), &[key]);
                    // A held reply keeps the spinner drawing, so the output does not go quiet.
                    steps.push(if main_held && key == "Enter" {
                        quick(send)
                    } else {
                        send
                    });
                }
            }
            let done = format!("{label} done");
            match typed {
                Some("/clear") => steps.push(wait_gone(&done, "ANSWER-")),
                Some("/rename Beta name") => {
                    steps.push(wait_for(&done, "Session renamed to: Beta name"))
                }
                Some("/resume") => steps.push(wait_for(&done, "Resume session")),
                _ => {}
            }
            let replies = step["mainRequests"].array().len();
            answered += replies;
            if label == "esc" {
                // Esc withdraws the held request: the next one is answered at once.
                main_held = false;
                steps.push(wait_gone(&done, "esc to interrupt"));
            } else if label == "pick" {
                steps.push(wait_for(&done, &answer(1)));
            } else if (replies > 0 && !main_held) || released {
                // `queued-absorbed` sends the queued prompt with its tool call's follow-up.
                steps.push(wait_for(&done, &answer(answered)));
            }
            // The recording gave each reply time to reach the title before the next input. The
            // harness holds that input until the requests sent by then are counted.
            steps.push(checkpoint(sleep(label, 1000)));
            expected.extend(asked(step));
            checkpoints.push((
                label.to_owned(),
                step["title"].str().to_owned(),
                expected.clone(),
                main_held,
            ));
            last = label.to_owned();
        }
        steps.extend(common::shell::exit_by_ctrl_c_twice());
        let mut sent = Vec::new();
        let capture = probe.launch_observed(&[], &ws, SIZE, &steps, &extra, |record| {
            let label = record["label"].str();
            if checkpoints.iter().any(|(step, ..)| step == label) {
                sent.push(title_prompts(&mock));
            }
            for (_, gate) in releases.iter().filter(|(step, _)| step == label) {
                std::fs::write(gate, "").unwrap();
            }
        });
        assert_eq!(capture.exit_code(), 0, "{name}");
        for ((label, title, expected, held), sent) in checkpoints.iter().zip(&sent) {
            let shown = capture.screen(label)["title"].str();
            if title == "{executable}" {
                assert!(shown.ends_with(".exe"), "{name} {label}: {shown}");
                assert_eq!(sent, expected, "{name} {label}: title requests");
                continue;
            }
            let title = ours(title);
            // A queued prompt leaves only when the held Turn ends, which here is after the
            // recorded step: what its title request changes shows from then on.
            if !held || title_name(&title) == PRODUCT {
                assert_eq!(
                    title_name(shown),
                    title_name(&title),
                    "{name} {label}: title"
                );
            }
            if !held {
                assert_eq!(sent, expected, "{name} {label}: title requests");
            }
        }
    }
    assert_eq!(title_prompts(&mock), expected, "{name}: title requests");
    let mut recorded: Vec<String> = steps_of()
        .flat_map(|step| step["aiTitleRecords"].array())
        .map(|record| record["aiTitle"].str().to_owned())
        .collect();
    let mut written = titles_on_disk(&probe);
    written.sort();
    recorded.sort();
    assert_eq!(written, recorded, "{name}: ai-title records");
}

fn cadence(names: &[&str]) {
    let fixture = common::fixture("terminal/title-cadence-120x40.json");
    for name in names {
        replay_cadence(&fixture, name);
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_is_asked_until_one_titled_reply() {
    cadence(&["two-titled", "unusable-titled", "error-titled"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_held_past_its_turn_names_the_session_that_asked() {
    cadence(&["held", "held-second", "held-clear", "held-exit"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_held_is_dropped_by_resume_rewind_and_esc() {
    cadence(&["held-resume", "held-rewind", "held-esc"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_is_not_asked_for_a_named_session() {
    cadence(&[
        "rename-before-unset",
        "rename-before-false",
        "rename-held-unset",
        "rename-held-false",
    ]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_after_a_name_or_with_titles_off() {
    cadence(&["rename-failed-unset", "rename-failed-false", "disabled"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_of_queued_prompts() {
    cadence(&["queued", "queued-two", "queued-absorbed"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_needs_ten_characters_or_an_earlier_prompt() {
    cadence(&["short-alone", "short-failed"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_title_drops_the_text_after_two_unusable_replies() {
    cadence(&["unusable-twice", "unusable-then-short"]);
}
