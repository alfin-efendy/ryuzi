use std::time::{Duration, Instant};

use serde_json::Value;

use super::*;
use crate::adapters::input::tui::view::Entry;

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/wheel-scroll-120x40.json"
    ))
    .unwrap()
}

/// The recorded row `at` of `rows`, with the user settings file the Session names.
fn recorded(rows: &Value, at: usize) -> String {
    rows[at.to_string()]
        .as_str()
        .unwrap()
        .replace("{userSettings}", "~\\.ryuzi\\settings.json")
}

const PATH: &str = "~\\.ryuzi\\settings.json";
const TERMINAL: &str = "Windows console · Windows · Windows Terminal";

#[test]
fn the_variable_is_read_as_parse_float_reads_it() {
    for (value, rows) in [
        (None, 3.0),
        (Some(""), 3.0),
        (Some("1"), 1.0),
        (Some("5"), 5.0),
        (Some("0"), 3.0),
        (Some("abc"), 3.0),
        (Some("30"), 20.0),
        (Some("20.5"), 20.0),
        (Some(" 2.5x"), 2.5),
        (Some("\u{85}5"), 3.0),
        (Some("\u{feff}5"), 5.0),
        (Some("-1"), 3.0),
        (Some("-0"), 3.0),
        (Some("+4"), 4.0),
        (Some("1e1"), 10.0),
        (Some("1e"), 1.0),
        (Some(".5"), 0.5),
        (Some("5."), 5.0),
        (Some("0x10"), 3.0),
        (Some("Infinity"), 20.0),
        (Some("NaN"), 3.0),
        (Some("."), 3.0),
        (Some("\u{a0}\u{2028}5"), 5.0),
        (Some("-Infinity"), 3.0),
        (Some("+Infinityx"), 20.0),
        (Some("5.e-1x"), 0.5),
        (Some("-.5"), 3.0),
        (Some("1e400"), 20.0),
        (Some("1e-400"), 3.0),
    ] {
        assert_eq!(speed(value, AUTO), rows, "{value:?}");
    }
}

/// The notches of each recorded variant, at the harness's write times on a controlled clock, move
/// the transcript by the recorded rows. The reference read two bursts a moment later than the
/// harness wrote them, which moved them one row further or less than the write times give.
#[test]
fn recorded_notches_replay_on_a_controlled_clock() {
    let fixture = fixture();
    let start = Instant::now();
    let mut off_by_one = Vec::new();
    for variant in fixture["series"]["variants"].as_array().unwrap() {
        let name = variant["name"].as_str().unwrap();
        let accel = variant["settings"]["wheelScrollAccelerationEnabled"] != false;
        let mut curve = Curve::new(speed(variant["env"].as_str(), AUTO), accel, false);
        for (index, step) in fixture["series"]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            let label = step["label"].as_str().unwrap();
            let recorded = &variant["steps"][label];
            let at = start + Duration::from_secs(10 * (index as u64 + 1));
            let mut moved = 0i64;
            for (offset, dir) in recorded["at"]
                .as_array()
                .unwrap()
                .iter()
                .zip(recorded["dirs"].as_array().unwrap())
            {
                let now = at + Duration::from_millis(offset.as_u64().unwrap());
                let up = dir.as_i64() == Some(-1);
                let rows = curve.rows(up, now) as i64;
                moved += if up { -rows } else { rows };
            }
            let delta = recorded["delta"].as_i64().unwrap();
            if moved != delta {
                assert_eq!((moved - delta).abs(), 1, "{name} {label}");
                off_by_one.push(format!("{name} {label}"));
            }
        }
    }
    assert_eq!(off_by_one, ["envabc s2", "env30 s2"]);
}

#[test]
fn a_new_speed_starts_the_curve_again() {
    let start = Instant::now();
    let mut wheel = Wheel::default();
    assert_eq!(wheel.rows(true, start), 3);
    assert_eq!(wheel.rows(true, start + Duration::from_millis(30)), 8);
    wheel.set_variable(Some("5".into()));
    assert_eq!(wheel.variable(), Some("5"));
    assert_eq!(wheel.rows(true, start + Duration::from_millis(60)), 5);
    // Without acceleration a notch moves the speed's rows, and one read in the same moment one.
    let mut off = Wheel::new(Some("5".into()), false, false);
    assert_eq!(off.rows(false, start), 5);
    assert_eq!(off.rows(false, start + Duration::from_millis(48)), 5);
    assert_eq!(off.rows(false, start + Duration::from_millis(49)), 1);
}

#[test]
fn the_dialog_draws_its_recorded_rows() {
    let fixture = fixture();
    let open = &fixture["dialog"]["open"];
    let dialog = Dialog::open(&Wheel::default(), TERMINAL.into(), true);
    let rows = dialog.rows(120, 40);
    let expected: Vec<String> = (28..40).map(|at| recorded(open, at)).collect();
    assert_eq!(rows, expected);
}

#[test]
fn arrows_change_the_speed_at_once_and_enter_saves_it() {
    let fixture = fixture();
    let save = &fixture["save"];
    let mut dialog = Dialog::open(&Wheel::default(), TERMINAL.into(), true);
    for (key, label, value) in [(Key::Right, "right1", "4"), (Key::Right, "right2", "5")] {
        assert_eq!(dialog.key(key), Some(Decision::Live(Some(value.into()))));
        let rows = dialog.rows(120, 40);
        for at in 31..34 {
            assert_eq!(rows[at - 28], recorded(&save[label], at), "{label} {at}");
        }
    }
    let saved = Some("5".to_owned());
    assert_eq!(dialog.key(Key::Enter), Some(Decision::Save(saved.clone())));
    assert_eq!(
        format!("  ⎿ \u{a0}{}", dialog.saved(&saved, PATH)),
        recorded(&save["save"]["rows"], 34)
    );
    // Reopened with the saved speed.
    let reopened = Dialog::open(&Wheel::new(saved, true, false), TERMINAL.into(), true);
    assert_eq!(reopened.rows(120, 40)[3], recorded(&save["reopen"], 31));
}

#[test]
fn escape_puts_back_the_speed_the_dialog_found() {
    let fixture = fixture();
    let cancel = &fixture["cancel"];
    let mut dialog = Dialog::open(&Wheel::default(), TERMINAL.into(), true);
    for (label, value) in [("left1", "2"), ("left2", "1")] {
        assert_eq!(
            dialog.key(Key::Left),
            Some(Decision::Live(Some(value.into())))
        );
        let rows = dialog.rows(120, 40);
        assert_eq!(rows[3], recorded(&cancel[label], 31), "{label}");
        assert_eq!(rows[4], recorded(&cancel[label], 32), "{label}");
    }
    // The first stop is the last one Left reaches.
    assert_eq!(dialog.key(Key::Left), None);
    let Some(Decision::Cancel(restored, row)) = dialog.key(Key::Esc) else {
        panic!("Esc cancels")
    };
    assert_eq!(restored, None);
    assert_eq!(
        format!("  ⎿ \u{a0}{row}"),
        recorded(&cancel["cancel"]["rows"], 34)
    );
    // Esc puts back a variable the dialog found set.
    let mut found = Dialog::open(
        &Wheel::new(Some("20".into()), true, false),
        TERMINAL.into(),
        true,
    );
    assert_eq!(found.key(Key::Home), Some(Decision::Live(Some("1".into()))));
    assert_eq!(found.key(Key::End), Some(Decision::Live(Some("10".into()))));
    assert!(matches!(found.key(Key::Esc), Some(Decision::Cancel(Some(v), _)) if v == "20"));
}

#[test]
fn r_resets_to_auto_and_enter_removes_the_saved_speed() {
    let fixture = fixture();
    let reset = &fixture["reset"];
    let mut dialog = Dialog::open(
        &Wheel::new(Some("4".into()), true, false),
        TERMINAL.into(),
        true,
    );
    assert_eq!(dialog.rows(120, 40)[3], recorded(&reset["reopen"], 31));
    assert_eq!(dialog.key(Key::Char('r')), Some(Decision::Live(None)));
    let rows = dialog.rows(120, 40);
    assert_eq!(rows[3], recorded(&reset["reset"], 31));
    assert_eq!(rows[4], recorded(&reset["reset"], 32));
    assert_eq!(dialog.key(Key::Enter), Some(Decision::Save(None)));
    assert_eq!(
        format!("  ⎿ \u{a0}{}", dialog.saved(&None, PATH)),
        recorded(&reset["save2"]["rows"], 34)
    );
}

/// The speed row each recorded variable opens with, and what Enter saves when the variable is
/// unset (auto, removed) or set to a value the dialog reads as auto's (saved as that number).
#[test]
fn each_variable_opens_the_dialog_at_its_recorded_speed() {
    let fixture = fixture();
    for variant in fixture["series"]["variants"].as_array().unwrap() {
        let name = variant["name"].as_str().unwrap();
        let wheel = Wheel::new(variant["env"].as_str().map(str::to_owned), true, false);
        let mut dialog = Dialog::open(&wheel, TERMINAL.into(), true);
        assert_eq!(
            dialog.rows(120, 40)[3],
            variant["dialogSpeed"].as_str().unwrap(),
            "{name}"
        );
        let result = variant["result"].as_str().unwrap();
        let row = match variant["close"].as_str().unwrap() {
            "Enter" => {
                let Some(Decision::Save(saved)) = dialog.key(Key::Enter) else {
                    panic!("{name}: Enter saves")
                };
                dialog.saved(&saved, PATH)
            }
            _ => match dialog.key(Key::Esc) {
                Some(Decision::Cancel(_, row)) => row,
                other => panic!("{name}: {other:?}"),
            },
        };
        assert_eq!(
            format!("  ⎿ \u{a0}{row}"),
            result.replace("{userSettings}", PATH),
            "{name}"
        );
    }
}

#[test]
fn the_scroll_test_is_two_hundred_numbered_rows_under_its_title() {
    let fixture = fixture();
    let ruler = ruler(200);
    assert_eq!(ruler.len(), 201);
    assert_eq!(ruler[0], recorded(&fixture["ruler"]["up10"], 27));
    // At the bottom the dialog's top rule follows the 200th row.
    let open = &fixture["dialog"]["open"];
    let bottom: Vec<String> = (0..28).map(|at| recorded(open, at)).collect();
    assert_eq!(ruler[201 - 28..], bottom[..]);
    assert_eq!(recorded(&fixture["save"]["feel"], 27), ruler[195]);
}

#[test]
fn the_terminal_row_names_the_console_the_platform_and_windows_terminal() {
    let wt = |name: &str| (name == "WT_SESSION").then(|| "0".to_owned());
    assert_eq!(terminal(wt, "windows"), TERMINAL);
    assert_eq!(terminal(|_| None, "windows"), "Windows console · Windows");
    assert_eq!(terminal(|_| None, "linux"), "terminal · Linux");
    let vscode = |name: &str| match name {
        "TERM_PROGRAM" => Some("vscode".to_owned()),
        "TERM_PROGRAM_VERSION" => Some("1.99.0".to_owned()),
        _ => None,
    };
    assert_eq!(
        terminal(vscode, "macos"),
        "VS Code 1.99.0 · macOS · high-rate wheel events"
    );
}

#[test]
fn high_rate_terminals_have_a_distinct_wheel_default() {
    for (version, high_rate) in [
        ("1.91.9", false),
        ("1.92.0", true),
        ("1.104.1-insider", true),
        ("1.105.0", false),
        ("1.99", false),
        // `_` reads three runs of digits and weighs them 1e6, 1e3 and 1.
        ("+1.92.0", false),
        ("1.91.1000", true),
        ("1.104.1000", false),
    ] {
        let vars = |name: &str| match name {
            "TERM_PROGRAM" => Some("vscode".into()),
            "TERM_PROGRAM_VERSION" => Some(version.into()),
            _ => None,
        };
        assert_eq!(
            terminal(vars, "windows").contains("high-rate"),
            high_rate,
            "{version}"
        );
    }
    for (key, value) in [
        ("CURSOR_TRACE_ID", ""),
        ("VSCODE_GIT_ASKPASS_MAIN", "cursor/askpass"),
    ] {
        let vars = |name: &str| (name == key).then(|| value.to_owned());
        assert!(terminal(vars, "windows").contains("high-rate"), "{key}");
    }
}

#[test]
fn high_rate_reports_triple_only_after_forty_milliseconds() {
    for accel in [true, false] {
        let mut wheel = Wheel::new(None, accel, true);
        let start = Instant::now();
        assert_eq!(wheel.rows(true, start), 3);
        assert_eq!(wheel.rows(false, start + Duration::from_millis(40)), 1);
        assert_eq!(wheel.rows(false, start + Duration::from_millis(81)), 3);
        wheel.set_variable(Some("0.75".into()));
        assert_eq!(wheel.rows(false, start + Duration::from_millis(82)), 2);
        wheel.set_variable(None);
        assert_eq!(wheel.rows(true, start + Duration::from_millis(83)), 3);
    }
}

/// The reference's Session holds 13 messages after a first Turn and 3 more for each later Turn or
/// local command: three Turns show the scroll test, four do not (turns launches).
#[test]
fn three_turns_show_the_scroll_test_and_four_do_not() {
    let turn = |k: usize| {
        [
            Entry::Submitted {
                line: format!("Prompt {k}."),
                result: Vec::new(),
            },
            Entry::reply(format!("Reply {k}.")),
            Entry::Row("✻ Worked for 0s · done 1:50 AM".into()),
        ]
    };
    let turns = |count: usize| (1..=count).flat_map(turn).collect::<Vec<_>>();
    let fixture = fixture();
    for (count, launch) in fixture["turns"]["launches"].as_object().unwrap() {
        let count: usize = count.parse().unwrap();
        assert_eq!(
            messages(&turns(count)) < 20,
            launch["ruler"] == true,
            "{count} turns"
        );
    }
    assert_eq!(messages(&[]), 0);
    // One Turn and a /scroll-speed result: 16.
    let mut once = turns(1);
    once.push(Entry::Submitted {
        line: "/scroll-speed".into(),
        result: vec!["Scroll speed unchanged".into()],
    });
    assert_eq!(messages(&once), 16);
    // A grouped tool row holds one use and one result for each call it folds.
    let call = crate::adapters::input::tui::grouped::Folded {
        id: String::new(),
        kind: crate::adapters::input::tui::grouped::Kind::Search,
        path: None,
        failed: false,
        detail: None,
    };
    once.push(Entry::Group(vec![call.clone(), call]));
    assert_eq!(messages(&once), 20);
}

/// A failed Edit is a tool call like any other: its use and its result (chunk-8zjhzam1.js counts
/// its message list).
#[test]
fn a_failed_change_counts_its_call_and_its_result() {
    let failed = Entry::FileError {
        rows: vec!["● Update(note.txt)".into()],
        path: "note.txt".into(),
        error: "Error: String to replace not found in file.".into(),
        lines: None,
    };
    assert_eq!(messages(&[failed]), 2);
}
