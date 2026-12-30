//! The launch options beside `--bg` and `--help` of the background commands (ticket
//! f12-background-and-delegated-work/92, R39 and R43), at seam AS4: the piped Client in a temporary
//! profile and Workspace, and what the job, the Session's screen and the request at the mock
//! Provider then show, against tests/fixtures/background/bg-launch-options-piped.json and
//! bg-launch-values-piped.json.
//!
//! Ryuzi hands the options over in the agent view's order, so the words of a Session's process are
//! not the recorded ones; what the Session does with them is compared.

use super::restart::idle_session;
use super::slash::mcp_peer;
use super::*;

const OPTIONS: &str =
    include_str!("../../../../tests/fixtures/background/bg-launch-options-piped.json");
const VALUES: &str =
    include_str!("../../../../tests/fixtures/background/bg-launch-values-piped.json");
/// The recorded prompt.
const PROMPT: &str = "BLO_PROMPT";

/// The recorded launch `label` of `case`.
fn recorded_launch(recording: &Value, case: &str, label: &str) -> Value {
    (recording["expected"]["launches"].as_array().unwrap().iter())
        .find(|launch| launch["case"] == case && launch["label"] == label)
        .unwrap_or_else(|| panic!("no recorded launch {case}/{label}"))
        .clone()
}

/// A seeded probe with what the recordings' run folder holds: the agent blo-reviewer, the folder
/// `extra`, trusted, `other` and the repository `repo`, not, and the plugin `plug` beside the
/// Workspace.
pub(super) fn placed() -> Probe {
    let probe = Probe::seeded();
    let run = probe.dirs.harness().to_path_buf();
    let write = |path: PathBuf, text: &str| {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write(
        probe.workspace.join(".ryuzi/agents/blo-reviewer.md"),
        "---\nname: blo-reviewer\ndescription: BLO review agent.\ntools: Read, Grep\n---\n\
         BLO_AGENT_INSTRUCTION: answer every task in one word.\n",
    );
    write(run.join("extra/blo-extra.txt"), "BLO_EXTRA_FILE\n");
    write(run.join("other/blo-other.txt"), "BLO_OTHER_FILE\n");
    write(run.join("repo/.git/HEAD"), "ref: refs/heads/main\n");
    write(run.join("repo/inner/blo-inner.txt"), "BLO_INNER_FILE\n");
    write(
        run.join("plug/.ryuzi-plugin/plugin.json"),
        r#"{"name": "blo-plug", "version": "1.0.0", "description": "BLO plugin."}"#,
    );
    write(
        run.join("plug/skills/blo-skill/SKILL.md"),
        "---\nname: blo-skill\ndescription: BLO plugin skill.\n---\nBLO_SKILL_TEXT\n",
    );
    let file = probe.profile.join(".ryuzi.json");
    let mut state: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    let extra = run.join("extra").to_string_lossy().replace('\\', "/");
    state["projects"][extra] = json!({"hasTrustDialogAccepted": true});
    fs::write(file, state.to_string()).unwrap();
    probe
}

/// The recorded words `argv` with the run folder of `probe`.
fn placed_words(probe: &Probe, argv: &Value) -> Vec<String> {
    let run = probe.dirs.harness().to_string_lossy().into_owned();
    (words(argv).into_iter())
        .map(|word| word.replace("{run}", &run))
        .collect()
}

/// `run` gave the recorded status and streams of `recorded`, whose block follows the padding rule;
/// the short id it printed.
fn launched(run: &Run, recorded: &Value) -> String {
    assert_eq!(run.stderr, ryuzi(&recorded["stderrUtf8"]));
    assert_eq!(
        run.status.code().map(i64::from),
        recorded["exitCode"].as_i64()
    );
    let short = short_of(&run.stdout);
    let block_of = |program| block(program, &short, None);
    let printed = recorded["stdoutUtf8"].as_str().unwrap();
    assert_eq!(printed.replace("{short}", &short), block_of("claude"));
    assert_eq!(run.stdout, block_of("ryuzi"));
    short
}

/// The Turns' requests for `prompt`, in order, whatever their Model.
fn turns(mock: &MockProvider, prompt: &str) -> Vec<Value> {
    (mock.log().iter())
        .filter(|record| record["type"].str() == "request")
        .filter_map(|record| serde_json::from_str::<Value>(record["bodyUtf8"].str()).ok())
        .filter(|body| body["tools"].is_array() && last_user_text(body) == prompt)
        .collect()
}

/// The `count`th request for `prompt`, once it reached the mock.
pub(super) fn turn(mock: &MockProvider, prompt: &str, count: usize) -> Value {
    wait_for(Duration::from_secs(60), prompt, || {
        turns(mock, prompt).get(count - 1).cloned()
    })
}

fn tool_names(request: &Value) -> Vec<&str> {
    (request["tools"].as_array().unwrap().iter())
        .filter_map(|tool| tool["name"].as_str())
        .collect()
}

/// Waits until the screen of the Session `short` holds `text`.
fn shows(probe: &Probe, short: &str, text: &str) {
    wait_for(Duration::from_secs(60), text, || {
        screen_of(&probe.screen_output(short), probe.dirs.harness())
            .contains(text)
            .then_some(())
    });
}

/// The options the job of `short` keeps, each with its value.
fn kept(probe: &Probe, short: &str) -> Vec<String> {
    (probe.job(short)["respawnFlags"].as_array().unwrap().iter())
        .map(|word| word.as_str().unwrap().to_owned())
        .collect()
}

/// Nothing was started and no job made: neither a service nor a Session.
fn nothing_started(probe: &Probe, context: &str) {
    for left in ["daemon.lock", "daemon", "jobs"] {
        assert!(!probe.exists(left), "{context} left {left}");
    }
}

/// AC2 against `combined`: the Model, the effort, the agent and the permission mode count before
/// `--bg` as after it, and the first request shows them.
#[test]
fn options_on_either_side_of_bg_reach_the_first_request() {
    let recording = recorded(OPTIONS);
    let probe = placed();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    for (count, label) in [(1, "before"), (2, "after")] {
        let expected = recorded_launch(&recording, "combined", label);
        let argv = words(&expected["argv"]);
        let run = probe.bg(&argv, &mock);
        owned.record();
        let short = launched(&run, &expected);
        let request = turn(&mock, PROMPT, count);
        let first = &expected["firstRequest"];
        assert_eq!(request["model"], first["model"], "{label}");
        assert_eq!(
            request["output_config"]["effort"], first["effort"],
            "{label}"
        );
        let system = request["system"].to_string();
        assert!(system.contains("BLO_AGENT_INSTRUCTION"), "{label}");
        let tools = tool_names(&request);
        assert!(
            tools.contains(&"Read") && !tools.contains(&"Bash"),
            "{tools:?}"
        );
        shows(&probe, &short, expected["footerMode"].as_str().unwrap());
        let options = kept(&probe, &short);
        for pair in words(&expected["respawnFlags"]).chunks(2) {
            assert!(options.windows(2).any(|kept| kept == pair), "{options:?}");
        }
    }
    owned.end();
}

/// `agent-append`: the text of `--append-system-prompt` reaches the request after the agent's own
/// instructions (the order from chunk-apeq4vjx.js, `dKs`), and the job keeps both options; a
/// launch without it has no such text.
#[test]
fn an_appended_text_beside_an_agent_reaches_the_first_request() {
    let recording = recorded(VALUES);
    let probe = placed();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    for (count, label) in [(1, "both"), (2, "agent")] {
        let expected = recorded_launch(&recording, "agent-append", label);
        let run = probe.bg(&words(&expected["argv"]), &mock);
        owned.record();
        let short = launched(&run, &expected);
        let request = turn(&mock, PROMPT, count);
        let first = &expected["firstRequest"];
        assert_eq!(first["agentInstructionInSystem"], true);
        let main = request["system"][2]["text"].as_str().unwrap();
        let (instructions, after) = main.split_once("one word.").expect(label);
        assert!(instructions.contains("BLO_AGENT_INSTRUCTION"), "{main}");
        assert_eq!(
            after.trim(),
            first["appendedLine"].as_str().unwrap_or_default(),
            "{label}"
        );
        let options = kept(&probe, &short);
        // The recording's job keeps the Model that its setting names too, which no option gave.
        let given = words(&expected["argv"]);
        let flags = words(&expected["respawnFlags"]);
        for pair in flags.chunks(2).filter(|pair| given.contains(&pair[0])) {
            assert!(options.windows(2).any(|kept| kept == pair), "{options:?}");
        }
    }
    owned.end();
}

/// The stdio server `name` as a config names it.
fn server(probe: &Probe, name: &str) -> Value {
    let log = probe.dirs.harness().join(format!("{name}.jsonl"));
    json!({"command": mcp_peer::peer(), "args": ["--log", log]})
}

/// AC2 against `add-dir-relative`, `mcp-strict`, `plugin-dir`, `append` and `allowed`: a folder
/// and files named from the Workspace, only the server given, the plugin, the appended prompt and
/// the allowed tools reach the Session. An option that takes several words ends at the next one,
/// and a value that starts like a short option stays whole (`dash-joined`).
#[test]
fn folders_servers_plugins_prompts_and_tools_reach_the_first_request() {
    let probe = placed();
    let run = probe.dirs.harness().to_path_buf();
    let mut owned = Owned::new(&probe);
    let written = probe.workspace.join("written.txt");
    let input = json!({"file_path": written, "content": "BLO_WRITTEN\n"}).to_string();
    let script = run.join("write.sse");
    let call = common::mock::tool_use_script("msg_write", "toolu_write", "Write", &input);
    fs::write(&script, call).unwrap();
    let mock = MockProvider::start_with(
        probe.dirs.harness(),
        &[
            "--target-model",
            MAIN_MODEL,
            "--reply",
            "BLO_DONE",
            "--queue-events",
            script.to_str().unwrap(),
        ],
    );
    let config = json!({"mcpServers": {"blocfg": server(&probe, "blocfg")}});
    fs::write(run.join("mcp.json"), config.to_string()).unwrap();
    let user = server(&probe, "blouser");
    let log = user["args"][1].as_str().unwrap();
    let peer = user["command"].as_str().unwrap();
    let args = [
        "mcp", "add", "--scope", "user", "blouser", "--", peer, "--log", log,
    ];
    let added = probe.client(&args, &mock);
    assert_eq!(added.status.code(), Some(0), "{}", added.stderr);

    let launch = probe.bg(
        &[
            "--add-dir",
            r"..\extra",
            "--mcp-config",
            r"..\mcp.json",
            "--strict-mcp-config",
            "--plugin-dir",
            r"..\plug",
            "--append-system-prompt=-concise BLO_APPENDED_TEXT",
            "--allowedTools",
            "Write",
            "--bg",
            PROMPT,
        ],
        &mock,
    );
    owned.record();
    assert_eq!(launch.status.code(), Some(0), "{}", launch.stderr);
    let short = short_of(&launch.stdout);
    let request = turn(&mock, PROMPT, 1).to_string();
    let extra = run.join("extra").to_string_lossy().replace('\\', r"\\");
    assert!(request.contains(&extra), "{request}");
    assert!(request.contains("mcp__blocfg__echo"), "{request}");
    assert!(!request.contains("mcp__blouser__"), "{request}");
    assert!(request.contains("blo-skill"), "{request}");
    let appended = "-concise BLO_APPENDED_TEXT";
    assert!(request.contains(appended), "{request}");
    // The Write that `--allowedTools` allows runs without a question.
    wait_for(Duration::from_secs(60), "the allowed Write", || {
        fs::read_to_string(&written)
            .ok()
            .filter(|text| !text.is_empty())
    });
    let options = kept(&probe, &short);
    let folder = run.join("extra").to_string_lossy().into_owned();
    assert!(options.contains(&folder), "{options:?}");
    owned.end();
}

/// AC2 against `add-dir` and `allowed`, `after`: an option that takes several words takes the
/// prompt after it too, so the Session waits idle for one.
#[test]
fn an_option_of_several_words_takes_the_prompt_after_it() {
    let recording = recorded(OPTIONS);
    let probe = placed();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    // The service starts with a Session of its own.
    let seed = probe.bg(&["--bg"], &mock);
    owned.record();
    assert_eq!(seed.status.code(), Some(0), "{}", seed.stderr);
    for case in ["add-dir", "allowed"] {
        let expected = recorded_launch(&recording, case, "after");
        let argv = placed_words(&probe, &expected["argv"]);
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = probe.bg(&argv, &mock);
        owned.record();
        let short = short_of(&run.stdout);
        let printed = expected["stdoutUtf8"].as_str().unwrap();
        let printed = printed.replace("{short}", &short);
        assert_eq!(printed, block("claude", &short, Some(IDLE)), "{case}");
        assert_eq!(run.stdout, block("ryuzi", &short, Some(IDLE)), "{case}");
        assert_eq!((run.status.code(), run.stderr.as_str()), (Some(0), ""));
        idle_session(&probe, &short, &[]);
        let job = probe.job(&short);
        assert_eq!(
            (&job["intent"], &job["detail"]),
            (&expected["job"]["intent"], &expected["job"]["detail"])
        );
        let options = kept(&probe, &short);
        assert!(
            options.iter().any(|word| word.ends_with(PROMPT)),
            "{options:?}"
        );
    }
    assert!(turns(&mock, PROMPT).is_empty());
    owned.end();
}

/// The recorded words of bypass, each spelling of them on either side of `--bg`.
const BYPASS: [&str; 4] = ["bypass", "bypass-mode", "bypass-inherit", "allow-bypass"];

/// AC4 against `bypass`, `bypass-mode`, `bypass-inherit` and `allow-bypass`: without the recorded
/// consent no spelling of bypass starts a Session, also not Ryuzi's own `--yolo` (ADR 0061).
#[test]
fn bypass_without_its_recorded_consent_starts_nothing() {
    let recording = recorded(OPTIONS);
    let probe = placed();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    let before = probe.entries();
    let refused = |argv: &[&str], expected: &Value| {
        let run = probe.bg(argv, &mock);
        assert_eq!(run.stderr, ryuzi(&expected["stderrUtf8"]), "{argv:?}");
        assert_eq!(
            (run.status.code(), run.stdout.as_str()),
            (Some(1), ""),
            "{argv:?}"
        );
    };
    for case in BYPASS {
        for label in ["before", "after"] {
            let expected = recorded_launch(&recording, case, label);
            refused(&words(&expected["argv"]), &expected);
        }
    }
    let expected = recorded_launch(&recording, "bypass", "after");
    refused(&["--bg", "--yolo", PROMPT], &expected);
    assert_eq!(probe.entries(), before, "a refusal left something behind");
    owned.end();
}

/// AC4 against `bypass-consented`, `bypass-mode-consented` and `bypass-disabled`: with the consent
/// a person gave in the shell the Session bypasses permissions, and one that settings forbid it
/// says so and starts in the default mode.
#[test]
fn bypass_with_its_recorded_consent_reaches_the_session() {
    let recording = recorded(OPTIONS);
    let probe = placed();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let settings = |value: Value| {
        fs::write(probe.profile.join("settings.json"), value.to_string()).unwrap();
    };
    settings(json!({"skipDangerousModePermissionPrompt": true}));
    for case in ["bypass-consented", "bypass-mode-consented"] {
        let expected = recorded_launch(&recording, case, "after");
        let run = probe.bg(&words(&expected["argv"]), &mock);
        owned.record();
        assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
        let short = short_of(&run.stdout);
        shows(&probe, &short, expected["footerMode"].as_str().unwrap());
    }
    settings(json!({
        "skipDangerousModePermissionPrompt": true,
        "permissions": {"disableBypassPermissionsMode": "disable"},
    }));
    let expected = recorded_launch(&recording, "bypass-disabled", "after");
    let run = probe.bg(&words(&expected["argv"]), &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let short = short_of(&run.stdout);
    let notice = expected["notice"].as_str().unwrap();
    wait_for(Duration::from_secs(60), notice, || {
        text_of(&probe.screen_output(&short))
            .contains(notice)
            .then_some(())
    });
    turn(&mock, PROMPT, 3);
    let screen = screen_of(&probe.screen_output(&short), probe.dirs.harness());
    assert!(!screen.contains("bypass permissions on"), "{screen}");
    owned.end();
}

/// AC4: an option the reference takes with `--bg` and Ryuzi does not yet ends the launch with its
/// name, before a service or a Session starts.
#[test]
fn an_option_ryuzi_lacks_ends_the_launch_with_its_name() {
    let probe = placed();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    let before = probe.entries();
    let flag = probe.dirs.harness().join("flag.json");
    fs::write(&flag, r#"{"model": "claude-sonnet-4-6"}"#).unwrap();
    let flag = flag.to_string_lossy().into_owned();
    for (given, named) in [
        (&["--restricted"][..], "--restricted"),
        (&["--setting-sources", "user"], "--setting-sources"),
        (&["--setting-sources=user"], "--setting-sources"),
        (&["--settings", &flag], "--settings"),
        (&["--plugin-dir-no-mcp", r"..\plug"], "--plugin-dir-no-mcp"),
        (&["--name", "Blo Given Name"], "--name"),
        (&["-n", "Blo Given Name"], "-n"),
        (&["--verbose"], "--verbose"),
        (&["--continue"], "--continue"),
        (&["--fork-session"], "--fork-session"),
        (&["--exec", "echo blo"], "--exec"),
        (&["--exec=echo blo"], "--exec"),
        (&["--permission-mode", "auto"], "--permission-mode"),
        (
            &[
                "--resume",
                "0c12c12c-1111-4222-8333-c12c12c00001",
                "--model",
                "m",
            ],
            "--model",
        ),
    ] {
        for argv in [
            [&["--bg"], given, &[PROMPT]].concat(),
            [given, &["--bg", PROMPT]].concat(),
        ] {
            let run = probe.bg(&argv, &mock);
            assert_eq!(
                (run.status.code(), run.stdout.as_str()),
                (Some(1), ""),
                "{argv:?}: {}",
                run.stderr
            );
            assert!(run.stderr.contains(named), "{argv:?}: {}", run.stderr);
        }
    }
    nothing_started(&probe, "a refusal");
    assert_eq!(probe.entries(), before, "a refusal left something behind");
    assert!(mock.finish().is_empty());
    owned.end();
}

/// `refusals`: a usage error of an option does not end the launch. The service starts the Session,
/// whose process ends with the parser's words, and its job fails with them; so does an agent that
/// does not exist, which the launch warns of, and a file of servers that does not.
#[test]
fn a_usage_error_fails_the_session_not_the_launch() {
    let recording = recorded(OPTIONS);
    let probe = placed();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    // A service whose Sessions have all ended exits, so one waits idle beside them.
    let seed = probe.bg(&["--bg"], &mock);
    owned.record();
    assert_eq!(seed.status.code(), Some(0), "{}", seed.stderr);
    let starting = seed.stderr.as_str();
    for label in [
        "unknown",
        "unknown-before",
        "model-missing",
        "mode-bogus",
        "agent-missing",
        "mcp-missing",
    ] {
        let mut expected = recorded_launch(&recording, "refusals", label);
        let said = expected["stderrUtf8"].as_str().unwrap();
        expected["stderrUtf8"] = said.replace(starting, "").into();
        let argv = placed_words(&probe, &expected["argv"]);
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = probe.bg(&argv, &mock);
        owned.record();
        let short = launched(&run, &expected);
        let job = wait_for(Duration::from_secs(60), "the failed job", || {
            let job = probe.job(&short);
            (job["state"] == "failed").then_some(job)
        });
        let detail = job["detail"].as_str().unwrap();
        let recorded = expected["job"]["detail"].as_str().unwrap();
        match label {
            // Ryuzi's own agents (ADR 0003), and its own words for the file.
            "agent-missing" => {
                let (words, _) = recorded.split_once(" blo-reviewer, ").unwrap();
                assert!(detail.starts_with(words), "{detail}");
                assert!(detail.contains("blo-reviewer"), "{detail}");
            }
            "mcp-missing" => {
                assert!(
                    detail.starts_with("exit 1 before init — Error: "),
                    "{detail}"
                );
                assert!(detail.contains("none.json"), "{detail}");
            }
            // ADR 0025: no auto mode among the choices.
            _ => assert_eq!(detail, recorded.replace("auto, ", ""), "{label}"),
        }
        assert_eq!(job["intent"], expected["job"]["intent"], "{label}");
    }
    assert!(turns(&mock, PROMPT).is_empty());
    owned.end();
}

/// Runs the recorded words `argv` with the run folder as the home folder, as
/// bg-launch-values-piped.json has it.
fn at_home(probe: &Probe, argv: &Value, mock: &MockProvider) -> Run {
    let argv = placed_words(probe, argv);
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let mut command = probe.command(&probe.workspace, &argv, mock);
    for name in ["USERPROFILE", "HOME"] {
        command.env(name, probe.dirs.harness());
    }
    run(command)
}

/// AC4 against `add-dir-untrusted`, `home`, `repository` and `beside`: the Session would take an
/// added folder without a question, so one that is not trusted ends the launch, however it is
/// named, before the consent to bypass and an unknown option are looked at.
#[test]
fn an_added_folder_that_is_not_trusted_ends_the_launch() {
    let (options, values) = (recorded(OPTIONS), recorded(VALUES));
    let probe = placed();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let folder = probe.dirs.harness().to_string_lossy().into_owned();
    for (recording, case, label) in [
        (&options, "add-dir-untrusted", "before"),
        (&values, "home", "untrusted"),
        (&values, "home", "untrusted-second"),
        (&values, "home", "home-itself"),
        (&values, "repository", "inside"),
        (&values, "repository", "root"),
        (&values, "beside", "folder-and-bypass"),
        (&values, "beside", "folder-and-unknown"),
    ] {
        let expected = recorded_launch(recording, case, label);
        let run = at_home(&probe, &expected["argv"], &mock);
        assert_eq!(
            run.stderr,
            ryuzi(&expected["stderrUtf8"]).replace("{run}", &folder),
            "{case}/{label}"
        );
        assert_eq!(
            (run.status.code(), run.stdout.as_str()),
            (Some(1), ""),
            "{case}/{label}"
        );
    }
    nothing_started(&probe, "a refusal");

    let expected = recorded_launch(&values, "home", "trusted");
    let run = at_home(&probe, &expected["argv"], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let extra = probe.dirs.harness().join("extra");
    let extra = extra.to_string_lossy().into_owned();
    let request = turn(&mock, PROMPT, 1).to_string();
    assert!(request.contains(&extra.replace('\\', r"\\")), "{request}");
    let options = kept(&probe, &short_of(&run.stdout));
    assert!(options.contains(&extra), "{options:?}");
    owned.end();
}

/// `sentence-tools-first`, `sentence-tools` and `beside`: a prompt after a list of tools is one of
/// its values, and what it names would be granted, so the launch ends before anything else of it
/// is looked at.
#[test]
fn a_prompt_taken_for_a_list_of_tools_ends_the_launch() {
    let recording = recorded(VALUES);
    let probe = placed();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    for (case, label) in [
        ("sentence-tools-first", "cold"),
        ("sentence-tools", "long"),
        ("sentence-tools", "alias"),
        ("sentence-tools", "before-bg"),
        ("beside", "tools-and-bypass"),
        ("beside", "tools-and-unknown"),
        ("beside", "tools-and-folder"),
    ] {
        let expected = recorded_launch(&recording, case, label);
        let run = probe.bg(&words(&expected["argv"]), &mock);
        let said = expected["stderrUtf8"].as_str().unwrap();
        assert_eq!(run.stderr, said.replace("Claude Code", "Ryuzi"), "{label}");
        assert_eq!(
            (run.status.code(), run.stdout.as_str()),
            (Some(1), ""),
            "{label}"
        );
    }
    nothing_started(&probe, "a refusal");
    owned.end();
}

/// `sentence-other-first` and `sentence-other`: a prompt that `--add-dir` took is named before the
/// service starts, and the Session waits idle for one. Ryuzi takes one file of servers yet, so
/// the launch whose `--mcp-config` took the prompt ends, and names it.
#[test]
fn a_prompt_taken_for_a_folder_is_named() {
    let recording = recorded(VALUES);
    let probe = placed();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    fs::write(
        probe.dirs.harness().join("mcp.json"),
        r#"{"mcpServers": {"blocfg": {"command": "blo-none"}}}"#,
    )
    .unwrap();
    let launch = |case: &str, label: &str| {
        let expected = recorded_launch(&recording, case, label);
        let argv = placed_words(&probe, &expected["argv"]);
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let said = expected["stderrUtf8"].as_str().unwrap().to_owned();
        (probe.bg(&argv, &mock), said)
    };
    let (run, said) = launch("sentence-other", "mcp-config");
    let (named, _) = said.split_once(", so the session").unwrap();
    assert_eq!(
        run.stderr,
        format!(
            "{named} · put a prompt before --mcp-config or after --\n\
             Error: --mcp-config requires exactly one JSON file path.\n"
        )
    );
    assert_eq!((run.status.code(), run.stdout.as_str()), (Some(1), ""));
    nothing_started(&probe, "a refusal");

    let (run, said) = launch("sentence-other-first", "cold");
    owned.record();
    assert_eq!(run.stderr, said);
    let short = short_of(&run.stdout);
    assert_eq!(run.stdout, block("ryuzi", &short, Some(IDLE)));
    idle_session(&probe, &short, &[]);
    owned.end();
}

/// `beside-workspace`: of two reasons to end a launch in a Workspace that is not trusted, that one
/// comes last, and a prompt that `--add-dir` took is named before it.
#[test]
fn a_launch_with_two_reasons_to_end_names_the_recorded_one() {
    let recording = recorded(VALUES);
    let probe = placed();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    let file = probe.profile.join(".ryuzi.json");
    let mut state: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    let workspace = probe.workspace.to_string_lossy().into_owned();
    let trusted = state["projects"].as_object_mut().unwrap();
    assert!(trusted.remove(&workspace.replace('\\', "/")).is_some());
    fs::write(file, state.to_string()).unwrap();
    let run_folder = probe.dirs.harness().to_string_lossy().into_owned();
    for label in ["tools", "folder", "bypass", "print", "unknown", "note"] {
        let expected = recorded_launch(&recording, "beside-workspace", label);
        let run = at_home(&probe, &expected["argv"], &mock);
        let said = ryuzi(&expected["stderrUtf8"])
            .replace("Claude Code", "Ryuzi")
            .replace(r"{run}\ws", &workspace)
            .replace("{run}", &run_folder);
        assert_eq!(run.stderr, said, "{label}");
        assert_eq!(
            (run.status.code(), run.stdout.as_str()),
            (Some(1), ""),
            "{label}"
        );
    }
    nothing_started(&probe, "a refusal");
    owned.end();
}

/// A recorded usage in Ryuzi's words: its names, and only the options it has.
fn usage(argv: &[&str], recorded: &Value) -> String {
    let text = ryuzi(recorded).replace("Claude", "Ryuzi");
    if argv[0] != "agents" {
        return text;
    }
    // Ryuzi has neither `--restricted` nor `--setting-sources` yet, and takes one `--mcp-config`.
    let (mut kept, mut row) = (String::new(), "");
    for line in text.lines() {
        if line.starts_with("  -") {
            row = line.trim_start().split(' ').next().unwrap();
        }
        match row {
            "--restricted" | "--setting-sources" if !line.is_empty() => {}
            "--mcp-config" => kept += &format!("{}\n", line.trim_end_matches(" (repeatable)")),
            _ => kept += &format!("{line}\n"),
        }
    }
    kept
}

/// AC5 against `help`, `helpOff` and `help-unknown`: `--help` and `-h` of the six commands, and
/// of `kill`, print the usage on stdout and start no service. With the view off only `agents`,
/// whose options are read first, prints it; an unknown one before `--help` does not count.
#[test]
fn help_of_each_background_command_prints_its_usage() {
    let recording = recorded(OPTIONS);
    let probe = Probe::seeded();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    let before = probe.entries();
    let mut replayed = std::collections::BTreeSet::new();
    let unknown = recorded_launch(&recorded(VALUES), "help-unknown", "unknown");
    let mut asked = vec![(&unknown, false)];
    for (case, off) in [("help", false), ("helpOff", true)] {
        let rows = recording["expected"][case].as_array().unwrap();
        asked.extend(rows.iter().map(|expected| (expected, off)));
    }
    for (expected, off) in asked {
        let argv = words(&expected["argv"]);
        let mut command = probe.command(&probe.workspace, &argv, &mock);
        if off {
            command.env("RYUZI_DISABLE_AGENT_VIEW", "1");
        }
        let run = run(command);
        assert_eq!(
            run.stdout,
            usage(&argv, &expected["stdoutUtf8"]),
            "{argv:?}"
        );
        let said = ryuzi(&expected["stderrUtf8"]).replace("CLAUDE_CODE_", "RYUZI_");
        assert_eq!(run.stderr, said, "{argv:?}");
        assert_eq!(
            run.status.code().map(i64::from),
            expected["exitCode"].as_i64(),
            "{argv:?}"
        );
        replayed.insert(argv[0].to_owned());
    }
    assert_eq!(
        replayed.into_iter().collect::<Vec<_>>(),
        ["agents", "attach", "kill", "logs", "respawn", "rm", "stop"]
    );
    assert_eq!(probe.entries(), before, "help left something behind");
    assert!(mock.finish().is_empty());
    owned.end();
}
