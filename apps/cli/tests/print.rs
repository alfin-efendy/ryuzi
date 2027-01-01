//! Print mode with piped streams: the prompt on stdin or as an argument, text and JSON results,
//! the input and option errors with stderr read or closed, the Model from `--model`, the
//! environment or the settings files, the no-model line (ADR 0020) and the temporary root
//! (ADR 0019), checked against the print fixtures (seams S1 and S3).
//! The reply comes from the Anthropic Messages adapter, configured from the environment and run
//! against `tools/mock-provider` (ADR 0008).

#[cfg(windows)]
#[path = "common/agent_gates.rs"]
mod agent_gates;
#[cfg(windows)]
#[path = "print/agents.rs"]
mod agents;
#[cfg(windows)]
#[path = "print/batch_command.rs"]
mod batch_command;
mod common;
#[path = "print/concurrency.rs"]
mod concurrency;
#[cfg(windows)]
#[path = "print/coordinator.rs"]
mod coordinator;
#[path = "print/cron.rs"]
mod cron;
#[path = "print/debug.rs"]
mod debug;
#[path = "print/hooks.rs"]
mod hooks;
#[cfg(windows)]
#[path = "print/limits.rs"]
mod limits;
#[cfg(windows)]
#[path = "print/mcp_questions.rs"]
mod mcp_questions;
#[path = "print/mcp_scopes.rs"]
mod mcp_scopes;
#[cfg(windows)]
#[path = "print/mcp_task_check.rs"]
mod mcp_task_check;
#[cfg(windows)]
#[path = "print/mcp_tasks.rs"]
mod mcp_tasks;
#[path = "print/messaging.rs"]
mod messaging;
#[path = "print/mock_session.rs"]
mod mock_session;
#[cfg(windows)]
#[path = "print/monitor.rs"]
mod monitor;
#[cfg(windows)]
#[path = "print/observers.rs"]
mod observers;
#[path = "print/proactivity.rs"]
mod proactivity;
#[cfg(windows)]
#[path = "print/progress.rs"]
mod progress;
#[cfg(windows)]
#[path = "print/reader_gone.rs"]
mod reader_gone;
#[cfg(windows)]
#[path = "print/resume.rs"]
mod resume;
#[cfg(windows)]
#[path = "print/stdin.rs"]
mod stdin;
#[path = "print/structured_output.rs"]
mod structured_output;
#[cfg(windows)]
#[path = "print/subagent_worktree.rs"]
mod subagent_worktree;
#[cfg(windows)]
#[path = "print/switches.rs"]
mod switches;
#[cfg(windows)]
#[path = "print/teammates.rs"]
mod teammates;
#[cfg(windows)]
#[path = "print/teams.rs"]
mod teams;
#[path = "print/unfinished_reply.rs"]
mod unfinished_reply;
#[path = "print/wakeup.rs"]
mod wakeup;
#[path = "print/workflow_model.rs"]
mod workflow_model;
#[path = "print/workflow_switches.rs"]
mod workflow_switches;

#[path = "print/deep_research.rs"]
mod deep_research;
#[path = "print/workflow.rs"]
mod workflow;
#[path = "print/workflow_agent_types.rs"]
mod workflow_agent_types;
#[path = "print/workflow_agents.rs"]
mod workflow_agents;
#[path = "print/workflow_commands.rs"]
mod workflow_commands;
#[path = "print/workflow_effort.rs"]
mod workflow_effort;
#[cfg(windows)]
#[path = "print/workflow_isolation.rs"]
mod workflow_isolation;
#[path = "print/workflow_journal.rs"]
mod workflow_journal;
#[cfg(windows)]
#[path = "print/workflow_names.rs"]
mod workflow_names;
#[cfg(windows)]
#[path = "print/workflow_paths.rs"]
mod workflow_paths;
#[path = "print/workflow_plugins.rs"]
mod workflow_plugins;
#[cfg(windows)]
#[path = "print/workflow_resume.rs"]
mod workflow_resume;
#[cfg(windows)]
#[path = "print/workflow_stagger.rs"]
mod workflow_stagger;
#[cfg(windows)]
#[path = "print/workflow_stop.rs"]
mod workflow_stop;
#[cfg(windows)]
#[path = "print/worktree.rs"]
mod worktree;
#[cfg(windows)]
#[path = "print/worktree_cleanup.rs"]
mod worktree_cleanup;
#[cfg(windows)]
#[path = "print/worktree_tools.rs"]
mod worktree_tools;
#[path = "print/yield_poll.rs"]
mod yield_poll;

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use common::json::{quote, Json};
use common::mock::MockProvider;
use common::FreshDirs;

/// The dummy key the adapter is given; it must reach the mock unchanged and nothing else.
const DUMMY_KEY: &str = "sk-ant-mock-not-a-real-key";

/// The comparator's identity headers that Ryuzi does not send (ADR 0017), by the fixture's
/// `identity.undecided.headers` names; a final `*` stands for any rest of the name.
fn identity_headers(fixture: &Json) -> Vec<String> {
    match &fixture["identity"]["undecided"]["headers"] {
        Json::Object(members) => members.iter().map(|(name, _)| name.clone()).collect(),
        other => panic!("identity headers: {other:?}"),
    }
}

/// `-p` with the prompt on stdin: the reply and LF on stdout, from one streamed request whose last
/// user text block is the prompt, trailing LF included.
#[test]
fn print_stdin_text_against_the_mock_provider() {
    let fixture = common::fixture("print/stdin-text.json");
    let expected = &fixture["expected"];
    let run = Run::print(&fixture, Some(expected["request"]["model"].str()));

    run.assert_streams(expected);
    assert_eq!(run.stdout(), expected["stdoutUtf8"].str());
    run.assert_request(&fixture);
    let body = Json::parse(run.requests[0]["bodyUtf8"].str());
    assert_eq!(
        body["max_tokens"].integer(),
        expected["request"]["max_tokens"].integer()
    );
    run.assert_entries(expected);
}

/// `-p "<prompt>" --output-format json`: one compact JSON object and LF, with the measured keys in
/// order. Timings and IDs are normalized. Where the comparator takes a value from its built-in
/// catalog and price list, Ryuzi reports ADR 0020's.
#[test]
fn print_json_result_against_the_mock_provider() {
    let fixture = common::fixture("print/json-result.json");
    let expected = &fixture["expected"];
    let model = expected["request"]["model"].str();
    let run = Run::print(&fixture, Some(model));

    run.assert_streams(expected);
    assert_json_result(run.stdout(), &expected["stdoutJsonTemplate"], model);
    run.assert_request(&fixture);
    run.assert_entries(expected);
}

fn dead_turn_worker(format: &str, failure: &str) -> String {
    let dirs = FreshDirs::new();
    let mock = MockProvider::start_with(dirs.harness(), &[]);
    let mut command = dirs.command(&["-p", "hello", "--output-format", format]);
    if format == "stream-json" {
        command.arg("--verbose");
    }
    let output = command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("RYUZI_TEST_TURN_WORKER", failure)
        .output()
        .unwrap();
    assert!(mock.finish().is_empty());
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

const STOPPED: &str = "API Error: The stream stopped before the reply was complete.";

#[test]
fn print_dead_turn_worker_text() {
    assert_eq!(dead_turn_worker("text", "drop"), format!("{STOPPED}\n"));
}

#[test]
fn print_dead_turn_worker_panic() {
    assert_eq!(dead_turn_worker("text", "panic"), format!("{STOPPED}\n"));
}

/// The panic stays off stderr but keeps its cause in the debug log.
#[test]
fn print_dead_turn_worker_panic_is_in_the_debug_log() {
    let dirs = FreshDirs::new();
    let mock = MockProvider::start_with(dirs.harness(), &[]);
    let log = dirs.dir("config").join("debug.txt");
    let output = dirs
        .command(&["-p", "hello", "--debug-file", log.to_str().unwrap()])
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("RYUZI_TEST_TURN_WORKER", "panic")
        .output()
        .unwrap();
    assert!(mock.finish().is_empty());
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let text = std::fs::read_to_string(&log).unwrap();
    assert!(
        text.contains("[ERROR] Turn worker panicked: ") && text.contains("test Turn worker panic"),
        "{text}"
    );
}

fn assert_failed_result(result: &Json) {
    assert_eq!(result["type"].str(), "result");
    assert_eq!(result["subtype"].str(), "success");
    assert!(result["is_error"].bool());
    assert_eq!(result["terminal_reason"].str(), "api_error");
    assert_eq!(result["result"].str(), STOPPED);
}

#[test]
fn print_dead_turn_worker_json() {
    assert_failed_result(&Json::parse(&dead_turn_worker("json", "drop")));
}

#[test]
fn print_dead_turn_worker_stream_json() {
    let stdout = dead_turn_worker("stream-json", "drop");
    let records: Vec<_> = stdout.lines().map(Json::parse).collect();
    assert_eq!(records.len(), 3, "{stdout}");
    assert_eq!(records[0]["subtype"].str(), "init");
    assert_eq!(records[1]["type"].str(), "assistant");
    assert_eq!(records[1]["message"]["content"][0]["text"].str(), STOPPED);
    assert_failed_result(&records[2]);
}

/// The retry engine's scripted cases run with the same isolated profile and loopback provider as Run::with.
fn scripted_print(argv: &[String], stdin: &str, plans: &[&str], glob_replies: usize) -> Run {
    scripted_with_settings(argv, stdin, plans, glob_replies, None)
}

fn scripted_with_settings(
    argv: &[String],
    stdin: &str,
    plans: &[&str],
    glob_replies: usize,
    settings: Option<&str>,
) -> Run {
    let dirs = FreshDirs::new();
    if let Some(settings) = settings {
        std::fs::write(dirs.dir("config").join("settings.json"), settings).unwrap();
    }
    let scripts: Vec<_> = (1..=glob_replies)
        .map(|n| {
            let path = dirs.harness().join(format!("glob-{n}.sse"));
            let events = common::mock::tool_use_script(
                &format!("msg_c01_{n:06}"),
                &format!("toolu_c01_{n:06}"),
                "Glob",
                r#"{"pattern":"*.txt"}"#,
            );
            std::fs::write(&path, events).unwrap();
            path
        })
        .collect();
    let mut args = Vec::new();
    for script in &scripts {
        args.extend(["--queue-events", script.to_str().unwrap()]);
    }
    for plan in plans {
        args.extend(["--respond", plan]);
    }
    let mock = MockProvider::start_with(dirs.harness(), &args);
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    Run {
        output: feed(&mut command, stdin),
        port: mock.port(),
        requests: mock.finish(),
        dirs,
    }
}

/// Runs `argv` with `stdin` against a mock whose one queued reply is `text` with `message_id`;
/// the mock's default reply is `ok` and its target model `claude-opus-5-5`, as the fixtures
/// that queue a text turn record it.
fn run_queued(argv: &[String], stdin: &str, text: &str, message_id: &str) -> Run {
    let dirs = FreshDirs::new();
    let queue = dirs.harness().join("queue-1.sse");
    std::fs::write(&queue, common::mock::text_script(message_id, text)).unwrap();
    let mock = MockProvider::start_with(
        dirs.harness(),
        &[
            "--reply",
            "ok",
            "--target-model",
            "claude-opus-5-5",
            "--queue-events",
            queue.to_str().unwrap(),
        ],
    );
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    let output = feed(&mut command, stdin);
    let port = mock.port();
    let requests = mock.finish();
    Run {
        output,
        requests,
        port,
        dirs,
    }
}

#[test]
fn print_limits_reject_invalid_numbers_and_unpriced_budgets_before_dispatch() {
    for (name, index) in [("max-turns", 5), ("max-budget-usd", 4)] {
        let fixture = common::fixture(&format!("print/{name}.json"));
        let case = &fixture["cases"][index];
        let run = Run::with(&case["argv"].strings(), "", Some("claude-opus-5-5"));
        run.assert_streams(&case["expect"]);
        assert_eq!(run.stdout(), "");
        run.assert_no_request();
        run.dirs.assert_untouched();
    }
    for value in ["-1", "NaN", "inf", "1e999"] {
        let run = Run::with(
            &strings(&["-p", "Hello", "--max-budget-usd", value]),
            "",
            Some("main"),
        );
        assert_eq!(run.output.status.code(), Some(1));
        assert!(run
            .stderr()
            .contains("--max-budget-usd must be a number greater than 0"));
        run.assert_no_request();
    }
    // ADR 0020's unknown cost cannot enforce even a positive budget.
    let fixture = common::fixture("print/max-budget-usd.json");
    for case in &fixture["cases"].array()[..4] {
        let run = Run::with(&case["argv"].strings(), "", Some("claude-opus-5-5"));
        assert_eq!(run.output.status.code(), Some(1));
        assert!(run.stderr().contains("Cannot enforce --max-budget-usd"));
        assert_eq!(run.stdout(), "");
        run.assert_no_request();
        run.dirs.assert_untouched();
    }
}

const PRICED: &str = r#"{"modelPricing":{"anthropic::claude-opus-5-5":{"inputUsdPerMillion":4,"outputUsdPerMillion":20}}}"#;

#[test]
fn print_budget_reports_the_answering_models_cost_and_stops_at_equality() {
    let fixture = common::fixture("print/max-budget-usd.json");
    let case = &fixture["cases"][1];
    let mut argv = case["argv"].strings();
    // 12 input tokens at $4/M plus 5 output tokens at $20/M is exactly $0.000148.
    argv[3] = "0.000148".into();
    let run = scripted_with_settings(&argv, "", &[], 0, Some(PRICED));
    assert_eq!(run.requests.len(), 1, "{}", run.stderr());
    assert!(run.requests[0]["bodyUtf8"]
        .str()
        .contains("USD budget: $0/$0.000148; $0.000148 remaining"));
    assert_eq!(run.output.status.code(), Some(1));
    assert_eq!(run.stderr(), "");
    let result: serde_json::Value = serde_json::from_str(run.stdout()).unwrap();
    assert_eq!(
        result
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        case["expect"]["stdoutJson"]["keysInOrder"].strings()
    );
    assert_eq!(result["subtype"], "error_max_budget_usd");
    assert_eq!(result["terminal_reason"], "budget_exhausted");
    assert_eq!(result["errors"][0], "Reached maximum budget ($0.000148)");
    assert_eq!(result["stop_reason"], "end_turn");
    assert_eq!(result["num_turns"], 1);
    assert_eq!(result["usage"]["input_tokens"], 0);
    assert_eq!(result["usage"]["output_tokens"], 0);
    assert_eq!(result["total_cost_usd"], 0.000148);
    let model = &result["modelUsage"]["claude-opus-5-5"];
    assert_eq!(model["inputTokens"], 12);
    assert_eq!(model["outputTokens"], 5);
    assert_eq!(model["costUSD"], 0.000148);
    assert_eq!(model["costBasis"], "list");
}

#[test]
fn print_budget_stops_before_tool_results_and_updates_the_remaining_amount() {
    let fixture = common::fixture("print/max-budget-usd.json");
    for case in &fixture["cases"].array()[2..4] {
        let run = scripted_with_settings(&case["argv"].strings(), "", &[], 1, Some(PRICED));
        run.assert_streams(&case["expect"]);
        assert_eq!(run.requests.len(), 1);
        let journal = run
            .dirs
            .entries("config")
            .into_iter()
            .find(|p| p.ends_with(".jsonl"))
            .unwrap();
        let text = std::fs::read_to_string(run.dirs.dir("config").join(journal)).unwrap();
        assert!(
            text.contains("tool_use") && !text.contains("tool_result"),
            "{text}"
        );
        if let Some(text) = case["expect"].get("stdoutUtf8") {
            assert_eq!(run.stdout(), text.str());
        } else {
            let result = Json::parse(run.stdout());
            assert_eq!(result["stop_reason"].str(), "tool_use");
            assert_eq!(result["subtype"].str(), "error_max_budget_usd");
        }
    }
    let argv = strings(&[
        "-p",
        "List files.",
        "--max-budget-usd",
        "0.00025",
        "--output-format",
        "json",
    ]);
    let run = scripted_with_settings(&argv, "", &[], 2, Some(PRICED));
    assert_eq!(run.requests.len(), 2);
    assert!(run.requests[1]["bodyUtf8"]
        .str()
        .contains("USD budget: $0.000148/$0.00025; $0.000102 remaining"));
    let result: serde_json::Value = serde_json::from_str(run.stdout()).unwrap();
    assert_eq!(result["num_turns"], 2);
    assert_eq!(result["total_cost_usd"], 0.000296);
    assert_eq!(result["modelUsage"]["claude-opus-5-5"]["inputTokens"], 24);
}

#[test]
fn print_budget_is_shared_across_queued_turns_and_prices_only_the_fallback_that_answered() {
    let argv = strings(&[
        "-p",
        "--max-budget-usd",
        "0.00017",
        "--fallback-model",
        "anthropic::backup",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
    ]);
    let stdin = r#"{"type":"user","message":{"role":"user","content":"first"}}
{"type":"user","message":{"role":"user","content":"second"}}
"#;
    let unpriced = scripted_with_settings(&argv, stdin, &[], 0, Some(PRICED));
    unpriced.assert_no_request();
    assert!(unpriced
        .stderr()
        .contains("Cannot enforce --max-budget-usd"));

    let settings = r#"{"modelPricing":{
        "anthropic::claude-opus-5-5":{"inputUsdPerMillion":4,"outputUsdPerMillion":20},
        "anthropic::backup":{"inputUsdPerMillion":1,"outputUsdPerMillion":2}
    }}"#;
    let run = scripted_with_settings(&argv, stdin, &["status:529"; 3], 0, Some(settings));
    assert_eq!(run.requests.len(), 5, "{}", run.stderr());
    assert_eq!(run.output.status.code(), Some(1));
    assert_eq!(run.stderr(), "");
    let results: Vec<serde_json::Value> = run
        .stdout()
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .filter(|r| r["type"] == "result")
        .collect();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["subtype"], "success");
    assert_eq!(results[0]["total_cost_usd"], 0.000022);
    assert_eq!(results[0]["modelUsage"].as_object().unwrap().len(), 1);
    assert_eq!(results[1]["subtype"], "error_max_budget_usd");
    assert_eq!(results[1]["total_cost_usd"], 0.00017);
    assert_eq!(results[1]["modelUsage"]["backup"]["costUSD"], 0.000022);
    assert_eq!(
        results[1]["model_usage_since_last_result"]["claude-opus-5-5"]["costUSD"],
        0.000148
    );
}

#[test]
fn print_budget_prices_cached_tokens_and_server_tools_or_stops_before_another_request() {
    let script = common::mock::tool_use_script("msg_1", "toolu_1", "Glob", r#"{"pattern":"*.txt"}"#)
        .replace(r#""output_tokens":5"#, r#""output_tokens":5,"cache_read_input_tokens":10,"cache_creation_input_tokens":4,"cache_creation":{"ephemeral_5m_input_tokens":1,"ephemeral_1h_input_tokens":2},"server_tool_use":{"web_search_requests":1}"#);
    let full = r#"{"modelPricing":{"anthropic::claude-opus-5-5":{
        "inputUsdPerMillion":4,"outputUsdPerMillion":20,
        "cacheReadUsdPerMillion":0.5,"cacheWriteUsdPerMillion":5,
        "cacheWrite1hUsdPerMillion":8,"webSearchUsdPerRequest":0.01
    }}}"#;
    for settings in [PRICED, full] {
        let dirs = FreshDirs::new();
        std::fs::write(dirs.dir("config").join("settings.json"), settings).unwrap();
        let path = dirs.harness().join("cached.sse");
        std::fs::write(&path, &script).unwrap();
        let mock =
            MockProvider::start_with(dirs.harness(), &["--queue-events", path.to_str().unwrap()]);
        let output = dirs
            .command(&[
                "-p",
                "List files.",
                "--max-budget-usd",
                "0.01",
                "--output-format",
                "json",
            ])
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_MODEL", "claude-opus-5-5")
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .output()
            .unwrap();
        assert_eq!(mock.finish().len(), 1);
        assert_eq!(output.status.code(), Some(1));
        if settings == PRICED {
            assert!(
                String::from_utf8_lossy(&output.stderr).contains("Cannot enforce --max-budget-usd")
            );
        } else {
            let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(result["subtype"], "error_max_budget_usd");
            // 148 microdollars for input and output, 5 for reads, 26 for writes, plus a search.
            assert_eq!(result["total_cost_usd"], 0.010179);
        }
    }
}

#[test]
fn print_budget_refuses_an_automatic_follow_up_without_a_usage_checkpoint() {
    let argv = strings(&["-p", "Hello", "--max-budget-usd", "0.000001"]);
    let run = scripted_with_settings(&argv, "", &["reply:"], 0, Some(PRICED));
    assert_eq!(run.requests.len(), 1);
    assert_eq!(run.output.status.code(), Some(1));
    assert!(run.stdout().contains("Cannot enforce --max-budget-usd"));
}

#[test]
fn print_budget_stops_before_tool_results_when_anthropic_omits_final_usage() {
    let dirs = FreshDirs::new();
    std::fs::write(dirs.dir("config").join("settings.json"), PRICED).unwrap();
    let path = dirs.harness().join("missing-final-usage.sse");
    let script =
        common::mock::tool_use_script("msg_1", "toolu_1", "Glob", r#"{"pattern":"*.txt"}"#)
            .replace(r#","usage":{"output_tokens":5}"#, "");
    std::fs::write(&path, script).unwrap();
    let mock =
        MockProvider::start_with(dirs.harness(), &["--queue-events", path.to_str().unwrap()]);
    let output = dirs
        .command(&["-p", "List files.", "--max-budget-usd", "0.1"])
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .output()
        .unwrap();
    assert_eq!(mock.finish().len(), 1);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stdout).contains("Cannot enforce --max-budget-usd"));
}

#[test]
fn print_budget_stops_queued_turns_when_openai_omits_usage() {
    let dirs = FreshDirs::new();
    std::fs::write(
        dirs.dir("config").join("settings.json"),
        r#"{"modelPricing":{"openai::m":{"inputUsdPerMillion":1,"outputUsdPerMillion":2}}}"#,
    )
    .unwrap();
    let path = dirs.harness().join("no-usage.sse");
    std::fs::write(
        &path,
        "data: {\"choices\":[{\"delta\":{\"content\":\"Answer\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n",
    )
    .unwrap();
    let mock =
        MockProvider::start_with(dirs.harness(), &["--queue-events", path.to_str().unwrap()]);
    let mut command = dirs.command(&[
        "-p",
        "--model",
        "openai::m",
        "--max-budget-usd",
        "0.1",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
    ]);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("OPENAI_API_KEY", "mock-openai")
        .env("OPENAI_BASE_URL", mock.openai_base_url());
    let output = feed(
        &mut command,
        r#"{"type":"user","message":{"role":"user","content":"first"}}
{"type":"user","message":{"role":"user","content":"second"}}
"#,
    );
    assert_eq!(mock.finish().len(), 1, "{output:?}");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Cannot enforce --max-budget-usd"));
}

#[test]
fn print_budget_uses_only_user_pricing_for_the_exact_openai_model() {
    for (pricing, budget) in [(false, true), (true, true), (true, false)] {
        let dirs = FreshDirs::new();
        std::fs::create_dir(dirs.workspace.join(".ryuzi")).unwrap();
        let settings = r#"{"modelPricing":{"openai::m":{"inputUsdPerMillion":0.25,"outputUsdPerMillion":1.5}}}"#;
        std::fs::write(dirs.workspace.join(".ryuzi/settings.json"), settings).unwrap();
        if pricing {
            std::fs::write(dirs.dir("config").join("settings.json"), settings).unwrap();
        }
        let mock = MockProvider::start_with(dirs.harness(), &[]);
        let mut command = dirs.command(&[
            "-p",
            "Hello",
            "--model",
            "openai::m",
            "--output-format",
            "json",
        ]);
        if budget {
            command.args(["--max-budget-usd", "0.1"]);
        }
        let output = command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("OPENAI_API_KEY", "mock-openai")
            .env("OPENAI_BASE_URL", mock.openai_base_url())
            .output()
            .unwrap();
        assert_eq!(mock.finish().len(), usize::from(pricing), "{output:?}");
        if pricing {
            assert!(output.status.success(), "{output:?}");
            let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(result["total_cost_usd"], 0.0000105);
            assert_eq!(result["modelUsage"]["m"]["costUSD"], 0.0000105);
        } else {
            assert_eq!(output.status.code(), Some(1));
            assert!(
                String::from_utf8_lossy(&output.stderr).contains("Cannot enforce --max-budget-usd")
            );
        }
    }
}

#[test]
fn print_max_turns_stops_after_recording_the_tool_result() {
    let fixture = common::fixture("print/max-turns.json");
    let budget = common::fixture("print/max-budget-usd.json");
    for case in &fixture["cases"].array()[..2] {
        let run = scripted_print(&case["argv"].strings(), "", &[], 1);
        let expected = &case["expect"];
        run.assert_streams(expected);
        assert_eq!(run.requests.len(), 1);
        let journal = run
            .dirs
            .entries("config")
            .into_iter()
            .find(|p| p.ends_with(".jsonl"))
            .unwrap();
        let text = std::fs::read_to_string(run.dirs.dir("config").join(journal)).unwrap();
        assert!(
            text.contains("tool_result") && text.contains("No files found"),
            "{text}"
        );
        if let Some(text) = expected.get("stdoutUtf8") {
            assert_eq!(run.stdout(), text.str());
            continue;
        }
        assert!(run.stdout().ends_with('\n'));
        let result = Json::parse(run.stdout());
        let Json::Object(fields) = &result else {
            panic!("expected one result")
        };
        let keys: Vec<_> = fields.iter().map(|(name, _)| name.clone()).collect();
        assert_eq!(
            keys,
            budget["cases"][1]["expect"]["stdoutJson"]["keysInOrder"].strings()
        );
        for key in [
            "type",
            "subtype",
            "is_error",
            "num_turns",
            "stop_reason",
            "terminal_reason",
            "errors",
        ] {
            assert_eq!(result[key], expected["stdoutJson"][key], "{key}");
        }
        assert_eq!(result["usage"]["input_tokens"].integer(), 12);
        assert_eq!(result["usage"]["output_tokens"].integer(), 5);
        assert_eq!(
            result["modelUsage"]["claude-opus-5-5"]["inputTokens"].integer(),
            12
        );
        assert_eq!(result["total_cost_usd"].integer(), 0);
    }
}

#[test]
fn print_max_turns_allows_a_final_reply_at_the_limit_and_accepts_zero() {
    let fixture = common::fixture("print/max-turns.json");
    for (index, case) in fixture["cases"].array()[2..5].iter().enumerate() {
        let run = scripted_print(&case["argv"].strings(), "", &[], usize::from(index == 0));
        run.assert_streams(&case["expect"]);
        let count = case["expect"]["providerRequests"].integer();
        assert_eq!(run.requests.len() as i64, count);
        if count == 2 {
            let body = Json::parse(run.requests[1]["bodyUtf8"].str());
            let result = &body["messages"].array().last().unwrap()["content"][0];
            assert_eq!(result["tool_use_id"].str(), "toolu_c01_000001");
            assert_eq!(result["content"].str(), "No files found");
        }
        if let Some(text) = case["expect"].get("stdoutUtf8") {
            assert_eq!(run.stdout(), text.str());
        } else {
            let result = Json::parse(run.stdout());
            assert_eq!(result["subtype"].str(), "success");
            assert_eq!(result["num_turns"].integer(), count);
            assert_eq!(result["usage"]["input_tokens"].integer(), 12 * count);
            assert_eq!(result["usage"]["output_tokens"].integer(), 5 * count);
        }
    }
}

#[test]
fn print_max_turns_ends_stream_json_with_one_error_result() {
    let argv = strings(&[
        "-p",
        "List files.",
        "--max-turns",
        "1",
        "--output-format",
        "stream-json",
        "--verbose",
    ]);
    let run = scripted_print(&argv, "", &[], 1);
    assert_eq!(run.output.status.code(), Some(1));
    assert_eq!(run.stderr(), "");
    assert_eq!(run.requests.len(), 1);
    let records: Vec<_> = run.stdout().lines().map(Json::parse).collect();
    let types: Vec<_> = records.iter().map(|r| r["type"].str()).collect();
    assert_eq!(types, ["system", "assistant", "user", "result"]);
    assert_eq!(records[3]["subtype"].str(), "error_max_turns");
    assert_eq!(records[3]["num_turns"].integer(), 2);
}

#[test]
fn print_fallback_switches_only_after_three_overloads_to_a_different_model() {
    let fixture = common::fixture("print/fallback-model-after-529.json");
    let template = common::fixture("print/json-result.json");
    let main = fixture["comparatorEnvironment"]["ANTHROPIC_MODEL"].str();
    for case in fixture["cases"].array() {
        let argv = case["argv"].strings();
        let fallback = &argv[3];
        let count = case["mock529"].integer() as usize;
        let switch = count == 3 && fallback != main;
        let run = scripted_print(&argv, "", &vec!["status:529"; count], 0);
        let expected = &case["expect"];
        run.assert_streams(expected);
        assert_eq!(run.requests.len(), if switch { 4 } else { 3 });
        let first = &run.requests[0]["bodyUtf8"];
        assert_eq!(Json::parse(first.str())["model"].str(), main);
        for retry in &run.requests[1..3] {
            assert_eq!(&retry["bodyUtf8"], first);
        }
        if switch {
            let body = Json::parse(run.requests[3]["bodyUtf8"].str());
            assert_eq!(body["model"].str(), fallback);
            assert_eq!(last_user_text(&body), argv[1]);
        }
        if let Some(text) = expected.get("stdoutUtf8") {
            assert_eq!(run.stdout(), text.str());
        } else if let Some(text) = expected.get("stdoutUtf8Template") {
            assert_eq!(
                run.stdout(),
                text.str().replace("{mockPort}", &run.port.to_string())
            );
        } else {
            assert_json_result(
                run.stdout(),
                &template["expected"]["stdoutJsonTemplate"],
                fallback,
            );
        }
    }
}

#[test]
fn print_fallback_keeps_usage_per_model_and_restarts_on_the_main_model() {
    let argv = strings(&[
        "-p",
        "--max-turns",
        "1",
        "--fallback-model",
        "anthropic::backup",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
    ]);
    let stdin = r#"{"type":"user","message":{"role":"user","content":"first"}}
{"type":"user","message":{"role":"user","content":"next"}}
"#;
    let run = scripted_print(&argv, stdin, &["status:529"; 3], 0);
    assert_eq!(run.stderr(), "");
    assert!(run.output.status.success());
    assert_eq!(run.requests.len(), 5);
    let main = "claude-opus-5-5";
    assert_eq!(
        Json::parse(run.requests[3]["bodyUtf8"].str())["model"].str(),
        "backup"
    );
    assert_eq!(
        Json::parse(run.requests[4]["bodyUtf8"].str())["model"].str(),
        main
    );
    let results: Vec<_> = run
        .stdout()
        .lines()
        .map(Json::parse)
        .filter(|r| r["type"].str() == "result")
        .collect();
    assert_eq!(results.len(), 2);
    assert!(results[0]["modelUsage"].get(main).is_none());
    for (result, model) in results.iter().zip(["backup", main]) {
        assert_eq!(result["num_turns"].integer(), 1);
        assert_eq!(
            result["model_usage_since_last_result"][model]["inputTokens"].integer(),
            12
        );
        assert_eq!(results[1]["modelUsage"][model]["inputTokens"].integer(), 12);
    }
}

#[test]
fn print_max_turns_counts_tool_rounds_on_the_fallback_and_excludes_retries() {
    let argv = strings(&[
        "-p",
        "List files.",
        "--fallback-model",
        "backup",
        "--max-turns",
        "2",
        "--output-format",
        "json",
    ]);
    let run = scripted_print(&argv, "", &["status:529"; 3], 2);
    assert_eq!(run.output.status.code(), Some(1));
    assert_eq!(run.stderr(), "");
    assert_eq!(run.requests.len(), 5);
    for request in &run.requests[3..] {
        assert_eq!(
            Json::parse(request["bodyUtf8"].str())["model"].str(),
            "backup"
        );
    }
    let result = Json::parse(run.stdout());
    assert_eq!(result["subtype"].str(), "error_max_turns");
    assert_eq!(result["num_turns"].integer(), 3);
    assert_eq!(result["usage"]["input_tokens"].integer(), 24);
    assert_eq!(result["modelUsage"]["backup"]["outputTokens"].integer(), 10);
    assert!(result["modelUsage"].get("claude-opus-5-5").is_none());
}

#[test]
fn print_fallback_does_not_reroute_tool_results_after_the_model_answered() {
    let argv = strings(&["-p", "List files.", "--fallback-model", "backup"]);
    let run = scripted_print(
        &argv,
        "",
        &["reply", "status:529", "status:529", "status:529"],
        1,
    );
    assert_eq!(run.requests.len(), 4);
    assert_eq!(run.output.status.code(), Some(1));
    assert!(run.stdout().contains("Repeated 529"));
    assert_eq!(run.stderr(), "");
}

#[test]
fn print_fallback_refuses_a_different_recipient_or_an_unsupported_list_before_dispatch() {
    for selector in ["openai::backup", "backup,other"] {
        let run = Run::with_env(
            &strings(&[
                "-p",
                "Hello",
                "--model",
                "anthropic::main",
                "--fallback-model",
                selector,
            ]),
            "",
            None,
            &[
                ("OPENAI_API_KEY", Some(DUMMY_KEY)),
                ("OPENAI_BASE_URL", Some("http://127.0.0.1:{mockPort}/v1")),
            ],
        );
        run.assert_no_request();
        assert_eq!(run.output.status.code(), Some(1));
        assert_eq!(run.stdout(), "");
        assert!(run.stderr().contains(if selector.contains("::") {
            "openai::backup"
        } else {
            "--fallback-model"
        }));
    }
}

/// ADR 0020: with no Model configured, print mode names the ways to configure one on stderr,
/// sends nothing and leaves no entry, where the comparator answers with its built-in default (the
/// control case of `prompt-argument-and-text-formats.json`, and the stdin-text and JSON-result
/// fixtures' own environment). The input errors are still reported first.
#[test]
fn print_without_a_model_names_the_ways_to_configure_one() {
    let line = format!("{}\n", no_model_line());
    let forms = common::fixture("print/prompt-argument-and-text-formats.json");
    let control = forms["cases"]
        .array()
        .iter()
        .find(|case| case.get("control").is_some())
        .expect("the control case");
    assert_eq!(control["control"].str(), "ANTHROPIC_MODEL unset");
    let mut cases = vec![(control["argv"].strings(), control["stdinUtf8"].str())];
    let stdin_text = common::fixture("print/stdin-text.json");
    let json_result = common::fixture("print/json-result.json");
    for fixture in [&stdin_text, &json_result] {
        assert!(fixture["comparatorEnvironment"]
            .get("ANTHROPIC_MODEL")
            .is_none());
        cases.push((fixture["argv"].strings(), fixture["stdinUtf8"].str()));
    }
    for (argv, stdin) in cases {
        let run = Run::with(&argv, stdin, None);

        assert_eq!(run.stderr(), line, "{argv:?}");
        assert_eq!(run.output.status.code(), Some(1), "{argv:?}");
        assert_eq!(run.stdout(), "", "{argv:?}");
        run.assert_no_request();
        run.dirs.assert_untouched();
    }

    let whitespace = common::fixture("print/whitespace-only-input.json");
    let expected = &whitespace["expected"];
    let run = Run::print(&whitespace, None);
    run.assert_streams(expected);
    assert_eq!(run.stdout(), expected["stdoutUtf8"].str());
    run.assert_no_request();
    run.assert_entries(expected);
}

/// The print argument forms the comparator measured with a Model configured: a prompt argument, the explicit
/// text formats, `--print`, `-p -p`, a prompt before `-p`, and a reordered or repeated
/// `--output-format json`. Each gives the reply or the JSON result from one request, as `-p`
/// with the prompt on stdin does; `--output-format nope -p` gives the invalid choice while
/// parsing.
#[test]
fn print_argument_forms_answer_as_measured() {
    let shape = common::fixture("print/stdin-text.json");
    let json = common::fixture("print/json-result.json");
    let template = &json["expected"]["stdoutJsonTemplate"];
    for name in [
        "print/prompt-argument-and-text-formats.json",
        "print/print-long-name-and-repeat.json",
    ] {
        let fixture = common::fixture(name);
        let expected = &fixture["expected"];
        let model = expected["request"]["model"].str();
        let cases = fixture["cases"].array();
        for case in cases.iter().filter(|case| case.get("control").is_none()) {
            let argv = case["argv"].strings();
            let run = Run::with(&argv, case["stdinUtf8"].str(), Some(model));

            run.assert_streams(expected);
            assert_eq!(run.stdout(), expected["stdoutUtf8"].str(), "{argv:?}");
            run.assert_request_with(&shape, model, case["promptBlockUtf8"].str());
            run.assert_entries(&shape["expected"]);
        }
    }

    let fixture = common::fixture("print/option-orders-and-repeats.json");
    let model = fixture["expected"]["request"]["model"].str();
    for case in fixture["cases"].array() {
        let argv = case["argv"].strings();
        let expect = &case["expect"];
        let run = Run::with(&argv, fixture["stdinUtf8"].str(), Some(model));

        run.assert_streams(expect);
        match expect.get("stdoutJsonTemplate") {
            Some(reference) => {
                assert!(reference
                    .str()
                    .starts_with("fixtures/print/json-result.json"));
                assert_json_result(run.stdout(), template, model);
            }
            None => assert_eq!(run.stdout(), expect["stdoutUtf8"].str(), "{argv:?}"),
        }
        match expect["entries"].str() {
            "answered" => {
                run.assert_request_with(&shape, model, expect["promptBlockUtf8"].str());
                run.assert_entries(&shape["expected"]);
            }
            "none" => {
                run.assert_no_request();
                run.dirs.assert_untouched();
            }
            other => panic!("entries {other}"),
        }
    }
}

/// A prompt argument and non-empty stdin are one prompt, the argument, LF, then stdin unchanged,
/// as text or JSON; a whitespace argument is kept untrimmed. JSON output with the prompt on stdin
/// alone sends stdin's trailing LF too.
#[test]
fn print_joins_the_argument_and_stdin() {
    let shape = common::fixture("print/stdin-text.json");
    let json = common::fixture("print/json-result.json");
    let fixture = common::fixture("print/argument-and-stdin-join.json");
    let expected = &fixture["expected"];
    let model = expected["request"]["model"].str();
    for case in fixture["cases"].array() {
        let argv = case["argv"].strings();
        let expect = &case["expect"];
        let run = Run::with(&argv, case["stdinUtf8"].str(), Some(model));

        run.assert_streams(expected);
        match expect.get("stdoutUtf8") {
            Some(stdout) => assert_eq!(run.stdout(), stdout.str(), "{argv:?}"),
            None => {
                assert_json_result(run.stdout(), &json["expected"]["stdoutJsonTemplate"], model)
            }
        }
        run.assert_request_with(&shape, model, expect["promptBlockUtf8"].str());
        run.assert_entries(&shape["expected"]);
    }
}

/// fixtures/print/argument-and-stdin-join-crlf.json: the argument and stdin are joined with one LF
/// between two nonempty parts, stdin's CRLF is kept unchanged, an empty part adds no separator, and
/// the streams, JSON result's recorded fields and key order, headers, model, prompt block and
/// entries are compared with the recording. The recording's `toolsOffered` names 14 tools; Ryuzi
/// offers 12 in the same relative order (Agent, Bash, Edit, Glob, Grep, ListAgents, Read,
/// ScheduleWakeup, Skill, ToolSearch, Workflow, Write), omitting ReportFindings and
/// DeferredToolPlaceholder, so the tool names are not compared.
#[test]
fn print_joins_the_argument_and_stdin_keeping_crlf_and_empty_parts() {
    let fixture = common::fixture("print/argument-and-stdin-join-crlf.json");
    let shape = common::fixture("print/stdin-text.json");
    let json = common::fixture("print/json-result.json");
    let template = &json["expected"]["stdoutJsonTemplate"];
    let forms = common::fixture("print/prompt-argument-and-text-formats.json");
    let expected = &fixture["expected"];
    let model = expected["request"]["model"].str();
    let cases = fixture["cases"].array();
    assert_eq!(cases.len(), 3, "the fixture's cases");
    for case in cases {
        let name = case["name"].str();
        let argv = case["argv"].strings();
        let stdin = case["stdinUtf8"].str();
        let expect = &case["expect"];
        let prompt = match expect["promptBlockUtf8"].str() {
            reference
                if reference
                    .starts_with("fixtures/print/prompt-argument-and-text-formats.json") =>
            {
                forms["cases"][0]["promptBlockUtf8"]
                    .str()
                    .replace("Reply with one line.", &argv[1])
            }
            text => text.to_owned(),
        };
        let run = run_queued(
            &argv,
            stdin,
            fixture["provider"]["reply"].str(),
            case["queuedReply"]["id"].str(),
        );

        run.assert_streams(expected);
        assert_eq!(
            run.requests.len() as i64,
            expected["providerRequests"].integer(),
            "{name}"
        );
        assert_recorded_json_result(run.stdout(), template, &expect["stdoutJson"], model);
        run.assert_request_with(&shape, model, &prompt);
        let body = Json::parse(run.requests[0]["bodyUtf8"].str());
        assert_eq!(
            body["messages"][0]["content"][1]["text"].str(),
            prompt,
            "{name}: the prompt block"
        );
        run.assert_entries(&shape["expected"]);
    }
}

/// fixtures/print/input-limit.json: the recorded prefix, repeated line and suffix make 2,250,000,
/// 2,500,000 and 2,750,000 bytes of stdin that reach the Provider unchanged as one prompt block,
/// with the recorded reply, result and prompt block offsets. The recording's `toolsOffered` names
/// 14 tools; Ryuzi offers 12 in the same relative order (Agent, Bash, Edit, Glob, Grep,
/// ListAgents, Read, ScheduleWakeup, Skill, ToolSearch, Workflow, Write), omitting ReportFindings
/// and DeferredToolPlaceholder, so the tool names are not compared.
#[test]
fn print_input_limit_cases_reach_the_provider_unchanged() {
    let fixture = common::fixture("print/input-limit.json");
    let shape = common::fixture("print/stdin-text.json");
    let json = common::fixture("print/json-result.json");
    let template = &json["expected"]["stdoutJsonTemplate"];
    let model = fixture["expected"]["request"]["model"].str();
    let recorded_stdin = &fixture["stdinContent"];
    let reply = fixture["provider"]["reply"].str();
    let cases = fixture["cases"].array();
    assert_eq!(cases.len(), 3, "the fixture's cases");
    for case in cases {
        let name = case["name"].str();
        let expect = &case["expect"];
        let stdin = recorded_stdin_text(recorded_stdin, case["stdinBytes"].integer() as usize);
        let argv = fixture["argv"].strings();
        let run = run_queued(&argv, &stdin, reply, case["queuedReply"]["id"].str());

        run.assert_streams(expect);
        assert_eq!(
            run.requests.len() as i64,
            expect["providerRequests"].integer(),
            "{name}"
        );
        assert_recorded_json_result(run.stdout(), template, &expect["stdoutJson"], model);
        run.assert_request_with(&shape, model, &stdin);
        let body = Json::parse(run.requests[0]["bodyUtf8"].str());
        assert_eq!(
            body["messages"][0]["content"][1]["text"].str(),
            stdin,
            "{name}: the prompt block matches stdin byte for byte"
        );
        let block = &expect["promptBlock"];
        assert_eq!(
            stdin.chars().count() as i64,
            block["characters"].integer(),
            "{name}: characters"
        );
        assert_eq!(
            stdin.len() as i64,
            block["bytes"].integer(),
            "{name}: bytes"
        );
        let start = recorded_stdin["prefix"].str().trim_end_matches('\n');
        let end = recorded_stdin["suffix"].str().trim_end_matches('\n');
        assert_eq!(
            stdin.find(start).unwrap() as i64,
            block[start].integer(),
            "{name}: {start}"
        );
        assert_eq!(
            stdin.find(end).unwrap() as i64,
            block[end].integer(),
            "{name}: {end}"
        );
        let first60: String = stdin.chars().take(60).collect();
        assert_eq!(first60, block["first60"].str(), "{name}: first60");
        let chars: Vec<char> = stdin.chars().collect();
        let last40: String = chars[chars.len() - 40..].iter().collect();
        assert_eq!(last40, block["last40"].str(), "{name}: last40");
    }
}

/// Builds the recorded stdin content of `print/input-limit.json` from its `prefix`, repeated
/// `repeat` truncated to fill `bytes` between the two ends, and `suffix`.
fn recorded_stdin_text(content: &Json, bytes: usize) -> String {
    let prefix = content["prefix"].str();
    let repeat = content["repeat"].str();
    let suffix = content["suffix"].str();
    let middle = bytes - prefix.len() - suffix.len();
    let mut text = String::with_capacity(bytes);
    text.push_str(prefix);
    for _ in 0..middle / repeat.len() {
        text.push_str(repeat);
    }
    text.push_str(&repeat[..middle % repeat.len()]);
    text.push_str(suffix);
    assert_eq!(text.len(), bytes);
    text
}

/// The input and value errors the comparator measured: `-p ""` and a whitespace argument with JSON get the
/// input messages, a format option without its value the missing-value message, and the two
/// stream-json formats their requirement errors, each with its measured effects and no request.
/// The missing-key case is the measured single-Provider case of ADR 0036: the Session's Model has
/// no Provider with access, so the dispatch check refuses the prompt, and the comparator's turn
/// result goes to stdout with no request, after print mode's set-up. The fixture's non-`http` case
/// stays a pinned boundary, and its stderr case is `print_no_input_with_stderr_closed`.
#[test]
fn print_input_and_value_errors_as_measured() {
    let fixture = common::fixture("print/input-and-value-errors.json");
    let model = fixture["comparatorEnvironment"]["ANTHROPIC_MODEL"].str();
    let initialized = &fixture["expected"]["entriesInitialized"];
    let answered = &common::fixture("print/stdin-text.json")["expected"]["entriesAfterExit"];
    let cases = fixture["cases"].array().iter().filter(|case| {
        case.get("stderr").is_none()
            && case
                .get("environment")
                .is_none_or(|environment| environment.str().starts_with("ANTHROPIC_API_KEY unset"))
    });
    let mut count = 0;
    for case in cases {
        count += 1;
        let argv = case["argv"].strings();
        let expect = &case["expect"];
        let env: &[(&str, Option<&str>)] = match case.get("environment") {
            Some(_) => &[("ANTHROPIC_API_KEY", None)],
            None => &[],
        };
        let run = Run::with_env(&argv, case["stdinUtf8"].str(), Some(model), env);

        run.assert_streams(expect);
        assert_eq!(run.stdout(), expect["stdoutUtf8"].str(), "{argv:?}");
        run.assert_no_request();
        match &expect["entries"] {
            Json::String(entries) if entries == "initialized" => run.assert_effects(initialized),
            // Ryuzi keeps no profile or session file; the temporary directory is stdin-text's.
            Json::String(entries) if entries == "answered" => run.assert_effects(answered),
            Json::String(entries) if entries == "none" => run.dirs.assert_untouched(),
            // Only the comparator's global configuration: Ryuzi writes no profile.
            Json::Object(_) => {
                assert!(expect["entries"]["others"].str().starts_with("none"));
                run.dirs.assert_untouched();
            }
            other => panic!("{argv:?}: entries {other:?}"),
        }
    }
    assert_eq!(
        count, 8,
        "the fixture's argument-list cases and its missing-key case"
    );
}

/// ADR 0036 and print-submit.json: a configured Model that names no Model is reported with
/// the resolver's reason on stderr, exit 1, before any request and before print mode's set-up,
/// as ADR 0020's line is. Without a key, JSON and stream-json output answer with the error result
/// of fixtures/print/no-key-json-and-stream-json.json after the set-up, and stderr stays empty. A
/// Provider print mode does not have is either one this build lacks or the OpenAI Provider without
/// OPENAI_API_KEY (openai-adapter.json: print mode has it only with a key).
#[test]
fn print_reports_a_selection_that_names_no_model_before_any_request() {
    let line = "Reply with one line.\n";
    let openai = "Error: Not logged in to provider: openai\n";
    let nowhere = "Error: Not logged in to provider: nowhere\n";
    let empty = "Error: A model is named as <provider>::<model> or <model>\n";
    let cases: [(&[&str], &str); 4] = [
        (&["-p", "--model", "openai::gpt-5"], openai),
        (&["-p", "--model", "nowhere::gpt-5"], nowhere),
        (&["-p", "--model", "::claude-sonnet-4-6"], empty),
        (&["-p", "--model", "anthropic::"], empty),
    ];
    for (argv, stderr) in cases {
        let argv = strings(argv);
        let run = Run::with(&argv, line, None);
        assert_eq!(run.stderr(), stderr, "{argv:?}");
        assert_eq!(run.output.status.code(), Some(1), "{argv:?}");
        assert_eq!(run.stdout(), "", "{argv:?}");
        run.assert_no_request();
        run.dirs.assert_untouched();
    }
    for (provider, stderr) in [("openai", openai), ("nowhere", nowhere)] {
        let settings = [(
            "project".to_owned(),
            format!("{{\"model\": \"{provider}::gpt-5\"}}\n"),
        )];
        for trusted in [true, false] {
            let run = Run::launch(
                &strings(&["-p"]),
                line,
                None,
                &[],
                StderrReader::Piped,
                &settings,
                trusted,
            );
            assert_eq!(run.stderr(), stderr, "{provider} {trusted}");
            assert_eq!(run.output.status.code(), Some(1), "{provider} {trusted}");
            assert_eq!(run.stdout(), "", "{provider} {trusted}");
            run.assert_no_request();
            run.assert_settings_untouched(&settings, trusted, &[], &[]);
        }
    }
    let formats: [&[&str]; 2] = [
        &["-p", "--output-format", "json"],
        &["-p", "--output-format", "stream-json", "--verbose"],
    ];
    for argv in formats.map(strings) {
        for key in [None, Some("")] {
            let run = Run::with_env(
                &argv,
                line,
                Some("claude-opus-5-5"),
                &[("ANTHROPIC_API_KEY", key)],
            );
            assert_eq!(run.stderr(), "", "{argv:?} {key:?}");
            assert_eq!(run.output.status.code(), Some(1), "{argv:?} {key:?}");
            let last = run.stdout().lines().last().unwrap_or_default();
            let result = Json::parse(last);
            assert_eq!(result["result"].str(), "Not logged in · Please run /login");
            assert_eq!(
                result["api_error"].str(),
                "no_credential",
                "{argv:?} {key:?}"
            );
            run.assert_no_request();
            assert_eq!(run.dirs.entries("temp"), ["ryuzi/"], "{argv:?} {key:?}");
        }
    }
}

/// ADR 0019: `ryuzi/` goes where the comparator's `claude/` goes, under `RYUZI_TMPDIR` (ADR 0004's
/// name for the comparator's `CLAUDE_CODE_TMPDIR`) when it is set, otherwise under TEMP, and
/// under TMP when TEMP is absent. Every other temporary directory stays empty. The fixture's
/// `CLAUDE_TMPDIR` cases have no Ryuzi counterpart: it moves nothing on the comparator.
#[test]
#[cfg(windows)]
fn print_temporary_root_follows_ryuzi_tmpdir_then_temp_then_tmp() {
    let fixture = common::fixture("print/temporary-directory-order.json");
    let expected = &fixture["expected"];
    let model = fixture["comparatorEnvironment"]["ANTHROPIC_MODEL"].str();
    let mut count = 0;
    for case in fixture["cases"].array() {
        let Json::Object(variables) = &case["temporaryVariables"] else {
            panic!("temporaryVariables")
        };
        if variables.iter().any(|(name, _)| name == "CLAUDE_TMPDIR") {
            continue;
        }
        count += 1;
        let dirs = FreshDirs::new();
        let root = |placeholder: &str| {
            let name = placeholder.trim_start_matches('{').trim_end_matches('}');
            let dir = dirs.harness().join(name);
            std::fs::create_dir_all(&dir).unwrap();
            dir
        };
        let mock = MockProvider::start(dirs.harness(), "Mock reply.");
        let mut command = dirs.command(&fixture["argv"].strings());
        command
            .env_remove("TEMP")
            .env_remove("TMP")
            .env_remove("TMPDIR")
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("ANTHROPIC_MODEL", model);
        for (name, value) in variables {
            let name = match name.as_str() {
                "CLAUDE_CODE_TMPDIR" => "RYUZI_TMPDIR",
                other => other,
            };
            command.env(name, root(value.str()));
        }
        let output = feed(&mut command, fixture["stdinUtf8"].str());
        let requests = mock.finish();

        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected["stdoutUtf8"].str()
        );
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            expected["stderrUtf8"].str()
        );
        assert_eq!(
            output.status.code().map(i64::from),
            Some(expected["exitCode"].integer())
        );
        assert_eq!(requests.len(), 1, "{variables:?}");
        let under = case["claudeDirectoryUnder"].str();
        assert_eq!(
            common::entries_of(&root(under)),
            ["ryuzi/"],
            "{variables:?}"
        );
        for empty in case["emptyAfterExit"].strings() {
            let entries = common::entries_of(&root(&empty));
            assert!(entries.is_empty(), "{variables:?}: {empty} {entries:?}");
        }
        dirs.assert_untouched_but_journal();
    }
    assert_eq!(count, 4, "the fixture's cases without CLAUDE_TMPDIR");
}

/// ADR 0031: without `RYUZI_TMPDIR`, TEMP or TMP, an empty value counting as unset, `ryuzi/` goes
/// where the comparator's `claude/` goes, in `temp` under `SystemRoot`, else under `windir`, made
/// with a missing `temp/`. With neither, the comparator uses `undefined\temp` in the working
/// directory, which ADR 0031 leaves to an owner edit: Ryuzi makes no `ryuzi/`. `SystemRoot` and
/// `windir` name empty directories beside the observed ones, or are unset, as the fixture states.
/// Stdout, stderr and the exit status are not compared: under these variables neither side's
/// socket layer can open a connection, and ADR 0031 decides only where `ryuzi/` goes. Each such
/// request is retried as the comparator retries it (ADR 0040), so the cases run side by side.
#[cfg(windows)]
#[test]
fn print_temporary_root_without_temp_or_tmp_is_temp_in_systemroot_then_windir() {
    let fixture = common::fixture("print/temporary-root-without-temp-or-tmp.json");
    let cases = fixture["cases"].array();
    assert_eq!(cases.len(), 5, "the fixture's cases");
    std::thread::scope(|scope| {
        let runs: Vec<_> = cases
            .iter()
            .map(|case| scope.spawn(|| temporary_root_case(&fixture, case)))
            .collect();
        for run in runs {
            run.join().unwrap();
        }
    });
}

/// One case of `print_temporary_root_without_temp_or_tmp_is_temp_in_systemroot_then_windir`.
#[cfg(windows)]
fn temporary_root_case(fixture: &Json, case: &Json) {
    let model = fixture["comparatorEnvironment"]["ANTHROPIC_MODEL"].str();
    {
        let name = case["name"].str();
        let dirs = FreshDirs::new();
        let placed = |placeholder: &str| match placeholder {
            "{sysroot}" | "{windir}" => {
                let dir = dirs.harness().join(&placeholder[1..placeholder.len() - 1]);
                std::fs::create_dir_all(&dir).unwrap();
                dir
            }
            "workspace" => dirs.workspace.clone(),
            other if other.starts_with("the run's own temp directory") => dirs.dir("temp").into(),
            other => panic!("{name}: no directory for {other:?}"),
        };
        let (sysroot, windir) = (placed("{sysroot}"), placed("{windir}"));
        if let Some(precondition) = case.get("precondition") {
            assert_eq!(precondition.str(), r"{sysroot}\temp exists and is empty");
            std::fs::create_dir(sysroot.join("temp")).unwrap();
        }
        let mock = MockProvider::start(dirs.harness(), "Mock reply.");
        let mut command = dirs.command(&fixture["argv"].strings());
        command
            .env_remove("TMPDIR")
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("ANTHROPIC_MODEL", model);
        let Json::Object(variables) = &case["environment"] else {
            panic!("{name}: environment")
        };
        for (variable, value) in variables {
            match value.str() {
                "absent" => command.env_remove(variable),
                value => command.env(
                    variable,
                    value
                        .replace("{sysroot}", &sysroot.to_string_lossy())
                        .replace("{windir}", &windir.to_string_lossy()),
                ),
            };
        }
        feed(&mut command, fixture["stdinUtf8"].str());
        mock.finish();

        match case["claudeDirectoryUnder"].str() {
            r"{sysroot}\temp" => assert_eq!(
                common::entries_of(&sysroot),
                ["temp/", "temp/ryuzi/"],
                "{name}"
            ),
            r"{windir}\temp" => assert_eq!(
                common::entries_of(&windir),
                ["temp/", "temp/ryuzi/"],
                "{name}"
            ),
            r"workspace\undefined\temp" => {
                for dir in [&sysroot, &windir] {
                    assert!(common::entries_of(dir).is_empty(), "{name}: {dir:?}");
                }
            }
            other => panic!("{name}: claude/ under {other}"),
        }
        for empty in case["emptyAfterExit"].strings() {
            let dir = placed(&empty);
            let entries = common::entries_of(&dir);
            assert!(entries.is_empty(), "{name}: {empty} {entries:?}");
        }
        dirs.assert_untouched_but_journal();
    }
}

/// Test infrastructure: the profile of one print run can still hold the Session's lock file
/// `{sessionId}.lock` beside its journal (crates/ryuzi-engine/src/adapters/output/journal.rs).
/// Setting the journal aside sets its lock file aside with it, in `config` and in home's
/// `.ryuzi/`, and leaves no entry over.
#[test]
fn without_journal_sets_the_lock_file_aside_with_the_journal() {
    let session = "0b5e2a1c-7d4f-4e8a-9c3b-1f2e3d4c5b6a";
    for prefix in ["", ".ryuzi/"] {
        let mut entries = vec![
            format!("{prefix}projects/"),
            format!("{prefix}projects/D--work-app/"),
            format!("{prefix}projects/D--work-app/{session}.jsonl"),
            format!("{prefix}projects/D--work-app/{session}.lock"),
        ];
        if !prefix.is_empty() {
            entries.insert(0, prefix.to_string());
        }
        assert!(
            common::without_journal(&entries, prefix).is_empty(),
            "{prefix:?}"
        );
    }
}

/// Test infrastructure: only the lock file of the journal's own Session is set aside with it.
#[test]
#[should_panic(expected = "not the journal of one Session")]
fn without_journal_keeps_rejecting_another_sessions_lock_file() {
    let entries = [
        "projects/",
        "projects/D--work-app/",
        "projects/D--work-app/0b5e2a1c-7d4f-4e8a-9c3b-1f2e3d4c5b6a.jsonl",
        "projects/D--work-app/9f8e7d6c-5b4a-4321-8fed-cba987654321.lock",
    ]
    .map(String::from);
    common::without_journal(&entries, "");
}

/// Test infrastructure (`test-root-drive-root.json`): the root every test's fresh directories
/// are made in is never a drive root, as `Scratch` in the profile adapter's unit tests requires.
/// Creating a drive root that exists writes nothing.
#[test]
#[should_panic(expected = "is a drive root")]
fn test_root_refuses_a_drive_root() {
    let drive = common::test_root().ancestors().last().unwrap().to_owned();
    common::vetted_root(drive);
}

/// /statusline is the shell's: text output says so and sends nothing
/// (terminal/statusline-setup-120x40.json, print-text). A longer name is a prompt.
#[test]
fn print_refuses_the_statusline_command() {
    let fixture = common::fixture("terminal/statusline-setup-120x40.json");
    let recorded = &fixture["cases"]["print-text"];
    let prompt = recorded["argv"].array()[1].str().to_owned();
    for prompt in [prompt, "/statusline".to_owned()] {
        let run = Run::with(&["-p".to_owned(), prompt], "", Some("claude-opus-5-5"));
        assert_eq!(run.stdout(), recorded["stdout"].str());
        assert_eq!(run.stderr(), "");
        assert_eq!(run.output.status.code(), Some(0));
        run.assert_no_request();
    }
    let run = Run::with(
        &["-p".to_owned(), "/statuslines".to_owned()],
        "",
        Some("claude-opus-5-5"),
    );
    assert_ne!(run.stdout(), recorded["stdout"].str());
}

/// print and print-json: the JSON formats answer in their records, which the shell's /add-dir gets
/// too, and send nothing.
#[test]
fn print_answers_the_statusline_command_in_its_records() {
    let fixture = common::fixture("terminal/statusline-setup-120x40.json");
    for case in ["print", "print-json"] {
        let recorded = &fixture["cases"][case];
        let argv = recorded["argv"].array().iter().map(|arg| arg.str());
        for command in ["/statusline", "/add-dir"] {
            let named = |text: &str| text.replace("/statusline", command);
            let args: Vec<String> = argv.clone().map(named).collect();
            let run = Run::with(&args, "", Some("claude-opus-5-5"));
            let label = format!("{case} {command}: {}", run.stdout());
            assert_eq!(run.stderr(), "", "{label}");
            assert_eq!(run.output.status.code(), Some(0), "{label}");
            run.assert_no_request();
            let told: Vec<_> = run.stdout().lines().map(Json::parse).collect();
            let expected = recorded["records"].array();
            assert_eq!(told.len(), expected.len(), "{label}");
            for (told, expected) in told.iter().zip(expected) {
                let Json::Object(expected) = expected else {
                    panic!("{label}");
                };
                for (key, value) in expected {
                    let told = match key.as_str() {
                        "model" | "content" => &told["message"][key.as_str()],
                        _ => &told[key.as_str()],
                    };
                    assert_eq!(told.to_text(), named(&value.to_text()), "{label}: {key}");
                }
            }
            let ids: Vec<_> = told.iter().map(|it| it["session_id"].str()).collect();
            assert!(ids.iter().all(|id| *id == ids[0]), "{label}");
        }
    }
}

/// fixtures/settings/add-dir-120x40-and-print.json, print-slash and print-slash-noarg: a prompt
/// that is the /add-dir command, with or without a path, is refused on stdout with exit status 0
/// and sends nothing.
#[test]
fn print_refuses_the_add_dir_command() {
    let fixture = common::fixture("settings/add-dir-120x40-and-print.json");
    let cases = fixture["cases"].array();
    let result = |name: &str| {
        let case = cases
            .iter()
            .find(|case| case["name"].str() == name)
            .unwrap();
        case["result"].str().to_owned()
    };
    assert!(result("print-slash").starts_with(
        "stdout \"/add-dir isn't available in this environment.\" and LF, stderr empty, exit 0, no request"
    ));
    assert_eq!(result("print-slash-noarg"), "as print-slash");
    for prompt in ["/add-dir extraA", "/add-dir"] {
        let argv = ["-p".to_owned(), prompt.to_owned()];
        let run = Run::with(&argv, "", Some("claude-opus-5-5"));
        assert_eq!(
            run.stdout(),
            "/add-dir isn't available in this environment.\n"
        );
        assert_eq!(run.stderr(), "");
        assert_eq!(run.output.status.code(), Some(0));
        run.assert_no_request();
        // The comparator creates its temporary directory first (evidence
        // 2536c73b-9e09-4414-b880-6b397057026d).
        assert_eq!(run.dirs.entries("temp"), ["ryuzi/"]);
    }
}

/// fixtures/background/list-agents-command-print.json: `-p /list-agents` prints this Session's
/// name and ref and that no agent is reachable, with exit status 0 and no request, and the same
/// with RYUZI_DISABLE_SUBAGENT_NAMES set (the comparator's CLAUDE_CODE_DISABLE_SUBAGENT_NAMES,
/// ADR 0004). The name is the workspace folder's with two hexadecimal characters, the ref six in
/// brackets; Ryuzi is named in place of the comparator (ADR 0003).
#[test]
fn print_lists_agents_for_the_list_agents_command() {
    let fixture = common::fixture("background/list-agents-command-print.json");
    let cases = fixture["cases"].array();
    assert_eq!(cases.len(), 2, "the fixture's cases");
    for case in cases {
        let name = case["name"].str();
        let expect = &case["expect"];
        let Json::Object(members) = &case["env"] else {
            panic!("{name}: env");
        };
        let variables: Vec<(String, String)> = members
            .iter()
            .map(|(key, value)| {
                (
                    key.replace("CLAUDE_CODE_", "RYUZI_"),
                    value.str().to_owned(),
                )
            })
            .collect();
        let env: Vec<(&str, Option<&str>)> = variables
            .iter()
            .map(|(key, value)| (key.as_str(), Some(value.as_str())))
            .collect();
        let argv = case["argv"].strings();
        let run = Run::with_env(&argv, "", Some("claude-opus-5-5"), &env);
        let stdout = run.stdout();
        let folder = run
            .dirs
            .workspace
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let start = format!("This session: {folder}-");
        assert!(stdout.starts_with(&start), "{name}: {stdout:?}");
        let (suffix, rest) = stdout[start.len()..].split_at(2);
        let (short, rest) = rest
            .strip_prefix(" [")
            .unwrap_or_else(|| panic!("{name}: {stdout:?}"))
            .split_at(6);
        for drawn in [suffix, short] {
            assert!(
                drawn.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
                "{drawn}"
            );
        }
        let recorded = expect["stdout"]
            .str()
            .replace("Claude sessions", "Ryuzi sessions");
        let tail = recorded.split_once("[{short}]").unwrap().1;
        assert_eq!(rest.strip_prefix(']').unwrap(), tail, "{name}");
        assert_eq!(run.stderr(), expect["stderr"].str(), "{name}");
        assert_eq!(
            run.output.status.code(),
            Some(expect["exitCode"].integer() as i32),
            "{name}"
        );
        assert_eq!(expect["providerRequests"].integer(), 0);
        run.assert_no_request();
    }
}

/// The /add-dir refusal into a pipe whose reader is already closed ends as the root queries do
/// there (fixtures/cli/version-reader-closed.json): exit status 0 and nothing on stderr.
#[test]
fn print_refuses_the_add_dir_command_into_a_closed_reader() {
    for prompt in ["/add-dir extraA", "/add-dir"] {
        let dirs = FreshDirs::new();
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let output = dirs
            .command(&["-p".to_owned(), prompt.to_owned()])
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", "http://127.0.0.1:9")
            .env("ANTHROPIC_MODEL", "claude-opus-5-5")
            .stdin(common::stdin_for(b""))
            .stdout(writer)
            .stderr(Stdio::piped())
            .output()
            .expect("launch the packaged binary");

        assert_eq!(output.status.code(), Some(0), "{prompt}");
        assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{prompt}");
    }
}

/// `-p` with stdin at EOF and no prompt argument: the input error, and no request, whether or not
/// a model is configured.
#[test]
fn print_no_input_sends_nothing() {
    let fixture = common::fixture("print/no-input.json");
    let expected = &fixture["expected"];
    for model in [None, Some("claude-opus-5-5")] {
        let run = Run::print(&fixture, model);

        run.assert_streams(expected);
        assert_eq!(run.stdout(), expected["stdoutUtf8"].str());
        run.assert_no_request();
        run.assert_entries(expected);
    }
}

/// `-p` with empty stdin and stderr's read end closed before the start: the status and effects of
/// no input, nothing on stdout and no crash (the stderr case of
/// `fixtures/print/input-and-value-errors.json`).
#[test]
fn print_no_input_with_stderr_closed() {
    let fixture = common::fixture("print/input-and-value-errors.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case.get("stderr").is_some())
        .expect("the stderr case");
    let expect = &case["expect"];
    assert_eq!(expect["stderrDelivered"].str(), "nothing");
    assert_eq!(expect["entries"].str(), "initialized");

    for _ in 0..2 {
        let dirs = FreshDirs::new();
        let mock = MockProvider::start(dirs.harness(), "Mock reply.");
        let (read_end, write_end) = std::io::pipe().unwrap();
        drop(read_end);
        let mut command = dirs.command(&case["argv"].strings());
        command
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("ANTHROPIC_MODEL", "claude-opus-5-5")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(write_end);
        let mut child = command.spawn().expect("launch the packaged binary");
        drop(command);
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(case["stdinUtf8"].str().as_bytes()).unwrap();
        drop(stdin);
        let output = child
            .wait_with_output()
            .expect("wait for the packaged binary");

        assert_eq!(
            output.status.code().map(i64::from),
            Some(expect["exitCode"].integer())
        );
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expect["stdoutUtf8"].str()
        );
        let requests = mock.finish();
        assert!(requests.is_empty(), "the mock received {requests:?}");
        // The no-input effects (ADR 0019): an empty ryuzi/ in the temporary directory only.
        let initialized = &fixture["expected"]["entriesInitialized"];
        let temp: Vec<String> = initialized["temporary directory"]
            .strings()
            .iter()
            .map(|entry| entry.replacen("claude/", "ryuzi/", 1))
            .collect();
        assert_eq!(dirs.entries("temp"), temp, "temporary directory");
        for name in ["workspace", "home", "config", "local", "roaming"] {
            assert!(
                dirs.entries(name).is_empty(),
                "{name}: {:?}",
                dirs.entries(name)
            );
        }
    }
}

/// fixtures/print/stdout-closed.json: with stdout's read end closed before the start, closed once
/// the request reached the mock, or read to its end, in text, JSON and stream-json, the turn runs
/// once, consumes the reply in full, records the prompt and reply, writes nothing on stderr and
/// exits 0; closed before the start has no captured stdout, and closed on request delivers no
/// bytes in text and JSON and only the stream-json system/init line, read to the close.
#[test]
fn print_finishes_the_turn_when_stdout_is_closed() {
    let fixture = common::fixture("print/stdout-closed.json");
    let json = common::fixture("print/json-result.json");
    let stream = common::fixture("print/stream-json-two-deltas.json");
    let json_template = &json["expected"]["stdoutJsonTemplate"];
    let init_template = &stream["expected"]["records"][0]["template"];
    let assistant_template = &stream["expected"]["records"][1]["template"];
    let result_template = &stream["expected"]["records"][2]["template"];
    let expected = &fixture["expected"];
    let stdin = "Reply with one line.\n";
    let mut controls = Vec::new();
    let cases = fixture["cases"].array();
    assert_eq!(cases.len(), 3, "the fixture's cases");

    for case in cases {
        let format = case["format"].str();
        let argv = case["argv"].strings();
        let context = format!("{format} {argv:?}");

        // The control: stdout read to its end.
        let dirs = FreshDirs::new();
        let mock = MockProvider::start(dirs.harness(), "Mock reply.");
        let mut command = print_command(&dirs, &argv, &mock);
        let output = feed(&mut command, stdin);
        let log = mock.finish_log();
        assert_eq!(log_requests(&log), 1, "{context}");
        assert_eq!(
            log_reply(&log),
            7,
            "{context}: the reply was not consumed in full"
        );
        assert_eq!(output.status.code(), Some(0), "{context}");
        assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{context}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        match format {
            "text" => assert_eq!(stdout, "Mock reply.\n", "{context}"),
            "json" => assert_json_result(&stdout, json_template, "claude-opus-5-5"),
            "stream-json" => assert_stream_records(
                &stdout,
                init_template,
                assistant_template,
                result_template,
                &dirs,
                "Mock reply.",
            ),
            other => panic!("{context}: format {other}"),
        }
        let journal = journal_summaries(&dirs);
        assert_eq!(
            journal,
            ["user: Reply with one line.\n", "assistant: Mock reply."],
            "{context}: the journal"
        );
        assert_print_entries(&dirs, &context);
        controls.push(journal);

        // Closed before the process starts.
        let dirs = FreshDirs::new();
        let mock = MockProvider::start(dirs.harness(), "Mock reply.");
        let (read_end, write_end) = std::io::pipe().unwrap();
        drop(read_end);
        let mut command = print_command(&dirs, &argv, &mock);
        command
            .stdin(Stdio::piped())
            .stdout(write_end)
            .stderr(Stdio::piped());
        let mut child = command.spawn().expect("launch the packaged binary");
        drop(command);
        let mut pipe = child.stdin.take().unwrap();
        pipe.write_all(stdin.as_bytes()).unwrap();
        drop(pipe);
        let output = child
            .wait_with_output()
            .expect("wait for the packaged binary");
        let log = mock.finish_log();
        assert_eq!(log_requests(&log), 1, "{context}: closedBefore");
        assert_eq!(
            log_reply(&log),
            7,
            "{context}: closedBefore: the reply was not consumed in full"
        );
        assert_eq!(
            output.status.code().map(i64::from),
            Some(expected["closedBefore"]["exitCode"].integer()),
            "{context}: closedBefore"
        );
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            expected["closedBefore"]["stderrUtf8"].str(),
            "{context}: closedBefore"
        );
        assert_eq!(
            journal_summaries(&dirs),
            controls[0],
            "{context}: closedBefore journal"
        );
        assert_print_entries(&dirs, &format!("{context} closedBefore"));

        // Closed once the request reaches the mock.
        let dirs = FreshDirs::new();
        let mock = MockProvider::start_with(
            dirs.harness(),
            &["--manual-ticks", "--reply", "Mock reply."],
        );
        let (mut read_end, write_end) = std::io::pipe().unwrap();
        let mut command = print_command(&dirs, &argv, &mock);
        command
            .stdin(Stdio::piped())
            .stdout(write_end)
            .stderr(Stdio::piped());
        let mut child = command.spawn().expect("launch the packaged binary");
        drop(command);
        let mut pipe = child.stdin.take().unwrap();
        pipe.write_all(stdin.as_bytes()).unwrap();
        drop(pipe);
        wait_for_mock_request(&mock, 1, &format!("{context} closedOnRequest"));
        let until = Instant::now() + Duration::from_secs(20);
        let mut delivered = Vec::new();
        loop {
            delivered.extend(read_available(&mut read_end));
            if format != "stream-json" || delivered.contains(&b'\n') || Instant::now() >= until {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        drop(read_end);
        let delivered = String::from_utf8(delivered).expect("UTF-8 stdout");
        mock.tick(100);
        let mut stderr = Vec::new();
        child
            .stderr
            .take()
            .unwrap()
            .read_to_end(&mut stderr)
            .unwrap();
        let status = child.wait().unwrap();
        let log = mock.finish_log();
        assert_eq!(log_requests(&log), 1, "{context}: closedOnRequest");
        assert_eq!(
            log_reply(&log),
            7,
            "{context}: closedOnRequest: the reply was not consumed in full"
        );
        assert_eq!(
            status.code().map(i64::from),
            Some(expected["closedOnRequest"]["exitCode"].integer()),
            "{context}: closedOnRequest"
        );
        assert_eq!(
            String::from_utf8(stderr).unwrap(),
            expected["closedOnRequest"]["stderrUtf8"].str(),
            "{context}: closedOnRequest"
        );
        match format {
            "stream-json" => {
                let line = delivered
                    .strip_suffix('\n')
                    .unwrap_or_else(|| panic!("{context}: no final LF: {delivered:?}"));
                assert!(
                    !line.contains(['\r', '\n']),
                    "{context}: more than the init line: {delivered:?}"
                );
                assert_compact(line);
                let record = Json::parse(line);
                assert_stream_like(
                    &record,
                    init_template,
                    "",
                    &dirs.workspace.to_string_lossy(),
                    "claude-opus-5-5",
                );
            }
            _ => assert_eq!(delivered, "", "{context}: closedOnRequest"),
        }
        assert_eq!(
            journal_summaries(&dirs),
            controls[0],
            "{context}: closedOnRequest journal"
        );
        assert_print_entries(&dirs, &format!("{context} closedOnRequest"));
    }
}

/// The packaged binary for `argv` pointed at `mock`, with the dummy key and model.
fn print_command(dirs: &FreshDirs, argv: &[String], mock: &MockProvider) -> Command {
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    command
}

fn log_requests(log: &[Json]) -> usize {
    log.iter()
        .filter(|record| record["type"].str() == "request")
        .count()
}

/// The events the mock wrote in `log`, after asserting the response completed with status 200.
fn log_reply(log: &[Json]) -> i64 {
    let events = log
        .iter()
        .filter(|record| record["type"].str() == "event")
        .count();
    let response = log
        .iter()
        .find(|record| record["type"].str() == "response")
        .expect("a response");
    assert_eq!(response["status"].integer(), 200);
    assert!(response["completed"].bool());
    assert_eq!(response["eventsWritten"].integer(), events as i64);
    events as i64
}

fn wait_for_mock_request(mock: &MockProvider, count: usize, context: &str) {
    let until = Instant::now() + Duration::from_secs(20);
    while log_requests(&mock.log()) < count {
        assert!(Instant::now() < until, "{context}: no request {count}");
        thread::sleep(Duration::from_millis(10));
    }
}

/// Every byte already written to `reader`, without waiting for more.
#[cfg(windows)]
fn read_available(reader: &mut std::io::PipeReader) -> Vec<u8> {
    use std::os::windows::io::AsRawHandle;

    #[link(name = "kernel32")]
    extern "system" {
        fn PeekNamedPipe(
            pipe: *mut std::ffi::c_void,
            buffer: *mut std::ffi::c_void,
            buffer_size: u32,
            bytes_read: *mut u32,
            total_available: *mut u32,
            bytes_left: *mut u32,
        ) -> i32;
    }
    let mut out = Vec::new();
    loop {
        let mut available = 0u32;
        let ok = unsafe {
            PeekNamedPipe(
                reader.as_raw_handle(),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                &mut available,
                std::ptr::null_mut(),
            )
        };
        assert_ne!(ok, 0, "PeekNamedPipe: {}", std::io::Error::last_os_error());
        if available == 0 {
            return out;
        }
        let start = out.len();
        out.resize(start + available as usize, 0);
        reader.read_exact(&mut out[start..]).unwrap();
    }
}

/// Every byte already written to `reader`, without waiting for more.
#[cfg(unix)]
fn read_available(reader: &mut std::io::PipeReader) -> Vec<u8> {
    use std::os::unix::io::AsRawFd;

    let mut out = Vec::new();
    loop {
        let mut available = 0 as libc::c_int;
        let code = unsafe { libc::ioctl(reader.as_raw_fd(), libc::FIONREAD, &mut available) };
        assert_eq!(code, 0, "FIONREAD: {}", std::io::Error::last_os_error());
        if available <= 0 {
            return out;
        }
        let start = out.len();
        out.resize(start + available as usize, 0);
        reader.read_exact(&mut out[start..]).unwrap();
    }
}

/// The journal's user and assistant summaries, with the context reminders left out.
fn journal_summaries(dirs: &FreshDirs) -> Vec<String> {
    let config = dirs.dir("config");
    let journal = dirs
        .entries("config")
        .into_iter()
        .find(|entry| entry.ends_with(".jsonl"))
        .expect("a journal");
    let text = std::fs::read_to_string(config.join(journal)).unwrap();
    let mut summaries = Vec::new();
    for line in text.lines() {
        let record = Json::parse(line);
        let kind = record["type"].str();
        if kind != "user" && kind != "assistant" {
            continue;
        }
        let message = &record["message"];
        let blocks: Vec<String> = match &message["content"] {
            Json::String(text) => vec![text.clone()],
            content => content
                .array()
                .iter()
                .filter(|block| block["type"].str() == "text")
                .map(|block| block["text"].str().to_owned())
                .collect(),
        };
        let blocks: Vec<String> = blocks
            .into_iter()
            .filter(|text| {
                !text.starts_with("<system-reminder>\nCommit and pull request attribution:")
                    && !text.starts_with("# Environment")
            })
            .collect();
        summaries.push(format!("{kind}: {}", blocks.join(" | ")));
    }
    summaries
}

/// The entries a print run leaves in Ryuzi's names: the profile's journal, an empty `ryuzi/` in
/// the temporary directory, and the other directories empty.
fn assert_print_entries(dirs: &FreshDirs, context: &str) {
    assert_eq!(dirs.entries("temp"), ["ryuzi/"], "{context}: temp");
    for name in ["workspace", "home", "config", "local", "roaming"] {
        assert!(
            dirs.entries_but_journal(name).is_empty(),
            "{context}: {name}: {:?}",
            dirs.entries(name)
        );
    }
}

/// The other diagnostics with stderr's reader closed before the start, closed after one read of
/// at most 64 bytes, and read to its end (`print-errors-stderr-closed.json`): exit 1, empty stdout,
/// the bytes the fixture lists as delivered, no request and the effects of a read stderr. ADR
/// 0020's no-model line, which is Ryuzi's own, follows the same rule.
#[test]
fn print_errors_with_stderr_closed_as_measured() {
    let fixture = common::fixture("print/print-errors-stderr-closed.json");
    let expected = &fixture["expected"];
    assert_eq!(expected["closedBefore"]["stderrDeliveredUtf8"].str(), "");
    let check =
        |argv: &[String], stdin: &str, message: &str, model: Option<&str>, entries: &str| {
            let first_read = &message[..message.len().min(FIRST_READ)];
            let readers = [
                (StderrReader::ClosedBefore, "", &expected["closedBefore"]),
                (StderrReader::FirstRead, first_read, &expected["firstRead"]),
                (StderrReader::ToEnd, message, &expected["readToEnd"]),
            ];
            for (reader, delivered, expect) in readers {
                for _ in 0..RUNS {
                    let run = Run::launch(argv, stdin, model, &[], reader, &[], false);
                    let context = format!("{argv:?} {reader:?}");
                    assert_eq!(
                        run.output.status.code().map(i64::from),
                        Some(expect["exitCode"].integer()),
                        "{context}"
                    );
                    assert_eq!(run.stdout(), expect["stdoutUtf8"].str(), "{context}");
                    assert_eq!(run.stderr(), delivered, "{context}");
                    run.assert_no_request();
                    match entries {
                        "initialized" => run.assert_effects(&expected["entriesInitialized"]),
                        // Only the comparator's global configuration, or nothing: Ryuzi writes no
                        // profile in print mode.
                        "configWritten" | "none" => run.dirs.assert_untouched(),
                        other => panic!("{context}: entries {other}"),
                    }
                }
            }
        };

    let model = fixture["comparatorEnvironment"]["ANTHROPIC_MODEL"].str();
    for case in fixture["cases"].array() {
        let message = case["stderrUtf8"].str();
        let first_read = case["firstRead"]["stderrDeliveredUtf8"].str();
        assert_eq!(
            first_read.as_bytes(),
            &message.as_bytes()[..message.len().min(FIRST_READ)],
            "the fixture's first read"
        );
        let argv = case["argv"].strings();
        let entries = case["entries"].str();
        check(
            &argv,
            case["stdinUtf8"].str(),
            message,
            Some(model),
            entries,
        );
    }
    let stdin_text = common::fixture("print/stdin-text.json");
    let line = format!("{}\n", no_model_line());
    let argv = stdin_text["argv"].strings();
    check(&argv, stdin_text["stdinUtf8"].str(), &line, None, "none");
}

/// Whitespace on stdin, or a whitespace prompt argument with empty stdin: the whitespace error and
/// no request. Empty input gets the no-input error instead.
#[test]
fn print_whitespace_only_input_sends_nothing() {
    let fixture = common::fixture("print/whitespace-only-input.json");
    let expected = &fixture["expected"];
    let run = Run::print(&fixture, Some("claude-opus-5-5"));
    run.assert_streams(expected);
    assert_eq!(run.stdout(), expected["stdoutUtf8"].str());
    run.assert_no_request();
    run.assert_entries(expected);

    let [argument, empty] = fixture["negativePaths"].array() else {
        panic!("two negative paths")
    };
    let run = Run::with(
        &argument["argv"].strings(),
        argument["stdinUtf8"].str(),
        Some("claude-opus-5-5"),
    );
    run.assert_streams(expected);
    assert_eq!(run.stdout(), expected["stdoutUtf8"].str());
    run.assert_no_request();
    run.assert_entries(expected);

    let no_input = common::fixture("print/no-input.json");
    assert!(empty["expect"]
        .str()
        .starts_with("fixtures/print/no-input.json"));
    let run = Run::with(
        &empty["argv"].strings(),
        empty["stdinUtf8"].str(),
        Some("claude-opus-5-5"),
    );
    run.assert_streams(&no_input["expected"]);
    run.assert_no_request();
}

/// fixtures/print/unicode-whitespace.json: U+00A0, U+2003 and U+FEFF, as the prompt argument with
/// empty stdin or on stdin, get the whitespace error with JSON selected and send nothing; U+0085
/// is not whitespace, so it is sent as the recorded prompt block and answered with the recorded
/// JSON result. The tool names are not compared, as in
/// `print_joins_the_argument_and_stdin_keeping_crlf_and_empty_parts`.
#[test]
fn print_unicode_whitespace_cases_end_as_recorded() {
    let fixture = common::fixture("print/unicode-whitespace.json");
    let whitespace = common::fixture("print/whitespace-only-input.json");
    let shape = common::fixture("print/stdin-text.json");
    let json = common::fixture("print/json-result.json");
    let template = &json["expected"]["stdoutJsonTemplate"];
    let model = fixture["expected"]["request"]["model"].str();
    let reply = fixture["provider"]["reply"].str();
    let cases = fixture["cases"].array();
    assert_eq!(cases.len(), 8, "the fixture's cases");
    for case in cases {
        let name = case["name"].str();
        let argv = case["argv"].strings();
        let stdin = case["stdinUtf8"].str();
        let expect = &case["expect"];
        let run = run_queued(&argv, stdin, reply, case["queuedReply"]["id"].str());
        assert_eq!(
            run.requests.len() as i64,
            expect["providerRequests"].integer(),
            "{name}: requests"
        );
        if expect["exitCode"].integer() == 1 {
            assert!(expect["stderrUtf8"]
                .str()
                .starts_with("fixtures/print/whitespace-only-input.json"));
            run.assert_streams(&Json::Object(vec![
                (
                    "stderrUtf8".to_owned(),
                    whitespace["expected"]["stderrUtf8"].clone(),
                ),
                ("exitCode".to_owned(), expect["exitCode"].clone()),
            ]));
            assert_eq!(run.stdout(), expect["stdoutUtf8"].str(), "{name}: stdout");
            continue;
        }
        run.assert_streams(expect);
        assert_recorded_json_result(run.stdout(), template, &expect["stdoutJson"], model);
        let result = Json::parse(run.stdout().trim_end_matches('\n'));
        for key in expect["stdoutJsonAbsentKeys"].strings() {
            assert!(result.get(&key).is_none(), "{name}: {key} in the result");
        }
        let prompt = expect["promptBlockUtf8"].str();
        let points: Vec<String> = prompt
            .chars()
            .map(|c| format!("U+{:04X}", c as u32))
            .collect();
        assert_eq!(points, expect["promptCodePoints"].strings(), "{name}");
        run.assert_request_with(&shape, model, prompt);
        let body = Json::parse(run.requests[0]["bodyUtf8"].str());
        assert_eq!(
            body["messages"][0]["content"][1]["text"].str(),
            prompt,
            "{name}: the prompt block"
        );
    }
}

/// fixtures/print/large-stdin.json: 10,485,761 and 100,000,000 ASCII bytes on stdin are refused
/// with the 10MB line on stderr, exit 1, no request and no entry in the temporary directory, and
/// the read stops at the limit, so the writer of the 100,000,000 bytes meets a closed pipe. The
/// limit counts the decoded text's UTF-16 units: 10,485,760 ASCII bytes and 3,500,000 x U+20AC
/// (10,500,000 bytes) are not refused by it and reach the Provider. The comparator's own
/// pre-send estimate ("Prompt is too long") is recorded, not prescribed, so those two are
/// compared only for not meeting this refusal.
#[test]
fn print_refuses_stdin_beyond_the_limit_as_recorded() {
    const LIMIT: usize = 10_485_760;
    let fixture = common::fixture("print/large-stdin.json");
    let line = fixture["stdinContent"]["ascii"]
        .str()
        .split('\'')
        .nth(1)
        .expect("the quoted line")
        .to_owned()
        + "\n";
    assert_eq!(line.len(), 65, "the 64-byte line and LF");
    let ascii = |bytes: usize| -> Vec<u8> { line.bytes().cycle().take(bytes).collect() };
    let refused = &fixture["cases"][2];
    assert!(refused["stdin"]
        .str()
        .starts_with("10,485,761 ASCII bytes; 100,000,000"));
    let expect = &refused["expect"];
    for bytes in [LIMIT + 1, 100_000_000] {
        let (run, written) = run_large_stdin(ascii(bytes));
        run.assert_streams(expect);
        assert_eq!(run.stdout(), expect["stdoutUtf8"].str(), "{bytes}: stdout");
        assert_eq!(expect["providerRequests"].integer(), 0);
        run.assert_no_request();
        run.assert_effects(&expect["entriesAfterExit"]);
        if bytes == 100_000_000 {
            assert!(
                (LIMIT..bytes).contains(&written),
                "the writer wrote {written} bytes before the pipe closed"
            );
        }
    }

    let refusal = expect["stderrUtf8"].str();
    let euro: String = "\u{20AC}".repeat(3_500_000);
    assert_eq!(euro.len(), 10_500_000);
    for (name, stdin) in [
        ("10,485,760 ASCII", ascii(LIMIT)),
        ("U+20AC", euro.into_bytes()),
    ] {
        let (run, _) = run_large_stdin(stdin);
        assert_ne!(run.stderr(), refusal, "{name}");
        assert_eq!(run.requests.len(), 1, "{name}: requests");
    }
}

/// Runs `-p` with `stdin` as large-stdin.json does: a dummy key, the mock's base URL,
/// claude-opus-5-5, and a writer thread that writes stdin in 64 KiB writes from the start and
/// stops at a broken pipe. Returns the run and the bytes written.
fn run_large_stdin(stdin: Vec<u8>) -> (Run, usize) {
    let dirs = FreshDirs::new();
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    let port = mock.port();
    let mut command = dirs.command(&["-p"]);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().expect("launch the packaged binary");
    let mut pipe = child.stdin.take().unwrap();
    let writer = thread::spawn(move || {
        let mut written = 0;
        for chunk in stdin.chunks(64 * 1024) {
            match pipe.write_all(chunk) {
                Ok(()) => written += chunk.len(),
                Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => break,
                Err(error) => panic!("write stdin: {error}"),
            }
        }
        written
    });
    let output = child
        .wait_with_output()
        .expect("wait for the packaged binary");
    let written = writer.join().unwrap();
    let run = Run {
        output,
        requests: mock.finish(),
        port,
        dirs,
    };
    (run, written)
}

/// An invalid `--output-format` or `--input-format` value: the allowed choices on stderr, while
/// parsing, so no request and no entry anywhere.
#[test]
fn print_invalid_formats_are_rejected_while_parsing() {
    for name in [
        "print/invalid-output-format.json",
        "print/invalid-input-format.json",
    ] {
        let fixture = common::fixture(name);
        let expected = &fixture["expected"];
        let run = Run::print(&fixture, Some("claude-opus-5-5"));

        run.assert_streams(expected);
        assert_eq!(run.stdout(), expected["stdoutUtf8"].str(), "{name}");
        run.assert_no_request();
        run.assert_entries(expected);
    }
}

/// `--include-partial-messages` with text output, json output, or text output and `--verbose`
/// (`print/partial-messages-outside-stream-json.json`, evidence
/// bf089c80-2397-401c-a5b3-9c9e77a5787d): the comparator's refusal on stderr, exit 1, no request
/// and no entry; with `--input-format stream-json` the input-format refusal comes first.
#[test]
fn partial_messages_outside_stream_json_are_refused_as_recorded() {
    let fixture = common::fixture("print/partial-messages-outside-stream-json.json");
    let runs = [(&fixture, "text")].into_iter().chain(
        fixture["variants"]
            .array()
            .iter()
            .map(|variant| (variant, variant["variant"].str())),
    );
    for (case, name) in runs {
        let expected = &case["expected"];
        let run = Run::print(case, Some("claude-opus-5-5"));

        assert_eq!(run.stderr(), expected["stderrUtf8"].str(), "{name}");
        assert_ne!(run.stderr(), "ryuzi: unsupported invocation\n", "{name}");
        assert_eq!(
            run.output.status.code().map(i64::from),
            Some(expected["exitCode"].integer()),
            "{name}"
        );
        assert_eq!(run.stdout(), expected["stdoutUtf8"].str(), "{name}");
        assert_eq!(expected["providerRequests"].integer(), 0, "{name}");
        run.assert_no_request();
        run.assert_entries(&fixture["expected"]);
    }
}

/// Print invocations beside the cleared entries that stay uncleared (uncleared-boundaries.json):
/// verbose text and JSON, unimplemented options, two different output formats, a repeated input
/// format, `--option=value`, the `--` separator, two prompt arguments, a prompt spelled like a
/// command, a format value that starts with `-`, the
/// `--model` forms this cycle leaves out, and unsupported or malformed base URLs. Each must
/// fail with `ryuzi: unsupported invocation` and exit 1, with no request, nothing on stdout and no
/// entry in any observed directory. None of them is a parity claim. A Model on a Provider print
/// mode cannot reach and a missing key are reported since ADR 0036
/// (`print_reports_a_selection_that_names_no_model_before_any_request`,
/// `print_input_and_value_errors_as_measured`).
#[test]
fn print_boundaries_stay_non_successful_without_a_request() {
    let prompt = "Reply with one line.";
    let line = "Reply with one line.\n";
    let (output, input) = ("--output-format", "--input-format");
    let models: [&[&str]; 4] = [
        &["-p", "--model=claude-sonnet-4-6"],
        &[
            "-p",
            "--model",
            "claude-sonnet-4-6",
            "--model",
            "claude-opus-4-6",
        ],
        &["-p", "--model", "-x"],
        &["-p", "--model", ""],
    ];
    for argv in models.map(strings) {
        let run = Run::with(&argv, line, None);
        assert_eq!(run.stderr(), "ryuzi: unsupported invocation\n", "{argv:?}");
        assert_eq!(run.output.status.code(), Some(1), "{argv:?}");
        assert_eq!(run.stdout(), "", "{argv:?}");
        run.assert_no_request();
        run.dirs.assert_untouched();
    }

    // tests/stream_json.rs covers the aliases and orders from print-long-name-and-repeat.json,
    // option-orders-and-repeats.json, stream-json-two-deltas.json and input-and-value-errors.json.
    let stream = &["-p", output, "stream-json", "--verbose"][..];
    let mixed = [stream, &[output, "json"]].concat();
    let repeated = [stream, &[input, "text", input, "text"]].concat();
    let lists: [(&[&str], &str); 14] = [
        (&["-p", "--verbose"], line),
        (&["-p", output, "text", "--verbose"], line),
        (&["-p", output, "json", "--verbose"], line),
        (&mixed, line),
        (&repeated, line),
        (&["-p", prompt, output, "json", output, "text"], ""),
        (&["-p", input, "text", input, "text"], line),
        (&["-p", "--output-format=json", prompt], ""),
        (&["-p", prompt, "Another prompt."], ""),
        (&["-p", "mcp"], ""),
        (&["-p", output, "--verbose"], line),
        (&["-p", input, "-t"], line),
        (&["-p", output, "-p"], line),
        (&["-p", "--", prompt], ""),
    ];
    let settings: [(&str, Option<&str>); 3] = [
        ("ANTHROPIC_BASE_URL", Some("https://")),
        ("ANTHROPIC_BASE_URL", Some("ftp://127.0.0.1:{mockPort}")),
        ("ANTHROPIC_BASE_URL", Some("https://127.0.0.1:invalid")),
    ];
    let cases = lists
        .iter()
        .map(|(argv, stdin)| (*argv, *stdin, None))
        .chain(
            settings
                .iter()
                .map(|setting| (&["-p"][..], line, Some(*setting))),
        );
    for (argv, stdin, setting) in cases {
        let argv: Vec<String> = argv.iter().map(|arg| arg.to_string()).collect();
        let env = Vec::from_iter(setting);
        let run = Run::with_env(&argv, stdin, Some("claude-opus-5-5"), &env);

        assert_eq!(
            run.stderr(),
            "ryuzi: unsupported invocation\n",
            "{argv:?} {env:?} with stdin {stdin:?}"
        );
        assert_eq!(run.output.status.code(), Some(1), "{argv:?} {env:?}");
        assert_eq!(run.stdout(), "", "{argv:?} {env:?}");
        run.assert_no_request();
        run.dirs.assert_untouched();
    }
}

/// `-p --model` with a full ID and with a provider-qualified ID, the prompt as an argument and no
/// `ANTHROPIC_MODEL` (`print-model-full-id.json`): the reply from one request. The full ID is sent
/// unchanged. The qualified ID goes to the Provider it names, print mode's Anthropic adapter
/// (ADR 0008), which is sent the Model ID after the first `::` (ADR 0001), where the comparator
/// sends the whole string. Then the compositions of `print-model-option-forms.json`: `--model`
/// without a value, before `-p`, with JSON output, and a qualified ID with the prompt on stdin.
/// The JSON result carries ADR 0020's values where the comparator's come from its catalog. Last, the pinned
/// aliases and unknown IDs: with no built-in alias or catalog, Ryuzi sends them unchanged and warns
/// about nothing (ADR 0001, ADR 0003), which is not parity.
#[test]
fn print_model_option_sends_the_selected_id_to_its_provider() {
    let shape = common::fixture("print/stdin-text.json");
    let fixture = common::fixture("selection/print-model-full-id.json");
    assert!(fixture["comparatorEnvironment"]
        .get("ANTHROPIC_MODEL")
        .is_none());
    for case in fixture["cases"].array() {
        let argv = case["argv"].strings();
        let expected = &case["expected"];
        let sent = expected["requests"][0]["model"].str();
        let model = match sent.split_once("::") {
            Some((provider, model)) => {
                assert_eq!(provider, "anthropic");
                model
            }
            None => sent,
        };
        let run = Run::with(&argv, fixture["stdinUtf8"].str(), None);

        run.assert_streams(expected);
        assert_eq!(run.stdout(), expected["stdoutUtf8"].str(), "{argv:?}");
        run.assert_request_with(&shape, model, argv.last().unwrap());
        run.assert_entries(&shape["expected"]);
    }

    let forms = common::fixture("selection/print-model-option-forms.json");
    let json = common::fixture("print/json-result.json");
    let mut previous: Option<&Json> = None;
    for case in forms["cases"].array() {
        let argv = case["argv"].strings();
        let stdin = case["stdinUtf8"].str();
        let expected = match &case["expected"] {
            Json::String(_) => previous.expect("a case to refer to"),
            expected => expected,
        };
        previous = Some(expected);
        let run = Run::with(&argv, stdin, None);
        let context = format!("{argv:?} {stdin:?}");

        run.assert_streams(expected);
        let Some(request) = expected["requests"].array().first() else {
            assert_eq!(run.stdout(), expected["stdoutUtf8"].str(), "{context}");
            run.assert_no_request();
            run.dirs.assert_untouched();
            continue;
        };
        let sent = request["model"].str();
        let model = sent.strip_prefix("anthropic::").unwrap_or(sent);
        let prompt = request["lastUserText"].str();
        match expected.get("stdoutJsonTemplate") {
            Some(_) => {
                let template = &json["expected"]["stdoutJsonTemplate"];
                assert_json_result(run.stdout(), template, model);
            }
            None => assert_eq!(run.stdout(), expected["stdoutUtf8"].str(), "{context}"),
        }
        run.assert_request_with(&shape, model, prompt);
        run.assert_entries(&shape["expected"]);
    }

    let prompt = "Reply with one line.";
    let aliases = common::fixture("selection/print-model-alias-and-unknown.json");
    let template = aliases["argvTemplate"].strings();
    let unknown = &aliases["unknownId"]["value"];
    for value in [&aliases["aliases"]["cases"][0]["value"], unknown].map(Json::str) {
        let argv: Vec<String> = template
            .iter()
            .map(|arg| arg.replace("{value}", value))
            .collect();
        let run = Run::with(&argv, aliases["stdinUtf8"].str(), None);
        run.assert_streams(&shape["expected"]);
        assert_eq!(
            run.stdout(),
            shape["expected"]["stdoutUtf8"].str(),
            "{value}"
        );
        run.assert_request_with(&shape, value, prompt);
    }
}

/// The `model` setting in a trusted workspace with the prompt on stdin, as
/// `model-precedence-print.json`'s `trustedPromptOnStdin` and `emptyModelValues` measure it: the
/// local file wins over the project file and the project file over the user file,
/// `ANTHROPIC_MODEL` wins over the settings and `--model` over both, an empty `ANTHROPIC_MODEL`
/// counts as unset, and the variable or the option wins over an empty local model. The cases
/// where the comparator sends its built-in default are the next test's. The files stay unchanged.
/// With a local file in the trusted workspace, the home directory gains the global git ignore file
/// with the local file's rule, as the fixture measured it with git absent and `XDG_CONFIG_HOME`
/// unset, in Ryuzi's names (ADR 0004, ADR 0005).
#[test]
fn print_model_setting_local_over_project_over_user_under_the_variable_and_the_option() {
    let shape = common::fixture("print/stdin-text.json");
    let expected = &shape["expected"];
    let fixture = common::fixture("settings/model-precedence-print.json");
    let mut count = 0;
    for case in trusted_precedence_cases(&fixture) {
        if !case.configured {
            continue;
        }
        count += 1;
        let (argv, model, settings) = (&case.argv, &case.model, &case.settings);
        let env = [("XDG_CONFIG_HOME", None)];
        let run = Run::launch(
            argv,
            &case.stdin,
            model.as_deref(),
            &env,
            StderrReader::Piped,
            settings,
            true,
        );
        let context = format!("{argv:?} {model:?} {settings:?}");

        run.assert_streams(expected);
        assert_eq!(run.stdout(), expected["stdoutUtf8"].str(), "{context}");
        run.assert_request_with(&shape, &case.sent, &case.stdin);
        let home: &[&str] = match case.ignore {
            Some(_) => &[".config/", ".config/git/", ".config/git/ignore"],
            None => &[],
        };
        run.assert_settings_untouched(settings, true, &["ryuzi/"], home);
        if let Some(rule) = &case.ignore {
            let file = run
                .dirs
                .dir("home")
                .join(".config")
                .join("git")
                .join("ignore");
            let text = std::fs::read_to_string(file).unwrap();
            assert_eq!(&text, rule, "{context}");
        }
    }
    assert_eq!(count, 13, "the answered cases");
}

/// An empty `model` in a settings file wins the merge over the lower files' models and leaves no
/// Model: the local file's over the project file's (s11), and the project file's over the user
/// file's (s13), in a trusted workspace with the prompt on stdin. The comparator answers these
/// with its built-in default (`model-precedence-print.json`, `emptyModelValues`), which ADR 0020
/// replaces with its line. So nothing is sent and no entry is made, not even the global git ignore
/// file that the comparator writes in s11 while it answers.
#[test]
fn print_an_empty_model_setting_hides_the_lower_files() {
    let fixture = common::fixture("settings/model-precedence-print.json");
    let mut count = 0;
    for case in trusted_precedence_cases(&fixture) {
        if case.configured {
            continue;
        }
        count += 1;
        let settings = case.settings;
        let run = Run::launch(
            &case.argv,
            &case.stdin,
            case.model.as_deref(),
            &[("XDG_CONFIG_HOME", None)],
            StderrReader::Piped,
            &settings,
            true,
        );
        let context = format!("{settings:?}");

        assert_eq!(run.stderr(), format!("{}\n", no_model_line()), "{context}");
        assert_eq!(run.output.status.code(), Some(1), "{context}");
        assert_eq!(run.stdout(), "", "{context}");
        run.assert_no_request();
        run.assert_settings_untouched(&settings, true, &[], &[]);
    }
    assert_eq!(count, 2, "s11 and s13");
}

/// Without `RYUZI_CONFIG_DIR`, the user settings file is `settings.json` in `.ryuzi` in the home
/// directory, the global data directory that ADR 0004 maps from the comparator's `~/.claude/`.
/// A `settings.json` in the home directory itself is not read, and with `RYUZI_CONFIG_DIR` set the
/// home's `.ryuzi` is not read either: the cases of `user-settings-home-print.json`, in an
/// untrusted workspace with no other settings. Where the comparator sends its built-in default,
/// Ryuzi gives ADR 0020's line.
#[test]
fn print_reads_the_user_model_from_ryuzi_in_home_without_a_profile_override() {
    let shape = common::fixture("print/stdin-text.json");
    let expected = &shape["expected"];
    let fixture = common::fixture("settings/user-settings-home-print.json");
    let argv = fixture["argv"].strings();
    let line = fixture["stdinUtf8"].str();
    // The fixture's file holds model-precedence-print.json's user model.
    let precedence = common::fixture("settings/model-precedence-print.json");
    let user = &precedence["sources"]["user"]["content"];
    let content = format!("{}\n", user.to_text());
    let holding = format!("holding {}", user.to_text().replace(':', ": "));
    assert!(fixture["conditions"]
        .strings()
        .iter()
        .any(|condition| condition.contains(&holding)));
    let in_ryuzi: &[&str] = &[".ryuzi/", ".ryuzi/settings.json"];
    let in_home: &[&str] = &["settings.json"];
    let mut count = 0;
    for case in fixture["cases"].array() {
        count += 1;
        // The file's place in Ryuzi's names, and the home's entries.
        let (source, home) = match case["file"].str() {
            r"{home}\.claude\settings.json" => ("home user", in_ryuzi),
            r"{home}\settings.json" => ("home", in_home),
            other => panic!("no place for {other}"),
        };
        let profile_override = case
            .get("environment")
            .is_some_and(|env| env.get("CLAUDE_CONFIG_DIR").is_some());
        let read = case["requestModel"].str() == user["model"].str();
        let settings = [(source.to_owned(), content.clone())];
        let env: &[(&str, Option<&str>)] = match profile_override {
            true => &[],
            false => &[("RYUZI_CONFIG_DIR", None)],
        };
        let run = Run::launch(
            &argv,
            line,
            None,
            env,
            StderrReader::Piped,
            &settings,
            false,
        );
        let context = format!("{source} {env:?}");

        if read {
            run.assert_streams(expected);
            assert_eq!(run.stdout(), expected["stdoutUtf8"].str(), "{context}");
            run.assert_request_with(&shape, user["model"].str(), line);
            run.assert_settings_untouched(&settings, false, &["ryuzi/"], home);
        } else {
            assert_eq!(run.stderr(), format!("{}\n", no_model_line()), "{context}");
            assert_eq!(run.output.status.code(), Some(1), "{context}");
            assert_eq!(run.stdout(), "", "{context}");
            run.assert_no_request();
            run.assert_settings_untouched(&settings, false, &[], home);
        }
    }
    assert_eq!(count, 3, "the fixture's cases");
}

/// ADR 0006 withholds only untrusted values that change where a request goes or its credentials,
/// so an untrusted workspace's same-Provider model applies, as on the comparator. Here that is
/// `model-precedence-print.json` with its own argv and an untrusted workspace, and the print cases
/// of `untrusted-project-values.json` without `ANTHROPIC_MODEL`. In the latter, the project's
/// model goes with its header, the allow-rule notice comes only untrusted, and the JSON result is
/// keyed by that model. The mock replies with text, so there is one request (the tool loop is M4).
/// Last, the cases of `provider-qualified-model-print.json`, a project's `anthropic::<id>`.
#[test]
fn print_applies_an_untrusted_workspaces_same_provider_model() {
    let shape = common::fixture("print/stdin-text.json");
    let fixture = common::fixture("settings/model-precedence-print.json");
    let expected = &fixture["expected"];
    let argv = fixture["argv"].strings();
    let sources = &fixture["sources"];
    for case in fixture["cases"].array() {
        let settings: Vec<(String, String)> = case["present"]
            .strings()
            .into_iter()
            .map(|source| {
                let content = format!("{}\n", sources[source.as_str()]["content"].to_text());
                (source, content)
            })
            .collect();
        let run = Run::launch(
            &argv,
            fixture["stdinUtf8"].str(),
            None,
            &[],
            StderrReader::Piped,
            &settings,
            false,
        );

        run.assert_streams(expected);
        assert_eq!(run.stdout(), expected["stdoutUtf8"].str(), "{settings:?}");
        run.assert_request_with(&shape, case["requestModel"].str(), &argv[1]);
        run.assert_settings_untouched(&settings, false, &["ryuzi/"], &[]);
    }

    let values = common::fixture("settings/untrusted-project-values.json");
    let settings = format!("{}\n", values["projectSettings"].to_text());
    let json = common::fixture("print/json-result.json");
    let template = &json["expected"]["stdoutJsonTemplate"];
    let [untrusted, trusted] = values["print"]["cases"].array() else {
        panic!("two print cases")
    };
    assert_eq!(values["print"]["argv"].strings(), ARGV);
    for (case, trust) in [(untrusted, false), (trusted, true)] {
        let name = case["name"].str();
        let expected = &case["expect"];
        let layout = TrustLayout::new("workspace");
        let key = forward(&layout.cwd);
        if trust {
            layout.seed(std::slice::from_ref(&key));
        }
        let run = layout.run_with_model(&settings, &[], None);

        let stderr = expected["stderrUtf8"].str().replace("{workspaceFwd}", &key);
        assert_eq!(run.stderr(), layout.notice(&stderr), "{name}");
        assert_eq!(run.output.status.code(), Some(0), "{name}");
        let model = expected["eachRequest"]["model"].str();
        let header = expected["eachRequest"]["header"].strings();
        assert_eq!(run.primary.len(), 1, "{name}");
        let body = Json::parse(run.primary[0]["bodyUtf8"].str());
        assert_eq!(body["model"].str(), model, "{name}");
        assert_eq!(
            request_header(&run.primary[0], &header[0]),
            Some(header[1].as_str()),
            "{name}"
        );
        let stdout = std::str::from_utf8(&run.output.stdout).expect("UTF-8 stdout");
        assert_json_result(stdout, template, model);
        let seeded = if trust { vec![key] } else { vec![] };
        layout.assert_untouched(&seeded, name);
    }

    // A provider-qualified project model, untrusted and trusted (`provider-qualified-model-print.json`).
    // The comparator sends the whole string and keys the JSON result by it; Ryuzi sends the Model ID
    // after `anthropic::` to the Anthropic adapter and keys the result by the ID it sends, with the
    // same canonicalModel (model-option.json's split, not parity).
    let qualified = common::fixture("settings/provider-qualified-model-print.json");
    let cases = qualified["cases"].array();
    let usage = cases
        .iter()
        .find_map(|case| case["expect"].get("stdoutJson"))
        .expect("a JSON case");
    let Json::Object(usage) = &usage["modelUsage"] else {
        panic!("modelUsage")
    };
    let [(whole, entry)] = usage.as_slice() else {
        panic!("one model")
    };
    let sent = whole
        .strip_prefix("anthropic::")
        .expect("an anthropic:: ID");
    assert_eq!(entry["canonicalModel"].str(), sent);
    let settings = vec![(
        "project".to_owned(),
        format!("{{\"model\":{}}}\n", quote(whole)),
    )];
    let expected = &qualified["expected"];
    for case in cases {
        let name = case["name"].str();
        let argv = case.get("argv").unwrap_or(&qualified["argv"]).strings();
        let stdin = case
            .get("stdinUtf8")
            .unwrap_or(&qualified["stdinUtf8"])
            .str();
        let trusted = case["trusted"].bool();
        let run = Run::launch(
            &argv,
            stdin,
            None,
            &[],
            StderrReader::Piped,
            &settings,
            trusted,
        );

        assert_eq!(run.stderr(), expected["stderrUtf8"].str(), "{name}");
        assert_eq!(
            run.output.status.code().map(i64::from),
            Some(expected["exitCode"].integer()),
            "{name}"
        );
        match case["expect"].get("stdoutJson") {
            Some(_) => assert_json_result(run.stdout(), template, sent),
            None => assert_eq!(run.stdout(), case["expect"]["stdoutUtf8"].str(), "{name}"),
        }
        let prompt = if stdin.is_empty() { &argv[1] } else { stdin };
        run.assert_request_with(&shape, sent, prompt);
        run.assert_settings_untouched(&settings, trusted, &["ryuzi/"], &[]);
    }
}

/// ADR 0020's line under the Provider settings not yet tested, with no Model: an empty key, an
/// unset base URL, an `https://` base URL and an empty `ANTHROPIC_MODEL`. Ryuzi checks the Model
/// before the Provider's settings, so each gets the line, sends nothing and leaves no entry. The
/// input errors and the stream-json requirement still come first, with their own effects, under
/// the same settings, as on the comparator (`input-checks-before-provider-settings.json`).
#[test]
fn print_reports_a_missing_model_after_the_input_checks_and_before_the_provider_settings() {
    let line = format!("{}\n", no_model_line());
    let stdin_text = common::fixture("print/stdin-text.json");
    let settings: [(&str, Option<&str>); 4] = [
        ("ANTHROPIC_API_KEY", Some("")),
        ("ANTHROPIC_BASE_URL", None),
        ("ANTHROPIC_BASE_URL", Some("https://127.0.0.1:{mockPort}")),
        ("ANTHROPIC_MODEL", Some("")),
    ];
    for setting in settings {
        let env = [setting];
        let argv = stdin_text["argv"].strings();
        let run = Run::with_env(&argv, stdin_text["stdinUtf8"].str(), None, &env);

        assert_eq!(run.stderr(), line, "{env:?}");
        assert_eq!(run.output.status.code(), Some(1), "{env:?}");
        assert_eq!(run.stdout(), "", "{env:?}");
        run.assert_no_request();
        run.dirs.assert_untouched();
    }

    let no_input = common::fixture("print/no-input.json");
    let whitespace = common::fixture("print/whitespace-only-input.json");
    let errors = common::fixture("print/input-and-value-errors.json");
    let error = |argv: &[&str], stdin: &str| {
        errors["cases"]
            .array()
            .iter()
            .find(|case| case["argv"].strings() == argv && case["stdinUtf8"].str() == stdin)
            .unwrap_or_else(|| panic!("no case {argv:?} with stdin {stdin:?}"))
    };
    let empty_argument = error(&["-p", ""], "");
    let stream_json = error(
        &["-p", "--output-format", "stream-json"],
        "Reply with one line.\n",
    );
    for case in [empty_argument, stream_json] {
        assert_eq!(case["expect"]["entries"].str(), "initialized");
    }
    let initialized = &errors["expected"]["entriesInitialized"];
    let firsts = [
        (
            &no_input,
            &no_input["expected"],
            &no_input["expected"]["entriesAfterExit"],
        ),
        (
            &whitespace,
            &whitespace["expected"],
            &whitespace["expected"]["entriesAfterExit"],
        ),
        (empty_argument, &empty_argument["expect"], initialized),
        (stream_json, &stream_json["expect"], initialized),
    ];
    for setting in &settings[..3] {
        for (case, expect, entries) in firsts {
            let argv = case["argv"].strings();
            let env = [*setting];
            let run = Run::with_env(&argv, case["stdinUtf8"].str(), None, &env);

            run.assert_streams(expect);
            assert_eq!(run.stdout(), expect["stdoutUtf8"].str(), "{argv:?} {env:?}");
            run.assert_no_request();
            run.assert_effects(entries);
        }
    }

    // The four cases `input-checks-before-provider-settings.json` measures, with no Model and with
    // its control's.
    let order = common::fixture("print/input-checks-before-provider-settings.json");
    let control = order["controls"]["environment"]["ANTHROPIC_MODEL"].str();
    for case in order["cases"].array() {
        let argv = case["argv"].strings();
        let Json::Object(environment) = &case["environment"] else {
            panic!("environment")
        };
        let env: Vec<(&str, Option<&str>)> = environment
            .iter()
            .map(|(name, value)| (name.as_str(), Some(value.str())))
            .collect();
        let expect = &case["expect"];
        assert_eq!(expect["entries"].str(), "initialized");
        for model in [None, Some(control)] {
            let run = Run::with_env(&argv, case["stdinUtf8"].str(), model, &env);

            run.assert_streams(expect);
            assert_eq!(run.stdout(), expect["stdoutUtf8"].str(), "{argv:?} {env:?}");
            run.assert_no_request();
            run.assert_effects(initialized);
        }
    }
}

/// Prefer Messages, falling back to the first available format (ADR 0080).
#[test]
#[ignore = "live lane: needs network access to OpenCode Free"]
fn print_stdin_text_against_opencode_free() {
    let models = common::live::FreeModels::fetch();
    let model = models.pick("messages", None);
    let dirs = FreshDirs::new();
    let mut command = dirs.command(&["-p", "--model", &format!("opencode-free::{model}")]);
    let output = feed(&mut command, "Reply with one line.\n");
    let stdout = common::live::stdout(output);
    let reply = stdout.strip_suffix('\n').expect("a final LF");
    assert!(!reply.trim().is_empty(), "an empty reply");
}

/// The workspace's settings in `print-trust-home-and-repo-subfolder.json`: one project allow rule.
#[cfg(windows)]
const ALLOW_RULE: &str = "{\"permissions\": {\"allow\": [\"Bash(mkdir c09-marker)\"]}}\n";

/// Print mode decides trust by one `projects` entry: the home directory's own entry when the
/// workspace is the home directory, and the repository root's entry in a repository subfolder,
/// where the subfolder's own entry does not count. Outside a repository, a trusted parent
/// folder's entry does not trust the folder below it. Untrusted, the project allow rule is
/// ignored with a one-line notice whose remedy names that entry, in Ryuzi's own files (ADR 0004,
/// 0005). The mock replies with text, so there is one request: the fixture's Bash call and
/// second request need the tool loop (M4).
#[test]
#[cfg(windows)]
fn print_trust_comes_from_the_home_or_repository_root_entry() {
    let fixture = common::fixture("settings/print-trust-home-and-repo-subfolder.json");
    assert_eq!(fixture["argv"].strings(), ARGV);
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let layout = TrustLayout::new(case["layout"].str());
        let home = forward(layout.dirs.dir("home"));
        let repo = format!("{home}/outer/repo");
        let parent = format!("{home}/outer");
        let keys: Vec<String> = match &case["profileProjects"] {
            Json::Null => Vec::new(),
            Json::Object(members) => members
                .iter()
                .map(|(key, _)| {
                    key.replace("{homeFwd}", &home)
                        .replace("{repoFwd}", &repo)
                        .replace("{parentFwd}", &parent)
                })
                .collect(),
            other => panic!("{name}: profileProjects {other:?}"),
        };
        if !keys.is_empty() {
            layout.seed(&keys);
        }
        let expected = &case["expect"];
        let stderr = match expected["stderrUtf8"].str() {
            text if text.starts_with("as in the previous case") => previous_stderr(&fixture, case),
            text => text.to_string(),
        };
        let run = layout.run(ALLOW_RULE, &[]);

        assert_eq!(run.stderr(), layout.notice(&stderr), "{name}");
        assert_eq!(run.output.status.code(), Some(0), "{name}");
        assert_eq!(run.result()["result"].str(), "Mock reply.", "{name}");
        assert_eq!(run.primary.len(), 1, "{name}: {:?}", run.primary);
        layout.assert_untouched(&keys, name);
    }
}

/// `untrusted-project-values.json`'s print cases without the project model, which waits for a
/// print-mode model setting (ADR 0020): the project env applies before trust, here a header on
/// every request, and only the allow rule is ignored, with the notice.
#[test]
fn print_applies_project_env_before_trust_and_ignores_its_allow_rules() {
    let fixture = common::fixture("settings/untrusted-project-values.json");
    let project = &fixture["projectSettings"];
    let Json::Object(env) = &project["env"] else {
        panic!("an env object")
    };
    let env: Vec<String> = env
        .iter()
        .map(|(name, value)| format!("{}: {}", quote(name), quote(value.str())))
        .collect();
    let allow: Vec<String> = project["permissions"]["allow"]
        .strings()
        .iter()
        .map(|rule| quote(rule))
        .collect();
    let settings = format!(
        "{{\"env\": {{{}}}, \"permissions\": {{\"allow\": [{}]}}}}\n",
        env.join(", "),
        allow.join(", ")
    );
    let [untrusted, trusted] = fixture["print"]["cases"].array() else {
        panic!("two print cases")
    };
    for (case, trust) in [(untrusted, false), (trusted, true)] {
        let name = case["name"].str();
        let expected = &case["expect"];
        let layout = TrustLayout::new("workspace");
        let key = forward(&layout.cwd);
        if trust {
            layout.seed(std::slice::from_ref(&key));
        }
        let run = layout.run(&settings, &[]);

        let stderr = expected["stderrUtf8"].str().replace("{workspaceFwd}", &key);
        assert_eq!(run.stderr(), layout.notice(&stderr), "{name}");
        assert_eq!(run.output.status.code(), Some(0), "{name}");
        let header = expected["eachRequest"]["header"].strings();
        assert_eq!(run.primary.len(), 1, "{name}");
        assert_eq!(
            request_header(&run.primary[0], &header[0]),
            Some(header[1].as_str()),
            "{name}"
        );
        let seeded = if trust { vec![key] } else { vec![] };
        layout.assert_untouched(&seeded, name);
    }
}

/// ADR 0006: untrusted, project env values that would change a request's destination or its
/// credentials are not applied, with Ryuzi's one-line notice naming them; the request goes where
/// the process environment says, with its key. Trusted, they apply, over the process environment,
/// as the comparator applies them trusted or not (this cycle's differential).
#[test]
fn print_withholds_untrusted_destinations_and_credentials() {
    let settings = "{\"env\": {\"ANTHROPIC_BASE_URL\": \"{mockB}\", \"ANTHROPIC_API_KEY\": \
                    \"sk-ant-project-key-not-real\", \"ANTHROPIC_CUSTOM_HEADERS\": \"X-Project: \
                    from-project-env\"}}\n";
    let layout = TrustLayout::new("workspace");
    let key = forward(&layout.cwd);
    let run = layout.run(
        settings,
        &[("ANTHROPIC_CUSTOM_HEADERS", "X-Project: from-process")],
    );
    assert_eq!(
        run.stderr(),
        format!(
            "Ignoring 2 env entries from .ryuzi/settings.json that would change where requests \
             go or the credentials they carry (ANTHROPIC_BASE_URL, ANTHROPIC_API_KEY): this \
             workspace has not been trusted. Run Ryuzi interactively here once and accept the \
             trust dialog, or set projects[\"{key}\"].hasTrustDialogAccepted: true in {}.\n",
            layout.state_file().display()
        )
    );
    assert_eq!(run.output.status.code(), Some(0));
    assert!(run.secondary.is_empty(), "{:?}", run.secondary);
    assert_eq!(run.primary.len(), 1);
    assert_eq!(
        request_header(&run.primary[0], "x-api-key"),
        Some(DUMMY_KEY)
    );
    assert_eq!(
        request_header(&run.primary[0], "X-Project"),
        Some("from-project-env")
    );
    layout.assert_untouched(&[], "untrusted");

    let layout = TrustLayout::new("workspace");
    let key = forward(&layout.cwd);
    layout.seed(std::slice::from_ref(&key));
    let run = layout.run(
        settings,
        &[("ANTHROPIC_CUSTOM_HEADERS", "X-Project: from-process")],
    );
    assert_eq!(run.stderr(), "");
    assert_eq!(run.output.status.code(), Some(0));
    assert!(run.primary.is_empty(), "{:?}", run.primary);
    assert_eq!(run.secondary.len(), 1);
    assert_eq!(
        request_header(&run.secondary[0], "x-api-key"),
        Some("sk-ant-project-key-not-real")
    );
    assert_eq!(
        request_header(&run.secondary[0], "X-Project"),
        Some("from-project-env")
    );
    layout.assert_untouched(&[key], "trusted");
}

/// `projectEnvOverProcess` in `untrusted-project-values.json`: the project's env value of a
/// variable replaces the process value whole, untrusted and trusted, so the request carries
/// only the project's custom header; without a project file the process value is sent.
#[test]
fn print_project_env_replaces_the_process_value() {
    let fixture = common::fixture("settings/untrusted-project-values.json");
    let record = &fixture["projectEnvOverProcess"];
    let argv: Vec<String> = record["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let expect = &record["expect"];
    let [untrusted, trusted, control] = record["cases"].array() else {
        panic!("three cases")
    };
    let pair = |case: &Json| case["header"].strings();
    let (project, process) = (pair(untrusted), pair(control));
    let settings = format!(
        "{{\"env\": {{\"ANTHROPIC_CUSTOM_HEADERS\": {}}}}}\n",
        quote(&format!("{}: {}", project[0], project[1]))
    );
    let process_value = format!("{}: {}", process[0], process[1]);
    for (case, trust, with_settings) in [
        (untrusted, false, true),
        (trusted, true, true),
        (control, false, false),
    ] {
        let name = case["name"].str();
        let layout = TrustLayout::new("workspace");
        let key = forward(&layout.cwd);
        let seeded = if trust { vec![key] } else { vec![] };
        if trust {
            layout.seed(&seeded);
        }
        let run = layout.run_with(
            &argv,
            "",
            with_settings.then_some(settings.as_str()),
            &[("ANTHROPIC_CUSTOM_HEADERS", &process_value)],
        );

        assert_eq!(run.stderr(), expect["stderrUtf8"].str(), "{name}");
        assert_eq!(
            String::from_utf8_lossy(&run.output.stdout),
            expect["stdoutUtf8"].str(),
            "{name}"
        );
        assert_eq!(
            run.output.status.code().map(i64::from),
            Some(expect["exitCode"].integer()),
            "{name}"
        );
        assert_eq!(
            run.primary.len() as i64,
            expect["providerRequests"].integer(),
            "{name}"
        );
        let header = pair(case);
        let request = &run.primary[0];
        assert_eq!(
            request_header(request, &header[0]),
            Some(header[1].as_str()),
            "{name}"
        );
        let other = if with_settings {
            &process[0]
        } else {
            &project[0]
        };
        assert_eq!(request_header(request, other), None, "{name}");
        layout.assert_files(&seeded, with_settings, name);
    }
}

/// `textOnlyNotice` in `untrusted-project-values.json`: untrusted, the allow notice is printed
/// although the reply is text only and no tool is called, with JSON output too; trusted, stderr
/// stays empty.
#[test]
fn print_allow_notice_with_a_text_only_reply() {
    let fixture = common::fixture("settings/untrusted-project-values.json");
    let record = &fixture["textOnlyNotice"];
    let expect = &record["expect"];
    let cases = record["cases"].array();
    for case in cases {
        let name = case["name"].str();
        // The cases without settings of their own have the first case's one allow entry.
        let settings = case
            .get("projectSettings")
            .unwrap_or(&cases[0]["projectSettings"])
            .to_text();
        let argv: Vec<String> = case["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let json = argv.contains(&"json");
        let trusted = name.contains("trusted (control)");
        let layout = TrustLayout::new("workspace");
        let seeded = if trusted {
            vec![forward(&layout.cwd)]
        } else {
            vec![]
        };
        if trusted {
            layout.seed(&seeded);
        }
        let run = layout.run_with(&argv, "", Some(&settings), &[]);

        let stderr = match case["stderrUtf8"].str() {
            "the one-entry notice above" => cases[0]["stderrUtf8"].str(),
            text => text,
        };
        assert_eq!(run.stderr(), layout.notice(stderr), "{name}");
        assert_eq!(
            run.output.status.code().map(i64::from),
            Some(expect["exitCode"].integer())
        );
        assert_eq!(
            run.primary.len() as i64,
            expect["providerRequests"].integer()
        );
        match json {
            true => {
                let result = run.result();
                assert_eq!(result["subtype"].str(), "success", "{name}");
                assert_eq!(result["num_turns"].integer(), 1, "{name}");
                assert_eq!(result["result"].str(), "Mock reply.", "{name}");
                assert_eq!(result["permission_denials"], Json::Array(vec![]), "{name}");
            }
            false => assert_eq!(
                String::from_utf8_lossy(&run.output.stdout),
                "Mock reply.\n",
                "{name}"
            ),
        }
        layout.assert_untouched(&seeded, name);
    }
}

/// `custom-header-control-characters-print.json` with the prompt on stdin: a CR left in a
/// custom header's value stops the turn before any request with the comparator's one-line
/// message on stdout and exit 1; an LF ends the value; TAB and DEL are sent unchanged; a NUL
/// in a project env value drops that entry. Each case runs with the value in the process
/// environment and in a trusted project's env, as the fixture lists.
#[test]
fn print_custom_header_control_characters_as_measured() {
    let fixture = common::fixture("settings/custom-header-control-characters-print.json");
    let prompt = fixture["argv"].strings()[1].clone();
    assert_eq!(fixture["argv"].strings(), ["-p", prompt.as_str()]);
    let own = [
        "Accept",
        "Content-Type",
        "User-Agent",
        "anthropic-version",
        "x-api-key",
        "Host",
        "Content-Length",
    ];
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let control = name
            .split("U+")
            .nth(1)
            .and_then(|code| u32::from_str_radix(&code[..4], 16).ok())
            .and_then(char::from_u32)
            .unwrap_or_else(|| panic!("{name}: no code point"));
        let value = format!("X-C09-Ctl: a{control}b");
        let expect = &case["expect"];
        for source in case["sources"].strings() {
            let context = format!("{name}, {source}");
            let layout = TrustLayout::new("workspace");
            let (settings, env, seeded) = match source.as_str() {
                "process" => (
                    None,
                    vec![("ANTHROPIC_CUSTOM_HEADERS", value.as_str())],
                    vec![],
                ),
                "project" => {
                    let seeded = vec![forward(&layout.cwd)];
                    layout.seed(&seeded);
                    let settings = format!(
                        "{{\"env\": {{\"ANTHROPIC_CUSTOM_HEADERS\": {}}}}}\n",
                        quote(&value)
                    );
                    (Some(settings), vec![], seeded)
                }
                other => panic!("{context}: no source {other}"),
            };
            let run = layout.run_with(&["-p"], &prompt, settings.as_deref(), &env);

            assert_eq!(
                String::from_utf8_lossy(&run.output.stdout),
                expect["stdoutUtf8"].str(),
                "{context}"
            );
            assert_eq!(run.stderr(), expect["stderrUtf8"].str(), "{context}");
            assert_eq!(
                run.output.status.code().map(i64::from),
                Some(expect["exitCode"].integer()),
                "{context}"
            );
            assert_eq!(
                run.primary.len() as i64,
                expect["providerRequests"].integer(),
                "{context}"
            );
            if let Some(request) = run.primary.first() {
                let custom: Vec<String> = request["headers"]
                    .array()
                    .iter()
                    .filter(|pair| {
                        !own.iter()
                            .any(|own| own.eq_ignore_ascii_case(pair[0].str()))
                    })
                    .map(|pair| format!("{}: {}", pair[0].str(), pair[1].str()))
                    .collect();
                match expect.get("headerLineHex") {
                    Some(hex) => {
                        assert_eq!(custom, [expect["headerLineReceived"].str()], "{context}");
                        let bytes: String = custom[0]
                            .bytes()
                            .map(|byte| format!("{byte:02x}"))
                            .collect();
                        assert_eq!(bytes, hex.str(), "{context}");
                    }
                    None => assert!(custom.is_empty(), "{context}: sent {custom:?}"),
                }
            }
            layout.assert_files(&seeded, settings.is_some(), &context);
        }
    }
}

/// The argv of the print trust fixtures.
const ARGV: [&str; 4] = [
    "-p",
    "Create the marker directory.",
    "--output-format",
    "json",
];

/// The stderr of the case before `case`, for a case that says it is the same.
#[cfg(windows)]
fn previous_stderr(fixture: &Json, case: &Json) -> String {
    let cases = fixture["cases"].array();
    let index = cases
        .iter()
        .position(|other| std::ptr::eq(other, case))
        .unwrap();
    cases[index - 1]["expect"]["stderrUtf8"].str().to_string()
}

fn forward(path: &std::path::Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// The value of the request header `name`, by its exact spelling.
fn request_header<'a>(request: &'a Json, name: &str) -> Option<&'a str> {
    request["headers"]
        .array()
        .iter()
        .find(|pair| pair[0].str() == name)
        .map(|pair| pair[1].str())
}

/// The print fixtures' layouts in fresh directories: the workspace directory, the home directory
/// itself, or the empty subfolder `sub` of a repository at home\outer\repo made as `git init`
/// leaves it. The profile is the config directory, through `RYUZI_CONFIG_DIR`.
struct TrustLayout {
    dirs: FreshDirs,
    cwd: std::path::PathBuf,
    profile: std::path::PathBuf,
}

/// A print run against two mocks: the one the process environment names, and a second one that
/// project settings can name as `{mockB}`.
struct TrustRun {
    output: Output,
    primary: Vec<Json>,
    secondary: Vec<Json>,
}

impl TrustRun {
    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.output.stderr).into_owned()
    }

    fn result(&self) -> Json {
        Json::parse(
            std::str::from_utf8(&self.output.stdout)
                .expect("UTF-8 stdout")
                .trim_end(),
        )
    }
}

impl TrustLayout {
    fn new(kind: &str) -> TrustLayout {
        let dirs = FreshDirs::new();
        let cwd = match kind {
            "workspace" => dirs.workspace.clone(),
            "home" => dirs.dir("home").to_path_buf(),
            "repoSubfolder" => {
                let repo = dirs.dir("home").join("outer").join("repo");
                for dir in [r".git\objects", r".git\refs\heads", "sub"] {
                    std::fs::create_dir_all(repo.join(dir)).unwrap();
                }
                std::fs::write(repo.join(".git").join("HEAD"), "ref: refs/heads/main\n").unwrap();
                repo.join("sub")
            }
            "parentFolder" => {
                let workspace = dirs.dir("home").join("outer").join("ws");
                std::fs::create_dir_all(&workspace).unwrap();
                workspace
            }
            other => panic!("no layout {other}"),
        };
        let profile = dirs.dir("config").to_path_buf();
        TrustLayout { dirs, cwd, profile }
    }

    fn state_file(&self) -> std::path::PathBuf {
        self.profile.join(".ryuzi.json")
    }

    /// A global state file that holds only these trusted entries.
    fn seed(&self, keys: &[String]) {
        let entries: Vec<String> = keys
            .iter()
            .map(|key| format!("\"{key}\": {{\"hasTrustDialogAccepted\": true}}"))
            .collect();
        let state = format!("{{\"projects\": {{{}}}}}\n", entries.join(", "));
        std::fs::write(self.state_file(), state).unwrap();
    }

    /// The comparator's notice with Ryuzi's names: its project file (ADR 0005), its name, and its
    /// global state file (ADR 0004).
    fn notice(&self, text: &str) -> String {
        text.replace(".claude/settings.json", ".ryuzi/settings.json")
            .replace("{productName}", "Ryuzi")
            .replace(
                "{profile}\\.claude.json",
                &self.state_file().display().to_string(),
            )
            .replace("{homeFwd}", &forward(self.dirs.dir("home")))
            .replace(
                "{repoFwd}",
                &format!("{}/outer/repo", forward(self.dirs.dir("home"))),
            )
            .replace(
                "{parentFwd}",
                &format!("{}/outer", forward(self.dirs.dir("home"))),
            )
            .replace("{workspaceFwd}", &forward(&self.cwd))
    }

    /// Writes the project settings, with `{mockB}` naming the second mock, and runs the fixtures'
    /// argv with stdin at end of file, a dummy key and a configured model (ADR 0020).
    fn run(&self, settings: &str, env: &[(&str, &str)]) -> TrustRun {
        self.run_with(&ARGV, "", Some(settings), env)
    }

    /// As `run`, with `ANTHROPIC_MODEL` set to `model`, or unset when it is `None`.
    fn run_with_model(
        &self,
        settings: &str,
        env: &[(&str, &str)],
        model: Option<&str>,
    ) -> TrustRun {
        self.launch(&ARGV, "", Some(settings), env, model)
    }

    /// As `run`, with `argv` and `stdin`, and without a project settings file when `settings`
    /// is `None`.
    fn run_with(
        &self,
        argv: &[&str],
        stdin: &str,
        settings: Option<&str>,
        env: &[(&str, &str)],
    ) -> TrustRun {
        self.launch(argv, stdin, settings, env, Some("claude-opus-5-5"))
    }

    /// As `run_with`, with `ANTHROPIC_MODEL` set to `model`, or unset when it is `None`.
    fn launch(
        &self,
        argv: &[&str],
        stdin: &str,
        settings: Option<&str>,
        env: &[(&str, &str)],
        model: Option<&str>,
    ) -> TrustRun {
        let primary = MockProvider::start(self.dirs.harness(), "Mock reply.");
        let secondary_dir = self.dirs.harness().join("secondary");
        std::fs::create_dir(&secondary_dir).unwrap();
        let secondary = MockProvider::start(&secondary_dir, "Mock reply.");
        if let Some(settings) = settings {
            let project = self.cwd.join(".ryuzi");
            std::fs::create_dir_all(&project).unwrap();
            std::fs::write(
                project.join("settings.json"),
                settings.replace("{mockB}", &secondary.base_url()),
            )
            .unwrap();
        }
        let mut command = self.dirs.command(argv);
        command
            .current_dir(&self.cwd)
            .env("RYUZI_CONFIG_DIR", &self.profile)
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", primary.base_url());
        if let Some(model) = model {
            command.env("ANTHROPIC_MODEL", model);
        }
        command.envs(env.iter().copied());
        let output = feed(&mut command, stdin);
        TrustRun {
            output,
            primary: primary.finish(),
            secondary: secondary.finish(),
        }
    }

    /// The run changed no file: the global state file still holds exactly the seeded entries,
    /// the workspace only its settings, and the temporary directory only `ryuzi/` (ADR 0019).
    fn assert_untouched(&self, keys: &[String], context: &str) {
        self.assert_files(keys, true, context);
    }

    /// As `assert_untouched`, for a workspace that holds a project settings file only when
    /// `settings` is set.
    fn assert_files(&self, keys: &[String], settings: bool, context: &str) {
        let state = std::fs::read_to_string(self.state_file()).ok();
        match keys {
            [] => assert_eq!(state, None, "{context}: a state file was written"),
            _ => {
                let state = Json::parse(&state.unwrap());
                let Json::Object(projects) = &state["projects"] else {
                    panic!("{context}: no projects")
                };
                let names: Vec<&String> = projects.iter().map(|(name, _)| name).collect();
                assert_eq!(names, keys.iter().collect::<Vec<_>>(), "{context}");
            }
        }
        let settings: &[&str] = match settings {
            true => &[".ryuzi/", ".ryuzi/settings.json"],
            false => &[],
        };
        assert_eq!(common::entries_of(&self.cwd), settings, "{context}");
        assert_eq!(self.dirs.entries("temp"), ["ryuzi/"], "{context}");
        assert_eq!(
            common::without_journal(&common::entries_of(&self.profile), ""),
            if keys.is_empty() {
                vec![]
            } else {
                vec![".ryuzi.json".to_string()]
            },
            "{context}"
        );
    }
}

/// One run of the packaged binary in fresh directories, with the adapter's environment pointing at
/// a running mock.
struct Run {
    output: Output,
    requests: Vec<Json>,
    port: u16,
    dirs: FreshDirs,
}

impl Run {
    /// Runs a fixture's argv with its stdin.
    fn print(fixture: &Json, model: Option<&str>) -> Run {
        Run::with(
            &fixture["argv"].strings(),
            fixture["stdinUtf8"].str(),
            model,
        )
    }

    /// Runs `argv` with `stdin`, a dummy key, the mock's base URL and, when given, the model.
    fn with(argv: &[String], stdin: &str, model: Option<&str>) -> Run {
        Run::with_env(argv, stdin, model, &[])
    }

    /// As `with`, then sets each variable of `env` to its value, with `{mockPort}` replaced by
    /// the mock's port, or removes it when the value is `None`.
    fn with_env(
        argv: &[String],
        stdin: &str,
        model: Option<&str>,
        env: &[(&str, Option<&str>)],
    ) -> Run {
        Run::launch(argv, stdin, model, env, StderrReader::Piped, &[], false)
    }

    /// As `with_env`, with stderr read as `stderr` says, and with `settings` placed first: each a
    /// source (`user`, `project` or `local`) and its file's content. The profile directory is the
    /// config directory, through `RYUZI_CONFIG_DIR`, and with `trusted` its global state file
    /// holds the workspace's trust record and nothing else. With a reader other than `Piped`, the
    /// output's stderr is what the reader was delivered.
    fn launch(
        argv: &[String],
        stdin: &str,
        model: Option<&str>,
        env: &[(&str, Option<&str>)],
        stderr: StderrReader,
        settings: &[(String, String)],
        trusted: bool,
    ) -> Run {
        let dirs = FreshDirs::new();
        for (source, content) in settings {
            let file = settings_file(&dirs, source);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, content).unwrap();
        }
        if trusted {
            std::fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        }
        let mock = MockProvider::start(dirs.harness(), "Mock reply.");
        let port = mock.port();
        let mut command = dirs.command(argv);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url());
        if let Some(model) = model {
            command.env("ANTHROPIC_MODEL", model);
        }
        for (name, value) in env {
            match value {
                Some(value) => command.env(name, value.replace("{mockPort}", &port.to_string())),
                None => command.env_remove(name),
            };
        }
        let output = match stderr {
            StderrReader::Piped => feed(&mut command, stdin),
            reader => feed_with_stderr(&mut command, stdin, reader),
        };
        Run {
            output,
            requests: mock.finish(),
            port,
            dirs,
        }
    }

    /// The placed settings files and trust record are unchanged and alone in the workspace and
    /// the profile, the temporary directory holds `temp`, home holds `home`, and app data stays
    /// empty.
    fn assert_settings_untouched(
        &self,
        settings: &[(String, String)],
        trusted: bool,
        temp: &[&str],
        home: &[&str],
    ) {
        let mut placed = vec![];
        for (source, content) in settings {
            let file = settings_file(&self.dirs, source);
            let now = std::fs::read_to_string(&file).unwrap();
            assert_eq!(&now, content, "{file:?} changed");
            placed.push(file);
        }
        if trusted {
            let now = std::fs::read_to_string(state_file(&self.dirs)).unwrap();
            assert_eq!(
                now,
                trust_record(&self.dirs),
                "the global state file changed"
            );
            placed.push(state_file(&self.dirs));
        }
        for name in ["workspace", "config"] {
            let dir = self.dirs.dir(name);
            let mut expected: Vec<String> = placed
                .iter()
                .filter_map(|file| file.strip_prefix(dir).ok())
                .flat_map(|file| {
                    let file = file.to_string_lossy().replace('\\', "/");
                    let parent = file
                        .rsplit_once('/')
                        .map(|(parent, _)| format!("{parent}/"));
                    [Some(file), parent]
                })
                .flatten()
                .collect();
            expected.sort();
            expected.dedup();
            assert_eq!(self.dirs.entries_but_journal(name), expected, "{name}");
        }
        assert_eq!(self.dirs.entries("temp"), temp, "temporary directory");
        assert_eq!(self.dirs.entries_but_journal("home"), home, "home");
        for name in ["local", "roaming"] {
            assert!(self.dirs.entries(name).is_empty(), "{name}");
        }
    }

    fn stdout(&self) -> &str {
        std::str::from_utf8(&self.output.stdout).expect("UTF-8 stdout")
    }

    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.output.stderr).into_owned()
    }

    fn assert_streams(&self, expected: &Json) {
        let stderr = String::from_utf8_lossy(&self.output.stderr);
        assert_eq!(stderr, expected["stderrUtf8"].str(), "stderr");
        assert_eq!(
            self.output.status.code().map(i64::from),
            Some(expected["exitCode"].integer()),
            "exit status; stdout {:?}",
            self.stdout()
        );
    }

    fn assert_no_request(&self) {
        assert!(
            self.requests.is_empty(),
            "the mock received {:?}",
            self.requests
        );
    }

    /// The fixture's one request, for its own model and prompt block.
    fn assert_request(&self, fixture: &Json) {
        let expected = &fixture["expected"];
        assert_eq!(expected["providerRequests"].integer(), 1);
        self.assert_request_with(
            fixture,
            expected["request"]["model"].str(),
            expected["request"]["promptBlockUtf8"].str(),
        );
    }

    /// One request in the shape `shape` records: its method and path without the comparator's
    /// beta query, a stream, `model`, and `prompt` as the last user text block. Ryuzi sends its
    /// own User-Agent and none of the comparator's identity headers; the API headers it shares
    /// with the comparator keep their recorded spelling and value.
    fn assert_request_with(&self, shape: &Json, model: &str, prompt: &str) {
        let expected = &shape["expected"]["request"];
        assert_eq!(self.requests.len(), 1, "{:?}", self.requests);
        let request = &self.requests[0];
        assert_eq!(request["method"].str(), expected["method"].str());
        let path = expected["target"].str().split('?').next().unwrap();
        assert_eq!(request["target"].str(), path);

        let body_text = request["bodyUtf8"].str();
        let body = Json::parse(body_text);
        assert_eq!(body["model"].str(), model);
        assert_eq!(body["stream"].bool(), expected["stream"].bool());
        assert_eq!(last_user_text(&body), prompt);

        let headers: Vec<(&str, &str)> = request["headers"]
            .array()
            .iter()
            .map(|pair| (pair[0].str(), pair[1].str()))
            .collect();
        let user_agent = format!("ryuzi/{}", env!("CARGO_PKG_VERSION"));
        assert_eq!(header(&headers, "User-Agent"), Some(user_agent.as_str()));
        let identity = identity_headers(shape);
        let recorded: Vec<(String, String)> = expected["headersInOrder"]
            .array()
            .iter()
            .map(|pair| {
                let value = pair[1]
                    .str()
                    .replace("{dummyKey}", DUMMY_KEY)
                    .replace("{mockPort}", &self.port.to_string())
                    .replace("{bodyLength}", &body_text.len().to_string());
                (pair[0].str().to_owned(), value)
            })
            .collect();
        for (name, value) in &headers {
            let is_identity = identity
                .iter()
                .any(|identity| match identity.strip_suffix('*') {
                    Some(prefix) => name
                        .to_ascii_lowercase()
                        .starts_with(&prefix.to_ascii_lowercase()),
                    None => name.eq_ignore_ascii_case(identity),
                });
            if name.eq_ignore_ascii_case("User-Agent") {
                continue;
            }
            assert!(!is_identity, "sent the comparator's identity header {name}");
            let (recorded_name, recorded_value) = recorded
                .iter()
                .find(|(recorded, _)| recorded.eq_ignore_ascii_case(name))
                .unwrap_or_else(|| panic!("sent {name}, which the comparator does not send"));
            assert_eq!(name, recorded_name, "header name spelling");
            assert_eq!(value, recorded_value, "{name}");
        }
        for required in ["Content-Type", "anthropic-version", "x-api-key", "Host"] {
            assert!(
                header(&headers, required).is_some(),
                "{required} was not sent"
            );
        }
    }

    /// The fixture's effects with Ryuzi's names: workspace, home and app data stay empty; the
    /// temporary directory holds the comparator's entries except its transient file-watch probe
    /// (ADR 0015), with `claude/` named `ryuzi/`. The profile's layout is the comparator's own;
    /// Ryuzi's holds only the run's Session journal, in home's `.ryuzi/` without a profile
    /// override.
    fn assert_entries(&self, expected: &Json) {
        self.assert_effects(&expected["entriesAfterExit"]);
    }

    /// As `assert_entries`, for the entries object `entries` itself.
    fn assert_effects(&self, entries: &Json) {
        let temp: Vec<String> = entries
            .get("temporary directory")
            .map(Json::strings)
            .unwrap_or_default()
            .into_iter()
            .filter(|entry| !entry.contains("fswatch-probe-"))
            .map(|entry| entry.replacen("claude/", "ryuzi/", 1))
            .collect();
        assert_eq!(self.dirs.entries("temp"), temp, "temporary directory");
        for name in ["workspace", "home", "config", "local", "roaming"] {
            assert!(
                self.dirs.entries_but_journal(name).is_empty(),
                "{name}: {:?}",
                self.dirs.entries(name)
            );
        }
    }
}

/// Starts `command` with [`common::stdin_for`] `stdin`, written and closed, and waits for the output.
/// A child that exits without reading stdin leaves the write a broken pipe, which is not a failure.
fn feed(command: &mut std::process::Command, stdin: impl AsRef<[u8]>) -> Output {
    let mut child = command
        .stdin(common::stdin_for(stdin.as_ref()))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch the packaged binary");
    if let Some(mut pipe) = child.stdin.take() {
        match pipe.write_all(stdin.as_ref()) {
            Err(error) if error.kind() != std::io::ErrorKind::BrokenPipe => {
                panic!("write stdin: {error}")
            }
            _ => drop(pipe),
        }
    }
    child
        .wait_with_output()
        .expect("wait for the packaged binary")
}

/// Every stderr reader case runs this many times, each in fresh directories, as the fixture did.
const RUNS: usize = 2;
/// The fixture reader's single read, in bytes (`fixtures/print/print-errors-stderr-closed.json`).
const FIRST_READ: usize = 64;

/// How a test reads the stderr of the process it starts.
#[derive(Clone, Copy, Debug)]
enum StderrReader {
    /// A pipe read to its end together with stdout.
    Piped,
    /// The read end is closed before the process is created.
    ClosedBefore,
    /// One read of at most `FIRST_READ` bytes, then the read end is closed.
    FirstRead,
    /// A separate pipe, read to its end.
    ToEnd,
}

/// As `feed`, with stderr's read end handled as `reader` says. The output's stderr holds the
/// bytes the reader was delivered.
fn feed_with_stderr(command: &mut Command, stdin: &str, reader: StderrReader) -> Output {
    let (read_end, write_end) = std::io::pipe().unwrap();
    let read_end = match reader {
        StderrReader::ClosedBefore => {
            drop(read_end);
            None
        }
        _ => Some(read_end),
    };
    let mut child = command
        .stdin(common::stdin_for(stdin.as_bytes()))
        .stdout(Stdio::piped())
        .stderr(write_end)
        .spawn()
        .expect("launch the packaged binary");
    // The command keeps its copy of the write end until it is given another stderr.
    command.stderr(Stdio::null());
    if let Some(mut pipe) = child.stdin.take() {
        match pipe.write_all(stdin.as_bytes()) {
            Err(error) if error.kind() != std::io::ErrorKind::BrokenPipe => {
                panic!("write stdin: {error}")
            }
            _ => drop(pipe),
        }
    }

    let mut delivered = Vec::new();
    let mut to_end = None;
    match (reader, read_end) {
        (StderrReader::FirstRead, Some(mut pipe)) => {
            delivered.resize(FIRST_READ, 0);
            let read = pipe.read(&mut delivered).expect("read stderr once");
            delivered.truncate(read);
        }
        (StderrReader::ToEnd, Some(mut pipe)) => {
            to_end = Some(std::thread::spawn(move || {
                let mut all = Vec::new();
                pipe.read_to_end(&mut all).map(|_| all)
            }));
        }
        _ => {}
    }
    let mut output = child
        .wait_with_output()
        .expect("wait for the packaged binary");
    if let Some(reading) = to_end {
        delivered = reading.join().unwrap().expect("read stderr to its end");
    }
    output.stderr = delivered;
    output
}

/// Where a run places the settings file of `source`: the user file in the profile directory
/// (ADR 0004), and the project and local files in the workspace (ADR 0005). `home user` is the
/// user file's place without `RYUZI_CONFIG_DIR`, `.ryuzi` in the home directory (ADR 0004), and
/// `home` is the home directory itself.
fn settings_file(dirs: &FreshDirs, source: &str) -> PathBuf {
    match source {
        "user" => dirs.dir("config").join("settings.json"),
        "home user" => dirs.dir("home").join(".ryuzi").join("settings.json"),
        "home" => dirs.dir("home").join("settings.json"),
        "project" => dirs.workspace.join(".ryuzi").join("settings.json"),
        "local" => dirs.workspace.join(".ryuzi").join("settings.local.json"),
        other => panic!("no settings source {other}"),
    }
}

/// A trusted case of `model-precedence-print.json`'s `trustedPromptOnStdin` or `emptyModelValues`
/// record, with Ryuzi's names.
struct TrustedPrecedence {
    argv: Vec<String>,
    stdin: String,
    /// `ANTHROPIC_MODEL`, when the case sets it.
    model: Option<String>,
    /// The settings files placed, each a source and its content.
    settings: Vec<(String, String)>,
    /// The model the comparator sends.
    sent: String,
    /// Whether one of the case's sources names `sent`. A model that none names is the
    /// comparator's built-in default, which ADR 0020 replaces with its line.
    configured: bool,
    /// The home's git ignore text the comparator leaves, with Ryuzi's local file name.
    ignore: Option<String>,
}

fn trusted_precedence_cases(fixture: &Json) -> Vec<TrustedPrecedence> {
    let sources = &fixture["sources"];
    let mut cases = Vec::new();
    for name in ["trustedPromptOnStdin", "emptyModelValues"] {
        let record = &fixture[name];
        for case in record["cases"].array() {
            let argv = case.get("argv").unwrap_or(&record["argv"]).strings();
            let model = case
                .get("environment")
                .map(|env| env["ANTHROPIC_MODEL"].str().to_owned());
            let settings: Vec<(String, String)> = match case.get("present") {
                Some(present) => present
                    .strings()
                    .into_iter()
                    .map(|source| {
                        let content =
                            format!("{}\n", sources[source.as_str()]["content"].to_text());
                        (source, content)
                    })
                    .collect(),
                None => {
                    let Json::Object(files) = &case["files"] else {
                        panic!("{name}: files")
                    };
                    files
                        .iter()
                        .map(|(source, id)| {
                            (source.clone(), format!("{{\"model\":{}}}\n", id.to_text()))
                        })
                        .collect()
                }
            };
            let sent = case["requestModel"].str().to_owned();
            let configured = argv.contains(&sent)
                || model.as_ref() == Some(&sent)
                || settings
                    .iter()
                    .any(|(_, content)| content.contains(&quote(&sent)));
            let local = settings.iter().any(|(source, _)| source == "local");
            let ignore = match case.get("homeGitIgnore") {
                Some(Json::Null) => None,
                Some(rule) => Some(rule.str().replace("/.claude/", "/.ryuzi/")),
                None => local.then(|| "**/.ryuzi/settings.local.json\n".to_owned()),
            };
            assert_eq!(
                ignore.is_some(),
                local,
                "{name}: the rule follows the local file"
            );
            cases.push(TrustedPrecedence {
                argv,
                stdin: record["stdinUtf8"].str().to_owned(),
                model,
                settings,
                sent,
                configured,
                ignore,
            });
        }
    }
    cases
}

/// The global state file in the profile directory (ADR 0004).
fn state_file(dirs: &FreshDirs) -> PathBuf {
    dirs.dir("config").join(".ryuzi.json")
}

/// A global state file whose one `projects` entry trusts the workspace.
fn trust_record(dirs: &FreshDirs) -> String {
    let key = forward(&dirs.workspace);
    format!("{{\"projects\": {{\"{key}\": {{\"hasTrustDialogAccepted\": true}}}}}}\n")
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|arg| arg.to_string()).collect()
}

fn header<'a>(headers: &[(&'a str, &'a str)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(header, _)| header.eq_ignore_ascii_case(name))
        .map(|(_, value)| *value)
}

/// The text of the last text block of the last user message.
fn last_user_text(body: &Json) -> &str {
    let message = body["messages"]
        .array()
        .iter()
        .rev()
        .find(|message| message["role"].str() == "user")
        .expect("a user message");
    match &message["content"] {
        Json::String(text) => text,
        content => content
            .array()
            .iter()
            .rev()
            .find(|block| block["type"].str() == "text")
            .expect("a text block")["text"]
            .str(),
    }
}

/// Fails if `json` has whitespace outside its strings.
fn assert_compact(json: &str) {
    let mut in_string = false;
    let mut escaped = false;
    for (at, c) in json.char_indices() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
        } else if c == '"' {
            in_string = true;
        } else {
            assert!(!c.is_whitespace(), "whitespace at byte {at}: {json}");
        }
    }
}

/// ADR 0020's no-model line, as the decision quotes it.
fn no_model_line() -> String {
    let adr = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/adr/0020-require-a-configured-model-in-print-mode.md"
    ))
    .expect("read ADR 0020");
    let quoted = adr
        .split("The line is `")
        .nth(1)
        .expect("ADR 0020 quotes the line");
    quoted[..quoted.find('`').expect("the closing backquote")].to_owned()
}

/// One compact JSON result and LF on stdout whose members are the recorded `stdoutJson` fields
/// exactly, and whose keys and other values match `template` for a reply from `model` with the
/// recorded result text.
fn assert_recorded_json_result(stdout: &str, template: &Json, recorded: &Json, model: &str) {
    let mut expected = template.clone();
    let Json::Object(members) = &mut expected else {
        panic!("not an object: {template:?}")
    };
    let (_, result) = members
        .iter_mut()
        .find(|(name, _)| name == "result")
        .expect("the template's result");
    *result = recorded["result"].clone();
    assert_json_result(stdout, &expected, model);
    let actual = Json::parse(stdout.strip_suffix('\n').unwrap_or(stdout));
    let Json::Object(fields) = recorded else {
        panic!("not an object: {recorded:?}")
    };
    for (name, value) in fields {
        assert_eq!(&actual[name.as_str()], value, "{name}");
    }
}

fn is_iso_time(text: &str) -> bool {
    let digits = |range: std::ops::Range<usize>| {
        text.get(range)
            .is_some_and(|part| part.bytes().all(|byte| byte.is_ascii_digit()))
    };
    text.len() == 24
        && digits(0..4)
        && digits(5..7)
        && digits(8..10)
        && digits(11..13)
        && digits(14..16)
        && digits(17..19)
        && digits(20..23)
        && text.as_bytes()[4] == b'-'
        && text.as_bytes()[7] == b'-'
        && &text[10..11] == "T"
        && &text[19..20] == "."
        && text.ends_with('Z')
}

/// The three stream-json records of a successful text reply, each checked against its template
/// with the fixture's placeholders and ADR 0020's values masked.
fn assert_stream_records(
    stdout: &str,
    init: &Json,
    assistant: &Json,
    result: &Json,
    dirs: &FreshDirs,
    reply: &str,
) {
    assert!(!stdout.contains('\r'), "CR on stdout: {stdout:?}");
    let body = stdout
        .strip_suffix('\n')
        .unwrap_or_else(|| panic!("no final LF: {stdout:?}"));
    let lines: Vec<&str> = body.split('\n').collect();
    assert_eq!(lines.len(), 3, "{stdout:?}");
    for line in &lines {
        assert_compact(line);
    }
    let records: Vec<Json> = lines.iter().map(|line| Json::parse(line)).collect();
    let workspace = dirs.workspace.to_string_lossy();
    let assistant = replace_string(assistant, "Hello world.", reply);
    let result = replace_string(result, "Hello world.", reply);
    assert_stream_like(&records[0], init, "", &workspace, "claude-opus-5-5");
    assert_stream_like(&records[1], &assistant, "", &workspace, "claude-opus-5-5");
    assert_stream_like(&records[2], &result, "", &workspace, "claude-opus-5-5");
    let session = records[0]["session_id"].str();
    assert!(is_uuid_v4(session), "{session:?}");
    let mut uuids = Vec::new();
    for record in &records {
        assert_eq!(record["session_id"].str(), session);
        let uuid = record["uuid"].str();
        assert!(is_uuid_v4(uuid) && !uuids.contains(&uuid) && uuid != session);
        uuids.push(uuid);
    }
}

/// `json` with every string equal to `old` replaced by `new`.
fn replace_string(json: &Json, old: &str, new: &str) -> Json {
    match json {
        Json::String(text) if text == old => Json::String(new.to_owned()),
        Json::String(_) | Json::Null | Json::Bool(_) | Json::Number(_) => json.clone(),
        Json::Array(items) => Json::Array(
            items
                .iter()
                .map(|item| replace_string(item, old, new))
                .collect(),
        ),
        Json::Object(members) => Json::Object(
            members
                .iter()
                .map(|(name, value)| (name.clone(), replace_string(value, old, new)))
                .collect(),
        ),
    }
}

/// Compares a stream-json record with its fixture template: keys in order, values equal after
/// the fixture's placeholders and the values ADR 0020 settles are masked.
fn assert_stream_like(actual: &Json, template: &Json, path: &str, workspace: &str, model: &str) {
    let decided = if path == "total_cost_usd" {
        Some(Json::Number(0.0))
    } else {
        let usage = ["modelUsage.", "model_usage_since_last_result."]
            .iter()
            .find_map(|prefix| path.strip_prefix(prefix))
            .and_then(|rest| rest.strip_prefix(model))
            .and_then(|rest| rest.strip_prefix('.'));
        let text = |value: &str| Some(Json::String(value.to_owned()));
        match (path, usage) {
            (_, Some("costUSD" | "contextWindow" | "maxOutputTokens")) => Some(Json::Number(0.0)),
            (_, Some("canonicalModel")) => text(model),
            (_, Some("provider")) => text("anthropic"),
            (_, Some("costBasis")) => text("unknown"),
            ("memory_paths.auto" | "messaging_socket_path" | "powershell_path", _) => text(""),
            ("per_turn_effort_active", _) => Some(Json::Bool(false)),
            _ => None,
        }
    };
    if let Some(value) = decided {
        assert_eq!(actual, &value, "{path} (decided)");
        return;
    }
    match (actual, template) {
        (actual, Json::String(placeholder)) if placeholder.starts_with('{') => {
            match placeholder.as_str() {
                "{ms}" => assert!(
                    matches!(actual, Json::Number(ms) if *ms >= 0.0 && ms.fract() == 0.0),
                    "{path}: {actual:?} is not ms"
                ),
                "{sessionId}" => assert!(is_uuid_v4(actual.str()), "{path}: {actual:?}"),
                "{uuid}" | "{uuid1}" | "{uuid2}" => {
                    assert!(is_uuid_v4(actual.str()), "{path}: {actual:?}")
                }
                "{isoTime}" => assert!(is_iso_time(actual.str()), "{path}: {actual:?}"),
                "{workspace}" => assert_eq!(actual.str(), workspace, "{path}"),
                "{packageVersion}" => {
                    assert_eq!(actual.str(), env!("CARGO_PKG_VERSION"), "{path}")
                }
                // Built-in inventory for system/init, deferred tools included.
                "{builtInInventory}" if path == "tools" => {
                    let tools = [
                        "Agent",
                        "Bash",
                        "CronCreate",
                        "CronDelete",
                        "CronList",
                        "Edit",
                        "EnterWorktree",
                        "ExitWorktree",
                        "Glob",
                        "Grep",
                        "ListAgents",
                        "Monitor",
                        "NotebookEdit",
                        "Read",
                        "ScheduleWakeup",
                        "SendMessage",
                        "Skill",
                        "TaskStop",
                        "ToolSearch",
                        "WebFetch",
                        "WebSearch",
                        "Workflow",
                        "Write",
                    ]
                    .map(|name| Json::String(name.to_owned()));
                    assert_eq!(actual, &Json::Array(tools.to_vec()), "{path}")
                }
                // The bundled deep-research workflow and /loop
                // (fixtures/background/loop-print.json), the workflow listed as a skill too.
                "{builtInInventory}" if path == "slash_commands" => {
                    assert_eq!(actual.strings(), ["deep-research", "loop"], "{path}")
                }
                "{builtInInventory}" if path == "skills" => {
                    assert_eq!(actual.strings(), ["deep-research"], "{path}")
                }
                "{builtInInventory}" => assert_eq!(actual, &Json::Array(vec![]), "{path}"),
                other => panic!("{path}: no rule for {other}"),
            }
        }
        (Json::Object(members), Json::Object(expected)) => {
            let keyed_by_model = matches!(path, "modelUsage" | "model_usage_since_last_result");
            let expected_names: Vec<&str> = match keyed_by_model {
                true => vec![model; expected.len()],
                false => expected.iter().map(|(name, _)| name.as_str()).collect(),
            };
            let actual_names: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
            assert_eq!(actual_names, expected_names, "keys of {path:?}");
            for ((name, actual), (_, template)) in members.iter().zip(expected) {
                let inner = match path {
                    "" => name.clone(),
                    _ => format!("{path}.{name}"),
                };
                assert_stream_like(actual, template, &inner, workspace, model);
            }
        }
        (Json::Array(actual), Json::Array(expected)) => {
            assert_eq!(actual.len(), expected.len(), "length of {path}");
            for (index, (actual, template)) in actual.iter().zip(expected).enumerate() {
                assert_stream_like(
                    actual,
                    template,
                    &format!("{path}[{index}]"),
                    workspace,
                    model,
                );
            }
        }
        (actual, template) => assert_eq!(actual, template, "{path}"),
    }
}

/// One compact JSON result and LF on stdout, like the fixture's template for a reply from
/// `model` (`assert_like_template`), with a `uuid` other than its `session_id`.
fn assert_json_result(stdout: &str, template: &Json, model: &str) {
    let object = stdout
        .strip_suffix('\n')
        .unwrap_or_else(|| panic!("no final LF: {stdout:?}"));
    assert!(
        !object.contains(['\n', '\r']),
        "more than one line: {stdout:?}"
    );
    assert_compact(object);
    let result = Json::parse(object);
    assert_like_template(&result, template, "", model);
    assert_ne!(
        result["session_id"].str(),
        result["uuid"].str(),
        "the result's uuid repeats the session ID"
    );
}

/// ADR 0020's value at `path` of a JSON result for `model`, where the comparator's comes from its
/// built-in catalog and price list: no cost, no limits without a model listing, the Provider's
/// registry ID, the Model ID as sent and an unknown cost basis.
fn adr_0020_value(path: &str, model: &str) -> Option<Json> {
    let usage = path
        .strip_prefix("modelUsage.")
        .and_then(|rest| rest.strip_prefix(model))
        .and_then(|rest| rest.strip_prefix('.'));
    let text = |value: &str| Some(Json::String(value.to_owned()));
    match (path, usage) {
        ("total_cost_usd", _) | (_, Some("costUSD" | "contextWindow" | "maxOutputTokens")) => {
            Some(Json::Number(0.0))
        }
        (_, Some("canonicalModel")) => text(model),
        (_, Some("provider")) => text("anthropic"),
        (_, Some("costBasis")) => text("unknown"),
        _ => None,
    }
}

/// Compares a JSON result with the fixture's template: the same keys in the same order at every
/// level, and equal values, except the normalized placeholders and ADR 0020's values. The
/// fast-mode values are the comparator's own with fast mode off, which ADR 0020 keeps.
fn assert_like_template(actual: &Json, template: &Json, path: &str, model: &str) {
    if let Some(value) = adr_0020_value(path, model) {
        assert_eq!(actual, &value, "{path} (ADR 0020)");
        return;
    }
    match (actual, template) {
        (Json::Number(ms), Json::String(placeholder)) if placeholder == "{ms}" => {
            assert!(*ms >= 0.0 && ms.fract() == 0.0, "{path}: {ms} is not ms");
        }
        (Json::String(id), Json::String(placeholder))
            if placeholder == "{sessionId}" || placeholder == "{uuid}" =>
        {
            assert!(is_uuid_v4(id), "{path}: {id:?} is not a UUID v4");
        }
        (Json::Object(actual), Json::Object(template)) => {
            let names = |members: &[(String, Json)]| -> Vec<String> {
                members.iter().map(|(name, _)| name.clone()).collect()
            };
            // The template records a reply from the fixture's own Model; a result is keyed by
            // the Model it was sent.
            let expected = match path {
                "modelUsage" => vec![model.to_owned(); template.len()],
                _ => names(template),
            };
            assert_eq!(names(actual), expected, "keys of {path:?}");
            for ((name, actual), (_, template)) in actual.iter().zip(template) {
                let inner = if path.is_empty() {
                    name.clone()
                } else {
                    format!("{path}.{name}")
                };
                assert_like_template(actual, template, &inner, model);
            }
        }
        (Json::Array(actual), Json::Array(template)) => {
            assert_eq!(actual.len(), template.len(), "length of {path}");
            for (index, (actual, template)) in actual.iter().zip(template).enumerate() {
                assert_like_template(actual, template, &format!("{path}[{index}]"), model);
            }
        }
        (actual, template) => assert_eq!(actual, template, "{path}"),
    }
}

fn is_uuid_v4(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    let lengths: Vec<usize> = groups.iter().map(|group| group.len()).collect();
    lengths == [8, 4, 4, 4, 12]
        && id
            .bytes()
            .all(|byte| byte == b'-' || matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        && groups[2].starts_with('4')
        && matches!(groups[3].as_bytes()[0], b'8' | b'9' | b'a' | b'b')
}

/// `--effort` in a profile with no settings file: every recorded level reaches the request as the
/// comparator sent it, a level the Model does not take is lowered without a word on stderr
/// (ADR 0034), and nothing is refused. The unknown-value and no-option cases are not run here.
#[test]
fn print_effort_reaches_the_request_in_a_fresh_profile() {
    let fixture = common::fixture("print/effort-levels.json");
    let mut count = 0;
    for case in fixture["cases"].array() {
        let suffix = case["argvSuffix"].strings();
        if !suffix.iter().any(|arg| arg == "--effort") || suffix.iter().any(|arg| arg == "nope") {
            continue;
        }
        let argv = [fixture["argvPrefix"].strings(), suffix].concat();
        let run = scripted_print(&argv, "", &[], 0);
        assert_eq!(run.stderr(), "", "{argv:?}");
        assert_eq!(run.output.status.code(), Some(0), "{argv:?}");
        assert_eq!(run.requests.len(), 1, "{argv:?}");
        let body = Json::parse(run.requests[0]["bodyUtf8"].str());
        let expected = &case["request"];
        assert_eq!(body["model"].str(), expected["model"].str(), "{argv:?}");
        assert_eq!(
            body["output_config"]["effort"].str(),
            expected["output_config"]["effort"].str(),
            "{argv:?}"
        );
        count += 1;
    }
    assert_eq!(count, 8);
}

/// The effort level of the first request, if it has one.
fn sent_effort(run: &Run) -> Option<String> {
    let body = Json::parse(run.requests[0]["bodyUtf8"].str());
    body.get("output_config")
        .map(|config| config["effort"].str().to_owned())
}

/// `--effort xhigh` with a Model that takes no effort, in a fresh profile: no refusal, no word on
/// stderr, no effort member, exit 0 (fixtures/print/effort-and-budget.json, c6-effort-budget;
/// its `--max-budget-usd` is left out, since ADR 0020 refuses a budget it cannot price).
#[test]
fn print_effort_on_a_model_without_effort_is_left_out_of_the_request() {
    let fixture = common::fixture("print/effort-and-budget.json");
    let case = &fixture["cases"][0];
    let argv = case["argv"].strings();
    assert_eq!(argv[4..6], ["--effort", "xhigh"]);
    let run = scripted_print(&argv[..6], "", &[], 0);
    let expect = &case["expect"];
    assert_eq!(run.stderr(), expect["stderrUtf8"].str());
    assert_eq!(
        run.output.status.code(),
        Some(expect["exitCode"].integer() as i32)
    );
    assert_eq!(run.requests.len(), 1);
    let body = Json::parse(run.requests[0]["bodyUtf8"].str());
    assert_eq!(body["model"].str(), expect["request"]["model"].str());
    for key in expect["request"]["absentKeys"].strings() {
        assert!(body.get(&key).is_none(), "{key}");
    }
}

/// No `--effort` in a fresh profile: the Model's built-in default is sent (the recorded case
/// without an option in fixtures/print/effort-levels.json), none to a Model without effort, and a
/// default from settings wins.
#[test]
fn print_without_effort_sends_the_models_default() {
    let fixture = common::fixture("print/effort-levels.json");
    let prefix = fixture["argvPrefix"].strings();
    let recorded = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["argvSuffix"].array().is_empty())
        .unwrap();
    let run = scripted_print(&prefix, "", &[], 0);
    assert_eq!(run.stderr(), "");
    assert_eq!(run.output.status.code(), Some(0));
    assert_eq!(
        sent_effort(&run).as_deref(),
        Some(recorded["request"]["output_config"]["effort"].str())
    );
    for (model, expected) in [
        ("claude-sonnet-4-6", Some("high")),
        ("claude-haiku-4-5", None),
    ] {
        let argv = [prefix.clone(), strings(&["--model", model])].concat();
        let run = scripted_print(&argv, "", &[], 0);
        assert_eq!(run.stderr(), "", "{model}");
        assert_eq!(run.output.status.code(), Some(0), "{model}");
        assert_eq!(sent_effort(&run).as_deref(), expected, "{model}");
    }
    let settings = r#"{"modelSettings":{"anthropic::claude-opus-5-5":{"defaultEffort":"low"}}}"#;
    let run = scripted_with_settings(&prefix, "", &[], 0, Some(settings));
    assert_eq!(run.output.status.code(), Some(0));
    assert_eq!(sent_effort(&run).as_deref(), Some("low"));
}

/// An unknown `--effort` value: the recorded warning on stderr, then the default level is sent
/// (fixtures/print/effort-levels.json, the case `nope`).
#[test]
fn print_unknown_effort_warns_as_recorded() {
    let fixture = common::fixture("print/effort-levels.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["argvSuffix"].strings().iter().any(|arg| arg == "nope"))
        .unwrap();
    let argv = [
        fixture["argvPrefix"].strings(),
        case["argvSuffix"].strings(),
    ]
    .concat();
    let run = scripted_print(&argv, "", &[], 0);
    assert_eq!(run.stderr(), case["stderrUtf8"].str());
    assert_eq!(run.output.status.code(), Some(0));
    assert_eq!(
        sent_effort(&run).as_deref(),
        Some(case["request"]["output_config"]["effort"].str())
    );
}

#[test]
fn fallback_uses_its_own_output_limit_effort_and_betas() {
    let settings = r#"{"modelSettings":{"anthropic::backup":{"maxOutputTokens":8123,"effortLevels":["low"],"defaultEffort":"low","betas":["sample-2026-01-01"]}}}"#;
    let run = scripted_with_settings(
        &strings(&["-p", "Hello", "--fallback-model", "backup"]),
        "",
        &["status:529"; 3],
        0,
        Some(settings),
    );
    assert_eq!(run.requests.len(), 4);
    let body = Json::parse(run.requests[3]["bodyUtf8"].str());
    assert_eq!(body["max_tokens"].integer(), 8123);
    assert_eq!(body["output_config"]["effort"].str(), "low");
    assert!(run.requests[3]["headers"]
        .array()
        .iter()
        .any(|h| h[0].str().eq_ignore_ascii_case("anthropic-beta")
            && h[1].str() == "sample-2026-01-01"));
}

/// Compare the main and summary request sequence at the executable's print seam.
#[test]
fn auto_compact_print_matches_recording() {
    auto_compact_print(false);
}

#[test]
fn auto_compact_print_ignores_comparator_environment_names() {
    auto_compact_print(true);
}

fn auto_compact_print(comparator_names: bool) {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/context/auto-compact-print.json"
    ))
    .unwrap();
    let mut failures = Vec::new();
    for case in fixture["cases"].as_array().unwrap() {
        if case["mode"] != "print" {
            continue;
        }
        let name = case["name"].as_str().unwrap();
        if comparator_names
            && !matches!(
                name,
                "print-window" | "print-pct" | "print-max" | "print-max-unknown"
            )
        {
            continue;
        }
        let dirs = FreshDirs::new();
        std::fs::write(
            dirs.dir("config").join("settings.json"),
            case["settings"].to_string(),
        )
        .unwrap();
        let mock = MockProvider::start_with(
            dirs.harness(),
            &[
                "--respond",
                "reply:Reply one.",
                "--respond",
                "reply:Reply two.",
                "--respond",
                "reply:<summary>SUMMARY_MARKER</summary>",
                "--respond",
                "reply:Reply four.",
            ],
        );
        let prompt = "alpha ".repeat(case["promptRepeat"].as_u64().unwrap() as usize);
        for (args, stdin) in [
            (vec!["-p", "One.", "--output-format", "json"], ""),
            (
                vec!["-p", "Two.", "--continue", "--output-format", "json"],
                "",
            ),
            (
                vec!["-p", "--continue", "--output-format", "json"],
                prompt.as_str(),
            ),
        ] {
            let mut command = dirs.command(&args);
            command
                .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
                .env("ANTHROPIC_API_KEY", DUMMY_KEY)
                .env(
                    "ANTHROPIC_MODEL",
                    case["model"]
                        .as_str()
                        .unwrap_or_else(|| fixture["model"].as_str().unwrap()),
                )
                .env("ANTHROPIC_BASE_URL", mock.base_url());
            for (key, value) in case["env"].as_object().unwrap() {
                let mapped = if comparator_names {
                    key
                } else {
                    match key.as_str() {
                        "CLAUDE_CODE_AUTO_COMPACT_WINDOW" => "RYUZI_AUTO_COMPACT_WINDOW",
                        "CLAUDE_CODE_MAX_CONTEXT_TOKENS" => "RYUZI_MAX_CONTEXT_TOKENS",
                        "CLAUDE_AUTOCOMPACT_PCT_OVERRIDE" => "RYUZI_AUTOCOMPACT_PCT_OVERRIDE",
                        key => key,
                    }
                };
                command.env(mapped, value.as_str().unwrap());
            }
            let output = feed(&mut command, stdin);
            assert!(
                output.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        let received = mock.finish();
        let observed: Vec<_> = received
            .iter()
            .map(|request| {
                let body: serde_json::Value =
                    serde_json::from_str(request["bodyUtf8"].str()).unwrap();
                let messages = body["messages"].as_array().unwrap();
                let last = messages.last().unwrap()["content"].to_string();
                let first = messages[0]["content"].to_string();
                let kind = if last.contains("Return a concise <summary>") {
                    "summary"
                } else {
                    "main"
                };
                (
                    kind,
                    first.contains("SUMMARY_MARKER"),
                    messages.iter().any(|message| {
                        message["content"].to_string().contains("alpha alpha alpha")
                    }),
                )
            })
            .collect();
        let expected: Vec<_> = if comparator_names {
            vec![
                ("main", false, false),
                ("main", false, false),
                ("main", false, true),
            ]
        } else {
            case["requests"]
                .as_array()
                .unwrap()
                .iter()
                .map(|request| {
                    (
                        request["kind"].as_str().unwrap(),
                        request["startsWithSummary"].as_bool().unwrap(),
                        request["includesPrompt"].as_bool().unwrap(),
                    )
                })
                .collect()
        };
        if observed != expected {
            failures.push(format!(
                "{name}: expected {expected:?}, observed {observed:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn auto_compact_print_after_tool_result() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/context/auto-compact-print.json"
    ))
    .unwrap();
    let case = &fixture["toolRoundCase"];
    let dirs = FreshDirs::new();
    let file = dirs.workspace.join("large.txt");
    std::fs::write(
        &file,
        format!(
            "{}\n",
            "alpha beta gamma ".repeat(case["fileRepeat"].as_u64().unwrap() as usize)
        ),
    )
    .unwrap();
    let input = serde_json::json!({"file_path": file}).to_string();
    let small = dirs.workspace.join("small.txt");
    std::fs::write(&small, "Second result.").unwrap();
    let follow_up = serde_json::json!({"file_path": small}).to_string();
    let scripts = [
        common::mock::text_script("one", "Reply one."),
        common::mock::text_script("two", "Reply two."),
        common::mock::tool_use_script("read", "toolu_read", "Read", &input),
        common::mock::text_script("summary", "<summary>SUMMARY_MARKER</summary>"),
        common::mock::tool_use_script("again", "toolu_again", "Read", &follow_up),
        common::mock::text_script("done", "Done."),
    ];
    let paths: Vec<_> = scripts
        .iter()
        .enumerate()
        .map(|(i, script)| {
            let path = dirs.harness().join(format!("queue-{i}.sse"));
            std::fs::write(&path, script).unwrap();
            path
        })
        .collect();
    let args: Vec<_> = paths
        .iter()
        .flat_map(|path| ["--queue-events", path.to_str().unwrap()])
        .collect();
    let mock = MockProvider::start_with(dirs.harness(), &args);
    for (i, prompt) in ["One.", "Two.", "Read large.txt."].into_iter().enumerate() {
        let mut args = vec!["-p", prompt, "--output-format", "stream-json", "--verbose"];
        if i != 0 {
            args.push("--continue");
        }
        let mut command = dirs.command(&args);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", case["model"].as_str().unwrap())
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("RYUZI_AUTO_COMPACT_WINDOW", "150000")
            .env("RYUZI_AUTOCOMPACT_PCT_OVERRIDE", "1");
        let output = feed(&mut command, "");
        assert!(output.status.success());
        if i == 2 {
            assert_compaction_stream(&output.stdout, &dirs);
        }
    }
    let received = mock.finish();
    let bodies: Vec<serde_json::Value> = received
        .iter()
        .map(|request| serde_json::from_str(request["bodyUtf8"].str()).unwrap())
        .collect();
    let records = auto_compact_records(&dirs);
    let boundary = records
        .iter()
        .find(|r| r["subtype"] == "compact_boundary")
        .unwrap();
    assert_eq!(boundary["compactMetadata"]["trigger"], "auto");
    assert!(boundary.get("trigger").is_none());
    assert!(boundary["compactMetadata"]["preTokens"].as_u64().unwrap() >= 1500);
    assert!(boundary["compactMetadata"]["postTokens"].as_u64().unwrap() > 5);
    let expected = case["requests"].as_array().unwrap();
    assert_eq!(
        bodies.len(),
        expected.len() + 1,
        "the recorded tool round followed by one more tool result"
    );
    let after = &bodies[expected.len() - 1..];
    assert!(after[1]["messages"].to_string().contains("Second result."));
    let openings: Vec<_> = after
        .iter()
        .map(|body| {
            let messages = body["messages"].as_array().unwrap();
            assert!(messages[0]["content"]
                .to_string()
                .contains("SUMMARY_MARKER"));
            messages[..3]
                .iter()
                .map(|message| {
                    let content = &message["content"];
                    let empty = content == "" || content.as_array().is_some_and(Vec::is_empty);
                    (message["role"].as_str().unwrap(), empty)
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let opening = vec![("user", false), ("assistant", false), ("user", false)];
    assert_eq!(openings, [opening.clone(), opening]);
    for (body, request) in bodies.iter().zip(expected) {
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(
            messages[0]["content"]
                .to_string()
                .contains("SUMMARY_MARKER"),
            request["startsWithSummary"].as_bool().unwrap()
        );
        let kind = if messages.last().unwrap()["content"]
            .to_string()
            .contains("Return a concise <summary>")
        {
            "summary"
        } else {
            "main"
        };
        assert_eq!(kind, request["kind"].as_str().unwrap());
        let blocks = messages
            .iter()
            .filter_map(|m| m["content"].as_array())
            .flatten();
        let uses: Vec<_> = blocks
            .clone()
            .filter(|b| b["type"] == "tool_use")
            .map(|b| b["id"].as_str().unwrap())
            .collect();
        let results: Vec<_> = blocks
            .filter(|b| b["type"] == "tool_result")
            .map(|b| b["tool_use_id"].as_str().unwrap())
            .collect();
        assert_eq!(
            uses,
            request["toolUses"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            results,
            request["toolResults"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap())
                .collect::<Vec<_>>()
        );
    }
}

/// fixtures/print/stream-json-compact-summary.json, case success: a compaction after a tool
/// result writes one summary `user` record right after its boundary, before the next reply.
#[test]
fn auto_compact_print_writes_the_summary_after_the_boundary() {
    compact_summary("success");
}

/// The same fixture, case failure: every summary request refused, no boundary and no summary.
#[test]
fn auto_compact_print_writes_no_summary_when_the_summary_fails() {
    compact_summary("failure");
}

/// The same fixture, case below: the same Turn below the threshold, no summary.
#[test]
fn auto_compact_print_writes_no_summary_below_the_threshold() {
    compact_summary("below");
}

/// The same fixture, case start: a compaction before the Turn's first request writes its
/// summary after the boundary too.
#[test]
fn auto_compact_print_writes_the_summary_before_the_turn() {
    compact_summary("start");
}

/// Runs one case of fixtures/print/stream-json-compact-summary.json and compares every launch's
/// exit status, stderr and stdout records, user records included, with the recording. The
/// summary text is Ryuzi's own Provider prose (ADR 0025, ADR 0079): it is compared by its marker
/// and by the text the next request carries, not by the reference's wording.
fn compact_summary(name: &str) {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/print/stream-json-compact-summary.json"
    ))
    .unwrap();
    let case = &fixture["cases"][name];
    let dirs = FreshDirs::new();
    std::fs::write(
        dirs.workspace.join("large.txt"),
        format!("{}\n", "alpha beta gamma ".repeat(700)),
    )
    .unwrap();
    std::fs::write(dirs.workspace.join("small.txt"), "Second result.").unwrap();
    let workspace = dirs.workspace.to_str().unwrap().to_owned();
    let mut args: Vec<String> = Vec::new();
    for (i, reply) in case["providerQueue"].as_array().unwrap().iter().enumerate() {
        let reply = reply.as_str().unwrap();
        let script = if let Some(text) = reply.strip_prefix("text ") {
            common::mock::text_script(&format!("msg_{i}"), text)
        } else if let Some(call) = reply.strip_prefix("tool_use ") {
            let mut parts = call.splitn(3, ' ');
            let (id, tool, input) = (
                parts.next().unwrap(),
                parts.next().unwrap(),
                parts.next().unwrap(),
            );
            let mut input: serde_json::Value = serde_json::from_str(input).unwrap();
            let path = input["file_path"]
                .as_str()
                .unwrap()
                .replace('\\', std::path::MAIN_SEPARATOR_STR)
                .replace("{ws}", &workspace);
            input["file_path"] = path.into();
            common::mock::tool_use_script(&format!("msg_{id}"), id, tool, &input.to_string())
        } else {
            let status = reply.strip_prefix("status ").unwrap();
            args.extend(["--respond".into(), format!("status:{status}")]);
            continue;
        };
        let path = dirs.harness().join(format!("queue-{i}.sse"));
        std::fs::write(&path, script).unwrap();
        args.extend([
            "--queue-events".into(),
            path.to_str().unwrap().into(),
            "--respond".into(),
            "reply".into(),
        ]);
    }
    if name == "success" {
        args.extend(["--respond".into(), "reply:Resumed.".into()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(dirs.harness(), &args);
    let launches = case["launches"].as_array().unwrap();
    let mut last = Vec::new();
    for (i, launch) in launches.iter().enumerate() {
        let argv: Vec<&str> = launch["argv"]
            .as_array()
            .unwrap()
            .iter()
            .map(|arg| arg.as_str().unwrap())
            .collect();
        let stdin = match &launch["stdinRepeat"] {
            serde_json::Value::Null => launch["stdinUtf8"].as_str().unwrap().to_owned(),
            repeat => repeat["text"]
                .as_str()
                .unwrap()
                .repeat(repeat["times"].as_u64().unwrap() as usize),
        };
        let mut command = dirs.command(&argv);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", fixture["model"].as_str().unwrap())
            .env("ANTHROPIC_BASE_URL", mock.base_url());
        for (key, value) in case["env"].as_object().unwrap() {
            let key = match key.as_str() {
                "CLAUDE_CODE_AUTO_COMPACT_WINDOW" => "RYUZI_AUTO_COMPACT_WINDOW",
                "CLAUDE_AUTOCOMPACT_PCT_OVERRIDE" => "RYUZI_AUTOCOMPACT_PCT_OVERRIDE",
                key => panic!("unmapped variable {key}"),
            };
            command.env(key, value.as_str().unwrap());
        }
        let output = feed(&mut command, stdin);
        let launch_name = format!("{name} launch {}", i + 1);
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            launch["stderrUtf8"].as_str().unwrap(),
            "{launch_name}"
        );
        assert_eq!(
            output.status.code(),
            launch["exitCode"].as_i64().map(|code| code as i32),
            "{launch_name}"
        );
        let records: Vec<serde_json::Value> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let kinds: Vec<String> = records.iter().map(compact_summary_kind).collect();
        let expected: Vec<&str> = launch["stdoutKinds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|kind| kind.as_str().unwrap())
            .collect();
        if i + 1 == launches.len() {
            assert_eq!(kinds, expected, "{launch_name}");
        } else {
            // Ticket 15 owns the statuses of the first launch's refused compaction.
            let shown = |kinds: Vec<&str>| -> Vec<String> {
                kinds
                    .into_iter()
                    .filter(|kind| !kind.starts_with("system/status"))
                    .map(str::to_owned)
                    .collect()
            };
            assert_eq!(
                shown(kinds.iter().map(String::as_str).collect()),
                shown(expected),
                "{launch_name}"
            );
        }
        // The rewind snapshot and the plan reference stay off stdout
        // (the fixture's snapshot.stdoutRecordsNamed is empty in every case).
        assert!(case["snapshot"]["stdoutRecordsNamed"]
            .as_array()
            .unwrap()
            .is_empty());
        assert!(
            !kinds.iter().any(|kind| kind.contains("snapshot")
                || kind.contains("plan")
                || kind.starts_with("attachment")),
            "{launch_name}: {kinds:?}"
        );
        last = records;
    }
    let launch = launches.last().unwrap();
    let recorded = launch["stdout"].as_array().unwrap();
    // Every user record: its keys in order, and a tool result stays a tool result.
    for (record, expected) in last.iter().zip(recorded) {
        if expected["type"] != "user" {
            continue;
        }
        let keys: Vec<&String> = record.as_object().unwrap().keys().collect();
        let recorded_keys: Vec<&String> = expected.as_object().unwrap().keys().collect();
        assert_eq!(keys, recorded_keys, "{name}: {record}");
        let block = &record["message"]["content"][0];
        let recorded_block = &expected["message"]["content"][0];
        assert_eq!(block["type"], recorded_block["type"], "{name}");
        assert_eq!(
            block["tool_use_id"], recorded_block["tool_use_id"],
            "{name}"
        );
        assert_eq!(record["isSynthetic"], expected["isSynthetic"], "{name}");
        assert_eq!(record["parent_tool_use_id"], serde_json::Value::Null);
        assert_eq!(record["session_id"], last[0]["session_id"], "{name}");
    }
    let saved = auto_compact_records(&dirs);
    // The saved Session after exit holds no rewind snapshot or plan reference in these cases
    // (the fixture's snapshot.journalEntriesNamed is empty).
    assert!(case["snapshot"]["journalEntriesNamed"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(!saved.iter().any(|entry| {
        let kind = entry["attachment"]["type"]
            .as_str()
            .or(entry["type"].as_str())
            .unwrap_or_default();
        (kind.contains("snapshot") && kind != "prompt_snapshot") || kind == "plan_file_reference"
    }));
    let Some(boundary_at) = last
        .iter()
        .position(|record| record["subtype"] == "compact_boundary")
    else {
        assert!(launch["identifiers"].is_null(), "{name}");
        mock.finish();
        return;
    };
    let boundary = &last[boundary_at];
    let summary = &last[boundary_at + 1];
    let recorded_summary = &recorded[boundary_at + 1];
    assert_eq!(recorded_summary["isSynthetic"], true);
    // The summary record, member by member, as recorded.
    assert_eq!(summary["type"], "user");
    let message_keys: Vec<&String> = summary["message"].as_object().unwrap().keys().collect();
    assert_eq!(message_keys, ["role", "content"]);
    assert_eq!(summary["message"]["role"], "user");
    let content = summary["message"]["content"].as_array().unwrap();
    assert_eq!(content.len(), 1);
    let block_keys: Vec<&String> = content[0].as_object().unwrap().keys().collect();
    assert_eq!(block_keys, ["type", "text"]);
    assert_eq!(content[0]["type"], "text");
    let text = content[0]["text"].as_str().unwrap();
    let marker = launch["summary"]["marker"].as_str().unwrap();
    assert_eq!(
        text.matches(marker).count(),
        launch["summary"]["markerOccurrences"].as_u64().unwrap() as usize
    );
    assert_eq!(summary["parent_tool_use_id"], serde_json::Value::Null);
    assert_eq!(summary["isSynthetic"], true);
    assert!(summary.get("isReplay").is_none());
    assert!(summary.get("tool_use_result").is_none());
    let timestamp = summary["timestamp"].as_str().unwrap();
    assert_eq!(timestamp.len(), "2026-12-19T15:53:55.979Z".len());
    assert!(timestamp.ends_with('Z'));
    // Identifiers across the sequence (the fixture's identifiers).
    let identifiers = &launch["identifiers"];
    assert_eq!(identifiers["summaryFollowsBoundary"], true);
    assert_eq!(identifiers["sessionIdSame"], true);
    for record in &last {
        assert_eq!(record["session_id"], last[0]["session_id"], "{name}");
    }
    assert_eq!(identifiers["summaryTimestampBeforeBoundaryWrittenAt"], true);
    assert!(timestamp <= boundary["written_at"].as_str().unwrap());
    assert_eq!(identifiers["summaryUuidDiffersFromBoundary"], true);
    assert_ne!(recorded_summary["uuid"], recorded[boundary_at]["uuid"]);
    assert_ne!(summary["uuid"], boundary["uuid"], "{name}");
    assert_eq!(identifiers["allStreamUuidsDistinct"], true);
    let mut ids = std::collections::HashSet::new();
    for record in &last {
        let id = record["uuid"].as_str().unwrap();
        assert!(is_uuid_v4(id) && ids.insert(id), "{name}: {id}");
    }
    assert_eq!(identifiers["summaryUuidIsAnchor"], true);
    let metadata = &boundary["compact_metadata"];
    for key in ["preserved_segment", "preserved_messages"] {
        assert_eq!(
            recorded_summary["uuid"],
            recorded[boundary_at]["compact_metadata"][key]["anchor_uuid"]
        );
        assert_eq!(summary["uuid"], metadata[key]["anchor_uuid"], "{name}");
    }
    // F07 stores the text on the boundary. Only the reference has a separate
    // journal entry with the summary's stream UUID.
    assert_eq!(identifiers["summaryUuidInJournal"], true);
    let entry = saved
        .iter()
        .find(|entry| entry["uuid"] == boundary["uuid"])
        .unwrap();
    assert_eq!(entry["subtype"], "compact_boundary");
    assert_eq!(entry["summary"], text);
    assert!(!saved.iter().any(|entry| entry["uuid"] == summary["uuid"]));
    if identifiers["logicalParentIsLastToolResult"] == true {
        // Tool records get fresh UUIDs on stdout. The boundary still names the
        // journal result for the same tool call as the last streamed result.
        let result = last[..boundary_at]
            .iter()
            .rfind(|record| record["type"] == "user")
            .unwrap();
        let parent = saved
            .iter()
            .find(|entry| entry["uuid"] == boundary["logical_parent_uuid"])
            .unwrap();
        assert_eq!(
            parent["message"]["content"][0]["tool_use_id"],
            result["message"]["content"][0]["tool_use_id"]
        );
    }
    let tools = launch["summary"]["toolsUsedBeforeSummary"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool.as_str().unwrap())
        .collect::<Vec<_>>()
        .join(", ");
    assert!(text.contains(&format!(
        "<tools-used-before-summary>{tools}</tools-used-before-summary>"
    )));
    assert!(text.contains(&format!(
        "{}.jsonl",
        summary["session_id"].as_str().unwrap()
    )));
    if name == "success" {
        check_compact_summary_resume(&dirs, &mock, fixture["model"].as_str().unwrap(), summary);
    }
    let mut requests = mock.finish();
    if name == "success" {
        let resumed = requests.pop().unwrap();
        let body: serde_json::Value = serde_json::from_str(resumed["bodyUtf8"].str()).unwrap();
        let first = &body["messages"][0]["content"];
        assert!(first == text || first[0]["text"] == text);
        assert_eq!(body["messages"].to_string().matches(marker).count(), 1);
    }
    // The text is what every following request of the Session sends first.
    let after: Vec<usize> = requests
        .iter()
        .enumerate()
        .filter_map(|(i, request)| {
            let body: serde_json::Value = serde_json::from_str(request["bodyUtf8"].str()).unwrap();
            let first = &body["messages"][0]["content"];
            (first == text || first[0]["text"] == text).then_some(i + 1)
        })
        .collect();
    assert_eq!(
        serde_json::json!(after),
        launch["summary"]["carriedAsFirstBlockOfRequests"],
        "{name}"
    );
    assert_eq!(after.last(), Some(&requests.len()), "{name}");
}

/// A fourth launch checks Ryuzi's resume behaviour beyond the recorded three.
/// Only the new stdin message is replayed. The summary stays in the Model's history.
fn check_compact_summary_resume(
    dirs: &FreshDirs,
    mock: &MockProvider,
    model: &str,
    summary: &serde_json::Value,
) {
    let mut command = dirs.command(&[
        "-p",
        "--continue",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--replay-user-messages",
    ]);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", model)
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    let output = feed(
        &mut command,
        "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"Continue.\"}}\n",
    );
    assert!(output.status.success(), "{:?}", output.stderr);
    let records: Vec<serde_json::Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records[0]["session_id"], summary["session_id"]);
    assert!(records.iter().all(|r| r["uuid"] != summary["uuid"]));
    let users: Vec<_> = records.iter().filter(|r| r["type"] == "user").collect();
    assert_eq!(users.len(), 1);
    assert_eq!(users[0]["message"]["content"], "Continue.");
    assert_eq!(users[0]["isReplay"], true);
    assert!(users[0].get("isSynthetic").is_none());
}

/// A stream-json record as the fixture's stdoutKinds names it.
fn compact_summary_kind(record: &serde_json::Value) -> String {
    let mut kind = record["type"].as_str().unwrap().to_owned();
    if let Some(subtype) = record["subtype"].as_str() {
        kind = format!("{kind}/{subtype}");
    }
    if record["subtype"] == "status" {
        let status = record["status"]
            .as_str()
            .or(record["compact_result"].as_str())
            .unwrap_or("null");
        kind = format!("{kind}:{status}");
    }
    kind
}

#[test]
fn auto_compact_print_exhausts_bad_request_without_charging_failed_usage() {
    auto_compact_print_exhaustion(false);
}

#[test]
fn auto_compact_print_exhausts_partial_sse_without_charging_failed_usage() {
    auto_compact_print_exhaustion(true);
}

/// exhaustion/print-500 stdout-3: while the summary request is outstanding, the compacting
/// status is written again every 30 seconds (chunk-apeq4vjx.js, hGs=30000). Six server errors
/// back off for 31.5 to 39.4 seconds before the summary arrives: one repeat.
#[test]
fn auto_compact_print_repeats_the_compacting_status_while_the_summary_waits() {
    let dirs = FreshDirs::new();
    let mut args = vec![
        "--respond",
        "reply:Reply one.",
        "--respond",
        "reply:Reply two.",
    ];
    for _ in 0..6 {
        args.extend(["--respond", "status:500"]);
    }
    args.extend([
        "--respond",
        "reply:<summary>Short.</summary>",
        "--respond",
        "reply:After.",
    ]);
    let mock = MockProvider::start_with(dirs.harness(), &args);
    for (i, prompt) in ["One.", "Two.", "Three."].into_iter().enumerate() {
        let mut command =
            dirs.command(&["-p", prompt, "--output-format", "stream-json", "--verbose"]);
        if i != 0 {
            command.arg("--continue");
        }
        command
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", "claude-opus-5-5")
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("RYUZI_AUTO_COMPACT_WINDOW", "150000")
            .env("RYUZI_AUTOCOMPACT_PCT_OVERRIDE", "0.001");
        let output = feed(&mut command, "");
        assert!(output.status.success());
        if i == 2 {
            let statuses: Vec<String> = String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
                .filter(|r| r["subtype"] == "status" || r["subtype"] == "compact_boundary")
                .map(|r| match r["status"].as_str() {
                    Some(status) => format!("{status}:{}", r["compact_output_chars"]),
                    None => r["compact_result"]
                        .as_str()
                        .unwrap_or(r["subtype"].as_str().unwrap())
                        .to_owned(),
                })
                .collect();
            assert_eq!(
                statuses,
                [
                    "compacting:0",
                    "compacting:0",
                    "success",
                    "compact_boundary"
                ]
            );
        }
    }
    assert_eq!(mock.finish().len(), 10);
}

/// f07-24-auto/print-pct and followup/print-error-empty: the comparator records the prompt
/// before the compaction, so its boundary counts it: preTokens 15017 is the last reply's 12 + 5
/// tokens and the 60000-byte prompt at four bytes a token. The kept prompt counts after it too.
#[test]
fn auto_compact_print_counts_the_pending_prompt_in_the_boundary() {
    let dirs = FreshDirs::new();
    let mock = MockProvider::start_with(
        dirs.harness(),
        &[
            "--respond",
            "reply:Reply one.",
            "--respond",
            "reply:Reply two.",
            "--respond",
            "reply:<summary>Short.</summary>",
            "--respond",
            "reply:After.",
        ],
    );
    let prompt = "alpha ".repeat(10_000);
    for (i, stdin) in ["", "", prompt.as_str()].into_iter().enumerate() {
        let mut args = vec!["-p"];
        if i < 2 {
            args.push(["One.", "Two."][i]);
        }
        args.extend(["--output-format", "stream-json", "--verbose"]);
        if i != 0 {
            args.push("--continue");
        }
        let mut command = dirs.command(&args);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", "claude-opus-5-5")
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("RYUZI_AUTO_COMPACT_WINDOW", "150000")
            .env("RYUZI_AUTOCOMPACT_PCT_OVERRIDE", "1");
        let output = feed(&mut command, stdin);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        if i == 2 {
            let boundary = String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
                .find(|record| record["subtype"] == "compact_boundary")
                .unwrap();
            assert_eq!(boundary["compact_metadata"]["pre_tokens"], 15017);
            assert!(
                boundary["compact_metadata"]["post_tokens"]
                    .as_u64()
                    .unwrap()
                    > 15000
            );
        }
    }
    assert_eq!(mock.finish().len(), 4);
    let saved = auto_compact_records(&dirs);
    let journal = saved
        .iter()
        .find(|record| record["subtype"] == "compact_boundary")
        .unwrap();
    assert_eq!(journal["compactMetadata"]["preTokens"], 15017);
    assert!(journal["compactMetadata"]["postTokens"].as_u64().unwrap() > 15000);
}

fn auto_compact_print_exhaustion(partial: bool) {
    let dirs = FreshDirs::new();
    std::fs::write(dirs.dir("config").join("settings.json"), PRICED).unwrap();
    let mut args = vec![
        "--respond",
        "reply:Reply one.",
        "--respond",
        "reply:Reply two.",
    ];
    let scripts = [
        common::mock::text_script("one", "Reply one."),
        common::mock::text_script("two", "Reply two."),
        {
            let start = common::mock::text_script("partial", "Unused");
            format!("{}event: error\ndata: {{\"type\":\"error\",\"error\":{{\"type\":\"invalid_request_error\",\"message\":\"SUMMARY-FAIL-MARKER\"}}}}\n\n", start.split("event: content_block_start").next().unwrap())
        },
        common::mock::text_script("after", "After."),
    ];
    let paths: Vec<_> = scripts
        .iter()
        .enumerate()
        .map(|(i, script)| {
            let path = dirs.harness().join(format!("queue-{i}.sse"));
            std::fs::write(&path, script).unwrap();
            path
        })
        .collect();
    if partial {
        args.extend(
            paths
                .iter()
                .flat_map(|path| ["--queue-events", path.to_str().unwrap()]),
        );
        args.extend(["--respond", "reply"]);
    }
    let failures = if partial { 4 } else { 8 };
    for _ in 0..failures {
        args.extend(["--respond", "status:400"]);
    }
    args.extend(["--respond", "reply:After."]);
    let mock = MockProvider::start_with(dirs.harness(), &args);
    let mut cost = 0.0;
    for (i, prompt) in ["One.", "Two.", "Three."].into_iter().enumerate() {
        let mut command =
            dirs.command(&["-p", prompt, "--output-format", "stream-json", "--verbose"]);
        if i != 0 {
            command.arg("--continue");
        }
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", "claude-opus-5-5")
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("RYUZI_AUTO_COMPACT_WINDOW", "150000")
            .env("RYUZI_AUTOCOMPACT_PCT_OVERRIDE", "0.001");
        let output = feed(&mut command, "");
        let records: Vec<serde_json::Value> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        if i == 2 {
            let status = records
                .iter()
                .find(|r| r["compact_result"] == "failed")
                .unwrap();
            assert!(status["compact_error"].as_str().unwrap().contains("400"));
            assert!(!records.iter().any(|r| r["subtype"] == "compact_boundary"));
        }
        assert!(output.status.success());
        let result = records.last().unwrap();
        assert_eq!(result["usage"]["input_tokens"], 12);
        assert_eq!(result["usage"]["output_tokens"], 5);
        let launch_cost = result["total_cost_usd"].as_f64().unwrap();
        assert!(
            (launch_cost - 0.000148).abs() < 1e-10,
            "launch cost {launch_cost}"
        );
        cost += launch_cost;
    }
    // The existing print pricing handle starts afresh on each launch.
    assert!((cost - 0.000444).abs() < 1e-10);
    let requests = mock.finish();
    assert_eq!(requests.len(), 3 + failures + usize::from(partial));
    assert!(requests[2..requests.len() - 1]
        .iter()
        .all(|r| r["bodyUtf8"].str().contains("Return a concise <summary>")));
    let next = requests.last().unwrap()["bodyUtf8"].str();
    assert!(next.contains("Reply one.") && next.contains("Reply two."));
    assert!(!next.contains("Return a concise <summary>"));
}

#[test]
fn auto_compact_print_charges_the_summary_before_another_request() {
    let dirs = FreshDirs::new();
    std::fs::write(dirs.dir("config").join("settings.json"), PRICED).unwrap();
    let mock = MockProvider::start_with(
        dirs.harness(),
        &[
            "--respond",
            "reply:Reply one.",
            "--respond",
            "reply:Reply two.",
            "--respond",
            "reply:<summary>SUMMARY_MARKER</summary>",
            "--respond",
            "reply:Should not be requested.",
        ],
    );
    for (i, prompt) in ["One.", "Two.", "Read next."].into_iter().enumerate() {
        let mut args = vec!["-p", prompt];
        if i != 0 {
            args.push("--continue");
        }
        if i == 2 {
            args.extend(["--max-budget-usd", "0.000148"]);
        }
        let mut command = dirs.command(&args);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", "claude-opus-5-5")
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("RYUZI_AUTO_COMPACT_WINDOW", "150000")
            .env("RYUZI_AUTOCOMPACT_PCT_OVERRIDE", "0.001");
        let output = feed(&mut command, "");
        assert_eq!(output.status.success(), i != 2);
    }
    let received = mock.finish();
    assert_eq!(
        received.len(),
        3,
        "the summary exhausted the budget before the main request"
    );
    assert!(received[2]["bodyUtf8"]
        .str()
        .contains("Return a concise <summary>"));
}

/// Stock/f07-24 f07-24-verify/print-pct-early recorded three
/// main requests and no summary when the long text is the first prompt.
#[test]
fn auto_compact_print_uses_reported_usage_after_a_long_first_prompt() {
    let dirs = FreshDirs::new();
    std::fs::write(dirs.dir("config").join("settings.json"), "{}").unwrap();
    let mock = MockProvider::start_with(
        dirs.harness(),
        &[
            "--respond",
            "reply:Reply one.",
            "--respond",
            "reply:Reply two.",
            "--respond",
            "reply:<summary>SUMMARY_MARKER</summary>",
            "--respond",
            "reply:Reply four.",
        ],
    );
    let prompt = "alpha ".repeat(10000);
    for (args, stdin) in [
        (vec!["-p", "--output-format", "json"], prompt.as_str()),
        (
            vec!["-p", "Two.", "--continue", "--output-format", "json"],
            "",
        ),
        (
            vec!["-p", "Three.", "--continue", "--output-format", "json"],
            "",
        ),
    ] {
        let mut command = dirs.command(&args);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", "claude-opus-5-5")
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("RYUZI_AUTOCOMPACT_PCT_OVERRIDE", "1");
        assert!(feed(&mut command, stdin).status.success());
    }
    let received = mock.finish();
    let kinds: Vec<_> = received
        .iter()
        .map(|request| {
            if request["bodyUtf8"]
                .str()
                .contains("Return a concise <summary>")
            {
                "summary"
            } else {
                "main"
            }
        })
        .collect();
    assert_eq!(kinds, ["main", "main", "main"]);
}

fn auto_compact_records(dirs: &FreshDirs) -> Vec<serde_json::Value> {
    let path = dirs
        .entries("config")
        .into_iter()
        .find(|entry| entry.ends_with(".jsonl"))
        .unwrap();
    std::fs::read_to_string(dirs.dir("config").join(path))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn auto_compact_print_restores_cached_input_on_resume() {
    auto_compact_resume(1);
}

#[test]
fn auto_compact_print_skips_a_reply_with_zero_input() {
    auto_compact_resume(0);
}

fn auto_compact_resume(anchor: usize) {
    let dirs = FreshDirs::new();
    let mut scripts = [
        common::mock::text_script("one", "Reply one."),
        common::mock::text_script("two", "Reply two."),
        common::mock::text_script("summary", "<summary>SUMMARY_MARKER</summary>"),
        common::mock::text_script("done", "Done."),
        common::mock::text_script("resumed", "Resumed."),
    ];
    scripts[anchor] = scripts[anchor].replace(
        r#""input_tokens":12"#,
        r#""input_tokens":12,"cache_creation_input_tokens":3000,"cache_read_input_tokens":7000"#,
    );
    if anchor == 0 {
        scripts[1] = scripts[1].replace(r#""input_tokens":12"#, r#""input_tokens":0"#);
    }
    let paths: Vec<_> = scripts
        .iter()
        .enumerate()
        .map(|(i, script)| {
            let path = dirs.harness().join(format!("queue-{i}.sse"));
            std::fs::write(&path, script).unwrap();
            path
        })
        .collect();
    let args: Vec<_> = paths
        .iter()
        .flat_map(|path| ["--queue-events", path.to_str().unwrap()])
        .collect();
    let mock = MockProvider::start_with(dirs.harness(), &args);
    let mut session = String::new();
    for prompt in ["One.", "Two.", "Three.", "Four."] {
        let mut command =
            dirs.command(&["-p", prompt, "--output-format", "stream-json", "--verbose"]);
        if !session.is_empty() {
            command.args(["--resume", &session]);
        }
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", "claude-opus-5-5")
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env(
                "RYUZI_AUTO_COMPACT_WINDOW",
                if anchor == 0 { "10021" } else { "10018" },
            );
        let output = feed(&mut command, "");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        if prompt == "Three." {
            assert_compaction_stream(&output.stdout, &dirs);
        }
        let result = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .find(|record| record["type"] == "result")
            .unwrap();
        session = result["session_id"].as_str().unwrap().to_owned();
    }
    let requests = mock.finish();
    assert_eq!(requests.len(), 5);
    assert!(requests[2]["bodyUtf8"]
        .str()
        .contains("Return a concise <summary>"));
    let resumed: serde_json::Value = serde_json::from_str(requests[4]["bodyUtf8"].str()).unwrap();
    let messages = &resumed["messages"];
    assert!(messages[0]["content"]
        .to_string()
        .contains("SUMMARY_MARKER"));
    assert_eq!(messages[1]["role"], "assistant");
    assert_eq!(messages[1]["content"][0]["text"], "Reply two.");
    let records = auto_compact_records(&dirs);
    let reply = records
        .iter()
        .filter(|r| r["type"] == "assistant")
        .nth(anchor)
        .unwrap();
    assert_eq!(
        reply["message"]["usage"],
        serde_json::json!({
            "input_tokens":12, "output_tokens":5,
            "cache_creation_input_tokens":3000, "cache_read_input_tokens":7000
        })
    );
    let boundary = records
        .iter()
        .find(|r| r["subtype"] == "compact_boundary")
        .unwrap();
    assert_eq!(boundary["compactMetadata"]["trigger"], "auto");
    assert!(boundary.get("trigger").is_none());
    assert!(boundary["compactMetadata"]["preTokens"].as_u64().unwrap() >= 1500);
    assert!(boundary["compactMetadata"]["postTokens"].as_u64().unwrap() > 5);
}

/// The first Turn of a print run, all tool rounds, compacts once its context is past the threshold
/// and a round lies before the last one: the summary request goes out after the second round, and
/// the next main request starts with the summary and keeps that round's call and result (stock
/// fix-compact-window, sonnet55-two-rounds and sonnet56-ladder). Dogfood finding 2026-12-23 02:36:
/// a one-Turn run on `claude-sonnet-5-6` through a Combo grew to the Provider's limit uncompacted.
#[test]
fn auto_compact_print_compacts_inside_the_first_turn() {
    first_turn_compaction(false, 2);
}

/// The same Turn on a Combo whose target is that Model.
#[test]
fn auto_compact_print_compacts_inside_the_first_turn_on_a_combo() {
    first_turn_compaction(true, 2);
}

/// A first Turn with one round past the threshold has only its prompt before that round: nothing
/// to summarize, no summary request (stock n112 ac2-midturn-print, `too_few_groups`).
#[test]
fn auto_compact_print_needs_a_round_before_the_last_one() {
    first_turn_compaction(false, 1);
}

/// One print Turn of `rounds` Read calls on `claude-sonnet-5-6`, directly or through combo::team.
/// The last round reports a context of 970k tokens, past both the comparator's measured trigger
/// for this Model and Ryuzi's threshold; the earlier ones report 300k, below both.
fn first_turn_compaction(combo: bool, rounds: usize) {
    let dirs = FreshDirs::new();
    #[cfg(target_os = "macos")]
    let _keychain = combo.then(|| {
        ryuzi_engine::adapters::output::credentials::tests::TestKeychain::new(dirs.harness())
    });
    let model = "claude-sonnet-5-6";
    let mut scripts = Vec::new();
    for round in 1..=rounds {
        let file = dirs.workspace.join(format!("f{round}.txt"));
        std::fs::write(&file, format!("Result {round}.")).unwrap();
        let input = serde_json::json!({"file_path": file}).to_string();
        let context = if round == rounds { 970_000 } else { 300_000 };
        scripts.push(
            common::mock::tool_use_script(
                &format!("round_{round}"),
                &format!("toolu_round_{round}"),
                "Read",
                &input,
            )
            .replace(
                r#""input_tokens":12"#,
                &format!(r#""input_tokens":12,"cache_read_input_tokens":{context}"#),
            ),
        );
    }
    scripts.push(common::mock::text_script(
        "summary",
        "<summary>SUMMARY_MARKER</summary>",
    ));
    scripts.push(common::mock::text_script("done", "Done."));
    let paths: Vec<_> = scripts
        .iter()
        .enumerate()
        .map(|(i, script)| {
            let path = dirs.harness().join(format!("queue-{i}.sse"));
            std::fs::write(&path, script).unwrap();
            path
        })
        .collect();
    let args: Vec<_> = paths
        .iter()
        .flat_map(|path| ["--queue-events", path.to_str().unwrap()])
        .collect();
    let mock = MockProvider::start_with(dirs.harness(), &args);
    let prompt = ["-p", "Read the files.", "--output-format", "stream-json"];
    let mut command = if combo {
        for (args, input) in [
            (
                vec!["auth", "login", "anthropic", "--account", "first"],
                DUMMY_KEY,
            ),
            (
                vec!["auth", "login", "anthropic", "--account", "second"],
                DUMMY_KEY,
            ),
            (
                vec![
                    "combo",
                    "set",
                    "team",
                    "priority",
                    "anthropic:first:claude-sonnet-5-6",
                    "anthropic:second:claude-sonnet-5-6",
                ],
                "",
            ),
        ] {
            let mut setup = dirs.command(&args);
            setup.env("RYUZI_CONFIG_DIR", dirs.dir("config"));
            let output = feed(&mut setup, format!("{input}\n"));
            if !cfg!(any(windows, target_os = "macos")) {
                // A Combo needs saved accounts. The store must refuse to save a key here.
                assert!(!output.status.success());
                assert_eq!(
                    String::from_utf8_lossy(&output.stderr).trim(),
                    "DPAPI is available only on Windows"
                );
                return;
            }
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        let mut command = dirs.command(&prompt);
        command.args(["--verbose", "--model", "combo::team"]);
        command
    } else {
        let mut command = dirs.command(&prompt);
        command
            .arg("--verbose")
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", model);
        command
    };
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    let output = feed(&mut command, "");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let bodies: Vec<serde_json::Value> = mock
        .finish()
        .iter()
        .map(|request| serde_json::from_str(request["bodyUtf8"].str()).unwrap())
        .collect();
    let kinds: Vec<_> = bodies
        .iter()
        .map(|body| {
            assert_eq!(body["model"], model);
            if body.to_string().contains("Return a concise <summary>") {
                "summary"
            } else {
                "main"
            }
        })
        .collect();
    let result = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .find(|record| record["type"] == "result")
        .unwrap();
    if rounds == 1 {
        assert_eq!(
            kinds,
            ["main", "main"],
            "no summary with nothing before the round"
        );
        assert_eq!(result["result"], "<summary>SUMMARY_MARKER</summary>");
        return;
    }
    assert_eq!(
        kinds,
        ["main", "main", "summary", "main"],
        "a summary after the second round, before the next main request"
    );
    assert_compaction_stream(&output.stdout, &dirs);
    assert_eq!(result["result"], "Done.");
    let after = bodies[3]["messages"].as_array().unwrap();
    assert!(after[0]["content"].to_string().contains("SUMMARY_MARKER"));
    let blocks: Vec<_> = after
        .iter()
        .filter_map(|message| message["content"].as_array())
        .flatten()
        .filter_map(|block| match block["type"].as_str() {
            Some("tool_use") => Some(("tool_use", block["id"].as_str().unwrap())),
            Some("tool_result") => Some(("tool_result", block["tool_use_id"].as_str().unwrap())),
            _ => None,
        })
        .collect();
    assert_eq!(
        blocks,
        [
            ("tool_use", "toolu_round_2"),
            ("tool_result", "toolu_round_2")
        ],
        "the last round stays, the first is in the summary"
    );
}

fn assert_compaction_stream(stdout: &[u8], dirs: &FreshDirs) {
    let records: Vec<serde_json::Value> = String::from_utf8_lossy(stdout)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let compact: Vec<_> = records
        .iter()
        .filter(|record| record["subtype"] == "status" || record["subtype"] == "compact_boundary")
        .collect();
    assert_eq!(
        compact.len(),
        3,
        "compaction emits start, completion and boundary"
    );
    assert_eq!(compact[0]["status"], "compacting");
    assert_eq!(compact[0]["compact_output_chars"], 0);
    assert!(compact[1]["status"].is_null());
    assert_eq!(compact[1]["compact_result"], "success");
    assert_eq!(compact[2]["subtype"], "compact_boundary");
    assert_eq!(records[0]["subtype"], "init");
    let saved = auto_compact_records(dirs);
    let journal = saved
        .iter()
        .find(|record| record["subtype"] == "compact_boundary")
        .unwrap();
    assert_eq!(compact[2]["uuid"], journal["uuid"]);
    assert_eq!(compact[2]["logical_parent_uuid"], journal["parentUuid"]);
    let metadata = &compact[2]["compact_metadata"];
    assert_eq!(
        metadata["pre_tokens"],
        journal["compactMetadata"]["preTokens"]
    );
    assert_eq!(
        metadata["post_tokens"],
        journal["compactMetadata"]["postTokens"]
    );
    let boundary_index = saved
        .iter()
        .position(|record| record["uuid"] == journal["uuid"])
        .unwrap();
    let before = &saved[..boundary_index];
    let assistant_index = before
        .iter()
        .rposition(|record| record["type"] == "assistant")
        .unwrap();
    let ids: Vec<_> = before[assistant_index..]
        .iter()
        .filter(|record| record["type"] == "assistant" || record["type"] == "user")
        .map(|record| record["uuid"].clone())
        .collect();
    let summary = records
        .iter()
        .find(|record| record["type"] == "user" && record["isSynthetic"] == true)
        .unwrap();
    assert_ne!(summary["uuid"], journal["uuid"]);
    assert_eq!(summary["message"]["content"][0]["text"], journal["summary"]);
    assert_eq!(
        metadata["preserved_messages"]["anchor_uuid"],
        summary["uuid"]
    );
    assert_eq!(
        metadata["preserved_messages"]["uuids"],
        serde_json::json!(ids)
    );
    assert_eq!(
        metadata["preserved_messages"]["all_uuids"],
        serde_json::json!(ids)
    );
    assert_eq!(metadata["preserved_segment"]["head_uuid"], ids[0]);
    assert_eq!(
        metadata["preserved_segment"]["anchor_uuid"],
        summary["uuid"]
    );
    assert_eq!(
        metadata["preserved_segment"]["tail_uuid"],
        ids.last().unwrap().clone()
    );
    assert_eq!(metadata["trigger"], "auto");
    assert!(metadata["pre_tokens"].as_u64().unwrap() >= 1500);
    assert!(metadata["post_tokens"].as_u64().unwrap() > 5);
    assert_eq!(metadata["cumulative_dropped_tokens"], 0);
    assert!(metadata["duration_ms"].is_u64());
    for record in compact {
        assert!(record["uuid"].is_string());
        assert!(record["session_id"].is_string());
        assert!(record["written_at"].is_string());
    }
}
