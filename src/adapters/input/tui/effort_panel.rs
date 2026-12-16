//! The /effort slider. Enter saves, s and Max apply only to this Session.
use super::keys::Key;
use super::model_picker::{display, notice, MAX_WARNING};
use super::wrap;

pub(super) struct Panel {
    levels: Vec<String>,
    initial: Option<usize>,
    position: usize,
    unavailable: bool,
}

pub(super) enum Decision {
    Cancel,
    Apply(String, Option<String>, bool),
}

impl Panel {
    pub fn new(levels: Vec<String>, current: Option<&str>, default: Option<&str>) -> Self {
        let find = |level: &str| levels.iter().position(|v| v == level);
        let initial = current.and_then(find).or_else(|| default.and_then(find));
        Self {
            levels,
            unavailable: false,
            initial,
            position: initial.unwrap_or(0),
        }
    }

    pub fn key(&mut self, key: Key) -> Option<Decision> {
        match key {
            Key::Left => self.position = self.position.saturating_sub(1),
            Key::Right if self.position + 1 < self.levels.len() => self.position += 1,
            Key::Esc => return Some(Decision::Cancel),
            Key::Tab => self.unavailable = !self.unavailable,
            Key::Enter | Key::Char('s') => {
                let level = &self.levels[self.position];
                let applied = (self.initial != Some(self.position)).then(|| notice(level));
                return Some(Decision::Apply(level.clone(), applied, key == Key::Enter));
            }
            _ => {}
        }
        None
    }

    pub fn rows(&self, width: usize) -> Vec<String> {
        let toggle = self.levels.iter().any(|level| level == "xhigh") && width >= 62;
        // Space the stops between the centers of the two outer labels.
        let last = self.levels.len() - 1;
        let left = (self.levels[0].len() - 1) / 2;
        let right = self.levels[last].len() / 2;
        let spacing = self.levels.iter().map(String::len).max().unwrap() + 1;
        let track = 42.max(left + last * spacing + right + 1);
        let span = track - left - right - 1;
        let stop = |i: usize| {
            (i * span)
                .checked_div(last)
                .map_or(track / 2, |offset| left + offset)
        };
        let pad = " ".repeat(width.saturating_sub(track + if toggle { 20 } else { 0 }) / 2);
        let mut labels = String::new();
        for (i, level) in self.levels.iter().enumerate() {
            let label = display(level).1.to_ascii_lowercase();
            let start = stop(i) - (label.len() - 1) / 2;
            labels.push_str(&" ".repeat(start - labels.len()));
            labels.push_str(&label);
        }
        let marker = stop(self.position);
        let mut rows = vec![
            "▔".repeat(width),
            "  Effort".into(),
            String::new(),
            format!("{pad}Faster{}Smarter", " ".repeat(track - 13)),
            format!(
                "{pad}{}▲{}",
                "─".repeat(marker),
                "─".repeat(track - marker - 1)
            ),
            format!("{pad}{labels}"),
        ];
        if toggle {
            rows[4].push_str("      Ultracode  off");
            rows[5].push_str("      Tab to toggle");
            rows.push(String::new());
        }
        if self.unavailable {
            rows.push(format!("  {UNAVAILABLE}"));
        }
        let max = self.levels[self.position] == "max";
        if max {
            for line in wrap::words(MAX_WARNING, width) {
                let indent = width.saturating_sub(line.len()).div_ceil(2);
                rows.push(format!("{}{line}", " ".repeat(indent)));
            }
        }
        rows.push(String::new());
        rows.push(
            if max {
                "  ←/→ to adjust · Enter to use this session only · Esc to cancel"
            } else {
                "  ←/→ to adjust · s to use this session only · Enter to save · Esc to cancel"
            }
            .into(),
        );
        rows
    }
}

pub(super) const UNAVAILABLE: &str =
    "Ultracode needs dynamic workflows, which are unavailable in this build.";

pub(super) fn receipt(level: &str, saved: bool) -> String {
    let scope = if saved {
        "saved as your default for new sessions"
    } else {
        "this session only"
    };
    let detail = match level {
        "low" => ": Quick, straightforward implementation with minimal overhead",
        "medium" => ": Balanced approach with standard implementation",
        "high" => ": Comprehensive implementation with extensive testing and documentation",
        "xhigh" => ": Deeper reasoning than high, just below maximum",
        "max" => ": Maximum capability with deepest reasoning. May use excessive tokens resulting in long response times or overthinking. Use sparingly for the hardest tasks.",
        _ => "",
    };
    format!("Set effort level to {level} ({scope}){detail}")
}
