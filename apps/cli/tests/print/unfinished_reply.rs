//! A reply that stops before it is finished, at the executable seam: one the Provider's safety
//! check stopped, and one that stopped for a tool call it does not hold. Each run's requests and
//! end are compared with fixtures/print/unfinished-reply.json, against the mock Provider queued
//! with the recording's replies. The records that tell stream-json clients of a refusal, the
//! variable that turns the second try off and a fallback Model are
//! f05-turns-and-streaming/23's.
use super::*;

const FIXTURE: &str = "print/unfinished-reply.json";
/// The settings of the recorded cases with a Stop hook.
const STOP_HOOK: &str = r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "bash .claude/hooks/stop.sh"}]}]}}"#;

/// Runs the recorded case `name` with its argv and replies, and gives the run with what the
/// recording expects of it.
fn run(name: &str) -> (Run, Json) {
    let fixture = common::fixture(FIXTURE);
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["case"].str() == name)
        .unwrap_or_else(|| panic!("no recorded case {name}"));
    let dirs = FreshDirs::new();
    std::fs::write(dirs.dir("workspace").join("a.txt"), "A\n").unwrap();
    let mut args = vec!["--reply", "ok", "--target-model", "claude-opus-5-5"];
    let paths: Vec<String> = case["replies"]
        .strings()
        .iter()
        .enumerate()
        .map(|(n, script)| {
            let path = dirs.harness().join(format!("queue-{n}.sse"));
            std::fs::write(&path, fixture["scripts"][script.as_str()].str()).unwrap();
            path.to_str().unwrap().to_owned()
        })
        .collect();
    for path in &paths {
        args.extend(["--queue-events", path.as_str()]);
    }
    let mock = MockProvider::start_with(dirs.harness(), &args);
    let mut command = dirs.command(&case["argv"].strings());
    if let Some(hook) = case.get("stopHook") {
        let hooks = dirs.dir("workspace").join(".claude/hooks");
        std::fs::create_dir_all(&hooks).unwrap();
        std::fs::write(hooks.join("stop.sh"), hook.str()).unwrap();
        std::fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        std::fs::write(dirs.dir("config").join("settings.json"), STOP_HOOK).unwrap();
        let cap = case["env"]["CLAUDE_CODE_STOP_HOOK_BLOCK_CAP"].str();
        command.env("RYUZI_STOP_HOOK_BLOCK_CAP", cap);
    }
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    let run = Run {
        output: feed(&mut command, ""),
        port: mock.port(),
        requests: mock.finish(),
        dirs,
    };
    (run, case["expected"].clone())
}

/// A recorded error as Ryuzi words it: its own name (ADR 0003), without the link and the IDs
/// after the advice.
fn reworded(text: &str) -> String {
    let (kept, _) = text.split_once("\n\nLearn more:").unwrap_or((text, ""));
    kept.replace("Claude Code can't", "Ryuzi can't")
}

/// The blocks of one message as (type, words), a tool call's ID and a result's among them. A
/// text comes without a line break at its end: the comparator adds one to a note that another
/// note follows, where Ryuzi sends each note as the journal keeps it. A Stop hook's reminder is
/// named as in the recording.
fn blocks(message: &Json) -> Vec<(String, String)> {
    let content = &message["content"];
    let Json::Array(blocks) = content else {
        return vec![("text".to_owned(), content.str().to_owned())];
    };
    let words = |block: &Json| match block["type"].str() {
        "text" if block["text"].str().contains("Stop hook feedback:") => "{stopFeedback}".into(),
        "text" => block["text"].str().trim_end_matches('\n').to_owned(),
        "tool_use" => format!("{} {}", block["id"].str(), block["name"].str()),
        "tool_result" => {
            let text = match &block["content"] {
                Json::Array(parts) => parts.iter().map(|part| part["text"].str()).collect(),
                text => text.str().to_owned(),
            };
            let error = block.get("is_error").is_some_and(Json::bool);
            format!("{} {error} {text}", block["tool_use_id"].str())
        }
        other => other.to_owned(),
    };
    blocks
        .iter()
        .map(|block| (block["type"].str().to_owned(), words(block)))
        .collect()
}

/// The messages after a request's prompt, without system messages: each one's role and blocks.
type Said = Vec<(String, Vec<(String, String)>)>;

fn said<'a>(messages: impl Iterator<Item = &'a Json>) -> Said {
    messages
        .filter(|message| message["role"].str() != "system")
        .map(|message| (message["role"].str().to_owned(), blocks(message)))
        .collect()
}

/// `said` with only the outcome of each Agent call's result, whose words are compared apart.
fn without_reports(said: Said) -> Said {
    let shown = |(kind, words): (String, String)| match words.strip_prefix("toolu_agent ") {
        Some(rest) if kind == "tool_result" => (kind, rest.split(' ').next().unwrap().to_owned()),
        _ => (kind, words),
    };
    said.into_iter()
        .map(|(role, blocks)| (role, blocks.into_iter().map(shown).collect()))
        .collect()
}

/// The records of the run's stream-json output.
fn records(run: &Run) -> Vec<Json> {
    let stdout = String::from_utf8_lossy(&run.output.stdout);
    stdout.lines().map(Json::parse).collect()
}

/// Compares every request of the run with the recorded one, and the run's end. The request the
/// Turn failed with also gives the names of its error, in the result and in the record before it.
/// That record's own stop reason is f05-turns-and-streaming/23's.
fn assert_as_recorded(name: &str) -> Run {
    let (run, expected) = run(name);
    let stdout = String::from_utf8_lossy(&run.output.stdout).into_owned();
    let recorded = expected["requests"].array();
    assert_eq!(run.requests.len(), recorded.len(), "{name}: {stdout}");
    for (n, (request, recorded)) in run.requests.iter().zip(recorded).enumerate() {
        let body = Json::parse(request["bodyUtf8"].str());
        assert_eq!(body["model"], recorded["model"], "{name}: request {n}");
        assert_eq!(
            without_reports(said(body["messages"].array().iter().skip(1))),
            without_reports(said(recorded["messagesAfterThePrompt"].array().iter())),
            "{name}: request {n}"
        );
    }
    let code = expected["exitCode"].integer();
    assert_eq!(run.output.status.code(), Some(code as i32), "{name}");
    let result = Json::parse(stdout.lines().last().unwrap());
    let wanted = &expected["result"];
    assert_eq!(result["type"].str(), "result", "{name}");
    // Ryuzi's Turn that the cap on Stop blocks ended has its last reply as the result, and does
    // not count the last block, as before.
    let capped = wanted["result"].str().is_empty();
    for key in ["subtype", "is_error", "terminal_reason"] {
        assert_eq!(result[key], wanted[key], "{name}: {key}");
    }
    if wanted["is_error"].bool() {
        assert_eq!(result["stop_reason"], wanted["stop_reason"], "{name}");
        assert_eq!(result.get("api_error"), wanted.get("api_error"), "{name}");
        let error = |record: &Json| {
            let names = ["error", "api_error", "is_api_error_message"];
            names.map(|key| record.get(key).cloned())
        };
        let synthetic = records(&run).into_iter().find(|record| {
            record["type"].str() == "assistant" && record["message"]["model"].str() == "<synthetic>"
        });
        let recorded = expected["records"].array().iter();
        let recorded = recorded.rev().find(|record| record.get("model").is_some());
        assert_eq!(synthetic.as_ref().map(error), recorded.map(error), "{name}");
    }
    if capped {
        return run;
    }
    assert_eq!(result["num_turns"], wanted["num_turns"], "{name}");
    assert_eq!(
        result["result"].str(),
        reworded(wanted["result"].str()),
        "{name}"
    );
    run
}

/// The error the run's Agent call gave its main conversation.
fn agent_error(run: &Run) -> String {
    let body = Json::parse(run.requests.last().unwrap()["bodyUtf8"].str());
    said(body["messages"].array().iter())
        .iter()
        .flat_map(|(_, blocks)| blocks)
        .find_map(|(_, words)| words.strip_prefix("toolu_agent true "))
        .expect("a failed Agent call")
        .to_owned()
}

/// A refused reply is gone on from once, on the same Model: its thinking is withheld from the
/// next request, its whole text blocks stay, and the note says what happened.
#[test]
fn a_refused_reply_is_gone_on_from_once() {
    for name in [
        "main-refusal-thinking-1",
        "main-refusal-category-1",
        "main-refusal-text-cut-call-1",
        "main-refusal-open-text-1",
        "main-refusal-first-reply",
    ] {
        assert_as_recorded(name);
    }
}

/// The second refusal of a Turn ends it with an error, also with finished calls between them.
#[test]
fn a_second_refusal_ends_the_turn() {
    for name in ["main-refusal-thinking-4", "main-refusal-spaced-3"] {
        assert_as_recorded(name);
    }
}

/// Both hold with a Stop hook that blocks: its blocks do not start the refusals again, and a reply
/// the Turn went on from does not start the count of consecutive blocks again.
#[test]
fn a_turn_that_went_on_stays_bounded_with_a_stop_hook() {
    for name in [
        "stop-control",
        "stop-refusal",
        "stop-text-refusal",
        "stop-tooluse",
        "stop-text-tooluse",
    ] {
        assert_as_recorded(name);
    }
}

/// A call that was whole when its reply was refused stays with a result. The comparator had
/// started it; Ryuzi starts no call before its reply ends, so its result says it did not run. The
/// client is told of the result as well. The comparator counts that result as a turn of its own
/// (num_turns 4), which Ryuzi does not.
#[test]
fn a_refused_replys_whole_call_does_not_run() {
    let (run, expected) = run("main-refusal-text-call-1");
    assert_eq!(run.requests.len(), expected["requests"].array().len());
    let body = Json::parse(run.requests[2]["bodyUtf8"].str());
    let messages = said(body["messages"].array().iter().skip(1));
    let text = ("text".to_owned(), "Now the report.".to_owned());
    let call = ("tool_use".to_owned(), "toolu_cut1 Read".to_owned());
    assert_eq!(messages[2].1, [text, call]);
    let not_run = "toolu_cut1 true Not run: the response that made this tool call was stopped \
                   by a safety classifier.";
    assert_eq!(messages[3].1[0].1, not_run);
    let (kind, note) = &messages[3].1[1];
    assert_eq!(kind, "text");
    assert!(note.contains("stopped by a safety classifier"), "{note}");
    assert!(!note.contains("Exception"), "{note}");
    let told = records(&run);
    let told = told.iter().filter(|record| record["type"].str() == "user");
    let told: Vec<_> = told.map(|record| blocks(&record["message"])).collect();
    assert!(told.iter().any(|blocks| blocks[0].1 == not_run), "{told:?}");
    assert_eq!(run.output.status.code(), Some(0));
}

/// A reply that stopped for a tool call and holds none is withdrawn and asked for again, at most
/// twice in a row.
#[test]
fn a_reply_without_its_tool_call_is_asked_for_again() {
    for name in [
        "main-tooluse-thinking-1",
        "main-tooluse-text-1",
        "main-tooluse-cut-call-1",
        "main-tooluse-spaced-4",
        "main-tooluse-thinking-4",
    ] {
        assert_as_recorded(name);
    }
}

/// The nearest replies that end a Turn as before: they stopped for another reason.
#[test]
fn a_reply_that_paused_or_gave_no_reason_ends_the_turn() {
    for name in ["main-pause-thinking-1", "main-null-thinking-1"] {
        assert_as_recorded(name);
    }
}

/// The Provider's errors that the records of a run's failed sub-agent name: as its task's failure
/// and as the remedy of its Agent call.
fn provider_errors(records: &[Json]) -> Vec<&Json> {
    let failures = records.iter().filter_map(|record| record.get("failure"));
    let metas = records
        .iter()
        .filter_map(|record| record.get("tool_result_meta"));
    let remedies = metas.filter_map(|meta| meta.array()[0].get("remedy"));
    failures
        .chain(remedies)
        .map(|error| &error["message"])
        .collect()
}

/// In a sub-agent the same holds: it goes on, and when it cannot, its call failed.
#[test]
fn a_sub_agent_goes_on_or_fails() {
    for name in [
        "sub-refusal-thinking-1",
        "sub-refusal-text-cut-call-1",
        "sub-tooluse-thinking-1",
        "sub-pause-thinking-1",
        "sub-null-thinking-1",
    ] {
        assert_as_recorded(name);
    }
    let run = assert_as_recorded("sub-tooluse-thinking-4");
    assert_eq!(
        agent_error(&run),
        "Agent terminated early due to an API error: The model's tool call could not be parsed \
         (retry also failed)."
    );
    assert_eq!(provider_errors(&records(&run)), Vec::<&Json>::new());
    let run = assert_as_recorded("sub-refusal-thinking-4");
    let refused = agent_error(&run);
    let opening = "Agent terminated early due to an API error: API Error: Opus 5.5's safeguards \
                   flagged this message";
    assert!(refused.starts_with(opening), "{refused}");
    // The recorded advice in Ryuzi's own words (ADR 0025): tell the user, and leave the work.
    let advice = refused.split("\n\n").last().unwrap();
    for fact in ["user", "Do not", "this conversation"] {
        assert!(advice.contains(fact), "{advice}");
    }
    // It is for the Model: the records name the error without it.
    let fixture = common::fixture(FIXTURE);
    let (_, error) = refused.split_once("API error: ").unwrap();
    let error = error.strip_suffix(&format!("\n\n{advice}")).unwrap();
    assert_eq!(
        error,
        reworded(fixture["cases"].find("failure")["message"].str())
    );
    let records = records(&run);
    let named: Vec<_> = provider_errors(&records).iter().map(|e| e.str()).collect();
    assert_eq!(named, [error, error]);
    let updated = records
        .iter()
        .find_map(|record| record.get("patch")?.get("error"));
    let reason = updated.unwrap().str();
    assert_eq!(reason.split_once("API error: ").unwrap().1, error);
}
