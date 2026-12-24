//! What the click and drag replays share: the SGR mouse reports they send and the queue of the
//! Provider's replies behind the screens they click.

// Each test crate uses its own part of these helpers.
#![allow(dead_code)]

use std::fs;

use crate::common::mock::MockProvider;
use crate::common::shell::Probe;

/// The SGR mouse report of `button` on the cell at `row` and `column`, both counted from 0, ending
/// in `end`: 'M' for a press, a drag and the wheel, 'm' for a release.
pub fn report(button: i64, row: i64, column: i64, end: char) -> String {
    format!("\x1b[<{button};{};{}{end}", column + 1, row + 1)
}

/// A mock Provider for `model` that answers with `scripts` in their order.
pub fn queued(probe: &Probe, model: &str, scripts: &[String]) -> MockProvider {
    let root = probe.dir("mock");
    let mut args = vec!["--target-model".to_owned(), model.to_owned()];
    for (i, reply) in scripts.iter().enumerate() {
        let path = root.join(format!("{i}.sse"));
        fs::write(&path, reply).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The expected strings are what the builders of `prompt_clicks.rs`, `dialog_clicks.rs`,
    /// `terminal_selection.rs` and `terminal_scrolling.rs` gave for the cell at row 4, column 8.
    #[test]
    fn a_report_is_what_the_four_old_builders_gave() {
        assert_eq!(report(0, 4, 8, 'M'), "\x1b[<0;9;5M", "press");
        assert_eq!(report(32, 4, 8, 'M'), "\x1b[<32;9;5M", "drag");
        assert_eq!(report(0, 4, 8, 'm'), "\x1b[<0;9;5m", "release");
        assert_eq!(report(64, 4, 8, 'M'), "\x1b[<64;9;5M", "wheel");
    }
}
