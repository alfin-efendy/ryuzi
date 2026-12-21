//! The glyphs the screen draws from the reference's figure table, and the plainer ones it draws
//! instead when no variable marks a Unicode terminal (chunk-hek8j1zg.js `We`;
//! fixtures/terminal/terminal-glyphs.json). The table is chosen once, when the shell starts, as
//! the reference chooses it when its module loads. The members both tables share (arrows,
//! bullet, ellipsis, the small pointer and triangles) are drawn as they are.

use std::sync::atomic::{AtomicBool, Ordering};

/// The members of the figure table that differ between a Unicode terminal and any other. Those the
/// screen does not draw are kept for the tests that compare the whole table with its recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glyphs {
    pub checkbox_off: &'static str,
    pub checkbox_on: &'static str,
    pub circle: &'static str,
    #[cfg(test)]
    pub circle_double: &'static str,
    #[cfg(test)]
    pub circle_filled: &'static str,
    #[cfg(test)]
    pub cross: &'static str,
    #[cfg(test)]
    pub info: &'static str,
    #[cfg(test)]
    pub lozenge: &'static str,
    pub pointer: &'static str,
    #[cfg(test)]
    pub radio_off: &'static str,
    #[cfg(test)]
    pub radio_on: &'static str,
    #[cfg(test)]
    pub square_small: &'static str,
    #[cfg(test)]
    pub square_small_filled: &'static str,
    #[cfg(test)]
    pub star: &'static str,
    pub tick: &'static str,
    #[cfg(test)]
    pub triangle_left: &'static str,
    #[cfg(test)]
    pub triangle_right: &'static str,
    #[cfg(test)]
    pub warning: &'static str,
}

/// The table of a terminal the environment marks as showing Unicode.
pub const UNICODE: Glyphs = Glyphs {
    checkbox_off: "☐",
    checkbox_on: "☒",
    circle: "◯",
    #[cfg(test)]
    circle_double: "◎",
    #[cfg(test)]
    circle_filled: "◉",
    #[cfg(test)]
    cross: "✘",
    #[cfg(test)]
    info: "ℹ",
    #[cfg(test)]
    lozenge: "◆",
    pointer: "❯",
    #[cfg(test)]
    radio_off: "◯",
    #[cfg(test)]
    radio_on: "◉",
    #[cfg(test)]
    square_small: "◻",
    #[cfg(test)]
    square_small_filled: "◼",
    #[cfg(test)]
    star: "★",
    tick: "✔",
    #[cfg(test)]
    triangle_left: "◀",
    #[cfg(test)]
    triangle_right: "▶",
    #[cfg(test)]
    warning: "⚠",
};

/// The table of any other terminal.
pub const FALLBACK: Glyphs = Glyphs {
    checkbox_off: "[ ]",
    checkbox_on: "[×]",
    circle: "( )",
    #[cfg(test)]
    circle_double: "( )",
    #[cfg(test)]
    circle_filled: "(*)",
    #[cfg(test)]
    cross: "×",
    #[cfg(test)]
    info: "i",
    #[cfg(test)]
    lozenge: "♦",
    pointer: ">",
    #[cfg(test)]
    radio_off: "( )",
    #[cfg(test)]
    radio_on: "(*)",
    #[cfg(test)]
    square_small: "□",
    #[cfg(test)]
    square_small_filled: "■",
    #[cfg(test)]
    star: "✶",
    tick: "√",
    #[cfg(test)]
    triangle_left: "◄",
    #[cfg(test)]
    triangle_right: "►",
    #[cfg(test)]
    warning: "‼",
};

static PLAIN: AtomicBool = AtomicBool::new(false);

/// Chooses the table for the rest of the process: [`UNICODE`] when `unicode`, else [`FALLBACK`].
pub fn select(unicode: bool) {
    PLAIN.store(!unicode, Ordering::Relaxed);
}

/// The table the shell draws with; [`UNICODE`] until [`select`] chooses.
pub fn glyphs() -> &'static Glyphs {
    #[cfg(test)]
    if let Some(table) = OVERRIDE.with(std::cell::Cell::get) {
        return table;
    }
    match PLAIN.load(Ordering::Relaxed) {
        true => &FALLBACK,
        false => &UNICODE,
    }
}

#[cfg(test)]
thread_local! {
    static OVERRIDE: std::cell::Cell<Option<&'static Glyphs>> = const { std::cell::Cell::new(None) };
}

/// Runs `draw` on this thread with the [`FALLBACK`] table, as a launch without a Unicode marker.
#[cfg(test)]
pub fn with_fallback<T>(draw: impl FnOnce() -> T) -> T {
    OVERRIDE.with(|table| table.set(Some(&FALLBACK)));
    let drawn = draw();
    OVERRIDE.with(|table| table.set(None));
    drawn
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    const FIXTURE: &str =
        include_str!("../../../../../../tests/fixtures/terminal/terminal-glyphs.json");

    /// Each member of a table under the reference's name.
    fn members(table: &Glyphs) -> Vec<(&'static str, &'static str)> {
        vec![
            ("checkboxOff", table.checkbox_off),
            ("checkboxOn", table.checkbox_on),
            ("circle", table.circle),
            ("circleDouble", table.circle_double),
            ("circleFilled", table.circle_filled),
            ("cross", table.cross),
            ("info", table.info),
            ("lozenge", table.lozenge),
            ("pointer", table.pointer),
            ("radioOff", table.radio_off),
            ("radioOn", table.radio_on),
            ("squareSmall", table.square_small),
            ("squareSmallFilled", table.square_small_filled),
            ("star", table.star),
            ("tick", table.tick),
            ("triangleLeft", table.triangle_left),
            ("triangleRight", table.triangle_right),
            ("warning", table.warning),
        ]
    }

    #[test]
    fn each_table_holds_both_strings_of_every_differing_glyph() {
        let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
        let recorded = fixture["glyphs"].as_object().unwrap();
        let unicode = members(&UNICODE);
        let fallback = members(&FALLBACK);
        assert_eq!(unicode.len(), recorded.len());
        for ((name, unicode), (_, fallback)) in unicode.into_iter().zip(fallback) {
            let pair = &recorded[name];
            assert_eq!(
                unicode,
                pair["unicode"].as_str().unwrap(),
                "{name}: unicode"
            );
            assert_eq!(
                fallback,
                pair["fallback"].as_str().unwrap(),
                "{name}: fallback"
            );
            assert_ne!(unicode, fallback, "{name}");
        }
    }

    #[test]
    fn the_invariant_members_are_not_in_the_table() {
        let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
        let names: Vec<&str> = members(&UNICODE)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        for name in fixture["invariant"].as_object().unwrap().keys() {
            assert!(!names.contains(&name.as_str()), "{name}");
        }
    }

    #[test]
    fn the_fallback_table_is_drawn_only_after_it_is_chosen() {
        assert_eq!(glyphs(), &UNICODE);
        assert_eq!(with_fallback(|| glyphs().pointer), ">");
        assert_eq!(glyphs(), &UNICODE);
    }
}
