//! Plugins (ADR 0046): a `--plugin-dir` plugin in print mode, a directory marketplace's add
//! and install through the CLI forms, `enabledPlugins` in the settings files, and ADR 0052's
//! withheld plugin hooks and servers in an untrusted Workspace. They are checked against the plugin fixtures'
//! fixtures with the packaged binary and `tools/mock-provider` (seams S1, S3 and S5).

mod common;

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use common::json::{quote, Json};
use common::mock::MockProvider;
use common::plugin::{ryuzi_names, write_market, write_plugin};
use common::FreshDirs;

const DUMMY_KEY: &str = "sk-ant-mock-not-a-real-key";
const MODEL: &str = "claude-opus-5-5";
const PROMPT: &str = "Reply with one line.";
const REPLY: &str = "Mock reply.";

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
/// creates the data directory when the plugin's UserPromptSubmit hook runs. The comparator's
/// four built-in plugins are its own catalog (ADR 0046), so the list holds only the user's plugin.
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
    let registration = &fixture["cases"][1]["expect"]["init"];
    let measured = &registration["plugins"][0];
    // The bundled deep-research workflow, the plugin's entries, then the bundled /loop, which the
    // comparator lists after them (fixtures/background/loop-print.json).
    let (bundled, own) = init["slash_commands"].array().split_last().unwrap();
    assert_eq!(own, &registration["slash_commandsStart"].array()[..3]);
    assert_eq!(bundled.str(), "loop");
    assert_eq!(
        init["skills"].array(),
        &registration["skillsStart"].array()[..2]
    );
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
    assert!(dirs
        .dir("config")
        .join("plugins/data/c10-plugin-inline")
        .is_dir());
    // plugin-dir-print.json, expected.valid.request.systemRoleMessage, lists both
    // contributions. This plugin has no .mcp.json, so it adds no servers or deferred tools.
    assert!(init["mcp_servers"].array().is_empty());
    for body in text.bodies.iter().chain(&records.bodies) {
        assert!(body.contains("c10-plugin:hello:"), "{body}");
        assert!(body.contains("c10-plugin:c10-plugin-skill:"), "{body}");
        assert!(!body.contains("mcp__plugin_c10-plugin_"), "{body}");
    }
    assert!(dirs.workspace.join("hook-ran").is_file());
}

#[test]
fn manifest_folder_fallback_and_precedence() {
    let dirs = FreshDirs::new();
    for folder in ["fallback", "both"] {
        let root = dirs.workspace.join(folder);
        fs::create_dir_all(root.join(".claude-plugin")).unwrap();
        fs::write(
            root.join(".claude-plugin/plugin.json"),
            r#"{"name":"original"}"#,
        )
        .unwrap();
    }
    write_plugin(&dirs.workspace.join("both"), "valid");
    let (_, records) =
        text_and_stream_json(&dirs, &["--plugin-dir", "fallback", "--plugin-dir", "both"]);
    let init = records.init();
    assert_eq!(init["plugins"][0]["source"].str(), "original@inline");
    assert_eq!(init["plugins"][1]["source"].str(), "c10-plugin@inline");
    assert_eq!(init.get("plugin_errors"), None);
}

#[test]
fn marketplace_and_install_read_fallback_manifests() {
    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    set_version(&dirs, Some("2.3.4"));
    let market = dirs.workspace.join("c10-market");
    for dir in [&market, &market.join("plugins/c10-plugin")] {
        fs::rename(dir.join(".ryuzi-plugin"), dir.join(".claude-plugin")).unwrap();
    }
    cli(&dirs, &ADD, &[]);
    cli(&dirs, &INSTALL, &[]);
    let installed = plugin_file(&dirs, "installed_plugins.json");
    assert_eq!(
        installed["plugins"]["c10-plugin@c10-market"][0]["version"].str(),
        "2.3.4"
    );
}

#[test]
fn invalid_manifests_contribute_nothing() {
    let fixture = common::fixture("extensions/plugin-dir-manifest-errors-print.json");
    let files = &fixture["contributions"]["manifest-encoding"];
    let measured = &fixture["cases"][6]["expect"]["init"]["plugin_errors"];
    let dirs = FreshDirs::new();
    let mut args = vec!["-p", PROMPT, "--output-format", "stream-json", "--verbose"];
    for folder in ["enc-10", "enc-11", "enc-12", "directory"] {
        let root = dirs.workspace.join(folder);
        write_plugin(&root, "valid");
        fs::rename(root.join(".ryuzi-plugin"), root.join(".claude-plugin")).unwrap();
        fs::create_dir(root.join(".ryuzi-plugin")).unwrap();
        let manifest = root.join(".ryuzi-plugin/plugin.json");
        if folder == "directory" {
            fs::create_dir(manifest).unwrap();
        } else {
            let key = format!("{folder}/.claude-plugin/plugin.json");
            fs::write(manifest, files[key.as_str()].str()).unwrap();
        }
        fs::write(
            root.join("hooks/hooks.json"),
            r#"{"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"echo ran >> hook-ran"}]}]}}"#,
        ).unwrap();
        args.extend(["--plugin-dir", folder]);
    }
    let records = Print::new(&dirs, &args);
    assert!(!dirs.workspace.join("hook-ran").exists());
    let init = records.init();
    assert!(init["plugins"].array().is_empty());
    // The bundled ones alone: the deep-research workflow and /loop.
    assert_eq!(init["skills"].strings(), ["deep-research"]);
    assert_eq!(init["slash_commands"].strings(), ["deep-research", "loop"]);
    let errors = init["plugin_errors"].array();
    assert_eq!(errors.len(), 4);
    for (i, error) in errors.iter().enumerate() {
        assert_eq!(error["plugin"].str(), format!("inline[{i}]"));
        assert_eq!(error["type"].str(), "generic-error");
        if i < 3 {
            assert!(error["message"]
                .str()
                .ends_with(measured[i + 3]["message"]["detail"].str()));
        }
    }
}

#[test]
fn disabling_slash_commands_keeps_only_plugin_metadata() {
    let dirs = FreshDirs::new();
    write_plugin(&dirs.workspace.join("c10-plugin"), "valid");
    let records = Print::new(
        &dirs,
        &[
            "-p",
            PROMPT,
            "--plugin-dir",
            "./c10-plugin",
            "--disable-slash-commands",
            "--output-format",
            "stream-json",
            "--verbose",
        ],
    );
    let init = records.init();
    assert_eq!(init["plugins"][0]["source"].str(), "c10-plugin@inline");
    assert!(init["skills"].array().is_empty());
    assert!(init["slash_commands"].array().is_empty());
    assert!(!records.bodies[0].contains("c10-plugin:hello:"));
}

/// Manifest identity follows plugin-dir-manifest-errors-print.json (manifest-encoding).
/// The mock exercises Ryuzi's qualified Skill call after the recorded registration.
#[test]
fn qualified_plugin_skill_loads_from_its_directory() {
    let dirs = FreshDirs::new();
    let root = dirs.workspace.join("enc-01");
    write_plugin(&root, "valid");
    fs::write(
        root.join(".ryuzi-plugin/plugin.json"),
        r#"{"name":"enc-01-base","version":"1.0.0"}"#,
    )
    .unwrap();
    let queue = dirs.harness().join("skill.sse");
    fs::write(
        &queue,
        common::mock::tool_use_script(
            "msg_skill",
            "load",
            "Skill",
            r#"{"skill":"enc-01-base:c10-plugin-skill"}"#,
        ),
    )
    .unwrap();
    let mock =
        MockProvider::start_with(dirs.harness(), &["--queue-events", queue.to_str().unwrap()]);
    let mut cmd = command(&dirs, &["-p", PROMPT, "--plugin-dir", "./enc-01"]);
    let output = run(cmd.env("ANTHROPIC_BASE_URL", mock.base_url()));
    assert!(output.status.success(), "{output:?}");
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    let first = Json::parse(requests[0]["bodyUtf8"].str());
    let listing = first["messages"][1]["content"][0]["text"].str();
    assert!(listing.contains("- enc-01-base:hello: (enc-01-base) Say hello from the C10 plugin"));
    assert!(listing.contains(
        "- enc-01-base:c10-plugin-skill: (enc-01-base) C10 plugin skill for registration checks"
    ));
    let next = Json::parse(requests[1]["bodyUtf8"].str());
    let base = root.join("skills").join("c10-plugin-skill");
    assert_eq!(
        next["messages"][3]["content"][1]["text"].str(),
        format!(
            "Base directory for this skill: {}\n\nAnswer with the words c10 plugin skill.\n",
            base.display()
        )
    );
}

/// plugin-dir-print.json, cases 'invalid manifest, text' and 'invalid manifest, stream-json': a
/// manifest that is not valid JSON loads nothing of the plugin and says so only in system/init's
/// plugin_errors, after plugins and before capabilities; the turn proceeds.
#[test]
#[cfg(windows)]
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
    assert_eq!(init["skills"].strings(), ["deep-research"]);
    assert_eq!(init["slash_commands"].strings(), ["deep-research", "loop"]);
    // The message shows the Workspace's path by the display rule (runs of spaces as one, a cut
    // at 500 UTF-16 units), which src/domain/plugin.rs checks; here the measured words around
    // it are compared, so the test root's letters and length do not decide the outcome.
    let ws = dirs.workspace.to_string_lossy().into_owned();
    let measured = &fixture["cases"][3]["expect"]["init"]["plugin_errors"][0];
    let words = ryuzi_names(measured["message"].str());
    let (before, after) = words.split_once("{ws}").unwrap();
    let errors = init["plugin_errors"].array();
    assert_eq!(errors.len(), 1, "{:?}", init["plugin_errors"]);
    let error = &errors[0];
    assert_eq!(names(error), ["plugin", "type", "message", "path"]);
    assert_eq!(error["plugin"], measured["plugin"]);
    assert_eq!(error["type"], measured["type"]);
    assert_eq!(
        error["path"],
        Json::String(measured["path"].str().replace("{ws}", &ws))
    );
    let message = error["message"].str();
    assert!(message.starts_with(before), "{message}");
    let shown = message.strip_prefix("Failed to load plugin: ").unwrap();
    match shown.encode_utf16().count() {
        501 => assert!(shown.ends_with('…'), "{message}"),
        _ => assert!(message.ends_with(after), "{message}"),
    }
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
        assert_eq!(init["skills"].strings(), ["deep-research"]);
        assert_eq!(init["slash_commands"].strings(), ["deep-research", "loop"]);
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
#[cfg(windows)]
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
    let source = common::entries_of(
        &dirs
            .workspace
            .join("c10-market")
            .join("plugins")
            .join("c10-plugin"),
    );
    assert_eq!(copied, source);
    assert!(
        common::entries_of(&dirs.dir("config").join("plugins").join("marketplaces")).is_empty()
    );

    // Loaded at the next launch, from the marketplace's source directory.
    let (_, records) = text_and_stream_json(&dirs, &[]);
    assert_eq!(
        records.init()["plugins"],
        Json::Array(vec![plugin_entry(
            "c10-plugin",
            &dirs
                .workspace
                .join("c10-market")
                .join("plugins")
                .join("c10-plugin"),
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
    let project = fs::read_to_string(dirs.workspace.join(".ryuzi").join("settings.json")).unwrap();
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
            fs::write(dirs.workspace.join(".ryuzi").join("settings.json"), project).unwrap();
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

/// ADR 0052 and its Consequence for plugins (D54): in print mode, a plugin that only an untrusted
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
                .join("c10-market")
                .join("plugins")
                .join("c10-plugin")
                .join(".mcp.json"),
            server,
        )
        .unwrap();
        // Exercise the event print mode runs for inline plugins, too (ADR 0052).
        let hooks = dirs
            .workspace
            .join("c10-market/plugins/c10-plugin/hooks/hooks.json");
        let contents = fs::read_to_string(&hooks).unwrap();
        fs::write(hooks, contents.replace("UserPromptSubmit", "SessionStart")).unwrap();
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
            "Ignoring 1 hook from {file}: {remedy}\n\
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
        assert!(!dirs
            .workspace
            .join("c10-market")
            .join("plugins")
            .join("hook-ran")
            .exists());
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
        assert!(dirs.workspace.join("c10-market/plugins/hook-ran").is_file());
    }
    let dirs = FreshDirs::new();
    write_plugin(&dirs.workspace.join("c10-plugin"), "valid");
    let (text, _) = text_and_stream_json(&dirs, &["--plugin-dir", "./c10-plugin"]);
    assert_eq!(
        (text.stdout.as_str(), text.stderr.as_str()),
        ("Mock reply.\n", "")
    );
}

#[test]
fn plugin_hook_count_includes_direct_and_installed_commands_once() {
    let dirs = FreshDirs::new();
    add_and_install(&dirs, "project");
    let file = dirs.workspace.join(".ryuzi/settings.json");
    let mut settings: serde_json::Value =
        serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    settings["hooks"] = serde_json::json!({"SessionStart":[{"hooks":[
        {"type":"command","command":"echo ran > direct"}
    ]}]});
    fs::write(file, settings.to_string()).unwrap();
    let text = Print::new(&dirs, &["-p", PROMPT]);
    assert_eq!(text.code, Some(0));
    assert!(!dirs.workspace.join("direct").exists());
    assert!(!dirs.workspace.join("c10-market/plugins/hook-ran").exists());
    assert_eq!(text.stderr.lines().count(), 1, "{}", text.stderr);
    assert!(
        text.stderr
            .starts_with("Ignoring 2 hooks from .ryuzi/settings.json:"),
        "{}",
        text.stderr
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
        .join("c10-market")
        .join("plugins")
        .join("c10-plugin")
        .join(".ryuzi-plugin")
        .join("plugin.json");
    let version = version.map_or(String::new(), |version| {
        format!(", \"version\": {}", quote(version))
    });
    fs::write(manifest, format!("{{\"name\": \"c10-plugin\"{version}}}")).unwrap();
}

/// Batch B of evidence 2d8470be-a9e6-41ba-8299-52f8784963d2 (cases b01 to b05 and b13): an
/// install's copy is at `cache/{market}/{plugin}/{version}`, each part one plain folder name, so a
/// version that names parent folders stays inside the cache. The record keeps the version as the
/// manifest gives it, and a plugin without one is at `unknown`. Two spaces and a tab each count
/// as a version (measured on 2026-12-14, ticket 42).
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
        (Some("\t"), "-", "\t"),
        (Some("  "), "--", "  "),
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
            .join("plugins")
            .join("cache")
            .join("c10-market")
            .join("c10-plugin")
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
            cache.join(".ryuzi-plugin").join("plugin.json").is_file(),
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
        .join("c10-market")
        .join(".ryuzi-plugin")
        .join("marketplace.json");
    let text = fs::read_to_string(&market).unwrap();
    let text = text.replace("\"c10-market\"", "\"my.market\"");
    fs::write(
        &market,
        text.replace("\"name\": \"c10-plugin\"", "\"name\": \"c10.plugin\""),
    )
    .unwrap();
    let manifest = dirs
        .workspace
        .join("c10-market")
        .join("plugins")
        .join("c10-plugin")
        .join(".ryuzi-plugin")
        .join("plugin.json");
    fs::write(
        manifest,
        "{\"name\": \"c10.plugin\", \"version\": \"0.0.1\"}",
    )
    .unwrap();
    cli(&dirs, &ADD, &[]);
    cli(&dirs, &["plugin", "install", "c10.plugin@my.market"], &[]);
    let cache = dirs
        .dir("config")
        .join("plugins")
        .join("cache")
        .join("my-market")
        .join("c10-plugin")
        .join("0.0.1");
    assert!(cache.join(".ryuzi-plugin").join("plugin.json").is_file());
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
    let known = fs::read(
        dirs.dir("config")
            .join("plugins")
            .join("known_marketplaces.json"),
    )
    .unwrap();
    assert_eq!(
        cli(&dirs, &ADD, &[]),
        "Adding marketplace…√ Marketplace 'c10-market' already on disk — declared in user \
         settings\n"
    );
    assert_eq!(dirs.entries("config"), before);
    let again = fs::read(
        dirs.dir("config")
            .join("plugins")
            .join("known_marketplaces.json"),
    )
    .unwrap();
    assert_eq!(again, known);

    // b16: a folder without a marketplace manifest, after the marketplaces folder is made.
    let dirs = FreshDirs::new();
    fs::create_dir(dirs.workspace.join("nothing")).unwrap();
    let manifest = dirs
        .workspace
        .join("nothing")
        .join(".ryuzi-plugin")
        .join("marketplace.json");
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
    let project = dirs.workspace.join(".ryuzi").join("settings.json");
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
        .join("plugins")
        .join("cache")
        .join("c10-market")
        .join("c10-plugin")
        .join("0.0.1")
        .is_dir());

    // b10: a second install at the same scope changes nothing, not even the copy.
    let dirs = FreshDirs::new();
    add_and_install(&dirs, "user");
    let cache = dirs
        .dir("config")
        .join("plugins")
        .join("cache")
        .join("c10-market")
        .join("c10-plugin")
        .join("0.0.1");
    fs::write(cache.join("stale.txt"), "stale\n").unwrap();
    let source = dirs
        .workspace
        .join("c10-market")
        .join("plugins")
        .join("c10-plugin");
    fs::write(
        source.join("commands").join("hello.md"),
        "---\ndescription: Changed\n---\nChanged.\n",
    )
    .unwrap();
    let before = dirs.entries("config");
    let installed = fs::read(
        dirs.dir("config")
            .join("plugins")
            .join("installed_plugins.json"),
    )
    .unwrap();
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
    let again = fs::read(
        dirs.dir("config")
            .join("plugins")
            .join("installed_plugins.json"),
    )
    .unwrap();
    assert_eq!(again, installed);
    assert_ne!(
        fs::read_to_string(cache.join("commands").join("hello.md")).unwrap(),
        "---\ndescription: Changed\n---\nChanged.\n"
    );
}

/// A copy that a fresh install replaces loses the files the plugin no longer has, and a folder of
/// the marketplace that the plugin links to is copied as a folder.
#[test]
fn an_install_replaces_a_stale_copy_whole() {
    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    cli(&dirs, &ADD, &[]);
    let cache = dirs
        .dir("config")
        .join("plugins")
        .join("cache")
        .join("c10-market")
        .join("c10-plugin")
        .join("0.0.1");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("stale.txt"), "stale\n").unwrap();
    let source = dirs
        .workspace
        .join("c10-market")
        .join("plugins")
        .join("c10-plugin");
    let linked = dirs.workspace.join("c10-market").join("linked-agents");
    fs::create_dir(&linked).unwrap();
    fs::write(
        linked.join("helper.md"),
        "---\nname: helper\ndescription: Helps\n---\nHelp.\n",
    )
    .unwrap();
    // A junction, which needs no privilege; a symbolic link elsewhere.
    let link = source.join("extra");
    #[cfg(windows)]
    let linked_ok = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(&linked)
        .output()
        .is_ok_and(|output| output.status.success());
    #[cfg(not(windows))]
    let linked_ok = std::os::unix::fs::symlink(&linked, &link).is_ok();
    assert!(linked_ok, "no link at {}", link.display());
    cli(&dirs, &INSTALL, &[]);

    assert!(!cache.join("stale.txt").exists());
    assert!(cache.join(".ryuzi-plugin").join("plugin.json").is_file());
    assert!(cache.join("extra").join("helper.md").is_file());
    let copied = fs::symlink_metadata(cache.join("extra")).unwrap();
    assert!(copied.is_dir() && !copied.is_symlink());
    // No partial copy is left beside it.
    let beside: Vec<String> = common::entries_of(cache.parent().unwrap())
        .into_iter()
        .filter(|entry| !entry.trim_end_matches('/').contains('/'))
        .collect();
    assert_eq!(beside, ["0.0.1/"]);
}

/// Writes a directory marketplace named `name` into `workspace`'s `c10-market` folder whose
/// entries are `entries`, with the plugin as `plugins/c10-plugin`.
fn write_named_market(workspace: &Path, name: &str, entries: &str) {
    write_market(workspace);
    let manifest = workspace
        .join("c10-market")
        .join(".ryuzi-plugin")
        .join("marketplace.json");
    let text = format!(
        "{{\"name\": {}, \"owner\": {{\"name\": \"C10 probe\"}}, \"plugins\": {entries}}}",
        quote(name)
    );
    fs::write(manifest, text).unwrap();
}

const ENTRY: &str = r#"[{"name": "c10-plugin", "source": "./plugins/c10-plugin"}]"#;

/// The parity check of d75e7a5 (evidence 50908b2a-9545-411e-b2ae-6ede57ebf654: n03, n13, n14)
/// and groups c and d of evidence 658ce079-33e2-4c9d-bda6-35eca8539af4: a marketplace name the
/// schema refuses fails the add, with each issue, after the marketplaces folder is made.
#[test]
fn marketplace_add_refuses_the_names_the_schema_refuses() {
    let spaces =
        "Marketplace name cannot contain spaces. Use kebab-case (e.g., \"my-marketplace\")";
    let cases = [
        ("my market", format!("name: {spaces}")),
        (
            "inline",
            "name: Marketplace name \"inline\" is reserved for --plugin-dir session plugins".into(),
        ),
        (
            "a..b",
            "name: Marketplace name cannot contain path separators (/ or \\), \"..\" sequences, \
             or be \".\""
                .into(),
        ),
        (
            "claude official",
            format!(
                "name: {spaces}, name: Marketplace name impersonates an official \
                 Anthropic/Claude marketplace"
            ),
        ),
    ];
    for (name, issues) in cases {
        let dirs = FreshDirs::new();
        write_named_market(&dirs.workspace, name, ENTRY);
        let file = dirs
            .workspace
            .join("c10-market")
            .join(".ryuzi-plugin")
            .join("marketplace.json");
        let shown = file.display();
        assert_eq!(
            cli_output(&dirs, &ADD),
            (
                "Adding marketplace…\n".to_owned(),
                format!(
                    "× Failed to add marketplace: Failed to parse marketplace file at {shown}: \
                     Invalid schema: {shown} {issues}\n"
                ),
                Some(1)
            ),
            "{name}"
        );
        assert_eq!(plugin_entries(&dirs), ["plugins/", "plugins/marketplaces/"]);
        assert!(!dirs.dir("config").join("settings.json").exists());
    }

    // c21, c22: names a plugin id or a folder cannot carry, after the schema accepts them.
    let refused = |name: &str| {
        let dirs = FreshDirs::new();
        write_named_market(&dirs.workspace, name, ENTRY);
        let (stdout, stderr, code) = cli_output(&dirs, &ADD);
        assert_eq!((stdout.as_str(), code), ("Adding marketplace…\n", Some(1)));
        assert_eq!(plugin_entries(&dirs), ["plugins/", "plugins/marketplaces/"]);
        stderr
    };
    assert!(refused("a:b").starts_with(
        "× Failed to add marketplace: Cannot add marketplace \"a:b\": Ryuzi cannot install \
         plugins from a marketplace with this name."
    ));
    if cfg!(windows) {
        assert_eq!(
            refused("abc."),
            "× Failed to add marketplace: Marketplace name \"abc.\" is not a plain directory \
             name; refusing to cache it\n"
        );
    }
}

/// The parity check of d75e7a5 (n13, n15, n16) and group c (c02, c34, c38, c40, c41, c42): what
/// an install refuses, and a plugin named without its marketplace.
#[test]
fn an_install_names_its_plugin_as_the_comparator_reads_the_operand() {
    let dirs = FreshDirs::new();
    let entries = r#"[{"name": "c10 plugin", "source": "./plugins/c10-plugin"},
        {"name": "c10-plugin", "source": "./plugins/c10-plugin"}]"#;
    write_named_market(&dirs.workspace, "c10-market", entries);
    cli(&dirs, &ADD, &[]);
    let before = dirs.entries("config");
    let refused = |operand: &str, reason: &str| {
        (
            format!("Installing plugin \"{operand}\"...\n"),
            format!("× Failed to install plugin \"{operand}\": {reason}\n"),
            Some(1),
        )
    };
    let inline = "This plugin is loaded via --plugin-dir for this session with no marketplace \
                  backing — it cannot be installed. Drop the --plugin-dir flag to stop loading \
                  it, or `ryuzi plugin disable` to turn it off.";
    let cases = [
        ("c10-plugin@inline", inline.to_owned()),
        ("c10-plugin@Inline", inline.to_owned()),
        (
            "c10 plugin@c10-market",
            "Plugin \"c10 plugin\" not found in marketplace \"c10-market\". Your local copy may \
             be out of date — try `ryuzi plugin marketplace update c10-market`."
                .to_owned(),
        ),
        (
            "c10-plugin@my market",
            "Plugin \"c10-plugin\" not found in marketplace \"my market\". Your local copy may be \
             out of date — update it from /plugin > Marketplaces."
                .to_owned(),
        ),
        (
            "c10-plugin@x@c10-market",
            "Plugin \"c10-plugin\" not found in marketplace \"x\". Your local copy may be out of \
             date — try `ryuzi plugin marketplace update x`."
                .to_owned(),
        ),
        (
            "nope",
            "Plugin \"nope\" not found in any configured marketplace.".to_owned(),
        ),
    ];
    for (operand, reason) in cases {
        assert_eq!(
            cli_output(&dirs, &["plugin", "install", operand]),
            refused(operand, &reason),
            "{operand}"
        );
        assert_eq!(dirs.entries("config"), before, "{operand}");
    }
    assert_eq!(
        cli(&dirs, &["plugin", "install", "c10-plugin"], &[]),
        "Installing plugin \"c10-plugin\"...√ Successfully installed plugin: \
         c10-plugin@c10-market (scope: user)\n"
    );
    let installed = plugin_file(&dirs, "installed_plugins.json");
    assert_eq!(names(&installed["plugins"]), ["c10-plugin@c10-market"]);
}

/// The parity check of d75e7a5 (n02) and group c (c55): a version character beyond U+FFFF is a
/// '-' for each of its two UTF-16 units in the copy's folder, and the record keeps it.
#[test]
fn an_install_folder_counts_utf16_units() {
    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    set_version(&dirs, Some("1.0\u{1F600}"));
    cli(&dirs, &ADD, &[]);
    cli(&dirs, &INSTALL, &[]);
    let cache = dirs
        .dir("config")
        .join("plugins")
        .join("cache")
        .join("c10-market")
        .join("c10-plugin")
        .join("1.0--");
    assert!(cache.join(".ryuzi-plugin").join("plugin.json").is_file());
    let installed = plugin_file(&dirs, "installed_plugins.json");
    let record = &installed["plugins"]["c10-plugin@c10-market"][0];
    assert_eq!(record["version"].str(), "1.0\u{1F600}");
    assert_eq!(
        record["installPath"].str(),
        cache.to_string_lossy().as_ref()
    );
}

/// Group d (d01 to d04) and c36: an entry whose source is missing, bare or leaves the
/// marketplace's folder is refused at install, and nothing is copied. Evidence
/// 23f61f70-2f68-4074-b55f-cbc682e4957f (e28, f04): so is one with a part of dots, even where it
/// stays inside.
#[test]
fn an_install_refuses_an_entry_outside_the_marketplace() {
    let outside = "Cannot install c10-plugin@c10-market: its marketplace entry path does not stay \
                   inside the marketplace directory (an absolute, climbing, network-shaped, \
                   backslash-containing or link-traversing entry, an entry of a fetched \
                   marketplace that resolves or opens outside its tree — or a relative entry in a \
                   url-catalog marketplace, which has no local directory)";
    let cases = [
        (
            r#"[{"name": "c10-plugin"}]"#,
            "This plugin's marketplace entry is invalid: source: Invalid input",
        ),
        (
            r#"[{"name": "c10-plugin", "source": "../outside"}]"#,
            "This plugin's marketplace entry is invalid: source: Invalid string: must start with \
             \"./\"",
        ),
        (
            r#"[{"name": "c10-plugin", "source": "c10-plugin"}]"#,
            "This plugin's marketplace entry is invalid: Bare source names resolve under \
             metadata.pluginRoot, which this marketplace does not set (or sets to a path outside \
             the marketplace root). Use a \"./relative/path\" source, or set metadata.pluginRoot \
             to allow bare names.",
        ),
        (
            r#"[{"name": "c10-plugin", "source": "./../outside"}]"#,
            outside,
        ),
        (
            r#"[{"name": "c10-plugin", "source": "./plugins/../plugins/c10-plugin"}]"#,
            outside,
        ),
        (
            r#"[{"name": "c10-plugin", "source": "./plugins/./c10-plugin"}]"#,
            outside,
        ),
        // plugin-marketplace-entry-paths-print.json, sf-colon.
        #[cfg(windows)]
        (r#"[{"name": "c10-plugin", "source": "./a:b"}]"#, outside),
    ];
    for (entries, reason) in cases {
        let dirs = FreshDirs::new();
        write_named_market(&dirs.workspace, "c10-market", entries);
        write_plugin(&dirs.workspace.join("outside"), "valid");
        cli(&dirs, &ADD, &[]);
        let before = dirs.entries("config");
        assert_eq!(
            cli_output(&dirs, &INSTALL),
            (
                "Installing plugin \"c10-plugin@c10-market\"...\n".to_owned(),
                format!("× Failed to install plugin \"c10-plugin@c10-market\": {reason}\n"),
                Some(1)
            ),
            "{entries}"
        );
        assert_eq!(dirs.entries("config"), before, "{entries}");
    }
    // d04: a bare name under metadata.pluginRoot.
    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    let manifest = dirs
        .workspace
        .join("c10-market")
        .join(".ryuzi-plugin")
        .join("marketplace.json");
    fs::write(
        manifest,
        r#"{"name": "c10-market", "owner": {"name": "o"}, "metadata": {"pluginRoot": "./plugins"},
            "plugins": [{"name": "c10-plugin", "source": "c10-plugin"}]}"#,
    )
    .unwrap();
    cli(&dirs, &ADD, &[]);
    cli(&dirs, &INSTALL, &[]);
    assert!(dirs
        .dir("config")
        .join("plugins")
        .join("cache")
        .join("c10-market")
        .join("c10-plugin")
        .join("0.0.1")
        .is_dir());
}

/// Evidence 23f61f70-2f68-4074-b55f-cbc682e4957f (e30) and 1f29efce-6959-4b90-8109-ce8517823f23
/// (g07, g08, g09): '\' separates the parts of an entry's path, and doubled separators are one.
#[test]
fn an_install_reads_a_backslash_as_a_separator() {
    for source in [
        r"./plugins\\c10-plugin",
        "./plugins//c10-plugin",
        ".//plugins/c10-plugin",
        r"./\\plugins\\c10-plugin",
    ] {
        let dirs = FreshDirs::new();
        let entries = format!(r#"[{{"name": "c10-plugin", "source": "{source}"}}]"#);
        write_named_market(&dirs.workspace, "c10-market", &entries);
        cli(&dirs, &ADD, &[]);
        assert_eq!(
            cli(&dirs, &INSTALL, &[]),
            "Installing plugin \"c10-plugin@c10-market\"...√ Successfully installed plugin: \
             c10-plugin@c10-market (scope: user)\n",
            "{source}"
        );
        assert!(
            dirs.dir("config")
                .join("plugins")
                .join("cache")
                .join("c10-market")
                .join("c10-plugin")
                .join("0.0.1")
                .join("commands")
                .join("hello.md")
                .is_file(),
            "{source}"
        );
    }
}

/// Evidence 23f61f70-2f68-4074-b55f-cbc682e4957f (e32, f08) and
/// 1f29efce-6959-4b90-8109-ce8517823f23 (g01, g02): an entry's folder that is not there, or is a
/// file, refuses the install with the comparator's copy's words, and its path as the entry joins
/// it.
#[test]
#[cfg(windows)]
fn an_install_names_an_entry_folder_it_cannot_read() {
    let missing = "Source path does not exist: ";
    let cases = [
        ("./plugins/nope", missing, r"\plugins\nope", ""),
        ("./plugins/nope/", missing, r"\plugins\nope\", ""),
        (
            "./plugins/c10-plugin/commands/hello.md",
            "ENOTDIR: not a directory, scandir '",
            r"\plugins\c10-plugin\commands\hello.md",
            "'",
        ),
    ];
    for (source, words, path, end) in cases {
        let dirs = FreshDirs::new();
        let entries = format!(r#"[{{"name": "c10-plugin", "source": "{source}"}}]"#);
        write_named_market(&dirs.workspace, "c10-market", &entries);
        cli(&dirs, &ADD, &[]);
        let before = dirs.entries("config");
        let market = dirs.workspace.join("c10-market");
        assert_eq!(
            cli_output(&dirs, &INSTALL),
            (
                "Installing plugin \"c10-plugin@c10-market\"...\n".to_owned(),
                format!(
                    "× Failed to install plugin \"c10-plugin@c10-market\": {words}{}{path}{end}\n",
                    market.display()
                ),
                Some(1)
            ),
            "{source}"
        );
        assert_eq!(dirs.entries("config"), before, "{source}");
    }
}

/// Evidence 23f61f70-2f68-4074-b55f-cbc682e4957f (f02) and 1f29efce-6959-4b90-8109-ce8517823f23
/// (g10 to g14, g19): a repeated install names the command that records a changed version; the
/// version is the manifest's unless it is empty, else the entry's, and the folder keeps a final
/// separator.
#[test]
#[cfg(windows)]
fn a_repeated_install_names_a_changed_version() {
    let again = |root: &Path, scope: &str, update: &str| {
        format!(
            "Installing plugin \"c10-plugin@c10-market\"...√ Plugin \"c10-plugin@c10-market\" is \
             already installed (scope: {scope}) — it loads in place from {}, so edits there take \
             effect at the next session start or /reload-plugins{update}\n",
            root.display()
        )
    };
    let root = |dirs: &FreshDirs| {
        dirs.workspace
            .join("c10-market")
            .join("plugins")
            .join("c10-plugin")
    };
    let update = |scope: &str, from: &str| {
        format!(
            "; `ryuzi plugin update c10-plugin@c10-market{scope}` re-records its version, {from} \
             to 0.0.2"
        )
    };
    let install_project = [
        "plugin",
        "install",
        "c10-plugin@c10-market",
        "--scope",
        "project",
    ];

    // f02: the manifest's version changed.
    let dirs = FreshDirs::new();
    add_and_install(&dirs, "user");
    set_version(&dirs, Some("0.0.2"));
    let before = dirs.entries("config");
    assert_eq!(
        cli(&dirs, &INSTALL, &[]),
        again(&root(&dirs), "user", &update("", "0.0.1"))
    );
    assert_eq!(dirs.entries("config"), before);

    // g12: at project scope the command names the scope.
    let dirs = FreshDirs::new();
    add_and_install(&dirs, "project");
    set_version(&dirs, Some("0.0.2"));
    assert_eq!(
        cli(&dirs, &install_project, &[]),
        again(
            &root(&dirs),
            "project",
            &update(" --scope project", "0.0.1")
        )
    );

    // g13: a version removed since is not a change.
    let dirs = FreshDirs::new();
    add_and_install(&dirs, "user");
    set_version(&dirs, None);
    assert_eq!(cli(&dirs, &INSTALL, &[]), again(&root(&dirs), "user", ""));

    // g11, g14: an empty version is none, so the install records unknown.
    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    set_version(&dirs, Some(""));
    cli(&dirs, &ADD, &[]);
    cli(&dirs, &INSTALL, &[]);
    let installed = plugin_file(&dirs, "installed_plugins.json");
    let record = &installed["plugins"]["c10-plugin@c10-market"][0];
    assert_eq!(record["version"].str(), "unknown");
    set_version(&dirs, Some("0.0.2"));
    assert_eq!(
        cli(&dirs, &INSTALL, &[]),
        again(&root(&dirs), "user", &update("", "unknown"))
    );

    // g10: the entry's version stands in for a manifest without one.
    let dirs = FreshDirs::new();
    let entries =
        r#"[{"name": "c10-plugin", "source": "./plugins/c10-plugin", "version": "0.0.3"}]"#;
    write_named_market(&dirs.workspace, "c10-market", entries);
    set_version(&dirs, None);
    cli(&dirs, &ADD, &[]);
    cli(&dirs, &INSTALL, &[]);
    let installed = plugin_file(&dirs, "installed_plugins.json");
    let record = &installed["plugins"]["c10-plugin@c10-market"][0];
    assert_eq!(record["version"].str(), "0.0.3");
    assert!(dirs
        .dir("config")
        .join("plugins")
        .join("cache")
        .join("c10-market")
        .join("c10-plugin")
        .join("0.0.3")
        .is_dir());

    // g19: an entry path with a final separator keeps it.
    let dirs = FreshDirs::new();
    let entries = r#"[{"name": "c10-plugin", "source": "./plugins/c10-plugin/"}]"#;
    write_named_market(&dirs.workspace, "c10-market", entries);
    cli(&dirs, &ADD, &[]);
    cli(&dirs, &INSTALL, &[]);
    set_version(&dirs, Some("0.0.2"));
    let mut shown = root(&dirs).into_os_string();
    shown.push("\\");
    assert_eq!(
        cli(&dirs, &INSTALL, &[]),
        again(Path::new(&shown), "user", &update("", "0.0.1"))
    );
}

/// Evidence 23f61f70-2f68-4074-b55f-cbc682e4957f (f01, e38): an add after an install writes the
/// user settings back with `enabledPlugins` first, in the order of the comparator's schema.
#[test]
fn marketplace_add_writes_the_settings_in_the_schemas_order() {
    let dirs = FreshDirs::new();
    add_and_install(&dirs, "user");
    let user = dirs.dir("config").join("settings.json");
    let settings = Json::parse(&fs::read_to_string(&user).unwrap());
    assert_eq!(
        names(&settings),
        ["extraKnownMarketplaces", "enabledPlugins"]
    );
    let other = dirs.workspace.join("other");
    write_market(&other);
    fs::rename(other.join("c10-market"), dirs.workspace.join("moved")).unwrap();
    cli(&dirs, &["plugin", "marketplace", "add", "./moved"], &[]);
    let settings = Json::parse(&fs::read_to_string(&user).unwrap());
    assert_eq!(
        names(&settings),
        ["enabledPlugins", "extraKnownMarketplaces"]
    );
}

/// A repeated install leaves the settings alone, but adding the same marketplace again puts
/// enabledPlugins first (measured on 2026-12-14, ticket 42, i04 and h13).
#[test]
fn repeated_marketplace_add_orders_settings_after_an_install() {
    let dirs = FreshDirs::new();
    add_and_install(&dirs, "user");
    let user = dirs.dir("config").join("settings.json");
    let before = fs::read_to_string(&user).unwrap();
    assert_eq!(
        names(&Json::parse(&before)),
        ["extraKnownMarketplaces", "enabledPlugins"]
    );
    cli(&dirs, &INSTALL, &[]);
    assert_eq!(fs::read_to_string(&user).unwrap(), before);
    assert_eq!(
        cli(&dirs, &ADD, &[]),
        "Adding marketplace…√ Marketplace 'c10-market' already on disk — declared in user \
         settings\n"
    );
    let settings = Json::parse(&fs::read_to_string(&user).unwrap());
    assert_eq!(
        names(&settings),
        ["enabledPlugins", "extraKnownMarketplaces"]
    );
    assert_eq!(
        settings["enabledPlugins"],
        Json::parse(&before)["enabledPlugins"]
    );
}

/// A repeated add puts extraKnownMarketplaces before theme (measured on 2026-12-14,
/// ticket 42, i03).
#[test]
fn repeated_marketplace_add_orders_settings_with_a_theme() {
    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    let user = dirs.dir("config").join("settings.json");
    fs::write(&user, r#"{"theme":"dark"}"#).unwrap();
    cli(&dirs, &ADD, &[]);
    let before = Json::parse(&fs::read_to_string(&user).unwrap());
    assert_eq!(names(&before), ["theme", "extraKnownMarketplaces"]);
    cli(&dirs, &ADD, &[]);
    let settings = Json::parse(&fs::read_to_string(&user).unwrap());
    assert_eq!(names(&settings), ["extraKnownMarketplaces", "theme"]);
    assert_eq!(settings["theme"].str(), "dark");
    assert_eq!(
        settings["extraKnownMarketplaces"],
        before["extraKnownMarketplaces"]
    );
}

/// Group c (c48, c54) and d (d19): an add with user settings that hold an array keeps them and
/// warns; with a scalar it starts them anew; and a marketplace added again from another folder
/// now points there.
#[test]
fn marketplace_add_keeps_or_repoints_as_the_comparator_does() {
    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    let user = dirs.dir("config").join("settings.json");
    fs::write(&user, "[]").unwrap();
    assert_eq!(
        cli(&dirs, &ADD, &[]),
        format!(
            "Adding marketplace…√ Successfully added marketplace: c10-market (declared in user \
             settings)\n‼ {} does not load (it is not a JSON object), so Ryuzi ignores the whole \
             file, including anything this command wrote there. Fix the file, then run this \
             command again if its change is missing. If a newer Ryuzi wrote the file, update \
             Ryuzi instead.\n",
            user.display()
        )
    );
    assert_eq!(fs::read_to_string(&user).unwrap(), "[]\n");

    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    let user = dirs.dir("config").join("settings.json");
    fs::write(&user, "5\n").unwrap();
    cli(&dirs, &ADD, &[]);
    let settings = Json::parse(&fs::read_to_string(&user).unwrap());
    assert_eq!(names(&settings), ["extraKnownMarketplaces"]);

    // c49: user settings that are not JSON refuse after known_marketplaces.json is written.
    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    let user = dirs.dir("config").join("settings.json");
    fs::write(&user, "{").unwrap();
    assert_eq!(
        cli_output(&dirs, &ADD),
        (
            "Adding marketplace…\n".to_owned(),
            format!(
                "× Failed to add marketplace: Invalid JSON syntax in settings file at {}\n",
                user.display()
            ),
            Some(1)
        )
    );
    assert_eq!(fs::read_to_string(&user).unwrap(), "{");
    assert_eq!(
        names(&plugin_file(&dirs, "known_marketplaces.json")),
        ["c10-market"]
    );

    let dirs = FreshDirs::new();
    write_market(&dirs.workspace);
    cli(&dirs, &ADD, &[]);
    let other = dirs.workspace.join("other");
    write_market(&other);
    fs::rename(other.join("c10-market"), dirs.workspace.join("moved")).unwrap();
    let (old, new) = (
        dirs.workspace.join("c10-market"),
        dirs.workspace.join("moved"),
    );
    assert_eq!(
        cli(&dirs, &["plugin", "marketplace", "add", "./moved"], &[]),
        format!(
            "Adding marketplace…√ Successfully added marketplace: c10-market (declared in user \
             settings)\n  Marketplace 'c10-market' was already added from dir:{} and now points \
             at dir:{}.\n  Plugins already installed from it now update from the new source. To \
             undo, add the previous source again.\n",
            old.display(),
            new.display()
        )
    );
    let known = plugin_file(&dirs, "known_marketplaces.json");
    assert_eq!(
        known["c10-market"]["installLocation"].str(),
        new.to_string_lossy().as_ref()
    );
    let settings =
        Json::parse(&fs::read_to_string(dirs.dir("config").join("settings.json")).unwrap());
    assert_eq!(
        settings["extraKnownMarketplaces"]["c10-market"]["source"]["path"].str(),
        new.to_string_lossy().as_ref()
    );
}

/// The parity check of d75e7a5 (plugin-dir.json, dio-user) and group q of evidence
/// 658ce079-33e2-4c9d-bda6-35eca8539af4: an `enabledPlugins` false in the user's file hides a
/// `--plugin-dir` folder's failure, one in the project file does not; a missing folder is
/// path-not-found.
#[test]
#[cfg(windows)]
fn enabled_plugins_false_hides_a_plugin_dir_failure_by_its_file() {
    let failures = |user: Option<&str>, project: Option<&str>, folder: &str| {
        let dirs = FreshDirs::new();
        trust(&dirs);
        if folder == "c10-plugin" {
            write_plugin(&dirs.workspace.join(folder), "invalidManifest");
        }
        if let Some(text) = user {
            fs::write(dirs.dir("config").join("settings.json"), text).unwrap();
        }
        if let Some(text) = project {
            let file = dirs.workspace.join(".ryuzi").join("settings.json");
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        let argv = [
            "-p",
            PROMPT,
            "--plugin-dir",
            &format!("./{folder}"),
            "--output-format",
            "stream-json",
            "--verbose",
        ];
        let records = Print::new(&dirs, &argv);
        assert_eq!(records.code, Some(0), "{}", records.stdout);
        let init = records.init();
        (init.get("plugin_errors").cloned(), dirs)
    };
    let off = r#"{"enabledPlugins": {"c10-plugin@inline": false}}"#;
    let folded = r#"{"enabledPlugins": {"C10-Plugin@inline": false}}"#;
    assert_eq!(failures(Some(off), None, "c10-plugin").0, None);
    assert_eq!(failures(Some(folded), None, "c10-plugin").0, None);
    assert!(failures(None, Some(off), "c10-plugin").0.is_some());
    let on = r#"{"enabledPlugins": {"c10-plugin@inline": true}}"#;
    assert!(failures(Some(off), Some(on), "c10-plugin").0.is_some());

    // The message shows the path by the display rule, which src/domain/plugin.rs checks, so
    // only its measured words and the folder's name are compared here.
    let (errors, dirs) = failures(None, None, "nope");
    let errors = errors.expect("a path-not-found error");
    let error = &errors.array()[0];
    assert_eq!(names(error), ["plugin", "type", "message", "path"]);
    assert_eq!(error["plugin"].str(), "inline[0]");
    assert_eq!(error["type"].str(), "path-not-found");
    let path = dirs.workspace.join("nope");
    assert_eq!(error["path"].str(), path.to_string_lossy().as_ref());
    let message = error["message"].str();
    let shown = message.strip_prefix("Path not found: ").unwrap();
    match shown.encode_utf16().count() {
        301 => assert!(shown.ends_with('…'), "{message}"),
        _ => assert!(shown.ends_with(r"\nope"), "{message}"),
    }
    let missing_off = r#"{"enabledPlugins": {"nope@inline": false}}"#;
    assert_eq!(failures(Some(missing_off), None, "nope").0, None);
}
