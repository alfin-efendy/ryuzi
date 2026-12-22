//! Coordinator mode in a local terminal (F12 R65): the shell ignores RYUZI_COORDINATOR_MODE and
//! the variables beside it, as the comparator's local interactive mode ignores its own
//! (tests/fixtures/background/coordinator-120x40.json, base-tty and coord-tty), driven through
//! `tools/conpty-capture` (seam AS2). Print mode's coordinator is tests/print/coordinator.rs's.

#![cfg(windows)]

mod common;

use common::mock::MockProvider;
use common::shell::{exit_by_ctrl_c_twice, keys, text, wait_for, Probe};
use serde_json::Value;

const MODEL: &str = "claude-opus-5-5";

/// The request of the Turn that one prompt starts in the shell, launched with `env`, without its
/// metadata and with the launch's own workspace as `<ws>`.
fn turn_request(env: &[(&'static str, String)]) -> Value {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "DONE-29");
    let mut extra = vec![("ANTHROPIC_BASE_URL", mock.base_url())];
    extra.extend_from_slice(env);
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("prompt", "Check the note."),
        keys("submit", &["Enter"]),
        wait_for("reply", "DONE-29"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&["--model", MODEL], &ws, (120, 40), &steps, &extra);
    assert_eq!(capture.exit_code(), 0);
    assert!(capture.waited("reply"));
    let requests = mock.finish();
    let mut bodies = requests.iter().map(|request| {
        serde_json::from_str::<Value>(request["bodyUtf8"].str()).expect("a JSON body")
    });
    let mut body = bodies
        .find(|body| {
            body["tools"]
                .as_array()
                .is_some_and(|tools| !tools.is_empty())
        })
        .expect("the Turn's request");
    body.as_object_mut().unwrap().remove("metadata");
    let folder = ws.to_string_lossy().replace('\\', "\\\\");
    serde_json::from_str(&body.to_string().replace(&folder, "<ws>")).unwrap()
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_shell_ignores_coordinator_mode() {
    let ordinary = turn_request(&[]);
    let switched = turn_request(&[
        ("RYUZI_COORDINATOR_MODE", "1".to_owned()),
        ("RYUZI_COORDINATOR_EXTRA_TOOLS", "Read".to_owned()),
        ("RYUZI_COORDINATOR_SKILL_GUIDANCE", "1".to_owned()),
    ]);
    let names: Vec<&str> = switched["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"Bash") && names.contains(&"Edit"),
        "{names:?}"
    );
    assert_eq!(switched, ordinary);
}
