//! The names the shell shows of the agent it runs as and of a named sub-agent (F12 R15 and R18).

use super::*;
use crate::domain::agent::agent;

fn recording(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// A shell started with `--agent reviewer` and a definition of that name.
fn reviewer_shell(boot: &mut Boot) -> Shell<'_> {
    let setup = Setup {
        agents: vec![agent("reviewer", "REVIEWER_DESC")],
        main: Some("reviewer"),
        ..Setup::default()
    };
    background_shell_from(boot, anthropic(), setup).0
}

/// F12 R15: the header's third row starts with the agent and the composer's upper rule ends with
/// its name (fixtures/background/agent-options-120x40.json, start).
#[test]
fn the_shell_names_the_agent_it_runs_as() {
    let recorded = recording(include_str!(
        "../../../../../../../../tests/fixtures/background/agent-options-120x40.json"
    ));
    let start = &recorded["expected"]["screens"]["start"];
    let mut boot = Boot::default();
    let shell = reviewer_shell(&mut boot);
    let screen = shell.screen();
    let place = start[3].as_str().unwrap();
    let place = &place[place.find('@').unwrap()..];
    assert_eq!(place, "@reviewer · ~\\ws");
    assert!(
        screen[3].ends_with(&format!(" {}", place.replace("ws", "workspace"))),
        "{}",
        screen[3]
    );
    for row in 36..=38 {
        // The recording drops the blank after the prompt sign.
        assert_eq!(screen[row].trim_end(), start[row], "{row}");
    }
    assert!(shell.export_content().contains(" @reviewer · ~"));
}

/// The name the person gave the Session stands on the rule in place of the agent's, which the
/// header keeps (read from source: chunk-kjvk014p.js, `oa`).
#[test]
fn a_sessions_own_name_goes_before_its_agents_on_the_rule() {
    let mut boot = Boot::default();
    let mut shell = reviewer_shell(&mut boot);
    shell.conversation.session_name = Some("mine".into());
    let screen = shell.screen();
    assert!(screen[36].ends_with("─ mine ─"), "{}", screen[36]);
    assert!(screen[3].contains(" @reviewer · "), "{}", screen[3]);
}

/// F12 R18: the row of a sub-agent its call named shows the name before the description
/// (fixtures/background/list-agents-command-120x40.json, launch).
#[test]
fn the_row_of_a_named_sub_agent_starts_with_its_name() {
    let recorded = recording(include_str!(
        "../../../../../../../../tests/fixtures/background/list-agents-command-120x40.json"
    ));
    let launch = &recorded["launches"][0];
    let scripts = &launch["provider"]["scripts"];
    let call = &scripts[0]["toolUse"];
    let turns = vec![
        queued(call),
        text(scripts[1]["text"].as_str().unwrap()),
        vec![],
    ];
    let mut provider = anthropic().turns(turns);
    let _held = provider.hold_prompt(call["input"]["prompt"].as_str().unwrap());
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell_from(&mut boot, provider, Setup::default());
    shell.enter("Start a worker.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    // The time it has run for ends the row.
    let named = |row: &str| {
        row.trim_end_matches(|c: char| c != ' ')
            .trim_end()
            .to_owned()
    };
    let row = launch["steps"][1]["rows"]["39"].as_str().unwrap();
    assert_eq!(named(row), "  ◯ alpha  Worker Alpha");
    assert_eq!(named(&shell.screen()[39]), named(row));
}
