//! The `plugin` forms: adding a marketplace, with the lines it prints and the words of a refusal
//! (fixtures/extensions/enabled-plugins-and-disable-all-hooks-print.json, case 'marketplace install
//! from the CLI'; plugin-marketplace-add-options-print.json), the other forms for marketplaces
//! (`marketplace`), installing a plugin (`install`) and removing one (`removal`); and
//! `--plugin-dir`, which loads a plugin folder for one launch.

pub mod install;
pub mod marketplace;
pub mod removal;

use std::path::{Path, PathBuf};

use serde_json::json;

use super::{Invocation, UsageError};
use crate::adapters::output::git_ignore;
use crate::adapters::output::plugins::marketplaces::{self, Add, Added, Moved};
use crate::adapters::output::plugins::{self as store, Refusal};
use crate::adapters::output::settings::Unloadable;
use crate::application::retry::Interrupt;
use crate::domain::plugin::market_source::LinkRefusal;
use crate::domain::plugin::name::{self, Unbacked};
use crate::domain::plugin::{self as plugins, Scope};

/// A `plugin marketplace add` invocation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddForm {
    pub source: String,
    /// `--scope` as given: it is checked after the source. Without it the scope is `user`.
    pub scope: Option<String>,
    /// `--sparse`: the folders to check out.
    pub sparse: Vec<String>,
    pub json: bool,
    pub from_link: bool,
    pub resolve_only: bool,
}

/// The `plugin` (or `plugins`) forms: those for marketplaces (`marketplace::parse`), `install`
/// (`install::parse`) and the removal forms (`removal::parse`). Any other form is not implemented
/// yet.
pub fn parse(rest: &[&str]) -> Result<Invocation, UsageError> {
    if let [verb, words @ ..] = rest {
        if let Some(invocation) = removal::parse(verb, words) {
            return Ok(invocation);
        }
    }
    Ok(match rest {
        ["marketplace", verb, words @ ..] => marketplace::parse(verb, words),
        ["install" | "i", words @ ..] => install::parse(words),
        _ => Invocation::Unsupported,
    })
}

/// The `--plugin-dir` folders of a launch given only `--plugin-dir` options, each with a value.
pub fn dirs_only(args: &[&str]) -> Option<Vec<String>> {
    if args.is_empty() || !args.len().is_multiple_of(2) {
        return None;
    }
    args.chunks(2)
        .map(|pair| match pair {
            ["--plugin-dir", dir] if !dir.is_empty() && !dir.starts_with('-') => {
                Some((*dir).to_owned())
            }
            _ => None,
        })
        .collect()
}

/// What a `plugin marketplace` form writes: stdout and, when it refuses, the line for stderr, without
/// its line feed. A refusal exits with status 1.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reply {
    pub stdout: String,
    pub refused: Option<String>,
}

/// Runs `plugin marketplace add` in `workspace` and words its outcome. A local declaration lists
/// the local settings file in the global git ignore file, as a saved local permission does
/// (ADR 0004).
pub fn marketplace_add(
    workspace: &Path,
    form: &AddForm,
    figures: Figures,
    stop: &Interrupt,
) -> Reply {
    if form.resolve_only {
        let refused = |reason: &str| Reply {
            stdout: String::new(),
            refused: Some(format!("{} {reason}", figures.cross)),
        };
        let plain = form.scope.is_none() && form.sparse.is_empty();
        return match (form.from_link, plain) {
            (false, _) => refused("--resolve-only needs --from-link"),
            (true, false) => refused("--resolve-only can't be combined with --sparse or --scope"),
            (true, true) => resolved(store::linked_marketplace(&form.source), figures.cross),
        };
    }
    let add = Add {
        source: &form.source,
        scope: form.scope.as_deref().unwrap_or(Scope::User.name()),
        sparse: &form.sparse,
        from_link: form.from_link,
        only_new: form.from_link,
    };
    let outcome = marketplaces::add(workspace, &add, stop);
    if matches!(
        outcome,
        Ok(Added::New {
            scope: Scope::Local,
            ..
        } | Added::Again {
            scope: Scope::Local,
            ..
        })
    ) {
        let _ = git_ignore::ignore_local_settings();
    }
    add_reply(form, outcome, figures)
}

/// The one line `--resolve-only` prints, or why it could not look.
fn resolved(found: Result<Option<String>, Refusal>, cross: &str) -> Reply {
    match found {
        Ok(existing) => Reply {
            stdout: format!("{}\n", json!({"existing": existing})),
            refused: None,
        },
        Err(refusal) => {
            let what = match refusal {
                Refusal::Link(_) => "look up the marketplace",
                _ => "read the added marketplaces",
            };
            Reply {
                stdout: String::new(),
                refused: Some(format!("{cross} Failed to {what}: {}", reason(&refusal))),
            }
        }
    }
}

/// The lines for what an add did. `--json` ends stdout with one result line in place of the
/// progress lines and their warning, and an install link's add with one that names it.
fn add_reply(form: &AddForm, outcome: Result<Added, Refusal>, figures: Figures) -> Reply {
    let answered = |stdout| Reply {
        stdout,
        refused: None,
    };
    let succeeded = |name: &str, message: &str| {
        let line = json!({
            "command": "marketplace-add",
            "outcome": "ok",
            "marketplace": name,
            "message": message,
        });
        format!("{line}\n")
    };
    let warning = |ignored: Option<(PathBuf, Unloadable)>| {
        ignored.map_or_else(String::new, |(file, why)| {
            settings_ignored(&file, &why, figures.warning)
        })
    };
    match outcome {
        Ok(Added::New {
            name,
            progress,
            scope,
            moved,
            ignored,
        }) => {
            let moved = moved.map_or_else(String::new, |moved| marketplace_moved(&name, &moved));
            let progress: String = progress.iter().map(|line| format!("{line}\n")).collect();
            let link = match form.from_link {
                true => format!("{}\n", json!({"name": name, "added": true})),
                false => String::new(),
            };
            answered(match form.json {
                true => {
                    let mut message = progress + &added_summary(&name, scope);
                    for line in moved.lines() {
                        message = message + "\n" + line.trim_start();
                    }
                    link + &succeeded(&name, &message)
                }
                false if form.from_link => link + &warning(ignored),
                false => {
                    marketplace_added(&progress, &name, scope, figures.tick)
                        + &moved
                        + &warning(ignored)
                }
            })
        }
        Ok(Added::Again {
            name,
            scope,
            ignored,
        }) => answered(match form.json {
            true => succeeded(&name, &known_summary(&name, scope)),
            false => marketplace_known(&name, scope, figures.tick) + &warning(ignored),
        }),
        Ok(Added::Linked(name)) => {
            let mut stdout = format!("{}\n", json!({"name": name, "added": false}));
            if form.json {
                let message = format!("Marketplace '{name}' is already added; nothing changed");
                stdout += &succeeded(&name, &message);
            }
            answered(stdout)
        }
        Err(refusal) => add_failed(form, &refusal, figures.cross),
    }
}

/// What an add that changed no declaration writes. A source that cannot be read and an unknown
/// scope are refused before the progress line, and an unknown scope writes no result line.
fn add_failed(form: &AddForm, refusal: &Refusal, cross: &str) -> Reply {
    let (progress, line) = add_refused(refusal, cross);
    let unread = unread(refusal);
    let line = match unread {
        true => format!("{cross} {}", reason(refusal)),
        false => line,
    };
    let stdout = match refusal {
        Refusal::UnknownScope(_) => String::new(),
        _ if form.json => {
            let result = json!({
                "command": "marketplace-add",
                "outcome": "failed",
                "message": reason(refusal),
                "failureCode": failure_code(refusal),
            });
            format!("{result}\n")
        }
        _ if unread || form.from_link => String::new(),
        _ => progress,
    };
    // An install link's caller learns which marketplace has the name
    // (plugin-marketplace-edges-print.json, link-*).
    let refused = match refusal {
        Refusal::NameTaken {
            name, same_address, ..
        } => match same_address {
            true => Some(json!({"kind": "same_address", "name": name})),
            false => Some(json!({"kind": "name_taken", "name": name})),
        },
        Refusal::NameCollides { name, other } => {
            Some(json!({"kind": "name_taken", "name": other, "requested": name}))
        }
        Refusal::Declared(name) | Refusal::Listed { listed: name, .. } => {
            Some(json!({"kind": "declared", "name": name}))
        }
        _ => None,
    };
    let stdout = match refused.filter(|_| form.from_link) {
        Some(refused) => format!("{}\n{stdout}", json!({"refused": refused})),
        None => stdout,
    };
    Reply {
        stdout,
        refused: Some(line),
    }
}

/// Whether an add was refused before its source was looked at.
fn unread(refusal: &Refusal) -> bool {
    matches!(
        refusal,
        Refusal::SourceFormat
            | Refusal::NotShorthand(_)
            | Refusal::NotSparse(_)
            | Refusal::NoSuchPath(_)
            | Refusal::NotAJsonFile(_)
            | Refusal::UnknownScope(_)
    )
}

/// The result line's code for a refusal (plugin-marketplace-add-options-print.json).
fn failure_code(refusal: &Refusal) -> &'static str {
    match refusal {
        Refusal::SourceFormat
        | Refusal::NotShorthand(_)
        | Refusal::NotSparse(_)
        | Refusal::NoSuchPath(_)
        | Refusal::NotAJsonFile(_)
        | Refusal::Address(_)
        | Refusal::Link(_) => "invalid_source",
        Refusal::Fetch {
            code: Some(code), ..
        } => code,
        Refusal::Refresh { why, .. } => failure_code(why),
        Refusal::NoSuchMarket { .. } | Refusal::NotAdded(_) => "not_configured",
        Refusal::NameTaken { .. } | Refusal::NameCollides { .. } => "name_taken",
        Refusal::Declared(_) | Refusal::Listed { .. } => "declared",
        Refusal::NoLongerAMarketplace { why, .. } => match why {
            Some(_) => "manifest_invalid",
            None => "manifest_missing",
        },
        Refusal::NoMarketplaceFile(_) => "manifest_missing",
        Refusal::MarketplaceJson { .. } | Refusal::MarketplaceSchema { .. } => "manifest_invalid",
        Refusal::Marketplaces(_) | Refusal::MarketplacesShape(_) | Refusal::AddSettings(_) => {
            "error_validation"
        }
        _ => "error_unknown",
    }
}

fn added_summary(name: &str, scope: Scope) -> String {
    format!(
        "Successfully added marketplace: {name} (declared in {} settings)",
        scope.name()
    )
}

fn known_summary(name: &str, scope: Scope) -> String {
    format!(
        "Marketplace '{name}' already on disk — declared in {} settings",
        scope.name()
    )
}

/// What `plugin marketplace add` prints once the marketplace `name` is added, with the lines
/// `progress` of its fetch. The progress text and what follows are written to a pipe as one line.
pub fn marketplace_added(progress: &str, name: &str, scope: Scope, tick: &str) -> String {
    let added = added_summary(name, scope);
    format!("Adding marketplace…{progress}{tick} {added}\n")
}

/// What `plugin marketplace add` prints for a marketplace `name` it already added (evidence
/// 2d8470be-a9e6-41ba-8299-52f8784963d2, batch B: b17).
pub fn marketplace_known(name: &str, scope: Scope, tick: &str) -> String {
    format!("Adding marketplace…{tick} {}\n", known_summary(name, scope))
}

/// The lines `plugin marketplace add` adds when a marketplace of this `name` came from another
/// source before (evidence 658ce079-33e2-4c9d-bda6-35eca8539af4, c54;
/// fixtures/extensions/plugin-marketplace-git-sources-print.json, move-*).
pub fn marketplace_moved(name: &str, moved: &Moved) -> String {
    let Moved { from, to, undo } = moved;
    let what = match from == to {
        true => "from a different source and now points at the new one".to_owned(),
        false => format!("from {from} and now points at {to}"),
    };
    let first = match undo {
        Some(file) => format!("remove '{name}' from extraKnownMarketplaces in {file}, then "),
        None => String::new(),
    };
    format!(
        "  Marketplace '{name}' was already added {what}.\n  Plugins already installed from it now \
         update from the new source. To undo, {first}add the previous source again.\n"
    )
}

/// The line a `plugin` form adds when the settings `file` it changed does not load, and `why`
/// (batch B: b11; c44, c45, c48, c50, d12, d18).
pub fn settings_ignored(file: &Path, why: &Unloadable, warning: &str) -> String {
    let why = match why {
        Unloadable::NotObject => "it is not a JSON object".to_owned(),
        Unloadable::Invalid { first, others: 0 } => format!("its \"{first}\" is not valid"),
        Unloadable::Invalid { first, others: 1 } => {
            format!("its \"{first}\" and 1 other value are not valid")
        }
        Unloadable::Invalid { first, others } => {
            format!("its \"{first}\" and {others} other values are not valid")
        }
    };
    format!(
        "{warning} {} does not load ({why}), so Ryuzi ignores the whole file, including anything \
         this command wrote there. Fix the file, then run this command again if its change is \
         missing. If a newer Ryuzi wrote the file, update Ryuzi instead.\n",
        file.display()
    )
}

/// What `plugin marketplace add` writes when it changes nothing: the progress line on stdout, and
/// on stderr the reason, without its line feed.
pub fn add_refused(refusal: &Refusal, cross: &str) -> (String, String) {
    let reason = reason(refusal);
    (
        "Adding marketplace…\n".into(),
        format!("{cross} Failed to add marketplace: {reason}"),
    )
}

/// What a plugin id's parts may be, as the refusals say it.
const ID_RULE: &str = "Each part of a plugin id (plugin@marketplace) may use only the letters a-z \
                       and A-Z, digits, \".\", \"_\" and \"-\", and must start with a letter or \
                       digit.";

/// Where a marketplace's name comes from, as two refusals say it.
const NAME_SOURCE: &str = "The name is set by \"name\" in the marketplace's marketplace.json; ask \
                           its maintainer to change it.";

/// The comparator's words for a refusal (evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, batch B:
/// b08, b09, b12, b14, b15, b16; evidence 658ce079-33e2-4c9d-bda6-35eca8539af4, groups c and d;
/// evidence 23f61f70-2f68-4074-b55f-cbc682e4957f: e32, f08),
/// with Ryuzi's name for its own (ADR 0001, ADR 0003, ADR 0005) and neutral words for the vendor's
/// hosted account (as ADR 0022 does). The words naming the vendor's own marketplaces are the
/// comparator's. The words for an entry Ryuzi does not fetch and for a failing file system are
/// Ryuzi's.
pub(in crate::adapters::input) fn reason(refusal: &Refusal) -> String {
    match refusal {
        Refusal::Marketplaces(detail) => {
            format!("Failed to load marketplace configuration: JSON Parse error: {detail}")
        }
        Refusal::MarketplacesShape(kind) => format!(
            "Marketplace configuration file is corrupted: : Invalid input: expected record, \
             received {kind}"
        ),
        Refusal::NoMarketplaceFile(file) => {
            format!("Marketplace file not found at {}", file.display())
        }
        Refusal::MarketplaceJson { file, detail } => format!(
            "Failed to parse marketplace file at {0}: Invalid JSON in {0}: JSON Parse error: \
             {detail}",
            file.display()
        ),
        Refusal::MarketplaceSchema { file, issues } => format!(
            "Failed to parse marketplace file at {0}: Invalid schema: {0} {1}",
            file.display(),
            issues.join(", ")
        ),
        Refusal::Official(market) => format!(
            "The name '{market}' is reserved for official Anthropic marketplaces and can only be \
             used with GitHub sources from the 'anthropics' organization."
        ),
        Refusal::NotAnId(market) => format!(
            "Cannot add marketplace \"{}\": Ryuzi cannot install plugins from a marketplace with \
             this name. {ID_RULE} {NAME_SOURCE}",
            quoted(market)
        ),
        Refusal::Inherited(market) => format!(
            "Cannot add marketplace \"{}\": Ryuzi reserves this name and cannot register a \
             marketplace under it. {NAME_SOURCE}",
            quoted(market)
        ),
        Refusal::NotAFolder(market) => format!(
            "Marketplace name {} is not a plain directory name; refusing to cache it",
            serde_json::Value::from(market.as_str())
        ),
        Refusal::Unbacked { kind, skills } => unbacked(kind, skills, "installed"),
        Refusal::NotFound { plugin, market } => {
            let advice = match name::is_typable(market) {
                true => format!("try `ryuzi plugin marketplace update {market}`"),
                false => "update it from /plugin > Marketplaces".to_owned(),
            };
            format!(
                "Plugin \"{plugin}\" not found in marketplace \"{market}\". Your local copy may be \
                 out of date — {advice}."
            )
        }
        Refusal::NotFoundAnywhere(plugin) => {
            format!("Plugin \"{plugin}\" not found in any configured marketplace.")
        }
        Refusal::EntryInvalid(words) => {
            format!("This plugin's marketplace entry is invalid: {words}")
        }
        Refusal::EntryOutside(key) => format!(
            "Cannot install {key}: its marketplace entry path does not stay inside the \
             marketplace directory (an absolute, climbing, network-shaped, backslash-containing \
             or link-traversing entry, an entry of a fetched marketplace that resolves or opens \
             outside its tree — or a relative entry in a url-catalog marketplace, which has no \
             local directory)"
        ),
        Refusal::EntryElsewhere(key) => format!(
            "Cannot install {key}: its marketplace entry is a package or a repository, and Ryuzi \
             installs only plugins from a folder of the marketplace"
        ),
        Refusal::PluginNotAnId(key) => format!(
            "Plugin \"{key}\" cannot be installed, because its id is invalid: {ID_RULE} Here the \
             plugin's name does not; the marketplace's maintainer can rename it."
        ),
        Refusal::SourceMissing(root) => {
            format!("Source path does not exist: {}", root.display())
        }
        Refusal::SourceNotFolder(root) => {
            format!("ENOTDIR: not a directory, scandir '{}'", root.display())
        }
        Refusal::Settings(file) => format!(
            "Failed to update settings: Invalid JSON syntax in settings file at {}",
            file.display()
        ),
        Refusal::AddSettings(file) => {
            format!("Invalid JSON syntax in settings file at {}", file.display())
        }
        Refusal::SourceFormat => {
            "Invalid marketplace source format. Try: owner/repo, https://..., or ./path".into()
        }
        Refusal::NoSuchPath(path) => format!("Path does not exist: {}", path.display()),
        Refusal::NotAJsonFile(path) => format!(
            "File path must point to a .json file (marketplace.json), but got: {}",
            path.display()
        ),
        Refusal::UnknownScope(scope) => {
            format!("Unknown scope '{scope}'. Use one of: user, project, local")
        }
        Refusal::Link(why) => format!(
            "Invalid marketplace in deep link: {}",
            match why {
                LinkRefusal::Long(length) => {
                    return format!("Deep link marketplace exceeds 256 characters (got {length})");
                }
                LinkRefusal::Encoded => "percent-encoded characters are not allowed in the source",
                LinkRefusal::NotAnAddress => {
                    "expected a GitHub \"owner/repo\", an https:// URL, or a git SSH URL like \
                     git@host:owner/repo.git"
                }
                LinkRefusal::Segments => {
                    "\".\", \"..\" and empty path segments are not allowed"
                }
                LinkRefusal::Ref => {
                    "the git ref after \"#\" or \"@\" may only contain letters, digits, \".\", \
                     \"_\", \"-\" and \"/\""
                }
            }
        ),
        Refusal::Address(words) | Refusal::Fetch { words, .. } => words.clone(),
        Refusal::Command(trouble) => trouble.words.clone(),
        Refusal::Interrupted => "Interrupted".to_owned(),
        Refusal::NotSparse(kind) => {
            format!("--sparse works only with github and git marketplace sources (got: {kind})")
        }
        Refusal::NotShorthand(source) => format!(
            "'{}' is not a valid GitHub owner/repo shorthand. For a git repo, use the full \
             https:// clone URL from your host (typically ending in .git — some hosts like Azure \
             DevOps omit it). For a hosted marketplace.json, use its https:// URL. For a local \
             path, use ./ or an absolute path.",
            plugins::printable(source)
        ),
        Refusal::Declared(market) => format!(
            "Cannot add marketplace \"{market}\": its source doesn't match its \
             extraKnownMarketplaces entry in user or managed settings; add it from the source that \
             entry lists, or change the entry."
        ),
        Refusal::Listed { name, listed, from } if name == listed => format!(
            "Cannot add marketplace \"{name}\" from this source: your settings list \"{listed}\" \
             under extraKnownMarketplaces with another source ({from}). Add it from that source, \
             or change that entry if it is wrong."
        ),
        Refusal::Listed { name, listed, from } => format!(
            "Cannot add marketplace \"{name}\" from this source: your settings list \"{listed}\" \
             under extraKnownMarketplaces with another source ({from}), and the two names would \
             clash in the marketplaces folder, so it can't be added while that entry is listed."
        ),
        Refusal::NameTaken { name, from, .. } => format!(
            "Marketplace \"{name}\" is already added from a different source ({from}). To use this \
             source instead, remove that marketplace first with /plugin marketplace remove {name}."
        ),
        Refusal::NameCollides { name, other } => format!(
            "Marketplace name \"{name}\" collides with the registered marketplace \"{other}\": the \
             two names fold onto one marketplaces/ entry (the same key up to letter case and \
             filesystem-ignorable characters, or the same directory on this filesystem); refusing \
             to publish over it. Remove that marketplace first (ryuzi plugin marketplace remove), \
             or ask the author to rename."
        ),
        Refusal::NoSuchMarket { name, known } => format!(
            "Marketplace '{}' not found. Available marketplaces: {}",
            plugins::printable(name),
            known.join(", ")
        ),
        Refusal::Refresh { name, why } => {
            format!("Failed to refresh marketplace '{name}': {}", reason(why))
        }
        Refusal::Seeded(seed, name) => format!(
            "Marketplace '{name}' is seed-managed ({}) and its content is controlled by the seed \
             image. To update: ask your admin to update the seed.",
            seed.display()
        ),
        Refusal::SeededStays(seed, name) => format!(
            "Marketplace '{name}' is registered from the read-only seed directory ({}) and will \
             be re-registered on next startup. To stop using its plugins: ryuzi plugin disable \
             <plugin>@{name}",
            seed.display()
        ),
        Refusal::NotRefreshable => "Unsupported marketplace source type for refresh".to_owned(),
        Refusal::Gone(path) => format!(
            "ENOENT: no such file or directory, open '{}'",
            path.display()
        ),
        Refusal::NoLongerAMarketplace { name, from, why } => {
            let remove = match name::is_typable(name) {
                true => {
                    format!("with: ryuzi plugin marketplace remove {name}")
                }
                false => "from /plugin or by editing known_marketplaces.json.".to_owned(),
            };
            let details = why.as_deref().map_or_else(String::new, |why| {
                let why = match why {
                    Refusal::MarketplaceSchema { file, issues } => {
                        format!("Invalid schema: {} {}", file.display(), issues.join(", "))
                    }
                    Refusal::MarketplaceJson { file, detail } => format!(
                        "Invalid JSON in {}: JSON Parse error: {detail}",
                        file.display()
                    ),
                    why => reason(why),
                };
                format!(
                    "\n\nDetails: the repository does have a marketplace.json, but it isn't a \
                     valid marketplace file: {why}"
                )
            });
            format!(
                "The marketplace.json file is no longer present in this repository.\n\nThis \
                 marketplace may have been deprecated or moved to a new location.\nSource: \
                 {}\n\nYou can remove this marketplace {remove}{details}",
                marketplace::address(from)
            )
        }
        Refusal::NotAdded(name) => {
            format!("Marketplace '{}' not found", plugins::printable(name))
        }
        Refusal::NotDeclared { name, scope } => format!(
            "Marketplace '{name}' is not declared in {} settings. Omit --scope to remove it from \
             all scopes.",
            scope.name()
        ),
        Refusal::Io(message) => message.clone(),
    }
}

/// Why a plugin without a marketplace cannot be `done`, "installed" or "uninstalled"
/// (fixtures/extensions/plugin-uninstall-print.json for the second).
fn unbacked(kind: &Unbacked, skills: &str, done: &str) -> String {
    match kind {
        Unbacked::Inline => format!(
            "This plugin is loaded via --plugin-dir for this session with no marketplace backing — \
             it cannot be {done}. Drop the --plugin-dir flag to stop loading it, or `ryuzi plugin \
             disable` to turn it off."
        ),
        Unbacked::SkillsDir => format!(
            "This plugin is loaded from {skills} with no marketplace backing — it cannot be \
             {done}. Delete the directory to remove it; `ryuzi plugin disable` to turn it off; \
             edits there take effect after /reload-plugins."
        ),
        Unbacked::Synced => format!(
            "This plugin is synced from your hosted account with no marketplace backing — it \
             cannot be {done} here. Manage it in your hosted account, or `ryuzi plugin disable` to \
             turn it off on this machine."
        ),
    }
}

/// A marketplace's name as a refusal quotes it, and a version as a repeated install shows it:
/// shown as a plugin's failure is, cut at 64 UTF-16 units, with typographic quotes for its own
/// (d07, d08, d09).
fn quoted(name: &str) -> String {
    plugins::shown(name, 64)
        .replace('"', "\u{201D}")
        .replace(['\'', '\u{2BB}', '\u{2BC}'], "\u{2019}")
}

/// The figures the comparator prints in these forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Figures {
    pub tick: &'static str,
    pub cross: &'static str,
    pub warning: &'static str,
}

/// The figures for a terminal the comparator counts as able to show Unicode, from the variables
/// `var` reads, and for any other (a static reading of its figures; the tick measured both ways:
/// ✔ with WT_SESSION, √ without; the cross and the warning measured without).
pub fn figures(var: impl Fn(&str) -> Option<String>) -> Figures {
    let is = |name: &str, values: &[&str]| var(name).is_some_and(|value| values.contains(&&*value));
    let unicode = var("WT_SESSION").is_some()
        || var("TERMINUS_SUBLIME").is_some()
        || is("ConEmuTask", &["{cmd::Cmder}"])
        || is("TERM_PROGRAM", &["Terminus-Sublime", "vscode"])
        || is(
            "TERM",
            &[
                "xterm-256color",
                "alacritty",
                "rxvt-unicode",
                "rxvt-unicode-256color",
            ],
        )
        || is("TERMINAL_EMULATOR", &["JetBrains-JediTerm"]);
    match unicode {
        true => Figures {
            tick: "✔",
            cross: "✘",
            warning: "⚠",
        },
        false => Figures {
            tick: "√",
            cross: "×",
            warning: "‼",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_measured_forms_parse() {
        let parse = |rest: &[&str]| parse(rest).ok().expect("a form");
        let add = |rest: &[&str]| match parse(&[&["marketplace", "add"], rest].concat()) {
            Invocation::Marketplace(marketplace::Form::Add(form)) => form,
            _ => panic!("no add: {rest:?}"),
        };
        assert_eq!(add(&["./c10-market"]).source, "./c10-market");
        let form = add(&["--json", "./m", "--scope", "local"]);
        assert!(form.json && form.source == "./m" && form.scope.as_deref() == Some("local"));
        // The comparator takes the first source and leaves the others out.
        assert_eq!(add(&["./a", "./b"]).source, "./a");
        assert_eq!(add(&["./a", "--sparse", "x"]).sparse, ["x"]);
        for verb in ["install", "i"] {
            assert!(matches!(
                parse(&[verb, "p@m", "--scope", "local"]),
                Invocation::PluginInstall(_)
            ));
        }
        for rest in [
            &["update", "p@m"][..],
            &["uninstall", "p@m", "--help"],
            &["marketplace"],
            &["marketplace", "browse"],
            &["marketplace", "list", "--help"],
        ] {
            assert!(matches!(parse(rest), Invocation::Unsupported), "{rest:?}");
        }
        assert!(matches!(
            parse(&["rm", "p@m", "-slocal", "-y"]),
            Invocation::PluginRemoval(removal::Removal::Uninstall {
                scope: Scope::Local,
                yes: true,
                json: false,
                ..
            })
        ));
    }

    #[test]
    fn only_plugin_dir_pairs_are_a_plugin_launch() {
        assert_eq!(
            dirs_only(&["--plugin-dir", "./a", "--plugin-dir", "b"]),
            Some(vec!["./a".to_owned(), "b".to_owned()])
        );
        assert_eq!(dirs_only(&["--plugin-dir"]), None);
        assert_eq!(dirs_only(&["--plugin-dir", "--model"]), None);
        assert_eq!(dirs_only(&["--plugin-dir", "a", "--model", "m"]), None);
        assert_eq!(dirs_only(&[]), None);
    }

    #[test]
    fn the_figures_follow_the_terminal() {
        let none = |_: &str| None;
        assert_eq!(
            figures(none),
            Figures {
                tick: "√",
                cross: "×",
                warning: "‼"
            }
        );
        let windows_terminal = |name: &str| (name == "WT_SESSION").then(|| "x".to_owned());
        assert_eq!(figures(windows_terminal).tick, "✔");
        let vscode = |name: &str| (name == "TERM_PROGRAM").then(|| "vscode".to_owned());
        assert_eq!(figures(vscode).cross, "✘");
        let dumb = |name: &str| (name == "TERM").then(|| "dumb".to_owned());
        assert_eq!(figures(dumb).tick, "√");
    }

    /// Groups c and d of evidence 658ce079-33e2-4c9d-bda6-35eca8539af4, with Ryuzi's names.
    #[test]
    fn the_measured_refusals_have_the_comparators_words() {
        let file = Path::new("ws").join("marketplace.json");
        let shown = file.display();
        let add = |refusal: Refusal| add_refused(&refusal, "×").1;
        assert_eq!(
            add(Refusal::MarketplaceSchema {
                file: file.clone(),
                issues: vec!["name: a".into(), "name: b".into()],
            }),
            format!(
                "× Failed to add marketplace: Failed to parse marketplace file at {shown}: Invalid \
                 schema: {shown} name: a, name: b"
            )
        );
        assert_eq!(
            add(Refusal::MarketplaceJson {
                file: file.clone(),
                detail: "Property name must be a string literal".into(),
            }),
            format!(
                "× Failed to add marketplace: Failed to parse marketplace file at {shown}: Invalid \
                 JSON in {shown}: JSON Parse error: Property name must be a string literal"
            )
        );
        assert_eq!(
            add(Refusal::MarketplacesShape("array")),
            "× Failed to add marketplace: Marketplace configuration file is corrupted: : Invalid \
             input: expected record, received array"
        );
        assert_eq!(
            add(Refusal::NotAFolder("abc.".into())),
            "× Failed to add marketplace: Marketplace name \"abc.\" is not a plain directory \
             name; refusing to cache it"
        );
        assert_eq!(
            add(Refusal::NotAnId("a'b\"c".into())),
            format!(
                "× Failed to add marketplace: Cannot add marketplace \"a\u{2019}b\u{201D}c\": Ryuzi \
                 cannot install plugins from a marketplace with this name. {ID_RULE} \
                 {NAME_SOURCE}"
            )
        );
        let long = format!("a!{}", "b".repeat(70));
        let cut = format!("a!{}\u{2026}", "b".repeat(62));
        assert!(add(Refusal::NotAnId(long)).contains(&format!("\"{cut}\":")));
        assert_eq!(
            add(Refusal::Inherited("constructor".into())),
            format!(
                "× Failed to add marketplace: Cannot add marketplace \"constructor\": Ryuzi \
                 reserves this name and cannot register a marketplace under it. {NAME_SOURCE}"
            )
        );
        let install = |refusal: Refusal| reason(&refusal);
        let not_found = |market: &str| Refusal::NotFound {
            plugin: "c10-plugin".into(),
            market: market.into(),
        };
        assert_eq!(
            install(not_found("my market")),
            "Plugin \"c10-plugin\" not found in marketplace \"my market\". Your local copy may be \
             out of date — update it from /plugin > Marketplaces."
        );
        assert!(install(not_found("a..b")).ends_with("try `ryuzi plugin marketplace update a..b`."));
        assert_eq!(
            install(Refusal::NotFoundAnywhere("nope".into())),
            "Plugin \"nope\" not found in any configured marketplace."
        );
        let unbacked = |kind| Refusal::Unbacked {
            kind,
            skills: "~\\profile\\skills/".into(),
        };
        assert_eq!(
            install(unbacked(Unbacked::Inline)),
            "This plugin is loaded via --plugin-dir for this session with no marketplace backing — \
             it cannot be installed. Drop the --plugin-dir flag to stop loading it, or `ryuzi \
             plugin disable` to turn it off."
        );
        assert!(install(unbacked(Unbacked::SkillsDir)).contains(
            "This plugin is loaded from ~\\profile\\skills/ with no marketplace backing"
        ));
        assert_eq!(
            install(Refusal::EntryInvalid("source: Invalid input".into())),
            "This plugin's marketplace entry is invalid: source: Invalid input"
        );
        assert_eq!(
            install(Refusal::PluginNotAnId("pl\u{FC}gin@m".into())),
            format!(
                "Plugin \"pl\u{FC}gin@m\" cannot be installed, because its id is invalid: {ID_RULE} \
                 Here the plugin's name does not; the marketplace's maintainer can rename it."
            )
        );
        let moved = Moved {
            from: "dir:D:\\a".into(),
            to: "dir:D:\\b".into(),
            undo: None,
        };
        assert_eq!(
            marketplace_moved("m", &moved),
            "  Marketplace 'm' was already added from dir:D:\\a and now points at dir:D:\\b.\n  \
             Plugins already installed from it now update from the new source. To undo, add the \
             previous source again.\n"
        );
        let file = Path::new("settings.json");
        let ignored = |why| settings_ignored(file, &why, "‼");
        assert!(ignored(Unloadable::NotObject).contains("(it is not a JSON object)"));
        assert!(ignored(Unloadable::Invalid {
            first: "enabledPlugins.0".into(),
            others: 1
        })
        .contains("(its \"enabledPlugins.0\" and 1 other value are not valid)"));
        assert!(ignored(Unloadable::Invalid {
            first: "enabledPlugins".into(),
            others: 0
        })
        .contains("(its \"enabledPlugins\" is not valid), so Ryuzi ignores"));
    }

    /// Evidence 23f61f70-2f68-4074-b55f-cbc682e4957f (e32, f08) and
    /// 1f29efce-6959-4b90-8109-ce8517823f23 (g01, g02), with Ryuzi's names.
    #[test]
    fn an_unreadable_entry_folder_has_the_copys_words() {
        let root = Path::new("ws")
            .join("c10-market")
            .join("plugins")
            .join("nope");
        let shown = root.display();
        assert_eq!(
            reason(&Refusal::SourceMissing(root.clone())),
            format!("Source path does not exist: {shown}")
        );
        assert_eq!(
            reason(&Refusal::SourceNotFolder(root.clone())),
            format!("ENOTDIR: not a directory, scandir '{shown}'")
        );
    }

    /// Batch B of evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, with Ryuzi's names.
    #[test]
    fn a_refusal_names_its_reason() {
        assert_eq!(
            reason(&Refusal::Marketplaces("Expected '}'".into())),
            "Failed to load marketplace configuration: JSON Parse error: Expected '}'"
        );
        let not_found = Refusal::NotFound {
            plugin: "nope".into(),
            market: "c10-market".into(),
        };
        assert_eq!(
            reason(&not_found),
            "Plugin \"nope\" not found in marketplace \"c10-market\". Your local copy may be out \
             of date — try `ryuzi plugin marketplace update c10-market`."
        );
        let file = Path::new("ws").join("nothing");
        assert_eq!(
            add_refused(&Refusal::NoMarketplaceFile(file.clone()), "×"),
            (
                "Adding marketplace…\n".to_owned(),
                format!(
                    "× Failed to add marketplace: Marketplace file not found at {}",
                    file.display()
                )
            )
        );
        assert_eq!(
            marketplace_known("c10-market", Scope::User, "√"),
            "Adding marketplace…√ Marketplace 'c10-market' already on disk — declared in user \
             settings\n"
        );
    }
}
