//! An account's own limit, as a Provider's refusal proves it, and the words a person reads about
//! it: its name, when it resets, and how long that is (ADR 0101).

/// The limit of its account that a request reached.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reached {
    /// What the limit is called, before the word "limit", when the reply named one of those known
    /// ([`window`]).
    pub window: Option<&'static str>,
    /// When it resets, in seconds since the Unix epoch, when the reply told.
    pub reset: Option<u64>,
    /// That moment as a person reads it ([`when`]).
    pub at: Option<String>,
}

impl Reached {
    /// The one Model family it is the limit of, so that the account still serves the others.
    pub fn family(&self) -> Option<&'static str> {
        match self.window? {
            "weekly Opus" => Some("opus"),
            "weekly Sonnet" => Some("sonnet"),
            _ => None,
        }
    }

    /// What an error says after the Provider's own `message`: the limit and its reset, as far as
    /// the reply gave them and the message does not tell the time itself.
    pub fn sentence(&self, message: &str) -> String {
        let at = (self.at.as_ref()).filter(|_| !message.contains("ry again at "));
        let said = match (self.window, at) {
            (Some(window), Some(at)) => {
                format!("The account's {window} limit is reached. It resets {at}.")
            }
            (Some(window), None) => format!("The account's {window} limit is reached."),
            (None, Some(at)) => format!("The account's limit resets {at}."),
            (None, None) => return String::new(),
        };
        let ended = message.is_empty() || message.ends_with(['.', '!', '?', '…']);
        format!("{}{said}", if ended { " " } else { ". " })
    }
}

/// Whether `model` is of the family that [`Reached::family`] names.
pub fn is_of(model: &str, family: &str) -> bool {
    model
        .split('-')
        .any(|word| word.eq_ignore_ascii_case(family))
}

/// The line of a move from the account labelled `from`, which reached a limit, to `to`: with what
/// is known of the limit.
pub fn moved(from: &str, reached: &Reached, to: &str) -> String {
    match (reached.window, &reached.at) {
        (Some(window), Some(at)) => {
            format!("{from} reached its {window} limit, which resets {at}. Going on with {to}.")
        }
        (Some(window), None) => format!("{from} reached its {window} limit. Going on with {to}."),
        (None, Some(at)) => {
            format!("{from} reached its limit, which resets {at}. Going on with {to}.")
        }
        (None, None) => format!("{from} reached its limit. Going on with {to}."),
    }
}

/// What a line calls the account labelled `to` that goes on, on `extra` usage, which is billed, when
/// its plan is used up too.
pub fn goes_on(to: &str, extra: bool) -> String {
    match extra {
        true => format!("{to}, on extra usage"),
        false => to.to_owned(),
    }
}

/// The line of a move on from `from`, which was to take over and refused.
pub fn passed_over(from: &str, to: &str) -> String {
    format!("{from} could not take over, check it in /connect. Going on with {to}.")
}

/// The line of a move on from `from`, whose sign-in could not be renewed for now or whose Provider
/// was not reached.
pub fn not_ready(from: &str, to: &str) -> String {
    format!("{from} could not be reached for now. Going on with {to}.")
}

/// What a request to OpenCode Go for a Model that the account does not list ends with.
pub const GO_LACKS_MODEL: &str = "OpenCode Go model unavailable. Reload /model.";

/// How many seconds after its reset an account is tried again: the Provider's clock and this one's
/// are not the same.
pub const MARGIN: u64 = 5;
/// The wait after a refusal that told no reset, and after a reset that proved wrong. It doubles
/// with each further refusal in a row, up to the longest.
const FIRST_WAIT: u64 = 60;
const LONGEST_WAIT: u64 = 1800;

/// The refusals of an account in a row, at its limit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Refusals {
    refused: bool,
    /// How many of them told no reset ahead, or came after one that proved wrong.
    wrong: u32,
}

impl Refusals {
    /// Counts one more refusal at `now`, whose limit resets at `reset` as far as the reply told, and
    /// returns when the account is tried again.
    pub fn due(&mut self, reset: Option<u64>, now: u64) -> u64 {
        let ahead = reset.filter(|reset| *reset > now);
        // The first refusal's reset is believed.
        if self.refused || ahead.is_none() {
            self.wrong = self.wrong.saturating_add(1);
        }
        self.refused = true;
        let wait = match self.wrong {
            0 => 0,
            n => (FIRST_WAIT << (n - 1).min(5)).min(LONGEST_WAIT),
        };
        ahead.unwrap_or(now).max(now.saturating_add(wait)) + MARGIN
    }
}

/// What the limit that a Provider claims as `claim` is called: Claude's claims, OpenCode Go's
/// names, and the minutes a ChatGPT limit's window ends its claim with.
pub fn window(claim: &str) -> Option<&'static str> {
    match claim {
        "five_hour" | "5 hour" => Some("five-hour"),
        "seven_day" | "weekly" => Some("weekly"),
        "seven_day_opus" => Some("weekly Opus"),
        "seven_day_sonnet" => Some("weekly Sonnet"),
        "overage" => Some("usage credit"),
        "monthly" => Some("monthly"),
        _ => match claim.rsplit(' ').next()? {
            "300-minute" => Some("five-hour"),
            "10080-minute" => Some("weekly"),
            _ => None,
        },
    }
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The moment `at` as a sentence takes it, in the local time that is `offset_ms` ahead of UTC at a
/// moment in milliseconds: 'at 13:30' on the day of `now`, else '30 Dec 02:00'. Both moments are in
/// seconds since the Unix epoch.
pub fn when(at: u64, now: u64, offset_ms: impl Fn(i64) -> i64) -> String {
    let local = |seconds: u64| {
        let seconds = i64::try_from(seconds).unwrap_or_default();
        let ahead = offset_ms(seconds.saturating_mul(1000)).div_euclid(1000);
        time::OffsetDateTime::from_unix_timestamp(seconds.saturating_add(ahead))
            .unwrap_or(time::OffsetDateTime::UNIX_EPOCH)
    };
    let (at, now) = (local(at), local(now));
    let clock = format!("{:02}:{:02}", at.hour(), at.minute());
    if at.date() == now.date() {
        return format!("at {clock}");
    }
    let month = MONTHS[usize::from(u8::from(at.month())) - 1];
    format!("{} {month} {clock}", at.day())
}

/// A wait of `seconds` as a person reads it: '2 d 3 h', '2 h 10 min', '10 min' or '45 s', the
/// last part rounded up.
pub fn wait(seconds: u64) -> String {
    let minutes = seconds.div_ceil(60);
    match (minutes / 60, minutes % 60) {
        _ if seconds < 60 => format!("{seconds} s"),
        (0, minutes) => format!("{minutes} min"),
        (hours, minutes) if hours < 24 => format!("{hours} h {minutes} min"),
        _ => {
            let hours = seconds.div_ceil(3600);
            format!("{} d {} h", hours / 24, hours % 24)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 3600;
    /// 2026-12-27 04:20 UTC.
    const NOW: u64 = 1_798_345_200;

    fn reached(claim: &str, at: Option<&str>) -> Reached {
        Reached {
            window: window(claim),
            reset: None,
            at: at.map(str::to_owned),
        }
    }

    #[test]
    fn a_limit_is_named_only_when_the_reply_names_a_known_one() {
        for (claim, name) in [
            ("five_hour", Some("five-hour")),
            ("seven_day", Some("weekly")),
            ("seven_day_opus", Some("weekly Opus")),
            ("codex plus 300-minute", Some("five-hour")),
            ("codex 10080-minute", Some("weekly")),
            ("codex 15-minute", None),
            ("5 hour", Some("five-hour")),
            ("monthly", Some("monthly")),
            ("something_new", None),
            ("", None),
        ] {
            assert_eq!(window(claim), name, "{claim}");
        }
        assert_eq!(reached("seven_day_opus", None).family(), Some("opus"));
        assert_eq!(reached("seven_day", None).family(), None);
        assert!(is_of("claude-opus-5-5", "opus") && !is_of("claude-sonnet-5", "opus"));
    }

    /// Local time, and the date only when it is not today: seven hours ahead of UTC it is 11:20.
    #[test]
    fn a_moment_is_told_in_local_time_with_its_date_only_on_another_day() {
        let east = |_| 7 * 3_600_000;
        assert_eq!(when(NOW + 2 * HOUR, NOW, east), "at 13:20");
        assert_eq!(when(NOW + 13 * HOUR, NOW, east), "28 Dec 00:20");
        assert_eq!(when(NOW + 13 * HOUR, NOW, |_| 0), "at 17:20");
        assert_eq!(when(NOW + 6 * 24 * HOUR, NOW, east), "2 Jan 11:20");
    }

    #[test]
    fn a_wait_is_told_in_its_two_largest_parts() {
        for (seconds, said) in [
            (0, "0 s"),
            (45, "45 s"),
            (60, "1 min"),
            (61, "2 min"),
            (59 * 60 + 1, "1 h 0 min"),
            (2 * HOUR + 599, "2 h 10 min"),
            (24 * HOUR, "1 d 0 h"),
            (3 * 24 * HOUR + HOUR + 1, "3 d 2 h"),
        ] {
            assert_eq!(wait(seconds), said, "{seconds}");
        }
    }

    /// A known reset is believed once. After that, and without one, each try waits longer than the
    /// one before, however soon the Provider says the next reset is.
    #[test]
    fn a_reset_that_is_missing_or_proves_wrong_leads_to_a_growing_wait() {
        let mut known = Refusals::default();
        assert_eq!(known.due(Some(NOW + HOUR), NOW), NOW + HOUR + MARGIN);
        assert_eq!(known.due(Some(NOW + 1), NOW), NOW + 60 + MARGIN);
        assert_eq!(known.due(Some(NOW + HOUR), NOW), NOW + HOUR + MARGIN);
        assert_eq!(known.due(Some(NOW - 1), NOW), NOW + 240 + MARGIN);
        let mut unknown = Refusals::default();
        let waits: Vec<u64> = (0..7)
            .map(|_| unknown.due(None, NOW) - NOW - MARGIN)
            .collect();
        assert_eq!(waits, [60, 120, 240, 480, 960, 1800, 1800]);
    }

    /// An error names what the reply gave, once, whatever the Provider's message ends with.
    #[test]
    fn an_error_names_the_limit_and_its_reset_as_far_as_they_are_known() {
        let weekly = reached("seven_day", Some("30 Dec 02:00"));
        assert_eq!(
            weekly.sentence("Too much."),
            " The account's weekly limit is reached. It resets 30 Dec 02:00."
        );
        assert_eq!(
            weekly.sentence("Try again at 2:00 AM."),
            " The account's weekly limit is reached."
        );
        assert_eq!(
            reached("", Some("at 13:30")).sentence("rate limited"),
            ". The account's limit resets at 13:30."
        );
        assert_eq!(reached("", None).sentence("rate limited"), "");
    }

    /// The line of a move, as far as the limit is known. The longest usual one is no longer than two
    /// rows of 60 columns.
    #[test]
    fn a_move_is_one_plain_line() {
        let line = moved(
            "alfin3",
            &reached("seven_day", Some("30 Dec 02:00")),
            "alfin2",
        );
        assert_eq!(
            line,
            "alfin3 reached its weekly limit, which resets 30 Dec 02:00. Going on with alfin2."
        );
        assert!(line.len() <= 120);
        for (limit, said) in [
            (
                reached("five_hour", Some("at 13:30")),
                "a reached its five-hour limit, which resets at 13:30. Going on with b.",
            ),
            (
                reached("weekly", None),
                "a reached its weekly limit. Going on with b.",
            ),
            (
                reached("", Some("at 13:30")),
                "a reached its limit, which resets at 13:30. Going on with b.",
            ),
            (reached("", None), "a reached its limit. Going on with b."),
        ] {
            assert_eq!(moved("a", &limit, "b"), said);
        }
    }
}
