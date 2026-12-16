use super::*;
use crate::adapters::input::combos;
use std::fs;
use Key::{Backspace, Char, Down, Enter, Esc, Up};

fn setup<'a>(boot: &'a mut Boot, scratch: &Scratch, history: bool) -> Shell<'a> {
    let file = scratch.0.join("settings.json");
    combos::TEST_FILE.with(|path| path.set(file.clone()).unwrap());
    fs::write(&file, br#"{ "model": "previous", "other": true }"#).unwrap();
    let provider = Recording::new(
        "opencode-free",
        "OpenCode Free",
        &["one", "two", "three"],
        Some("one"),
    )
    .shared();
    let mut chat = chat(&[]);
    chat.register_public(provider);
    if history {
        chat.restore(vec![Message::System("Earlier".into())]);
    }
    let save: Save = Box::new(move |edit| edit.save(&file).map_err(|e| e.to_string()));
    shell(boot, Conversation::new(chat, None, save))
}

fn keys(s: &mut Shell, steps: &[Key]) {
    for &key in steps {
        s.key(key);
    }
}

fn shown(s: &Shell, line: &str) {
    let screen = s.screen();
    assert!(
        screen.iter().any(|row| row.contains(line)),
        "{line}: {screen:?}"
    );
}

fn data(scratch: &Scratch) -> Value {
    serde_json::from_slice(&fs::read(scratch.0.join("settings.json")).unwrap()).unwrap()
}

fn start(s: &mut Shell, name: &str) {
    s.enter("/model");
    keys(s, &[Up, Enter]);
    shown(s, "New combo");
    s.conversation.paste(name);
    keys(s, &[Enter, Char(' '), Down, Char(' '), Down, Down]);
    shown(s, "❯ Advanced");
}

fn cli(name: &str, strategy: &str, targets: &[&str]) {
    let mut args = vec!["set".into(), name.into(), strategy.into()];
    args.extend(targets.iter().map(|t| format!("opencode-free:public:{t}")));
    combos::run(&args).unwrap();
}

#[test]
fn all_strategies_match_cli_json_and_save_only_the_definition() {
    let mut boot = Boot::default();
    let scratch = Scratch::new("combo-strategies");
    let mut s = setup(&mut boot, &scratch, false);
    for (n, strategy) in [
        "priority",
        "weighted",
        "round-robin",
        "reset-aware",
        "quota-share",
        "quota-weighted",
    ]
    .into_iter()
    .enumerate()
    {
        let name = format!("daily{n}");
        start(&mut s, &name);
        s.key(Enter);
        shown(&s, "Combo strategy");
        keys(&mut s, &vec![Down; n]);
        s.key(Enter);
        let weights = matches!(n, 1 | 4 | 5);
        if weights {
            shown(&s, "Public  1▏");
            keys(&mut s, &[Backspace, Char('0'), Enter]);
            shown(&s, "positive whole number");
            keys(&mut s, &[Backspace, Char('3'), Enter, Enter]);
        }
        keys(&mut s, &[Down, Enter]);
        shown(&s, "Public access");
        s.key(Enter);
        shown(&s, &format!("❯ {}. {name}  2 members", n + 4));
        shown(&s, "1. one ✔");
        s.key(Esc);
        cli(
            "script",
            strategy,
            &[if weights { "one@3" } else { "one" }, "two"],
        );
        let saved = data(&scratch);
        assert_eq!(saved["model"], "previous");
        assert!(saved["combos"][&name].is_object());
        assert_eq!(saved["combos"][&name], saved["combos"]["script"]);
    }
}

#[test]
fn continue_turn_is_switched_in_advanced_kept_on_edit_and_matches_cli_json() {
    let mut boot = Boot::default();
    let scratch = Scratch::new("combo-continue");
    let mut s = setup(&mut boot, &scratch, false);
    start(&mut s, "daily");
    s.key(Enter);
    shown(&s, "Continue Turn › Off");
    shown(&s, "Continue a Turn on the next target");
    keys(&mut s, &[Up, Enter]);
    shown(&s, "❯ Continue Turn › On");
    s.key(Esc);
    shown(&s, "❯ Advanced › In order (priority) · Continue Turn");
    keys(&mut s, &[Down, Enter]);
    shown(&s, "Save combo daily for this user?");
    s.key(Enter);
    shown(&s, "daily  2 members · In order (priority) · Continue Turn");
    let args = [
        "set",
        "script",
        "priority",
        "--continue-turn",
        "opencode-free:public:one",
        "opencode-free:public:two",
    ];
    combos::run(&args.map(String::from)).unwrap();
    let saved = data(&scratch);
    assert_eq!(saved["combos"]["daily"]["continueTurn"], true);
    assert_eq!(saved["combos"]["daily"], saved["combos"]["script"]);
    // Saving an edit keeps the member; switching it off removes it.
    keys(&mut s, &[Char('e'), Up, Enter, Enter]);
    assert_eq!(data(&scratch)["combos"]["daily"]["continueTurn"], true);
    assert!(combos::read().unwrap()["daily"].continue_turn);
    keys(&mut s, &[Char('e'), Up, Up, Enter, Up, Enter, Esc]);
    shown(&s, "❯ Advanced › In order (priority)");
    keys(&mut s, &[Down, Enter, Enter]);
    let saved = data(&scratch);
    assert!(saved["combos"]["daily"].get("continueTurn").is_none());
    assert!(!combos::read().unwrap()["daily"].continue_turn);
    cli("plain", "priority", &["one", "two"]);
    assert!(data(&scratch)["combos"]["plain"]
        .get("continueTurn")
        .is_none());
}

#[test]
fn order_edit_scope_and_confirmed_removal() {
    let mut boot = Boot::default();
    let scratch = Scratch::new("combo-order");
    let mut s = setup(&mut boot, &scratch, false);
    start(&mut s, "daily");
    keys(&mut s, &[Up, Char(' '), Char('-'), Char('-'), Char('+')]);
    shown(&s, "[2] OpenCode Free / three · Public");
    keys(&mut s, &[Down, Down, Enter, Enter]);
    shown(&s, "❯ 4. daily  3 members · In order (priority)");
    let read = || {
        combos::read().unwrap()["daily"]
            .targets
            .iter()
            .map(|t| t.model.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(read(), ["one", "three", "two"]);
    keys(
        &mut s,
        &[Char('e'), Down, Char(' '), Char(' '), Up, Up, Enter, Enter],
    );
    assert_eq!(read(), ["three", "two", "one"]);
    assert_eq!(data(&scratch)["model"], "previous");
    s.key(Char('s'));
    assert!(!s.conversation.modal());
    assert_eq!(data(&scratch)["model"], "previous");
    s.enter("/model");
    shown(&s, "❯ 4. daily ✔");
    s.key(Enter);
    assert_eq!(data(&scratch)["model"], "combo::daily");
    s.enter("/model");
    s.key(Char('d'));
    shown(&s, "Remove combo daily?");
    shown(&s, "❯ Keep");
    keys(&mut s, &[Enter, Char('d'), Down, Esc]);
    assert_eq!(read(), ["three", "two", "one"]);
    keys(&mut s, &[Char('d'), Down, Enter]);
    shown(&s, "This Session keeps its route");
    assert_eq!(
        data(&scratch),
        json!({"combos":{},"model":"combo::daily","other":true})
    );
}

#[test]
fn invalid_drafts_and_back_at_each_step_leave_file_identical() {
    let mut boot = Boot::default();
    let scratch = Scratch::new("combo-back");
    let mut s = setup(&mut boot, &scratch, false);
    cli("daily", "priority", &["one", "two"]);
    let read = || fs::read(scratch.0.join("settings.json")).unwrap();
    let before = read();
    s.enter("/model");
    keys(&mut s, &[Up, Enter, Enter]);
    shown(&s, "❯ Name  ▏ · Enter a name.");
    s.conversation.paste("dail");
    keys(&mut s, &[Char('y'), Down]);
    shown(&s, "❯ Name  daily▏ · Name already taken.");
    keys(&mut s, &[Backspace, Enter, Char(' '), Up, Up, Enter]);
    shown(&s, "Choose at least two members.");
    keys(
        &mut s,
        &[
            Up,
            Up,
            Char(' '),
            Down,
            Enter,
            Down,
            Enter,
            Backspace,
            Char('8'),
            Enter,
            Esc,
        ],
    );
    shown(&s, "Combo strategy");
    assert_eq!(read(), before);
    s.key(Esc);
    shown(&s, "Advanced › In order (priority)");
    keys(&mut s, &[Down, Enter, Esc]);
    shown(&s, "❯ Save combo");
    assert_eq!(read(), before);
    s.key(Esc);
    shown(&s, "Select model");
    assert_eq!(read(), before);
}

#[test]
fn missing_model_and_removed_account_block_selection_until_repaired() {
    let mut boot = Boot::default();
    let scratch = Scratch::new("combo-missing");
    let mut s = setup(&mut boot, &scratch, false);
    cli("daily", "priority", &["one", "gone"]);
    let mut settings = data(&scratch);
    settings["combos"]["other"] = json!({"strategy":"priority","targets":[
        {"provider":"opencode-free","model":"one"},{"provider":"openai","model":"two","account":"removed"}
    ]});
    fs::write(scratch.0.join("settings.json"), settings.to_string()).unwrap();
    s.enter("/model");
    shown(&s, "Model unavailable · e to repair");
    shown(&s, "Missing account · e to repair");
    for n in [4, 5] {
        let before = data(&scratch);
        keys(
            &mut s,
            &[Char(char::from_digit(n, 10).unwrap()), Enter, Char('s')],
        );
        shown(&s, "1. one ✔");
        assert_eq!(data(&scratch), before);
        keys(
            &mut s,
            &[
                Char('e'),
                Down,
                Down,
                Char(' '),
                Down,
                Down,
                Char(' '),
                Down,
                Down,
                Enter,
                Enter,
            ],
        );
        shown(&s, "Select model");
        let name = if n == 4 { "daily" } else { "other" };
        assert_eq!(data(&scratch)["combos"][name]["targets"][1]["model"], "two");
        assert_eq!(
            data(&scratch)["combos"][name]["targets"][1]["provider"],
            "opencode-free"
        );
    }
    s.key(Char('s'));
    assert!(!s.conversation.modal());
}

#[test]
fn removed_combo_disappears_on_choose_edit_or_remove() {
    let mut boot = Boot::default();
    let scratch = Scratch::new("combo-gone");
    let mut s = setup(&mut boot, &scratch, false);
    for action in [Enter, Char('s'), Char('e'), Char('d')] {
        cli("daily", "priority", &["one", "two"]);
        s.enter("/model");
        keys(&mut s, &[Up, Up]);
        shown(&s, "❯ 4. daily");
        combos::run(&["delete".into(), "daily".into()]).unwrap();
        s.key(action);
        shown(&s, "Combo no longer exists.");
        shown(&s, "4. New combo…");
        assert!(!s.screen().join("\n").contains("daily"));
        s.key(Esc);
    }
}

#[test]
fn combo_removed_while_confirming_an_edit_or_removal_stays_gone() {
    let mut boot = Boot::default();
    let scratch = Scratch::new("combo-gone-confirm");
    let mut s = setup(&mut boot, &scratch, false);
    for steps in [&[Char('d'), Down][..], &[Char('e'), Up, Enter]] {
        cli("daily", "priority", &["one", "two"]);
        s.enter("/model");
        keys(&mut s, &[Up, Up]);
        keys(&mut s, steps);
        combos::run(&["delete".into(), "daily".into()]).unwrap();
        s.key(Enter);
        shown(&s, "4. New combo…");
        shown(&s, "Combo no longer exists.");
        assert!(combos::read().unwrap().is_empty());
        s.key(Esc);
    }
}

#[test]
fn changed_combo_cannot_be_overwritten_from_an_open_builder() {
    let mut boot = Boot::default();
    let scratch = Scratch::new("combo-concurrent");
    let mut s = setup(&mut boot, &scratch, false);
    cli("daily", "priority", &["one", "two"]);
    s.enter("/model");
    keys(&mut s, &[Up, Up, Char('e'), Char('x'), Up, Enter]);
    shown(&s, "Public access");
    cli("daily", "round-robin", &["two", "three"]);
    let before = data(&scratch);
    s.key(Enter);
    assert_eq!(data(&scratch), before);
    shown(&s, "Combo changed in another session. Open it again.");
    shown(&s, "daily  2 members · Round robin");
}

#[test]
fn history_blocks_combo_on_its_row() {
    let mut boot = Boot::default();
    let scratch = Scratch::new("combo-history");
    let mut s = setup(&mut boot, &scratch, true);
    cli("daily", "priority", &["one", "two"]);
    s.enter("/model");
    keys(&mut s, &[Char('4'), Enter, Char('s')]);
    shown(
        &s,
        "daily  2 members · In order (priority) · Requires an empty Session",
    );
    assert_eq!(data(&scratch)["model"], "previous");
}
