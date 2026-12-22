//! What a Workflow call's `scriptPath` and a script's `workflow({ scriptPath })` load (F12 R66;
//! ticket 46), as the comparator loads them (chunk-b9n4x7ks.js `_Ks` and `oen`,
//! chunk-jr8btpsj.js `Cnt`; fixtures/background/workflow-paths-print.json): a file the Session
//! may read without a question. Its path as named, and the place the opened file is in, must each
//! be let by the rules of a read: inside a working directory, under a Read allow rule or in
//! bypassPermissions, and never where a deny or ask rule names it. The files of the project's
//! folder, the scripts its Sessions saved among them, are read without a question too, as the
//! comparator reads them (chunk-jr8btpsj.js `iNe` and `im`), but for saved conversations.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use crate::application::tools::judgement::{judged, SharedJudgement};
use crate::application::workflow::scripts::{ScriptFiles, Unread};
use crate::application::workflow::SCRIPT_BYTES;
use crate::domain::permission::{self, Decision, Places, Policy};

/// What reads the file a `scriptPath` names, under the rules and folders as they were when the
/// call was checked.
#[derive(Clone)]
pub(in crate::application::tools) struct Reader {
    pub files: Arc<dyn ScriptFiles>,
    pub policy: Policy,
    /// The working directories as named, the first of them the one a relative path starts from.
    pub places: Places,
    /// The working directories where they lead.
    pub resolved: Places,
    /// The project's folder among the profile's, which holds its Sessions' folders: as named and
    /// where it leads.
    pub project: Option<(PathBuf, PathBuf)>,
    /// Whether the Session is offered the Read tool.
    pub read_offered: bool,
    /// The Session's rules and folders as they change.
    pub live: SharedJudgement,
}

impl Reader {
    /// This reader under the rules of now, which hold the workflow() calls of a script that runs
    /// already (chunk-b9n4x7ks.js `y6l`). A working directory taken away since the launch is
    /// none any more; one added since is left to the next launch.
    pub fn now(&self) -> Reader {
        let live = judged(&self.live);
        let mut now = self.clone();
        now.policy = live.policy.clone();
        now.read_offered &= !live.policy.disables("Read", None);
        let named = self.places.working.iter();
        let kept: Vec<bool> = (named.enumerate())
            .map(|(at, dir)| at == 0 || live.places.working.contains(dir))
            .collect();
        for places in [&mut now.places, &mut now.resolved] {
            let mut kept = kept.iter();
            (places.working).retain(|_| kept.next().copied().unwrap_or_default());
        }
        now
    }

    /// The path `given` names: against the working directory, without `.`, `..` or a trailing
    /// separator. A launch of a script file reports it.
    pub fn locate(&self, given: &str) -> PathBuf {
        self.places.resolve(Path::new(given))
    }

    /// The checks before the file is looked at: not a network path, and a path, as named, that
    /// may be read. The refusal's text.
    pub fn check(&self, given: &str) -> Result<PathBuf, String> {
        let path = self.locate(given);
        if network(given) || network(&path.to_string_lossy()) {
            return Err(format!(
                "Network (UNC, NT-namespace, or automount) paths are not allowed for workflow \
                 scriptPath: {given}"
            ));
        }
        // Another letter case names another folder, or is asked about as if it did
        // (chunk-jr8btpsj.js `im`).
        let project = self.project.as_ref().map(|(named, _)| named.as_path());
        let project = project.filter(|project| {
            let mut folders = path.ancestors();
            folders.any(|folder| permission::same_spelling(folder, project))
        });
        match self.read_offered && !misread(&path) && self.allows(&path, &self.places, project) {
            true => Ok(path),
            false => Err(unreadable(given)),
        }
    }

    /// The script of the file `given` names, or why it is not loaded: the comparator's first
    /// sentence, naming the path as given.
    pub fn read(&self, given: &str) -> Result<String, String> {
        let path = self.check(given)?;
        let project = self
            .project
            .as_ref()
            .map(|(_, resolved)| resolved.as_path());
        let allowed = |real: &Path| self.allows(real, &self.resolved, project);
        self.files.read(&path, &allowed).map_err(|why| match why {
            Unread::Missing => format!("Workflow script file not found: {given}"),
            Unread::Failed => format!("Failed to read workflow script file {given}"),
            Unread::Refused => unreadable(given),
            Unread::NotRegular => format!("Workflow script file {given} is not a regular file"),
            Unread::TooLarge => {
                format!("Workflow script file {given} exceeds {SCRIPT_BYTES} bytes")
            }
        })
    }

    /// Whether the rules let `path` be read without a question, judged against `places`, the
    /// project's folder being `project` in the same terms.
    fn allows(&self, path: &Path, places: &Places, project: Option<&Path>) -> bool {
        let below = |project: &Path| path.strip_prefix(project).unwrap_or(path).to_path_buf();
        let own = project.filter(|project| !conversation(&below(project)));
        let own: Vec<PathBuf> = own.map(Path::to_path_buf).into_iter().collect();
        matches!(
            self.policy.decide_own_read(path, places, &own),
            Decision::Allow(_)
        )
    }
}

/// Whether `path`, below the project's folder, names a saved conversation or a part of one, which
/// holds no script. The comparator refuses some of them, by the account they ran under
/// (chunk-jr8btpsj.js `ucs`).
fn conversation(path: &Path) -> bool {
    let path = path.to_string_lossy().to_ascii_lowercase();
    path.contains(".jsonl")
}

/// The permission refusal: the comparator's first sentence, then Ryuzi's own words for what it
/// says next.
fn unreadable(given: &str) -> String {
    format!(
        "scriptPath must be a script path this tool returned, or a file you can already read (the \
         working directory or a directory you have added): {given}\nWhere the Read tool is not \
         available, no scriptPath loads: give the script itself in Workflow's `script` input."
    )
}

/// The folder of a Session of the project `project` that holds its saved scripts and `path`:
/// `<project>/<session>/workflows/scripts`, in these letters (chunk-jr8btpsj.js `uve`).
pub(in crate::application::tools) fn saved_scripts(path: &Path, project: &Path) -> Option<PathBuf> {
    let named = |folder: &Path, name: &str| folder.file_name().is_some_and(|own| own == name);
    let folder = path.ancestors().skip(1).find(|folder| {
        let workflows = folder.parent();
        let session = workflows.and_then(Path::parent);
        named(folder, "scripts")
            && workflows.is_some_and(|folder| named(folder, "workflows"))
            && (session.and_then(Path::parent))
                .is_some_and(|parent| permission::same_spelling(parent, project))
    })?;
    Some(folder.to_path_buf())
}

/// A network path, or one in the NT namespace (chunk-71qygjwr.js `lr` and `vP`).
fn network(path: &str) -> bool {
    let separator = |byte: u8| byte == b'\\' || byte == b'/';
    match path.as_bytes() {
        [first, second, ..] if separator(*first) && separator(*second) => true,
        [first, b'?', b'?', fourth, ..] => separator(*first) && separator(*fourth),
        _ => false,
    }
}

/// Whether Windows may read a name of `path` as another file than the rules judge: a stream, a
/// trailing dot or space, a short 8.3 name, or a device as an extension
/// (fixtures/background/workflow-paths-print.json, names, refused and edges).
pub(in crate::application::tools) fn misread(path: &Path) -> bool {
    cfg!(windows)
        && path.components().any(|part| {
            let Component::Normal(name) = part else {
                return false;
            };
            let name = name.to_string_lossy();
            let short = name
                .as_bytes()
                .windows(2)
                .any(|pair| pair[0] == b'~' && pair[1].is_ascii_digit());
            let device = name.rsplit_once('.').is_some_and(|(_, extension)| {
                let extension = extension.to_ascii_uppercase();
                let numbered = |head: &str| {
                    extension
                        .strip_prefix(head)
                        .is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']))
                };
                matches!(&*extension, "CON" | "PRN" | "AUX" | "NUL")
                    || numbered("COM")
                    || numbered("LPT")
            });
            name.contains(':') || name.ends_with(['.', ' ']) || short || device
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The recorded names (workflow-paths-print.json, names, refused and edges).
    #[cfg(windows)]
    #[test]
    fn names_windows_reads_otherwise_are_told_apart() {
        for name in [
            r"D:\w\flows\short~1.js",
            r"D:\w\flows\x.CON",
            r"D:\w\flows\x.com1",
            r"D:\w\flows\...\x.js",
            r"D:\w\flows\plain.js.",
            r"D:\w\flows\plain.js ",
            r"D:\w\flows\plain.js::$DATA",
        ] {
            assert!(misread(Path::new(name)), "{name}");
        }
        for name in [
            r"D:\w\flows\tilde~x.js",
            r"D:\w\flows\x.CON.js",
            r"D:\w\flows\a..b.js",
            r"D:\w\flows\.env",
            r"D:\w\flows\NUL",
            r"D:\w\flows\x.com10",
        ] {
            assert!(!misread(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn network_and_nt_paths_are_told_by_their_start() {
        for path in [
            r"\\host\share\x.js",
            "//host/share/x.js",
            r"\\?\D:\w\x.js",
            r"\/host",
            r"\??\D:\w\x.js",
        ] {
            assert!(network(path), "{path}");
        }
        for path in [r"D:\w\x.js", r"\w\x.js", "w//x.js", "x.js", ""] {
            assert!(!network(path), "{path}");
        }
    }

    /// A script saved by any Session of the project is in that Session's folder; nothing else of
    /// the project, and nothing of another project, is.
    #[test]
    fn only_a_sessions_saved_scripts_of_the_project_are_its_own() {
        let project = Path::new("profile").join("projects").join("ws");
        let folder = project.join("sid").join("workflows").join("scripts");
        for path in [folder.join("a.js"), folder.join("sub").join("b.js")] {
            assert_eq!(saved_scripts(&path, &project), Some(folder.clone()));
        }
        for path in [
            folder.clone(),
            project.join("sid").join("workflows").join("run.json"),
            project.join("sid.jsonl"),
            project.join("workflows").join("scripts").join("a.js"),
            project
                .join("sid")
                .join("workflows")
                .join("Scripts")
                .join("a.js"),
            project
                .join("sid")
                .join("WORKFLOWS")
                .join("scripts")
                .join("a.js"),
            (project.with_file_name("WS").join("sid"))
                .join("workflows")
                .join("scripts")
                .join("a.js"),
            project
                .with_file_name("other")
                .join("sid")
                .join("workflows")
                .join("scripts")
                .join("a.js"),
        ] {
            assert_eq!(saved_scripts(&path, &project), None, "{}", path.display());
        }
    }
}
