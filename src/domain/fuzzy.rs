//! The fuzzy index the command menu ranks with, as the comparator's matcher behaves
//! (fixtures/discovery/filter-and-help.json, aliases.json): each item has weighted texts, each
//! text is graded by a bitap search that allows errors, and an item's score is the product of
//! its texts' grades raised to their weights. Lower scores are better.
//!
//! Provenance: written to reproduce the comparator's ranking, from the fixtures and a static
//! reading of the comparator's own matcher (.scratch/full-product/clearances/
//! P04-filter-and-aliases.json), whose search steps this module follows. That matcher is not
//! Fuse.js, but it scores as Fuse.js (Apache-2.0) does: errors / length plus distance / 100, a
//! 0.001 floor, an exact grade counted as f64::EPSILON, and a norm of 1 / sqrt(words) rounded to
//! three decimals. Only that scoring behavior is shared with Fuse.js; no Fuse.js code was used
//! or adapted, and THIRD_PARTY_NOTICES.md lists Fuse.js under "Behavior matched".

/// The longest pattern one bitap word holds.
const WORD: usize = 32;

/// A pattern of up to 32 characters, and where it starts in the whole pattern.
struct Piece {
    text: Vec<char>,
    offset: usize,
}

impl Piece {
    /// The bits of the positions where `c` stands in the piece.
    fn mask(&self, c: char) -> u32 {
        self.text
            .iter()
            .enumerate()
            .filter(|(_, p)| **p == c)
            .fold(0, |mask, (at, _)| mask | 1 << at)
    }
}

/// A lower-cased pattern split into the pieces the search runs one by one.
pub struct Pattern {
    text: Vec<char>,
    pieces: Vec<Piece>,
    threshold: f64,
}

impl Pattern {
    pub fn new(pattern: &str, threshold: f64) -> Pattern {
        let text: Vec<char> = pattern.to_lowercase().chars().collect();
        let mut pieces = Vec::new();
        let mut start = 0;
        while start < text.len() {
            let offset = start.min(text.len().saturating_sub(WORD));
            let end = (offset + WORD).min(text.len());
            pieces.push(Piece {
                text: text[offset..end].to_vec(),
                offset,
            });
            start += WORD;
        }
        Pattern {
            text,
            pieces,
            threshold,
        }
    }

    /// The grade of `text`: 0 when it equals the pattern, the mean grade of the pieces when one
    /// of them matches within the threshold, and `None` otherwise.
    pub fn grade(&self, text: &str) -> Option<f64> {
        let text: Vec<char> = text.to_lowercase().chars().collect();
        if text == self.text {
            return Some(0.0);
        }
        if self.pieces.is_empty() {
            return None;
        }
        let mut total = 0.0;
        let mut matched = false;
        for piece in &self.pieces {
            let grade = bitap(piece, &text, self.threshold);
            matched |= grade > 0.0;
            total += grade.abs();
        }
        matched.then(|| total / self.pieces.len() as f64)
    }
}

/// The bitap search of `piece` in `text` from the piece's own offset. Each error level scans
/// from the right within the distance the threshold leaves; a match at distance R with p errors
/// grades p / length + R / 100 and narrows the levels after it. Negative when no match was taken.
fn bitap(piece: &Piece, text: &[char], threshold: f64) -> f64 {
    let length = piece.text.len();
    let expected = piece.offset.min(text.len());
    let top: u32 = 1 << (length - 1);
    let mut row = vec![0u32; text.len() + length + 2];
    let mut best = threshold;
    let mut grade = 1.0f64;
    let mut taken = false;
    let mut errors = 0;
    while errors < length && errors as f64 / length as f64 <= best {
        let accuracy = errors as f64 / length as f64;
        let mut reach = ((best - accuracy) * 100.0).floor() as i64 + 1;
        while accuracy + reach as f64 / 100.0 > best {
            reach -= 1;
        }
        let reach_cells = reach.max(0) as usize;
        let carry: u32 = if errors == 0 { 0 } else { u32::MAX };
        let mut lowest = expected.saturating_sub(reach_cells);
        let mut at = (expected + reach_cells + length).min(text.len());
        let mut right = row[at];
        let mut state = ((((1u64 << errors) - 1) << (length - errors)) & 0xffff_ffff) as u32;
        row[at] = state;
        while at > lowest {
            at -= 1;
            let left = row[at];
            state = ((state >> 1 | top) & piece.mask(text[at]))
                | (((left | right) >> 1 | top | right) & carry);
            row[at] = state;
            right = left;
            if state & 1 != 0 {
                let distance = at.abs_diff(expected) as i64;
                grade = accuracy + distance as f64 / 100.0;
                if distance <= reach {
                    taken = true;
                    best = grade;
                    reach = distance;
                    lowest = expected.saturating_sub(distance as usize + 1);
                }
                if at <= expected {
                    break;
                }
            }
        }
        errors += 1;
    }
    let grade = grade.max(0.001);
    if taken {
        grade
    } else {
        -grade
    }
}

/// One text of an item and its key's weight.
pub struct Text {
    pub text: String,
    pub weight: f64,
}

/// The items that matched `pattern`, by index, with their scores, best first; ties keep the
/// items' order. Blank texts are left out.
pub fn search(items: &[Vec<Text>], pattern: &Pattern) -> Vec<(usize, f64)> {
    let mut found: Vec<(usize, f64)> = Vec::new();
    for (index, texts) in items.iter().enumerate() {
        for text in texts.iter().filter(|text| !text.text.trim().is_empty()) {
            let Some(grade) = pattern.grade(&text.text) else {
                continue;
            };
            if found.last().map(|(owner, _)| *owner) != Some(index) {
                found.push((index, 1.0));
            }
            let grade = if grade == 0.0 { f64::EPSILON } else { grade };
            let words = text.text.split(' ').filter(|word| !word.is_empty()).count();
            let norm = (1.0 / (words as f64).sqrt() * 1000.0).round() / 1000.0;
            if let Some(last) = found.last_mut() {
                last.1 *= grade.powf(text.weight * norm);
            }
        }
    }
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exact_text_grades_zero_and_a_substring_by_its_distance() {
        let he = Pattern::new("he", 0.3);
        assert_eq!(he.grade("he"), Some(0.0));
        assert_eq!(he.grade("help"), Some(0.001));
        assert_eq!(he.grade("theme"), Some(0.01));
        assert_eq!(he.grade("bashes"), Some(0.03));
        assert_eq!(he.grade("tasks"), None);
        // Three characters allow no error at threshold 0.3.
        assert_eq!(Pattern::new("new", 0.3).grade("now"), None);
    }

    #[test]
    fn a_longer_pattern_allows_an_error() {
        let pattern = Pattern::new("frontend:f", 0.3);
        let grade = pattern.grade("frontend:component").unwrap();
        assert!((grade - 0.1).abs() < 1e-9, "{grade}");
    }

    #[test]
    fn items_are_ranked_by_the_product_of_their_weighted_grades() {
        let item = |texts: &[(&str, f64)]| -> Vec<Text> {
            texts
                .iter()
                .map(|(text, weight)| Text {
                    text: (*text).into(),
                    weight: *weight,
                })
                .collect()
        };
        let items = [
            item(&[("memory", 3.0), ("memory", 2.0)]),
            item(&[("auto-mode-setup", 3.0), ("setup", 2.0), ("mode", 2.0)]),
            item(&[("tasks", 3.0)]),
        ];
        let found = search(&items, &Pattern::new("mo", 0.3));
        let order: Vec<usize> = found.iter().map(|(index, _)| *index).collect();
        assert_eq!(order, [1, 0]);
    }
}
