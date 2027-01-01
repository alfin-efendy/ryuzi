//! The instruction files a Session sends (ADR 0026): `AGENTS.md` in the profile directory, then in
//! each folder from the outermost above the working directory down to it `AGENTS.md`,
//! `.ryuzi/AGENTS.md`, the rules in `.ryuzi/rules` and `AGENTS.local.md`, each followed by what it
//! imports; and the files a tool's read of a path attaches later: a child folder's `AGENTS.md` and
//! the rules whose `paths` cover it. Read where the comparator reads `CLAUDE.md`,
//! `.claude/CLAUDE.md`, `.claude/rules` and `CLAUDE.local.md` (fixtures/context/*-print.json).
//! With them, the context a Session starts with: the system field, the environment and git.

use std::env;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use super::profile::{self, GlobalState};
use super::{files, git, repository, safe_mode};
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
    /// The files a project, rules or local file imports from outside the working directory,
    /// directly or through another such import, in load order: loaded only with the approval
    /// (ADR 0043).
    pub external: Vec<PathBuf>,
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
        walk.file(&user.join(FILE), Kind::User, 0, false);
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

/// What a Session in `working` reads at its start (ADR 0026, ADR 0043, ADR 0044), and what its
/// reads attach later.
///
/// The context has the system field for `mode` with the system prompt `options`; the instruction
/// files, the git context and the attribution reminder, which goes only when the Session offers
/// the Bash tool (`offers_bash`); and the environment message, which names every `additional`
/// working directory. `added` are the `--add-dir` folders whose instruction files are read too
/// when `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD` is set; `RYUZI_DISABLE_AGENTS_MDS` and safe mode
/// leave out every instruction file, and with it what a read would attach. An import from outside
/// the working directory loads only with the `hasAgentsMdExternalIncludesApproved` of the `projects`
/// entry trust is read from: the repository root, or else `working`.
pub fn session(
    mode: &str,
    working: &Path,
    options: &SystemOptions,
    added: &[PathBuf],
    additional: &[PathBuf],
    offers_bash: bool,
) -> (Context, Option<ReadAttachments>, Vec<Instruction>) {
    let home = profile::home_dir();
    let loaded = match safe_mode::on() || truthy("RYUZI_DISABLE_AGENTS_MDS") {
        true => None,
        false => {
            let folder = approval_folder(working, home.as_deref());
            let approved =
                GlobalState::load().is_some_and(|state| state.approves_external_imports(&folder));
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
        offers_bash,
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

/// The folder whose `projects` entry holds the approval of imports from outside `working`: the
/// one print mode reads trust from, the repository root or else `working` (ADR 0043).
fn approval_folder(working: &Path, home: Option<&Path>) -> PathBuf {
    let root = TrustRoot::of(working, repository::root(working), home);
    root.print_key(working).to_path_buf()
}

/// What the external imports dialog asks about at the start of a Session in `working` (ADR 0043,
/// fixtures/context/external-imports-dialog-120x40.json): the files that project, rules and
/// local files would import from outside the working directory with the approval, in load
/// order. None when the project's entry already holds an answer, or when
/// `RYUZI_DISABLE_AGENTS_MDS` leaves out every instruction file.
pub fn imports_to_approve(working: &Path) -> Vec<PathBuf> {
    let home = profile::home_dir();
    let folder = approval_folder(working, home.as_deref());
    let answered =
        GlobalState::load().is_some_and(|state| state.external_imports_answered(&folder));
    if answered || truthy("RYUZI_DISABLE_AGENTS_MDS") {
        return Vec::new();
    }
    let user = profile::data_dir();
    load(&Places {
        working,
        user: user.as_deref(),
        home: home.as_deref(),
        approved: true,
        additional: &[],
    })
    .external
}

/// Keeps the answer to the external imports dialog of a Session in `working`.
pub fn record_imports_answer(working: &Path, approved: bool) -> io::Result<()> {
    let home = profile::home_dir();
    profile::record_external_imports(&approval_folder(working, home.as_deref()), approved)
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
        self.file(&folder.join(FILE), Kind::Project, 0, false);
        self.file(&folder.join(".ryuzi").join(FILE), Kind::Project, 0, false);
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
                None => self.file(&rule, Kind::Project, 0, false),
            }
        }
        self.file(&folder.join(LOCAL_FILE), Kind::Local, 0, false);
    }

    /// The file at `path` at import `depth`, then what it imports. A missing file, a folder and
    /// a file already loaded are skipped; so is a project or local file's import outside the
    /// working directory without the approval. `external` says that the file is such an import.
    fn file(&mut self, path: &Path, kind: Kind, depth: usize, external: bool) {
        let path = normalize(path);
        if self.seen.iter().any(|seen| same(seen, &path)) || !path.is_file() {
            return;
        }
        let Ok(bytes) = fs::read(&path) else {
            return;
        };
        let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
        self.seen.push(path.clone());
        if external {
            self.loaded.external.push(path.clone());
        }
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
            let external = kind != Kind::User && !inside(self.places.working, &target);
            if external && !self.places.approved {
                continue;
            }
            self.file(&target, kind, depth + 1, external);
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
#[derive(Clone)]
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

    fn for_sub_agent(&self) -> Box<dyn Attachments + Send> {
        let mut own = self.clone();
        own.clear_session();
        Box::new(own)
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
    #[cfg(windows)]
    use super::super::profile::tests::Scratch;
    #[cfg(windows)]
    use super::*;

    #[test]
    #[cfg(windows)]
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

    /// The imports the external imports dialog lists (ADR 0043,
    /// fixtures/context/external-imports-dialog-120x40.json): the files a project or rules file
    /// brings in from outside the working directory, in import order, with what they import from
    /// outside in turn; not the user file's, nor those that stay inside. Without the approval
    /// none of them loads.
    #[test]
    #[cfg(windows)]
    fn imports_from_outside_are_listed_for_the_approval() {
        let scratch = Scratch::new("external-imports");
        let home = scratch.0.join("home");
        let ws = home.join(r"proj\ws");
        let profile = scratch.0.join("profile");
        let files = [
            (
                ws.join("AGENTS.md"),
                "ws\nParent: @../outside-rel.md\nTilde: @~/tilde.md\nInside: @docs/in.md\n",
            ),
            (
                home.join(r"proj\outside-rel.md"),
                "rel\nNext: @../next.md\n",
            ),
            (home.join("next.md"), "next\n"),
            (home.join("tilde.md"), "tilde\n"),
            (ws.join(r"docs\in.md"), "in\n"),
            (
                ws.join(r".ryuzi\rules\style.md"),
                "rule\nRule: @../../../rule-outside.md\n",
            ),
            (home.join(r"proj\rule-outside.md"), "rule outside\n"),
            (profile.join("AGENTS.md"), "user\nUser: @~/user-import.md\n"),
            (home.join("user-import.md"), "user import\n"),
        ];
        for (path, text) in &files {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let places = |approved| Places {
            working: &ws,
            user: Some(&profile),
            home: Some(&home),
            approved,
            additional: &[],
        };
        let approved = load(&places(true));
        assert_eq!(
            approved.external,
            [
                home.join(r"proj\outside-rel.md"),
                home.join("next.md"),
                home.join("tilde.md"),
                home.join(r"proj\rule-outside.md"),
            ]
        );
        let unapproved = load(&places(false));
        assert!(unapproved.external.is_empty());
        let paths: Vec<&Path> = unapproved
            .sources
            .iter()
            .map(|source| source.path.as_path())
            .collect();
        assert_eq!(
            paths,
            [
                profile.join("AGENTS.md").as_path(),
                &home.join("user-import.md"),
                &ws.join("AGENTS.md"),
                &ws.join(r"docs\in.md"),
                &ws.join(r".ryuzi\rules\style.md"),
            ]
        );
    }
}
