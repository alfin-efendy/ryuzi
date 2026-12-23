use super::*;
use crate::adapters::output::spell_checker::{Launch, Output, Process};
use std::cell::RefCell;
use std::rc::Rc;

fn texts(text: &str) -> Vec<String> {
    words(text).into_iter().map(|word| word.text).collect()
}

#[test]
fn prose_words_are_checked_with_their_character_ranges() {
    let draft = "the works qzxv spellchecker recieve wrold teh";
    assert_eq!(
        texts(draft),
        [
            "the",
            "works",
            "qzxv",
            "spellchecker",
            "recieve",
            "wrold",
            "teh"
        ]
    );
    let word = &words("é teh")[0];
    assert_eq!((word.start, word.end), (2, 5));
    assert_eq!(
        texts("(teh), \u{201c}wrold\u{201d}. don't"),
        ["teh", "wrold", "don't"]
    );
}

/// JavaScript's `\s` splits tokens at U+FEFF and not at U+0085 (chunk-7efwbsvy.js `ubt`): what
/// stands beside U+0085 belongs to the word's token, and punctuation behind it is not an edge.
#[test]
fn tokens_end_at_javascripts_white_space() {
    assert_eq!(texts("teh\u{feff}123"), ["teh"]);
    assert_eq!(texts("teh\u{85}123"), Vec::<String>::new());
}

#[test]
fn next_line_is_no_edge_of_a_token() {
    assert_eq!(texts("*teh"), ["teh"]);
    assert_eq!(texts("\u{85}*teh"), Vec::<String>::new());
}

#[test]
fn code_names_short_words_and_unspaced_scripts_are_not_checked() {
    for text in [
        "`teh wrold`",
        "``teh ` wrold``",
        "`teh",
        "camelCase",
        "ABC",
        "a",
        "src/teh.rs",
        "--teh",
        ".teh",
        "<teh>",
        "teh123",
        "teh@host",
        "teh_wrold",
        "file.teh",
        "日本語",
        &"a".repeat(65),
    ] {
        assert_eq!(texts(text), Vec::<String>::new(), "{text}");
    }
    assert_eq!(texts(&"a".repeat(64)).len(), 1);
    assert_eq!(texts("`code` teh\n`x\nwrold"), ["teh", "wrold"]);
}

#[test]
fn the_colour_is_a_terminal_name_or_a_colour_value() {
    assert_eq!(colour(None), None);
    assert_eq!(colour(Some("magenta")), Some(Color::Indexed(5)));
    assert_eq!(colour(Some(" red ")), Some(Color::Indexed(1)));
    assert_eq!(colour(Some("#00ff00")), Some(Color::Rgb(0, 255, 0)));
    assert_eq!(
        colour(Some("rgb(0, 128, 255)")),
        Some(Color::Rgb(0, 128, 255))
    );
    assert_eq!(colour(Some("ansi256(208)")), Some(Color::Indexed(208)));
    assert_eq!(colour(Some("ansi:cyan")), Some(Color::Indexed(6)));
    assert_eq!(colour(Some("notacolor")), None);
    // JavaScript's white space goes; U+0085 is none and leaves a value that names no colour.
    let red = Some(Color::Rgb(255, 0, 0));
    for (value, expected) in [
        ("\u{feff}#ff0000\u{feff}", red),
        ("rgb(255,\u{feff}0,0)", red),
        ("\u{85}#ff0000", None),
        ("red\u{85}", None),
        ("rgb(255,\u{85}0,0)", None),
    ] {
        assert_eq!(colour(Some(value)), expected, "{value:?}");
    }
}

#[derive(Default)]
struct Wire {
    sent: Vec<String>,
    pending: Vec<Output>,
}

struct Fake(Rc<RefCell<Wire>>);

impl Process for Fake {
    fn send(&mut self, text: &str) -> bool {
        self.0.borrow_mut().sent.push(text.to_owned());
        true
    }

    fn take(&mut self) -> Vec<Output> {
        std::mem::take(&mut self.0.borrow_mut().pending)
    }
}

fn spelling() -> (Spelling, Rc<RefCell<Wire>>) {
    let wire = Rc::new(RefCell::new(Wire::default()));
    let shared = wire.clone();
    let checker = Checker::new(move || {
        let mut wire = shared.borrow_mut();
        wire.pending.push(Output::Line(
            "@(#) International Ispell Version 3.1.20 (but really Aspell 0.60.8)".into(),
        ));
        drop(wire);
        Launch::Started(Box::new(Fake(shared.clone())))
    });
    (Spelling::with(Some(checker), None), wire)
}

fn answer(wire: &Rc<RefCell<Wire>>, lines: &[&str]) {
    let mut wire = wire.borrow_mut();
    for line in lines {
        wire.pending.push(Output::Line((*line).to_owned()));
    }
}

/// The words are asked for 250 ms after the draft last changed, without the word at the cursor;
/// the misspelled ones are marked once answered, and a word left by an edit is not.
#[test]
fn words_are_asked_for_after_the_draft_settles_and_marked_when_misspelled() {
    let start = Instant::now();
    let (mut spelling, wire) = spelling();
    let text = "the teh";
    spelling.follow("the te", 6, &[], start);
    spelling.follow(text, 7, &[], start + Duration::from_millis(100));
    assert_eq!(
        spelling.deadline(start + Duration::from_millis(100)),
        Some(start + Duration::from_millis(350))
    );
    spelling.follow(text, 7, &[], start + Duration::from_millis(349));
    assert!(wire.borrow().sent.is_empty());
    spelling.follow(text, 7, &[], start + Duration::from_millis(350));
    spelling.follow(text, 7, &[], start + Duration::from_millis(350));
    assert_eq!(wire.borrow().sent, ["!\n", "^the\n"]);
    let text = "the teh ";
    let at = start + Duration::from_millis(400);
    spelling.follow(text, 8, &[], at);
    answer(&wire, &["*", ""]);
    spelling.follow(text, 8, &[], at + SETTLE);
    assert_eq!(wire.borrow().sent, ["!\n", "^the\n", "^teh\n"]);
    answer(&wire, &["& teh 3 0: the, ten, tea", ""]);
    assert!(spelling.follow(text, 8, &[], at + SETTLE));
    assert_eq!(spelling.misspelled(text, 8, &[]), [(4, 7)]);
    // Back at the end of the word, it is the word being typed again; with the cursor on one of
    // its characters it is drawn plain (cursor-in-word, left and home).
    assert_eq!(spelling.misspelled("the teh", 7, &[]), []);
    assert_eq!(spelling.misspelled(text, 5, &[]), []);
    assert_eq!(spelling.misspelled(text, 4, &[]), []);
    assert_eq!(spelling.misspelled(text, 0, &[]), [(4, 7)]);
    // A placeholder's words are not marked.
    assert_eq!(spelling.misspelled(text, 8, &[(4, 7)]), []);
    assert_eq!(spelling.misspelled("the ", 4, &[]), []);
}

#[test]
fn spelling_keeps_answered_words_when_the_checker_stops() {
    let start = Instant::now();
    let (mut spelling, wire) = spelling();
    let text = "teh ";
    spelling.follow(text, 4, &[], start);
    let at = start + SETTLE;
    spelling.follow(text, 4, &[], at);
    answer(&wire, &["# teh 0", ""]);
    spelling.follow(text, 4, &[], at);
    assert_eq!(spelling.misspelled(text, 4, &[]), [(0, 3)]);
    let text = "teh one two three ";
    let mut now = at;
    for end in [8, 12, 18] {
        spelling.follow(&text[..end], end, &[], now);
        now += SETTLE;
        spelling.follow(&text[..end], end, &[], now);
        now += Duration::from_millis(15000);
        spelling.follow(&text[..end], end, &[], now);
    }
    assert_eq!(spelling.misspelled(text, 18, &[]), [(0, 3)]);
}

#[test]
fn spelling_ignores_an_answer_after_the_word_was_corrected() {
    let start = Instant::now();
    let (mut spelling, wire) = spelling();
    spelling.follow("teh ", 4, &[], start);
    let at = start + SETTLE;
    spelling.follow("teh ", 4, &[], at);
    assert_eq!(wire.borrow().sent, ["!\n", "^teh\n"]);
    spelling.follow("the ", 4, &[], at);
    answer(&wire, &["# teh 0", ""]);
    assert!(spelling.follow("the ", 4, &[], at));
    assert_eq!(spelling.misspelled("the ", 4, &[]), []);
    spelling.follow("the ", 4, &[], at + SETTLE);
    assert_eq!(wire.borrow().sent, ["!\n", "^teh\n", "^the\n"]);
}

/// Outside the prompt mode no word is asked for or marked: not one already answered, nor one whose
/// answer comes after the switch to shell mode. Back in the prompt mode the new words are asked
/// for once the draft settles, and the known ones are marked at once (chunk-7efwbsvy.js `$Ie`,
/// `active`; fixtures/terminal/prompt-review-120x40.json, spell).
#[test]
fn shell_mode_asks_for_and_marks_no_word() {
    let start = Instant::now();
    let (mut spelling, wire) = spelling();
    spelling.follow("teh ", 4, &[], start);
    let at = start + SETTLE;
    spelling.follow("teh ", 4, &[], at);
    assert_eq!(wire.borrow().sent, ["!\n", "^teh\n"]);
    spelling.set_active(false);
    answer(&wire, &["& teh 3 0: the, ten, tea", ""]);
    assert!(spelling.follow("teh ", 4, &[], at));
    assert_eq!(spelling.misspelled("teh ", 4, &[]), []);
    let text = "teh wrold ";
    spelling.follow(text, 10, &[], at);
    spelling.follow(text, 10, &[], at + SETTLE);
    assert_eq!(wire.borrow().sent, ["!\n", "^teh\n"]);
    assert_eq!(spelling.misspelled(text, 10, &[]), []);
    spelling.set_active(true);
    let back = at + SETTLE;
    spelling.follow(text, 10, &[], back);
    assert_eq!(spelling.misspelled(text, 10, &[]), [(0, 3)]);
    spelling.follow(text, 10, &[], back + SETTLE);
    assert_eq!(wire.borrow().sent, ["!\n", "^teh\n", "^wrold\n"]);
}

#[test]
fn spell_checking_is_off_unless_enabled() {
    let mut spelling = Spelling::new(&Spellcheck::default());
    let now = Instant::now();
    assert!(!spelling.follow("teh wrold ", 10, &[], now));
    assert_eq!(spelling.deadline(now), None);
    assert_eq!(spelling.misspelled("teh wrold ", 10, &[]), []);
}

#[test]
fn a_misspelled_word_is_underlined_in_its_colour_or_the_error_colour() {
    let error = Color::Rgb(255, 107, 128);
    let (spelling, _) = spelling();
    assert_eq!(
        spelling.style(error),
        Style::new().fg(error).add_modifier(Modifier::UNDERLINED)
    );
    let magenta = Spelling::with(None, colour(Some("magenta")));
    assert_eq!(
        magenta.style(error),
        Style::new()
            .fg(Color::Indexed(5))
            .add_modifier(Modifier::UNDERLINED)
    );
}
