//! P25. Exercise the three permission choices and cancellation on conhost.
#![cfg(windows)]

mod common;

use std::fs;

use common::json::Json;
use common::mock::{tool_use_script, MockProvider};
use common::shell::{exit_by_ctrl_c_twice, keys, row, text, wait_for, Probe, PRODUCT, VERSION};

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn websearch_only_sends_the_query_after_approval_and_only_persists_choice_two() {
    for (keys_to_press, allowed, saved, cli) in [
        (&["Enter"][..], true, false, false),
        (&["Down", "Enter"], true, true, false),
        (&["Down", "Down", "Enter"], false, false, false),
        (&["Esc"], false, false, false),
        (&[], true, false, true),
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
        ];
        let mut argv = vec!["--permission-mode", "default"];
        if cli {
            argv.extend(["--allowedTools", "WebFetch(domain:127.0.0.1)", "WebSearch"]);
        } else {
            steps.extend([
                wait_for("approval", "Do you want to proceed?"),
                keys("decision", keys_to_press),
            ]);
        }
        steps.push(wait_for(
            "result",
            if allowed {
                "Did no searches"
            } else {
                "Interrupted"
            },
        ));
        if allowed {
            steps.push(wait_for("complete", "Mock reply."));
        }
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(
            &argv,
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
            ],
        );
        assert_eq!(cap.exit_code(), 0);
        if !cli {
            let approval = cap.screen("approval");
            let no = (28..39).find(|i| row(approval, *i) == "   3. No").unwrap();
            let title = (27..no).find(|i| row(approval, *i) == " Tool use").unwrap();
            assert_eq!(row(approval, title - 1), "─".repeat(120));
            assert_eq!(
                row(approval, title + 1),
                " │ Ryuzi wants to search the web for: garden birds"
            );
            assert_eq!(row(approval, title + 2), "╌".repeat(120));
            assert_eq!(row(approval, title + 3), " Web Search(\"garden birds\")");
            assert_eq!(row(approval, title + 4), "╌".repeat(120));
            assert_eq!(row(approval, title + 5), " Do you want to proceed?");
            assert_eq!(row(approval, title + 6), " ❯ 1. Yes");
            let saved_label = (title + 7..no)
                .map(|i| row(approval, i).trim().to_owned())
                .collect::<Vec<_>>()
                .join(" ");
            assert_eq!(
                saved_label,
                format!(
                    "2. Yes, and don't ask again for Web Search commands in {}",
                    ws.display()
                )
            );
            assert_eq!(row(approval, 39), " Esc to cancel");
        }
        let requests = mock.finish();
        assert_eq!(requests.len(), if allowed { 3 } else { 1 });
        if allowed {
            let search = Json::parse(requests[1]["bodyUtf8"].str());
            assert_eq!(
                search,
                Json::parse(concat!(
                    r#"{"model":"claude-opus-5-5","system":"Use web search to answer the query. Cite the pages you rely on.","#,
                    r#""messages":[{"role":"user","content":[{"type":"text","text":"Perform a web search for the query: garden birds"}]}],"#,
                    r#""tools":[{"type":"web_search_20250305","name":"web_search","max_uses":8}],"#,
                    r#""tool_choice":{"type":"auto"},"max_tokens":32000,"stream":true}"#,
                ))
            );
            let continued = Json::parse(requests[2]["bodyUtf8"].str());
            let content = continued["messages"].array().last().unwrap()["content"].array();
            let result = content
                .iter()
                .find(|block| block["type"].str() == "tool_result")
                .unwrap();
            assert_eq!(result["tool_use_id"].str(), "toolu_search");
            assert_eq!(result["content"].str(), concat!(
                "Web search results for query: \"garden birds\"\n\nMock reply.\n\n\n",
                "REMINDER: You MUST include the sources above in your response to the user using markdown hyperlinks.",
            ));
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
