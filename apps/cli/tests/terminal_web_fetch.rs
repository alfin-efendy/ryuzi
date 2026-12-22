//! WebFetch's authorization, receipt and saved domain on a Windows pseudo console.
#![cfg(windows)]

mod common;

use std::fs;
use std::io::Write;

use common::fetch::FetchReceiver;
use common::json::Json;
use common::mock::{tool_use_script, MockProvider};
use common::shell::{
    assert_rows, exit_by_ctrl_c_twice, keys, row, text, wait_for, Probe, PRODUCT, VERSION,
};

const MODEL: &str = "claude-opus-5-5";
const HELPER: &str = "fixture-helper";
const ASK: &str = r#"{"permissions":{"ask":["WebFetch(domain:127.0.0.1)"]}}"#;
const SAVED: &str = "{\n  \"permissions\": {\n    \"allow\": [\n      \"WebFetch(domain:127.0.0.1)\"\n    ]\n  }\n}\n";
const SAVED_WITH_ASK: &str = "{\n  \"permissions\": {\n    \"ask\": [\n      \"WebFetch(domain:127.0.0.1)\"\n    ],\n    \"allow\": [\n      \"WebFetch(domain:127.0.0.1)\"\n    ]\n  }\n}\n";

fn completed() -> String {
    [
        r#"{"type":"message_start","message":{"id":"msg_done","content":[],"usage":{"input_tokens":12}}}"#,
        r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":"Fetch complete."}}"#,
        r#"{"type":"content_block_stop","index":0}"#,
        r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":4}}"#,
        r#"{"type":"message_stop"}"#,
    ]
    .into_iter()
    .map(|data| format!("event: {}\ndata: {data}\n\n", Json::parse(data)["type"].str()))
    .collect()
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn webfetch_approval_stays_scoped_and_only_choice_two_saves_the_domain() {
    for (case, focus, decision, ask_source, cli) in [
        ("once", 1, "Enter", None, false),
        ("remember", 2, "Enter", None, false),
        ("no", 3, "Enter", None, false),
        ("escape", 1, "Esc", None, false),
        ("user ask", 2, "Enter", Some("user settings"), false),
        (
            "local ask",
            2,
            "Enter",
            Some("project local settings"),
            false,
        ),
        ("command line grant", 1, "Enter", None, true),
    ] {
        let probe = Probe::new();
        let ws = probe.dir(r"home\ws");
        let root = probe.dir("mock");
        probe.seed_profile(&[&ws]);
        let project = ws.join(".ryuzi");
        let local = project.join("settings.local.json");
        let user = probe.dir("profile").join("settings.json");
        if ask_source == Some("user settings") {
            fs::write(&user, ASK).unwrap();
        } else if ask_source.is_some() {
            fs::create_dir(&project).unwrap();
            fs::write(&local, ASK).unwrap();
        }

        let allowed = cli || (focus < 3 && decision == "Enter");
        let saved = focus == 2;
        let second = allowed && !cli;
        let reused = saved && ask_source.is_none();
        let receiver = FetchReceiver::new();
        let url = receiver.url("https", "/page.html");
        let ca = root.join("ca.pem");
        fs::write(&ca, &receiver.cert).unwrap();
        let mut receiver = Some(receiver);
        let server = allowed.then(|| receiver.take().unwrap().receive(|_, stream| {
            let body = format!("The marker is heron.{}", " ".repeat(133));
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        }, 1));

        let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
        for (at, script) in [
            tool_use_script(
                "msg_first",
                "toolu_fetch_first",
                "WebFetch",
                &serde_json::json!({"url": url, "prompt": "Summarize the page."}).to_string(),
            ),
            completed(),
            tool_use_script(
                "msg_second",
                "toolu_fetch_second",
                "WebFetch",
                &serde_json::json!({"url": url, "prompt": "Read it again."}).to_string(),
            ),
            completed(),
        ]
        .into_iter()
        .enumerate()
        .take(if second { 4 } else { 2 })
        {
            let file = root.join(format!("queued-{at}.sse"));
            fs::write(&file, script).unwrap();
            args.extend([
                "--queue-events".to_owned(),
                file.to_string_lossy().into_owned(),
            ]);
        }
        let args: Vec<_> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&root, &args);
        let mut steps = vec![
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("prompt", "Fetch the page."),
            keys("submit", &["Enter"]),
        ];
        let mut launch = vec!["--permission-mode", "default"];
        if cli || ask_source.is_some() {
            launch.extend(["--allowedTools", "WebFetch(domain:127.0.0.1)", "WebSearch"]);
        }
        if !cli {
            steps.push(wait_for(
                "approval",
                "Do you want to allow Ryuzi to fetch this content?",
            ));
            if focus > 1 {
                steps.push(keys("focus", &vec!["Down"; focus - 1]));
            }
            steps.push(keys("decision", &[decision]));
        }
        if allowed {
            steps.push(wait_for("first receipt", "Received 153 bytes (200 OK)"));
            steps.push(wait_for("first answer", "Fetch complete."));
        } else {
            steps.push(wait_for(
                "refused",
                "Interrupted · What should Ryuzi do instead?",
            ));
        }
        if second {
            steps.extend([
                text("second", "Fetch it again."),
                keys("submit second", &["Enter"]),
            ]);
            if reused {
                steps.push(wait_for("second receipt", "Received 153 bytes (200 OK)"));
                steps.push(wait_for("second answer", "Fetch complete."));
            } else {
                steps.extend([
                    wait_for("second approval", "prompt: Read it again."),
                    keys("refuse second", &["Esc"]),
                    wait_for(
                        "second refused",
                        "Interrupted · What should Ryuzi do instead?",
                    ),
                ]);
            }
        }
        steps.extend(exit_by_ctrl_c_twice());

        let capture = probe.launch_with(
            &launch,
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", MODEL.to_owned()),
                ("ANTHROPIC_SMALL_FAST_MODEL", format!("anthropic::{HELPER}")),
                ("SSL_CERT_FILE", ca.to_string_lossy().into_owned()),
            ],
        );
        assert_eq!(capture.exit_code(), 0, "{case}");
        if !cli {
            let screen = capture.screen("approval");
            let at = if ask_source.is_some() { 24 } else { 27 };
            assert_rows(
                screen,
                &[
                    (at, "─".repeat(120)),
                    (at + 1, " Fetch".into()),
                    (
                        at + 2,
                        " Ryuzi wants to fetch content from 127.0.0.1".into(),
                    ),
                    (at + 4, "╌".repeat(120)),
                    (at + 5, format!(" url: {url}")),
                    (at + 6, " prompt: Summarize the page.".into()),
                    (at + 7, "╌".repeat(120)),
                    (
                        36,
                        " Do you want to allow Ryuzi to fetch this content?".into(),
                    ),
                    (37, " ❯ 1. Yes".into()),
                    (38, "   2. Yes, and don't ask again for 127.0.0.1".into()),
                    (
                        39,
                        "   3. No, and tell Ryuzi what to do differently (esc)".into(),
                    ),
                ],
                case,
            );
            if let Some(source) = ask_source {
                assert_eq!(
                    row(screen, 33),
                    format!(" Rule WebFetch(domain:127.0.0.1) from {source} says to ask.")
                );
                assert_eq!(row(screen, 34), " /permissions to update rules");
            }
            if focus > 1 {
                assert!(
                    row(capture.screen("focus"), 36 + focus).starts_with(&format!(" ❯ {focus}. "))
                );
            }
        }
        if allowed {
            assert_eq!(
                row(capture.screen("first receipt"), 9),
                "  ⎿ \u{a0}Received 153 bytes (200 OK)",
                "{case}"
            );
            assert!(server.unwrap().join().unwrap()[0].starts_with("GET /page.html "));
        } else {
            assert_eq!(
                row(capture.screen("refused"), 9),
                "  ⎿ \u{a0}Interrupted · What should Ryuzi do instead?",
                "{case}"
            );
            receiver.unwrap().assert_idle();
        }

        let bodies: Vec<_> = mock
            .finish()
            .into_iter()
            .map(|request| Json::parse(request["bodyUtf8"].str()))
            .collect();
        // Each typed prompt starts a title request, distinct from the WebFetch summaries.
        let (titles, bodies): (Vec<_>, Vec<_>) = bodies.into_iter().partition(|body| {
            body["model"].str() == HELPER
                && body["messages"][0]["content"][0]["text"]
                    .str()
                    .contains("Fetch ")
        });
        assert_eq!(titles.len(), if second { 2 } else { 1 });
        assert!(titles[0]["messages"][0]["content"][0]["text"]
            .str()
            .contains("Fetch the page."));
        if second {
            assert!(titles[1]["messages"][0]["content"][0]["text"]
                .str()
                .contains("Fetch it again."));
        }
        assert_eq!(
            bodies.len(),
            if reused {
                6
            } else if second {
                4
            } else if allowed {
                3
            } else {
                1
            },
            "{case}"
        );
        for index in if reused {
            vec![1, 4]
        } else if allowed {
            vec![1]
        } else {
            vec![]
        } {
            let body = &bodies[index];
            assert_eq!(body["model"].str(), HELPER);
            assert!(body
                .get("tools")
                .is_none_or(|tools| tools.array().is_empty()));
            let messages = body["messages"].array();
            assert_eq!(messages.len(), 1);
            let summary = messages[0]["content"][0]["text"].str();
            assert!(summary.contains("The marker is heron."));
            assert!(summary.contains(if index == 1 {
                "Summarize the page."
            } else {
                "Read it again."
            }));
        }
        assert_eq!(local.exists(), saved);
        let excludes = probe.dir("home").join(r".config\git\ignore");
        if saved {
            assert_eq!(
                fs::read_to_string(local).unwrap(),
                if ask_source == Some("project local settings") {
                    SAVED_WITH_ASK
                } else {
                    SAVED
                }
            );
            assert_eq!(
                fs::read_to_string(excludes).unwrap(),
                "**/.ryuzi/settings.local.json\n"
            );
        } else {
            assert!(!excludes.exists());
        }
    }
}
