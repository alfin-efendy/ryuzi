//! The instruction files a Session sends (ADR 0026): `AGENTS.md` in the profile directory, then in
//! each folder from the outermost above the working directory down to it `AGENTS.md`,
//! `.ryuzi/AGENTS.md`, the rules in `.ryuzi/rules` and `AGENTS.local.md`, each followed by what it
//! imports; and the files a tool's read of a path attaches later: a child folder's `AGENTS.md` and
//! the rules whose `paths` cover it. Read where the comparator reads `CLAUDE.md`,
//! `.claude/CLAUDE.md`, `.claude/rules` and `CLAUDE.local.md` (fixtures/context/*-print.json).
//! With them, the context a Session starts with: the system field, the environment and git.

use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};

use super::profile::{self, GlobalState};
use super::{files, git, repository};
use crate::application::tools::Attachments;
use crate::domain::context::{
    system_blocks, Context, Environment, Instruction, Kind, SystemOptions,
};
use crate::domain::instructions::{self, IMPORT_DEPTH};
use crate::domain::workspace::TrustRoot;

/// The instruction file's name, and its private counterpart.
const FILE: &str = "AGENTS.md";
const LOCAL_FILE: &str = "AGENTS.local.md";

/// A rule whose `paths` front matter scopes it: attached after a read of a file its globs cover,
/// relative to `base`, the folder that holds its `.ryuzi`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedRule {
    pub path: PathBuf,
    pub base: PathBuf,
    pub globs: Vec<String>,
    pub body: String,
}

/// What a Session reads at its start: the sources in load order and the scoped rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Loaded {
    pub sources: Vec<Instruction>,
    pub scoped: Vec<ScopedRule>,
}

/// Where the files are looked for, and whether imports may leave the working directory.
pub struct Places<'a> {
    pub working: &'a Path,
    /// The profile directory that holds the user's file.
    pub user: Option<&'a Path>,
    pub home: Option<&'a Path>,
    /// The project's `hasAgentsMdExternalIncludesApproved` (ADR 0043).
    pub approved: bool,
    /// The added directories whose files are read, when `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD`
    /// says so.
    pub additional: &'a [PathBuf],
}

/// Reads the sources of `places` (ADR 0026).
pub fn load(places: &Places<'_>) -> Loaded {
    let mut walk = Walk {
        places,
        seen: Vec::new(),
        loaded: Loaded::default(),
    };
    if let Some(user) = places.user {
        walk.file(&user.join(FILE), Kind::User, 0);
    }
    let folders: Vec<&Path> = places.working.ancestors().collect();
    for folder in folders.into_iter().rev() {
        walk.folder(folder);
    }
    for folder in places.additional {
        walk.folder(folder);
    }
    walk.loaded
}

/// What a Session in `working` reads at its start (ADR 0026, ADR 0043, ADR 0044): its context in
/// `mode` with the system prompt `options`, the directories `--add-dir` `added` and every
/// `additional` working directory, which the environment names, and the attribution reminder when
/// it offers the Bash tool (`shell`), and what its reads attach. `RYUZI_DISABLE_AGENTS_MDS` leaves
/// out every instruction file, and with it what a read would attach;
/// `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD` reads the added directories' files too. The approval
/// of imports from outside the working directory is the `projects` entry of the folder print mode
/// reads trust from.
pub fn session(
    mode: &str,
    working: &Path,
    options: &SystemOptions,
    added: &[PathBuf],
    additional: &[PathBuf],
    shell: bool,
) -> (Context, Option<ReadAttachments>, Vec<Instruction>) {
    let home = profile::home_dir();
    let loaded = match truthy("RYUZI_DISABLE_AGENTS_MDS") {
        true => None,
        false => {
            let root = TrustRoot::of(working, repository::root(working), home.as_deref());
            let key = root.print_key(working);
            let approved =
                GlobalState::load().is_some_and(|state| state.approves_external_imports(key));
            let user = profile::data_dir();
            let read_added = truthy("RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD");
            Some(load(&Places {
                working,
                user: user.as_deref(),
                home: home.as_deref(),
                approved,
                additional: if read_added { added } else { &[] },
            }))
        }
    };
    let environment = environment(working, additional);
    let git = git::status(working);
    let sources = loaded
        .as_ref()
        .map_or(&[][..], |loaded| &loaded.sources[..]);
    let context = Context::new(
        system_blocks(mode, options),
        sources,
        git.as_ref(),
        &environment,
        shell,
    );
    let attachments = loaded
        .as_ref()
        .map(|loaded| ReadAttachments::new(working, loaded));
    (context, attachments, loaded.unwrap_or_default().sources)
}

/// The working directories advertised for a Session.
pub fn environment(working: &Path, additional: &[PathBuf]) -> Environment {
    Environment {
        working: working.to_path_buf(),
        repository: files::repository_root(working).is_some(),
        additional: additional.to_vec(),
        platform: match env::consts::OS {
            "windows" => "win32",
            "macos" => "darwin",
            os => os,
        }
        .to_owned(),
    }
}

/// Whether the environment variable `name` is set to a true value: 1, true, yes or on.
fn truthy(name: &str) -> bool {
    env::var(name).is_ok_and(|value| {
        matches!(
            value.trim().to_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}
struct Walk<'a> {
    places: &'a Places<'a>,
    /// The files already loaded, so that none is loaded twice and a cycle ends.
    seen: Vec<PathBuf>,
    loaded: Loaded,
}

impl Walk<'_> {
    /// One folder's files, in the comparator's order within a folder.
    fn folder(&mut self, folder: &Path) {
        self.file(&folder.join(FILE), Kind::Project, 0);
        self.file(&folder.join(".ryuzi").join(FILE), Kind::Project, 0);
        for rule in rule_files(&folder.join(".ryuzi").join("rules")) {
            let Ok(text) = fs::read_to_string(&rule) else {
                continue;
            };
            match instructions::scoped(&text) {
                Some((globs, body)) => self.loaded.scoped.push(ScopedRule {
                    path: rule,
                    base: folder.to_path_buf(),
                    globs,
                    body,
                }),
                None => self.file(&rule, Kind::Project, 0),
            }
        }
        self.file(&folder.join(LOCAL_FILE), Kind::Local, 0);
    }

    /// The file at `path` at import `depth`, then what it imports. A missing file, a folder and
    /// a file already loaded are skipped; so is a project or local file's import outside the
    /// working directory without the approval.
    fn file(&mut self, path: &Path, kind: Kind, depth: usize) {
        let path = normalize(path);
        if self.seen.iter().any(|seen| same(seen, &path)) || !path.is_file() {
            return;
        }
        let Ok(bytes) = fs::read(&path) else {
            return;
        };
        let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
        self.seen.push(path.clone());
        self.loaded.sources.push(Instruction {
            path: path.clone(),
            kind,
            text: instructions::without_comments(&text),
        });
        if depth >= IMPORT_DEPTH {
            return;
        }
        let base = path.parent().unwrap_or(Path::new(""));
        for import in instructions::imports(&text) {
            let Some(target) = instructions::resolve(&import, base, self.places.home) else {
                continue;
            };
            let target = normalize(&target);
            let outside = !inside(self.places.working, &target);
            if kind != Kind::User && outside && !self.places.approved {
                continue;
            }
            self.file(&target, kind, depth + 1);
        }
    }
}

/// The rules in `folder` and the folders below it: the `.md` files, sorted by name within each
/// folder, a folder's files where its name sorts.
fn rule_files(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut entries: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    entries.sort();
    let mut found = Vec::new();
    for entry in entries {
        if entry.is_dir() {
            found.extend(rule_files(&entry));
        } else if entry.extension().is_some_and(|extension| extension == "md") {
            found.push(entry);
        }
    }
    found
}

/// What reads attach in a Session: the working directory, the scoped rules, and the files sent so
/// far, so that each is attached once.
pub struct ReadAttachments {
    working: PathBuf,
    scoped: Vec<ScopedRule>,
    sent: Vec<PathBuf>,
    initial: usize,
}

impl ReadAttachments {
    /// The attachments of a Session in `working` that started with `loaded`.
    pub fn new(working: &Path, loaded: &Loaded) -> ReadAttachments {
        ReadAttachments {
            working: working.to_path_buf(),
            scoped: loaded.scoped.clone(),
            initial: loaded.sources.len(),
            sent: loaded
                .sources
                .iter()
                .map(|source| source.path.clone())
                .collect(),
        }
    }
}

impl Attachments for ReadAttachments {
    fn clear_session(&mut self) {
        self.sent.truncate(self.initial);
    }

    fn after_read(&mut self, path: &Path) -> Vec<(PathBuf, String)> {
        let found = attached_by_read(path, &self.working, &self.scoped, &self.sent);
        self.sent.extend(found.iter().map(|(path, _)| path.clone()));
        found
    }
}

/// The files a read of `path` attaches, in order, that are not in `loaded` yet: the `AGENTS.md` of
/// each folder below `working` down to the file's own, outermost first, then each scoped rule
/// whose globs cover it. Each is the file's path and its text, a rule's without its front matter.
pub fn attached_by_read(
    path: &Path,
    working: &Path,
    scoped: &[ScopedRule],
    loaded: &[PathBuf],
) -> Vec<(PathBuf, String)> {
    let path = normalize(path);
    let mut found: Vec<(PathBuf, String)> = Vec::new();
    let known = |candidate: &Path, found: &[(PathBuf, String)]| {
        loaded.iter().any(|seen| same(seen, candidate))
            || found.iter().any(|(seen, _)| same(seen, candidate))
    };
    if inside(working, &path) {
        let mut folders: Vec<&Path> = path
            .ancestors()
            .skip(1)
            .take_while(|folder| !same(folder, working))
            .collect();
        folders.reverse();
        for folder in folders {
            let file = folder.join(FILE);
            if known(&file, &found) {
                continue;
            }
            if let Ok(bytes) = fs::read(&file) {
                found.push((file, String::from_utf8_lossy(&bytes).replace("\r\n", "\n")));
            }
        }
    }
    for rule in scoped {
        if known(&rule.path, &found) || !inside(&rule.base, &path) {
            continue;
        }
        let relative = relative(&rule.base, &path);
        if rule
            .globs
            .iter()
            .any(|glob| instructions::glob_matches(glob, &relative))
        {
            found.push((rule.path.clone(), rule.body.clone()));
        }
    }
    found
}

/// `path` with '.' and '..' resolved and separators made the platform's, without touching the
/// file system.
pub fn normalize(path: &Path) -> PathBuf {
    let mut parts: Vec<Component<'_>> = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(parts.last(), Some(Component::Normal(_))) {
                    parts.pop();
                }
            }
            other => parts.push(other),
        }
    }
    parts.iter().collect()
}

/// Whether `path` is `folder` or below it, letters compared without case.
fn inside(folder: &Path, path: &Path) -> bool {
    let folder = key(&normalize(folder));
    let path = key(path);
    path == folder || path.starts_with(&format!("{}\\", folder.trim_end_matches('\\')))
}

/// `path` relative to `folder` with '/' separators.
fn relative(folder: &Path, path: &Path) -> String {
    let folder = key(&normalize(folder));
    let full = path.display().to_string().replace('/', "\\");
    full.get(folder.trim_end_matches('\\').len() + 1..)
        .unwrap_or_default()
        .replace('\\', "/")
}

fn same(one: &Path, other: &Path) -> bool {
    key(one) == key(other)
}

/// A path as Windows compares it: backslashes and lowercase letters.
fn key(path: &Path) -> String {
    path.display().to_string().replace('/', "\\").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_normalize_and_compare_as_windows_does() {
        assert_eq!(
            normalize(Path::new(r"D:\h\proj\ws\..\outside.md")),
            PathBuf::from(r"D:\h\proj\outside.md")
        );
        assert_eq!(
            normalize(Path::new("D:/h/ws/./docs/x.md")),
            PathBuf::from(r"D:\h\ws\docs\x.md")
        );
        assert!(inside(Path::new(r"D:\h\ws"), Path::new(r"d:\H\WS\a.md")));
        assert!(!inside(Path::new(r"D:\h\ws"), Path::new(r"D:\h\wsb\a.md")));
        assert_eq!(
            relative(Path::new(r"D:\h\ws"), Path::new(r"D:\h\ws\src\lib.rs")),
            "src/lib.rs"
        );
    }
}
