//! Near-miss suggestions for an unknown long option, by the matching rule recorded in
//! `fixtures/cli/near-miss-option.json`.

/// A candidate more edits away than this is never suggested.
const MAX_DISTANCE: usize = 3;
/// A candidate whose similarity is at most this is never suggested.
const MIN_SIMILARITY: f64 = 0.4;
/// A candidate shorter than this, without its dashes, is never suggested.
const MIN_CANDIDATE_LEN: usize = 2;

/// The candidates closest to `option`, in alphabetical order. Only an unknown `--` option has
/// any. Names are compared without their leading dashes, in UTF-16 code units.
pub fn closest(
    option: &str,
    candidates: impl IntoIterator<Item = &'static str>,
) -> Vec<&'static str> {
    let Some(name) = option.strip_prefix("--") else {
        return Vec::new();
    };
    let name: Vec<u16> = name.encode_utf16().collect();
    let mut best = MAX_DISTANCE;
    let mut closest = Vec::new();
    for candidate in candidates {
        let bare = candidate.strip_prefix("--").unwrap_or(candidate);
        let other: Vec<u16> = bare.encode_utf16().collect();
        if other.len() < MIN_CANDIDATE_LEN {
            continue;
        }
        let distance = distance(&name, &other);
        let longer = name.len().max(other.len());
        let similarity = (longer - distance) as f64 / longer as f64;
        if distance > best || similarity <= MIN_SIMILARITY {
            continue;
        }
        if distance < best {
            best = distance;
            closest.clear();
        }
        closest.push(candidate);
    }
    // Case-insensitive first, as a locale-aware comparison orders these ASCII names.
    closest.sort_by_key(|candidate| (candidate.to_ascii_lowercase(), *candidate));
    closest
}

/// Optimal string alignment distance: insertions, deletions, substitutions and transpositions
/// of adjacent units each cost 1, and no unit is edited twice.
fn distance(a: &[u16], b: &[u16]) -> usize {
    let mut before_previous = vec![0; b.len() + 1];
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        current[0] = i;
        for j in 1..=b.len() {
            let substitution = previous[j - 1] + usize::from(a[i - 1] != b[j - 1]);
            current[j] = substitution.min(previous[j] + 1).min(current[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                current[j] = current[j].min(before_previous[j - 2] + 1);
            }
        }
        std::mem::swap(&mut before_previous, &mut previous);
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

#[cfg(test)]
mod tests {
    use super::closest;

    const CANDIDATES: [&str; 6] = ["--bare", "--name", "--file", "--ide", "--version", "--x"];

    #[test]
    fn proof_of_the_gate_fails() {
        assert_eq!("gate".len(), 5, "made to fail by ticket 13");
    }

    #[test]
    fn lists_every_candidate_at_the_smallest_distance_in_order() {
        assert_eq!(closest("--bame", CANDIDATES), ["--bare", "--name"]);
        assert_eq!(closest("--fide", CANDIDATES), ["--file", "--ide"]);
        assert_eq!(closest("--verison", CANDIDATES), ["--version"]);
    }

    #[test]
    fn counts_an_adjacent_transposition_as_one_edit() {
        // "--vxrsion" is two substitutions away; as two substitutions, "--version" would tie.
        assert_eq!(
            closest("--vresion", ["--version", "--vxrsion"]),
            ["--version"]
        );
    }

    #[test]
    fn skips_far_dissimilar_and_short_candidates() {
        // Four edits away.
        assert!(closest("--vxxxxon", ["--version"]).is_empty());
        // Three edits in five units: similarity 0.4.
        assert!(closest("--mxxxl", ["--model"]).is_empty());
        // Three edits in six units: similarity 0.5.
        assert_eq!(closest("--mxxxls", ["--models"]), ["--models"]);
        // One edit, but the candidate has a single character.
        assert!(closest("--y", CANDIDATES).is_empty());
    }

    #[test]
    fn suggests_nothing_for_a_short_option() {
        assert!(closest("-x", CANDIDATES).is_empty());
    }
}
