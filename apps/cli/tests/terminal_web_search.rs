//! Exercise the three permission choices and cancellation on conhost.
#![cfg(windows)]

mod common;
#[path = "common/web_search.rs"]
mod web_search;
use web_search::{Service, ANSWER, BIRD, ENDPOINT};

use std::fs;

use common::json::Json;
use common::mock::{tool_use_script, MockProvider};
use common::shell::{
    assert_drawn_cursor, exit_by_ctrl_c_twice, keys, post, row, text, wait_for, Probe, PRODUCT,
    VERSION,
};

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn websearch_only_sends_the_query_after_approval_and_only_persists_choice_two() {
    // Owner decision 2026-12-14 adds a destination to web-tools-120x40.json and uses Exa.
    for (keys_to_press, allowed, saved, cli, openai) in [
        (&["Enter"][..], true, false, false, false),
        (&["Down", "Enter"], true, true, false, false),
        (&["Down", "Down", "Enter"], false, false, false, false),
        (&["Esc"], false, false, false, false),
        (&[], true, false, true, false),
        (&["Enter"], true, false, false, true),
        (&["Down", "Down", "Enter"], false, false, false, true),
    ] {
        let probe = Probe::new();
        let ws = probe.dir(r"home\ws");
        probe.seed_profile(&[&ws]);
        let service = Service::new(BIRD);
        let root = probe.dir("mock");
        let script = root.join("action.sse");
        fs::write(
            &script,
            if openai {
                web_search::openai_call()
            } else {
                tool_use_script(
                    "msg_search",
                    "toolu_search",
                    "WebSearch",
                    r#"{"query":"garden birds"}"#,
                )
            },
        )
        .unwrap();
        let mock = MockProvider::start_with(
            &root,
            &[
                "--target-tools",
                "--queue-events",
                script.to_str().unwrap(),
                "--reply",
                "Mock reply.",
            ],
        );
        let mut steps = Vec::new();
        if openai {
            steps.extend([
                wait_for("key", "Do you want to use this API key?"),
                keys("accept-key", &["Up", "Enter"]),
            ]);
        }
        steps.extend([
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("query", "Find a bird."),
            keys("submit", &["Enter"]),
        ]);
        let mut argv = vec!["--permission-mode", "default"];
        if openai {
            argv.extend(["--model", "openai::gpt-mock"]);
        }
        if cli {
            argv.extend(["--allowedTools", "WebFetch(domain:127.0.0.1)", "WebSearch"]);
        } else {
            steps.extend([
                wait_for("approval", "Do you want to proceed?"),
                post("no-search-yet", &format!("{}/assert-idle", service.url)),
                keys("decision", keys_to_press),
            ]);
        }
        steps.push(wait_for(
            "result",
            if allowed {
                "Did 1 search"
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
                ("OPENAI_BASE_URL", mock.openai_base_url()),
                (
                    "OPENAI_API_KEY",
                    if openai {
                        "dummy-openai-key".into()
                    } else {
                        String::new()
                    },
                ),
                (ENDPOINT, service.url.clone()),
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
            ],
        );
        assert_eq!(cap.exit_code(), 0);
        if !cli {
            let approval = cap.screen("approval");
            let no = (28..39).find(|i| row(approval, *i) == "   3. No").unwrap();
            let title = (25..no).find(|i| row(approval, *i) == " Tool use").unwrap();
            assert_eq!(row(approval, title - 1), "─".repeat(120));
            assert_eq!(
                row(approval, title + 1),
                " │ Ryuzi wants to search the web for: garden birds"
            );
            assert_eq!(row(approval, title + 2), "╌".repeat(120));
            assert_eq!(row(approval, title + 3), " Web Search(\"garden birds\")");
            assert_eq!(row(approval, title + 4), " Send query to Exa (mcp.exa.ai)");
            assert_eq!(row(approval, title + 5), "╌".repeat(120));
            assert_eq!(row(approval, title + 6), " Do you want to proceed?");
            assert_eq!(row(approval, title + 7), " ❯ 1. Yes");
            let saved_label = (title + 8..no)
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
            // Yes has focus, so the hint offers Tab to amend
            // (fixtures/authorization/web-tools-120x40.json, the WebSearch prompt's row 39).
            assert_eq!(row(approval, 39), " Esc to cancel · Tab to amend");
        }
        let mut requests = mock.finish();
        if openai {
            let title = Json::parse(requests.remove(0)["bodyUtf8"].str());
            assert_eq!(title["model"].str(), "gpt-mock");
            assert!(title.get("tools").is_none());
            assert!(title["messages"].to_text().contains("Find a bird."));
        }
        service.check(allowed, None, None);
        assert_eq!(requests.len(), if allowed { 2 } else { 1 });
        if allowed && openai {
            let continued = Json::parse(requests[1]["bodyUtf8"].str());
            let message = continued["messages"].array().last().unwrap();
            assert_eq!(message["role"].str(), "tool");
            assert_eq!(message["tool_call_id"].str(), "toolu_search");
            assert_eq!(message["content"].str(), ANSWER);
        } else if allowed {
            let continued = Json::parse(requests[1]["bodyUtf8"].str());
            let content = continued["messages"].array().last().unwrap()["content"].array();
            let result = content
                .iter()
                .find(|block| block["type"].str() == "tool_result")
                .unwrap();
            assert_eq!(result["tool_use_id"].str(), "toolu_search");
            assert_eq!(result["content"].str(), ANSWER);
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

/// Tab to amend on the WebSearch prompt (fixtures/authorization/web-tools-120x40.json offers it on
/// choices 1 and 3). Tab turns the focused Yes or No into an input, as on the Bash prompt
/// (bash-prompt-amend-120x40.json), with the generic tool prompt's placeholders (the comparator's
/// bundle; not measured on a screen). Yes with words searches and sends the words as a text block
/// after the search's result; No with words sends no search, refuses the call with the words and
/// the Turn goes on.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn websearch_amended_answers_send_the_users_words() {
    // Owner decision 2026-12-14 replaces the hosted call in web-tools-120x40.json.
    for (focus, placeholder, column, words, allowed) in [
        (
            &[][..],
            " ❯ 1. Yes, tell Ryuzi what to do next",
            11,
            "Then cite the pages.",
            true,
        ),
        (
            &["Down", "Down"],
            " ❯ 3. No, tell Ryuzi what to do differently",
            10,
            "Use the notes instead.",
            false,
        ),
    ] {
        let probe = Probe::new();
        let ws = probe.dir(r"home\ws");
        probe.seed_profile(&[&ws]);
        let service = Service::new(BIRD);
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
            wait_for("approval", "Do you want to proceed?"),
        ];
        if !focus.is_empty() {
            steps.push(keys("focus", focus));
        }
        steps.extend([
            keys("amend", &["Tab"]),
            text("words", words),
            keys("decision", &["Enter"]),
            wait_for("complete", "Mock reply."),
        ]);
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(
            &["--permission-mode", "default"],
            &ws,
            (120, 40),
            &steps,
            &[
                (ENDPOINT, service.url.clone()),
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
            ],
        );
        assert_eq!(cap.exit_code(), 0);
        let amend = cap.screen("amend");
        let choice = (28..39)
            .find(|i| row(amend, *i) == placeholder)
            .unwrap_or_else(|| panic!("no row {placeholder:?}"));
        assert_eq!(row(amend, 39), " Esc to cancel");
        assert_drawn_cursor(amend, choice, column, placeholder);
        let typed = cap.screen("words");
        let label = &placeholder[..placeholder.find(',').unwrap()];
        assert_eq!(row(typed, choice), format!("{label}, {words}"));
        let requests = mock.finish();
        service.check(allowed, None, None);
        assert_eq!(requests.len(), 2);
        let continued = Json::parse(requests.last().unwrap()["bodyUtf8"].str());
        let content = continued["messages"].array().last().unwrap()["content"].array();
        let at = content
            .iter()
            .position(|block| block["type"].str() == "tool_result")
            .unwrap();
        let result = &content[at];
        assert_eq!(result["tool_use_id"].str(), "toolu_search");
        if allowed {
            assert_eq!(result["content"].str(), ANSWER);
            let said = &content[at + 1];
            assert_eq!(said["type"].str(), "text");
            assert_eq!(said["text"].str(), words);
            assert_eq!(content.len(), at + 2);
            // The words follow the search's rows as a prompt row (Ryuzi's own placing, after the
            // Bash case of bash-prompt-amend-120x40.json; not measured for a search).
            let done = cap.screen("complete");
            let receipt = (0..38)
                .find(|i| row(done, *i) == "  ⎿ \u{a0}Did 1 search")
                .expect("the search's receipt");
            assert_eq!(row(done, receipt + 2), format!("❯ {words}"));
        } else {
            assert_eq!(
                result["content"].str(),
                format!(
                    "The user doesn't want to proceed with this tool use. The tool use was \
                     rejected (eg. if it was a file edit, the new_string was NOT written to the \
                     file). To tell you how to proceed, the user said:\n{words}"
                )
            );
            assert!(result["is_error"].bool());
        }
        assert!(!ws.join(r".ryuzi\settings.local.json").exists());
    }
}
