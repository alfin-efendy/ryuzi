//! `plugin uninstall`, `plugin prune` and `plugin restore-set-aside`: their options and the words
//! they print (fixtures/extensions/plugin-uninstall-print.json, plugin-prune-print.json,
//! plugin-prune-question-120x40.json and plugin-restore-set-aside-print.json), with Ryuzi's names
//! for the comparator's.

use std::fmt::Display;
use std::io::{self, BufRead, IsTerminal};
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value};

use super::super::{answer, answer_with, refuse, suggest, Invocation, UsageError};
use super::{reason, unbacked, Figures};
use crate::adapters::output::plugins::remove::{self, Failed, Uninstalled};
use crate::adapters::output::plugins::Refusal;
use crate::adapters::output::process;
use crate::domain::plugin::remove::{name, Newer, Unused, Wrong};
use crate::domain::plugin::{printable, Scope};

/// One of the three forms, as parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Removal {
    Uninstall {
        plugin: String,
        scope: Scope,
        keep_data: bool,
        prune: bool,
        yes: bool,
        json: bool,
    },
    Prune {
        scope: Scope,
        dry_run: bool,
        yes: bool,
    },
    RestoreSetAside {
        plugin: String,
        discard: bool,
    },
}

const UNINSTALL_OPTIONS: [&str; 5] = ["--scope", "--keep-data", "--prune", "--yes", "--json"];
const PRUNE_OPTIONS: [&str; 3] = ["--scope", "--dry-run", "--yes"];
const RESTORE_OPTIONS: [&str; 1] = ["--discard"];

/// The options that take a value, as the message for a missing one names them.
const VALUED: [(&str, &str); 3] = [
    ("--scope", "-s, --scope <scope>"),
    ("--accept-command", "--accept-command <sha256>"),
    ("--marketplace", "--marketplace <source>"),
];

/// The words after the verb: the operands, the flags that are there, and the values of the other
/// options.
#[derive(Default)]
pub(super) struct Words {
    pub(super) operands: Vec<String>,
    flags: Vec<&'static str>,
    values: Vec<(&'static str, String)>,
}

impl Words {
    pub(super) fn has(&self, flag: &str) -> bool {
        self.flags.contains(&flag)
    }

    /// The last value that `option` is given.
    pub(super) fn value(&self, option: &str) -> Option<String> {
        let mut values = self.values.iter().rev();
        let (_, value) = values.find(|(given, _)| *given == option)?;
        Some(value.clone())
    }
}

/// The words after the verb of the form that lists `options`, or what the launch answers instead.
pub(super) fn words(options: &[&'static str], rest: &[&str]) -> Result<Words, Box<Invocation>> {
    let mut found = Words::default();
    let valued = |option: &str| {
        let mut valued = VALUED.iter().filter(|(name, _)| options.contains(name));
        valued.find(|(name, _)| *name == option).copied()
    };
    let scoped = options.contains(&"--scope");
    let confirmed = options.contains(&"--yes");
    let installs = options.contains(&"--marketplace");
    let mut rest = rest.iter().map(|&word| word.to_owned());
    let mut joined = None;
    let mut operands_only = false;
    while let Some(word) = joined.take().or_else(|| rest.next()) {
        if operands_only || !word.starts_with('-') || word == "-" {
            found.operands.push(word);
            continue;
        }
        let long = if word == "-s" { "--scope" } else { &word };
        if let Some((option, named)) = valued(long) {
            match rest.next() {
                Some(value) => found.values.push((option, value)),
                None => return Err(refused(&UsageError::MissingValue(named))),
            }
            continue;
        }
        let attached = word
            .split_once('=')
            .and_then(|(name, value)| Some((valued(name)?.0, value)));
        if let Some((option, value)) = attached {
            found.values.push((option, value.to_owned()));
            continue;
        }
        match word.as_str() {
            "--" => operands_only = true,
            // The help, the hosted account's option and the values an install sets are not answered
            // yet.
            "-h" | "--help" | "--cowork" => return Err(Box::new(Invocation::Unsupported)),
            long if installs && long.split('=').next() == Some("--config") => {
                return Err(Box::new(Invocation::Unsupported))
            }
            short if scoped && short.starts_with("-s") => {
                found.values.push(("--scope", short[2..].to_owned()));
            }
            "-y" if confirmed => found.flags.push("--yes"),
            // `-ys user` is `-y -s user`.
            joint if confirmed && joint.starts_with("-y") => {
                found.flags.push("--yes");
                joined = Some(format!("-{}", &joint[2..]));
            }
            long => {
                let Some(flag) = options.iter().find(|&&flag| flag == long) else {
                    return Err(refused(&UsageError::UnknownOption {
                        option: long.to_owned(),
                        suggestions: suggest::closest(long, options.iter().copied()),
                    }));
                };
                found.flags.push(flag);
            }
        }
    }
    Ok(found)
}

/// A launch that ends with `message` on stderr and status 1.
pub(super) fn refused(message: &impl ToString) -> Box<Invocation> {
    Box::new(Invocation::Refused {
        message: message.to_string(),
        status: 1,
        set_up: false,
    })
}

/// The scope that `--scope` names; without it, the user's.
pub(super) fn scope_named(value: Option<String>) -> Result<Scope, Box<Invocation>> {
    match value.as_deref() {
        None | Some("user") => Ok(Scope::User),
        Some("project") => Ok(Scope::Project),
        Some("local") => Ok(Scope::Local),
        Some(other) => Err(refused(&format!(
            "Unknown scope \"{other}\". Use one of: user, project, local."
        ))),
    }
}

/// The first operand, which names a plugin.
pub(super) fn required_plugin(words: &Words) -> Result<String, Box<Invocation>> {
    let first = words.operands.first().cloned();
    first.ok_or_else(|| refused(&"error: missing required argument 'plugin'"))
}

/// `uninstall` (also `remove` and `rm`), `prune` (also `autoremove`) and `restore-set-aside`;
/// `None` for another verb.
pub fn parse(verb: &str, rest: &[&str]) -> Option<Invocation> {
    let parsed = match verb {
        "uninstall" | "remove" | "rm" => words(&UNINSTALL_OPTIONS, rest).and_then(|words| {
            let plugin = required_plugin(&words)?;
            let has = |flag| words.has(flag);
            if has("--json") && has("--prune") {
                return Err(refused(&"--json cannot be used with --prune"));
            }
            Ok(Removal::Uninstall {
                plugin,
                scope: scope_named(words.value("--scope"))?,
                keep_data: has("--keep-data"),
                prune: has("--prune"),
                yes: has("--yes"),
                json: has("--json"),
            })
        }),
        "prune" | "autoremove" => words(&PRUNE_OPTIONS, rest).and_then(|words| {
            Ok(Removal::Prune {
                scope: scope_named(words.value("--scope"))?,
                dry_run: words.has("--dry-run"),
                yes: words.has("--yes"),
            })
        }),
        "restore-set-aside" => words(&RESTORE_OPTIONS, rest).and_then(|words| {
            Ok(Removal::RestoreSetAside {
                plugin: required_plugin(&words)?,
                discard: words.has("--discard"),
            })
        }),
        _ => return None,
    };
    Some(match parsed {
        Ok(removal) => Invocation::PluginRemoval(removal),
        Err(invocation) => *invocation,
    })
}

/// Asks at a terminal whether to remove what the text before the question lists.
type Ask<'a> = &'a mut dyn FnMut(&str) -> bool;

impl Removal {
    /// Does it in `workspace` and prints what it did.
    pub fn run(self, workspace: &Path, figures: Figures) -> ExitCode {
        let terminal = io::stdin().is_terminal() && io::stdout().is_terminal();
        let mut at_terminal = |listing: &str| {
            process::end_on_ctrl_c();
            let _ = answer(&format!("{listing}\nRemove? [y/N] "));
            let mut line = String::new();
            let _ = io::stdin().lock().read_line(&mut line);
            matches!(line.trim().to_lowercase().as_str(), "y" | "yes")
        };
        let ask: Option<Ask> = if terminal {
            Some(&mut at_terminal)
        } else {
            None
        };
        match self {
            Removal::Uninstall {
                plugin,
                scope,
                keep_data,
                prune,
                yes,
                json,
            } => {
                let found = remove::uninstall(workspace, &plugin, scope, keep_data);
                let uninstalled = match found {
                    Ok(uninstalled) => uninstalled,
                    Err(failed) => return uninstall_failed(&plugin, scope, &failed, json, figures),
                };
                let mut message = success(&uninstalled, scope);
                let unused = remove::unused(workspace, scope);
                if !prune {
                    if let Ok(Unused::Orphans(orphans)) = &unused {
                        message += &hint(orphans, scope);
                    }
                }
                if json {
                    let mut record: Vec<(&str, Value)> = vec![
                        ("command", "uninstall".into()),
                        ("outcome", "ok".into()),
                        ("plugin", plugin.into()),
                        ("pluginId", uninstalled.key.into()),
                        ("scope", scope.name().into()),
                        ("keptData", uninstalled.kept_data.into()),
                    ];
                    if uninstalled.options_left {
                        record.push(("optionsLeft", true.into()));
                    }
                    record.push(("message", message.into()));
                    return answer(&line(record));
                }
                if io::stdout().is_terminal() && io::stderr().is_terminal() {
                    message = message.replacen("Successfully uninstalled", "Uninstalled", 1);
                }
                let done = format!("{} {message}\n", figures.tick);
                if !prune {
                    return answer(&done);
                }
                let _ = answer(&done);
                match unused {
                    Ok(unused) => {
                        let how = (false, yes, keep_data);
                        pruned(workspace, scope, unused, how, ask, figures)
                    }
                    Err(refusal) => prune_failed(&reason(&refusal), figures),
                }
            }
            Removal::Prune {
                scope,
                dry_run,
                yes,
            } => match remove::unused(workspace, scope) {
                Ok(unused) => {
                    let how = (dry_run, yes, false);
                    pruned(workspace, scope, unused, how, ask, figures)
                }
                Err(refusal) => prune_failed(&reason(&refusal), figures),
            },
            Removal::RestoreSetAside { plugin, discard } => {
                match remove::restore_set_aside(&plugin, discard) {
                    Ok(held) => answer(&restored(&plugin, discard, held)),
                    Err(_) => refuse(
                        "Your user settings file could not be changed, so nothing was restored \
                         or discarded. Try again once it can be.",
                        1,
                    ),
                }
            }
        }
    }
}

/// Ends a prune of `scope`: `how` is `--dry-run`, `--yes` and `--keep-data`.
fn pruned(
    workspace: &Path,
    scope: Scope,
    unused: Unused,
    (dry_run, yes, keep_data): (bool, bool, bool),
    ask: Option<Ask>,
    figures: Figures,
) -> ExitCode {
    let orphans = match step(&unused, scope, dry_run, yes, ask) {
        Step::Say(text) => return answer(&format!("{text}\n")),
        Step::Remove(orphans) => orphans,
    };
    let keys: Vec<&str> = orphans.iter().map(|(key, _)| key.as_str()).collect();
    if let Err(failed) = remove::prune(workspace, &keys, scope, keep_data) {
        return prune_failed(&failure("", scope, &failed), figures);
    }
    let names: Vec<&str> = orphans.iter().map(|(key, _)| name(key)).collect();
    answer(&format!(
        "Removed {} auto-installed {}: {}\n",
        names.len(),
        plugins(names.len()),
        names.join(", ")
    ))
}

/// What a prune does once it knows what is unused.
#[derive(Debug, PartialEq, Eq)]
enum Step<'a> {
    Say(String),
    Remove(&'a [(String, String)]),
}

/// Without `--yes` a prune removes only after a yes at a terminal; `ask` is `None` when input or
/// output is piped or redirected.
fn step<'a>(
    unused: &'a Unused,
    scope: Scope,
    dry_run: bool,
    yes: bool,
    ask: Option<Ask>,
) -> Step<'a> {
    let at = scope.name();
    let orphans = match unused {
        Unused::NoneAuto => {
            return Step::Say(format!(
                "Nothing to prune (no auto-installed plugins at {at} scope)."
            ))
        }
        Unused::Unloadable(keys) => {
            return Step::Say(format!(
                "Skipped — cannot determine orphans: {} failed to load. Fix or uninstall, then \
                 retry.",
                keys.join(", ")
            ))
        }
        Unused::AllNeeded(count) => {
            return Step::Say(format!(
                "Nothing to prune ({count} auto-installed {} at {at} scope, all still needed).",
                plugins(*count)
            ))
        }
        Unused::Orphans(orphans) => orphans,
    };
    let mut listing = format!(
        "{} auto-installed {} no longer needed at {at} scope:",
        orphans.len(),
        plugins(orphans.len())
    );
    for (key, version) in orphans {
        listing += &format!("\n  {key} ({})", printable(version));
    }
    if dry_run {
        return Step::Say(format!("{listing}\n(dry run — nothing removed)"));
    }
    if yes {
        return Step::Remove(orphans);
    }
    match ask {
        None => Step::Say(format!(
            "{listing}\nNot a TTY — run `ryuzi plugin prune{} -y` to remove.",
            scoped(scope)
        )),
        // The question prints the listing.
        Some(ask) => match ask(&listing) {
            true => Step::Remove(orphans),
            false => Step::Say("Aborted.".to_owned()),
        },
    }
}

fn plugins(count: usize) -> &'static str {
    match count {
        1 => "plugin",
        _ => "plugins",
    }
}

/// The `--scope` a command needs to act on `scope`.
pub(super) fn scoped(scope: Scope) -> String {
    match scope {
        Scope::User => String::new(),
        other => format!(" --scope {}", other.name()),
    }
}

fn success(uninstalled: &Uninstalled, scope: Scope) -> String {
    let warning = match uninstalled.dependents.as_slice() {
        [] => String::new(),
        names => format!(" — warning: required by {}", names.join(", ")),
    };
    format!(
        "Successfully uninstalled plugin: {} (scope: {}){warning}",
        name(&uninstalled.key),
        scope.name()
    )
}

/// The line an uninstall adds when it leaves auto-installed plugins unused; five are named.
fn hint(orphans: &[(String, String)], scope: Scope) -> String {
    let names: Vec<&str> = orphans.iter().map(|(key, _)| name(key)).take(5).collect();
    let more = if orphans.len() > names.len() {
        ", …"
    } else {
        ""
    };
    let dependencies = match orphans.len() {
        1 => "dependency",
        _ => "dependencies",
    };
    format!(
        "\n{} auto-installed {dependencies} no longer needed: {}{more}. Run `ryuzi plugin \
         prune{}` to remove.",
        orphans.len(),
        names.join(", "),
        scoped(scope)
    )
}

/// Why `plugin` was not uninstalled at `scope`.
fn failure(plugin: &str, scope: Scope, failed: &Failed) -> String {
    let at = scope.name();
    match failed {
        Failed::Wrong(Wrong::NotFound) => {
            format!("Plugin \"{plugin}\" not found in installed plugins")
        }
        Failed::Wrong(Wrong::NotAtScope) => format!(
            "Plugin \"{plugin}\" is not installed in {at} scope. Use --scope to specify the \
             correct scope."
        ),
        Failed::Wrong(Wrong::OtherScope(other)) => {
            let other = other.name();
            format!(
                "Plugin \"{plugin}\" is installed in {other} scope, not {at}. Use --scope {other} \
                 to uninstall."
            )
        }
        Failed::Wrong(Wrong::EnabledAtProject) => format!(
            "Plugin \"{plugin}\" is enabled at project scope (.ryuzi/settings.json, shared with \
             your team). To disable just for you: ryuzi plugin disable {plugin} --scope local"
        ),
        Failed::SettingsStillOn {
            key,
            file,
            on,
            detail,
        } => still_on(name(key), &file.display(), *on, detail.as_deref()),
        Failed::Newer { file, newer } => format!(
            "Plugin \"{plugin}\" was not uninstalled: {}",
            unreadable(newer, &file.display())
        ),
        Failed::Records { file, detail, .. } => {
            format!("{} could not be written: {detail}", file.display())
        }
        Failed::Other(Refusal::Unbacked { kind, skills }) => unbacked(kind, skills, "uninstalled"),
        Failed::Other(refusal) => reason(refusal),
    }
}

/// Why the settings `file` keeps the plugin `name` installed: it is `on` there, or the file does
/// not read; `detail` is why it could not be changed.
fn still_on(name: &str, file: &impl Display, on: bool, detail: Option<&str>) -> String {
    let failed = detail.map(|detail| format!("the settings change failed ({detail})"));
    match (on, failed) {
        (true, Some(failed)) => format!(
            "\"{name}\" was not uninstalled: it is still switched on in {file}, and {failed}. It \
             is still installed. Once that file can be saved, uninstall it again."
        ),
        (true, None) => format!(
            "\"{name}\" was not uninstalled: it is still switched on in {file}, although the \
             settings change reported no error. It is still installed. Take it out of \
             \"enabledPlugins\" in that file yourself, then uninstall it again."
        ),
        (false, failed) => format!(
            "\"{name}\" was not uninstalled: {file} is there and could not be read, so it may \
             still switch \"{name}\" on{}. It is still installed. Once that file can be read and \
             saved, uninstall it again.",
            failed
                .map(|failed| format!(", and {failed}"))
                .unwrap_or_default()
        ),
    }
}

/// Why this version changes nothing in the records `file` that a newer one wrote; three keys are
/// named.
fn unreadable(newer: &Newer, file: &impl Display) -> String {
    const STOPS: &str = "so plugins cannot be changed from this version, and some may not load. \
                         Update Ryuzi on this machine (ryuzi update)";
    let keys = match newer {
        Newer::Format(version) => {
            return format!(
                "installed_plugins.json is in a format (version {version}) that this version of \
                 Ryuzi does not know, {STOPS}, or change plugins with the version of Ryuzi that \
                 wrote {file}."
            )
        }
        Newer::Records(keys) => keys,
    };
    let named: Vec<String> = keys
        .iter()
        .take(3)
        .map(|key| format!("\"{key}\""))
        .collect();
    let more = match keys.len() - named.len() {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    let (records, plugins, wrote, each) = match keys.len() {
        1 => ("a record", "that plugin", "the record", "that record"),
        _ => (
            "records",
            "those plugins",
            "the records",
            "each of those records",
        ),
    };
    format!(
        "installed_plugins.json holds {records} under {}{more} that this version of Ryuzi cannot \
         read, {STOPS}; or uninstall {plugins} with the version of Ryuzi that wrote {wrote}; or, \
         if neither helps, delete {each} from {file} by hand, then restart or run \
         /reload-plugins.",
        named.join(", ")
    )
}

fn uninstall_failed(
    plugin: &str,
    scope: Scope,
    failed: &Failed,
    json: bool,
    figures: Figures,
) -> ExitCode {
    let named = printable(plugin);
    let message = failure(&named, scope, failed);
    let line_of_stderr = format!(
        "{} Failed to uninstall plugin \"{named}\": {message}",
        figures.cross
    );
    if json {
        let mut record: Vec<(&str, Value)> = vec![
            ("command", "uninstall".into()),
            ("outcome", "failed".into()),
            ("plugin", plugin.into()),
        ];
        if let Failed::SettingsStillOn { key, .. } = failed {
            record.push(("pluginId", key.as_str().into()));
        }
        record.push(("scope", scope.name().into()));
        record.push(("message", message.into()));
        let (code, installed) = match failed {
            Failed::Wrong(Wrong::NotFound) => (Some("not_installed"), None),
            Failed::Wrong(Wrong::NotAtScope) => (Some("not_installed_at_scope"), None),
            Failed::Wrong(Wrong::OtherScope(other)) => {
                (Some("not_installed_at_scope"), Some(*other))
            }
            Failed::Wrong(Wrong::EnabledAtProject) => {
                (Some("enabled_at_project_scope"), Some(Scope::Project))
            }
            Failed::SettingsStillOn { .. } => (Some("settings_still_on"), None),
            Failed::Newer { .. } => (Some("install_records_unreadable"), None),
            Failed::Records { denied: true, .. } => (Some("error_permission"), None),
            Failed::Other(Refusal::Unbacked { .. }) => (Some("directory_loaded"), None),
            Failed::Records { .. } | Failed::Other(_) => (None, None),
        };
        if let Some(code) = code {
            record.push(("failureCode", code.into()));
        }
        if let Some(installed) = installed {
            record.push(("installedScope", installed.name().into()));
        }
        let _ = answer_with(&line(record), 1);
    }
    refuse(&line_of_stderr, 1)
}

/// A `--json` record: its members in this order, on one line.
pub(super) fn line<'a>(members: impl IntoIterator<Item = (&'a str, Value)>) -> String {
    let record: Map<String, Value> = members
        .into_iter()
        .map(|(member, value)| (member.to_owned(), value))
        .collect();
    format!("{}\n", Value::Object(record))
}

fn prune_failed(message: &str, figures: Figures) -> ExitCode {
    refuse(
        &format!("{} Failed to prune plugins: {message}", figures.cross),
        1,
    )
}

fn restored(plugin: &str, discard: bool, held: usize) -> String {
    let plugin = printable(plugin);
    match (held, discard) {
        (0, _) => format!("No options or secrets are set aside for {plugin}.\n"),
        (_, true) => format!("Discarded the options and secrets set aside for {plugin}.\n"),
        (_, false) => format!(
            "Restored the options and secrets set aside for {plugin}. Any plugin installed under \
             that id can read them. What it saved in its data folder is not moved: `ryuzi plugin \
             list` says where that is.\n"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The question's words are the recorded ones
    /// (fixtures/extensions/plugin-prune-question-120x40.json).
    #[test]
    fn a_prune_without_yes_asks_at_a_terminal() {
        let unused = Unused::Orphans(vec![("p-dep@m".into(), "1.0.0".into())]);
        let listing =
            "1 auto-installed plugin no longer needed at project scope:\n  p-dep@m (1.0.0)";
        for (answer, removes) in [(true, true), (false, false)] {
            let mut asked = Vec::new();
            let mut ask = |text: &str| {
                asked.push(text.to_owned());
                answer
            };
            let found = step(&unused, Scope::Project, false, false, Some(&mut ask));
            let expected = match (&unused, removes) {
                (Unused::Orphans(orphans), true) => Step::Remove(orphans),
                _ => Step::Say("Aborted.".into()),
            };
            assert_eq!(found, expected);
            assert_eq!(asked, [listing]);
        }
        let mut never = |_: &str| panic!("--yes asks nothing");
        assert!(matches!(
            step(&unused, Scope::Project, false, true, Some(&mut never)),
            Step::Remove(_)
        ));
    }
}
