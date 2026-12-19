//! Tool call rows wider than the screen, on a 120x40 pseudo console, against
//! fixtures/terminal/tool-call-rows-wide-120x40.json (f02-terminal-interaction R15).
#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, fixture_rows, keys, post, row, text, wait_for, Probe, PRODUCT, VERSION,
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
    input
        .to_text()
        .replace("{workspace}", &ws.display().to_string().replace('\\', "\\\\"))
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
        post(
            "release",
            &format!("{}/__mock/tick?n=100", mock.base_url()),
        ),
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
