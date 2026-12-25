//! A Model list that does not fit (f02-terminal-interaction R22;
//! tests/fixtures/terminal/dialog-option-clicks-120x40.json, the `ml-` cases). The recording's list
//! holds other Models and no Provider heading, so the words, the paging and the focus are compared.
use super::super::option_clicks::SETTLE;
use super::dialog_clicks::publish;
use super::option_clicks::{click, SCREEN};
use super::*;
use serde_json::Value;

const SHORT: (usize, usize) = (80, 24);

fn ids(count: usize, tail: &str) -> Vec<String> {
    (1..=count).map(|n| format!("row-{n:02}{tail}")).collect()
}

/// The picker over `ids`, its frame published on a screen of `size`, the time of that frame and
/// its saved defaults.
fn opened<'a>(
    boot: &'a mut Boot,
    ids: &[String],
    size: (usize, usize),
) -> (Shell<'a>, Saved, Instant) {
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let (mut shell, _, saves) = model_picker::picker_over(boot, &ids, 0);
    model_picker::open(&mut shell);
    let shown = Instant::now();
    publish(&mut shell, shown);
    shell.screen_at(size.0, size.1);
    (shell, saves, shown)
}

/// Presses `key` `times` times, drawing each frame as the terminal does.
fn press(shell: &mut Shell, key: Key, times: usize, (width, height): (usize, usize)) {
    for _ in 0..times {
        shell.key_at(key, width, height);
        shell.screen_at(width, height);
    }
}

/// Row `row` of a screen, or of the screen after a case, of the recording.
fn recorded(screen: &str, row: usize) -> String {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/dialog-option-clicks-120x40.json"
    ))
    .unwrap();
    let screens = &fixture["screens"];
    let rows = match screen {
        "s4" | "s5" => &screens[screen]["rows"],
        case => {
            let cases = fixture["cases"].as_array().unwrap();
            &cases.iter().find(|c| c["name"] == case).unwrap()["after"]["rows"]
        }
    };
    rows[row.to_string()].as_str().unwrap().to_owned()
}

/// The `more` rows of the screen and the numbers of its shown Models.
fn list(shell: &Shell, (width, height): (usize, usize)) -> (Vec<String>, Vec<usize>) {
    let screen = shell.screen_at(width, height);
    let more = (screen.iter())
        .filter(|row| row.ends_with(" more"))
        .cloned()
        .collect();
    let numbers = (screen.iter())
        .filter_map(|row| row.trim_start_matches([' ', '❯']).split_once('.'))
        .filter(|(_, label)| label.trim_start().starts_with("row-"))
        .filter_map(|(number, _)| number.parse().ok())
        .collect();
    (more, numbers)
}

fn focused(shell: &Shell, (width, height): (usize, usize)) -> String {
    let screen = shell.screen_at(width, height);
    let row = screen.iter().find(|row| row.starts_with("  ❯ "));
    row.unwrap_or_else(|| panic!("no focus: {screen:#?}"))
        .clone()
}

fn row_with(shell: &Shell, text: &str) -> usize {
    let screen = shell.screen();
    (screen.iter().position(|row| row.contains(text)))
        .unwrap_or_else(|| panic!("{text}: {screen:#?}"))
}

fn span(first: usize, last: usize) -> Vec<usize> {
    (first..=last).collect()
}

/// AC1: the first, a middle and the last part of a long list, as `s5`, `s4` and `ml-more`.
#[test]
fn a_long_model_list_counts_the_models_it_hides_above_and_below() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = opened(&mut boot, &ids(20, ""), SCREEN);
    assert_eq!(
        list(&shell, SCREEN),
        (vec![recorded("s5", 35)], span(1, 10))
    );
    assert!(focused(&shell, SCREEN).starts_with("  ❯ 1. row-01"));

    press(&mut shell, Key::Down, 10, SCREEN);
    let (above, below) = (recorded("s4", 23), recorded("s4", 35));
    assert_eq!(
        list(&shell, SCREEN),
        (vec![above.clone(), below.clone()], span(2, 11))
    );
    let screen = shell.screen();
    assert!(screen[row_with(&shell, &above) + 1].contains("2. row-02"));
    assert!(screen[row_with(&shell, &below) - 1].contains("11. row-11"));

    press(&mut shell, Key::Down, 9, SCREEN);
    assert_eq!(
        list(&shell, SCREEN),
        (vec![recorded("ml-more", 23)], span(11, 20))
    );
    // The Combo builder's row, no Model, follows the last one.
    assert!(shell.screen().iter().any(|row| row.contains("New combo…")));
}

/// Clicks the row `text` on `column`.
fn click_more(shell: &mut Shell, text: &str, column: usize, at: Instant) -> Vec<Effect> {
    let row = row_with(shell, text);
    let effects = click(shell, (row, column), SCREEN, at);
    shell.screen();
    effects
}

/// AC2, `ml-more` and `ml-up`.
#[test]
fn a_click_on_a_more_row_pages_the_list_and_saves_nothing() {
    let mut boot = Boot::default();
    let (mut shell, saves, shown) = opened(&mut boot, &ids(20, ""), SCREEN);
    let effects = click_more(&mut shell, "↓ 10 more", 6, shown + SETTLE);
    assert!(effects.is_empty());
    assert!(shell.conversation.modal());
    assert_eq!(
        list(&shell, SCREEN),
        (vec![recorded("ml-more", 23)], span(11, 20))
    );
    assert!(focused(&shell, SCREEN).starts_with("  ❯ 11. row-11"));
    assert!(saved(&saves).is_empty());

    let mut boot = Boot::default();
    let (mut shell, saves, shown) = opened(&mut boot, &ids(20, ""), SCREEN);
    press(&mut shell, Key::Down, 10, SCREEN);
    click_more(&mut shell, "↑ 1 more", 6, shown + SETTLE);
    assert_eq!(
        list(&shell, SCREEN),
        (vec![recorded("ml-up", 35)], span(1, 10))
    );
    assert!(focused(&shell, SCREEN).starts_with("  ❯ 10. row-10"));
    assert!(saved(&saves).is_empty());
}

/// AC2: a focused Model that the page before still shows keeps the focus.
#[test]
fn paging_back_keeps_a_focus_that_stays_in_view() {
    let mut boot = Boot::default();
    let (mut shell, _, shown) = opened(&mut boot, &ids(15, ""), SCREEN);
    press(&mut shell, Key::Down, 14, SCREEN);
    press(&mut shell, Key::Up, 7, SCREEN);
    assert_eq!(list(&shell, SCREEN).1, span(6, 15));
    click_more(&mut shell, "↑ 5 more", 6, shown + SETTLE);
    assert_eq!(list(&shell, SCREEN).1, span(1, 10));
    assert!(focused(&shell, SCREEN).starts_with("  ❯ 8. row-08"));
}

/// The cells of a `more` row are its words and one column at each side (chunk-158yfgs5.js `mm`,
/// `paddingX`); a click before the settle time and a drag (`ml-moredrag`) page nothing.
#[test]
fn a_more_row_takes_only_a_settled_click_on_its_words() {
    let words = "↓ 10 more".chars().count();
    for (column, first) in [(2, 1), (3, 11), (4 + words, 11), (5 + words, 1)] {
        let mut boot = Boot::default();
        let (mut shell, _, shown) = opened(&mut boot, &ids(20, ""), SCREEN);
        click_more(&mut shell, "↓ 10 more", column, shown + SETTLE);
        assert_eq!(list(&shell, SCREEN).1[0], first, "{column}");
    }
    let mut boot = Boot::default();
    let (mut shell, _, shown) = opened(&mut boot, &ids(20, ""), SCREEN);
    let early = shown + SETTLE - Duration::from_millis(1);
    click_more(&mut shell, "↓ 10 more", 6, early);
    assert_eq!(list(&shell, SCREEN).1, span(1, 10));
    let row = row_with(&shell, "↓ 10 more") + 1;
    let drag = format!("\x1b[<0;7;{row}M\x1b[<32;21;{row}M\x1b[<0;21;{row}m");
    for input in keys::Parser::default().push(&drag) {
        shell.input(input, shown + Duration::from_secs(1), WIDTH, HEIGHT);
    }
    assert_eq!(list(&shell, SCREEN).1, span(1, 10));
    assert!(shell.selection.shown());
}

/// AC3, `ml-first`, `ml-last` and `ml-d`: the first and the last shown Model still take a click.
#[test]
fn the_first_and_last_shown_model_of_a_long_list_take_a_click() {
    for (ups, clicked) in [(0, "row-02"), (0, "row-11"), (1, "row-06")] {
        let mut boot = Boot::default();
        let (mut shell, saves, shown) = opened(&mut boot, &ids(20, ""), SCREEN);
        press(&mut shell, Key::Down, 10, SCREEN);
        press(&mut shell, Key::Up, ups, SCREEN);
        let row = row_with(&shell, clicked);
        click(&mut shell, (row, 8), SCREEN, shown + SETTLE);
        assert!(!shell.conversation.modal(), "{clicked}");
        assert_eq!(saved(&saves), [format!("anthropic::{clicked}")]);
    }
}

#[test]
fn a_filter_that_leaves_few_models_shows_no_more_row() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = opened(&mut boot, &ids(20, ""), SCREEN);
    for c in "/row-0".chars() {
        shell.key(Key::Char(c));
    }
    assert_eq!(list(&shell, SCREEN), (Vec::new(), span(1, 9)));
}

/// AC4: at 80x24, with Models that wrap to two rows, the focus is always shown and the two rows
/// count every Model that is not.
#[test]
fn the_focus_of_a_long_wrapped_list_is_always_shown_at_80x24() {
    let mut boot = Boot::default();
    let tail = format!("-{}", "x".repeat(80));
    let (mut shell, _, _) = opened(&mut boot, &ids(20, &tail), SHORT);
    // The Combo builder's row, the 21st choice, takes a key of its own.
    let downwards = (1..=21).map(|number| (number, Key::Down));
    let upwards = std::iter::once((1, Key::Up)).chain((2..=21).rev().map(|n| (n, Key::Up)));
    for (number, key) in downwards.chain(upwards) {
        let focus = focused(&shell, SHORT);
        assert!(focus.contains(&format!(" {number}.")), "{number}: {focus}");
        let (more, shown) = list(&shell, SHORT);
        let count = |arrow: char| {
            (more.iter())
                .find_map(|row| row.trim().strip_prefix(arrow))
                .map_or(0, |row| {
                    row.split_whitespace().next().unwrap().parse().unwrap()
                })
        };
        let screen = shell.screen_at(SHORT.0, SHORT.1);
        assert_eq!(
            count('↑') + shown.len() + count('↓'),
            20,
            "{number}: {screen:#?}"
        );
        assert_eq!(count('↑'), shown[0] - 1, "{number}: {screen:#?}");
        assert!(count('↓') > 0 || shown.ends_with(&[20]), "{screen:#?}");
        press(&mut shell, key, 1, SHORT);
    }
}

/// AC4: the notes of Providers with no Model stand above the first one, and on a short screen they
/// leave their rows to the focused Model.
#[test]
fn the_focus_is_shown_below_the_notes_of_other_providers_on_a_short_screen() {
    let listed = Recording::new("anthropic", "Anthropic", &["row-01", "row-02"], None);
    let providers = [
        Recording::new("openai", "OpenAI", &[], None).shared(),
        Recording::new("antigravity", "Antigravity", &[], None).shared(),
        listed.shared(),
    ];
    let ids = ["openai", "antigravity", "anthropic"];
    let store = ids.iter().fold(Memory::default(), |store, id| {
        store.with(id, Credential::api_key("test-key-0001"))
    });
    let providers = providers.map(|provider| provider as Arc<_>).to_vec();
    let mut chat = Chat::new(providers, Box::new(store));
    for provider in ids {
        chat.login(provider).unwrap();
    }
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat).0);
    model_picker::open(&mut shell);
    for height in (11..=24).rev() {
        for (number, key) in [(1, Key::Down), (2, Key::Up)] {
            let size = (SHORT.0, height);
            let focus = focused(&shell, size);
            assert!(
                focus.contains(&format!(" {number}. row-")),
                "{height}: {focus}"
            );
            press(&mut shell, key, 1, size);
        }
    }
}

/// AC1 under a filter, whose row stands where the row above the list else does.
#[test]
fn a_filtered_long_list_counts_its_hidden_models_under_the_filter() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = opened(&mut boot, &ids(20, ""), SHORT);
    for c in "/row".chars() {
        shell.key(Key::Char(c));
    }
    for number in 1..=20 {
        let screen = shell.screen_at(SHORT.0, SHORT.1);
        let focus = focused(&shell, SHORT);
        assert!(focus.contains(&format!(" {number}. row-")), "{screen:#?}");
        assert!(screen.iter().any(|row| row.starts_with("  Filter  row")));
        assert!(screen.iter().any(|row| row == "  Select model"));
        let (more, shown) = list(&shell, SHORT);
        let mut counts = Vec::new();
        if shown[0] > 1 {
            counts.push(format!("    ↑ {} more", shown[0] - 1));
        }
        if shown[shown.len() - 1] < 20 {
            counts.push(format!("    ↓ {} more", 20 - shown[shown.len() - 1]));
        }
        assert_eq!(more, counts, "{screen:#?}");
        press(&mut shell, Key::Down, 1, SHORT);
    }
}

/// A last page that overlaps the one before keeps a focus it still shows, as the reference's
/// `scroll-viewport` does (chunk-yvcsrpsf.js), and else gives it to its first Model.
#[test]
fn paging_on_keeps_a_focus_that_the_last_page_still_shows() {
    for (downs, focus) in [(0, "  ❯ 6. row-06"), (7, "  ❯ 8. row-08")] {
        let mut boot = Boot::default();
        let (mut shell, saves, shown) = opened(&mut boot, &ids(15, ""), SCREEN);
        press(&mut shell, Key::Down, downs, SCREEN);
        click_more(&mut shell, "↓ 5 more", 6, shown + SETTLE);
        assert_eq!(list(&shell, SCREEN).1, span(6, 15));
        assert!(focused(&shell, SCREEN).starts_with(focus), "{downs}");
        assert!(saved(&saves).is_empty());
    }
}

/// AC1 and AC4 on short screens: the focus is shown, the Combo builder's row included, and the two
/// rows count every Model that is not.
#[test]
fn a_short_screen_counts_every_model_it_hides() {
    for height in 11..=24 {
        let size = (SHORT.0, height);
        let mut boot = Boot::default();
        let (mut shell, _, _) = opened(&mut boot, &ids(12, ""), size);
        for number in 1..=13 {
            let screen = shell.screen_at(size.0, size.1);
            let focus = focused(&shell, size);
            assert!(focus.contains(&format!(" {number}. ")), "{screen:#?}");
            let (more, shown) = list(&shell, size);
            let hidden: usize = (more.iter())
                .map(|row| row.split_whitespace().nth(1).unwrap())
                .map(|count| count.parse::<usize>().unwrap())
                .sum();
            assert_eq!(hidden + shown.len(), 12, "{height}, {number}: {screen:#?}");
            press(&mut shell, Key::Down, 1, size);
        }
    }
}

/// The row above pages back from the end of the list, also where no Model stands beside the Combo
/// builder's row.
#[test]
fn paging_back_from_the_combo_builder_shows_the_last_models() {
    let size = (SCREEN.0, 11);
    let mut boot = Boot::default();
    let (mut shell, saves, shown) = opened(&mut boot, &ids(12, ""), size);
    press(&mut shell, Key::Up, 1, size);
    assert!(focused(&shell, size).contains(" 13. New combo…"));
    let screen = shell.screen_at(size.0, size.1);
    let row = screen.iter().position(|row| row.contains("↑ 12 more"));
    let row = row.unwrap_or_else(|| panic!("{screen:#?}"));
    click(&mut shell, (row, 6), size, shown + SETTLE);
    assert!(focused(&shell, size).contains(" 12. row-12"));
    assert!(saved(&saves).is_empty());
}
