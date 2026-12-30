//! Custom workflow files (F12 R66; ticket 45): the user's in the profile's `workflows` folder
//! (ADR 0004) and the projects' in `.ryuzi/workflows` (ADR 0005), read as the comparator reads its
//! own (chunk-bf3xwe2e.js `E$r` and `w`, chunk-e3zbgx9h.js `hse`, chunk-apeq4vjx.js `Yid`;
//! fixtures/background/workflow-names-print.json).
//!
//! The project folders are those of the working directory and of each folder above it, nearest
//! first, stopping before the home folder and after the repository root; a linked worktree's main
//! checkout is not read. A folder above the working directory that no trust record trusts is not
//! read, and is named for the shell's warning unless it is the profile's own folder. In each
//! folder only the files right inside it whose names end in `.js` are read, up to 524,288 bytes,
//! with CRLF read as LF; a file whose literal `meta` statement is not valid holds no workflow.
//! The script after `meta` is validated only when a definition would replace another, and when it
//! runs.
//!
//! The files of a plugin's `workflows` folder are read by the same rules. Which plugins count is
//! not decided here: the launch loads those the settings and the trust rules let it
//! ([`super::plugins::load`]).

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use super::workflow::QuickJs;
use super::{files, profile, safe_mode, settings};
use crate::application::workflow::lookup::{self, Definition, Found, Source};
use crate::application::workflow::scripts::{slug, Scope};
use crate::application::workflow::SCRIPT_BYTES;
use crate::application::workflow::{bundled, validation};
use crate::application::workspace::{untrusted_owners, Profile};
use crate::domain::command::{Command, Origin};
use crate::domain::orchestration::Switches;
use crate::domain::workflow_command::NamedWorkflow;
use crate::domain::workspace::TrustRoot;

/// What a lookup from `cwd` finds: the custom definitions, and the folders above `cwd` whose
/// workflows were not read because no record trusts them, nearest first.
#[derive(Debug, Default)]
pub struct Discovered {
    pub found: Found,
    pub untrusted: Vec<PathBuf>,
}

/// The custom workflows a lookup from `cwd` finds; `print` for print mode, whose untrusted
/// working directory reads every folder ([`untrusted_owners`]). None in safe mode, which leaves
/// the bundled ones.
pub fn discover(cwd: &Path, print: bool) -> Discovered {
    if safe_mode::on() {
        return Discovered::default();
    }
    let home = profile::home_dir();
    let user = profile::data_dir().map(|dir| dir.join("workflows"));
    let folders: Vec<PathBuf> = project_folders(cwd, home.as_deref())
        .into_iter()
        .filter(|folder| folder.is_dir())
        .collect();
    let owners: Vec<PathBuf> = (folders.iter())
        .filter_map(|folder| folder.parent()?.parent())
        .map(Path::to_path_buf)
        .collect();
    let state = profile::GlobalState::load();
    let accepted = |folder: &Path| state.as_ref().is_some_and(|state| state.accepted(folder));
    let root_of =
        |folder: &Path| TrustRoot::of(folder, files::repository_root(folder), home.as_deref());
    let skipped = untrusted_owners(&owners, cwd, print, root_of, accepted);
    let mut untrusted = Vec::new();
    let mut projects = Vec::new();
    for (folder, owner) in folders.iter().zip(&owners) {
        if skipped.contains(owner) {
            if user.as_deref() != Some(folder.as_path()) {
                untrusted.push(owner.clone());
            }
            continue;
        }
        projects.push(read_folder(folder, Source::Project));
    }
    let user = user.map_or_else(Vec::new, |folder| read_folder(&folder, Source::User));
    Discovered {
        found: Found { user, projects },
        untrusted,
    }
}

/// The definitions of the workflows of `plugins`, each given by its name and its folder.
pub fn of_plugins(plugins: &[(String, PathBuf)]) -> Vec<Definition> {
    let of = |(name, root): &(String, PathBuf)| -> Vec<Definition> {
        let own = read_plugin(root).into_iter();
        own.map(|definition| definition.of_plugin(name)).collect()
    };
    plugins.iter().flat_map(of).collect()
}

/// The definitions of the plugin in `root`, each under the name its `meta` gives it.
fn read_plugin(root: &Path) -> Vec<Definition> {
    read_folder(&root.join("workflows"), Source::Plugin)
}

/// The commands of the workflows of the plugin in `root`, each under the name its `meta` gives
/// it: [`crate::domain::plugin::command`] makes them the plugin's.
pub(super) fn plugin_commands(root: &Path) -> Vec<Command> {
    commands_of(Vec::new(), read_plugin(root), Found::default())
}

/// Whether workflows are on in `cwd` (F12 R67): the settings files' `disableWorkflows` and
/// `enableWorkflows`, and the variables `RYUZI_DISABLE_WORKFLOWS` and `RYUZI_WORKFLOWS`.
pub fn enabled(cwd: &Path) -> bool {
    let variable = |name: &str| std::env::var(name).ok();
    Switches::new(settings::workflow_settings(cwd), variable).on
}

/// The commands of the bundled workflows and of those a lookup from `cwd` finds (F12 R80;
/// tickets 55, 58). Where workflows are off, no workflow is a command (chunk-g2z69syr.js
/// `getWorkflowCommands`).
pub fn commands(cwd: &Path, print: bool) -> Vec<Command> {
    if !enabled(cwd) {
        return Vec::new();
    }
    commands_of(
        bundled::definitions(),
        Vec::new(),
        discover(cwd, print).found,
    )
}

/// The commands of the definitions `builtins` and `plugins` and the custom ones `found`, one for
/// the definition each name runs (chunk-g2z69syr.js `v`). The Model may load each through the
/// Skill tool but the bundled ones, which it may only call by name (chunk-5zsab5k8.js
/// `disableModelInvocation`).
fn commands_of(builtins: Vec<Definition>, plugins: Vec<Definition>, found: Found) -> Vec<Command> {
    let runtime = QuickJs::default();
    let valid =
        |script: &str| validation::validate(script, validation::Origin::Stored, &runtime).is_ok();
    let catalog = lookup::Catalog::new(builtins, plugins, found, valid);
    (catalog.definitions())
        .filter_map(|definition| command(definition, definition.source != Source::BuiltIn))
        .collect()
}

/// The command of `definition`, from its literal `meta` (chunk-g2z69syr.js `m`); `model` tells
/// whether the Model may load it, which a built-in definition may rule out.
pub fn command(definition: &Definition, model: bool) -> Option<Command> {
    let meta = validation::read(&definition.script).ok()?;
    let told = |text: Option<String>| text.filter(|text| !text.is_empty());
    let workflow = NamedWorkflow {
        name: definition.name.clone(),
        description: definition.description.clone(),
        when_to_use: told(meta.when_to_use),
        phases: (meta.phases.into_iter().flatten())
            .map(|phase| (phase.title, told(phase.detail)))
            .collect(),
    };
    let origin = match definition.source {
        Source::User => Origin::User,
        Source::Project => Origin::Project,
        Source::Plugin => Origin::Plugin,
        Source::BuiltIn => Origin::Prompt,
    };
    let file = definition.file.clone().unwrap_or_default();
    Some(workflow.command(origin, file, model))
}

/// The `.ryuzi/workflows` folders of `cwd` and of each folder above it, nearest first: none of
/// the home folder or above it, and none above the repository root (chunk-e3zbgx9h.js `hse`).
fn project_folders(cwd: &Path, home: Option<&Path>) -> Vec<PathBuf> {
    let root = files::repository_root(cwd);
    let mut folders = Vec::new();
    for folder in cwd.ancestors() {
        if home == Some(folder) {
            break;
        }
        folders.push(folder.join(".ryuzi").join("workflows"));
        if root.as_deref() == Some(folder) {
            break;
        }
    }
    folders
}

/// What a person saves from /workflows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saving {
    pub name: String,
    pub scope: Scope,
    pub script: String,
    /// The person confirmed that a file of that name is replaced.
    pub overwrite: bool,
}

/// Why a workflow was not saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unsaved {
    /// A file of that name is there, and the person was not asked yet.
    Exists(PathBuf),
    Failed(String),
}

/// The folder of the user's workflows.
pub fn user_folder() -> Option<PathBuf> {
    profile::data_dir().map(|dir| dir.join("workflows"))
}

/// Saves a script as a workflow of its own, and tells its file (chunk-s7w16ns0.js;
/// fixtures/background/workflow-panel-actions-120x40.json, the save cases): a user's in the
/// profile, a project's in the nearest folder of workflows a lookup from `cwd` reads, or in a new
/// one at the repository's root, or in `cwd` outside a repository.
pub fn save(cwd: &Path, saving: &Saving) -> Result<PathBuf, Unsaved> {
    let failed = |error: std::io::Error| Unsaved::Failed(error.to_string());
    let folder = match saving.scope {
        Scope::User => user_folder()
            .ok_or_else(|| Unsaved::Failed("There is no home folder to save it in.".into()))?,
        Scope::Project => {
            let folders = project_folders(cwd, profile::home_dir().as_deref());
            let folder = folders.into_iter().find(|folder| folder.is_dir());
            let folder = folder.unwrap_or_else(|| {
                let owner = files::repository_root(cwd).unwrap_or_else(|| cwd.to_path_buf());
                owner.join(".ryuzi").join("workflows")
            });
            // A repository's own content decides these two: nothing is written where they lead.
            for own in [folder.parent().unwrap_or(&folder), &folder] {
                let elsewhere = |meta: fs::Metadata| meta.is_symlink() || !meta.is_dir();
                if fs::symlink_metadata(own).is_ok_and(elsewhere) {
                    return Err(Unsaved::Failed(format!(
                        "Refusing to write under symlinked or non-directory path: {}",
                        own.display()
                    )));
                }
            }
            folder
        }
    };
    let name = slug(&saving.name);
    let file = folder.join(format!("{name}.js"));
    if !saving.overwrite && fs::symlink_metadata(&file).is_ok() {
        return Err(Unsaved::Exists(file));
    }
    fs::create_dir_all(&folder).map_err(failed)?;
    // Written beside it first: a file is whole or not there, and a link is replaced, not followed.
    let stage = folder.join(format!(".{name}.{}", super::history::new_session_id()));
    let script = validation::renamed(&saving.script, &saving.name);
    let written = fs::write(&stage, script).and_then(|()| match saving.overwrite {
        true => fs::rename(&stage, &file),
        false => files::publish_new(&stage, &file),
    });
    let _ = fs::remove_file(&stage);
    match written {
        Ok(()) => Ok(file),
        Err(error) if !saving.overwrite && error.kind() == std::io::ErrorKind::AlreadyExists => {
            Err(Unsaved::Exists(file))
        }
        Err(error) => Err(failed(error)),
    }
}

/// The definitions of the workflow files right inside `folder`, in the order of their names.
pub fn read_folder(folder: &Path, source: Source) -> Vec<Definition> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".js"))
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    paths.sort();
    paths
        .into_iter()
        .filter_map(|path| read_file(&path, source))
        .collect()
}

/// The definition the file at `path` holds, if its size and its `meta` let it hold one.
fn read_file(path: &Path, source: Source) -> Option<Definition> {
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(SCRIPT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if !validation::file_fits(bytes.len() as u64) {
        return None;
    }
    let script = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    let meta = validation::read(&script).ok()?;
    Some(Definition {
        source,
        name: meta.name,
        description: meta.description,
        script,
        file: Some(path.to_path_buf()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir =
                std::env::temp_dir().join(format!("ryuzi-workflows-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }

        fn write(&self, relative: &str, text: &str) {
            let path = self.0.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn marker(name: &str) -> String {
        format!(
            "export const meta = {{ name: '{name}', description: 'Marker {name}' }};\nreturn 1;\n"
        )
    }

    /// n-repo-trusted's files: only a `.js` file right inside the folder whose `meta` comes first
    /// and is valid holds a workflow; a malformed body still does; CRLF is read as LF.
    #[test]
    fn only_immediate_js_files_with_a_valid_leading_meta_hold_workflows() {
        let scratch = Scratch::new("read");
        let flows = scratch.0.join("flows");
        scratch.write("flows/marker.js", &marker("marker").replace('\n', "\r\n"));
        scratch.write(
            "flows/no-meta.js",
            &format!("const first = 1;\n{}", marker("no-meta-first")),
        );
        scratch.write(
            "flows/bad-meta.js",
            "export const meta = { description: 'No name' };\n",
        );
        scratch.write(
            "flows/broken.js",
            "export const meta = { name: 'broken', description: 'b' };\nreturn (;\n",
        );
        scratch.write("flows/sub/nested.js", &marker("nested"));
        scratch.write("flows/ext-m.mjs", &marker("ext-mjs"));
        scratch.write("flows/ext-c.cjs", &marker("ext-cjs"));
        scratch.write("flows/ext-t.ts", &marker("ext-ts"));
        scratch.write(
            "flows/big.js",
            &format!("{}{}", marker("big"), " ".repeat(SCRIPT_BYTES)),
        );
        let read = read_folder(&flows, Source::Project);
        let names: Vec<&str> = read.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["broken", "marker"]);
        assert!(!read[1].script.contains('\r'));
        assert_eq!(read[1].description, "Marker marker");
        assert_eq!(read[1].source, Source::Project);
    }

    /// F12 R80 (fixtures/background/workflow-commands-120x40.json, t-menu): a command for the
    /// definition each name runs, from a valid `meta` alone; the project's replaces the user's and
    /// the later file of one folder the earlier.
    #[test]
    fn a_command_is_made_of_the_definition_each_name_runs() {
        let scratch = Scratch::new("commands");
        let flows = |folder: &str| scratch.0.join(folder);
        let script = |name: &str, description: &str, more: &str| {
            format!(
                "export const meta = {{ name: '{name}', description: '{description}'{more} }};\n\
                 return 1;\n"
            )
        };
        let more = ", whenToUse: 'When.', \
                    phases: [{ title: 'Find', detail: 'tree' }, { title: 'End' }]";
        scratch.write("p/flow.js", &script("flow", "Flow", more));
        scratch.write("p/noname.js", "export const meta = { description: 'x' };\n");
        scratch.write("p/dup-a.js", &script("dup", "First", ""));
        scratch.write("p/dup-b.js", &script("dup", "Second", ""));
        scratch.write("p/twin.js", &script("twin", "Project twin", ""));
        scratch.write("u/twin.js", &script("twin", "User twin", ""));
        scratch.write("u/own.js", &script("own", "Own", ""));
        let found = Found {
            user: read_folder(&flows("u"), Source::User),
            projects: vec![read_folder(&flows("p"), Source::Project)],
        };

        let commands = commands_of(bundled::definitions(), Vec::new(), found);

        let listed: Vec<(&str, &str, Origin)> = (commands.iter())
            .map(|c| (c.name.as_str(), c.description.as_str(), c.origin))
            .collect();
        // After the bundled one, which is listed first.
        assert_eq!(
            listed[1..],
            [
                ("dup", "Second", Origin::Project),
                ("flow", "Flow", Origin::Project),
                ("own", "Own", Origin::User),
                ("twin", "Project twin", Origin::Project),
            ]
        );
        let file = commands[2].file.as_ref().unwrap();
        assert_eq!(file.path, flows("p").join("flow.js"));
        assert!(!file.skill && file.user_invocable && file.model_invocable);
        let workflow = file.workflow.as_deref().unwrap();
        assert_eq!(workflow.when_to_use.as_deref(), Some("When."));
        assert_eq!(
            workflow.phases,
            [
                ("Find".to_owned(), Some("tree".to_owned())),
                ("End".to_owned(), None)
            ]
        );
    }

    /// F12 R66, R80 (ADR 0097): the workflows of a plugin are found under its name, each by the
    /// name its `meta` gives it and by the rules of the custom files; the later of two of one name
    /// has the command, as it is the one the name runs.
    #[test]
    fn a_plugins_workflows_are_found_under_its_name() {
        let scratch = Scratch::new("plugin");
        let script = |name: &str, value: &str| {
            format!(
                "export const meta = {{ name: '{name}', description: '{value}' }};\nreturn 1;\n"
            )
        };
        scratch.write("one/workflows/a.js", &script("build", "First"));
        scratch.write("one/workflows/b.js", &script("build", "Second"));
        scratch.write("one/workflows/sub/c.js", &script("nested", "Nested"));
        scratch.write("two/workflows/a.js", &script("build", "Other"));
        let plugins = ["one", "two", "none"].map(|name| (name.to_owned(), scratch.0.join(name)));

        let found = of_plugins(&plugins);

        let named: Vec<(&str, &str)> = (found.iter())
            .map(|d| (d.name.as_str(), d.description.as_str()))
            .collect();
        assert_eq!(
            named,
            [
                ("one:build", "First"),
                ("one:build", "Second"),
                ("two:build", "Other")
            ]
        );
        assert!(found.iter().all(|d| d.source == Source::Plugin));
        let commands = plugin_commands(&plugins[0].1);
        let named: Vec<(&str, &str)> = (commands.iter())
            .map(|c| (c.name.as_str(), c.description.as_str()))
            .collect();
        assert_eq!(named, [("build", "Second")]);
    }

    /// An empty `whenToUse` or `detail` says nothing, as if it were not there (chunk-g2z69syr.js
    /// `m`).
    #[test]
    fn empty_metadata_is_left_out_of_the_command() {
        let definition = Definition {
            source: Source::Project,
            name: "bare".into(),
            description: "Bare".into(),
            script: "export const meta = { name: 'bare', description: 'Bare', whenToUse: '', \
                     phases: [{ title: 'Find', detail: '' }] };\n"
                .into(),
            file: None,
        };
        let command = command(&definition, true).unwrap();
        let workflow = command.file.unwrap().workflow.unwrap();
        assert_eq!(workflow.when_to_use, None);
        assert_eq!(workflow.phases, [("Find".to_owned(), None)]);
    }

    /// F12 R79, R80 (ticket 55; fixtures/background/deep-research-120x40.json): the bundled
    /// workflow is a command among the built-in prompts that the Model may not load, its
    /// description and phases those a person reads in the menu and the review.
    #[test]
    fn the_bundled_workflow_is_a_command_the_model_cannot_load() {
        let commands = commands_of(bundled::definitions(), Vec::new(), Found::default());

        let names: Vec<&str> = commands.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["deep-research"]);
        assert_eq!(commands[0].origin, Origin::Prompt);
        assert_eq!(
            commands[0].description,
            "Deep research harness \u{2014} fan-out web searches, fetch sources, adversarially \
             verify claims, synthesize a cited report."
        );
        let file = commands[0].file.as_ref().unwrap();
        assert!(file.user_invocable && !file.model_invocable);
        let phases = &file.workflow.as_deref().unwrap().phases;
        let phases: Vec<(&str, &str)> = (phases.iter())
            .map(|(title, detail)| (title.as_str(), detail.as_deref().unwrap_or_default()))
            .collect();
        assert_eq!(
            phases,
            [
                (
                    "Scope",
                    "Decompose question (from args) into 5 search angles"
                ),
                ("Search", "5 parallel WebSearch agents, one per angle"),
                (
                    "Fetch",
                    "URL-dedup, fetch top 15 sources, extract falsifiable claims"
                ),
                (
                    "Verify",
                    "3-vote adversarial verification per claim (need 2/3 refutes to kill)"
                ),
                (
                    "Synthesize",
                    "Merge semantic dupes, rank by confidence, cite sources"
                ),
            ]
        );
    }

    /// A built-in definition is listed with the built-in prompts, and may disable Model
    /// selection.
    #[test]
    fn a_built_in_definition_makes_a_built_in_prompt_command() {
        let definition = Definition {
            source: Source::BuiltIn,
            name: "stand-in".into(),
            description: "Stand-in".into(),
            script: "export const meta = { name: 'stand-in', description: 'Stand-in' };\n".into(),
            file: None,
        };
        let command = command(&definition, false).unwrap();
        assert_eq!(command.origin, Origin::Prompt);
        let file = command.file.unwrap();
        assert!(!file.model_invocable && file.path.as_os_str().is_empty());
    }

    fn saving(name: &str, scope: Scope, script: &str) -> Saving {
        Saving {
            name: name.into(),
            scope,
            script: script.into(),
            overwrite: false,
        }
    }

    /// workflow-panel-actions-120x40.json, wa-save-names and wa-save-over: the script goes to the
    /// file its name's slug gives, with that name in its meta, and a lookup finds it. A file that
    /// is there is told of and stays, until the person confirms that it is replaced.
    #[test]
    fn a_saved_workflow_is_found_and_replaces_a_file_only_once_confirmed() {
        let scratch = Scratch::new("save");
        fs::create_dir_all(scratch.0.join(".git")).unwrap();
        let file = scratch.0.join(".ryuzi/workflows/my-new-flow.js");
        let mut saving = saving("My new_flow", Scope::Project, &marker("quick"));

        assert_eq!(save(&scratch.0, &saving), Ok(file.clone()));

        let found = discover(&scratch.0, true).found.projects;
        let names: Vec<&str> = found.iter().flatten().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["my-new-flow"]);

        fs::write(&file, "kept").unwrap();
        assert_eq!(
            save(&scratch.0, &saving),
            Err(Unsaved::Exists(file.clone()))
        );
        assert_eq!(fs::read_to_string(&file).unwrap(), "kept");
        saving.overwrite = true;
        assert_eq!(save(&scratch.0, &saving), Ok(file.clone()));
        assert!(fs::read_to_string(&file).unwrap().contains("my-new-flow"));
        let left = fs::read_dir(file.parent().unwrap()).unwrap().count();
        assert_eq!(left, 1, "no other file is left beside it");
    }

    /// A project's workflow goes to the nearest folder of workflows that is there, else to the
    /// repository's root, else to the working directory; the user's goes to the profile
    /// (chunk-s7w16ns0.js; recorded for the working directory and the profile).
    #[test]
    fn a_workflow_is_saved_in_the_nearest_folder_of_workflows() {
        let scratch = Scratch::new("save-where");
        let (repo, alone) = (scratch.0.join("repo"), scratch.0.join("alone"));
        let deep = repo.join("a").join("b");
        for folder in [&repo.join(".git"), &deep, &alone] {
            fs::create_dir_all(folder).unwrap();
        }
        let project = saving("flow", Scope::Project, &marker("flow"));
        let at = |folder: &Path| Ok(folder.join(".ryuzi/workflows/flow.js"));
        assert_eq!(save(&alone, &project), at(&alone));
        assert_eq!(save(&deep, &project), at(&repo));
        fs::create_dir_all(repo.join("a/.ryuzi/workflows")).unwrap();
        assert_eq!(save(&deep, &project), at(&repo.join("a")));

        let user = saving("save-where user", Scope::User, &marker("flow"));
        let file = user_folder().unwrap().join("save-where-user.js");
        assert_eq!(save(&deep, &user), Ok(file.clone()));
        fs::remove_file(file).unwrap();
    }

    /// wa-save-fails: nothing is written where the project's folder is no folder, nor through a
    /// link that leads elsewhere (the link is read from chunk-s7w16ns0.js and not recorded).
    #[test]
    fn a_workflow_is_not_saved_through_a_file_or_a_link() {
        let scratch = Scratch::new("save-refused");
        let project = saving("flow", Scope::Project, &marker("flow"));
        let refused = |folder: &Path| {
            Err(Unsaved::Failed(format!(
                "Refusing to write under symlinked or non-directory path: {}",
                folder.display()
            )))
        };
        scratch.write("ws/.ryuzi/workflows", "a file");
        let ws = scratch.0.join("ws");
        assert_eq!(
            save(&ws, &project),
            refused(&ws.join(".ryuzi").join("workflows"))
        );
        #[cfg(windows)]
        {
            let elsewhere = scratch.0.join("elsewhere");
            let linked = scratch.0.join("linked");
            for folder in [&elsewhere.join("workflows"), &linked] {
                fs::create_dir_all(folder).unwrap();
            }
            let link = linked.join(".ryuzi");
            let made = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(&link)
                .arg(&elsewhere)
                .output()
                .is_ok_and(|output| output.status.success());
            assert!(made, "no junction");
            let saved = save(&linked, &project);
            // The junction goes before the folders are removed.
            fs::remove_dir(&link).unwrap();
            assert_eq!(saved, refused(&link));
            assert_eq!(
                fs::read_dir(elsewhere.join("workflows")).unwrap().count(),
                0
            );
        }
    }

    /// The walk stops after the repository root and before the home folder (n-repo-trusted's
    /// parent-only, n-home's home-only), and a linked worktree is a root of its own (n-worktree).
    #[test]
    fn the_walk_stops_after_the_root_and_before_home() {
        let scratch = Scratch::new("walk");
        let run = &scratch.0;
        fs::create_dir_all(run.join("repo").join(".git")).unwrap();
        let ws = run.join("repo").join("ws");
        fs::create_dir_all(&ws).unwrap();
        let folders = project_folders(&ws, None);
        assert_eq!(
            folders,
            [
                ws.join(".ryuzi").join("workflows"),
                run.join("repo").join(".ryuzi").join("workflows")
            ]
        );
        let home = run.join("repo");
        assert_eq!(
            project_folders(&ws, Some(&home)),
            [ws.join(".ryuzi").join("workflows")]
        );
        let linked = run.join("linked");
        fs::create_dir_all(&linked).unwrap();
        fs::write(linked.join(".git"), "gitdir: elsewhere\n").unwrap();
        assert_eq!(
            project_folders(&linked, None),
            [linked.join(".ryuzi").join("workflows")]
        );
    }
}
