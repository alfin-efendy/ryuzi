use super::*;
use serde_json::{from_value, Value};

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/shortcuts-panel-120x40.json"
    ))
    .unwrap()
}

fn send(shell: &mut Shell, keys: &str) {
    let mut parser = keys::Parser::default();
    let mut inputs = parser.push(keys);
    inputs.extend(parser.flush());
    let mut inputs = inputs.into_iter().peekable();
    while let Some(input) = inputs.next() {
        let typing = matches!(inputs.peek(), Some(Input::Key(Key::Char(_))));
        let effects = shell.take_console_input(None, typing, input, Instant::now(), WIDTH, HEIGHT);
        assert!(effects.is_empty(), "{effects:?}");
    }
}

#[test]
fn only_an_empty_draft_opens() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "a?");
    assert_eq!(shell.screen()[37], "❯\u{a0}a?");
    send(&mut shell, "\x7f\x7f ?");
    assert_eq!(shell.composer.draft().text(), " ?");
    send(&mut shell, "\x7f\x7f?");
    assert!(shell.composer.draft().is_empty());
    assert!(shell.screen()[35].contains("/ for commands"));
    send(&mut shell, "a\x7f");
    assert_eq!(shell.screen()[37], "❯\u{a0}");
}

#[test]
fn no_room_inserts_a_literal_question_mark() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.key_at(Key::Char('?'), WIDTH, 9);
    assert_eq!(shell.composer.draft().text(), "?");
    assert!(!shell.composer.shortcuts);
    assert_eq!(shell.screen_at(WIDTH, 9)[7], "❯\u{a0}?");
}

#[test]
fn both_frames_show_only_the_shortcut_rows_that_fit() {
    for height in [10, 11] {
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, talk(chat(&[])).0);
        shell.key_at(Key::Char('?'), 60, height);
        assert!(shell.composer.shortcuts);
        assert!(shell.composer.draft().is_empty());
        let full = shell.screen_at(60, 20);
        let expected = &full[12..12 + height - 4];
        assert!(expected[0].contains("/ for commands"));
        let screen = shell.screen_at(60, height);
        assert_eq!(screen[3], "─".repeat(60));
        assert_eq!(&screen[4..], expected);
        let (_, frame) = shell.frame(None, 60, height);
        assert_eq!(&view::classic_frame(60, height, &frame)[3..], expected);
    }
}

#[test]
fn resize_redraws_an_open_panel() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "?");
    let open = shell.screen();
    assert!(open[35].contains("/ for commands"));
    shell.conversation.renderer_changed();
    assert!(shell.screen_at(60, 20)[19].contains("enter for newline"));
    shell.conversation.renderer_changed();
    assert_eq!(shell.screen_at(WIDTH, 9)[8], "─".repeat(WIDTH));
    let (_, frame) = shell.frame(None, WIDTH, 9);
    assert_eq!(view::classic_frame(WIDTH, 9, &frame).len(), 3);
    shell.conversation.renderer_changed();
    assert_eq!(shell.screen(), open);
    shell.conversation.renderer_changed();
    shell.key_at(Key::Char('?'), WIDTH, 9);
    assert_eq!(shell.composer.draft().text(), "?");
    assert!(!shell.composer.shortcuts);
}

#[test]
fn history_stays_above_the_raised_composer() {
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell(&mut boot, vec![text("HIST-DONE")], Policy::default(), None);
    shell.prompt("Say hi.");
    let before = shell.screen();
    assert_eq!(before[8], "● HIST-DONE");
    send(&mut shell, "?");
    let open = shell.screen();
    assert_eq!(open[6..=10], before[6..=10]);
    assert_eq!(open[32..=34], before[36..=38]);
    assert_eq!(shell.inverse(), [(33, 2)]);
    send(&mut shell, "\x1b");
    assert_eq!(shell.screen(), before);
}

#[test]
fn measured_rows_at_all_three_sizes() {
    let data = fixture();
    let columns: [Vec<String>; 3] = from_value(data["expected"]["columns"].clone()).unwrap();
    let omitted: Vec<String> = from_value(data["difference"]["leftOut"].clone()).unwrap();
    for layout in data["expected"]["layouts"].as_array().unwrap() {
        let [width, height] = from_value(layout["size"].clone()).unwrap();
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, talk(chat(&[])).0);
        shell.key_at(Key::Char('?'), width, height);
        let render = |omit: &[String]| {
            let entries = columns.each_ref().map(|column| {
                column
                    .iter()
                    .filter(|entry| !omit.contains(entry))
                    .map(String::as_str)
                    .collect::<Vec<_>>()
            });
            let (_, mut frame) = shell.frame(None, width, height);
            frame.shortcuts = Some(entries.each_ref().map(Vec::as_slice));
            let (rows, _) = view::tests::drawn(&frame, width as u16, height as u16);
            let rule = "─".repeat(width);
            let lower = rows.iter().rposition(|row| *row == rule).unwrap();
            rows[lower + 1..].to_vec()
        };
        // Check wrapping and positions against the entire measurement before
        // applying the fixture's sole difference to the shell comparison.
        assert_eq!(layout["rows"], serde_json::json!(render(&[])), "{width}");
        let rows = render(&omitted);
        let screen = shell.screen_at(width, height);
        let first = height - rows.len();
        assert_eq!(screen[first..], rows, "{width}");
        assert_eq!(screen[first - 1], "─".repeat(width));
    }
}

#[test]
fn only_working_entries_fill_each_column() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "?");
    assert_eq!(
        shell.rows(35, 39),
        [
            "  / for commands          esc esc to clear input",
            "  @ for file paths        shift+tab to cycle modes",
            "                          ctrl+o to see full transcript",
            "                          backslash (\\) then enter for",
            "                          newline",
        ]
    );
}

#[test]
fn measured_keys() {
    for case in fixture()["expected"]["keys"].as_array().unwrap() {
        let key = match case["key"].as_str().unwrap() {
            "Escape" => "\x1b",
            "Backspace" => "\x7f",
            "Enter" => "\r",
            "Space" => " ",
            "Down" => "\x1b[B",
            "Ctrl+C" => "\x03",
            c => c,
        };
        let mut boot = Boot::default();
        let (mut shell, record) = tool_shell(&mut boot, Vec::new(), Policy::default(), None);
        let before = shell.screen();
        send(&mut shell, "?");
        let open = shell.screen();
        send(&mut shell, key);
        assert_eq!(case["draft"], shell.composer.draft().text(), "{case}");
        assert!(record.provider.requests().is_empty());
        assert!(!shell.conversation.busy() && shell.queue.is_empty());
        let after = shell.screen();
        if case["open"] == true {
            assert_eq!(after, open);
        } else if let Some(hint) = case["hint"].as_str() {
            assert_eq!(after[39], hint);
            shell
                .composer
                .expire(Instant::now() + Duration::from_secs(2));
            assert_eq!(shell.screen(), before);
        } else if case["draft"] == "" {
            assert_eq!(after, before);
        } else {
            assert_eq!(shell.inverse(), [(37, 3)]);
        }
    }
}

#[test]
fn other_keys_keep_their_handlers_and_detailed_view_owns_its_keys() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "?\x0f");
    assert!(shell.conversation.detailed());
    send(&mut shell, "?\x0f");
    assert_eq!(shell.screen()[37], "❯\u{a0}");
    send(&mut shell, "?\x1b[Z");
    assert_eq!(shell.screen()[39], ACCEPT_EDITS_FOOTER);
    send(&mut shell, "?\x1b[200~?\x1b[201~");
    assert_eq!(shell.composer.draft().text(), "?");
}

#[test]
fn stays_open_through_the_reply() {
    let (provider, release) = anthropic().gated(&["TURN-DONE"]);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[provider.shared()])).0);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    shell.enter("Hello.");
    send(&mut shell, "?\x1b");
    assert!(shell.conversation.turn_running());
    assert!(shell.composer.draft().is_empty());
    send(&mut shell, "?");
    let during = shell.rows(35, 39);
    assert!(during[0].contains("/ for commands"));
    for _ in 0..3 {
        release.send(()).unwrap();
    }
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(shell.screen()[8], "● TURN-DONE");
    assert_eq!(shell.rows(35, 39), during);
}

#[test]
fn identical_in_all_three_modes() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "?");
    let panel = shell.rows(35, 39);
    for footer in [ACCEPT_EDITS_FOOTER, PLAN_FOOTER] {
        send(&mut shell, "?\x1b[Z");
        assert_eq!(shell.screen()[39], footer);
        send(&mut shell, "?");
        assert_eq!(shell.rows(35, 39), panel);
    }
}
