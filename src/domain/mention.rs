//! @ mentions: the token being typed, the index of workspace paths a query searches and its
//! ranking, and the text Tab and Enter put in the draft, as the comparator behaves
//! (fixtures/discovery/file-mention.json, mention-list-80x24.json,
//! mention-list-git-commits-120x40.json, git-subfolder-and-worktree-120x40.json).

/// At most this many suggestions are offered.
pub const LIMIT: usize = 15;

/// Points for each query character, a character after a separator, a camel-case start, a
/// match at the start, two characters in a row, the start of a gap, and each skipped character.
const PER_CHARACTER: i64 = 16;
const AFTER_SEPARATOR: i64 = 8;
const CAMEL: i64 = 6;
const AT_START: i64 = 8;
const CONSECUTIVE: i64 = 4;
const GAP_START: i64 = 3;
const GAP_EACH: i64 = 1;
/// The longest query the search reads.
const LONGEST_QUERY: usize = 64;

/// The @ token that ends at the cursor: where its text starts in the draft (after '@', and
/// after an opening quote) and the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub start: usize,
    pub query: String,
    /// The token began with '@"'.
    pub quoted: bool,
}

fn path_character(c: char) -> bool {
    c.is_alphanumeric() || "_-./\\()[]~:".contains(c)
}

/// The @ token before `cursor` in `text`: '@' at the start or after whitespace, then path
/// characters, or a quote and anything but a quote.
pub fn token(text: &[char], cursor: usize) -> Option<Token> {
    let before = &text[..cursor];
    let at = before.iter().rposition(|c| *c == '@')?;
    if at > 0 && !before[at - 1].is_whitespace() {
        return None;
    }
    let rest = &before[at + 1..];
    if rest.first() == Some(&'"') {
        let inner = &rest[1..];
        if inner.contains(&'"') {
            return None;
        }
        return Some(Token {
            start: at + 2,
            query: inner.iter().collect(),
            quoted: true,
        });
    }
    if !rest.iter().all(|c| path_character(*c)) {
        return None;
    }
    Some(Token {
        start: at + 1,
        query: rest.iter().collect(),
        quoted: false,
    })
}

/// What replaces a token's text: the path, quoted when it holds a space. A completed mention
/// closes its quote and is followed by a space; a partial one is not.
pub fn replacement(path: &str, complete: bool) -> String {
    match (path.contains(' '), complete) {
        (true, true) => format!("\"{path}\" "),
        (true, false) => format!("\"{path}"),
        (false, true) => format!("{path} "),
        (false, false) => path.to_owned(),
    }
}

/// The longest prefix all `paths` share.
pub fn common_prefix(paths: &[String]) -> String {
    let Some(first) = paths.first() else {
        return String::new();
    };
    let mut prefix: Vec<char> = first.chars().collect();
    for path in &paths[1..] {
        let shared = prefix
            .iter()
            .zip(path.chars())
            .take_while(|(a, b)| **a == *b)
            .count();
        prefix.truncate(shared);
    }
    prefix.into_iter().collect()
}

/// The paths a query searches: folders and files, each once, in index order.
#[derive(Debug, Clone, Default)]
pub struct Index {
    paths: Vec<String>,
}

impl Index {
    pub fn new(paths: Vec<String>) -> Index {
        let mut seen = std::collections::HashSet::new();
        let paths = paths
            .into_iter()
            .filter(|path| !path.is_empty() && seen.insert(path.clone()))
            .collect();
        Index { paths }
    }

    /// The paths that hold the query's characters in order, ignoring case unless the query has
    /// a capital letter, best first and at most `LIMIT`; ties keep the index order.
    pub fn search(&self, query: &str) -> Vec<String> {
        let query: Vec<char> = query.chars().take(LONGEST_QUERY).collect();
        if query.is_empty() {
            return Vec::new();
        }
        let exact = query.iter().any(|c| c.is_uppercase());
        let mut scored: Vec<(i64, &String)> = self
            .paths
            .iter()
            .filter_map(|path| score(path, &query, exact).map(|score| (score, path)))
            .collect();
        scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        scored
            .into_iter()
            .take(LIMIT)
            .map(|(_, path)| path.clone())
            .collect()
    }
}

/// The folders that hold `paths`, deepest first for each path, each once, ending with
/// `separator`, in the order the paths name them.
pub fn folders(paths: &[String], separator: char) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut folders = Vec::new();
    for path in paths {
        let mut end = path.len();
        while let Some(at) = path[..end].rfind(['/', '\\']) {
            let folder = &path[..at];
            if folder.is_empty() || folder == "." || folder.ends_with(':') {
                break;
            }
            if !seen.insert(folder.to_owned()) {
                break;
            }
            folders.push(format!("{folder}{separator}"));
            end = at;
        }
    }
    folders
}

fn separator(c: char) -> bool {
    matches!(c, '/' | '\\' | '-' | '_' | '.' | ' ')
}

/// Points for the character at `at` of `path`: at the start, after a separator, or a capital
/// after a small letter.
fn boundary(path: &[char], at: usize) -> i64 {
    if at == 0 {
        return AT_START;
    }
    let before = path[at - 1];
    if separator(before) {
        AFTER_SEPARATOR
    } else if before.is_ascii_lowercase() && path[at].is_ascii_uppercase() {
        CAMEL
    } else {
        0
    }
}

/// The positions of `query` in `text` from `from`, each character after the last.
fn positions(text: &[char], query: &[char], from: usize) -> Option<Vec<usize>> {
    let mut found = Vec::with_capacity(query.len());
    let mut next = from;
    for c in query {
        let at = next + text[next..].iter().position(|t| t == c)?;
        found.push(at);
        next = at + 1;
    }
    Some(found)
}

/// Points for runs and gaps between consecutive positions.
fn runs(found: &[usize]) -> i64 {
    found
        .windows(2)
        .map(|pair| match pair[1] - pair[0] - 1 {
            0 => CONSECUTIVE,
            gap => -(GAP_START + gap as i64 * GAP_EACH),
        })
        .sum()
}

/// The score of `path` for `query`, if it holds the query's characters in order: the leftmost
/// match, or one inside the last path segment when the first has gaps and that scores more.
fn score(path: &str, query: &[char], exact: bool) -> Option<i64> {
    let original: Vec<char> = path.chars().collect();
    let lower: Vec<char> = path.to_lowercase().chars().collect();
    let text = if exact { &original } else { &lower };
    let found = positions(text, query, 0)?;
    let at = |found: &[usize]| -> i64 {
        found
            .iter()
            .map(|at| original.get(*at).map_or(0, |_| boundary(&original, *at)))
            .sum()
    };
    let gaps = runs(&found) < CONSECUTIVE * (query.len() as i64 - 1);
    let mut best = runs(&found) + at(&found);
    // The last segment starts after the last separator that is not the final character.
    let last = match lower.len() == original.len() {
        true => lower[..lower.len().saturating_sub(1)]
            .iter()
            .rposition(|c| *c == '/' || *c == '\\')
            .map_or(0, |at| at + 1),
        false => 0,
    };
    if gaps && found[0] < last {
        if let Some(inside) = positions(text, query, last) {
            let other = runs(&inside) + at(&inside);
            best = best.max(other);
        }
    }
    let length = lower.len() as i64;
    Some(best + query.len() as i64 * PER_CHARACTER + (32 - (length >> 2)).max(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(paths: &[&str]) -> Index {
        Index::new(paths.iter().map(|path| path.to_string()).collect())
    }

    #[test]
    fn a_token_starts_at_an_at_sign_after_a_space() {
        let text: Vec<char> = "look at @src/ap".chars().collect();
        let found = token(&text, text.len()).unwrap();
        assert_eq!((found.start, found.query.as_str()), (9, "src/ap"));
        let text: Vec<char> = "mail@host".chars().collect();
        assert_eq!(token(&text, text.len()), None);
        let text: Vec<char> = "@src please".chars().collect();
        assert_eq!(token(&text, text.len()), None);
        let text: Vec<char> = "@\"my no".chars().collect();
        assert_eq!(token(&text, text.len()).unwrap().query, "my no");
    }

    #[test]
    fn folders_come_from_the_paths() {
        let paths: Vec<String> = [
            "docs/guide.md",
            "notes.txt",
            "src/app/main.rs",
            "src/lib.rs",
        ]
        .iter()
        .map(|path| path.to_string())
        .collect();
        assert_eq!(folders(&paths, '\\'), ["docs\\", "src/app\\", "src\\"]);
        let relative = ["..\\src\\app\\main.rs".to_string()];
        assert_eq!(
            folders(&relative, '\\'),
            ["..\\src\\app\\", "..\\src\\", "..\\"]
        );
    }

    #[test]
    fn matches_rank_by_runs_boundaries_and_length() {
        let git = index(&[
            "docs\\",
            "src/app\\",
            "src\\",
            ".gitignore",
            "README.md",
            "docs/guide.md",
            "notes.txt",
            "src/app/main.rs",
            "src/app/util.rs",
            "src/lib.rs",
        ]);
        assert_eq!(
            git.search("src"),
            [
                "src\\",
                "src/app\\",
                "src/lib.rs",
                "src/app/main.rs",
                "src/app/util.rs"
            ]
        );
        assert_eq!(
            git.search("app"),
            ["src/app\\", "src/app/main.rs", "src/app/util.rs"]
        );
        assert_eq!(git.search("READ"), ["README.md"]);
        assert!(git.search("sec").is_empty());
        let kinds = index(&[".gitignore", "ignored.log"]);
        assert_eq!(kinds.search("ign"), ["ignored.log", ".gitignore"]);
        let sub = index(&["..\\notes.txt", "sub-notes.txt"]);
        assert_eq!(sub.search("notes"), ["..\\notes.txt", "sub-notes.txt"]);
    }

    #[test]
    fn tab_and_enter_text() {
        let paths = ["src/app\\", "src/app/main.rs", "src/app/util.rs"].map(String::from);
        assert_eq!(common_prefix(&paths), "src/app");
        assert_eq!(replacement("src\\", true), "src\\ ");
        assert_eq!(replacement("my notes.txt", true), "\"my notes.txt\" ");
    }
}
