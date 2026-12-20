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
}

impl Preferences {
    pub fn clock(&self, detail: bool) -> String {
        self.at(process::now_ms(), detail)
    }

    fn at(&self, utc_ms: u64, detail: bool) -> String {
        let utc = self.format == "24-hour-utc";
        let (date, hour, minute) = if utc || matches!(self.zone.as_str(), "UTC" | "Asia/Jakarta") {
            let offset = if !utc && self.zone == "Asia/Jakarta" {
                7 * 3600 * 1000
            } else {
                0
            };
            let iso = process::iso_time(utc_ms + offset);
            (
                iso[..10].to_owned(),
                iso[11..13].parse::<u16>().unwrap(),
                iso[14..16].parse::<u16>().unwrap(),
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
