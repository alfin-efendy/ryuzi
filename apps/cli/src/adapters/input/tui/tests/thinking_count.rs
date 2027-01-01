//! What the spinner row counts and says while the Model thinks, with token estimates and no
//! text, with text, or for a moment only (fixtures/terminal/spinner-token-count-120x40.json).

use super::*;
use crate::application::driver;
use crate::domain::turn::{Block, Event, Part, Usage};

/// A Turn whose reply streams `script`, each part taken at the time a test gives it.
pub(super) struct Paced<'a> {
    pub(super) shell: Shell<'a>,
    script: std::vec::IntoIter<Piece>,
    events: Sender<driver::Event>,
    ended: driver::Event,
    start: Instant,
    /// When the block before ended, and what the open thinking block says.
    before: u64,
    says: Option<bool>,
}

impl<'a> Paced<'a> {
    pub(super) fn new(boot: &'a mut Boot, script: Vec<Piece>) -> Self {
        let mut shell = shell(boot, talk(chat(&[anthropic().shared()])).0);
        shell.login_recording("anthropic");
        shell.transcript.clear();
        shell.enter("Look at the note.");
        // The times a test gives count from the Turn's own start.
        let start = shell.conversation.turn_started();
        let (events, ended) = shell.conversation.feed_to_end();
        events.send(driver::Event::Requesting).unwrap();
        Self {
            shell,
            script: script.into_iter(),
            events,
            ended,
            start,
            before: 0,
            says: None,
        }
    }

    pub(super) fn at(&self, ms: u64) -> Instant {
        self.start + Duration::from_millis(ms)
    }

    /// Takes the next `parts` of the reply `ms` after the Turn's start. The engine tells how long
    /// the Model came to a thinking block that says something before its end.
    pub(super) fn take(&mut self, ms: u64, parts: usize) {
        for _ in 0..parts {
            let event = match self.script.next().expect("a part") {
                Piece::Event(event) => driver::Event::Part(event),
                Piece::Delta(delta) => {
                    match &delta {
                        Delta::BlockStart { thinking: true } => self.says = Some(false),
                        Delta::Thinking(text) => {
                            self.says = self.says.map(|says| says || !text.is_empty());
                        }
                        Delta::BlockEnd => {
                            let took = ms - std::mem::replace(&mut self.before, ms);
                            if self.says.take() == Some(true) {
                                let took = Delta::Thought(Duration::from_millis(took));
                                self.events.send(driver::Event::Delta(took)).unwrap();
                            }
                        }
                        _ => {}
                    }
                    driver::Event::Delta(delta)
                }
            };
            self.events.send(event).unwrap();
            self.shell.tick(self.at(ms));
        }
    }

    /// Ends the Turn `ms` after its start.
    pub(super) fn end(self, ms: u64) -> Shell<'a> {
        let now = self.at(ms);
        let mut shell = self.shell;
        self.events.send(self.ended).unwrap();
        shell.tick(now);
        assert!(!shell.conversation.busy());
        shell
    }

    /// The spinner row's bracket `ms` after the Turn's start, without its time.
    pub(super) fn note(&self, ms: u64) -> String {
        let row = self.shell.conversation.spinner(self.at(ms)).unwrap();
        let open = row.find('(').unwrap_or_else(|| panic!("no bracket: {row}"));
        let note = row[open + 1..].trim_end_matches(')');
        note.split_once(" · ").map_or("", |(_, rest)| rest).into()
    }

    /// The rows of the running Turn's group `ms` after the Turn's start.
    pub(super) fn group(&self, ms: u64) -> Vec<String> {
        let group = self
            .shell
            .conversation
            .group(self.at(ms), WIDTH, self.shell.transcript.last());
        group.map_or_else(Vec::new, |group| group.rows)
    }
}

/// A thinking block's start, as the Anthropic adapter reports it.
fn thinks() -> [Piece; 2] {
    [
        Piece::Event(Event::BlockStart),
        Piece::Delta(Delta::BlockStart { thinking: true }),
    ]
}

/// A thinking delta of `text` that carries an estimate, or none.
fn thought(text: &str, estimated_tokens: Option<f64>) -> [Piece; 2] {
    let text = text.to_owned();
    [
        Piece::Delta(Delta::Thinking(text.clone())),
        Piece::Event(Event::Thinking {
            text,
            estimated_tokens,
        }),
    ]
}

/// A text block's start and its text.
fn says(text: &str) -> [Piece; 3] {
    [
        Piece::Event(Event::BlockStart),
        Piece::Delta(Delta::BlockStart { thinking: false }),
        Piece::Delta(Delta::Text(text.into())),
    ]
}

/// two-requests: each estimate counts at once though no text comes, the number runs up to it,
/// and a thinking block without text draws no group, not once the text block collapsed it either.
#[test]
fn estimates_count_and_thinking_without_text_draws_no_group() {
    let mut script = Vec::from(thinks());
    script.extend(thought("", Some(130.0)));
    script.extend(thought("", Some(130.0)));
    script.push(Piece::Delta(Delta::BlockEnd));
    script.extend(says(&"abcd".repeat(10)));
    script.push(Piece::Delta(Delta::BlockEnd));
    let mut boot = Boot::default();
    let mut turn = Paced::new(&mut boot, script);
    turn.take(1_000, 2);
    assert_eq!(turn.note(1_100), "thinking");
    turn.take(2_000, 2);
    assert_eq!(turn.note(4_000), "↓ 130 tokens · thinking");
    turn.take(4_000, 2);
    let running = turn.note(4_200);
    let shown = running.split(' ').nth(1).unwrap().parse::<u64>().unwrap();
    assert!((131..260).contains(&shown), "{running}");
    assert_eq!(turn.note(6_000), "↓ 260 tokens · thinking");

    turn.take(6_000, 1);
    assert_eq!(turn.group(7_000), Vec::<String>::new());
    assert_eq!(turn.note(7_000), "↓ 260 tokens · thinking");
    turn.take(8_000, 3);
    assert_eq!(turn.note(9_900), "↓ 270 tokens · thought for 7s");
    assert_eq!(turn.note(10_100), "↓ 270 tokens");
    turn.take(10_100, 1);
    let rows = turn.shell.screen();
    assert!(!rows.iter().any(|row| row.contains("Thought")), "{rows:#?}");
}

/// other-thinking: the time of a thinking block that has text goes on while the thinking lasts,
/// also over a thinking block that says nothing, and is the block's own again once text comes.
#[test]
fn the_thinking_group_counts_on_until_other_content_comes() {
    let mut script = Vec::from(thinks());
    script.extend(thought("I look at the note first, ok.", None));
    script.push(Piece::Delta(Delta::BlockEnd));
    script.extend(thinks());
    script.push(Piece::Event(Event::Signature("c".repeat(1_600))));
    script.push(Piece::Delta(Delta::BlockEnd));
    script.push(Piece::Event(Event::Block(Box::new(Part {
        message_id: "msg".into(),
        model: "model".into(),
        request_id: None,
        usage: Usage::default(),
        started_usage: None,
        block: Block::Thinking {
            thinking: String::new(),
            signature: "c".repeat(1_600),
            duration: Duration::ZERO,
        },
    }))));
    script.extend(says("DONE"));
    let mut boot = Boot::default();
    let mut turn = Paced::new(&mut boot, script);
    turn.take(1_000, 4);
    assert_eq!(turn.group(1_100), Vec::<String>::new());
    turn.take(6_100, 1);
    let title = |turn: &Paced, ms| turn.group(ms)[0].chars().skip(2).collect::<String>();
    assert_eq!(title(&turn, 6_200), "Thinking for 6s…");
    assert_eq!(title(&turn, 9_200), "Thinking for 9s…");
    turn.take(9_500, 5);
    assert_eq!(turn.note(12_500), "↓ 308 tokens · still thinking");
    let rows = turn.group(12_200);
    assert!(rows[0].ends_with("Thinking for 12s…"), "{rows:#?}");
    assert_eq!(rows[1], "  ⎿  I look at the note first, ok.");
    turn.take(13_000, 3);
    assert_eq!(title(&turn, 13_100), "Thinking for 6s…");
}

/// short-thinking and long-thinking: the row says that the Model thinks for two seconds at
/// least, then for two how long it did, a second at least; and its words change as it goes on.
#[test]
fn the_thinking_note_is_held_and_changes_as_the_thinking_goes_on() {
    let mut script = Vec::from(thinks());
    script.push(Piece::Delta(Delta::BlockEnd));
    script.extend(says("DONE"));
    let mut boot = Boot::default();
    let mut turn = Paced::new(&mut boot, script);
    turn.take(1_000, 2);
    for (ms, words) in [
        (10_900, "thinking"),
        (11_100, "still thinking"),
        (21_100, "thinking more"),
        (31_100, "thinking some more"),
        (46_100, "deep in thought"),
    ] {
        assert_eq!(turn.note(ms), words);
    }
    turn.take(1_200, 4);
    assert_eq!(turn.note(2_900), "↓ 1 tokens · thinking");
    assert_eq!(turn.note(3_100), "↓ 1 tokens · thought for 1s");
    assert_eq!(turn.note(4_900), "↓ 1 tokens · thought for 1s");
    assert_eq!(turn.note(5_100), "↓ 1 tokens");
}
