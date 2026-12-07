//! User and project commands: Markdown files in the profile's `commands` folder (ADR 0004) and in
//! `.ryuzi/commands` in the Workspace and each folder above it up to the repository root
//! (ADR 0005), as the comparator reads its own folders
//! (fixtures/discovery/user-commands-120x40.json, project-commands-120x40.json,
//! git-subfolder-and-worktree-120x40.json).

use std::fs;
use std::path::{Path, PathBuf};

use super::{files, profile};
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
    let root = files::repository_root(workspace);
    let mut commands = Vec::new();
    for folder in workspace.ancestors() {
        commands.extend(read_folder(
            &folder.join(".ryuzi").join("commands"),
            Origin::Project,
        ));
        if root.as_deref().is_none_or(|root| root == folder) {
            break;
        }
    }
    commands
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
    let (front, body) = front_matter(&text);
    let field = |key: &str| {
        front.iter().find_map(|line| {
            let value = line.strip_prefix(key)?.strip_prefix(':')?;
            Some(unquote(value.trim()))
        })
    };
    let description = field("description").unwrap_or_else(|| {
        body.lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or_default()
            .to_owned()
    });
    Command {
        name,
        description,
        aliases: Vec::new(),
        hint: field("argument-hint").filter(|hint| !hint.is_empty()),
        origin,
        fullscreen_only: false,
    }
}

/// The front matter's lines between the '---' fences, and the body after them.
fn front_matter(text: &str) -> (Vec<&str>, &str) {
    let Some(rest) = text.strip_prefix("---\n") else {
        return (Vec::new(), text);
    };
    match rest.find("\n---") {
        Some(end) => {
            let body = rest[end + 4..].trim_start_matches(['-']);
            (rest[..end].lines().collect(), body)
        }
        None => (Vec::new(), text),
    }
}

fn unquote(value: &str) -> String {
    for quote in ['"', '\''] {
        if let Some(inner) = value
            .strip_prefix(quote)
            .and_then(|value| value.strip_suffix(quote))
        {
            return inner.to_owned();
        }
    }
    value.to_owned()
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
