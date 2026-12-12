//! The `plugin` forms the comparator's CLI answers offline: adding a directory marketplace and
//! installing a plugin from it, with the lines they print
//! (fixtures/extensions/enabled-plugins-and-disable-all-hooks-print.json, case 'marketplace install
//! from the CLI'); and `--plugin-dir`, which loads a plugin folder for one launch.

use super::Invocation;
use crate::domain::plugin::Scope;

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

/// What `plugin install` prints once `plugin` is installed at `scope`.
pub fn installed(plugin: &str, scope: Scope, tick: &str) -> String {
    format!(
        "Installing plugin \"{plugin}\"...{tick} Successfully installed plugin: {plugin} (scope: {})\n",
        scope.name()
    )
}

/// The tick the comparator's figures use: '✔' where they count the terminal as able to show
/// Unicode, from the variables `var` reads, '√' elsewhere (a static reading of its figures,
/// measured both ways: ✔ with WT_SESSION, √ without).
pub fn tick(var: impl Fn(&str) -> Option<String>) -> &'static str {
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
    if unicode {
        "✔"
    } else {
        "√"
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
    fn the_tick_follows_the_terminal() {
        let none = |_: &str| None;
        assert_eq!(tick(none), "√");
        let windows_terminal = |name: &str| (name == "WT_SESSION").then(|| "x".to_owned());
        assert_eq!(tick(windows_terminal), "✔");
        let vscode = |name: &str| (name == "TERM_PROGRAM").then(|| "vscode".to_owned());
        assert_eq!(tick(vscode), "✔");
        let dumb = |name: &str| (name == "TERM").then(|| "dumb".to_owned());
        assert_eq!(tick(dumb), "√");
        assert_eq!(
            installed("p@m", Scope::User, "√"),
            "Installing plugin \"p@m\"...√ Successfully installed plugin: p@m (scope: user)\n"
        );
    }
}
