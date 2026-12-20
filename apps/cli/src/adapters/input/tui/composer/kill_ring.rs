//! The text the deleting keys keep for Ctrl+Y (chunk-ph6xccwn.js, the kill ring; chunk-
//! vd2jpngb.js `it`, `Wr`, `vn`, `Ln` and `Ur`; fixtures/terminal/composer-kill-yank-120x40.json).
//! Deletions in a row add to one text: Ctrl+K and Meta+D after it, Ctrl+U, Ctrl+W and Ctrl or
//! Meta+Backspace before it. Any other key, and a deletion that took nothing, ends the row; so
//! does Ctrl+Y, as the next deletion starts a new text. The text lasts the launch, across
//! submits. Only the newest text is kept: Meta+Y, which cycles to older ones, is not built.

use super::super::draft::Killed;

#[derive(Debug, Default)]
pub(super) struct KillRing {
    kept: Option<Killed>,
    /// The last key was a deletion that took text.
    killing: bool,
}

impl KillRing {
    /// Keeps `killed`, after the text kept by the deletion before it, or before that text when
    /// `before`.
    pub(super) fn kill(&mut self, killed: Killed, before: bool) {
        if killed.text().is_empty() {
            self.killing = false;
            return;
        }
        match self.kept.as_mut().filter(|_| self.killing) {
            Some(kept) => kept.join(killed, before),
            None => self.kept = Some(killed),
        }
        self.killing = true;
    }

    /// A key that is neither a deletion nor Ctrl+Y.
    pub(super) fn interrupt(&mut self) {
        self.killing = false;
    }

    /// Ctrl+Y: the newest kept text, if there is one.
    pub(super) fn yank(&mut self) -> Option<&Killed> {
        let kept = self.kept.as_ref()?;
        self.killing = false;
        Some(kept)
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::super::super::keys::{Input, Key};
    use super::super::{Catalog, Composer, Effect};

    const WIDTH: usize = 116;
    const HINT: &str = "ctrl+y to paste deleted text";
    const DRAFT: &str = "one two, three\nfour-five  six.seven";

    fn fresh() -> Composer {
        Composer::new(Catalog::new(Vec::new(), Vec::new(), false), None)
    }

    fn press(composer: &mut Composer, keys: &[Key], at: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        for key in keys {
            effects.extend(composer.handle(Input::Key(*key), at, WIDTH, 40));
        }
        effects
    }

    fn typed(composer: &mut Composer, text: &str, at: Instant) {
        for c in text.chars() {
            let key = match c {
                '\n' => Key::Newline,
                c => Key::Char(c),
            };
            press(composer, &[key], at);
        }
    }

    fn with(text: &str, at: Instant) -> Composer {
        let mut composer = fresh();
        typed(&mut composer, text, at);
        composer
    }

    /// The draft's text and cursor.
    fn shown(composer: &Composer) -> (String, usize) {
        (composer.draft().text(), composer.draft().cursor())
    }

    fn state(text: &str, cursor: usize) -> (String, usize) {
        (text.to_owned(), cursor)
    }

    fn submitted(effects: &[Effect]) -> String {
        effects
            .iter()
            .find_map(|effect| match effect {
                Effect::Submit(draft) => Some(draft.request()),
                _ => None,
            })
            .expect("a submit")
    }

    const TO_FIFTH: [Key; 6] = [
        Key::Up,
        Key::CtrlA,
        Key::Right,
        Key::Right,
        Key::Right,
        Key::Right,
    ];

    #[test]
    fn ctrl_k_deletes_to_the_rows_end_then_the_break_and_appends() {
        // composer-kill-yank-120x40.json, ctrl-k.
        let now = Instant::now();
        let mut composer = with(DRAFT, now);
        press(&mut composer, &TO_FIFTH, now);
        press(&mut composer, &[Key::CtrlK], now);
        assert_eq!(shown(&composer), state("one \nfour-five  six.seven", 4));
        press(&mut composer, &[Key::CtrlK], now);
        assert_eq!(shown(&composer), state("one four-five  six.seven", 4));
        press(&mut composer, &[Key::CtrlY], now);
        assert_eq!(shown(&composer), state(DRAFT, 15));
        let effects = press(&mut composer, &[Key::CtrlY, Key::Enter], now);
        assert_eq!(
            submitted(&effects),
            "one two, three\ntwo, three\nfour-five  six.seven"
        );
    }

    #[test]
    fn ctrl_w_deletes_blank_separated_words_across_the_break_and_prepends() {
        // composer-kill-yank-120x40.json, ctrl-w.
        let now = Instant::now();
        let mut composer = with(DRAFT, now);
        press(&mut composer, &[Key::CtrlW], now);
        assert_eq!(shown(&composer), state("one two, three\nfour-five  ", 26));
        press(&mut composer, &[Key::CtrlW], now);
        assert_eq!(shown(&composer), state("one two, three\n", 15));
        press(&mut composer, &[Key::CtrlW], now);
        assert_eq!(shown(&composer), state("one two, ", 9));
        press(&mut composer, &[Key::CtrlY], now);
        assert_eq!(shown(&composer), state(DRAFT, 35));
        // A motion ends the row of deletions: Ctrl+Y puts back only the next one.
        press(&mut composer, &[Key::Left, Key::CtrlW], now);
        assert_eq!(shown(&composer), state("one two, three\nfour-five  n", 26));
        press(&mut composer, &[Key::CtrlY], now);
        assert_eq!(shown(&composer), state(DRAFT, 34));
    }

    #[test]
    fn ctrl_w_treats_a_byte_order_mark_but_not_next_line_as_a_blank() {
        // chunk-vd2jpngb.js isOverWhitespace uses JavaScript's \s.
        let now = Instant::now();
        let mut composer = with("one\u{feff}two\u{85}three", now);
        press(&mut composer, &[Key::CtrlW], now);
        assert_eq!(shown(&composer), state("one\u{feff}", 4));
        press(&mut composer, &[Key::CtrlY], now);
        assert_eq!(shown(&composer), state("one\u{feff}two\u{85}three", 13));
    }

    #[test]
    fn ctrl_u_deletes_to_the_rows_start_then_the_break_and_prepends() {
        // composer-kill-yank-120x40.json, ctrl-u.
        let now = Instant::now();
        let mut composer = with(DRAFT, now);
        press(&mut composer, &[Key::Left; 5], now);
        press(&mut composer, &[Key::CtrlU], now);
        assert_eq!(shown(&composer), state("one two, three\nseven", 15));
        press(&mut composer, &[Key::CtrlU], now);
        assert_eq!(shown(&composer), state("one two, threeseven", 14));
        press(&mut composer, &[Key::CtrlU], now);
        assert_eq!(shown(&composer), state("seven", 0));
        press(&mut composer, &[Key::CtrlY], now);
        assert_eq!(shown(&composer), state(DRAFT, 30));
    }

    #[test]
    fn a_mixed_pair_joins_and_a_deletion_after_ctrl_y_starts_anew() {
        // composer-kill-yank-120x40.json, mixed.
        let now = Instant::now();
        let mut composer = with(DRAFT, now);
        press(&mut composer, &TO_FIFTH, now);
        press(&mut composer, &[Key::CtrlK, Key::CtrlU], now);
        assert_eq!(shown(&composer), state("\nfour-five  six.seven", 0));
        press(&mut composer, &[Key::CtrlY], now);
        assert_eq!(shown(&composer), state(DRAFT, 14));
        press(&mut composer, &[Key::CtrlW], now);
        assert_eq!(
            shown(&composer),
            state("one two, \nfour-five  six.seven", 9)
        );
        press(&mut composer, &[Key::CtrlY], now);
        assert_eq!(shown(&composer), state(DRAFT, 14));
    }

    #[test]
    fn typing_and_an_empty_deletion_end_the_row_of_deletions() {
        // composer-kill-yank-120x40.json, between and empty.
        let now = Instant::now();
        let mut composer = with(DRAFT, now);
        press(&mut composer, &[Key::CtrlW], now);
        typed(&mut composer, "Z", now);
        press(&mut composer, &[Key::CtrlW, Key::CtrlY, Key::CtrlY], now);
        assert_eq!(shown(&composer), state("one two, three\nfour-five  ZZ", 28));
        let mut composer = with(DRAFT, now);
        let keys = [Key::CtrlW, Key::CtrlK, Key::CtrlW, Key::CtrlY];
        press(&mut composer, &keys, now);
        assert_eq!(shown(&composer), state("one two, three\nfour-five  ", 26));
        press(&mut composer, &[Key::CtrlW, Key::CtrlY, Key::CtrlY], now);
        assert_eq!(
            shown(&composer),
            state("one two, three\nfour-five  four-five  ", 37)
        );
    }

    #[test]
    fn ctrl_y_before_any_deletion_changes_nothing_and_the_text_outlasts_a_submit() {
        // composer-kill-yank-120x40.json, yank-first.
        let now = Instant::now();
        let mut composer = fresh();
        press(&mut composer, &[Key::CtrlY], now);
        assert_eq!(shown(&composer), state("", 0));
        typed(&mut composer, "abc", now);
        press(&mut composer, &[Key::CtrlY], now);
        assert_eq!(shown(&composer), state("abc", 3));
        press(&mut composer, &[Key::CtrlU, Key::CtrlY], now);
        let effects = press(&mut composer, &[Key::Enter], now);
        assert_eq!(submitted(&effects), "abc");
        press(&mut composer, &[Key::CtrlY], now);
        assert_eq!(shown(&composer), state("abc", 3));
    }

    #[test]
    fn meta_d_appends_and_meta_backspace_prepends() {
        // composer-kill-yank-120x40.json, meta.
        let now = Instant::now();
        let mut composer = with("one two three four", now);
        press(
            &mut composer,
            &[Key::CtrlA, Key::Meta('d'), Key::Meta('d')],
            now,
        );
        assert_eq!(shown(&composer), state(" three four", 0));
        press(&mut composer, &[Key::CtrlY], now);
        assert_eq!(shown(&composer), state("one two three four", 7));
        press(
            &mut composer,
            &[Key::End, Key::MetaBackspace, Key::CtrlW],
            now,
        );
        assert_eq!(shown(&composer), state("one two ", 8));
        press(&mut composer, &[Key::CtrlY], now);
        assert_eq!(shown(&composer), state("one two three four", 18));
    }

    #[test]
    fn the_hint_needs_three_utf16_units_and_lasts_five_seconds() {
        // composer-kill-yank-120x40.json, yank-first: `ab` shows no hint, `abc` and `😀a` do.
        let now = Instant::now();
        for (text, hint) in [("ab", false), ("abc", true), ("😀a", true), ("é", false)] {
            let mut composer = with(text, now);
            press(&mut composer, &[Key::CtrlU], now);
            let notice = composer.notice();
            assert_eq!(notice.as_deref() == Some(HINT), hint, "{text}: {notice:?}");
        }
        let mut composer = with("abc", now);
        press(&mut composer, &[Key::CtrlU], now);
        composer.expire(now + Duration::from_millis(4999));
        assert_eq!(composer.notice().as_deref(), Some(HINT));
        composer.expire(now + Duration::from_millis(5000));
        assert_ne!(composer.notice().as_deref(), Some(HINT));
        // A deleted line break is one unit: no hint.
        let mut composer = with("abc\n", now);
        press(&mut composer, &[Key::CtrlU], now);
        assert_eq!(shown(&composer), state("abc", 3));
        assert_ne!(composer.notice().as_deref(), Some(HINT));
    }

    #[test]
    fn a_placeholder_is_deleted_whole_and_put_back_with_its_paste() {
        // composer-kill-yank-120x40.json, paste.
        let now = Instant::now();
        let pasted: String = (0..200).map(|i| format!("p{i:03}-")).collect();
        let mut composer = with("pre ", now);
        composer.handle(Input::Paste(pasted.clone()), now, WIDTH, 40);
        assert_eq!(shown(&composer), state("pre [Pasted text #1]", 20));
        press(&mut composer, &[Key::CtrlW], now);
        assert_eq!(shown(&composer), state("pre ", 4));
        press(&mut composer, &[Key::CtrlY], now);
        typed(&mut composer, " post", now);
        press(&mut composer, &[Key::CtrlA, Key::CtrlK, Key::CtrlY], now);
        assert_eq!(shown(&composer), state("pre [Pasted text #1] post", 25));
        let request = submitted(&press(&mut composer, &[Key::Enter], now));
        assert!(
            request.starts_with("pre \n\n<pasted_content id=\""),
            "{request}"
        );
        let content = format!("\">\n{pasted}\n</pasted_content id=\"");
        assert!(request.contains(&content), "{request}");
        assert!(request.ends_with("\">\n\n post"), "{request}");
    }

    #[test]
    fn graphemes_with_a_combining_mark_go_whole() {
        // composer-kill-yank-120x40.json, combining.
        let now = Instant::now();
        let mut composer = with("ab x\u{301}", now);
        press(&mut composer, &[Key::Left, Key::CtrlK], now);
        assert_eq!(shown(&composer), state("ab ", 3));
        press(&mut composer, &[Key::CtrlY, Key::CtrlW], now);
        assert_eq!(shown(&composer), state("ab ", 3));
        // A space with a combining mark is blank by its space.
        let mut composer = with("ab \u{301}", now);
        press(&mut composer, &[Key::CtrlW], now);
        assert_eq!(shown(&composer), state("", 0));
        press(&mut composer, &[Key::CtrlY], now);
        assert_eq!(shown(&composer), state("ab \u{301}", 4));
    }

    #[test]
    fn a_wrapped_line_is_deleted_by_drawn_row() {
        // composer-kill-yank-120x40.json, wrap.
        let now = Instant::now();
        let words: Vec<String> = (0..22).map(|i| format!("word{i:02}")).collect();
        let line = words.join(" ");
        let first = words[..16].join(" ") + " ";
        let mut composer = with(&line, now);
        press(&mut composer, &[Key::CtrlU], now);
        assert_eq!(shown(&composer), state(&first, 112));
        press(&mut composer, &[Key::CtrlY, Key::CtrlA, Key::CtrlK], now);
        assert_eq!(shown(&composer), state(&line[112..], 0));
        press(&mut composer, &[Key::CtrlY], now);
        assert_eq!(shown(&composer), state(&line, 112));
    }
}
