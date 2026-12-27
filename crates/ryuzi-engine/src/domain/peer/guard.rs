//! What a Session drops of what its peers send, before a message reaches the Model
//! (f12-background-and-delegated-work R20): messages over a rate, a repeated one, a relay loop
//! and what no longer fits its queue, counted per sender. The limits are the reference's
//! (chunk-cappy2yf.js `Y`, `Bja` and `He`, applied as chunk-apeq4vjx.js `od` does), read from
//! its source and not measured.

use std::collections::VecDeque;

use super::QUEUED;

/// How long a sender waits for one more message, once it has used up its [`BURST`].
const REFILL_MS: u64 = 2_000;
/// How many messages a sender may send at once.
const BURST: u64 = 30;
/// How long the last admitted body counts as the same message again.
const REPEATED_MS: u64 = 30_000;
/// How often a message may have passed through this Session before it is a loop.
const OWN_HOPS: usize = 10;
/// The longest chain of Sessions a message may have passed.
const CHAIN: usize = 28;
/// How many senders are followed; one more displaces the one quiet the longest.
const SENDERS: usize = 256;

/// Why a message was dropped (chunk-cappy2yf.js `De`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropReason {
    RateLimited,
    Duplicate,
    HopLoop,
    HopRunaway,
    QueueFull,
}

impl DropReason {
    const ALL: [DropReason; 5] = [
        DropReason::RateLimited,
        DropReason::Duplicate,
        DropReason::HopLoop,
        DropReason::HopRunaway,
        DropReason::QueueFull,
    ];

    /// The reason's name in a receipt.
    pub fn word(self) -> &'static str {
        match self {
            DropReason::RateLimited => "rate-limited",
            DropReason::Duplicate => "duplicate",
            DropReason::HopLoop => "hop-loop",
            DropReason::HopRunaway => "hop-runaway",
            DropReason::QueueFull => "queue-full",
        }
    }

    pub fn parse(word: &str) -> Option<DropReason> {
        DropReason::ALL
            .into_iter()
            .find(|reason| reason.word() == word)
    }
}

/// A message about to be given to the Model.
#[derive(Debug, Clone, Copy)]
pub struct Incoming<'a> {
    /// Whom it is counted for; one that names no one is not counted.
    pub sender: Option<&'a str>,
    pub body: &'a str,
    /// The Sessions that passed it on, as its wrapper names them.
    pub chain: &'a [String],
    /// How this Session is named in a chain.
    pub own: &'a str,
    /// How many admitted messages the Model does not have yet.
    pub waiting: usize,
}

/// What one sender sent lately.
#[derive(Debug)]
struct Sender {
    name: String,
    /// What is left of its burst, as the time that gives it back.
    credit: u64,
    /// When `credit` was last counted.
    counted: u64,
    /// The last admitted body and when it came.
    last: Option<(String, u64)>,
}

/// What each sender sent lately, the one quiet the longest first.
#[derive(Debug, Default)]
pub struct Guard {
    senders: VecDeque<Sender>,
}

impl Guard {
    /// Whether `message`, which came at `now`, goes on to the Model.
    pub fn admit(&mut self, message: &Incoming, now: u64) -> Result<(), DropReason> {
        if message.chain.len() > CHAIN {
            return Err(DropReason::HopRunaway);
        }
        let own = message.chain.iter().filter(|hop| *hop == message.own);
        if own.count() >= OWN_HOPS {
            return Err(DropReason::HopLoop);
        }
        if let Some(name) = message.sender {
            self.sender(name, now).admit(message.body, now)?;
        }
        if message.waiting >= QUEUED {
            return Err(DropReason::QueueFull);
        }
        Ok(())
    }

    /// The sender `name`, as the one heard of last.
    fn sender(&mut self, name: &str, now: u64) -> &mut Sender {
        let known = (self.senders.iter())
            .position(|sender| sender.name == name)
            .and_then(|at| self.senders.remove(at));
        if known.is_none() && self.senders.len() >= SENDERS {
            self.senders.pop_front();
        }
        self.senders.push_back(known.unwrap_or_else(|| Sender {
            name: name.to_owned(),
            credit: BURST * REFILL_MS,
            counted: now,
            last: None,
        }));
        self.senders.back_mut().expect("the sender just added")
    }
}

impl Sender {
    fn admit(&mut self, body: &str, now: u64) -> Result<(), DropReason> {
        let repeated = (self.last.as_ref())
            .is_some_and(|(last, at)| last == body && now.saturating_sub(*at) < REPEATED_MS);
        if repeated {
            return Err(DropReason::Duplicate);
        }
        let earned = now.saturating_sub(self.counted);
        self.credit = (self.credit + earned).min(BURST * REFILL_MS);
        self.counted = self.counted.max(now);
        self.credit = (self.credit)
            .checked_sub(REFILL_MS)
            .ok_or(DropReason::RateLimited)?;
        self.last = Some((body.to_owned(), now));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: &str = "aaaaaaaaaaaaaaaaaaaaaaaa";
    const OTHER: &str = "bbbbbbbbbbbbbbbbbbbbbbbb";

    fn from<'a>(sender: &'a str, body: &'a str) -> Incoming<'a> {
        Incoming {
            sender: Some(sender),
            body,
            chain: &[],
            own: OWN,
            waiting: 0,
        }
    }

    /// Sends `count` different messages of `sender` at `now` and gives each one's verdict.
    fn burst(guard: &mut Guard, sender: &str, count: usize, now: u64) -> Vec<bool> {
        (0..count)
            .map(|n| {
                let body = format!("{now}-{n}");
                guard.admit(&from(sender, &body), now).is_ok()
            })
            .collect()
    }

    /// Thirty messages at once, then one more every two seconds.
    #[test]
    fn a_sender_has_thirty_messages_and_one_more_every_two_seconds() {
        let mut guard = Guard::default();
        assert_eq!(burst(&mut guard, "a", 30, 1_000), [true; 30]);
        assert_eq!(
            guard.admit(&from("a", "one too many"), 1_000),
            Err(DropReason::RateLimited)
        );
        // One millisecond short of the next one, and then the next one alone.
        assert_eq!(
            guard.admit(&from("a", "early"), 2_999),
            Err(DropReason::RateLimited)
        );
        assert_eq!(burst(&mut guard, "a", 2, 3_000), [true, false]);
        // A quiet minute gives all thirty back and no more.
        assert_eq!(burst(&mut guard, "a", 31, 603_000)[29..], [true, false]);
    }

    /// The limit is a sender's own, and so is what counts as repeated.
    #[test]
    fn each_sender_is_counted_alone() {
        let mut guard = Guard::default();
        burst(&mut guard, "a", 30, 0);
        assert_eq!(
            guard.admit(&from("a", "more"), 0),
            Err(DropReason::RateLimited)
        );
        assert_eq!(guard.admit(&from("b", "more"), 0), Ok(()));
        assert_eq!(guard.admit(&from("c", "more"), 0), Ok(()));
    }

    #[test]
    fn the_same_body_within_thirty_seconds_is_dropped() {
        let mut guard = Guard::default();
        assert_eq!(guard.admit(&from("a", "same"), 1_000), Ok(()));
        assert_eq!(
            guard.admit(&from("a", "same"), 30_999),
            Err(DropReason::Duplicate)
        );
        // The drop did not start the thirty seconds again.
        assert_eq!(guard.admit(&from("a", "same"), 31_000), Ok(()));
        // Only the last admitted body counts.
        assert_eq!(guard.admit(&from("a", "other"), 31_001), Ok(()));
        assert_eq!(guard.admit(&from("a", "same"), 31_002), Ok(()));
    }

    /// A repeated message costs its sender none of its thirty.
    #[test]
    fn a_repeated_message_is_not_counted_for_the_rate() {
        let mut guard = Guard::default();
        assert_eq!(guard.admit(&from("a", "same"), 0), Ok(()));
        for _ in 0..40 {
            assert_eq!(
                guard.admit(&from("a", "same"), 0),
                Err(DropReason::Duplicate)
            );
        }
        assert_eq!(burst(&mut guard, "a", 30, 0)[28..], [true, false]);
    }

    /// A message that names no sender is not counted, but a loop of it is still cut.
    #[test]
    fn a_nameless_message_is_dropped_only_for_its_chain_or_a_full_queue() {
        let mut guard = Guard::default();
        let nameless = Incoming {
            sender: None,
            ..from("", "same")
        };
        for _ in 0..40 {
            assert_eq!(guard.admit(&nameless, 0), Ok(()));
        }
        let chain = vec![OWN.to_owned(); 10];
        let looping = Incoming {
            chain: &chain,
            ..nameless
        };
        assert_eq!(guard.admit(&looping, 0), Err(DropReason::HopLoop));
        let behind = Incoming {
            waiting: 50,
            ..nameless
        };
        assert_eq!(guard.admit(&behind, 0), Err(DropReason::QueueFull));
    }

    #[test]
    fn a_message_that_passed_here_ten_times_is_a_loop() {
        let chain = |own: usize| {
            let mut chain = vec![OTHER.to_owned(); own];
            chain.extend(vec![OWN.to_owned(); own]);
            chain
        };
        let mut guard = Guard::default();
        let nine = chain(9);
        let passed = Incoming {
            chain: &nine,
            ..from("a", "nine")
        };
        assert_eq!(guard.admit(&passed, 0), Ok(()));
        let ten = chain(10);
        let looping = Incoming {
            chain: &ten,
            ..from("a", "ten")
        };
        assert_eq!(guard.admit(&looping, 0), Err(DropReason::HopLoop));
    }

    #[test]
    fn a_message_passed_on_more_than_twenty_eight_times_is_dropped() {
        let mut guard = Guard::default();
        let chain = vec![OTHER.to_owned(); 29];
        let long = |links: usize| Incoming {
            chain: &chain[..links],
            ..from("a", "relayed")
        };
        assert_eq!(guard.admit(&long(29), 0), Err(DropReason::HopRunaway));
        assert_eq!(guard.admit(&long(28), 0), Ok(()));
    }

    #[test]
    fn the_fifty_first_waiting_message_is_dropped() {
        let mut guard = Guard::default();
        let behind = |waiting: usize, body: &'static str| Incoming {
            waiting,
            ..from("a", body)
        };
        assert_eq!(guard.admit(&behind(49, "fits"), 0), Ok(()));
        assert_eq!(
            guard.admit(&behind(50, "full"), 0),
            Err(DropReason::QueueFull)
        );
    }

    /// The 257th sender displaces the one that has been quiet the longest, which then starts
    /// afresh; one heard of again stays.
    #[test]
    fn the_senders_followed_are_bounded() {
        let mut guard = Guard::default();
        burst(&mut guard, "quiet", 30, 0);
        burst(&mut guard, "loud", 30, 0);
        for n in 0..254 {
            assert_eq!(guard.admit(&from(&format!("s{n}"), "hi"), 0), Ok(()));
        }
        assert_eq!(
            guard.admit(&from("quiet", "still here"), 0),
            Err(DropReason::RateLimited)
        );
        assert_eq!(guard.admit(&from("new", "hi"), 0), Ok(()));
        assert_eq!(
            guard.admit(&from("quiet", "still here"), 0),
            Err(DropReason::RateLimited)
        );
        assert_eq!(guard.admit(&from("loud", "forgotten"), 0), Ok(()));
    }

    /// A held message is counted when it is released, and one that came before that after it.
    #[test]
    fn a_message_counted_late_gives_no_time_back_twice() {
        let mut guard = Guard::default();
        burst(&mut guard, "a", 30, 10_000);
        for now in [4_000, 10_000] {
            assert_eq!(
                guard.admit(&from("a", "more"), now),
                Err(DropReason::RateLimited)
            );
        }
    }

    #[test]
    fn a_reason_is_read_back_by_its_name() {
        for reason in DropReason::ALL {
            assert_eq!(DropReason::parse(reason.word()), Some(reason));
        }
        assert_eq!(DropReason::parse("other"), None);
    }
}
