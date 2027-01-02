//! The choice of renderer on a Windows pseudo console, driven through `tools/conpty-capture` and
//! checked against the terminal fixtures after Ryuzi's identity substitutions (seams S2 and S4):
//! the renderer variables under their Ryuzi names (ADR 0004) and the `tui` setting
//! (fixtures/terminal/renderer-variables-120x40.json), the classic renderer's Esc recordings
//! (lone-esc-hold-classic-120x40.json, esc-key-pairs-classic-120x40.json), /tui fullscreen from the
//! classic composer (kept-classic-frame-after-tui.json), the modes written again before a late
//! first key (first-key-mode-rewrite-120x40.json) and the forced offer of the fullscreen renderer
//! with its answers (fullscreen-offer-120x40.json).
//!
//! A fixture's rows become Ryuzi's by these rules: the comparator's auto-mode notice ('▎' rows)
//! is not drawn and its label row is blank until M2 (ADR 0018), so the classic rows below the
//! notice move up by its rows; the effort indicator appears only for a configured Model;
//! the footer's left text is Ryuzi's for its default
//! permission mode (authorization/mode-cycle-no-auto-120x40.json); a hint keeps its place at the
//! right end of its row, two cells before the edge.
//!
//! The pseudo-console tests run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::env;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use common::json::Json;
use common::mock::MockProvider;
use common::shell::{
    acting, assert_drawn_cursor, assert_restored, assert_rows, assert_screen, composer_header,
    ending_at, exit_by_ctrl_c_twice, exit_when_idle, keys, keys_apart, quick, row, sleep,
    substitute, terminate, text, wait_exit, wait_for, Capture, Probe, Step, DEFAULT_FOOTER,
    DRAFT_FOOTER, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
const PROMPT: &str = "❯\u{a0}";
const MODEL: &str = "claude-opus-5-5";
/// The comparator's footer left texts in its default auto mode, and Ryuzi's in their place; and
/// its manual-mode footer with the agents suffix, a timed row Ryuzi omits (ADR 0025).
const FOOTERS: [(&str, &str); 4] = [
    (
        "  ⏵⏵ auto mode on (shift+tab to cycle) · esc to interrupt · ← for agents",
        "  ⏸ manual mode on · esc to interrupt",
    ),
    (
        "  ⏵⏵ auto mode on (shift+tab to cycle) · ← for agents",
        DEFAULT_FOOTER,
    ),
    ("  ⏵⏵ auto mode on (shift+tab to cycle)", DRAFT_FOOTER),
    (
        "  ⏸ manual mode on · ? for shortcuts · ← for agents",
        DEFAULT_FOOTER,
    ),
];
const EFFORT: &str = "◐ medium · /effort";
const BOOT_KEYS: [&str; 3] = [
    "fullscreenBootPending",
    "fullscreenBootStrikes",
    "fullscreenAutoDisabled",
];

fn composer() -> Step {
    wait_for("composer", &format!("{PRODUCT} v{VERSION}"))
}

fn rule(columns: usize) -> String {
    "─".repeat(columns)
}

/// A fixture row as Ryuzi draws it on a screen `columns` wide, by the rules of this file's
/// header; `None` for a row Ryuzi leaves blank.
fn ours(text: &str, columns: usize, workspace: &str) -> Option<String> {
    let text = substitute(text, columns, workspace);
    let (left, right) = match text.find("{padTo") {
        Some(at) => {
            let end = at + text[at..].find('}').expect("a closed placeholder");
            (text[..at].to_owned(), Some(text[end + 1..].to_owned()))
        }
        None => (text, None),
    };
    let left = FOOTERS
        .iter()
        .find(|(theirs, _)| *theirs == left)
        .map_or(left.clone(), |(_, ryuzi)| (*ryuzi).to_owned());
    let left = match left.strip_prefix("❯ ") {
        Some(draft) => format!("{PROMPT}{draft}"),
        None => left,
    };
    let row = match right.as_deref() {
        None | Some(EFFORT) => left,
        Some(hint) => {
            let aligned = ending_at(hint, columns - 2);
            format!("{left}{}", &aligned[left.chars().count()..])
        }
    };
    (!row.trim_end().is_empty()).then_some(row)
}

/// The rows of a fixture's frame as Ryuzi draws them on a screen `columns` wide in `buffer`:
/// see [`ours`]. The comparator's notice of a failed fullscreen start, one line it wraps at the
/// screen's width, is Ryuzi's wrapped at that width.
fn frame(rows: &Json, buffer: &str, columns: usize, workspace: &str) -> Vec<(usize, String)> {
    let Json::Object(members) = rows else {
        panic!("rows is not an object: {rows:?}")
    };
    let mut members: Vec<(usize, &str)> = members
        .iter()
        .map(|(index, text)| (index.parse().unwrap(), text.str()))
        .collect();
    members.sort();
    let mut expected = Vec::new();
    let mut notice = 0;
    let mut index = 0;
    while index < members.len() {
        let (at, text) = members[index];
        index += 1;
        if text.starts_with('▎') {
            notice += 1;
            continue;
        }
        let at = match buffer {
            "main" => at - notice,
            _ => at,
        };
        if text.starts_with("{productName}'s fullscreen renderer") {
            let next = members[index].1;
            index += 1;
            for (offset, line) in strike_notice(text, next, columns).into_iter().enumerate() {
                expected.push((at + offset, line));
            }
        } else if text.starts_with("{logo}") {
            // Each header's first row; a relaunch draws a second header below the first frame.
            if text.starts_with("{logo} {productName}") {
                expected.extend(composer_header(at, columns, workspace));
            }
        } else if let Some(text) = ours(text, columns, workspace) {
            expected.push((at, text));
        }
    }
    expected
}

/// The strike notice the comparator wrote as one line that the terminal wrapped at `columns`,
/// rebuilt from its two rows under the comparator's name and written with Ryuzi's, wrapped again.
fn strike_notice(first: &str, second: &str, columns: usize) -> Vec<String> {
    let theirs = |text: &str| text.replace("{productName}", "Claude Code");
    let line = format!("{:<columns$}{}", theirs(first), theirs(second));
    let chars: Vec<char> = line.replace("Claude Code", PRODUCT).chars().collect();
    chars
        .chunks(columns)
        .map(|chunk| chunk.iter().collect::<String>().trim_end().to_owned())
        .collect()
}

/// A Ryuzi name for a renderer variable of the comparator (ADR 0004).
fn ryuzi_name(name: &str) -> &'static str {
    match name {
        "CLAUDE_CODE_NO_FLICKER" => "RYUZI_NO_FLICKER",
        "CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN" => "RYUZI_DISABLE_ALTERNATE_SCREEN",
        "CLAUDE_CODE_NEW_RENDERER" => "RYUZI_NEW_RENDERER",
        "CLAUDE_CODE_DISABLE_VIRTUAL_SCROLL" => "RYUZI_DISABLE_VIRTUAL_SCROLL",
        "CLAUDE_CODE_ALT_SCREEN_FULL_REPAINT" => "RYUZI_ALT_SCREEN_FULL_REPAINT",
        other => panic!("not a renderer variable: {other}"),
    }
}

/// The host name a boot record names: the machine's DNS host name.
fn host_name() -> String {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetComputerNameExW(format: i32, buffer: *mut u16, size: *mut u32) -> i32;
    }
    let mut buffer = [0u16; 256];
    let mut size = buffer.len() as u32;
    // SAFETY: the buffer and its size are valid; 1 is ComputerNameDnsHostname.
    let ok = unsafe { GetComputerNameExW(1, buffer.as_mut_ptr(), &mut size) };
    assert_ne!(ok, 0, "GetComputerNameExW");
    String::from_utf16_lossy(&buffer[..size as usize])
}

/// The id of a process of this test's that has exited.
fn dead_pid() -> u32 {
    let system_root = env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let mut child = Command::new(format!(r"{system_root}\System32\cmd.exe"))
        .args(["/d", "/c", "exit"])
        .spawn()
        .unwrap();
    let pid = child.id();
    child.wait().unwrap();
    // Windows gives the ID to another process once every handle of this one is closed.
    std::mem::forget(child);
    pid
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

/// The fixture's seed `deadPending`: one failed fullscreen start of this host and version, a
/// minute ago. Returns the entry as it is written.
fn seed_dead_pending(probe: &Probe) -> (String, Json) {
    let entry = Json::parse(&format!(
        r#"{{"startedAt": {}, "version": "{VERSION}", "host": "{}", "platform": "windows"}}"#,
        now_ms() - 60_000,
        host_name()
    ));
    let pid = dead_pid().to_string();
    let seeded = (pid.clone(), entry.clone());
    probe.edit_global_state(|members| {
        members.push((
            "fullscreenBootPending".into(),
            Json::Object(vec![(pid, entry)]),
        ))
    });
    seeded
}

/// The fullscreen* keys of the global state file.
fn boot_keys(probe: &Probe) -> Vec<(String, Json)> {
    let Json::Object(members) = probe.global_state() else {
        panic!("not an object")
    };
    members
        .into_iter()
        .filter(|(name, _)| BOOT_KEYS.contains(&name.as_str()))
        .collect()
}

/// Requires the boot keys the fixture's `bootKeysAfterExit` names, with Ryuzi's version and the
/// seeded entry for `{seededDeadPid}`.
fn assert_boot_keys(probe: &Probe, want: &Json, seeded: Option<&(String, Json)>, context: &str) {
    let got = boot_keys(probe);
    let Json::Object(want) = want else {
        panic!("{context}: bootKeysAfterExit")
    };
    let names: Vec<&str> = got.iter().map(|(name, _)| name.as_str()).collect();
    let wanted: Vec<&str> = want.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, wanted, "{context}: boot keys {got:?}");
    for (name, value) in want {
        let ours = &got.iter().find(|(key, _)| key == name).unwrap().1;
        match name.as_str() {
            "fullscreenBootStrikes" => {
                assert_eq!(ours["count"], value["count"], "{context}: strikes");
                assert_eq!(ours["version"].str(), VERSION, "{context}: strikes");
            }
            "fullscreenBootPending" => {
                let Json::Object(entries) = ours else {
                    panic!("{context}: pending {ours:?}")
                };
                assert_eq!(entries.len(), 1, "{context}: pending {entries:?}");
                let Json::Object(theirs) = value else {
                    panic!("{context}: the fixture's pending entry")
                };
                match (theirs[0].0.as_str(), seeded) {
                    ("{seededDeadPid}", Some(seeded)) => {
                        assert_eq!(&entries[0], seeded, "{context}: the seeded entry changed")
                    }
                    ("{pid}", _) => {
                        let entry = &entries[0].1;
                        assert_eq!(entry["version"].str(), VERSION, "{context}");
                        assert_eq!(entry["platform"].str(), "windows", "{context}");
                    }
                    (other, _) => panic!("{context}: pending {other}"),
                }
            }
            other => panic!("{context}: {other}"),
        }
    }
}

/// Requires the modes the fixture lists, by name.
fn assert_modes(screen: &Json, want: &Json, context: &str) {
    let Json::Object(want) = want else {
        panic!("{context}: modes")
    };
    for (name, value) in want {
        assert_eq!(&screen["modes"][name.as_str()], value, "{context}: {name}");
    }
}

/// Every row of a screen, with the composer's U+00A0 written as a space.
fn rows_of(screen: &Json) -> Vec<String> {
    (0..screen["rows"].array().len())
        .map(|index| {
            row(screen, index)
                .replace('\u{a0}', " ")
                .trim_end()
                .to_owned()
        })
        .collect()
}

/// What a launch of renderer-variables-120x40.json shows in Ryuzi, as the fixture records it.
struct Launched {
    case: String,
    capture: Capture,
    frame: &'static str,
    /// The probe's workspace, which differs between launches.
    workspace: String,
}

/// AC1's launches under Ryuzi's names (ADR 0004): the first frame's buffer, rows, drawn cursor
/// and modes, the modes and the screen after the exit, the exit code, and through the profile
/// after the exit the boot record and `settings.json` (seam S4).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_renderer_variables_and_the_tui_setting() {
    let fixture = common::fixture("terminal/renderer-variables-120x40.json");
    let mut launched: Vec<Launched> = Vec::new();
    for launch in fixture["expected"]["launches"].array() {
        let case = launch["case"].str();
        let context = format!("{case} ({})", launch["name"].str());
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        probe.write_settings(&launch["settings"].to_text());
        let seeded = launch.get("seed").map(|seed| {
            assert_eq!(seed.str(), "deadPending");
            seed_dead_pending(&probe)
        });
        let Json::Object(variables) = &launch["env"] else {
            panic!("{context}: env")
        };
        let mut extra: Vec<(&'static str, String)> = variables
            .iter()
            .map(|(name, value)| (ryuzi_name(name), value.str().to_owned()))
            .collect();
        let reply = launch["frame"].str() == "the reply's frame";
        let mut steps = vec![composer(), sleep("start", 1500)];
        let mock = reply.then(|| {
            let lines: Vec<String> = (1..=60)
                .map(|n| format!("LINE-{n:02} of the long reply"))
                .collect();
            MockProvider::start(&probe.dir("mock"), &lines.join("\n"))
        });
        if let Some(mock) = &mock {
            extra.push(("ANTHROPIC_BASE_URL", mock.base_url()));
            extra.push(("ANTHROPIC_MODEL", MODEL.to_owned()));
            steps.extend([
                text("prompt", "Write sixty lines."),
                keys("submit", &["Enter"]),
                wait_for("reply", "LINE-60 of the long reply"),
                sleep("frame", 1500),
            ]);
        }
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
        if let Some(mock) = mock {
            mock.finish();
        }
        let label = if reply { "frame" } else { "start" };
        let shown = workspace.to_string_lossy().into_owned();
        let screen = capture.screen(label);
        let buffer = launch["buffer"].str();
        assert_eq!(screen["buffer"].str(), buffer, "{context}: buffer");
        let mut expected = frame(&launch["rows"], buffer, SIZE.0, &shown);
        if reply {
            // The two reply launches use the recorded Model and show its effort indicator.
            let effort = launch["rows"]["35"]
                .str()
                .strip_prefix("{padTo100}")
                .unwrap();
            expected.push((35, ending_at(effort, SIZE.0 - 2)));
            let (at, completion) = expected
                .iter_mut()
                .find(|(_, text)| text.contains("{spinnerVerb}"))
                .expect("the reply's completion row");
            let actual = row(screen, *at);
            let (verb, clock) = actual
                .strip_prefix("✻ ")
                .and_then(|text| text.split_once(" for 0s · done "))
                .unwrap_or_else(|| panic!("{context}: completion {actual:?}"));
            assert!(
                !verb.is_empty() && clock.contains(':'),
                "{context}: {actual}"
            );
            *completion = completion
                .replace("{spinnerVerb}", verb)
                .replace("{clockTime}", clock);
        }
        assert_screen(screen, &expected, &context);
        let notice = match buffer {
            "main" => 4,
            _ => 0,
        };
        let cursor = &launch["drawnCursor"];
        assert_drawn_cursor(
            screen,
            cursor["row"].integer() as usize - notice,
            cursor["column"].integer() as usize,
            &context,
        );
        assert_modes(screen, &launch["modesWhileRunning"], &context);
        assert_eq!(
            capture.exit_code(),
            launch["exitCode"].integer(),
            "{context}"
        );
        let after = capture.screen("exit");
        assert_modes(after, &launch["modesAfterExit"], &context);
        let at_exit = &launch["afterExit"];
        assert_eq!(after["buffer"].str(), at_exit["buffer"].str(), "{context}");
        assert_eq!(
            after["cursor"]["row"].integer() as usize,
            at_exit["cursor"]["row"].integer() as usize - notice,
            "{context}: the cursor after the exit"
        );
        assert_eq!(
            after["cursor"]["col"].integer(),
            at_exit["cursor"]["column"].integer(),
            "{context}"
        );
        assert_boot_keys(
            &probe,
            &launch["bootKeysAfterExit"],
            seeded.as_ref(),
            &context,
        );
        assert_eq!(
            probe.settings(),
            launch["settingsAfterExit"],
            "{context}: settings.json"
        );
        launched.push(Launched {
            case: case.to_owned(),
            capture,
            frame: label,
            workspace: shown,
        });
    }

    // The variables of (e) change nothing: each launch shows what the launch without them shows.
    let rows = |case: &str| {
        let launch = launched.iter().find(|launch| launch.case == case).unwrap();
        let screen = launch.capture.screen(launch.frame);
        let mut rows: Vec<String> = rows_of(screen)
            .iter()
            .map(|text| text.replace(&launch.workspace, "{workspace}"))
            .collect();
        // The reply's completion row names the time it took.
        if launch.frame == "frame" {
            for text in &mut rows {
                if text.starts_with('✻') {
                    text.clear();
                }
            }
        }
        (rows, screen["buffer"].clone(), screen["modes"].clone())
    };
    for (case, unset) in [
        ("e-new-renderer1", "unset"),
        ("e-new-renderer0", "unset"),
        ("e-alt-full-repaint1", "unset"),
        ("e-disable-virtual-scroll1-60", "e-unset-60"),
    ] {
        let (ours, buffer, modes) = rows(case);
        let (theirs, unset_buffer, unset_modes) = rows(unset);
        assert_eq!(ours, theirs, "{case} is read and changes no row of {unset}");
        assert_eq!(buffer, unset_buffer, "{case}");
        assert_eq!(modes, unset_modes, "{case}");
    }
}

/// A fullscreen launch killed inside the boot check leaves its pending entry, unless the
/// environment chose the fullscreen renderer: then it writes none (renderer-variables-120x40.json,
/// `killed`).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_launch_chosen_by_no_flicker_writes_no_boot_entry() {
    let fixture = common::fixture("terminal/renderer-variables-120x40.json");
    for launch in fixture["expected"]["killed"].array() {
        let case = launch["case"].str();
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        probe.write_settings(&launch["settings"].to_text());
        let Json::Object(variables) = &launch["env"] else {
            panic!("{case}: env")
        };
        let extra: Vec<(&'static str, String)> = variables
            .iter()
            .map(|(name, value)| (ryuzi_name(name), value.str().to_owned()))
            .collect();
        let steps = [
            composer(),
            sleep("start", 1500),
            terminate("kill"),
            wait_exit("exit"),
        ];
        let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
        assert_eq!(
            capture.screen("start")["buffer"].str(),
            launch["buffer"].str(),
            "{case}"
        );
        assert_eq!(capture.exit_code(), launch["exitCode"].integer(), "{case}");
        assert_boot_keys(&probe, &launch["bootKeysAfterExit"], None, case);
    }
}

const CLASSIC: &str = "{\n  \"theme\": \"auto\",\n  \"tui\": \"default\"\n}\n";

/// A probe with the classic renderer selected in `settings.json`.
fn classic_probe() -> (Probe, std::path::PathBuf) {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(CLASSIC);
    (probe, workspace)
}

/// The bare /tui reports the running renderer, even when a variable overrides the setting.
/// The reference's local /tui handler (chunk-7efwbsvy.js) returns the usage on the same line.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn tui_reports_the_running_renderer_even_when_the_setting_differs() {
    for (value, renderer, buffer) in [("0", "classic", "main"), ("1", "fullscreen", "alternate")] {
        let (probe, workspace) = classic_probe();
        let steps = [
            composer(),
            text("command", "/tui"),
            keys("enter", &["Enter"]),
            keys("ctrl-c-1", &["Ctrl+C"]),
            keys("ctrl-c-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ];
        let capture = probe.launch_with(
            &[],
            &workspace,
            SIZE,
            &steps,
            &[("RYUZI_NO_FLICKER", value.to_owned())],
        );
        let screen = capture.screen("enter");
        assert_eq!(screen["buffer"].str(), buffer);
        let message =
            format!("  ⎿  Current renderer: {renderer}. Usage: /tui <classic|fullscreen>");
        assert!(rows_of(screen).contains(&message), "missing {message:?}");
        assert_eq!(probe.settings(), Json::parse(CLASSIC));
        assert_eq!(capture.exit_code(), 0);
    }
}

/// The classic case of tui-noops-120x40.json complements the two fullscreen cases.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn tui_classic_in_the_classic_composer() {
    let fixture = common::fixture("terminal/tui-noops-120x40.json");
    let case = &fixture["expected"]["cases"]["tui-noop-cl"];
    let (probe, workspace) = classic_probe();
    let steps = [
        composer(),
        text("command", "/tui classic"),
        keys("enter", &["Enter"]),
        keys("ctrl-c-1", &["Ctrl+C"]),
        keys("ctrl-c-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let capture = probe.launch(&workspace, SIZE, &steps);
    let screen = capture.screen("enter");
    assert_eq!(screen["buffer"], case["buffer"]);
    let rows = rows_of(screen);
    for (at, text) in frame(&case["rows"], "main", SIZE.0, "") {
        assert_eq!(rows[at - 4], text.replace('\u{a0}', " ").trim_end());
    }
    assert_eq!(probe.settings(), Json::parse(CLASSIC));
    assert_eq!(capture.exit_code(), 0);
}

/// lone-esc-hold-classic-120x40.json: the frame, the composer with a draft and the Ctrl+C window.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn lone_esc_in_the_classic_renderer() {
    let fixture = common::fixture("terminal/lone-esc-hold-classic-120x40.json");
    let expected = &fixture["expected"];
    // The frame lists every row up to the footer; below the notice, Ryuzi's rows are 4 higher.
    let notice = 4;
    let with_frame = |rows: &Json, shown: &str| {
        let mut merged = match &fixture["frame"]["rows"] {
            Json::Object(members) => members.clone(),
            other => panic!("frame rows: {other:?}"),
        };
        if let Json::Object(changes) = rows {
            for (index, text) in changes {
                match merged.iter_mut().find(|(at, _)| at == index) {
                    Some(member) => member.1 = text.clone(),
                    None => merged.push((index.clone(), text.clone())),
                }
            }
        }
        frame(&Json::Object(merged), "main", SIZE.0, shown)
    };

    // The composer with a draft: Esc shows the hint after the hold; Esc again clears.
    let (probe, workspace) = classic_probe();
    let shown = workspace.to_string_lossy().into_owned();
    let steps = [
        composer(),
        sleep("frame", 2500),
        text("draft", "draft text"),
        sleep("pause", 600),
        keys("esc-1", &["Esc"]),
        sleep("pause-2", 100),
        keys("esc-2", &["Esc"]),
        keys("ctrl-c-1", &["Ctrl+C"]),
        keys("ctrl-c-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let capture = probe.launch(&workspace, SIZE, &steps);
    let context = "classic: Esc with a draft";
    let screen = capture.screen("frame");
    assert_eq!(screen["buffer"].str(), fixture["frame"]["buffer"].str());
    assert_screen(screen, &with_frame(&Json::Null, &shown), context);
    let with_draft = &expected["composerWithDraft"];
    for (label, step) in [("esc-1", "firstEsc"), ("esc-2", "secondEsc")] {
        let step = &with_draft[step];
        let screen = capture.screen(label);
        let context = format!("{context}: {label}");
        assert_screen(screen, &with_frame(&step["rows"], &shown), &context);
        let cursor = &step["drawnCursor"];
        assert_drawn_cursor(
            screen,
            cursor["row"].integer() as usize - notice,
            cursor["column"].integer() as usize,
            &context,
        );
    }
    let history = probe.history();
    assert_eq!(
        history.len(),
        1,
        "{context}: the cleared draft in history.jsonl"
    );
    assert_eq!(history[0]["display"].str(), "draft text", "{context}");
    assert_eq!(capture.exit_code(), 0, "{context}");

    // The Ctrl+C window: Esc draws nothing; a second Ctrl+C after it exits 0 and the frame
    // stays with the hint.
    let window = &expected["ctrlCWindow"];
    let (probe, workspace) = classic_probe();
    let shown = workspace.to_string_lossy().into_owned();
    let steps = [
        composer(),
        sleep("idle", 2500),
        quick(keys_apart("ctrl-c-esc", &["Ctrl+C", "Esc"], 260)),
        sleep("expired", 1000),
        keys_apart("ctrl-c-esc-ctrl-c", &["Ctrl+C", "Esc", "Ctrl+C"], 260),
        wait_exit("exit"),
    ];
    let capture = probe.launch(&workspace, SIZE, &steps);
    let context = "classic: Esc in the Ctrl+C window";
    // After the Esc, inside the hint's 800 ms, the frame shows the Ctrl+C hint unchanged.
    let hint = with_frame(&window["ctrlC"]["rows"], &shown);
    assert_screen(capture.screen("ctrl-c-esc"), &hint, context);
    assert_eq!(window["esc"]["rows"].str(), "unchanged");
    let times = capture.input_times("ctrl-c-esc");
    let (ctrl_c, esc) = (times[0], times[1]);
    let expiry = capture
        .output_times()
        .into_iter()
        .find(|at| *at > ctrl_c + 50)
        .expect("the hint's expiry");
    assert!(
        expiry > esc + 100,
        "{context}: output {} ms after Esc",
        expiry - esc
    );
    assert_eq!(capture.exit_code(), 0, "{context}: the negative path");
    let after = capture.screen("exit");
    assert_restored(after, context);
    assert_rows(after, &hint, &format!("{context}: after the exit"));
}

/// The frame's draft and footer rows of a classic launch: the row after the last upper rule
/// above the footer, and the footer.
fn classic_draft_rows(screen: &Json) -> (usize, String, String) {
    let rows = rows_of(screen);
    let lower = (0..rows.len())
        .rev()
        .find(|index| rows[*index] == rule(SIZE.0))
        .expect("the frame's lower rule");
    let upper = (0..lower)
        .rev()
        .find(|index| rows[*index] == rule(SIZE.0))
        .expect("the frame's upper rule");
    (
        upper + 1,
        rows[upper + 1..lower].join("\n"),
        rows[lower + 1].clone(),
    )
}

/// esc-key-pairs-classic-120x40.json: Esc and a second key, written within the hold or after it,
/// in the classic renderer. Rows are compared relative to the frame, as the transcript above it
/// grows. Joined Esc and p replace the frame with the Model picker until Esc.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn esc_pairs_in_the_classic_renderer() {
    let fixture = common::fixture("terminal/esc-key-pairs-classic-120x40.json");
    let outcomes = &fixture["expected"]["outcomes"];
    let (probe, workspace) = classic_probe();
    let mock = MockProvider::start(&probe.dir("mock"), "ok");
    let joinable = [
        ("b", "b"),
        ("f", "f"),
        ("d", "d"),
        ("p", "p"),
        ("backspace", "Backspace"),
        ("enter", "Enter"),
    ];
    let mut trials: Vec<(String, &str, &str, u64)> = Vec::new();
    for (name, key) in joinable {
        for gap in [0, 100] {
            trials.push((format!("{name}-{gap}"), name, key, gap));
        }
    }
    for (name, key) in [("fullStop", "."), ("esc", "Esc"), ("left", "Left")] {
        trials.push((format!("{name}-0"), name, key, 0));
    }
    let mut steps = vec![composer(), sleep("idle", 2500)];
    for (label, _, key, gap) in &trials {
        steps.extend([
            text(&format!("hello-{label}"), "hello world"),
            keys_apart(&format!("pair-{label}"), &["Esc", key], *gap),
            keys(&format!("esc-{label}"), &["Esc"]),
            keys(&format!("clear-{label}"), &["Ctrl+C"]),
            sleep(&format!("window-{label}"), 1200),
        ]);
    }
    steps.extend(exit_by_ctrl_c_twice());
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ];
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    mock.finish();
    let footer_left = FOOTERS[2].0;
    let footer = |text: &str| ours(&text.replace("{footerLeft}", footer_left), SIZE.0, "").unwrap();
    for (label, name, key, _) in &trials {
        let pair = format!("pair-{label}");
        let times = capture.input_times(&pair);
        let gap = times[times.len() - 1] - times[0];
        let outcome = &outcomes[*name];
        let (outcome, joined) = match (outcome.get("always"), gap) {
            (Some(always), _) => (always, false),
            (None, g) if g <= 44 => (&outcome["oneKey"], true),
            (None, g) if g >= 57 => (&outcome["escapeThenKey"], false),
            _ => continue,
        };
        let context = format!("Esc and {key} {gap} ms apart");
        let screen = capture.screen(&pair);
        if *name == "p" && joined {
            let reset = capture.screen(&format!("clear-{label}"));
            let (_, draft, _) = classic_draft_rows(reset);
            assert_eq!(draft, "❯", "{context}: after Esc and Ctrl+C");
            common::shell::assert_meta_p_picker(screen, &rule(SIZE.0), &context);
            continue;
        }
        let (draft_row, draft, footer_row) = classic_draft_rows(screen);
        let want_draft = match outcome.get("draft") {
            Some(Json::Array(rows)) => rows
                .iter()
                .map(|text| text.str().to_owned())
                .collect::<Vec<_>>()
                .join("\n"),
            Some(Json::String(text)) => text.clone(),
            other => panic!("{context}: draft {other:?}"),
        };
        assert_eq!(
            draft.trim_end(),
            want_draft.trim_end(),
            "{context}: the draft"
        );
        if let Some(transcript) = outcome.get("transcript") {
            let rows = rows_of(screen);
            let expected = transcript.strings();
            let echo = rows
                .iter()
                .position(|text| text == &expected[0])
                .unwrap_or_else(|| panic!("{context}: missing echo before row {draft_row}"));
            assert_eq!(rows[echo..echo + 4], expected[..4], "{context}: reply");
            let completion = &rows[echo + 4];
            assert!(
                completion.starts_with("✻ Worked for 0s · done "),
                "{context}: {completion}"
            );
        }
        match outcome.get("footer") {
            // After a submission the emptied composer has Ryuzi's own footer on the left.
            Some(text) if *name == "enter" => {
                let hint = &footer(text.str())[DRAFT_FOOTER.len()..];
                assert!(
                    footer_row.ends_with(hint.trim()) && footer_row.chars().count() == SIZE.0 - 2,
                    "{context}: the footer {footer_row:?}"
                );
            }
            Some(text) => assert_eq!(
                footer_row,
                footer(text.str()).replace('\u{a0}', " ").trim_end(),
                "{context}: the footer"
            ),
            None => assert!(
                !footer_row.contains("esc again to clear"),
                "{context}: a hint {footer_row:?}"
            ),
        }
        if let Some(column) = outcome.get("drawnCursorColumn") {
            assert_drawn_cursor(screen, draft_row, column.integer() as usize, &context);
        } else if *name == "enter" && joined {
            assert_drawn_cursor(screen, draft_row + 1, 2, &context);
        }
    }
    assert_eq!(capture.exit_code(), 0);
    assert_restored(capture.screen("exit"), "after the pairs");
}

/// Whether `bytes` holds `text`.
fn contains(bytes: &[u8], text: &str) -> bool {
    position(bytes, text).is_some()
}

/// Where `text` first starts in `bytes`.
fn position(bytes: &[u8], text: &str) -> Option<usize> {
    bytes
        .windows(text.len())
        .position(|window| window == text.as_bytes())
}

/// kept-classic-frame-after-tui.json, `switch` and `fullscreen`: /tui fullscreen in the classic
/// composer resets the input modes as an exit does, sets them again below the kept frame, enters
/// the alternate screen with the fullscreen renderer's frame and saves the choice. Rows 12-16
/// describe the comparator's auto mode, which this manual-mode launch does not use.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn tui_fullscreen_from_the_classic_composer() {
    let fixture = common::fixture("terminal/kept-classic-frame-after-tui.json");
    let expected = &fixture["expected"];
    assert!(expected["switch"]
        .str()
        .contains("settings.json gets \"tui\": \"fullscreen\""));
    let (probe, workspace) = classic_probe();
    let shown = workspace.to_string_lossy().into_owned();
    let mut steps = vec![
        composer(),
        sleep("idle", 2500),
        text("command", "/tui fullscreen"),
        sleep("pause", 800),
        keys("enter", &["Enter"]),
        sleep("fullscreen", 3000),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch(&workspace, SIZE, &steps);
    let context = "/tui fullscreen in the classic composer";

    // The modes written: the exit's resets, then the shell's modes again, then the alternate
    // screen with the mouse modes.
    let written = capture.output_after("enter");
    let kept = capture.screen("exit");
    let prompt = expected["keptFrame"]["top"]["drawnCursor"]["row"].integer() as usize - 4;
    let spinner = row(kept, prompt - 3);
    let top = &expected["keptFrame"]["top"]["rows"];
    assert_eq!(row(kept, prompt - 5), top["9"].str(), "{context}: echo");
    assert_eq!(
        row(kept, prompt + 2),
        ours(top["16"].str(), SIZE.0, &shown).unwrap(),
        "{context}: busy footer"
    );
    assert!(
        spinner.ends_with('…') && spinner.contains(' '),
        "{context}: spinner {spinner:?}"
    );
    assert_drawn_cursor(kept, prompt, 2, context);
    let reset = [
        "\x1b[?1006l",
        "\x1b[?1003l",
        "\x1b[?1002l",
        "\x1b[?1000l",
        "\x1b[>4m",
        "\x1b[<u",
        "\x1b[?2031l",
        "\x1b[?2004l",
        "\x1b[?1016l",
    ];
    let set = ["\x1b[?2004h", "\x1b[?2031h", "\x1b[>5u", "\x1b[>4;2m"];
    let alternate = position(written, "\x1b[?1049h").expect("the alternate screen");
    let last_reset = reset
        .iter()
        .map(|text| position(written, text).unwrap_or_else(|| panic!("{context}: {text:?}")))
        .max()
        .unwrap();
    for text in set {
        let at = position(&written[last_reset..], text)
            .unwrap_or_else(|| panic!("{context}: {text:?} after the resets"))
            + last_reset;
        assert!(
            at < alternate,
            "{context}: {text:?} after the alternate screen"
        );
    }
    for text in ["\x1b[?1000h", "\x1b[?1002h", "\x1b[?1003h", "\x1b[?1006h"] {
        assert!(contains(&written[alternate..], text), "{context}: {text:?}");
    }

    let member = &expected["fullscreen"];
    let screen = capture.screen("fullscreen");
    assert_eq!(screen["buffer"].str(), member["buffer"].str(), "{context}");
    let Json::Object(rows) = &member["rows"] else {
        panic!("fullscreen rows")
    };
    let drawn: Vec<(String, Json)> = rows
        .iter()
        .filter(|(index, _)| {
            let index: usize = index.parse().unwrap();
            !(12..=16).contains(&index)
        })
        .cloned()
        .collect();
    let rows = frame(&Json::Object(drawn), "alternate", SIZE.0, &shown);
    assert_screen(screen, &rows, context);
    assert_drawn_cursor(screen, 37, 2, context);
    assert_eq!(capture.exit_code(), 0, "{context}");
    assert_eq!(
        probe.settings(),
        Json::parse(r#"{"theme": "auto", "tui": "fullscreen"}"#),
        "{context}: settings.json"
    );
}

/// How long after the program set its input modes, just after its reader starts to count, the
/// harness may write a key that is to be read within 5 s of that start. The rest allows for a
/// loaded computer that brings the key to the program late.
const EARLY_KEY_MS: i64 = 4_000;

/// A launch whose first key, "a", comes at once, or after 7 s when it is `late`.
fn first_key_launch(classic: bool, late: bool) -> Capture {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    if classic {
        probe.write_settings(CLASSIC);
    }
    let mut steps = vec![composer()];
    if late {
        steps.extend([sleep("settle", 1000), sleep("idle", 6000)]);
    }
    steps.extend([
        // The modes can come first and the echo only after a pause.
        acting(text("key", "a")),
        wait_for("key", &format!("{PROMPT}a")),
        keys("clear", &["Ctrl+C"]),
        sleep("window", 1200),
    ]);
    steps.extend(exit_when_idle());
    probe.launch(&workspace, SIZE, &steps)
}

/// The milliseconds between the program's input modes and the first key.
fn first_key_after(capture: &Capture) -> i64 {
    let modes = capture.output_time_of("\x1b[?2031h", 0);
    capture.input_times("key input")[0] - modes.expect("the shell's input modes")
}

/// first-key-mode-rewrite-120x40.json: a key read more than 5 s after the previous read is
/// preceded by the input modes, the mouse modes too in the fullscreen renderer, ahead of its
/// echo; a key within 5 s of start-up brings none, and nothing is written again while idle. A
/// loaded computer can hold the early key back until those 5 s are over, where it proves nothing:
/// that launch is made again.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn modes_written_again_before_a_late_first_key() {
    let fixture = common::fixture("terminal/first-key-mode-rewrite-120x40.json");
    let cases = &fixture["expected"]["cases"];
    let all: Vec<String> = cases["firstkey-fs-late"]["rewrite"]
        .strings()
        .iter()
        .map(|text| format!("\x1b[{text}"))
        .collect();
    for (case, classic, late) in [
        ("firstkey-fs-late", false, true),
        ("firstkey-cl-late", true, true),
        ("firstkey-fs-early", false, false),
        ("firstkey-cl-early", true, false),
    ] {
        let mut capture = first_key_launch(classic, late);
        for _ in 1..5 {
            if late || first_key_after(&capture) <= EARLY_KEY_MS {
                break;
            }
            capture = first_key_launch(classic, late);
        }
        let after = first_key_after(&capture);
        assert!(
            late || after <= EARLY_KEY_MS,
            "{case}: five launches wrote the first key too late, the last {after} ms after the modes"
        );
        let want: Vec<String> = cases[case]["rewrite"]
            .strings()
            .iter()
            .map(|text| format!("\x1b[{text}"))
            .collect();
        // The rewrite's sequences open the output after the key, in any order.
        let mut rest = capture.output_after("key input");
        let mut seen = Vec::new();
        while let Some(text) = all.iter().find(|text| rest.starts_with(text.as_bytes())) {
            seen.push(text.clone());
            rest = &rest[text.len()..];
        }
        seen.sort();
        let mut sorted = want.clone();
        sorted.sort();
        assert_eq!(seen, sorted, "{case}: the sequences before the echo");
        let silent: &[&str] = match late {
            true => &["idle"],
            false => &["key input", "key"],
        };
        for (step, text) in silent
            .iter()
            .flat_map(|step| all.iter().map(move |t| (step, t)))
        {
            assert!(
                !contains(capture.raw_of(step), text),
                "{case}: {text:?} in {step}"
            );
        }
        assert_eq!(
            row(capture.screen("key"), if classic { 6 } else { 37 }),
            format!("{PROMPT}a"),
            "{case}: the draft"
        );
        assert_eq!(capture.exit_code(), 0, "{case}");
    }
}

fn assert_offer_frames(capture: &Capture, frames: &[Json], shown: &str, context: &str) {
    for recorded in frames {
        let label = recorded["label"].str();
        let context = format!("{context}: {label}");
        let screen = capture.screen(label);
        let buffer = recorded["buffer"].str();
        assert_eq!(screen["buffer"].str(), buffer, "{context}: buffer");
        let expected = frame(&recorded["rows"], buffer, SIZE.0, shown);
        assert_screen(screen, &expected, &context);
        match &recorded["drawnCursor"] {
            Json::Null => assert_eq!(
                common::shell::inverse_cells(screen),
                [],
                "{context}: no drawn cursor"
            ),
            cursor => assert_drawn_cursor(
                screen,
                cursor["row"].integer() as usize,
                cursor["column"].integer() as usize,
                &context,
            ),
        }
    }
}

/// The offer's title, which a launch waits for before its first frame.
const OFFER: &str = "Try the new fullscreen renderer?";

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn fullscreen_offer_ctrl_c_expires_or_cancels_without_exiting() {
    let fixture = common::fixture("terminal/fullscreen-offer-120x40.json");
    let cancel = &fixture["expected"]["cancel"];
    let (probe, workspace) = classic_probe();
    probe.write_settings(&fixture["expected"]["launches"][1]["settings"].to_text());
    let mut steps = vec![wait_for("offer", OFFER)];
    for (press, hint, expired) in [
        ("first", "key-c1", "c1"),
        ("second", "key-c2", "c2"),
        ("third", "exit-1", "exit-2"),
    ] {
        steps.push(quick(keys(press, &["Ctrl+C"])));
        steps.push(quick(wait_for(hint, "Press Ctrl-C again to cancel")));
        if expired == "exit-2" {
            steps.push(keys("cancel", &["Ctrl+C"]));
            steps.push(wait_for(expired, "for shortcuts"));
        } else {
            steps.push(wait_for(expired, "Enter to confirm"));
        }
    }
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &[],
        &workspace,
        SIZE,
        &steps,
        &[("RYUZI_FORCE_FULLSCREEN_UPSELL", "1".into())],
    );
    let shown = workspace.to_string_lossy();
    assert_offer_frames(&capture, cancel["frames"].array(), &shown, "Ctrl+C");
    assert_eq!(capture.exit_code(), 0);
    assert_offer_state(&probe, &cancel["globalStateAfterExit"], "Ctrl+C");
    assert_eq!(
        sorted(&probe.settings()),
        sorted(&cancel["settingsAfterExit"])
    );
}

type TrialProbe = (
    Probe,
    std::path::PathBuf,
    Vec<Step>,
    Vec<(&'static str, String)>,
);

fn trial_probe() -> TrialProbe {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings("{}");
    let steps = vec![
        wait_for("offer", OFFER),
        keys("yes", &["Enter"]),
        wait_for("ready", "for shortcuts"),
    ];
    let extra = vec![
        ("RYUZI_FORCE_FULLSCREEN_UPSELL", "1".into()),
        ("RYUZI_NO_FLICKER", "0".into()),
    ];
    (probe, workspace, steps, extra)
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn fullscreen_offer_trial_respects_auto_disable() {
    let (probe, workspace, mut steps, extra) = trial_probe();
    let disabled = Json::parse(&format!(
        r#"{{"version":"{VERSION}","at":{},"strikes":2}}"#,
        now_ms()
    ));
    probe
        .edit_global_state(|state| state.push(("fullscreenAutoDisabled".into(), disabled.clone())));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    let ready = capture.screen("ready");
    assert_eq!(ready["buffer"].str(), "main");
    common::shell::assert_shell_modes(ready, false, "declined trial");
    assert_drawn_cursor(ready, 22, 2, "classic relaunch");
    assert_restored(capture.screen("exit"), "declined trial");
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(probe.settings(), Json::parse("{}"));
    assert_eq!(
        boot_keys(&probe),
        [("fullscreenAutoDisabled".into(), disabled)]
    );
    assert_eq!(
        probe.global_state()["fullscreenUpsellSeenCount"].integer(),
        1
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn fullscreen_offer_trial_reports_the_active_renderer() {
    let (probe, workspace, mut steps, extra) = trial_probe();
    steps.extend([
        text("command", "/tui"),
        keys("run", &["Enter"]),
        wait_for("reported", "Current renderer:"),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    let screen = capture.screen("reported");
    common::shell::assert_shell_modes(screen, true, "trial");
    assert!(rows_of(screen)
        .iter()
        .any(|row| row.contains("Current renderer: fullscreen.")));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn fullscreen_offer_trial_child_environment() {
    let (probe, workspace, mut steps, mut extra) = trial_probe();
    // The editor is a child of the shell, like a hook. Echo only the names left set.
    std::fs::write(workspace.join("edit.cmd"), concat!(
        "@echo off\r\n",
        "> \"%~1\" echo child-ready\r\n",
        "for %%v in (RYUZI_TUI_TRIAL RYUZI_TUI_ASKED RYUZI_FORCE_FULLSCREEN_UPSELL RYUZI_NO_FLICKER RYUZI_DISABLE_ALTERNATE_SCREEN) do if defined %%v >> \"%~1\" echo %%v\r\n",
    )).unwrap();
    extra.extend([
        ("VISUAL", "edit.cmd".into()),
        ("RYUZI_TUI_TRIAL", "fullscreen".into()),
        ("RYUZI_TUI_ASKED", "default".into()),
        ("RYUZI_DISABLE_ALTERNATE_SCREEN", "1".into()),
    ]);
    steps.extend([keys("edit", &["Ctrl+G"]), wait_for("edited", "child-ready")]);
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    let rows = rows_of(capture.screen("edited"));
    assert!(!rows.iter().any(|r| r.contains("RYUZI_")), "{rows:?}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn fullscreen_offer_unsaved_trial_does_not_mark_the_offer_complete() {
    let (probe, workspace, mut steps, extra) = trial_probe();
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_observed(&[], &workspace, SIZE, &steps, &extra, |record| {
        if record["label"].str() == "ready" {
            probe.write_settings("[]");
        }
    });
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(probe.settings(), Json::parse("[]"));
    assert_eq!(
        probe.global_state()["fullscreenUpsellSeenCount"].integer(),
        1
    );
}

/// A comparator variable of the fullscreen offer under its Ryuzi name (ADR 0004).
fn offer_variable(name: &str) -> &'static str {
    match name {
        "CLAUDE_CODE_FORCE_FULLSCREEN_UPSELL" => "RYUZI_FORCE_FULLSCREEN_UPSELL",
        other => ryuzi_name(other),
    }
}

/// The steps of a launch of fullscreen-offer-120x40.json after its first frame, as its
/// `conditions` describe them, up to its `end`.
fn offer_steps(case: &str, offered: bool, end: &str) -> Vec<Step> {
    let first = if offered { OFFER } else { "for shortcuts" };
    let mut steps = vec![wait_for("offer", first)];
    let yes = || keys("yes", &["Enter"]);
    match case {
        "a" | "d" | "e" | "f" | "g" => {}
        "a-esc" => steps.extend([
            keys("escape", &["Escape"]),
            wait_for("esc", "for shortcuts"),
        ]),
        "b" => steps.extend([
            yes(),
            wait_for("relaunched", "for shortcuts"),
            sleep("relaunch-idle", 1500),
            wait_for("relaunch-settled", "for shortcuts"),
        ]),
        "b-trial" => steps.extend([
            yes(),
            wait_for("relaunched", "Using flicker-free rendering"),
            sleep("past-boot-check", 12_000),
            wait_for("healthy", "Using flicker-free rendering"),
        ]),
        "b-trial-early" | "b-trial-killed" => steps.extend([
            yes(),
            wait_for("relaunched", "Using flicker-free rendering"),
        ]),
        "c" => steps.extend([
            keys("move", &["Down"]),
            wait_for("down", "❯ 2. Not now"),
            keys("not-now", &["Enter"]),
            wait_for("after", "for shortcuts"),
        ]),
        other => panic!("a launch this test does not drive: {other}"),
    }
    match end {
        "kill" => steps.extend([terminate("kill"), wait_exit("exit")]),
        "ctrlCTwice" => steps.extend(exit_by_ctrl_c_twice()),
        other => panic!("{case}: end {other}"),
    }
    steps
}

/// fullscreen-offer-digits-120x40.json, o-down-d1 under Ryuzi's names (ADR 0004): 1 answers
/// `Yes, try it` with the focus on `Not now`. The frames, the exit code and the profile after the
/// exit are compared as in `the_forced_fullscreen_offer_and_its_answers`.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_digit_answers_the_fullscreen_offer() {
    let fixture = common::fixture("terminal/fullscreen-offer-digits-120x40.json");
    let launch = fixture["expected"]["launches"]
        .array()
        .iter()
        .find(|launch| launch["case"].str() == "down-d1")
        .unwrap();
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(&launch["settings"].to_text());
    let extra: Vec<(&'static str, String)> = sorted(&launch["env"])
        .iter()
        .map(|(name, value)| (offer_variable(name), value.str().to_owned()))
        .collect();
    let mut steps = vec![
        wait_for("offer", OFFER),
        keys("move", &["Down"]),
        wait_for("before0", "❯ 2. Not now"),
        keys("digit", &["1"]),
        wait_for("relaunched", "for shortcuts"),
        sleep("relaunch-idle", 1500),
        wait_for("d1", "for shortcuts"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    let shown = workspace.to_string_lossy();
    assert_offer_frames(&capture, launch["frames"].array(), &shown, "o-down-d1");
    assert_eq!(capture.exit_code(), launch["exitCode"].integer());
    assert_offer_state(&probe, &launch["globalStateAfterExit"], "o-down-d1");
    assert_eq!(
        sorted(&probe.settings()),
        sorted(&launch["settingsAfterExit"])
    );
}

/// A JSON object's members in name order, for files whose writer may order them differently.
fn sorted(object: &Json) -> Vec<(String, Json)> {
    let Json::Object(members) = object else {
        panic!("not an object: {object:?}")
    };
    let mut members = members.clone();
    members.sort_by(|a, b| a.0.cmp(&b.0));
    members
}

/// Requires the fullscreen* keys of the global state file that `want` names: the count of the
/// offer's impressions as recorded, and a pending entry of this host and version for `{pid}`.
fn assert_offer_state(probe: &Probe, want: &Json, context: &str) {
    let Json::Object(state) = probe.global_state() else {
        panic!("{context}: the global state file")
    };
    let got: Vec<(String, Json)> = state
        .into_iter()
        .filter(|(name, _)| name.starts_with("fullscreen"))
        .collect();
    let names: Vec<String> = sorted(&Json::Object(got.clone()))
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    let wanted: Vec<String> = sorted(want).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, wanted, "{context}: fullscreen keys {got:?}");
    for (name, value) in sorted(want) {
        let ours = &got.iter().find(|(key, _)| *key == name).unwrap().1;
        match name.as_str() {
            "fullscreenUpsellSeenCount" => assert_eq!(ours, &value, "{context}: {name}"),
            "fullscreenBootPending" => {
                let Json::Object(entries) = ours else {
                    panic!("{context}: pending {ours:?}")
                };
                assert_eq!(entries.len(), 1, "{context}: pending {entries:?}");
                assert_eq!(sorted(&value)[0].0, "{pid}", "{context}");
                let (pid, entry) = &entries[0];
                assert!(pid.parse::<u32>().is_ok(), "{context}: {pid}");
                assert_eq!(entry["version"].str(), VERSION, "{context}");
                assert_eq!(entry["platform"].str(), "windows", "{context}");
                assert_eq!(entry["host"].str(), host_name(), "{context}");
                assert!(
                    entry["startedAt"].integer() > now_ms() - 600_000,
                    "{context}"
                );
            }
            other => panic!("{context}: {other}"),
        }
    }
}

/// fullscreen-offer-120x40.json under Ryuzi's names (ADR 0004): every launch's frames (buffer,
/// rows and drawn cursor), exit code, and through the profile after the exit the offer's count and
/// boot entry in the global state file and `settings.json` (seam S4). The trial's relaunch is
/// seen through its frame: the classic renderer where the `tui` setting names it, else the
/// fullscreen renderer with the switch message, kept in `settings.json` once healthy or at a clean
/// exit and not after a kill.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_forced_fullscreen_offer_and_its_answers() {
    let fixture = common::fixture("terminal/fullscreen-offer-120x40.json");
    let launches = fixture["expected"]["launches"].array();
    assert_eq!(launches.len(), 11);
    for launch in launches {
        let case = launch["case"].str();
        let context = format!("{case} ({})", launch["name"].str());
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        probe.write_settings(&launch["settings"].to_text());
        if let Some(seed) = launch.get("seed") {
            let seed = sorted(seed);
            probe.edit_global_state(|members| members.extend(seed));
        }
        let extra: Vec<(&'static str, String)> = sorted(&launch["env"])
            .iter()
            .map(|(name, value)| (offer_variable(name), value.str().to_owned()))
            .collect();
        let frames = launch["frames"].array();
        let offered = frames[0]["rows"].to_text().contains(OFFER);
        let steps = offer_steps(case, offered, launch["end"].str());
        let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
        let shown = workspace.to_string_lossy().into_owned();
        assert_offer_frames(&capture, frames, &shown, &context);
        assert_eq!(
            capture.exit_code(),
            launch["exitCode"].integer(),
            "{context}"
        );
        assert_offer_state(&probe, &launch["globalStateAfterExit"], &context);
        assert_eq!(
            sorted(&probe.settings()),
            sorted(&launch["settingsAfterExit"]),
            "{context}: settings.json"
        );
    }
}
