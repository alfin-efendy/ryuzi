use super::*;
use std::cell::RefCell;
use std::rc::Rc;

/// What the stand-in processes of one test were sent, and what they write next.
#[derive(Default)]
struct Wire {
    starts: usize,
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

fn checker() -> (Checker, Rc<RefCell<Wire>>) {
    let wire = Rc::new(RefCell::new(Wire::default()));
    let shared = wire.clone();
    let checker = Checker::new(move || {
        shared.borrow_mut().starts += 1;
        Launch::Started(Box::new(Fake(shared.clone())))
    });
    (checker, wire)
}

fn write(wire: &Rc<RefCell<Wire>>, lines: &[&str]) {
    let mut wire = wire.borrow_mut();
    for line in lines {
        wire.pending.push(Output::Line((*line).to_owned()));
    }
}

const ASPELL: &str = "@(#) International Ispell Version 3.1.20 (but really Aspell 0.60.8)";

/// A checker that wrote its banner at `start`.
fn ready(start: Instant) -> (Checker, Rc<RefCell<Wire>>) {
    let (mut checker, wire) = checker();
    checker.request(["teh"], start);
    write(&wire, &[ASPELL]);
    checker.poll(start);
    (checker, wire)
}

#[test]
fn each_checker_takes_its_pipe_mode_arguments_and_a_plain_language() {
    assert_eq!(
        arguments("aspell", None),
        ["-a", "--encoding=utf-8", "--sug-mode=ultra"]
    );
    assert_eq!(
        arguments("aspell", Some("en_GB")),
        ["-a", "--encoding=utf-8", "--sug-mode=ultra", "--lang=en_GB"]
    );
    assert_eq!(arguments("hunspell", None), ["-a", "-i", "utf-8"]);
    assert_eq!(
        arguments("hunspell", Some("en_GB")),
        ["-a", "-i", "utf-8", "-d", "en_GB"]
    );
    assert_eq!(arguments("ispell", Some("en_GB")), ["-a", "-d", "en_GB"]);
    for name in ["en GB", "1en", "", "en/GB", &format!("e{}", "n".repeat(64))] {
        assert_eq!(arguments("ispell", Some(name)), ["-a"], "{name:?}");
    }
    assert!(plain_language(&format!("e{}", "n".repeat(63))));
    assert!(plain_language("de-DE_frami.x,y"));
}

#[test]
fn the_banner_names_the_checker() {
    assert_eq!(backend(ASPELL), Some("aspell"));
    assert_eq!(
        backend("@(#) International Ispell Version 3.2.06 (BUT REALLY HUNSPELL 1.7.2)"),
        Some("hunspell")
    );
    assert_eq!(
        backend("@(#) International Ispell Version 3.4.05 11 Mar 2022"),
        Some("ispell")
    );
    assert_eq!(backend("Hunspell 1.7.2"), None);
}

#[test]
fn answers_are_correct_misspelled_or_end() {
    for line in ["*", "+ WORK", "-"] {
        assert_eq!(answer(line), Answer::Correct, "{line}");
    }
    assert_eq!(
        answer("& teh 3 4: the, ten, tea"),
        Answer::Misspelled("teh".into())
    );
    assert_eq!(
        answer("? recieve 0 28: receive"),
        Answer::Misspelled("recieve".into())
    );
    assert_eq!(answer("# qzxv 10"), Answer::Misspelled("qzxv".into()));
    assert_eq!(answer(""), Answer::End);
    for line in ["& teh 3 4", "#  qzxv 10", "# qzxv", "x", "&\tteh 3 4: the"] {
        assert_eq!(answer(line), Answer::Unrecognized, "{line}");
    }
}

/// BVo and HVo: a word of 128 UTF-16 code units is sent, one of 129 is not, nor one with
/// whitespace or a control character.
#[test]
fn words_over_128_units_or_with_whitespace_or_controls_are_not_sent() {
    let start = Instant::now();
    let (mut checker, wire) = ready(start);
    let at_most = "a".repeat(128);
    let over = "a".repeat(129);
    // 64 characters outside the BMP are 128 code units; 65 are 130.
    let astral = "𝒜".repeat(64);
    let astral_over = "𝒜".repeat(65);
    write(&wire, &["& teh 3 0: the", ""]);
    checker.poll(start);
    checker.request(
        [
            over.as_str(),
            at_most.as_str(),
            "a b",
            "a\u{a0}b",
            "a\u{7}",
            "",
            astral_over.as_str(),
            astral.as_str(),
        ],
        start,
    );
    let sent = wire.borrow().sent.clone();
    assert_eq!(sent, ["!\n", "^teh\n", &format!("^{at_most} {astral}\n")]);
}

#[test]
fn answers_give_verdicts_and_the_next_batch_follows() {
    let start = Instant::now();
    let (mut checker, wire) = ready(start);
    checker.request(["works", "qzxv"], start);
    assert_eq!(wire.borrow().sent, ["!\n", "^teh\n"]);
    assert_eq!(checker.verdict("teh"), None);
    write(&wire, &["& teh 3 0: the, ten, tea", ""]);
    assert!(checker.poll(start));
    assert_eq!(checker.verdict("teh"), Some(true));
    assert_eq!(wire.borrow().sent, ["!\n", "^teh\n", "^works qzxv\n"]);
    write(&wire, &["+ WORK", "# qzxv 6", ""]);
    assert!(checker.poll(start));
    assert_eq!(checker.verdict("works"), Some(false));
    assert_eq!(checker.verdict("qzxv"), Some(true));
    // A word with a verdict is not asked for again.
    checker.request(["teh"], start);
    assert_eq!(wire.borrow().sent.len(), 3);
}

/// OVo: an answer may take up to 15 000 ms. At 15 000 ms the request is given up, its words
/// count as spelled right and the checker is started again; the third request left unanswered
/// drops it for the Session.
#[test]
fn a_checker_that_does_not_answer_within_15000_ms_is_dropped() {
    let start = Instant::now();
    let (mut checker, wire) = ready(start);
    let just_before = start + Duration::from_millis(14999);
    assert!(!checker.poll(just_before));
    assert_eq!(checker.verdict("teh"), None);
    assert_eq!(wire.borrow().starts, 1);
    let mut now = start + Duration::from_millis(15000);
    assert!(checker.poll(now));
    assert_eq!(checker.verdict("teh"), Some(false));
    for (round, word) in ["one", "two"].into_iter().enumerate() {
        checker.request([word], now);
        assert_eq!(wire.borrow().starts, round + 2, "{word}");
        write(&wire, &[ASPELL]);
        checker.poll(now);
        assert!(checker.available(), "{word}");
        now += Duration::from_millis(15000);
        checker.poll(now);
    }
    assert!(!checker.available());
    checker.request(["three"], now);
    assert_eq!(wire.borrow().starts, 3);
    assert_eq!(checker.deadline(now), None);
}

/// IVo and DVo: a checker without a banner within 3000 ms is started once more a second later;
/// failing again drops it.
#[test]
fn a_checker_without_a_banner_is_restarted_once() {
    let start = Instant::now();
    let (mut checker, wire) = checker();
    checker.request(["teh"], start);
    checker.poll(start + BANNER_TIMEOUT - Duration::from_millis(1));
    assert_eq!(wire.borrow().starts, 1);
    let failed = start + BANNER_TIMEOUT;
    checker.poll(failed);
    assert_eq!(checker.deadline(failed), Some(failed + RESTART_DELAY));
    checker.poll(failed + RESTART_DELAY - Duration::from_millis(1));
    assert_eq!(wire.borrow().starts, 1);
    checker.poll(failed + RESTART_DELAY);
    assert_eq!(wire.borrow().starts, 2);
    write(&wire, &["not a banner"]);
    checker.poll(failed + RESTART_DELAY);
    assert!(!checker.available());
}

#[test]
fn no_checker_on_path_turns_checking_off() {
    let mut checker = Checker::new(|| Launch::NotFound);
    let now = Instant::now();
    checker.request(["teh"], now);
    assert!(!checker.available());
    assert_eq!(checker.verdict("teh"), None);
}

#[test]
fn hunspell_is_asked_for_16_words_at_a_time() {
    let start = Instant::now();
    let (mut checker, wire) = checker();
    let words: Vec<String> = (0..17).map(|n| format!("w{n}")).collect();
    checker.request(words.iter().map(String::as_str), start);
    write(
        &wire,
        &["@(#) International Ispell Version 3.2.06 (but really Hunspell 1.7.2)"],
    );
    checker.poll(start);
    let first = wire.borrow().sent[1].clone();
    assert_eq!(first.split(' ').count(), 16);
}

#[test]
fn the_checker_is_found_on_path_in_the_order_of_auto() {
    let root = std::env::temp_dir().join(format!("ryuzi-spell-find-{}", std::process::id()));
    let (first, second) = (root.join("one"), root.join("two"));
    for folder in [&first, &second] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let program = |folder: &Path, name: &str| {
        let file = folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&file, b"").unwrap();
        file
    };
    let ispell = program(&first, "ispell");
    let hunspell = program(&second, "hunspell");
    let path = std::env::join_paths([&first, &second]).unwrap();
    let pathext = Some(".COM;.EXE;.BAT");
    assert_eq!(
        find("auto", Some(&path), pathext),
        Some((hunspell.clone(), "hunspell"))
    );
    assert_eq!(
        find("vim", Some(&path), pathext),
        Some((hunspell, "hunspell"))
    );
    assert_eq!(
        find("ispell", Some(&path), pathext),
        Some((ispell, "ispell"))
    );
    assert_eq!(find("aspell", Some(&path), pathext), None);
    let _ = std::fs::remove_dir_all(&root);
}
