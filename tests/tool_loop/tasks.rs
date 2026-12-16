use super::*;
use serde_json::Value;
use std::process::Output;

const ID: &str = "44e454d0-2b24-4600-841b-ffe4881e4b95";
const TASKS: [&str; 4] = ["TaskCreate", "TaskGet", "TaskList", "TaskUpdate"];

fn script(call: &Value) -> String {
    let id = call["id"].as_str().unwrap();
    tool_use_script(
        &format!("msg_{id}"),
        id,
        call["name"].as_str().unwrap(),
        &call["input"].to_string(),
    )
}

// Keep a single endpoint for both launches so the saved recipient still matches.
fn replay(model: &str, env: &Value, scripts: Vec<String>, resume: bool) -> ToolRun {
    let dirs = FreshDirs::new();
    let mut args = Vec::new();
    for (i, body) in scripts.iter().enumerate() {
        let path = dirs.harness().join(format!("queue-{i}.sse"));
        fs::write(&path, body).unwrap();
        args.extend([
            "--queue-events".to_owned(),
            path.to_str().unwrap().to_owned(),
        ]);
    }
    let args = args.iter().map(String::as_str).collect::<Vec<_>>();
    let mock = MockProvider::start_with(dirs.harness(), &args);
    let launch = |prompt, flag| {
        let mut command = dirs.command(&[
            "-p",
            prompt,
            flag,
            ID,
            "--model",
            model,
            "--output-format",
            "json",
        ]);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .envs(dirs.git_guard());
        for name in ["ENABLE_TODO_TOOLS", "ENABLE_TASKS"] {
            if let Some(value) = env[format!("CLAUDE_CODE_{name}")].as_str() {
                command.env(format!("RYUZI_{name}"), value);
            }
        }
        let output = feed(&mut command);
        assert!(output.status.success(), "{output:?}");
        output
    };
    let mut output = launch("Hi.", "--session-id");
    if resume {
        output = launch("Again.", "--resume");
    }
    ToolRun {
        output,
        requests: mock.finish(),
        dirs,
    }
}

#[test]
fn task_offers_in_print() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../fixtures/selection/task-tools-offer-by-model.json"
    ))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        if !name.starts_with("print-") {
            continue;
        }
        // Deliberate difference (ADR 0059): the recording gives another vendor's Model none of
        // the four; Ryuzi gives them by default. `task_tools_default_only_to_measured_models`
        // covers that case.
        if !case["mockTargetModel"].as_str().unwrap().contains("claude") {
            continue;
        }
        let scripts = case["scriptedReplies"]
            .as_array()
            .unwrap()
            .iter()
            .map(|reply| match reply["text"].as_str() {
                Some(text) => common::mock::text_script(&format!("msg_{text}"), text),
                None => script(&reply["toolUse"]),
            })
            .collect();
        let observed = &case["observed"];
        let launches = observed["launches"].as_array().unwrap();
        let run = replay(
            case["mockTargetModel"].as_str().unwrap(),
            &case["environment"],
            scripts,
            launches.len() == 2,
        );
        let requests = launches
            .iter()
            .flat_map(|l| l["requests"].as_array().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(run.requests.len(), requests.len(), "{name}");
        let definitions = &observed["definitions"];
        let announcement = if definitions["TaskCreate"].is_object() {
            common::ANNOUNCEMENT.replace("WebFetch", &format!("{}\nWebFetch", TASKS.join("\n")))
        } else {
            common::ANNOUNCEMENT.to_owned()
        };
        let mut previous = &Value::Null;
        for (request, recorded) in run.requests.iter().zip(requests) {
            let body: Value = serde_json::from_str(request["bodyUtf8"].str()).unwrap();
            let tools = body["tools"].as_array().unwrap();
            if recorded["tools"] != "as in the request before" {
                previous = &recorded["tools"];
            }
            let expected = previous
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s.as_str().unwrap().trim_end_matches(" (defer_loading)"))
                .filter(|s| OFFERED.contains(s) || TASKS.contains(s))
                .collect::<Vec<_>>();
            assert_eq!(
                tools
                    .iter()
                    .map(|t| t["name"].as_str().unwrap())
                    .collect::<Vec<_>>(),
                expected,
                "{name}"
            );
            let content = &body["messages"][1]["content"];
            let text = content
                .as_str()
                .unwrap_or_else(|| content[0]["text"].as_str().unwrap());
            assert!(text.ends_with(&announcement), "{name}: {text}");
            for tool in tools {
                let key = tool["name"].as_str().unwrap();
                if TASKS.contains(&key) {
                    assert_eq!(tool["input_schema"], definitions[key]["input_schema"]);
                }
            }
        }
        let result = &run.tool_results(run.requests.len() - 1)[0];
        let text = result["content"].str();
        if definitions["TaskCreate"].is_object() {
            let hits = text
                .lines()
                .filter_map(|line| line.strip_prefix("<function>"))
                .map(|line| {
                    serde_json::from_str::<Value>(line.strip_suffix("</function>").unwrap())
                        .unwrap()["name"]
                        .clone()
                })
                .collect::<Vec<_>>();
            assert_eq!(hits, TASKS, "{name}");
        } else {
            assert_eq!(text, "No matching deferred tools found", "{name}");
        }
    }
}

#[test]
fn task_tools_default_only_to_measured_models() {
    for model in [MODEL, "claude-sonnet-4-7", "claude-sonnet-4-6", "gpt-4o"] {
        let setup = Setup {
            env: vec![("ANTHROPIC_MODEL", model.into())],
            ..Setup::default()
        };
        let run = ToolRun::new(&["-p", "tasks"], &setup, |_| {
            vec![
                tool_use_script(
                    "msg_find",
                    "find",
                    "ToolSearch",
                    r#"{"query":"select:TaskCreate"}"#,
                ),
                tool_use_script(
                    "msg_create",
                    "create",
                    "TaskCreate",
                    r#"{"subject":"a","description":"b"}"#,
                ),
            ]
        });
        assert_eq!(run.offered()[0], OFFERED);
        let announced = run.bodies()[0]["messages"].to_text().contains("TaskCreate");
        // A Claude name follows the comparator's list; another vendor's name gets the four by
        // default (ADR 0059).
        assert_eq!(
            announced,
            model == "claude-sonnet-4-6" || model == "gpt-4o",
            "{model}"
        );
        let created = &run.tool_results(2)[0]["content"];
        if announced {
            assert_eq!(created.str(), "Task #1 created successfully: a");
        } else {
            assert_eq!(run.offered()[1], OFFERED);
            assert_eq!(
                run.tool_results(1)[0]["content"].str(),
                "No matching deferred tools found"
            );
            assert!(created.str().contains("No such tool available"));
            assert!(!run.dirs.dir("config").join("tasks").exists());
        }
    }
}

#[test]
fn task_changes_and_journal_replay_in_print() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../fixtures/terminal/task-list-120x40.json"
    ))
    .unwrap();
    let expected = &fixture["expected"];
    let pairs =
        ["second", "third", "fourth", "fifth"].map(|n| &expected[format!("{n}RequestNewMessages")]);
    let mut scripts = pairs
        .iter()
        .map(|pair| script(&pair[0]["content"][0]))
        .collect::<Vec<_>>();
    scripts.push(common::mock::text_script("msg_done", "TK-DONE"));
    let run = replay(MODEL, &fixture["comparatorEnvironment"], scripts, true);
    assert_eq!(run.requests.len(), 6);
    let profile = run.dirs.dir("config");
    let disk = &expected["additionalEntriesAfterExit"];
    let paths = run.dirs.entries("config");
    let tasks = paths
        .iter()
        .filter(|p| p.starts_with("tasks/"))
        .map(|p| p.replace(ID, "{sessionId}"))
        .collect::<Vec<_>>();
    assert_eq!(json!(tasks), disk["profile"]);
    for (path, value) in disk["files"].as_object().unwrap() {
        let bytes = fs::read(profile.join(path.replace("{sessionId}", ID))).unwrap();
        assert_eq!(&serde_json::from_slice::<Value>(&bytes).unwrap(), value);
    }
    let journal = paths.iter().find(|p| p.ends_with(".jsonl")).unwrap();
    let records = fs::read_to_string(profile.join(journal))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    let resumed = &run.bodies()[5]["messages"];
    for (i, pair) in pairs.iter().enumerate().skip(1) {
        let block = &pair[1]["content"][0];
        assert_eq!(
            serde_json::from_str::<Value>(&run.tool_results(i + 1)[0].to_text()).unwrap(),
            *block
        );
        let record = records
            .iter()
            .find(|r| r["message"]["content"][0]["tool_use_id"] == block["tool_use_id"])
            .unwrap();
        assert_eq!(
            record["toolUseResult"],
            expected["journal"]["toolUseResults"][i]
        );
        assert_eq!(
            record["permissionDecision"],
            expected["journal"]["permissionDecision"]
        );
        assert_eq!(record["toolResultScreened"], false);
        assert!(resumed
            .to_text()
            .contains(block["content"].as_str().unwrap()));
    }
}

fn launch_for_tasks(dirs: &FreshDirs, mock: &MockProvider, prompt: &str, flag: &str) -> Output {
    let mut command = dirs.command(&[
        "-p",
        prompt,
        flag,
        ID,
        "--model",
        "claude-sonnet-4-6",
        "--output-format",
        "json",
    ]);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard());
    let output = feed(&mut command);
    assert!(output.status.success(), "{output:?}");
    output
}

fn queue_scripts(dirs: &FreshDirs, scripts: &[String]) -> Vec<String> {
    scripts
        .iter()
        .enumerate()
        .map(|(i, body)| {
            let path = dirs.harness().join(format!("queue-{i}.sse"));
            fs::write(&path, body).unwrap();
            path.to_str().unwrap().to_owned()
        })
        .collect()
}

fn task_script(id: &str, name: &str, input: Value) -> String {
    script(&json!({"id":id,"name":name,"input":input}))
}

fn task_scripts() -> Vec<String> {
    vec![
        task_script(
            "c1",
            "TaskCreate",
            json!({"subject":"first","description":"one"}),
        ),
        task_script(
            "c2",
            "TaskCreate",
            json!({"subject":"second","description":"two"}),
        ),
        common::mock::text_script("msg_done1", "DONE1"),
        task_script(
            "c3",
            "TaskCreate",
            json!({"subject":"third","description":"three"}),
        ),
        task_script("l1", "TaskList", json!({})),
        common::mock::text_script("msg_done2", "DONE2"),
    ]
}

fn task_mock(dirs: &FreshDirs, scripts: &[String]) -> MockProvider {
    let files = queue_scripts(dirs, scripts);
    let mut args = Vec::new();
    for body in &files {
        args.extend(["--queue-events".to_owned(), body.clone()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    MockProvider::start_with(dirs.harness(), &args)
}

#[test]
fn reopened_session_reads_back_its_task_list() {
    let dirs = FreshDirs::new();
    let mock = task_mock(&dirs, &task_scripts());
    launch_for_tasks(&dirs, &mock, "Hi.", "--session-id");
    let output = launch_for_tasks(&dirs, &mock, "Again.", "--resume");
    let run = ToolRun {
        output,
        requests: mock.finish(),
        dirs,
    };
    assert_eq!(run.requests.len(), 6);
    assert_eq!(
        run.tool_results(4)[0]["content"].str(),
        "Task #3 created successfully: third"
    );
    let list: Value = serde_json::from_str(run.tool_results(5)[0]["content"].str()).unwrap();
    let items = list.as_array().unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(
        items
            .iter()
            .map(|task| (
                task["id"].as_str().unwrap(),
                task["subject"].as_str().unwrap()
            ))
            .collect::<Vec<_>>(),
        [("1", "first"), ("2", "second"), ("3", "third")]
    );
    let folder = run.dirs.dir("config").join("tasks").join(ID);
    let mut names = fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.ends_with(".json"))
        .collect::<Vec<_>>();
    names.sort();
    assert_eq!(names, ["1.json", "2.json", "3.json"]);
    for (index, name) in ["1.json", "2.json"].into_iter().enumerate() {
        let saved: Value = serde_json::from_slice(&fs::read(folder.join(name)).unwrap()).unwrap();
        assert_eq!(saved, items[index]);
    }
}

#[test]
fn reopened_session_skips_task_files_it_cannot_read() {
    let dirs = FreshDirs::new();
    let mock = task_mock(&dirs, &task_scripts());
    launch_for_tasks(&dirs, &mock, "Hi.", "--session-id");
    let folder = dirs.dir("config").join("tasks").join(ID);
    fs::write(folder.join("notes.json"), b"not a task").unwrap();
    fs::write(folder.join("4.json"), b"[]").unwrap();
    let output = launch_for_tasks(&dirs, &mock, "Again.", "--resume");
    let run = ToolRun {
        output,
        requests: mock.finish(),
        dirs,
    };
    assert_eq!(
        run.tool_results(4)[0]["content"].str(),
        "Task #3 created successfully: third"
    );
    let list: Value = serde_json::from_str(run.tool_results(5)[0]["content"].str()).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 3);
    let folder = run.dirs.dir("config").join("tasks").join(ID);
    assert_eq!(fs::read(folder.join("notes.json")).unwrap(), b"not a task");
    assert_eq!(fs::read(folder.join("4.json")).unwrap(), b"[]");
}

#[test]
fn task_input_validation() {
    let setup = Setup {
        env: vec![("RYUZI_ENABLE_TODO_TOOLS", "true".into())],
        ..Setup::default()
    };
    let run = ToolRun::new(&["-p", "tasks"], &setup, |_| {
        [
            (
                "ToolSearch",
                json!({"query":"select:TaskCreate,TaskGet,TaskList,TaskUpdate"}),
            ),
            ("TaskCreate", json!({"subject":"a"})),
            ("TaskGet", json!({"taskId":1})),
            ("TaskList", json!({"extra":true})),
            ("TaskUpdate", json!({"taskId":"1","status":"done"})),
            ("TaskUpdate", json!({"taskId":"1","addBlocks":[1]})),
            (
                "TaskCreate",
                json!({"subject":"a","description":"b","metadata":null}),
            ),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (name, input))| script(&json!({"name":name,"id":format!("t{i}"),"input":input})))
        .collect()
    });
    for i in 2..=7 {
        let result = &run.tool_results(i)[0];
        assert!(result["is_error"].bool());
        assert!(result["content"].str().contains("InputValidationError"));
    }
    assert!(!run.dirs.dir("config").join("tasks").exists());
}
