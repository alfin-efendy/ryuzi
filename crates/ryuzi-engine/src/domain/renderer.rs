//! Which renderer a launch uses when its setting asks for the fullscreen one. A fullscreen launch
//! records itself as pending before its first frame and clears that record once it is healthy;
//! a record whose process is gone means a fullscreen start that failed, and counts as a strike
//! (fixtures/terminal/forced-kill-second-strike.json, fullscreen-pending-expiry.json and
//! reused-session-pid.json).

use std::time::Duration;

/// A fullscreen launch is healthy this long after its first frame.
pub const HEALTHY_AFTER: Duration = Duration::from_secs(10);
/// A pending record of this host whose process is alive is dropped after this many milliseconds.
pub const ALIVE_LIMIT_MS: u64 = 10 * 60 * 1000;
/// A pending record of another host or platform is dropped after this many milliseconds.
pub const FOREIGN_LIMIT_MS: u64 = 30 * 24 * 60 * 60 * 1000;
/// Strikes for one version that turn fullscreen off.
pub const STICKY_STRIKES: u32 = 2;

/// How the shell draws: in the alternate screen, or inline on the main screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Renderer {
    Fullscreen,
    Classic,
}

/// A fullscreen launch that has not yet turned healthy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub pid: u32,
    /// Milliseconds since the Unix epoch.
    pub started_at: u64,
    pub version: String,
    pub host: String,
    pub platform: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Strikes {
    pub count: u32,
    pub version: String,
}

/// Fullscreen turned off on this machine for `version`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disabled {
    pub version: String,
    pub at: u64,
    pub strikes: u32,
}

/// The boot record as the global state file keeps it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BootRecord {
    pub pending: Vec<Pending>,
    pub strikes: Option<Strikes>,
    pub disabled: Option<Disabled>,
}

/// The launch that reads the boot record.
#[derive(Debug, Clone, Copy)]
pub struct Launch<'a> {
    /// Milliseconds since the Unix epoch.
    pub now: u64,
    pub version: &'a str,
    pub host: &'a str,
    pub platform: &'a str,
    pub pid: u32,
}

/// What the boot record says about this launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing failed: the setting decides.
    Clear,
    /// A recent launch of this host is still starting.
    PendingAlive,
    /// A failed start: the classic renderer for this launch, with the first notice.
    Strike,
    /// A failed start that turned fullscreen off: the classic renderer, with the second notice.
    Tripped,
    /// Fullscreen is off on this machine: the classic renderer, silently.
    Disabled,
}

impl Verdict {
    /// Whether the launch uses the classic renderer even if its setting asks for fullscreen.
    pub fn classic(self) -> bool {
        matches!(self, Verdict::Strike | Verdict::Tripped | Verdict::Disabled)
    }
}

/// Reads the boot record at the start of `launch`: drops what has expired, counts the failed
/// starts and returns the record to keep with the verdict. `gone` tells whether a process id no
/// longer names a running process.
pub fn check(
    record: &BootRecord,
    launch: &Launch,
    gone: impl Fn(u32) -> bool,
) -> (BootRecord, Verdict) {
    let disabled = record
        .disabled
        .clone()
        .filter(|disabled| disabled.version == launch.version);
    let mut count = record
        .strikes
        .as_ref()
        .filter(|strikes| strikes.version == launch.version)
        .map_or(0, |strikes| strikes.count);
    let mut failed = 0;
    let mut alive = false;
    let mut pending = Vec::new();
    for entry in &record.pending {
        let age = launch.now.saturating_sub(entry.started_at);
        if entry.host != launch.host || entry.platform != launch.platform {
            // Another machine's launch: this one cannot tell whether it is running.
            if age <= FOREIGN_LIMIT_MS {
                pending.push(entry.clone());
            }
        } else if entry.pid == launch.pid || gone(entry.pid) {
            if entry.version == launch.version {
                failed += 1;
            }
        } else if age <= ALIVE_LIMIT_MS {
            alive = true;
            pending.push(entry.clone());
        }
    }
    let mut next = BootRecord {
        pending,
        strikes: None,
        disabled,
    };
    let verdict = if next.disabled.is_some() {
        Verdict::Disabled
    } else if failed > 0 {
        count += failed;
        if count >= STICKY_STRIKES {
            next.disabled = Some(Disabled {
                version: launch.version.into(),
                at: launch.now,
                strikes: count,
            });
            count = 0;
            Verdict::Tripped
        } else {
            Verdict::Strike
        }
    } else if alive {
        Verdict::PendingAlive
    } else {
        Verdict::Clear
    };
    next.strikes = (count > 0).then(|| Strikes {
        count,
        version: launch.version.into(),
    });
    (next, verdict)
}

/// The renderer variables that choose a renderer, as the process environment sets them.
#[derive(Debug, Clone, Copy, Default)]
pub struct Variables<'a> {
    /// `RYUZI_DISABLE_ALTERNATE_SCREEN`.
    pub disable_alternate_screen: Option<&'a str>,
    /// `RYUZI_NO_FLICKER`.
    pub no_flicker: Option<&'a str>,
}

/// Impressions of the fullscreen offer that the global state file counts, at most.
pub const OFFER_SEEN_LIMIT: u64 = 3;

/// Whether this launch offers a trial of the fullscreen renderer: only when
/// `RYUZI_FORCE_FULLSCREEN_UPSELL` is set to a true value, whatever the renderer, the `tui` setting
/// and the count of earlier impressions (fixtures/terminal/fullscreen-offer-120x40.json, launches
/// (d) and (e)). Ryuzi has no hosted flag that offers it otherwise.
pub fn offers_fullscreen(forced: Option<&str>) -> bool {
    forced.is_some_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

/// The count of impressions once the offer has been shown: one more, at most the limit; a count
/// already past it stays.
pub fn seen_after_impression(seen: u64) -> u64 {
    if seen < OFFER_SEEN_LIMIT {
        seen + 1
    } else {
        seen
    }
}

/// Whether `RYUZI_TUI_TRIAL` starts a trial of the fullscreen renderer, as the offer's
/// `Yes, try it` hands it to the launch it starts: only the value `fullscreen`.
pub fn is_trial(trial: Option<&str>) -> bool {
    trial == Some("fullscreen")
}

/// Whether a trial keeps the fullscreen renderer once it is healthy or ends cleanly: it drew in
/// the fullscreen renderer and the user settings hold no `tui` key.
pub fn keeps_trial(trial: bool, fullscreen: bool, tui_set: bool) -> bool {
    trial && fullscreen && !tui_set
}

/// The renderer the variables choose, ahead of the boot check and the `tui` setting; `None`
/// leaves the choice to those (fixtures/terminal/renderer-variables-120x40.json). The alternate
/// screen turned off, or flicker-free rendering turned off, is the classic renderer and is checked
/// first; flicker-free rendering turned on is the fullscreen one.
pub fn by_environment(variables: &Variables) -> Option<Renderer> {
    let value = |value: Option<&str>| value.map(|value| value.trim().to_ascii_lowercase());
    let disable = value(variables.disable_alternate_screen);
    let flicker = value(variables.no_flicker);
    let truthy =
        |value: &Option<String>| matches!(value.as_deref(), Some("1" | "true" | "yes" | "on"));
    let falsy =
        |value: &Option<String>| matches!(value.as_deref(), Some("0" | "false" | "no" | "off"));
    if truthy(&disable) || falsy(&flicker) {
        Some(Renderer::Classic)
    } else if truthy(&flicker) {
        Some(Renderer::Fullscreen)
    } else {
        None
    }
}

impl BootRecord {
    /// Records a fullscreen launch that is starting.
    pub fn arm(&mut self, entry: Pending) {
        self.pending.retain(|pending| pending.pid != entry.pid);
        self.pending.push(entry);
    }

    /// Clears the record of the launch `pid` once it is healthy or ends cleanly, and the strikes
    /// with it.
    pub fn disarm(&mut self, pid: u32) {
        self.pending.retain(|pending| pending.pid != pid);
        self.strikes = None;
    }

    /// Turns fullscreen back on, as /tui fullscreen does.
    pub fn reset(&mut self) {
        self.strikes = None;
        self.disabled = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000_000;
    const MINUTE: u64 = 60 * 1000;
    const DAY: u64 = 24 * 60 * MINUTE;
    const ALIVE: u32 = 100;
    const DEAD: u32 = 200;
    const OWN: u32 = 300;

    fn launch() -> Launch<'static> {
        Launch {
            now: NOW,
            version: "0.1.0",
            host: "here",
            platform: "windows",
            pid: OWN,
        }
    }

    fn pending(pid: u32, age: u64, host: &str) -> Pending {
        Pending {
            pid,
            started_at: NOW - age,
            version: "0.1.0".into(),
            host: host.into(),
            platform: "windows".into(),
        }
    }

    fn with(pending: Vec<Pending>) -> BootRecord {
        BootRecord {
            pending,
            ..BootRecord::default()
        }
    }

    fn gone(pid: u32) -> bool {
        pid != ALIVE
    }

    fn strikes(count: u32) -> Option<Strikes> {
        Some(Strikes {
            count,
            version: "0.1.0".into(),
        })
    }

    #[test]
    fn a_dead_entry_of_this_host_is_a_strike_whatever_its_age() {
        for age in [11 * MINUTE, 31 * DAY] {
            let (next, verdict) = check(&with(vec![pending(DEAD, age, "here")]), &launch(), gone);
            assert_eq!(verdict, Verdict::Strike, "age {age}");
            assert_eq!(next.pending, [], "age {age}");
            assert_eq!(next.strikes, strikes(1), "age {age}");
            assert_eq!(next.disabled, None);
        }
    }

    #[test]
    fn a_live_entry_is_kept_for_10_minutes_and_never_a_strike() {
        let young = with(vec![pending(ALIVE, 9 * MINUTE, "here")]);
        let (next, verdict) = check(&young, &launch(), gone);
        assert_eq!(verdict, Verdict::PendingAlive);
        assert_eq!(next, young);

        let old = with(vec![pending(ALIVE, 11 * MINUTE, "here")]);
        let (next, verdict) = check(&old, &launch(), gone);
        assert_eq!(verdict, Verdict::Clear);
        assert_eq!(next, BootRecord::default());
    }

    #[test]
    fn another_hosts_entries_expire_after_30_days_and_are_never_checked() {
        let record = with(vec![
            pending(ALIVE, 9 * MINUTE, "here"),
            pending(DEAD, 31 * DAY, "there"),
            pending(DEAD + 4, 29 * DAY, "there"),
        ]);
        let (next, verdict) = check(&record, &launch(), gone);
        assert_eq!(verdict, Verdict::PendingAlive);
        assert_eq!(
            next.pending,
            [
                pending(ALIVE, 9 * MINUTE, "here"),
                pending(DEAD + 4, 29 * DAY, "there")
            ]
        );
        assert_eq!(next.strikes, None);
    }

    #[test]
    fn another_platform_on_this_host_counts_as_another_machine() {
        let mut other = pending(DEAD, 29 * DAY, "here");
        other.platform = "linux".into();
        let (next, verdict) = check(&with(vec![other.clone()]), &launch(), gone);
        assert_eq!(verdict, Verdict::Clear);
        assert_eq!(next.pending, [other]);
    }

    #[test]
    fn a_second_strike_turns_fullscreen_off() {
        let record = BootRecord {
            pending: vec![pending(DEAD, MINUTE, "here")],
            strikes: strikes(1),
            disabled: None,
        };
        let (next, verdict) = check(&record, &launch(), gone);
        assert_eq!(verdict, Verdict::Tripped);
        assert_eq!(
            next,
            BootRecord {
                pending: vec![],
                strikes: None,
                disabled: Some(Disabled {
                    version: "0.1.0".into(),
                    at: NOW,
                    strikes: 2
                }),
            }
        );
    }

    #[test]
    fn turned_off_stays_off_for_its_version_only() {
        let off = BootRecord {
            disabled: Some(Disabled {
                version: "0.1.0".into(),
                at: NOW - 31 * DAY,
                strikes: 2,
            }),
            ..BootRecord::default()
        };
        let (next, verdict) = check(&off, &launch(), gone);
        assert_eq!(verdict, Verdict::Disabled);
        assert_eq!(next, off);

        let mut update = off.clone();
        update.disabled.as_mut().unwrap().version = "0.0.9".into();
        let (next, verdict) = check(&update, &launch(), gone);
        assert_eq!(verdict, Verdict::Clear);
        assert_eq!(next, BootRecord::default());
    }

    #[test]
    fn strikes_of_another_version_start_over() {
        let record = BootRecord {
            pending: vec![pending(DEAD, MINUTE, "here")],
            strikes: Some(Strikes {
                count: 1,
                version: "0.0.9".into(),
            }),
            disabled: None,
        };
        let (next, verdict) = check(&record, &launch(), gone);
        assert_eq!(verdict, Verdict::Strike);
        assert_eq!(next.strikes, strikes(1));
    }

    #[test]
    fn a_dead_entry_of_another_version_is_removed_without_a_strike() {
        let mut older = pending(DEAD, MINUTE, "here");
        older.version = "0.0.9".into();
        let (next, verdict) = check(&with(vec![older]), &launch(), gone);
        assert_eq!(verdict, Verdict::Clear);
        assert_eq!(next, BootRecord::default());
    }

    #[test]
    fn an_entry_naming_this_process_is_a_failed_start() {
        let (next, verdict) = check(&with(vec![pending(OWN, MINUTE, "here")]), &launch(), |_| {
            false
        });
        assert_eq!(verdict, Verdict::Strike);
        assert_eq!(next.pending, []);
    }

    #[test]
    fn a_healthy_or_clean_launch_clears_its_entry_and_the_strikes() {
        let mut record = BootRecord {
            pending: vec![pending(ALIVE, MINUTE, "here")],
            strikes: strikes(1),
            disabled: None,
        };
        record.arm(pending(OWN, 0, "here"));
        assert_eq!(record.pending.len(), 2);
        record.disarm(OWN);
        assert_eq!(
            record,
            BootRecord {
                pending: vec![pending(ALIVE, MINUTE, "here")],
                strikes: None,
                disabled: None,
            }
        );
    }

    #[test]
    fn the_variables_choose_before_the_boot_check_and_the_setting() {
        let chosen = |disable: Option<&str>, flicker: Option<&str>| {
            by_environment(&Variables {
                disable_alternate_screen: disable,
                no_flicker: flicker,
            })
        };
        assert_eq!(chosen(None, None), None);
        assert_eq!(chosen(Some("1"), None), Some(Renderer::Classic));
        assert_eq!(chosen(Some("1"), Some("1")), Some(Renderer::Classic));
        assert_eq!(chosen(None, Some("0")), Some(Renderer::Classic));
        assert_eq!(chosen(None, Some("1")), Some(Renderer::Fullscreen));
        assert_eq!(chosen(Some("0"), Some("1")), Some(Renderer::Fullscreen));
        assert_eq!(chosen(Some("0"), None), None);
        for value in ["true", " Yes ", "ON"] {
            assert_eq!(
                chosen(Some(value), None),
                Some(Renderer::Classic),
                "{value}"
            );
            assert_eq!(
                chosen(None, Some(value)),
                Some(Renderer::Fullscreen),
                "{value}"
            );
        }
        for value in ["false", " No ", "OFF"] {
            assert_eq!(
                chosen(None, Some(value)),
                Some(Renderer::Classic),
                "{value}"
            );
        }
        for value in ["", "2", "maybe"] {
            assert_eq!(chosen(Some(value), Some(value)), None, "{value}");
        }
    }

    #[test]
    fn only_the_forced_variable_offers_fullscreen() {
        assert!(!offers_fullscreen(None));
        for value in ["1", "true", " Yes ", "ON"] {
            assert!(offers_fullscreen(Some(value)), "{value}");
        }
        for value in ["", "0", "false", "no", "off", "2"] {
            assert!(!offers_fullscreen(Some(value)), "{value}");
        }
    }

    #[test]
    fn an_impression_counts_up_to_the_limit() {
        assert_eq!(seen_after_impression(0), 1);
        assert_eq!(seen_after_impression(2), 3);
        assert_eq!(seen_after_impression(3), 3);
        assert_eq!(seen_after_impression(7), 7);
        assert_eq!(seen_after_impression(u64::MAX), u64::MAX);
    }

    #[test]
    fn a_healthy_trial_is_kept_only_without_a_tui_key() {
        assert!(is_trial(Some("fullscreen")));
        for value in [None, Some("default"), Some("1"), Some("Fullscreen")] {
            assert!(!is_trial(value), "{value:?}");
        }
        assert!(keeps_trial(true, true, false));
        assert!(!keeps_trial(true, true, true));
        assert!(!keeps_trial(true, false, false));
        assert!(!keeps_trial(false, true, false));
    }

    #[test]
    fn only_failed_starts_choose_the_classic_renderer() {
        assert!(!Verdict::Clear.classic());
        assert!(!Verdict::PendingAlive.classic());
        assert!(Verdict::Strike.classic());
        assert!(Verdict::Tripped.classic());
        assert!(Verdict::Disabled.classic());
    }
}
