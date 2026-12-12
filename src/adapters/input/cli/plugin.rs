//! The `plugin` forms the comparator's CLI answers offline: adding a directory marketplace and
//! installing a plugin from it, with the lines they print
//! (fixtures/extensions/enabled-plugins-and-disable-all-hooks-print.json, case 'marketplace install
//! from the CLI'); and `--plugin-dir`, which loads a plugin folder for one launch.

use std::path::Path;

use super::Invocation;
use crate::domain::plugin::{Refusal, Scope};

/// The `plugin` (or `plugins`) forms: `marketplace add <source>` and `install <plugin>@<market>`,
/// with `--scope user` or `--scope project` after it. Any other form, the `local` scope among them,
/// is not implemented yet.
pub fn parse(rest: &[&str]) -> Invocation {
    let operand = |value: &&str| !value.is_empty() && !value.starts_with('-');
    match rest {
        ["marketplace", "add", source] if operand(source) => Invocation::MarketplaceAdd {
            source: (*source).to_owned(),
        },
        ["install", plugin, scope @ ..] if operand(plugin) => {
            let scope = match scope {
                [] | ["--scope", "user"] => Scope::User,
                ["--scope", "project"] => Scope::Project,
                _ => return Invocation::Unsupported,
            };
            Invocation::PluginInstall {
                plugin: (*plugin).to_owned(),
                scope,
            }
        }
        _ => Invocation::Unsupported,
    }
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

/// What `plugin marketplace add` prints once the marketplace `name` is added. The progress text
/// and the result are written to a pipe as one line.
pub fn marketplace_added(name: &str, tick: &str) -> String {
    format!(
        "Adding marketplace…{tick} Successfully added marketplace: {name} (declared in user settings)\n"
    )
}

/// What `plugin marketplace add` prints for a marketplace `name` it already added (evidence
/// 2d8470be-a9e6-41ba-8299-52f8784963d2, batch B: b17).
pub fn marketplace_known(name: &str, tick: &str) -> String {
    format!(
        "Adding marketplace…{tick} Marketplace '{name}' already on disk — declared in user \
         settings\n"
    )
}

/// What `plugin install` prints once `plugin` is installed at `scope`.
pub fn installed(plugin: &str, scope: Scope, tick: &str) -> String {
    format!(
        "Installing plugin \"{plugin}\"...{tick} Successfully installed plugin: {plugin} (scope: {})\n",
        scope.name()
    )
}

/// What `plugin install` prints for a `plugin` already installed at `scope`, which loads from the
/// folder `root` (batch B: b10).
pub fn already_installed(plugin: &str, scope: Scope, root: &Path, tick: &str) -> String {
    format!(
        "Installing plugin \"{plugin}\"...{tick} Plugin \"{plugin}\" is already installed (scope: \
         {}) — it loads in place from {}, so edits there take effect at the next session start or \
         /reload-plugins\n",
        scope.name(),
        root.display()
    )
}

/// The line `plugin install` adds when the settings `file` it would enable the plugin in is JSON
/// but not an object (batch B: b11).
pub fn settings_ignored(file: &Path, warning: &str) -> String {
    format!(
        "{warning} {} does not load (it is not a JSON object), so Ryuzi ignores the whole file, \
         including anything this command wrote there. Fix the file, then run this command again \
         if its change is missing. If a newer Ryuzi wrote the file, update Ryuzi instead.\n",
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

/// What `plugin install` writes when it changes nothing, as `add_refused` does.
pub fn install_refused(plugin: &str, refusal: &Refusal, cross: &str) -> (String, String) {
    let reason = reason(refusal);
    (
        format!("Installing plugin \"{plugin}\"...\n"),
        format!("{cross} Failed to install plugin \"{plugin}\": {reason}"),
    )
}

/// The comparator's words for a refusal (batch B: b08, b09, b12, b14, b15, b16), with Ryuzi's
/// name for its own. The words for a configuration that is JSON but not an object, a marketplace
/// manifest that does not read, and a failing file system are Ryuzi's.
fn reason(refusal: &Refusal) -> String {
    match refusal {
        Refusal::Marketplaces(detail) => {
            format!("Failed to load marketplace configuration: JSON Parse error: {detail}")
        }
        Refusal::MarketplacesShape => {
            "Failed to load marketplace configuration: known_marketplaces.json is not a JSON object"
                .into()
        }
        Refusal::NoMarketplaceFile(file) => {
            format!("Marketplace file not found at {}", file.display())
        }
        Refusal::MarketplaceFile(file) => {
            format!("Marketplace file at {} has no name", file.display())
        }
        Refusal::NotFound { plugin, market } => format!(
            "Plugin \"{plugin}\" not found in marketplace \"{market}\". Your local copy may be out \
             of date — try `ryuzi plugin marketplace update {market}`."
        ),
        Refusal::Settings(file) => format!(
            "Failed to update settings: Invalid JSON syntax in settings file at {}",
            file.display()
        ),
        Refusal::Io(message) => message.clone(),
    }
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
        let add = parse(&["marketplace", "add", "./c10-market"]);
        assert!(matches!(add, Invocation::MarketplaceAdd { source } if source == "./c10-market"));
        let install = parse(&["install", "c10-plugin@c10-market", "--scope", "project"]);
        assert!(matches!(
            install,
            Invocation::PluginInstall { plugin, scope: Scope::Project } if plugin == "c10-plugin@c10-market"
        ));
        assert!(matches!(
            parse(&["install", "p@m"]),
            Invocation::PluginInstall {
                scope: Scope::User,
                ..
            }
        ));
        for rest in [
            &["install", "p@m", "--scope", "local"][..],
            &["uninstall", "p@m"],
            &["marketplace", "add"],
            &["marketplace", "list"],
        ] {
            assert!(matches!(parse(rest), Invocation::Unsupported), "{rest:?}");
        }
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
        assert_eq!(
            installed("p@m", Scope::User, "√"),
            "Installing plugin \"p@m\"...√ Successfully installed plugin: p@m (scope: user)\n"
        );
    }

    /// Batch B of evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, with Ryuzi's names.
    #[test]
    fn a_refusal_names_its_reason() {
        let key = "c10-plugin@c10-market";
        assert_eq!(
            install_refused(key, &Refusal::Marketplaces("Expected '}'".into()), "×"),
            (
                format!("Installing plugin \"{key}\"...\n"),
                format!(
                    "× Failed to install plugin \"{key}\": Failed to load marketplace \
                     configuration: JSON Parse error: Expected '}}'"
                )
            )
        );
        let not_found = Refusal::NotFound {
            plugin: "nope".into(),
            market: "c10-market".into(),
        };
        assert_eq!(
            install_refused("nope@c10-market", &not_found, "×").1,
            "× Failed to install plugin \"nope@c10-market\": Plugin \"nope\" not found in \
             marketplace \"c10-market\". Your local copy may be out of date — try `ryuzi plugin \
             marketplace update c10-market`."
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
            marketplace_known("c10-market", "√"),
            "Adding marketplace…√ Marketplace 'c10-market' already on disk — declared in user \
             settings\n"
        );
    }
}
