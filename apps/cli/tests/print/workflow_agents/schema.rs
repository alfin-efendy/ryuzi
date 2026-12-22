//! A Workflow script's agent() call with `schema` in print mode, with the packaged binary against
//! the mock Provider: the replay of fixtures/background/workflow-schema-print.json (F12 R66,
//! ticket 51). The validated object and the text path beside it (AC1); invalid calls, plain text,
//! the retry limit, refused calls and requests, malformed and unusable schemas and parallel
//! agents (AC2).
//!
//! Each agent gets the recorded replies in the order the comparator's requests took them, routed
//! by its task. What a script reads of a returned value, and the counts of the notification,
//! follow the recording. Prose is Ryuzi's own (ADR 0025 as amended by ADR 0079) and is compared
//! by its facts, listed beside each test: the instructions, the tool's description, the
//! reminder and the words of a thrown error, which in Ryuzi is a plain `Error`.

use super::*;

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../tests/fixtures/background/workflow-schema-print.json"
    ))
    .unwrap()
}

/// The recorded case `name`.
fn case(name: &str) -> Value {
    let cases = recorded()["cases"].as_array().unwrap().clone();
    let found = cases.into_iter().find(|case| case["case"] == name);
    found.unwrap_or_else(|| panic!("no case {name}"))
}

/// A reply that holds the tool calls of `uses`, in their order.
fn calls_script(uses: &[Value]) -> String {
    let script = |index: usize, call: &Value| {
        let (id, name) = (call["id"].as_str().unwrap(), call["name"].as_str().unwrap());
        let text = tool_use_script("msg_so51", id, name, &call["input"].to_string());
        text.replace("\"index\":0", &format!("\"index\":{index}"))
    };
    let events = |text: &str| -> Vec<String> {
        let events = text.split("\n\n").filter(|event| !event.is_empty());
        events.map(|event| format!("{event}\n\n")).collect()
    };
    let mut all = events(&script(0, &uses[0]));
    let end = all.split_off(4);
    for (index, call) in uses.iter().enumerate().skip(1) {
        all.extend(events(&script(index, call)).drain(1..4));
    }
    all.extend(end);
    all.concat()
}

/// The reply of a recorded queue entry.
fn reply_script(entry: &Value) -> String {
    match (&entry["toolUses"], &entry["toolUse"], &entry["text"]) {
        (Value::Array(uses), ..) => calls_script(uses),
        (_, call @ Value::Object(_), _) => calls_script(std::slice::from_ref(call)),
        (.., text) => text_script("msg_agent51", text.as_str().unwrap()),
    }
}

/// The recorded agent requests.
fn recorded_requests(case: &Value) -> Vec<Value> {
    case["expect"]["requests"].as_array().unwrap().clone()
}

/// The agents' replies of the case: the queue entries after the main conversation's two, the
/// n-th for the request the comparator's n-th agent request was, routed by its task. Entries
/// the comparator did not ask for go to the last task, where a request too many would take one.
fn agent_replies(case: &Value) -> Vec<String> {
    let requests = recorded_requests(case);
    let queue = case["queue"].as_array().unwrap();
    let replies = queue.iter().skip(2).filter(|entry| {
        let spare = entry["text"]
            .as_str()
            .is_some_and(|t| t.starts_with("SPARE-"));
        !spare
    });
    replies
        .enumerate()
        .map(|(n, entry)| {
            let request = requests.get(n).or(requests.last()).unwrap();
            let words = request["task"].as_str().unwrap();
            if let Some(status) = entry["status"].as_u64() {
                let body = entry["body"].to_string();
                return agent_reply(words, &format!("@status {status}"), body);
            }
            let hold = entry["heldMs"]
                .as_u64()
                .map_or(String::new(), |ms| format!("@delay {ms}"));
            agent_reply(words, &hold, reply_script(entry))
        })
        .collect()
}

/// Runs the case with the replies `agents`: the Workflow call, the end of its Turn and the
/// notification Turn's text go to the main conversation.
fn run_with(case: &Value, agents: Vec<String>) -> Finished {
    let mut queued = case.clone();
    let entries = queued["queue"].as_array_mut().unwrap();
    entries.truncate(2);
    entries.push(json!({"text": "NOTIFIED-FIFTY-ONE"}));
    Running::start(&queued, agents, &[]).finish()
}

fn replay(case: &Value) -> Finished {
    run_with(case, agent_replies(case))
}

/// The recorded notification's tag `name`.
fn noted(case: &Value, name: &str) -> String {
    case["expect"]["notification"][name]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The value the script returned, as the notification carries it.
fn result_value(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// What a thrown agent() call's message must say, after its name.
fn threw(value: &Value) -> &str {
    let threw = value["threw"].as_str();
    threw.unwrap_or_else(|| panic!("nothing was thrown: {value}"))
}

/// The run's records follow the recording's, its notification completed with the recorded
/// summary and counts, and it asked the Provider as often.
fn assert_recorded(case: &Value, run: &Finished) {
    let records = run.records();
    let name = case["case"].as_str().unwrap();
    assert_eq!(kinds(&records), sequence(case), "{name}");
    assert_eq!(
        run.requests.len() as u64,
        case["expect"]["providerRequests"].as_u64().unwrap(),
        "{name}"
    );
    assert_note(case, run);
}

fn assert_note(case: &Value, run: &Finished) {
    let note = run.notification();
    assert_eq!(tag(note, "status"), Some(&*noted(case, "status")));
    assert_eq!(tag(note, "summary"), Some(&*noted(case, "summary")));
    let usage = noted(case, "usage");
    assert_eq!(counts(tag(note, "usage").unwrap()), counts(&usage));
}

/// The result the notification carries.
fn noted_result(run: &Finished) -> Value {
    result_value(tag(run.notification(), "result").expect("a result"))
}

/// The tool result a request carries, as the recording keeps one.
fn last_results(request: &Request) -> Value {
    let last = request.body["messages"].as_array().unwrap().last().unwrap();
    let blocks = last["content"].as_array().cloned().unwrap_or_default();
    let results = blocks.iter().filter(|b| b["type"] == "tool_result");
    Value::Array(
        results
            .map(|block| {
                json!({
                    "tool_use_id": block["tool_use_id"],
                    "is_error": block["is_error"].as_bool().unwrap_or(false),
                    "content": block["content"],
                })
            })
            .collect(),
    )
}

/// The agents' requests carry the tool results the recording's do.
fn assert_tool_results(case: &Value, run: &Finished) {
    let recorded = recorded_requests(case);
    let agents = run.agents();
    assert_eq!(agents.len(), recorded.len());
    for (request, expected) in agents.iter().zip(&recorded) {
        let results = match &expected["toolResults"] {
            Value::Null => json!([]),
            results => results.clone(),
        };
        assert_eq!(last_results(request), results, "{expected}");
    }
}

fn assert_facts(text: &str, facts: &[&str]) {
    for fact in facts {
        assert!(text.contains(fact), "{fact}: {text}");
    }
}

/// The facts of the reminder an agent that ended with text before its accepted call gets.
const REMINDED: [&str; 2] = ["StructuredOutput tool", "now"];

/// The facts of the error of an agent that ended without an accepted call.
const WITHOUT_CALL: [&str; 3] = [
    "agent({schema})",
    "without calling StructuredOutput",
    "reminder",
];

/// A schema call offers its agent StructuredOutput after its other tools, with the schema as
/// input schema and instructions that ask for the call; the accepted input is the object the
/// script reads, with no further request of that agent. The call without a schema keeps the
/// text path: its request offers no StructuredOutput and the instructions ask for a final text.
///
/// The instructions are Ryuzi's own and carry the recorded facts: a workflow script started the
/// agent; the final answer goes through the StructuredOutput tool, called exactly once; its
/// input schema is the answer's shape; the work comes first; the script reads that call alone,
/// not a text; a failed check is read and the call repeated; after a success the turn ends; a
/// computed task without user authority is no reason to skip that step. The description
/// carries: the final answer, structured, called exactly once, at the end.
#[test]
fn a_valid_object_reaches_the_script_and_a_call_without_schema_stays_text() {
    let case = case("valid");
    let run = replay(&case);
    assert_recorded(&case, &run);
    assert_eq!(noted_result(&run), result_value(&noted(&case, "result")));
    let agents = run.agents();
    assert_eq!(agents.len(), 2);
    let (with, without) = (agents[0], agents[1]);
    assert_eq!(with.task(), "Report the color as data.");
    assert_eq!(without.task(), "Answer with the word BETA.");

    let recorded = &case["expect"]["agentRequest"];
    let mut offered = without.tools();
    offered.push("StructuredOutput".to_owned());
    assert_eq!(with.tools(), offered);
    assert_eq!(
        recorded["toolsOffered"].as_array().unwrap().last().unwrap(),
        "StructuredOutput"
    );
    let tool = with.body["tools"].as_array().unwrap().last().unwrap();
    assert_eq!(
        tool["input_schema"].to_string(),
        recorded["structuredOutputTool"]["input_schema"].to_string()
    );
    assert_ne!(
        tool["description"],
        recorded["structuredOutputTool"]["description"]
    );
    assert_facts(
        tool["description"].as_str().unwrap(),
        &[
            "final answer",
            "structured",
            "exactly once",
            "end of your work",
        ],
    );

    let system = with.body["system"].to_string();
    assert_facts(
        &system,
        &[
            "workflow script started",
            "through the StructuredOutput tool",
            "exactly once",
            "input schema is the shape",
            "Do the work first",
            "Do not put the answer in a text response",
            "reads the StructuredOutput call alone",
            "fails the schema, read the error and call StructuredOutput again",
            "succeeds, end your turn",
            "none of the user's authority is not by itself a reason",
            "Do that step, and only that step",
        ],
    );
    assert!(!system.contains("word for word"), "{system}");
    let plain = without.body["system"].to_string();
    assert!(plain.contains("word for word"), "{plain}");
    assert!(!plain.contains("StructuredOutput"), "{plain}");
    // The task is framed alike.
    assert_eq!(with.first_texts().len(), without.first_texts().len());
}

/// A call whose input fails the schema is answered with the recorded failures, and the agent
/// goes on until a call satisfies it (invalid-valid; mixed: four failed calls, then the fifth).
#[test]
fn an_invalid_call_is_told_its_failures_and_a_valid_one_follows() {
    for name in ["invalid-valid", "mixed"] {
        let case = case(name);
        let run = replay(&case);
        assert_recorded(&case, &run);
        assert_tool_results(&case, &run);
        assert_eq!(noted_result(&run), result_value(&noted(&case, "result")));
    }
}

/// Of two accepted calls in one reply the last one's input is the value.
#[test]
fn the_last_of_two_accepted_calls_is_the_value() {
    let case = case("twice");
    let run = replay(&case);
    assert_recorded(&case, &run);
    assert_eq!(noted_result(&run), result_value(&noted(&case, "result")));
}

/// The value is the input as the check read it: a numeral string is the number its schema asks
/// for, and a member the schema does not declare is kept (coerce). An empty object, or one of
/// an empty list alone, is a value and counts as an empty result (empty).
#[test]
fn a_converted_and_an_empty_input_are_values() {
    for name in ["coerce", "empty"] {
        let case = case(name);
        let run = replay(&case);
        assert_recorded(&case, &run);
        assert_eq!(noted_result(&run), result_value(&noted(&case, "result")));
    }
}

/// A member whose schema is `nullable` may be null, and a wrong value of it is told the type
/// alone.
#[test]
fn a_nullable_member_may_be_null() {
    let case = case("nullable");
    let run = replay(&case);
    assert_recorded(&case, &run);
    assert_tool_results(&case, &run);
    assert_eq!(noted_result(&run), result_value(&noted(&case, "result")));
}

/// An agent whose requests the Provider refuses gives null, with a schema too, and counts as an
/// error. The comparator sends such a request six times, Ryuzi as its Provider's adapter does.
#[test]
fn a_refused_request_gives_null() {
    let case = case("api-refused");
    let run = replay(&case);
    assert_eq!(noted_result(&run), result_value(&noted(&case, "result")));
    assert_note(&case, &run);
}

/// An agent that ends with text before an accepted call is reminded once, in a user message,
/// and a call it then makes gives the value.
#[test]
fn a_text_answer_is_reminded_and_a_call_then_gives_the_value() {
    let case = case("text-valid");
    let run = replay(&case);
    assert_recorded(&case, &run);
    assert_eq!(noted_result(&run), result_value(&noted(&case, "result")));
    let reminder = run.agents()[1].last_prompt().to_owned();
    assert_facts(&reminder, &REMINDED);
    let recorded = &recorded_requests(&case)[1]["lastUserText"];
    assert_ne!(json!(reminder), *recorded);
}

/// An agent that ends with text again after the reminder, having called StructuredOutput before
/// it (invalid-text), after it (nudged-invalid), refused by a deny rule (deny) or not at all,
/// gives no value: agent() throws, and the agent counts as done with an empty result.
#[test]
fn text_after_the_reminder_fails_the_call() {
    for name in ["text-only", "invalid-text", "nudged-invalid", "deny"] {
        let case = case(name);
        let run = replay(&case);
        assert_recorded(&case, &run);
        assert_tool_results_but_reminders(&case, &run);
        let value = noted_result(&run);
        let recorded = result_value(&noted(&case, "result"));
        assert!(threw(&recorded).contains("without calling StructuredOutput"));
        assert_facts(threw(&value), &WITHOUT_CALL);
        let reminded = |request: &&&Request| {
            let last = request.body["messages"].as_array().unwrap().last().unwrap();
            last["content"]
                .to_string()
                .contains("StructuredOutput tool")
        };
        let agents = run.agents();
        assert_eq!(agents.iter().filter(reminded).count(), 1, "{name}");
    }
}

/// [`assert_tool_results`] of the requests that carry a tool result, and the same number of
/// requests.
fn assert_tool_results_but_reminders(case: &Value, run: &Finished) {
    let recorded = recorded_requests(case);
    let agents = run.agents();
    assert_eq!(agents.len(), recorded.len());
    for (request, expected) in agents.iter().zip(&recorded) {
        if expected["toolResults"].is_array() {
            assert_eq!(last_results(request), expected["toolResults"]);
        }
    }
}

/// The fifth failed call ends the agent with no further request of it: agent() throws with the
/// limit, the count and the last failure, and the agent counts as an error. The comparator's
/// queue held two calls more, which its notification Turn took; here a sixth request of the
/// agent would take them.
#[test]
fn the_fifth_failed_call_fails_the_call() {
    let case = case("exhausted");
    let run = replay(&case);
    assert_eq!(
        run.agents().len() as u64,
        case["expect"]["agentRequests"].as_u64().unwrap()
    );
    assert_tool_results(&case, &run);
    assert_note(&case, &run);
    let value = noted_result(&run);
    assert_facts(
        threw(&value),
        &[
            "agent({schema})",
            "retry cap (5)",
            "5 failed calls",
            "Output does not match required schema: /count: must be integer",
        ],
    );
}

/// A call that a deny rule refuses never reaches the schema and counts as a failed one: the
/// fifth ends the agent, and agent() throws with the refusal. The tool stays offered, and the
/// launching Turn's result lists the calls among its denials.
#[test]
fn refused_calls_count_against_the_limit() {
    let case = case("deny-exhausted");
    let run = replay(&case);
    assert_tool_results(&case, &run);
    assert_note(&case, &run);
    let offered = "StructuredOutput".to_owned();
    assert!(run.agents().iter().all(|r| r.tools().contains(&offered)));
    let records = run.records();
    let result = records.iter().find(|record| record["type"] == "result");
    assert_eq!(
        result.unwrap()["permission_denials"],
        case["expect"]["permissionDenials"]
    );
    let refusal = "Permission to use StructuredOutput has been denied.";
    assert!(noted(&case, "result").contains(&format!("error: {refusal}")));
    let value = noted_result(&run);
    assert_facts(
        threw(&value),
        &[
            "agent({schema})",
            "retry cap (5)",
            "5 failed calls",
            &format!("error: {refusal}"),
        ],
    );
}

/// The last failure a thrown error repeats is cut at 600 UTF-16 code units, a surrogate pair
/// cut in two dropped, with the recorded words.
#[test]
fn the_last_failure_is_cut_where_the_recording_cuts_it() {
    let case = case("wide-error");
    let run = replay(&case);
    assert_note(&case, &run);
    let last = |value: &Value| {
        let (_, last) = threw(value).split_once(" error: ").unwrap();
        last.to_owned()
    };
    let recorded = last(&result_value(&noted(&case, "result")));
    assert_eq!(recorded.encode_utf16().count(), 600);
    assert_eq!(last(&noted_result(&run)), recorded);
}

/// false and null are no schema: the call runs on the text path. Every other wrong or unusable
/// schema throws before any request, and each such call counts as an agent and an error.
///
/// The words are Ryuzi's own: that the call's schema is not a valid JSON Schema, with the
/// validator's detail, or unusable, with what conflicts and where. The comparator's engine
/// throws its own TypeError for a string, a number or true; Ryuzi refuses them as it does a
/// list.
#[test]
fn a_wrong_schema_throws_before_any_request_and_counts_as_an_error() {
    let case = case("malformed");
    let ran = |words: &str, text: &str| agent_text(words, "", text);
    let run = run_with(
        &case,
        vec![ran("Case 3.", "SPARE-1"), ran("Case 4.", "SPARE-2")],
    );
    assert_eq!(kinds(&run.records()), sequence(&case));
    assert_eq!(run.requests.len(), 5);
    assert_note(&case, &run);
    let tasks: Vec<String> = run.agents().iter().map(|r| r.task()).collect();
    assert_eq!(tasks, ["Case 3.", "Case 4."]);
    assert!(run
        .agents()
        .iter()
        .all(|r| !r.tools().contains(&"StructuredOutput".to_owned())));
    let values = noted_result(&run);
    let values = values.as_array().unwrap();
    let recorded = result_value(&noted(&case, "result"));
    let recorded = recorded.as_array().unwrap();
    assert_eq!(values.len(), recorded.len());
    let invalid = "is not a valid JSON Schema";
    let unusable = "unusable JSON Schema";
    let root = "the root schema must declare type \"object\"";
    let facts: [&[&str]; 15] = [
        &[invalid],
        &[invalid],
        &[invalid],
        &[],
        &[],
        &[invalid, "data must be object,boolean"],
        &[unusable, root],
        &[
            invalid,
            "data/type must be equal to one of the allowed values",
        ],
        &[unusable, root],
        &[unusable, root],
        &[invalid, "data/properties must be object"],
        &[invalid, "data/required must be array"],
        &[unusable, root],
        &[
            unusable,
            "the root object requires \"b\"",
            "additionalProperties is false",
        ],
        &[
            unusable,
            "/properties/a",
            "minLength 5 greater than maxLength 2",
        ],
    ];
    for (at, (value, expected)) in values.iter().zip(recorded).enumerate() {
        if facts[at].is_empty() {
            assert_eq!(value, expected, "case {at}");
        } else {
            threw(expected);
            assert_facts(threw(value), &["agent({schema})"]);
            assert_facts(threw(value), facts[at]);
        }
    }
}

/// Each parallel agent has its own count of failed calls: four each before a valid one, eight
/// in all, and both give their object.
#[test]
fn parallel_agents_count_their_own_failed_calls() {
    let case = case("siblings");
    let run = replay(&case);
    assert_recorded(&case, &run);
    assert_eq!(noted_result(&run), result_value(&noted(&case, "result")));
    assert_eq!(run.agents().len(), 10);
    for task in ["Left sibling", "Right sibling"] {
        let own: Vec<Value> = (run.agents().iter())
            .filter(|request| request.task().starts_with(task))
            .map(|request| last_results(request))
            .collect();
        assert_eq!(own.len(), 5, "{task}");
        for results in &own[1..] {
            assert_eq!(
                results[0]["content"],
                "Output does not match required schema: /count: must be integer"
            );
        }
    }
}

/// An answer is checked against every keyword the comparator checks, in its words and order
/// (answers): each agent is told what the recording told its refused answer, and the script
/// reads the answer the recording took. A pattern that is no regular expression throws before
/// any request.
#[test]
fn an_answer_is_checked_against_every_keyword_as_recorded() {
    let answers = recorded()["answers"].as_array().unwrap().clone();
    // Each schema with an answer the recording refused and one it took.
    let taken = |schema: &Value| {
        let found = answers
            .iter()
            .find(|a| a["schema"] == *schema && a["error"].is_null());
        found.map(|a| a["answer"].clone())
    };
    let pairs: Vec<(Value, Value, Value, Value)> = answers
        .iter()
        .filter(|a| a["error"].is_string())
        .filter_map(|a| {
            let good = taken(&a["schema"])?;
            let schema = a["schema"].clone();
            Some((schema, a["answer"].clone(), a["error"].clone(), good))
        })
        .collect();
    assert!(pairs.len() >= 30, "{}", pairs.len());

    let mut script = "export const meta = { name: 'answers', description: 'Answers' };\n\
                      const out = [];\n\
                      try { await agent('Never.', { schema: { type: 'object', properties: \
                      { a: { type: 'string', pattern: '(' } } } }); }\n\
                      catch (error) { out.push(error.message); }\n"
        .to_owned();
    let mut agents = Vec::new();
    for (n, (schema, bad, _, good)) in pairs.iter().enumerate() {
        script.push_str(&format!(
            "out.push(await agent('Answer #{n}.', {{ schema: {schema} }}));\n"
        ));
        for (id, input) in [("bad", bad), ("good", good)] {
            let call = json!({"id": format!("toolu_{id}{n}"), "name": "StructuredOutput",
                "input": input});
            agents.push(agent_reply(
                &format!("Answer #{n}."),
                "",
                calls_script(&[call]),
            ));
        }
    }
    script.push_str("return out;\n");
    let mut case = case("invalid-valid");
    case["script"] = json!(script);
    let run = run_with(&case, agents);

    let values = noted_result(&run);
    assert_facts(
        values[0].as_str().unwrap(),
        &[
            "agent({schema})",
            "not a valid JSON Schema",
            "Invalid regular expression: missing )",
        ],
    );
    let requests = run.agents();
    assert_eq!(requests.len(), pairs.len() * 2);
    for (n, (schema, bad, error, good)) in pairs.iter().enumerate() {
        let told = last_results(requests[n * 2 + 1]);
        assert_eq!(told[0]["content"], *error, "{schema} {bad}");
        assert_eq!(values[n + 1], *good, "{schema}");
    }
}
