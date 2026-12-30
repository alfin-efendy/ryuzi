//! The tool hooks of the shell's Turns: print mode's PreToolUse, PostToolUse and
//! PostToolUseFailure command hooks around each call
//! (fixtures/extensions/pretooluse-refusal-and-hooks-panel-120x40.json, launch hk-tty;
//! pretooluse-ask-with-allow-rule-120x40.json). The hooks are real commands, run in a scratch
//! folder; the calls run on the in-memory effects.

use super::*;
use crate::adapters::output::hooks::Commands;
use serde_json::{json, Value};

const BLOCK: &str = "echo PRE_BLOCK_GAMMA >&2; exit 2";
const SLEEP: &str = "echo started > started; sleep 3; echo survived > survived";
const INTERRUPTED: &str = "  ⎿ \u{a0}Interrupted · What should Ryuzi do instead?";

fn hooks_for(event: &str, matcher: &str, command: &str) -> Value {
    json!({"hooks":{event:[{"matcher":matcher,"hooks":[{"type":"command","command":command}]}]}})
}

fn pre(command: &str) -> Value {
    hooks_for("PreToolUse", "Bash", command)
}

/// A PreToolUse command that answers `decision` with `reason`, and with `input` as the call's
/// changed input when there is one.
fn deciding(decision: &str, reason: &str, input: Option<Value>) -> String {
    let mut output = json!({"hookEventName":"PreToolUse","permissionDecision":decision,
        "permissionDecisionReason":reason});
    if let Some(input) = input {
        output["updatedInput"] = input;
    }
    format!("printf '%s' '{}'", json!({"hookSpecificOutput":output}))
}

fn allowing(rule: &str) -> Policy {
    let launch = permission::Launch {
        allow: vec![Rule::parse(rule).unwrap()],
        ..permission::Launch::default()
    };
    Policy::new(&launch, &[], true)
}

/// An interactive tool shell whose Turns run `commands` in the folder of `scratch`.
fn shell_with<'a>(
    boot: &'a mut Boot,
    scratch: &Scratch,
    commands: Commands,
    turns: Vec<Vec<Content>>,
    policy: Policy,
) -> (Shell<'a>, ToolRecord) {
    let provider = anthropic().turns(turns).shared();
    let places = Places {
        working: vec![PathBuf::from(r"D:\p\ws")],
        home: None,
    };
    let (mut shell, record) =
        tool_shell_with(boot, provider, policy, None, places, Vec::new(), true);
    shell.conversation.hooks = Some(ToolHooks::new(
        commands,
        scratch.0.clone(),
        scratch.0.clone(),
        "session",
    ));
    (shell, record)
}

/// As [`shell_with`], with the command hooks of `settings`.
fn hook_shell<'a>(
    boot: &'a mut Boot,
    scratch: &Scratch,
    settings: &Value,
    turns: Vec<Vec<Content>>,
    policy: Policy,
) -> (Shell<'a>, ToolRecord) {
    let commands = Commands::shell_from_settings(settings);
    shell_with(boot, scratch, commands, turns, policy)
}

fn journal_at(shell: &mut Shell<'_>, path: &Path) {
    let writer = Writer::create(path.to_path_buf(), Path::new(r"D:\p\ws"), Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
}

/// The result the second request carries for the Turn's only call.
fn only_result(record: &ToolRecord) -> ToolResult {
    let requests = record.provider.requests();
    match requests[1].messages.last() {
        Some(Message::UserBlocks(blocks)) => match &blocks[0] {
            Content::ToolResult(result) => result.clone(),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
}

/// Launch hk-tty, rows 6 to 13: a hook's exit 2 refuses the call, which leaves the rows of a
/// denied call and the hook's words without its command; the Provider gets the whole text as an
/// error and the Turn goes on to its reply.
#[test]
fn a_blocking_hook_refuses_the_call_and_the_turn_goes_on() {
    let scratch = Scratch::new("shell-hook-block");
    let journal = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let call = bash_call("toolu_bash_1", "echo one", "Echo one");
    let turns = vec![vec![call.clone()], text("TTY_DONE")];
    let (mut shell, record) = hook_shell(
        &mut boot,
        &scratch,
        &pre(BLOCK),
        turns,
        allowing("Bash(echo *)"),
    );
    journal_at(&mut shell, &journal);
    shell.prompt("Run the echo command.");
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Run the echo command.");
    assert_eq!(
        screen[8..=13],
        [
            "  Did not run 1 call",
            "  ⎿ \u{a0}$ echo one",
            "  ⎿ \u{a0}Not run · permission denied",
            "     │ Reason: PreToolUse:Bash hook error: PRE_BLOCK_GAMMA",
            "",
            "● TTY_DONE",
        ]
    );
    assert!(record.ran().is_empty());
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    let refusal = format!("PreToolUse:Bash hook error: [{BLOCK}]: PRE_BLOCK_GAMMA\n");
    assert_eq!(
        requests[1].messages[1..],
        [
            Message::AssistantBlocks(vec![call]),
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run(
                "toolu_bash_1",
                refusal
            ))]),
        ]
    );
    drop(shell);
    // fixtures/extensions/user-tool-hook-inputs-and-matchers-print.json, hk-pre-block: the
    // journal's copy of the result names the hook as what refused the call.
    let saved = std::fs::read_to_string(journal).unwrap();
    let result = saved
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|entry| entry.get("toolDenialKind").is_some())
        .expect("the refused call's result");
    assert_eq!(result["toolDenialKind"], "permission-rule");
    assert_eq!(
        result["permissionDecision"],
        json!({"decision":"reject","source":"hook","reasonType":"hook",
            "reasonCode":"hook:PreToolUse"})
    );
}

/// A hook's JSON deny refuses the call with its reason, which names no command.
#[test]
fn a_json_deny_refuses_the_call_with_its_reason() {
    let scratch = Scratch::new("shell-hook-deny");
    let mut boot = Boot::default();
    let turns = vec![
        vec![bash_call("toolu_bash_1", "echo one", "Echo one")],
        text("Done."),
    ];
    let settings = pre(&deciding("deny", "R1", None));
    let policy = allowing("Bash(echo *)");
    let (mut shell, record) = hook_shell(&mut boot, &scratch, &settings, turns, policy);
    shell.prompt("Run the echo command.");
    assert_eq!(
        shell.screen()[10..=11],
        [
            "  ⎿ \u{a0}Not run · permission denied",
            "     │ Reason: PreToolUse:Bash hook error: R1",
        ]
    );
    assert!(record.ran().is_empty());
    assert_eq!(
        only_result(&record),
        ToolResult::not_run("toolu_bash_1", "PreToolUse:Bash hook error: R1")
    );
}

/// Each call of a reply has its own hook run: the blocked one is refused, the next one runs.
#[test]
fn a_block_of_one_call_leaves_the_next_call_to_run() {
    let scratch = Scratch::new("shell-hook-two-calls");
    let mut boot = Boot::default();
    let command = "grep -q 'echo one' && { echo NO >&2; exit 2; }; exit 0";
    let turns = vec![
        vec![
            bash_call("toolu_one", "echo one", "Echo one"),
            bash_call("toolu_two", "echo two", "Echo two"),
        ],
        text("Done."),
    ];
    let (mut shell, record) =
        hook_shell(&mut boot, &scratch, &pre(command), turns, allowing("Bash"));
    shell.prompt("Run both.");
    assert_eq!(record.ran(), ["echo two"]);
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[1].messages.last(),
        Some(&Message::UserBlocks(vec![
            Content::ToolResult(ToolResult::not_run(
                "toolu_one",
                format!("PreToolUse:Bash hook error: [{command}]: NO\n")
            )),
            Content::ToolResult(ToolResult::ran(
                "toolu_two",
                "(Bash completed with no output)",
                Some(false)
            )),
        ]))
    );
    let screen = shell.screen();
    assert!(
        screen.contains(&"     │ Reason: PreToolUse:Bash hook error: NO".to_owned()),
        "{screen:#?}"
    );
}

/// A hook whose matcher names another tool does not run, and the call is judged as ever.
#[test]
fn a_hook_for_another_tool_does_not_run() {
    let scratch = Scratch::new("shell-hook-no-match");
    let mut boot = Boot::default();
    let turns = vec![
        vec![bash_call("toolu_bash_1", "echo one", "Echo one")],
        text("Done."),
    ];
    let settings = hooks_for("PreToolUse", "Write", "echo ran > marker; exit 2");
    let (mut shell, record) = hook_shell(&mut boot, &scratch, &settings, turns, allowing("Bash"));
    shell.prompt("Run the echo command.");
    assert_eq!(record.ran(), ["echo one"]);
    assert!(!scratch.0.join("marker").exists());
    assert_eq!(record.provider.requests().len(), 2);
}

/// A hook's allow runs a call the user would have been asked about, with the input the hook
/// gave when it gave one; an input that is no object refuses the call as invalid.
#[test]
fn an_allow_runs_the_call_unasked_with_the_input_it_gives() {
    let other = json!({"command":"mkdir other","description":"Create other"});
    for (label, input, expected) in [
        ("plain", None, Some("mkdir marker")),
        ("changed", Some(other), Some("mkdir other")),
        ("invalid", Some(json!(7)), None),
    ] {
        let scratch = Scratch::new(&format!("shell-hook-allow-{label}"));
        let mut boot = Boot::default();
        let turns = vec![
            vec![bash_call(
                "toolu_bash_1",
                "mkdir marker",
                "Create a marker directory",
            )],
            text("Done."),
        ];
        let settings = pre(&deciding("allow", "fine", input));
        let (mut shell, record) =
            hook_shell(&mut boot, &scratch, &settings, turns, Policy::default());
        shell.enter("Create the marker directory.");
        shell.wait(|shell| shell.conversation.panel(WIDTH).is_some() || !shell.conversation.busy());
        assert!(shell.conversation.panel(WIDTH).is_none(), "{label}");
        assert_eq!(record.ran(), expected.into_iter().collect::<Vec<_>>());
        assert_eq!(record.provider.requests().len(), 2, "{label}");
        if expected.is_none() {
            let invalid = "<tool_use_error>InputValidationError: Bash failed due to missing or \
                           invalid input</tool_use_error>";
            assert_eq!(
                only_result(&record),
                ToolResult::not_run("toolu_bash_1", invalid)
            );
        }
    }
}

/// Plan mode keeps its own decision: a hook's allow changes nothing there.
#[test]
fn an_allow_in_plan_mode_leaves_the_decision_to_plan_mode() {
    let outcome = |label: &str, settings: Value| {
        let scratch = Scratch::new(label);
        let mut boot = Boot::default();
        let turns = vec![
            vec![bash_call(
                "toolu_bash_1",
                "mkdir marker",
                "Create a marker directory",
            )],
            text("Done."),
        ];
        let mut policy = Policy::default();
        policy.mode = Mode::Plan;
        let (mut shell, record) = hook_shell(&mut boot, &scratch, &settings, turns, policy);
        shell.enter("Create the marker directory.");
        shell.wait(|shell| shell.conversation.panel(WIDTH).is_some() || !shell.conversation.busy());
        let asked = shell.conversation.panel(WIDTH);
        if asked.is_some() {
            shell.key(Key::Esc);
            shell.wait(|shell| !shell.conversation.busy());
        }
        (asked, record.ran(), record.provider.requests().len())
    };
    let allowed = outcome(
        "shell-hook-plan-allow",
        pre(&deciding("allow", "fine", None)),
    );
    assert!(allowed.1.is_empty());
    assert_eq!(allowed, outcome("shell-hook-plan-plain", json!({})));
}

const ASK_PROMPT: &str = "Run the mkdir command.";

fn mkdir_probe(id: &str) -> Content {
    bash_call(id, "mkdir probe-dir-2", "Create probe-dir-2")
}

/// The prompt a hook's ask opens for `mkdir probe-dir-2`, from its rule to its hint: the Bash
/// prompt with Yes and No only, Yes focused
/// (fixtures/extensions/pretooluse-ask-with-allow-rule-120x40.json, without its rows 31 to 33).
fn ask_rows() -> Vec<String> {
    let mut rows = vec![
        "─".repeat(WIDTH),
        " Bash command".to_owned(),
        " Create probe-dir-2".to_owned(),
        String::new(),
        "╌".repeat(WIDTH),
        " mkdir probe-dir-2".to_owned(),
        "╌".repeat(WIDTH),
        String::new(),
    ];
    rows.extend(
        [
            " Do you want to proceed?",
            " ❯ 1. Yes",
            "   2. No",
            "",
            " Esc to cancel · Tab to amend",
        ]
        .map(String::from),
    );
    rows
}

/// A shell whose hook asks about every Bash call, under `policy`, with one mkdir call per
/// prompt for two prompts.
fn asking_shell<'a>(
    boot: &'a mut Boot,
    scratch: &Scratch,
    policy: Policy,
) -> (Shell<'a>, ToolRecord) {
    let turns = vec![
        vec![mkdir_probe("toolu_ask_1")],
        text("ASK_DONE"),
        vec![mkdir_probe("toolu_ask_2")],
        text("ASK_DONE"),
    ];
    let settings = pre(&deciding("ask", "ASK_REASON_ONE", None));
    hook_shell(boot, scratch, &settings, turns, policy)
}

/// A hook's ask opens the question over an allow rule, and Esc on it runs nothing and sends
/// nothing.
#[test]
fn a_hooks_ask_opens_the_question_over_an_allow_rule() {
    let scratch = Scratch::new("shell-hook-ask-esc");
    let mut boot = Boot::default();
    let (mut shell, record) = asking_shell(&mut boot, &scratch, allowing("Bash(mkdir *)"));
    shell.enter(ASK_PROMPT);
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    let screen = shell.screen();
    assert_eq!(screen[6], format!("❯ {ASK_PROMPT}"));
    assert_eq!(screen[27..], ask_rows());
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(
        shell.screen()[8..=10],
        [
            "  Did not run 1 call",
            "  ⎿ \u{a0}$ mkdir probe-dir-2",
            INTERRUPTED
        ]
    );
    assert!(record.ran().is_empty());
    assert_eq!(record.provider.requests().len(), 1);
}

/// Yes runs this one call: no rule is saved, and the next call is asked about again. No leaves
/// the call not run.
#[test]
fn yes_on_a_hooks_ask_runs_one_call_and_no_runs_none() {
    let scratch = Scratch::new("shell-hook-ask-yes");
    let mut boot = Boot::default();
    let (mut shell, record) = asking_shell(&mut boot, &scratch, allowing("Bash(mkdir *)"));
    shell.enter(ASK_PROMPT);
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.ran(), ["mkdir probe-dir-2"]);
    assert_eq!(record.provider.requests().len(), 2);
    assert!(record.rules().is_empty());

    shell.enter("Again.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    assert_eq!(shell.screen()[27..], ask_rows());
    shell.key(Key::Char('2'));
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.ran(), ["mkdir probe-dir-2"]);
    assert_eq!(record.provider.requests().len(), 3);
    assert!(record.rules().is_empty());
}

/// A deny rule and dontAsk refuse the call a hook asks about, with no question.
#[test]
fn a_deny_rule_and_dont_ask_refuse_before_a_hooks_ask() {
    let denying = {
        let launch = permission::Launch {
            deny: vec![Rule::parse("Bash(mkdir *)").unwrap()],
            ..permission::Launch::default()
        };
        Policy::new(&launch, &[], true)
    };
    let mut dont_ask = allowing("Bash(mkdir *)");
    dont_ask.mode = Mode::DontAsk;
    for (label, policy) in [("deny", denying), ("dont-ask", dont_ask)] {
        let scratch = Scratch::new(&format!("shell-hook-ask-{label}"));
        let mut boot = Boot::default();
        let (mut shell, record) = asking_shell(&mut boot, &scratch, policy);
        shell.enter(ASK_PROMPT);
        shell.wait(|shell| shell.conversation.panel(WIDTH).is_some() || !shell.conversation.busy());
        assert!(shell.conversation.panel(WIDTH).is_none(), "{label}");
        assert!(record.ran().is_empty(), "{label}");
        assert_eq!(record.provider.requests().len(), 2, "{label}");
        let result = only_result(&record);
        assert_eq!(result.outcome, ToolResult::not_run("", "").outcome);
        assert!(!result.content.contains("ASK_REASON_ONE"), "{label}");
    }
}

/// A mode change while the question waits does not lose the hook's ask: the call is judged
/// again with it, and still runs only after Yes.
#[test]
fn a_hooks_ask_outlasts_a_mode_change() {
    let scratch = Scratch::new("shell-hook-ask-mode");
    let mut boot = Boot::default();
    let (mut shell, record) = asking_shell(&mut boot, &scratch, allowing("Bash(mkdir *)"));
    let steps = shell.conversation.hold_steps();
    shell.enter(ASK_PROMPT);
    // The question is on its way and not yet taken: the cycle makes it stale.
    let question = at_step(&steps, ToolStep::Question);
    drop(steps);
    shell.key(Key::BackTab);
    assert_eq!(shell.conversation.mode(), Mode::AcceptEdits);
    question.send(()).unwrap();
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    assert!(record.ran().is_empty());
    assert_eq!(shell.screen()[27..], ask_rows());
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.ran(), ["mkdir probe-dir-2"]);
}

/// A PostToolUse hook's context follows the call's result to the Provider and into the journal.
#[test]
fn post_tool_context_follows_the_results() {
    let scratch = Scratch::new("shell-hook-post-context");
    let journal = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let turns = vec![
        vec![bash_call("toolu_bash_1", "echo one", "Echo one")],
        text("Done."),
    ];
    let output =
        json!({"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":"CTX1"}});
    let settings = hooks_for("PostToolUse", "Bash", &format!("printf '%s' '{output}'"));
    let (mut shell, record) = hook_shell(&mut boot, &scratch, &settings, turns, allowing("Bash"));
    journal_at(&mut shell, &journal);
    shell.prompt("Run the echo command.");
    assert_eq!(record.ran(), ["echo one"]);
    let note = "PostToolUse:Bash hook additional context: CTX1";
    let requests = record.provider.requests();
    let sent = &requests[1].messages;
    assert_eq!(sent.last(), Some(&Message::System(note.into())));
    assert!(matches!(sent[sent.len() - 2], Message::UserBlocks(_)));
    // The context draws no row and leaves no notice.
    let screen = shell.screen();
    assert!(
        !screen.iter().any(|row| row.contains("CTX1")),
        "{screen:#?}"
    );
    assert!(notices(&shell).is_empty());
    drop(shell);
    assert!(std::fs::read_to_string(journal).unwrap().contains(note));
}

/// A call that fails runs the PostToolUseFailure hooks, not the PostToolUse ones.
#[test]
fn a_failed_call_runs_the_failure_hooks() {
    let scratch = Scratch::new("shell-hook-post-failure");
    let mut boot = Boot::default();
    let turns = vec![
        vec![bash_call("toolu_bash_1", "echo one; exit 3", "Fail")],
        text("Done."),
    ];
    let mut settings = hooks_for("PostToolUseFailure", "Bash", "cat > failure.json");
    settings["hooks"]["PostToolUse"] =
        hooks_for("PostToolUse", "Bash", "echo ran > success")["hooks"]["PostToolUse"].clone();
    let (mut shell, record) = hook_shell(&mut boot, &scratch, &settings, turns, allowing("Bash"));
    shell.prompt("Run it.");
    assert_eq!(record.ran(), ["echo one; exit 3"]);
    let stdin = std::fs::read_to_string(scratch.0.join("failure.json")).unwrap();
    let stdin: Value = serde_json::from_str(&stdin).unwrap();
    assert_eq!(stdin["hook_event_name"], "PostToolUseFailure");
    assert_eq!(stdin["tool_use_id"], "toolu_bash_1");
    assert!(!scratch.0.join("success").exists());
}

/// A hook reads print mode's input with the shell's Session in it: every call of a Turn has
/// the Turn's prompt ID, the next Turn a new one.
#[test]
fn hook_input_names_the_session_and_one_prompt_id_per_turn() {
    let scratch = Scratch::new("shell-hook-stdin");
    let mut boot = Boot::default();
    let turns = vec![
        vec![bash_call("toolu_a", "echo a", "Echo a")],
        vec![bash_call("toolu_b", "echo b", "Echo b")],
        text("Done."),
        vec![bash_call("toolu_c", "echo c", "Echo c")],
        text("Done."),
    ];
    let settings = pre("cat >> stdin.log; echo >> stdin.log");
    let (mut shell, record) = hook_shell(&mut boot, &scratch, &settings, turns, allowing("Bash"));
    shell.prompt("First.");
    shell.prompt("Second.");
    assert_eq!(record.ran(), ["echo a", "echo b", "echo c"]);
    let log = std::fs::read_to_string(scratch.0.join("stdin.log")).unwrap();
    let runs: Vec<Value> = log
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(runs.len(), 3);
    let prompt_id = |run: &Value| run["prompt_id"].as_str().unwrap().to_owned();
    let transcript = crate::adapters::output::journal::path(&scratch.0, &scratch.0, "session");
    assert_eq!(
        runs[0].to_string(),
        json!({
            "session_id":"session", "transcript_path":transcript, "cwd":scratch.0,
            "prompt_id":prompt_id(&runs[0]), "permission_mode":"default",
            "effort":{"level":"medium"}, "hook_event_name":"PreToolUse", "tool_name":"Bash",
            "tool_input":{"command":"echo a","description":"Echo a"}, "tool_use_id":"toolu_a"
        })
        .to_string()
    );
    assert!(sessions::is_uuid(&prompt_id(&runs[0])));
    assert_eq!(prompt_id(&runs[0]), prompt_id(&runs[1]));
    assert_ne!(prompt_id(&runs[0]), prompt_id(&runs[2]));
    assert!(sessions::is_uuid(&prompt_id(&runs[2])));
}

/// Waits until the hook under way has written its `started` file.
fn hook_started(shell: &mut Shell<'_>, scratch: &Scratch) {
    let started = scratch.0.join("started");
    shell.wait(|_| started.exists());
}

/// What a stopped hook must leave: its process tree ended, so the rest of its command never
/// ran.
fn assert_tree_ended(scratch: &Scratch) {
    thread::sleep(Duration::from_millis(3300));
    assert!(!scratch.0.join("survived").exists());
}

fn sleeping_shell<'a>(
    boot: &'a mut Boot,
    scratch: &Scratch,
    event: &str,
) -> (Shell<'a>, ToolRecord) {
    let turns = vec![
        vec![bash_call("toolu_bash_1", "echo one", "Echo one")],
        text("Next done."),
    ];
    let settings = hooks_for(event, "Bash", SLEEP);
    hook_shell(boot, scratch, &settings, turns, allowing("Bash"))
}

/// Esc while a PreToolUse hook runs ends the hook's processes at once; its call does not run
/// and nothing more is sent.
#[test]
fn esc_stops_a_running_pre_tool_hook_and_its_call() {
    let scratch = Scratch::new("shell-hook-esc-pre");
    let mut boot = Boot::default();
    let (mut shell, record) = sleeping_shell(&mut boot, &scratch, "PreToolUse");
    shell.enter("Run the echo command.");
    hook_started(&mut shell, &scratch);
    let pressed = Instant::now();
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(pressed.elapsed() < Duration::from_secs(2));
    assert!(record.ran().is_empty());
    assert_eq!(record.provider.requests().len(), 1);
    assert_eq!(shell.screen()[8..=10], no_result_rows("echo one"));
    assert_tree_ended(&scratch);
    // The stopped call is answered as one the user rejected.
    shell.prompt("Next.");
    let requests = record.provider.requests();
    let rejected = ToolResult::not_run("toolu_bash_1", crate::application::tools::REJECTED);
    assert!(
        requests[1].messages.iter().any(|message| matches!(
            message,
            Message::UserBlocks(blocks) if blocks.contains(&Content::ToolResult(rejected.clone()))
        )),
        "{:?}",
        requests[1].messages
    );
}

/// A prompt sent now replaces the Turn: the hook under way ends at once and its call does not
/// run.
#[test]
fn a_replaced_turn_stops_its_running_pre_tool_hook() {
    let scratch = Scratch::new("shell-hook-replaced");
    let mut boot = Boot::default();
    let (mut shell, record) = sleeping_shell(&mut boot, &scratch, "PreToolUse");
    shell.enter("Run the echo command.");
    hook_started(&mut shell, &scratch);
    shell.enter("Next.");
    let pressed = Instant::now();
    shell.key(Key::SendNow);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(pressed.elapsed() < Duration::from_secs(2));
    assert!(record.ran().is_empty());
    assert_eq!(record.provider.requests().len(), 2);
    let screen = shell.screen();
    assert!(screen.contains(&"● Next done.".to_owned()), "{screen:#?}");
    assert_tree_ended(&scratch);
}

/// Esc while a PostToolUse hook runs ends the hook at once; the call it follows has run and
/// keeps its result.
#[test]
fn esc_stops_a_running_post_tool_hook() {
    let scratch = Scratch::new("shell-hook-esc-post");
    let mut boot = Boot::default();
    let (mut shell, record) = sleeping_shell(&mut boot, &scratch, "PostToolUse");
    shell.enter("Run the echo command.");
    hook_started(&mut shell, &scratch);
    let pressed = Instant::now();
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(pressed.elapsed() < Duration::from_secs(2));
    assert_eq!(record.ran(), ["echo one"]);
    assert_eq!(record.provider.requests().len(), 1);
    assert_tree_ended(&scratch);
    // The result the call recorded stays: the next request carries it, not a rejection.
    shell.prompt("Next.");
    let requests = record.provider.requests();
    let ran = ToolResult::ran(
        "toolu_bash_1",
        "(Bash completed with no output)",
        Some(false),
    );
    let results: Vec<&Content> = requests[1]
        .messages
        .iter()
        .filter_map(|message| match message {
            Message::UserBlocks(blocks) => Some(blocks),
            _ => None,
        })
        .flatten()
        .filter(|block| matches!(block, Content::ToolResult(_)))
        .collect();
    assert_eq!(results, [&Content::ToolResult(ran)]);
}

fn notices(shell: &Shell<'_>) -> Vec<String> {
    shell
        .transcript
        .iter()
        .filter_map(|entry| match entry {
            Entry::Notice(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// What keeps a configured hook from running is told once, as a notice, and the calls run.
#[test]
fn a_hook_that_cannot_run_is_told_once() {
    let unmatched = "A PreToolUse hook was not run: Ryuzi cannot test its matcher \"7\" (it is \
                     not a string, or it uses look-around or a back-reference).";
    let mut odd = pre("exit 2");
    odd["hooks"]["PreToolUse"][0]["matcher"] = json!(7);
    for (label, commands, expected) in [
        (
            "no-shell",
            Commands::shell_from_settings(&pre("exit 2")).without_shell_program(),
            "Hooks were not run: Git Bash was not found.",
        ),
        ("matcher", Commands::shell_from_settings(&odd), unmatched),
    ] {
        let scratch = Scratch::new(&format!("shell-hook-notice-{label}"));
        let mut boot = Boot::default();
        let turns = vec![
            vec![bash_call("toolu_a", "echo a", "Echo a")],
            text("Done."),
            vec![bash_call("toolu_b", "echo b", "Echo b")],
            text("Done."),
            vec![bash_call("toolu_c", "echo c", "Echo c")],
            text("Done."),
            vec![bash_call("toolu_d", "echo d", "Echo d")],
            text("Done."),
        ];
        let (mut shell, record) =
            shell_with(&mut boot, &scratch, commands, turns, allowing("Bash"));
        shell.prompt("First.");
        shell.prompt("Second.");
        assert_eq!(record.ran(), ["echo a", "echo b"], "{label}");
        assert_eq!(notices(&shell), [expected], "{label}");
        // Another Session, as /clear and a resume start one with an empty transcript, is told
        // again, once: its configured hooks still do not run.
        shell.conversation.set_session_id("another-session");
        shell.transcript.clear();
        shell.prompt("Third.");
        shell.prompt("Fourth.");
        assert_eq!(record.ran().len(), 4, "{label}");
        assert_eq!(notices(&shell), [expected], "{label}");
    }
}

/// The rows from the question of a prompt that offers Yes and No only, Yes focused.
const YES_OR_NO: [&str; 3] = [" Do you want to proceed?", " ❯ 1. Yes", "   2. No"];

/// A hook's ask about a Glob or a Grep inside the Workspace, which would run unasked, opens the
/// question about the read with Yes and No only: Yes runs the search, No does not.
#[test]
fn a_hooks_ask_about_a_search_opens_the_read_question() {
    for (tool, pattern, answer, sent) in [
        ("Glob", "**/*.txt", Key::Enter, 2),
        ("Grep", "needle", Key::Char('2'), 1),
    ] {
        let scratch = Scratch::new(&format!("shell-hook-ask-{tool}"));
        let mut boot = Boot::default();
        let turns = vec![
            vec![search_call("toolu_search", tool, pattern, None)],
            text("Done."),
        ];
        let ask = deciding("ask", "ASK_REASON_ONE", None);
        let settings = hooks_for("PreToolUse", "Glob|Grep", &ask);
        let (mut shell, record) =
            hook_shell(&mut boot, &scratch, &settings, turns, Policy::default());
        shell.enter("Search inside.");
        shell.wait(|shell| shell.conversation.panel(WIDTH).is_some() || !shell.conversation.busy());
        let panel = shell.conversation.panel(WIDTH).unwrap_or_default();
        let search = format!(" │ Search(pattern: \"{pattern}\")");
        assert!(
            panel.contains(&" Read file".to_owned()),
            "{tool}: {panel:#?}"
        );
        assert!(panel.contains(&search), "{tool}: {panel:#?}");
        assert!(
            panel.windows(3).any(|rows| rows == YES_OR_NO),
            "{tool}: {panel:#?}"
        );
        assert_eq!(record.provider.requests().len(), 1, "{tool}");
        shell.key(answer);
        shell.wait(|shell| !shell.conversation.busy());
        assert_eq!(record.provider.requests().len(), sent, "{tool}");
        if sent == 2 {
            let result = only_result(&record);
            assert_ne!(result.outcome, ToolResult::not_run("", "").outcome);
            assert!(!result.content.contains("ASK_REASON_ONE"), "{result:?}");
        }
        assert!(record.rules().is_empty(), "{tool}");
    }
}

/// A hook's ask about a ToolSearch call opens that tool's question with Yes and No only, and
/// without the rows of a rule: the rule that formed it is the hook's for this one call.
#[test]
fn a_hooks_ask_about_a_tool_search_shows_no_rule() {
    let scratch = Scratch::new("shell-hook-ask-tool-search");
    let mut boot = Boot::default();
    let find = tool_call(
        "toolu_find",
        "ToolSearch",
        json!({"query":"select:NotebookEdit"}),
    );
    let turns = vec![vec![find], text("Done.")];
    let ask = deciding("ask", "ASK_REASON_ONE", None);
    let settings = hooks_for("PreToolUse", "ToolSearch", &ask);
    let (mut shell, record) = hook_shell(&mut boot, &scratch, &settings, turns, Policy::default());
    shell.enter("Find notebooks.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some() || !shell.conversation.busy());
    let panel = shell.conversation.panel(WIDTH).unwrap_or_default();
    let mut end = vec!["╌".repeat(WIDTH), String::new()];
    end.extend(YES_OR_NO.map(String::from));
    assert!(
        panel.windows(end.len()).any(|rows| rows == end),
        "{panel:#?}"
    );
    assert!(
        !panel
            .iter()
            .any(|row| row.contains("says to ask") || row.contains("/permissions")),
        "{panel:#?}"
    );
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.provider.requests().len(), 2);
    let result = only_result(&record);
    assert_ne!(result.outcome, ToolResult::not_run("", "").outcome);
    assert!(record.rules().is_empty());
}

/// A hook's block leaves the rows of a denied call and the hook's reason under every tool,
/// also under one whose other refusals are drawn by rows of its own or by none.
#[test]
fn a_block_of_another_tool_leaves_the_denied_rows_and_the_reason() {
    let question = json!({"questions":[{"question":"Which one?","header":"Pick",
        "multiSelect":false,"options":[{"label":"A","description":"a"},
        {"label":"B","description":"b"}]}]});
    for (tool, input) in [
        ("ToolSearch", json!({"query":"select:NotebookEdit"})),
        ("AskUserQuestion", question),
        ("ExitPlanMode", json!({"plan":"1. Do it."})),
    ] {
        let scratch = Scratch::new(&format!("shell-hook-block-{tool}"));
        let mut boot = Boot::default();
        let turns = vec![vec![tool_call("toolu_1", tool, input)], text("TTY_DONE")];
        let settings = hooks_for("PreToolUse", tool, BLOCK);
        let (mut shell, record) =
            hook_shell(&mut boot, &scratch, &settings, turns, Policy::default());
        shell.prompt("Go on.");
        let screen = shell.screen();
        let rows = [
            "  Did not run 1 call".to_owned(),
            "  ⎿ \u{a0}Not run · permission denied".to_owned(),
            format!("     │ Reason: PreToolUse:{tool} hook error: PRE_BLOCK_GAMMA"),
        ];
        assert!(
            screen.windows(3).any(|drawn| drawn == rows),
            "{tool}: {screen:#?}"
        );
        assert!(
            !screen.iter().any(|row| row.contains("Error: ")),
            "{tool}: {screen:#?}"
        );
        assert!(
            screen.contains(&"● TTY_DONE".to_owned()),
            "{tool}: {screen:#?}"
        );
        let refusal = format!("PreToolUse:{tool} hook error: [{BLOCK}]: PRE_BLOCK_GAMMA\n");
        assert_eq!(
            only_result(&record),
            ToolResult::not_run("toolu_1", refusal),
            "{tool}"
        );
    }
}

/// No with words on a hook's ask refuses the call with them, as on every permission prompt:
/// nothing runs, the words go to the Model and the Turn goes on.
#[test]
fn no_with_words_on_a_hooks_ask_refuses_the_call_with_them() {
    let scratch = Scratch::new("shell-hook-ask-no-words");
    let mut boot = Boot::default();
    let (mut shell, record) = asking_shell(&mut boot, &scratch, allowing("Bash(mkdir *)"));
    shell.enter(ASK_PROMPT);
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Down);
    shell.key(Key::Tab);
    type_text(&mut shell, "Use another name.");
    assert_eq!(shell.screen()[37], " ❯ 2. No, Use another name.");
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(record.ran().is_empty());
    assert!(record.rules().is_empty());
    assert_eq!(record.provider.requests().len(), 2);
    let said = "The user doesn't want to proceed with this tool use. The tool use was rejected \
                (eg. if it was a file edit, the new_string was NOT written to the file). To tell \
                you how to proceed, the user said:\nUse another name.";
    assert_eq!(
        only_result(&record),
        ToolResult::not_run("toolu_ask_1", said)
    );
    let screen = shell.screen();
    assert!(screen.contains(&"● ASK_DONE".to_owned()), "{screen:#?}");
}
