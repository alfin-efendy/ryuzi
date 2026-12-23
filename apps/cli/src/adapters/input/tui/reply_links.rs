use std::time::Instant;

use super::markdown::Mark;
use super::{markdown, selection::MULTI_CLICK, wrap};
use crate::adapters::input::debug::{self, Level};
use crate::adapters::output::opener;

pub(super) struct Links {
    pub open: Box<dyn Fn(&str)>,
    pending: Option<(Instant, String)>,
}

impl Default for Links {
    fn default() -> Self {
        Self {
            open: Box::new(|target| log_failed_start(opener::open(target))),
            pending: None,
        }
    }
}

/// A link program that did not start leaves a warning in the debug log, and the shell goes on.
pub(super) fn log_failed_start(opened: Result<(), String>) {
    if let Err(failure) = opened {
        debug::log(Level::Warn, &failure);
    }
}

impl Links {
    pub fn click(&mut self, url: String, now: Instant) {
        self.pending = Some((now + MULTI_CLICK, url));
    }

    pub fn cancel(&mut self) {
        self.pending = None;
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.pending.as_ref().map(|(at, _)| *at)
    }

    pub fn expire(&mut self, now: Instant) {
        if self.deadline().is_some_and(|at| at <= now) {
            if let Some((_, url)) = self.pending.take() {
                (self.open)(&url);
            }
        }
    }
}

/// The OSC 8 target wins. The reference also searches visible words for
/// URL text, including file URIs without OSC 8 (chunk-jejvrp4j.js, px/yx).
pub(super) fn at(row: &str, marks: &[markdown::Marked], column: usize) -> Option<String> {
    for (from, to, mark) in marks {
        if let Mark::Link(url) = mark {
            if (*from..*to).contains(&column) {
                return Some(url.to_string());
            }
        }
    }
    for (start, _) in row.match_indices("://") {
        let before = &row[..start];
        let Some(scheme) = ["https", "http", "file"]
            .into_iter()
            .find(|s| before.ends_with(s))
        else {
            continue;
        };
        let offset = start - scheme.len();
        let word = row[offset..].split_whitespace().next()?;
        let url = markdown::trim_url(word);
        let left = wrap::cells(&row[..offset]);
        if (left..left + wrap::cells(url)).contains(&column) {
            return Some(url.to_owned());
        }
    }
    None
}
