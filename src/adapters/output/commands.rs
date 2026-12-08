//! User and project commands: Markdown files in the profile's `commands` folder (ADR 0004) and in
//! `.ryuzi/commands` in the Workspace and each folder above it up to the repository root
//! (ADR 0005), as the comparator reads its own folders
//! (fixtures/discovery/user-commands-120x40.json, project-commands-120x40.json,
//! git-subfolder-and-worktree-120x40.json).

use std::fs;
use std::path::{Path, PathBuf};

use super::{files, front_matter, profile};
use crate::domain::command::{Command, Origin};

/// The user's commands.
pub fn user() -> Vec<Command> {
    match profile::profile_dir() {
        Some(dir) => read_folder(&dir.join("commands"), Origin::User),
        None => Vec::new(),
    }
}

/// The project's commands for `workspace`: its own folder first, then those above it up to the
/// repository root.
pub fn project(workspace: &Path) -> Vec<Command> {
    files::project_folders(workspace, "commands")
        .iter()
        .flat_map(|folder| read_folder(folder, Origin::Project))
        .collect()
}

/// Every Markdown file in the folders the user's and the project's commands are read from.
pub fn files(workspace: &Path) -> Vec<PathBuf> {
    let user = profile::profile_dir().map(|dir| dir.join("commands"));
    let mut found = Vec::new();
    for folder in user
        .into_iter()
        .chain(files::project_folders(workspace, "commands"))
    {
        walk(&folder, &mut Vec::new(), &mut found);
    }
    found.into_iter().map(|(_, path)| path).collect()
}

/// The commands in `folder` and its subfolders; a file in a subfolder is named with ':' between
/// the parts.
fn read_folder(folder: &Path, origin: Origin) -> Vec<Command> {
    let mut found = Vec::new();
    walk(folder, &mut Vec::new(), &mut found);
    found
        .into_iter()
        .filter_map(|(parts, path)| {
            let text = fs::read_to_string(&path).ok()?;
            Some(command(parts.join(":"), &text, origin))
        })
        .collect()
}

fn walk(folder: &Path, parts: &mut Vec<String>, found: &mut Vec<(Vec<String>, PathBuf)>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            parts.push(name);
            walk(&path, parts, found);
            parts.pop();
        } else if let Some(stem) = name.strip_suffix(".md") {
            let mut named = parts.clone();
            named.push(stem.to_owned());
            found.push((named, path));
        }
    }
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
