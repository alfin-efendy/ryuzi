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

const GO_WINDOWS: [(&str, &str); 3] = [
    ("rolling", "OpenCode Go 5 hour"),
    ("weekly", "OpenCode Go weekly"),
    ("monthly", "OpenCode Go monthly"),
];

pub(super) fn parse_go(data: &Value) -> Option<Value> {
    let mut row = json!({"at": now(), "go": {}});
    for (key, _) in GO_WINDOWS {
        let meter = &data["usage"][key];
        let limited = match meter["status"].as_str()? {
            "ok" => false,
            "rate-limited" => true,
            _ => return None,
        };
        let used = meter["percent"]
            .as_f64()
            .filter(|p| (0.0..=100.0).contains(p))?;
        let date = OffsetDateTime::parse(meter["resetsAt"].as_str()?, &Rfc3339).ok()?;
        let reset = timestamp(&json!(date.unix_timestamp()))?;
        row["go"][key] = json!({"used": used, "reset": reset, "limited": limited});
    }
    Some(row)
}

#[derive(Clone, Default)]
pub struct AccountUsage {
    pub provider: String,
    pub label: String,
    pub active: bool,
    plan: Option<String>,
    windows: Vec<UsageWindow>,
    stale: bool,
    state: ReadState,
    exhausted: bool,
    credit_count: u64,
    balance: Option<String>,
    extra_usage: bool,
    pub choices: Vec<ResetCredit>,
}

#[derive(Clone, Default)]
enum ReadState {
    Loading,
    #[default]
    Ready,
    Failed(Option<String>),
}

#[derive(Clone)]
struct UsageWindow {
    name: String,
    used: f64,
    reset: Option<u64>,
    slot: Slot,
    limited: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Slot {
    Go,
    Session,
    Weekly,
    Detail,
    Group,
}

#[derive(Clone)]
pub struct ResetCredit {
    pub choice: String,
    pub granted: Option<u64>,
    pub expires: Option<u64>,
}

impl ResetCredit {
    pub fn description(&self) -> String {
        format!(
            "Codex rate limits (5 hour + weekly) · available · granted {} · expires {}",
            date(self.granted),
            date(self.expires)
        )
    }
}

impl AccountUsage {
    pub fn new(provider: &str, label: &str, active: bool) -> Self {
        Self {
            provider: provider.into(),
            label: label.into(),
            active,
            ..Default::default()
        }
    }

    pub fn header(&self) -> String {
        let provider = if self.provider == "opencode-go" {
            "OpenCode Go"
        } else {
            &self.provider
        };
        let mut header = format!("{provider} subscription · {}", self.label);
        if let Some(plan) = &self.plan {
            header += &format!(" · {plan}");
        }
        header
    }

    pub fn loading(&mut self) {
        self.state = ReadState::Loading;
        self.choices.clear();
    }

    pub fn failed(&mut self) {
        self.state = ReadState::Failed(None);
        self.choices.clear();
        self.stale = true;
    }

    pub fn is_failed(&self) -> bool {
        matches!(self.state, ReadState::Failed(_))
    }

    pub(super) fn refused(mut self, reason: String) -> Self {
        self.failed();
        self.state = ReadState::Failed(Some(reason));
        self
    }

    fn push(&mut self, name: String, window: &Value, slot: Slot) {
        if let Some(used) = window["used"]
            .as_f64()
            .filter(|p| (0.0..=100.0).contains(p))
        {
            self.windows.push(UsageWindow {
                name,
                used,
                reset: timestamp(&window["reset"]),
                limited: window["limited"] == true,
                slot,
            });
        }
    }

    pub fn with_row(mut self, row: &Value) -> Self {
        self.stale = !fresh(row);
        if self.provider == "opencode-go" {
            for (key, name) in GO_WINDOWS {
                self.push(name.into(), &row["go"][key], Slot::Go);
            }
            return self;
        }
        self.plan = label(&row["plan"]).map(str::to_owned);
        self.exhausted = row["exhausted"] == true;
        self.credit_count = row["credit_count"].as_u64().unwrap_or_default();
        self.extra_usage = row["extra_usage"] == true;
        let credits = &row["credits"];
        if credits["has_credits"] == true {
            self.balance = Some(if credits["unlimited"] == true {
                "unlimited".into()
            } else {
                balance(credits).unwrap_or("unknown").into()
            });
        }
        if let Some(scopes) = row["scopes"].as_object() {
            for (model, window) in scopes {
                self.push(format!("{model} weekly"), window, Slot::Detail);
            }
        }
        let codex = self.provider == "openai";
        for (key, slot, name, fallback) in [
            ("session", Slot::Session, "5 hour", "Primary"),
            ("weekly", Slot::Weekly, "Weekly", "Secondary"),
        ] {
            let window = &row[key];
            let name = if codex {
                length(window).unwrap_or_else(|| fallback.into())
            } else {
                name.into()
            };
            self.push(name, window, slot);
        }
        for limit in row["additional"].as_array().into_iter().flatten() {
            let Some(name) = label(&limit["name"]) else {
                continue;
            };
            for (key, fallback) in [("session", "primary"), ("weekly", "secondary")] {
                let suffix = length(&limit[key]).unwrap_or_else(|| fallback.into());
                self.push(format!("{name} {suffix}"), &limit[key], Slot::Detail);
            }
            self.exhausted |= limit["exhausted"] == true;
        }
        if let Some(groups) = row["groups"].as_object() {
            for (key, group) in groups {
                let name = label(&group["label"]).unwrap_or(key);
                if !display_name(name) {
                    continue;
                }
                self.push(format!("{name} 5 hour"), &group["session"], Slot::Group);
                self.push(format!("{name} weekly"), &group["weekly"], Slot::Group);
            }
        }
        if let Some(models) = row["models"].as_object() {
            for (model, window) in models {
                if display_name(model) {
                    self.push(model.clone(), window, Slot::Detail);
                }
            }
        }
        self
    }

    /// Status-line windows use percentages to one decimal and Unix seconds (gBo).
    pub(in crate::adapters::output) fn status_limits(&self) -> Option<Value> {
        if !self.active || matches!(self.state, ReadState::Failed) {
            return None;
        }
        let mut limits = json!({});
        for window in &self.windows {
            let key = match window.slot {
                Slot::Session => "five_hour",
                Slot::Weekly => "seven_day",
                Slot::Detail | Slot::Group => continue,
            };
            if let Some(reset) = window.reset.filter(|t| *t > now()) {
                limits[key] = json!({
                    "used_percentage": (window.used * 10.).round() / 10.,
                    "resets_at": reset,
                });
            }
        }
        (limits != json!({})).then_some(limits)
    }

    pub fn json(&self) -> Value {
        let names = match self.provider.as_str() {
            "openai" => ["Codex primary", "Codex secondary"],
            "antigravity" => ["Antigravity session", "Antigravity weekly"],
            _ => ["Claude 5 hour", "Claude 7 day"],
        };
        let windows: Vec<_> = self
            .windows
            .iter()
            .filter_map(|w| {
                let name = match w.slot {
                    Slot::Go if self.stale => return None,
                    Slot::Go => w.name.as_str(),
                    Slot::Session => names[0],
                    Slot::Weekly => names[1],
                    Slot::Detail | Slot::Group => return None,
                };
                if self.is_failed() || w.reset.is_some_and(|t| t <= now()) {
                    return None;
                }
                let left = (100. - w.used) / 100.;
                let resets_at = w.reset.and_then(|t| {
                    let d = OffsetDateTime::from_unix_timestamp(t as i64).ok()?;
                    Some(format!(
                        "{}T{:02}:{:02}:{:02}Z",
                        d.date(),
                        d.hour(),
                        d.minute(),
                        d.second()
                    ))
                });
                Some(json!({
                    "name": name, "usedPercent": ((1. - left) * 10000.).round() / 100.,
                    "remainingPercent": (left * 10000.).round() / 100., "resetsAt": resets_at,
                }))
            })
            .collect();
        json!({"provider":self.provider,"label":self.label,"active":self.active,"windows":windows})
    }
}

fn length(window: &Value) -> Option<String> {
    let minutes = window["minutes"].as_u64().filter(|&n| n > 0)?;
    Some(match minutes {
        10080 => "Weekly".into(),
        n if n % 1440 == 0 => format!("{} day", n / 1440),
        n => format!("{} hour", (n as f64 / 60. * 100.).round() / 100.),
    })
}

pub fn render_account_usage(account: &AccountUsage, include_choices: bool) -> Vec<String> {
    let mut lines = vec![account.header()];
    // Only group windows appear in Antigravity reports. JSON uses the account minima.
    let mut windows = account
        .windows
        .iter()
        .filter(|w| account.provider != "antigravity" || w.slot == Slot::Group)
        .peekable();
    if windows.peek().is_none() && account.balance.is_none() {
        match &account.state {
            ReadState::Loading => {
                lines.push("loading…".into());
                return lines;
            }
            ReadState::Failed(reason) => {
                lines.push("unavailable".into());
                lines.extend(reason.iter().cloned());
                return lines;
            }
            ReadState::Ready => lines.push("usage unknown".into()),
        }
    } else if account.stale {
        if let ReadState::Failed(Some(reason)) = &account.state {
            lines.push(reason.clone());
        }
        lines.push("Last usage (stale)".into());
    }
    for window in windows {
        let mut line = format!("{} · {}% used", window.name, window.used as u8);
        if window.reset.is_some() {
            line += &format!(" · resets {}", date(window.reset));
        }
        lines.push(line);
        if window.limited {
            lines.push("Limit reached.".into());
        }
    }
    if account.exhausted {
        lines.push("Limit reached.".into());
    }
    if account.credit_count > 0 {
        lines.push(format!("Reset credits available: {}", account.credit_count));
    }
    if let Some(balance) = &account.balance {
        lines.push(format!("Credits: {balance}"));
    }
    if account.extra_usage {
        lines.push("Extra usage enabled.".into());
    }
    if include_choices {
        for credit in &account.choices {
            lines.push(format!("choice {} {}", credit.choice, credit.description()));
        }
    }
    lines
}

fn display_name(s: &str) -> bool {
    !s.is_empty() && !s.contains(char::is_control) && !s.contains('@') && !s.starts_with("choice ")
}

fn label(value: &Value) -> Option<&str> {
    value.as_str().map(str::trim).filter(|s| display_name(s))
}

fn balance(credits: &Value) -> Option<&str> {
    credits["balance"]
        .as_str()
        .filter(|s| s.parse::<f64>().is_ok_and(f64::is_finite))
}

fn codex_window(data: &Value) -> Value {
    let mut reading = window(data);
    let minutes = data["limit_window_seconds"]
        .as_u64()
        .filter(|&s| s > 0 && s <= i32::MAX as u64)
        .map(|s| s.div_ceil(60));
    if minutes.is_none() && reading["used"].is_null() && reading["reset"].is_null() {
        return Value::Null;
    }
    reading["minutes"] = json!(minutes);
    reading
}

fn limits(data: &Value) -> &Value {
    data.get("rate_limit")
        .filter(|v| v.is_object())
        .unwrap_or(data)
}

fn pair(data: &Value) -> (Value, Value) {
    let body = limits(data);
    (
        codex_window(
            body.get("primary_window")
                .or_else(|| body.get("primary"))
                .unwrap_or(body),
        ),
        codex_window(body.get("secondary_window").unwrap_or(&body["secondary"])),
    )
}

fn additional_limits(data: &Value) -> Vec<Value> {
    let by_id = &data["rate_limits_by_limit_id"];
    let review = data
        .get("code_review_rate_limit")
        .or_else(|| data.get("review_rate_limit"))
        .or_else(|| {
            ["code_review", "codex_review", "review"]
                .iter()
                .find_map(|k| by_id.get(*k))
        });
    let mut extra = Vec::new();
    if let Some(review) = review.filter(|v| v.is_object()) {
        let (session, weekly) = pair(review);
        extra.push(json!({
            "name": "Code review", "session": session, "weekly": weekly,
            "exhausted": limits(review)["limit_reached"].as_bool()
        }));
    }
    for item in data["additional_rate_limits"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let Some(name) = label(&item["limit_name"]) else {
            continue;
        };
        let (session, weekly) = pair(item);
        extra.push(json!({
            "name": name, "session": session, "weekly": weekly,
            "metered_feature": label(&item["metered_feature"]),
            "normal_model_slug": label(&item["normal_model_slug"]),
            "exhausted": limits(item)["limit_reached"].as_bool()
        }));
    }
    extra
}

pub(super) fn parse(data: &Value, codex: bool) -> Value {
    let normal = data
        .get("rate_limit")
        .or_else(|| data.get("rate_limits"))
        .unwrap_or(&data["rate_limits_by_limit_id"]["codex"]);
    let (session, weekly) = if codex {
        pair(normal)
    } else {
        (window(&data["five_hour"]), window(&data["seven_day"]))
    };
    let mut row = json!({
        "at": now(), "codex": codex, "session": session, "weekly": weekly,
        "exhausted": codex && (limits(normal)["limit_reached"] == true || limits(normal)["allowed"] == false)
    });
    let plan = data
        .get("plan_type")
        .or_else(|| data.get("plan"))
        .unwrap_or(&data["summary"]["plan"])
        .as_str()
        .unwrap_or_default();
    let name = match plan {
        "plus" | "pro" | "free" | "business" | "enterprise" | "team" | "edu" | "max" | "go"
        | "prolite" => plan,
        "education" if codex => "edu",
        "self_serve_business_prolite" | "self_serve_business_usage_based" if codex => plan,
        "promax" | "ent26" | "hc_consumption" | "law" | "finserv" if codex => plan,
        "enterprise_cbp_automation" | "enterprise_cbp_usage_based" if codex => plan,
        "edu_plus" | "edu_pro" | "sci" | "sci_plus" if codex => plan,
        _ => "unknown",
    };
    if name != "unknown" {
        row["plan"] = json!(name);
    }
    if codex {
        row["additional"] = json!(additional_limits(data));
        let credits = &data["credits"];
        if credits.is_object() {
            row["credits"] = json!({
                "has_credits": credits["has_credits"].as_bool(),
                "unlimited": credits["unlimited"].as_bool(),
                "balance": balance(credits)
            });
        }
        return row;
    }
    if let Some(fields) = data.as_object() {
        let mut scopes = serde_json::Map::new();
        for (key, value) in fields {
            let model = match key.as_str() {
                "seven_day_fable" => "Fable",
                "seven_day_opus" => "Opus",
                "seven_day_sonnet" => "Sonnet",
                "seven_day_haiku" => "Haiku",
                _ => continue,
            };
            scopes.insert(model.into(), window(value));
        }
        for limit in data["limits"].as_array().into_iter().flatten() {
            if limit["kind"] != "weekly_scoped" {
                continue;
            }
            let Some(model) = label(&limit["scope"]["model"]["display_name"])
                .or_else(|| label(&limit["name"]))
                .filter(|name| !name.eq_ignore_ascii_case("other"))
            else {
                continue;
            };
            let Some(percent) = limit["percent"]
                .as_f64()
                .filter(|p| (0.0..=100.0).contains(p))
            else {
                continue;
            };
            let reset = timestamp(&limit["resets_at"]).or_else(|| timestamp(&limit["reset_at"]));
            let name = scopes
                .keys()
                .find(|key| key.eq_ignore_ascii_case(model))
                .cloned()
                .unwrap_or_else(|| model.to_owned());
            scopes.insert(name, json!({"used":percent,"reset":reset}));
        }
        row["scopes"] = Value::Object(scopes);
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
            row["credit_count"] = json!(available);
        }
        row["extra_usage"] = json!(data["extra_usage"]["is_enabled"] == true);
    }
    row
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
