//! User and project commands: Markdown files in the profile's `commands` folder (ADR 0004) and in
//! `.ryuzi/commands` in the Workspace and each folder above it up to the repository root
//! (ADR 0005), as the comparator reads its own folders
//! (fixtures/discovery/user-commands-120x40.json, project-commands-120x40.json,
//! git-subfolder-and-worktree-120x40.json).

pub mod watch;

use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::{files, front_matter, profile, safe_mode, settings};
use crate::domain::command::{Command, Origin, PromptFile, SkillError, SkillPrompt};
use crate::domain::looping::{self, Tasks};
use crate::domain::plugin;

const MAX_PROMPT_BYTES: u64 = 1024 * 1024;
const MAX_COMMAND_DEPTH: usize = 64;

/// Distinct user and project contribution directories, keeping the first source for each path;
/// none in safe mode.
fn folders(
    workspace: &Path,
    data_dir: Option<&Path>,
    kind: &str,
) -> impl Iterator<Item = (PathBuf, Origin)> {
    let mut seen = HashSet::new();
    let project = match safe_mode::on() {
        true => Vec::new(),
        false => files::project_folders(workspace, kind),
    };
    data_dir
        .filter(|_| !safe_mode::on())
        .map(|dir| (dir.join(kind), Origin::User))
        .into_iter()
        .chain(project.into_iter().map(|folder| (folder, Origin::Project)))
        .filter(move |(folder, _)| {
            seen.insert(folder.canonicalize().unwrap_or_else(|_| folder.clone()))
        })
}

/// The Workspace's contributions. Directory skills precede same-named Markdown commands
/// from their source (fixtures/discovery/contributed-commands-120x40.json).
pub fn contributions(
    workspace: &Path,
    data_dir: Option<&Path>,
    active: impl Fn(&Path) -> bool,
) -> (Vec<Command>, Vec<Command>) {
    contributions_with(workspace, data_dir, active, None)
}

/// Start at the file's directory and stop before the roots already covered at launch.
pub fn beside(workspace: &Path, path: &Path) -> Vec<(PathBuf, Vec<Command>)> {
    let Some(parent) = path.parent() else {
        return Vec::new();
    };
    if parent == workspace || !parent.starts_with(workspace) {
        return Vec::new();
    }
    let (Ok(root), Ok(file)) = (workspace.canonicalize(), path.canonicalize()) else {
        return Vec::new();
    };
    if !file.starts_with(root) {
        return Vec::new();
    }
    let initial = workspace.join(".ryuzi").join("skills");
    folders(parent, None, "skills")
        .take_while(|(folder, _)| folder != &initial && folder.starts_with(workspace))
        .filter_map(|(folder, origin)| {
            let skills = read_skills(&folder, origin);
            let relative = folder.strip_prefix(workspace).ok()?;
            (!skills.is_empty()).then(|| (relative.to_owned(), skills))
        })
        .collect()
}

/// Resolves the same-name contributions without reading unrelated prompt bodies.
pub fn named(
    workspace: &Path,
    data_dir: Option<&Path>,
    active: impl Fn(&Path) -> bool,
    name: &str,
) -> (Vec<Command>, Vec<Command>) {
    contributions_with(workspace, data_dir, active, Some(name))
}

fn contributions_with(
    workspace: &Path,
    data_dir: Option<&Path>,
    active: impl Fn(&Path) -> bool,
    name: Option<&str>,
) -> (Vec<Command>, Vec<Command>) {
    let enabled = settings::enabled_plugins(workspace, data_dir);
    let project = workspace.join(".ryuzi").join("skills");
    folders(workspace, data_dir, "skills")
        .filter(|(folder, _)| active(folder))
        .flat_map(|(folder, origin)| {
            let covered = origin == Origin::User || folder == project;
            let enabled = &enabled;
            skills(&folder, origin, name)
                .into_iter()
                .filter(move |skill| {
                    !covered
                        || plugin::deciding(enabled, &format!("{}@skills-dir", skill.name))
                            .is_none_or(|(_, enabled)| enabled)
                })
        })
        .chain(
            folders(workspace, data_dir, "commands")
                .filter(|(folder, _)| active(folder))
                .flat_map(|(folder, origin)| folder_commands(&folder, origin, name)),
        )
        .partition(|command| command.origin == Origin::User)
}

/// Markdown command paths within the supported directory depth, for the mention index.
pub fn files(workspace: &Path) -> Vec<PathBuf> {
    folders(workspace, profile::data_dir().as_deref(), "commands")
        .map(|(folder, _)| folder)
        .flat_map(|folder| files::markdown_to_depth(&folder, MAX_COMMAND_DEPTH))
        .map(|(_, path)| path)
        .collect()
}

/// The commands in `folder` and its subfolders; a file in a subfolder is named with ':' between
/// the parts.
pub(super) fn read_folder(folder: &Path, origin: Origin) -> Vec<Command> {
    folder_commands(folder, origin, None)
}

fn folder_commands(folder: &Path, origin: Origin, name: Option<&str>) -> Vec<Command> {
    let mut found = files::matching_markdown(folder, MAX_COMMAND_DEPTH, name);
    found.sort();
    found
        .into_iter()
        .filter_map(|(parts, path)| read(parts.join(":"), path, origin, false))
        .collect()
}

/// Each direct subfolder with a SKILL.md contributes one skill.
pub(super) fn read_skills(folder: &Path, origin: Origin) -> Vec<Command> {
    skills(folder, origin, None)
}

fn skills(folder: &Path, origin: Origin, name: Option<&str>) -> Vec<Command> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<_> = entries
        .flatten()
        .filter(|entry| name.is_none_or(|name| entry.file_name() == name))
        .map(|entry| entry.path())
        .collect();
    found.sort();
    found
        .into_iter()
        .filter_map(|folder| {
            let name = folder.file_name()?.to_string_lossy().into_owned();
            read(name, folder.join("SKILL.md"), origin, true)
        })
        .collect()
}

fn read(name: String, path: PathBuf, origin: Origin, skill: bool) -> Option<Command> {
    let text = read_text(&path)?;
    let front = front_matter::parse(&text);
    let name = if skill && origin == Origin::Plugin {
        front
            .get("name")
            .filter(|name| !name.is_empty())
            .map_or(name, str::to_owned)
    } else {
        name
    };
    let mut command = command(name, &text, origin);
    command.file = Some(PromptFile {
        path,
        skill,
        user_invocable: front.get("user-invocable") != Some("false"),
        model_invocable: front.get("disable-model-invocation") != Some("true"),
        workflow: None,
    });
    Some(command)
}

fn read_text(path: &Path) -> Option<String> {
    let metadata = fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_PROMPT_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(MAX_PROMPT_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_PROMPT_BYTES {
        return None;
    }
    Some(
        std::str::from_utf8(&bytes)
            .ok()?
            .trim_start_matches('\u{FEFF}')
            .replace("\r\n", "\n"),
    )
}

/// The tasks a `/loop` without a task runs: those of `loop.md` in the `.ryuzi` folder of the
/// Workspace root `root`, or else, when that file is missing or blank, of `loop.md` in the profile
/// (fixtures/background/loop-lifetime-print.json, bare-profile, bare-both and bare-empty).
pub fn loop_tasks(root: Option<&Path>) -> Option<Tasks> {
    let own = root.map(|root| root.join(".ryuzi").join(looping::FILE));
    let shared = profile::data_dir().map(|dir| dir.join(looping::FILE));
    own.into_iter().chain(shared).find_map(|path| {
        if !fs::metadata(&path).ok()?.is_file() {
            return None;
        }
        // Enough bytes to tell that a file goes past the limit, whatever its characters.
        let most = (looping::FILE_LIMIT as u64 + 1) * 3;
        let mut bytes = Vec::new();
        let file = fs::File::open(&path).ok()?;
        file.take(most).read_to_end(&mut bytes).ok()?;
        let text = String::from_utf8_lossy(&bytes);
        let text = text.trim_start_matches('\u{FEFF}').replace("\r\n", "\n");
        Tasks::of(path.to_string_lossy().into_owned(), &text)
    })
}

/// The text blocks a selected Markdown contribution sends to the Active Model.
pub fn expand(command: &Command, args: &str) -> Option<(String, String)> {
    let file = command.file.as_ref()?;
    // A workflow's prompt is made from what its `meta` said at discovery, not from its file.
    if let Some(workflow) = &file.workflow {
        let args = args.trim();
        return Some((tags(&command.name, args), workflow.prompt(args)));
    }
    let text = read_text(&file.path)?;
    let front = front_matter::parse(&text);
    if front.get("user-invocable") == Some("false") {
        return None;
    }
    let body = expanded_body(file, front.body, args)?;
    Some((tags(&command.name, args), body))
}

/// The command tags that come before a command's prompt: its name, and its arguments when it has
/// any.
pub fn tags(name: &str, args: &str) -> String {
    let mut metadata = format!(
        "<command-message>{name}</command-message>\n<command-name>/{name}</command-name>\n"
    );
    if !args.is_empty() {
        metadata.push_str(&format!("<command-args>{args}</command-args>\n"));
    }
    metadata
}

/// Check the same file snapshot that supplies the body, even if it changed after discovery.
pub fn expand_skill(command: &Command, args: &str) -> Result<SkillPrompt, SkillError> {
    let file = command.file.as_ref().ok_or(SkillError::Unknown)?;
    if let Some(workflow) = &file.workflow {
        return match file.model_invocable {
            // It loads only after a person's approval or under an allow rule, as a skill that
            // declares tools does (workflow-commands-print.json, p-skill).
            true => Ok(SkillPrompt {
                body: workflow.prompt(args),
                declares_tools: true,
            }),
            false => Err(SkillError::Disabled),
        };
    }
    let text = read_text(&file.path).ok_or(SkillError::Unknown)?;
    let front = front_matter::parse(&text);
    if front.get("disable-model-invocation") == Some("true") {
        return Err(SkillError::Disabled);
    }
    Ok(SkillPrompt {
        body: expanded_body(file, front.body, args).ok_or(SkillError::Unknown)?,
        declares_tools: front.tool_list("allowed-tools").is_some(),
    })
}

fn expanded_body(file: &PromptFile, body: &str, args: &str) -> Option<String> {
    let body = substitute_arguments(body.trim_start_matches('\n'), args);
    if !file.skill {
        return Some(body);
    }
    Some(format!(
        "Base directory for this skill: {}\n\n{body}",
        super::instructions::normalize(file.path.parent()?).display()
    ))
}

/// Whole and zero-based positional arguments from the measured skill front matter fixture.
fn substitute_arguments(body: &str, args: &str) -> String {
    static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\$ARGUMENTS(?:\[([0-9]+)\])?|\$([0-9]+)\b")
            .expect("valid argument placeholder pattern")
    });
    static WORD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#""(?:\\.|[^"\\])*"|'[^']*'|[^\s]+"#).expect("valid argument word pattern")
    });
    let words: Vec<_> = WORD
        .find_iter(args)
        .map(|word| {
            let word = word.as_str();
            ['"', '\'']
                .iter()
                .find_map(|quote| word.strip_prefix(*quote)?.strip_suffix(*quote))
                .unwrap_or(word)
        })
        .collect();
    let mut used = false;
    let mut expanded = PLACEHOLDER
        .replace_all(body, |matched: &Captures<'_>| {
            let index = matched.get(1).or_else(|| matched.get(2));
            let value = match index {
                Some(index) => index
                    .as_str()
                    .parse::<usize>()
                    .ok()
                    .and_then(|at| words.get(at).copied()),
                None => Some(args),
            };
            used |= value.is_some();
            value.unwrap_or(&matched[0]).to_owned()
        })
        .into_owned();
    if !used && !args.is_empty() {
        expanded.push_str(&format!("\n\nARGUMENTS: {args}"));
    }
    expanded
}

/// A command from a file's text: the front matter's description and argument hint, the first
/// line of the body when there is no description.
fn command(name: String, text: &str, origin: Origin) -> Command {
    let text = text.replace("\r\n", "\n");
    let front = front_matter::parse(&text);
    let description = match front.get("description").filter(|text| !text.is_empty()) {
        Some(description) => description.to_owned(),
        None => front
            .body
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or_default()
            .to_owned(),
    };
    Command {
        name,
        description,
        aliases: Vec::new(),
        hint: front
            .get("argument-hint")
            .filter(|hint| !hint.is_empty())
            .map(str::to_owned),
        origin,
        fullscreen_only: false,
        file: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_folders_shared_with_the_project_count_once_as_user_contributions() {
        let scratch = super::super::profile::tests::Scratch::new("command-shared-profile");
        let data_dir = scratch.0.join(".ryuzi");
        let command_dir = data_dir.join("commands");
        let skill_dir = data_dir.join("skills/probe-skill");
        let sub = scratch.0.join("sub");
        fs::create_dir_all(scratch.0.join(".git")).unwrap();
        fs::create_dir_all(sub.join(".ryuzi/commands")).unwrap();
        fs::create_dir_all(&command_dir).unwrap();
        fs::create_dir_all(&skill_dir).unwrap();
        fs::write(command_dir.join("probe-command.md"), "User command.").unwrap();
        fs::write(skill_dir.join("SKILL.md"), "User skill.").unwrap();
        fs::write(sub.join(".ryuzi/commands/other.md"), "Project command.").unwrap();

        for workspace in [&scratch.0, &sub] {
            let (user, project) = contributions(workspace, Some(&data_dir), |_| true);
            let catalog = crate::domain::command::Catalog::new(user, project, false);
            for name in ["probe-command", "probe-skill"] {
                assert_eq!(catalog.find(name).unwrap().origin, Origin::User);
                assert_eq!(catalog.reloadable_prompts()[name], 1);
            }
            assert_eq!(catalog.find("other").is_some(), workspace == &sub);
        }
    }

    #[test]
    fn argument_substitutions_use_zero_based_words_and_the_original_whole_input() {
        let args = r#"alpha "two words" 'last pair'"#;
        assert_eq!(
            substitute_arguments("$0 | $1 | $ARGUMENTS[2] | $ARGUMENTS", args),
            format!("alpha | two words | last pair | {args}")
        );
        assert_eq!(
            substitute_arguments("$ARGUMENTS[3] and $0", args),
            "$ARGUMENTS[3] and alpha"
        );
    }

    #[test]
    fn unused_arguments_are_appended_as_a_suffix() {
        assert_eq!(
            substitute_arguments("Body.", "x y"),
            "Body.\n\nARGUMENTS: x y"
        );
        assert_eq!(substitute_arguments("Body.", ""), "Body.");
        assert_eq!(substitute_arguments("Body. $ARGUMENTS", ""), "Body. ");
    }

    #[test]
    fn malformed_utf8_cannot_be_submitted_as_an_altered_prompt() {
        let scratch = super::super::profile::tests::Scratch::new("command-utf8");
        let file = scratch.0.join("prompt.md");
        fs::write(&file, b"Probe \xff\r\n").unwrap();
        assert!(read_text(&file).is_none());
    }

    #[test]
    fn oversized_contributions_are_not_read_as_partial_prompts() {
        let scratch = super::super::profile::tests::Scratch::new("command-size");
        let file = scratch.0.join("prompt.md");
        fs::write(&file, vec![b'a'; 1024 * 1024]).unwrap();
        assert!(read_text(&file).is_some());
        fs::write(&file, vec![b'a'; 1024 * 1024 + 1]).unwrap();
        assert!(read_text(&file).is_none());
    }

    #[test]
    fn front_matter_gives_the_description_and_hint() {
        let deploy = command(
            "deploy".into(),
            "---\ndescription: Deploy the probe build to a target\nargument-hint: \"[environment] [--dry-run]\"\n---\nDeploy.\n",
            Origin::User,
        );
        assert_eq!(deploy.description, "Deploy the probe build to a target");
        assert_eq!(deploy.hint.as_deref(), Some("[environment] [--dry-run]"));
    }

    #[test]
    fn without_a_description_the_first_line_of_the_body() {
        let plain = command(
            "zz-plain".into(),
            "Summarize the probe notes in one paragraph.\r\n\r\nKeep it short.\r\n",
            Origin::Project,
        );
        assert_eq!(
            plain.description,
            "Summarize the probe notes in one paragraph."
        );
        assert_eq!(plain.hint, None);
        let fenced = command(
            "x".into(),
            "---\nargument-hint: <n>\n---\n\nBody line\n",
            Origin::User,
        );
        assert_eq!(fenced.description, "Body line");
    }
}
