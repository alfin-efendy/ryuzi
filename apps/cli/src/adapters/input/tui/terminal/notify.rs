//! The notifications the shell sends through the channel `preferredNotifChannel` names, as
//! fixtures/terminal/notifications-120x40.json records them: 6 s after a permission prompt's
//! frame while it still waits, and `messageIdleNotifThresholdMs` after a Turn's end while the
//! shell waits for input. The texts name Ryuzi where the reference names its product (ADR 0003).

use std::env;
use std::hash::{BuildHasher, RandomState};
use std::path::Path;
use std::time::{Duration, Instant};

use crate::adapters::output::{profile, settings};
use crate::domain::terminal;

/// How long a permission prompt waits before its notification.
const PERMISSION_AFTER: Duration = Duration::from_millis(6000);
/// `messageIdleNotifThresholdMs` when the global state file does not set it.
const IDLE_AFTER: Duration = Duration::from_millis(60_000);
const TITLE: &str = "Ryuzi";
const PERMISSION: &str = "Ryuzi needs your permission";
const IDLE: &str = "Ryuzi is waiting for your input";

/// A channel that writes something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Channel {
    ITerm2,
    ITerm2WithBell,
    Kitty,
    Ghostty,
    Bell,
}

/// The channel of the setting `value` in the terminal `identity` names. `auto`, an unset value
/// and a value outside the list follow the terminal; `notifications_disabled` writes nothing.
pub(super) fn channel(value: Option<&str>, identity: Option<&str>) -> Option<Channel> {
    match value {
        Some("iterm2") => Some(Channel::ITerm2),
        Some("iterm2_with_bell") => Some(Channel::ITerm2WithBell),
        Some("kitty") => Some(Channel::Kitty),
        Some("ghostty") => Some(Channel::Ghostty),
        Some("terminal_bell") => Some(Channel::Bell),
        Some("notifications_disabled") => None,
        _ => match identity {
            Some("iTerm.app") => Some(Channel::ITerm2),
            Some("kitty") => Some(Channel::Kitty),
            Some("ghostty") => Some(Channel::Ghostty),
            _ => None,
        },
    }
}

/// What `channel` writes for the notification `message`; `id` numbers a kitty notification.
pub(super) fn sequence(channel: Channel, message: &str, id: u32) -> String {
    match channel {
        Channel::ITerm2 => format!("\x1b]9;{message}\x07"),
        Channel::ITerm2WithBell => format!("\x1b]9;{message}\x07\x07"),
        Channel::Kitty => format!(
            "\x1b]99;i={id}:d=0:p=title;{TITLE}\x1b\\\x1b]99;i={id}:p=body;{message}\x1b\\\
             \x1b]99;i={id}:d=1:a=focus;\x1b\\"
        ),
        Channel::Ghostty => format!("\x1b]777;notify;{TITLE};{message}\x07"),
        Channel::Bell => "\x07".into(),
    }
}

/// The notifications of a permission prompt that waits and of the wait for input after a Turn.
pub struct Notifier {
    channel: Option<Channel>,
    idle_after: Duration,
    /// When the permission prompt's frame was first drawn, until its notification is sent.
    asked: Option<Instant>,
    /// Whether the open prompt was notified.
    asked_sent: bool,
    /// When the last Turn ended, until its notification is sent or another Turn starts.
    idle: Option<Instant>,
    busy: bool,
}

impl Notifier {
    /// The channel and the idle wait of the settings of `workspace` and the global state file.
    pub fn start(workspace: &Path) -> Notifier {
        let value = settings::notification_channel(workspace);
        let identity = terminal::identity(|name| env::var(name).ok());
        Notifier::new(
            channel(value.as_deref(), identity.as_deref()),
            profile::idle_notification_threshold().map_or(IDLE_AFTER, Duration::from_millis),
        )
    }

    pub(super) fn new(channel: Option<Channel>, idle_after: Duration) -> Notifier {
        Notifier {
            channel,
            idle_after,
            asked: None,
            asked_sent: false,
            idle: None,
            busy: false,
        }
    }

    /// The sequence due at `now`, after a frame of a Turn that is `busy` and a permission prompt
    /// that is `asking`, or an empty string.
    pub fn update(&mut self, busy: bool, asking: bool, now: Instant) -> String {
        if busy {
            self.idle = None;
        } else if self.busy {
            self.idle = Some(now);
        }
        self.busy = busy;
        if !asking {
            self.asked = None;
            self.asked_sent = false;
        } else if self.asked.is_none() && !self.asked_sent {
            self.asked = Some(now);
        }
        let Some(channel) = self.channel else {
            return String::new();
        };
        let mut written = String::new();
        if self.asked.is_some_and(|at| now >= at + PERMISSION_AFTER) {
            self.asked = None;
            self.asked_sent = true;
            written.push_str(&sequence(channel, PERMISSION, kitty_id()));
        }
        if self.idle.is_some_and(|at| now >= at + self.idle_after) {
            self.idle = None;
            written.push_str(&sequence(channel, IDLE, kitty_id()));
        }
        written
    }

    /// When the next notification is due, while one waits.
    pub fn deadline(&self) -> Option<Instant> {
        self.channel?;
        let asked = self.asked.map(|at| at + PERMISSION_AFTER);
        let idle = self.idle.map(|at| at + self.idle_after);
        asked.into_iter().chain(idle).min()
    }
}

/// A kitty notification's number: below 10000, as the reference draws it.
fn kitty_id() -> u32 {
    (RandomState::new().hash_one(Instant::now()) % 10_000) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_and_the_terminal_choose_the_channel() {
        assert_eq!(channel(Some("iterm2"), None), Some(Channel::ITerm2));
        assert_eq!(
            channel(Some("iterm2_with_bell"), Some("kitty")),
            Some(Channel::ITerm2WithBell)
        );
        assert_eq!(channel(Some("kitty"), None), Some(Channel::Kitty));
        assert_eq!(channel(Some("ghostty"), None), Some(Channel::Ghostty));
        assert_eq!(channel(Some("terminal_bell"), None), Some(Channel::Bell));
        assert_eq!(
            channel(Some("notifications_disabled"), Some("iTerm.app")),
            None
        );
        for value in [None, Some("auto"), Some("desktop")] {
            assert_eq!(channel(value, None), None);
            assert_eq!(channel(value, Some("windows-terminal")), None);
            assert_eq!(channel(value, Some("iTerm.app")), Some(Channel::ITerm2));
            assert_eq!(channel(value, Some("kitty")), Some(Channel::Kitty));
            assert_eq!(channel(value, Some("ghostty")), Some(Channel::Ghostty));
        }
    }

    /// Every recorded launch, `auto` in each terminal of the identity's recording included: the
    /// channel its setting and its variables choose writes its recorded strings and bells.
    #[test]
    fn each_recorded_launch_chooses_its_channel() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../../tests/fixtures/terminal/notifications-120x40.json"
        ))
        .unwrap();
        let launches = fixture["launches"].as_array().unwrap();
        assert!(launches.len() >= 70);
        for launch in launches {
            let name = launch["name"].as_str().unwrap();
            let value = launch["userSettings"]["preferredNotifChannel"].as_str();
            let identity =
                terminal::identity(|variable| launch["env"][variable].as_str().map(str::to_owned));
            let expected: Vec<String> = launch["writes"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|write| write["phase"] == "permission")
                .map(|write| match write["osc"].as_str() {
                    Some(osc) => format!(
                        "\x1b]{}{}",
                        osc.replace("Claude Code", TITLE)
                            .replace("Claude ", "Ryuzi ")
                            .replace("{id}", "7"),
                        if write["terminator"] == "ST" {
                            "\x1b\\"
                        } else {
                            "\x07"
                        }
                    ),
                    None => "\x07".to_owned(),
                })
                .collect();
            let ours = channel(value, identity.as_deref())
                .map(|channel| sequence(channel, PERMISSION, 7))
                .unwrap_or_default();
            assert_eq!(ours, expected.concat(), "{name}");
        }
    }

    #[test]
    fn the_sequences_are_the_recorded_ones() {
        assert_eq!(
            sequence(Channel::ITerm2WithBell, PERMISSION, 0),
            "\x1b]9;Ryuzi needs your permission\x07\x07"
        );
        assert_eq!(
            sequence(Channel::Kitty, IDLE, 42),
            "\x1b]99;i=42:d=0:p=title;Ryuzi\x1b\\\
             \x1b]99;i=42:p=body;Ryuzi is waiting for your input\x1b\\\
             \x1b]99;i=42:d=1:a=focus;\x1b\\"
        );
        assert_eq!(
            sequence(Channel::Ghostty, IDLE, 0),
            "\x1b]777;notify;Ryuzi;Ryuzi is waiting for your input\x07"
        );
        assert!(kitty_id() < 10_000);
    }

    #[test]
    fn a_waiting_prompt_and_an_idle_shell_are_notified_once() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut notifier = Notifier::new(Some(Channel::Bell), Duration::from_millis(4000));
        assert_eq!(notifier.update(true, false, at(0)), "");
        assert_eq!(notifier.update(true, true, at(100)), "");
        assert_eq!(notifier.deadline(), Some(at(6100)));
        assert_eq!(notifier.update(true, true, at(6099)), "");
        assert_eq!(notifier.update(true, true, at(6100)), "\x07");
        assert_eq!(notifier.update(true, true, at(9000)), "");
        assert_eq!(notifier.deadline(), None);
        assert_eq!(notifier.update(true, false, at(9500)), "");
        assert_eq!(notifier.update(false, false, at(10_000)), "");
        assert_eq!(notifier.deadline(), Some(at(14_000)));
        assert_eq!(notifier.update(false, false, at(14_000)), "\x07");
        assert_eq!(notifier.update(false, false, at(30_000)), "");
        assert_eq!(notifier.deadline(), None);
    }

    #[test]
    fn an_answered_prompt_and_a_new_turn_cancel_their_notifications() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut notifier = Notifier::new(Some(Channel::Bell), Duration::from_millis(4000));
        notifier.update(true, true, at(0));
        assert_eq!(notifier.update(true, false, at(5000)), "");
        assert_eq!(notifier.update(false, false, at(5500)), "");
        assert_eq!(notifier.update(true, false, at(7000)), "");
        assert_eq!(notifier.update(true, false, at(20_000)), "");
        let mut silent = Notifier::new(None, Duration::from_millis(4000));
        silent.update(true, true, at(0));
        assert_eq!(silent.update(true, true, at(7000)), "");
        assert_eq!(silent.deadline(), None);
    }
}
