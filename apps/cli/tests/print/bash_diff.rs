//! The files a Bash call changed, in the input of its PostToolUse hook and in the stream (F08 R6),
//! against fixtures/extensions/bash-file-diff-print.json.
use std::process::Command;

use super::pre_tool::*;
use super::*;
use crate::common::mock::{tool_use_script, MockProvider};
use crate::common::worktree::git_path;

const RECORDED: &str =
    include_str!("../../../../tests/fixtures/extensions/bash-file-diff-print.json");

fn git(dirs: &FreshDirs, args: &[&str]) {
    let output = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(&dirs.workspace)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", dirs.harness().join("none"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{args:?}: {output:?}");
}

/// The Workspace of the case `name`: the recording's files in the repository it says.
fn prepare(dirs: &FreshDirs, name: &str, files: &Value) {
    fs::create_dir(dirs.workspace.join("src")).unwrap();
    let numbered = |count| {
        (1..=count)
            .map(|n| format!("line {n}\n"))
            .collect::<String>()
    };
    for (name, text) in files.as_object().unwrap() {
        let text = match name.as_str() {
            "a.txt" => numbered(12),
            _ => text.as_str().unwrap().to_owned(),
        };
        fs::write(dirs.workspace.join(name), text).unwrap();
    }
    if name == "plain-folder" {
        return;
    }
    git(dirs, &["init", "-q", "-b", "main"]);
    git(dirs, &["config", "core.autocrlf", "false"]);
    fs::write(dirs.workspace.join(".git/info/exclude"), ".ryuzi/\n").unwrap();
    if name == "no-commit" {
        git(dirs, &["add", "a.txt"]);
        fs::write(dirs.workspace.join("a.txt"), numbered(13)).unwrap();
        return;
    }
    git(dirs, &["add", "-A"]);
    git(dirs, &["commit", "-q", "-m", "one"]);
}

/// Runs the recorded commands in the case `name` with the `variables`, and compares what the hook
/// was told of each, and what the stream says, with the case `like`.
fn replay(name: &str, like: &str, variables: &[(&str, &str)]) {
    let fixture: Value = serde_json::from_str(RECORDED).unwrap();
    let find = |name: &str| {
        let mut cases = fixture["cases"].as_array().unwrap().iter();
        cases.find(|case| case["name"] == name).unwrap().clone()
    };
    let case = find(name);
    let dirs = FreshDirs::new();
    prepare(&dirs, name, &fixture["files"]);
    let mut settings = case["userSettings"].clone();
    settings["permissions"] = json!({"allow": ["Bash"]});
    if case["localSettings"] != json!({}) {
        workspace_settings(&dirs, ".ryuzi/settings.local.json", &case["localSettings"]);
    }
    let list = |value: &Value| -> Vec<String> {
        let words = value.as_array().unwrap().iter();
        words
            .map(|word| word.as_str().unwrap().to_owned())
            .collect()
    };
    let (argv, commands) = (list(&case["argv"]), list(&fixture["commands"]));
    let (inputs, results) = run(&dirs, settings, &argv, &commands, variables);
    let recorded = find(like)["expect"]["hooks"].clone();
    // In safe mode no hook runs.
    let heard = match name {
        "safe-mode" => &case["expect"]["hooks"],
        _ => &recorded,
    };
    assert_eq!(&json!(inputs), heard, "{name}: the hook's inputs");

    // The stream tells the same of each call.
    let recorded: Vec<Value> = (recorded.as_array().unwrap().iter())
        .map(|hook| hook["tool_response"]["bashEditDiff"].clone())
        .collect();
    assert_eq!(results, recorded, "{name}: the stream");
}

/// Runs `commands` in a print run with `settings`, and gives what the hook was told of each and
/// the files each changed as the stream tells them.
fn run(
    dirs: &FreshDirs,
    mut settings: Value,
    argv: &[String],
    commands: &[String],
    variables: &[(&str, &str)],
) -> (Vec<Value>, Vec<Value>) {
    fs::write(state_file(dirs), trust_record(dirs)).unwrap();
    let logged = dirs.harness().join("logged");
    let handler = script(
        dirs,
        "log",
        &format!("cat >> '{}'\necho >> '{0}'\n", forward(&logged)),
    );
    let hook = json!([{"matcher": "Bash", "hooks": [handler]}]);
    settings["hooks"] = json!({"PostToolUse": hook, "PostToolUseFailure": hook});
    user(dirs, &settings);

    let mut queue = vec!["--reply".to_owned(), "DONE".to_owned()];
    for (n, command) in commands.iter().enumerate() {
        let path = dirs.harness().join(format!("{n}.sse"));
        let input = json!({"command": command, "description": "Run it"}).to_string();
        let reply = tool_use_script(&format!("msg_{n}"), &format!("toolu_{n}"), "Bash", &input);
        fs::write(&path, reply).unwrap();
        queue.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let queue: Vec<&str> = queue.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(dirs.harness(), &queue);
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    let mut command = dirs.command(&args);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("PATH", git_path())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .envs(variables.iter().copied());
    let output = feed(&mut command, "");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{stderr}");
    // The Model is told nothing of it.
    let log = mock.finish();
    let told = |body: &str| body.contains("bashEditDiff");
    assert!(!log.iter().any(|record| told(record["bodyUtf8"].str())));

    let workspace = json!(dirs.workspace).to_string();
    let workspace = workspace.trim_matches('"');
    let told = |text: &str| -> Value {
        serde_json::from_str(&text.replace(workspace, "<run>\\\\ws")).unwrap()
    };
    let inputs = fs::read_to_string(&logged).unwrap_or_default();
    let inputs: Vec<Value> = (inputs.lines().filter(|line| !line.is_empty()))
        .map(|line| {
            let input = told(line);
            let mut kept = json!({
                "hook_event_name": input["hook_event_name"],
                "command": input["tool_input"]["command"],
            });
            if let Some(response) = input.get("tool_response") {
                kept["tool_response"] = response.clone();
            }
            kept
        })
        .collect();
    let results = lines(&String::from_utf8(output.stdout).unwrap());
    let results: Vec<Value> = (results.iter())
        .filter(|record| record["type"] == "user")
        .map(|record| told(&record["tool_use_result"]["bashEditDiff"].to_string()))
        .collect();
    assert!(!dirs.workspace.join(".git/index.lock").exists());
    (inputs, results)
}

/// A Read deny rule keeps the lines of a file from the hook and the stream, whatever the case of
/// its name and also when a junction leads to it, there or removed. It counts as a further file.
#[test]
fn a_file_that_a_rule_hides_is_only_counted() {
    let dirs = FreshDirs::new();
    let write = |name: &str, text: &str| fs::write(dirs.workspace.join(name), text).unwrap();
    fs::create_dir(dirs.workspace.join("private")).unwrap();
    write("Secret.txt", "hidden 1\n");
    write("private/old.txt", "hidden 2\n");
    write("open.txt", "open\n");
    // A command that names such a file is refused, a script that writes one is not.
    write(
        "one.sh",
        "echo hidden 3 >> Secret.txt; echo hidden 4 > private/new.txt; echo more >> open.txt\n",
    );
    write("two.sh", "rm private/new.txt; echo again >> open.txt\n");
    git(&dirs, &["init", "-q", "-b", "main"]);
    git(&dirs, &["config", "core.autocrlf", "false"]);
    fs::write(dirs.workspace.join(".git/info/exclude"), ".ryuzi/\n").unwrap();
    git(&dirs, &["add", "-A"]);
    git(&dirs, &["commit", "-q", "-m", "one"]);
    let (link, folder) = (dirs.workspace.join("link"), dirs.workspace.join("private"));
    #[cfg(windows)]
    let linked = Command::new("cmd")
        .args(["/d", "/c", "mklink", "/J"])
        .args([&link, &folder])
        .output()
        .is_ok_and(|output| output.status.success());
    #[cfg(not(windows))]
    let linked = std::os::unix::fs::symlink(&folder, &link).is_ok();
    assert!(linked);
    let settings = json!({
        "bashEditDiffEnabled": true,
        "permissions": {
            "allow": ["Bash"],
            "deny": ["Read(./secret.txt)", "Read(./private/**)"],
        },
    });
    let argv = ["-p", "--output-format", "stream-json", "--verbose", "Go."].map(str::to_owned);
    let commands = ["sh one.sh", "sh two.sh"].map(str::to_owned);
    let (inputs, results) = run(&dirs, settings, &argv, &commands, &[]);
    // What the hook was told beside the commands themselves.
    let told = |inputs: &[Value]| -> Vec<Value> {
        let responses = inputs.iter().map(|input| &input["tool_response"]);
        responses.map(|told| told["bashEditDiff"].clone()).collect()
    };
    assert_eq!(told(&inputs), results);
    // The file in the folder counts under both of its names.
    for (diff, more) in results.iter().zip([3, 2]) {
        let files = diff["files"].as_array().unwrap();
        assert_eq!(files.len(), 1, "{diff}");
        assert!(files[0]["filePath"].as_str().unwrap().ends_with("open.txt"));
        assert_eq!(diff["moreFiles"], more, "{diff}");
        assert!(!diff.to_string().contains("hidden"), "{diff}");
    }
}

#[test]
fn the_setting_tells_the_hook_what_changed() {
    replay("setting", "setting", &[]);
    replay("local-setting", "local-setting", &[]);
    replay("local-false", "local-false", &[]);
}

/// The variable is Ryuzi's own; the comparator's does nothing (ADR 0005).
#[test]
fn the_variable_tells_the_hook_what_changed() {
    replay("env", "env", &[("RYUZI_BASH_EDIT_DIFF", "1")]);
    replay("env0", "env0", &[("RYUZI_BASH_EDIT_DIFF", "0")]);
    replay("env", "off", &[("CLAUDE_CODE_BASH_EDIT_DIFF", "1")]);
}

#[test]
fn without_either_only_bypass_permissions_tells_it() {
    replay("off", "off", &[]);
    replay("bypass", "bypass", &[]);
}

/// The diff is no customization: safe mode leaves the setting and the permission mode as they are.
#[test]
fn safe_mode_tells_the_stream_alone() {
    replay("safe-mode", "setting", &[]);
}

#[test]
fn a_repository_without_a_commit_is_told_of_and_a_plain_folder_is_not() {
    replay("no-commit", "no-commit", &[]);
    replay("plain-folder", "plain-folder", &[]);
}
