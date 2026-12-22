//! `--json-schema` at the executable seam: the StructuredOutput tool each request offers, the
//! results its calls get, and the result, records or text a run writes, compared with
//! fixtures/print/json-schema-structured-output.json against the mock Provider queued as the
//! recording's case file queued the comparator's. The tool's description and the reminder are
//! Ryuzi's own prose (ADR 0025): only the facts they carry are compared.
use super::*;
use crate::common::mock::{text_script, tool_use_script};

const FIXTURE: &str = "print/json-schema-structured-output.json";

/// The recorded case `name`.
fn case(name: &str) -> Json {
    let fixture = common::fixture(FIXTURE);
    let found = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .cloned();
    found.unwrap_or_else(|| panic!("no recorded case {name}"))
}

/// The mock's replies to the main Model's requests in the recorded case `name`, in order.
fn queue(name: &str) -> Vec<String> {
    let call = |id: &str, input: &str| {
        tool_use_script(&format!("msg_{id}"), id, "StructuredOutput", input)
    };
    let text = |id: &str, words: &str| text_script(id, words);
    let after = || text("msg_after", "Done.");
    let valid_wide = r#"{"name":"Ada","age":36}"#;
    let (kind, _) = name
        .rsplit_once('-')
        .expect("a case name ends with its format");
    match kind {
        "valid" => vec![call("toolu_ok1", r#"{"name":"Ada"}"#), after()],
        "invalid-then-valid" => vec![
            call("toolu_bad1", r#"{"name":5}"#),
            call("toolu_ok2", r#"{"name":"Ada"}"#),
            after(),
        ],
        "text-only" => vec![
            text("msg_text1", "Ada."),
            call("toolu_ok3", r#"{"name":"Ada"}"#),
            after(),
        ],
        "text-repeat" => (1..=7)
            .map(|n| text(&format!("msg_t{n}"), &format!("Text {n}.")))
            .collect(),
        "text-then-bad" => {
            let mut replies = vec![
                text("msg_t1", "Text."),
                call("toolu_b1", r#"{"name":1}"#),
                text("msg_t2", "Text."),
            ];
            replies.extend(
                (2..=6).map(|n| call(&format!("toolu_b{n}"), &format!(r#"{{"name":{n}}}"#))),
            );
            replies.push(after());
            replies
        }
        "exhaust" => {
            let mut replies: Vec<_> = (1..=10)
                .map(|n| call(&format!("toolu_bad{n:02}"), &format!(r#"{{"name":{n}}}"#)))
                .collect();
            replies.push(after());
            replies
        }
        "bad-schema" => vec![text("msg_never", "Never.")],
        "schema-bad-type" => vec![call("toolu_t1", r#"{"x":1}"#), after()],
        "words-a" => vec![
            call("toolu_w1", "{}"),
            call("toolu_w2", r#"{"name":1,"age":-1}"#),
            call("toolu_w3", r#"{"name":"a","age":1.5}"#),
            call("toolu_w4", r#"{"name":"a","age":1,"x":1}"#),
            call("toolu_w5", valid_wide),
            after(),
        ],
        "words-b" => vec![
            call("toolu_w6", r#"{"name":"a","age":1,"tags":[1,"b",2]}"#),
            call("toolu_w7", r#"{"name":"a"}"#),
            call("toolu_w8", valid_wide),
            after(),
        ],
        "words-c" => vec![
            call("toolu_k1", r#"{"s":"b","n":11,"e":"z","c":"q"}"#),
            call("toolu_k2", r#"{"s":"abcd","n":0,"a":[],"u":1}"#),
            call("toolu_k3", r#"{"a":[1,1,1],"o":{},"any":true,"one":1}"#),
            call("toolu_k4", r#"{"o":{"k":"v"},"b":"t","n":"1"}"#),
            call("toolu_k5", "{}"),
            after(),
        ],
        "words-format" => vec![
            call("toolu_f1", r#"{"f":"nope"}"#),
            call("toolu_f2", r#"{"f":"a@b.co"}"#),
            after(),
        ],
        "coerce" => vec![
            call(
                "toolu_c1",
                r#"{"n":"x1","i":"2.5","b":"t","s":true,"z":"null","arr":"a"}"#,
            ),
            call("toolu_c2", r#"{"s":5,"b":1,"z":0}"#),
            call("toolu_c3", r#"{"n":"4","i":"7","b":"true"}"#),
            after(),
        ],
        "schema-string" => vec![call("toolu_n1", r#"{"x":1}"#), after()],
        other => panic!("no queue for {other}"),
    }
}

/// Runs the recorded case as the comparator ran it: its argv, empty stdin, a dummy key and the
/// mock queued with its replies, which answers `ok` once the queue is empty.
fn run(case: &Json) -> Run {
    run_with(case, &case["argv"].strings())
}

fn run_with(case: &Json, argv: &[String]) -> Run {
    let dirs = FreshDirs::new();
    let mut args = vec!["--reply", "ok", "--target-model", "claude-opus-5-5"];
    let paths: Vec<String> = queue(case["name"].str())
        .iter()
        .enumerate()
        .map(|(n, script)| {
            let path = dirs.harness().join(format!("queue-{n}.sse"));
            std::fs::write(&path, script).unwrap();
            path.to_str().unwrap().to_owned()
        })
        .collect();
    for path in &paths {
        args.extend(["--queue-events", path.as_str()]);
    }
    let mock = MockProvider::start_with(dirs.harness(), &args);
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    Run {
        output: feed(&mut command, ""),
        port: mock.port(),
        requests: mock.finish(),
        dirs,
    }
}

/// The schema the case gave `--json-schema`.
fn schema(case: &Json) -> Json {
    let argv = case["argv"].strings();
    let at = argv.iter().position(|arg| arg == "--json-schema").unwrap();
    Json::parse(&argv[at + 1])
}

/// The facts a reminder carries: a user text that names the tool to call.
fn assert_reminder(role: &str, text: &str, name: &str) {
    assert_eq!(role, "user", "{name}: the reminder is the user's");
    assert!(text.contains("StructuredOutput"), "{name}: {text}");
}

/// The requests: each offers StructuredOutput with the schema given as its input schema, and
/// each after the first sends back what the recorded request sent back.
fn assert_requests(run: &Run, case: &Json) {
    let name = case["name"].str();
    let expect = &case["expect"];
    assert_eq!(
        run.requests.len() as i64,
        expect["providerRequests"].integer(),
        "{name}: requests"
    );
    let bodies: Vec<Json> = run
        .requests
        .iter()
        .map(|request| Json::parse(request["bodyUtf8"].str()))
        .collect();
    for body in &bodies {
        let tools = body["tools"].array();
        let offered: Vec<_> = tools
            .iter()
            .filter(|tool| tool["name"].str() == "StructuredOutput")
            .collect();
        assert_eq!(offered.len(), 1, "{name}: one StructuredOutput tool");
        assert_eq!(
            offered[0]["input_schema"],
            schema(case),
            "{name}: its schema"
        );
    }
    let Some(sent) = expect.get("sentBack") else {
        return;
    };
    for (body, sent) in bodies[1..].iter().zip(sent.array()) {
        let last = body["messages"].array().last().unwrap();
        let blocks = last["content"].array();
        for expected in sent.array() {
            if expected.get("tool_use_id").is_some() {
                let block = blocks
                    .iter()
                    .find(|block| block.get("tool_use_id") == expected.get("tool_use_id"))
                    .unwrap_or_else(|| panic!("{name}: no result for {expected:?}"));
                assert_eq!(block["content"], expected["content"], "{name}");
                assert_eq!(
                    block.get("is_error").cloned().unwrap_or(Json::Null),
                    expected["is_error"],
                    "{name}: is_error"
                );
            } else {
                let text = blocks.iter().find(|block| block["type"].str() == "text");
                let text = text.unwrap_or_else(|| panic!("{name}: no reminder in {last:?}"));
                assert_reminder(last["role"].str(), text["text"].str(), name);
            }
        }
    }
}

/// The picked members of a result: its keys in order, and each recorded value but the cost,
/// which Ryuzi prices by its own table.
fn assert_result(result: &Json, expected: &Json, name: &str) {
    let Json::Object(members) = result else {
        panic!("{name}: not an object: {result:?}")
    };
    let keys: Vec<_> = members.iter().map(|(key, _)| key.clone()).collect();
    assert_eq!(keys, expected["keysInOrder"].strings(), "{name}: keys");
    let Json::Object(picked) = expected else {
        unreachable!()
    };
    for (key, value) in picked {
        match key.as_str() {
            "keysInOrder" | "total_cost_usd" => {}
            "usage" => {
                assert_eq!(
                    result["usage"]["input_tokens"], value["input_tokens"],
                    "{name}"
                );
                assert_eq!(
                    result["usage"]["output_tokens"], value["output_tokens"],
                    "{name}"
                );
            }
            _ => assert_eq!(&result[key.as_str()], value, "{name}: {key}"),
        }
    }
}

/// The stream-json records: the same kinds in the same order, the init record listing
/// StructuredOutput, the assistant records' content, the user records whole but for the
/// reminder's words, and the result.
fn assert_records(run: &Run, expected: &[Json], name: &str) {
    let records: Vec<Json> = run.stdout().lines().map(Json::parse).collect();
    let kinds = |records: &[Json]| -> Vec<String> {
        records
            .iter()
            .map(|record| record["type"].str().to_owned())
            .collect()
    };
    assert_eq!(kinds(&records), kinds(expected), "{name}: record kinds");
    for (record, expected) in records.iter().zip(expected) {
        match expected["type"].str() {
            "system" => {
                assert_eq!(record["subtype"], expected["subtype"], "{name}");
                let tools = record["tools"].strings();
                assert!(
                    tools.iter().any(|tool| tool == "StructuredOutput"),
                    "{name}: {tools:?}"
                );
            }
            "assistant" => {
                assert_eq!(record["message"]["content"], expected["content"], "{name}");
            }
            "user" if expected.get("isSynthetic").is_some() => {
                let Json::Object(members) = record else {
                    unreachable!()
                };
                let keys: Vec<_> = members.iter().map(|(key, _)| key.clone()).collect();
                assert_eq!(
                    keys,
                    expected["keysInOrder"].strings(),
                    "{name}: reminder keys"
                );
                assert_eq!(record["isSynthetic"], Json::Bool(true), "{name}");
                let content = &record["message"]["content"][0];
                assert_eq!(content["type"].str(), "text", "{name}");
                assert_reminder(record["message"]["role"].str(), content["text"].str(), name);
            }
            "user" => {
                let Json::Object(members) = record else {
                    unreachable!()
                };
                let keys: Vec<_> = members.iter().map(|(key, _)| key.clone()).collect();
                assert_eq!(keys, expected["keysInOrder"].strings(), "{name}: user keys");
                for key in [
                    "message",
                    "parent_tool_use_id",
                    "tool_use_result",
                    "tool_result_meta",
                ] {
                    assert_eq!(record[key], expected[key], "{name}: {key}");
                }
            }
            "result" => assert_result(record, expected, name),
            other => panic!("{name}: unexpected recorded kind {other}"),
        }
    }
}

/// Runs the recorded cases `names` and compares each with its recording.
fn compare(names: &[&str]) {
    for name in names {
        let case = case(name);
        let expect = &case["expect"];
        let run = run(&case);
        run.assert_streams(expect);
        assert_requests(&run, &case);
        if let Some(result) = expect.get("stdoutJson") {
            assert!(run.stdout().ends_with('\n'), "{name}: {:?}", run.stdout());
            assert_eq!(run.stdout().lines().count(), 1, "{name}: one line");
            assert_result(&Json::parse(run.stdout()), result, name);
        } else if let Some(records) = expect.get("stdoutRecords") {
            assert_records(&run, records.array(), name);
        } else {
            assert_eq!(run.stdout(), expect["stdoutUtf8"].str(), "{name}: stdout");
        }
    }
}

/// AC2: a reply that satisfies the schema ends the run with it as the structured output.
#[test]
fn print_json_schema_returns_the_accepted_input_as_structured_output() {
    compare(&["valid-json", "valid-stream", "valid-text"]);
}

/// A reply that fails the schema, or text before any call, is answered, and the next call that
/// satisfies it ends the run.
#[test]
fn print_json_schema_answers_a_failed_call_and_a_text_reply_before_accepting() {
    compare(&[
        "invalid-then-valid-json",
        "invalid-then-valid-stream",
        "text-only-json",
        "text-only-stream",
    ]);
}

/// Text after the one reminder ends the run with that text and no structured output.
#[test]
fn print_json_schema_reminds_once_and_then_answers_with_the_text() {
    compare(&[
        "text-repeat-json",
        "text-repeat-stream",
        "text-then-bad-json",
    ]);
}

/// AC3: five failed calls end the run with error_max_structured_output_retries.
#[test]
fn print_json_schema_ends_after_five_failed_calls() {
    compare(&["exhaust-json", "exhaust-stream", "exhaust-text"]);
}

/// AC4: a schema that is not valid JSON is refused before anything is sent.
#[test]
fn print_json_schema_refuses_a_schema_that_is_not_json() {
    for name in ["bad-schema-json", "bad-schema-stream"] {
        let case = case(name);
        let run = run(&case);
        run.assert_streams(&case["expect"]);
        assert_eq!(run.stdout(), "", "{name}: stdout");
        assert_eq!(run.requests.len(), 0, "{name}: requests");
    }
}

#[test]
fn print_json_schema_refuses_an_invalid_schema_before_the_first_request() {
    let case = case("schema-bad-type-json");
    let run = run(&case);
    run.assert_streams(&case["expect"]);
    assert_eq!(run.stdout(), "");
    run.assert_no_request();
}

#[test]
fn print_json_schema_warns_once_for_a_missing_type_and_still_runs() {
    compare(&["words-c-json"]);
}

#[test]
fn without_json_schema_a_structured_output_call_is_an_unknown_tool() {
    let case = case("valid-stream");
    let mut argv = case["argv"].strings();
    let at = argv.iter().position(|arg| arg == "--json-schema").unwrap();
    argv.drain(at..at + 2);
    let run = run_with(&case, &argv);
    let records: Vec<_> = run.stdout().lines().map(Json::parse).collect();
    let user = records.iter().find(|r| r["type"].str() == "user").unwrap();
    assert_eq!(
        user["tool_result_meta"],
        Json::parse(r#"[{"id":"toolu_ok1","non_execution_kind":"tool-error"}]"#)
    );
    assert_eq!(run.requests.len(), 2);
    assert_eq!(records.last().unwrap()["result"].str(), "Done.");
}

/// The words of each failed keyword and the conversion of numbers and booleans before the check.
#[test]
fn print_json_schema_words_each_failure_as_recorded() {
    compare(&[
        "words-a-json",
        "words-b-json",
        "words-format-json",
        "coerce-json",
        "schema-string-json",
    ]);
}

/// `--json-schema` checks an answer with the validator a workflow agent's schema has: the
/// recorded refusal of an answer against `$ref`, `not`, `patternProperties` and a `nullable`
/// member, then the recorded answer it takes
/// (fixtures/background/workflow-schema-print.json, answers).
#[test]
fn print_json_schema_checks_every_keyword_of_an_answer() {
    let recorded: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/workflow-schema-print.json"
    ))
    .unwrap();
    let answers = recorded["answers"].as_array().unwrap();
    let printed = |a: &&serde_json::Value| a["schema"]["patternProperties"]["^d"].is_object();
    let found: Vec<_> = answers.iter().filter(printed).collect();
    let [refused, taken] = found[..] else {
        panic!("two answers to the printed schema");
    };
    let dirs = FreshDirs::new();
    let scripts = [
        tool_use_script(
            "msg_so1",
            "toolu_so1",
            "StructuredOutput",
            &refused["answer"].to_string(),
        ),
        tool_use_script(
            "msg_so2",
            "toolu_so2",
            "StructuredOutput",
            &taken["answer"].to_string(),
        ),
    ];
    let mut args: Vec<String> = ["--reply", "ok", "--target-model", "claude-opus-5-5"]
        .map(str::to_owned)
        .to_vec();
    for (n, script) in scripts.iter().enumerate() {
        let path = dirs.harness().join(format!("queue-{n}.sse"));
        std::fs::write(&path, script).unwrap();
        args.extend([
            "--queue-events".to_owned(),
            path.to_str().unwrap().to_owned(),
        ]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(dirs.harness(), &args);
    let schema = taken["schema"].to_string();
    let argv = [
        "-p",
        "Report.",
        "--output-format",
        "json",
        "--json-schema",
        &schema,
    ]
    .map(str::to_owned);
    let mut command = dirs.command(&argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    let output = feed(&mut command, "");
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    let second: serde_json::Value = serde_json::from_str(requests[1]["bodyUtf8"].str()).unwrap();
    let last = second["messages"].as_array().unwrap().last().unwrap();
    assert_eq!(last["content"][0]["content"], refused["error"]);
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["structured_output"], taken["answer"]);
}
