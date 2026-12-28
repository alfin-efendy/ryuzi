//! What the shell's Agent tool offers and starts: the fork type, a call that waits for its
//! sub-agent, isolation outside a repository, and a sub-agent whose Model needs consent (F12 R11,
//! R12 and R61). The recorded cases are those of
//! fixtures/background/agent-shell-offer-120x40.json.

use super::*;
use crate::domain::action::Outcome;
use serde_json::json;

const FORK_TASK: &str = "CHILD_ONE: do the task.";

/// The recorded case `name`.
fn case(name: &str) -> Value {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../../tests/fixtures/background/agent-shell-offer-120x40.json"
    ))
    .unwrap();
    let launches = fixture["launches"].as_array().unwrap();
    let case = launches.iter().find(|launch| launch["case"] == name);
    case.unwrap_or_else(|| panic!("no case {name}")).clone()
}

/// The switch the recorded case sets with CLAUDE_CODE_FORK_SUBAGENT.
fn fork(case: &Value) -> Fork {
    let set = &case["env"]["CLAUDE_CODE_FORK_SUBAGENT"];
    let set = set.as_str().map(str::to_owned);
    Switches::from_env(|name| set.clone().filter(|_| name == "RYUZI_FORK_SUBAGENT")).fork
}

/// The recorded result of the Agent call.
fn recorded_result(case: &Value) -> &Value {
    let mut results = case["results"].as_array().unwrap().iter();
    let result = results.find(|result| result["toolUseId"] == case["agentCall"]["id"]);
    result.expect("the call's result")
}

/// The recorded rows of the snapshot `label`.
pub(super) fn rows(case: &Value, label: &str) -> Vec<String> {
    let steps = case["steps"].as_array().unwrap();
    let step = steps.iter().find(|step| step["label"] == label).unwrap();
    let mut rows: Vec<(usize, String)> = (step["rows"].as_object().unwrap().iter())
        .map(|(at, row)| (at.parse().unwrap(), row.as_str().unwrap().to_owned()))
        .collect();
    rows.sort();
    rows.into_iter().map(|(_, row)| row).collect()
}

/// The recorded row of `label` that starts with `start`, which the shell shows too.
pub(super) fn assert_row(shell: &Shell<'_>, case: &Value, label: &str, start: &str) {
    let recorded = rows(case, label);
    let row = recorded.iter().find(|row| row.starts_with(start));
    let row = row.unwrap_or_else(|| panic!("{start:?} is in no recorded row: {recorded:#?}"));
    let screen = shell.screen();
    assert!(
        screen.contains(row),
        "{row:?} is in no row of {label}: {screen:#?}"
    );
}

/// A shell with the fork switch of `case`, whose main conversation answers 'HELLO_DONE', starts
/// the recorded sub-agent and answers 'LAUNCHED_DONE', all other requests get 'DONE', and the
/// sender of the first reply of the sub-agent or fork started with [`FORK_TASK`].
fn delegating<'a>(
    boot: &'a mut Boot,
    case: &Value,
) -> (Shell<'a>, ToolRecord, Sender<Vec<Content>>) {
    let call = &case["agentCall"];
    let mut turns = vec![text("HELLO_DONE"), queued(call), text("LAUNCHED_DONE")];
    turns.push(vec![]);
    turns.extend(vec![text("DONE"); 8]);
    let mut provider = anthropic().turns(turns);
    let release = provider.hold_prompt(FORK_TASK);
    let setup = Setup {
        switches: Switches {
            fork: fork(case),
            ..Switches::default()
        },
        ..Setup::default()
    };
    let (mut shell, record) = background_shell_from(boot, provider, setup);
    shell.prompt("Say hello.");
    (shell, record, release)
}

/// The Agent tool's description and input schema in `request`.
pub(super) fn offered(request: &Request) -> (String, Value) {
    let tool = request.tools.iter().find(|tool| tool.name == "Agent");
    let tool = tool.expect("the Agent tool");
    (
        tool.description.to_owned(),
        serde_json::from_str(tool.schema).unwrap(),
    )
}

/// What a message of the requests answers the call `id` with, and whether as an error.
pub(super) fn answer(requests: &[Request], id: &str) -> (String, bool) {
    let results = requests.iter().flat_map(|r| &r.messages);
    let results = results.filter_map(|message| match message {
        Message::UserBlocks(blocks) => Some(blocks),
        _ => None,
    });
    let result = results.flatten().find_map(|block| match block {
        Content::ToolResult(result) if result.tool_use_id == id => Some(result),
        _ => None,
    });
    let result = result.unwrap_or_else(|| panic!("no result of {id}: {requests:#?}"));
    (
        result.content.clone(),
        !matches!(result.outcome, Outcome::Ran(None | Some(false))),
    )
}

/// The recorded offer (R11): the fork type and no run_in_background while the variable is unset
/// or true, run_in_background and no fork while it is false, and neither beside a deny rule for
/// the fork type.
#[test]
fn the_agent_tool_offers_what_the_fork_variable_gives() {
    for name in ["offer-unset", "offer-true", "offer-false", "offer-denied"] {
        let case = case(name);
        let deny = (name == "offer-denied").then(|| Rule::parse("Agent(fork)").unwrap());
        let launch = permission::Launch {
            deny: deny.into_iter().collect(),
            ..Default::default()
        };
        let setup = Setup {
            policy: Policy::new(&launch, &[], true),
            switches: Switches {
                fork: fork(&case),
                ..Switches::default()
            },
            ..Setup::default()
        };
        let mut boot = Boot::default();
        let provider = anthropic().turns(vec![text("HELLO_DONE")]);
        let (mut shell, record) = background_shell_from(&mut boot, provider, setup);
        shell.prompt("Say hello.");
        let (description, schema) = offered(&record.provider.requests()[0]);
        let recorded = &case["offer"];
        let names = |schema: &Value| -> Vec<String> {
            let members = schema["properties"].as_object().unwrap();
            members.keys().cloned().collect()
        };
        assert_eq!(names(&schema), names(recorded), "{name}");
        for (member, about) in recorded["properties"].as_object().unwrap() {
            for key in ["type", "enum"] {
                let given = &schema["properties"][member][key];
                assert_eq!(given, &about[key], "{name}: {member}");
            }
        }
        for key in ["required", "additionalProperties"] {
            assert_eq!(schema[key], recorded[key], "{name}: {key}");
        }
        for (said, fact) in [
            (r#"subagent_type "fork""#, "namesFork"),
            (
                "Every sub-agent runs in the background",
                "saysSubAgentsRunInBackground",
            ),
            (
                "With run_in_background false the call waits",
                "saysRunInBackgroundFalseWaits",
            ),
        ] {
            assert_eq!(
                description.contains(said),
                recorded[fact],
                "{name}: {said:?} in {description}"
            );
        }
    }
}

/// A fork the Model starts (R11): it carries the conversation's request up to the call that
/// started it, with the same tools, Model and system prompt, then the call's result and the
/// directive. It runs in the background under its own name, and its end comes back as a
/// notification.
#[test]
fn a_fork_the_model_starts_carries_the_conversation_and_reports_back() {
    for name in ["fork-unset", "fork-true"] {
        let case = case(name);
        let mut boot = Boot::default();
        let (mut shell, record, release) = delegating(&mut boot, &case);
        shell.prompt("Delegate it.");
        shell.wait(|_| record.provider.requests().len() == 4);
        assert_row(&shell, &case, "launched", "● fork(");
        assert_row(&shell, &case, "launched", "  ⎿ \u{a0}Backgrounded agent");
        assert_row(
            &shell,
            &case,
            "launched",
            "✻ Waiting for 1 background agent",
        );
        let footer = |shell: &Shell<'_>| shell.screen()[39].clone();
        assert!(footer(&shell).starts_with("  ◯ fork  Side task"));

        // The fork's request and the conversation's next one arrive in either order.
        let directed =
            |request: &Request| format!("{:?}", request.messages.last()).contains(FORK_TASK);
        let requests = record.provider.requests();
        let (forks, own): (Vec<Request>, Vec<Request>) = requests.into_iter().partition(directed);
        let id = case["agentCall"]["id"].as_str().unwrap();
        let (launched, error) = answer(&own, id);
        let recorded = recorded_result(&case);
        assert_eq!(recorded["launched"], true);
        assert!(!error && launched.starts_with(recorded["firstWords"].as_str().unwrap()));
        let (asked, forked) = (&own[1], &forks[0]);
        assert!(forked.messages.starts_with(&asked.messages));
        assert_eq!(forked.messages.len(), asked.messages.len() + 2, "{name}");
        let Some(Message::AssistantBlocks(called)) = forked.messages.iter().nth_back(1) else {
            panic!("no call: {:#?}", forked.messages);
        };
        assert!(matches!(&called[..], [Content::ToolUse(call)] if call.id == id));
        let Some(Message::UserBlocks(told)) = forked.messages.last() else {
            panic!("no directive: {:#?}", forked.messages);
        };
        let [Content::ToolResult(result), Content::Text(directive)] = &told[..] else {
            panic!("{told:#?}");
        };
        assert_eq!(result.tool_use_id, id);
        assert!(directive.ends_with(&format!("Directive: {FORK_TASK}")));
        assert_eq!(forked.tools, asked.tools);
        assert_eq!(forked.model, asked.model);
        assert_eq!(forked.context.system, asked.context.system);

        release.send(text("CHILD_REPORT")).unwrap();
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
        let screen = shell.screen();
        let ended = |row: &String| row.starts_with("● Agent \"Side task\" finished");
        assert!(rows(&case, "ended").iter().any(ended) && screen.iter().any(ended));
        let requests = record.provider.requests();
        let Some(Message::User(notice)) = requests[4].messages.last() else {
            panic!("no notification: {:#?}", requests[4].messages);
        };
        for part in [
            format!("<tool-use-id>{id}</tool-use-id>"),
            "<status>completed</status>".to_owned(),
            "<result>CHILD_REPORT</result>".to_owned(),
        ] {
            let recorded = case["notices"][0]["text"].as_str().unwrap();
            assert!(recorded.contains(&part) && notice.contains(&part), "{part}");
        }
    }
}

/// With the variable false there is no fork type: the call is answered with the types there are,
/// and its row says so (R11).
#[test]
fn a_fork_with_the_variable_false_is_refused_under_its_row() {
    let case = case("fork-false");
    let mut boot = Boot::default();
    let (mut shell, record, _release) = delegating(&mut boot, &case);
    shell.prompt("Delegate it.");
    let (refused, error) = answer(
        &record.provider.requests(),
        case["agentCall"]["id"].as_str().unwrap(),
    );
    let words = "Agent type 'fork' not found. Available agents: ";
    let recorded = recorded_result(&case)["content"].as_str().unwrap();
    assert!(recorded.starts_with(words));
    assert!(error && refused.starts_with(words), "{refused}");
    assert_row(&shell, &case, "launched", "● fork(");
    let shown = |rows: &[String]| {
        let start = "  ⎿ \u{a0}Error: Agent type 'fork' not found. Available agents: ";
        rows.iter().any(|row| row.starts_with(start))
    };
    assert!(shown(&rows(&case, "launched")));
    assert!(shown(&shell.screen()), "{:#?}", shell.screen());
}

/// A fork with isolation remote is refused before anything starts, in the comparator's first
/// sentence.
#[test]
fn a_fork_with_isolation_remote_is_refused() {
    let case = case("fork-remote");
    let mut boot = Boot::default();
    let (mut shell, record, _release) = delegating(&mut boot, &case);
    shell.prompt("Delegate it.");
    let id = case["agentCall"]["id"].as_str().unwrap();
    let (refused, error) = answer(&record.provider.requests(), id);
    let recorded = recorded_result(&case)["content"].as_str().unwrap();
    let words = "Fork cannot use isolation: \"remote\" \u{2014} a remote session cannot inherit \
                 the conversation context.";
    assert!(recorded.starts_with(words));
    assert!(error && refused.starts_with(words), "{refused}");
    assert_eq!(shell.conversation.agent_count(), 0);
    let shown = "  ⎿ \u{a0}Error: Fork cannot use isolation: \"remote\"";
    assert!(shell.screen().iter().any(|row| row.starts_with(shown)));
}

/// Isolation worktree outside a git repository starts nothing and says so under the call's row
/// (R61), in Ryuzi's words: the comparator's name hooks that Ryuzi does not run.
#[test]
fn isolation_outside_a_repository_is_refused_under_its_row() {
    let case = case("worktree-nogit");
    let mut boot = Boot::default();
    let (mut shell, record, _release) = delegating(&mut boot, &case);
    shell.prompt("Delegate it.");
    let id = case["agentCall"]["id"].as_str().unwrap();
    let (refused, error) = answer(&record.provider.requests(), id);
    let words = "the working directory is not in a git repository";
    assert!(error && refused.contains(words), "{refused}");
    assert_eq!(shell.conversation.agent_count(), 0);
    let shown = |rows: &[String]| {
        let title = rows.iter().position(|row| row == "● Agent(Side task)");
        title.is_some_and(|at| rows[at + 1].starts_with("  ⎿ \u{a0}Error: "))
    };
    assert!(shown(&rows(&case, "launched")));
    assert!(shown(&shell.screen()), "{:#?}", shell.screen());
}

/// A fork starts no fork, and its call of another type starts that sub-agent in the background.
#[test]
fn a_fork_starts_no_fork_of_its_own() {
    let case = case("fork-nested");
    let results = case["results"].as_array().unwrap();
    let nested: Vec<&Value> = (results.iter())
        .filter(|result| result["conversation"] == "CHILD_ONE")
        .collect();
    let ids = [
        nested[0]["toolUseId"].as_str().unwrap(),
        nested[1]["toolUseId"].as_str().unwrap(),
    ];
    let mut boot = Boot::default();
    let (mut shell, record, release) = delegating(&mut boot, &case);
    shell.prompt("Delegate it.");
    let call = |id: &str, kind: &str| {
        let input = json!({"description": "Nested task", "prompt": format!("{kind}: go."),
            "subagent_type": kind});
        tool_call(id, "Agent", input)
    };
    let calls = vec![call(ids[0], "fork"), call(ids[1], "general-purpose")];
    release.send(calls).unwrap();
    let answered = |requests: &[Request]| {
        requests.iter().any(|request| {
            matches!(request.messages.last(), Some(Message::UserBlocks(blocks))
                if blocks.iter().any(|block| matches!(block, Content::ToolResult(result)
                    if result.tool_use_id == ids[1])))
        })
    };
    shell.wait(|s| !s.conversation.busy() && answered(&record.provider.requests()));
    let requests = record.provider.requests();
    let words = "Fork is not available inside a forked worker.";
    let (refused, error) = answer(&requests, ids[0]);
    assert!(nested[0]["content"].as_str().unwrap().starts_with(words));
    assert!(error && refused.starts_with(words), "{refused}");
    let (launched, error) = answer(&requests, ids[1]);
    let recorded = nested[1]["firstWords"].as_str().unwrap();
    assert!(!error && launched.starts_with(recorded), "{launched}");
    shell.wait(|s| s.conversation.agent_count() == 0 && !s.conversation.busy());
}

/// A call with run_in_background false waits for its sub-agent only while the variable is false
/// (R11): with it unset the sub-agent runs in the background all the same.
#[test]
fn a_call_waits_for_its_sub_agent_only_with_the_variable_false() {
    for (name, waits) in [
        ("foreground-unset", false),
        ("foreground-false-running", true),
    ] {
        let case = case(name);
        assert_eq!(case["agentCall"]["input"]["run_in_background"], false);
        let mut boot = Boot::default();
        let (mut shell, record, release) = delegating(&mut boot, &case);
        shell.enter("Delegate it.");
        let started = if waits { 3 } else { 4 };
        shell.wait(|s| {
            record.provider.requests().len() == started && s.conversation.busy() == waits
        });
        release.send(text("CHILD_REPORT")).unwrap();
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() > started);
        let requests = record.provider.requests();
        let id = case["agentCall"]["id"].as_str().unwrap();
        let (result, error) = answer(&requests, id);
        assert!(!error, "{result}");
        assert_eq!(result.contains("CHILD_REPORT"), waits, "{name}: {result}");
        let launched = result.starts_with("Async agent launched successfully.");
        assert_eq!(launched, !waits, "{name}: {result}");
        let recorded = recorded_result(&case);
        assert_eq!(recorded["launched"] == true, launched);
        assert_eq!(recorded["handBack"].is_array(), waits);
    }
}

/// A sub-agent whose Model another Provider serves is refused before it sends anything where the
/// shell asks nobody, in words of the shell, which is an interactive run (R12; ADR 0010, ADR 0100).
#[test]
fn a_sub_agents_model_that_needs_consent_is_refused_in_the_shells_words() {
    let call = json!({"id": "toolu_consent", "name": "Agent",
        "input": {"description": "Side task", "prompt": FORK_TASK}});
    let provider = anthropic().turns(vec![queued(&call), text("REFUSED_DONE")]);
    let other = openai().shared();
    let mut policy = Policy::default();
    policy.mode = Mode::DontAsk;
    let setup = Setup {
        policy,
        others: vec![other.clone()],
        defaults: Defaults {
            model: Some("openai::openai-other".into()),
            ..Defaults::default()
        },
        ..Setup::default()
    };
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell_from(&mut boot, provider, setup);
    shell.login_recording("openai");
    shell.prompt("Delegate it.");
    let (refused, error) = answer(&record.provider.requests(), "toolu_consent");
    assert!(error);
    assert_eq!(
        refused,
        "Sending this conversation to OpenAI (openai::openai-other) needs your confirmation, \
         which a sub-agent cannot ask for. Nothing was sent."
    );
    assert!(other.requests().is_empty());
    assert_eq!(shell.conversation.agent_count(), 0);
    let screen = shell.screen();
    let row = screen.iter().position(|row| row == "● Agent(Side task)");
    let row = row.unwrap_or_else(|| panic!("no row of the call: {screen:#?}"));
    let shown = "  ⎿ \u{a0}Error: Sending this conversation to OpenAI (openai::openai-other)";
    assert!(screen[row + 1].starts_with(shown), "{screen:#?}");
}
