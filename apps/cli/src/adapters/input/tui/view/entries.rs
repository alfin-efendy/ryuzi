//! The transcript's entries and how many of them the classic renderer has printed.

use std::cell::Cell;
use std::ops::{Bound, Deref, DerefMut, RangeBounds};
use std::sync::atomic::{AtomicU64, Ordering};

use super::{joined_parts, Entry};

/// The transcript. The classic renderer prints each entry once above its frame and cannot take it
/// back, so it goes on after the ones it has printed. Whatever takes entries out or puts them
/// above others goes through [`Entries::splice`], which moves that count along: an entry that is
/// replaced or taken back never makes a later one count as printed, nor a printed one as new.
#[derive(Debug, Clone, Default)]
pub struct Entries {
    entries: Vec<Entry>,
    printed: Cell<usize>,
    /// The parts that had joined the last printed entry when it was printed ([`joined_parts`]).
    joined: Cell<usize>,
    revision: Revision,
}

/// Names what a transcript holds: where two transcripts, or one at two times, have the same
/// revision, they have the same entries. The layout of a long one is kept by it, as comparing its
/// entries would take most of a frame's time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Revision(u64);

impl Revision {
    /// One that no transcript had before. The default one is that of no entries.
    fn next() -> Self {
        static LAST: AtomicU64 = AtomicU64::new(0);
        Self(LAST.fetch_add(1, Ordering::Relaxed) + 1)
    }
}

impl Entries {
    pub fn revision(&self) -> Revision {
        self.revision
    }

    /// How many entries, from the first on, are printed. The other renderers print none.
    pub fn printed(&self) -> usize {
        self.printed.get()
    }

    /// How many parts of the last printed entry are printed.
    pub fn joined(&self) -> usize {
        self.joined.get()
    }

    /// The first `count` entries are printed as they are now, and no other.
    pub fn print_to(&self, count: usize) {
        self.printed.set(count);
        let last = self.entries[..count].last();
        self.joined.set(last.map_or(0, joined_parts));
    }

    pub fn push(&mut self, entry: Entry) {
        self.extend([entry]);
    }

    pub fn pop(&mut self) -> Option<Entry> {
        let last = self.len().checked_sub(1)?;
        Some(self.remove(last))
    }

    pub fn insert(&mut self, at: usize, entry: Entry) {
        self.splice(at..at, [entry]);
    }

    pub fn remove(&mut self, at: usize) -> Entry {
        self.splice(at..=at, []).remove(0)
    }

    pub fn truncate(&mut self, count: usize) {
        self.splice(count.min(self.len()).., []);
    }

    pub fn clear(&mut self) {
        self.truncate(0);
    }

    /// Puts `with` in the place of the entries in `range`, which it gives. What is put above a
    /// printed entry counts as printed too: the classic renderer cannot draw it there without
    /// printing the transcript again.
    pub fn splice(
        &mut self,
        range: impl RangeBounds<usize>,
        with: impl IntoIterator<Item = Entry>,
    ) -> Vec<Entry> {
        let start = match range.start_bound() {
            Bound::Included(at) => *at,
            Bound::Excluded(at) => at + 1,
            Bound::Unbounded => 0,
        };
        let end = match range.end_bound() {
            Bound::Included(at) => at + 1,
            Bound::Excluded(at) => *at,
            Bound::Unbounded => self.len(),
        };
        let before = self.len();
        let below = before - end;
        let removed: Vec<_> = self.entries.splice(start..end, with).collect();
        if !removed.is_empty() || self.len() != before {
            self.revision = Revision::next();
        }
        let printed = self.printed();
        if printed > end {
            // The printed entries below the range stay the last ones.
            self.printed.set(self.len() - below + (printed - end));
        } else if printed > start {
            self.print_to(start);
        }
        removed
    }
}

/// The entries themselves can change in place, not which there are.
impl Deref for Entries {
    type Target = [Entry];

    fn deref(&self) -> &[Entry] {
        &self.entries
    }
}

/// Whoever takes them so may change them, which has the transcript laid out again: what looks at
/// every frame or poll whether there is something to change looks without.
impl DerefMut for Entries {
    fn deref_mut(&mut self) -> &mut [Entry] {
        self.revision = Revision::next();
        &mut self.entries
    }
}

impl Extend<Entry> for Entries {
    fn extend<T: IntoIterator<Item = Entry>>(&mut self, entries: T) {
        let before = self.len();
        self.entries.extend(entries);
        if self.len() != before {
            self.revision = Revision::next();
        }
    }
}

impl From<Vec<Entry>> for Entries {
    fn from(entries: Vec<Entry>) -> Self {
        Self {
            entries,
            revision: Revision::next(),
            ..Self::default()
        }
    }
}

impl From<Entries> for Vec<Entry> {
    fn from(entries: Entries) -> Self {
        entries.entries
    }
}

#[cfg(test)]
impl AsRef<[Entry]> for Entries {
    fn as_ref(&self) -> &[Entry] {
        self
    }
}

/// The same entries, wherever the classic renderer stands among them.
#[cfg(test)]
impl<T: AsRef<[Entry]> + ?Sized> PartialEq<T> for Entries {
    fn eq(&self, other: &T) -> bool {
        **self == *other.as_ref()
    }
}

#[cfg(test)]
impl PartialEq<Entries> for Vec<Entry> {
    fn eq(&self, other: &Entries) -> bool {
        **self == **other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(text: &str) -> Entry {
        Entry::Row(text.into())
    }

    /// The first three of five entries printed.
    fn printed() -> Entries {
        let entries: Entries = ["a", "b", "c", "d", "e"].map(row).to_vec().into();
        entries.print_to(3);
        entries
    }

    fn left(entries: &Entries) -> &[Entry] {
        &entries[entries.printed()..]
    }

    /// Each change of the entries gives a revision that none had before, and nothing else gives
    /// one: a layout is kept as long as the revision stays.
    #[test]
    fn the_revision_follows_the_entries() {
        type Case = (&'static str, bool, fn(&mut Entries));
        let cases: [Case; 14] = [
            ("push", true, |e| e.push(row("x"))),
            ("pop", true, |e| drop(e.pop())),
            ("insert", true, |e| e.insert(0, row("x"))),
            ("remove", true, |e| drop(e.remove(0))),
            ("truncate", true, |e| e.truncate(1)),
            ("clear", true, Entries::clear),
            ("splice", true, |e| drop(e.splice(..1, [row("x")]))),
            ("extend", true, |e| e.extend([row("x")])),
            ("one replaced", true, |e| e[1] = row("x")),
            ("the last changed", true, |e| {
                *e.last_mut().unwrap() = row("x");
            }),
            ("extend by none", false, |e| e.extend([])),
            ("truncate to more", false, |e| e.truncate(9)),
            ("read", false, |e| {
                assert!(e.iter().len() == 5 && e.last() == Some(&row("e")) && e[0] == row("a"));
            }),
            ("printed", false, |e| e.print_to(5)),
        ];
        assert_eq!(Entries::default().revision(), Entries::default().revision());
        for (name, changes, change) in cases {
            let mut entries = printed();
            let (before, copy) = (entries.revision(), entries.clone());
            assert_ne!(before, Entries::default().revision());
            change(&mut entries);
            assert_eq!(entries.revision() != before, changes, "{name}");
            assert_eq!(copy.revision(), before, "{name}: of the copy");
            let other = copy.clone();
            let mut copy = copy;
            change(&mut copy);
            assert_eq!(other.revision() != copy.revision(), changes, "{name}");
            assert_eq!(copy.revision() != entries.revision(), changes, "{name}");
        }
    }

    /// Whatever leaves the printed entries takes none of the others with it, and nothing printed
    /// is left over.
    #[test]
    fn a_change_of_the_entries_moves_the_printed_count() {
        type Case = (&'static str, fn(&mut Entries), &'static [&'static str]);
        let cases: [Case; 11] = [
            (
                "one for two",
                |e| drop(e.splice(1..3, [row("x")])),
                &["x", "d", "e"],
            ),
            (
                "one for two above",
                |e| drop(e.splice(0..2, [row("x")])),
                &["d", "e"],
            ),
            (
                "two for one above",
                |e| drop(e.splice(..1, ["x", "y"].map(row))),
                &["d", "e"],
            ),
            (
                "across the count",
                |e| drop(e.splice(2..4, [row("x")])),
                &["x", "e"],
            ),
            (
                "below the count",
                |e| drop(e.splice(3.., [row("x")])),
                &["x"],
            ),
            ("remove", |e| drop(e.remove(0)), &["d", "e"]),
            ("remove below", |e| drop(e.remove(4)), &["d"]),
            ("insert above", |e| e.insert(0, row("x")), &["d", "e"]),
            (
                "insert at the count",
                |e| e.insert(3, row("x")),
                &["x", "d", "e"],
            ),
            (
                "truncate and push",
                |e| (e.truncate(1), e.push(row("x"))).1,
                &["x"],
            ),
            (
                "clear and extend",
                |e| (e.clear(), e.extend(["x", "y"].map(row))).1,
                &["x", "y"],
            ),
        ];
        for (name, change, expected) in cases {
            let mut entries = printed();
            change(&mut entries);
            let expected: Vec<_> = expected.iter().map(|text| row(text)).collect();
            assert_eq!(left(&entries), expected, "{name}");
        }
        let mut entries = printed();
        assert_eq!(entries.pop(), Some(row("e")));
        assert_eq!(left(&entries), [row("d")]);
        assert_eq!(
            [entries.pop(), entries.pop()],
            ["d", "c"].map(|of| Some(row(of)))
        );
        entries.push(row("x"));
        assert_eq!(left(&entries), [row("x")]);
    }

    /// What had joined the last printed entry stays known when the entries above it change, so
    /// that only what joins it later is left to print.
    #[test]
    fn a_change_above_the_last_printed_entry_keeps_what_joined_it() {
        let call = || Entry::Rows(vec!["● Read(a)".into(), "  ⎿ No.".into()]);
        for above in [
            |e: &mut Entries| drop(e.remove(0)),
            |e: &mut Entries| e.insert(0, row("x")),
            |e: &mut Entries| drop(e.splice(..2, ["x", "y", "z"].map(row))),
            |e: &mut Entries| e[0] = row("x"),
        ] {
            let mut entries: Entries = vec![row("a"), row("b"), call(), row("d")].into();
            entries.print_to(3);
            above(&mut entries);
            let last = entries.printed() - 1;
            assert_eq!(entries[last], call());
            assert_eq!(entries.joined(), 2);
            if let Entry::Rows(rows) = &mut entries[last] {
                rows.push("later".into());
            }
            let late = super::super::late(&entries[last], entries.joined());
            assert_eq!(late, Some(Entry::Rows(vec!["later".into()])));
        }
        let mut entries: Entries = vec![call(), row("b")].into();
        entries.print_to(2);
        entries.pop();
        assert_eq!([entries.printed(), entries.joined()], [1, 2]);
        entries.print_to(0);
        assert_eq!(entries.joined(), 0);
    }
}
