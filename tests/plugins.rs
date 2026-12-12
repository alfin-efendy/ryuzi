//! Plugins (P28, ADR 0046): a `--plugin-dir` plugin in print mode, a directory marketplace's add
//! and install through the CLI forms, `enabledPlugins` in the settings files, and ADR 0052's
//! withheld plugin hooks and servers in an untrusted Workspace. They are checked against C10's
//! fixtures with the packaged binary and `tools/mock-provider` (seams S1, S3 and S5).

mod common;

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use common::json::{quote, Json};
use common::mock::MockProvider;
use common::FreshDirs;

const DUMMY_KEY: &str = "sk-ant-mock-not-a-real-key";
const MODEL: &str = "claude-opus-5-5";
const PROMPT: &str = "Reply with one line.";
const REPLY: &str = "Mock reply.";

/// The fixture's text with the comparator's plugin names in Ryuzi's (ADR 0046).
fn ryuzi_names(text: &str) -> String {
    text.replace(".claude-plugin", ".ryuzi-plugin")
        .replace("CLAUDE_PLUGIN_ROOT", "RYUZI_PLUGIN_ROOT")
        .replace("CLAUDE_PLUGIN_DATA", "RYUZI_PLUGIN_DATA")
}

/// The hook script the plugin's hook runs: it writes a marker beside the workspace, so a test
/// can tell that the hook ran.
const HOOK_SCRIPT: &str = "#!/bin/sh\necho ran > \"$RYUZI_PLUGIN_ROOT/../hook-ran\"\n";

/// Writes the plugin of plugin-dir-print.json into `dir` ('valid' or 'invalidManifest').
fn write_plugin(dir: &Path, contributions: &str) {
    let fixture = common::fixture("extensions/plugin-dir-print.json");
    let valid = &fixture["contributions"]["valid"];
    let Json::Object(files) = valid else {
        panic!("no valid contributions")
    };
    for (name, content) in files {
        let relative = ryuzi_names(name.strip_prefix("c10-plugin/").unwrap());
        let content = match relative.as_str() {
            "hooks/c10-hook.sh" => HOOK_SCRIPT.to_owned(),
            ".ryuzi-plugin/plugin.json" if contributions == "invalidManifest" => fixture
                ["contributions"]["invalidManifest"]["c10-plugin/.claude-plugin/plugin.json"]
                .str()
                .to_owned(),
            _ => ryuzi_names(content.str()),
        };
        let path = dir.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
}

/// Writes the directory marketplace of enabled-plugins-and-disable-all-hooks-print.json into
/// `workspace`, with the plugin as `plugins/c10-plugin`.
fn write_market(workspace: &Path) {
    let market = workspace.join("c10-market");
    let manifest = market.join(".ryuzi-plugin").join("marketplace.json");
    fs::create_dir_all(manifest.parent().unwrap()).unwrap();
    fs::write(
        manifest,
        "{\n  \"name\": \"c10-market\",\n  \"owner\": {\n    \"name\": \"C10 probe\"\n  },\n  \"plugins\": [\n    {\n      \"name\": \"c10-plugin\",\n      \"source\": \"./plugins/c10-plugin\",\n      \"description\": \"C10 probe plugin\"\n    }\n  ]\n}\n",
    )
    .unwrap();
    write_plugin(&market.join("plugins").join("c10-plugin"), "valid");
}

/// Marks `workspace` trusted in the profile's global state file, as the fixtures seed it.
fn trust(dirs: &FreshDirs) {
    let key = dirs.workspace.to_string_lossy().replace('\\', "/");
    fs::write(
        dirs.dir("config").join(".ryuzi.json"),
        format!(
            "{{\n  \"projects\": {{\n    {}: {{\n      \"hasTrustDialogAccepted\": true\n    }}\n  }}\n}}\n",
            quote(&key)
        ),
    )
    .unwrap();
}

/// The packaged binary in `dirs` with `argv`, the profile in the config directory, a dummy key and
/// the Model, behind the git egress guard.
fn command(dirs: &FreshDirs, argv: &[&str]) -> Command {
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", MODEL)
        .envs(dirs.git_guard());
    command
}

/// Runs `command` with stdin closed at once.
fn run(command: &mut Command) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch the packaged binary");
    let _ = child.stdin.take().unwrap().write_all(b"");
    child
        .wait_with_output()
        .expect("wait for the packaged binary")
}

/// One print run against the mock: stdout, stderr, exit status and the request bodies.
struct Print {
    stdout: String,
    stderr: String,
    code: Option<i32>,
    bodies: Vec<String>,
}

impl Print {
    fn new(dirs: &FreshDirs, argv: &[&str]) -> Print {
        let mock = MockProvider::start_with(dirs.harness(), &["--reply", REPLY]);
        let mut command = command(dirs, argv);
        command.env("ANTHROPIC_BASE_URL", mock.base_url());
        let output = run(&mut command);
        let bodies = mock
            .finish()
            .iter()
            .map(|request| request["bodyUtf8"].str().to_owned())
            .collect();
        Print {
            stdout: String::from_utf8(output.stdout).unwrap(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            code: output.status.code(),
            bodies,
        }
    }

    /// The system/init record of a stream-json run.
    fn init(&self) -> Json {
        let first = self.stdout.lines().next().expect("a record");
        let init = Json::parse(first);
        assert_eq!(init["subtype"].str(), "init", "{}", self.stdout);
        init
    }
}

/// A print run with `extra` arguments after the prompt, as text and as stream-json.
fn text_and_stream_json(dirs: &FreshDirs, extra: &[&str]) -> (Print, Print) {
    let mut text = vec!["-p", PROMPT];
    text.extend(extra);
    let mut records = text.clone();
    records.extend(["--output-format", "stream-json", "--verbose"]);
    (Print::new(dirs, &text), Print::new(dirs, &records))
}

/// The member names of an object, in order.
fn names(value: &Json) -> Vec<String> {
    match value {
        Json::Object(members) => members.iter().map(|(name, _)| name.clone()).collect(),
        other => panic!("not an object: {other:?}"),
    }
}

/// The profile's entries under `plugins/`.
fn plugin_entries(dirs: &FreshDirs) -> Vec<String> {
    dirs.entries("config")
        .into_iter()
        .filter(|entry| entry.starts_with("plugins/"))
        .collect()
}

fn plugin_entry(name: &str, path: &Path, source: &str, version: &str) -> Json {
    let text = |value: &str| Json::String(value.to_owned());
    Json::Object(vec![
        ("name".into(), text(name)),
        ("path".into(), text(&path.to_string_lossy())),
        ("source".into(), text(source)),
        ("version".into(), text(version)),
    ])
}

/// plugin-dir-print.json, cases 'valid plugin, text' and 'valid plugin, stream-json' (evidence
/// 9375433b-0a6a-4064-828c-7fec6197e08a): the plugin loads without a word on stdout or stderr,
/// system/init lists it as `c10-plugin@inline` with its absolute path and version, and the
/// profile gains its empty data directory. The comparator's four built-in plugins are its own
/// catalog (ADR 0046), so the list holds only the user's plugin.
#[test]
fn plugin_dir_lists_the_plugin_in_system_init() {
    let fixture = common::fixture("extensions/plugin-dir-print.json");
    let dirs = FreshDirs::new();
    trust(&dirs);
    write_plugin(&dirs.workspace.join("c10-plugin"), "valid");
    let (text, records) = text_and_stream_json(&dirs, &["--plugin-dir", "./c10-plugin"]);

    let expected = &fixture["cases"][0]["expect"];
    assert_eq!(text.stdout, expected["stdoutUtf8"].str());
    assert_eq!(text.stderr, expected["stderrUtf8"].str());
    assert_eq!(text.code, Some(0));
    assert_eq!(records.stderr, "");
    assert_eq!(records.code, Some(0), "{}", records.stdout);
    let init = records.init();
    let measured = &fixture["cases"][1]["expect"]["init"]["plugins"][0];
    let path = dirs.workspace.join("c10-plugin");
    assert_eq!(
        init["plugins"],
        Json::Array(vec![plugin_entry(
            measured["name"].str(),
            &path,
            measured["source"].str(),
            measured["version"].str(),
        )])
    );
    assert_eq!(init.get("plugin_errors"), None);
    assert_eq!(
        plugin_entries(&dirs),
        [
            "plugins/",
            "plugins/data/",
            "plugins/data/c10-plugin-inline/"
        ]
    );
    // Nothing of the plugin reaches the request: its skill listing waits for the Skill tool and
    // its hook line for P30.
    for body in text.bodies.iter().chain(&records.bodies) {
        assert!(!body.contains("c10-plugin"), "{body}");
    }
    assert!(!dirs.workspace.join("hook-ran").exists());
}

/// plugin-dir-print.json, cases 'invalid manifest, text' and 'invalid manifest, stream-json': a
/// manifest that is not valid JSON loads nothing of the plugin and says so only in system/init's
/// plugin_errors, after plugins and before capabilities; the turn proceeds.
#[test]
fn an_invalid_manifest_is_reported_only_in_plugin_errors() {
    let fixture = common::fixture("extensions/plugin-dir-print.json");
    let dirs = FreshDirs::new();
    trust(&dirs);
    write_plugin(&dirs.workspace.join("c10-plugin"), "invalidManifest");
    let (text, records) = text_and_stream_json(&dirs, &["--plugin-dir", "./c10-plugin"]);

    let expected = &fixture["cases"][2]["expect"];
    assert_eq!(text.stdout, expected["stdoutUtf8"].str());
    assert_eq!(text.stderr, expected["stderrUtf8"].str());
    assert_eq!(text.code, Some(0));
    assert_eq!(records.stderr, "");
    assert_eq!(records.code, Some(0), "{}", records.stdout);
    let init = records.init();
    assert_eq!(init["plugins"], Json::Array(Vec::new()));
    let ws = dirs.workspace.to_string_lossy().into_owned();
    let measured = &fixture["cases"][3]["expect"]["init"]["plugin_errors"][0];
    let manifest = ryuzi_names(&measured["message"].str().replace("{ws}", &ws));
    assert_eq!(
        init["plugin_errors"],
        Json::Array(vec![Json::Object(vec![
            ("plugin".into(), measured["plugin"].clone()),
            ("type".into(), measured["type"].clone()),
            ("message".into(), Json::String(manifest)),
            (
                "path".into(),
                Json::String(measured["path"].str().replace("{ws}", &ws))
            ),
        ])])
    );
    let order = names(&init);
    let at = |name: &str| order.iter().position(|member| member == name).unwrap();
    assert_eq!(at("plugin_errors"), at("plugins") + 1);
    assert_eq!(at("capabilities"), at("plugin_errors") + 1);
    assert!(
        plugin_entries(&dirs).is_empty(),
        "{:?}",
        plugin_entries(&dirs)
    );
}

/// enabled-plugins-and-disable-all-hooks-print.json, case 'enabledPlugins false for the
/// --plugin-dir plugin, in user or in project settings' (evidence
/// fedb55db-788e-410f-a822-dbdb89cd59ac): the plugin does not load, leaves no data directory, and
/// nothing says so.
#[test]
fn enabled_plugins_false_unloads_a_plugin_dir_plugin() {
    let settings = "{\"enabledPlugins\": {\"c10-plugin@inline\": false}}";
    for file in ["user", "project"] {
        let dirs = FreshDirs::new();
        trust(&dirs);
        write_plugin(&dirs.workspace.join("c10-plugin"), "valid");
        let path = match file {
            "user" => dirs.dir("config").join("settings.json"),
            _ => dirs.workspace.join(".ryuzi").join("settings.json"),
        };
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, settings).unwrap();
        let (text, records) = text_and_stream_json(&dirs, &["--plugin-dir", "./c10-plugin"]);

        assert_eq!(
            (text.stdout.as_str(), text.code),
            ("Mock reply.\n", Some(0))
        );
        assert_eq!(text.stderr, "", "{file}");
        assert_eq!(records.stderr, "", "{file}");
        let init = records.init();
        assert_eq!(init["plugins"], Json::Array(Vec::new()), "{file}");
        assert_eq!(init.get("plugin_errors"), None, "{file}");
        assert!(plugin_entries(&dirs).is_empty(), "{file}");
    }
}

/// Runs a CLI form in `dirs` and returns its stdout after checking stderr and the exit status.
fn cli(dirs: &FreshDirs, argv: &[&str], extra: &[(&str, &str)]) -> String {
    let mut command = command(dirs, argv);
    command.envs(extra.iter().copied());
    let output = run(&mut command);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{argv:?}");
    assert_eq!(output.status.code(), Some(0), "{argv:?}: {stdout}");
    stdout
}

/// Adds the workspace's marketplace and installs its plugin at `scope` through the CLI forms.
fn add_and_install(dirs: &FreshDirs, scope: &str) -> (String, String) {
    write_market(&dirs.workspace);
    let added = cli(dirs, &["plugin", "marketplace", "add", "./c10-market"], &[]);
    let installed = cli(
        dirs,
        &[
            "plugin",
            "install",
            "c10-plugin@c10-market",
            "--scope",
            scope,
        ],
        &[],
    );
    (added, installed)
}

/// A JSON file of the profile's `plugins/` folder, parsed.
fn plugin_file(dirs: &FreshDirs, name: &str) -> Json {
    Json::parse(&fs::read_to_string(dirs.dir("config").join("plugins").join(name)).unwrap())
}

/// enabled-plugins-and-disable-all-hooks-print.json, case 'marketplace install from the CLI'
/// (`prep` and `afterPrep`), with the project-scope files of
/// plugin-marketplace-install-remove-120x40.json's launch 1 (evidence
/// 8c5d0110-2db1-4335-b36e-52ee2dbb2094): what each form prints and writes, the tick by the
/// terminal the comparator's figures assume (√ without WT_SESSION, ✔ with it), and the plugin
/// loading afterwards from the marketplace's source directory.
#[test]
fn marketplace_add_and_install_write_the_plugin_records() {
    let fixture = common::fixture("extensions/enabled-plugins-and-disable-all-hooks-print.json");
    let case = &fixture["cases"][7];
    let dirs = FreshDirs::new();
    trust(&dirs);
    let (added, installed) = add_and_install(&dirs, "user");
    assert_eq!(added, case["prep"][0]["stdoutUtf8"].str());
    assert_eq!(installed, case["prep"][1]["stdoutUtf8"].str());

    let ws = dirs.workspace.to_string_lossy().into_owned();
    let profile = dirs.dir("config").to_string_lossy().into_owned();
    let user = fs::read_to_string(dirs.dir("config").join("settings.json")).unwrap();
    let after = &case["afterPrep"];
    assert_eq!(
        user,
        after["userSettings"]
            .str()
            .replace("{ws}", &ws.replace('\\', "\\\\"))
    );
    let market = plugin_file(&dirs, "known_marketplaces.json");
    assert_eq!(names(&market), ["c10-market"]);
    let entry = &market["c10-market"];
    assert_eq!(names(entry), ["source", "installLocation", "lastUpdated"]);
    assert_eq!(entry["source"]["source"].str(), "directory");
    assert_eq!(entry["source"]["path"].str(), format!(r"{ws}\c10-market"));
    assert_eq!(entry["installLocation"].str(), format!(r"{ws}\c10-market"));
    assert_iso_time(entry["lastUpdated"].str());
    let records = plugin_file(&dirs, "installed_plugins.json");
    assert_eq!(records["version"].integer(), 2);
    let record = &records["plugins"]["c10-plugin@c10-market"][0];
    assert_eq!(
        names(record),
        [
            "scope",
            "installPath",
            "version",
            "installedAt",
            "lastUpdated"
        ]
    );
    assert_eq!(record["scope"].str(), "user");
    let cache = format!(r"{profile}\plugins\cache\c10-market\c10-plugin\0.0.1");
    assert_eq!(record["installPath"].str(), cache);
    assert_eq!(record["version"].str(), "0.0.1");
    let copied = common::entries_of(Path::new(&cache));
    let source = common::entries_of(&dirs.workspace.join(r"c10-market\plugins\c10-plugin"));
    assert_eq!(copied, source);
    assert!(common::entries_of(&dirs.dir("config").join(r"plugins\marketplaces")).is_empty());

    // Loaded at the next launch, from the marketplace's source directory.
    let (_, records) = text_and_stream_json(&dirs, &[]);
    assert_eq!(
        records.init()["plugins"],
        Json::Array(vec![plugin_entry(
            "c10-plugin",
            &dirs.workspace.join(r"c10-market\plugins\c10-plugin"),
            "c10-plugin@c10-market",
            "0.0.1",
        )])
    );
    assert!(plugin_entries(&dirs).contains(&"plugins/data/c10-plugin-c10-market/".to_owned()));

    // Project scope: the project settings file, with the user settings left alone, and the
    // record's projectPath; the tick of a Unicode terminal.
    let dirs = FreshDirs::new();
    trust(&dirs);
    write_market(&dirs.workspace);
    let wt = [("WT_SESSION", "00000000-0000-0000-0000-000000000000")];
    let added = cli(
        &dirs,
        &["plugin", "marketplace", "add", "./c10-market"],
        &wt,
    );
    assert_eq!(
        added,
        "Adding marketplace…✔ Successfully added marketplace: c10-market (declared in user settings)\n"
    );
    let installed = cli(
        &dirs,
        &[
            "plugin",
            "install",
            "c10-plugin@c10-market",
            "--scope",
            "project",
        ],
        &[],
    );
    assert_eq!(
        installed,
        "Installing plugin \"c10-plugin@c10-market\"...√ Successfully installed plugin: c10-plugin@c10-market (scope: project)\n"
    );
    let launch = common::fixture("extensions/plugin-marketplace-install-remove-120x40.json");
    let files = &launch["launches"][0]["steps"][2]["files"];
    let project = fs::read_to_string(dirs.workspace.join(r".ryuzi\settings.json")).unwrap();
    let measured = files["workspace"].str();
    assert_eq!(
        project,
        measured
            .strip_prefix(".claude/settings.json created: ")
            .unwrap()
    );
    let user = Json::parse(&fs::read_to_string(dirs.dir("config").join("settings.json")).unwrap());
    assert_eq!(names(&user), ["extraKnownMarketplaces"]);
    let records = plugin_file(&dirs, "installed_plugins.json");
    let record = &records["plugins"]["c10-plugin@c10-market"][0];
    assert_eq!(
        names(record),
        [
            "scope",
            "installPath",
            "version",
            "installedAt",
            "lastUpdated",
            "projectPath"
        ]
    );
    assert_eq!(record["scope"].str(), "project");
    assert_eq!(
        record["projectPath"].str(),
        dirs.workspace.to_string_lossy()
    );
    let (text, _) = text_and_stream_json(&dirs, &[]);
    assert_eq!(
        (text.stdout.as_str(), text.stderr.as_str()),
        ("Mock reply.\n", "")
    );
    assert!(plugin_entries(&dirs).contains(&"plugins/data/c10-plugin-c10-market/".to_owned()));
}

/// An ISO 8601 UTC time with milliseconds, as JavaScript's toISOString writes it.
fn assert_iso_time(text: &str) {
    let bytes = text.as_bytes();
    assert_eq!(bytes.len(), 24, "{text}");
    for (at, mark) in [
        (4, b'-'),
        (7, b'-'),
        (10, b'T'),
        (13, b':'),
        (16, b':'),
        (19, b'.'),
        (23, b'Z'),
    ] {
        assert_eq!(bytes[at], mark, "{text}");
    }
}

/// The same case's variants: which settings load the user-installed plugin. A project true loads
/// it when the user entry is absent, a project false overrides a user true, and with no entry it
/// stays off; an unloaded plugin leaves no data directory, and nothing is reported.
#[test]
fn enabled_plugins_decide_whether_an_installed_plugin_loads() {
    let extra = "\"extraKnownMarketplaces\": {\"c10-market\": {\"source\": {\"source\": \"directory\", \"path\": \"{path}\"}}}";
    let variants = [
        ("{\"c10-plugin@c10-market\": true}", None, true),
        ("{\"c10-plugin@c10-market\": false}", None, false),
        (
            "{\"c10-plugin@c10-market\": true}",
            Some("{\"enabledPlugins\": {\"c10-plugin@c10-market\": false}}"),
            false,
        ),
        (
            "{}",
            Some("{\"enabledPlugins\": {\"c10-plugin@c10-market\": true}}"),
            true,
        ),
        ("{}", None, false),
    ];
    for (user, project, loaded) in variants {
        let context = format!("user {user}, project {project:?}");
        let dirs = FreshDirs::new();
        trust(&dirs);
        add_and_install(&dirs, "user");
        let path = format!(r"{}\c10-market", dirs.workspace.display()).replace('\\', "\\\\");
        fs::write(
            dirs.dir("config").join("settings.json"),
            format!(
                "{{{}, \"enabledPlugins\": {user}}}",
                extra.replace("{path}", &path)
            ),
        )
        .unwrap();
        if let Some(project) = project {
            fs::create_dir_all(dirs.workspace.join(".ryuzi")).unwrap();
            fs::write(dirs.workspace.join(r".ryuzi\settings.json"), project).unwrap();
        }
        let (text, records) = text_and_stream_json(&dirs, &[]);

        assert_eq!(text.stdout, "Mock reply.\n", "{context}");
        assert_eq!(
            (text.stderr.as_str(), records.stderr.as_str()),
            ("", ""),
            "{context}"
        );
        assert_eq!((text.code, records.code), (Some(0), Some(0)), "{context}");
        let listed = records.init()["plugins"].array().len();
        assert_eq!(listed, usize::from(loaded), "{context}");
        let data =
            plugin_entries(&dirs).contains(&"plugins/data/c10-plugin-c10-market/".to_owned());
        assert_eq!(data, loaded, "{context}");
        for file in ["known_marketplaces.json", "installed_plugins.json"] {
            assert!(
                dirs.dir("config").join("plugins").join(file).is_file(),
                "{context}"
            );
        }
    }
}

/// ADR 0052 and its Consequence for P28 (D54): in print mode, a plugin that only an untrusted
/// Workspace's own files enable contributes no hook and starts no server there, with one stderr
/// line per kind in the form of ADR 0005's notices; the run goes on as without them. A trusted
/// Workspace, a value in the user's own file and a `--plugin-dir` plugin are not withheld.
#[test]
fn an_untrusted_workspace_withholds_the_hooks_and_servers_of_a_plugin_it_enables() {
    let enable = "{\"enabledPlugins\": {\"c10-plugin@c10-market\": true}}";
    let server = "{\"mcpServers\": {\"c10-peer\": {\"command\": \"c10-no-such-server\"}}}";
    let prepared = |trusted: bool, project: Option<&str>, user_enables: bool| {
        let dirs = FreshDirs::new();
        if trusted {
            trust(&dirs);
        }
        add_and_install(&dirs, "user");
        fs::write(
            dirs.workspace
                .join(r"c10-market\plugins\c10-plugin\.mcp.json"),
            server,
        )
        .unwrap();
        if !user_enables {
            let file = dirs.dir("config").join("settings.json");
            let settings = fs::read_to_string(&file).unwrap();
            fs::write(&file, settings.replace(": true", ": false")).unwrap();
        }
        if let Some(name) = project {
            fs::create_dir_all(dirs.workspace.join(".ryuzi")).unwrap();
            fs::write(dirs.workspace.join(".ryuzi").join(name), enable).unwrap();
        }
        dirs
    };

    for (file, name) in [
        (".ryuzi/settings.json", "settings.json"),
        (".ryuzi/settings.local.json", "settings.local.json"),
    ] {
        let dirs = prepared(false, Some(name), false);
        let (text, records) = text_and_stream_json(&dirs, &[]);
        let key = dirs.workspace.to_string_lossy().replace('\\', "/");
        let state = dirs.dir("config").join(".ryuzi.json");
        let remedy = format!(
            "this workspace has not been trusted. Run Ryuzi interactively here once and accept \
             the trust dialog, or set projects[{}].hasTrustDialogAccepted: true in {}.",
            quote(&key),
            state.display()
        );
        let expected = format!(
            "Ignoring 1 hook from plugin c10-plugin@c10-market, which {file} enables: {remedy}\n\
             Ignoring 1 MCP server from plugin c10-plugin@c10-market, which {file} enables: \
             {remedy}\n"
        );
        assert_eq!(text.stderr, expected, "{file}");
        assert_eq!(records.stderr, expected, "{file}");
        assert_eq!(
            (text.stdout.as_str(), text.code),
            ("Mock reply.\n", Some(0)),
            "{file}"
        );
        assert_eq!(records.init()["plugins"].array().len(), 1, "{file}");
        assert!(!dirs.workspace.join(r"c10-market\plugins\hook-ran").exists());
        assert!(!state.exists(), "{file}: a trust record was written");
    }

    // Trusted, or enabled by the user's own file, or given on the command line: no line.
    let quiet = [
        prepared(true, Some("settings.json"), false),
        prepared(false, None, true),
    ];
    for dirs in &quiet {
        let (text, _) = text_and_stream_json(dirs, &[]);
        assert_eq!(
            (text.stdout.as_str(), text.stderr.as_str()),
            ("Mock reply.\n", "")
        );
    }
    let dirs = FreshDirs::new();
    write_plugin(&dirs.workspace.join("c10-plugin"), "valid");
    let (text, _) = text_and_stream_json(&dirs, &["--plugin-dir", "./c10-plugin"]);
    assert_eq!(
        (text.stdout.as_str(), text.stderr.as_str()),
        ("Mock reply.\n", "")
    );
}
