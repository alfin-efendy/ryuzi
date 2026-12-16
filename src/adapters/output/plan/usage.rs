use super::*;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

pub(super) fn timestamp(value: &Value) -> Option<u64> {
    let t = value
        .as_u64()
        .or_else(|| value.as_str()?.parse().ok())
        .or_else(|| {
            OffsetDateTime::parse(value.as_str()?, &Rfc3339)
                .ok()?
                .unix_timestamp()
                .try_into()
                .ok()
        })?;
    let t = if t >= 1_000_000_000_000 { t / 1000 } else { t };
    (t > 0 && t <= 253_402_300_799).then_some(t)
}

pub(super) fn date(t: Option<u64>) -> String {
    let Some(t) = t else { return "unknown".into() };
    let d = OffsetDateTime::from_unix_timestamp(t as i64).unwrap();
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn SystemTimeToTzSpecificLocalTime(
                zone: *const std::ffi::c_void,
                utc: *const [u16; 8],
                local: *mut [u16; 8],
            ) -> i32;
        }
        let utc = [
            d.year() as u16,
            d.month() as u16,
            0,
            d.day().into(),
            d.hour().into(),
            d.minute().into(),
            d.second().into(),
            0,
        ];
        let mut local = [0; 8];
        // Null selects the system time zone. Both arrays have the SYSTEMTIME layout.
        if unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) } != 0 {
            return format!(
                "{:04}-{:02}-{:02} {:02}:{:02} local",
                local[0], local[1], local[3], local[4], local[5]
            );
        }
    }
    format!("{} {:02}:{:02} UTC", d.date(), d.hour(), d.minute())
}

fn window(v: &Value) -> Value {
    let used = ["utilization", "used_percent", "percent_used"]
        .iter()
        .find_map(|&k| v[k].as_f64().or_else(|| v[k].as_str()?.parse().ok()))
        .filter(|p| (0.0..=100.0).contains(p));
    let reset = ["reset_at", "resets_at", "resetAt"]
        .iter()
        .find_map(|&k| timestamp(&v[k]));
    json!({"used":used,"reset":reset})
}

fn line(label: &str, w: &Value) -> String {
    let usage = w["used"].as_f64().map_or_else(
        || "usage unknown".into(),
        |p| {
            format!(
                "{p}% used · {}% remaining",
                ((100. - p) * 100.0).round() / 100.0
            )
        },
    );
    format!(
        "{label} · {usage} · reset {}\n",
        date(timestamp(&w["reset"]))
    )
}

pub(super) fn windows(row: &Value) -> String {
    let labels = if row["codex"] == true {
        ["Codex primary", "Codex secondary"]
    } else if row["antigravity"] == true {
        ["Antigravity session", "Antigravity weekly"]
    } else {
        ["Claude 5 hour", "Claude 7 day"]
    };
    let mut text = line(labels[0], &row["session"]) + &line(labels[1], &row["weekly"]);
    if row["exhausted"] == true {
        text.push_str("Subscription limit reached.\n");
    }
    text
}

fn limits(data: &Value) -> &Value {
    data.get("rate_limit")
        .filter(|v| v.is_object())
        .unwrap_or(data)
}

fn pair(data: &Value) -> (Value, Value) {
    let body = limits(data);
    (
        window(
            body.get("primary_window")
                .or_else(|| body.get("primary"))
                .unwrap_or(body),
        ),
        window(body.get("secondary_window").unwrap_or(&body["secondary"])),
    )
}

pub(super) fn parse(data: &Value, codex: bool) -> (Value, String) {
    let normal = data
        .get("rate_limit")
        .or_else(|| data.get("rate_limits"))
        .unwrap_or(&data["rate_limits_by_limit_id"]["codex"]);
    let (session, weekly) = if codex {
        pair(normal)
    } else {
        (window(&data["five_hour"]), window(&data["seven_day"]))
    };
    let row = json!({"at":now(),"codex":codex,"session":session,"weekly":weekly,"exhausted":codex && (limits(normal)["limit_reached"]==true || limits(normal)["allowed"]==false)});
    let plan = data
        .get("plan_type")
        .or_else(|| data.get("plan"))
        .unwrap_or(&data["summary"]["plan"])
        .as_str()
        .unwrap_or_default();
    let name = match plan {
        "plus" | "pro" | "free" | "business" | "enterprise" | "team" | "edu" | "max" | "go"
        | "prolite" => plan,
        _ => "unknown",
    };
    let product = if codex { "Codex" } else { "Claude" };
    let mut text = format!("{product} subscription · plan {name}\n{}", windows(&row));
    if codex {
        let by_id = &data["rate_limits_by_limit_id"];
        let review = data
            .get("code_review_rate_limit")
            .or_else(|| data.get("review_rate_limit"))
            .or_else(|| {
                ["code_review", "codex_review", "review"]
                    .iter()
                    .find_map(|k| by_id.get(*k))
            })
            .or_else(|| {
                data["additional_rate_limits"]
                    .as_array()?
                    .iter()
                    .find(|item| {
                        ["limit_name", "metered_feature", "id"].iter().any(|&k| {
                            item[k]
                                .as_str()
                                .is_some_and(|s| s.to_ascii_lowercase().contains("review"))
                        })
                    })
            });
        if let Some(review) = review {
            let (a, b) = pair(review);
            text += &line("Code review primary", &a);
            if !b["used"].is_null() {
                text += &line("Code review secondary", &b);
            }
            if limits(review)["limit_reached"] == true {
                text.push_str("Code review limit reached.\n");
            }
        }
    } else if let Some(fields) = data.as_object() {
        for (key, v) in fields {
            if let Some(model) = key.strip_prefix("seven_day_").filter(|_| v.is_object()) {
                let model = match model {
                    "opus" | "sonnet" | "haiku" | "oauth_apps" | "cowork" => model,
                    _ => "other",
                };
                text += &line(&format!("Claude 7 day {model}"), &window(v));
            }
        }
        if let Some(limits) = data["limits"].as_array() {
            for limit in limits {
                if limit["kind"].as_str() != Some("weekly_scoped") {
                    continue;
                }
                let Some(model) = limit["scope"]["model"]["display_name"]
                    .as_str()
                    .or_else(|| limit["name"].as_str())
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_ascii_lowercase)
                else {
                    continue;
                };
                let Some(percent) = limit["percent"]
                    .as_f64()
                    .filter(|percent| (0.0..=100.0).contains(percent))
                else {
                    continue;
                };
                let reset = ["resets_at", "reset_at"]
                    .iter()
                    .find_map(|key| timestamp(&limit[*key]));
                text += &line(
                    &format!("Claude 7 day {model}"),
                    &json!({"used": percent, "reset": reset}),
                );
            }
        }
        if data["cedar_ember"]["eligible"].as_bool() == Some(true) {
            let available: u64 = data["cedar_ember"]["grants"]
                .as_array()
                .map(|grants| {
                    grants
                        .iter()
                        .filter(|grant| {
                            grant["paused"] != true
                                && grant["id"].as_str().is_some_and(|id| !id.trim().is_empty())
                        })
                        .filter_map(|grant| grant["resets_left"].as_u64())
                        .filter(|&left| left > 0)
                        .sum()
                })
                .unwrap_or(0);
            text += &format!("Reset credits available: {available}\n");
        }
        if data["extra_usage"]["is_enabled"] == true {
            text.push_str("Extra usage enabled. Additional charges may apply.\n");
        }
    }
    (row, text)
}

pub(super) fn load(path: &Path) -> Option<Value> {
    let row: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    row.is_object().then_some(row)
}

pub(super) fn fresh(row: &Value) -> bool {
    row["stale"] != true && recent(&row["at"])
}

pub(super) fn recent(at: &Value) -> bool {
    at.as_u64()
        .and_then(|at| now().checked_sub(at))
        .is_some_and(|age| age < 300)
}

pub(super) fn read_snapshot(path: &Path) -> Option<QuotaSnapshot> {
    let row = load(path)?;
    let stale = !fresh(&row);
    // Reply headers last wrote the row: the usage endpoint always names `exhausted`.
    let observed = row["exhausted"].is_null();
    let reading = |key: &str| {
        let w = &row[key];
        let used = w["used"].as_f64().filter(|p| (0.0..=100.0).contains(p))?;
        let reset = timestamp(&w["reset"]);
        // A header without a reset cannot establish indefinite exhaustion.
        if reset.map_or(observed && stale, |t| t <= now()) {
            return None;
        }
        Some(QuotaWindow {
            remaining: Some((100. - used) / 100.),
            reset_at: reset.and_then(|t| UNIX_EPOCH.checked_add(Duration::from_secs(t))),
            saturated: used >= 90.,
        })
    };
    let session = reading("session");
    let weekly = reading("weekly");
    let exhausted = row["exhausted"] == true;
    let mut overall = [session, weekly]
        .into_iter()
        .flatten()
        .min_by(|a, b| a.remaining.partial_cmp(&b.remaining).unwrap())
        .unwrap_or_default();
    if exhausted {
        overall.reset_at = ["session", "weekly"]
            .iter()
            .filter_map(|&key| timestamp(&row[key]["reset"]))
            .min()
            .and_then(|t| UNIX_EPOCH.checked_add(Duration::from_secs(t)));
    }
    Some(QuotaSnapshot {
        session,
        weekly,
        overall,
        exhausted: exhausted || (observed && overall.remaining == Some(0.0)),
        stale,
        ..Default::default()
    })
}
