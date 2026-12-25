//! The read-only /plugin panel (plugin-panel-offline-120x40.json and plugin-dir-120x40.json).
//! ADR 0046 excludes the hosted directory and the comparator's bundled plugins.

use std::collections::HashSet;
use std::io;
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;

use super::{view, wrap, Key};
use crate::adapters::input::cli::plugin::reason;
use crate::adapters::output::plugins::{self, Market, Refusal};
use crate::adapters::output::{files, settings};
use crate::domain::plugin::{self, Failure, Scope, Source};

const TABS: &str = "  Plugins  Discover   Installed   Built-in   Marketplaces   Errors ";
const CLOSE: &str = "  ←/→ to switch · Esc to close";

#[derive(Clone, Copy)]
enum Tab {
    Discover,
    Installed,
    BuiltIn,
    Marketplaces,
    Errors,
}

const ORDER: [Tab; 5] = [
    Tab::Discover,
    Tab::Installed,
    Tab::BuiltIn,
    Tab::Marketplaces,
    Tab::Errors,
];

pub struct Panel {
    pub line: String,
    tabs: String,
    active: usize,
    git: bool,
    failures: Arc<[Failure]>,
    installed: Vec<String>,
    marketplaces: Vec<String>,
    errors: Vec<String>,
}

impl Panel {
    pub fn open(
        line: String,
        workspace: &Path,
        profile: Option<&Path>,
        failures: Arc<[Failure]>,
    ) -> Self {
        // Only plugin load failures contribute to the count, even when
        // marketplace or install records also report errors.
        let tabs = if failures.is_empty() {
            TABS.to_owned()
        } else {
            format!("{TABS}({}) ", failures.len())
        };
        let mut panel = Self {
            line,
            tabs,
            active: 0,
            git: files::find_on_path(if cfg!(windows) { "git.exe" } else { "git" }).is_some(),
            failures,
            installed: Vec::new(),
            marketplaces: Vec::new(),
            errors: Vec::new(),
        };
        if let Some(profile) = profile {
            panel.markets(profile);
            panel.installs(workspace, profile);
        }
        panel
    }

    // Opening the panel runs on the input thread. Bound each record file
    // before handing it to the same reader as the CLI.
    fn records<T>(
        &mut self,
        profile: &Path,
        name: &str,
        read: fn(&Path) -> Result<T, Refusal>,
    ) -> Option<T> {
        let file = plugins::plugins_dir(profile).join(name);
        match file.metadata() {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
            Err(error) => self.errors.push(error.to_string()),
            Ok(meta) if meta.len() > 1024 * 1024 => {
                self.errors.push(format!("{name} exceeds 1 MiB"))
            }
            Ok(_) => match read(&file) {
                Ok(value) => return Some(value),
                Err(refusal) => self.errors.push(reason(&refusal)),
            },
        }
        None
    }

    fn markets(&mut self, profile: &Path) {
        let Some(known) = self.records(
            profile,
            "known_marketplaces.json",
            plugins::known_marketplaces,
        ) else {
            return;
        };
        for (name, entry) in &known {
            if Market::known(&known, name).is_some() {
                self.marketplaces.push(name.clone());
            } else {
                let location = entry.get("installLocation").and_then(Value::as_str);
                let file = Path::new(location.unwrap_or_default())
                    .join(plugins::MANIFEST_FOLDER)
                    .join("marketplace.json");
                let message = reason(&Refusal::NoMarketplaceFile(file));
                self.errors.push(format!("{name}: {message}"));
            }
        }
    }

    fn installs(&mut self, workspace: &Path, profile: &Path) {
        let Some(file) = self.records(
            profile,
            "installed_plugins.json",
            plugins::installed_plugins,
        ) else {
            return;
        };
        if file.unreadable.is_some() {
            self.errors
                .push("installed_plugins.json is unreadable".into());
            return;
        }
        let Some(installed) = file.object.get("plugins").and_then(Value::as_object) else {
            return;
        };
        let enabled = settings::enabled_plugins(workspace, Some(profile));
        let failed: HashSet<_> = self.failures.iter().map(|f| f.plugin.as_str()).collect();
        let project = workspace.display().to_string();
        for (key, value) in installed {
            let corrupt = || format!("installed_plugins.json: unreadable record for {key}");
            let Some((name, market)) = key.rsplit_once('@') else {
                self.errors.push(corrupt());
                continue;
            };
            let records = value.as_array().map(Vec::as_slice).unwrap_or_default();
            if name.is_empty() || market.is_empty() || records.is_empty() {
                self.errors.push(corrupt());
                continue;
            }
            // As in plugin install, a user record applies everywhere, and a project's or a local
            // one only at the exact recorded projectPath.
            let mut here = false;
            for record in records {
                let scope = record.get("scope").and_then(Value::as_str);
                let path = record.get("projectPath").and_then(Value::as_str);
                match (scope, path) {
                    (Some(s), _) if s == Scope::User.name() => here = true,
                    (Some(s), Some(path))
                        if s == Scope::Project.name() || s == Scope::Local.name() =>
                    {
                        here |= path == project
                    }
                    _ => self.errors.push(corrupt()),
                }
            }
            if here && !failed.contains(key.as_str()) {
                let source = Source::Market(market.to_owned());
                self.installed
                    .push(if plugin::enabled(&enabled, &source, key, true).is_some() {
                        name.to_owned()
                    } else {
                        format!("{name} (disabled)")
                    });
            }
        }
    }

    pub fn key(&mut self, key: Key) {
        // modules/chunk-z1mp3hbr.js 'title:"Plugins",onClose:' uses Tabs.
        // modules/chunk-z0vtgbmd.js 'context:"Tabs",bindings:{tab:"tabs:next"'
        // binds Tab/Right to next and Shift+Tab/Left to previous.
        let step = match key {
            Key::Tab | Key::Right => 1,
            Key::BackTab | Key::Left => ORDER.len() - 1,
            _ => return,
        };
        self.active = (self.active + step) % ORDER.len();
    }

    /// The strip is ASCII. Pan just far enough to show the active span,
    /// including the space at either end used for inverse video or brackets.
    fn strip(&self, width: usize) -> (&str, usize, usize) {
        let label = match ORDER[self.active] {
            Tab::Discover => "Discover",
            Tab::Installed => "Installed",
            Tab::BuiltIn => "Built-in",
            Tab::Marketplaces => "Marketplaces",
            Tab::Errors => "Errors",
        };
        let left = TABS.find(label).unwrap() - 1;
        let cells = match ORDER[self.active] {
            Tab::Errors => self.tabs.len() - left,
            _ => label.len() + 2,
        };
        let shift = (left + cells).saturating_sub(width);
        let strip = &self.tabs[shift..];
        (
            &strip[..strip.len().min(width)],
            left.saturating_sub(shift),
            cells.min(width),
        )
    }

    pub fn inverse(&self, width: usize) -> (usize, usize, usize) {
        let (_, column, cells) = self.strip(width);
        (1, column, cells)
    }

    pub fn rows(&self, width: usize, height: usize) -> Vec<String> {
        let mut rows = vec!["▔".repeat(width), self.strip(width).0.to_owned()];
        let names = |list: &[String]| {
            list.iter()
                .take(height)
                .map(|name| format!("  {}", name.replace(char::is_control, "")))
                .collect::<Vec<_>>()
        };
        // Keep the empty fixture's strip and footer positions. At short
        // heights spend the available rows on content before blank padding.
        let (minimum, padding, body) = match ORDER[self.active] {
            Tab::Discover if !self.git => (
                10,
                4,
                vec![
                    "  Git is required to install marketplaces.".into(),
                    format!("  Install git and restart {}.", view::PRODUCT),
                ],
            ),
            Tab::Discover => (10, 0, Vec::new()),
            Tab::Errors if !self.failures.is_empty() => {
                let mut body = names(&self.errors);
                // Leave the hosted directory's two rows blank (ADR 0046).
                let padding = if body.is_empty() { 3 } else { 1 };
                for failure in self.failures.iter().take(height) {
                    let id = failure.plugin.replace(char::is_control, "");
                    body.push(format!("    ✘ {id}"));
                    body.push(view::cut(
                        &format!("      {}", failure.message),
                        width.saturating_sub(2),
                    ));
                }
                (13, padding, body)
            }
            Tab::Errors => (10, 1, names(&self.errors)),
            Tab::Installed if !self.failures.is_empty() => {
                let mut body = vec![
                    "  ⌕ Search installed items…".into(),
                    String::new(),
                    "    Needs attention".into(),
                ];
                for (index, failure) in self.failures.iter().take(height).enumerate() {
                    let marker = if index == 0 { "❯" } else { " " };
                    let id = failure.plugin.replace(char::is_control, "");
                    let (name, source) = id.rsplit_once('@').unwrap_or((&id, "inline"));
                    let pad = " ".repeat(19usize.saturating_sub(wrap::cells(name)).max(1));
                    body.push(format!(
                        "  {marker} ✘ {name}{pad}Plugin  couldn't load · 1 error · {source}"
                    ));
                }
                body.extend(names(&self.installed));
                (11, 1, body)
            }
            Tab::Installed if self.installed.is_empty() => {
                (8, 1, vec!["  ⌕ Search installed items…".into()])
            }
            Tab::Installed => (8, 1, names(&self.installed)),
            Tab::BuiltIn => (
                26,
                1,
                vec![format!("  {} has no built-in plugins.", view::PRODUCT)],
            ),
            Tab::Marketplaces if self.marketplaces.is_empty() => {
                (11, 4, vec!["  ❯ + Add marketplace".into()])
            }
            Tab::Marketplaces => (11, 1, names(&self.marketplaces)),
        };
        let room = height.saturating_sub(3);
        let before = padding.min(room.saturating_sub(body.len()));
        rows.resize(2 + before, String::new());
        rows.extend(body.iter().take(room).map(|row| view::cut(row, width)));
        let footer = (minimum - 1)
            .max(rows.len() + 1)
            .min(height.saturating_sub(1));
        rows.resize(footer, String::new());
        let hint = if width < wrap::cells(CLOSE) {
            "  ←/→ tabs · Esc"
        } else {
            CLOSE
        };
        rows.push(view::cut(hint, width));
        rows.truncate(height);
        rows
    }
}

/// Only the plugin strip uses brackets in the classic renderer. A narrow
/// screen can show any contiguous slice of the ASCII strip.
pub fn mark_classic(strip: &mut String, column: usize, cells: usize) {
    let base = strip
        .split_once('(')
        .map_or(strip.as_str(), |(base, _)| base);
    if cells >= 2 && column + cells <= strip.len() && strip.is_ascii() && TABS.contains(base) {
        strip.replace_range(column..column + 1, "[");
        strip.replace_range(column + cells - 1..column + cells, "]");
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;

    use super::*;
    use crate::adapters::output::profile::tests::Scratch;

    fn profile(name: &str) -> Scratch {
        let profile = Scratch::new(name);
        fs::create_dir(profile.0.join("plugins")).unwrap();
        profile
    }

    fn open(profile: &Scratch) -> Panel {
        Panel::open(
            "/plugin".into(),
            &profile.0.join("workspace"),
            Some(&profile.0),
            Arc::default(),
        )
    }

    fn errors(mut panel: Panel) -> Vec<String> {
        panel.key(Key::Left);
        let rows = panel.rows(240, 40);
        rows[2..rows.len() - 1]
            .iter()
            .filter(|row| !row.is_empty())
            .cloned()
            .collect()
    }

    #[test]
    fn plugin_panel_fits_wide_names_in_order_before_padding() {
        let profile = profile("panel-order");
        let plugins = profile.0.join("plugins");
        for market in ["zulu", "alpha"] {
            let folder = profile.0.join(market).join(".ryuzi-plugin");
            fs::create_dir_all(&folder).unwrap();
            let manifest = json!({"name": market, "plugins": []});
            fs::write(folder.join("marketplace.json"), manifest.to_string()).unwrap();
        }
        let known = json!({
            "zulu": {"installLocation": profile.0.join("zulu")},
            "gone": {"installLocation": profile.0.join("missing-folder")},
            "alpha": {"installLocation": profile.0.join("alpha")}
        });
        fs::write(plugins.join("known_marketplaces.json"), known.to_string()).unwrap();
        let installed = json!({"plugins": {
            "東京東京東京東京東京@zulu": [{"scope": "user"}],
            "empty@zulu": [],
            "alpha@alpha": [{"scope": "user"}],
            "beta@zulu": [{"scope": "user"}]
        }});
        fs::write(
            plugins.join("installed_plugins.json"),
            installed.to_string(),
        )
        .unwrap();
        let settings = json!({"enabledPlugins": {
            "東京東京東京東京東京@zulu": true, "alpha@alpha": true, "beta@zulu": true
        }});
        fs::write(profile.0.join("settings.json"), settings.to_string()).unwrap();
        let mut panel = open(&profile);
        panel.key(Key::Tab);
        let short = panel.rows(20, 5);
        assert_eq!(short[2..4], ["  東京東京東京東京…", "  alpha"]);
        let tall = panel.rows(40, 10);
        assert_eq!(tall[3..6], ["  東京東京東京東京東京", "  alpha", "  beta"]);
        panel.key(Key::Tab);
        panel.key(Key::Tab);
        assert_eq!(panel.rows(20, 5)[2..4], ["  zulu", "  alpha"]);
        let rows = errors(open(&profile));
        assert_eq!(rows.len(), 2);
        assert!(rows[0].contains("gone") && rows[0].contains("Marketplace file not found at"));
        assert!(rows[0].contains("missing-folder"));
        assert!(rows[1].contains("empty@zulu"));
    }

    #[test]
    fn plugin_panel_checks_each_project_record_against_the_workspace() {
        let profile = profile("panel-scope");
        let other = json!({"scope": "project", "projectPath": profile.0.join("other")});
        let here = json!({"scope": "project", "projectPath": profile.0.join("workspace")});
        let installed = json!({"plugins": {
            "elsewhere@m": [other],
            "both@m": [other, here],
            "mine@m": [{"scope": "user"}]
        }});
        fs::write(
            profile.0.join("plugins/installed_plugins.json"),
            installed.to_string(),
        )
        .unwrap();
        let settings = json!({"enabledPlugins": {
            "elsewhere@m": true, "both@m": true, "mine@m": true
        }});
        fs::write(profile.0.join("settings.json"), settings.to_string()).unwrap();
        let panel = open(&profile);
        assert_eq!(panel.installed, ["both", "mine"]);
        assert!(errors(panel).is_empty());
    }

    #[test]
    fn plugin_panel_keeps_disabled_installs_using_launch_precedence() {
        let profile = profile("panel-disabled");
        let installed = json!({"plugins": {
            "off@m": [{"scope": "user"}],
            "unset@m": [{"scope": "user"}]
        }});
        fs::write(
            profile.0.join("plugins/installed_plugins.json"),
            installed.to_string(),
        )
        .unwrap();
        let local = profile.0.join("workspace/.ryuzi");
        fs::create_dir_all(&local).unwrap();
        fs::write(
            profile.0.join("settings.json"),
            r#"{"enabledPlugins":{"off@m":true}}"#,
        )
        .unwrap();
        fs::write(
            local.join("settings.local.json"),
            r#"{"enabledPlugins":{"off@m":false}}"#,
        )
        .unwrap();
        let mut panel = open(&profile);
        panel.key(Key::Tab);
        assert_eq!(
            panel.rows(40, 10)[3..5],
            ["  off (disabled)", "  unset (disabled)"]
        );
    }

    #[test]
    fn plugin_panel_reports_both_corrupt_files() {
        let profile = profile("panel-corrupt");
        let plugins = profile.0.join("plugins");
        fs::write(plugins.join("known_marketplaces.json"), "{,}").unwrap();
        fs::write(plugins.join("installed_plugins.json"), r#"{"plugins":[]}"#).unwrap();
        assert_eq!(
            errors(open(&profile)),
            [
                "  Failed to load marketplace configuration: JSON Parse error: Expected '}'",
                "  installed_plugins.json is unreadable",
            ]
        );
    }

    #[test]
    fn plugin_panel_reports_an_unreadable_install_file() {
        let profile = profile("panel-unreadable");
        let file = profile.0.join("plugins/installed_plugins.json");
        fs::create_dir(&file).unwrap();
        let reason = fs::read(&file).unwrap_err();
        assert_eq!(errors(open(&profile)), [format!("  {reason}")]);
    }

    #[test]
    fn plugin_panel_limits_each_record_file_to_one_mib() {
        let profile = profile("panel-limit");
        let plugins = profile.0.join("plugins");
        let known = plugins.join("known_marketplaces.json");
        let installed = plugins.join("installed_plugins.json");
        let limit = 1024 * 1024;
        let mut bytes = b"{}".to_vec();
        bytes.resize(limit, b' ');
        fs::write(&known, &bytes).unwrap();
        bytes.push(b' ');
        fs::write(&installed, &bytes).unwrap();
        assert_eq!(
            errors(open(&profile)),
            ["  installed_plugins.json exceeds 1 MiB"]
        );
        fs::write(&known, &bytes).unwrap();
        assert_eq!(
            errors(open(&profile)),
            [
                "  known_marketplaces.json exceeds 1 MiB",
                "  installed_plugins.json exceeds 1 MiB",
            ]
        );
    }
}
