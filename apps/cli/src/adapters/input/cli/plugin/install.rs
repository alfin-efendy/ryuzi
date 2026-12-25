//! `plugin install`: its options, the question before a marketplace entry's command runs, and the
//! words it prints (fixtures/extensions/plugin-install-options-print.json,
//! plugin-install-edges-print.json, plugin-install-question-120x40.json and
//! plugin-install-question-keys-120x40.json), with Ryuzi's names for the comparator's.

use std::io::{self, BufRead, IsTerminal};
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::super::{answer, refuse, Invocation};
use super::removal::{line, refused, required_plugin, scope_named, scoped, words};
use super::{
    added_summary, failure_code, quoted, reason, settings_ignored, unread, Figures, ID_RULE,
};
use crate::adapters::output::git_ignore;
use crate::adapters::output::plugins::marketplaces::{self, Add, Added};
use crate::adapters::output::plugins::{self as store, Install, Installed, Refusal, Review};
use crate::adapters::output::process;
use crate::application::retry::Interrupt;
use crate::domain::plugin::command_source::changed_since;
use crate::domain::plugin::name::{self, Operand};
use crate::domain::plugin::{shown, Scope};

/// A `plugin install` invocation, as parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    plugin: String,
    /// More words follow the plugin; only `--marketplace` minds them.
    more: bool,
    scope: Scope,
    /// `--marketplace`: the source to add first.
    marketplace: Option<String>,
    /// `--accept-command`: what names the command that a person accepted.
    accept: Option<String>,
    yes: bool,
    replace: bool,
    json: bool,
}

const OPTIONS: [&str; 6] = [
    "--scope",
    "--marketplace",
    "--accept-command",
    "--yes",
    "--replace",
    "--json",
];

/// `plugin install` (also `i`) with the words after it. Its help, `--config` and the option of the
/// vendor's account are not answered.
pub fn parse(rest: &[&str]) -> Invocation {
    let parsed = words(&OPTIONS, rest).and_then(|words| {
        let accept = words.value("--accept-command");
        if accept.is_some() && words.has("--yes") {
            return Err(refused(
                &"error: option '--accept-command <sha256>' cannot be used with option '-y, \
                  --yes'",
            ));
        }
        Ok(Form {
            more: words.operands.len() > 1,
            marketplace: words.value("--marketplace"),
            accept,
            yes: words.has("--yes"),
            replace: words.has("--replace"),
            json: words.has("--json"),
            plugin: required_plugin(&words)?,
            scope: scope_named(words.value("--scope").filter(|scope| !scope.is_empty()))?,
        })
    });
    match parsed {
        Ok(form) => Invocation::PluginInstall(form),
        Err(invocation) => *invocation,
    }
}

/// How much of the reason why a marketplace was not refreshed is told.
const REASON_SHOWN: usize = 200;

/// How the question whether a command may run was answered.
enum Consent {
    Given,
    Declined,
    /// Nobody could be asked: the command was only shown.
    Unasked,
}

/// Who may accept the command of an entry.
struct Asker<'a> {
    form: &'a Form,
    /// Input and output are a terminal.
    terminal: bool,
    /// A session of Ryuzi started the launch: its Model does not accept for the person.
    in_session: bool,
}

impl Asker<'_> {
    /// Whether the command that `sha256` names may run, once it was shown, with what to print when
    /// nobody could be asked.
    fn consent(&self, sha256: &str, ask: &mut dyn FnMut() -> bool) -> (Consent, &'static str) {
        let named = self.form.names(sha256);
        let accepted = self.form.yes || named == Some(true);
        if accepted && !self.in_session {
            return (Consent::Given, "");
        }
        if self.terminal {
            return match ask() {
                true => (Consent::Given, ""),
                false => (Consent::Declined, ""),
            };
        }
        let words = if accepted && self.form.yes {
            "-y/--yes is ignored inside a Ryuzi session: run this in your own terminal to accept \
             the command shown above.\n"
        } else if accepted {
            "--accept-command is ignored inside a Ryuzi session: run this in your own terminal to \
             accept the command shown above.\n"
        } else if named.is_some() {
            "--accept-command does not name the command shown above (it may have changed since it \
             was shown), so it was not run. Show it to the person again before accepting it.\n"
        } else if self.in_session {
            "Not an interactive terminal, so the command was only displayed, not accepted. Run \
             this in your own terminal (outside the Ryuzi session) to confirm the command shown \
             above.\n"
        } else {
            "Not an interactive terminal, so the command was only displayed, not accepted. Re-run \
             in a terminal to confirm it, or pass -y/--yes to accept the command shown above.\n"
        };
        (Consent::Unasked, words)
    }
}

/// An answer this soon after the question was typed before a person can have read it.
const TOO_QUICK: Duration = Duration::from_millis(250);
/// How many of those are asked for again.
const ASKED_AGAIN: usize = 5;

/// Asks at the terminal, below `disclosure`, whether the command may run: only `y` and `yes` are a
/// yes. What was typed ahead of the question is no answer to it, nor is what comes too quickly
/// after it (fixtures/extensions/plugin-install-question-keys-120x40.json; how long that is, is a
/// static reading of the reference).
fn ask(disclosure: &str) -> bool {
    process::asking(|| {
        process::drop_typed_ahead(TOO_QUICK);
        for again in 0..=ASKED_AGAIN {
            if again > 0 {
                let _ = answer(&format!(
                    "{disclosure}That answer arrived too quickly after the question to count. \
                     Please answer again.\n"
                ));
            }
            let _ = answer("Run this command now? [y/N] ");
            let asked = Instant::now();
            let mut line = String::new();
            if !matches!(io::stdin().lock().read_line(&mut line), Ok(1..)) {
                break;
            }
            if asked.elapsed() >= TOO_QUICK {
                return matches!(line.trim().to_lowercase().as_str(), "y" | "yes");
            }
        }
        false
    })
}

/// Why an install changed nothing, as it is told.
struct Failure {
    /// The plugin as the result line names it.
    plugin: String,
    /// What failed, before the message on stderr; none for a command that was not run.
    what: Option<String>,
    message: String,
    code: &'static str,
    /// The entry's command itself failed.
    command: bool,
    /// The command that nobody accepted.
    shown: Option<Value>,
}

/// The command a person has accepted, or the one that was only shown.
#[derive(Default)]
struct Reviewed {
    accepted: Option<String>,
    shown: Option<Value>,
}

impl Form {
    /// Does it in `workspace` and prints what it did. What would end the process ends what it
    /// started first, so that nothing half made is left.
    pub fn run(&self, workspace: &Path, figures: Figures) -> ExitCode {
        let source = self.marketplace.as_deref();
        if let Some(wrong) = source.and_then(|source| self.wrong_use(source)) {
            return refuse(&format!("{} {wrong}", figures.cross), 1);
        }
        let stop = Interrupt::default();
        process::end_through(stop.clone());
        match self.install(workspace, figures, &stop) {
            Ok(code) => code,
            Err(_) if stop.is_set() => ExitCode::from(130),
            Err(failure) => {
                if self.json {
                    let _ = answer(&self.failed(&failure));
                }
                let message = &failure.message;
                match &failure.what {
                    Some(what) => {
                        refuse(&format!("{} Failed to {what}: {message}", figures.cross), 1)
                    }
                    None => refuse(message, 1),
                }
            }
        }
    }

    /// Whether `--accept-command` names the command that `sha256` does; `None` without the option.
    fn names(&self, sha256: &str) -> Option<bool> {
        let accept = self.accept.as_deref()?;
        Some(accept.trim().eq_ignore_ascii_case(sha256))
    }

    /// Why `--marketplace` cannot be used as it is.
    fn wrong_use(&self, source: &str) -> Option<String> {
        const USAGE: &str = "Usage: ryuzi plugin install <plugin> --marketplace <source>";
        if source.is_empty() || source.starts_with('-') {
            return Some(format!(
                "--marketplace needs a marketplace source (owner/repo or a URL). {USAGE}"
            ));
        }
        if self.more {
            return Some(format!(
                "--marketplace needs exactly one plugin name. {USAGE}"
            ));
        }
        if self.plugin.contains('@') {
            return Some(
                "Name the marketplace once: <plugin>@<marketplace>, or ryuzi plugin install \
                 <plugin> --marketplace <source>"
                    .to_owned(),
            );
        }
        (!name::is_id_part(&self.plugin))
            .then(|| format!("--marketplace needs the plugin's bare name. {ID_RULE} {USAGE}"))
    }

    /// Installs the plugin and prints what it did, or says why it did not.
    fn install(
        &self,
        workspace: &Path,
        figures: Figures,
        stop: &Interrupt,
    ) -> Result<ExitCode, Box<Failure>> {
        let plugin = match &self.marketplace {
            Some(source) => {
                let market = self.add(workspace, source, figures, stop)?;
                format!("{}@{market}", self.plugin)
            }
            None => self.plugin.clone(),
        };
        let bare = matches!(name::operand(&plugin), Operand::Plugin { market: None, .. });
        if self.replace && bare {
            return Err(Box::new(Failure {
                what: Some(format!("install plugin \"{plugin}\"")),
                plugin,
                message: "--replace switches one copy of a plugin for another, so it needs the \
                          full id of the copy to switch to: name@marketplace. Nothing was \
                          installed."
                    .to_owned(),
                code: "replace_needs_full_id",
                command: false,
                shown: None,
            }));
        }
        let refreshed = match name::operand(&plugin) {
            Operand::Plugin {
                market: Some(market),
                ..
            } => marketplaces::refresh_first(&market, stop),
            _ => None,
        };
        if stop.is_set() {
            return Ok(ExitCode::from(130));
        }
        let Some(reviewed) = self.review(workspace, &plugin) else {
            return Ok(ExitCode::FAILURE);
        };
        let progress = format!("Installing plugin \"{plugin}\"...");
        if !self.json {
            let _ = answer(&progress);
        }
        let asked = Install {
            operand: &plugin,
            scope: self.scope,
            accepted: reviewed.accepted.as_deref(),
        };
        let installed = match store::install(workspace, &asked, stop) {
            Ok(installed) => installed,
            Err(refusal) => {
                if !self.json {
                    let _ = answer("\n");
                }
                let (refused, command) = match &refusal {
                    Refusal::Command(trouble) => (trouble.refused, trouble.failed),
                    _ => (false, false),
                };
                let (message, code) = match (&refusal, &refreshed) {
                    (Refusal::NotFound { plugin, market }, Some(Ok(()))) => (
                        format!("Plugin \"{plugin}\" not found in marketplace \"{market}\""),
                        "not_found",
                    ),
                    (Refusal::NotFound { .. }, Some(Err(_))) => {
                        (reason(&refusal), "not_found_stale_catalog")
                    }
                    _ => (reason(&refusal), code(&refusal)),
                };
                return Err(Box::new(Failure {
                    what: (!refused).then(|| format!("install plugin \"{plugin}\"")),
                    message,
                    code,
                    command,
                    shown: reviewed.shown.filter(|_| refused),
                    plugin,
                }));
            }
        };
        if self.scope == Scope::Local && matches!(installed, Installed::New { .. }) {
            let _ = git_ignore::ignore_local_settings();
        }
        let mut told = Told::of(&installed, self.scope, figures);
        if let (Installed::New { .. }, Some(Err(why))) = (&installed, &refreshed) {
            told.message += &format!(
                ". Warning: marketplace not refreshed ({}) — installed from the cached catalog, so \
                 the version may be stale",
                shown(&reason(why), REASON_SHOWN)
            );
        }
        if self.replace {
            let stop = match told.message.ends_with(['.', '?']) {
                true => "",
                false => ".",
            };
            told.message += &format!(
                "{stop} Nothing was switched: no installed copy of this plugin from another \
                 marketplace matched this listing"
            );
        }
        told.message += &told.ignored;
        if self.json {
            return Ok(answer(&told.record(&plugin, self.scope)));
        }
        // At a terminal the last line takes the place of the one that said what goes on.
        let terminal = io::stdout().is_terminal() && io::stderr().is_terminal();
        Ok(answer(&match terminal {
            true => format!(
                "\r{}\r{} {}\n",
                " ".repeat(progress.chars().count()),
                told.figure,
                told.message
                    .replacen("Successfully installed", "Installed", 1)
            ),
            false => format!("{} {}\n", told.figure, told.message),
        }))
    }

    /// Adds the marketplace that `source` names, unless it is added already, and answers its name.
    fn add(
        &self,
        workspace: &Path,
        source: &str,
        figures: Figures,
        stop: &Interrupt,
    ) -> Result<String, Box<Failure>> {
        const BEGINS: &str = "Adding marketplace…\n";
        let add = Add {
            source,
            scope: Scope::User.name(),
            sparse: &[],
            from_link: false,
            only_new: true,
        };
        let (name, text) = match marketplaces::add(workspace, &add, stop) {
            Ok(Added::New {
                name,
                progress,
                scope,
                ignored,
                ..
            }) => {
                let progress: String = progress.iter().map(|line| format!("{line}\n")).collect();
                let added = added_summary(&name, scope);
                let ignored = ignored.map_or_else(String::new, |(file, why)| {
                    settings_ignored(&file, &why, figures.warning)
                });
                let text = format!("{BEGINS}{progress}{} {added}\n{ignored}", figures.tick);
                (name, text)
            }
            Ok(Added::Again { name, .. } | Added::Linked(name)) => {
                let text = format!("Marketplace '{name}' is already added\n");
                (name, text)
            }
            Err(refusal) => {
                if !self.json && !unread(&refusal) && !stop.is_set() {
                    let _ = answer(BEGINS);
                }
                let mut message = reason(&refusal);
                if refusal == Refusal::SourceFormat {
                    message += " (a marketplace already added is named after the plugin instead: \
                                <plugin>@<marketplace>)";
                }
                return Err(Box::new(Failure {
                    plugin: self.plugin.clone(),
                    what: Some("add marketplace".to_owned()),
                    message,
                    code: failure_code(&refusal),
                    command: false,
                    shown: None,
                }));
            }
        };
        if !self.json {
            let _ = answer(&text);
        }
        Ok(name)
    }

    /// Shows the command that the entry of `plugin` names, if a person has to accept it, and asks
    /// where it can; `None` when the answer was no.
    fn review(&self, workspace: &Path, plugin: &str) -> Option<Reviewed> {
        let (offer, sha256, changed) = match store::review(workspace, plugin, self.scope) {
            Review::Nothing => return Some(Reviewed::default()),
            Review::Installed { key, other } => {
                let _ = answer(&changed_since(&key, other, &scoped(self.scope)));
                return Some(Reviewed::default());
            }
            Review::Refused(trouble) => {
                let _ = answer(&format!("{}\n", trouble.words));
                return Some(Reviewed::default());
            }
            Review::Ask {
                offer,
                sha256,
                changed,
            } => (offer, sha256, changed),
        };
        let disclosure = offer.disclosure(changed);
        let _ = answer(&disclosure);
        let asker = Asker {
            form: self,
            terminal: io::stdin().is_terminal() && io::stdout().is_terminal(),
            in_session: std::env::var_os("RYUZI").is_some_and(|session| !session.is_empty()),
        };
        let (consent, words) = asker.consent(&sha256, &mut || ask(&disclosure));
        let shown = || Some(offer.record(&sha256, self.names(&sha256), changed));
        match consent {
            Consent::Given => Some(Reviewed {
                accepted: Some(offer.command),
                shown: None,
            }),
            Consent::Unasked => {
                let _ = answer(words);
                Some(Reviewed {
                    accepted: None,
                    shown: shown(),
                })
            }
            Consent::Declined => {
                let _ = answer(&match self.json {
                    true => self.failed(&Failure {
                        plugin: plugin.to_owned(),
                        what: None,
                        message: "Aborted.".to_owned(),
                        code: "command_source_declined",
                        command: false,
                        shown: shown(),
                    }),
                    false => "Aborted.\n".to_owned(),
                });
                None
            }
        }
    }

    /// The result line of an install that failed.
    fn failed(&self, failure: &Failure) -> String {
        let mut record: Vec<(&str, Value)> = vec![
            ("command", "install".into()),
            ("outcome", "failed".into()),
            ("plugin", failure.plugin.as_str().into()),
            ("scope", self.scope.name().into()),
            ("message", failure.message.as_str().into()),
            ("failureCode", failure.code.into()),
        ];
        if failure.command {
            record.push(("commandFailed", true.into()));
        }
        if let Some(shown) = &failure.shown {
            record.push(("shownCommand", shown.clone()));
        }
        line(record)
    }
}

/// The result line's code for a refused install.
fn code(refusal: &Refusal) -> &'static str {
    match refusal {
        Refusal::Settings(_) => "settings_write_failed",
        Refusal::EntryInvalid(_) => "error_validation",
        Refusal::EntryOutside(_) => "marketplace_entry_path_refused",
        Refusal::Unbacked { .. } => "directory_loaded",
        Refusal::NotFound { .. } | Refusal::NotFoundAnywhere(_) => "not_found",
        Refusal::SourceMissing(_) => "source_missing",
        Refusal::PluginNotAnId(_) => "invalid_plugin_id",
        Refusal::Command(trouble) if trouble.refused => "command_source_refused",
        other => failure_code(other),
    }
}

/// What an install did, as it is told.
struct Told {
    figure: &'static str,
    key: String,
    message: String,
    /// The line about a settings file that does not load, after a line feed, or nothing.
    ignored: String,
    /// The version the install recorded, and the one the marketplace has now.
    versions: (Option<String>, Option<String>),
    /// The entry's command printed a message.
    said: bool,
}

impl Told {
    fn of(installed: &Installed, scope: Scope, figures: Figures) -> Told {
        let at = scope.name();
        match installed {
            Installed::New { key, ignored, said } => {
                let ignored = ignored.as_ref().map_or_else(String::new, |(file, why)| {
                    let line = settings_ignored(file, why, figures.warning);
                    format!("\n{}", line.trim_end())
                });
                let (figure, message) = match said {
                    None => (
                        figures.tick,
                        format!("Successfully installed plugin: {key} (scope: {at})"),
                    ),
                    Some(said) => (
                        figures.warning,
                        format!(
                            "Installed plugin: {key} (scope: {at}). Its install command printed a \
                             message. Check it in case the plugin needs another step: \
                             \u{201C}{said}\u{201D}"
                        ),
                    ),
                };
                Told {
                    figure,
                    key: key.clone(),
                    message,
                    ignored,
                    versions: (None, None),
                    said: said.is_some(),
                }
            }
            Installed::Again {
                key,
                root,
                recorded,
                available,
            } => {
                let versions = (recorded.as_deref(), available.as_deref());
                Told {
                    figure: figures.tick,
                    key: key.clone(),
                    message: already_installed(key, scope, root.as_deref(), versions),
                    ignored: String::new(),
                    versions: (recorded.clone(), available.clone()),
                    said: false,
                }
            }
        }
    }

    /// The result line of the install of `plugin`.
    fn record(&self, plugin: &str, scope: Scope) -> String {
        let mut record: Vec<(&str, Value)> = vec![
            ("command", "install".into()),
            ("outcome", "ok".into()),
            ("plugin", plugin.into()),
            ("pluginId", self.key.as_str().into()),
            ("scope", scope.name().into()),
            ("message", self.message.as_str().into()),
        ];
        let (recorded, available) = &self.versions;
        if let Some(version) = recorded {
            record.push(("installedVersion", version.as_str().into()));
        }
        if let Some(version) = available {
            record.push(("availableVersion", version.as_str().into()));
        }
        if self.said {
            record.push(("commandPrinted", true.into()));
        }
        line(record)
    }
}

/// What an install says of the plugin `key`, already installed at `scope`: from the folder `root`
/// it loads in place, else its copy stays as it is. `versions` are the version its install recorded
/// and the one it has now; when both are known and differ, the line names the command that brings
/// the new one, if the key can be typed (evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, batch B:
/// b10; 23f61f70-2f68-4074-b55f-cbc682e4957f: f02, e38; 1f29efce-6959-4b90-8109-ce8517823f23: g12
/// to g14, g19).
fn already_installed(
    key: &str,
    scope: Scope,
    root: Option<&Path>,
    versions: (Option<&str>, Option<&str>),
) -> String {
    let changed = match versions {
        (Some(recorded), Some(available)) if recorded != available => {
            Some((quoted(recorded), quoted(available)))
        }
        _ => None,
    };
    let update = format!("`ryuzi plugin update {key}{}`", scoped(scope));
    let more = match (root, changed) {
        (Some(root), changed) => {
            let update = match changed.filter(|_| name::is_typable(key)) {
                Some((recorded, available)) => {
                    format!("; {update} re-records its version, {recorded} to {available}")
                }
                None => String::new(),
            };
            format!(
                " — it loads in place from {}, so edits there take effect at the next session \
                 start or /reload-plugins{update}",
                root.display()
            )
        }
        (None, Some((recorded, available))) => {
            let update = match name::is_typable(key) {
                true => format!("run {update} to get it"),
                false => "update it from /plugin".to_owned(),
            };
            format!(" — the marketplace now offers {available} (installed: {recorded}); {update}")
        }
        (None, None) => String::new(),
    };
    format!(
        "Plugin \"{key}\" is already installed (scope: {}){more}",
        scope.name()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(rest: &[&str]) -> Form {
        match parse(rest) {
            Invocation::PluginInstall(form) => form,
            _ => panic!("{rest:?} is no form"),
        }
    }

    #[test]
    fn the_options_are_read() {
        let read = form(&["-yslocal", "p", "--marketplace", "--json", "q", "--replace"]);
        assert_eq!((read.plugin.as_str(), read.more), ("p", true));
        assert_eq!(read.scope, Scope::Local);
        assert!(read.yes && read.replace && !read.json);
        assert_eq!(read.marketplace.as_deref(), Some("--json"));
        // Not implemented: the values an install sets, the hosted account and the help.
        for rest in [
            &["p", "--config", "a=b"][..],
            &["p", "--config=a=b"],
            &["p", "--cowork"],
            &["-h"],
        ] {
            assert!(matches!(parse(rest), Invocation::Unsupported), "{rest:?}");
        }
    }

    /// fixtures/extensions/plugin-install-edges-print.json, session-*, and at a terminal
    /// plugin-install-question-keys-120x40.json, t-session-*.
    #[test]
    fn a_session_does_not_accept_a_command() {
        let consent = |rest: &[&str], terminal: bool, answer: bool| {
            let form = form(rest);
            let asker = Asker {
                form: &form,
                terminal,
                in_session: true,
            };
            let (consent, words) = asker.consent("ab", &mut || answer);
            (matches!(consent, Consent::Given), words)
        };
        let ignored = "is ignored inside a Ryuzi session: run this in your own terminal to accept \
                       the command shown above.\n";
        assert_eq!(
            consent(&["p", "--yes"], false, true),
            (false, format!("-y/--yes {ignored}").as_str())
        );
        assert_eq!(
            consent(&["p", "--accept-command", " AB "], false, true),
            (false, format!("--accept-command {ignored}").as_str())
        );
        assert_eq!(
            consent(&["p"], false, true).1,
            "Not an interactive terminal, so the command was only displayed, not accepted. Run \
             this in your own terminal (outside the Ryuzi session) to confirm the command shown \
             above.\n"
        );
        assert_eq!(consent(&["p", "-y"], true, true), (true, ""));
        assert_eq!(consent(&["p", "-y"], true, false), (false, ""));
    }

    /// Batch B (b10) of evidence 2d8470be-a9e6-41ba-8299-52f8784963d2; evidence
    /// 23f61f70-2f68-4074-b55f-cbc682e4957f (f02, e38) and 1f29efce-6959-4b90-8109-ce8517823f23
    /// (g12, g13, g14), with Ryuzi's names.
    #[test]
    fn a_repeated_install_names_a_changed_version() {
        let root = Path::new("ws").join("plugins").join("p");
        let line =
            |key: &str, scope, versions| already_installed(key, scope, Some(&root), versions);
        let head = format!(
            "Plugin \"p@m\" is already installed (scope: user) — it loads in place from {}, so \
             edits there take effect at the next session start or /reload-plugins",
            root.display()
        );
        assert_eq!(line("p@m", Scope::User, (Some("0.0.1"), None)), head);
        assert_eq!(
            line("p@m", Scope::User, (Some("0.0.1"), Some("0.0.1"))),
            head
        );
        assert_eq!(
            line("p@m", Scope::User, (Some("0.0.1"), Some("0.0.2"))),
            format!("{head}; `ryuzi plugin update p@m` re-records its version, 0.0.1 to 0.0.2")
        );
        assert_eq!(
            line("p@m", Scope::User, (Some("unknown"), Some("0.0.2"))),
            format!("{head}; `ryuzi plugin update p@m` re-records its version, unknown to 0.0.2")
        );
        assert!(
            line("p@m", Scope::Project, (Some("0.0.1"), Some("0.0.2"))).ends_with(
                "; `ryuzi plugin update p@m --scope project` re-records its version, 0.0.1 to \
                 0.0.2"
            )
        );
        assert!(line("p@m", Scope::User, (Some("1'a\""), Some("2")))
            .ends_with("re-records its version, 1\u{2019}a\u{201D} to 2"));
        assert!(
            line("p@my market", Scope::User, (Some("0.0.1"), Some("0.0.2")))
                .ends_with("/reload-plugins")
        );
        let copy = already_installed("p@my market", Scope::User, None, (Some("1"), Some("2")));
        assert!(
            copy.ends_with("(installed: 1); update it from /plugin"),
            "{copy}"
        );
    }
}
