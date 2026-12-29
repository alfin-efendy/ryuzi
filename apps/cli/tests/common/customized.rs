//! A profile and a Workspace with every customization of fixtures/settings/safe-mode-print.json,
//! each with a mark of its own that tells whether it was read or run.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

pub struct Customized {
    profile: PathBuf,
    workspace: PathBuf,
    /// Where the hooks, the servers and the status line leave a file each: they run side by side,
    /// and one file that all of them append to loses lines.
    out: PathBuf,
}

/// `path` with forward slashes, as a shell command and the global state file take it.
fn forward(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn write(path: PathBuf, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn write_json(path: PathBuf, value: &Value) {
    write(path, &format!("{value:#}\n"));
}

/// A Markdown file whose description is the mark of `name`.
fn described(path: PathBuf, name: &str) {
    let text = format!("---\nname: {name}\ndescription: MARK {name}\n---\n\nBODY {name}\n");
    write(path, &text);
}

/// The skill, command and agent type of `who`, in `root`.
fn prompts(root: &Path, who: &str) {
    let named = |kind: &str| format!("{who}-{kind}");
    let skill = root.join("skills").join(named("skill"));
    described(skill.join("SKILL.md"), &named("skill"));
    described(
        root.join("commands").join(named("command") + ".md"),
        &named("command"),
    );
    described(
        root.join("agents").join(named("agent") + ".md"),
        &named("agent"),
    );
}

impl Customized {
    pub fn new(profile: &Path, workspace: &Path, out: &Path) -> Customized {
        let made = Customized {
            profile: profile.to_owned(),
            workspace: workspace.to_owned(),
            out: out.to_owned(),
        };
        for kind in ["ran", "started"] {
            fs::create_dir_all(out.join(kind)).unwrap();
        }
        let project = workspace.join(".ryuzi");
        for (root, path, name) in [
            (profile, "AGENTS.md", "user"),
            (profile, "rules/probe.md", "user rule"),
            (workspace, "AGENTS.md", "project"),
            (workspace, "AGENTS.local.md", "local"),
            (workspace, ".ryuzi/rules/probe.md", "project rule"),
            (workspace, "sub/AGENTS.md", "nested"),
        ] {
            write(root.join(path), &format!("MARK {name} instructions\n"));
        }
        write(workspace.join("sub/note.txt"), "NOTE\n");
        write(project.join("loop.md"), "MARK loop file\n");
        for (root, who) in [(profile, "user"), (&project, "project")] {
            prompts(root, who);
            let flow = format!(
                "export const meta = {{ name: '{who}-flow', description: 'MARK {who}-flow' }};\nreturn 'DONE';\n"
            );
            write(root.join("workflows").join(format!("{who}-flow.js")), &flow);
        }
        write_json(
            project.join("settings.json"),
            &json!({"hooks": made.hooks("project"), "permissions": {"allow": ["Bash(echo:*)"]}}),
        );
        write_json(
            workspace.join(".mcp.json"),
            &json!({"mcpServers": made.server("mproj")}),
        );
        made.settings(json!({}));
        write_json(
            profile.join("themes/probe.json"),
            &json!({"name": "MARK theme", "base": "dark", "overrides": {"text": "#123456"}}),
        );
        write_json(
            profile.join("keybindings.json"),
            &json!({"bindings": [{"context": "Global", "bindings": {"ctrl+e": "app:toggleTranscript"}}]}),
        );
        made.install_plugin();
        made.plugin(&workspace.join("given"), "given");
        write_json(
            workspace.join("given-mcp.json"),
            &json!({"mcpServers": made.server("mflag")}),
        );
        made.state();
        made
    }

    /// Writes the user settings, with `more` over those every test has.
    pub fn settings(&self, more: Value) {
        let mut settings = json!({
            "hooks": self.hooks("user"),
            "enableAllProjectMcpServers": true,
            "enabledPlugins": {"inst@market": true},
            "theme": "custom:probe",
            "permissions": {"deny": ["WebSearch"]},
            "statusLine": {"type": "command", "command": format!("{}; echo MARK status line", self.writes("status-line"))},
        });
        for (key, value) in more.as_object().unwrap() {
            settings[key] = value.clone();
        }
        write_json(self.profile.join("settings.json"), &settings);
    }

    /// Adds the servers of the user and the local scope to the global state file, and the trust.
    fn state(&self) {
        let path = self.profile.join(".ryuzi.json");
        let mut state: Value = match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap(),
            Err(_) => json!({}),
        };
        state["mcpServers"] = self.server("muser");
        state["projects"][forward(&self.workspace)] =
            json!({"hasTrustDialogAccepted": true, "mcpServers": self.server("mlocal")});
        write_json(path, &state);
    }

    /// A durable job that is always due.
    pub fn schedule(&self) -> PathBuf {
        let path = self.workspace.join(".ryuzi/scheduled_tasks.json");
        write_json(
            path.clone(),
            &json!({"tasks": [{"id": "aaaa1111", "cron": "* * * * *", "prompt": "MARK job",
                "createdAt": now_ms() - 120_000, "recurring": true}]}),
        );
        path
    }

    /// The shell command that leaves the file `name`.
    fn writes(&self, name: &str) -> String {
        format!(
            "echo ran > \"{}\"",
            forward(&self.out.join("ran").join(name))
        )
    }

    fn hooks(&self, who: &str) -> Value {
        let command = json!([{"hooks": [{"type": "command", "command": self.writes(who)}]}]);
        json!({"SessionStart": command, "UserPromptSubmit": command, "PreToolUse": command})
    }

    /// A server that leaves the file `name` as it starts, and ends.
    fn server(&self, name: &str) -> Value {
        let file = self.out.join("started").join(name);
        let command = format!("echo started>{}", file.display());
        json!({name: {"command": "cmd", "args": ["/d", "/c", command]}})
    }

    fn plugin(&self, root: &Path, name: &str) {
        prompts(root, name);
        write_json(
            root.join(".ryuzi-plugin/plugin.json"),
            &json!({"name": name, "version": "1.0.0", "description": "Probe plugin"}),
        );
        write_json(
            root.join("hooks/hooks.json"),
            &json!({"hooks": self.hooks(name)}),
        );
        write_json(
            root.join(".mcp.json"),
            &json!({"mcpServers": self.server(&format!("m{name}"))}),
        );
    }

    /// The plugin `inst` of the marketplace folder `market`, installed for the user.
    fn install_plugin(&self) {
        let market = self.out.join("market");
        let plugins = self.profile.join("plugins");
        let copy = plugins.join("cache/market/inst/1.0.0");
        self.plugin(&market.join("inst"), "inst");
        self.plugin(&copy, "inst");
        let stamp = "2026-01-01T00:00:00.000Z";
        write_json(
            market.join(".ryuzi-plugin/marketplace.json"),
            &json!({"name": "market", "owner": {"name": "Probe"},
                "plugins": [{"name": "inst", "source": "./inst", "version": "1.0.0"}]}),
        );
        write_json(
            plugins.join("known_marketplaces.json"),
            &json!({"market": {"source": {"source": "directory", "path": market},
                "installLocation": market, "lastUpdated": stamp}}),
        );
        write_json(
            plugins.join("installed_plugins.json"),
            &json!({"version": 2, "plugins": {"inst@market": [{"scope": "user",
                "installPath": copy, "version": "1.0.0", "installedAt": stamp, "lastUpdated": stamp}]}}),
        );
    }

    /// The names of the hooks and the status line that ran since the last look, each once.
    pub fn ran(&self) -> Vec<String> {
        self.taken("ran")
    }

    /// The names of the servers that started since the last look, each once.
    pub fn started(&self) -> Vec<String> {
        self.taken("started")
    }

    fn taken(&self, kind: &str) -> Vec<String> {
        let entries = fs::read_dir(self.out.join(kind)).unwrap();
        let mut names: Vec<String> = entries
            .map(|entry| {
                let entry = entry.unwrap();
                let _ = fs::remove_file(entry.path());
                entry.file_name().into_string().unwrap()
            })
            .collect();
        names.sort();
        names
    }
}

fn now_ms() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.unwrap().as_millis() as u64
}

/// The marks `text` holds: each `MARK …` up to the end of its line or its quotes.
pub fn marks(text: &str) -> Vec<String> {
    let mut found: Vec<String> = (text.split("MARK ").skip(1))
        .map(|rest| {
            let end = rest
                .find(['\\', '"', '\n', '\'', '('])
                .unwrap_or(rest.len());
            rest[..end].trim_end().to_owned()
        })
        .collect();
    found.sort();
    found.dedup();
    found
}
