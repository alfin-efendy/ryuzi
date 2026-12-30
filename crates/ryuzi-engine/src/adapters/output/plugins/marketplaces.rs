//! The marketplaces the user added: adding one from a folder, a file, GitHub, a git server or a
//! web address, listing, refreshing and removing them
//! (fixtures/extensions/plugin-marketplace-git-sources-print.json,
//! plugin-marketplace-url-and-file-sources-print.json and
//! plugin-marketplace-list-remove-update-print.json), and the pass that refreshes those with
//! `autoUpdate` and updates the plugins installed from them (plugin-autoupdate-print.json).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::{json, Map, Value};

use super::fetch::{allowed, delete, is_on, Fetch, Fetched, Fresh};
use super::{
    decoded, engine, known_marketplaces, manifest_path, no_profile, plugins_dir, refusal, remove,
    seeds, write_json, Refusal,
};
use crate::adapters::output::settings::{self, Unloadable};
use crate::adapters::output::{instructions, process, profile, safe_mode};
use crate::application::retry::Interrupt;
use crate::domain::plugin::market;
use crate::domain::plugin::market_address::{described, masked};
use crate::domain::plugin::market_source::{self, Form};
use crate::domain::plugin::{name, Scope};

/// What `plugin marketplace add` is asked for.
#[derive(Debug, Clone, Copy)]
pub struct Add<'a> {
    pub source: &'a str,
    /// `--scope` as given.
    pub scope: &'a str,
    /// `--sparse`: the folders to check out, or none for all.
    pub sparse: &'a [String],
    /// `--from-link`: the source must be one an install link may name.
    pub from_link: bool,
    /// Nothing that is added already changes: for an install link, and for `plugin install
    /// --marketplace`.
    pub only_new: bool,
}

/// What `plugin marketplace add` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Added {
    /// The marketplace `name` is added and declared in the settings of `scope`. `moved` says
    /// where one of this name came from before (c54); `ignored` is that settings file when it does
    /// not load after the change, and why (c48).
    New {
        name: String,
        /// What fetching it took, line by line.
        progress: Vec<String>,
        scope: Scope,
        moved: Option<Moved>,
        ignored: Option<(PathBuf, Unloadable)>,
    },
    /// The marketplace was already on disk and was declared again in the settings of `scope`.
    Again {
        name: String,
        scope: Scope,
        ignored: Option<(PathBuf, Unloadable)>,
    },
    /// The marketplace of this name is already added from the source, for an add that changes
    /// nothing that is added; nothing changed.
    Linked(String),
}

/// A marketplace that comes from another source than before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub from: String,
    pub to: String,
    /// The settings file, as a message names it, whose entry has to go before the previous source
    /// can be added again; none for a folder or a file, which can be added over any other.
    pub undo: Option<String>,
}

/// The profile's `plugins` folder.
fn folder() -> Result<PathBuf, Refusal> {
    profile::data_dir()
        .as_deref()
        .map(plugins_dir)
        .ok_or_else(no_profile)
}

fn known_file(folder: &Path) -> PathBuf {
    folder.join("known_marketplaces.json")
}

/// The marketplace manifest in `file`, checked against the schema, and its name. `shown` is the
/// path messages name.
fn manifest(file: &Path, shown: PathBuf) -> Result<String, Refusal> {
    let Ok(bytes) = fs::read(file) else {
        return Err(Refusal::NoMarketplaceFile(shown));
    };
    let manifest = match engine::parse(&decoded(&bytes)) {
        Ok(manifest) => manifest,
        Err(detail) => {
            return Err(Refusal::MarketplaceJson {
                file: shown,
                detail,
            })
        }
    };
    let issues = market::issues(&manifest);
    match manifest.get("name").and_then(Value::as_str) {
        Some(name) if issues.is_empty() => Ok(name.to_owned()),
        _ => Err(Refusal::MarketplaceSchema {
            file: shown,
            issues,
        }),
    }
}

/// The manifest of the checkout or the downloaded file `fresh`. A link out of the checkout is no
/// manifest of it.
fn fresh_manifest(fresh: &Fresh) -> Result<String, Refusal> {
    let root = fresh.path();
    if root.is_file() {
        return manifest(root, fresh.shown(root));
    }
    let file = manifest_path(root, "marketplace.json");
    let shown = fresh.shown(&file);
    if !super::stays_in(&file, root) {
        return Err(Refusal::NoMarketplaceFile(shown));
    }
    manifest(&file, shown)
}

/// Adds the marketplace at `add.source`, a path relative to `workspace` or an address: it is
/// recorded in `known_marketplaces.json` and then declared in the settings of the scope, and what
/// was fetched goes to the profile's `marketplaces` folder. Adding the same source again leaves the
/// marketplace record alone but still orders the settings by schema (measured on 2026-12-14,
/// ticket 42).
/// A source that cannot be read, and then an unknown scope, refuse before anything is read or
/// written (fixtures/extensions/plugin-marketplace-add-options-print.json). An unreadable
/// `known_marketplaces.json` refuses before anything is written; a folder without a marketplace
/// manifest, or one whose manifest the schema or the name rules refuse, after the `marketplaces`
/// folder is made (evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, batch B: b08, b16, b17; evidence
/// 658ce079-33e2-4c9d-bda6-35eca8539af4, groups c and d). An add that fails while or after it
/// fetches leaves nothing of what it fetched.
pub fn add(workspace: &Path, add: &Add<'_>, stop: &Interrupt) -> Result<Added, Refusal> {
    let mut source = match add.from_link {
        true => market_source::link(add.source).map_err(Refusal::Link)?,
        false => read_source(workspace, add.source.trim())?,
    };
    let scope =
        Scope::parse(add.scope).ok_or_else(|| Refusal::UnknownScope(add.scope.to_owned()))?;
    if !add.sparse.is_empty() {
        match source["source"].as_str() {
            Some("github" | "git") => source["sparsePaths"] = json!(add.sparse),
            kind => return Err(Refusal::NotSparse(kind.unwrap_or_default().to_owned())),
        }
    }
    let folder = folder()?;
    let declaring = settings::scope_file(scope, workspace).ok_or_else(no_profile)?;
    let declare = |name: &str| declare(&declaring, name, &source);
    let known = known_marketplaces(&known_file(&folder))?;
    if add.only_new {
        if let Some(name) = market_source::known_as(&known, &source) {
            return Ok(Added::Linked(name));
        }
    }
    let local = market_source::is_local(&source);
    if !local {
        // Its copy is in the marketplaces folder, or in a seed folder.
        let there = known.iter().find(|(name, entry)| {
            entry.get("source").is_some_and(|known| *known == source)
                && name::is_plain_folder(name)
                && match seeded(entry) {
                    Some(seed) => seed.join("marketplaces").join(name).exists(),
                    None => folder.join("marketplaces").join(name).exists(),
                }
        });
        if let Some((name, _)) = there {
            return Ok(Added::Again {
                name: name.clone(),
                scope,
                ignored: declare(name)?,
            });
        }
    }
    allowed(&source)?;
    let markets = folder.join("marketplaces");
    fs::create_dir_all(&markets).map_err(refusal)?;
    let mut fetch = Fetch::new(&markets, stop);
    let (name, fresh) = match local {
        true => {
            let path = PathBuf::from(source["path"].as_str().unwrap_or_default());
            let file = match source["source"] == "file" {
                true => path,
                false => manifest_path(&path, "marketplace.json"),
            };
            (manifest(&file, file.clone())?, None)
        }
        false => match fetch.fetch(&source, None, false)? {
            Fetched::New(fresh) => {
                let name = fresh_manifest(&fresh)?;
                fetch
                    .progress
                    .extend(checked_out(&source).map(str::to_owned));
                (name, Some(fresh))
            }
            // Only a refresh is told these.
            Fetched::Unchanged | Fetched::Kept => return Err(Refusal::NotRefreshable),
        },
    };
    // The file may have changed while the marketplace was fetched.
    let mut known = known_marketplaces(&known_file(&folder))?;
    let added = known.contains_key(&name);
    if name::is_official(&name) && !market_source::is_official(&source) {
        return Err(Refusal::Official(name));
    }
    if fresh.is_some() && declared_elsewhere(workspace, &name, &source) {
        return Err(Refusal::Declared(name));
    }
    if !added && !name::is_id_part(&name) {
        return Err(Refusal::NotAnId(name));
    }
    if !added && name::is_inherited(&name) {
        return Err(Refusal::Inherited(name));
    }
    if !name::is_plain_folder(&name) {
        return Err(Refusal::NotAFolder(name));
    }
    let before = known.get(&name).and_then(|entry| entry.get("source"));
    if add.only_new {
        if let Some(before) = before {
            return Err(Refusal::NameTaken {
                same_address: market_source::same_address(before, &source),
                from: described(before),
                name,
            });
        }
        if let Some((listed, from)) = listed_elsewhere(workspace, &name, &source) {
            return Err(Refusal::Listed { name, listed, from });
        }
    }
    let again = before.is_some_and(|before| market_source::same(before, &source));
    let moved = before.filter(|_| !again).map(|before| Moved {
        from: described(before),
        to: described(&source),
        undo: matches!(before["source"].as_str(), Some("github" | "git" | "url"))
            .then(|| shown_file(&declaring, workspace)),
    });
    let place = markets.join(&name);
    let install_location = match &fresh {
        Some(fresh) => {
            // On a file system that folds case the two would share a folder.
            let other = known
                .keys()
                .find(|other| **other != name && other.to_lowercase() == name.to_lowercase());
            if let Some(other) = other {
                return Err(Refusal::NameCollides {
                    other: other.clone(),
                    name,
                });
            }
            // `plugin install --marketplace` does not say it
            // (fixtures/extensions/plugin-install-options-print.json, market-github).
            if !fresh.is_named(&name) && (add.from_link || !add.only_new) {
                fetch
                    .progress
                    .push("Cleaning up old marketplace cache…".into());
            }
            place.display().to_string()
        }
        None => local_place(&source),
    };
    match fresh {
        Some(_) if stop.is_set() => return Err(Refusal::Interrupted),
        Some(fresh) => fresh.take_the_place_of(&place).map_err(refusal)?,
        // The clone the folder takes over from.
        None if moved.is_some() => delete(&place),
        None => {}
    }
    if !(again && local) {
        // The same source, spelled in another way or fetched again, keeps what else is recorded.
        let entry = known.get(&name).filter(|_| again).cloned();
        let mut entry = entry.unwrap_or_else(|| json!({}));
        entry["source"] = source.clone();
        entry["installLocation"] = install_location.into();
        entry["lastUpdated"] = process::iso_time(process::now_ms()).into();
        known.insert(name.clone(), entry);
        write_json(&known_file(&folder), &known).map_err(refusal)?;
    }
    let ignored = declare(&name)?;
    if again && local {
        return Ok(Added::Again {
            name,
            scope,
            ignored,
        });
    }
    Ok(Added::New {
        name,
        progress: fetch.progress,
        scope,
        moved,
        ignored,
    })
}

/// The line that a fetched marketplace is there and is read, for the sources that say it.
fn checked_out(source: &Value) -> impl Iterator<Item = &'static str> {
    let clone = matches!(source["source"].as_str(), Some("github" | "git"));
    clone
        .then_some("Clone complete, validating marketplace…")
        .into_iter()
}

/// The folder the entries of a folder's or a file's marketplace start from: a marketplace file is
/// in a folder of the marketplace's.
fn local_place(source: &Value) -> String {
    let path = Path::new(source["path"].as_str().unwrap_or_default());
    let place = match source["source"] == "file" {
        true => path.parent().and_then(Path::parent).unwrap_or(path),
        false => path,
    };
    place.display().to_string()
}

/// Declares the marketplace `name` in the settings file `file`.
fn declare(
    file: &Path,
    name: &str,
    source: &Value,
) -> Result<Option<(PathBuf, Unloadable)>, Refusal> {
    let unloadable =
        settings::add_marketplace(file, name, source).map_err(|error| match error.kind() {
            io::ErrorKind::InvalidData => Refusal::AddSettings(file.to_owned()),
            _ => refusal(error),
        })?;
    Ok(unloadable.map(|why| (file.to_owned(), why)))
}

/// Whether the user settings declare the marketplace `name` from another source than `source`.
fn declared_elsewhere(workspace: &Path, name: &str, source: &Value) -> bool {
    settings::scope_file(Scope::User, workspace)
        .and_then(|file| settings::member(&file, "extraKnownMarketplaces").ok())
        .and_then(|declared| declared.get(name)?.get("source").cloned())
        .is_some_and(|declared| !market_source::same(&declared, source))
}

/// The marketplace that the settings of `workspace` list from another source than `source` under
/// `name`, or under a name that would share its folder, with that source
/// (fixtures/extensions/plugin-marketplace-edges-print.json, link-*).
pub(super) fn listed_elsewhere(
    workspace: &Path,
    name: &str,
    source: &Value,
) -> Option<(String, String)> {
    let mut listed = Map::new();
    for scope in [Scope::User, Scope::Project, Scope::Local] {
        let file = settings::scope_file(scope, workspace);
        listed.extend(
            file.and_then(|file| settings::member(&file, "extraKnownMarketplaces").ok())
                .unwrap_or_default(),
        );
    }
    let folded = name.to_lowercase();
    let clashes = listed.keys().find(|key| key.to_lowercase() == folded);
    let key = listed.keys().find(|key| *key == name).or(clashes)?;
    let from = listed[key].get("source")?;
    (!market_source::same(from, source)).then(|| (key.clone(), described(from)))
}

/// `file` as a message names it: from `workspace` where it is in it, else with the home folder as
/// `~`.
fn shown_file(file: &Path, workspace: &Path) -> String {
    if let Ok(rest) = file.strip_prefix(workspace) {
        return rest.display().to_string();
    }
    let home = profile::home_dir();
    let rest = home.and_then(|home| file.strip_prefix(home).ok().map(Path::to_owned));
    rest.map_or(file.to_owned(), |rest| Path::new("~").join(rest))
        .display()
        .to_string()
}

/// The source that `source`, a path relative to `workspace` or an address, names, as
/// `known_marketplaces.json` records it. Refused is one that is neither, and a path that is not
/// there or is a file other than a `.json` one.
fn read_source(workspace: &Path, source: &str) -> Result<Value, Refusal> {
    match market_source::form(source) {
        Form::Fetched(record) => return Ok(record),
        Form::NotShorthand => return Err(Refusal::NotShorthand(source.to_owned())),
        Form::Neither => return Err(Refusal::SourceFormat),
        Form::Path => {}
    }
    let home = profile::home_dir().filter(|_| source.starts_with('~'));
    let location = match home {
        Some(home) => home.join(source[1..].trim_start_matches(['/', '\\'])),
        None => workspace.join(source),
    };
    let location = instructions::normalize(&location);
    let kind = match fs::metadata(&location) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(Refusal::NoSuchPath(location));
        }
        Ok(found) if found.is_file() => match location.extension() == Some("json".as_ref()) {
            true => "file",
            false => return Err(Refusal::NotAJsonFile(location)),
        },
        // Any other failure shows when the manifest is read.
        _ => "directory",
    };
    Ok(json!({"source": kind, "path": location.display().to_string()}))
}

/// One added marketplace, as `plugin marketplace list` shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    /// Its source, whose address has no user, password or hidden query value left.
    pub source: Value,
    pub install_location: Value,
}

/// The added marketplaces, in the order of `known_marketplaces.json`, without those at a relative
/// place, which a relative seed folder leaves there
/// (fixtures/extensions/plugin-cache-variables-print.json, seed-relative).
pub fn list() -> Result<Vec<Listed>, Refusal> {
    let known = known_marketplaces(&known_file(&folder()?))?;
    let placed = known.into_iter().filter(|(_, entry)| {
        let place = entry.get("installLocation").and_then(Value::as_str);
        place.is_none_or(|place| Path::new(place).is_absolute())
    });
    let listed = placed.map(|(name, entry)| {
        let mut source = entry.get("source").cloned().unwrap_or_default();
        let url = source.get("url").and_then(Value::as_str).map(masked);
        if let Some(url) = url {
            source["url"] = Value::from(url);
        }
        Listed {
            name,
            source,
            install_location: entry.get("installLocation").cloned().unwrap_or_default(),
        }
    });
    Ok(listed.collect())
}

/// What a refresh came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Updated {
    pub progress: Vec<String>,
    /// The remote cannot be reached and the copy stays in use.
    pub kept: bool,
}

/// Refreshes the marketplace `name`.
pub fn update(name: &str, stop: &Interrupt) -> Result<Updated, Refusal> {
    let folder = folder()?;
    let known = known_marketplaces(&known_file(&folder))?;
    let Some(entry) = known.get(name) else {
        return Err(Refusal::NoSuchMarket {
            name: name.to_owned(),
            known: known.keys().cloned().collect(),
        });
    };
    refresh(&folder, name, entry, true, stop).map_err(|why| match why {
        Refusal::Interrupted => why,
        why => Refusal::Refresh {
            name: name.to_owned(),
            why: Box::new(why),
        },
    })
}

/// How long after a refresh an install does without one, in milliseconds.
const RECENT_MS: u64 = 30_000;

/// Refreshes the marketplace `name` before a plugin is installed from it, unless that was done just
/// now; `None` for one that is not refreshed by itself: a folder or a file, one of a seed folder,
/// one that is not added, and any with `RYUZI_DISABLE_NONESSENTIAL_TRAFFIC`
/// (fixtures/extensions/plugin-install-edges-print.json, refresh-*).
pub fn refresh_first(name: &str, stop: &Interrupt) -> Option<Result<(), Refusal>> {
    let known = known_marketplaces(&known_file(&folder().ok()?)).ok()?;
    let entry = known.get(name)?;
    let left_alone = seeded(entry).is_some() || market_source::is_local(entry.get("source")?);
    if left_alone || is_on("RYUZI_DISABLE_NONESSENTIAL_TRAFFIC") {
        return None;
    }
    let now = process::now_ms();
    let recent = process::iso_time(now.saturating_sub(RECENT_MS))..=process::iso_time(now);
    let last = entry.get("lastUpdated").and_then(Value::as_str);
    if last.is_some_and(|last| recent.contains(&last.to_owned())) {
        return Some(Ok(()));
    }
    Some(update(name, stop).map(|_| ()))
}

/// What refreshing every marketplace came to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AllUpdated {
    pub updated: usize,
    /// The marketplaces of a seed folder, which nothing refreshes.
    pub skipped: usize,
    /// The marketplaces that could not be refreshed.
    pub failed: Vec<String>,
}

/// Refreshes every added marketplace, each without asking first whether it has anything newer;
/// `None` when there is none.
pub fn update_all(stop: &Interrupt) -> Result<Option<AllUpdated>, Refusal> {
    let folder = folder()?;
    let known = known_marketplaces(&known_file(&folder))?;
    if known.is_empty() {
        return Ok(None);
    }
    let mut all = AllUpdated::default();
    for (name, entry) in &known {
        if seeded(entry).is_some() {
            all.skipped += 1;
            continue;
        }
        match refresh(&folder, name, entry, false, stop) {
            Ok(_) => all.updated += 1,
            Err(Refusal::Interrupted) => return Err(Refusal::Interrupted),
            Err(_) => all.failed.push(name.clone()),
        }
    }
    Ok(Some(all))
}

/// The seed folder that the marketplace of the record `entry` is in, if it is in one.
fn seeded(entry: &Value) -> Option<PathBuf> {
    let place = entry.get("installLocation")?.as_str()?;
    seeds::holding(Path::new(place))
}

/// Refreshes the marketplace `name`, whose record is `entry`: a fetched one is fetched again
/// (unless `probe` finds nothing newer), and a folder or a file is read. With no copy there is
/// nothing to ask about or to keep
/// (fixtures/extensions/plugin-marketplace-edges-print.json, update-folder-gone*). A copy that is
/// there stays until the new one is complete; a new checkout takes its place even when it is no
/// marketplace any more.
fn refresh(
    folder: &Path,
    name: &str,
    entry: &Value,
    probe: bool,
    stop: &Interrupt,
) -> Result<Updated, Refusal> {
    if let Some(seed) = seeded(entry) {
        return Err(Refusal::Seeded(seed, name.to_owned()));
    }
    let source = entry.get("source").cloned().unwrap_or_default();
    let mut updated = Updated {
        progress: Vec::new(),
        kept: false,
    };
    if market_source::is_local(&source) {
        let path = PathBuf::from(source["path"].as_str().unwrap_or_default());
        updated.progress.push("Validating local marketplace".into());
        if fs::symlink_metadata(&path).is_err() {
            return Err(Refusal::Gone(path));
        }
        let file = match path.is_dir() {
            true => manifest_path(&path, "marketplace.json"),
            false => path,
        };
        manifest(&file, file.clone())?;
    } else {
        if !name::is_plain_folder(name) {
            return Err(Refusal::NotAFolder(name.to_owned()));
        }
        let markets = folder.join("marketplaces");
        fs::create_dir_all(&markets).map_err(refusal)?;
        let place = markets.join(name);
        let mut fetch = Fetch::new(&markets, stop);
        let there = fs::symlink_metadata(&place).is_ok();
        // The comparator names the clone of a refresh of all as that of an add.
        let fetched = fetch.fetch(&source, probe.then_some(name), probe && there)?;
        if let Fetched::New(fresh) = fetched {
            let clone = checked_out(&source).next();
            if clone.is_some() && there {
                fetch
                    .progress
                    .push("Replacing the existing marketplace clone…".into());
            }
            let checked = fresh_manifest(&fresh);
            if stop.is_set() {
                return Err(Refusal::Interrupted);
            }
            fresh.take_the_place_of(&place).map_err(refusal)?;
            fetch.progress.extend(clone.map(str::to_owned));
            checked.map_err(|why| no_longer(name, &source, why))?;
        } else {
            updated.kept = matches!(fetched, Fetched::Kept);
        }
        updated.progress = fetch.progress;
        if updated.kept {
            return Ok(updated);
        }
    }
    let file = known_file(folder);
    let mut known = known_marketplaces(&file)?;
    if let Some(Value::Object(entry)) = known.get_mut(name) {
        entry.insert(
            "lastUpdated".into(),
            process::iso_time(process::now_ms()).into(),
        );
        write_json(&file, &known).map_err(refusal)?;
    }
    Ok(updated)
}

/// A repository that was a marketplace and is none any more, or not a valid one.
fn no_longer(name: &str, source: &Value, why: Refusal) -> Refusal {
    let from = source["repo"].as_str().map_or_else(
        || masked(source["url"].as_str().unwrap_or_default()),
        str::to_owned,
    );
    Refusal::NoLongerAMarketplace {
        name: name.to_owned(),
        from,
        why: match why {
            Refusal::NoMarketplaceFile(_) => None,
            why => Some(Box::new(why)),
        },
    }
}

/// What `plugin marketplace remove` removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    /// The plugins uninstalled with it.
    pub plugins: Vec<String>,
}

/// Removes the marketplace `name`: its declarations in every settings file of `workspace`, the
/// plugins installed from it, its record and what was fetched of it. With `scope` only the
/// declaration there goes while another settings file still declares it. A folder or a file it was
/// added from stays, and so does a settings file that is not JSON
/// (fixtures/extensions/plugin-marketplace-edges-print.json, remove-broken-*).
pub fn remove(workspace: &Path, name: &str, scope: Option<&str>) -> Result<Removed, Refusal> {
    let scope = scope
        .map(|scope| Scope::parse(scope).ok_or_else(|| Refusal::UnknownScope(scope.to_owned())))
        .transpose()?;
    let folder = folder()?;
    let known = known_marketplaces(&known_file(&folder))?;
    let Some(entry) = known.get(name) else {
        return Err(Refusal::NotAdded(name.to_owned()));
    };
    if let Some(seed) = seeded(entry).filter(|_| scope.is_none()) {
        return Err(Refusal::SeededStays(seed, name.to_owned()));
    }
    let mut files = Vec::new();
    for scope in [Scope::User, Scope::Project, Scope::Local] {
        let file = settings::scope_file(scope, workspace).filter(|file| file.is_file());
        let Some(file) = file else { continue };
        match settings::changeable(&file) {
            Ok(()) => files.push((scope, file)),
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {}
            // Nothing is changed yet.
            Err(error) => return Err(refusal(error)),
        }
    }
    let declares = |file: &Path| {
        settings::member(file, "extraKnownMarketplaces")
            .is_ok_and(|declared| declared.contains_key(name))
    };
    let declaring: Vec<Scope> = files
        .iter()
        .filter(|(_, file)| declares(file))
        .map(|(scope, _)| *scope)
        .collect();
    if let Some(scope) = scope {
        if !declaring.contains(&scope) {
            return Err(Refusal::NotDeclared {
                name: name.to_owned(),
                scope,
            });
        }
    }
    let only = scope.filter(|_| declaring.len() > 1);
    for (_, file) in files
        .iter()
        .filter(|(at, _)| only.is_none_or(|only| only == *at))
    {
        settings::change_member(file, "extraKnownMarketplaces", |declared| {
            take(declared, |key| key == name)
        })
        .map_err(refusal)?;
    }
    if only.is_some() {
        return Ok(Removed {
            plugins: Vec::new(),
        });
    }
    let ending = format!("@{name}");
    let plugins = remove::uninstall_market(&folder, &ending)?;
    for (_, file) in &files {
        settings::change_member(file, "enabledPlugins", |enabled| {
            take(enabled, |key| key.ends_with(&ending))
        })
        .map_err(refusal)?;
    }
    // Another run may have changed the file meanwhile.
    let mut known = known_marketplaces(&known_file(&folder))?;
    if take(&mut known, |key| key == name) {
        write_json(&known_file(&folder), &known).map_err(refusal)?;
    }
    if name::is_plain_folder(name) {
        delete(&folder.join("marketplaces").join(name));
    }
    Ok(Removed { plugins })
}

/// Takes the entries that `goes` names out of `entries`; says whether there was one.
fn take(entries: &mut Map<String, Value>, goes: impl Fn(&str) -> bool) -> bool {
    let before = entries.len();
    entries.retain(|key, _| !goes(key));
    entries.len() != before
}

/// The automatic pass of a run, while it waits or works. Dropping it ends it, with its git, before
/// the run ends: what it was fetching leaves nothing behind.
pub struct AutomaticUpdates {
    stop: Interrupt,
    ending: Option<mpsc::Sender<()>>,
    pass: Option<thread::JoinHandle<()>>,
}

impl Drop for AutomaticUpdates {
    fn drop(&mut self) {
        self.stop.set();
        self.ending.take();
        if let Some(pass) = self.pass.take() {
            let _ = pass.join();
        }
    }
}

/// The longest wait before the automatic pass, so that runs started together do not all ask at
/// once.
const LONGEST_DELAY_MS: u32 = 10 * 60 * 1000;

/// Begins the automatic pass beside a run in `workspace`, after a random time of up to ten minutes;
/// a shorter run ends without it. `None` when plugins do not update by themselves: they do with
/// `FORCE_AUTOUPDATE_PLUGINS`, and else unless `DISABLE_AUTOUPDATER` or
/// `RYUZI_DISABLE_NONESSENTIAL_TRAFFIC` is set (fixtures/extensions/plugin-autoupdate-print.json
/// and plugin-marketplace-edges-print.json, auto-*). In safe mode no plugin is loaded, so none is
/// updated either.
pub fn update_in_background(workspace: &Path) -> Option<AutomaticUpdates> {
    if safe_mode::on() {
        return None;
    }
    let off = is_on("DISABLE_AUTOUPDATER") || is_on("RYUZI_DISABLE_NONESSENTIAL_TRAFFIC");
    if off && !is_on("FORCE_AUTOUPDATE_PLUGINS") {
        return None;
    }
    let workspace = workspace.to_owned();
    let stop = Interrupt::default();
    let (ending, ended) = mpsc::channel::<()>();
    let wanted = stop.clone();
    let pass = thread::spawn(move || {
        if ended.recv_timeout(delay()) == Err(mpsc::RecvTimeoutError::Timeout) {
            update_automatically(&workspace, &wanted);
        }
    });
    Some(AutomaticUpdates {
        stop,
        ending: Some(ending),
        pass: Some(pass),
    })
}

fn delay() -> Duration {
    #[cfg(feature = "testing")]
    if let Some(delay) = std::env::var("RYUZI_TEST_PLUGIN_UPDATE_DELAY_MS")
        .ok()
        .and_then(|delay| delay.parse().ok())
    {
        return Duration::from_millis(delay);
    }
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 4];
    let _ = SystemRandom::new().fill(&mut bytes);
    Duration::from_millis(u64::from(u32::from_le_bytes(bytes) % LONGEST_DELAY_MS))
}

/// Refreshes each marketplace whose record has `autoUpdate`, and then updates the plugins installed
/// from those that could be refreshed. A failure ends only what it is a failure of.
fn update_automatically(workspace: &Path, stop: &Interrupt) {
    let Ok(folder) = folder() else {
        return;
    };
    let Ok(known) = known_marketplaces(&known_file(&folder)) else {
        return;
    };
    for (name, entry) in &known {
        if entry.get("autoUpdate") != Some(&Value::Bool(true)) || stop.is_set() {
            continue;
        }
        if refresh(&folder, name, entry, true, stop).is_ok_and(|refreshed| !refreshed.kept) {
            super::update_installed(&folder, name, workspace);
        }
    }
}
