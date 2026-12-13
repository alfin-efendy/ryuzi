//! P25. Exercise the three permission choices and cancellation on conhost.
#![cfg(windows)]

mod common;

use std::fs;

use common::mock::{tool_use_script, MockProvider};
use common::shell::{exit_by_ctrl_c_twice, keys, text, wait_for, Probe, PRODUCT, VERSION};

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn websearch_only_sends_the_query_after_approval_and_only_persists_choice_two() {
    for (keys_to_press, allowed, saved) in [
        (&["Enter"][..], true, false),
        (&["Down", "Enter"], true, true),
        (&["Down", "Down", "Enter"], false, false),
        (&["Esc"], false, false),
    ] {
        let probe = Probe::new();
        let ws = probe.dir(r"home\ws");
        probe.seed_profile(&[&ws]);
        let root = probe.dir("mock");
        let script = root.join("action.sse");
        fs::write(
            &script,
            tool_use_script(
                "msg_search",
                "toolu_search",
                "WebSearch",
                r#"{"query":"garden birds"}"#,
            ),
        )
        .unwrap();
        let mock = MockProvider::start_with(
            &root,
            &[
                "--queue-events",
                script.to_str().unwrap(),
                "--reply",
                "Mock reply.",
            ],
        );
        let mut steps = vec![
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("query", "Find a bird."),
            keys("submit", &["Enter"]),
            wait_for("approval", "wants to search the web for: garden birds"),
            wait_for("target", "Web Search(\"garden birds\")"),
            keys("decision", keys_to_press),
            wait_for(
                "result",
                if allowed {
                    "Did no searches"
                } else {
                    "Interrupted"
                },
            ),
        ];
        if allowed {
            steps.push(wait_for("complete", "Mock reply."));
        }
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(
            &["--permission-mode", "default"],
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
            ],
        );
        assert_eq!(cap.exit_code(), 0);
        let requests = mock.finish();
        assert_eq!(requests.len(), if allowed { 3 } else { 1 });
        if allowed {
            assert!(requests[1]["bodyUtf8"]
                .str()
                .contains("web_search_20250305"));
            assert!(requests[2]["bodyUtf8"].str().contains("toolu_search"));
        }
        let file = ws.join(r".ryuzi\settings.local.json");
        assert_eq!(file.exists(), saved);
        if saved {
            let settings: serde_json::Value =
                serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
            assert_eq!(
                settings["permissions"]["allow"],
                serde_json::json!(["WebSearch"])
            );
        }
    }
}
