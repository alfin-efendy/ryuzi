use super::{
    inside, normalize, protected_name, same_path, HookBlock, Launch, Protected, Source,
    SourceSettings,
};
use std::path::{Component, Path, PathBuf};

/// The directories a call's paths are judged against: the working directories of the Workspace,
/// its project root first, which relative paths and rule patterns start from, and the home
/// directory.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places {
    pub working: Vec<PathBuf>,
    pub home: Option<PathBuf>,
}

impl Places {
    /// The project root: the first working directory, unless it is missing or empty, when calls
    /// have nothing to be judged against.
    pub fn root(&self) -> Option<&Path> {
        self.working
            .first()
            .map(PathBuf::as_path)
            .filter(|dir| dir.components().next().is_some())
    }

    /// The working directories besides the project root, which the environment message names: the
    /// settings' and `--add-dir`'s, in that order.
    pub fn additional(&self) -> &[PathBuf] {
        self.working.get(1..).unwrap_or_default()
    }

    /// Adds `dir` to the working directories, unless one of them is already `dir`; whether it was
    /// added.
    pub fn add(&mut self, dir: PathBuf) -> bool {
        let new = !self.working.iter().any(|known| same_path(known, &dir));
        if new {
            self.working.push(dir);
        }
        new
    }

    /// Removes `dir` if it is an additional working directory and returns its index among them.
    pub fn remove(&mut self, dir: &Path) -> Option<usize> {
        let index = self
            .additional()
            .iter()
            .position(|known| same_path(known, dir))?;
        self.working.remove(index + 1);
        Some(index)
    }

    /// The working directory that holds `path`, if one does.
    pub fn holding(&self, path: &Path) -> Option<&Path> {
        self.working.iter().map(PathBuf::as_path).find(|dir| {
            // A case variant can be a different directory on Unix. Keep the
            // conservative case-insensitive check for protecting roots from removal.
            if cfg!(windows) {
                inside(path, dir)
            } else {
                let dir = normalize(dir);
                !dir.as_os_str().is_empty() && normalize(path).starts_with(dir)
            }
        })
    }

    /// Judge a resolved operand against the working directories' own targets.
    pub fn hook_roots(
        &self,
        resolve: impl Fn(&Path, bool) -> Option<PathBuf>,
    ) -> Result<Self, HookBlock> {
        let working = self
            .working
            .iter()
            .map(|root| resolve(root, true))
            .collect::<Option<_>>()
            .ok_or(HookBlock::Ordinary)?;
        let home = self.home.as_deref().and_then(|home| resolve(home, false));
        Ok(Self { working, home })
    }

    pub(super) fn contains_root(&self, path: &Path) -> bool {
        path.parent().is_none()
            || self
                .working
                .iter()
                .chain(&self.home)
                .any(|dir| inside(dir, path))
    }

    /// Check both the spelling and the target of a link before granting a call.
    pub fn hook_target(&self, path: &Path, write: bool) -> Result<(), HookBlock> {
        self.check_hook_target(path, write, false)
    }

    pub(super) fn check_hook_target(
        &self,
        path: &Path,
        write: bool,
        shell: bool,
    ) -> Result<(), HookBlock> {
        let relative = match self.holding(path) {
            Some(root) => path.strip_prefix(root).map_err(|_| HookBlock::Ordinary)?,
            // Git Bash also has outside paths rooted at / without a drive.
            None if path.is_absolute() || shell && path.has_root() => path,
            None => return Err(HookBlock::Ordinary),
        };
        for part in relative.components() {
            if let Component::Prefix(prefix) = part {
                if matches!(
                    prefix.kind(),
                    std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)
                ) {
                    continue;
                }
                return Err(HookBlock::Ordinary);
            }
            let name = part.as_os_str().to_str().ok_or(HookBlock::Ordinary)?;
            if name.contains(':')
                || name
                    .as_bytes()
                    .windows(2)
                    .any(|pair| pair[0] == b'~' && pair[1].is_ascii_digit())
            {
                return Err(HookBlock::Ordinary);
            }
            match protected_name(name) {
                Some(Protected::Settings) => return Err(HookBlock::Write(path.to_owned())),
                Some(Protected::Sensitive) => return Err(HookBlock::Sensitive(path.to_owned())),
                // hb-protected-inside-e and hb-protected-inside-f cover only Write in the Workspace.
                Some(Protected::Private)
                    if !write || self.holding(path).is_none() || name.ends_with(['.', ' ']) =>
                {
                    return Err(HookBlock::Ordinary)
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// `path` resolved against the project root, `.` and `..` removed.
    pub fn resolve(&self, path: &Path) -> PathBuf {
        let path = match (path.is_absolute(), self.root()) {
            (false, Some(root)) => root.join(path),
            _ => path.to_path_buf(),
        };
        normalize(&path)
    }

    /// The directory a `permissions.additionalDirectories` entry, an `--add-dir` value or an
    /// `/add-dir` argument names: `~` and what follows `~/` from the home directory, an absolute
    /// path (with `\` or `/`) as it is, and anything else from the project root, `~\` included
    /// (fixtures/settings/additional-directories-print.json; `~\` measured on 2026-12-14,
    /// tickets 41 and 34; a bare `~` at launch by static reading of the comparator's bundle,
    /// chunk-2mqctdsf.js).
    pub fn directory(&self, entry: &str) -> PathBuf {
        let home = self.home.as_deref();
        match (entry, home) {
            ("~", Some(home)) => normalize(home),
            (entry, Some(home)) if entry.starts_with("~/") => normalize(&home.join(&entry[2..])),
            (entry, _) => self.resolve(Path::new(entry)),
        }
    }

    /// The places of a launch in `workspace`: the workspace, then each directory granted by
    /// settings, then each directory `--add-dir` names, each once. A missing one is left out without a
    /// message (fixtures/settings/additional-directories-print.json,
    /// authorization/read-outside-add-dir-print.json), and so is one inside the workspace, which
    /// the environment message does not name (evidence 4f6d4244-58bb-4f89-8879-73d36f3bbe7c,
    /// batch t).
    pub fn of_launch(
        workspace: PathBuf,
        home: Option<PathBuf>,
        launch: &Launch,
        sources: &[(Source, &SourceSettings)],
        trusted: bool,
        is_dir: impl Fn(&Path) -> bool,
    ) -> Places {
        let mut places = Places {
            working: vec![workspace],
            home,
        };
        let entries: Vec<&String> = sources
            .iter()
            .filter(|(source, _)| launch.accepts_grants(*source, trusted))
            .flat_map(|(_, settings)| &settings.directories)
            .chain(&launch.directories)
            .collect();
        for entry in entries {
            let dir = places.directory(entry);
            let held = places.root().is_some_and(|root| inside(&dir, root));
            if is_dir(&dir) && !held {
                places.add(dir);
            }
        }
        places
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::places;
    use super::*;

    #[test]
    fn hook_target_names() {
        let places = places();
        let root = places.root().unwrap();
        let allowed = |name: &str| places.hook_target(&root.join(name), false).is_ok();
        assert!(allowed("notes~old"));
        let accepted = [
            ".GIT/config",
            ".env.",
            "sub/.ryuzi /settings.json",
            ".git::$INDEX_ALLOCATION/config",
            ".env::$DATA",
            "sub/x:stream",
            "x:stream",
            "GIT~1/config",
            "sub/notes~2.txt",
        ]
        .into_iter()
        .filter(|name| allowed(name))
        .collect::<Vec<_>>();
        assert!(accepted.is_empty(), "{accepted:?}");
    }

    #[test]
    fn hook_private_names_only_for_workspace_write() {
        let places = Places {
            working: vec![std::path::absolute("ws").unwrap()],
            home: None,
        };
        for name in [".env", ".ssh/config"] {
            let inside = places.root().unwrap().join(name);
            let outside = std::path::absolute("outside").unwrap().join(name);
            assert!(places.hook_target(&inside, true).is_ok());
            assert!(places.hook_target(&inside, false).is_err());
            assert!(places.hook_target(&outside, true).is_err());
            assert!(places.hook_target(&outside, false).is_err());
        }
    }

    #[test]
    fn hook_target_outside() {
        let places = places();
        let outside = std::path::absolute("outside").unwrap();
        assert!(places.holding(&outside).is_none());
        assert!(places
            .hook_target(&outside.join("notes~old"), false)
            .is_ok());
        for name in [
            ".ryuzi",
            ".GIT",
            ".claude",
            ".vscode",
            ".idea",
            ".ssh",
            ".env.",
            ".mcp.json ",
            "file:stream",
            "GIT~1",
            "notes~2.txt",
        ] {
            assert!(
                places
                    .hook_target(&outside.join(name).join("file"), false)
                    .is_err(),
                "{name}"
            );
            assert!(
                places.hook_target(&outside.join(name), false).is_err(),
                "{name}"
            );
        }
    }

    /// fixtures/settings/additional-directories-print.json: absolute, forward-slash, '~/' and
    /// workspace-relative entries name directories; settings and `--add-dir` add up, missing
    /// directories and an untrusted workspace's project entries are left out, each directory once.
    #[test]
    #[cfg(windows)]
    fn a_launchs_working_directories_add_up() {
        let places = places();
        assert_eq!(
            places.directory(r"D:\p\extraA"),
            PathBuf::from(r"D:\p\extraA")
        );
        assert_eq!(
            places.directory("D:/p/extraA"),
            PathBuf::from(r"D:\p\extraA")
        );
        assert_eq!(places.directory("~/extraA"), PathBuf::from(r"D:\p\extraA"));
        assert_eq!(places.directory("../extraA"), PathBuf::from(r"D:\p\extraA"));
        let user = SourceSettings {
            directories: vec!["~/extraA".into(), r"D:\p\missing".into()],
            ..SourceSettings::default()
        };
        let project = SourceSettings {
            directories: vec!["../extraC".into()],
            ..SourceSettings::default()
        };
        let launch = Launch {
            directories: vec![r"D:\p\extraB".into(), "../extraA".into()],
            ..Launch::default()
        };
        let sources = [(Source::User, &user), (Source::Project, &project)];
        let exists = |dir: &Path| !dir.ends_with("missing");
        let launched = |trusted| {
            Places::of_launch(
                PathBuf::from(r"D:\p\ws"),
                Some(PathBuf::from(r"D:\p")),
                &launch,
                &sources,
                trusted,
                exists,
            )
            .working
        };
        assert_eq!(
            launched(true),
            [r"D:\p\ws", r"D:\p\extraA", r"D:\p\extraC", r"D:\p\extraB"].map(PathBuf::from)
        );
        assert_eq!(
            launched(false),
            [r"D:\p\ws", r"D:\p\extraA", r"D:\p\extraB"].map(PathBuf::from)
        );
    }

    /// A tilde before a backslash does not name the home directory, in a settings entry or in an
    /// `--add-dir` value: the comparator does not make `{home}\extraB` a working directory for
    /// `~\extraB` (measured in print mode on 2026-12-14, ticket 41). Ryuzi takes the entry from
    /// the project root, as `/add-dir` does.
    #[test]
    #[cfg(windows)]
    fn a_tilde_before_a_backslash_does_not_name_the_home_directory() {
        assert_eq!(
            places().directory(r"~\extraB"),
            PathBuf::from(r"D:\p\ws\~\extraB")
        );
        let user = SourceSettings {
            directories: vec![r"~\extraB".into()],
            ..SourceSettings::default()
        };
        let launch = Launch {
            directories: vec![r"~\extraA".into()],
            ..Launch::default()
        };
        // Every folder outside the workspace is there, and none of these inside it.
        let exists = |dir: &Path| !dir.starts_with(r"D:\p\ws");
        let launched = Places::of_launch(
            PathBuf::from(r"D:\p\ws"),
            Some(PathBuf::from(r"D:\p")),
            &launch,
            &[(Source::User, &user)],
            true,
            exists,
        );
        assert_eq!(launched.working, [PathBuf::from(r"D:\p\ws")]);
    }

    /// A folder inside the workspace is no additional working directory, from a settings entry
    /// or an `--add-dir` value: the comparator's first request names none for `inside`,
    /// `./~/extraB` and `~\extraB`, each an existing folder under the project root, and names
    /// `{home}\extraB` for `~/extraB` (evidence 4f6d4244-58bb-4f89-8879-73d36f3bbe7c, batch t;
    /// chunk-cw4tx8gp.js adds only a folder that no working directory holds, static reading).
    #[test]
    #[cfg(windows)]
    fn a_launch_folder_inside_the_workspace_is_not_added() {
        let user = SourceSettings {
            directories: vec![r"~\extraB".into(), r"D:\p\ws\inside".into()],
            ..SourceSettings::default()
        };
        let launch = Launch {
            directories: vec!["inside".into(), "./~/extraB".into(), "~/extraB".into()],
            ..Launch::default()
        };
        let launched = Places::of_launch(
            PathBuf::from(r"D:\p\ws"),
            Some(PathBuf::from(r"D:\p")),
            &launch,
            &[(Source::User, &user)],
            true,
            |_| true,
        );
        assert_eq!(
            launched.working,
            [PathBuf::from(r"D:\p\ws"), PathBuf::from(r"D:\p\extraB")]
        );
    }
}
