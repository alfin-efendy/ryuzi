//! What the person replies from the agent view, which the Session enters as a line typed in it
//! (fixtures/background/agent-view-leaving-120x40.json, `commands-idle` and `commands-busy`). The
//! way there is checked in tests/background/reply.rs.

use serde_json::Value;

use super::*;

/// The recorded screen of the launch `commands-idle` once its Session is opened.
fn opened() -> Vec<String> {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/agent-view-leaving-120x40.json"
    ))
    .unwrap();
    let find = |list: &Value, label: &str| {
        let mut list = list.as_array().unwrap().iter();
        list.find(|of| of["label"] == label).unwrap().clone()
    };
    let launch = find(&fixture["launches"], "commands-idle");
    let rows = find(&launch["steps"], "open")["rows"].clone();
    let rows = rows.as_object().unwrap().values();
    rows.map(|row| row.as_str().unwrap().to_owned()).collect()
}

/// `commands-idle`: a reply is a prompt, a command or one for the shell, as a line typed here is.
/// What is being typed here stays, with its mode.
#[test]
fn a_reply_is_entered_as_a_line_typed_here() {
    let mut boot = Boot::default();
    let turns = ["IDLE_REPLY", "REPLY_1", "REPLY_2"].map(text).to_vec();
    let (mut shell, record) = tool_shell(&mut boot, turns, allow_bash(), None);
    shell.prompt("IDLE_PROMPT");
    "!draft".chars().for_each(|c| drop(shell.key(Key::Char(c))));
    let composer = shell.screen()[37..].to_vec();
    assert_eq!(composer[0], "!\u{a0}draft");
    for reply in [
        "/rename NEW_NAME",
        "!echo BANG_RAN",
        "#HASH_NOTE",
        "/nosuch thing",
    ] {
        let effects = shell.reply(reply, Instant::now());
        assert_eq!(effects, [Effect::History(reply.into())]);
        shell.wait(|shell| !shell.conversation.busy());
    }
    assert_eq!(shell.screen()[37..], composer);
    assert_eq!(record.ran(), ["echo BANG_RAN"]);
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[2].messages.last(), Some(&user("#HASH_NOTE")));
    // How long each Turn took is its own.
    let said = |rows: Vec<String>| -> Vec<String> {
        let from = rows
            .iter()
            .position(|row| row == "❯ /rename NEW_NAME")
            .unwrap();
        let until = (rows.iter().position(|row| row.starts_with("∷ Args from"))).unwrap();
        let mut rows = rows[from..=until].to_vec();
        rows.retain(|row| !row.is_empty() && !row.starts_with('✻'));
        rows
    };
    let mut recorded = said(opened());
    let left_out = ["@note.txt look", "Read note.txt (1 line)", "REPLY_3"];
    recorded
        .retain(|row| !left_out.contains(&row.trim_start_matches(['❯', '●', '⎿', ' ', '\u{a0}'])));
    // The stand-in for the shell prints nothing, which its row says.
    let printed = recorded
        .iter_mut()
        .find(|row| row.ends_with("⎿ \u{a0}BANG_RAN"));
    *printed.unwrap() = "  ⎿ \u{a0}(Bash completed with no output)".into();
    assert_eq!(said(shell.screen()), recorded);
    assert_eq!(recorded.len(), 9);
}

/// `commands-busy`: during a Turn a reply waits for its end, as a line typed then does.
#[test]
fn a_reply_waits_for_the_turn() {
    let mut boot = Boot::default();
    let (provider, release) = anthropic().gated(&["The reply."]);
    let provider = provider.shared();
    let mut shell = shell(&mut boot, talk(chat(std::slice::from_ref(&provider))).0);
    shell.login_recording("anthropic");
    shell.enter("BUSY_PROMPT");
    shell.reply("PLAIN_ANSWER", Instant::now());
    shell.wait(|_| provider.requests().len() == 1);
    assert!(shell.screen().contains(&"❯ PLAIN_ANSWER".to_owned()));
    (0..6).for_each(|_| release.send(()).unwrap());
    shell.wait(|shell| !shell.conversation.busy());
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].messages.last(), Some(&user("PLAIN_ANSWER")));
}
