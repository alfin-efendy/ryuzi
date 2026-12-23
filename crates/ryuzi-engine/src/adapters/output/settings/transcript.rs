//! Initial transcript view and clocks, read at Session startup.
use super::super::process;
use serde_json::Value;

#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub enum ViewMode {
    #[default]
    Default,
    Verbose,
    Focus,
}

fn mode(settings: &[Value], global: &Value) -> ViewMode {
    settings
        .iter()
        .find_map(|value| match value["viewMode"].as_str()? {
            "default" => Some(ViewMode::Default),
            "verbose" => Some(ViewMode::Verbose),
            "focus" => Some(ViewMode::Focus),
            _ => None,
        })
        .unwrap_or_else(|| {
            if settings
                .iter()
                .chain([global])
                .find_map(|v| v["verbose"].as_bool())
                .unwrap_or(false)
            {
                ViewMode::Verbose
            } else {
                ViewMode::Default
            }
        })
}

pub fn load(workspace: &std::path::Path) -> Preferences {
    let read = |path| serde_json::from_slice::<Value>(&std::fs::read(path).ok()?).ok();
    let settings: Vec<_> = [
        Some(workspace.join(super::LOCAL_FILE)),
        Some(workspace.join(super::PROJECT_FILE)),
        super::user_settings_file(),
    ]
    .into_iter()
    .flatten()
    .filter_map(read)
    .collect();
    let global = super::profile::state_file()
        .and_then(read)
        .unwrap_or_default();
    preferences(&settings, &global)
}

fn preferences(settings: &[Value], global: &Value) -> Preferences {
    // Settings keys only: the global state does not set them (ticket 28, chunk-7vx50zq4.js `kd`).
    let string = |key: &str| {
        settings
            .iter()
            .find_map(|v| v[key].as_str())
            .unwrap_or_default()
            .to_owned()
    };
    let mode = mode(settings, global);
    Preferences {
        mode,
        focus: mode == ViewMode::Focus || global["briefTranscript"] == true,
        format: string("timeFormat"),
        zone: string("timeZone"),
        ..Default::default()
    }
}

#[test]
fn detailed_view_precedence() {
    use serde_json::json;
    use ViewMode::*;
    let global = json!({"verbose":true,"viewMode":"focus"});
    assert_eq!(mode(&[], &global), Verbose);
    assert_eq!(mode(&[], &json!({"viewMode":"verbose"})), Default);
    assert_eq!(mode(&[json!({"verbose":false})], &global), Default);
    for (name, expected) in [("default", Default), ("verbose", Verbose), ("focus", Focus)] {
        for verbose in [false, true] {
            assert_eq!(
                mode(&[json!({"viewMode":name,"verbose":verbose})], &global),
                expected
            );
        }
    }
    assert_eq!(
        mode(
            &[json!({"viewMode":"invalid","verbose":true})],
            &Value::Null
        ),
        Verbose
    );
    assert_eq!(
        mode(
            &[json!({"verbose":false}), json!({"verbose":true})],
            &global
        ),
        Default
    );
}

#[derive(Debug, Default)]
pub struct Preferences {
    pub mode: ViewMode,
    pub focus: bool,
    format: String,
    zone: String,
    /// The instant a test stops the clocks at, in milliseconds since the Unix epoch.
    #[cfg(feature = "testing")]
    stopped_at: Option<u64>,
}

/// The hour and minute of `utc_ms` in the system's zone, on a 24-hour clock, as an idle notice
/// times a Turn's end whatever `timeFormat` says (chunk-ee1znnv6.js `T`).
pub fn hour_minute(utc_ms: u64) -> String {
    let zone = jiff::tz::TimeZone::system();
    let at = i64::try_from(utc_ms)
        .ok()
        .and_then(|ms| jiff::Timestamp::from_millisecond(ms).ok())
        .map(|at| zone.to_datetime(at));
    at.map_or_else(String::new, |at| {
        format!("{:02}:{:02}", at.hour(), at.minute())
    })
}

impl Preferences {
    /// The clock settings `timeFormat` and `timeZone`, with the clocks stopped at `utc_ms`, for a
    /// test of what shows the time.
    #[cfg(feature = "testing")]
    pub fn stopped(format: &str, zone: &str, utc_ms: u64) -> Preferences {
        Preferences {
            format: format.into(),
            zone: zone.into(),
            stopped_at: Some(utc_ms),
            ..Default::default()
        }
    }

    pub fn clock(&self, detail: bool) -> String {
        self.clock_at(process::now_ms(), detail)
    }

    /// [`Self::clock`] for the time `utc_ms`, of what is drawn after the time it names.
    pub fn clock_at(&self, utc_ms: u64, detail: bool) -> String {
        #[cfg(feature = "testing")]
        let utc_ms = self.stopped_at.unwrap_or(utc_ms);
        self.at(utc_ms, detail)
    }

    fn at(&self, utc_ms: u64, detail: bool) -> String {
        // `24-hour-utc` overrides the zone; an IANA name resolves from the bundled rules at the
        // instant (ADR 0086); a missing or unknown name keeps the system zone.
        let zone = if self.format == "24-hour-utc" {
            Some(jiff::tz::TimeZone::UTC)
        } else {
            jiff::tz::TimeZoneDatabase::bundled()
                .get(&self.zone)
                .ok()
                .filter(|zone| !zone.is_unknown())
        };
        let local = zone.zip(i64::try_from(utc_ms).ok()).and_then(|(zone, ms)| {
            Some(zone.to_datetime(jiff::Timestamp::from_millisecond(ms).ok()?))
        });
        let (date, hour, minute) = if let Some(local) = local {
            (
                format!(
                    "{:04}-{:02}-{:02}",
                    local.year(),
                    local.month(),
                    local.day()
                ),
                local.hour() as u16,
                local.minute() as u16,
            )
        } else {
            let stamp = process::local_file_stamp();
            let (h, m) = if process::unit_test() {
                (13, 5)
            } else {
                (
                    stamp[11..13].parse().unwrap(),
                    stamp[13..15].parse().unwrap(),
                )
            };
            (stamp[..10].to_owned(), h, m)
        };
        let half = if hour < 12 { "AM" } else { "PM" };
        let twelve = (hour + 11) % 12 + 1;
        match self.format.as_str() {
            "24-hour-utc" => format!("{hour:02}:{minute:02}Z"),
            "24-hour" => format!("{hour:02}:{minute:02}"),
            pattern if pattern.contains('%') => pattern
                .replace("%Y", &date[..4])
                .replace("%m", &date[5..7])
                .replace("%d", &date[8..])
                .replace("%H", &format!("{hour:02}"))
                .replace("%M", &format!("{minute:02}"))
                .replace("%I", &format!("{twelve:02}"))
                .replace("%p", half),
            _ if detail => format!("{twelve:02}:{minute:02} {half}"),
            _ => format!("{twelve}:{minute:02} {half}"),
        }
    }
}

#[test]
fn detailed_clock_uses_the_zone_before_formatting() {
    let mut clock = Preferences {
        format: "%Y-%m-%d %H:%M".into(),
        zone: "Asia/Jakarta".into(),
        ..Default::default()
    };
    let ms = 18 * 3600 * 1000;
    assert_eq!(clock.at(ms, true), "1970-01-02 01:00");
    clock.format = "24-hour-utc".into();
    assert_eq!(clock.at(ms, true), "18:00Z");
    clock.zone = "UTC".into();
    clock.format = "nonsense".into();
    assert_eq!(clock.at(ms, true), "06:00 PM");
    assert_eq!(clock.at(ms, false), "6:00 PM");
    // Expected values from the staged rules of jiff-tzdb 1.0.0 (tzdata 2026f), read without jiff:
    // Europe/Dublin is `GMT0IST,M3.5.0/1,M10.5.0` (UTC+1 from 01:00 UTC on the last Sunday of March
    // to 01:00 UTC on the last Sunday of October, 2026-03-29 and 2026-10-25), Asia/Jakarta `WIB-7`.
    clock.format = "%Y-%m-%d %H:%M".into();
    for (zone, ms, local) in [
        ("Europe/Dublin", 1_768_478_400_000, "2026-01-15 12:00"), // 2026-01-15T12:00Z
        ("Europe/Dublin", 1_784_116_800_000, "2026-07-15 13:00"), // 2026-07-15T12:00Z
        ("Europe/Dublin", 1_774_745_940_000, "2026-03-29 00:59"), // 2026-03-29T00:59Z
        ("Europe/Dublin", 1_774_746_000_000, "2026-03-29 02:00"), // 2026-03-29T01:00Z
        ("Europe/Dublin", 1_792_889_940_000, "2026-10-25 01:59"), // 2026-10-25T00:59Z
        ("Europe/Dublin", 1_792_890_000_000, "2026-10-25 01:00"), // 2026-10-25T01:00Z
        ("Europe/Dublin", 1_784_158_200_000, "2026-07-16 00:30"), // 2026-07-15T23:30Z
        ("Europe/Dublin", 1_798_759_800_000, "2026-12-31 23:30"), // 2026-12-31T23:30Z
        ("Asia/Jakarta", 1_798_759_800_000, "2027-01-01 06:30"),  // 2026-12-31T23:30Z
        ("Asia/Jakarta", 1_784_138_400_000, "2026-07-16 01:00"),  // 2026-07-15T18:00Z
    ] {
        clock.zone = zone.into();
        assert_eq!(clock.at(ms, true), local, "{zone} at {ms}");
    }
}

/// The reply stamp (`detail`) and the completion clock convert the instant the same way and differ
/// only in the 12-hour clock's padding; missing and unknown names keep the system zone and
/// `24-hour-utc` keeps UTC (message-timestamps-120x40.json).
#[test]
fn reply_stamp_and_completion_clock_share_the_zone() {
    let ms = 1_784_161_800_000; // 2026-07-16T00:30Z, 01:30 in Dublin's summer time
    let both = |format: &str, zone: &str| {
        let clock = Preferences {
            format: format.into(),
            zone: zone.into(),
            ..Default::default()
        };
        [clock.at(ms, true), clock.at(ms, false)]
    };
    assert_eq!(both("", "Europe/Dublin"), ["01:30 AM", "1:30 AM"]);
    assert_eq!(both("24-hour", "Europe/Dublin"), ["01:30", "01:30"]);
    assert_eq!(both("%H:%M", "Europe/Dublin"), ["01:30", "01:30"]);
    assert_eq!(both("24-hour-utc", "Europe/Dublin"), ["00:30Z", "00:30Z"]);
    assert_eq!(both("", "UTC"), ["12:30 AM", "12:30 AM"]);
    // The system zone reads 13:05 under unit tests.
    for zone in ["", "Nowhere/Land", "Etc/Unknown"] {
        assert_eq!(both("24-hour", zone), ["13:05", "13:05"], "{zone:?}");
    }
}

/// `timeFormat` and `timeZone` are settings keys only: the profile's global state does not set
/// them (f02-terminal-interaction ticket 28, chunk-7vx50zq4.js `kd`).
#[test]
fn clock_settings_ignore_global_state() {
    use serde_json::json;
    let global = json!({"timeFormat":"24-hour","timeZone":"UTC"});
    let only_global = preferences(&[], &global);
    assert_eq!(
        (only_global.format.as_str(), only_global.zone.as_str()),
        ("", "")
    );
    let both = preferences(
        &[
            json!({"timeFormat":"%H:%M"}),
            json!({"timeZone":"Asia/Jakarta"}),
        ],
        &global,
    );
    assert_eq!(
        (both.format.as_str(), both.zone.as_str()),
        ("%H:%M", "Asia/Jakarta")
    );
}
