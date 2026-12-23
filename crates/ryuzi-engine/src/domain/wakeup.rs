//! The timing of a dynamic /loop's wake-up (F12 R74): the wait a ScheduleWakeup call gets and
//! when its prompt runs. The bounds and the times follow fixtures/background/wakeup-print.json and
//! chunk-3cxhyny5.js `P`.

const SHORTEST: i64 = 60;
const LONGEST: i64 = 3600;
/// How long before a prompt cache ends a wake-up it can still serve runs, in milliseconds.
const CACHE_LEAD: i64 = 15_000;
/// How long the Provider keeps a prompt cache, in milliseconds.
const CACHES: [i64; 2] = [300_000, 3_600_000];

/// The wait in whole seconds that `requested` seconds get, within the bounds, and whether the
/// bounds changed it.
pub fn delay(requested: f64) -> (i64, bool) {
    if requested.is_nan() {
        return (SHORTEST, true);
    }
    let rounded = requested.round();
    let kept = rounded.clamp(SHORTEST as f64, LONGEST as f64);
    (kept as i64, !requested.is_finite() || kept != rounded)
}

/// When a wake-up of `seconds` set at `now` runs, both times in milliseconds since the Unix epoch.
pub fn due(now: i64, seconds: i64) -> i64 {
    let wait = seconds * 1000;
    let mut at = (now + wait + 59_999).div_euclid(60_000) * 60_000;
    for cache in CACHES {
        if wait > cache {
            continue;
        }
        while at - now > cache - CACHE_LEAD && at - 60_000 >= now + SHORTEST * 1000 {
            at -= 60_000;
        }
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    /// wakeup-print.json, calls: the rounded value is kept within 60 and 3600, both ends of
    /// which stand as asked, and only a value the bounds moved is told as clamped (59.6 rounds
    /// to 60 and is not).
    #[test]
    fn a_wait_is_rounded_and_kept_within_its_bounds() {
        for (requested, expected) in [
            (120.0, (120, false)),
            (60.0, (60, false)),
            (3600.0, (3600, false)),
            (5.0, (60, true)),
            (-30.0, (60, true)),
            (59.4, (60, true)),
            (59.6, (60, false)),
            (7200.0, (3600, true)),
            (3600.4, (3600, false)),
            (f64::NAN, (60, true)),
            (f64::INFINITY, (3600, true)),
            (f64::NEG_INFINITY, (60, true)),
        ] {
            assert_eq!(delay(requested), expected, "{requested}");
        }
    }

    /// A wake-up runs at a whole minute (wakeup-print.json, calls, asked 29 seconds into a
    /// minute: 120 s runs 151 s later, 60 s 91 s later), a minute earlier where the wait would
    /// outlast the Provider's prompt cache (3600 s runs 3571 s later), and never under a minute
    /// from now (chunk-3cxhyny5.js `P`).
    #[test]
    fn a_wake_up_runs_at_a_whole_minute_within_the_prompt_cache() {
        let now = 600_000 + 29_000;
        for (seconds, after) in [
            (60, 91),
            (120, 151),
            (240, 271),
            (300, 271),
            (301, 331),
            (600, 631),
            (3600, 3571),
        ] {
            assert_eq!(due(now, seconds), now + after * 1000, "{seconds}");
        }
        // A wait that would end under a minute from now is not pulled below it.
        assert_eq!(due(601_000, 240), 601_000 + 239_000);
        assert_eq!(due(600_000, 60), 660_000);
        assert_eq!(due(600_001, 60), 720_000);
    }
}
