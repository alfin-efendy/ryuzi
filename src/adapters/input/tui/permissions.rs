//! The /permissions panel and the /add-dir dialogs.

use std::path::Path;

use crate::domain::permission::{Kind, Rule, Source};

/// Where the panel's changes are saved: the Workspace's settings files.
pub trait Files {
    /// Adds `rule` to the `kind` rules of the settings file of `source` (user, project or local).
    fn add_rule(&mut self, source: Source, kind: Kind, rule: &Rule) -> Result<(), String>;
    /// Removes `rule` from the `kind` rules of the settings file of `source`.
    fn delete_rule(&mut self, source: Source, kind: Kind, rule: &Rule) -> Result<(), String>;
    /// Adds `folder` to the local settings file's additional directories.
    fn remember_directory(&mut self, folder: &Path) -> Result<(), String>;
}
