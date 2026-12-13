//! User and project commands: Markdown files in the profile's `commands` folder (ADR 0004) and in
//! `.ryuzi/commands` in the Workspace and each folder above it up to the repository root
//! (ADR 0005), as the comparator reads its own folders
//! (fixtures/discovery/user-commands-120x40.json, project-commands-120x40.json,
//! git-subfolder-and-worktree-120x40.json).

pub mod watch;

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::{files, front_matter, profile, settings};
use crate::domain::command::{Command, Origin, PromptFile};
use crate::domain::plugin;

const MAX_PROMPT_BYTES: u64 = 1024 * 1024;
const MAX_COMMAND_DEPTH: usize = 64;

/// User and project contribution directories, nearest project folder first.
pub fn folders(workspace: &Path, kind: &str) -> impl Iterator<Item = (PathBuf, Origin)> {
    profile::data_dir()
        .map(|dir| (dir.join(kind), Origin::User))
        .into_iter()
        .chain(
            files::project_folders(workspace, kind)
                .into_iter()
                .map(|folder| (folder, Origin::Project)),
        )
}

/// The Workspace's contributions. Directory skills precede same-named Markdown commands
/// from their source (fixtures/discovery/contributed-commands-120x40.json).
pub fn contributions(
    workspace: &Path,
    active: impl Fn(&Path) -> bool,
) -> (Vec<Command>, Vec<Command>) {
    contributions_with(workspace, active, None)
}

/// Resolves the same-name directory contributions without walking unrelated subtrees.
pub fn named(
    workspace: &Path,
    active: impl Fn(&Path) -> bool,
    name: &str,
) -> (Vec<Command>, Vec<Command>) {
    contributions_with(workspace, active, Some(name))
}

fn contributions_with(
    workspace: &Path,
    active: impl Fn(&Path) -> bool,
    name: Option<&str>,
) -> (Vec<Command>, Vec<Command>) {
    let enabled = settings::enabled_plugins(workspace);
    let project = workspace.join(".ryuzi").join("skills");
    folders(workspace, "skills")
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
            folders(workspace, "commands")
                .filter(|(folder, _)| active(folder))
                .flat_map(|(folder, origin)| folder_commands(&folder, origin, name)),
        )
        .partition(|command| command.origin == Origin::User)
}

/// Markdown command paths within the supported directory depth, for the mention index.
pub fn files(workspace: &Path) -> Vec<PathBuf> {
    folders(workspace, "commands")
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
        String::from_utf8_lossy(&bytes)
            .trim_start_matches('\u{FEFF}')
            .replace("\r\n", "\n"),
    )
}

/// The text blocks a selected Markdown contribution sends to the Active Model.
pub fn expand(command: &Command, args: &str) -> Option<(String, String)> {
    let file = command.file.as_ref()?;
    let text = read_text(&file.path)?;
    let front = front_matter::parse(&text);
    if front.get("user-invocable") == Some("false") {
        return None;
    }
    let mut body = substitute_arguments(front.body.trim_start_matches('\n'), args);
    if file.skill {
        body = format!(
            "Base directory for this skill: {}\n\n{body}",
            super::instructions::normalize(file.path.parent()?).display()
        );
    }
    let name = &command.name;
    let mut metadata = format!(
        "<command-message>{name}</command-message>\n<command-name>/{name}</command-name>\n"
    );
    if !args.is_empty() {
        metadata.push_str(&format!("<command-args>{args}</command-args>\n"));
    }
    Some((metadata, body))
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
    let description = match front.get("description") {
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
    fn text_contributions_use_replacement_characters_for_malformed_utf8() {
        let scratch = super::super::profile::tests::Scratch::new("command-utf8");
        let file = scratch.0.join("prompt.md");
        fs::write(&file, b"Probe \xff\r\n").unwrap();
        assert_eq!(read_text(&file).as_deref(), Some("Probe \u{fffd}\n"));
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
