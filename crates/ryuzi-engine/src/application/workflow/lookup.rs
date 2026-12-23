//! Named workflows (F12 R66; ticket 45): the definitions a Workflow call's `name` and a script's
//! `workflow(name, args)` look up, and which of two definitions of one name wins, as the
//! comparator decides it (chunk-bf3xwe2e.js `E$r` and `cjo`, chunk-00wsp1ym.js `TBt` and `ljo`;
//! fixtures/background/workflow-names-print.json).
//!
//! The custom definitions are the user's (the profile's `workflows` folder) and the projects'
//! (`.ryuzi/workflows` in the working directory and the folders above it that are read, nearest
//! first); an adapter reads them, and a definition holds only a script whose literal `meta` is
//! valid. A nearer project's definition replaces a farther one's, and any project's the user's,
//! as long as its script passes validation; otherwise the earlier one stays. Custom definitions
//! come before the plugins' (F10) and the built-in ones (ticket 55) by the same rule.

use std::cmp::Ordering;
use std::path::PathBuf;

/// Where a definition comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    BuiltIn,
    Plugin,
    User,
    Project,
}

/// One workflow a name can run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    pub source: Source,
    /// The name in its `meta` statement.
    pub name: String,
    pub description: String,
    /// The whole script, `meta` statement included, with CRLF line ends read as LF.
    pub script: String,
    /// The file it was read from, if any.
    pub file: Option<PathBuf>,
}

/// The custom definitions an adapter found: the user's, and each project folder's that is read,
/// nearest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub user: Vec<Definition>,
    pub projects: Vec<Vec<Definition>>,
}

/// The workflows a name can run, in the order the comparator lists them when a name is not
/// found: the built-in ones no other definition replaced, then such plugins', then the custom
/// ones by name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    list: Vec<Definition>,
}

impl Catalog {
    /// The catalog of `builtins`, `plugins` and the custom definitions `found`; `valid` tells
    /// whether a script passes validation, which a definition needs to replace another.
    pub fn new(
        builtins: Vec<Definition>,
        plugins: Vec<Definition>,
        found: Found,
        valid: impl Fn(&str) -> bool,
    ) -> Catalog {
        let replaces =
            |new: &Definition, old: Option<&Definition>| old.is_none() || valid(&new.script);
        let mut custom: Vec<Definition> = Vec::new();
        let put = |list: &mut Vec<Definition>, definition: Definition| {
            let at = list.iter().position(|kept| kept.name == definition.name);
            if replaces(&definition, at.map(|at| &list[at])) {
                match at {
                    Some(at) => list[at] = definition,
                    None => list.push(definition),
                }
            }
        };
        for definition in found.user {
            put(&mut custom, definition);
        }
        for folder in found.projects.into_iter().rev() {
            for definition in folder {
                put(&mut custom, definition);
            }
        }
        custom.sort_by(|a, b| by_name(&a.name, &b.name));
        let mut deduplicated: Vec<Definition> = Vec::new();
        for definition in plugins {
            put(&mut deduplicated, definition);
        }
        // Plugins replace built-in definitions, and custom ones replace both, by the same rule.
        let mut over: Vec<Definition> = builtins.clone();
        let plugins: Vec<Definition> = deduplicated
            .into_iter()
            .filter(|plugin| replaces(plugin, over.iter().find(|b| b.name == plugin.name)))
            .collect();
        for plugin in &plugins {
            match over.iter().position(|kept| kept.name == plugin.name) {
                Some(at) => over[at] = plugin.clone(),
                None => over.push(plugin.clone()),
            }
        }
        let custom: Vec<Definition> = custom
            .into_iter()
            .filter(|own| replaces(own, over.iter().find(|kept| kept.name == own.name)))
            .collect();
        let taken = |name: &str| custom.iter().any(|own| own.name == name);
        let plugins: Vec<Definition> = plugins.into_iter().filter(|p| !taken(&p.name)).collect();
        let replaced = |name: &str| taken(name) || plugins.iter().any(|p| p.name == name);
        let mut list: Vec<Definition> = (builtins.into_iter())
            .filter(|b| !replaced(&b.name))
            .collect();
        list.extend(plugins);
        list.extend(custom);
        Catalog { list }
    }

    /// The definition `name` runs.
    pub fn find(&self, name: &str) -> Option<&Definition> {
        self.list.iter().find(|definition| definition.name == name)
    }

    /// The definitions, in the listing's order.
    pub fn definitions(&self) -> impl Iterator<Item = &Definition> {
        self.list.iter()
    }

    /// The names, in the listing's order.
    pub fn names(&self) -> Vec<&str> {
        self.list.iter().map(|d| d.name.as_str()).collect()
    }

    /// The names a failed lookup lists: comma-separated, or `(none)`.
    pub fn available(&self) -> String {
        match self.list.is_empty() {
            true => "(none)".to_owned(),
            false => self.names().join(", "),
        }
    }
}

/// The order of names in the listing (the comparator's `localeCompare`): letters without regard
/// to case first, with an underscore before a hyphen, then lower case before upper case.
fn by_name(a: &str, b: &str) -> Ordering {
    let lower = |text: &str| text.to_lowercase().replace('_', "!");
    let upper = |text: &str| text.chars().filter(|c| c.is_uppercase()).count();
    (lower(a).cmp(&lower(b)))
        .then_with(|| upper(a).cmp(&upper(b)))
        .then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests;
