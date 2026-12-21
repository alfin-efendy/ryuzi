//! /powerup in the fullscreen renderer, with the visible lessons of D18.
#![cfg(windows)]

mod common;

use common::json::Json;
use common::shell::{
    assert_restored, composer_header, exit_by_ctrl_c_twice, keys, quick, row, substitute, text,
    wait_exit, wait_for, wait_for_within, wait_gone, Capture, Probe, Step, PRODUCT, VERSION,
};

fn open() -> Vec<Step> {
    vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("type", "/powerup"),
        keys("submit", &["Enter"]),
        wait_for("powerup", "Enter to view"),
    ]
}

fn close(steps: &mut Vec<Step>) {
    steps.push(keys("esc", &["Esc"]));
    steps.push(wait_for("closed", "Power-ups closed"));
    steps.extend(exit_by_ctrl_c_twice());
}

fn list(screen: &Json, step: &str) {
    let fx = common::fixture("terminal/powerup-120x40.json");
    let recorded = &fx["launches"][0]["steps"]
        .array()
        .iter()
        .find(|s| s["step"].str() == step)
        .unwrap()["rows"];
    let mut i = 23;
    for n in 22..40 {
        if n == 36 {
            continue;
        } // cross-device
        let text = recorded.get(&n.to_string()).map_or("", Json::str);
        assert_eq!(row(screen, i), list_row(text), "{step} row {i}");
        i += 1;
    }
}

/// A recorded row of the power-ups list as Ryuzi draws it: its identity, the nine lessons D18
/// counts, and the hints three cells after the widest title (chunk-3vk0yzws.js It). The widest
/// visible titles take 22 cells with Ryuzi's name, one less than the recorded 23.
fn list_row(text: &str) -> String {
    let mut want = substitute(text, 120, "")
        .replace("{upperRuleFullWidth}", &"▔".repeat(120))
        .replace("{instructionFile}", "AGENTS.md")
        .replace("10/10", "9/9")
        .replace("/10 done", "/9 done");
    let chars: Vec<char> = want.chars().collect();
    if matches!(chars.get(4), Some('◯' | '✔')) {
        let head: String = chars[..6].iter().collect();
        let rest: String = chars[6..].iter().collect();
        let (title, hint) = rest.split_once("   ").unwrap();
        want = format!("{head}{title:<25}{}", hint.trim_start());
    }
    want
}

/// The security notes' link, the comparator's, as Ryuzi prints it.
const SECURITY_URL: &str = "https://code.claude.com/docs/en/security";
/// The composer's row for the hidden offer (powerup-120x40.json, b-notes-enter row 9).
const HIDDEN: &str = "  1 more notice hidden (ctrl+o to expand)";
const ONBOARDING: &str = "RYUZI_POWERUP_ONBOARDING";

/// The recorded rows of step `step` of the launch named `launch` in powerup-120x40.json, with
/// Ryuzi's identity and the lessons D18 counts.
fn recorded(launch: &str, step: &str) -> Vec<(usize, String)> {
    let fx = common::fixture("terminal/powerup-120x40.json");
    let launch = fx["launches"]
        .array()
        .iter()
        .find(|l| l["name"].str() == launch)
        .unwrap();
    let step = launch["steps"]
        .array()
        .iter()
        .find(|s| s["step"].str() == step)
        .unwrap_or_else(|| panic!("no step {step}"));
    let Json::Object(rows) = &step["rows"] else {
        panic!("rows")
    };
    rows.iter()
        .map(|(n, text)| {
            let text = list_row(text.str())
                .replace("{dashedRule}", &format!(" {}", "╌".repeat(118)))
                .replace("{securityDocsUrl}", SECURITY_URL)
                .replace("0/10", "0/9");
            (n.parse().unwrap(), text)
        })
        .collect()
}

/// Compares every row of `screen` with `rows`, blank where none is listed, leaving out `skipped`.
fn assert_frame(screen: &Json, rows: &[(usize, String)], skipped: &[usize], context: &str) {
    for n in 0..40 {
        if skipped.contains(&n) {
            continue;
        }
        let want = rows.iter().find(|(r, _)| *r == n).map_or("", |(_, t)| t);
        assert_eq!(row(screen, n), want, "{context} row {n}");
    }
}

/// Compare the welcome art by its extent (ADR 0003) and every other row by its text.
fn assert_onboarding(screen: &Json, launch: &str, step: &str) {
    assert_eq!(screen["buffer"].str(), "main", "{step}");
    for n in 1..=15 {
        assert!(!row(screen, n).is_empty(), "{step}: art row {n}");
    }
    let skipped: Vec<usize> = (1..=15).collect();
    assert_frame(screen, &recorded(launch, step), &skipped, step);
}

/// A composer frame below the header: the recorded rows 4 to 34 without the comparator's notice
/// about its auto permission mode (rows 5 to 8), which Ryuzi does not have
/// (company-announcements-120x40.json), so that the rows after it move up four; then the
/// composer's rules and prompt, or the detailed transcript's rule.
fn assert_composer(screen: &Json, ws: &str, launch: &str, step: &str) {
    assert_eq!(screen["buffer"].str(), "alternate", "{step}");
    for (n, want) in composer_header(1, 120, ws) {
        assert_eq!(row(screen, n), want, "{step} header");
    }
    let rows = recorded(launch, step);
    for n in 4..=34 {
        let at = if n < 5 { n } else { n + 4 };
        let want = rows
            .iter()
            .find(|(r, _)| *r == at && at <= 34)
            .map_or("", |(_, t)| t);
        assert_eq!(row(screen, n), want, "{step} row {n}");
    }
    for n in 36..=38 {
        let want = rows.iter().find(|(r, _)| *r == n).map_or("", |(_, t)| t);
        let got = row(screen, n);
        assert_eq!(got.trim_end_matches('\u{a0}'), want, "{step} row {n}");
    }
}

/// The onboarding screens up to the security notes' Enter.
fn onboard() -> Vec<Step> {
    vec![
        wait_for("start", "Choose the text style"),
        keys("theme-enter", &["Enter"]),
        wait_for("notes", "Press Enter to continue"),
        keys("notes-enter", &["Enter"]),
    ]
}

/// The profile records the completed onboarding again and no lesson as done.
fn assert_onboarded(probe: &Probe) {
    let state = probe.global_state();
    assert_eq!(state["hasCompletedOnboarding"], Json::Bool(true));
    assert_eq!(state["lastOnboardingVersion"].str(), VERSION);
    assert_eq!(state.get("powerupsUnlocked"), None);
    assert_eq!(probe.settings()["theme"].str(), "auto");
}

fn launch(probe: &Probe, ws: &std::path::Path, value: Option<&str>, steps: &[Step]) -> Capture {
    let extra: Vec<(&'static str, String)> = value
        .map(|v| (ONBOARDING, v.to_owned()))
        .into_iter()
        .collect();
    probe.launch_with(&[], ws, (120, 40), steps, &extra)
}

/// powerup-120x40.json, b-banner: the onboarding again, then the composer with the offer hidden
/// until Ctrl+O shows the detailed transcript, and again after the second Ctrl+O.
#[test]
#[ignore = "pseudo-console lane"]
fn banner_repeats_onboarding_and_hides_the_offer() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let shown = ws.to_string_lossy().into_owned();
    let mut steps = onboard();
    steps.extend([
        wait_for("b-notes-enter", HIDDEN),
        keys("ctrl-o", &["Ctrl+O"]),
        wait_for("b-ctrlo", "New here?"),
        keys("ctrl-o-2", &["Ctrl+O"]),
        wait_for("b-ctrlo-2", HIDDEN),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let cap = launch(&probe, &ws, Some("banner"), &steps);
    assert_onboarding(cap.screen("start"), "banner", "start");
    assert_onboarding(cap.screen("notes"), "banner", "b-theme-enter");
    assert_composer(
        cap.screen("b-notes-enter"),
        &shown,
        "banner",
        "b-notes-enter",
    );
    assert_composer(cap.screen("b-ctrlo"), &shown, "banner", "b-ctrlo");
    assert_composer(cap.screen("b-ctrlo-2"), &shown, "banner", "b-ctrlo-2");
    assert_eq!(cap.exit_code(), 0);
    assert_onboarded(&probe);
    probe.assert_no_provider_request();
}

/// powerup-120x40.json, c-step-tour: the offer replaces the security notes, Down and Up move its
/// focus, Take the tour opens the power-ups list on the main screen and Esc opens the composer.
#[test]
#[ignore = "pseudo-console lane"]
fn step_offers_the_tour_and_esc_opens_the_composer() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let shown = ws.to_string_lossy().into_owned();
    let mut steps = onboard();
    steps.extend([
        wait_for("c-notes-enter", "Learn the moves"),
        keys("down", &["Down"]),
        wait_for("c-down", "❯ 2. Skip"),
        keys("up", &["Up"]),
        wait_for("c-up", "❯ 1. Take"),
        keys("tour", &["Enter"]),
        wait_for("c-tour", "Enter to view"),
        keys("esc", &["Esc"]),
        wait_for("c-list-esc", &format!("{PRODUCT} v{VERSION}")),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let cap = launch(&probe, &ws, Some("step"), &steps);
    assert_onboarding(cap.screen("start"), "step, take the tour", "start");
    assert_onboarding(cap.screen("notes"), "step, take the tour", "c-theme-enter");
    for step in ["c-notes-enter", "c-down", "c-up"] {
        assert_onboarding(cap.screen(step), "step, take the tour", step);
    }
    // The list without the lesson D18 hides (recorded row 15), on the main screen.
    let tour = cap.screen("c-tour");
    assert_eq!(tour["buffer"].str(), "main");
    let rows: Vec<(usize, String)> = recorded("step, take the tour", "c-tour")
        .into_iter()
        .filter(|(n, _)| *n != 15)
        .map(|(n, t)| (if n > 15 { n - 1 } else { n }, t))
        .collect();
    assert_frame(tour, &rows, &[], "c-tour");
    assert_composer(
        cap.screen("c-list-esc"),
        &shown,
        "step, take the tour",
        "c-list-esc",
    );
    assert_eq!(cap.exit_code(), 0);
    assert_onboarded(&probe);
    probe.assert_no_provider_request();
}

/// powerup-120x40.json, c-step-skip: Skip for now opens the composer; a relaunch with the variable
/// shows the theme picker again, whose Ctrl+C twice exits with status 1 and an empty main screen
/// (the onboarding member). Esc on the offer skips too (chunk-5evxgd5d.js Ts: the select's
/// onCancel is the cancel choice).
#[test]
#[ignore = "pseudo-console lane"]
fn step_skip_and_relaunch() {
    let fx = common::fixture("terminal/powerup-120x40.json");
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let shown = ws.to_string_lossy().into_owned();
    let mut steps = onboard();
    steps.extend([
        wait_for("k-notes-enter", "Learn the moves"),
        keys("down", &["Down"]),
        wait_for("k-down", "❯ 2. Skip"),
        keys("skip", &["Enter"]),
        wait_for("k-skip", &format!("{PRODUCT} v{VERSION}")),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let cap = launch(&probe, &ws, Some("step"), &steps);
    assert_onboarding(cap.screen("start"), "step, skip", "start");
    assert_onboarding(cap.screen("notes"), "step, skip", "k-theme-enter");
    for step in ["k-notes-enter", "k-down"] {
        assert_onboarding(cap.screen(step), "step, skip", step);
    }
    assert_composer(cap.screen("k-skip"), &shown, "step, skip", "k-skip");
    assert_eq!(cap.exit_code(), 0);
    assert_onboarded(&probe);

    let hint = fx["onboarding"]["afterFirstCtrlC"]["37"].str();
    let steps = [
        wait_for("start", "Choose the text style"),
        quick(keys("arm", &["Ctrl+C"])),
        quick(wait_for_within("hint", hint.trim_start(), 600)),
        keys("quit", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let cap = launch(&probe, &ws, Some("step"), &steps);
    assert_onboarding(cap.screen("start"), "step, relaunch after skip", "start");
    assert_eq!(row(cap.screen("hint"), 37), hint);
    assert_eq!(cap.exit_code(), 1);
    let after = cap.screen("after-exit");
    assert_restored(after, "relaunch");
    assert_frame(after, &[], &[], "after exit");
    assert_eq!(after["cursor"]["row"].integer(), 0);
    assert_eq!(after["cursor"]["col"].integer(), 0);

    let mut steps = onboard();
    steps.extend([
        wait_for("offer", "Learn the moves"),
        keys("esc", &["Esc"]),
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let cap = launch(&probe, &ws, Some("step"), &steps);
    assert_composer(cap.screen("composer"), &shown, "step, skip", "k-skip");
    assert_eq!(cap.exit_code(), 0);
    assert_onboarded(&probe);
    probe.assert_no_provider_request();
}

/// The step uses Select (chunk-5evxgd5d.js Ts, chunk-mj5w9p1s.js ii). Its numbered
/// choices act immediately, even when the other choice has focus.
#[test]
#[ignore = "pseudo-console lane"]
fn step_digit_one_takes_the_tour_and_keeps_progress() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mut steps = onboard();
    steps.extend([
        wait_for("offer", "Learn the moves"),
        keys("down", &["Down"]),
        wait_for("skip", "❯ 2. Skip"),
        text("take", "1"),
        wait_for("list", "Enter to view"),
        keys("view", &["Enter"]),
        wait_for("lesson", "Enter to mark done"),
        keys("done", &["Enter"]),
        wait_for("updated", "1/9 done"),
        keys("close", &["Esc"]),
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let cap = launch(&probe, &ws, Some("step"), &steps);
    assert_eq!(cap.screen("updated")["buffer"].str(), "main");
    assert_eq!(cap.screen("composer")["buffer"].str(), "alternate");
    assert_eq!(cap.exit_code(), 0);
    assert_eq!(
        probe.global_state()["powerupsUnlocked"].strings(),
        ["at-mentions"]
    );
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane"]
fn step_digit_two_skips_the_tour() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mut steps = onboard();
    steps.extend([
        wait_for("offer", "❯ 1. Take"),
        text("skip", "2"),
        wait_gone("skipped", "Learn the moves"),
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let cap = launch(&probe, &ws, Some("step"), &steps);
    assert_composer(
        cap.screen("composer"),
        &ws.to_string_lossy(),
        "step, skip",
        "k-skip",
    );
    assert_eq!(cap.exit_code(), 0);
    assert_onboarded(&probe);
    probe.assert_no_provider_request();
}

/// The other Select navigation bindings focus the same rows as Down and Up.
#[test]
#[ignore = "pseudo-console lane"]
fn step_select_navigation() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mut steps = onboard();
    steps.push(wait_for("offer", "❯ 1. Take"));
    for (down, up) in [
        ("j", "k"),
        ("Ctrl+N", "Ctrl+P"),
        ("End", "Home"),
        ("PageDown", "PageUp"),
    ] {
        for (key, pointer) in [(down, "❯ 2. Skip"), (up, "❯ 1. Take")] {
            let label = format!("send-{key}");
            steps.push(if key.len() == 1 {
                text(&label, key)
            } else {
                keys(&label, &[key])
            });
            steps.push(wait_for(key, pointer));
        }
    }
    steps.extend([
        keys("skip", &["Esc"]),
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let cap = launch(&probe, &ws, Some("step"), &steps);
    assert_eq!(cap.exit_code(), 0);
    probe.assert_no_provider_request();
}

/// powerup-120x40.json, d-other and d-unset: the first frame is the composer, with no offer.
#[test]
#[ignore = "pseudo-console lane"]
fn other_and_unset_values_open_the_composer() {
    for (value, name) in [(Some("other"), "other value"), (None, "unset")] {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        let seeded = probe.seed_profile(&[&ws]);
        let shown = ws.to_string_lossy().into_owned();
        let mut steps = vec![wait_for("start", &format!("{PRODUCT} v{VERSION}"))];
        steps.extend(exit_by_ctrl_c_twice());
        let cap = launch(&probe, &ws, value, &steps);
        assert!(cap.screens().all(|s| !s["rows"]
            .strings()
            .iter()
            .any(|r| r.contains("Choose the text style"))));
        assert_composer(cap.screen("start"), &shown, name, "start");
        assert_eq!(cap.exit_code(), 0);
        // The onboarding did not run: nothing it records was written.
        assert!(!String::from_utf8(seeded)
            .unwrap()
            .contains("lastOnboardingVersion"));
        assert_eq!(
            probe.global_state().get("lastOnboardingVersion"),
            None,
            "{name}"
        );
        probe.assert_no_provider_request();
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn powerup_list_and_visible_lessons() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mut steps = open();
    steps.push(keys("interrupt", &["Ctrl+C"]));
    steps.push(keys("up-first", &["Up"]));
    steps.push(wait_for("last", "❯ ◯ Dial"));
    steps.push(keys("down-again", &["Down"]));
    steps.push(wait_for("first", "❯ ◯ Talk"));
    for n in [1, 2, 3, 4, 5, 6, 7, 8, 10] {
        steps.push(keys(&format!("open-{n}"), &["Enter"]));
        steps.push(wait_for(&format!("lesson-{n}"), "Enter to mark done"));
        if n == 1 {
            steps.push(keys("up", &["Up"]));
            steps.push(keys("lesson-interrupt", &["Ctrl+C"]));
            steps.push(keys("back", &["Esc"]));
            steps.push(wait_for("back-list", "Enter to view"));
            steps.push(keys("again", &["Enter"]));
            steps.push(wait_for("demo", "◐ demo"));
        }
        steps.push(keys(&format!("mark-{n}"), &["Enter"]));
        steps.push(wait_for(&format!("l{n:02}-done"), "Enter to view"));
        steps.push(keys(&format!("down-{n}"), &["Down"]));
        steps.push(wait_gone(
            &format!("moved-{n}"),
            if n == 10 { "❯ ✔ Dial" } else { "❯ ✔" },
        ));
    }
    close(&mut steps);
    let cap = probe.launch(&ws, (120, 40), &steps);
    for label in ["powerup", "interrupt", "first", "back-list"] {
        list(cap.screen(label), "powerup");
    }
    assert!(row(cap.screen("last"), 37).starts_with("  ❯ ◯ Dial"));
    for label in ["up", "lesson-interrupt"] {
        assert_eq!(row(cap.screen(label), 24), "  Talk to your codebase");
    }
    for n in [1, 2, 3, 4, 5, 6, 7, 8, 10] {
        let label = format!("l{n:02}-done");
        list(cap.screen(&label), &label);
        let lesson = cap.screen(&format!("lesson-{n}"))["rows"]
            .strings()
            .join("\n");
        assert!(!lesson.contains("Claude") && !lesson.contains("CLAUDE.md"));
        match n {
            3 => assert!(lesson.contains("/clear") && !lesson.contains("/branch")),
            5 => assert!(
                lesson.contains("Drop an AGENTS.md")
                    && lesson.contains("/memory")
                    && !lesson.contains("/init")
            ),
            6 => assert!(lesson.contains("ryuzi mcp add")),
            7 => assert!(
                lesson.contains(".ryuzi/skills/deploy/SKILL.md")
                    && !lesson.contains("/install-github-app")
            ),
            8 => assert!(
                lesson.contains("Subagents run in isolated context.")
                    && !lesson.contains("--worktree")
            ),
            10 => assert!(lesson.contains("Run /model to switch models.")),
            _ => {}
        }
    }
    list(cap.screen("moved-10"), "l10-down");
    let closed = cap.screen("closed")["rows"].strings().join("\n");
    assert!(closed.contains("❯ /powerup") && closed.contains("⎿  Power-ups closed"));
    assert_eq!(
        probe.global_state()["powerupsUnlocked"].strings(),
        [
            "at-mentions",
            "modes",
            "undo",
            "background",
            "memory",
            "mcp",
            "automate",
            "subagents",
            "model-dial"
        ]
    );
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane"]
fn powerup_practice_and_restart() {
    let fx = common::fixture("terminal/powerup-frames-120x40.json");
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mut steps = open();
    steps.extend([
        keys("next", &["Down"]),
        keys("view", &["Enter"]),
        wait_for("try", "◆ try it"),
    ]);
    for (i, mode) in [
        "accept edits on",
        "plan mode on",
        "auto mode on",
        "  default",
        "accept edits on",
    ]
    .iter()
    .enumerate()
    {
        steps.push(keys(&format!("practice-{i}"), &["Shift+Tab"]));
        steps.push(wait_for(&format!("shift-{}", i + 1), mode));
    }
    steps.extend([keys("mark", &["Enter"]), wait_for("marked", "❯ ✔ Steer")]);
    close(&mut steps);
    let cap = probe.launch(&ws, (120, 40), &steps);
    for event in fx["practice"].array() {
        let label = event["step"].str();
        if label == "try" || label.starts_with("shift-") {
            for (i, want) in event["rows"].strings()[..5].iter().enumerate() {
                assert_eq!(row(cap.screen(label), 25 + i), *want, "{label}");
            }
        }
    }
    assert_eq!(
        probe.global_state()["powerupsUnlocked"],
        fx["partialPowerupsUnlocked"]
    );
    // Existing ids for hidden lessons neither inflate the total nor get discarded.
    probe.edit_global_state(|state| {
        let (_, ids) = state
            .iter_mut()
            .find(|(key, _)| key == "powerupsUnlocked")
            .unwrap();
        *ids = Json::parse(r#"["modes","cross-device"]"#);
    });
    let mut steps = open();
    steps.extend([
        keys("first", &["Enter"]),
        wait_for("demo", "◐ demo"),
        keys("mark", &["Enter"]),
        wait_for("marked", "2/9 done"),
    ]);
    close(&mut steps);
    let cap = probe.launch(&ws, (120, 40), &steps);
    assert_eq!(row(cap.screen("powerup"), 25), "  1/9 done");
    assert!(row(cap.screen("powerup"), 29).starts_with("  ❯ ◯ Talk"));
    assert!(row(cap.screen("powerup"), 30).starts_with("    ✔ Steer"));
    assert_eq!(
        probe.global_state()["powerupsUnlocked"].strings(),
        ["modes", "cross-device", "at-mentions"]
    );
    probe.assert_no_provider_request();
}

/// list-bindings-120x40.json: the recorded profiles, steps and rows.
fn bindings() -> Json {
    common::fixture("terminal/list-bindings-120x40.json")
}

/// Writes the recorded profile `name` as the profile's keybindings.json.
fn write_profile(probe: &Probe, name: &str) {
    let text = bindings()["profiles"][name].to_text();
    std::fs::write(probe.profile.join("keybindings.json"), text).unwrap();
}

/// The recorded rows of `step` in the first launch of `case`, following `sameAs`, with Ryuzi's
/// identity.
fn bound_rows(case: &str, step: &str) -> Vec<(usize, String)> {
    let fx = bindings();
    let launch = fx["launches"]
        .array()
        .iter()
        .find(|l| l["case"].str() == case)
        .unwrap();
    let steps = launch["steps"].array();
    let mut at = steps.iter().position(|s| s["step"].str() == step).unwrap();
    while let Some(Json::String(earlier)) = steps[at].get("sameAs") {
        at = steps
            .iter()
            .position(|s| s["step"].str() == earlier)
            .unwrap();
    }
    let Json::Object(rows) = &steps[at]["rows"] else {
        panic!("rows of {step}")
    };
    rows.iter()
        .map(|(n, text)| (n.parse().unwrap(), list_row(text.str())))
        .collect()
}

/// The recorded row of `step` that holds `words`.
fn bound_row(case: &str, step: &str, words: &str) -> String {
    bound_rows(case, step)
        .into_iter()
        .find(|(_, text)| text.contains(words))
        .unwrap_or_else(|| panic!("{case} {step}: no row with {words:?}"))
        .1
}

/// The row of `screen` that holds `words`.
fn shown_row(screen: &Json, words: &str) -> String {
    (0..40)
        .map(|n| row(screen, n))
        .find(|text| text.contains(words))
        .unwrap_or_else(|| panic!("no row with {words:?}"))
}

/// The focused choice or lesson of `screen`: the text after the pointer.
fn focused(screen: &Json) -> String {
    (0..40)
        .filter_map(|n| {
            row(screen, n)
                .split_once("❯ ")
                .map(|(_, rest)| rest.to_owned())
        })
        .find(|rest| rest.starts_with(['◯', '✔', '1', '2']))
        .expect("a focused row")
}

/// list-bindings-120x40.json, offer-select: with Select Down unbound, Ctrl+N bound to
/// select:previous, Ctrl+P to select:next and Ctrl+K Ctrl+E to select:accept, the offer, its
/// tour and /powerup move, accept and name their keys by the profile; Esc leaves a lesson and
/// closes the list.
#[test]
#[ignore = "pseudo-console lane"]
fn offer_tour_and_powerup_read_the_select_profile() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    write_profile(&probe, "select");
    let mut steps = onboard();
    steps.extend([
        wait_for("offer", "Learn the moves"),
        keys("down", &["Down"]),
        keys("ctrl-n", &["Ctrl+N"]),
        wait_for("previous", "❯ 2. Skip"),
        keys("ctrl-p", &["Ctrl+P"]),
        wait_for("next", "❯ 1. Take"),
        keys("prefix", &["Ctrl+K"]),
        keys("chord", &["Ctrl+E"]),
        wait_for("tour", "to view"),
        keys("tour-down", &["Down"]),
        keys("tour-ctrl-p", &["Ctrl+P"]),
        wait_for("tour-next", "❯ ◯ Steer"),
        keys("tour-ctrl-n", &["Ctrl+N"]),
        wait_for("tour-previous", "❯ ◯ Talk"),
        keys("tour-ctrl-p-2", &["Ctrl+P"]),
        wait_for("tour-next-2", "❯ ◯ Steer"),
        keys("tour-prefix", &["Ctrl+K"]),
        keys("tour-chord", &["Ctrl+E"]),
        wait_for("lesson", "to go back"),
        keys("lesson-esc", &["Esc"]),
        wait_for("back", "to view"),
        keys("list-esc", &["Esc"]),
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("type", "/powerup"),
        keys("submit", &["Enter"]),
        wait_for("powerup", "to view"),
        keys("pu-down", &["Down"]),
        keys("pu-ctrl-p", &["Ctrl+P"]),
        wait_for("pu-next", "❯ ◯ Steer"),
        keys("pu-prefix", &["Ctrl+K"]),
        keys("pu-chord", &["Ctrl+E"]),
        wait_for("pu-lesson", "to go back"),
        keys("pu-lesson-esc", &["Esc"]),
        wait_for("pu-back", "to view"),
    ]);
    close(&mut steps);
    let cap = launch(&probe, &ws, Some("step"), &steps);
    assert_eq!(focused(cap.screen("down")), "1. Take the tour");
    assert_eq!(focused(cap.screen("previous")), "2. Skip for now");
    assert_eq!(focused(cap.screen("next")), "1. Take the tour");
    // The chord's first key waits and changes nothing.
    assert_eq!(focused(cap.screen("prefix")), "1. Take the tour");
    let hint = bound_row("offer-select", "offer-chord-ctrle", "to navigate");
    assert_eq!(
        hint,
        "  ctrl+n/p to navigate · ctrl+k ctrl+e to view · Esc to close"
    );
    for label in ["tour", "back", "powerup", "pu-back"] {
        assert_eq!(shown_row(cap.screen(label), "to navigate"), hint, "{label}");
    }
    for label in ["tour", "tour-down", "tour-previous"] {
        assert!(focused(cap.screen(label)).starts_with("◯ Talk"), "{label}");
    }
    assert!(focused(cap.screen("pu-down")).starts_with("◯ Talk"));
    for label in ["lesson", "pu-lesson"] {
        let title = (0..40).any(|n| row(cap.screen(label), n) == "  Steer with modes");
        assert!(title, "{label}");
        assert_eq!(
            shown_row(cap.screen(label), "to go back"),
            bound_row("offer-select", "tour-chord-ctrle", "to go back")
        );
    }
    assert!(focused(cap.screen("back")).starts_with("◯ Steer"));
    assert_eq!(cap.exit_code(), 0);
    probe.assert_no_provider_request();
}

/// list-bindings-120x40.json, offeresc-select: Esc still skips the offer with the select profile.
#[test]
#[ignore = "pseudo-console lane"]
fn offer_esc_skips_with_the_select_profile() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    write_profile(&probe, "select");
    let mut steps = onboard();
    steps.extend([
        wait_for("offer", "Learn the moves"),
        keys("esc", &["Esc"]),
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let cap = launch(&probe, &ws, Some("step"), &steps);
    assert_eq!(cap.screen("composer")["buffer"].str(), "alternate");
    assert_eq!(cap.exit_code(), 0);
}

/// list-bindings-120x40.json, pukeys-default and offer-default: with the default profile the
/// list also moves with j, k, Home, End, Ctrl+N and Ctrl+P; PageUp and PageDown keep the focus on
/// the visible rows and Up on the first wraps to the last.
#[test]
#[ignore = "pseudo-console lane"]
fn powerup_list_takes_every_default_select_key() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mut steps = open();
    for (label, key, lesson) in [
        ("j", "j", "Steer"),
        ("k", "k", "Talk"),
        ("end", "End", "Dial"),
        ("home", "Home", "Talk"),
        ("ctrl-n", "Ctrl+N", "Steer"),
        ("ctrl-p", "Ctrl+P", "Talk"),
    ] {
        steps.push(if key.len() == 1 {
            text(&format!("send-{label}"), key)
        } else {
            keys(&format!("send-{label}"), &[key])
        });
        steps.push(wait_for(label, &format!("❯ ◯ {lesson}")));
    }
    steps.extend([
        keys("page-down", &["PageDown"]),
        keys("page-up", &["PageUp"]),
        keys("send-up", &["Up"]),
        wait_for("up", "❯ ◯ Dial"),
    ]);
    close(&mut steps);
    let cap = probe.launch(&ws, (120, 40), &steps);
    for label in ["page-down", "page-up"] {
        assert!(focused(cap.screen(label)).starts_with("◯ Talk"), "{label}");
    }
    assert_eq!(
        shown_row(cap.screen("up"), "to navigate"),
        bound_row("pukeys-default", "pu-07-up", "to navigate")
    );
    probe.assert_no_provider_request();
}

/// list-bindings-120x40.json, powerup-confirm: the list's Esc is the dialog's confirm:no, so with
/// Confirmation Esc unbound, Ctrl+U on confirm:no and Ctrl+K Ctrl+E on confirm:yes, Esc does
/// nothing, Ctrl+U closes the list and leaves a lesson, the chord marks a lesson done, and the
/// hints name those keys. The Settings Ctrl+E does nothing here.
#[test]
#[ignore = "pseudo-console lane"]
fn powerup_list_and_lesson_read_the_confirmation_profile() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    write_profile(&probe, "confirm");
    let mut steps = open();
    steps.extend([
        keys("esc", &["Esc"]),
        keys("ctrl-e", &["Ctrl+E"]),
        keys("view", &["Enter"]),
        wait_for("lesson", "to go back"),
        keys("lesson-esc", &["Esc"]),
        keys("lesson-ctrl-e", &["Ctrl+E"]),
        keys("lesson-ctrl-u", &["Ctrl+U"]),
        wait_for("back", "to view"),
        keys("view-again", &["Enter"]),
        wait_for("lesson-again", "to go back"),
        keys("prefix", &["Ctrl+K"]),
        keys("chord", &["Ctrl+E"]),
        wait_for("done", "❯ ✔ Talk"),
        keys("close", &["Ctrl+U"]),
        wait_for("closed", "Power-ups closed"),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch(&ws, (120, 40), &steps);
    let hint = bound_row("powerup-confirm", "powerup", "to navigate");
    assert_eq!(hint, "  ↑/↓ to navigate · Enter to view · ctrl+u to close");
    for label in ["powerup", "esc", "ctrl-e", "back", "done"] {
        assert_eq!(shown_row(cap.screen(label), "to navigate"), hint, "{label}");
    }
    let back = bound_row("powerup-confirm", "pu2-view", "to go back");
    assert_eq!(back, "  ctrl+k ctrl+e to mark done · ctrl+u to go back");
    for label in ["lesson", "lesson-esc", "lesson-ctrl-e", "prefix"] {
        assert_eq!(shown_row(cap.screen(label), "to go back"), back, "{label}");
    }
    assert_eq!(row(cap.screen("done"), 25), "  1/9 done");
    assert_eq!(
        probe.global_state()["powerupsUnlocked"].strings(),
        ["at-mentions"]
    );
    assert_eq!(cap.exit_code(), 0);
    probe.assert_no_provider_request();
}
