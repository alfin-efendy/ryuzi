//! A Model of the OpenAI Provider in the fullscreen shell at 120x40 on a Windows pseudo console,
//! driven through `tools/conpty-capture` (seam S2) against the Chat Completions route of
//! `tools/mock-provider` (S3): the user path of the Anthropic Provider, checked against the rows
//! the comparator's Anthropic path draws in fixtures/terminal/stream-two-chunks-120x40.json,
//! reply-rendering-120x40.json, three-prompts-120x40.json and error-400-120x40.json. The OpenAI
//! key is saved once through `/login openai`, the Model is named `openai::gpt-mock` at
//! launch, and its ID is sent unchanged (ADR 0001). A key saved that way is also what `auth
//! status` reports and `auth logout openai`, or a bare `auth logout` with the OpenAI Provider
//! active (ADR 0035), removes.
//!
//! Rows 36 to 39 (the composer and its footer, ADR 0018) and the comparator's identity in the
//! header are outside these entries; the spinner's verb, the completion row's verb, the elapsed
//! seconds and the clock are normalized as the fixtures say.
//!
//! It builds and runs `tools/conpty-capture`, so it runs only when asked for:
//! `cargo test --test terminal_openai -- --ignored --test-threads=1`.

#![cfg(windows)]

mod common;

use std::fs;

use common::json::Json;
use common::mock::MockProvider;
use common::shell::{
    keys, post, quick, row, sleep, text, wait_exit, wait_for, wait_for_within, Capture, Probe,
    Step, LOGO, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "gpt-mock";
/// The key saved for the OpenAI Provider; it must reach the mock as a bearer token only.
const KEY: &str = "sk-p09-openai-tty-key-NOT-REAL-0123456789abcdefghij";
/// The frames of the spinner, any of which may lead its row.
const SPINNER: &str = "·✢*✶✻✽";

/// A shell in fresh probe directories with the OpenAI Provider's key saved and its base URL at
/// `mock`, launched with `openai::gpt-mock` and run through `steps`.
fn launch(probe: &Probe, mock: &MockProvider, steps: &[Step]) -> Capture {
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let extra = [("OPENAI_BASE_URL", mock.openai_base_url())];
    probe.save_key(&workspace, "openai", "OpenAI", KEY, &extra);
    let selector = format!("openai::{MODEL}");
    probe.launch_with(&["--model", &selector], &workspace, SIZE, steps, &extra)
}

/// The mock's tick route, which releases `n` held events.
fn tick(mock: &MockProvider) -> String {
    format!("{}/__mock/tick?n=1", mock.base_url())
}

/// Requires `text` to be a completion row: '✻', a past verb, the seconds and the clock.
fn assert_completion(text: &str, context: &str) {
    assert!(
        text.starts_with("✻ ") && text.contains(" for ") && text.contains("s · done "),
        "{context}: not a completion row: {text:?}"
    );
}

/// Requires row 34 to be the spinner: a frame, the verb and '…', then with `tokens` the elapsed
/// seconds and '↓ N tokens'.
fn assert_spinner(screen: &Json, tokens: Option<u64>, context: &str) {
    let text = row(screen, 34);
    let mut chars = text.chars();
    let frame = chars.next().unwrap_or(' ');
    assert!(SPINNER.contains(frame), "{context}: no spinner: {text:?}");
    let rest: String = chars.collect();
    let (verb, after) = rest
        .split_once('…')
        .unwrap_or_else(|| panic!("{context}: no verb: {text:?}"));
    assert!(
        verb.starts_with(' ') && verb.len() > 1,
        "{context}: {text:?}"
    );
    match tokens {
        None => assert_eq!(after, "", "{context}: {text:?}"),
        Some(tokens) => {
            let seconds = after
                .strip_prefix(" (")
                .and_then(|rest| rest.strip_suffix(&format!("s · ↓ {tokens} tokens)")))
                .unwrap_or_else(|| panic!("{context}: {text:?}"));
            assert!(seconds.parse::<u64>().is_ok(), "{context}: {text:?}");
        }
    }
}

/// Compares a fixture step's rows above the composer with the screen: the comparator's header
/// rows as Ryuzi's (its name and version, the OpenAI Model's label, its logo before the
/// workspace), a completion row by its pattern, and every other row as written.
fn assert_fixture_rows(screen: &Json, rows: &Json, context: &str) {
    let Json::Object(rows) = rows else {
        panic!("{context}: rows is not an object")
    };
    for (index, text) in rows {
        let index: usize = index.parse().unwrap();
        let text = text.str();
        let shown = row(screen, index);
        let context = format!("{context}: row {index}");
        if index >= 36 {
            continue;
        } else if text.contains("{pastVerb}") {
            assert_completion(&shown, &context);
        } else if text.contains("Claude Code v") {
            assert_eq!(
                shown,
                format!("{} {PRODUCT} v{VERSION}", LOGO[0]),
                "{context}"
            );
        } else if text.contains("API Usage Billing") {
            let label = format!("{} {MODEL} · API Usage Billing", LOGO[1]);
            assert_eq!(shown, label, "{context}");
        } else if text.contains("~\\workspace") {
            assert!(
                shown.starts_with(LOGO[2].trim_end()),
                "{context}: {shown:?}"
            );
        } else {
            assert_eq!(shown, text.trim_end_matches(' '), "{context}");
        }
    }
}

/// The title requests share the Active Model but never offer tools.
fn main_requests(mock: MockProvider, count: usize) -> Vec<Json> {
    let (main, titles): (Vec<_>, Vec<_>) = mock.finish().into_iter().partition(|request| {
        Json::parse(request["bodyUtf8"].str())
            .get("tools")
            .is_some()
    });
    assert_eq!(titles.len(), count);
    for request in titles {
        assert_eq!(request["path"].str(), "/v1/chat/completions");
        assert_eq!(Json::parse(request["bodyUtf8"].str())["model"].str(), MODEL);
    }
    main
}

/// The main request a prompt sent: to the Chat Completions route, for the Model ID as named,
/// with the history and the prompt, and the saved key as a bearer token.
fn assert_chat_request(probe: &Probe, request: &Json, messages: &[(&str, &str)]) {
    assert_eq!(request["method"].str(), "POST");
    assert_eq!(request["path"].str(), "/v1/chat/completions");
    let body = Json::parse(request["bodyUtf8"].str());
    assert_eq!(body["model"].str(), MODEL);
    assert!(body["stream"].bool());
    assert_eq!(body["reasoning_effort"].str(), "none");
    assert_eq!(
        body["stream_options"],
        Json::parse(r#"{"include_usage":true}"#)
    );
    let sent: Vec<(&str, &str)> = body["messages"]
        .array()
        .iter()
        .map(|message| (message["role"].str(), message["content"].str()))
        .collect();
    assert_eq!(sent.len(), messages.len() + 4);
    let identity = format!("Ryuzi {VERSION}, interactive mode.");
    assert_eq!(sent[0], ("system", identity.as_str()));
    assert_eq!(
        sent[1],
        (
            "system",
            "You are Ryuzi, a coding agent that works in the user's terminal."
        )
    );
    assert_eq!(sent[2].0, "system");
    assert!(sent[2]
        .1
        .starts_with("You help the user with software engineering work"));
    assert_eq!(sent[3].0, messages[0].0);
    let reminder = sent[3]
        .1
        .strip_suffix(&format!("\n</system-reminder>\n\n{}", messages[0].1))
        .expect("the exact initial prompt follows the reminder");
    assert!(reminder.starts_with("<system-reminder>\nCommit and pull request attribution:"));
    // fixtures/background/subagent-run-120x40.json, first main request.
    let environment = format!(
        "# Environment\nRyuzi runs in this environment:\n - Primary working directory: {}\n - Is a git repository: false\n - Platform: win32\n\n{}\n\n{}",
        probe.dir("ws").display(),
        common::AGENT_TYPES,
        common::with_tasks(common::SHELL_ANNOUNCEMENT)
    );
    assert_eq!(sent[4], ("system", environment.as_str()));
    assert_eq!(&sent[5..], &messages[1..]);
    let tools: Vec<_> = body["tools"]
        .array()
        .iter()
        .map(|tool| {
            assert_eq!(tool["type"].str(), "function");
            tool["function"]["name"].str()
        })
        .collect();
    assert_eq!(tools, common::SHELL_OFFERED);
    let bearer = format!("Bearer {KEY}");
    let authorization = request["headers"]
        .array()
        .iter()
        .find(|pair| pair[0].str().eq_ignore_ascii_case("authorization"))
        .map(|pair| pair[1].str());
    assert_eq!(authorization, Some(bearer.as_str()));
}

fn exit_steps() -> [Step; 3] {
    [
        keys("exit-1", &["Ctrl+C"]),
        keys("exit-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ]
}

/// fixtures/terminal/stream-two-chunks-120x40.json with an OpenAI Model, each variant: the held
/// stream's chunks map to the fixture's events (the role chunk to message_start and
/// content_block_start, each content chunk to a text delta, the finish_reason chunk to
/// content_block_stop, the usage chunk to message_delta and [DONE] to message_stop). The spinner
/// counts the received text from the first content chunk (2, then 3 tokens), the reply is drawn
/// once, at the finish_reason, two rows below the prompt, and [DONE] draws the completion row
/// and ends the spinner. Both requests go to the OpenAI Provider.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_openai_reply_streams_as_the_two_chunk_fixture_at_120x40() {
    let fixture = common::fixture("terminal/stream-two-chunks-120x40.json");
    for variant in fixture["variants"].array() {
        let reply = variant["reply"].str();
        let context = format!("{reply:?}");
        let probe = Probe::new();
        let plan = format!("reply:{reply}");
        let mock = MockProvider::start_with(
            &probe.dir("mock"),
            &[
                "--reply",
                "ok",
                "--target-tools",
                "--manual-ticks",
                "--target-model",
                MODEL,
                "--respond",
                &plan,
            ],
        );
        let url = tick(&mock);
        let mut steps = vec![
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            sleep("idle", 500),
            text("type", "Say hello."),
            quick(keys("enter", &["Enter"])),
            quick(sleep("sent", 800)),
        ];
        for label in ["role", "first", "second", "finish", "usage", "done"] {
            steps.push(quick(post(&format!("tick-{label}"), &url)));
            steps.push(quick(sleep(label, 800)));
        }
        steps.push(sleep("settled", 500));
        steps.extend(exit_steps());
        let capture = launch(&probe, &mock, &steps);
        assert_eq!(capture.exit_code(), 0, "{context}");

        let echo = (6, "❯ Say hello.".to_owned());
        let blank = |rows: std::ops::RangeInclusive<usize>, screen: &Json, step: &str| {
            for index in rows {
                assert_eq!(row(screen, index), "", "{context} {step}: row {index}");
            }
        };
        for (step, tokens) in [
            ("sent", None),
            ("role", None),
            ("first", Some(2)),
            ("second", Some(3)),
        ] {
            let screen = capture.screen(step);
            assert_eq!(row(screen, echo.0), echo.1, "{context} {step}");
            assert_spinner(screen, tokens, &format!("{context} {step}"));
            blank(7..=33, screen, step);
        }
        let reply_rows = |screen: &Json, step: &str| {
            let Json::Object(rows) = &variant["replyRows"] else {
                panic!("replyRows")
            };
            for (index, text) in rows {
                let index: usize = index.parse().unwrap();
                assert_eq!(
                    row(screen, index),
                    text.str(),
                    "{context} {step}: row {index}"
                );
            }
        };
        for step in ["finish", "usage"] {
            let screen = capture.screen(step);
            assert_eq!(row(screen, echo.0), echo.1, "{context} {step}");
            reply_rows(screen, step);
            assert_spinner(screen, Some(3), &format!("{context} {step}"));
        }
        let completion = variant["completionRow"].integer() as usize;
        for step in ["done", "settled"] {
            let screen = capture.screen(step);
            assert_eq!(row(screen, echo.0), echo.1, "{context} {step}");
            reply_rows(screen, step);
            assert_completion(&row(screen, completion), &format!("{context} {step}"));
            assert_eq!(row(screen, completion - 1), "", "{context} {step}");
            blank(completion + 1..=34, screen, step);
        }
        let requests = main_requests(mock, 1);
        assert_eq!(requests.len(), 1, "{context}: {requests:?}");
        assert_chat_request(&probe, &requests[0], &[("user", "Say hello.")]);
        probe.assert_no_provider_request();
    }
}

/// The markdown reply of fixtures/terminal/reply-rendering-120x40.json (evidence
/// ee1ce2ba-7464-47d5-aa8a-35a88bf3bb91, sse/markdown.sse).
const MARKDOWN: &str = "# Release notes\n\nHere is **bold text**, *italic text* and `inline \
                        code` in one line.\n\n## Lists\n\n- First bullet\n- Second bullet with \
                        **bold**\n  - Nested bullet\n\n1. First step\n2. Second step\n3. Third \
                        step\n\n```python\ndef greet(name):\n    return f\"Hello, {name}!\"\n```\n\n\
                        | Name | Value |\n| --- | --- |\n| alpha | 1 |\n| beta | 22 |\n\nSee [the \
                        docs](https://example.com/docs) for more.";

/// fixtures/terminal/reply-rendering-120x40.json, markdown, with an OpenAI Model: the reply is
/// drawn rendered once its stream finishes; PageUp shows the rows above with the pill, PageDown
/// comes back.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_openai_markdown_reply_is_drawn_rendered_and_pages_at_120x40() {
    let fixture = common::fixture("terminal/reply-rendering-120x40.json");
    let variant = fixture["variants"]
        .array()
        .iter()
        .find(|variant| variant["variant"].str() == "markdown")
        .expect("the markdown variant");
    let fixture_steps = variant["steps"].array();
    let probe = Probe::new();
    let mock = MockProvider::start_with(&probe.dir("mock"), &["--reply", MARKDOWN]);
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("idle", 500),
        text("type", "Show the release notes."),
        quick(keys("enter", &["Enter"])),
        wait_for_within("done", "See the docs for more.", 20_000),
        sleep("settled", 600),
        keys("pageup", &["PageUp"]),
        keys("pagedown", &["PageDown"]),
    ];
    steps.extend(exit_steps());
    let capture = launch(&probe, &mock, &steps);
    assert_eq!(capture.exit_code(), 0);

    assert_fixture_rows(
        capture.screen("settled"),
        &fixture_steps[1]["rows"],
        "settled",
    );
    assert_fixture_rows(
        capture.screen("pageup"),
        &fixture_steps[2]["rows"],
        "PageUp",
    );
    assert_fixture_rows(
        capture.screen("pagedown"),
        &fixture_steps[4]["rows"],
        "PageDown",
    );
    let requests = main_requests(mock, 1);
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert_chat_request(&probe, &requests[0], &[("user", "Show the release notes.")]);
    probe.assert_no_provider_request();
}

/// The replies of fixtures/terminal/three-prompts-120x40.json: eight short paragraphs each.
fn paragraphs(name: &str) -> String {
    let paragraphs: Vec<String> = (1..=8)
        .map(|n| format!("Reply {name}, paragraph {n}."))
        .collect();
    paragraphs.join("\n\n")
}

/// fixtures/terminal/three-prompts-120x40.json with an OpenAI Model: each Turn adds its prompt,
/// its reply and its completion row, the view keeps the newest rows, and PageUp pages back. Each
/// request carries the exchanges before it, in order.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn three_openai_prompts_keep_the_newest_rows_and_page_up_at_120x40() {
    let fixture = common::fixture("terminal/three-prompts-120x40.json");
    let fixture_steps = fixture["variants"][0]["steps"].array();
    let replies = ["one", "two", "three"].map(paragraphs);
    let plans = replies.each_ref().map(|reply| format!("reply:{reply}"));
    let probe = Probe::new();
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--target-tools",
            "--respond",
            &plans[0],
            "--respond",
            &plans[1],
            "--respond",
            &plans[2],
        ],
    );
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("idle", 500),
    ];
    for (prompt, name) in [
        ("First prompt.", "one"),
        ("Second prompt.", "two"),
        ("Third prompt.", "three"),
    ] {
        steps.extend([
            text(&format!("type-{name}"), prompt),
            quick(keys(&format!("enter-{name}"), &["Enter"])),
            wait_for(
                &format!("reply-{name}"),
                &format!("Reply {name}, paragraph 8."),
            ),
            sleep(&format!("done-{name}"), 600),
        ]);
    }
    steps.extend([
        keys("pageup-1", &["PageUp"]),
        keys("pageup-2", &["PageUp"]),
        keys("bottom", &["Ctrl+End"]),
    ]);
    steps.extend(exit_steps());
    let capture = launch(&probe, &mock, &steps);
    assert_eq!(capture.exit_code(), 0);

    for (index, label) in [
        (1, "done-one"),
        (2, "done-two"),
        (3, "done-three"),
        (4, "pageup-1"),
        (5, "pageup-2"),
        (6, "bottom"),
    ] {
        assert_fixture_rows(capture.screen(label), &fixture_steps[index]["rows"], label);
    }
    let requests = main_requests(mock, 3);
    assert_eq!(requests.len(), 3, "{requests:?}");
    assert_chat_request(&probe, &requests[0], &[("user", "First prompt.")]);
    assert_chat_request(
        &probe,
        &requests[1],
        &[
            ("user", "First prompt."),
            ("assistant", &replies[0]),
            ("user", "Second prompt."),
        ],
    );
    assert_chat_request(
        &probe,
        &requests[2],
        &[
            ("user", "First prompt."),
            ("assistant", &replies[0]),
            ("user", "Second prompt."),
            ("assistant", &replies[1]),
            ("user", "Third prompt."),
        ],
    );
    probe.assert_no_provider_request();
}

/// A terminal error from the OpenAI endpoint, one prompt each, in the retry engine's displays (ADR 0040): a
/// 400 before streaming shows the API error notice under the prompt, as
/// fixtures/terminal/error-400-120x40.json draws it; a 401 is the result row right under the
/// prompt that fixtures/terminal/error-401-120x40.json draws; a 500 is the server-error notice,
/// wrapped at 120 columns; and a stream reset after its first content chunk shows the
/// dropped-connection row naming OPENAI_BASE_URL. The 401 and 500 each get one retry before
/// the mock refuses further attempts. Each Turn ends with one error display and no completion
/// row or reroute.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn openai_errors_show_one_display_each_at_120x40() {
    let probe = Probe::new();
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--target-tools",
            "--tick-ms",
            "50",
            "--respond",
            "status:400",
            "--respond",
            "status:401",
            "--respond",
            "status:401;x-should-retry=false",
            "--respond",
            "status:500",
            "--respond",
            "status:500;x-should-retry=false",
            "--respond",
            "reset:2",
        ],
    );
    let gateway = format!(
        "  temporary — try again in a moment. If it persists, check your inference gateway (127.0.0.1:{}).",
        mock.port()
    );
    // The rows under each prompt's echo.
    let prompts: [(&str, &[&str]); 4] = [
        (
            "Say hello.",
            &["", "∷ API Error: 400 mock-provider: invalid request"],
        ),
        (
            "Second.",
            &["  ⎿ \u{a0}Invalid API key · Fix external API key"],
        ),
        (
            "Third.",
            &[
                "",
                "∷ API Error: 500 The server had an error while processing your request. This is a \
                 server-side issue, usually",
                &gateway,
            ],
        ),
        (
            "Fourth.",
            &[
                "",
                "  ⎿ \u{a0}API Error: Connection dropped (ECONNRESET). Check the gateway set in \
                 OPENAI_BASE_URL, then try again.",
            ],
        ),
    ];
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("idle", 500),
    ];
    for (index, (prompt, shown)) in prompts.iter().enumerate() {
        let first = shown.iter().find(|text| !text.is_empty()).unwrap();
        let wanted = first.trim_start().trim_start_matches("⎿ \u{a0}");
        steps.extend([
            text(&format!("type-{index}"), prompt),
            quick(keys(&format!("enter-{index}"), &["Enter"])),
            wait_for(&format!("error-{index}"), wanted),
            sleep(&format!("shown-{index}"), 600),
        ]);
    }
    steps.extend(exit_steps());
    let capture = launch(&probe, &mock, &steps);
    assert_eq!(capture.exit_code(), 0);

    // fixtures/terminal/error-400-120x40.json's rows for the first prompt.
    let screen = capture.screen("shown-0");
    assert_eq!(row(screen, 6), "❯ Say hello.");
    assert_eq!(row(screen, 7), "");
    assert_eq!(row(screen, 8), prompts[0].1[1]);
    for index in 9..=34 {
        assert_eq!(row(screen, index), "", "row {index}");
    }
    let screen = capture.screen("shown-3");
    let rows: Vec<String> = (0..36).map(|index| row(screen, index)).collect();
    for (prompt, shown) in &prompts {
        let echo = format!("❯ {prompt}");
        let at = rows
            .iter()
            .position(|text| *text == echo)
            .unwrap_or_else(|| panic!("no echo of {prompt:?}: {rows:#?}"));
        for (offset, text) in shown.iter().enumerate() {
            assert_eq!(rows[at + 1 + offset], *text, "{prompt}, row {offset}");
        }
        let first = shown.iter().find(|text| !text.is_empty()).unwrap();
        assert_eq!(
            rows.iter().filter(|text| text.as_str() == *first).count(),
            1,
            "{prompt}"
        );
    }
    assert!(
        rows.iter().all(|text| !text.starts_with("✻ ")),
        "a completion row: {rows:#?}"
    );
    // "Say hello." asks for the title, and "Second." asks again with its text. Neither reply is
    // a title, so the two short prompts after them ask none
    // (title-cadence-120x40.json, unusable-twice).
    let requests = main_requests(mock, 2);
    let paths: Vec<&str> = requests
        .iter()
        .map(|request| request["path"].str())
        .collect();
    assert_eq!(paths, ["/v1/chat/completions"; 6]);
    for (first, retry) in [(1, 2), (3, 4)] {
        assert_eq!(requests[first]["bodyUtf8"], requests[retry]["bodyUtf8"]);
        assert_eq!(requests[first]["headers"], requests[retry]["headers"]);
    }
    assert_chat_request(&probe, &requests[0], &[("user", "Say hello.")]);
    probe.assert_no_provider_request();
}

/// `auth status` and `auth logout` read the build's Providers (rules; ADR 0035's line for
/// a named Provider): with only the OpenAI key saved through `/login openai`, `auth status`
/// reports the OpenAI Provider logged in with the managed key and exits 0. `auth logout
/// anthropic` leaves that key; `auth logout openai` removes it from the credentials file, and
/// `auth status` then exits 1. Neither command sends anything.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_saved_openai_key_is_reported_and_removed_by_the_auth_commands() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.save_key(&workspace, "openai", "OpenAI", KEY, &[]);
    let credentials = probe.profile.join("credentials.json");
    let saved = |provider: &str| {
        let text = fs::read_to_string(&credentials).unwrap();
        assert!(!text.contains(KEY), "the credentials file holds the key");
        Json::parse(&text).get(provider).is_some()
    };
    assert!(saved("openai"));
    assert!(!saved("anthropic"));
    // The probe's environment holds an Anthropic key; blank, it gives no access, so the saved
    // OpenAI key is the only one.
    let no_anthropic_key = [("ANTHROPIC_API_KEY", String::new())];
    let run = |args: &[&str]| {
        let output = probe.run_piped_with(args, &workspace, &no_anthropic_key);
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(!stdout.contains(KEY) && !stderr.contains(KEY));
        (stdout, stderr, output.status.code())
    };

    let (stdout, stderr, code) = run(&["auth", "status"]);
    let status = Json::parse(&stdout);
    assert!(status["loggedIn"].bool());
    // The comparator reports one account (fixtures/access/auth-status-env-key.json); Ryuzi
    // reports one entry per Provider of the build, Anthropic, OpenAI, Antigravity and OpenCode
    // Go, each with the comparator's per-account fields and the saved key's source.
    assert_eq!(
        status["providers"].to_text(),
        "[{\"id\":\"anthropic\",\"name\":\"Anthropic\",\"loggedIn\":false,\"authMethod\":\"none\",\
         \"loginExpiresAt\":null},{\"id\":\"openai\",\"name\":\"OpenAI\",\"loggedIn\":true,\
         \"authMethod\":\"api_key\",\"loginExpiresAt\":null,\"apiKeySource\":\"/login managed \
         key\"},{\"id\":\"antigravity\",\"name\":\"Antigravity\",\"loggedIn\":false,\
         \"authMethod\":\"none\",\"loginExpiresAt\":null},{\"id\":\"opencode-go\",\"name\":\
         \"OpenCode Go\",\"loggedIn\":false,\"authMethod\":\"none\",\"loginExpiresAt\":null}]"
    );
    assert_eq!((stderr.as_str(), code), ("", Some(0)));
    let managed = "OpenAI API key: /login managed key\n";
    assert_eq!(
        run(&["auth", "status", "--text"]),
        (managed.into(), String::new(), Some(0))
    );

    let line = |name: &str| format!("Successfully logged out from your {name} account.\n");
    assert_eq!(
        run(&["auth", "logout", "anthropic"]),
        (line("Anthropic"), String::new(), Some(0))
    );
    assert!(saved("openai"));
    assert_eq!(
        run(&["auth", "status", "--text"]),
        (managed.into(), String::new(), Some(0))
    );

    assert_eq!(
        run(&["auth", "logout", "openai"]),
        (line("OpenAI"), String::new(), Some(0))
    );
    assert!(!saved("openai"));
    assert_eq!(
        run(&["auth", "status", "--text"]),
        (
            "Not logged in. Run /login in ryuzi to authenticate.\n".into(),
            String::new(),
            Some(1)
        )
    );
    probe.assert_no_provider_request();
}

/// ADR 0035 with keys saved through `/login`: with both Providers' keys saved and no Model
/// configured, a bare `auth logout` disconnects nothing, lists both and exits 1. With the OpenAI
/// Model configured it removes the saved OpenAI key alone; then, with Anthropic the one Provider
/// connected, it removes the Anthropic key with the comparator's line. Nothing is sent.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_bare_auth_logout_removes_only_the_active_providers_saved_key() {
    const ANTHROPIC_KEY: &str = "sk-ant-api03-p09-saved-tty-key-NOT-REAL-0123456789abcdefghij";
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    // The probe's environment holds an Anthropic key; blank, it gives no access, so the saved
    // keys are the only ones.
    let no_anthropic_key = [("ANTHROPIC_API_KEY", String::new())];
    probe.save_key(&workspace, "openai", "OpenAI", KEY, &no_anthropic_key);
    probe.save_key(
        &workspace,
        "anthropic",
        "Anthropic",
        ANTHROPIC_KEY,
        &no_anthropic_key,
    );
    let credentials = probe.profile.join("credentials.json");
    let saved = |provider: &str| {
        let text = fs::read_to_string(&credentials).unwrap();
        assert!(!text.contains(KEY) && !text.contains(ANTHROPIC_KEY));
        Json::parse(&text).get(provider).is_some()
    };
    assert!(saved("openai") && saved("anthropic"));
    let run = |args: &[&str], extra: &[(&'static str, String)]| {
        let mut environment = no_anthropic_key.to_vec();
        environment.extend(extra.iter().cloned());
        let output = probe.run_piped_with(args, &workspace, &environment);
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        for key in [KEY, ANTHROPIC_KEY] {
            assert!(!stdout.contains(key) && !stderr.contains(key));
        }
        (stdout, stderr, output.status.code())
    };
    let line = |name: &str| format!("Successfully logged out from your {name} account.\n");

    // In the words of clearance, which ADR 0035's owner edit leaves to word.
    let listed = "Several providers are connected and none is active, so none was logged out:\n  \
                  Anthropic (anthropic)\n  OpenAI (openai)\nUse ryuzi auth logout \
                  <provider-id> or /logout <provider-id> to log out of one.\n";
    assert_eq!(
        run(&["auth", "logout"], &[]),
        (String::new(), listed.into(), Some(1))
    );
    assert!(saved("openai") && saved("anthropic"));

    let openai_model = [("ANTHROPIC_MODEL", format!("openai::{MODEL}"))];
    assert_eq!(
        run(&["auth", "logout"], &openai_model),
        (line("OpenAI"), String::new(), Some(0))
    );
    assert!(!saved("openai") && saved("anthropic"));
    assert_eq!(
        run(&["auth", "status", "--text"], &[]),
        (
            "Anthropic API key: /login managed key\n".into(),
            String::new(),
            Some(0)
        )
    );

    assert_eq!(
        run(&["auth", "logout"], &[]),
        (line("Anthropic"), String::new(), Some(0))
    );
    assert!(!saved("anthropic"));
    assert_eq!(
        run(&["auth", "status", "--text"], &[]),
        (
            "Not logged in. Run /login in ryuzi to authenticate.\n".into(),
            String::new(),
            Some(1)
        )
    );
    probe.assert_no_provider_request();
}
