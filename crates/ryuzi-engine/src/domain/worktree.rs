//! The names of the git worktree a Session works in with `-w, --worktree [name]` (ADR 0087;
//! fixtures/background/worktree-print.json): the check of a given name, the folder and branch it
//! gives, the reason of the git lock, a generated name, and the `worktree` settings that shape a
//! new worktree (fixtures/background/worktree-settings-print.json).

/// The most characters a name may have (chunk-w5hzhzjk.js, by static reading).
pub const NAME_MOST: usize = 64;

/// The file in the worktree's git directory that holds the commit it was made from (ADR 0087).
pub const BASE_FILE: &str = "RYUZI_BASE";

/// The repository configuration key that records that Ryuzi turned on git's per-worktree
/// configuration for a sparse checkout (ADR 0087).
pub const CONFIG_MARK: &str = "ryuzi.enabledWorktreeConfigExtension";

/// The `worktree` settings that shape a new worktree.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// `symlinkDirectories`: folders of the main checkout linked into the worktree.
    pub symlink_directories: Vec<String>,
    /// `sparsePaths`: the only paths checked out, through a cone-mode sparse checkout.
    pub sparse_paths: Vec<String>,
    /// `baseRef` is `head`: the branch starts at the local HEAD instead of origin's default
    /// branch.
    pub base_ref_head: bool,
}

/// Why `name` cannot name a worktree, in the comparator's words, or `None` when it can: at most
/// 64 characters, and each `/`-separated segment neither `.` nor `..`, not `.git` and made of
/// letters, digits, dots, underscores and dashes (worktree-print.json, the backslash case;
/// chunk-w5hzhzjk.js for the others, by static reading).
pub fn refusal(name: &str) -> Option<String> {
    let length = name.chars().count();
    if length > NAME_MOST {
        return Some(format!(
            "Invalid worktree name: must be {NAME_MOST} characters or fewer (got {length})"
        ));
    }
    for segment in name.split('/') {
        if segment == "." || segment == ".." {
            return Some(format!(
                "Invalid worktree name \"{name}\": must not contain \".\" or \"..\" path segments"
            ));
        }
        if segment.to_ascii_lowercase().trim_end_matches('.') == ".git" {
            return Some(format!(
                "Invalid worktree name \"{name}\": \"{segment}\" is a reserved git directory name"
            ));
        }
        let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
        if segment.is_empty() || !segment.chars().all(allowed) {
            return Some(format!(
                "Invalid worktree name \"{name}\": each \"/\"-separated segment must be non-empty \
                 and contain only letters, digits, dots, underscores, and dashes"
            ));
        }
    }
    None
}

/// The worktree's folder under `.ryuzi/worktrees`: the name with each `/` as `+`.
pub fn folder(name: &str) -> String {
    name.replace('/', "+")
}

/// The branch the worktree is made on: `worktree-` and the folder.
pub fn branch(name: &str) -> String {
    format!("worktree-{}", folder(name))
}

/// The reason of the git lock the Session holds on its worktree: the name as given (ADR 0087).
pub fn lock_reason(name: &str, pid: u32) -> String {
    format!("ryuzi session {name} (pid {pid})")
}

const ADJECTIVES: [&str; 16] = [
    "amber", "bold", "brisk", "calm", "clever", "gentle", "golden", "happy", "lively", "lucky",
    "mellow", "quiet", "rapid", "silver", "sunny", "witty",
];
const GERUNDS: [&str; 16] = [
    "building", "climbing", "drawing", "drifting", "folding", "gliding", "humming", "jumping",
    "mixing", "painting", "reading", "rolling", "sailing", "singing", "spinning", "weaving",
];
const NOUNS: [&str; 16] = [
    "acorn", "badger", "canyon", "comet", "falcon", "harbor", "lantern", "meadow", "otter",
    "pebble", "pine", "river", "robin", "summit", "walnut", "willow",
];

/// A name for a worktree `-w` was given none for: adjective, gerund and noun joined by dashes,
/// picked by `random`'s three numbers (worktree-print.json, the unnamed case: the form only).
pub fn generated_name(random: [u32; 3]) -> String {
    let pick = |words: &[&'static str; 16], n: u32| words[n as usize % words.len()];
    format!(
        "{}-{}-{}",
        pick(&ADJECTIVES, random[0]),
        pick(&GERUNDS, random[1]),
        pick(&NOUNS, random[2])
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_checked_segment_by_segment() {
        assert_eq!(refusal("c12wt"), None);
        assert_eq!(refusal("feat/c12"), None);
        assert_eq!(refusal("a.b_c-d"), None);
        assert_eq!(
            refusal("feat\\c12").as_deref(),
            Some(
                "Invalid worktree name \"feat\\c12\": each \"/\"-separated segment must be \
                 non-empty and contain only letters, digits, dots, underscores, and dashes"
            )
        );
        assert!(refusal("feat//c12").unwrap().contains("must be non-empty"));
        assert!(refusal("a/../b")
            .unwrap()
            .contains("\".\" or \"..\" path segments"));
        assert!(refusal("x/.GIT.")
            .unwrap()
            .contains("\".GIT.\" is a reserved git directory name"));
    }

    #[test]
    fn a_name_has_at_most_64_characters() {
        assert_eq!(refusal(&"a".repeat(64)), None);
        assert_eq!(
            refusal(&"a".repeat(65)).as_deref(),
            Some("Invalid worktree name: must be 64 characters or fewer (got 65)")
        );
    }

    #[test]
    fn folder_branch_and_lock_follow_the_name() {
        assert_eq!(folder("feat/c12"), "feat+c12");
        assert_eq!(branch("feat/c12"), "worktree-feat+c12");
        assert_eq!(lock_reason("feat/c12", 7), "ryuzi session feat/c12 (pid 7)");
    }

    #[test]
    fn a_generated_name_is_three_words() {
        let name = generated_name([1, 17, u32::MAX]);
        assert_eq!(name, "bold-climbing-willow");
        assert_eq!(refusal(&name), None);
    }
}
