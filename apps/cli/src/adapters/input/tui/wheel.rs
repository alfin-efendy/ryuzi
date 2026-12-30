//! The mouse wheel in the fullscreen transcript: how many rows a notch moves, from the speed
//! that `RYUZI_SCROLL_SPEED` (ADR 0004) and `/scroll-speed` set, ramping during fast scrolls as
//! the reference's decay curve does on Windows (chunk-7efwbsvy.js `eio`, chunk-h49vmghb.js `g` and
//! `UUs`), and the `/scroll-speed` dialog with its scroll test (chunk-8zjhzam1.js,
//! chunk-8de4fs3x.js `gTn`, chunk-95501bc6.js `kR`).

use std::time::Instant;

use super::javascript;
use super::keys::Key;

/// The variable that sets the wheel's speed, the reference's `CLAUDE_CODE_SCROLL_SPEED`.
pub(super) const VARIABLE: &str = "RYUZI_SCROLL_SPEED";

/// The rows a notch moves when no valid speed is set: `UUs` on a terminal that does not flood
/// wheel events.
const AUTO: f64 = 3.0;

fn default_speed(high_rate: bool) -> f64 {
    if high_rate {
        1.0
    } else {
        AUTO
    }
}

/// The most rows per notch the variable can ask for.
const MOST: f64 = 20.0;

/// The rows per notch the speed `value` gives: its number as JavaScript's `parseFloat` reads it,
/// capped at 20. Empty, invalid and nonpositive values use the terminal's default.
fn speed(value: Option<&str>, auto: f64) -> f64 {
    value
        .filter(|value| !value.is_empty())
        .and_then(parse_float)
        .filter(|speed| *speed > 0.0)
        .map_or(auto, |speed| speed.min(MOST))
}

/// JavaScript's `parseFloat`: the longest decimal number, or `Infinity`, at the start of `text`
/// after white space.
fn parse_float(text: &str) -> Option<f64> {
    let text = text.trim_start_matches(javascript::space);
    let bytes = text.as_bytes();
    let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    if text[sign..].starts_with("Infinity") {
        return Some(if bytes[0] == b'-' {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    let digits = |from: usize| {
        bytes.get(from..).map_or(0, |rest| {
            rest.iter().take_while(|byte| byte.is_ascii_digit()).count()
        })
    };
    let whole = digits(sign);
    let mut end = sign + whole;
    let mut fraction = 0;
    if bytes.get(end) == Some(&b'.') {
        fraction = digits(end + 1);
        if whole + fraction > 0 {
            end += 1 + fraction;
        }
    }
    if whole + fraction == 0 {
        return None;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let at = end + 1 + usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent = digits(at);
        if exponent > 0 {
            end = at + exponent;
        }
    }
    text[..end].parse().ok()
}

/// The local terminal check in chunk-g2fmx5fx.js, isJetBrainsIdeTerminal.
pub(super) fn jetbrains() -> bool {
    std::env::var("TERMINAL_EMULATOR").as_deref() == Ok("JetBrains-JediTerm")
}

/// Cursor and VS Code 1.92 through 1.104 send high-rate reports (chunk-h49vmghb.js, Z6i).
fn high_rate(var: impl Fn(&str) -> Option<String>) -> bool {
    if var("CURSOR_TRACE_ID").is_some()
        || var("VSCODE_GIT_ASKPASS_MAIN").is_some_and(|path| path.contains("cursor"))
    {
        return true;
    }
    if var("TERM_PROGRAM").as_deref() != Some("vscode") {
        return false;
    }
    let version = var("TERM_PROGRAM_VERSION").unwrap_or_default();
    version_number(&version).is_some_and(|number| (1_092_000.0..1_105_000.0).contains(&number))
}

/// A version as `_` in chunk-h49vmghb.js weighs it: the runs of digits that start it, joined by
/// dots, as major * 1e6 + minor * 1e3 + patch.
fn version_number(version: &str) -> Option<f64> {
    let mut rest = version;
    let mut number = 0.0;
    for (at, weight) in [1e6, 1e3, 1.0].into_iter().enumerate() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        number += rest[..digits].parse::<f64>().ok()? * weight;
        rest = &rest[digits..];
        if at < 2 {
            rest = rest.strip_prefix('.')?;
        }
    }
    Some(number)
}

/// Notches in the same direction closer than this (ms) move one row each.
const TOGETHER: f64 = 5.0;
/// After a longer pause (ms) a notch starts the ramp again.
const PAUSE: f64 = 500.0;
/// The half-life (ms) of the speed a burst built up.
const HALF_LIFE: f64 = 150.0;
/// The speed each notch of a burst adds before the decay.
const RAMP: f64 = 7.0;
/// Notches this far apart (ms) or more are slow: they move at most [`SLOW_CAP`] rows.
const SLOW: f64 = 80.0;
const SLOW_CAP: f64 = 3.0;
const FAST_CAP: f64 = 36.0;

/// The rows each notch moves, with the state the reference keeps between notches.
#[derive(Debug, Clone)]
struct Curve {
    base: f64,
    accel: bool,
    high_rate: bool,
    /// When the last notch was read, and whether it was up.
    last: Option<(Instant, bool)>,
    mult: f64,
    frac: f64,
}

impl Curve {
    fn new(base: f64, accel: bool, high_rate: bool) -> Curve {
        Curve {
            base,
            accel,
            high_rate,
            last: None,
            mult: base,
            frac: 0.0,
        }
    }

    /// The rows a notch up (`up`) or down read at `now` moves.
    pub fn rows(&mut self, up: bool, now: Instant) -> usize {
        let (gap, same) = self.last.map_or((f64::INFINITY, false), |(time, was_up)| {
            let gap = now.saturating_duration_since(time).as_secs_f64() * 1000.0;
            (gap, was_up == up)
        });
        self.last = Some((now, up));
        // eio's wheelFlood branch applies even with acceleration off.
        if self.high_rate {
            let scale = if gap > 40.0 { 3.0 } else { 1.0 };
            return ((self.base * scale).floor() as usize).max(1);
        }
        if same && gap < TOGETHER {
            return 1;
        }
        if !self.accel {
            return (self.base.floor() as usize).max(1);
        }
        if !same || gap > PAUSE {
            self.mult = self.base.max(2.0);
            self.frac = 0.0;
        } else {
            let decay = 0.5f64.powf(gap / HALF_LIFE);
            let cap = if gap >= SLOW { SLOW_CAP } else { FAST_CAP };
            self.mult = cap.min(1.0 + (self.mult - 1.0) * decay + RAMP * decay);
        }
        let total = self.mult + self.frac;
        let rows = total.floor();
        self.frac = total - rows;
        rows as usize
    }
}

/// The wheel of a Session: the speed variable as the Session holds it, which `/scroll-speed`
/// changes, `wheelScrollAccelerationEnabled`, and the curve's state.
#[derive(Debug, Clone)]
pub(super) struct Wheel {
    variable: Option<String>,
    curve: Curve,
}

impl Default for Wheel {
    fn default() -> Wheel {
        Wheel::new(None, true, false)
    }
}

impl Wheel {
    pub fn here(variable: Option<String>, accel: bool) -> Wheel {
        let high_rate = high_rate(|name| std::env::var(name).ok());
        if jetbrains() {
            return Wheel {
                variable,
                curve: Curve::new(2.0, accel, high_rate),
            };
        }
        Wheel::new(variable, accel, high_rate)
    }

    fn new(variable: Option<String>, accel: bool, high_rate: bool) -> Wheel {
        let auto = default_speed(high_rate);
        Wheel {
            curve: Curve::new(speed(variable.as_deref(), auto), accel, high_rate),
            variable,
        }
    }

    pub fn rows(&mut self, up: bool, now: Instant) -> usize {
        self.curve.rows(up, now)
    }

    pub fn variable(&self) -> Option<&str> {
        self.variable.as_deref()
    }

    /// Sets the variable for the rest of the Session; the curve starts again.
    pub fn set_variable(&mut self, variable: Option<String>) {
        *self = Self::new(variable, self.curve.accel, self.curve.high_rate);
    }
}

/// The text the scroll test numbers: the start of Seneca's De vita beata, as the reference
/// carries it (chunk-95501bc6.js `cP`).
const PASSAGE: &str = "Vivere omnes beate volunt sed ad pervidendum quid sit quod beatam vitam \
    efficiat caligant et adeo non est facile consequi beatam vitam ut eo quisque ab ea longius \
    recedat quo ad illam concitatius fertur si via lapsus est quae ubi in contrarium ducit ipsa \
    velocitas maioris intervalli causa fit proponendum est itaque primum quid sit quod adpetamus \
    tunc circumspiciendum qua contendere illo celerrime possimus intellecturi in ipso itinere si \
    modo rectum erit quantum cotidie profligetur quantoque propius ab eo simus ad quod nos \
    cupiditas naturalis inpellit quam diu quidem passim vagamur non ducem secuti sed fremitum et \
    clamorem dissonum in diversa vocantium conteretur vita inter errores brevis etiam si dies \
    noctesque bonae menti laboremus decernatur itaque et quo tendamus et qua non sine perito \
    aliquo cui explorata sint ea in quae procedimus quoniam quidem non eadem hic quae in ceteris \
    peregrinationibus condicio est in illis comprensus aliquis limes et interrogati incolae non \
    patiuntur errare at hic tritissima quaeque via et celeberrima maxime decipit nihil ergo magis \
    praestandum est quam ne pecorum ritu sequamur antecedentium gregem pergentes non quo eundum \
    est sed quo itur atqui nulla res nos maioribus malis implicat quam quod ad rumorem componimur \
    optima rati ea quae magno adsensu recepta sunt quodque exempla nobis pro bonis multa sunt nec \
    ad rationem sed ad similitudinem vivimus";

/// The scroll test's paragraphs in turn: their rows and the cells their text is indented
/// (chunk-95501bc6.js `RR`).
const PARAGRAPHS: [(usize, usize); 10] = [
    (1, 0),
    (5, 0),
    (3, 2),
    (2, 0),
    (7, 0),
    (4, 2),
    (1, 0),
    (6, 0),
    (2, 2),
    (3, 0),
];

/// The letters a row of a paragraph takes before its last row, which is shorter.
const ROW_LETTERS: usize = 56;

/// The scroll test's title row.
pub(super) const RULER_TITLE: &str = "── scroll test — disappears when you close the dialog ──";

/// The scroll test the dialog shows above itself: its title row and `count` numbered rows of the
/// passage, paragraphs separated by a numbered blank row (chunk-95501bc6.js `kR` and `dP`).
pub(super) fn ruler(count: usize) -> Vec<String> {
    let words: Vec<&str> = PASSAGE.split_whitespace().collect();
    let digits = count.to_string().len();
    let mut rows = vec![RULER_TITLE.to_owned()];
    let (mut numbered, mut word, mut paragraph) = (0, 0, 0);
    while numbered < count {
        let (lines, indent) = PARAGRAPHS[paragraph % PARAGRAPHS.len()];
        paragraph += 1;
        for line in 0..lines {
            if numbered == count {
                break;
            }
            let letters = if line + 1 == lines {
                12 + paragraph * 11 % 28
            } else {
                ROW_LETTERS
            };
            let mut taken = Vec::new();
            let mut used = 0;
            while used < letters {
                let next = words[word % words.len()];
                taken.push(next);
                used += next.len() + 1;
                word += 1;
            }
            numbered += 1;
            rows.push(format!(
                "  {numbered:>digits$}  {}{}",
                " ".repeat(indent),
                taken.join(" ")
            ));
        }
        if numbered < count {
            numbered += 1;
            rows.push(format!("  {numbered:>digits$}"));
        }
    }
    rows
}

/// The dialog's Terminal row: the terminal, the platform and Windows Terminal when the session
/// runs in it (`ge` and `ot` in chunk-8zjhzam1.js), from the variables `var` reads on the system
/// `os` (as `std::env::consts::OS` names it).
pub(super) fn terminal(var: impl Fn(&str) -> Option<String>, os: &str) -> String {
    let windows_terminal = var("WT_SESSION").is_some_and(|session| !session.is_empty());
    let askpass = var("VSCODE_GIT_ASKPASS_MAIN").unwrap_or_default();
    let name = if var("CURSOR_TRACE_ID").is_some() {
        "Cursor".to_owned()
    } else if askpass.contains("cursor") {
        "Cursor (remote)".to_owned()
    } else if devin(&askpass) {
        "Devin Desktop".to_owned()
    } else if askpass.contains("antigravity") {
        "Antigravity".to_owned()
    } else {
        match var("TERM_PROGRAM").as_deref() {
            Some("vscode") => match var("TERM_PROGRAM_VERSION") {
                Some(version) => format!("VS Code {version}"),
                None => "VS Code".to_owned(),
            },
            None if windows_terminal || os == "windows" => "Windows console".to_owned(),
            None => "terminal".to_owned(),
            Some("iTerm.app") => "iTerm2".to_owned(),
            Some("Apple_Terminal") => "Terminal.app".to_owned(),
            Some("ghostty") => "Ghostty".to_owned(),
            Some("WezTerm") => "WezTerm".to_owned(),
            Some("WarpTerminal") => "Warp".to_owned(),
            Some(other) => other.to_owned(),
        }
    };
    let platform = match os {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    };
    let mut parts = vec![name, platform.to_owned()];
    if high_rate(var) {
        parts.push("high-rate wheel events".to_owned());
    } else if windows_terminal {
        parts.push("Windows Terminal".to_owned());
    }
    parts.join(" · ")
}

/// Whether the editor's askpass helper is Windsurf's or Devin Desktop's (chunk-gw03y702.js `Tbl`).
fn devin(askpass: &str) -> bool {
    let path = askpass.to_lowercase().replace('\\', "/");
    ["windsurf", "devin.app", "devin desktop", "devin-desktop"]
        .iter()
        .any(|name| path.contains(name))
        || ["appdata/local/devin/", "appdata/local/programs/devin/"]
            .iter()
            .any(|folder| path.contains(folder))
}

/// Only terminals with high-rate wheel events offer the first three stops.
const STOPS: &[f64] = &[
    0.25, 0.5, 0.75, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0,
];

/// The stop nearest `speed`, as the dialog opens at it (`R` in chunk-8zjhzam1.js).
fn stop(speed: f64, minimum: f64) -> f64 {
    let rounded = if speed < 1.0 {
        (speed / 0.25).round() * 0.25
    } else {
        speed.round()
    };
    rounded.clamp(minimum, STOPS[STOPS.len() - 1])
}

/// A speed as JavaScript writes the number.
fn number(speed: f64) -> String {
    if speed.fract() == 0.0 {
        format!("{}", speed as i64)
    } else {
        speed.to_string()
    }
}

/// `1 line` or `N lines`.
fn lines(speed: f64) -> String {
    let noun = if speed == 1.0 { "line" } else { "lines" };
    format!("{} {noun}", number(speed))
}

/// The dialog's key row.
const KEYS: &str = "  ←/→ to adjust · r to reset to auto · Enter to save · Esc to cancel";

/// The /scroll-speed dialog.
#[derive(Debug, Clone)]
pub(super) struct Dialog {
    stops: &'static [f64],
    auto: f64,
    /// The speed shown, one of the stops.
    value: f64,
    /// Whether the Session's variable is set, so that Enter saves the value.
    explicit: bool,
    /// The variable as the dialog found it, restored by Esc.
    opened: Option<String>,
    terminal: String,
    /// Whether the scroll test stands above the dialog.
    pub ruler: bool,
}

/// What a key in the dialog asks of the Session.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Decision {
    /// The Session's variable is now this, so that the next notch feels the new speed.
    Live(Option<String>),
    /// Esc: the variable as it was at the start, and the row the transcript keeps.
    Cancel(Option<String>, String),
    /// Enter: the value to save in the user settings file, none to remove it.
    Save(Option<String>),
}

impl Dialog {
    pub fn open(wheel: &Wheel, terminal: String, ruler: bool) -> Dialog {
        let stops = if wheel.curve.high_rate {
            STOPS
        } else {
            &STOPS[3..]
        };
        Dialog {
            stops,
            auto: default_speed(wheel.curve.high_rate),
            value: stop(wheel.curve.base, stops[0]),
            explicit: wheel.variable().is_some(),
            opened: wheel.variable().map(str::to_owned),
            terminal,
            ruler,
        }
    }

    pub fn key(&mut self, key: Key) -> Option<Decision> {
        let at = self.stops.iter().position(|stop| *stop == self.value);
        let last = self.stops.len() - 1;
        let to = match key {
            Key::Left => at.map_or(0, |at| at.saturating_sub(1)),
            Key::Right => at.map_or(0, |at| (at + 1).min(last)),
            Key::Home => 0,
            Key::End => last,
            Key::Char('r') => {
                self.value = self.auto;
                self.explicit = false;
                return Some(Decision::Live(None));
            }
            Key::Enter => return Some(Decision::Save(self.explicit.then(|| number(self.value)))),
            Key::Esc => {
                return Some(Decision::Cancel(
                    self.opened.clone(),
                    "Scroll speed unchanged".into(),
                ))
            }
            _ => return None,
        };
        if self.stops[to] == self.value {
            return None;
        }
        self.value = self.stops[to];
        self.explicit = true;
        Some(Decision::Live(Some(number(self.value))))
    }

    /// The row the transcript keeps after Enter saved `saved` in the file `path` shows, or
    /// removed the speed from it.
    pub fn saved(&self, saved: &Option<String>, path: &str) -> String {
        match saved {
            Some(_) => format!(
                "Scroll speed set to {} per notch · saved to {path}",
                lines(self.value)
            ),
            None => format!(
                "Scroll speed reset to auto ({} per notch) · removed from {path}",
                lines(self.auto)
            ),
        }
    }

    /// The variable the Session goes back to when the file could not be written, and the row the
    /// transcript keeps.
    pub fn failed(&self, why: &str) -> (Option<String>, String) {
        (
            self.opened.clone(),
            format!("Couldn't save scroll speed: {why}"),
        )
    }

    /// The dialog's rows on a screen `width` x `height`, from its top rule down.
    pub fn rows(&self, width: usize, height: usize) -> Vec<String> {
        let mut rows = vec!["▔".repeat(width), "  Scroll speed".into(), String::new()];
        rows.extend(
            self.slider(width.saturating_sub(4), height)
                .into_iter()
                .map(|row| format!("  {row}")),
        );
        rows.extend([
            String::new(),
            format!("  Terminal:  {}", self.terminal),
            String::new(),
            "  Scroll to feel it".into(),
            String::new(),
            KEYS.into(),
        ]);
        rows
    }

    /// The speed's row, and under it its track and the stops' labels when they fit in `room`
    /// columns and the screen is 22 rows or taller (chunk-8de4fs3x.js `gTn`).
    fn slider(&self, room: usize, height: usize) -> Vec<String> {
        let at = self.stops.iter().position(|stop| *stop == self.value);
        let reading = format!("{} per notch", lines(self.value));
        let note = if self.explicit {
            format!("auto is {}", number(self.auto))
        } else {
            "auto".into()
        };
        let labels: Vec<String> = self.stops.iter().map(|stop| number(*stop)).collect();
        let cells: Vec<usize> = labels
            .iter()
            .map(|label| super::wrap::cells(label))
            .collect();
        let last = labels.len() - 1;
        let left = (cells[0] - 1) / 2;
        let right = (cells[last] - 1).div_ceil(2);
        let ends = left + 1 + right;
        let widest = cells.iter().copied().max().unwrap_or(1);
        let fits = |spacing: usize| ends + spacing * last <= room;
        let spread = (room.min(64) as i64 - ends as i64).div_euclid(last as i64);
        let spacing =
            (widest + if fits(widest + 2) { 2 } else { 1 }).max(spread.clamp(0, 10) as usize);
        if !fits(spacing) || height < 22 {
            let before = if at.is_some_and(|at| at > 0) {
                "← "
            } else {
                "  "
            };
            let after = if at.is_none_or(|at| at < last) {
                " →"
            } else {
                "  "
            };
            let mut row = format!("Speed: {before}{reading}{after}");
            if 7 + super::wrap::cells(&format!("← {reading} → ({note})")) <= room {
                row.push_str(&format!(" ({note})"));
            }
            return vec![row];
        }
        let mut track = String::new();
        let mut marks = String::new();
        for (index, label) in labels.iter().enumerate() {
            let before = if index == 0 { left } else { (spacing - 1) / 2 };
            let after = if index == last {
                right
            } else {
                (spacing - 1).div_ceil(2)
            };
            let glyph = if Some(index) == at { "▲" } else { "─" };
            track.push_str(&"─".repeat(before));
            track.push_str(glyph);
            track.push_str(&"─".repeat(after));
            let pad = before - (cells[index] - 1) / 2;
            marks.push_str(&" ".repeat(pad));
            marks.push_str(label);
            marks.push_str(&" ".repeat((before + 1 + after).saturating_sub(pad + cells[index])));
        }
        vec![
            format!("Speed: {reading} ({note})"),
            track,
            marks.trim_end().to_owned(),
        ]
    }
}

/// The messages the reference's Session holds for `transcript`, as far as the dialog counts them
/// to decide on the scroll test: fewer than 20 show it. A prompt, a reply and a completion row
/// are one message each, a command's result three (its caveat, its name and its output) and a
/// tool call two (its use and its result); the first Turn carries ten more, the context the
/// reference attaches to the first prompt and the snapshot after its reply
/// (wheel-scroll-120x40.json, turns; the session file of the turns3 case).
pub(super) fn messages(transcript: &[super::view::Entry]) -> usize {
    use super::view::Entry;
    let mut turned = false;
    let mut count = 0;
    for entry in transcript {
        count += match entry {
            Entry::Submitted { result, .. } | Entry::SlashPrompt { result, .. }
                if result.is_empty() =>
            {
                1
            }
            Entry::Submitted { .. } | Entry::SlashPrompt { .. } => 3,
            Entry::Reply { .. } => 1,
            Entry::Row(row) if row.starts_with("✻ ") => {
                turned = true;
                1
            }
            Entry::Waiting { .. } => {
                turned = true;
                1
            }
            Entry::Group(calls) => 2 * calls.len(),
            Entry::SuccessfulCall(_)
            | Entry::OwnCall { .. }
            | Entry::FileChange { .. }
            | Entry::FileError { .. }
            | Entry::Tool { .. }
            | Entry::ShellChange(_)
            | Entry::Workflow { .. }
            | Entry::Agent { .. } => 2,
            _ => 0,
        };
    }
    count + if turned { 10 } else { 0 }
}

#[cfg(test)]
mod tests;
