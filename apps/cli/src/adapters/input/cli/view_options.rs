//! The options of `agents` that apply to the view and to each Session it dispatches, those of a
//! `--bg` launch, which are the same and two more, and the Session's own reading of them
//! (chunk-6cmfpxzf.js `ie`, chunk-jf5bp8cv.js `IFs`,
//! fixtures/background/agent-view-options-120x40.json and bg-launch-options-piped.json).

use std::path::{Path, PathBuf};

use super::{Invocation, Reopen};
use crate::adapters::output::{instructions, mcp, profile, settings};
use crate::domain::background::{DISPATCHED, LAUNCHED, SAFE_MODE};
use crate::domain::permission::{Mode, Places, Source, SourceSettings};

/// The options of `agents` and `--bg` that take no value.
const FLAGS: [&str; 6] = [
    SAFE_MODE,
    "--strict-mcp-config",
    "--restricted",
    "--dangerously-skip-permissions",
    "--yolo",
    "--allow-dangerously-skip-permissions",
];

/// What `agents` gives the view and the Sessions it dispatches, or `--bg` its Session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewOptions {
    /// The words each dispatched Session starts with; none without options.
    pub words: Vec<String>,
    /// The permission mode the view names and the Sessions start in.
    pub mode: Option<Mode>,
    /// `--allow-dangerously-skip-permissions`.
    pub allow_bypass: bool,
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// A settings argument disables bypass.
    pub disable_bypass: bool,
    /// Whether `mode` is an inherited one, which a settings mode can replace.
    pub inherited: bool,
}

impl ViewOptions {
    /// Names, in place of an inherited mode, the default mode of the user's own settings among
    /// `sources` when that allows more, for the Sessions start in it (chunk-d49htyb6.js `Hs`);
    /// bypass that has no consent is the default mode.
    pub fn settle_inherited(
        &mut self,
        sources: &[(Source, &SourceSettings)],
        bypass_consented: bool,
    ) {
        let Some(inherited) = self.mode.filter(|_| self.inherited) else {
            return;
        };
        let merged = (sources.iter().rev())
            .find_map(|(_, settings)| settings.default_mode)
            .flatten();
        let user = (sources.iter())
            .find(|(source, _)| *source == Source::User)
            .and_then(|(_, settings)| settings.default_mode?);
        let disabled = self.disable_bypass || sources.iter().any(|(_, s)| s.disable_bypass);
        let settled = match user.filter(|_| user == merged) {
            Some(Mode::BypassPermissions) if disabled => None,
            Some(Mode::BypassPermissions) if !bypass_consented => Some(Mode::Default),
            mode => mode,
        };
        if let Some(mode) = settled.filter(|mode| mode.widens(inherited)) {
            self.mode = Some(mode);
        }
    }

    /// Has each dispatched Session start in safe mode.
    pub fn dispatch_in_safe_mode(&mut self) {
        if self.words.is_empty() {
            self.words.push(DISPATCHED.to_owned());
        }
        if !self.words.iter().any(|word| word == SAFE_MODE) {
            self.words.push(SAFE_MODE.to_owned());
        }
    }

    /// Takes bypass, which a setting disables, out of what the view names and its Sessions get.
    pub fn without_bypass(&mut self) {
        self.allow_bypass = false;
        if self.mode == Some(Mode::BypassPermissions) {
            self.mode = None;
        }
        let mut words = std::mem::take(&mut self.words).into_iter().peekable();
        while let Some(word) = words.next() {
            match word.as_str() {
                "--allow-dangerously-skip-permissions" => {}
                "--permission-mode" | "--inherit-permission-mode"
                    if words
                        .next_if_eq(&Mode::BypassPermissions.name().to_owned())
                        .is_some() => {}
                _ => self.words.push(word),
            }
        }
        if self.words == [DISPATCHED] {
            self.words.clear();
        }
    }
}

/// The words a Session starts with that the view dispatched or `--bg` launched with options, as
/// that Session reads them.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Taken {
    /// Whether the view dispatched it.
    pub dispatched: bool,
    /// The words its shell reads.
    pub shell: Vec<String>,
    pub effort: Option<String>,
    pub inherited: Option<Mode>,
}

/// What the view makes of `given`, the options of `agents`, each with its value as the next word:
/// a relative path is taken from `cwd`, and `agent_setting` names the agent when no option does;
/// or the text the launch ends with.
pub fn view(
    given: &[String],
    cwd: &Path,
    agent_setting: Option<String>,
) -> Result<ViewOptions, String> {
    carried(given, cwd, agent_setting, DISPATCHED)
}

/// What `--bg` makes of `given`, its options as [`view`] takes them. Its Session reads the agent
/// setting itself.
pub fn launched(given: &[String], cwd: &Path) -> Result<ViewOptions, String> {
    carried(given, cwd, None, LAUNCHED)
}

/// The folder a Session in `workspace` takes for `--add-dir <value>`: `~` and what follows `~/`
/// from the home folder, any other relative path from the Workspace.
pub fn added_folder(value: &str, workspace: &Path) -> PathBuf {
    let places = Places {
        working: vec![workspace.to_path_buf()],
        home: profile::home_dir(),
    };
    places.directory(value)
}

/// [`view`] and [`launched`], for the Client that writes `mark`.
fn carried(
    given: &[String],
    cwd: &Path,
    agent_setting: Option<String>,
    mark: &str,
) -> Result<ViewOptions, String> {
    // Each option in the order given, with its value unless it takes none.
    let mut options: Vec<(&str, &str)> = Vec::new();
    let mut words = given.iter().map(String::as_str);
    while let Some(name) = words.next() {
        let value = match FLAGS.contains(&name) {
            true => None,
            false => words.next(),
        };
        options.push((name, value.unwrap_or_default()));
    }
    let values = |name: &'static str| {
        (options.iter())
            .filter(move |(option, _)| *option == name)
            .map(|(_, value)| *value)
    };
    let last = |name| values(name).next_back();
    let has = |name| values(name).next().is_some();
    // Inline JSON and a home folder stay as written; a relative path is taken from `cwd`.
    let absolute = |value: &str| match value.trim_start().starts_with(['{', '[', '"', '~']) {
        true => value.to_owned(),
        false => instructions::normalize(&cwd.join(value))
            .to_string_lossy()
            .into_owned(),
    };
    // `--bg` checks the trust of an added folder, so its job names the one it checked
    // (bg-launch-values-piped.json, `home`).
    let place = |name: &str, value: &str| match (name, mark) {
        ("--add-dir", LAUNCHED) => added_folder(value, cwd).to_string_lossy().into_owned(),
        _ => absolute(value),
    };

    // The launch's own options, in the reference's order.
    let mut groups: Vec<Vec<String>> = Vec::new();
    for name in ["--settings", "--managed-settings"] {
        if let Some(value) = last(name) {
            groups.push(vec![name.into(), absolute(value)]);
        }
    }
    for name in [
        "--plugin-dir",
        "--plugin-dir-no-mcp",
        "--add-dir",
        "--mcp-config",
    ] {
        groups.extend(values(name).map(|value| vec![name.to_owned(), place(name, value)]));
    }
    if let Some(value) = last("--setting-sources") {
        groups.push(vec![format!("--setting-sources={value}")]);
    }
    for name in ["--strict-mcp-config", "--restricted", SAFE_MODE] {
        if has(name) {
            groups.push(vec![name.into()]);
        }
    }

    // What the view names, and the Sessions start with.
    let agent = (last("--agent").map(str::to_owned))
        .or(agent_setting)
        .filter(|name| !name.is_empty());
    let model = last("--model")
        .filter(|model| !model.is_empty())
        .map(str::to_owned);
    let effort = last("--effort").and_then(level);
    let skip = has("--dangerously-skip-permissions") || has("--yolo");
    let allow_bypass = has("--allow-dangerously-skip-permissions");
    let flagged = match last("--permission-mode") {
        _ if skip => Some(Mode::BypassPermissions),
        // Ryuzi offers no auto mode (ADR 0025): the root's refusal.
        Some("auto") => {
            return Err(super::permission_mode("auto")
                .err()
                .map(|error| error.to_string())
                .unwrap_or_default())
        }
        // Any other word the reference does not know is its default mode.
        Some(value) => Some(Mode::parse(value).unwrap_or_default()),
        None => None,
    };
    let inherited = match flagged {
        Some(_) => None,
        None => last("--inherit-permission-mode").and_then(Mode::parse),
    };

    for (name, value) in [
        ("--agent", &agent),
        ("--model", &model),
        ("--effort", &effort),
    ] {
        groups.extend((value.as_ref()).map(|value| vec![name.to_owned(), value.clone()]));
    }
    for (name, mode) in [
        ("--permission-mode", flagged),
        ("--inherit-permission-mode", inherited),
    ] {
        groups.extend(mode.map(|mode| vec![name.to_owned(), mode.name().to_owned()]));
    }
    if allow_bypass {
        groups.push(vec!["--allow-dangerously-skip-permissions".into()]);
    }
    // `--bg` alone takes these.
    if let Some(text) = last("--append-system-prompt") {
        groups.push(vec!["--append-system-prompt".into(), text.into()]);
    }
    for name in ["--allowedTools", "--allowed-tools"] {
        groups.extend(values(name).map(|value| vec!["--allowedTools".into(), value.to_owned()]));
    }
    let words: Vec<String> = match groups.is_empty() {
        true => Vec::new(),
        false => std::iter::once(mark.to_owned())
            .chain(groups.iter().flatten().cloned())
            .collect(),
    };
    accepted(&groups, &words, mark)?;
    let disable_bypass = (groups.iter()).any(|group| {
        matches!(group[0].as_str(), "--settings" | "--managed-settings")
            && settings::explicit_bypass_disable(&group[1])
    });
    Ok(ViewOptions {
        words,
        mode: flagged.or(inherited),
        allow_bypass,
        agent,
        model,
        effort,
        disable_bypass,
        inherited: inherited.is_some(),
    })
}

/// Refuses the options the Session's shell would not take, rather than leave one out: each of
/// `groups`, an option with its value, on its own, so that it is named, and then `words` whole, as
/// that Session reads them. A file of servers that cannot be read ends the view; a launch with
/// one goes on, and its Session ends (bg-launch-options-piped.json, `refusals`).
fn accepted(groups: &[Vec<String>], words: &[String], mark: &str) -> Result<(), String> {
    let command = match mark {
        LAUNCHED => "ryuzi --bg",
        _ => "ryuzi agents",
    };
    for group in groups {
        let name = (group[0].split_once('=')).map_or(group[0].as_str(), |(name, _)| name);
        // The Session's process reads these itself.
        if matches!(name, "--effort" | "--inherit-permission-mode") {
            continue;
        }
        // With a mode beside it the shell's parser reads every launch option.
        let mut probe = group.clone();
        probe.extend(["--permission-mode".to_owned(), "default".to_owned()]);
        if let Err(said) = shell(&probe) {
            return Err(
                said.unwrap_or_else(|| format!("Error: `{command}` does not support {name} yet."))
            );
        }
        if name == "--mcp-config" && mark != LAUNCHED {
            mcp::config::<mcp::ShellConfig>(Some(&group[1]))
                .map_err(|message| format!("Error: --mcp-config: {message}"))?;
        }
    }
    if words.is_empty() {
        return Ok(());
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match taken(&words).map(|taken| shell(&taken.shell)) {
        Some(Ok(_)) => Ok(()),
        Some(Err(Some(said))) => Err(said),
        _ => Err(format!(
            "Error: `{command}` does not support these options together yet."
        )),
    }
}

/// The level `--effort` names (chunk-7n4mfxe1.js `SGn`): one of the five, `med` or `ultracode`,
/// in any case; any other value is left aside.
fn level(value: &str) -> Option<String> {
    let value = value.trim().to_ascii_lowercase();
    match value.as_str() {
        "med" => Some("medium".into()),
        "ultracode" => Some("xhigh".into()),
        "low" | "medium" | "high" | "xhigh" | "max" => Some(value),
        _ => None,
    }
}

/// The new shell the `words` of a Session with a mark ask for; or why not, with the shell's own
/// message when it has one. Plugin folders are set apart, for the shell's parser reads them beside some
/// options only.
pub fn shell(words: &[String]) -> Result<Invocation, Option<String>> {
    let (mut plugins, mut rest) = (Vec::new(), Vec::new());
    let mut words = words.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--plugin-dir" => plugins.extend(words.next().cloned()),
            word => rest.push(word),
        }
    }
    let Ok(mut shell) = super::parse_split(&rest) else {
        return Err(None);
    };
    match &mut shell {
        Invocation::Interactive {
            reopen: Reopen::New,
            plugin_dirs,
            ..
        } => {
            plugin_dirs.extend(plugins);
            Ok(shell)
        }
        Invocation::Refused { message, .. } | Invocation::ShellRefused { message } => {
            Err(Some(std::mem::take(message)))
        }
        _ => Err(None),
    }
}

/// The words of a Session's process from their mark on, or `None` when the Client whose mark it
/// is does not write them.
pub fn taken(words: &[&str]) -> Option<Taken> {
    let [mark @ (DISPATCHED | LAUNCHED), words @ ..] = words else {
        return None;
    };
    let mut taken = Taken {
        dispatched: *mark == DISPATCHED,
        ..Taken::default()
    };
    let mut words = words.iter();
    while let Some(&word) = words.next() {
        match word {
            "--effort" => taken.effort = Some(level(words.next()?)?),
            "--inherit-permission-mode" => taken.inherited = Some(Mode::parse(words.next()?)?),
            SAFE_MODE
            | "--strict-mcp-config"
            | "--restricted"
            | "--allow-dangerously-skip-permissions" => {
                taken.shell.push(word.to_owned());
            }
            "--settings"
            | "--managed-settings"
            | "--plugin-dir"
            | "--plugin-dir-no-mcp"
            | "--add-dir"
            | "--mcp-config"
            | "--agent"
            | "--model"
            | "--permission-mode" => {
                let value = *words.next()?;
                taken.shell.extend([word, value].map(str::to_owned));
            }
            "--append-system-prompt" | "--allowedTools" if !taken.dispatched => {
                let value = *words.next()?;
                taken.shell.extend([word, value].map(str::to_owned));
            }
            word if word.starts_with("--setting-sources=") => taken.shell.push(word.to_owned()),
            _ => return None,
        }
    }
    Some(taken)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs;
    use std::path::PathBuf;

    use serde_json::Value;

    use super::*;
    use crate::domain::background::DISPATCHED;

    const OPTIONS: &str =
        include_str!("../../../../../../tests/fixtures/background/agent-view-options-120x40.json");
    /// The launches whose option the shell of a dispatched Session does not take yet: general
    /// `--settings` (f09-settings-and-policy/03), `--setting-sources` (04), `--restricted` (06).
    const REFUSED: [&str; 3] = ["settings", "setting-sources", "restricted"];

    /// The recording's run folder: its workspace `ws`, `extra` beside it and the two files.
    pub(crate) struct Run(PathBuf);

    impl Run {
        pub(crate) fn new(name: &str) -> Run {
            let root = std::env::temp_dir()
                .join(format!("ryuzi-view-options-{name}-{}", std::process::id()));
            fs::create_dir_all(root.join("ws")).unwrap();
            fs::create_dir_all(root.join("extra")).unwrap();
            let flag = r#"{"model":"claude-sonnet-4-6","permissions":{"deny":["WebFetch"]}}"#;
            fs::write(root.join("flag.json"), flag).unwrap();
            // Ryuzi's `--mcp-config` takes a stdio server without the recording's `type`.
            let servers = r#"{"mcpServers":{"avocfg":{"command":"peer"}}}"#;
            fs::write(root.join("mcp.json"), servers).unwrap();
            Run(root)
        }

        fn fill(&self, word: &str) -> String {
            let word = if word.starts_with("{run}") || word.starts_with(r"..\") {
                word.replace('\\', std::path::MAIN_SEPARATOR_STR)
            } else {
                word.to_owned()
            };
            word.replace("{run}", &self.0.to_string_lossy())
        }

        pub(crate) fn view(
            &self,
            given: &[&str],
            setting: Option<&str>,
        ) -> Result<ViewOptions, String> {
            let given: Vec<String> = given.iter().map(|word| self.fill(word)).collect();
            view(&given, &self.0.join("ws"), setting.map(str::to_owned))
        }
    }

    impl Drop for Run {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn strings(value: &Value) -> Vec<&str> {
        (value.as_array().unwrap().iter())
            .map(|word| word.as_str().unwrap())
            .collect()
    }

    /// `forwardedFlags` of every recorded launch: the options reach the Session in the recorded
    /// order, a folder made absolute. Ryuzi forwards no name for its default agent, and an unknown
    /// `--agent` as given, which its Session leaves aside as the recorded `claude` does.
    #[test]
    fn each_option_reaches_the_dispatched_session_in_the_recorded_order() {
        let fixture: Value = serde_json::from_str(OPTIONS).unwrap();
        let run = Run::new("order");
        let launches = fixture["launches"].as_array().unwrap();
        let expected = fixture["expected"]["launches"].as_array().unwrap();
        let mut compared = 0;
        for (launch, expected) in launches.iter().zip(expected) {
            let label = launch["label"].as_str().unwrap();
            if REFUSED.contains(&label) {
                continue;
            }
            let given = &strings(&launch["argv"])[1..];
            let setting = (label == "agent-setting").then_some("avo-reviewer");
            let got = run.view(given, setting).unwrap().words;
            let mut want: Vec<String> = strings(&expected["forwardedFlags"][0])
                .into_iter()
                .map(|word| run.fill(word))
                .collect();
            if label == "bad-agent" {
                want = vec!["--agent".into(), "avo-missing".into()];
            }
            if let Some(at) = want
                .windows(2)
                .position(|pair| pair == ["--agent", "claude"])
            {
                want.drain(at..at + 2);
            }
            if !want.is_empty() {
                want.insert(0, DISPATCHED.into());
            }
            assert_eq!(got, want, "{label}");
            compared += 1;
        }
        assert_eq!(compared, 20);
    }

    /// What the footer and row 2 name: the mode, bypass, the agent, the Model as written and the
    /// effort in its level's name; an unknown mode or effort names nothing.
    #[test]
    fn the_view_keeps_what_it_names() {
        let run = Run::new("named");
        let given = [
            "--model",
            "one",
            "--model",
            "claude-sonnet-4-6",
            "--effort",
            " MED ",
            "--agent",
            "avo-reviewer",
            "--permission-mode",
            "plan",
            "--allow-dangerously-skip-permissions",
        ];
        let got = run.view(&given, Some("other")).unwrap();
        assert_eq!(got.model.as_deref(), Some("claude-sonnet-4-6"));
        assert_eq!(got.effort.as_deref(), Some("medium"));
        assert_eq!(got.agent.as_deref(), Some("avo-reviewer"));
        assert_eq!(got.mode, Some(Mode::Plan));
        assert!(got.allow_bypass);
        let got = run
            .view(&["--effort", "bogus", "--permission-mode", "bogus"], None)
            .unwrap();
        assert_eq!((got.effort, got.mode), (None, Some(Mode::Default)));
        // Skipping the prompts outranks a mode, and both outrank an inherited one.
        let given = [
            "--permission-mode",
            "plan",
            "--dangerously-skip-permissions",
            "--inherit-permission-mode",
            "acceptEdits",
        ];
        let got = run.view(&given, None).unwrap();
        assert_eq!(got.mode, Some(Mode::BypassPermissions));
        assert_eq!(
            got.words,
            [DISPATCHED, "--permission-mode", "bypassPermissions"]
        );
        // An inherited mode that Ryuzi does not offer is not carried (ADR 0025).
        let got = run.view(&["--inherit-permission-mode", "auto"], None);
        assert_eq!(got.unwrap(), ViewOptions::default());
    }

    /// An option the Session's shell would not take ends the launch with its name, never dropped.
    #[test]
    fn an_option_a_dispatched_session_cannot_take_is_refused_by_name() {
        let run = Run::new("refused");
        for (given, named) in [
            (&["--restricted"][..], "--restricted"),
            (&["--setting-sources", "user"], "--setting-sources"),
            (&["--settings", "{run}\\flag.json"], "--settings"),
            (&["--managed-settings", "{}"], "--managed-settings"),
            (&["--plugin-dir-no-mcp", "plugin"], "--plugin-dir-no-mcp"),
            (&["--permission-mode", "auto"], "--permission-mode"),
            (
                &[
                    "--mcp-config",
                    "{run}\\mcp.json",
                    "--mcp-config",
                    "{run}\\mcp.json",
                ],
                "--mcp-config",
            ),
            (&["--mcp-config", "{\"mcpServers\":{}}"], "--mcp-config"),
            (&["--mcp-config", "{run}\\none.json"], "--mcp-config"),
        ] {
            let refused = run.view(given, None).expect_err(named);
            assert!(refused.contains(named), "{given:?}: {refused}");
        }
    }

    /// Bypass that a setting disables is neither named nor given to the Sessions.
    #[test]
    fn disabled_bypass_is_taken_out_of_the_views_options() {
        let run = Run::new("disabled");
        let disable = r#"{"permissions":{"disableBypassPermissionsMode":"disable"}}"#;
        let given = [
            "--settings",
            disable,
            "--model",
            "m",
            "--dangerously-skip-permissions",
            "--allow-dangerously-skip-permissions",
        ];
        let mut got = run.view(&given, None).unwrap();
        assert!(got.disable_bypass);
        got.without_bypass();
        assert_eq!(got.mode, None);
        assert!(!got.allow_bypass);
        assert_eq!(
            got.words,
            [DISPATCHED, "--settings", disable, "--model", "m"]
        );
        let mut got = run.view(&["--dangerously-skip-permissions"], None).unwrap();
        assert!(!got.disable_bypass);
        got.without_bypass();
        assert_eq!(got, ViewOptions::default());
    }

    /// chunk-d49htyb6.js `Hs`: beside an inherited mode the view names the mode of the user's own
    /// settings when that allows more, for its Sessions start in it; a shared file's does not
    /// count, and bypass only once it is consented to.
    #[test]
    fn a_wider_user_mode_replaces_the_inherited_one_in_the_view() {
        use Mode::{AcceptEdits, BypassPermissions, Default, Plan};
        let run = Run::new("settled");
        let named = |given: &[&str], settings: &[(Source, Mode)], consented| {
            let settings: Vec<_> = (settings.iter())
                .map(|(source, mode)| {
                    let settings = SourceSettings {
                        default_mode: Some(Some(*mode)),
                        ..SourceSettings::default()
                    };
                    (*source, settings)
                })
                .collect();
            let sources: Vec<_> = settings.iter().map(|(at, rules)| (*at, rules)).collect();
            let mut view = run.view(given, None).unwrap();
            let words = view.words.clone();
            view.settle_inherited(&sources, consented);
            assert_eq!(view.words, words);
            view.mode
        };
        let inherit = ["--inherit-permission-mode", "plan"];
        for (settings, consented, want) in [
            (&[][..], false, Plan),
            (&[(Source::User, AcceptEdits)], false, AcceptEdits),
            (&[(Source::Project, AcceptEdits)], false, Plan),
            (
                &[(Source::User, BypassPermissions)],
                true,
                BypassPermissions,
            ),
            (&[(Source::User, BypassPermissions)], false, Default),
            (
                &[(Source::User, AcceptEdits), (Source::Local, Plan)],
                false,
                Plan,
            ),
        ] {
            assert_eq!(
                named(&inherit, settings, consented),
                Some(want),
                "{settings:?}"
            );
        }
        let accept = ["--inherit-permission-mode", "acceptEdits"];
        assert_eq!(
            named(&accept, &[(Source::User, Plan)], false),
            Some(AcceptEdits)
        );
        let given = ["--permission-mode", "plan"];
        assert_eq!(
            named(&given, &[(Source::User, AcceptEdits)], false),
            Some(Plan)
        );
    }

    /// Every pair of options that the shell takes reaches a dispatched Session.
    #[test]
    fn options_the_shell_takes_are_taken_together() {
        let run = Run::new("pairs");
        let disable = r#"{"permissions":{"disableBypassPermissionsMode":"disable"}}"#;
        let options: [&[&str]; 12] = [
            &["--settings", disable],
            &["--plugin-dir", "{run}"],
            &["--add-dir", r"{run}\extra"],
            &["--mcp-config", r"{run}\mcp.json"],
            &["--strict-mcp-config"],
            &["--agent", "avo-reviewer"],
            &["--model", "m"],
            &["--effort", "low"],
            &["--permission-mode", "plan"],
            &["--inherit-permission-mode", "plan"],
            &["--dangerously-skip-permissions"],
            &["--allow-dangerously-skip-permissions"],
        ];
        for one in options {
            for other in options {
                if one == other {
                    continue;
                }
                let given: Vec<&str> = [one, other].concat();
                assert_eq!(run.view(&given, None).map(|_| ()), Ok(()), "{given:?}");
            }
        }
        let twice: Vec<&str> = [options[1], options[1], options[2], options[2]].concat();
        assert_eq!(run.view(&twice, None).map(|_| ()), Ok(()));
        let all: Vec<&str> = [options[1..9].concat(), options[11].to_vec()].concat();
        assert_eq!(run.view(&all, None).map(|_| ()), Ok(()));
    }

    /// A Session the view dispatches is in the view's safe mode, by its option or its variable.
    #[test]
    fn a_view_in_safe_mode_dispatches_in_safe_mode() {
        let run = Run::new("safe-mode");
        let by_option = run.view(&["--safe-mode"], None).unwrap();
        let mut by_variable = run.view(&[], None).unwrap();
        assert!(by_variable.words.is_empty());
        by_variable.dispatch_in_safe_mode();
        for mut options in [by_option, by_variable] {
            options.dispatch_in_safe_mode();
            assert_eq!(options.words, [DISPATCHED, SAFE_MODE]);
            let taken = taken(&[DISPATCHED, SAFE_MODE]).unwrap();
            assert_eq!(taken.shell, [SAFE_MODE]);
        }
    }

    /// The Session's process takes back the view's words, those its shell does not read apart, and
    /// nothing that the view does not write.
    #[test]
    fn a_dispatched_sessions_words_are_read_back() {
        let words = [
            DISPATCHED,
            "--add-dir",
            "--effort",
            "--effort",
            "low",
            "--strict-mcp-config",
            "--inherit-permission-mode",
            "acceptEdits",
        ];
        assert_eq!(
            taken(&words),
            Some(Taken {
                dispatched: true,
                shell: ["--add-dir", "--effort", "--strict-mcp-config"]
                    .map(str::to_owned)
                    .into(),
                effort: Some("low".into()),
                inherited: Some(Mode::AcceptEdits),
            })
        );
        for refused in [
            &["--model", "m"][..],
            &[DISPATCHED, "--continue"],
            &[DISPATCHED, "-w"],
            &[DISPATCHED, "--model"],
            &[DISPATCHED, "word"],
            &[DISPATCHED, "--dangerously-skip-permissions"],
        ] {
            assert_eq!(taken(refused), None, "{refused:?}");
        }
    }
}
