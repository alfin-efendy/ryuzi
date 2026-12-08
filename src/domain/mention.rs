//! @ mentions: the index of paths a query searches and its ranking, and the suggestions a bare
//! '@' or a query offers, files and agents merged by score, as the comparator behaves
//! (fixtures/discovery/file-mention.json, mention-list-80x24.json,
//! mention-list-git-commits-120x40.json, git-subfolder-and-worktree-120x40.json,
//! agent-mentions-120x40.json). The token at the cursor, the text Tab and Enter insert and the
//! rows are the composer's (src/adapters/input/tui/mentions.rs).

use super::agent::Agent;
use super::fuzzy::{self, Pattern, Text};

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

/// The longest description an agent suggestion carries, and the threshold an agent's texts are
/// matched with.
const AGENT_DESCRIPTION: usize = 60;
const AGENT_THRESHOLD: f64 = 0.6;

/// What the @ list offers: a path, or an agent with its description cut to
/// [`AGENT_DESCRIPTION`] characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Suggestion {
    Path(String),
    Agent(Agent),
}

impl Suggestion {
    fn agent(agent: &Agent) -> Suggestion {
        Suggestion::Agent(Agent {
            name: agent.name.clone(),
            description: cut(&agent.description, AGENT_DESCRIPTION),
        })
    }

    /// The text the list shows and the draft receives: the path, or the agent's label.
    pub fn text(&self) -> String {
        match self {
            Suggestion::Path(path) => path.clone(),
            Suggestion::Agent(agent) => agent.label(),
        }
    }
}

/// What a bare '@' offers: the launch folder's `entries`, then every agent, at most [`LIMIT`].
pub fn listing(entries: Vec<String>, agents: &[Agent]) -> Vec<Suggestion> {
    entries
        .into_iter()
        .map(Suggestion::Path)
        .chain(agents.iter().map(Suggestion::agent))
        .take(LIMIT)
        .collect()
}

/// What a query offers, best first and at most [`LIMIT`]: the paths the index finds, each
/// scored by its rank among them (rank / count, raised by a twentieth up to 1 for a path that
/// holds 'test'), and the agents whose name or label holds the query, ignoring case, scored by
/// the menu's matcher over the label (weight 2), the description (1) and the name (3). Lower
/// scores lead; ties keep the paths first.
pub fn suggestions(index: &Index, agents: &[Agent], query: &str) -> Vec<Suggestion> {
    let paths = index.search(query);
    let count = paths.len() as f64;
    let mut scored: Vec<(f64, Suggestion)> = paths
        .into_iter()
        .enumerate()
        .map(|(rank, path)| {
            let score = rank as f64 / count;
            let score = match path.contains("test") {
                true => (score * 1.05).min(1.0),
                false => score,
            };
            (score, Suggestion::Path(path))
        })
        .collect();
    let query = query.to_lowercase();
    let named: Vec<&Agent> = agents
        .iter()
        .filter(|agent| {
            agent.name.to_lowercase().contains(&query)
                || agent.label().to_lowercase().contains(&query)
        })
        .collect();
    let items: Vec<Vec<Text>> = named
        .iter()
        .map(|agent| {
            vec![
                Text {
                    text: agent.label(),
                    weight: 2.0,
                },
                Text {
                    text: cut(&agent.description, AGENT_DESCRIPTION),
                    weight: 1.0,
                },
                Text {
                    text: agent.name.clone(),
                    weight: 3.0,
                },
            ]
        })
        .collect();
    let pattern = Pattern::new(&query, AGENT_THRESHOLD);
    scored.extend(
        fuzzy::search(&items, &pattern)
            .into_iter()
            .map(|(at, score)| (score, Suggestion::agent(named[at]))),
    );
    scored.sort_by(|a, b| a.0.total_cmp(&b.0));
    scored
        .into_iter()
        .take(LIMIT)
        .map(|(_, suggestion)| suggestion)
        .collect()
}

/// `text` in at most `most` characters, ending with '…' when it had to be cut.
pub fn cut(text: &str, most: usize) -> String {
    match text.chars().count() <= most {
        true => text.to_owned(),
        false => format!(
            "{}…",
            text.chars()
                .take(most.saturating_sub(1))
                .collect::<String>()
        ),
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

    fn agent(name: &str, description: &str) -> Agent {
        Agent {
            name: name.into(),
            description: description.into(),
        }
    }

    #[test]
    fn a_query_merges_paths_and_agents_by_score() {
        // agent-mentions-120x40.json, form A: the relative folder ranks first, then the agents
        // whose names hold 'agent', by the matcher, then the other paths by the index's ranking.
        let agents = [
            agent(
                "agent-with-a-much-longer-probe-name",
                "Probe agent whose description is long enough to be cut at the end of the mention row",
            ),
            agent("probe-project-agent", "Probe project agent for mention checks"),
            agent("probe-user-agent", "Probe user agent for mention checks"),
            agent("shared-agent", "Shared agent (project copy)"),
        ];
        let index = index(&[
            ".ryuzi\\agents\\",
            ".ryuzi\\agents\\probe-project-agent.md",
            ".ryuzi\\agents\\shared-agent.md",
            "README.md",
        ]);
        let texts: Vec<String> = suggestions(&index, &agents, "agent")
            .iter()
            .map(Suggestion::text)
            .collect();
        assert_eq!(
            texts,
            [
                ".ryuzi\\agents\\",
                "agent-with-a-much-longer-probe-name (agent)",
                "shared-agent (agent)",
                "probe-user-agent (agent)",
                "probe-project-agent (agent)",
                ".ryuzi\\agents\\shared-agent.md",
                ".ryuzi\\agents\\probe-project-agent.md",
            ]
        );
        let shared: Vec<String> = suggestions(&index, &agents, "shared")
            .iter()
            .map(Suggestion::text)
            .collect();
        assert_eq!(
            shared,
            [".ryuzi\\agents\\shared-agent.md", "shared-agent (agent)"]
        );
        let Suggestion::Agent(found) = &suggestions(&index, &agents, "much")[0] else {
            panic!("no agent for 'much'");
        };
        assert_eq!(
            found.description,
            "Probe agent whose description is long enough to be cut at t…"
        );
    }

    #[test]
    fn a_bare_at_lists_the_entries_then_the_agents() {
        let agents = [agent("probe-user-agent", "Probe user agent")];
        let listed = listing(vec!["notes.txt".into(), "src\\".into()], &agents);
        let texts: Vec<String> = listed.iter().map(Suggestion::text).collect();
        assert_eq!(texts, ["notes.txt", "src\\", "probe-user-agent (agent)"]);
        let many: Vec<String> = (0..20).map(|n| format!("f{n:02}.txt")).collect();
        assert_eq!(listing(many, &agents).len(), LIMIT);
    }
}
