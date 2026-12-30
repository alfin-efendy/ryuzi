//! A plugin's workflows in print mode, with the packaged binary against the mock Provider (F12
//! R66, R80; ADR 0097): the files right inside the `workflows` folder of a plugin the launch
//! loads are named `<plugin>:<workflow>`, as its commands, skills and agents are, and found,
//! listed, refused and offered as commands as the custom ones of `workflow_names.rs` and
//! `workflow_commands.rs` are. No recording covers them: the order is decision D17's.

use std::fs;

use serde_json::{json, Value};

use super::mock_session::{bodies, provider, workspace};
use super::{feed, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use crate::common::FreshDirs;

/// The name the plugin's workflow runs by.
const BUILD: &str = "my-plugin:build";

/// How a launch gets the plugin.
#[derive(Clone, Copy, Debug, PartialEq)]
enum From {
    /// `--plugin-dir`.
    Option,
    /// Installed from a directory marketplace, which enables it in the user's settings.
    Install,
}

/// A trusted workspace with the local `settings`, whose own workflow is `own`, and beside it the
/// plugin `my-plugin` with `workflows/build.js` in a directory marketplace, installed for
/// [`From::Install`].
fn seed(from: From, settings: Value) -> FreshDirs {
    let dirs = workspace(json!({}));
    let write = |path: &str, text: &str| {
        let path = dirs.workspace.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write(".ryuzi/settings.local.json", &settings.to_string());
    write(".ryuzi/workflows/own.js", &returns("own", "'own'"));
    let entry = json!({"name": "my-plugin", "source": "./my-plugin", "description": "Mine"});
    let market = json!({"name": "my-market", "owner": {"name": "Me"}, "plugins": [entry]});
    write("market/.ryuzi-plugin/marketplace.json", &market.to_string());
    let plugin = json!({"name": "my-plugin", "version": "1.0.0"});
    write(
        "market/my-plugin/.ryuzi-plugin/plugin.json",
        &plugin.to_string(),
    );
    write(
        "market/my-plugin/workflows/build.js",
        &returns("build", "'built ' + args"),
    );
    if from == From::Install {
        for args in [
            &["plugin", "marketplace", "add", "./market"][..],
            &["plugin", "install", "my-plugin@my-market"],
        ] {
            let output = (dirs.command(args))
                .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
                .envs(dirs.git_guard())
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
        }
    }
    dirs
}

/// The script of a workflow named `name` in its `meta` that returns `value`.
fn returns(name: &str, value: &str) -> String {
    format!(
        "export const meta = {{ name: '{name}', description: 'Does {name}' }};\nreturn {value};\n"
    )
}

/// A finished launch: its stream records and the bodies of its requests.
struct Ran {
    records: Vec<Value>,
    bodies: Vec<Value>,
}

/// Launches print mode in `dirs` with `prompt`; the Model answers with one Workflow call of each
/// of `calls`, and then with texts.
fn launch(dirs: &FreshDirs, from: From, prompt: &str, calls: &[Value]) -> Ran {
    let mut queue: Vec<String> = (calls.iter().enumerate())
        .map(|(n, input)| {
            let (message, id) = (format!("msg_plug{n}"), format!("toolu_plug{n}"));
            tool_use_script(&message, &id, "Workflow", &input.to_string())
        })
        .collect();
    queue.extend((0..=calls.len()).map(|n| text_script(&format!("msg_plugtext{n}"), "ok")));
    let mock = provider(dirs, &[], &queue);
    let mut argv = vec!["-p", prompt, "--model", "claude-opus-5-5"];
    argv.extend(["--output-format", "stream-json", "--verbose"]);
    if from == From::Option {
        argv.extend(["--plugin-dir", "./market/my-plugin"]);
    }
    let mut command = dirs.command(&argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard());
    let output = feed(&mut command, "");
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
    let lines = std::str::from_utf8(&output.stdout).unwrap().lines();
    Ran {
        records: (lines.map(|line| serde_json::from_str(line).unwrap())).collect(),
        bodies: bodies(mock),
    }
}

impl Ran {
    /// The text of the result of call `n`, and whether it is an error.
    fn result(&self, n: usize) -> (bool, String) {
        let id = format!("toolu_plug{n}");
        let blocks = (self.bodies.iter())
            .flat_map(|body| body["messages"].as_array().unwrap())
            .filter_map(|message| message["content"].as_array())
            .flatten();
        let mut results = blocks.filter(|block| block["tool_use_id"] == id.as_str());
        let block = results.next().expect("the call's result");
        let text = match &block["content"] {
            Value::Array(parts) => parts[0]["text"].as_str().unwrap().to_owned(),
            text => text.as_str().unwrap().to_owned(),
        };
        let text = text
            .trim_start_matches("<tool_use_error>")
            .trim_end_matches("</tool_use_error>");
        (block["is_error"] == true, text.to_owned())
    }

    /// Whether a run of the launch told the Model that it returned `text`.
    fn told(&self, text: &str) -> bool {
        let told = json!(format!("<result>\"{text}\"</result>")).to_string();
        let told = told.trim_matches('"');
        self.bodies
            .iter()
            .any(|body| body.to_string().contains(told))
    }

    fn init(&self, list: &str) -> Vec<&str> {
        let init = self.records.iter().find(|r| r["subtype"] == "init");
        let list = init.expect("an init record")[list].as_array().unwrap();
        list.iter().map(|name| name.as_str().unwrap()).collect()
    }
}

/// An enabled plugin's workflow runs by its qualified name, from a call and from a script, under
/// an allow rule for that name, and by no other; a name nothing has lists it after the built-in
/// ones and before the custom ones.
#[test]
fn an_enabled_plugins_workflow_runs_by_its_qualified_name() {
    for from in [From::Option, From::Install] {
        let allow = [format!("Workflow({BUILD})"), "Workflow(own)".into()];
        let dirs = seed(from, json!({"permissions": {"allow": allow}}));
        let ran = launch(
            &dirs,
            from,
            "Build it.",
            &[
                json!({"name": BUILD, "args": "it"}),
                json!({"name": "nope"}),
                json!({"name": "build"}),
            ],
        );
        let (refused, text) = ran.result(0);
        assert!(!refused, "{from:?}: {text}");
        assert!(ran.told("built it"), "{from:?}");
        for (n, name) in [(1, "nope"), (2, "build")] {
            let available = format!("deep-research, {BUILD}, own");
            assert_eq!(
                ran.result(n),
                (
                    true,
                    format!("Workflow \"{name}\" not found. Available: {available}")
                ),
                "{from:?}"
            );
        }
    }
}

/// A script's workflow() runs a plugin's workflow too, and a custom workflow of the same name
/// goes before the plugin's (decision D17).
#[test]
fn a_script_runs_a_plugins_workflow_and_a_custom_one_goes_before_it() {
    let child = format!(
        "export const meta = {{ name: 'parent', description: 'Parent' }};\n\
         return await workflow('{BUILD}', 'a child');\n"
    );
    let calls = [json!({ "script": child })];
    let dirs = seed(
        From::Option,
        json!({"permissions": {"allow": ["Workflow"]}}),
    );
    let ran = launch(&dirs, From::Option, "Build it.", &calls);
    assert!(ran.told("built a child"), "{:?}", ran.result(0));

    let custom = dirs.workspace.join(".ryuzi/workflows/custom.js");
    fs::write(custom, returns(BUILD, "'custom'")).unwrap();
    let ran = launch(&dirs, From::Option, "Build it.", &calls);
    assert!(ran.told("custom"), "{:?}", ran.result(0));
}

/// A plugin the settings turn off gives no workflow: not to a name, not to the list of those
/// there are, and not to the commands.
#[test]
fn a_disabled_plugins_workflow_is_not_found() {
    for (from, key) in [
        (From::Option, "my-plugin@inline"),
        (From::Install, "my-plugin@my-market"),
    ] {
        let settings = json!({
            "permissions": {"allow": ["Workflow"]},
            "enabledPlugins": {key: false},
        });
        let dirs = seed(from, settings);
        let ran = launch(&dirs, from, "Build it.", &[json!({ "name": BUILD })]);
        let expected = format!("Workflow \"{BUILD}\" not found. Available: deep-research, own");
        assert_eq!(ran.result(0), (true, expected), "{from:?}");
        assert!(!ran.init("slash_commands").contains(&BUILD), "{from:?}");
    }
}

/// Without a rule that allows it, a plugin's workflow needs the approval a custom one needs,
/// which print mode has nobody to give.
#[test]
fn a_plugins_workflow_asks_for_the_permission_a_custom_one_asks_for() {
    let dirs = seed(From::Option, json!({}));
    let calls = [json!({ "name": BUILD }), json!({"name": "own"})];
    let ran = launch(&dirs, From::Option, "Build it.", &calls);
    let (plugins, custom) = (ran.result(0), ran.result(1));
    assert!(plugins.0, "{plugins:?}");
    assert_eq!(plugins, custom);
    let result = ran.records.iter().rfind(|r| r["type"] == "result").unwrap();
    let denials = result["permission_denials"].as_array().unwrap();
    assert_eq!(denials.len(), 2, "{denials:?}");
}

/// The workflow is a command of the plugin's, listed as the custom ones are, whose prompt asks
/// for the call of its qualified name; the switch that takes the named workflows' commands away
/// takes it away too (R67).
#[test]
fn a_plugins_workflow_is_a_command_while_workflows_are_on() {
    for from in [From::Option, From::Install] {
        let dirs = seed(from, json!({}));
        let prompt = format!("/{BUILD} the docs");
        let ran = launch(&dirs, from, &prompt, &[]);
        for list in ["slash_commands", "skills"] {
            let listed = ran.init(list);
            assert!(listed.contains(&BUILD), "{from:?} {list}: {listed:?}");
            assert!(listed.contains(&"own"), "{from:?} {list}: {listed:?}");
        }
        let sent = ran.bodies[0]["messages"].to_string();
        let call = json!(format!(r#"{{"name": "{BUILD}", "args": "the docs"}}"#)).to_string();
        assert!(sent.contains(call.trim_matches('"')), "{from:?}: {sent}");
        assert!(sent.contains("Does build"), "{from:?}: {sent}");

        let off = json!({"disableWorkflows": true}).to_string();
        fs::write(dirs.workspace.join(".ryuzi/settings.local.json"), off).unwrap();
        let ran = launch(&dirs, from, "Hello.", &[]);
        assert!(!ran.init("slash_commands").contains(&BUILD), "{from:?}");
        assert!(!ran.init("tools").contains(&"Workflow"), "{from:?}");
    }
}
