//! The effective Action policy as the shell shows and changes it (the /permissions panel and
//! /add-dir): the rules in effect and the working directories of the Session's [`Judgement`],
//! which a running Turn judges its calls against, and the settings files a change is saved in.
//!
//! [`Judgement`]: super::tools::Judgement

use std::path::{Path, PathBuf};

use super::tools::{self, judged, Folder, SharedJudgement};
use crate::domain::permission::{Kind, McpServer, Rule, Source};

/// A change that applies to the Session but that its settings file did not take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotSaved {
    /// The source it was to be saved for.
    pub source: Source,
    /// The file it was to be saved in, when the source has one (the user's has none without a
    /// home directory).
    pub file: Option<PathBuf>,
    /// Why, as the file system or the file's contents said.
    pub reason: String,
}

/// The Workspace's settings files, which a policy change is saved in, and the disk a typed folder
/// is looked up on.
pub trait Files {
    /// Adds `rule` to the `kind` rules of the settings file of `source` (user, project or local).
    fn add_rule(&mut self, source: Source, kind: Kind, rule: &Rule) -> Result<(), NotSaved>;
    /// Removes `rule` from the `kind` rules of the settings file of `source`.
    fn delete_rule(&mut self, source: Source, kind: Kind, rule: &Rule) -> Result<(), NotSaved>;
    /// Adds `folder` to the local settings file's additional directories.
    fn remember_directory(&mut self, folder: &Path) -> Result<(), NotSaved>;
    fn exists(&self, path: &Path) -> bool;
    fn is_dir(&self, path: &Path) -> bool;
    /// Immediate directory names in scan order. No matches when listing is unavailable.
    fn directories(&self, _path: &Path) -> Box<dyn Iterator<Item = String>> {
        Box::new(std::iter::empty())
    }
}

/// The Session's policy and working directories as the shell shows and changes them, also while
/// a Turn runs: the judgement's lock is held only for each read or change, never across a save.
/// A change applies to the Session first and is saved after, and a save that fails is reported,
/// not undone, as the comparator applies a rule before its save ends and warns when it fails
/// (static reading of its bundle, chunk-tghfrfc6.js and chunk-jr8btpsj.js).
pub struct Editor {
    judgement: SharedJudgement,
    files: Box<dyn Files>,
}

/// Whether the rules of `source` come from a settings file: the user, project and local files,
/// not the command line or the Session.
fn in_file(source: Source) -> bool {
    matches!(source, Source::User | Source::Project | Source::Local)
}

impl Editor {
    pub fn new(judgement: SharedJudgement, files: Box<dyn Files>) -> Editor {
        Editor { judgement, files }
    }

    /// The `kind` rules in effect, each with its source.
    pub fn rules(&self, kind: Kind) -> Vec<(Rule, Source)> {
        judged(&self.judgement).policy.rules(kind).to_vec()
    }

    pub fn mcp_server(&self, name: &str) -> Option<McpServer<'static>> {
        judged(&self.judgement).mcp_server(name)
    }

    /// The working directories, the project root first.
    pub fn working(&self) -> Vec<PathBuf> {
        judged(&self.judgement).places.working.clone()
    }

    /// The home directory.
    pub fn home(&self) -> Option<PathBuf> {
        judged(&self.judgement).places.home.clone()
    }

    /// What `/add-dir` makes of `entry`, looked up on disk without the judgement's lock held.
    pub fn folder(&self, entry: &str) -> Folder {
        let places = judged(&self.judgement).places.clone();
        tools::folder(
            &places,
            entry,
            |path| self.files.exists(path),
            |path| self.files.is_dir(path),
        )
    }

    /// The directory form completes a basename, or lists children after a separator.
    /// Limit the scan before matching and the results after it (chunk-7efwbsvy.js,
    /// XRo, ZRo and fCr). Listing a folder grants no access to it.
    pub fn directory_completions(&self, entry: &str) -> Vec<PathBuf> {
        if entry.is_empty() {
            return Vec::new();
        }
        // Completion expands Git Bash drive paths on Windows (chunk-2mqctdsf.js, pat).
        let token = entry.trim();
        let drive_path;
        let token = match token.as_bytes() {
            [b'/', drive, b'/', ..] if cfg!(windows) && drive.is_ascii_alphabetic() => {
                drive_path = format!("{}:{}", char::from(drive.to_ascii_uppercase()), &token[2..]);
                &drive_path
            }
            _ => token,
        };
        let path = judged(&self.judgement).places.directory(token);
        let prefix = entry.rsplit(std::path::is_separator).next().unwrap_or("");
        let parent = match (prefix.is_empty(), path.parent()) {
            (true, _) => path.as_path(),
            (false, Some(parent)) => parent,
            (false, None) => return Vec::new(),
        };
        let prefix = prefix.to_lowercase();
        self.files
            .directories(parent)
            .filter(|name| !name.starts_with('.'))
            .take(5000)
            .filter(|name| name.to_lowercase().starts_with(&prefix))
            .take(10)
            .map(|name| parent.join(name))
            .collect()
    }

    /// Applies a `kind` rule from `source` from now on, then saves it in the file of `source`,
    /// if it has one.
    pub fn add_rule(&mut self, kind: Kind, rule: &Rule, source: Source) -> Result<(), NotSaved> {
        judged(&self.judgement)
            .policy
            .add(kind, rule.clone(), source);
        match in_file(source) {
            true => self.files.add_rule(source, kind, rule),
            false => Ok(()),
        }
    }

    /// Stops applying the `kind` rule `rule` from `source`, then removes it from the file of
    /// `source`, if it has one.
    pub fn delete_rule(&mut self, kind: Kind, rule: &Rule, source: Source) -> Result<(), NotSaved> {
        judged(&self.judgement).policy.remove(kind, rule, source);
        match in_file(source) {
            true => self.files.delete_rule(source, kind, rule),
            false => Ok(()),
        }
    }

    /// Makes `folder` a working directory of the Session; whether it was new.
    pub fn add_directory(&mut self, folder: &Path) -> bool {
        judged(&self.judgement).places.add(folder.to_path_buf())
    }

    /// Saves `folder` in the local settings file's additional directories.
    pub fn remember_directory(&mut self, folder: &Path) -> Result<(), NotSaved> {
        self.files.remember_directory(folder)
    }

    /// Removes `folder` from the Session's working directories besides the project root; whether
    /// it was one.
    pub fn remove_directory(&mut self, folder: &Path) -> bool {
        judged(&self.judgement).remove_directory(folder)
    }
}
