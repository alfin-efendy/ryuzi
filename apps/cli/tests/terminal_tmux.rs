#![cfg(windows)]
//! The notice of a shell inside a tmux session, with the packaged binary on a pseudo console: the
//! replay of fixtures/background/tmux-hints-120x40.json. The comparator's `CLAUDE_CODE_TMUX_*`
//! variables are read as `RYUZI_TMUX_*` (ADR 0004), and its name in the conflict explanation is
//! Ryuzi's (ADR 0001).

mod common;

use common::json::Json;
use common::mock::MockProvider;
use common::shell::{
    exit_by_ctrl_c_twice, keys, row, wait_for, wait_gone, Capture, Probe, Step, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
const HIDDEN: &str = "1 more notice hidden (ctrl+o to expand)";

fn case<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    (fixture["cases"].array().iter())
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"))
}

fn recorded(case: &Json, snapshot: &str, index: usize) -> String {
    case["snapshots"][snapshot][index.to_string().as_str()]
        .str()
        .replace("Claude uses", "Ryuzi uses")
}

/// A shell with the recorded case's variables, read after `steps`.
fn launch(case: &Json, settings: &str, steps: Vec<Step>) -> Capture {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(settings);
    let mock = MockProvider::start(&probe.dir("mock"), "unused");
    let mut env = vec![("ANTHROPIC_BASE_URL", mock.base_url())];
    for (theirs, ours) in [
        ("CLAUDE_CODE_TMUX_SESSION", "RYUZI_TMUX_SESSION"),
        ("CLAUDE_CODE_TMUX_PREFIX", "RYUZI_TMUX_PREFIX"),
        (
            "CLAUDE_CODE_TMUX_PREFIX_CONFLICTS",
            "RYUZI_TMUX_PREFIX_CONFLICTS",
        ),
    ] {
        if let Some(value) = case["env"].get(theirs) {
            env.push((ours, value.str().to_owned()));
        }
    }
    let mut all = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    all.extend(steps);
    all.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &workspace, SIZE, &all, &env);
    assert_eq!(capture.exit_code(), 0);
    probe.assert_no_provider_request();
    capture
}

/// Alone, the notice stands under the header: the ordinary hint, and the doubled prefix when the
/// prefix conflicts. Without a session there is none.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn tmux_notice_under_the_header() {
    let fixture = common::fixture("background/tmux-hints-120x40.json");
    for name in ["t-alone", "t-alone-true"] {
        let case = case(&fixture, name);
        let capture = launch(case, "{}", vec![wait_for("notice", "tmux session:")]);
        let screen = capture.screen("notice");
        assert_eq!(row(screen, 5), recorded(case, "start", 5), "{name}");
    }
    let unset = launch(
        case(&fixture, "t-unset"),
        "{}",
        vec![
            keys("open", &["Ctrl+O"]),
            wait_for("detailed", "detailed transcript"),
            keys("close", &["Ctrl+O"]),
            wait_gone("closed", "detailed transcript"),
        ],
    );
    assert!(unset.output_time_of("tmux session:", 0).is_none());
}

/// Beside another information notice it is counted as hidden, and the detailed transcript shows
/// it. A `false` conflict value shows the plain hint.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn tmux_notice_behind_another_notice() {
    let fixture = common::fixture("background/tmux-hints-120x40.json");
    let case = case(&fixture, "t-false");
    let capture = launch(
        case,
        r#"{"companyAnnouncements": ["Ship on Friday."]}"#,
        vec![
            wait_for("folded", HIDDEN),
            keys("open", &["Ctrl+O"]),
            wait_for("detailed", "tmux session:"),
            keys("close", &["Ctrl+O"]),
            wait_gone("closed", "detailed transcript"),
        ],
    );
    let folded = capture.screen("folded");
    assert_eq!(row(folded, 5), "▎ Ship on Friday.");
    assert_eq!(row(folded, 6), format!("  {HIDDEN}"));
    let detailed = capture.screen("detailed");
    assert_eq!(row(detailed, 6), "");
    assert_eq!(row(detailed, 7), recorded(case, "detailed", 10));
}
