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
/// system/init lists it as `c10-plugin@inline` with its absolute path and version, and loading
/// writes nothing to the profile. The comparator's four built-in plugins are its own catalog (ADR
/// 0046), so the list holds only the user's plugin, and their `plugins/store/` is its own too; the
/// fixture's `plugins/data/c10-plugin-inline/` comes with the plugin's hook's run (evidence
/// 8460b317-c0a0-413d-bac5-98d350b3115f: none for a hook that does not run), which is P30's.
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
    assert!(
        plugin_entries(&dirs).is_empty(),
        "{:?}",
        plugin_entries(&dirs)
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
/// nothing says so (differential 8460b317-c0a0-413d-bac5-98d350b3115f, user settings).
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
    let (text, records) = text_and_stream_json(&dirs, &[]);
    assert_eq!(
        (text.stdout.as_str(), text.stderr.as_str()),
        ("Mock reply.\n", "")
    );
    assert_eq!(records.init()["plugins"].array().len(), 1);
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
/// stays off; the cache and both JSON files stay, and nothing is reported.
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

    // Trusted, or enabled by the user's own file (alone, or with the Workspace's file enabling it
    // too), or given on the command line: no line.
    let quiet = [
        prepared(true, Some("settings.json"), false),
        prepared(false, None, true),
        prepared(false, Some("settings.json"), true),
        prepared(false, Some("settings.local.json"), true),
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

/// What a CLI form wrote: stdout, stderr and the exit status.
fn cli_output(dirs: &FreshDirs, argv: &[&str]) -> (String, String, Option<i32>) {
    let output = run(&mut command(dirs, argv));
    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
        output.status.code(),
    )
}

const ADD: [&str; 4] = ["plugin", "marketplace", "add", "./c10-market"];
const INSTALL: [&str; 3] = ["plugin", "install", "c10-plugin@c10-market"];

/// Gives the marketplace's plugin a manifest with `version`, or without one.
fn set_version(dirs: &FreshDirs, version: Option<&str>) {
    let manifest = dirs
        .workspace
        .join(r"c10-market\plugins\c10-plugin\.ryuzi-plugin\plugin.json");
    let version = version.map_or(String::new(), |version| {
        format!(", \"version\": {}", quote(version))
    });
    fs::write(manifest, format!("{{\"name\": \"c10-plugin\"{version}}}")).unwrap();
}

/// Batch B of evidence 2d8470be-a9e6-41ba-8299-52f8784963d2 (cases b01 to b05 and b13): an
/// install's copy is at `cache/{market}/{plugin}/{version}`, each part one plain folder name, so a
/// version that names parent folders stays inside the cache. The record keeps the version as the
/// manifest gives it, and a plugin without one is at `unknown`.
#[test]
fn an_install_copies_the_plugin_inside_the_cache() {
    let cases = [
        (Some("1.0.0+build"), "1.0.0-build", "1.0.0+build"),
        (
            Some(r"..\..\..\escaped"),
            "..-..-..-escaped",
            r"..\..\..\escaped",
        ),
        (Some(".."), "-", ".."),
        (Some("../../x/y"), "..-..-x-y", "../../x/y"),
        (None, "unknown", "unknown"),
    ];
    for (version, folder, recorded) in cases {
        let dirs = FreshDirs::new();
        write_market(&dirs.workspace);
        set_version(&dirs, version);
        cli(&dirs, &ADD, &[]);
        let workspace_before = dirs.entries("workspace");
        let installed = cli(&dirs, &INSTALL, &[]);
        assert_eq!(
            installed,
            "Installing plugin \"c10-plugin@c10-market\"...√ Successfully installed plugin: \
             c10-plugin@c10-market (scope: user)\n"
        );
        let profile = dirs.dir("config");
        let cache = profile
            .join(r"plugins\cache\c10-market\c10-plugin")
            .join(folder);
        let record =
            &plugin_file(&dirs, "installed_plugins.json")["plugins"]["c10-plugin@c10-market"][0];
        assert_eq!(
            record["installPath"].str(),
            cache.to_string_lossy(),
            "{version:?}"
        );
        assert_eq!(record["version"].str(), recorded, "{version:?}");
        assert!(
            cache.join(r".ryuzi-plugin\plugin.json").is_file(),
            "{version:?}"
        );
        // Nothing outside the cache gained an entry.
        let outside: Vec<String> = dirs
            .entries("config")
            .into_iter()
            .filter(|entry| !entry.starts_with("plugins/cache/"))
            .collect();
        assert_eq!(
            outside,
            [
                "plugins/",
                "plugins/installed_plugins.json",
                "plugins/known_marketplaces.json",
                "plugins/marketplaces/",
                "settings.json"
            ],
            "{version:?}"
        );
        let cached: Vec<String> = dirs
            .entries("config")
            .into_iter()
            .filter_map(|entry| Some(entry.strip_prefix("plugins/cache/")?.to_owned()))
            .filter(|entry| entry.matches('/').count() <= 3 && entry.ends_with('/'))
            .collect();
        assert_eq!(
            cached,
            [
                "c10-market/".to_owned(),
                "c10-market/c10-plugin/".to_owned(),
                format!("c10-market/c10-plugin/{folder}/"),
            ],
            "{version:?}"
        );
        assert_eq!(dirs.entries("workspace"), workspace_before, "{version:?}");
    }

    // Names with a dot: the marketplace's and the plugin's folders have '-' for it.
    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    let market = dirs
        .workspace
        .join(r"c10-market\.ryuzi-plugin\marketplace.json");
    let text = fs::read_to_string(&market).unwrap();
    let text = text.replace("\"c10-market\"", "\"my.market\"");
    fs::write(
        &market,
        text.replace("\"name\": \"c10-plugin\"", "\"name\": \"c10.plugin\""),
    )
    .unwrap();
    let manifest = dirs
        .workspace
        .join(r"c10-market\plugins\c10-plugin\.ryuzi-plugin\plugin.json");
    fs::write(
        manifest,
        "{\"name\": \"c10.plugin\", \"version\": \"0.0.1\"}",
    )
    .unwrap();
    cli(&dirs, &ADD, &[]);
    cli(&dirs, &["plugin", "install", "c10.plugin@my.market"], &[]);
    let cache = dirs
        .dir("config")
        .join(r"plugins\cache\my-market\c10-plugin\0.0.1");
    assert!(cache.join(r".ryuzi-plugin\plugin.json").is_file());
}

/// Batch B, cases b06 and b07: an `installed_plugins.json` that is not JSON, or JSON but not an
/// object, is kept byte for byte as `installed_plugins.unreadable.{date}.{first 12 hex digits of
/// its SHA-256}.kept`, and the file is written anew with only the new install; the install
/// succeeds. The digests are the comparator's names for the same bytes.
#[test]
fn an_unreadable_installed_plugins_file_is_kept_before_it_is_replaced() {
    let cases = [
        (
            "{\n  \"version\": 2,\n  \"plugins\": {\n    \"other@m\": [\n      {\n        \"scope\": \"user\",\n        \"installPath\": \"x\",\n        \"version\": \"1\"\n      }\n    ],\n  }\n}",
            "81d3455c55dd",
        ),
        ("[1, 2]", "3a316d6d3226"),
    ];
    for (bytes, digest) in cases {
        let dirs = FreshDirs::new();
        write_market(&dirs.workspace);
        cli(&dirs, &ADD, &[]);
        let plugins = dirs.dir("config").join("plugins");
        fs::write(plugins.join("installed_plugins.json"), bytes).unwrap();
        cli(&dirs, &INSTALL, &[]);

        let installed = plugin_file(&dirs, "installed_plugins.json");
        assert_eq!(
            names(&installed["plugins"]),
            ["c10-plugin@c10-market"],
            "{bytes}"
        );
        let date = &installed["plugins"]["c10-plugin@c10-market"][0]["installedAt"].str()[..10];
        let kept = plugins.join(format!("installed_plugins.unreadable.{date}.{digest}.kept"));
        assert_eq!(fs::read_to_string(&kept).unwrap(), bytes);
        let files: Vec<String> = common::entries_of(&plugins)
            .into_iter()
            .filter(|entry| !entry.contains('/'))
            .collect();
        assert_eq!(files.len(), 3, "{files:?}");
    }
}

/// Batch B, cases b08 and b09: a `known_marketplaces.json` that is not JSON refuses the add and
/// the install with the parser's words, exit status 1, and leaves every file as it was.
#[test]
fn an_unreadable_known_marketplaces_file_refuses_and_stays() {
    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    let plugins = dirs.dir("config").join("plugins");
    fs::create_dir_all(&plugins).unwrap();
    let known = "{\n  \"other\": {\"source\": {\"source\": \"directory\", \"path\": \"x\"}},\n}";
    fs::write(plugins.join("known_marketplaces.json"), known).unwrap();
    let before = dirs.entries("config");
    assert_eq!(
        cli_output(&dirs, &ADD),
        (
            "Adding marketplace…\n".to_owned(),
            "× Failed to add marketplace: Failed to load marketplace configuration: JSON Parse \
             error: Property name must be a string literal\n"
                .to_owned(),
            Some(1)
        )
    );
    assert_eq!(dirs.entries("config"), before);
    assert_eq!(
        fs::read_to_string(plugins.join("known_marketplaces.json")).unwrap(),
        known
    );

    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    cli(&dirs, &ADD, &[]);
    let plugins = dirs.dir("config").join("plugins");
    fs::write(plugins.join("known_marketplaces.json"), "{,}").unwrap();
    let before = dirs.entries("config");
    assert_eq!(
        cli_output(&dirs, &INSTALL),
        (
            "Installing plugin \"c10-plugin@c10-market\"...\n".to_owned(),
            "× Failed to install plugin \"c10-plugin@c10-market\": Failed to load marketplace \
             configuration: JSON Parse error: Expected '}'\n"
                .to_owned(),
            Some(1)
        )
    );
    assert_eq!(dirs.entries("config"), before);
    assert_eq!(
        fs::read_to_string(plugins.join("known_marketplaces.json")).unwrap(),
        "{,}"
    );
}

/// Batch B, cases b10, b11, b12 and b14 to b17: what the forms say when they change nothing, or
/// less than they would, with Ryuzi's names (ADR 0003, ADR 0046).
#[test]
fn the_plugin_forms_say_why_they_change_nothing() {
    // b14: an unknown plugin; b15: no marketplace added, and no profile folder made.
    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    let refused = |key: &str, name: &str| {
        (
            format!("Installing plugin \"{key}\"...\n"),
            format!(
                "× Failed to install plugin \"{key}\": Plugin \"{name}\" not found in marketplace \
                 \"c10-market\". Your local copy may be out of date — try `ryuzi plugin \
                 marketplace update c10-market`.\n"
            ),
            Some(1),
        )
    };
    assert_eq!(
        cli_output(&dirs, &INSTALL),
        refused("c10-plugin@c10-market", "c10-plugin")
    );
    assert!(plugin_entries(&dirs).is_empty());
    cli(&dirs, &ADD, &[]);
    let before = dirs.entries("config");
    assert_eq!(
        cli_output(&dirs, &["plugin", "install", "nope@c10-market"]),
        refused("nope@c10-market", "nope")
    );
    assert_eq!(dirs.entries("config"), before);

    // b17: the same marketplace again changes nothing.
    let known = fs::read(dirs.dir("config").join(r"plugins\known_marketplaces.json")).unwrap();
    assert_eq!(
        cli(&dirs, &ADD, &[]),
        "Adding marketplace…√ Marketplace 'c10-market' already on disk — declared in user \
         settings\n"
    );
    assert_eq!(dirs.entries("config"), before);
    let again = fs::read(dirs.dir("config").join(r"plugins\known_marketplaces.json")).unwrap();
    assert_eq!(again, known);

    // b16: a folder without a marketplace manifest, after the marketplaces folder is made.
    let dirs = FreshDirs::new();
    fs::create_dir(dirs.workspace.join("nothing")).unwrap();
    let manifest = dirs
        .workspace
        .join(r"nothing\.ryuzi-plugin\marketplace.json");
    assert_eq!(
        cli_output(&dirs, &["plugin", "marketplace", "add", "./nothing"]),
        (
            "Adding marketplace…\n".to_owned(),
            format!(
                "× Failed to add marketplace: Marketplace file not found at {}\n",
                manifest.display()
            ),
            Some(1)
        )
    );
    assert_eq!(plugin_entries(&dirs), ["plugins/", "plugins/marketplaces/"]);

    // b12: project settings that are not JSON refuse before anything is written.
    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    cli(&dirs, &ADD, &[]);
    let project = dirs.workspace.join(r".ryuzi\settings.json");
    fs::create_dir_all(project.parent().unwrap()).unwrap();
    fs::write(&project, "{").unwrap();
    let before = dirs.entries("config");
    let mut argv = INSTALL.to_vec();
    argv.extend(["--scope", "project"]);
    assert_eq!(
        cli_output(&dirs, &argv),
        (
            "Installing plugin \"c10-plugin@c10-market\"...\n".to_owned(),
            format!(
                "× Failed to install plugin \"c10-plugin@c10-market\": Failed to update settings: \
                 Invalid JSON syntax in settings file at {}\n",
                project.display()
            ),
            Some(1)
        )
    );
    assert_eq!(dirs.entries("config"), before);
    assert_eq!(fs::read_to_string(&project).unwrap(), "{");

    // b11: user settings that are JSON but not an object: installed, the file written back with
    // the value it holds, and a warning.
    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    cli(&dirs, &ADD, &[]);
    let user = dirs.dir("config").join("settings.json");
    fs::write(&user, "[]").unwrap();
    assert_eq!(
        cli(&dirs, &INSTALL, &[]),
        format!(
            "Installing plugin \"c10-plugin@c10-market\"...√ Successfully installed plugin: \
             c10-plugin@c10-market (scope: user)\n‼ {} does not load (it is not a JSON object), \
             so Ryuzi ignores the whole file, including anything this command wrote there. Fix \
             the file, then run this command again if its change is missing. If a newer Ryuzi \
             wrote the file, update Ryuzi instead.\n",
            user.display()
        )
    );
    assert_eq!(fs::read_to_string(&user).unwrap(), "[]\n");
    assert!(dirs
        .dir("config")
        .join(r"plugins\cache\c10-market\c10-plugin\0.0.1")
        .is_dir());

    // b10: a second install at the same scope changes nothing, not even the copy.
    let dirs = FreshDirs::new();
    add_and_install(&dirs, "user");
    let cache = dirs
        .dir("config")
        .join(r"plugins\cache\c10-market\c10-plugin\0.0.1");
    fs::write(cache.join("stale.txt"), "stale\n").unwrap();
    let source = dirs.workspace.join(r"c10-market\plugins\c10-plugin");
    fs::write(
        source.join(r"commands\hello.md"),
        "---\ndescription: Changed\n---\nChanged.\n",
    )
    .unwrap();
    let before = dirs.entries("config");
    let installed = fs::read(dirs.dir("config").join(r"plugins\installed_plugins.json")).unwrap();
    assert_eq!(
        cli(&dirs, &INSTALL, &[]),
        format!(
            "Installing plugin \"c10-plugin@c10-market\"...√ Plugin \"c10-plugin@c10-market\" is \
             already installed (scope: user) — it loads in place from {}, so edits there take \
             effect at the next session start or /reload-plugins\n",
            source.display()
        )
    );
    assert_eq!(dirs.entries("config"), before);
    let again = fs::read(dirs.dir("config").join(r"plugins\installed_plugins.json")).unwrap();
    assert_eq!(again, installed);
    assert_ne!(
        fs::read_to_string(cache.join(r"commands\hello.md")).unwrap(),
        "---\ndescription: Changed\n---\nChanged.\n"
    );
}

/// A copy that a fresh install replaces loses the files the plugin no longer has, and a linked
/// folder in the plugin is copied as a folder.
#[test]
fn an_install_replaces_a_stale_copy_whole() {
    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    cli(&dirs, &ADD, &[]);
    let cache = dirs
        .dir("config")
        .join(r"plugins\cache\c10-market\c10-plugin\0.0.1");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("stale.txt"), "stale\n").unwrap();
    let source = dirs.workspace.join(r"c10-market\plugins\c10-plugin");
    let linked = dirs.workspace.join("linked-agents");
    fs::create_dir(&linked).unwrap();
    fs::write(
        linked.join("helper.md"),
        "---\nname: helper\ndescription: Helps\n---\nHelp.\n",
    )
    .unwrap();
    let link = source.join("extra");
    #[cfg(windows)]
    let symlinked = std::os::windows::fs::symlink_dir(&linked, &link).is_ok();
    #[cfg(not(windows))]
    let symlinked = std::os::unix::fs::symlink(&linked, &link).is_ok();
    cli(&dirs, &INSTALL, &[]);

    assert!(!cache.join("stale.txt").exists());
    assert!(cache.join(r".ryuzi-plugin\plugin.json").is_file());
    if symlinked {
        assert!(cache.join(r"extra\helper.md").is_file());
        assert!(!fs::symlink_metadata(cache.join("extra"))
            .unwrap()
            .is_symlink());
    }
    // No partial copy is left beside it.
    let beside: Vec<String> = common::entries_of(cache.parent().unwrap())
        .into_iter()
        .filter(|entry| !entry.trim_end_matches('/').contains('/'))
        .collect();
    assert_eq!(beside, ["0.0.1/"]);
}
