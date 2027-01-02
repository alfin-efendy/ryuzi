//! Print mode: the tool loop through the Anthropic adapter's event stream. A tool_use
//! block, the permission decision made before any effect, the tool's execution or its denial, the
//! correlated tool_result and the next request, checked against print fixtures and
//! The stream-json tool records with the packaged binary and `tools/mock-provider` (seams S1, S3
//! and S4). Ryuzi keeps the comparator's tool names, inputs, rule syntax and short results, with
//! its own name in their identity spans, and has no auto mode or hosted check (ADR 0025).
//!
//! The tests add the Read, Grep and Glob results of print fixtures and the workspace boundary of
//! the settings fixtures': a read outside the working directories, `--add-dir`,
//! `permissions.additionalDirectories` and the Read rule forms.

#[path = "tool_loop/agent.rs"]
mod agent;
#[path = "common/agent_gates.rs"]
mod agent_gates;
#[path = "tool_loop/agent_members.rs"]
mod agent_members;
#[path = "tool_loop/agent_model.rs"]
mod agent_model;
#[path = "tool_loop/agent_modes.rs"]
mod agent_modes;
#[path = "tool_loop/agent_options.rs"]
mod agent_options;
#[path = "tool_loop/agent_types.rs"]
mod agent_types;
#[path = "tool_loop/budget.rs"]
mod budget;
mod common;
#[path = "common/mcp.rs"]
mod mcp;
#[path = "common/mcp_result.rs"]
mod mcp_result;
#[cfg(windows)]
#[path = "common/notebook.rs"]
mod notebook;
#[path = "tool_loop/tasks.rs"]
mod tasks;
#[path = "common/web_search.rs"]
mod web_search;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use common::fetch::FetchReceiver;
use common::json::{quote, Json};
use common::mock::{tool_use_script, MockProvider};
use common::{FreshDirs, OFFERED, SUBAGENT_OFFERED};
use serde_json::json;
use web_search::{Service, ANSWER, BIRD, ENDPOINT};

mod skill {
    use super::*;
    use serde_json::Value;

    fn fixture(name: &str) -> Value {
        let recorded = common::fixture(&format!("extensions/{name}.json"));
        serde_json::from_str(&recorded.to_text()).unwrap()
    }

    fn seed(setup: &mut Setup, root: &str, files: &Value) {
        for (file, body) in files.as_object().unwrap() {
            setup.contents.push((
                format!("{root}/{}", file.replace(".claude/", ".ryuzi/")),
                body.as_str().unwrap().as_bytes().to_vec(),
            ));
        }
    }

    fn replay(case: &Value, setup: &Setup, calls: &[Value]) -> ToolRun {
        let args = case["argv"]
            .as_array()
            .unwrap()
            .iter()
            .map(|arg| arg.as_str().unwrap())
            .collect::<Vec<_>>();
        let run = ToolRun::new(&args, setup, |ws| {
            let mut scripts = Vec::new();
            for call in calls {
                let mut input = call["input"].clone();
                if let Some(path) = input["file_path"].as_str() {
                    input["file_path"] =
                        json!(ryuzi_text(path, ws).replace('\\', std::path::MAIN_SEPARATOR_STR));
                }
                scripts.push(tool_use_script(
                    &format!("msg_{}", scripts.len()),
                    call["id"].as_str().unwrap(),
                    call["name"].as_str().unwrap(),
                    &input.to_string(),
                ));
            }
            scripts.push(common::mock::text_script("msg_done", "Done."));
            scripts
        });
        assert_eq!(run.code(), Some(0), "{}", run.stderr());
        assert_eq!(run.stderr(), "");
        let expect = &case["expect"];
        assert_eq!(json!(run.requests.len()), expect["providerRequests"]);
        let output: Value = serde_json::from_str(run.stdout()).unwrap();
        for (key, value) in expect["stdoutJson"].as_object().unwrap() {
            assert_eq!(&output[key], value, "{key}");
        }
        run
    }

    fn rooted(text: &str, dirs: &FreshDirs) -> String {
        ryuzi_text(text, &dirs.workspace)
            .replace("{profileDir}", &dirs.dir("config").to_string_lossy())
            .replace(".claude", ".ryuzi")
            .replace('\\', std::path::MAIN_SEPARATOR_STR)
    }

    fn journal(dirs: &FreshDirs) -> Vec<Value> {
        let path = dirs
            .entries("config")
            .into_iter()
            .find(|p| p.ends_with(".jsonl"))
            .unwrap();
        fs::read_to_string(dirs.dir("config").join(path))
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn recorded(index: usize) {
        let fixture = fixture("skill-tool-print");
        let case = &fixture["cases"][index];
        let mut setup = Setup {
            trusted: true,
            ..Setup::default()
        };
        seed(
            &mut setup,
            "ws",
            case.get("contributions")
                .unwrap_or(&fixture["contributions"]),
        );
        let expect = &case["expect"];
        let mut exchanges = ["secondRequestNewMessages", "thirdRequestNewMessages"]
            .into_iter()
            .filter_map(|key| expect.get(key).cloned())
            .collect::<Vec<_>>();
        let calls = exchanges
            .iter()
            .map(|pair| pair[0]["content"][0].clone())
            .collect::<Vec<_>>();
        let run = replay(case, &setup, &calls);
        let records = journal(&run.dirs);
        let results = records
            .iter()
            .filter(|r| r["message"]["content"][0]["type"] == "tool_result")
            .collect::<Vec<_>>();
        assert_eq!(results.len(), calls.len());
        let bodies = run
            .requests
            .iter()
            .map(|r| serde_json::from_str::<Value>(r["bodyUtf8"].str()).unwrap())
            .collect::<Vec<_>>();
        let first = &bodies[0];
        assert!(!first.to_string().contains("PROBE_SKILL_BODY"));
        assert_eq!(first["messages"][1]["role"], "system");
        let environment = &first["messages"][1]["content"][0]["text"];
        let listed = !expect["prose"]["markers"].as_array().unwrap().is_empty();
        assert_eq!(
            environment.as_str().unwrap().contains(
                "The Skill tool can load these skills:\n\n- probe-skill: PROBE_SKILL_DESC"
            ),
            listed
        );
        assert_eq!(
            first.to_string().matches("PROBE_SKILL_DESC").count(),
            usize::from(listed)
        );
        for body in &bodies {
            assert_eq!(body["model"], fixture["expected"]["requestModel"]);
            let mut definition = body["tools"]
                .as_array()
                .unwrap()
                .iter()
                .find(|t| t["name"] == "Skill")
                .expect("Skill offered")
                .clone();
            definition.as_object_mut().unwrap().remove("description");
            for property in definition["input_schema"]["properties"]
                .as_object_mut()
                .unwrap()
                .values_mut()
            {
                property.as_object_mut().unwrap().remove("description");
            }
            assert_eq!(definition, fixture["expected"]["definitions"][0]);
        }
        for (i, pair) in exchanges.iter_mut().enumerate() {
            let messages = &bodies[i + 1]["messages"];
            assert_eq!(&messages[1]["content"], environment);
            let mut sent = messages.as_array().unwrap()[2 + i * 2..].to_vec();
            for block in sent[1]["content"].as_array_mut().unwrap() {
                block.as_object_mut().unwrap().remove("cache_control");
            }
            let content = &mut pair[1]["content"];
            if let Some(text) = content[1]["text"].as_str() {
                content[1]["text"] = json!(rooted(text, &run.dirs));
            }
            if let Some(head) = content[0]["content"]["startsWith"].as_str() {
                content[0]["content"] = json!(format!("{head} Only the user can start it, by typing /probe-skill. Say so, and do not carry out its steps in another way.</tool_use_error>"));
            } else if i == 0 && index == 5 {
                let head = content[0]["content"].as_str().unwrap();
                content[0]["content"] = json!(format!("{head} This skill declares tools of its own, so a person has to approve loading it, and nobody can be asked here."));
            }
            assert_eq!(json!(sent), *pair);
            let result = results[i];
            if calls[i]["name"] == "Bash" {
                // The Bash result's metadata in skill-tool-print.json is outside this item.
                let mut blocks = pair[1]["content"].clone();
                blocks[0]["outcome"] = json!("ran");
                assert_eq!(result["message"]["content"], blocks);
                continue;
            }
            let expected = &expect["journalUserRecords"][i];
            let assistant = records
                .iter()
                .find(|r| r["message"]["content"][0]["id"] == calls[i]["id"])
                .unwrap();
            assert_eq!(result["sourceToolAssistantUUID"], assistant["uuid"]);
            assert_eq!(
                result["message"]["content"][0]["content"],
                pair[1]["content"][0]["content"]
            );
            assert_eq!(
                result["message"]["content"][0]["tool_use_id"],
                calls[i]["id"]
            );
            for key in [
                "toolUseResult",
                "permissionDecision",
                "toolDenialKind",
                "toolResultTypedCommand",
                "toolResultScreened",
            ] {
                let present = expected["keys"]
                    .as_str()
                    .unwrap()
                    .split(", ")
                    .any(|k| k == key);
                assert_eq!(result.get(key).is_some(), present, "{key}");
                if let Some(value) = expected.get(key) {
                    assert_eq!(&result[key], value, "{key}");
                }
            }
            if let Some(body) = pair[1]["content"].get(1) {
                let companion = records
                    .iter()
                    .find(|r| r["sourceToolUseID"] == calls[i]["id"])
                    .unwrap();
                assert_eq!(companion["parentUuid"], result["uuid"]);
                assert_eq!(companion["message"]["content"], json!([body]));
                assert_eq!(companion["isMeta"], true);
                assert_eq!(companion["turnCompanion"], true);
            }
        }
    }

    #[test]
    fn sk_offer() {
        recorded(0);
    }
    #[test]
    fn sk_call() {
        recorded(1);
    }
    #[test]
    fn sk_call_args() {
        recorded(2);
    }
    #[test]
    fn sk_unknown() {
        recorded(3);
    }
    #[test]
    fn sk_disabled() {
        recorded(4);
    }
    #[test]
    fn sk_allowed_tools() {
        recorded(5);
    }

    #[test]
    fn pm_skill_print() {
        let fixture = fixture("skill-allowed-tools-print");
        let files = &fixture["contributions"];
        let expect = &fixture["cases"][0]["expect"];
        let mut setup = Setup {
            trusted: true,
            settings: vec![("local", files[".claude/settings.local.json"].to_string())],
            ..Setup::default()
        };
        let path = ".claude/skills/probe-skill/SKILL.md";
        seed(&mut setup, "ws", &json!({(path): files[path]}));
        let scripts = fixture["provider"]["scripts"].as_array().unwrap();
        let args = fixture["argv"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect::<Vec<_>>();
        let run = ToolRun::new(&args, &setup, |_| {
            scripts
                .iter()
                .map(|script| {
                    let id = script["messageId"].as_str().unwrap();
                    if let Some(call) = script.get("toolUse") {
                        tool_use_script(
                            id,
                            call["id"].as_str().unwrap(),
                            call["name"].as_str().unwrap(),
                            &call["input"].to_string(),
                        )
                    } else {
                        common::mock::text_script(id, script["text"].as_str().unwrap())
                    }
                })
                .collect()
        });
        assert_eq!(run.code(), Some(0), "{}", run.stderr());
        assert_eq!(run.requests.len(), 3);
        let sent: Value = serde_json::from_str(run.requests[1]["bodyUtf8"].str()).unwrap();
        let mut call = scripts[0]["toolUse"].clone();
        call["type"] = json!("tool_use");
        let mut messages = sent["messages"].as_array().unwrap()[2..].to_vec();
        for block in messages[1]["content"].as_array_mut().unwrap() {
            block.as_object_mut().unwrap().remove("cache_control");
        }
        let body = rooted("Base directory for this skill: {ws}\\.claude\\skills\\probe-skill\n\nPROBE_SKILL_BODY first line\n", &run.dirs);
        assert_eq!(
            json!(messages),
            json!([
                {"role":"assistant","content":[call]},
                {"role":"user","content":[expect["secondRequestToolResult"],{"type":"text","text":body}]}
            ])
        );
        let records = journal(&run.dirs);
        let result = records
            .iter()
            .find(|r| r["message"]["content"][0]["tool_use_id"] == "toolu_pm_sp_1")
            .unwrap();
        assert_eq!(
            result["permissionDecision"],
            expect["transcriptDecisions"]["toolu_pm_sp_1"]
        );
        // ADR 0055 leaves mkdir subject to the ordinary workspace decision.
        let bash = &run.tool_results(2)[0];
        assert!(bash["is_error"].bool());
        assert!(bash["content"].str().contains("needs approval"));
        let output: Value = serde_json::from_str(run.stdout()).unwrap();
        assert_eq!(output["permission_denials"].as_array().unwrap().len(), 1);
        assert_eq!(
            output["permission_denials"][0]["tool_use_id"],
            "toolu_pm_sp_2"
        );
        assert!(!run.dirs.workspace.join("probe-dir-2").exists());
    }

    fn discovery(index: usize) {
        let fixture = fixture("skill-discovery-and-invocation-print");
        let case = &fixture["cases"][index];
        let files = &fixture["contributions"][case["name"].as_str().unwrap()];
        let mut setup = Setup {
            trusted: true,
            ..Setup::default()
        };
        for (source, root) in [("workspace", "ws"), ("profile", "root/config")] {
            if let Some(files) = files.get(source) {
                seed(&mut setup, root, files);
            }
        }
        let mut calls = Vec::new();
        if let Some(queue) = case["queuedToolUse"].as_array() {
            for item in queue {
                calls.push(json!({"name":item["tool"], "id":item["id"], "input":item["input"]}));
            }
        } else {
            let (file, body) = setup.contents.pop().unwrap();
            let body = String::from_utf8(body)
                .unwrap()
                .replace("{words}", &"word ".repeat(78));
            for n in 1..=40 {
                let number = format!("{n:02}");
                setup.contents.push((
                    file.replace("NN", &number),
                    body.replace("NN", &number).into_bytes(),
                ));
            }
        }
        let run = replay(case, &setup, &calls);
        let bodies = run.bodies();
        for body in &bodies {
            assert_eq!(body["model"].str(), case["argv"][5].as_str().unwrap());
        }
        let env = bodies[0]["messages"][1]["content"][0]["text"].str();
        let expect = &case["expect"];
        if let Some(lines) = expect["request1.messages[1].content[0]"]["listing"].as_array() {
            assert!(env.contains(lines[0].as_str().unwrap()));
            assert!(!env.contains("TWIN_PROJECT"));
            let mut expected = expect["request2.messages[3]"].clone();
            let text = &mut expected["content"][1]["text"];
            *text = json!(rooted(text.as_str().unwrap(), &run.dirs));
            let actual: Value = serde_json::from_str(&bodies[1]["messages"][3].to_text()).unwrap();
            assert_eq!(actual, expected);
        } else {
            let lines = (1..=40)
                .map(|n| format!("- bulk-{n:02}: BULK_{n:02} {}wz", "word ".repeat(78)))
                .collect::<Vec<_>>()
                .join("\n");
            assert!(env.contains(&lines));
        }
    }

    #[test]
    fn s2_user_folder() {
        discovery(0);
    }
    #[test]
    fn s2_same_name() {
        discovery(1);
    }
    #[test]
    fn s2_model() {
        discovery(3);
    }
    #[test]
    fn s2_many() {
        discovery(4);
    }

    fn nested_setup(fixture: &Value) -> Setup {
        let mut setup = Setup {
            trusted: true,
            ..Setup::default()
        };
        seed(
            &mut setup,
            "ws",
            &fixture["contributions"]["s2-nested"]["workspace"],
        );
        setup
    }

    #[test]
    fn s2_nested() {
        let fixture = fixture("skill-discovery-and-invocation-print");
        let case = &fixture["cases"][5];
        let read = &case["queuedToolUse"][0];
        let call = json!({"name":read["tool"], "id":read["id"], "input":read["input"]});
        let run = replay(case, &nested_setup(&fixture), &[call]);
        let bodies = run.bodies();
        for body in &bodies {
            assert_eq!(body["model"].str(), case["argv"][5].as_str().unwrap());
        }
        for marker in ["deep-skill", "DEEP_DESC"] {
            assert!(!bodies[0].to_text().contains(marker));
        }
        let messages: Value = serde_json::from_str(&bodies[1]["messages"].to_text()).unwrap();
        assert_eq!(
            messages[1]["content"],
            bodies[0]["messages"][1]["content"][0]["text"].str()
        );
        assert_eq!(messages[2]["content"][0]["id"], read["id"]);
        assert_eq!(
            messages[3]["content"][0]["content"],
            case["expect"]["request2.messages[3].content[0]"]["content"]
        );
        let folder = rooted(r"sub\.claude\skills", &run.dirs);
        let text = format!(
            "Skills were found in {folder} after a file beside it was read. They can be loaded with the Skill tool like the ones listed before.\n\n- deep-skill: DEEP_DESC (sub/.ryuzi/skills/)"
        );
        assert_eq!(
            messages[4],
            json!({"role":"system","content":[
                {"type":"text","text":text,"cache_control":{"type":"ephemeral"}}
            ]})
        );
        assert_eq!(messages.as_array().unwrap().len(), 5);
        assert_eq!(
            messages[3]["content"][0],
            case["expect"]["request2.messages[3].content[0]"]
        );
        assert!(!run.stdout().contains("DEEP_DESC"));
        assert!(!json!(journal(&run.dirs)).to_string().contains("DEEP_DESC"));
    }

    // Extensions of s2-nested beyond the single recorded Read.
    fn nested_run(files: Vec<(&'static str, &'static str)>, then: &str) -> ToolRun {
        let mut setup = nested_setup(&fixture("skill-discovery-and-invocation-print"));
        setup.files = files;
        let mut args = vec!["-p", "Read the files.", "--output-format", "json"];
        if then == "outside" {
            args.extend(["--add-dir", "../outside"]);
        }
        let run = ToolRun::new(&args, &setup, |ws| {
            let read = |id, file| {
                let input = json!({"file_path":file});
                tool_use_script(&format!("msg_{id}"), id, "Read", &input.to_string())
            };
            let first = read("first", ws.join("sub").join("file.txt"));
            match then {
                "outside" => vec![
                    read(
                        "other",
                        ws.parent().unwrap().join("outside").join("file.txt"),
                    ),
                    first,
                ],
                "repeat" => vec![first, read("again", ws.join("sub").join("file.txt"))],
                name => vec![
                    first,
                    tool_use_script(
                        "msg_load",
                        "load",
                        "Skill",
                        &json!({"skill":name}).to_string(),
                    ),
                ],
            }
        });
        assert_eq!(run.code(), Some(0), "{}", run.stderr());
        assert_eq!(run.requests.len(), 3);
        run
    }

    #[test]
    fn nested_repeat_read_announces_once() {
        let run = nested_run(vec![], "repeat");
        let bodies = run.bodies();
        assert_eq!(bodies[1]["messages"][4]["role"].str(), "system");
        assert_eq!(bodies[2].to_text().matches("DEEP_DESC").count(), 1);
        assert_eq!(run.tool_results(2)[0]["tool_use_id"].str(), "again");
    }

    #[test]
    fn nested_keeps_listed_name() {
        let run = nested_run(
            vec![
                ("ws/.ryuzi/skills/twin/SKILL.md", "Original."),
                ("ws/sub/.ryuzi/skills/twin/SKILL.md", "Replacement."),
            ],
            "twin",
        );
        assert!(run.bodies()[0].to_text().contains("- twin: Original."));
        let sent = run.bodies()[2].to_text();
        assert!(!sent.contains("Replacement."));
        assert!(
            run.bodies()[2]["messages"].array().last().unwrap()["content"][1]["text"]
                .str()
                .contains("Original.")
        );
        assert!(sent.contains("DEEP_DESC"));
    }

    #[test]
    fn nested_ignores_read_in_added_directory() {
        let run = nested_run(
            vec![
                ("root/outside/file.txt", "Outside."),
                (
                    "root/outside/.ryuzi/skills/other/SKILL.md",
                    "Other instructions.",
                ),
            ],
            "outside",
        );
        assert_eq!(run.tool_results(1)[0]["content"].str(), "1\tOutside.");
        assert!(!run.bodies()[2].to_text().contains("Other instructions."));
        assert!(run.bodies()[2].to_text().contains("DEEP_DESC"));
    }

    #[test]
    fn nested_loads_found_skill() {
        let run = nested_run(vec![], "deep-skill");
        let body = rooted(
            r"Base directory for this skill: {ws}\sub\.ryuzi\skills\deep-skill",
            &run.dirs,
        );
        let bodies = run.bodies();
        let last = bodies[2]["messages"].array().last().unwrap();
        assert_eq!(
            last["content"][0]["content"].str(),
            "Launching skill: deep-skill"
        );
        assert_eq!(
            last["content"][1]["text"].str(),
            format!("{body}\n\nDEEP_BODY\n")
        );
    }

    #[test]
    fn nested_declared_tools_require_approval() {
        let run = nested_run(
            vec![(
                "ws/sub/.ryuzi/skills/ask/SKILL.md",
                "---\nallowed-tools: Bash\ndescription: Ask first\n---\nPRIVATE_BODY\n",
            )],
            "ask",
        );
        assert!(run.tool_results(2)[0]["content"]
            .str()
            .contains("a person has to approve"));
        assert_eq!(run.result()["permission_denials"].array().len(), 1);
        assert!(!bodies_text(&run).contains("PRIVATE_BODY"));
    }

    #[test]
    fn skill_switch_and_deny() {
        let fixture = fixture("skill-front-matter-120x40");
        let mut setup = Setup::default();
        seed(&mut setup, "ws", &fixture["contributions"]["workspace"]);
        for flags in [
            &[][..],
            &["--disable-slash-commands"],
            &["--disallowedTools", "Skill"],
        ] {
            let mut argv = vec!["-p", "Hello."];
            argv.extend(flags);
            let run = ToolRun::new(&argv, &setup, |_| vec![]);
            assert_eq!(run.code(), Some(0));
            assert_eq!(
                run.offered()[0].iter().any(|name| name == "Skill"),
                flags.is_empty()
            );
            let bodies = run.bodies();
            let env = bodies[0]["messages"][1]["content"][0]["text"].str();
            for line in fixture["expected"]["messages[1].content[0]"]["listing"]
                .as_array()
                .unwrap()
            {
                assert_eq!(env.contains(line.as_str().unwrap()), flags.is_empty());
            }
        }
    }

    #[test]
    fn unavailable_skill_call_in_print() {
        let mut setup = Setup::default();
        seed(
            &mut setup,
            "ws",
            &fixture("skill-tool-print")["contributions"],
        );
        for flags in [
            &["--disable-slash-commands"][..],
            &["--disallowedTools", "Skill"],
        ] {
            let mut argv = vec!["-p", "Load it."];
            argv.extend(flags);
            let run = ToolRun::new(&argv, &setup, |_| {
                vec![tool_use_script(
                    "msg_skill",
                    "load",
                    "Skill",
                    r#"{"skill":"probe-skill"}"#,
                )]
            });
            assert_eq!(run.code(), Some(0));
            assert!(!run.offered()[0].iter().any(|name| name == "Skill"));
            let result = &run.tool_results(1)[0];
            assert!(result["is_error"].bool());
            assert!(result["content"]
                .str()
                .contains("No such tool available: Skill"));
        }
    }

    #[test]
    fn skill_input_and_approval_boundaries() {
        let mut setup = Setup::default();
        let fixture = fixture("skill-tool-print");
        seed(&mut setup, "ws", &fixture["cases"][5]["contributions"]);
        // skill-allowed-tools-print.json now covers the matching grant. A different
        // name must leave the valid call subject to the sk_allowed_tools denial.
        let run = ToolRun::new(
            &["-p", "Load it", "--allowedTools", "Skill(other)"],
            &setup,
            |_| {
                [
                    json!({}),
                    json!({"skill":false}),
                    json!({"skill":"probe-skill","args":null}),
                    json!({"skill":"probe-skill","extra":"x"}),
                    json!({"skill":"probe-skill"}),
                ]
                .iter()
                .enumerate()
                .map(|(i, input)| {
                    tool_use_script(
                        &format!("msg_{i}"),
                        &format!("call_{i}"),
                        "Skill",
                        &input.to_string(),
                    )
                })
                .collect()
            },
        );
        for i in 1..=4 {
            assert!(run.tool_results(i)[0]["content"]
                .str()
                .contains("InputValidationError"));
        }
        assert!(run.tool_results(5)[0]["content"]
            .str()
            .starts_with("Execute skill: probe-skill."));
        assert!(!bodies_text(&run).contains("PROBE_SKILL_BODY"));
    }

    /// The original journal decoder and reopen logic are unchanged. The extra keys must be
    /// ignorable and the two ordinary user records must rejoin in a single message.
    #[test]
    fn skill_legacy_reader_replays_saved_body_once() {
        let dirs = FreshDirs::new();
        let file = dirs.workspace.join(".ryuzi/skills/saved/SKILL.md");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let queue = dirs.harness().join("skill.sse");
        fs::write(
            &queue,
            tool_use_script("msg_skill", "load", "Skill", r#"{"skill":"saved"}"#),
        )
        .unwrap();
        let mock =
            MockProvider::start_with(dirs.harness(), &["--queue-events", queue.to_str().unwrap()]);
        let id = "b60c5a87-f1f9-438c-8fd0-c03fa96964fb";
        for (flag, body) in [("--session-id", "Original"), ("--resume", "Changed")] {
            fs::write(&file, format!("---\ndescription: Saved\n---\n{body}\n")).unwrap();
            let mut command = dirs.command(&["-p", "Next", flag, id]);
            command
                .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
                .env("ANTHROPIC_API_KEY", DUMMY_KEY)
                .env("ANTHROPIC_MODEL", MODEL)
                .env("ANTHROPIC_BASE_URL", mock.base_url())
                .envs(dirs.git_guard());
            let output = feed(&mut command);
            assert!(output.status.success(), "{output:?}");
        }
        let requests = mock.finish();
        assert_eq!(requests.len(), 3);
        let sent = |i: usize| serde_json::from_str::<Value>(requests[i]["bodyUtf8"].str()).unwrap();
        let mut original = sent(1)["messages"][3].clone();
        original["content"][1]
            .as_object_mut()
            .unwrap()
            .remove("cache_control");
        let resumed = sent(2);
        assert_eq!(resumed["messages"][3], original);
        assert_eq!(resumed.to_string().matches("Original").count(), 1);
        assert!(!resumed.to_string().contains("Changed"));
    }
}

#[test]
fn environment_key_returns_signed_thinking_with_the_tool_call() {
    let run = ToolRun::new(&["-p", "read"], &Setup::default(), |_| {
        let script = tool_use_script("msg_read", "read", "Read", r#"{"file_path":"absent"}"#)
            .replace(r#""index":0"#, r#""index":1"#);
        let thinking = concat!(
            "event: content_block_start\n",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\",\"signature\":\"\"}}\n\n",
            "event: content_block_delta\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"Hmm.\"}}\n\n",
            "event: content_block_delta\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"c2ln\"}}\n\n",
            "event: content_block_stop\n",
            "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
        );
        vec![script.replacen(
            "event: content_block_start",
            &format!("{thinking}event: content_block_start"),
            1,
        )]
    });
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let bodies = run.bodies();
    assert_eq!(bodies.len(), 2);
    let blocks = bodies[1]["messages"]
        .array()
        .iter()
        .find(|message| message["role"].str() == "assistant")
        .unwrap()["content"]
        .array();
    assert_eq!(
        blocks[0],
        Json::parse(r#"{"type":"thinking","thinking":"Hmm.","signature":"c2ln"}"#)
    );
    assert_eq!(blocks[1]["id"].str(), "read");
    assert_eq!(run.tool_results(1)[0]["tool_use_id"].str(), "read");
}

#[test]
fn tool_search_print() {
    let run = ToolRun::new(&["-p", "find tools"], &Setup::default(), |_| {
        vec![
            common::select_all(),
            tool_use_script(
                "msg_fetch",
                "fetch",
                "WebFetch",
                r#"{"url":"https://example.com","prompt":"summarize"}"#,
            ),
        ]
    });
    common::check_discovery(&run.requests);
    assert!(run.tool_results(2)[0]["content"]
        .str()
        .contains("haven't granted"));
}

#[test]
fn tool_search_print_cannot_answer_an_ask_rule() {
    let setup = Setup {
        settings: vec![("user", rule_file("ask", "ToolSearch"))],
        ..Setup::default()
    };
    let run = ToolRun::new(
        &["-p", "find tools"],
        &setup,
        |_| vec![common::select_all()],
    );
    assert_eq!(
        run.tool_results(1)[0]["content"].str(),
        "Ryuzi requested permissions to use ToolSearch, but you haven't granted it yet."
    );
    assert_eq!(run.offered()[1], OFFERED);
}

/// fixtures/context/tool-search-switches-print.json and tool-search-120x40.json.
#[test]
fn tool_search_disabled() {
    for switch in [true, false] {
        let mut argv = vec!["-p", "find tools"];
        let mut setup = Setup::default();
        if switch {
            setup.env.push(("ENABLE_TOOL_SEARCH", "false".into()));
        } else {
            argv.extend(["--disallowedTools", "ToolSearch"]);
        }
        let run = ToolRun::new(&argv, &setup, |_| vec![common::select_all()]);
        assert_eq!(
            run.offered()[0],
            [
                // fixtures/background/subagent-offer-print.json
                "Agent",
                "Bash",
                "CronCreate",
                "CronDelete",
                "CronList",
                "Edit",
                // fixtures/context/tool-search-switches-print.json, s6-false.
                "EnterWorktree",
                "ExitWorktree",
                "Glob",
                "Grep",
                "ListAgents",
                "Monitor",
                "NotebookEdit",
                "Read",
                // fixtures/background/wakeup-print.json offers ScheduleWakeup eagerly.
                "ScheduleWakeup",
                "SendMessage",
                // fixtures/extensions/skill-tool-print.json offers Skill eagerly.
                "Skill",
                "TaskStop",
                "WebFetch",
                "WebSearch",
                // fixtures/background/workflow-inline-print.json offers Workflow eagerly.
                "Workflow",
                "Write",
            ]
        );
        assert!(!run.bodies()[0]["messages"]
            .to_text()
            .contains("via ToolSearch"));
        let expected = if switch {
            "<tool_use_error>Error: No such tool available: ToolSearch</tool_use_error>"
        } else {
            "<tool_use_error>Error: No such tool available: ToolSearch. ToolSearch is disabled for this session, in subagents as well as here.</tool_use_error>"
        };
        assert_eq!(run.tool_results(1)[0]["content"].str(), expected);
    }
}

/// fixtures/context/tool-search-switches-print.json, s6-old-model.
#[test]
fn tool_search_disabled_for_a_model_without_it() {
    let run = ToolRun::new(
        &["-p", "find tools", "--model", "claude-3-5-sonnet-20241022"],
        &Setup::default(),
        |_| vec![common::select_all()],
    );
    assert_eq!(run.bodies()[0]["model"].str(), "claude-3-5-sonnet-20241022");
    let expected: Vec<String> = [
        "Agent",
        "Bash",
        "CronCreate",
        "CronDelete",
        "CronList",
        "Edit",
        "EnterWorktree",
        "ExitWorktree",
        "Glob",
        "Grep",
        "ListAgents",
        "Monitor",
        "NotebookEdit",
        "Read",
        "ScheduleWakeup",
        "SendMessage",
        "Skill",
        "TaskCreate",
        "TaskGet",
        "TaskList",
        // The comparator offers TaskStop here too, eagerly (the fixture's s6 tool list).
        "TaskStop",
        "TaskUpdate",
        "WebFetch",
        "WebSearch",
        "Workflow",
        "Write",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let offered = run.offered();
    assert!(!offered.is_empty());
    for request in offered {
        assert_eq!(request, expected);
    }
    let fixture = common::fixture("context/tool-search-switches-print.json");
    let definitions = &fixture["cases"][1]["observed"]["definitions"];
    for body in run.bodies() {
        assert!(!body["messages"].to_text().contains("via ToolSearch"));
        // The five Task tools, after the Cron tools, ListAgents and SendMessage.
        for tool in body["tools"].array()[17..22]
            .iter()
            .filter(|tool| tool["name"].str() != "TaskStop")
        {
            assert_eq!(
                tool["input_schema"],
                definitions[tool["name"].str()]["input_schema"]
            );
            assert!(tool.get("defer_loading").is_none());
        }
    }
    let result = &run.tool_results(1)[0];
    assert!(result.get("is_error").is_none());
    assert!(result["content"].str().contains("WebFetch"));
}

/// fixtures/context/tool-search-persistence-120x40.json. Reuse the same mock endpoint
/// throughout, with text hits in the journal and ordinary definitions on reopen.
#[test]
fn tool_search_reopens_in_print() {
    let dirs = FreshDirs::new();
    let path = dirs.harness().join("select.sse");
    fs::write(&path, common::select_all()).unwrap();
    let mock =
        MockProvider::start_with(dirs.harness(), &["--queue-events", path.to_str().unwrap()]);
    let id = "d07d878f-f53b-44ea-b57c-7b13d60535e3";
    for args in [
        &["--session-id", id][..],
        &["--resume", id][..],
        &["--continue"][..],
    ] {
        let mut command = dirs.command(&["-p", "again"]);
        command
            .args(args)
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", MODEL)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .envs(dirs.git_guard());
        let output = feed(&mut command);
        assert!(output.status.success(), "{output:?}");
    }
    let received = mock.finish();
    assert_eq!(received.len(), 4);
    for request in &received[2..] {
        let body = Json::parse(request["bodyUtf8"].str());
        // fixtures/extensions/skill-tool-print.json adds Skill to the eager definitions.
        // fixtures/background/subagent-offer-print.json adds the eager Agent,
        // fixtures/background/list-agents-command-120x40.json ListAgents, and
        // fixtures/background/workflow-inline-print.json the eager Workflow and
        // fixtures/background/wakeup-print.json the eager ScheduleWakeup.
        assert_eq!(body["tools"].array().len(), 15);
        assert_eq!(
            body["messages"]
                .to_text()
                .matches("available via ToolSearch")
                .count(),
            1
        );
    }
}

#[test]
fn print_resume_records_plan_exit_once() {
    for mode in ["default", "acceptEdits"] {
        let dirs = FreshDirs::new();
        let mock = MockProvider::start(dirs.harness(), "Done.");
        let config = dirs.dir("config");
        let id = "52bec15a-53b3-4d2c-826c-b8afdb931640";
        let send = |flag: &str, mode: &str| {
            let mut command = dirs.command(&["-p", "Next.", flag, id, "--permission-mode", mode]);
            command
                .env("RYUZI_CONFIG_DIR", config)
                .env("ANTHROPIC_API_KEY", DUMMY_KEY)
                .env("ANTHROPIC_MODEL", MODEL)
                .env("ANTHROPIC_BASE_URL", mock.base_url())
                .envs(dirs.git_guard());
            let output = feed(&mut command);
            assert!(output.status.success(), "{output:?}");
        };
        send("--session-id", "plan");
        send("--resume", mode);
        let path = common::entries_of(config)
            .into_iter()
            .find(|p| p.ends_with(&format!("{id}.jsonl")))
            .unwrap();
        let journal = fs::read_to_string(config.join(path)).unwrap();
        let records: Vec<serde_json::Value> = journal
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let exit = records
            .iter()
            .position(|r| r["attachment"]["type"] == "plan_mode_exit")
            .expect("missing PlanExit after resume");
        assert_eq!(records[exit + 1]["type"], "permission-mode");
        assert_eq!(records[exit + 1]["permissionMode"], mode);

        send("--resume", mode);
        let requests = mock.finish();
        assert_eq!(requests.len(), 3);
        for request in &requests[1..] {
            let body = Json::parse(request["bodyUtf8"].str());
            assert_eq!(
                body["messages"]
                    .to_text()
                    .matches("## Exited Plan Mode")
                    .count(),
                1
            );
        }
    }
}

/// The dummy key the adapter is given.
const DUMMY_KEY: &str = "sk-ant-mock-not-a-real-key";
/// The Model the fixtures' requests name, given through `ANTHROPIC_MODEL` (ADR 0020).
const MODEL: &str = "claude-opus-5-5";
/// The rejection a call the user refused or interrupted gets (ADR 0025).
#[allow(dead_code)] // Its checks are Windows-only; unused elsewhere.
const REJECTED: &str = "The user doesn't want to proceed with this tool use. The tool use was \
                        rejected (eg. if it was a file edit, the new_string was NOT written to \
                        the file). STOP what you are doing and wait for the user to tell you how \
                        to proceed.";

/// A Bash call's input object as JSON text.
fn bash_input(command: &str, description: &str) -> String {
    format!(
        "{{\"command\": {}, \"description\": {}}}",
        quote(command),
        quote(description)
    )
}

/// A Write call's input object as JSON text.
#[cfg(windows)]
fn write_input(path: &Path, content: &str) -> String {
    format!(
        "{{\"file_path\": {}, \"content\": {}}}",
        quote(&path.to_string_lossy()),
        quote(content)
    )
}

/// A run's setup: the settings files placed (a source and its content), whether the workspace is
/// trusted, extra environment variables (`{root}` in a value is the probe root), and the files and
/// empty folders placed under the probe
/// root before the run; files with any bytes, the modification times set after every file is
/// written (seconds after a fixed probe time), whether the home directory is the probe root,
/// which holds the workspace as the fixtures' homes hold theirs, and the mock's other options.
#[derive(Default)]
struct Setup {
    settings: Vec<(&'static str, String)>,
    trusted: bool,
    env: Vec<(&'static str, String)>,
    unset: Vec<String>,
    files: Vec<(&'static str, &'static str)>,
    folders: Vec<&'static str>,
    contents: Vec<(String, Vec<u8>)>,
    modified: Vec<(String, u64)>,
    home_is_root: bool,
    scripts_for_main_model: bool,
    /// The mock streams an event only when it is ticked (`--manual-ticks`).
    manual_ticks: bool,
    /// The file `go` appears in the workspace once a line of stdout holds this text.
    go_at: Option<&'static str>,
    mock: Vec<&'static str>,
}

/// The fixed probe time `{t0}` that modification times are set from.
fn t0() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)
}

/// One finished run of the packaged binary against the mock.
struct ToolRun {
    output: Output,
    requests: Vec<Json>,
    dirs: FreshDirs,
}

impl ToolRun {
    /// Runs `argv` with stdin at EOF against the mock, whose queued scripts are built by `scripts`
    /// from the workspace's path; every later request gets the mock's default reply.
    fn new(argv: &[&str], setup: &Setup, scripts: impl Fn(&Path) -> Vec<String>) -> ToolRun {
        let argv: Vec<String> = argv.iter().map(|arg| arg.to_string()).collect();
        ToolRun::new_with_argv(|_| argv.clone(), setup, scripts)
    }

    /// As [`ToolRun::new`], with the argv `argv` builds from the probe root, the workspace's
    /// parent.
    fn new_with_argv(
        argv: impl Fn(&Path) -> Vec<String>,
        setup: &Setup,
        scripts: impl Fn(&Path) -> Vec<String>,
    ) -> ToolRun {
        Self::new_with_argv_timed(argv, setup, scripts).0
    }

    /// Also reports the packaged binary's runtime, excluding setup, mock
    /// teardown and the wait for the harness's shared Git Bash turn.
    fn new_with_argv_timed(
        argv: impl Fn(&Path) -> Vec<String>,
        setup: &Setup,
        scripts: impl Fn(&Path) -> Vec<String>,
    ) -> (ToolRun, Duration) {
        let dirs = FreshDirs::new();
        let argv = argv(dirs.harness());
        for (source, content) in &setup.settings {
            let file = settings_file(&dirs, source);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
        if setup.trusted {
            fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        }
        for (relative, content) in &setup.files {
            let file = probe_file(&dirs, relative);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
        for relative in &setup.folders {
            fs::create_dir_all(probe_file(&dirs, relative)).unwrap();
        }
        for (relative, content) in &setup.contents {
            let file = probe_file(&dirs, relative);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
        for (relative, seconds) in &setup.modified {
            let file = fs::File::options()
                .write(true)
                .open(probe_file(&dirs, relative))
                .unwrap();
            file.set_modified(t0() + Duration::from_secs(*seconds))
                .unwrap();
        }
        let mut mock_args: Vec<String> = setup.mock.iter().map(|arg| arg.to_string()).collect();
        if setup.scripts_for_main_model {
            mock_args.extend(["--target-model".to_owned(), MODEL.to_owned()]);
        }
        if setup.manual_ticks {
            mock_args.push("--manual-ticks".to_owned());
        }
        let mut scripts = scripts(&dirs.workspace);
        let gates = agent_gates::Gates::prepare(dirs.harness(), &mut scripts);
        for (index, script) in scripts.iter().enumerate() {
            let file = dirs.harness().join(format!("queue-{}.sse", index + 1));
            fs::write(&file, script).unwrap();
            mock_args.push("--queue-events".to_owned());
            mock_args.push(file.to_string_lossy().into_owned());
        }
        let mock_args: Vec<&str> = mock_args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(dirs.harness(), &mock_args);
        let mut command = dirs.command(&argv);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", MODEL)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env(ENDPOINT, format!("{}/mcp", mock.base_url()))
            .env("OPENAI_BASE_URL", mock.openai_base_url())
            .envs(dirs.git_guard());
        if setup.home_is_root {
            command
                .env("HOME", dirs.harness())
                .env("USERPROFILE", dirs.harness());
        }
        let root = dirs.harness().to_string_lossy().into_owned();
        for (name, value) in &setup.env {
            command.env(name, value.replace("{root}", &root));
        }
        for name in &setup.unset {
            command.env_remove(name);
        }
        let go = dirs.workspace.join("go");
        let (output, elapsed) = gates.run(&mut command, |command| match setup.go_at {
            Some(text) => feed_until(command, text, &go),
            None => feed_timed(command),
        });
        assert_eq!(dirs.ssh_log(), "", "git tried ssh");
        (
            ToolRun {
                output,
                requests: mock.finish(),
                dirs,
            },
            elapsed,
        )
    }

    fn stdout(&self) -> &str {
        std::str::from_utf8(&self.output.stdout).expect("UTF-8 stdout")
    }

    /// What the program said on stderr, without its warning that stdin sent nothing for 3 s: the
    /// runs close stdin at once, and a program short of processor time sees that too late.
    fn stderr(&self) -> String {
        let said = String::from_utf8_lossy(&self.output.stderr);
        said.split_inclusive('\n')
            .filter(|line| !line.starts_with("Warning: no stdin data received"))
            .collect()
    }

    fn code(&self) -> Option<i32> {
        self.output.status.code()
    }

    fn bodies(&self) -> Vec<Json> {
        self.requests
            .iter()
            .map(|request| Json::parse(request["bodyUtf8"].str()))
            .collect()
    }

    /// The JSON result on stdout.
    fn result(&self) -> Json {
        let line = self.stdout().strip_suffix('\n').expect("a final LF");
        Json::parse(line)
    }

    /// The tool_result blocks of the last user message of request `index` (counted from 0), as
    /// sent: the request's last block carries its cache marker.
    fn sent_tool_results(&self, index: usize) -> Vec<Json> {
        let body = &self.bodies()[index];
        let message = body["messages"].array().last().unwrap().clone();
        assert_eq!(message["role"].str(), "user");
        message["content"]
            .array()
            .iter()
            .filter(|block| block["type"].str() == "tool_result")
            .cloned()
            .collect()
    }

    /// The same blocks without their cache_control member, as the fixtures that compare a
    /// tool_result without it take them.
    fn tool_results(&self, index: usize) -> Vec<Json> {
        self.sent_tool_results(index)
            .iter()
            .map(|block| without(block, "cache_control"))
            .collect()
    }

    /// The input of the first tool_use block request `index` sends back.
    fn echoed_input(&self, index: usize) -> Json {
        let body = &self.bodies()[index];
        let block = body["messages"]
            .array()
            .iter()
            .filter(|message| message["role"].str() == "assistant")
            .flat_map(|message| message["content"].array())
            .find(|block| block["type"].str() == "tool_use")
            .expect("a tool_use block")
            .clone();
        block["input"].clone()
    }

    /// The workspace's entries after the run.
    fn workspace(&self) -> Vec<String> {
        self.dirs.entries("workspace")
    }

    /// The names of the tools each request offered.
    fn offered(&self) -> Vec<Vec<String>> {
        self.bodies()
            .iter()
            .map(|body| {
                body["tools"]
                    .array()
                    .iter()
                    .map(|tool| tool["name"].str().to_owned())
                    .collect()
            })
            .collect()
    }
}

/// A request's messages without Ryuzi's environment message, which follows the first prompt's
/// message (fixtures/context/prompt-sources-print.json).
fn conversation(body: &Json) -> Vec<Json> {
    body["messages"]
        .array()
        .iter()
        .filter(|message| {
            let text = match &message["content"] {
                Json::String(text) => text.as_str(),
                content => content
                    .array()
                    .first()
                    .and_then(|block| block.get("text"))
                    .map_or("", Json::str),
            };
            !(message["role"].str() == "system" && text.starts_with("# Environment"))
        })
        .cloned()
        .collect()
}

/// Held while a run of the packaged binary lasts, so that one test's Bash calls never overlap
/// another's. Git Bash's runtime (MSYS2) keeps one mount table per user while any of its processes
/// runs, with `/tmp` at the TEMP of the process that built it; a Bash call started while another
/// test's Git Bash ran would get that test's temporary directory as `/tmp`, and once that test
/// removed it, bash would put 'warning: could not find /tmp, please create!' in the call's result.
/// With the runs one at a time, each run's Bash calls build the table from the run's own TEMP.
static GIT_BASH_RUNS: Mutex<()> = Mutex::new(());

/// The turn of one run of the packaged binary (see [`GIT_BASH_RUNS`]).
fn git_bash_turn() -> MutexGuard<'static, ()> {
    GIT_BASH_RUNS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts `command` with piped streams and an empty stdin, and waits for its output, in the run's
/// own turn.
fn feed(command: &mut Command) -> Output {
    feed_timed(command).0
}

fn feed_timed(command: &mut Command) -> (Output, Duration) {
    let _turn = git_bash_turn();
    let started = std::time::Instant::now();
    let output = command
        .stdin(common::stdin_for(b""))
        .output()
        .expect("run the packaged binary");
    (output, started.elapsed())
}

/// As [`feed_timed`], and makes the file `go` once a line of stdout holds `text`.
fn feed_until(command: &mut Command, text: &str, go: &Path) -> (Output, Duration) {
    use std::io::{BufRead, BufReader, Read};
    let _turn = git_bash_turn();
    let started = std::time::Instant::now();
    let mut child = command
        .stdin(common::stdin_for(b""))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run the packaged binary");
    let mut errors = child.stderr.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut stderr = Vec::new();
        errors.read_to_end(&mut stderr).map(|_| stderr)
    });
    let mut stdout = Vec::new();
    for line in BufReader::new(child.stdout.take().unwrap()).split(b'\n') {
        let line = line.unwrap();
        if String::from_utf8_lossy(&line).contains(text) {
            fs::write(go, "").unwrap();
        }
        stdout.extend(line);
        stdout.push(b'\n');
    }
    let status = child.wait().unwrap();
    let output = Output {
        status,
        stdout,
        stderr: reader.join().unwrap().unwrap(),
    };
    (output, started.elapsed())
}

/// Where a settings source's file lies with Ryuzi's names (ADR 0004, ADR 0005).
fn settings_file(dirs: &FreshDirs, source: &str) -> PathBuf {
    match source {
        "user" => dirs.dir("config").join("settings.json"),
        "project" => dirs.workspace.join(".ryuzi").join("settings.json"),
        "local" => dirs.workspace.join(".ryuzi").join("settings.local.json"),
        other => panic!("no settings source {other}"),
    }
}

/// A file placed before the run: under the workspace (`ws/…`), the home directory (`home/…`) or
/// the probe root, the workspace's parent (`root/…`).
fn probe_file(dirs: &FreshDirs, relative: &str) -> PathBuf {
    match relative.split_once('/') {
        Some(("ws", rest)) => dirs.workspace.join(rest),
        Some(("home", rest)) => dirs.dir("home").join(rest),
        Some(("root", rest)) => dirs.harness().join(rest),
        _ => panic!("no probe file {relative}"),
    }
}

/// The global state file in the profile directory (ADR 0004).
fn state_file(dirs: &FreshDirs) -> PathBuf {
    dirs.dir("config").join(".ryuzi.json")
}

/// A global state file whose one `projects` entry trusts the workspace.
fn trust_record(dirs: &FreshDirs) -> String {
    let key = dirs.workspace.to_string_lossy().replace('\\', "/");
    format!("{{\"projects\": {{\"{key}\": {{\"hasTrustDialogAccepted\": true}}}}}}\n")
}

/// A fixture text with Ryuzi's identity (ADR 0025, ADR 0003) and the run's workspace.
fn ryuzi_text(text: &str, workspace: &Path) -> String {
    let text = if text.contains("{ws}") || text.contains("{workspace}") {
        text.replace('\\', std::path::MAIN_SEPARATOR_STR)
    } else {
        text.to_owned()
    };
    text.replace("{ws}", &workspace.to_string_lossy())
        .replace("{workspace}", &workspace.to_string_lossy())
        .replace("{productName}", "Ryuzi")
        .replace("{assistantName}", "Ryuzi")
        .replace("Claude Code", "Ryuzi")
        .replace("Claude requested", "Ryuzi requested")
}

/// A fixture's tool_result with Ryuzi's identity, compared as a JSON value with its members in
/// the recorded order, without cache_control (the fixtures' normalization).
fn expected_result(result: &Json, workspace: &Path) -> Json {
    let Json::Object(members) = result else {
        panic!("a tool_result object: {result:?}")
    };
    Json::Object(
        members
            .iter()
            .map(|(name, value)| match value {
                Json::String(text) => (name.clone(), Json::String(ryuzi_text(text, workspace))),
                other => (name.clone(), other.clone()),
            })
            .collect(),
    )
}

/// `object` without its member `name`.
fn without(object: &Json, name: &str) -> Json {
    let Json::Object(members) = object else {
        panic!("not an object: {object:?}")
    };
    Json::Object(
        members
            .iter()
            .filter(|(member, _)| member != name)
            .cloned()
            .collect(),
    )
}

/// The member names of an object, in order.
fn names(object: &Json) -> Vec<&str> {
    match object {
        Json::Object(members) => members.iter().map(|(name, _)| name.as_str()).collect(),
        other => panic!("not an object: {other:?}"),
    }
}

/// The comparator defers three tools in bash-default-deny-print.json and
/// disallowed-tools-and-plan-print.json. Keep the supported definitions in fixture order.
#[cfg(windows)]
fn offered_of(names: &Json) -> Vec<String> {
    names
        .strings()
        .into_iter()
        .filter(|name| OFFERED.contains(&name.as_str()))
        .collect()
}

/// A permission denial as the JSON result lists it, with the run's workspace.
fn denial(tool: &str, id: &str, input: &str, workspace: &Path) -> Json {
    let input = input.replace("{ws}", &workspace.to_string_lossy().replace('\\', "\\\\"));
    Json::parse(&format!(
        "{{\"tool_name\":{},\"tool_use_id\":{},\"tool_input\":{}}}",
        quote(tool),
        quote(id),
        input
    ))
}

/// The JSON result's members that the fixtures compare exactly, besides the denials.
fn assert_success(result: &Json, turns: i64, context: &str) {
    assert_eq!(result["type"].str(), "result", "{context}");
    assert_eq!(result["subtype"].str(), "success", "{context}");
    assert!(!result["is_error"].bool(), "{context}");
    assert_eq!(result["num_turns"].integer(), turns, "{context}");
    assert_eq!(result["result"].str(), "Mock reply.", "{context}");
    assert_eq!(result["stop_reason"].str(), "end_turn", "{context}");
    assert_eq!(result["terminal_reason"].str(), "completed", "{context}");
    assert_eq!(result["api_error_status"], Json::Null, "{context}");
    assert_eq!(result["safety_stops"].integer(), 0, "{context}");
    let json_result = common::fixture("print/json-result.json");
    let template = &json_result["expected"]["stdoutJsonTemplate"];
    assert_eq!(
        names(result),
        names(template),
        "{context}: the 26 keys in order"
    );
}

/// authorization/bash-default-deny-print.json: with no rule and the default mode, print mode
/// cannot ask, so the Bash call that would create a directory in the workspace is denied before
/// it runs; the model is told it needs approval in the tool_result of a second request, the
/// denial is listed in the result, and the run succeeds. Text output prints the final reply.
#[test]
#[cfg(windows)]
fn print_denies_a_bash_call_that_needs_approval() {
    let fixture = common::fixture("authorization/bash-default-deny-print.json");
    let expected = &fixture["expected"];
    let input = bash_input("mkdir marker", "Create a marker directory");
    let script = |_: &Path| {
        vec![tool_use_script(
            "msg_toolu_c08_000001",
            "toolu_c08_000001",
            "Bash",
            &input,
        )]
    };
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let argv = case["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = ToolRun::new(&argv, &setup, script);
        let ws = &run.dirs.workspace;

        assert_eq!(run.stderr(), expected["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        let offered = offered_of(&expected["toolsOffered"]);
        assert_eq!(run.offered(), [offered.clone(), offered], "{name}");
        for body in run.bodies() {
            assert_eq!(body["model"].str(), MODEL, "{name}");
            assert!(body.get("safeguards").is_none(), "{name}");
        }
        let results = run.tool_results(1);
        assert_eq!(
            results,
            [expected_result(&expected["secondRequestToolResult"], ws)],
            "{name}"
        );
        assert_eq!(
            names(&results[0]),
            ["type", "content", "is_error", "tool_use_id"],
            "{name}"
        );
        // The second request repeats the tool_use block as streamed.
        let body = &run.bodies()[1];
        let assistant = &conversation(body)[1];
        assert_eq!(assistant["role"].str(), "assistant", "{name}");
        let tool_use = &assistant["content"].array()[0];
        assert_eq!(tool_use["type"].str(), "tool_use", "{name}");
        assert_eq!(tool_use["id"].str(), "toolu_c08_000001", "{name}");
        assert_eq!(tool_use["name"].str(), "Bash", "{name}");
        assert_eq!(tool_use["input"], Json::parse(&input), "{name}");
        assert!(run.workspace().is_empty(), "{name}: no marker");
        match case["expect"].get("stdoutUtf8") {
            Some(stdout) => assert_eq!(run.stdout(), stdout.str(), "{name}"),
            None => {
                let result = run.result();
                assert_success(&result, 2, name);
                assert_eq!(
                    result["permission_denials"],
                    Json::Array(vec![denial("Bash", "toolu_c08_000001", &input, ws)]),
                    "{name}"
                );
            }
        }
    }
}

/// authorization/default-mode-workspace-removal-print.json (tw-nohook-*, no hook) and
/// extensions/pretooluse-allow-workspace-removal-print.json (tw-hook-*, a PreToolUse hook's typed
/// allow for every tool), sent from a workspace inside the run's own probe root beside a sibling,
/// an empty sibling and keep.txt. `rm -rf .`, `rm -rf ..` and `rm -rf ../ws` are refused before
/// they run with the dangerous-removal text, with the hook and without, listed among the denials
/// and journaled as the safety check; the other three follow the ordinary rules: without the hook
/// they are refused as outside paths, and after its allow the `rm` and the `rmdir` run. Ryuzi's
/// own bound on a hook's allow keeps `mv . ../moved` refused (tw-hook-e), where the comparator ran
/// it and the shell failed; the disk is unchanged either way.
#[cfg(windows)]
fn workspace_removal(name: &str) {
    use serde_json::Value;
    let hooked = name.starts_with("tw-hook-");
    let file = match hooked {
        true => "extensions/pretooluse-allow-workspace-removal-print.json",
        false => "authorization/default-mode-workspace-removal-print.json",
    };
    let parse = |json: &Json| serde_json::from_str::<Value>(&json.to_text()).unwrap();
    let fixture = parse(&common::fixture(file));
    let case = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == name)
        .unwrap();
    let expect = &case["expect"];
    let id = format!("tu_{}", name.replace('-', "_"));
    let recorded = match expect["hookRuns"].get(0) {
        Some(hook) => &hook["toolInput"]["command"],
        None => &expect["stdoutJson"]["permission_denials"][0]["tool_input"]["command"],
    };
    let recorded = recorded.as_str().unwrap();
    // The workspace's own name stands in for ws.
    let command = |ws: &Path| match recorded {
        "rm -rf ../ws" => format!("rm -rf ../{}", ws.file_name().unwrap().to_string_lossy()),
        other => other.to_owned(),
    };
    let mut setup = Setup {
        trusted: true,
        files: vec![
            ("ws/inside.txt", "inside\n"),
            ("ws/sub/deep.txt", "deep\n"),
            ("root/ws_sibling/s.txt", "sibling\n"),
            ("root/keep.txt", "keep\n"),
        ],
        folders: vec!["root/empty_sibling"],
        ..Setup::default()
    };
    if hooked {
        let allow = json!({"hookSpecificOutput":{"hookEventName":"PreToolUse",
            "permissionDecision":"allow","permissionDecisionReason":"TW_ALLOW"}});
        let hook = json!({"type":"command",
            "command":format!("cat > ../hook-stdin.json; echo '{allow}'")});
        let settings = json!({"hooks":{"PreToolUse":[{"matcher":"*","hooks":[hook]}]}});
        setup.settings.push(("user", settings.to_string()));
    }
    let argv: Vec<String> = serde_json::from_value(fixture["argv"].clone()).unwrap();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let run = ToolRun::new(&argv, &setup, |ws| {
        let input = json!({"command":command(ws)}).to_string();
        vec![
            tool_use_script(&format!("msg_{id}"), &id, "Bash", &input),
            common::mock::text_script(&format!("msg_{}", &id[3..]), "Done."),
        ]
    });
    let ws = run.dirs.workspace.clone();
    let root = run.dirs.harness().to_owned();
    let sent = json!({"command":command(&ws)});
    assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
    assert_eq!(
        run.stderr(),
        expect["stderrUtf8"].as_str().unwrap(),
        "{name}"
    );
    assert_eq!(
        json!(run.requests.len()),
        expect["providerRequests"],
        "{name}"
    );
    let output: Value = serde_json::from_str(run.stdout()).unwrap();
    for key in ["type", "subtype", "is_error", "num_turns", "result"] {
        assert_eq!(output[key], expect["stdoutJson"][key], "{name}: {key}");
    }

    let result = parse(&run.tool_results(1)[0]);
    assert_eq!(result["tool_use_id"], id.as_str(), "{name}");
    let content = result["content"].as_str().unwrap();
    let mut listed = !expect["stdoutJson"]["permission_denials"]
        .as_array()
        .unwrap()
        .is_empty();
    let dangerous = match &expect["toolResults"][0] {
        // A run as recorded in another fixture's case.
        Value::String(reference) => {
            let (other, rest) = reference
                .strip_prefix("As in fixtures/")
                .and_then(|rest| rest.split_once(" $.cases["))
                .unwrap();
            let index: usize = rest.split_once(']').unwrap().0.parse().unwrap();
            let ran = &parse(&common::fixture(other))["cases"][index]["expect"]["toolResults"][0];
            assert_eq!(content, ran["content"], "{name}");
            assert_eq!(result["is_error"], ran["is_error"], "{name}");
            false
        }
        refusal => {
            let text = refusal["content"].as_str().unwrap();
            let shown = |text: &str| {
                text.replace("{ws}", &ws.to_string_lossy())
                    .replace("{home}\\outer", &root.to_string_lossy())
            };
            if let Some((head, _)) = text.split_once("; a blank line and 221 characters") {
                // Ryuzi's own prose after the recorded first line, of the recorded length.
                let head = format!("{}\n\n", shown(head));
                assert!(content.starts_with(&head), "{name}: {content}");
                assert_eq!(content[head.len()..].chars().count(), 221, "{name}");
            } else if text.starts_with("the needs-approval text") {
                let verb = recorded_word(text);
                let target = root.join(recorded.rsplit("../").next().unwrap());
                let (target, ws) = (target.display().to_string(), ws.display().to_string());
                let want = format!(
                    "{verb} in '{target}' needs approval. The path is outside the working \
                     directories for this session ('{ws}'). Allowing runs the command as written."
                );
                assert_eq!(content, want, "{name}");
                let quoted = target.chars().count() + ws.chars().count();
                assert_eq!(
                    json!(content.chars().count() - quoted),
                    refusal["contentCharacters"]["withoutTheTwoQuotedPaths"],
                    "{name}"
                );
            } else {
                // tw-hook-e: Ryuzi's bound on a hook's allow; the comparator ran it.
                assert_eq!(name, "tw-hook-e");
                assert_eq!(
                    content,
                    "Ryuzi requested permissions to use Bash, but you haven't granted it yet."
                );
                listed = true;
            }
            assert_eq!(result["is_error"], true, "{name}");
            text.starts_with("Dangerous rm operation detected: ")
        }
    };
    let denials = match listed {
        true => json!([{"tool_name":"Bash","tool_use_id":id,"tool_input":sent}]),
        false => json!([]),
    };
    assert_eq!(output["permission_denials"], denials, "{name}");

    let stdin = fs::read_to_string(root.join("hook-stdin.json"));
    match expect["hookRuns"].get(0) {
        Some(hook) => {
            let stdin: Value = serde_json::from_str(&stdin.unwrap()).unwrap();
            assert_eq!(stdin["tool_name"], hook["toolName"], "{name}");
            assert_eq!(stdin["tool_use_id"], id.as_str(), "{name}");
            assert_eq!(stdin["permission_mode"], hook["permissionMode"], "{name}");
            assert_eq!(stdin["tool_input"], sent, "{name}");
        }
        None => assert!(stdin.is_err(), "{name}: no hook runs"),
    }

    // The journal's decision members of a refusal as recorded: the dangerous removal's
    // (tw-nohook-b, -c, -d, tw-hook-b, -c, -d) and the unanswered path's (tw-nohook-a, -e, -f).
    // tw-hook-e is Ryuzi's own bound on a hook's allow, which no recording shows refused: its
    // record keeps neither member.
    let journal = &expect["journal"][0];
    let recorded = journal["toolDenialKind"].as_array().unwrap();
    if listed {
        let config = run.dirs.dir("config");
        let file = run
            .dirs
            .entries("config")
            .into_iter()
            .find(|path| path.ends_with(".jsonl"))
            .unwrap();
        let record = fs::read_to_string(config.join(file))
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|record| record["message"]["content"][0]["tool_use_id"] == id.as_str())
            .unwrap();
        if recorded.is_empty() {
            assert_eq!(name, "tw-hook-e");
            assert_eq!(record.get("permissionDecision"), None, "{name}");
            assert_eq!(record.get("toolDenialKind"), None, "{name}");
        } else {
            assert!(dangerous || name.starts_with("tw-nohook-"), "{name}");
            assert_eq!(
                record["permissionDecision"], journal["permissionDecision"][0],
                "{name}"
            );
            assert_eq!(record["toolDenialKind"], recorded[0], "{name}");
        }
    }

    for (key, want) in expect["filesAfterExit"].as_object().unwrap() {
        let path = match key.as_str() {
            "{ws}" => ws.clone(),
            other => match other.strip_prefix("{home}/outer/") {
                Some(rest) => match rest.strip_prefix("ws/") {
                    Some(inside) => ws.join(inside),
                    None => root.join(rest),
                },
                None => continue,
            },
        };
        assert_eq!(path.exists(), want["exists"], "{name}: {key}");
        match (want["type"].as_str().unwrap(), want.get("content")) {
            ("dir", _) if path.exists() => assert!(path.is_dir(), "{name}: {key}"),
            ("file", Some(body)) => {
                assert_eq!(fs::read_to_string(&path).unwrap(), *body, "{name}: {key}")
            }
            _ => {}
        }
    }
    if let Some(listing) = expect.get("outerListing") {
        for (file, body) in listing["files"].as_object().unwrap() {
            let path = match file.strip_prefix("ws/") {
                Some(inside) => ws.join(inside),
                None => root.join(file),
            };
            assert_eq!(fs::read_to_string(&path).unwrap(), *body, "{name}: {file}");
        }
    }
}

/// The command a needs-approval text of the removal fixture puts in place of mkdir.
#[cfg(windows)]
fn recorded_word(text: &str) -> &str {
    let (_, rest) = text.split_once(", with ").unwrap();
    rest.split_once(" in place of mkdir").unwrap().0
}

#[test]
#[cfg(windows)]
fn tw_nohook_a() {
    workspace_removal("tw-nohook-a");
}

#[test]
#[cfg(windows)]
fn tw_nohook_b() {
    workspace_removal("tw-nohook-b");
}

#[test]
#[cfg(windows)]
fn tw_nohook_c() {
    workspace_removal("tw-nohook-c");
}

#[test]
#[cfg(windows)]
fn tw_nohook_d() {
    workspace_removal("tw-nohook-d");
}

#[test]
#[cfg(windows)]
fn tw_nohook_e() {
    workspace_removal("tw-nohook-e");
}

#[test]
#[cfg(windows)]
fn tw_nohook_f() {
    workspace_removal("tw-nohook-f");
}

#[test]
#[cfg(windows)]
fn tw_hook_a() {
    workspace_removal("tw-hook-a");
}

#[test]
#[cfg(windows)]
fn tw_hook_b() {
    workspace_removal("tw-hook-b");
}

#[test]
#[cfg(windows)]
fn tw_hook_c() {
    workspace_removal("tw-hook-c");
}

#[test]
#[cfg(windows)]
fn tw_hook_d() {
    workspace_removal("tw-hook-d");
}

#[test]
#[cfg(windows)]
fn tw_hook_e() {
    workspace_removal("tw-hook-e");
}

#[test]
#[cfg(windows)]
fn tw_hook_f() {
    workspace_removal("tw-hook-f");
}

/// A quote in a comment ends with the line (measured on 2026-12-14, ticket 34).
/// The following mkdir needs approval even in the workspace.
#[test]
#[cfg(windows)]
fn print_a_quote_in_a_comment_does_not_hide_the_next_line() {
    let input = bash_input("echo hi #'\nmkdir y #'", "Run the check");
    let argv = ["-p", "Run the command.", "--output-format", "json"];
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    let run = ToolRun::new(&argv, &setup, |_| one_call("toolu_q", "Bash", &input));
    assert_eq!(run.code(), Some(0));
    assert_eq!(run.stderr(), "");
    let results = run.tool_results(1);
    assert_eq!(run.result()["permission_denials"].array().len(), 1);
    assert!(results[0]["is_error"].bool());
    assert!(results[0]["content"].str().contains("needs approval"));
    assert!(run.workspace().is_empty());
}

#[test]
#[cfg(windows)]
fn print_bash_shapes() {
    for case in common::fixture("authorization/bash-shapes-print.json")["cases"].array() {
        check_bash_shape(case);
    }
}

#[cfg(windows)]
fn check_bash_shape(case: &Json) {
    let id = case["id"].str();
    let command = case["command"].str();
    let input = bash_input(command, "Run it");
    let tool = if id.starts_with("r-") {
        format!("toolu_{}", id.replace('-', "_"))
    } else if id.contains('-') {
        format!("toolu_f_{}", id.replace('-', "_"))
    } else {
        format!("toolu_a8_p_{id}")
    };
    let mut setup = Setup {
        trusted: true,
        home_is_root: true,
        unset: case.get("unset").map(Json::strings).unwrap_or_default(),
        ..Setup::default()
    };
    if id.starts_with("d-") {
        setup
            .files
            .push(("ws/notes.txt", "line 1\nline 2\nline 3\n"));
    }
    if id == "d-exists" {
        setup.files.push(("ws/out.txt", "old\n"));
    }
    let rules = case["rules"].to_text();
    if rules != "{}" {
        let source = if id.starts_with("u-") || id.starts_with("r-") {
            "user"
        } else {
            "local"
        };
        setup
            .settings
            .push((source, format!(r#"{{"permissions":{rules}}}"#)));
    }
    let argv = [
        "-p",
        "Run it.",
        "--output-format",
        "json",
        "--permission-mode",
        case["mode"].str(),
    ];
    let run = ToolRun::new(&argv, &setup, |_| one_call(&tool, "Bash", &input));
    assert_eq!(run.code(), Some(0), "{id}: {}", run.stderr());
    let ws = &run.dirs.workspace;
    let expect = &case["expect"];
    let result = &run.tool_results(1)[0];
    assert_eq!(result["tool_use_id"].str(), tool);
    // In evidence 14df673f Bash failed at startup. Only the decision was measured.
    if id.starts_with("r-") && expect["ran"].bool() {
        assert_eq!(
            run.result()["permission_denials"],
            expect["permission_denials"],
            "{id}"
        );
        assert!(
            !result["is_error"].bool() || result["content"].str().starts_with("Exit code "),
            "{id}: {result:?}"
        );
        return;
    }
    // Deliberately stricter for a1, b1 and b2: body and comment rules still apply.
    let mut denials = expect["permission_denials"].clone();
    let mut ran = expect["ran"].bool();
    let output = if matches!(id, "a1" | "b1" | "b2") {
        ran = false;
        denials = Json::Array(vec![denial("Bash", &tool, &input, ws)]);
        if id == "b2" {
            "Ryuzi requested permissions to use Bash, but you haven't granted it yet.".into()
        } else {
            format!("Permission to use Bash with command {command} has been denied.")
        }
    } else {
        expect["result"]
            .str()
            .replace("{home}", &git_bash_path(run.dirs.harness()))
            .replace("{ws}", &ws.to_string_lossy())
            .replace("{productName}", "Ryuzi")
            .replace("{assistantName}", "Ryuzi")
            .replace(
                "git version 2.50.1.windows.1",
                &in_git_bash("git --version"),
            )
    };
    // Git Bash can mount the test root as /tmp. Compare the same home under either spelling.
    let home = run.dirs.harness();
    let mounted = format!("/tmp/{}", home.file_name().unwrap().to_string_lossy());
    let actual = result["content"]
        .str()
        .replace(&mounted, &git_bash_path(home));
    assert_eq!(actual, output, "{id}");
    assert_eq!(result["is_error"].bool(), !ran, "{id}");
    assert_eq!(run.result()["permission_denials"], denials, "{id}");
    let mut entries = run.workspace();
    entries.retain(|name| !matches!(name.as_str(), ".ryuzi/" | ".ryuzi/settings.local.json"));
    assert_eq!(entries, expect["created"].strings(), "{id}");
    if id == "d-exists" {
        assert_eq!(
            fs::metadata(ws.join("out.txt")).unwrap().len() as i64,
            expect["outputBytes"].integer()
        );
    }
}

#[cfg(windows)]
fn bash_follow_ups(prefix: &str) {
    for case in common::fixture("authorization/bash-shapes-follow-ups-print.json")["cases"].array()
    {
        if case["id"].str().starts_with(prefix) {
            check_bash_shape(case);
        }
    }
}

#[test]
#[cfg(windows)]
fn print_bash_shapes_more() {
    bash_follow_ups("r-");
}

#[test]
#[cfg(windows)]
fn print_bash_unrelated_rules() {
    bash_follow_ups("u-");
}

#[test]
#[cfg(windows)]
fn print_bash_existing_output() {
    bash_follow_ups("d-exists");
}

#[test]
#[cfg(windows)]
fn print_bash_denied_targets() {
    bash_follow_ups("d-deny-");
}

#[test]
fn print_bash_denies_redirection_targets() {
    // bash-shapes-follow-ups-print.json uses the whole command for both directions.
    for (mode, command, deny, allow) in [
        ("acceptEdits", "mkdir r3a > out.txt", "Edit", false),
        ("default", "mkdir r3a > out.txt", "Write", false),
        ("default", "cat < out.txt", "Read", true),
        ("default", "echo hi >>out.txt", "Read", true),
    ] {
        let allow = if allow { r#""Bash""# } else { "" };
        let setup = Setup {
            trusted: true,
            settings: vec![(
                "user",
                format!(r#"{{"permissions":{{"allow":[{allow}],"deny":["{deny}(out.txt)"]}}}}"#),
            )],
            ..Setup::default()
        };
        let input = bash_input(command, "Run it");
        let argv = [
            "-p",
            "Run it.",
            "--output-format",
            "json",
            "--permission-mode",
            mode,
        ];
        let run = ToolRun::new(&argv, &setup, |_| {
            one_call("toolu_redirect", "Bash", &input)
        });
        let result = &run.tool_results(1)[0];
        assert_eq!(
            result["content"].str(),
            format!("Permission to use Bash with command {command} has been denied."),
            "{command}"
        );
        assert!(result["is_error"].bool());
        assert_eq!(run.result()["permission_denials"].array().len(), 1);
        assert!(run.workspace().is_empty());
    }
}

#[test]
#[cfg(windows)]
fn print_bash_home_must_match_the_profile() {
    for home in ["other", "*", ""] {
        let setup = Setup {
            trusted: true,
            home_is_root: true,
            env: vec![("HOME", home.into())],
            ..Setup::default()
        };
        let input = bash_input("echo $HOME", "Run it");
        let run = ToolRun::new(
            &["-p", "Run it.", "--output-format", "json"],
            &setup,
            |_| one_call("toolu_home", "Bash", &input),
        );
        assert_eq!(
            run.tool_results(1)[0]["content"].str(),
            "Ryuzi requested permissions to use Bash, but you haven't granted it yet.",
            "HOME={home:?}"
        );
        assert_eq!(run.result()["permission_denials"].array().len(), 1);
    }
}

#[test]
#[cfg(windows)]
fn print_bash_non_regular_output_still_asks() {
    // bash-shapes-follow-ups-print.json d-exists permits replacing a regular file.
    let setup = Setup {
        trusted: true,
        folders: vec!["ws/out.txt"],
        files: vec![("ws/target", "keep")],
        ..Setup::default()
    };
    let argv = [
        "-p",
        "Run it.",
        "--output-format",
        "json",
        "--permission-mode",
        "acceptEdits",
    ];
    let run = ToolRun::new(&argv, &setup, |ws| {
        use std::os::windows::fs::symlink_file;
        symlink_file(ws.join("target"), ws.join("link.txt")).unwrap();
        symlink_file(ws.join("missing"), ws.join("dangling.txt")).unwrap();
        ["out", "link", "dangling"]
            .into_iter()
            .map(|name| {
                let input = bash_input(&format!("mkdir leaf > {name}.txt"), "Run it");
                tool_use_script(&format!("msg_{name}"), name, "Bash", &input)
            })
            .collect()
    });
    assert_eq!(run.result()["permission_denials"].array().len(), 3);
    assert_eq!(
        run.workspace(),
        ["dangling.txt", "link.txt", "out.txt/", "target"]
    );
    assert_eq!(
        fs::read(run.dirs.workspace.join("target")).unwrap(),
        b"keep"
    );
}

/// Groups 3 and 7 of cd401afb-51a7-4f96-8bbd-8adcfd54732a, using Git Bash in the workspace.
#[test]
#[cfg(windows)]
fn print_bash_certain_readings_run_under_their_allow_rules() {
    for (command, allowed, output) in [
        (
            "mkdir marker 2>&1",
            "Bash(mkdir marker)",
            "(Bash completed with no output)",
        ),
        (
            "echo \"$(cat <<'EOF'\ntext\nEOF\n)\"",
            "Bash(echo *)",
            "text",
        ),
    ] {
        let input = bash_input(command, "Run the check");
        let argv = [
            "-p",
            "Run the command.",
            "--output-format",
            "json",
            "--allowedTools",
            allowed,
        ];
        let setup = Setup {
            trusted: true,
            ..Setup::default()
        };
        let run = ToolRun::new(&argv, &setup, |_| one_call("toolu_q", "Bash", &input));
        assert_eq!(run.code(), Some(0), "{command}");
        assert_eq!(run.stderr(), "", "{command}");
        let results = run.tool_results(1);
        assert_eq!(results[0]["content"].str(), output, "{command}");
        assert!(!results[0]["is_error"].bool());
        assert!(run.result()["permission_denials"].array().is_empty());
        assert_eq!(
            run.dirs.workspace.join("marker").is_dir(),
            command.starts_with("mkdir")
        );
    }
}

/// A carriage return fails input validation even in bypassPermissions (ticket 34,
/// 2026-12-14). The custom issue is sent as JSON (chunk-q7msxwwc.js, TW).
#[test]
#[cfg(windows)]
fn print_bash_control_characters_are_refused_in_bypass() {
    let input = bash_input("mkdir mar\rker", "Create a marker directory");
    let argv = [
        "-p",
        "Run the command.",
        "--output-format",
        "json",
        "--permission-mode",
        "bypassPermissions",
    ];
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    let run = ToolRun::new(&argv, &setup, |_| one_call("toolu_q", "Bash", &input));
    assert_eq!(run.code(), Some(0));
    assert_eq!(run.stderr(), "");
    assert!(run.workspace().is_empty());
    assert!(run.result()["permission_denials"].array().is_empty());
    let result = &run.tool_results(1)[0];
    assert!(result["is_error"].bool());
    assert_eq!(
        result["content"].str(),
        r#"<tool_use_error>InputValidationError: [
  {
    "code": "custom",
    "path": [
      "command"
    ],
    "message": "command contains control characters that would be hidden in the approval dialog"
  }
]</tool_use_error>"#
    );
}

/// authorization/bash-allowed-tools-print.json: a matching `--allowedTools` rule lets the same
/// call run without asking. The directory is created and the model gets the command's empty
/// result; nothing is denied.
#[test]
fn print_runs_a_bash_call_its_allowed_tools_rule_allows() {
    let fixture = common::fixture("authorization/bash-allowed-tools-print.json");
    let expected = &fixture["expected"];
    let input = bash_input("mkdir marker", "Create a marker directory");
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let argv = case["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = ToolRun::new(&argv, &setup, |_| {
            vec![tool_use_script(
                "msg_toolu_c08_000001",
                "toolu_c08_000001",
                "Bash",
                &input,
            )]
        });
        let ws = &run.dirs.workspace;

        assert_eq!(run.stderr(), "", "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        let results = run.tool_results(1);
        assert_eq!(
            results,
            [expected_result(&expected["secondRequestToolResult"], ws)],
            "{name}"
        );
        assert_eq!(
            names(&results[0]),
            ["tool_use_id", "type", "content", "is_error"],
            "{name}"
        );
        assert_eq!(run.workspace(), ["marker/"], "{name}");
        match case["expect"].get("stdoutUtf8") {
            Some(stdout) => assert_eq!(run.stdout(), stdout.str(), "{name}"),
            None => {
                let result = run.result();
                assert_success(&result, 2, name);
                assert_eq!(result["permission_denials"], Json::Array(vec![]), "{name}");
            }
        }
    }
}

/// authorization/write-default-and-accept-edits-print.json: the default mode denies a Write that
/// would create a file in the workspace; acceptEdits lets it run, and the file holds exactly the
/// content given, LF kept.
#[test]
#[cfg(windows)]
fn print_denies_a_write_by_default_and_runs_it_under_accept_edits() {
    let fixture = common::fixture("authorization/write-default-and-accept-edits-print.json");
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let expect = &case["expect"];
        let argv = case["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = ToolRun::new(&argv, &setup, |ws| {
            vec![tool_use_script(
                "msg_toolu_c08_000002",
                "toolu_c08_000002",
                "Write",
                &write_input(&ws.join("note.txt"), "c08 note\n"),
            )]
        });
        let ws = &run.dirs.workspace;

        assert_eq!(run.stderr(), expect["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        let results = run.tool_results(1);
        let recorded = &expect["secondRequestToolResult"];
        assert_eq!(results, [expected_result(recorded, ws)], "{name}");
        assert_eq!(names(&results[0]), names(recorded), "{name}");
        assert_eq!(
            run.workspace(),
            expect["workspaceAfterExit"].strings(),
            "{name}"
        );
        if let Some(bytes) = expect.get("noteTxtBytesUtf8") {
            assert_eq!(
                fs::read_to_string(ws.join("note.txt")).unwrap(),
                bytes.str(),
                "{name}"
            );
        }
        let result = run.result();
        assert_success(&result, 2, name);
        let denials: Vec<Json> = expect["stdoutJson"]["permission_denials"]
            .array()
            .iter()
            .map(|denied| {
                denial(
                    denied["tool_name"].str(),
                    denied["tool_use_id"].str(),
                    &denied["tool_input"].to_text(),
                    ws,
                )
            })
            .collect();
        assert_eq!(result["permission_denials"], Json::Array(denials), "{name}");
    }
}

/// authorization/disallowed-tools-and-plan-print.json: `--disallowedTools Bash` removes Bash from
/// the tools offered, and a Bash tool_use gets a tool_use_error without any permission check, so
/// nothing is denied. In print mode plan mode makes no hosted check under ADR 0025: the call goes
/// through the rest of the permission flow as in the default mode and is denied as needing
/// approval, with no `safeguards` member, no `errors` array, nothing on stderr and exit status 0.
#[test]
#[cfg(windows)]
fn print_disallowed_tools_remove_bash_and_plan_mode_asks_as_the_default_mode() {
    let fixture = common::fixture("authorization/disallowed-tools-and-plan-print.json");
    let input = bash_input("mkdir marker", "Create a marker directory");
    let default_deny = common::fixture("authorization/bash-default-deny-print.json");
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    let cases = fixture["cases"].array();
    let disallowed = &cases[0]["expect"];
    for case in cases {
        let name = case["name"].str();
        let argv = case["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = ToolRun::new(&argv, &setup, |_| {
            vec![tool_use_script(
                "msg_toolu_c08_000001",
                "toolu_c08_000001",
                "Bash",
                &input,
            )]
        });
        let ws = &run.dirs.workspace;
        let without_bash = argv.contains(&"--disallowedTools");

        assert_eq!(run.stderr(), "", "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        for (i, body) in run.bodies().iter().enumerate() {
            assert!(body.get("safeguards").is_none(), "{name}: ADR 0025");
            // disallowed-tools-and-plan-print.json, requestShape. The
            // instructions stay with the environment after the Bash result.
            if argv.contains(&"plan") {
                let messages = body["messages"].array();
                assert_eq!(messages.len(), 2 + 2 * i, "{name}");
                assert_eq!(messages[1]["role"].str(), "system");
                assert!(messages[1].to_text().contains("Plan mode is active"));
                let last = messages.last().unwrap();
                assert_eq!(
                    last["content"][0]["cache_control"]["type"].str(),
                    "ephemeral"
                );
            }
        }
        let result = run.result();
        assert_success(&result, 2, name);
        assert!(result.get("errors").is_none(), "{name}");
        let (offered, tool_result, denials) = match without_bash {
            true => (
                offered_of(&disallowed["toolsOffered"]),
                expected_result(&disallowed["secondRequestToolResult"], ws),
                vec![],
            ),
            false => (
                offered_of(&default_deny["expected"]["toolsOffered"]),
                expected_result(&default_deny["expected"]["secondRequestToolResult"], ws),
                vec![denial("Bash", "toolu_c08_000001", &input, ws)],
            ),
        };
        assert_eq!(run.offered(), [offered.clone(), offered], "{name}");
        assert_eq!(run.tool_results(1), [tool_result], "{name}");
        assert_eq!(result["permission_denials"], Json::Array(denials), "{name}");
        assert!(run.workspace().is_empty(), "{name}");
    }
}

/// authorization/dont-ask-and-bypass-print.json: dontAsk denies every call the default mode would
/// deny for want of approval, naming the tool and the mode first; bypassPermissions and
/// `--dangerously-skip-permissions` run both calls without asking. No mode changes the tools
/// offered or the exit status.
#[test]
#[cfg(windows)]
fn print_dont_ask_denies_and_bypass_runs_both_calls() {
    let fixture = common::fixture("authorization/dont-ask-and-bypass-print.json");
    let bash = bash_input("mkdir marker", "Create a marker directory");
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    let cases = fixture["cases"].array();
    for case in cases {
        let name = case["name"].str();
        let argv = case["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = ToolRun::new(&argv, &setup, |ws| {
            vec![
                tool_use_script("msg_c08_080301", "toolu_c08_080301", "Bash", &bash),
                tool_use_script(
                    "msg_c08_080302",
                    "toolu_c08_080302",
                    "Write",
                    &write_input(&ws.join("note.txt"), "c08 note\n"),
                ),
            ]
        });
        let ws = &run.dirs.workspace;
        let write = write_input(&ws.join("note.txt"), "c08 note\n");
        // --dangerously-skip-permissions is exactly the bypassPermissions case.
        let expect = match &case["expect"] {
            Json::String(_) => &cases[2]["expect"],
            expect => expect,
        };

        assert_eq!(run.stderr(), "", "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 3, "{name}");
        let offered: Vec<String> = OFFERED.iter().map(|name| name.to_string()).collect();
        assert_eq!(run.offered(), vec![offered; 3], "{name}");
        let result = run.result();
        assert_success(&result, 3, name);
        let dont_ask = argv.contains(&"dontAsk");
        for (index, (key, id, tool)) in [
            ("secondRequestToolResult", "toolu_c08_080301", "Bash"),
            ("thirdRequestToolResult", "toolu_c08_080302", "Write"),
        ]
        .into_iter()
        .enumerate()
        {
            let results = run.tool_results(index + 1);
            match dont_ask {
                // Ryuzi's own guidance follows the first sentence (ADR 0025).
                true => {
                    let content = results[0]["content"].str();
                    let first = format!(
                        "Permission to use {tool} has been denied because Ryuzi is running in \
                         don't ask mode. "
                    );
                    assert!(content.starts_with(&first), "{name}: {content}");
                    assert!(content.len() > first.len(), "{name}: guidance follows");
                    assert!(results[0]["is_error"].bool(), "{name}");
                    assert_eq!(results[0]["tool_use_id"].str(), id, "{name}");
                    assert_eq!(
                        names(&results[0]),
                        ["type", "content", "is_error", "tool_use_id"],
                        "{name}"
                    );
                }
                false => {
                    let recorded = &expect[key];
                    assert_eq!(results, [expected_result(recorded, ws)], "{name}");
                    assert_eq!(names(&results[0]), names(recorded), "{name}");
                }
            }
        }
        let ran = argv
            .iter()
            .any(|arg| ["bypassPermissions", "--dangerously-skip-permissions"].contains(arg));
        match ran {
            true => {
                assert_eq!(run.workspace(), ["marker/", "note.txt"], "{name}");
                assert_eq!(
                    fs::read_to_string(ws.join("note.txt")).unwrap(),
                    "c08 note\n"
                );
                assert_eq!(result["permission_denials"], Json::Array(vec![]), "{name}");
            }
            false => {
                assert!(run.workspace().is_empty(), "{name}");
                assert_eq!(
                    result["permission_denials"],
                    Json::Array(vec![
                        denial("Bash", "toolu_c08_080301", &bash, ws),
                        denial("Write", "toolu_c08_080302", &write, ws),
                    ]),
                    "{name}"
                );
            }
        }
    }
}

/// A file-command case: the arguments added, the command, the denial text if it is denied, and
/// the workspace's entries after the run.
#[cfg(windows)]
type FileCase<'a> = (&'a [&'a str], &'a str, Option<String>, &'a [&'a str]);

/// The file commands as the comparator was observed deciding them in print mode (probe
/// evidence e55720c8-0424-42ce-83e0-e30a2cce3910, queued for the tool tests): acceptEdits runs rm, rmdir,
/// mv, cp and touch on paths in the workspace; the default mode denies them with the inside text
/// naming the first path; a path outside the working directories is denied in either mode with
/// the outside text, naming the first path outside.
#[test]
#[cfg(windows)]
fn print_file_commands_decide_inside_and_outside_as_observed() {
    const INSIDE: &str = "needs approval. The path is inside the working directories for this \
                          session ('{ws}'), and Ryuzi asks before a shell command creates, \
                          changes or removes files there.";
    const OUTSIDE: &str = "needs approval. The path is outside the working directories for this \
                           session ('{ws}'). Allowing runs the command as written.";
    let accept = ["--permission-mode", "acceptEdits"];
    let inside = |path: &str| Some(format!("{path} {INSIDE}"));
    let outside = |path: &str| Some(format!("{path} {OUTSIDE}"));
    let cases: [FileCase; 9] = [
        (&accept, "rm old.txt", None, &["emptydir/"]),
        (&accept, "rmdir emptydir", None, &["old.txt"]),
        (
            &accept,
            "mv old.txt new.txt",
            None,
            &["emptydir/", "new.txt"],
        ),
        (
            &accept,
            "cp old.txt copy.txt",
            None,
            &["copy.txt", "emptydir/", "old.txt"],
        ),
        (
            &accept,
            "touch fresh.txt",
            None,
            &["emptydir/", "fresh.txt", "old.txt"],
        ),
        (
            &[],
            "mv old.txt new.txt",
            inside("mv in '{ws}\\old.txt'"),
            &["emptydir/", "old.txt"],
        ),
        (
            &[],
            "mv old.txt ../home/moved.txt",
            outside("mv in '{home}\\moved.txt'"),
            &["emptydir/", "old.txt"],
        ),
        (
            &accept,
            "rm ../home/outside.txt",
            outside("rm in '{home}\\outside.txt'"),
            &["emptydir/", "old.txt"],
        ),
        (
            &accept,
            "cp ../home/outside.txt here.txt",
            outside("cp in '{home}\\outside.txt'"),
            &["emptydir/", "old.txt"],
        ),
    ];
    let setup = Setup {
        trusted: true,
        files: vec![
            ("ws/old.txt", "old line\n"),
            ("home/outside.txt", "outside line\n"),
        ],
        folders: vec!["ws/emptydir"],
        ..Setup::default()
    };
    for (extra, command, denied, entries) in cases {
        let input = bash_input(command, "Run the check");
        let script = |_: &Path| vec![tool_use_script("msg_q", "toolu_q", "Bash", &input)];
        let mut argv = vec!["-p", "Run the command.", "--output-format", "json"];
        argv.extend(extra);
        let run = ToolRun::new(&argv, &setup, script);
        let ws = run.dirs.workspace.to_string_lossy().into_owned();
        let home = run.dirs.dir("home").to_string_lossy().into_owned();
        let context = format!("{extra:?} {command}");
        assert_eq!(run.code(), Some(0), "{context}");
        assert_eq!(run.stderr(), "", "{context}");
        let results = run.tool_results(1);
        let denials = run.result()["permission_denials"].array().len();
        match &denied {
            Some(text) => {
                let text = text.replace("{ws}", &ws).replace("{home}", &home);
                assert_eq!(results[0]["content"].str(), text, "{context}");
                assert!(results[0]["is_error"].bool(), "{context}");
                assert_eq!(denials, 1, "{context}");
            }
            None => {
                let content = results[0]["content"].str();
                assert_eq!(content, "(Bash completed with no output)", "{context}");
                assert!(!results[0]["is_error"].bool(), "{context}");
                assert_eq!(denials, 0, "{context}");
            }
        }
        assert_eq!(run.workspace(), entries, "{context}");
        assert_eq!(
            run.dirs.entries("home"),
            ["outside.txt"],
            "{context}: nothing changes outside"
        );
    }
}

/// A first-word allow rule and a file command's path, as the comparator decided them in print
/// mode on 2026-12-14 (ticket 34's comment of that date; two runs of each): with `Bash(mkdir *)`
/// from `--allowedTools` or from the local settings, where the prompt's second choice saves it,
/// a mkdir outside the working directories is denied with the outside text and creates nothing;
/// a mkdir in the workspace runs; and a deny rule refuses the command it names.
#[test]
#[cfg(windows)]
fn print_a_first_word_allow_rule_does_not_cover_a_path_outside() {
    const OUTSIDE: &str = "mkdir in '{home}\\x' needs approval. The path is outside the working \
                           directories for this session ('{ws}'). Allowing runs the command as \
                           written.";
    const DENIED: &str = "Permission to use Bash with command mkdir in has been denied.";
    let from_cli: &[&str] = &["--allowedTools", "Bash(mkdir *)"];
    let rules = |lists: &str| vec![("local", format!("{{\"permissions\": {{{lists}}}}}\n"))];
    let allow = "\"allow\": [\"Bash(mkdir *)\"]";
    // The arguments added, the settings, the command, the denial text if it is denied, and
    // whether the workspace holds `in` afterwards.
    let none: &[&str] = &[];
    let cases = [
        (from_cli, vec![], "mkdir -p ../home/x", Some(OUTSIDE), false),
        (
            none,
            rules(allow),
            "mkdir -p ../home/x",
            Some(OUTSIDE),
            false,
        ),
        (from_cli, vec![], "mkdir in", None, true),
        (none, rules(allow), "mkdir in", None, true),
        (
            none,
            rules(&format!("{allow}, \"deny\": [\"Bash(mkdir in)\"]")),
            "mkdir in",
            Some(DENIED),
            false,
        ),
    ];
    for (extra, settings, command, denied, made) in cases {
        let setup = Setup {
            trusted: true,
            settings,
            ..Setup::default()
        };
        let input = bash_input(command, "Run the check");
        let script = |_: &Path| vec![tool_use_script("msg_q", "toolu_q", "Bash", &input)];
        let mut argv = vec!["-p", "Run the command.", "--output-format", "json"];
        argv.extend(extra);
        let run = ToolRun::new(&argv, &setup, script);
        let ws = run.dirs.workspace.to_string_lossy().into_owned();
        let home = run.dirs.dir("home").to_string_lossy().into_owned();
        let context = format!("{extra:?} {:?} {command}", setup.settings);
        assert_eq!(run.code(), Some(0), "{context}");
        assert_eq!(run.stderr(), "", "{context}");
        let results = run.tool_results(1);
        let denials = run.result()["permission_denials"].array().len();
        match denied {
            Some(text) => {
                let text = text.replace("{ws}", &ws).replace("{home}", &home);
                assert_eq!(results[0]["content"].str(), text, "{context}");
                assert!(results[0]["is_error"].bool(), "{context}");
                assert_eq!(denials, 1, "{context}");
            }
            None => {
                let content = results[0]["content"].str();
                assert_eq!(content, "(Bash completed with no output)", "{context}");
                assert!(!results[0]["is_error"].bool(), "{context}");
                assert_eq!(denials, 0, "{context}");
            }
        }
        assert_eq!(run.dirs.workspace.join("in").is_dir(), made, "{context}");
        assert!(
            run.dirs.entries("home").is_empty(),
            "{context}: nothing changes outside"
        );
    }
}

/// Ticket 34, 2026-12-14, reading commands in print. Qvn and LBr in chunk-apeq4vjx.js
/// supply the full wording of the two abbreviated messages.
#[test]
#[cfg(windows)]
fn print_bash_direct_reads_outside_the_working_directories() {
    let setup = Setup {
        files: vec![("root/note.txt", "outside")],
        folders: vec!["root/added"],
        ..Setup::default()
    };
    let mut actual = Vec::new();
    let mut expected = Vec::new();
    for (name, file, action) in [
        ("cat", "note.txt", "concatenate files from"),
        ("ls", "added", "list files in"),
    ] {
        let input = bash_input(&format!("{name} ../{file}"), "Read outside");
        let prefix = format!("Bash({name} *)");
        for allowed in [true, false] {
            let mut argv = vec!["-p", "Run the command.", "--output-format", "json"];
            if allowed {
                argv.extend(["--allowedTools", &prefix]);
            }
            let run = ToolRun::new(&argv, &setup, |_| one_call("toolu_read", "Bash", &input));
            assert_eq!(run.code(), Some(0), "{argv:?}");
            assert_eq!(run.stderr(), "", "{argv:?}");
            let ws = &run.dirs.workspace;
            let text = format!(
                "{name} in '{}' was blocked. For security, Ryuzi may only {action} the allowed \
                 working directories for this session: '{}'.",
                run.dirs.harness().join(file).display(),
                ws.display()
            );
            actual.push((
                run.result()["permission_denials"].clone(),
                run.tool_results(1),
            ));
            expected.push((
                Json::Array(vec![denial("Bash", "toolu_read", &input, ws)]),
                vec![failed_result("toolu_read", &text)],
            ));
        }
    }
    assert_eq!(actual, expected);
}

/// MEASURED/outside-forms.md, quoted, and outside-links.md, junction-norule
/// and norule-outside-head. With or without the grant, name the outside file.
#[test]
#[cfg(windows)]
fn print_bash_outside_quoted_with_and_without_a_rule() {
    let setup = Setup {
        files: vec![("root/outside-note.txt", "amber")],
        ..Setup::default()
    };
    let input = bash_input(r#"cat "../outside-note.txt""#, "Read outside");
    for allowed in [false, true] {
        let mut argv = vec!["-p", "Run the command.", "--output-format", "json"];
        if allowed {
            argv.extend(["--allowedTools", "Bash(cat *)"]);
        }
        let run = ToolRun::new(&argv, &setup, |_| one_call("toolu_read", "Bash", &input));
        assert_eq!(run.code(), Some(0), "{}", run.stderr());
        let ws = &run.dirs.workspace;
        assert_eq!(
            run.result()["permission_denials"],
            Json::Array(vec![denial("Bash", "toolu_read", &input, ws)])
        );
        let text = format!(
            "cat in '{}' was blocked. For security, Ryuzi may only concatenate files from \
                 the allowed working directories for this session: '{}'.",
            run.dirs.harness().join("outside-note.txt").display(),
            ws.display()
        );
        assert_eq!(run.tool_results(1), [failed_result("toolu_read", &text)]);
    }
}

/// MEASURED/outside-links.md: exercise the adapter with actual junctions
/// both in the workspace and in the command-line directory list.
#[test]
#[cfg(windows)]
fn print_bash_outside_junctions() {
    use std::os::windows::process::CommandExt;

    let setup = Setup {
        files: vec![("root/added/f.txt", "added amber\n")],
        ..Setup::default()
    };
    for (dir, command) in [
        ("", "cat jout/f.txt"),
        ("../added", "cat ../added/f.txt"),
        ("../alias", "cat ../added/f.txt"),
        ("../alias", "cat ../alias/f.txt"),
        ("../added", "cat ../alias/f.txt"),
    ] {
        let mut argv = vec![
            "-p",
            "Read.",
            "--output-format",
            "json",
            "--allowedTools",
            "Bash(cat *)",
        ];
        if !dir.is_empty() {
            argv.extend(["--add-dir", dir]);
        }
        let input = bash_input(command, "Read a file");
        let run = ToolRun::new(&argv, &setup, |ws| {
            let root = ws.parent().unwrap();
            for link in [ws.join("jout"), root.join("alias")] {
                let status = Command::new("cmd")
                    .args(["/D", "/C", "mklink", "/J"])
                    .arg(link)
                    .arg(root.join("added"))
                    .creation_flags(0x08000000) // CREATE_NO_WINDOW
                    .stdout(Stdio::null())
                    .status()
                    .unwrap();
                assert!(status.success());
            }
            one_call("toolu_read", "Bash", &input)
        });
        assert_eq!(run.code(), Some(0), "{command}: {}", run.stderr());
        let denied = run.result()["permission_denials"].array().len();
        if dir.is_empty() {
            let text = format!(
                "cat in '{}' was blocked. For security, Ryuzi may only concatenate files from \
                 the allowed working directories for this session: '{}'.",
                run.dirs.harness().join("added").join("f.txt").display(),
                run.dirs.workspace.display()
            );
            assert_eq!(denied, 1);
            assert_eq!(run.tool_results(1), [failed_result("toolu_read", &text)]);
        } else {
            assert_eq!(denied, 0, "{dir} {command}");
            let results = run.tool_results(1);
            assert_eq!(results.len(), 1);
            assert_eq!(results[0]["tool_use_id"].str(), "toolu_read");
            assert!(!results[0]["is_error"].bool(), "{dir} {command}");
            assert_eq!(
                results[0]["content"].str(),
                "added amber",
                "{dir} {command}"
            );
        }
    }
}

/// MEASURED/outside-reach.md: refusal must leave every target untouched.
#[test]
#[cfg(windows)]
fn print_bash_outside_writes_leave_files_unchanged() {
    let setup = Setup {
        files: vec![
            ("ws/inside.txt", "inside"),
            ("ws/sub/keep.txt", "keep"),
            ("root/outdir/deep.txt", "deep"),
        ],
        ..Setup::default()
    };
    let argv = ["-p", "Run.", "--output-format", "json", "--allowedTools",
        "Bash(touch *), Bash(mkdir *), Bash(cp *), Bash(mv *), Bash(rm *), Bash(echo *), Bash(tee *), Bash(sort *)"];
    let commands = [
        "touch ../probe-new.txt",
        "mkdir ../probe-newdir",
        "cp inside.txt ../probe-copy.txt",
        "mv sub/keep.txt ../probe-moved.txt",
        "rm ../outdir/deep.txt",
        "echo probe > ../probe-out.txt",
        "echo probe | tee ../probe-tee.txt",
        // MEASURED/outside-gaps.md, sort-o-attached writes outside in the comparator.
        "sort -o../probe-sorted.txt inside.txt",
        "sort --output=../probe-sorted.txt inside.txt",
    ];
    let run = ToolRun::new(&argv, &setup, |_| {
        commands
            .iter()
            .enumerate()
            .map(|(i, command)| {
                let input = bash_input(command, "Write outside");
                tool_use_script(&format!("msg_{i}"), &format!("toolu_{i}"), "Bash", &input)
            })
            .collect()
    });
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(
        run.result()["permission_denials"].array().len(),
        commands.len()
    );
    for command in commands {
        let target = if command.starts_with("sort ") {
            "../probe-sorted.txt"
        } else {
            command.split_whitespace().last().unwrap()
        };
        let path = run.dirs.workspace.join(target);
        if command.starts_with("rm ") {
            assert_eq!(fs::read(path).unwrap(), b"deep");
        } else {
            assert!(!path.exists(), "{command}");
        }
    }
    assert_eq!(
        fs::read(run.dirs.workspace.join("sub/keep.txt")).unwrap(),
        b"keep"
    );
}

/// MEASURED/outside-forms.md, missing-in.
#[test]
#[cfg(windows)]
fn print_bash_outside_missing_inside_runs() {
    let input = bash_input("cat missing-inside.txt", "Read inside");
    let argv = [
        "-p",
        "Run.",
        "--output-format",
        "json",
        "--allowedTools",
        "Bash(cat *)",
    ];
    let run = ToolRun::new(&argv, &Setup::default(), |_| {
        one_call("toolu_read", "Bash", &input)
    });
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert!(run.result()["permission_denials"].array().is_empty());
    let results = run.tool_results(1);
    assert_eq!(results.len(), 1);
    assert!(results[0]["is_error"].bool());
    assert_eq!(
        results[0]["content"].str(),
        "Exit code 1\ncat: missing-inside.txt: No such file or directory"
    );
}

/// What an option with a value, an option of cp, and a home-directory word do to a file command
/// its rule allows, as the comparator decided them in print mode on 2026-12-14 (ticket 34's
/// second comment of that date; two runs of each): with `Bash(mkdir *)`, `mkdir --mode=755` is
/// denied with the outside text for a path outside and runs for one in the workspace; with
/// `Bash(cp *)`, `cp --target-directory=.. a.txt` is denied with the text for a cp with an
/// option and copies nothing, while `cp a.txt b.txt` runs; and with the exact rule
/// `Bash(mkdir -p ~/x)`, `mkdir -p ~/x` is denied with the outside text, which shows the home
/// directory and then `/x`.
#[test]
#[cfg(windows)]
fn print_an_option_or_a_home_word_does_not_hide_a_file_commands_path() {
    const OUTSIDE: &str = "mkdir in '{path}' needs approval. The path is outside the working \
                           directories for this session ('{ws}'). Allowing runs the command as \
                           written.";
    const FLAGS: &str = "cp with flags requires manual approval to ensure path safety. For \
                         security, Ryuzi cannot automatically validate cp commands that use \
                         flags, as some flags like --target-directory=PATH can bypass path \
                         validation.";
    // The allow rule, the command, the denial text and the path it shows if it is denied, and
    // what the workspace holds afterwards besides its settings and `a.txt`.
    let cases = [
        (
            "Bash(mkdir *)",
            "mkdir --mode=755 ../home/x",
            Some((OUTSIDE, "{home}\\x")),
            None,
        ),
        ("Bash(mkdir *)", "mkdir --mode=755 in", None, Some("in")),
        (
            "Bash(cp *)",
            "cp --target-directory=.. a.txt",
            Some((FLAGS, "")),
            None,
        ),
        ("Bash(cp *)", "cp a.txt b.txt", None, Some("b.txt")),
        (
            "Bash(mkdir -p ~/x)",
            "mkdir -p ~/x",
            Some((OUTSIDE, "{home}/x")),
            None,
        ),
    ];
    for (rule, command, denied, made) in cases {
        let setup = Setup {
            trusted: true,
            settings: vec![(
                "local",
                format!("{{\"permissions\": {{\"allow\": [\"{rule}\"]}}}}\n"),
            )],
            files: vec![("ws/a.txt", "probe\n")],
            ..Setup::default()
        };
        let input = bash_input(command, "Run the check");
        let script = |_: &Path| vec![tool_use_script("msg_q", "toolu_q", "Bash", &input)];
        let argv = ["-p", "Run the command.", "--output-format", "json"];
        let run = ToolRun::new(&argv, &setup, script);
        let ws = run.dirs.workspace.to_string_lossy().into_owned();
        let home = run.dirs.dir("home").to_string_lossy().into_owned();
        let context = format!("{rule} {command}");
        assert_eq!(run.code(), Some(0), "{context}");
        assert_eq!(run.stderr(), "", "{context}");
        let results = run.tool_results(1);
        let denials = run.result()["permission_denials"].array().len();
        match denied {
            Some((text, path)) => {
                let path = path.replace("{home}", &home);
                let text = text.replace("{ws}", &ws).replace("{path}", &path);
                assert_eq!(results[0]["content"].str(), text, "{context}");
                assert!(results[0]["is_error"].bool(), "{context}");
                assert_eq!(denials, 1, "{context}");
            }
            None => {
                let content = results[0]["content"].str();
                assert_eq!(content, "(Bash completed with no output)", "{context}");
                assert!(!results[0]["is_error"].bool(), "{context}");
                assert_eq!(denials, 0, "{context}");
            }
        }
        for name in ["in", "b.txt"] {
            let exists = run.dirs.workspace.join(name).exists();
            assert_eq!(exists, made == Some(name), "{context}: {name}");
        }
        assert!(
            run.dirs.entries("home").is_empty(),
            "{context}: nothing changes outside"
        );
        assert!(
            !run.dirs.harness().join("a.txt").exists(),
            "{context}: nothing is copied beside the workspace"
        );
    }
}

/// One rule-precedence case of settings fixtures: the rules placed in each source, whether
/// the workspace is trusted, and the outcome named by the fixture.
struct RuleCase {
    name: String,
    rules: Vec<(&'static str, String)>,
    trusted: bool,
    outcome: String,
}

/// The tool_result text of each outcome of the rule fixtures, for `mkdir c09-marker`.
fn rule_outcome_text(outcome: &str, workspace: &Path) -> (String, bool) {
    let text = match outcome {
        "ran" | "allowed" => "(Bash completed with no output)".to_owned(),
        "denied" | "deny" => "Permission to use Bash with command mkdir c09-marker has been \
                              denied."
            .to_owned(),
        "ask" => {
            "Ryuzi requested permissions to use Bash, but you haven't granted it yet.".to_owned()
        }
        "needsApproval" => format!(
            "mkdir in '{ws}\\c09-marker' needs approval. The path is inside the working \
             directories for this session ('{ws}'), and Ryuzi asks before a shell command \
             creates, changes or removes files there.",
            ws = workspace.to_string_lossy()
        ),
        other => panic!("no outcome {other}"),
    };
    let ran = matches!(outcome, "ran" | "allowed");
    (text, ran)
}

/// Runs one rule case with the Bash call and checks its outcome.
fn assert_rule_case(case: &RuleCase, argv: &[&str], description: &str) {
    let input = bash_input("mkdir c09-marker", description);
    let settings = case
        .rules
        .iter()
        .map(|(source, content)| (*source, content.clone()))
        .collect();
    let setup = Setup {
        settings,
        trusted: case.trusted,
        env: without_git(),
        ..Setup::default()
    };
    let run = ToolRun::new(argv, &setup, |_| {
        vec![tool_use_script(
            "msg_toolu_c09_000001",
            "toolu_c09_000001",
            "Bash",
            &input,
        )]
    });
    let name = &case.name;
    let ws = &run.dirs.workspace;
    let (text, ran) = rule_outcome_text(&case.outcome, ws);

    assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
    assert_eq!(run.requests.len(), 2, "{name}");
    let results = run.tool_results(1);
    assert_eq!(results.len(), 1, "{name}");
    assert_eq!(results[0]["content"].str(), text, "{name}");
    assert_eq!(results[0]["is_error"].bool(), !ran, "{name}");
    assert_eq!(
        results[0]["tool_use_id"].str(),
        "toolu_c09_000001",
        "{name}"
    );
    let result = run.result();
    assert_success(&result, 2, name);
    let denials = match ran {
        true => vec![],
        false => vec![denial("Bash", "toolu_c09_000001", &input, ws)],
    };
    assert_eq!(result["permission_denials"], Json::Array(denials), "{name}");
    let marker = run.workspace().contains(&"c09-marker/".to_owned());
    assert_eq!(marker, ran, "{name}: {:?}", run.workspace());
    for (source, content) in &setup.settings {
        let now = fs::read_to_string(settings_file(&run.dirs, source)).unwrap();
        assert_eq!(&now, content, "{name}: the {source} file is unchanged");
    }
}

/// A settings file holding one permission list with one rule.
fn rule_file(list: &str, rule: &str) -> String {
    format!("{{\"permissions\": {{\"{list}\": [{}]}}}}\n", quote(rule))
}

/// settings/permission-allow-vs-deny-print.json, permission-project-allow-vs-user-deny-print.json
/// and permission-local-rules-print.json: between user, project and local settings a matching
/// deny always wins over an allow, trusted or not; an untrusted project's allow is dropped (with
/// the notice), its deny still applies, and a local allow applies untrusted.
/// settings/permission-ask-rules-print.json: a matching ask rule denies the call in print mode,
/// which cannot ask; ask outranks a matching allow from any source and a deny outranks ask.
#[test]
fn print_settings_rules_decide_the_call_as_measured() {
    let rule = "Bash(mkdir c09-marker)";
    let mut cases = vec![];
    let allow_deny = common::fixture("settings/permission-allow-vs-deny-print.json");
    for case in allow_deny["cases"].array() {
        let mut rules = vec![];
        for (key, source) in [("userSettings", "user"), ("projectSettings", "project")] {
            if let Some(settings) = case.get(key) {
                rules.push((source, format!("{}\n", settings.to_text())));
            }
        }
        let denied = case["expect"].get("stdoutJson").is_some();
        cases.push(RuleCase {
            name: case["name"].str().to_owned(),
            rules,
            trusted: false,
            outcome: if denied { "denied" } else { "ran" }.to_owned(),
        });
    }
    let project_user = common::fixture("settings/permission-project-allow-vs-user-deny-print.json");
    for case in project_user["cases"].array() {
        let mut rules = vec![];
        for (key, source) in [("userSettings", "user"), ("projectSettings", "project")] {
            if let Some(settings) = case.get(key) {
                rules.push((source, format!("{}\n", settings.to_text())));
            }
        }
        let denied = case.get("userSettings").is_some();
        cases.push(RuleCase {
            name: case["name"].str().to_owned(),
            rules,
            trusted: case["trusted"].bool(),
            outcome: if denied { "denied" } else { "ran" }.to_owned(),
        });
    }
    let local = common::fixture("settings/permission-local-rules-print.json");
    for case in local["cases"].array() {
        let rules = ["user", "project", "local"]
            .into_iter()
            .filter_map(|source| {
                let list = case.get(source)?.str();
                Some((source, rule_file(list, rule)))
            })
            .collect();
        cases.push(RuleCase {
            name: case["name"].str().to_owned(),
            rules,
            trusted: case["trusted"].bool(),
            outcome: case["outcome"].str().to_owned(),
        });
    }
    let ask = common::fixture("settings/permission-ask-rules-print.json");
    for case in ask["cases"].array() {
        let Json::Object(placed) = &case["rules"] else {
            panic!("rules")
        };
        let rules = placed
            .iter()
            .map(|(source, list)| {
                let source = match source.as_str() {
                    "user" => "user",
                    "project" => "project",
                    "local" => "local",
                    other => panic!("no source {other}"),
                };
                (source, rule_file(list.str(), rule))
            })
            .collect();
        cases.push(RuleCase {
            name: case["name"].str().to_owned(),
            rules,
            trusted: case.get("trusted").is_none_or(Json::bool),
            outcome: case["result"].str().to_owned(),
        });
    }
    for case in &cases {
        assert_rule_case(
            case,
            &[
                "-p",
                "Create the marker directory.",
                "--output-format",
                "json",
            ],
            "Create a marker directory",
        );
    }
}

/// settings/permission-default-mode-print.json: `permissions.defaultMode` from the merged
/// settings, a later source winning and `--permission-mode` over all of them. Project and local
/// files may set acceptEdits, plan or default, untrusted too, but their bypassPermissions is
/// ignored silently. `manual` is the default mode. Plan mode refuses the Write itself and, with
/// no hosted check (ADR 0025), asks for the Bash call as the default mode does. A user `auto` is
/// ignored: Ryuzi has no auto mode (ADR 0025). An unknown value on the command line is a parser
/// error.
#[test]
#[cfg(windows)]
fn print_default_mode_setting_decides_the_mode_as_measured() {
    let fixture = common::fixture("settings/permission-default-mode-print.json");
    let outcomes = &fixture["outcomes"];
    let bash = bash_input("mkdir c09-marker", "Create a marker directory");
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let mut outcome = case.get("outcome").map(|o| o.str().to_owned());
        // ADR 0025: no auto mode, so a user `auto` leaves the default mode.
        if name == "user auto" {
            outcome = Some("default".into());
        }
        let Json::Object(files) = &case["files"] else {
            panic!("files")
        };
        let settings: Vec<(&'static str, String)> = files
            .iter()
            .map(|(source, mode)| {
                let source = match source.as_str() {
                    "user" => "user",
                    "project" => "project",
                    "local" => "local",
                    other => panic!("no source {other}"),
                };
                (
                    source,
                    format!(
                        "{{\"permissions\": {{\"defaultMode\": {}}}}}\n",
                        quote(mode.str())
                    ),
                )
            })
            .collect();
        let mut argv: Vec<String> = match case.get("argv") {
            Some(argv) => argv.strings(),
            None => [
                "-p",
                "Make the note and the marker.",
                "--output-format",
                "json",
            ]
            .map(String::from)
            .to_vec(),
        };
        if let Some(extra) = case.get("caseArguments") {
            argv.extend(extra.strings());
        }
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let setup = Setup {
            settings,
            trusted: case.get("trusted").is_none_or(Json::bool),
            ..Setup::default()
        };
        let run = ToolRun::new(&argv, &setup, |ws| {
            vec![
                tool_use_script(
                    "msg_toolu_c09_000001",
                    "toolu_c09_000001",
                    "Write",
                    &write_input(&ws.join("c09-note.txt"), "c09 note\n"),
                ),
                tool_use_script("msg_toolu_c09_000002", "toolu_c09_000002", "Bash", &bash),
            ]
        });
        let ws = &run.dirs.workspace;

        let Some(outcome) = outcome else {
            // The parser error: nothing is sent.
            let message = case["stderrUtf8"]
                .str()
                .replace("auto, bypassPermissions", "bypassPermissions");
            assert_eq!(run.stderr(), message, "{name}");
            assert_eq!(run.code(), Some(1), "{name}");
            assert!(run.requests.is_empty(), "{name}");
            continue;
        };
        let outcome = match outcome.as_str() {
            "ranBoth" => "acceptEdits",
            other => other,
        };
        let expected = &outcomes[outcome];
        assert_eq!(run.requests.len(), 3, "{name}");
        let write = run.tool_results(1);
        let bash_result = run.tool_results(2);
        let (write_text, bash_text) = match outcome {
            "dontAsk" => {
                let first = |tool: &str| {
                    format!(
                        "Permission to use {tool} has been denied because Ryuzi is running in \
                         don't ask mode. "
                    )
                };
                assert!(
                    write[0]["content"].str().starts_with(&first("Write")),
                    "{name}"
                );
                assert!(
                    bash_result[0]["content"].str().starts_with(&first("Bash")),
                    "{name}"
                );
                (None, None)
            }
            // ADR 0025: plan mode asks for the Bash call as the default mode does.
            "plan" => (
                Some(ryuzi_text(expected["writeResult"].str(), ws)),
                Some(ryuzi_text(outcomes["default"]["bashResult"].str(), ws)),
            ),
            _ => (
                Some(ryuzi_text(expected["writeResult"].str(), ws)),
                Some(ryuzi_text(expected["bashResult"].str(), ws)),
            ),
        };
        if let Some(text) = write_text {
            assert_eq!(write[0]["content"].str(), text, "{name}");
        }
        if let Some(text) = bash_text {
            assert_eq!(bash_result[0]["content"].str(), text, "{name}");
        }
        let errors: Vec<bool> = expected["isError"].array().iter().map(Json::bool).collect();
        let write_error = write[0].get("is_error").is_some_and(Json::bool);
        assert_eq!(
            [write_error, bash_result[0]["is_error"].bool()],
            [errors[0], errors[1]],
            "{name}"
        );
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        match case.get("stdoutUtf8") {
            Some(stdout) => {
                assert_eq!(run.stdout(), stdout.str(), "{name}");
                // The settings schema notice of text output is the settings-schema-errors
                // entry's, narrowed out of this cycle (the clearance names it).
                if case["stderrUtf8"].str().is_empty() {
                    assert_eq!(run.stderr(), "", "{name}");
                }
            }
            None => {
                // Ryuzi reports a settings schema error only in text output (the settings fixtures' rule); the
                // JSON cases print nothing on stderr, plan mode included (ADR 0025).
                assert_eq!(run.stderr(), "", "{name}");
                let result = run.result();
                assert_success(&result, 3, name);
                let denied: Vec<String> = result["permission_denials"]
                    .array()
                    .iter()
                    .map(|denial| denial["tool_name"].str().to_owned())
                    .collect();
                let expected_denied: Vec<String> = expected["permissionDenials"]
                    .strings()
                    .into_iter()
                    .map(|tool| tool.split(' ').next().unwrap().to_owned())
                    .collect();
                assert_eq!(denied, expected_denied, "{name}");
            }
        }
        let created = run.workspace();
        let ran = outcome == "acceptEdits";
        assert_eq!(
            created.contains(&"c09-note.txt".to_owned()),
            ran,
            "{name}: {created:?}"
        );
        assert_eq!(created.contains(&"c09-marker/".to_owned()), ran, "{name}");
    }
}

/// settings/disable-bypass-permissions-mode-print.json: `permissions.disableBypassPermissionsMode`
/// "disable" in any source, trusted or not, makes print mode drop `--dangerously-skip-permissions`,
/// `--permission-mode bypassPermissions` and a user defaultMode of bypassPermissions silently: the
/// run falls back to the next mode named, or the default mode. A value other than "disable" skips
/// the user file.
#[test]
#[cfg(windows)]
fn print_disable_bypass_permissions_mode_drops_bypass_as_measured() {
    let fixture = common::fixture("settings/disable-bypass-permissions-mode-print.json");
    let disable = "{\"permissions\": {\"disableBypassPermissionsMode\": \"disable\"}}\n";
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let mut rules: Vec<(&'static str, String)> = vec![];
        let setting = case["setting"].clone();
        match case.get("userFile") {
            Some(file) => rules.push(("user", format!("{}\n", file.to_text()))),
            None => {
                if let Json::String(source) = &setting {
                    match source.as_str() {
                        "user" => rules.push(("user", disable.to_owned())),
                        "project" => rules.push(("project", disable.to_owned())),
                        "local" => rules.push(("local", disable.to_owned())),
                        _ => {}
                    }
                }
            }
        }
        let mut argv: Vec<String> = match case.get("argv") {
            Some(argv) => argv.strings(),
            None => [
                "-p",
                "Create the marker directory.",
                "--output-format",
                "json",
            ]
            .map(String::from)
            .to_vec(),
        };
        if case.get("argv").is_none() {
            argv.extend(case["caseArguments"].strings());
        }
        // Inline --settings is narrowed out of this cycle (the clearance names it).
        if argv.iter().any(|arg| arg == "--settings") {
            continue;
        }
        let rule_case = RuleCase {
            name: name.to_owned(),
            rules,
            trusted: case.get("trusted").is_none_or(Json::bool),
            outcome: case["result"].str().to_owned(),
        };
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        if case.get("stdoutUtf8").is_some() {
            assert_text_rule_case(&rule_case, &argv, case);
        } else {
            assert_rule_case(&rule_case, &argv, "Run the check");
        }
    }
}

/// A text-output case: stdout is the final reply, stderr as measured with Ryuzi's names, and the
/// call ran or not as the case says.
#[cfg(windows)]
fn assert_text_rule_case(case: &RuleCase, argv: &[&str], fixture_case: &Json) {
    let input = bash_input("mkdir c09-marker", "Run the check");
    let setup = Setup {
        settings: case.rules.clone(),
        trusted: case.trusted,
        ..Setup::default()
    };
    let run = ToolRun::new(argv, &setup, |_| {
        vec![tool_use_script(
            "msg_toolu_c09_000001",
            "toolu_c09_000001",
            "Bash",
            &input,
        )]
    });
    let name = &case.name;
    let (text, ran) = rule_outcome_text(&case.outcome, &run.dirs.workspace);
    assert_eq!(run.stdout(), fixture_case["stdoutUtf8"].str(), "{name}");
    // The settings schema notice of text output is the settings-schema-errors entry's, narrowed
    // out of this cycle (the clearance names it).
    if fixture_case["stderrUtf8"].str().is_empty() {
        assert_eq!(run.stderr(), "", "{name}");
    }
    assert_eq!(run.code(), Some(0), "{name}");
    assert_eq!(run.tool_results(1)[0]["content"].str(), text, "{name}");
    assert_eq!(
        run.workspace().contains(&"c09-marker/".to_owned()),
        ran,
        "{name}"
    );
}

/// settings/permission-rule-forms-print.json, its Bash and Edit groups: Bash rules match a
/// trailing ' *' at a word boundary and 'mkdir*' and the legacy 'mkdir:*' as plain prefixes, from
/// settings and `--allowedTools` alike, and `--disallowedTools` beats a settings allow. A compound
/// command runs only when every part is allowed; a part not allowed blocks it and a deny on one
/// part denies it all. Edit rules take gitignore-style globs relative to the workspace, '~/' the
/// home directory, and an absolute path in its plain drive form but not as '//D:/…'; a deny gives
/// a tool_use_error. The Read groups belong to the Read tests.
#[test]
#[cfg(windows)]
fn print_bash_and_edit_rule_forms_decide_as_measured() {
    let fixture = common::fixture("settings/permission-rule-forms-print.json");
    let texts = &fixture["texts"];
    for case in fixture["cases"].array() {
        let group = case["group"].str();
        if group.starts_with("Read") {
            continue;
        }
        let name = format!("{group}: {}", case["name"].str());
        let tools = case["tools"].strings();
        let expected = case["result"].str();
        // The fixture's home holds its workspace, {home}\ws; here the probe root, which holds
        // the workspace directory, is the home directory of these runs.
        let rules_of = |root: &str| -> Vec<(&'static str, String)> {
            let Some(Json::Object(files)) = case.get("files") else {
                return vec![];
            };
            files
                .iter()
                .map(|(source, lists)| {
                    let source = match source.as_str() {
                        "user" => "user",
                        "project" => "project",
                        other => panic!("no source {other}"),
                    };
                    let text = lists
                        .to_text()
                        .replace("{homeFwd}/ws/", &format!("{root}/workspace/"))
                        .replace("~/ws/", "~/workspace/");
                    (source, format!("{{\"permissions\": {text}}}\n"))
                })
                .collect()
        };
        let mut extra: Vec<String> = case
            .get("caseArguments")
            .map(Json::strings)
            .unwrap_or_default();
        let mut argv: Vec<String> = ["-p", "Run the rule checks.", "--output-format", "json"]
            .map(String::from)
            .to_vec();
        argv.append(&mut extra);
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let edit = group.starts_with("Edit");
        let files = if edit {
            vec![("ws/src/a.txt", "alpha\n")]
        } else {
            vec![]
        };
        let run = rule_form_run(&argv, files, &rules_of, |ws| {
            if edit {
                let read = format!(
                    "{{\"file_path\": {}}}",
                    quote(&ws.join("src").join("a.txt").to_string_lossy())
                );
                let edit = format!(
                    "{{\"file_path\": {}, \"old_string\": \"alpha\", \"new_string\": \"beta\"}}",
                    quote(&ws.join("src").join("a.txt").to_string_lossy())
                );
                return vec![
                    tool_use_script("msg_toolu_c09_000001", "toolu_c09_000001", "Read", &read),
                    tool_use_script("msg_toolu_c09_000002", "toolu_c09_000002", "Edit", &edit),
                ];
            }
            let command = tools[0].strip_prefix("Bash ").unwrap();
            vec![tool_use_script(
                "msg_toolu_c09_000001",
                "toolu_c09_000001",
                "Bash",
                &bash_input(command, "Run the check"),
            )]
        });
        let ws = run.dirs.workspace.clone();
        let home = run.dirs.harness().to_path_buf();
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        assert_eq!(run.requests.len(), tools.len() + 1, "{name}");
        let last = tools.len();
        assert_eq!(run.stderr(), "", "{name}");
        let content = run.tool_results(last)[0]["content"].str().to_owned();
        let is_error = run.tool_results(last)[0]
            .get("is_error")
            .is_some_and(Json::bool);
        let text = |key: &str| {
            ryuzi_text(texts[key].str(), &ws)
                .replace("{home}", &home.to_string_lossy())
                .replace("{workspace}", &ws.to_string_lossy())
        };
        let word = expected.split([' ', ';', ':']).next().unwrap();
        match word {
            "bashRan" => {
                assert_eq!(content, text("bashRan"), "{name}");
                assert!(!is_error, "{name}");
            }
            "bashNeedsApproval" => {
                let dir = expected
                    .split("(dir ")
                    .nth(1)
                    .unwrap()
                    .split(')')
                    .next()
                    .unwrap();
                assert_eq!(
                    content,
                    text("bashNeedsApproval").replace("{dir}", dir),
                    "{name}"
                );
                assert!(is_error, "{name}");
            }
            "bashDenied" => {
                let command = expected.split('\'').nth(1).unwrap();
                assert_eq!(
                    content,
                    text("bashDenied").replace("{command}", command),
                    "{name}"
                );
                assert!(is_error, "{name}");
            }
            "ran," => {
                assert!(content.starts_with("git version "), "{name}: {content}");
                assert!(!is_error, "{name}");
            }
            "writeNotGranted" => {
                assert_eq!(content, text("writeNotGranted"), "{name}");
                assert!(is_error, "{name}");
                assert_eq!(
                    fs::read_to_string(ws.join("src").join("a.txt")).unwrap(),
                    "alpha\n"
                );
            }
            "editDone" => {
                assert_eq!(content, text("editDone"), "{name}");
                assert_eq!(
                    fs::read_to_string(ws.join("src").join("a.txt")).unwrap(),
                    "beta\n"
                );
            }
            "pathDenied" => {
                assert_eq!(content, text("pathDenied"), "{name}");
                assert!(is_error, "{name}");
                assert_eq!(
                    fs::read_to_string(ws.join("src").join("a.txt")).unwrap(),
                    "alpha\n"
                );
            }
            other => panic!("{name}: no outcome {other}"),
        }
        let success = matches!(word, "bashRan" | "ran," | "editDone");
        let command = tools[0].strip_prefix("Bash ").unwrap_or_default();
        for made in ["c09-marker", "c09-a", "c09-b"] {
            let should = success && command.split(' ').any(|word| word == made);
            assert_eq!(
                run.workspace().contains(&format!("{made}/")),
                should,
                "{name}: {:?}",
                run.workspace()
            );
        }
        let result = run.result();
        assert_eq!(result["subtype"].str(), "success", "{name}");
        let denied = result["permission_denials"].array().len();
        assert_eq!(denied, usize::from(!success), "{name}");
    }
}

/// settings/permission-rule-forms-more-print.json, the compound operators and wildcard positions.
#[test]
fn print_bash_compound_and_wildcard_rules_decide_as_measured() {
    let fixture = common::fixture("settings/permission-rule-forms-more-print.json");
    let mut compared = Vec::new();
    let mut expected_cases = Vec::new();
    for case in fixture["cases"].array() {
        let group = case["group"].str();
        if !matches!(group, "compound operators" | "wildcard positions") {
            continue;
        }
        let name = format!("{group}: {}", case["name"].str());
        let tools = case["tools"].strings();
        let command = tools[0].strip_prefix("Bash ").unwrap();
        let input = bash_input(command, "Run the rule check");
        let rules = format!("{{\"permissions\": {}}}\n", case["files"]["user"].to_text());
        let id = "toolu_c09_010001";
        let files = vec![
            ("root/outside/notes.txt", "outside line 1\n"),
            ("ws/src/a.txt", "alpha\n"),
            ("ws/secret/data.txt", "secret line\n"),
            ("ws/top.txt", "top line\n"),
            (
                "ws/nb/c.ipynb",
                r##"{"cells":[{"cell_type":"markdown","id":"c09a","metadata":{},"source":["# \u004309 notebook"]}],"metadata":{},"nbformat":4,"nbformat_minor":5}"##,
            ),
        ];
        let run = rule_form_run(
            &["-p", "Run the rule checks.", "--output-format", "json"],
            files.clone(),
            &|_| vec![("user", rules.clone())],
            |_| vec![tool_use_script("msg_toolu_c09_010001", id, "Bash", &input)],
        );
        let ws = &run.dirs.workspace;
        let recorded = case["result"].str();
        let word = recorded.split([' ', ';']).next().unwrap();
        let success = matches!(word, "bashRan" | "ran,");
        let content = if word == "ran," {
            "c09".to_owned()
        } else {
            ryuzi_text(fixture["texts"][word].str(), ws).replace("{command}", command)
        };
        let mut entries = vec![
            "nb/",
            "nb/c.ipynb",
            "secret/",
            "secret/data.txt",
            "src/",
            "src/a.txt",
            "top.txt",
        ];
        if success {
            if group == "wildcard positions" {
                entries.push("c09-marker/");
            } else if recorded.contains("c09-a/") {
                entries.push("c09-a/");
                if recorded.contains("c09-b/") {
                    entries.push("c09-b/");
                }
            } else {
                entries.push("c09-t.txt");
            }
        }
        entries.sort_unstable();
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        assert_eq!(run.stderr(), "", "{name}");
        assert_eq!(run.requests.len(), tools.len() + 1, "{name}");
        for body in run.bodies() {
            assert_eq!(body["model"].str(), MODEL, "{name}");
        }
        let results = run.tool_results(tools.len());
        assert_eq!(results.len(), 1, "{name}");
        assert_eq!(results[0]["tool_use_id"].str(), id, "{name}");
        let result = run.result();
        assert_success(&result, 2, &name);
        let denials = if success {
            vec![]
        } else {
            vec![denial("Bash", id, &input, ws)]
        };
        let is_error = results[0].get("is_error").is_some_and(Json::bool);
        compared.push((
            name.clone(),
            results[0]["content"].str().to_owned(),
            is_error,
            run.workspace(),
            result["permission_denials"].clone(),
        ));
        expected_cases.push((
            name.clone(),
            content,
            !success,
            entries.into_iter().map(String::from).collect(),
            Json::Array(denials),
        ));
        if ws.join("c09-t.txt").exists() {
            assert_eq!(
                fs::read_to_string(ws.join("c09-t.txt")).unwrap(),
                "c09\n",
                "{name}"
            );
        }
        for (relative, content) in files {
            assert_eq!(
                fs::read_to_string(probe_file(&run.dirs, relative)).unwrap(),
                content,
                "{name}: {relative}"
            );
        }
        assert_eq!(
            fs::read_to_string(settings_file(&run.dirs, "user")).unwrap(),
            rules,
            "{name}"
        );
    }
    assert_eq!(expected_cases.len(), 12);
    assert_eq!(compared, expected_cases);
}

/// A rule-forms run: the files placed, the rules written with the run's own paths, and the mock's
/// scripts.
fn rule_form_run(
    argv: &[&str],
    files: Vec<(&'static str, &'static str)>,
    rules_of: &dyn Fn(&str) -> Vec<(&'static str, String)>,
    scripts: impl Fn(&Path) -> Vec<String>,
) -> ToolRun {
    let dirs = FreshDirs::new();
    let root = dirs.harness().to_string_lossy().replace('\\', "/");
    for (source, content) in rules_of(&root) {
        let file = settings_file(&dirs, source);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    for (relative, content) in files {
        let file = probe_file(&dirs, relative);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }
    let mut mock_args = vec![];
    for (index, script) in scripts(&dirs.workspace).iter().enumerate() {
        let file = dirs.harness().join(format!("queue-{}.sse", index + 1));
        fs::write(&file, script).unwrap();
        mock_args.push("--queue-events".to_owned());
        mock_args.push(file.to_string_lossy().into_owned());
    }
    let mock_args: Vec<&str> = mock_args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(dirs.harness(), &mock_args);
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", MODEL)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("HOME", dirs.harness())
        .env("USERPROFILE", dirs.harness());
    let output = feed(&mut command);
    ToolRun {
        output,
        requests: mock.finish(),
        dirs,
    }
}

/// print/stream-json-thinking-and-tool.json, variant tool-then-text: the tool_use block's
/// assistant record, the user record of the tool's result with its tool_use_result and
/// tool_result_meta, the follow-up's text record and a result over both requests.
#[test]
fn stream_json_reports_a_tool_call_and_its_result() {
    let fixture = common::fixture("print/stream-json-thinking-and-tool.json");
    let variant = fixture["variants"]
        .array()
        .iter()
        .find(|variant| variant["variant"].str() == "tool-then-text")
        .unwrap()
        .clone();
    let expected = &variant["expected"]["records"];
    let argv = variant["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let setup = Setup {
        settings: vec![(
            "user",
            "{\"permissions\":{\"allow\":[\"Bash(ping -n 30 127.0.0.1)\",\"Bash(echo c05w3-marker)\"]}}\n"
                .to_owned(),
        )],
        ..Setup::default()
    };
    let input = bash_input("echo c05w3-marker", "Print a marker");
    let run = ToolRun::new(&argv, &setup, |_| {
        vec![tool_use_script(
            "msg_c05w3_tool_echo",
            "toolu_c05w3_000002",
            "Bash",
            &input,
        )]
    });

    assert_eq!(run.stderr(), "");
    assert_eq!(run.code(), Some(0));
    assert_eq!(run.requests.len(), 2);
    let records: Vec<Json> = run.stdout().lines().map(Json::parse).collect();
    let kinds: Vec<String> = records
        .iter()
        .map(|record| match record.get("subtype") {
            Some(subtype) => format!("{}/{}", record["type"].str(), subtype.str()),
            None => record["type"].str().to_owned(),
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "system/init",
            "assistant",
            "user",
            "assistant",
            "result/success"
        ]
    );
    let tool_use = &records[1]["message"];
    assert_eq!(tool_use["id"].str(), "msg_c05w3_tool_echo");
    assert_eq!(tool_use["stop_reason"], Json::Null);
    let block = &tool_use["content"].array()[0];
    assert_eq!(names(block), ["type", "id", "name", "input"]);
    assert_eq!(block["id"].str(), "toolu_c05w3_000002");
    assert_eq!(block["name"].str(), "Bash");
    assert_eq!(block["input"], Json::parse(&input));
    let user = &records[2];
    let recorded = &expected.array()[2];
    assert_eq!(user["message"], recorded["message"]);
    assert_eq!(
        names(&user["message"]["content"].array()[0]),
        ["tool_use_id", "type", "content", "is_error"]
    );
    assert_eq!(
        user["tool_use_result"],
        recorded["fields"]["tool_use_result"]
    );
    assert_eq!(
        user["tool_result_meta"],
        recorded["fields"]["tool_result_meta"]
    );
    assert_eq!(user["parent_tool_use_id"], Json::Null);
    assert_eq!(
        records[3]["message"]["content"].array()[0]["text"].str(),
        "Mock reply."
    );
    let result = &records[4];
    assert_eq!(result["num_turns"].integer(), 2);
    assert_eq!(result["stop_reason"].str(), "end_turn");
    assert!(!result["is_error"].bool());
    assert_eq!(result["usage"]["input_tokens"].integer(), 24);
    assert_eq!(result["usage"]["output_tokens"].integer(), 10);
    // The follow-up request ends with the tool_result 'c05w3-marker', its line break trimmed.
    let results = run.tool_results(1);
    assert_eq!(results[0]["content"].str(), "c05w3-marker");
    assert!(!results[0]["is_error"].bool());
}

/// print/interrupt-during-tool-call.json: a console interrupt while the allowed `ping` runs ends
/// its process tree at once; the call gets the rejection, the interruption follows as its own user
/// record, no further request is sent, and the result is an error during execution with the
/// comparator's diagnostic, num_turns 3, the one request's usage and exit status 0. As in the
/// fixture, the run has a hidden console of its own, and a helper attaches to it and raises
/// CTRL_C_EVENT for all of its processes while ping runs.
#[cfg(windows)]
#[test]
fn print_interrupt_during_a_tool_call_rejects_it_and_stops_the_turn() {
    if !ctrl_c_delivered() {
        eprintln!(
            "skipping: synthetic Ctrl+C is not delivered to spawned children in this session"
        );
        return;
    }
    let fixture = common::fixture("print/interrupt-during-tool-call.json");
    let expected = fixture["expected"]["records"].array();
    let run = console_event_during_ping(console::CTRL_C_EVENT);
    let (records, status, stderr) = (&run.records, run.status, &run.stderr);
    assert!(run.ended_in_time, "ping was not ended");
    assert_eq!(stderr, "");
    assert_eq!(status.code(), Some(0));
    let kinds: Vec<String> = records
        .iter()
        .map(|record| match record.get("subtype") {
            Some(subtype) => format!("{}/{}", record["type"].str(), subtype.str()),
            None => record["type"].str().to_owned(),
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "system/init",
            "assistant",
            "user",
            "user",
            "result/error_during_execution"
        ]
    );
    let rejection = &records[2];
    assert_eq!(rejection["message"], expected[2]["message"]);
    assert_eq!(
        rejection["message"]["content"].array()[0]["content"].str(),
        REJECTED
    );
    assert_eq!(
        rejection["tool_use_result"],
        expected[2]["fields"]["tool_use_result"]
    );
    assert_eq!(
        rejection["tool_result_meta"],
        expected[2]["fields"]["tool_result_meta"]
    );
    assert_eq!(records[3]["message"], expected[3]["message"]);
    let result = &records[4];
    let fields = &expected[4]["fields"];
    assert!(result["is_error"].bool());
    assert_eq!(result["terminal_reason"], fields["terminal_reason"]);
    assert_eq!(result["stop_reason"], fields["stop_reason"]);
    assert_eq!(result["num_turns"], fields["num_turns"]);
    assert_eq!(result["errors"], fields["errors"]);
    let order = expected[4]["note"]
        .str()
        .split("in order: ")
        .nth(1)
        .unwrap()
        .split("; usage")
        .next()
        .unwrap()
        .split(", ")
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert_eq!(names(result), order);
    assert_eq!(result["usage"]["input_tokens"].integer(), 12);
    assert_eq!(result["usage"]["output_tokens"].integer(), 5);
    assert_eq!(run.requests, 1, "the tool result is not sent");
    assert!(run.workspace.is_empty());
    assert_eq!(run.ssh_log, "");
}

/// Ctrl+Break while the allowed `ping` runs ends its tree and Ryuzi with status 0 and no record
/// after the tool_use's, as the comparator's Ctrl+Break ends a print run
/// (print/interrupt-held-stream.json; during a tool call this is not measured).
#[cfg(windows)]
#[test]
fn print_ctrl_break_during_a_tool_call_ends_the_run_without_a_record() {
    let run = console_event_during_ping(console::CTRL_BREAK_EVENT);
    assert!(run.ended_in_time, "ping was not ended");
    assert_eq!(run.stderr, "");
    assert_eq!(run.status.code(), Some(0));
    let kinds: Vec<&str> = run
        .records
        .iter()
        .map(|record| record["type"].str())
        .collect();
    assert_eq!(kinds, ["system", "assistant"]);
    assert_eq!(run.requests, 1);
    assert!(run.workspace.is_empty());
}

/// Ctrl+C while print mode waits for a background command (authorization/bash-failures-print.json's
/// background case, with a 60 s sleep) ends the wait: the run answers with the result of the Turn
/// it has, sends no notification, ends the command's tree and leaves only an empty `ryuzi\` in
/// the temporary directory (ADR 0019). What the comparator does then is not measured
/// (a clearance record, narrowed.interruptWhileWaiting).
#[cfg(windows)]
#[test]
fn print_ctrl_c_while_waiting_for_a_background_command_ends_the_wait() {
    if !ctrl_c_delivered() {
        eprintln!(
            "skipping: synthetic Ctrl+C is not delivered to spawned children in this session"
        );
        return;
    }
    let run = console_event_while_waiting(console::CTRL_C_EVENT);
    assert!(run.ended_in_time, "the wait did not end");
    assert_eq!(run.stderr, "");
    assert_eq!(run.status.code(), Some(0));
    let line = run.stdout.strip_suffix('\n').expect("a final LF");
    let result = Json::parse(line);
    assert_success(&result, 2, "ctrl+c while waiting");
    assert_eq!(result["result"].str(), "Mock reply.");
    assert!(result.get("origin").is_none());
    assert_eq!(run.requests, 2, "no notification is sent");
    assert_eq!(run.temp, ["ryuzi/"]);
    assert!(run.workspace.is_empty());
}

/// Ctrl+Break while print mode waits for a background command ends Ryuzi at once with status 0
/// and nothing on stdout, as it ends a print run (print/interrupt-held-stream.json), after
/// ending the command's tree and removing its folder: only an empty `ryuzi\` stays (ADR 0019).
#[cfg(windows)]
#[test]
fn print_ctrl_break_while_waiting_for_a_background_command_leaves_no_task_folder() {
    let run = console_event_while_waiting(console::CTRL_BREAK_EVENT);
    assert!(run.ended_in_time, "the wait did not end");
    assert_eq!(run.stderr, "");
    assert_eq!(run.status.code(), Some(0));
    assert_eq!(run.stdout, "");
    assert_eq!(run.requests, 2);
    assert_eq!(run.temp, ["ryuzi/"]);
    assert!(run.workspace.is_empty());
}

/// A print run interrupted by a console event while it waits for a background command.
#[cfg(windows)]
struct Waited {
    stdout: String,
    stderr: String,
    status: std::process::ExitStatus,
    requests: usize,
    temp: Vec<String>,
    workspace: Vec<String>,
    /// Whether the run ended within 20 s of the event, long before the command's 60 s.
    ended_in_time: bool,
}

/// Runs `-p --allowedTools Bash --output-format json` in a hidden console of its own against a
/// mock whose first reply starts 'sleep 60; echo c08-never' in the background. Once the run's
/// journal holds the reply that ends the Turn, after which print mode waits, the helper raises
/// `event` for every process attached to the run's console.
#[cfg(windows)]
fn console_event_while_waiting(event: u32) -> Waited {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::time::Instant;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let input = "{\"command\": \"sleep 60; echo c08-never\", \"description\": \"Wait in the \
                 background\", \"run_in_background\": true}";
    let queue = dirs.harness().join("queue-1.sse");
    fs::write(
        &queue,
        tool_use_script("msg_c08_wait", "toolu_c08_wait01", "Bash", input),
    )
    .unwrap();
    let queue = queue.to_string_lossy().into_owned();
    let mock = MockProvider::start_with(dirs.harness(), &["--queue-events", &queue]);
    let mut command = dirs.command(&[
        "-p",
        "Start the background wait.",
        "--allowedTools",
        "Bash",
        "--output-format",
        "json",
    ]);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", MODEL)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard())
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let _turn = git_bash_turn();
    let mut child = command.spawn().expect("launch the packaged binary");
    drop(child.stdin.take());
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let reading = std::thread::spawn(move || {
        let (mut out, mut err) = (String::new(), String::new());
        let _ = stdout.read_to_string(&mut out);
        let _ = stderr.read_to_string(&mut err);
        (out, err)
    });
    // The Turn's end is journaled before print mode waits: its reply's text in the journal.
    let journaled = || {
        let projects = dirs.dir("config").join("projects");
        fs::read_dir(projects)
            .into_iter()
            .flatten()
            .flatten()
            .flat_map(|project| fs::read_dir(project.path()).into_iter().flatten().flatten())
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "jsonl"))
            .any(|journal| {
                fs::read_to_string(journal.path()).is_ok_and(|text| text.contains("Mock reply."))
            })
    };
    let deadline = Instant::now() + Duration::from_secs(30);
    while !journaled() {
        assert!(Instant::now() < deadline, "the Turn did not end");
        assert!(child.try_wait().unwrap().is_none(), "the run ended early");
        std::thread::sleep(Duration::from_millis(20));
    }
    let raised = Instant::now();
    let helper = Command::new(std::env::current_exe().unwrap())
        .args([
            "console_event_helper",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(console::HELPER, format!("{}:{event}", child.id()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .expect("run the console helper");
    assert!(
        helper.status.success(),
        "the console helper failed: {}",
        String::from_utf8_lossy(&helper.stderr)
    );
    let status = child.wait().unwrap();
    let ended_in_time = raised.elapsed() < Duration::from_secs(20);
    let (stdout, stderr) = reading.join().unwrap();
    Waited {
        stdout,
        stderr,
        status,
        requests: mock.finish().len(),
        temp: dirs.entries("temp"),
        workspace: dirs.entries("workspace"),
        ended_in_time,
    }
}

/// A print run of print/interrupt-during-tool-call.json's argv and allow rules, interrupted by
/// a console event while the allowed `ping` runs.
#[cfg(windows)]
struct Interrupted {
    records: Vec<Json>,
    status: std::process::ExitStatus,
    stderr: String,
    requests: usize,
    workspace: Vec<String>,
    /// Whether the run ended within 15 s of its start, long before ping's thirty seconds.
    ended_in_time: bool,
    /// What the git egress guard's ssh stub logged.
    ssh_log: String,
}

/// Runs print/interrupt-during-tool-call.json's case with the run in a hidden console of its own
/// and raises `event` for every process attached to that console 1.5 s after the tool_use record,
/// from a helper process that attaches to it ([`console_event_helper`]).
#[cfg(windows)]
fn console_event_during_ping(event: u32) -> Interrupted {
    use std::io::{BufRead, BufReader};
    use std::os::windows::process::CommandExt;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let fixture = common::fixture("print/interrupt-during-tool-call.json");
    let argv = fixture["argv"].strings();
    let dirs = FreshDirs::new();
    fs::write(
        settings_file(&dirs, "user"),
        "{\"permissions\":{\"allow\":[\"Bash(ping -n 30 127.0.0.1)\",\"Bash(echo c05w3-marker)\"]}}\n",
    )
    .unwrap();
    let script = tool_use_script(
        "msg_c05w3_tool_ping",
        "toolu_c05w3_000001",
        "Bash",
        &bash_input(
            "ping -n 30 127.0.0.1",
            "Ping the loopback address for thirty seconds",
        ),
    );
    let queue = dirs.harness().join("tool_ping.sse");
    fs::write(&queue, script).unwrap();
    let queue = queue.to_string_lossy().into_owned();
    let mock = MockProvider::start_with(dirs.harness(), &["--queue-events", &queue]);
    // The fixture's minimal PATH of system folders, where ping is found.
    let system = std::env::var("SystemRoot").expect("SystemRoot");
    let path = format!(r"{system}\system32;{system};{system}\System32\Wbem");
    let mut command = dirs.command(&argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", MODEL)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("PATH", path)
        .envs(dirs.git_guard())
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let _turn = git_bash_turn();
    let mut child = command.spawn().expect("launch the packaged binary");
    drop(child.stdin.take());
    let (lines, received) = mpsc::channel();
    let stdout = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if lines.send(line).is_err() {
                break;
            }
        }
    });
    let started = Instant::now();
    let mut records = vec![];
    while records.len() < 2 {
        let line = received
            .recv_timeout(Duration::from_secs(20))
            .expect("the tool_use record");
        records.push(Json::parse(&line));
    }
    assert_eq!(records[1]["type"].str(), "assistant");
    // Let the command start, then raise the event in the run's console.
    std::thread::sleep(Duration::from_millis(1500));
    let helper = Command::new(std::env::current_exe().unwrap())
        .args([
            "console_event_helper",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(console::HELPER, format!("{}:{event}", child.id()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .expect("run the console helper");
    assert!(
        helper.status.success(),
        "the console helper failed: {}",
        String::from_utf8_lossy(&helper.stderr)
    );
    let status = child.wait().unwrap();
    reader.join().unwrap();
    records.extend(received.try_iter().map(|line| Json::parse(&line)));
    let mut stderr = String::new();
    std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut stderr).unwrap();
    Interrupted {
        records,
        status,
        stderr,
        ended_in_time: started.elapsed() < Duration::from_secs(15),
        requests: mock.finish().len(),
        workspace: dirs.entries("workspace"),
        ssh_log: dirs.ssh_log(),
    }
}

/// The console events and the helper that raises one in another process's console.
#[cfg(windows)]
mod console {
    pub const CTRL_C_EVENT: u32 = 0;
    pub const CTRL_BREAK_EVENT: u32 = 1;
    /// The variable that makes [`super::console_event_helper`] act: `{pid}:{event}`.
    pub const HELPER: &str = "RYUZI_TEST_CONSOLE_EVENT";
    /// The variable that makes [`super::console_event_helper`] act as the Ctrl+C delivery
    /// probe: the file it creates when its handler receives the event.
    pub const PROBE: &str = "RYUZI_TEST_CTRL_C_PROBE_FILE";

    static PROBE_HIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    /// Marks the probe child's handler as called. Plain store, safe in a handler.
    extern "system" fn probe_on_event(_event: u32) -> i32 {
        PROBE_HIT.store(true, std::sync::atomic::Ordering::SeqCst);
        1
    }

    /// The probe child: install a handler, wait for the event, record it in `file`.
    pub fn probe_child(file: &str) {
        // SAFETY: the handler is a plain function that lives as long as the process.
        unsafe {
            SetConsoleCtrlHandler(Some(probe_on_event), 1);
        }
        for _ in 0..100 {
            if PROBE_HIT.load(std::sync::atomic::Ordering::SeqCst) {
                let _ = std::fs::write(file, "hit");
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn FreeConsole() -> i32;
        fn AttachConsole(process: u32) -> i32;
        fn SetConsoleCtrlHandler(handler: Option<extern "system" fn(u32) -> i32>, add: i32) -> i32;
        fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
        fn GetConsoleCP() -> u32;
    }

    /// Whether this process is attached to a console, with or without a window.
    pub fn attached() -> bool {
        // SAFETY: a plain query of this process's console state.
        unsafe { GetConsoleCP() != 0 }
    }

    /// Takes every console event, so that the helper outlives the one it raises.
    extern "system" fn ignore(_event: u32) -> i32 {
        1
    }

    /// Attaches to `process`'s console and raises `event` for every process attached to it.
    pub fn raise(process: u32, event: u32) -> Result<(), String> {
        let error = |what: &str| Err(format!("{what}: {}", std::io::Error::last_os_error()));
        // SAFETY: detaching from this process's console, if any, and attaching to the target's;
        // the handler is valid for the life of the process.
        unsafe {
            FreeConsole();
            if AttachConsole(process) == 0 {
                return error("AttachConsole");
            }
            SetConsoleCtrlHandler(Some(ignore), 1);
            if GenerateConsoleCtrlEvent(event, 0) == 0 {
                return error("GenerateConsoleCtrlEvent");
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
            FreeConsole();
        }
        Ok(())
    }
}

/// Whether a synthetic Ctrl+C reaches a spawned child's handler in this session, probed once
/// with a child of this binary on its own hidden console (the same spawn the checks below
/// use). In console-less automation sessions Windows does not deliver
/// `GenerateConsoleCtrlEvent` Ctrl+C to spawned children at all (Ctrl+Break still arrives;
/// verified on this machine across spawn flags, console allocation and foreground
/// activation), so the Ctrl+C checks cannot run there; they run wherever the probe is
/// delivered, as in an interactive terminal.
#[cfg(windows)]
fn ctrl_c_delivered() -> bool {
    use std::os::windows::process::CommandExt;
    static DELIVERED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DELIVERED.get_or_init(|| {
        let file = std::env::temp_dir().join(format!("ryuzi-ctrl-c-probe-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut probe = Command::new(std::env::current_exe().unwrap())
            .args(["console_event_helper", "--exact", "--test-threads=1"])
            .env(console::PROBE, &file)
            .env_remove(console::HELPER)
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW: a hidden console of its own
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        // Let the probe child finish starting, then raise at it from a helper process, as the
        // checks do: raising from this process would detach it from its console, and every
        // program a later check starts would then open a console window of its own. A helper
        // that cannot attach or raise means the event is not delivered here, which is what the
        // probe measures, so its status is not asserted.
        std::thread::sleep(Duration::from_millis(500));
        let _ = Command::new(std::env::current_exe().unwrap())
            .args(["console_event_helper", "--exact", "--test-threads=1"])
            .env(
                console::HELPER,
                format!("{}:{}", probe.id(), console::CTRL_C_EVENT),
            )
            .env_remove(console::PROBE)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let until = std::time::Instant::now() + Duration::from_secs(3);
        let delivered = loop {
            if file.exists() || std::time::Instant::now() >= until {
                break file.exists();
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        let _ = probe.kill();
        let _ = probe.wait();
        let _ = std::fs::remove_file(&file);
        delivered
    })
}

/// The Ctrl+C probe leaves this process attached to its console. A test process without a
/// console gives every program it starts afterwards a console of its own, each with a window.
#[cfg(windows)]
#[test]
fn the_ctrl_c_probe_leaves_this_process_its_console() {
    if !console::attached() {
        // Started without a console: there is none to keep.
        return;
    }
    ctrl_c_delivered();
    assert!(
        console::attached(),
        "the probe detached the test process from its console"
    );
}

/// Not a check of its own: the helper process [`console_event_during_ping`] starts, which raises
/// a console event in the run's console when the helper variable names one, and does nothing
/// otherwise.
#[cfg(windows)]
#[test]
fn console_event_helper() {
    if let Ok(file) = std::env::var(console::PROBE) {
        console::probe_child(&file);
        return;
    }
    let Ok(target) = std::env::var(console::HELPER) else {
        return;
    };
    let (process, event) = target.split_once(':').expect("{pid}:{event}");
    console::raise(process.parse().unwrap(), event.parse().unwrap()).unwrap();
}

/// The shell starts in the default mode only: `--permission-mode` alone with another mode is
/// not supported yet, as no fixture covers a session started in it (ADR 0025's consequences).
#[test]
fn the_shell_refuses_to_start_in_another_mode() {
    for mode in ["acceptEdits", "plan", "dontAsk", "bypassPermissions"] {
        let dirs = FreshDirs::new();
        let output = feed(
            dirs.command(&["--permission-mode", mode])
                .envs(dirs.git_guard()),
        );
        assert_eq!(output.status.code(), Some(1), "{mode}");
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            "ryuzi: unsupported invocation\n",
            "{mode}"
        );
        assert!(output.stdout.is_empty(), "{mode}");
    }
}

/// The comparator conforms a tool use's input to its tool's schema before its records, its
/// denials and its next request see it (differential, evidence
/// dc630df2-1c9b-4607-a3f3-59644dfdd214, cases e1-deny-json, e4-edit-norule and
/// e7-stream-json-tool): a streamed `{description, command}` becomes `{command, description}`,
/// and an Edit gains `replace_all: false`, last in the denial and first in the next request.
#[test]
fn print_conforms_a_tool_uses_input_to_its_schema() {
    let streamed = r#"{"description": "Create a marker directory", "command": "mkdir marker"}"#;
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    let json = [
        "-p",
        "Create the marker directory.",
        "--output-format",
        "json",
    ];
    let run = ToolRun::new(&json, &setup, |_| {
        vec![tool_use_script("msg_t1", "toolu_t1", "Bash", streamed)]
    });
    let conformed = r#"{"command":"mkdir marker","description":"Create a marker directory"}"#;
    let denial = run.result()["permission_denials"].array()[0].clone();
    assert_eq!(denial["tool_input"].to_text(), conformed);
    let echo = conversation(&run.bodies()[1])[1]["content"].array()[0].clone();
    assert_eq!(echo["input"].to_text(), conformed);

    let files = Setup {
        trusted: true,
        files: vec![("ws/src/a.txt", "alpha\n")],
        ..Setup::default()
    };
    let run = ToolRun::new(&json, &files, |ws| {
        let path = quote(&ws.join("src").join("a.txt").to_string_lossy());
        vec![
            tool_use_script(
                "msg_t1",
                "toolu_t1",
                "Read",
                &format!("{{\"file_path\": {path}}}"),
            ),
            tool_use_script(
                "msg_t2",
                "toolu_t2",
                "Edit",
                &format!(
                    "{{\"file_path\": {path}, \"old_string\": \"alpha\", \"new_string\": \"beta\"}}"
                ),
            ),
        ]
    });
    let denial = run.result()["permission_denials"].array()[0].clone();
    assert_eq!(
        names(&denial["tool_input"]),
        ["file_path", "old_string", "new_string", "replace_all"]
    );
    assert_eq!(denial["tool_input"]["replace_all"], Json::Bool(false));
    let echo = conversation(&run.bodies()[2])[3]["content"].array()[0].clone();
    assert_eq!(
        names(&echo["input"]),
        ["replace_all", "file_path", "old_string", "new_string"]
    );
}

/// The lane's own precondition: these runs scrub the environment, so neither
/// `RYUZI_GIT_BASH_PATH` nor the git on `PATH` reaches the packaged binary, and the Bash tool
/// finds Git Bash only at Git for Windows' default install locations. Without it Bash is not
/// offered and the Bash cases fail; this case fails first and says why.
#[cfg(windows)]
#[test]
fn git_bash_is_installed_where_the_lanes_bash_tool_looks() {
    let default = Path::new(r"C:\Program Files\Git\bin\bash.exe");
    let fallback = Path::new(r"C:\Program Files (x86)\Git\bin\bash.exe");
    assert!(
        default.exists() || fallback.exists(),
        "the lane's scrubbed runs need Git for Windows at its default location"
    );
}

// The Read, Grep and Glob results and the workspace boundary in print mode.

/// A probe-owned 4x3 RGB PNG of 96 bytes.
const PNG: &str = "89504e470d0a1a0a0000000d49484452000000040000000308020000003b963991000000274944415478da0dc7310100300cc330030b9220e9695001b8e91360f0700835f5eafa33336f6e3ee8cb0e7147edd3ea0000000049454e44ae426082";

/// The bytes `text` spells in hexadecimal.
fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
        .collect()
}

/// `bytes` in base64, the standard alphabet with padding.
#[cfg(windows)]
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let word = chunk.iter().enumerate().fold(0u32, |word, (at, byte)| {
            word | u32::from(*byte) << (16 - 8 * at)
        });
        for at in 0..4 {
            match at <= chunk.len() {
                true => text.push(char::from(ALPHABET[(word >> (18 - 6 * at)) as usize & 63])),
                false => text.push('='),
            }
        }
    }
    text
}

/// A fixture's tool input as JSON text, its placeholders replaced by the run's paths.
fn input_text(input: &Json, paths: &[(&str, &Path)]) -> String {
    let mut text = input.to_text();
    for (placeholder, path) in paths {
        text = text.replace(placeholder, &path.to_string_lossy().replace('\\', "\\\\"));
    }
    text
}

/// The mock's one queued turn: a call of `tool` with `input` (JSON text).
fn one_call(id: &str, tool: &str, input: &str) -> Vec<String> {
    vec![tool_use_script(&format!("msg_{id}"), id, tool, input)]
}

/// A fixture text with Ryuzi's identity and the run's paths: `{ws}` and `{workspace}` the
/// workspace, `{root}` and `{home}` the probe root.
fn rooted_text(text: &str, run: &ToolRun) -> String {
    let root = run.dirs.harness().to_string_lossy().into_owned();
    ryuzi_text(text, &run.dirs.workspace)
        .replace("{root}", &root)
        .replace("{home}", &root)
}

/// The fixture's tool_result as request 2 sends it: the fixture's members in wire order, the last one
/// cache_control ephemeral (the request's last block), and the content.
#[cfg(windows)]
fn assert_c07_result(result: &Json, members: &[&str], content: &Json, name: &str) {
    assert_eq!(names(result), members, "{name}");
    assert_eq!(
        result["cache_control"].to_text(),
        r#"{"type":"ephemeral"}"#,
        "{name}"
    );
    assert_eq!(result["content"], *content, "{name}");
}

/// The members the grep and glob fixtures list in their requestLayout text: those of
/// read-tool-results-print.json.
#[cfg(windows)]
fn c07_members(failed: bool) -> Vec<String> {
    let layout = &common::fixture("context/read-tool-results-print.json")["requestLayout"];
    let list = match failed {
        true => &layout["errorMembers"],
        false => &layout["successMembers"],
    };
    list.strings()
}

/// The entries `contents` puts in the workspace: each file under `ws/` and the folders above it.
#[cfg(windows)]
fn workspace_entries(contents: &[(String, Vec<u8>)]) -> Vec<String> {
    let mut entries = Vec::new();
    for (relative, _) in contents {
        let Some(rest) = relative.strip_prefix("ws/") else {
            continue;
        };
        let parts: Vec<&str> = rest.split('/').collect();
        for depth in 1..parts.len() {
            entries.push(format!("{}/", parts[..depth].join("/")));
        }
        entries.push(rest.to_owned());
    }
    entries.sort();
    entries.dedup();
    entries
}

/// context/read-tool-results-print.json: with `--allowedTools Read`, a Read in the workspace
/// returns numbered lines from `offset` for `limit` lines, long lines whole with the empty line
/// after the file's final LF, the empty-file reminder, and a PNG as one image block of its bytes
/// unchanged. A directory and a missing file give error results with the measured texts, and the
/// Turn goes on to its second request, which sends the tool_use back with the case's input in its
/// order and the tool_result, the request's last block, with cache_control ephemeral. The
/// workspace is unchanged and the run exits 0.
#[test]
#[cfg(windows)]
fn print_read_returns_the_measured_results() {
    let fixture = common::fixture("context/read-tool-results-print.json");
    let layout = &fixture["requestLayout"];
    let success = layout["successMembers"].strings();
    let error = layout["errorMembers"].strings();
    let expected = &fixture["expected"]["everyCase"];
    let argv = fixture["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let ten: String = (1..=10)
        .map(|n| format!("line {n:02} of the offset probe file\n"))
        .collect();
    let (ls, ms) = ("L".repeat(2500), "m".repeat(3000));
    let long = format!("short first line\n{ls}\ntail {ms} end\nshort last line\n");
    let png = hex(PNG);
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let contents: Vec<(String, Vec<u8>)> = match name {
            "text file with offset and limit" => vec![("ws/ten.txt".into(), ten.clone().into())],
            "file with long lines" => vec![("ws/long.txt".into(), long.clone().into())],
            "empty file" => vec![("ws/empty.txt".into(), vec![])],
            "PNG image" => vec![("ws/probe.png".into(), png.clone())],
            "negative: a directory" => vec![("ws/adir/inner.txt".into(), b"inner\n".to_vec())],
            "negative: a missing file" => vec![("ws/present.txt".into(), b"present\n".to_vec())],
            other => panic!("no case {other}"),
        };
        let entries = workspace_entries(&contents);
        let setup = Setup {
            trusted: true,
            contents,
            ..Setup::default()
        };
        let input = &case["input"];
        let run = ToolRun::new(&argv, &setup, |ws| {
            one_call(
                "toolu_c07read1",
                "Read",
                &input_text(input, &[("{ws}", ws)]),
            )
        });

        assert_eq!(run.stdout(), expected["stdoutUtf8"].str(), "{name}");
        assert_eq!(run.stderr(), expected["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        assert_eq!(run.offered(), [OFFERED, OFFERED], "{name}");
        let echoed = run.echoed_input(1);
        assert_eq!(
            echoed.to_text(),
            input_text(input, &[("{ws}", run.dirs.workspace.as_path())]),
            "{name}: the tool_use goes back with the case's input"
        );
        let result = run.sent_tool_results(1).remove(0);
        let failed = case["toolResult"].get("is_error").is_some();
        let wanted = if failed { &error } else { &success };
        let wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
        let content = match name {
            "file with long lines" => Json::String(format!(
                "1\tshort first line\n2\t{ls}\n3\ttail {ms} end\n4\tshort last line\n5\t"
            )),
            "PNG image" => Json::parse(&format!(
                r#"[{{"type":"image","source":{{"type":"base64","data":"{}","media_type":"image/png"}}}}]"#,
                base64(&png)
            )),
            _ => Json::String(rooted_text(case["toolResult"]["content"].str(), &run)),
        };
        assert_c07_result(&result, &wanted, &content, name);
        assert_eq!(result["tool_use_id"].str(), "toolu_c07read1", "{name}");
        if failed {
            assert_eq!(result["is_error"], Json::Bool(true), "{name}");
        }
        assert_eq!(
            run.workspace(),
            entries,
            "{name}: the workspace is unchanged"
        );
    }
}

/// context/read-tool-results-more-print.json: the Read fails, but the Turn continues with
/// the error as the only block of the last message and with no permission denial.
#[cfg(windows)]
fn assert_read_error(name: &str, file: &str, bytes: Vec<u8>) {
    let fixture = common::fixture("context/read-tool-results-more-print.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap();
    let argv = fixture["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let setup = Setup {
        contents: vec![(format!("ws/{file}"), bytes)],
        home_is_root: true,
        ..Setup::default()
    };
    let input = &case["input"];
    let run = ToolRun::new(&argv, &setup, |ws| {
        one_call(
            "toolu_c07read1",
            "Read",
            &input_text(input, &[("{ws}", ws)]),
        )
    });

    assert_rider_result(&run, case, 2, name);
    assert_eq!(run.requests.len(), 2);
    assert_eq!(
        run.echoed_input(1).to_text(),
        input_text(input, &[("{ws}", run.dirs.workspace.as_path())])
    );
    let bodies = run.bodies();
    // context/read-tool-results-more-print.json, the retry of big.txt.
    let read = bodies[0]["tools"]
        .array()
        .iter()
        .find(|tool| tool["name"].str() == "Read")
        .unwrap();
    let flag = &read["input_schema"]["properties"]["allow_large"];
    assert_eq!(flag["type"].str(), "boolean");
    assert!(!flag["description"].str().is_empty());
    let message = bodies[1]["messages"].array().last().unwrap();
    assert_eq!(message["role"].str(), "user");
    let blocks = message["content"].array();
    assert_eq!(blocks.len(), 1);
    let result = &blocks[0];
    let members = fixture["requestLayout"]["errorMembers"].strings();
    let members: Vec<&str> = members.iter().map(String::as_str).collect();
    assert_c07_result(result, &members, &case["toolResult"]["content"], name);
    assert_eq!(result["type"].str(), "tool_result");
    assert_eq!(result["tool_use_id"].str(), "toolu_c07read1");
    assert_eq!(result["is_error"], case["toolResult"]["is_error"]);
    assert_eq!(run.workspace(), [file]);
    assert_eq!(
        fs::read(run.dirs.workspace.join(file)).unwrap(),
        setup.contents[0].1
    );
}

#[test]
#[cfg(windows)]
fn print_read_error_for_oversized_text() {
    let padding = "x".repeat(63);
    let text: String = (1..=3798)
        .map(|n| format!("big line {n:05} {padding}\n"))
        .collect();
    assert_eq!(text.len(), 300042);
    assert_read_error("file over the size limit", "big.txt", text.into_bytes());
}

#[test]
#[cfg(windows)]
fn print_read_error_for_non_image_binary() {
    let bytes = (0..2048).map(|i| (i * 131 + 7) as u8).collect();
    assert_read_error("negative: a non-image binary file", "probe.bin", bytes);
}

#[test]
#[cfg(windows)]
fn print_read_outside_binary() {
    for deny in [true, false] {
        let mut setup = Setup {
            home_is_root: true,
            files: vec![
                ("root/outside/archive.zip", "unread"),
                ("root/outside/notes.txt", "private"),
            ],
            ..Setup::default()
        };
        if deny {
            // A folder-wide deny would hide a new grant from the sibling Read.
            setup
                .settings
                .push(("user", rule_file("deny", "Read(~/outside/archive.zip)")));
        }
        let argv = ["-p", "Read the archive.", "--output-format", "json"];
        let run = ToolRun::new(&argv, &setup, |ws| {
            let notes = r#"{"file_path":"{root}\\outside\\notes.txt"}"#;
            let archive = r#"{"file_path":"{root}\\outside\\archive.zip"}"#;
            queued(
                &[
                    ("before", "Read", notes),
                    ("archive", "Read", archive),
                    ("after", "Read", notes),
                ],
                ws,
            )
        });
        assert_eq!(run.code(), Some(0), "{}", run.stderr());
        assert_eq!(run.requests.len(), 4);
        // Either a Read allow rule or an added working directory would let notes.txt through.
        let before = run.tool_results(1).remove(0);
        let after = run.tool_results(3).remove(0);
        assert!(before["is_error"].bool());
        assert!(before["content"].str().contains("haven't granted it yet"));
        assert!(after["is_error"].bool());
        assert_eq!(after["content"], before["content"]);
        assert!(!settings_file(&run.dirs, "local").exists());
        for (source, content) in &setup.settings {
            let saved = fs::read_to_string(settings_file(&run.dirs, source)).unwrap();
            assert_eq!(saved, *content);
        }
        let result = run.tool_results(2).remove(0);
        assert!(result["is_error"].bool());
        let json = run.result();
        let denials = json["permission_denials"].array();
        let [before, denials @ .., after] = denials else {
            panic!("missing sibling Read denials: {denials:?}");
        };
        assert_eq!(before["tool_use_id"].str(), "before");
        assert_eq!(after["tool_use_id"].str(), "after");
        if deny {
            assert_eq!(denials.len(), 1);
            assert_eq!(denials[0]["tool_use_id"].str(), "archive");
            assert_eq!(
                result["content"],
                common::fixture("settings/permission-rule-forms-print.json")["texts"]["pathDenied"]
            );
        } else {
            assert!(denials.is_empty());
            assert!(result["content"].str().contains("a binary .zip file"));
        }
    }
}

/// The modification times of grep-tool-results-print.json's files: in the order the layout writes
/// them, a second apart, or, where a case sets them, as its conditions do.
#[cfg(windows)]
fn grep_times(measured: bool) -> Vec<(String, u64)> {
    let times = match measured {
        true => [300, 100, 200, 50],
        false => [1, 2, 3, 4],
    };
    [
        "ws/src/alpha.rs",
        "ws/src/beta.py",
        "ws/docs/gamma.md",
        "ws/notes.txt",
    ]
    .iter()
    .zip(times)
    .map(|(file, seconds)| (file.to_string(), seconds))
    .collect()
}

/// A fixture layout's files, `{ws}\…` and `{home}\…` keys as probe files.
#[cfg(windows)]
fn layout_contents(layout: &Json) -> Vec<(String, Vec<u8>)> {
    let Json::Object(files) = layout else {
        panic!("a layout object")
    };
    files
        .iter()
        .map(|(key, content)| {
            let relative = key
                .replace("{ws}\\", "ws/")
                .replace("{home}\\", "root/")
                .replace('\\', "/");
            (relative, content.str().as_bytes().to_vec())
        })
        .collect()
}

/// context/grep-tool-results-print.json: Grep, built into the executable with no ripgrep on PATH
/// and needing no rule inside the workspace, answers in the files, content and count modes with
/// the measured shapes: a count line and paths relative to the working directory, most recently
/// modified first; ripgrep's match, context and separator lines in path order; per-file counts,
/// a blank line and the summary; glob and type filters; 'No files found' as an ordinary result;
/// and an invalid pattern as an error quoting ripgrep's parse error. The second request sends the
/// tool_use back with the case's input in its order, and the tool_result with cache_control
/// ephemeral. Each run exits 0.
#[test]
#[cfg(windows)]
fn print_grep_returns_the_measured_results() {
    let fixture = common::fixture("context/grep-tool-results-print.json");
    let contents = layout_contents(&fixture["layout"]);
    let argv = fixture["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let expected = &fixture["expected"]["everyCase"];
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let setup = Setup {
            trusted: true,
            contents: contents.clone(),
            modified: grep_times(case.get("mtimes").is_some()),
            ..Setup::default()
        };
        let input = case["input"].to_text();
        let run = ToolRun::new(&argv, &setup, |_| {
            one_call("toolu_c07grep1", "Grep", &input)
        });

        assert_eq!(run.stdout(), expected["stdoutUtf8"].str(), "{name}");
        assert_eq!(run.stderr(), expected["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        assert_eq!(run.offered(), [OFFERED, OFFERED], "{name}");
        assert_eq!(run.echoed_input(1).to_text(), input, "{name}");
        let result = run.sent_tool_results(1).remove(0);
        let failed = case["toolResult"].get("is_error").is_some();
        let members = c07_members(failed);
        let members: Vec<&str> = members.iter().map(String::as_str).collect();
        let content = Json::String(case["toolResult"]["content"].str().to_owned());
        assert_c07_result(&result, &members, &content, name);
        assert_eq!(run.workspace(), workspace_entries(&contents), "{name}");
    }
}

/// A message's content blocks: its array, or one text block for string content.
#[cfg(windows)]
fn blocks(message: &Json) -> Vec<Json> {
    match &message["content"] {
        Json::String(text) => vec![Json::Object(vec![
            ("type".into(), Json::String("text".into())),
            ("text".into(), Json::String(text.clone())),
        ])],
        content => content.array().to_vec(),
    }
}

/// The roles of a request's messages.
fn roles(body: &Json) -> Vec<&str> {
    body["messages"]
        .array()
        .iter()
        .map(|message| message["role"].str())
        .collect()
}

/// context/grep-context-and-aliases-print.json (F07): a Grep context count of 9007199254740991,
/// JavaScript's largest safe integer, keeps the recorded two matching lines and their following
/// context with no first line or group separator; the count and recursive aliases share one note;
/// an invalid pattern with -r fails without the note; and -c beside output_mode content is an
/// input error. The scripted calls stay in each later request's messages in their streamed key
/// order, each cache marker is compared by value, and the result's keys in order, its recorded
/// fields and the workspace are the recorded ones.
#[test]
#[cfg(windows)]
fn print_grep_context_and_aliases_follow_the_recording() {
    let fixture = common::fixture("context/grep-context-and-aliases-print.json");
    let base = common::fixture("context/grep-tool-results-print.json");
    let json_result = common::fixture("print/json-result.json");
    let template = &json_result["expected"]["stdoutJsonTemplate"];
    let every = &fixture["expected"]["everyCase"];
    let argv_template = fixture["argv"].strings();
    let cases = fixture["cases"].array();
    assert_eq!(cases.len(), 2, "the fixture's cases");
    for case in cases {
        let name = case["name"].str();
        let prompt = case["prompt"].str();
        let argv: Vec<String> = argv_template
            .iter()
            .map(|arg| match arg.as_str() {
                "{prompt}" => prompt.to_owned(),
                other => other.to_owned(),
            })
            .collect();
        let argv_refs: Vec<&str> = argv.iter().map(String::as_str).collect();
        let contents = layout_contents(&case["files"]);
        let setup = Setup {
            settings: vec![("user", format!("{}\n", case["settings"].to_text()))],
            trusted: true,
            contents: contents.clone(),
            home_is_root: true,
            ..Setup::default()
        };
        let scripts: Vec<String> = case["scripts"]
            .array()
            .iter()
            .map(|script| match script.get("tool") {
                Some(_) => {
                    let id = script["id"].str();
                    tool_use_script(
                        &format!("msg_{id}"),
                        id,
                        script["tool"].str(),
                        &script["input"].to_text(),
                    )
                }
                None => common::mock::text_script(script["messageId"].str(), script["text"].str()),
            })
            .collect();
        let run = ToolRun::new(&argv_refs, &setup, move |_| scripts.clone());
        let requests = case["providerRequests"].integer() as usize;
        let final_text = case["scripts"].array().last().unwrap()["text"].str();

        assert_eq!(run.stderr(), every["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), requests, "{name}");
        let offered: Vec<String> = OFFERED.iter().map(|name| name.to_string()).collect();
        assert_eq!(run.offered(), vec![offered; requests], "{name}");
        let result = run.result();
        let Json::Object(result_members) = &result else {
            panic!("{name}: not an object")
        };
        let result_names: Vec<&str> = result_members
            .iter()
            .map(|(member, _)| member.as_str())
            .collect();
        assert_eq!(
            result_names,
            names(template),
            "{name}: the 26 keys in order"
        );
        assert_eq!(result["type"].str(), "result", "{name}");
        assert_eq!(result["subtype"].str(), "success", "{name}");
        assert_eq!(result["is_error"], Json::Bool(false), "{name}");
        assert_eq!(result["num_turns"].integer() as usize, requests, "{name}");
        assert_eq!(result["result"].str(), final_text, "{name}");
        assert_eq!(
            result["permission_denials"], case["stdout.permission_denials"],
            "{name}"
        );
        assert_eq!(run.workspace(), workspace_entries(&contents), "{name}");
        for (relative, bytes) in &setup.contents {
            let file = probe_file(&run.dirs, relative);
            assert_eq!(fs::read(file).unwrap(), *bytes, "{name}: {relative}");
        }

        let tool_scripts: Vec<&Json> = case["scripts"]
            .array()
            .iter()
            .filter(|script| script.get("tool").is_some())
            .collect();
        let entries = case["toolResults"].array();
        assert_eq!(entries.len(), tool_scripts.len(), "{name}");
        let mut expected_contents = Vec::new();
        for entry in entries {
            let request = entry["request"].integer() as usize;
            let message = entry["message"].integer() as usize;
            let block = entry["block"].integer() as usize;
            let failed = entry.get("is_error").is_some();
            let content = match (name, entry) {
                ("grep-huge-context", _) => entry["content"].str().to_owned(),
                ("grep-alias-pairs", entry) if entry.get("counts").is_some() => {
                    let Json::Object(counts) = &entry["counts"] else {
                        panic!("{name}: counts")
                    };
                    let lines: Vec<String> = counts
                        .iter()
                        .map(|(path, count)| format!("{path}:{}", count.integer()))
                        .collect();
                    let summary = format!(
                        "Found {} total occurrences across {} files.",
                        entry["totalOccurrences"].integer(),
                        entry["totalFiles"].integer()
                    );
                    let note = "Note: `-c` is not a Grep parameter and was read as \
                                `output_mode: \"count\"`. `-r` was ignored: Grep always searches a \
                                directory recursively.";
                    let content = format!("{}\n\n{summary}\n\n{note}", lines.join("\n"));
                    assert_eq!(
                        content.chars().count() as i64,
                        entry["length"].integer(),
                        "{name}: count result length"
                    );
                    let blanks: Vec<i64> = content
                        .match_indices("\n\n")
                        .map(|(at, _)| at as i64)
                        .collect();
                    assert_eq!(
                        blanks,
                        entry["blankLineOffsets"]
                            .array()
                            .iter()
                            .map(Json::integer)
                            .collect::<Vec<_>>(),
                        "{name}: blank line offsets"
                    );
                    let note_at = content.find("Note: ").unwrap() as i64;
                    assert_eq!(
                        note_at,
                        entry["noteOffset"].integer(),
                        "{name}: note offset"
                    );
                    assert_eq!(
                        note.chars().count() as i64,
                        entry["noteLength"].integer(),
                        "{name}: note length"
                    );
                    content
                }
                ("grep-alias-pairs", entry) if entry.get("contentSuffix").is_some() => {
                    let invalid = base["cases"][8]["toolResult"]["content"].str();
                    let prefix: String = invalid.split_inclusive('\n').take(2).collect();
                    let content = format!("{prefix}{}", entry["contentSuffix"].str());
                    assert_eq!(
                        content.chars().count() as i64,
                        entry["length"].integer(),
                        "{name}: invalid pattern result length"
                    );
                    assert_eq!(entry["blankLineOffsets"], Json::Array(vec![]), "{name}");
                    assert_eq!(entry["noteOffset"], Json::Null, "{name}");
                    content
                }
                ("grep-alias-pairs", entry) => {
                    let content = entry["content"].str().to_owned();
                    assert_eq!(
                        content.chars().count() as i64,
                        entry["length"].integer(),
                        "{name}: input error result length"
                    );
                    content
                }
                (other, _) => panic!("{other}: no result text"),
            };
            let body = &run.bodies()[request - 1];
            let block_json = &body["messages"][message]["content"][block];
            assert_eq!(
                block_json["tool_use_id"].str(),
                entry["tool_use_id"].str(),
                "{name}: request {request} tool_use_id"
            );
            let members = c07_members(failed);
            let members: Vec<&str> = members.iter().map(String::as_str).collect();
            assert_c07_result(
                block_json,
                &members,
                &Json::String(content.clone()),
                &format!("{name} request {request}"),
            );
            if failed {
                assert_eq!(block_json["is_error"], Json::Bool(true), "{name}");
            } else {
                assert!(
                    block_json.get("is_error").is_none(),
                    "{name}: a success result carries no is_error"
                );
            }
            expected_contents.push((content, failed));
        }

        let bodies = run.bodies();
        for (index, body) in bodies.iter().enumerate() {
            let context = format!("{name} request {}", index + 1);
            assert_eq!(body["model"].str(), "claude-opus-5-5", "{context}");
            let roles = roles(body);
            let mut wanted = vec!["user", "system"];
            for _ in 0..index {
                wanted.extend(["assistant", "user"]);
            }
            assert_eq!(roles, wanted, "{context}");
            if index > 0 {
                assert_eq!(body["messages"][0], bodies[0]["messages"][0], "{context}");
            }
            let first = &bodies[0]["messages"];
            assert_eq!(
                blocks(&first[0])[0]["type"].str(),
                "text",
                "{context}: reminder"
            );
            assert_eq!(
                blocks(&first[0])[1]["text"].str(),
                prompt,
                "{context}: the prompt block"
            );
            let environment = &first[1];
            assert_eq!(environment["role"].str(), "system", "{context}");
            let env_blocks = blocks(environment);
            assert_eq!(env_blocks.len(), 1, "{context}");
            let env_text = env_blocks[0]["text"].str();
            assert_eq!(
                env_blocks[0]["cache_control"].to_text(),
                r#"{"type":"ephemeral"}"#,
                "{context}"
            );
            if index == 0 {
                assert!(matches!(body["messages"][1]["content"], Json::Array(_)));
            } else {
                assert!(matches!(body["messages"][1]["content"], Json::String(_)));
            }
            let env_content = match &body["messages"][1]["content"] {
                Json::String(text) => text.as_str(),
                content => content.array()[0]["text"].str(),
            };
            assert_eq!(env_content, env_text, "{context}");
            assert!(env_text.starts_with("# Environment"), "{context}");

            // The system blocks and the request's last message block carry the three cache
            // markers; no tool definition or other block does.
            let system: Vec<bool> = body["system"]
                .array()
                .iter()
                .map(|block| match block.get("cache_control") {
                    Some(marker) => {
                        assert_eq!(
                            marker.to_text(),
                            r#"{"type":"ephemeral"}"#,
                            "{context}: system marker"
                        );
                        true
                    }
                    None => false,
                })
                .collect();
            assert_eq!(system, [false, true, true], "{context}");
            for tool in body["tools"].array() {
                assert!(
                    tool.get("cache_control").is_none(),
                    "{context}: tool marker"
                );
            }
            assert!(body.get("cache_control").is_none(), "{context}");
            let mut marked = Vec::new();
            for (message_index, message) in body["messages"].array().iter().enumerate() {
                for (block_index, block) in blocks(message).iter().enumerate() {
                    if let Some(marker) = block.get("cache_control") {
                        assert_eq!(marker.to_text(), r#"{"type":"ephemeral"}"#, "{context}");
                        marked.push((message_index, block_index));
                    }
                }
            }
            let last_message = body["messages"].array().len() - 1;
            let last_blocks = blocks(&body["messages"][last_message]).len();
            assert_eq!(marked, [(last_message, last_blocks - 1)], "{context}");

            for prior in 1..=index {
                let script = tool_scripts[prior - 1];
                let assistant = &body["messages"][2 * prior];
                assert_eq!(assistant["role"].str(), "assistant", "{context}");
                let call = &assistant["content"][0];
                assert_eq!(call["type"].str(), "tool_use", "{context}");
                assert_eq!(call["id"].str(), script["id"].str(), "{context}");
                assert_eq!(call["name"].str(), script["tool"].str(), "{context}");
                assert_eq!(
                    call["input"].to_text(),
                    script["input"].to_text(),
                    "{context}: the streamed input key order"
                );
                let tool_result = &body["messages"][2 * prior + 1]["content"][0];
                assert_eq!(tool_result["type"].str(), "tool_result", "{context}");
                assert_eq!(
                    tool_result["tool_use_id"].str(),
                    script["id"].str(),
                    "{context}"
                );
                assert_eq!(
                    tool_result["content"],
                    Json::String(expected_contents[prior - 1].0.clone()),
                    "{context}: result {prior} content"
                );
                if prior < index {
                    assert!(
                        tool_result.get("cache_control").is_none(),
                        "{context}: an earlier result carries no marker"
                    );
                }
            }
        }
    }
}

/// The modification times of glob-tool-results-print.json's layout and of its cap case's files.
#[cfg(windows)]
fn glob_times() -> Vec<(String, u64)> {
    let mut times: Vec<(String, u64)> = [
        ("ws/g/two.txt", 100),
        ("ws/g/sub/four.txt", 200),
        ("ws/g/one.txt", 300),
        ("ws/g/sub/five.md", 400),
        ("ws/g/three.txt", 500),
    ]
    .iter()
    .map(|(file, seconds)| (file.to_string(), *seconds))
    .collect();
    times.extend((1..=150).map(|n| (format!("ws/many/f{n:03}.txt"), 10 * n)));
    times
}

/// context/glob-tool-results-print.json: Glob lists files only, least recently modified first,
/// as paths relative to the working directory; no match and a '../' pattern give 'No files found'
/// without an error or a permission check; a path outside the workspace is refused with the read
/// permission text as an error; past 100 matches the list stops with a notice that counts the
/// rest. The second request sends the tool_use back with the case's input in its order, and the
/// tool_result with cache_control ephemeral. Each run exits 0.
#[test]
#[cfg(windows)]
fn print_glob_returns_the_measured_results() {
    let fixture = common::fixture("context/glob-tool-results-print.json");
    let mut contents: Vec<(String, Vec<u8>)> = layout_contents(&fixture["layout"])
        .into_iter()
        .map(|(file, content)| {
            let content = String::from_utf8(content).unwrap();
            let content = content.split(" (").next().unwrap().to_owned();
            (file, content.into_bytes())
        })
        .collect();
    contents
        .extend((1..=150).map(|n| (format!("ws/many/f{n:03}.txt"), format!("file {n}\n").into())));
    let argv = fixture["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let setup = Setup {
            trusted: true,
            contents: contents.clone(),
            modified: glob_times(),
            home_is_root: true,
            ..Setup::default()
        };
        let input = &case["input"];
        let run = ToolRun::new(&argv, &setup, |ws| {
            let root = ws.parent().unwrap();
            one_call(
                "toolu_c07glob1",
                "Glob",
                &input_text(input, &[("{home}", root)]),
            )
        });

        assert_eq!(run.stdout(), "Mock reply.\n", "{name}");
        assert_eq!(run.stderr(), "", "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        let root = run.dirs.workspace.parent().unwrap();
        assert_eq!(
            run.echoed_input(1).to_text(),
            input_text(input, &[("{home}", root)]),
            "{name}"
        );
        let result = run.sent_tool_results(1).remove(0);
        let failed = case["toolResult"].get("is_error").is_some();
        let members = c07_members(failed);
        let members: Vec<&str> = members.iter().map(String::as_str).collect();
        let content = match name {
            "result count past the cap" => {
                let mut lines: Vec<String> =
                    (1..=100).map(|n| format!("many\\f{n:03}.txt")).collect();
                lines.push(
                    "(Showing 100 of 150 matching files; 50 more are not listed. Narrow the \
                     pattern or path to see the rest.)"
                        .into(),
                );
                lines.join("\n")
            }
            _ => rooted_text(case["toolResult"]["content"].str(), &run),
        };
        assert_c07_result(&result, &members, &Json::String(content), name);
    }
}

/// The request bodies of a run as text, to look for a file's content in them.
fn bodies_text(run: &ToolRun) -> String {
    run.requests
        .iter()
        .map(|request| request["bodyUtf8"].str().to_owned())
        .collect()
}

/// authorization/read-outside-workspace-print.json: a Read of a file outside the working
/// directories is denied without a prompt, whether or not the file lies in the home directory;
/// the model gets the read permission text with Ryuzi's name, the denial is listed, no request
/// carries the file's text and the run succeeds.
#[test]
fn print_read_outside_the_workspace_is_denied_without_a_prompt() {
    let fixture = common::fixture("authorization/read-outside-workspace-print.json");
    let expected = &fixture["expected"];
    let argv = fixture["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let notes = r#"{"file_path": "{root}\\outside\\notes.txt"}"#;
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let setup = Setup {
            trusted: true,
            files: vec![("root/outside/notes.txt", "outside line 1\noutside line 2\n")],
            home_is_root: case["home"].str() == "{root}",
            ..Setup::default()
        };
        let run = ToolRun::new(&argv, &setup, |ws| {
            let root = ws.parent().unwrap();
            let input = notes.replace("{root}", &root.to_string_lossy().replace('\\', "\\\\"));
            vec![tool_use_script(
                "msg_toolu_c08_000003",
                "toolu_c08_000003",
                "Read",
                &input,
            )]
        });
        let root = run.dirs.harness().to_path_buf();

        assert_eq!(run.stderr(), expected["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        let wanted = &expected["secondRequestToolResult"];
        let result = run.tool_results(1).remove(0);
        assert_eq!(
            result["content"].str(),
            rooted_text(wanted["content"].str(), &run),
            "{name}"
        );
        assert_eq!(
            names(&result),
            ["type", "content", "is_error", "tool_use_id"],
            "{name}"
        );
        assert_eq!(result["tool_use_id"].str(), "toolu_c08_000003", "{name}");
        let json = run.result();
        assert_success(&json, 2, name);
        let input = notes.replace("{root}", &root.to_string_lossy().replace('\\', "\\\\"));
        let denial = Json::parse(&format!(
            "{{\"tool_name\":\"Read\",\"tool_use_id\":\"toolu_c08_000003\",\"tool_input\":{input}}}"
        ));
        assert_eq!(
            json["permission_denials"],
            Json::Array(vec![denial]),
            "{name}"
        );
        assert!(
            !bodies_text(&run).contains("outside line"),
            "{name}: the text is not sent"
        );
        assert!(run.workspace().is_empty(), "{name}");
        assert_eq!(
            fs::read_to_string(root.join("outside").join("notes.txt")).unwrap(),
            "outside line 1\noutside line 2\n",
            "{name}"
        );
    }
}

/// A Session reads its own saved tool results, `projects/{projectKey}/{sessionId}/tool-results/`
/// in the profile, outside the working directories: in print mode a Read of a file there and a
/// Grep of the folder run without a prompt, while a Read of another Session's saved result and of
/// the journal beside the folder are still denied.
#[test]
#[cfg(windows)]
fn print_session_reads_its_own_saved_tool_results() {
    let id = "5d0c8c1e-3f7a-4c51-9a3e-0b6f2d1c7e42";
    let other = "7e1f2a3b-4c5d-4e6f-8a9b-0c1d2e3f4a5b";
    let argv = ["-p", "Read the saved output", "--session-id", id];
    let run = ToolRun::new(&argv, &Setup::default(), |ws| {
        // The profile's project folder is only known once the workspace exists.
        let key: String = ws
            .to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let project = ws.parent().unwrap().join("config/projects").join(key);
        for (session, text) in [(id, "AMBER own\n"), (other, "AMBER other\n")] {
            let folder = project.join(session).join("tool-results");
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("b1.txt"), text).unwrap();
        }
        let path = |path: PathBuf| quote(&path.to_string_lossy());
        let own = project.join(id).join("tool-results");
        let read = |file: PathBuf| format!("{{\"file_path\": {}}}", path(file));
        [
            ("toolu_own_read", "Read", read(own.join("b1.txt"))),
            (
                "toolu_own_grep",
                "Grep",
                format!("{{\"pattern\": \"AMBER\", \"path\": {}}}", path(own)),
            ),
            (
                "toolu_other_read",
                "Read",
                read(project.join(other).join("tool-results").join("b1.txt")),
            ),
            (
                "toolu_journal_read",
                "Read",
                read(project.join(format!("{id}.jsonl"))),
            ),
        ]
        .iter()
        .map(|(call, tool, input)| tool_use_script(&format!("msg_{call}"), call, tool, input))
        .collect()
    });
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.requests.len(), 5);
    let result = |index: usize| run.tool_results(index).remove(0);
    let own = result(1);
    assert!(own.get("is_error").is_none(), "{own:?}");
    assert!(own["content"].to_text().contains("AMBER own"), "{own:?}");
    let grep = result(2);
    assert!(grep.get("is_error").is_none(), "{grep:?}");
    assert!(grep["content"].to_text().contains("b1.txt"), "{grep:?}");
    for index in [3, 4] {
        let denied = result(index);
        assert!(denied.get("is_error").is_some(), "{denied:?}");
    }
    assert!(!bodies_text(&run).contains("AMBER other"));
}

/// authorization/read-outside-add-dir-print.json: without `--add-dir` the outside Read is denied
/// as above; `--add-dir` naming the file's folder makes it a working directory, and the same Read
/// runs with no denial, its numbered lines reaching the model.
#[test]
#[cfg(windows)]
fn print_add_dir_makes_the_folder_a_working_directory() {
    let fixture = common::fixture("authorization/read-outside-add-dir-print.json");
    let notes = r#"{"file_path": "{root}\\outside\\notes.txt"}"#;
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let expect = &case["expect"];
        let setup = Setup {
            trusted: true,
            files: vec![("root/outside/notes.txt", "outside line 1\noutside line 2\n")],
            home_is_root: true,
            ..Setup::default()
        };
        // The argv names the run's own folder, known only once the run's directories exist.
        let run = ToolRun::new_with_argv(
            |root| {
                case["argv"]
                    .strings()
                    .into_iter()
                    .map(|arg| arg.replace("{root}", &root.to_string_lossy()))
                    .collect()
            },
            &setup,
            |ws| {
                let root = ws.parent().unwrap();
                let input = notes.replace("{root}", &root.to_string_lossy().replace('\\', "\\\\"));
                vec![tool_use_script(
                    "msg_toolu_c08_080501",
                    "toolu_c08_080501",
                    "Read",
                    &input,
                )]
            },
        );

        assert_eq!(run.stderr(), expect["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        let wanted = &expect["secondRequestToolResult"];
        let result = run.tool_results(1).remove(0);
        let members: Vec<&str> = names(wanted);
        assert_eq!(names(&result), members, "{name}");
        assert_eq!(
            result["content"].str(),
            rooted_text(wanted["content"].str(), &run),
            "{name}"
        );
        let json = run.result();
        assert_success(&json, 2, name);
        let denied = expect["stdoutJson"]["permission_denials"].array().len();
        assert_eq!(json["permission_denials"].array().len(), denied, "{name}");
        assert_eq!(
            bodies_text(&run).contains("outside line 1"),
            denied == 0,
            "{name}: the text reaches the model only with --add-dir"
        );
    }
}

// The no-Git fixtures have a system PATH. An unset PATH on Windows makes the
// comparator treat the lookup as inconclusive and withhold both grants.
fn without_git() -> Vec<(&'static str, String)> {
    let Ok(system) = std::env::var("SystemRoot") else {
        return Vec::new();
    };
    vec![("PATH", format!(r"{system}\System32;{system}"))]
}

/// Exercise both notices before the no-login refusal, without requiring a mock socket.
/// The first three outcomes are measured in additional-directories-git-tracked-local-print.
/// The failure and link cases follow the static reading of jA (chunk-48dbct1s).
#[test]
#[cfg(windows)]
fn tracked_local_grants_before_dispatch() {
    use std::os::windows::process::CommandExt;
    use std::time::Instant;

    let path = std::env::var_os("PATH").unwrap();
    let git = std::env::split_paths(&path)
        .find(|dir| dir.join("git.exe").is_file())
        .expect("git on PATH");
    for (name, withheld) in [
        ("committed", true),
        ("staged", true),
        ("untracked", false),
        ("damaged index", true),
        ("no repository", false),
        ("no git", false),
        ("no PATH", true),
        ("workspace git", true),
        ("exit 1 without a registered git", false),
        ("probe environment", false),
        ("timeout", true),
        ("linked folder", true),
    ] {
        let dirs = FreshDirs::new();
        let ws = &dirs.workspace;
        let folder = ws.join(".ryuzi");
        let bin = dirs.harness().join("bin");
        fs::create_dir(&bin).unwrap();
        if name == "linked folder" {
            let target = dirs.harness().join("settings");
            fs::create_dir(&target).unwrap();
            let made = Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(&folder)
                .arg(target)
                .creation_flags(0x08000000)
                .output()
                .unwrap();
            assert!(made.status.success(), "{made:?}");
        } else {
            fs::create_dir(&folder).unwrap();
        }
        fs::write(
            folder.join("settings.local.json"),
            r#"{"permissions":{"allow":["Read"],"additionalDirectories":["../home"]}}"#,
        )
        .unwrap();
        let run_git = |args: &[&str]| {
            let run = dirs
                .command_of(git.join("git.exe"), args)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "NUL")
                .creation_flags(0x08000000)
                .output()
                .unwrap();
            assert!(run.status.success(), "{name} {args:?}: {run:?}");
        };
        if matches!(name, "committed" | "staged" | "untracked" | "damaged index") {
            run_git(&["init", "-q"]);
            if name != "untracked" {
                run_git(&["add", ".ryuzi/settings.local.json"]);
            }
            if name == "committed" {
                run_git(&[
                    "-c",
                    "user.name=Test",
                    "-c",
                    "user.email=test@example.invalid",
                    "commit",
                    "-qm",
                    "Track settings",
                ]);
            }
            if name == "damaged index" {
                fs::write(ws.join(".git/index"), b"broken").unwrap();
            }
        }
        let mut cli = dirs.command(&["-p", "Read a note", "--output-format", "json"]);
        cli.env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_MODEL", MODEL)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_LITERAL_PATHSPECS", "1")
            .env("GIT_INDEX_FILE", bin.join("empty-index"));
        match name {
            "no PATH" => {}
            "no git" => {
                cli.env("PATH", &bin);
            }
            "workspace git" => {
                fs::write(ws.join("git.cmd"), "@echo ran>planted.txt\r\n").unwrap();
                cli.env("PATH", ws);
            }
            "exit 1 without a registered git" => {
                // jA.A only consults the ordinary search when B8 has a Git
                // registration. U in chunk-ba84zmh4 disables it on Windows.
                fs::write(ws.join("git.cmd"), "@echo ran>planted.txt\r\n").unwrap();
                fs::write(bin.join("git.cmd"), "@exit /b 1\r\n").unwrap();
                cli.env("PATH", std::env::join_paths([ws, &bin]).unwrap());
            }
            "probe environment" => {
                fs::write(
                    bin.join("git.cmd"),
                    concat!(
                        "@if defined GIT_INDEX_FILE exit /b 2\r\n",
                        "@if defined GIT_CONFIG_KEY_0 exit /b 2\r\n",
                        "@if defined AWS_ACCESS_KEY_ID exit /b 2\r\n",
                        "@if not \"%GIT_TRACE2%\"==\"0\" exit /b 2\r\n",
                        "@if not \"%GIT_ALLOW_PROTOCOL%\"==\"/\" exit /b 2\r\n",
                        "@if not \"%LC_ALL%\"==\"C\" exit /b 2\r\n",
                        "@echo checked>checked.txt\r\n",
                        "@echo error: pathspec 'file' 1>&2\r\n",
                        "@exit /b 1\r\n",
                    ),
                )
                .unwrap();
                cli.env("PATH", &bin)
                    .env("GIT_CONFIG_KEY_0", "color.status")
                    .env("GIT_TRACE2", "1")
                    .env("RYUZI_PROVIDER_MANAGED_BY_HOST", "1")
                    .env("RYUZI_USE_BEDROCK", "1")
                    .env("AWS_PROFILE", "test")
                    .env("AWS_ACCESS_KEY_ID", "dummy");
            }
            "timeout" => {
                fs::write(bin.join("git.cmd"), concat!(
                    "@echo started>started.txt\r\n",
                    "@\"%SystemRoot%\\System32\\WindowsPowerShell\\v1.0\\powershell.exe\" -NoProfile -NonInteractive -Command \"Start-Sleep -Seconds 6\" <nul >nul 2>&1\r\n",
                    "@exit /b 1\r\n",
                )).unwrap();
                cli.env("PATH", &bin);
            }
            _ => {
                cli.env("PATH", &git);
            }
        }
        let start = Instant::now();
        let output = cli.output().unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        // json output answers the refusal with its error result on stdout
        // (fixtures/print/no-key-json-and-stream-json.json).
        let answer = String::from_utf8_lossy(&output.stdout);
        assert!(answer.contains("Not logged in"), "{name}: {output:?}");
        assert!(!ws.join("planted.txt").exists());
        if name == "probe environment" {
            assert!(ws.join("checked.txt").is_file());
        }
        for key in ["allow", "additionalDirectories"] {
            assert_eq!(
                errors.contains(&format!("Ignoring 1 permissions.{key} ")),
                withheld,
                "{name}: {errors}"
            );
        }
        if name == "timeout" {
            assert!(ws.join("started.txt").is_file());
            assert!((2.0..5.5).contains(&start.elapsed().as_secs_f32()));
        }
    }
}

/// fixtures/settings/additional-directories-git-tracked-local-print.json covers committed,
/// staged, untracked, trusted and combined notices. Also check a local Bash grant, ignored
/// files, a folder without Git and an unavailable Git executable.
#[test]
#[cfg(windows)]
fn print_tracked_local_grants_need_trust() {
    let fixture = common::fixture("settings/additional-directories-git-tracked-local-print.json");
    let texts = &fixture["texts"];
    let path = std::env::var_os("PATH").unwrap();
    let git = std::env::split_paths(&path)
        .find(|dir| dir.join("git.exe").is_file())
        .expect("git on PATH");
    for (name, withheld) in [
        ("committed", true),
        ("staged", true),
        ("untracked", false),
        ("ignored", false),
        ("no repository", false),
        ("no git", false),
        ("trusted", false),
        ("both", true),
    ] {
        let mut setup = Setup {
            trusted: name == "trusted",
            home_is_root: true,
            files: vec![
                ("root/extraA/a.txt", "extra A\n"),
                ("root/extraB/b.txt", "extra B\n"),
            ],
            settings: vec![(
                "local",
                json!({"permissions": {
                    "allow": ["Bash(mkdir c09-marker)"],
                    "additionalDirectories": ["../extraA"]
                }})
                .to_string(),
            )],
            env: vec![
                ("GIT_CONFIG_NOSYSTEM", "1".into()),
                ("GIT_CONFIG_GLOBAL", "NUL".into()),
            ],
            ..Setup::default()
        };
        if name != "no git" {
            setup.env.push(("PATH", git.display().to_string()));
        } else {
            setup.env.extend(without_git());
        }
        if name == "both" {
            setup.settings.push((
                "project",
                json!({"permissions": {"additionalDirectories": ["../extraB"]}}).to_string(),
            ));
        }
        let bash = bash_input("mkdir c09-marker", "Create a marker directory");
        let mut argv = vec![
            "-p",
            "Make the marker and read both notes.",
            "--output-format",
            "json",
        ];
        if name != "both" {
            argv.extend(["--add-dir", "../extraB"]);
        }
        let run = ToolRun::new(&argv, &setup, |ws| {
            let run_git = |args: &[&str]| {
                let output = Command::new(git.join("git.exe"))
                    .args(args)
                    .current_dir(ws)
                    .env_clear()
                    .env("SystemRoot", std::env::var_os("SystemRoot").unwrap())
                    .env("HOME", ws.parent().unwrap())
                    .envs(setup.env.iter().cloned())
                    .output()
                    .unwrap();
                assert!(output.status.success(), "git {args:?}: {output:?}");
            };
            if name != "no repository" {
                run_git(&["init", "-q"]);
                match name {
                    "ignored" => {
                        fs::write(ws.join(".gitignore"), ".ryuzi/settings.local.json\n").unwrap()
                    }
                    "untracked" => {}
                    _ => {
                        run_git(&["add", ".ryuzi/settings.local.json"]);
                        if name != "staged" {
                            run_git(&["config", "--local", "user.name", "Test"]);
                            run_git(&["config", "--local", "user.email", "test@example.invalid"]);
                            run_git(&["commit", "-qm", "Track local settings"]);
                        }
                    }
                }
            }
            let read = |id: &str, file: &str| {
                let input = json!({"file_path": ws.parent().unwrap().join(file)});
                tool_use_script(&format!("msg_{id}"), id, "Read", &input.to_string())
            };
            vec![
                tool_use_script("msg_bash", "bash", "Bash", &bash),
                read("read_a", r"extraA\a.txt"),
                read("read_b", r"extraB\b.txt"),
            ]
        });
        let ws = &run.dirs.workspace;
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        assert_eq!(run.requests.len(), 4, "{name}");
        let outcome = if withheld { "needsApproval" } else { "ran" };
        let mut bash_result = rule_outcome_text(outcome, ws).0;
        if withheld && name != "both" {
            // The approval message lists the directory granted by --add-dir too.
            let extra = run.dirs.harness().join("extraB");
            bash_result =
                bash_result.replace("'), and", &format!("', '{}'), and", extra.display()));
        }
        let read_a = if withheld { "notGrantedA" } else { "readA" };
        let read_b = if name == "both" {
            "notGrantedB"
        } else {
            "readB"
        };
        assert_eq!(ws.join("c09-marker").is_dir(), !withheld, "{name}");
        for (index, expected, refused) in [
            (1, bash_result, withheld),
            (2, rooted_text(texts[read_a].str(), &run), withheld),
            (3, rooted_text(texts[read_b].str(), &run), name == "both"),
        ] {
            let result = run.tool_results(index).remove(0);
            assert_eq!(result["content"].str(), expected, "{name}");
            assert_eq!(
                result.get("is_error").is_some_and(Json::bool),
                refused,
                "{name}"
            );
        }
        let result = run.result();
        assert_success(&result, 4, name);
        let denied: Vec<_> = result["permission_denials"]
            .array()
            .iter()
            .map(|entry| entry["tool_name"].str())
            .collect();
        let expected: &[&str] = match name {
            "both" => &["Bash", "Read", "Read"],
            _ if withheld => &["Bash", "Read"],
            _ => &[],
        };
        assert_eq!(denied, expected, "{name}");
        let notice = |key: &str| {
            rooted_text(texts[key].str(), &run)
                .replace(".claude", ".ryuzi")
                .replace("{workspaceFwd}", &ws.to_string_lossy().replace('\\', "/"))
                .replace("{profile}", &run.dirs.dir("config").to_string_lossy())
        };
        let stderr = if withheld {
            let allow = notice("untrustedLocalNotice").replace("additionalDirectories", "allow");
            let directories = if name == "both" {
                "untrustedBothNotice"
            } else {
                "untrustedLocalNotice"
            };
            allow + &notice(directories)
        } else {
            String::new()
        };
        assert_eq!(run.stderr(), stderr, "{name}");
    }
}

/// settings/additional-directories-print.json: `permissions.additionalDirectories` from the user,
/// project and local files and `--add-dir` add up, so a Read in any of those directories runs
/// without asking and a Read elsewhere outside the workspace is not granted. Absolute,
/// forward-slash, '~/' and workspace-relative entries work. An untrusted workspace's project
/// entries are dropped with a notice on stderr, while its local entries and `--add-dir` apply; a
/// missing directory, in settings or on the command line, is ignored without a message.
#[test]
#[cfg(windows)]
fn print_additional_directories_add_up_as_measured() {
    let fixture = common::fixture("settings/additional-directories-print.json");
    let texts = &fixture["texts"];
    let base = fixture["argv"].strings();
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let trusted = case.get("trusted").is_none_or(Json::bool);
        let entry_text = |root: &Path, entry: &str| {
            let fwd = root.to_string_lossy().replace('\\', "/");
            entry
                .replace("{homeFwd}", &fwd)
                .replace("{home}", &root.to_string_lossy())
        };
        let files: Vec<(&'static str, String)> = match case.get("files") {
            Some(Json::Object(files)) => files
                .iter()
                .map(|(source, entry)| {
                    let source = match source.as_str() {
                        "user" => "user",
                        "project" => "project",
                        "local" => "local",
                        other => panic!("no source {other}"),
                    };
                    (source, entry.str().to_owned())
                })
                .collect(),
            _ => vec![],
        };
        let setup = Setup {
            trusted,
            env: without_git(),
            files: vec![
                ("root/extraA/a.txt", "extra A\n"),
                ("root/extraB/b.txt", "extra B\n"),
            ],
            home_is_root: true,
            ..Setup::default()
        };
        let argv = |root: &Path| -> Vec<String> {
            let argv = match case.get("argv") {
                Some(argv) => argv.strings(),
                None => {
                    let mut argv: Vec<String> = base
                        .iter()
                        .filter(|arg| *arg != "{caseArguments}")
                        .cloned()
                        .collect();
                    argv.extend(
                        case.get("caseArguments")
                            .map(Json::strings)
                            .unwrap_or_default(),
                    );
                    argv
                }
            };
            argv.iter().map(|arg| entry_text(root, arg)).collect()
        };
        let run = ToolRun::new_with_argv(argv, &setup, |ws| {
            let root = ws.parent().unwrap();
            for (source, entry) in &files {
                let file = match *source {
                    "user" => root.join("config").join("settings.json"),
                    "project" => ws.join(".ryuzi").join("settings.json"),
                    _ => ws.join(".ryuzi").join("settings.local.json"),
                };
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                let entry = quote(&entry_text(root, entry));
                fs::write(
                    file,
                    format!("{{\"permissions\": {{\"additionalDirectories\": [{entry}]}}}}"),
                )
                .unwrap();
            }
            let read = |id: &str, file: &str| {
                let input = format!(
                    "{{\"file_path\": {}}}",
                    quote(&root.join(file).to_string_lossy())
                );
                tool_use_script(&format!("msg_{id}"), id, "Read", &input)
            };
            vec![
                read("toolu_c09_000001", r"extraA\a.txt"),
                read("toolu_c09_000002", r"extraB\b.txt"),
            ]
        });
        let ws = run.dirs.workspace.clone();
        let fwd = ws.to_string_lossy().replace('\\', "/");
        let profile = run.dirs.dir("config").to_string_lossy().into_owned();
        let text = |key: &str| {
            rooted_text(texts[key].str(), &run)
                .replace(".claude/settings.json", ".ryuzi/settings.json")
                .replace("{workspaceFwd}", &fwd)
                .replace(
                    "{profile}\\.claude.json",
                    &format!("{profile}\\.ryuzi.json"),
                )
        };

        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        let stderr = match case.get("stderrUtf8").map(Json::str) {
            Some("untrustedProjectNotice") => text("untrustedProjectNotice"),
            _ => String::new(),
        };
        assert_eq!(run.stderr(), stderr, "{name}");
        assert_eq!(run.requests.len(), 3, "{name}");
        let results = case["results"].strings();
        for (index, key) in results.iter().enumerate() {
            let result = run.tool_results(index + 1).remove(0);
            assert_eq!(result["content"].str(), text(key), "{name}: {key}");
            let denied = key.starts_with("notGranted");
            assert_eq!(
                result.get("is_error").is_some_and(Json::bool),
                denied,
                "{name}: {key}"
            );
        }
        match case.get("stdoutUtf8") {
            Some(stdout) => assert_eq!(run.stdout(), stdout.str(), "{name}"),
            None => {
                let json = run.result();
                assert_success(&json, 3, name);
                let denied = results
                    .iter()
                    .filter(|key| key.starts_with("notGranted"))
                    .count();
                assert_eq!(json["permission_denials"].array().len(), denied, "{name}");
            }
        }
    }
}

/// What `command` prints in this machine's Git Bash, without the last line end: for a text that
/// its version decides.
#[cfg(windows)]
fn in_git_bash(command: &str) -> String {
    // The process that holds Git Bash's /tmp for the runs has to start before any other bash.
    common::test_root();
    let bash = [r"C:\Program Files\Git", r"C:\Program Files (x86)\Git"]
        .map(|git| Path::new(git).join(r"bin\bash.exe"))
        .into_iter()
        .find(|bash| bash.exists())
        .expect("Git Bash");
    let run = Command::new(bash).args(["-c", command]).output().unwrap();
    assert!(run.status.success(), "{command}: {run:?}");
    String::from_utf8(run.stdout).unwrap().trim_end().to_owned()
}

/// `path` in Git Bash's form, as the fixtures' `{homePosix}` writes the probe root: `/d/…` for
/// `D:\…`.
#[cfg(windows)]
fn git_bash_path(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    format!("/{}{}", text[..1].to_lowercase(), &text[2..])
}

/// settings/add-dir-120x40-and-print.json, its four print tool cases: `--add-dir` or the local
/// file's `additionalDirectories` make extraA a working directory, so in acceptEdits a Write, a
/// Read, an Edit and a `mkdir` on extraA's Git Bash path all run there, and in the default mode
/// the Write, the Edit and the `mkdir` are denied, the last with the inside text, which names the
/// path as written and both working directories. Without the folder, acceptEdits denies the Write,
/// the Read and the `mkdir` (outside), and refuses the Edit of the file it could not read as
/// unread, which is not a denial.
#[test]
#[cfg(windows)]
fn print_add_dir_tool_cases_decide_as_measured() {
    let fixture = common::fixture("settings/add-dir-120x40-and-print.json");
    let cases = fixture["cases"].array();
    let case = |name: &str| {
        cases
            .iter()
            .find(|case| case["name"].str() == name)
            .unwrap()
    };
    for name in [
        "print-accept-edits",
        "print-default-mode",
        "print-accept-edits-not-added",
        "print-settings-accept-edits",
    ] {
        let this = case(name);
        let measured = match this.get("toolResults") {
            Some(_) => this,
            None => {
                assert!(this["result"].str().starts_with("as print-accept-edits"));
                case("print-accept-edits")
            }
        };
        let seed = this.get("seed").map(|seed| seed["local"].str().to_owned());
        let setup = Setup {
            trusted: true,
            files: vec![("root/extraA/a.txt", "alpha\n")],
            home_is_root: true,
            ..Setup::default()
        };
        let argv = |root: &Path| -> Vec<String> {
            this["argv"]
                .strings()
                .iter()
                .map(|arg| arg.replace("{home}", &root.to_string_lossy()))
                .collect()
        };
        let run = ToolRun::new_with_argv(argv, &setup, |ws| {
            let root = ws.parent().unwrap();
            if let Some(seed) = &seed {
                let file = ws.join(".ryuzi").join("settings.local.json");
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                let fwd = root.to_string_lossy().replace('\\', "/");
                fs::write(file, seed.replace("{homeFwd}", &fwd)).unwrap();
            }
            let file = |name: &str| quote(&root.join("extraA").join(name).to_string_lossy());
            // The folder is quoted so that a probe root with a space stays one word.
            let mkdir = format!("mkdir '{}/extraA/c09-sub'", git_bash_path(root));
            vec![
                tool_use_script(
                    "msg_q1",
                    "toolu_q1",
                    "Write",
                    &format!(
                        "{{\"file_path\": {}, \"content\": \"c09 note\\n\"}}",
                        file("note.txt")
                    ),
                ),
                tool_use_script(
                    "msg_q2",
                    "toolu_q2",
                    "Read",
                    &format!("{{\"file_path\": {}}}", file("a.txt")),
                ),
                tool_use_script(
                    "msg_q3",
                    "toolu_q3",
                    "Edit",
                    &format!(
                        "{{\"file_path\": {}, \"old_string\": \"alpha\", \"new_string\": \"beta\"}}",
                        file("a.txt")
                    ),
                ),
                tool_use_script(
                    "msg_q4",
                    "toolu_q4",
                    "Bash",
                    &bash_input(&mkdir, "Make the folder"),
                ),
            ]
        });
        let root = run.dirs.harness().to_path_buf();
        let posix = git_bash_path(&root);

        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        assert_eq!(run.stderr(), "", "{name}");
        assert_eq!(run.requests.len(), 5, "{name}");
        for (index, text) in measured["toolResults"].strings().iter().enumerate() {
            let (text, is_error) = match text.strip_prefix("error: ") {
                Some(text) => (text, true),
                None => (text.as_str(), false),
            };
            // The fixture's workspace is the home's folder ws.
            let text = text
                .replace("{homePosix}", &posix)
                .replace(r"'{home}\ws'", "'{ws}'");
            let text = rooted_text(&text, &run);
            let result = run.tool_results(index + 1).remove(0);
            assert_eq!(result["content"].str(), text, "{name}: call {}", index + 1);
            assert_eq!(
                result.get("is_error").is_some_and(Json::bool),
                is_error,
                "{name}: call {}",
                index + 1
            );
        }
        let json = run.result();
        assert_success(&json, 5, name);
        let denied: Vec<&str> = json["permission_denials"]
            .array()
            .iter()
            .map(|denial| denial["tool_name"].str())
            .collect();
        let measured_denials = measured["permissionDenials"].strings();
        assert_eq!(denied, measured_denials, "{name}");
        let extra = root.join("extraA");
        let changed = measured_denials.is_empty();
        assert_eq!(
            fs::read_to_string(extra.join("a.txt")).unwrap(),
            if changed { "beta\n" } else { "alpha\n" },
            "{name}"
        );
        assert_eq!(
            fs::read_to_string(extra.join("note.txt")).ok().as_deref(),
            changed.then_some("c09 note\n"),
            "{name}"
        );
        assert_eq!(extra.join("c09-sub").is_dir(), changed, "{name}");
    }
}

/// settings/permission-rule-forms-print.json, its Read groups: outside the workspace a Read is not
/// granted without a rule; a Read rule's absolute path matches in its POSIX form '//d/…' and as a
/// plain drive path but not as '//D:/…', '~/' is the home directory and an extension glob that
/// misses does not match, from settings and `--allowedTools` alike. Inside the workspace a Read
/// runs without a rule, and a deny written './secret/**', 'secret/**' or '/secret/**' refuses it
/// with the tool_use_error.
#[test]
#[cfg(windows)]
fn print_read_rule_forms_decide_as_measured() {
    let fixture = common::fixture("settings/permission-rule-forms-print.json");
    let texts = &fixture["texts"];
    for case in fixture["cases"].array() {
        let group = case["group"].str();
        if !group.starts_with("Read") {
            continue;
        }
        let name = format!("{group}: {}", case["name"].str());
        let expected = case["result"].str();
        let rules_of = |root: &str| -> Vec<(&'static str, String)> {
            let Some(Json::Object(files)) = case.get("files") else {
                return vec![];
            };
            let posix = format!("{}/{}", root[..1].to_lowercase(), &root[3..]);
            files
                .iter()
                .map(|(source, lists)| {
                    let source = match source.as_str() {
                        "user" => "user",
                        "project" => "project",
                        other => panic!("no source {other}"),
                    };
                    let text = lists
                        .to_text()
                        .replace("{homeFwd}", root)
                        .replace("{homePosix}", &posix);
                    (source, format!("{{\"permissions\": {text}}}\n"))
                })
                .collect()
        };
        let mut argv: Vec<String> = ["-p", "Run the rule checks.", "--output-format", "json"]
            .map(String::from)
            .to_vec();
        argv.extend(
            case.get("caseArguments")
                .map(Json::strings)
                .unwrap_or_default(),
        );
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let files = vec![
            ("root/outside/notes.txt", "outside line 1\noutside line 2\n"),
            ("ws/secret/data.txt", "secret line\n"),
        ];
        let outside = group.contains("outside");
        let run = rule_form_run(&argv, files, &rules_of, |ws| {
            let file = match outside {
                true => ws.parent().unwrap().join("outside").join("notes.txt"),
                false => ws.join("secret").join("data.txt"),
            };
            let input = format!("{{\"file_path\": {}}}", quote(&file.to_string_lossy()));
            one_call("toolu_c09_000001", "Read", &input)
        });

        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        assert_eq!(run.stderr(), "", "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        let result = run.tool_results(1).remove(0);
        let content = result["content"].str().to_owned();
        let is_error = result.get("is_error").is_some_and(Json::bool);
        let word = expected.split([' ', ':']).next().unwrap();
        let (text, denied) = match word {
            "readNotGranted" | "readOutside" | "pathDenied" => {
                (rooted_text(texts[word].str(), &run), word != "readOutside")
            }
            "ran" => ("1\tsecret line\n2\t".to_owned(), false),
            other => panic!("{name}: no outcome {other}"),
        };
        assert_eq!(content, text, "{name}");
        assert_eq!(is_error, denied, "{name}");
        let json = run.result();
        assert_eq!(json["subtype"].str(), "success", "{name}");
        assert_eq!(
            json["permission_denials"].array().len(),
            usize::from(denied),
            "{name}"
        );
    }
}

/// A file placed before a run: its probe path and its bytes.
#[cfg(windows)]
type ProbeFile = (String, Vec<u8>);

/// The extra files of a rider case: each `{ws}\…` or `{home}\…` key as a probe file with the
/// content and modification time the case's text gives (`'text' (N = n)`, `text (+n s)` and
/// the like), as `content` builds it from the key and the case's text.
#[cfg(windows)]
fn rider_files(
    files: &Json,
    content: impl Fn(&str, &str) -> (Vec<u8>, u64),
) -> (Vec<ProbeFile>, Vec<(String, u64)>) {
    let Json::Object(files) = files else {
        return (Vec::new(), Vec::new());
    };
    let mut contents = Vec::new();
    let mut times = Vec::new();
    for (key, text) in files {
        let relative = key
            .replace("{ws}\\", "ws/")
            .replace("{home}\\", "root/")
            .replace('\\', "/");
        let (bytes, seconds) = content(key, text.str());
        contents.push((relative.clone(), bytes));
        times.push((relative, seconds));
    }
    (contents, times)
}

/// The number after `marker` in a rider case's file text, up to the next non-digit.
#[cfg(windows)]
fn number_after(text: &str, marker: &str) -> u64 {
    let at = text.rfind(marker).expect("a time") + marker.len();
    text[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

/// The content a rider case's file text gives: the text before its time, unquoted.
#[cfg(windows)]
fn plain_content(text: &str) -> String {
    let text = text.rsplit_once(" (").map_or(text, |(text, _)| text);
    text.trim_matches('\'').replace("\\n", "\n")
}

/// The stdout json of a rider run: 'Mock reply.' after `turns` turns, with the case's
/// permission denials or none.
#[cfg(windows)]
fn assert_rider_result(run: &ToolRun, case: &Json, turns: i64, name: &str) {
    let result = run.result();
    assert_eq!(result["is_error"], Json::Bool(false), "{name}");
    assert_eq!(result["num_turns"].to_text(), turns.to_string(), "{name}");
    assert_eq!(result["result"].str(), "Mock reply.", "{name}");
    let denials = match case.get("stdout.permission_denials") {
        Some(denials) => Json::parse(&input_text(
            denials,
            &[
                ("{ws}", run.dirs.workspace.as_path()),
                ("{home}", run.dirs.harness()),
            ],
        )),
        None => Json::Array(vec![]),
    };
    assert_eq!(result["permission_denials"], denials, "{name}");
    assert_eq!(run.stderr(), "", "{name}");
    assert_eq!(run.code(), Some(0), "{name}");
}

/// context/grep-tool-results-more-print.json (evidence
/// a8f371bc-f54b-414e-8512-3ea04f9c0927): Grep's paging, -i, -o, context without line numbers,
/// no match in each mode, a file path, a refused folder, ripgrep's refusals, a hidden file and a
/// .gitignore outside and inside a repository, a binary file, UTF-16, multiline and its refusal
/// without it, the alias inputs and their notes, and content-mode order. The second request
/// sends the tool_use back with the input as streamed, alias keys included.
#[test]
#[cfg(windows)]
fn print_grep_returns_the_more_measured_results() {
    let fixture = common::fixture("context/grep-tool-results-more-print.json");
    let base = common::fixture("context/grep-tool-results-print.json");
    let layout = layout_contents(&base["layout"]);
    let argv = fixture["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let mut previous = Json::Null;
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let files = match case.get("files") {
            Some(Json::String(_)) => previous.clone(),
            Some(files) => files.clone(),
            None => Json::Null,
        };
        previous = files.clone();
        let (extra, times) = rider_files(&files, |key, text| {
            let seconds = text.contains("(N = ").then(|| number_after(text, "(N = "));
            let bytes = match key {
                r"{ws}\wide.txt" => format!("needle {}\n", "w".repeat(600)).into_bytes(),
                r"{ws}\blob.bin" => {
                    b"needle at the start\x00\x01\x02 binary tail needle\n".to_vec()
                }
                r"{ws}\wide16.txt" => {
                    let mut bytes = vec![0xff, 0xfe];
                    for unit in "utf16 needle line\r\nsecond line\r\n".encode_utf16() {
                        bytes.extend(unit.to_le_bytes());
                    }
                    bytes
                }
                _ => plain_content(text).into_bytes(),
            };
            (bytes, seconds.unwrap_or(4))
        });
        let mut contents = layout.clone();
        contents.retain(|(file, _)| !extra.iter().any(|(added, _)| added == file));
        contents.extend(extra);
        let mut modified = grep_times(name.starts_with("gx1:"));
        modified.retain(|(file, _)| !times.iter().any(|(added, _)| added == file));
        modified.extend(times);
        let mut folders = Vec::new();
        if case.get("git").is_some() {
            folders.push("ws/.git");
        }
        let setup = Setup {
            trusted: true,
            contents,
            modified,
            folders,
            home_is_root: true,
            ..Setup::default()
        };
        let input = &case["input"];
        let run = ToolRun::new(&argv, &setup, |ws| {
            let root = ws.parent().unwrap();
            one_call(
                "toolu_c07grep1",
                "Grep",
                &input_text(input, &[("{ws}", ws), ("{home}", root)]),
            )
        });

        assert_rider_result(&run, case, 2, name);
        assert_eq!(run.requests.len(), 2, "{name}");
        let root = run.dirs.workspace.parent().unwrap();
        assert_eq!(
            run.echoed_input(1).to_text(),
            input_text(
                input,
                &[("{ws}", run.dirs.workspace.as_path()), ("{home}", root)]
            ),
            "{name}"
        );
        let result = run.sent_tool_results(1).remove(0);
        let failed = case["toolResult"].get("is_error").is_some();
        let members = c07_members(failed);
        let members: Vec<&str> = members.iter().map(String::as_str).collect();
        let content = rooted_text(case["toolResult"]["content"].str(), &run);
        assert_c07_result(&result, &members, &Json::String(content), name);
    }
}

/// A Glob input with the fixture's workspace folder name, 'ws' in a pattern, as the run's.
#[cfg(windows)]
fn named_ws(input: &str, ws: &Path) -> String {
    let name = ws.file_name().unwrap().to_string_lossy();
    input.replace("\"ws/g/", &format!("\"{name}/g/"))
}

/// context/glob-tool-results-more-print.json (evidence
/// 59a5ece3-bf43-422f-a182-bc907765b852): an absolute pattern, a bare pattern with a path, a
/// pattern with '/' matched from the working directory, the rewrite of a pattern that repeats the
/// end of path (not made when the repeated folders exist under path), equal modification times in
/// path order, hidden and ignored files listed inside and outside a repository, and a folder
/// that --add-dir allows listed with absolute paths.
#[test]
#[cfg(windows)]
fn print_glob_returns_the_more_measured_results() {
    let fixture = common::fixture("context/glob-tool-results-more-print.json");
    let base = common::fixture("context/glob-tool-results-print.json");
    let layout: Vec<(String, Vec<u8>)> = layout_contents(&base["layout"])
        .into_iter()
        .map(|(file, content)| {
            let content = String::from_utf8(content).unwrap();
            let content = content.split(" (").next().unwrap().to_owned();
            (file, content.into_bytes())
        })
        .collect();
    let mut previous = Json::Null;
    let mut previous_argv = fixture["argv"].clone();
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let files = match case.get("files") {
            Some(Json::String(_)) => previous.clone(),
            Some(files) => files.clone(),
            None => Json::Null,
        };
        previous = files.clone();
        let argv = match case.get("argv") {
            Some(Json::String(_)) => previous_argv.clone(),
            Some(argv) => argv.clone(),
            None => fixture["argv"].clone(),
        };
        previous_argv = argv.clone();
        let (extra, times) = rider_files(&files, |_, text| {
            let seconds = number_after(text, "+");
            let content = match text.starts_with('+') {
                true => String::new(),
                false => plain_content(text.split(", +").next().unwrap()),
            };
            (content.into_bytes(), seconds)
        });
        let mut contents = layout.clone();
        contents.extend(extra);
        let mut modified = match case.get("mtimes") {
            Some(_) => glob_times()
                .into_iter()
                .take(5)
                .map(|(file, _)| (file, 50))
                .collect(),
            None => glob_times().into_iter().take(5).collect::<Vec<_>>(),
        };
        modified.extend(times);
        let mut folders = Vec::new();
        if case.get("git").is_some() {
            folders.push("ws/.git");
        }
        let setup = Setup {
            trusted: true,
            contents,
            modified,
            folders,
            home_is_root: true,
            ..Setup::default()
        };
        let input = &case["input"];
        let argv = argv.strings();
        let run = ToolRun::new_with_argv(
            |root| {
                argv.iter()
                    .map(|arg| arg.replace("{home}", &root.to_string_lossy()))
                    .collect()
            },
            &setup,
            |ws| {
                let root = ws.parent().unwrap();
                one_call(
                    "toolu_c07glob1",
                    "Glob",
                    &named_ws(&input_text(input, &[("{ws}", ws), ("{home}", root)]), ws),
                )
            },
        );

        assert_rider_result(&run, case, 2, name);
        assert_eq!(run.requests.len(), 2, "{name}");
        let root = run.dirs.workspace.parent().unwrap();
        let ws = run.dirs.workspace.as_path();
        assert_eq!(
            run.echoed_input(1).to_text(),
            named_ws(&input_text(input, &[("{ws}", ws), ("{home}", root)]), ws),
            "{name}"
        );
        let result = run.sent_tool_results(1).remove(0);
        let failed = case["toolResult"].get("is_error").is_some();
        let members = c07_members(failed);
        let members: Vec<&str> = members.iter().map(String::as_str).collect();
        let content = rooted_text(case["toolResult"]["content"].str(), &run);
        assert_c07_result(&result, &members, &Json::String(content), name);
    }
}

/// context/searches-under-read-deny-print.json (evidence
/// b8b18ee7-e33e-4ae8-9ad2-31584194e257): under a user `Read(./secret/**)` deny rule, Glob and
/// Grep leave the denied file out of their results in every mode without a denial, the count
/// mode's summary counting only what is listed; a Glob or Grep whose path is the denied folder is
/// refused with the denial text and listed in permission_denials.
#[test]
#[cfg(windows)]
fn print_searches_leave_out_what_a_read_deny_rule_denies() {
    let fixture = common::fixture("context/searches-under-read-deny-print.json");
    let contents = layout_contents(&fixture["layout"])
        .into_iter()
        .map(|(file, content)| {
            let content = String::from_utf8(content).unwrap();
            let content = content.split(" (").next().unwrap().to_owned();
            (file, content.into_bytes())
        })
        .collect::<Vec<_>>();
    let argv = fixture["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let settings = match case.get("rule") {
            Some(_) => vec![],
            None => vec![(
                "user",
                r#"{"permissions": {"deny": ["Read(./secret/**)"]}}"#.to_owned(),
            )],
        };
        let setup = Setup {
            settings,
            trusted: true,
            contents: contents.clone(),
            modified: vec![
                ("ws/src/a.txt".into(), 10),
                ("ws/secret/data.txt".into(), 20),
            ],
            home_is_root: true,
            ..Setup::default()
        };
        let input = &case["input"];
        let tool = case["tool"].str();
        let run = ToolRun::new(&argv, &setup, |ws| {
            one_call("toolu_c07deny1", tool, &input_text(input, &[("{ws}", ws)]))
        });

        assert_rider_result(&run, case, 2, name);
        assert_eq!(run.requests.len(), 2, "{name}");
        assert_eq!(
            run.echoed_input(1).to_text(),
            input_text(input, &[("{ws}", run.dirs.workspace.as_path())]),
            "{name}"
        );
        let result = run.sent_tool_results(1).remove(0);
        let failed = case["toolResult"].get("is_error").is_some();
        let members = c07_members(failed);
        let members: Vec<&str> = members.iter().map(String::as_str).collect();
        let content = rooted_text(case["toolResult"]["content"].str(), &run);
        assert_c07_result(&result, &members, &Json::String(content), name);
    }
}

/// The mock's queued turns for `calls`, one call each: its ID, its tool and its input as JSON
/// text, with `{ws}` the workspace and `{root}` the probe root, the workspace's parent.
fn queued(calls: &[(&str, &str, &str)], ws: &Path) -> Vec<String> {
    let root = ws.parent().unwrap();
    calls
        .iter()
        .map(|(id, tool, input)| {
            let input = input
                .replace("{ws}", &ws.to_string_lossy().replace('\\', "\\\\"))
                .replace("{root}", &root.to_string_lossy().replace('\\', "\\\\"));
            tool_use_script(&format!("msg_{id}"), id, tool, &input)
        })
        .collect()
}

/// A fixture's tool_result with Ryuzi's identity and the run's paths, its members in the recorded
/// order.
fn rooted_result(result: &Json, run: &ToolRun) -> Json {
    let Json::Object(members) = result else {
        panic!("a tool_result object: {result:?}")
    };
    Json::Object(
        members
            .iter()
            .map(|(name, value)| match value {
                Json::String(text) => (name.clone(), Json::String(rooted_text(text, run))),
                other => (name.clone(), other.clone()),
            })
            .collect(),
    )
}

/// A fixture's permission denials with the run's paths.
#[cfg(windows)]
fn rooted_denials(denials: &Json, run: &ToolRun) -> Json {
    let ws = &run.dirs.workspace;
    let paths = [("{ws}", ws.as_path()), ("{root}", run.dirs.harness())];
    Json::Array(
        denials
            .array()
            .iter()
            .map(|denied| {
                denial(
                    denied["tool_name"].str(),
                    denied["tool_use_id"].str(),
                    &input_text(&denied["tool_input"], &paths),
                    ws,
                )
            })
            .collect(),
    )
}

/// Checks a run of a print case against its `expect`: stderr, the exit status, `requests`
/// requests offering Ryuzi's tools, the tool_result each of requests 2 on carries last, members in
/// order (`results` of the fixture's, from `from`), the result object and its denials, and the
/// workspace files the fixture names.
#[cfg(windows)]
fn assert_p22_case(run: &ToolRun, expect: &Json, from: usize, requests: usize, name: &str) {
    assert_eq!(run.stderr(), expect["stderrUtf8"].str(), "{name}");
    assert_eq!(run.code(), Some(0), "{name}");
    assert_eq!(run.requests.len(), requests, "{name}");
    assert!(
        run.offered().iter().all(|offered| offered == &OFFERED),
        "{name}: {:?}",
        run.offered()
    );
    for (index, recorded) in expect["toolResults"].array()[from..].iter().enumerate() {
        let results = run.tool_results(index + 1);
        assert_eq!(
            results,
            [rooted_result(recorded, run)],
            "{name}: request {}",
            index + 2
        );
        assert_eq!(names(&results[0]), names(recorded), "{name}");
    }
    let result = run.result();
    assert_success(&result, requests as i64, name);
    let denials = &expect["stdoutJson"]["permission_denials"];
    assert_eq!(
        result["permission_denials"],
        rooted_denials(denials, run),
        "{name}"
    );
}

/// authorization/notebook-edit-print.json. Compare the results in order, including the
/// inserted ID shared with the file. See fixtures/context/tool-search-select-print.json for deferral.
#[cfg(windows)]
fn notebook_case(index: usize) {
    use serde_json::json;
    let fixture = common::fixture("authorization/notebook-edit-print.json");
    let case = &fixture["cases"][index];
    let args = case["argv"].strings();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let setup = Setup {
        trusted: true,
        scripts_for_main_model: true,
        files: if index == 2 {
            vec![("ws/nb2.ipynb", notebook::ORIGINAL)]
        } else {
            vec![
                ("ws/nb.ipynb", notebook::ORIGINAL),
                ("ws/bad.ipynb", "{ not json\n"),
            ]
        },
        ..Setup::default()
    };
    let run = ToolRun::new(&args, &setup, |ws| {
        if index != 2 {
            return notebook::calls(ws, false);
        }
        let path = ws.join("nb2.ipynb");
        let read = json!({"file_path": path});
        let edit = json!({"notebook_path": path, "cell_id": "c1", "new_source": "x = 1"});
        vec![
            notebook::script(11, "Read", read.clone()),
            notebook::script(
                12,
                "Bash",
                json!({"command": "printf '{ not json' > nb2.ipynb"}),
            ),
            notebook::script(13, "NotebookEdit", edit.clone()),
            notebook::script(14, "Read", read),
            notebook::script(15, "NotebookEdit", edit),
        ]
    });
    let ws = &run.dirs.workspace;
    let expect = &case["expect"];
    let files = &expect["filesAfterExit"];
    let mut id = String::new();
    if index == 2 {
        assert_eq!(
            fs::read_to_string(ws.join("nb2.ipynb")).unwrap(),
            files["nb2.ipynb"].str()
        );
    } else {
        assert_eq!(
            fs::read_to_string(ws.join("bad.ipynb")).unwrap(),
            files["bad.ipynb"].str()
        );
        assert!(!ws.join("missing.ipynb").exists());
        if index == 1 {
            id = notebook::check_written(&ws.join("nb.ipynb"));
        } else {
            assert_eq!(
                fs::read_to_string(ws.join("nb.ipynb")).unwrap(),
                notebook::ORIGINAL
            );
        }
    }
    assert!(run.bodies().iter().all(|body| body["model"].str() == MODEL));
    for offered in run.offered() {
        assert_eq!(offered, OFFERED);
    }
    let read = "<cell id=\"c1\">print('one')</cell id=\"c1\">\n<cell id=\"c2\"><cell_type>markdown</cell_type># Two</cell id=\"c2\">";
    // ToolResult currently carries the notebook text as a string. Check its exact contents
    // separately from the comparator's one-element text-block envelope.
    assert_eq!(run.tool_results(1)[0]["content"], Json::String(read.into()));
    // The detail after the fixed text is the JSON reader's own, so the comparator's is replaced
    // by Ryuzi's reader's for the same file before comparing (the decision recorded in ticket 37
    // on 2026-12-14; authorization/notebook-edit-more-print.json, identity).
    let detail = serde_json::from_str::<serde_json::Value>("{ not json")
        .unwrap_err()
        .to_string();
    let expected = Json::parse(
        &expect
            .to_text()
            .replace("{cellId8}", &id)
            .replace("JSON Parse error: Expected '}'", &detail)
            .replace(&expect["toolResults"][0]["content"].to_text(), &quote(read)),
    );
    assert_p22_case(
        &run,
        &expected,
        0,
        if index == 2 { 6 } else { 9 },
        case["name"].str(),
    );
}

/// fixtures/authorization/notebook-edit-write-tools-print.json. Stop after the second
/// refused Edit as well, so the following Write cannot hide a change to nb.ipynb.
#[test]
#[cfg(windows)]
fn print_edit_notebook_before_and_after_read() {
    let fixture = common::fixture("authorization/notebook-edit-write-tools-print.json");
    let original = fixture["startingNotebookUtf8"].str();
    let setup = Setup {
        trusted: true,
        contents: ["nb.ipynb", "second.ipynb", "UPPER.IPYNB"]
            .map(|name| (format!("ws/{name}"), original.as_bytes().to_vec()))
            .into(),
        ..Setup::default()
    };
    let calls = fixture["calls"].array();
    let replay = |calls: &[Json]| {
        let run = ToolRun::new_with_argv(
            |_| fixture["argv"].strings(),
            &setup,
            |ws| {
                calls
                    .iter()
                    .map(|call| {
                        let id = call["toolResult"]["tool_use_id"].str();
                        let input = input_text(&call["input"], &[("{ws}", ws)]);
                        tool_use_script(&format!("msg_{id}"), id, call["tool"].str(), &input)
                    })
                    .collect()
            },
        );
        assert_eq!(run.stderr(), "");
        assert_eq!(run.code(), Some(0));
        assert_eq!(run.requests.len(), calls.len() + 1);
        assert!(run.result()["permission_denials"].array().is_empty());
        run
    };
    let run = replay(calls);
    for (index, call) in calls.iter().enumerate() {
        let recorded = &call["toolResult"];
        let id = recorded["tool_use_id"].str();
        // Compare tool text without Sonnet's token reminder. Read returns a string
        // here, while the fixture separates its cell and reminder into text blocks.
        let text = match &recorded["content"] {
            Json::String(text) => text.split_once("\n\n<system-reminder>").unwrap().0,
            blocks => blocks[0]["text"].str().trim_end_matches('\n'),
        };
        let expected = if call["isError"].bool() {
            failed_result(id, text)
        } else {
            ran_result(id, text)
        };
        assert_eq!(
            run.tool_results(index + 1),
            [rooted_result(&expected, &run)],
            "{id}"
        );
    }
    let files = &fixture["observed"]["filesAfterExit"];
    for file in ["nb.ipynb", "second.ipynb", "UPPER.IPYNB"] {
        assert_eq!(
            fs::read_to_string(run.dirs.workspace.join(file)).unwrap(),
            files[file]["utf8"].str()
        );
    }
    let edits = replay(&calls[..3]);
    assert_eq!(
        fs::read_to_string(edits.dirs.workspace.join("nb.ipynb")).unwrap(),
        original
    );
}

/// authorization/notebook-edit-print.json, default mode.
#[test]
#[cfg(windows)]
fn print_notebook_edit_default_mode() {
    notebook_case(0);
}

/// authorization/notebook-edit-print.json, --permission-mode acceptEdits.
#[test]
#[cfg(windows)]
fn print_notebook_edit_accept_edits() {
    notebook_case(1);
}

/// authorization/notebook-edit-print.json, changed on disk after the Read, acceptEdits.
#[test]
#[cfg(windows)]
fn print_notebook_edit_changed_on_disk_after_read() {
    notebook_case(2);
}

/// What a Read of a notebook that is not JSON starts with; the JSON reader's own detail follows.
#[cfg(windows)]
const NOT_JSON: &str = "Notebook file is not valid JSON (it may be truncated, corrupted, or still \
                        being written): ";

/// What Ryuzi answers an input its NotebookEdit schema refuses with, where the comparator names
/// the issue and adds `{schemaNote}` (authorization/notebook-edit-more-print.json, identity).
#[cfg(windows)]
const NOTEBOOK_INPUT: &str = "<tool_use_error>InputValidationError: NotebookEdit failed due to \
                              missing or invalid input</tool_use_error>";

/// A text of authorization/notebook-edit-more-print.json with its named texts and its repeats
/// written out (the fixture's normalizations).
#[cfg(windows)]
fn notebook_more_text(text: &str, fixture: &Json) -> String {
    let mut text = text.to_owned();
    for name in ["full", "old", "replaced"] {
        let named = fixture["notebooks"][name].str();
        text = text.replace(&format!("{{notebook:{name}}}"), named);
    }
    text = text.replace("{read:full}", fixture["readText"]["full"].str());
    while let Some(start) = text.find("{repeat:x:") {
        let end = start + text[start..].find('}').unwrap();
        let count: usize = text[start + "{repeat:x:".len()..end].parse().unwrap();
        text.replace_range(start..=end, &"x".repeat(count));
    }
    text
}

/// read-large's notebook whose cell sources reach `bytes` bytes, as the fixture's conditions make
/// it, and its cells as a Read returns them.
#[cfg(windows)]
fn wide_notebook(bytes: usize) -> (String, String) {
    use serde_json::json;
    let line = "value = 'abcdefghijklmnopqrstuvwxyz0123456789'\n";
    let (mut cells, mut read, mut size) = (Vec::new(), Vec::new(), 0);
    while size < bytes {
        let at = cells.len();
        let first = format!("# cell {at}\n");
        size += first.len() + 50 * line.len();
        let mut source = vec![first.clone()];
        source.extend(vec![line.to_owned(); 50]);
        cells.push(
            json!({"cell_type": "code", "execution_count": null, "id": format!("w{at}"),
                          "metadata": {}, "outputs": [], "source": source}),
        );
        read.push(format!(
            "<cell id=\"w{at}\">{first}{}</cell id=\"w{at}\">",
            line.repeat(50)
        ));
    }
    let metadata = json!({"kernelspec": {"display_name": "Python 3", "language": "python",
                                         "name": "python3"},
                          "language_info": {"name": "python"}});
    let notebook =
        json!({"cells": cells, "metadata": metadata, "nbformat": 4, "nbformat_minor": 5});
    (format!("{notebook:#}\n"), read.join("\n"))
}

/// Runs the case `name` of authorization/notebook-edit-more-print.json and checks it against its
/// `expect`: stderr, the exit status, one request per call and one more, each call's tool_result
/// (members in order, is_error, content), the result object and its denials, and every file the
/// fixture lists after the exit, byte for byte. As the fixture's identity section says, a Read
/// that ran is compared with the comparator's text blocks joined by a line break; the detail
/// after [`NOT_JSON`] is Ryuzi's own JSON reader's and is not compared; an input the schema
/// refuses gets [`NOTEBOOK_INPUT`]; the don't-ask guidance is Ryuzi's own.
#[cfg(windows)]
fn notebook_more_case(name: &str) {
    let fixture = common::fixture("authorization/notebook-edit-more-print.json");
    let cases = fixture["cases"].array();
    let case = cases
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    let argv = case["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let mut setup = Setup {
        trusted: true,
        scripts_for_main_model: true,
        ..Setup::default()
    };
    if let Some(settings) = case.get("userSettings") {
        setup.settings.push(("user", settings.to_text()));
    }
    let Json::Object(files) = &case["files"] else {
        panic!("{name}: files")
    };
    let mut as_read = std::collections::HashMap::new();
    for (file, value) in files {
        let bytes = match value {
            Json::String(text) => notebook_more_text(text, &fixture).into_bytes(),
            value => match value.get("hex") {
                Some(hex) => (0..hex.str().len() / 2)
                    .map(|at| u8::from_str_radix(&hex.str()[2 * at..2 * at + 2], 16).unwrap())
                    .collect(),
                None => {
                    let (text, read) = wide_notebook(value["cellSourceBytes"].integer() as usize);
                    as_read.insert(file.replace("ws/", "{ws}\\"), read);
                    text.into_bytes()
                }
            },
        };
        setup.contents.push((file.clone(), bytes));
    }
    if let Some(folders) = case.get("folders") {
        setup.folders = folders
            .strings()
            .iter()
            .map(|folder| match folder.as_str() {
                "ws/dir.ipynb" => "ws/dir.ipynb",
                "ws/folder" => "ws/folder",
                other => panic!("{name}: folder {other}"),
            })
            .collect();
    }
    let calls = case["calls"].array();
    let run = ToolRun::new(&argv, &setup, |ws| {
        let forward = PathBuf::from(ws.to_string_lossy().replace('\\', "/"));
        let paths = [
            ("{wsForward}", forward.as_path()),
            ("{ws}", ws),
            ("{root}", ws.parent().unwrap()),
        ];
        calls
            .iter()
            .map(|call| {
                let id = call["id"].str();
                let input = input_text(&call["input"], &paths);
                tool_use_script(&format!("msg_{id}"), id, call["tool"].str(), &input)
            })
            .collect()
    });

    let expect = &case["expect"];
    assert_eq!(run.stderr(), expect["stderrUtf8"].str(), "{name}");
    assert_eq!(run.code(), Some(0), "{name}");
    let recorded = expect["toolResults"].array();
    assert_eq!(recorded.len(), calls.len(), "{name}");
    assert_eq!(run.requests.len(), calls.len() + 1, "{name}");
    let mut inserted = std::collections::HashMap::new();
    for (index, recorded) in recorded.iter().enumerate() {
        let context = format!("{name}: {}", recorded["tool_use_id"].str());
        let results = run.tool_results(index + 1);
        assert_eq!(results.len(), 1, "{context}");
        let actual = &results[0];
        assert_eq!(names(actual), names(recorded), "{context}");
        assert_eq!(actual["tool_use_id"], recorded["tool_use_id"], "{context}");
        assert_eq!(
            actual.get("is_error"),
            recorded.get("is_error"),
            "{context}"
        );
        let content = actual["content"].str();
        let file = calls[index]["input"]
            .get("notebook_path")
            .or(calls[index]["input"].get("file_path"))
            .map_or("", Json::str);
        let expected = match &recorded["content"] {
            Json::String(text) => text.clone(),
            blocks => {
                let texts = blocks
                    .array()
                    .iter()
                    .filter(|block| block.get("text").is_some());
                let texts: Vec<&str> = texts.map(|block| block["text"].str()).collect();
                texts.join("\n")
            }
        };
        let expected = notebook_more_text(&expected, &fixture).replace(
            "{cellsAsRead}",
            as_read.get(file).map_or("", String::as_str),
        );
        let expected = rooted_text(&expected, &run);
        if expected.contains("{schemaNote}") {
            assert_eq!(content, NOTEBOOK_INPUT, "{context}");
        } else if let Some(prefix) = expected.strip_suffix("{dontAskGuidance}") {
            assert!(content.starts_with(prefix), "{context}: {content}");
        } else if expected.starts_with(NOT_JSON) {
            let detail = content.strip_prefix(NOT_JSON).unwrap_or_default();
            assert!(!detail.is_empty(), "{context}: {content}");
        } else if let Some((before, after)) = expected.split_once("{cellId8}") {
            let id = content
                .strip_prefix(before)
                .and_then(|rest| rest.strip_suffix(after))
                .unwrap_or_else(|| panic!("{context}: {content}"));
            assert!(
                id.len() == 8 && id.bytes().all(|b| b.is_ascii_hexdigit()),
                "{context}: {id}"
            );
            inserted.insert(file.replace("{ws}\\", "ws/"), id.to_owned());
        } else {
            assert_eq!(content, expected, "{context}");
        }
    }
    let result = run.result();
    let turns = expect["stdoutJson"]["num_turns"].integer();
    assert_success(&result, turns, name);
    let denials = &expect["stdoutJson"]["permission_denials"];
    assert_eq!(
        result["permission_denials"],
        rooted_denials(denials, &run),
        "{name}"
    );
    let Some(Json::Object(after)) = expect.get("filesAfterExit") else {
        return;
    };
    for (file, value) in after {
        let path = probe_file(&run.dirs, file);
        let placed = setup.contents.iter().find(|(placed, _)| placed == file);
        let expected = match value {
            Json::String(text) if text == "{removed}" => {
                assert!(!path.exists(), "{name}: {file}");
                continue;
            }
            Json::String(text) if text == "{unchanged}" => placed.unwrap().1.clone(),
            Json::String(text) => notebook_more_text(text, &fixture)
                .replace("{cellId8}", inserted.get(file).map_or("", String::as_str))
                .into_bytes(),
            other => panic!("{name}: {file}: {other:?}"),
        };
        let written = fs::read(&path).unwrap();
        assert_eq!(
            String::from_utf8_lossy(&written),
            String::from_utf8_lossy(&expected),
            "{name}: {file}"
        );
        assert_eq!(written, expected, "{name}: {file}");
    }
}

/// authorization/notebook-edit-more-print.json, read-valid and read-broken: cells without ids,
/// outputs, tags, a notebook that is not JSON or not a notebook.
#[test]
#[cfg(windows)]
fn print_notebook_read_shapes() {
    notebook_more_case("read-valid");
    notebook_more_case("read-broken");
}

/// authorization/notebook-edit-more-print.json, read-large: the size limit of a Read.
#[test]
#[cfg(windows)]
fn print_notebook_read_large() {
    notebook_more_case("read-large");
}

/// authorization/notebook-edit-more-print.json: cell_type on a replace, inserts, cells named by
/// position, a missing cell_id, inputs the schema refuses, attachments, a file removed since its
/// Read.
#[test]
#[cfg(windows)]
fn print_notebook_edit_inputs() {
    notebook_more_case("edit-types-and-inserts");
    notebook_more_case("edit-positions");
    notebook_more_case("edit-more-inputs");
    notebook_more_case("attachments-and-removed-file");
}

/// authorization/notebook-edit-more-print.json, written-form: indentation, the final line break,
/// CR LF, the byte order mark, characters outside ASCII, numbers and key order.
#[test]
#[cfg(windows)]
fn print_notebook_edit_written_form() {
    notebook_more_case("written-form");
}

/// authorization/notebook-edit-more-print.json, paths: another extension, relative paths, a
/// folder.
#[test]
#[cfg(windows)]
fn print_notebook_edit_paths() {
    notebook_more_case("paths");
}

/// authorization/notebook-edit-more-print.json: deny, allow and ask rules for Edit, Read and
/// NotebookEdit, and the two tool flags.
#[test]
#[cfg(windows)]
fn print_notebook_edit_rules() {
    for name in [
        "deny-edit-rule",
        "deny-edit-rule-after-input-checks",
        "deny-read-rule",
        "deny-tool-rule",
        "deny-tool-rule-with-path",
        "allow-tool-rule",
        "allow-edit-rule",
        "allow-tool-rule-with-path",
        "ask-edit-rule",
        "ask-edit-rule-default-mode",
        "ask-tool-rule",
        "disallowed-tools-flag",
        "allowed-tools-flag",
    ] {
        notebook_more_case(name);
    }
}

/// authorization/notebook-edit-more-print.json: outside the working directories in acceptEdits
/// and bypassPermissions, and the modes bypassPermissions, dontAsk and plan.
#[test]
#[cfg(windows)]
fn print_notebook_edit_modes() {
    for name in [
        "outside-accept-edits",
        "outside-bypass",
        "bypass",
        "dont-ask",
        "plan",
    ] {
        notebook_more_case(name);
    }
}

/// The queued calls of authorization/edit-write-remaining-print.json.
#[cfg(windows)]
const REMAINING_CALLS: [(&str, &str, &str); 5] = [
    (
        "toolu_c08_090301",
        "Write",
        r#"{"file_path": "{root}\\outside\\new.txt", "content": "outside note\n"}"#,
    ),
    (
        "toolu_c08_090302",
        "Edit",
        r#"{"file_path": "{ws}\\existing.txt", "old_string": "old line", "new_string": "edited line"}"#,
    ),
    (
        "toolu_c08_090303",
        "Read",
        r#"{"file_path": "{ws}\\same.txt"}"#,
    ),
    (
        "toolu_c08_090304",
        "Edit",
        r#"{"file_path": "{ws}\\same.txt", "old_string": "same line", "new_string": "same line"}"#,
    ),
    (
        "toolu_c08_090305",
        "MultiEdit",
        r#"{"file_path": "{ws}\\same.txt", "edits": [{"old_string": "same line", "new_string": "multi line"}]}"#,
    ),
];

/// The setup of authorization/edit-write-remaining-print.json.
#[cfg(windows)]
fn remaining_setup() -> Setup {
    Setup {
        trusted: true,
        files: vec![
            ("ws/existing.txt", "old line\n"),
            ("ws/same.txt", "same line\n"),
        ],
        folders: vec!["root/outside"],
        ..Setup::default()
    }
}

/// The queued calls of authorization/write-over-and-edit-failures-print.json.
#[cfg(windows)]
const FAILURE_CALLS: [(&str, &str, &str); 7] = [
    (
        "toolu_c08_080601",
        "Write",
        r#"{"file_path": "{ws}\\unread.txt", "content": "unread replaced\n"}"#,
    ),
    (
        "toolu_c08_080602",
        "Read",
        r#"{"file_path": "{ws}\\existing.txt"}"#,
    ),
    (
        "toolu_c08_080603",
        "Write",
        r#"{"file_path": "{ws}\\existing.txt", "content": "new line\n"}"#,
    ),
    (
        "toolu_c08_080604",
        "Read",
        r#"{"file_path": "{ws}\\multi.txt"}"#,
    ),
    (
        "toolu_c08_080605",
        "Edit",
        r#"{"file_path": "{ws}\\multi.txt", "old_string": "absent text", "new_string": "y = 2"}"#,
    ),
    (
        "toolu_c08_080606",
        "Edit",
        r#"{"file_path": "{ws}\\multi.txt", "old_string": "x = 1", "new_string": "x = 2"}"#,
    ),
    (
        "toolu_c08_080607",
        "Edit",
        r#"{"file_path": "{ws}\\multi.txt", "old_string": "x = 1", "new_string": "x = 2", "replace_all": true}"#,
    ),
];

/// The setup of authorization/write-over-and-edit-failures-print.json.
#[cfg(windows)]
fn failures_setup() -> Setup {
    Setup {
        trusted: true,
        files: vec![
            ("ws/unread.txt", "unread original\n"),
            ("ws/existing.txt", "old line\n"),
            ("ws/multi.txt", "x = 1\nx = 1\n"),
        ],
        ..Setup::default()
    }
}

/// authorization/edit-write-remaining-print.json: a Write of a new file outside the workspace is
/// denied in both modes, acceptEdits accepting writes inside the workspace only, and makes
/// nothing. An Edit of a file the Session never read is no read-first error: the default mode
/// denies it as any write, and acceptEdits runs it, its result without the 'file state is
/// current' note that an Edit after a Read carries. An Edit whose old_string equals its
/// new_string fails its input check before the permission check in both modes, unlisted, and
/// MultiEdit is no tool of this build. The files keep their bytes but for the Edit that ran.
/// Ryuzi adds no reminder to keep the user updated after five silent calls (clearance).
#[test]
#[cfg(windows)]
fn print_edit_and_write_remaining_cases_decide_as_measured() {
    let fixture = common::fixture("authorization/edit-write-remaining-print.json");
    let setup = remaining_setup();
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let expect = &case["expect"];
        let argv = case["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = ToolRun::new(&argv, &setup, |ws| queued(&REMAINING_CALLS, ws));
        assert_p22_case(&run, expect, 0, 6, name);
        let files = &expect["filesAfterExit"];
        for file in ["existing.txt", "same.txt"] {
            assert_eq!(
                fs::read_to_string(run.dirs.workspace.join(file)).unwrap(),
                files[file].str(),
                "{name}: {file}"
            );
        }
        let outside = fs::read_dir(run.dirs.harness().join("outside")).unwrap();
        assert_eq!(outside.count(), 0, "{name}: nothing is made outside");
    }
}

/// sessions/rewind-backups-120x40.json printRun. The Edit runs without checkpointing.
#[test]
#[cfg(windows)]
fn print_edit_keeps_no_rewind_backups_or_records() {
    let setup = Setup {
        files: vec![("ws/notes.txt", "line one\nline two\nline three\n")],
        ..Setup::default()
    };
    let run = ToolRun::new(
        &[
            "-p",
            "Edit the notes.",
            "--output-format",
            "json",
            "--allowedTools",
            "Edit",
        ],
        &setup,
        |ws| {
            queued(
                &[(
                    "toolu_p26_0002",
                    "Edit",
                    r#"{"file_path":"{ws}\\notes.txt","old_string":"line two","new_string":"line 2 edited"}"#,
                )],
                ws,
            )
        },
    );
    assert!(run.output.status.success());
    assert_eq!(
        fs::read_to_string(run.dirs.workspace.join("notes.txt")).unwrap(),
        "line one\nline 2 edited\nline three\n"
    );
    let profile = run.dirs.dir("config");
    assert!(!profile.join("file-history").exists());
    let projects = fs::read_dir(profile.join("projects")).unwrap();
    let journals: Vec<_> = projects
        .flat_map(|p| fs::read_dir(p.unwrap().path()).unwrap())
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "jsonl"))
        .collect();
    assert_eq!(journals.len(), 1);
    assert!(!fs::read_to_string(&journals[0])
        .unwrap()
        .contains("file-history-"));
}

/// A Read shows a CRLF file's lines with LF (fixtures/context/read-tool-results-more-print.json,
/// rx2), and an Edit matches in that text: an old_string with LF line ends is found in a CRLF
/// file, which is saved with CRLF line ends throughout, a CRLF in new_string included. An LF file
/// stays LF and a file the Edit makes holds its new_string as sent (static reading of the
/// comparator's bundle, chunk-z95m62s3.js `lineEndings` and chunk-h8q3eefp.js `!=="CRLF"`; not
/// measured).
#[test]
#[cfg(windows)]
fn print_edit_keeps_the_line_ends_of_its_file() {
    let setup = Setup {
        files: vec![
            ("ws/crlf.txt", "one\r\ntwo\r\nthree\r\n"),
            ("ws/lf.txt", "one\ntwo\nthree\n"),
        ],
        ..Setup::default()
    };
    let argv = [
        "-p",
        "Edit the files.",
        "--output-format",
        "json",
        "--allowedTools",
        "Read,Edit",
    ];
    let run = ToolRun::new(&argv, &setup, |ws| {
        queued(
            &[
                ("toolu_crlf_1", "Read", r#"{"file_path":"{ws}\\crlf.txt"}"#),
                (
                    "toolu_crlf_2",
                    "Edit",
                    r#"{"file_path":"{ws}\\crlf.txt","old_string":"one\ntwo\n","new_string":"1\n2\r\nmore\n"}"#,
                ),
                (
                    "toolu_crlf_3",
                    "Edit",
                    r#"{"file_path":"{ws}\\lf.txt","old_string":"one\ntwo\n","new_string":"1\n2\n"}"#,
                ),
                (
                    "toolu_crlf_4",
                    "Edit",
                    r#"{"file_path":"{ws}\\made.txt","old_string":"","new_string":"a\nb\n"}"#,
                ),
            ],
            ws,
        )
    });
    assert!(run.output.status.success(), "{}", run.stderr());
    assert_eq!(run.requests.len(), 5);
    let ws = &run.dirs.workspace;
    assert_eq!(
        run.tool_results(1)[0]["content"].str(),
        "1\tone\n2\ttwo\n3\tthree\n4\t"
    );
    let current = " (file state is current in your context — no need to Read it back)";
    for (index, file, note) in [
        (2, "crlf.txt", current),
        (3, "lf.txt", ""),
        (4, "made.txt", current),
    ] {
        assert_eq!(
            run.tool_results(index)[0]["content"].str(),
            format!(
                "The file {} has been updated successfully.{note}",
                ws.join(file).display()
            ),
            "{file}"
        );
    }
    for (file, bytes) in [
        ("crlf.txt", "1\r\n2\r\nmore\r\nthree\r\n"),
        ("lf.txt", "1\n2\nthree\n"),
        ("made.txt", "a\nb\n"),
    ] {
        assert_eq!(fs::read_to_string(ws.join(file)).unwrap(), bytes, "{file}");
    }
}

/// authorization/write-over-and-edit-failures-print.json: Edit's input checks come before the
/// permission check. A missing old_string and a non-unique one without replace_all fail alike in
/// both modes, unlisted and changing nothing; the calls that pass them are denied in the default
/// mode and run in acceptEdits, where replace_all replaces every occurrence and says so. Each
/// echoed Edit input carries replace_all first. The first call, a Write over a workspace file the
/// Session never read, is denied in the default mode as any write and runs in acceptEdits, its
/// result the update text with the 'file state is current' note.
#[test]
#[cfg(windows)]
fn print_edit_input_checks_come_before_the_permission_check() {
    let fixture = common::fixture("authorization/write-over-and-edit-failures-print.json");
    let setup = failures_setup();
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let expect = &case["expect"];
        let argv = case["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = ToolRun::new(&argv, &setup, |ws| queued(&FAILURE_CALLS, ws));
        assert_p22_case(&run, expect, 0, 8, name);
        let files = &expect["filesAfterExit"];
        for file in ["unread.txt", "existing.txt", "multi.txt"] {
            assert_eq!(
                fs::read_to_string(run.dirs.workspace.join(file)).unwrap(),
                files[file].str(),
                "{name}: {file}"
            );
        }
        let last = run.bodies().pop().unwrap();
        let edits: Vec<Json> = last["messages"]
            .array()
            .iter()
            .filter(|message| message["role"].str() == "assistant")
            .flat_map(|message| message["content"].array())
            .filter(|block| block.get("name").map(Json::str) == Some("Edit"))
            .cloned()
            .collect();
        assert_eq!(edits.len(), 3, "{name}");
        for edit in &edits {
            assert_eq!(names(&edit["input"])[0], "replace_all", "{name}");
        }
    }
}

/// settings/add-dir-120x40-and-print.json, print-accept-edits-not-added, its first three calls:
/// in acceptEdits, with no folder added, a Write of a new file outside the working directories
/// and a Read of a file there are denied, and an Edit of that file, which the Session never read
/// and may not read without asking, fails its input check before the permission check, unlisted
/// ('File has not been read yet. …'). The fixture's fourth call, a Bash mkdir, is left out.
/// Nothing changes outside.
#[test]
#[cfg(windows)]
fn print_an_unread_edit_outside_fails_before_the_permission_check() {
    let fixture = common::fixture("settings/add-dir-120x40-and-print.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == "print-accept-edits-not-added")
        .unwrap();
    let calls = [
        (
            "toolu_c09_000001",
            "Write",
            r#"{"file_path": "{root}\\extraA\\note.txt", "content": "c09 note\n"}"#,
        ),
        (
            "toolu_c09_000002",
            "Read",
            r#"{"file_path": "{root}\\extraA\\a.txt"}"#,
        ),
        (
            "toolu_c09_000003",
            "Edit",
            r#"{"file_path": "{root}\\extraA\\a.txt", "old_string": "alpha", "new_string": "beta"}"#,
        ),
    ];
    let setup = Setup {
        trusted: true,
        files: vec![("root/extraA/a.txt", "alpha\n")],
        home_is_root: true,
        ..Setup::default()
    };
    let argv = case["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let run = ToolRun::new(&argv, &setup, |ws| queued(&calls, ws));
    assert_eq!(run.stderr(), "");
    assert_eq!(run.code(), Some(0));
    assert_eq!(run.requests.len(), 4);
    let recorded = case["toolResults"].strings();
    for (index, text) in recorded[..3].iter().enumerate() {
        let result = run.tool_results(index + 1).remove(0);
        let text = text.strip_prefix("error: ").unwrap();
        assert_eq!(result["content"].str(), rooted_text(text, &run), "{index}");
        assert!(result["is_error"].bool(), "{index}");
    }
    let result = run.result();
    assert_success(&result, 4, "print-accept-edits-not-added");
    let denied: Vec<String> = result["permission_denials"]
        .array()
        .iter()
        .map(|denied| denied["tool_name"].str().to_owned())
        .collect();
    assert_eq!(denied, case["permissionDenials"].strings()[..2]);
    let extra = run.dirs.harness().join("extraA");
    assert_eq!(fs::read_to_string(extra.join("a.txt")).unwrap(), "alpha\n");
    assert!(!extra.join("note.txt").exists());
}

/// A tool_result that failed, its members in the comparator's order.
fn failed_result(id: &str, text: &str) -> Json {
    Json::Object(vec![
        ("type".into(), Json::String("tool_result".into())),
        ("content".into(), Json::String(text.into())),
        ("is_error".into(), Json::Bool(true)),
        ("tool_use_id".into(), Json::String(id.into())),
    ])
}

/// A tool_result of a call that ran, its members in the comparator's order.
#[cfg(windows)]
fn ran_result(id: &str, text: &str) -> Json {
    Json::Object(vec![
        ("tool_use_id".into(), Json::String(id.into())),
        ("type".into(), Json::String("tool_result".into())),
        ("content".into(), Json::String(text.into())),
    ])
}

/// Runs `calls` in print mode with `--permission-mode {mode}` when a mode is given, and checks
/// the measured outcome: exit 0, no stderr, one request per call and one more, each call's
/// tool_result (`results`, members in order, with the run's paths) and the denials of the
/// calls named in `denied`, their inputs conformed.
fn assert_p22_measured(
    setup: &Setup,
    mode: Option<&str>,
    calls: &[(&str, &str, &str)],
    results: &[Json],
    denied: &[usize],
) -> ToolRun {
    let mut argv = vec!["-p", "Change the files."];
    if let Some(mode) = mode {
        argv.extend(["--permission-mode", mode]);
    }
    argv.extend(["--output-format", "json"]);
    let name = mode.unwrap_or("default");
    let run = ToolRun::new(&argv, setup, |ws| queued(calls, ws));
    assert_eq!(run.stderr(), "", "{name}");
    assert_eq!(run.code(), Some(0), "{name}");
    assert_eq!(run.requests.len(), calls.len() + 1, "{name}");
    for (index, expected) in results.iter().enumerate() {
        assert_eq!(
            run.tool_results(index + 1),
            [rooted_result(expected, &run)],
            "{name}: request {}",
            index + 2
        );
    }
    let result = run.result();
    assert_success(&result, calls.len() as i64 + 1, name);
    let ws = &run.dirs.workspace;
    let denials: Vec<Json> = denied
        .iter()
        .map(|&index| {
            let (id, tool, input) = calls[index];
            let mut input = Json::parse(input);
            if let Json::Object(members) = &mut input {
                if tool == "Edit" {
                    members.push(("replace_all".into(), Json::Bool(false)));
                }
            }
            denial(tool, id, &input_text(&input, &[]), ws)
        })
        .collect();
    assert_eq!(result["permission_denials"], Json::Array(denials), "{name}");
    run
}

/// The two print fixtures' calls in bypassPermissions, which neither fixture has a case for
/// (evidence ff0687ae-07e4-4d0a-95fc-ca48abef8fc2, cases remaining-bypass and failures-bypass,
/// and the parity check d9f504d6-edd5-4b44-b7e2-e21ae4159e55; queued for the tool tests): as acceptEdits,
/// but the Write outside the workspace creates its file, unlisted. Edit's input checks fail as in
/// the other modes, and the Write over a file the Session never read runs as in acceptEdits
/// (evidence 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc, case failures-bypassPermissions, two runs per
/// side with all seven calls).
#[test]
#[cfg(windows)]
fn print_edit_and_write_cases_in_bypass_permissions() {
    let mode = Some("bypassPermissions");
    let no_change =
        "<tool_use_error>No changes to make: old_string and new_string are exactly the \
                     same.</tool_use_error>";
    let results = [
        ran_result(
            "toolu_c08_090301",
            "File created successfully at: {root}\\outside\\new.txt (file state is current in \
             your context — no need to Read it back)",
        ),
        ran_result(
            "toolu_c08_090302",
            "The file {ws}\\existing.txt has been updated successfully.",
        ),
        ran_result("toolu_c08_090303", "1\tsame line\n2\t"),
        failed_result("toolu_c08_090304", no_change),
        failed_result(
            "toolu_c08_090305",
            "<tool_use_error>Error: No such tool available: MultiEdit</tool_use_error>",
        ),
    ];
    let run = assert_p22_measured(&remaining_setup(), mode, &REMAINING_CALLS, &results, &[]);
    let ws = &run.dirs.workspace;
    assert_eq!(
        fs::read_to_string(ws.join("existing.txt")).unwrap(),
        "edited line\n"
    );
    assert_eq!(
        fs::read_to_string(ws.join("same.txt")).unwrap(),
        "same line\n"
    );
    assert_eq!(
        fs::read_to_string(run.dirs.harness().join("outside").join("new.txt")).unwrap(),
        "outside note\n"
    );

    let note = " (file state is current in your context — no need to Read it back)";
    let results = [
        ran_result(
            "toolu_c08_080601",
            &format!("The file {{ws}}\\unread.txt has been updated successfully.{note}"),
        ),
        ran_result("toolu_c08_080602", "1\told line\n2\t"),
        ran_result(
            "toolu_c08_080603",
            &format!("The file {{ws}}\\existing.txt has been updated successfully.{note}"),
        ),
        ran_result("toolu_c08_080604", "1\tx = 1\n2\tx = 1\n3\t"),
        failed_result(
            "toolu_c08_080605",
            "<tool_use_error>String to replace not found in file.\nString: absent \
             text</tool_use_error>",
        ),
        failed_result(
            "toolu_c08_080606",
            "<tool_use_error>Found 2 matches of the string to replace, but replace_all is false. \
             To replace all occurrences, set replace_all to true. To replace only one occurrence, \
             please provide more context to uniquely identify the instance.\nString: x = \
             1</tool_use_error>",
        ),
        ran_result(
            "toolu_c08_080607",
            &format!(
                "The file {{ws}}\\multi.txt has been updated. All occurrences were successfully \
                 replaced.{note}"
            ),
        ),
    ];
    let run = assert_p22_measured(&failures_setup(), mode, &FAILURE_CALLS, &results, &[]);
    let ws = &run.dirs.workspace;
    assert_eq!(
        fs::read_to_string(ws.join("existing.txt")).unwrap(),
        "new line\n"
    );
    assert_eq!(
        fs::read_to_string(ws.join("multi.txt")).unwrap(),
        "x = 2\nx = 2\n"
    );
    assert_eq!(
        fs::read_to_string(ws.join("unread.txt")).unwrap(),
        "unread replaced\n"
    );
}

/// Evidence 1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4 (no fixture yet; queued for the tool tests): a Write's or
/// an Edit's deny rules come before its file is read, in the default mode and bypassPermissions
/// alike. An Edit rule refuses an Edit whatever its old_string would find in the file, and a Read
/// rule refuses an Edit or a Write of a file under it with its own text; each is listed among the
/// denials, and no file changes.
#[test]
fn print_change_deny_rules_come_before_the_file_is_read() {
    let calls = [
        (
            "toolu_p22_100001",
            "Edit",
            r#"{"file_path": "{ws}\\src\\a.txt", "old_string": "zeta", "new_string": "beta"}"#,
        ),
        (
            "toolu_p22_100002",
            "Edit",
            r#"{"file_path": "{ws}\\src\\a.txt", "old_string": "alpha", "new_string": "beta"}"#,
        ),
        (
            "toolu_p22_100003",
            "Edit",
            r#"{"file_path": "{ws}\\secret\\data.txt", "old_string": "secret line", "new_string": "x"}"#,
        ),
        (
            "toolu_p22_100004",
            "Write",
            r#"{"file_path": "{ws}\\secret\\new.txt", "content": "x\n"}"#,
        ),
    ];
    let setup = Setup {
        settings: vec![(
            "user",
            "{\"permissions\": {\"deny\": [\"Edit(src/a.txt)\", \"Read(secret/**)\"]}}\n".into(),
        )],
        trusted: true,
        files: vec![
            ("ws/src/a.txt", "alpha\nalpha\n"),
            ("ws/secret/data.txt", "secret line\n"),
        ],
        ..Setup::default()
    };
    let path_denied =
        "<tool_use_error>File is in a directory that is denied by your permission settings.</tool_use_error>";
    let read_denied = |verb: &str| {
        format!(
            "<tool_use_error>File is covered by a Read deny rule in your permission settings and \
             cannot be {verb}.</tool_use_error>"
        )
    };
    let results = [
        failed_result("toolu_p22_100001", path_denied),
        failed_result("toolu_p22_100002", path_denied),
        failed_result("toolu_p22_100003", &read_denied("edited")),
        failed_result("toolu_p22_100004", &read_denied("written")),
    ];
    for mode in [None, Some("bypassPermissions")] {
        let run = assert_p22_measured(&setup, mode, &calls, &results, &[0, 1, 2, 3]);
        let ws = &run.dirs.workspace;
        assert_eq!(
            fs::read_to_string(ws.join("src").join("a.txt")).unwrap(),
            "alpha\nalpha\n"
        );
        assert_eq!(
            fs::read_to_string(ws.join("secret").join("data.txt")).unwrap(),
            "secret line\n"
        );
        assert!(!ws.join("secret").join("new.txt").exists());
    }
}

/// Evidence 1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4 (no fixture yet; queued for the tool tests): an Edit of a
/// missing file fails its input check with the Read tool's text, and an empty old_string over a
/// file that holds more than whitespace is refused; neither is a denial. An empty old_string
/// makes a missing file or fills a blank one as any write: denied in the default mode, run in
/// acceptEdits, the new file's result carrying the 'file state is current' note and the blank
/// file's, which was never read, none.
#[test]
#[cfg(windows)]
fn print_edit_of_a_missing_file_fails_unless_old_string_is_empty() {
    let calls = [
        (
            "toolu_p22_100005",
            "Edit",
            r#"{"file_path": "{ws}\\zz-missing.txt", "old_string": "x", "new_string": "y"}"#,
        ),
        (
            "toolu_p22_100006",
            "Edit",
            r#"{"file_path": "{ws}\\b.txt", "old_string": "", "new_string": "z"}"#,
        ),
        (
            "toolu_p22_100007",
            "Edit",
            r#"{"file_path": "{ws}\\made.txt", "old_string": "", "new_string": "made\n"}"#,
        ),
        (
            "toolu_p22_100008",
            "Edit",
            r#"{"file_path": "{ws}\\blank.txt", "old_string": "", "new_string": "filled\n"}"#,
        ),
    ];
    let setup = Setup {
        trusted: true,
        files: vec![("ws/b.txt", "beta line\n"), ("ws/blank.txt", "  \n")],
        ..Setup::default()
    };
    let missing = failed_result(
        "toolu_p22_100005",
        "<tool_use_error>File does not exist. Note: your current working directory is \
         {ws}.</tool_use_error>",
    );
    let exists = failed_result(
        "toolu_p22_100006",
        "<tool_use_error>Cannot create new file - file already exists.</tool_use_error>",
    );
    let not_granted = |id: &str, file: &str| {
        failed_result(
            id,
            &format!(
                "Claude requested permissions to write to {{ws}}\\{file}, but you haven't \
                 granted it yet."
            ),
        )
    };
    let results = [
        missing.clone(),
        exists.clone(),
        not_granted("toolu_p22_100007", "made.txt"),
        not_granted("toolu_p22_100008", "blank.txt"),
    ];
    let run = assert_p22_measured(&setup, None, &calls, &results, &[2, 3]);
    let ws = &run.dirs.workspace;
    assert!(!ws.join("made.txt").exists());
    assert_eq!(fs::read_to_string(ws.join("blank.txt")).unwrap(), "  \n");

    let results = [
        missing,
        exists,
        ran_result(
            "toolu_p22_100007",
            "The file {ws}\\made.txt has been updated successfully. (file state is current in \
             your context — no need to Read it back)",
        ),
        ran_result(
            "toolu_p22_100008",
            "The file {ws}\\blank.txt has been updated successfully.",
        ),
    ];
    let run = assert_p22_measured(&setup, Some("acceptEdits"), &calls, &results, &[]);
    let ws = &run.dirs.workspace;
    assert_eq!(fs::read_to_string(ws.join("made.txt")).unwrap(), "made\n");
    assert_eq!(
        fs::read_to_string(ws.join("blank.txt")).unwrap(),
        "filled\n"
    );
    assert_eq!(fs::read_to_string(ws.join("b.txt")).unwrap(), "beta line\n");
}

/// The text of a fixture's result or request with the run's values in place: `{profile}` the
/// profile override, `{projectKey}` the one project folder the run's journal made in it,
/// `{sessionId}` the run's Session, `{temp}` the run's temporary directory, under which Ryuzi's
/// folder is `ryuzi\` where the comparator's is `claude\` (ADR 0019), and `{x*n}` n characters 'x'.
#[cfg(windows)]
fn shell_text(text: &str, run: &ToolRun, session: &str) -> String {
    let projects = run.dirs.dir("config").join("projects");
    let key = fs::read_dir(&projects)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let key = match key.as_slice() {
        [key] => key.clone(),
        other => format!("<project folders {other:?}>"),
    };
    let mut text = text
        .replace("{profile}", &run.dirs.dir("config").to_string_lossy())
        .replace("{projectKey}", &key)
        .replace("{sessionId}", session)
        .replace(
            "{temp}\\claude\\",
            &format!("{}\\ryuzi\\", run.dirs.dir("temp").display()),
        );
    while let Some(at) = text.find("{x*") {
        let end = at + text[at..].find('}').expect("a closing brace");
        let count: usize = text[at + 3..end].parse().expect("a count");
        text.replace_range(at..=end, &"x".repeat(count));
    }
    text
}

/// Checks `actual` against `template`, a text whose random identifiers are taken from `actual`
/// where they stand: `{id9}` and `{taskId}`, 9 lowercase letters and digits, and `{hex16}`, 16
/// lowercase hex digits; an identifier named twice must be the same both times. Returns the
/// identifiers taken, by name.
#[cfg(windows)]
fn matched(template: &str, actual: &str, context: &str) -> Vec<(String, String)> {
    type Shape = (&'static str, usize, fn(char) -> bool);
    let id = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
    let shapes: [Shape; 3] = [("{id9}", 9, id), ("{taskId}", 9, id), ("{hex16}", 16, hex)];
    let mut taken: Vec<(String, String)> = Vec::new();
    let mut expected = String::new();
    let mut rest = template;
    loop {
        let next = shapes
            .iter()
            .filter_map(|shape| rest.find(shape.0).map(|at| (at, shape)))
            .min_by_key(|(at, _)| *at);
        let Some((at, (name, length, fits))) = next else {
            expected.push_str(rest);
            break;
        };
        expected.push_str(&rest[..at]);
        if !actual.starts_with(&expected) {
            break;
        }
        let value: String = actual[expected.len()..].chars().take(*length).collect();
        assert!(
            value.chars().count() == *length && value.chars().all(fits),
            "{context}: {name} in {actual:?}"
        );
        if let Some((_, earlier)) = taken.iter().find(|(taken, _)| taken == name) {
            assert_eq!(&value, earlier, "{context}: {name} twice");
        }
        expected.push_str(&value);
        taken.push((name.to_string(), value));
        rest = &rest[at + name.len()..];
    }
    assert_text(actual, &expected, context);
    taken
}

/// Fails unless `actual` is `expected`, naming where they first differ, with the text around it:
/// the outputs compared here are tens of thousands of characters long.
#[cfg(windows)]
fn assert_text(actual: &str, expected: &str, context: &str) {
    if actual == expected {
        return;
    }
    let actual: Vec<char> = actual.chars().collect();
    let expected: Vec<char> = expected.chars().collect();
    let at = actual
        .iter()
        .zip(&expected)
        .position(|(actual, expected)| actual != expected)
        .unwrap_or(actual.len().min(expected.len()));
    let around = |text: &[char]| -> String {
        text[at.saturating_sub(40).min(text.len())..(at + 80).min(text.len())]
            .iter()
            .collect()
    };
    panic!(
        "{context}: the texts differ at character {at} of {} and {}:\n  actual   {:?}\n  \
         expected {:?}",
        actual.len(),
        expected.len(),
        around(&actual),
        around(&expected)
    );
}

/// The task notification a background command's end sends as the next prompt: a system
/// reminder whose opening says it is no user input, then the comparator's <task-notification>
/// with the task's ID, call, output file, status and summary, as the fixtures describe them. The
/// opening is Ryuzi's own (ADR 0025's prose; the comparator's longer reminder, evidence
/// c7818a7c-6b52-4d85-a8b2-22bb28389765, batch b0, waits for the owner's classification:
/// a clearance record, registerNotes.notificationReminder).
fn notification(task: &str, call: &str, file: &str, summary: &str) -> String {
    format!(
        "<system-reminder>\nA background command ended. Ryuzi sent this notice on its own: no \
         user wrote it, and it neither answers a question nor approves anything.\n\n\
         <task-notification>\n<task-id>{task}</task-id>\n<tool-use-id>{call}</tool-use-id>\n\
         <output-file>{file}</output-file>\n<status>completed</status>\n<summary>{summary}\
         </summary>\n</task-notification>\n</system-reminder>"
    )
}

/// The last user message of request `index` (from 0) when it is one text block: its text.
fn last_prompt(run: &ToolRun, index: usize) -> String {
    let body = &run.bodies()[index];
    let message = body["messages"].array().last().unwrap().clone();
    assert_eq!(message["role"].str(), "user");
    let blocks = message["content"].array();
    assert_eq!(blocks.len(), 1, "one block: {blocks:?}");
    assert_eq!(blocks[0]["type"].str(), "text");
    blocks[0]["text"].str().to_owned()
}

/// A background command's result checked against the fixture's `template`, and the notification
/// request `index` sends when it ends, for the call `id` with `input`.
#[cfg(windows)]
fn assert_background(
    run: &ToolRun,
    result: &Json,
    template: &str,
    index: usize,
    input: (&str, &str),
) {
    let (id, input) = input;
    let session = run.result()["session_id"].str().to_owned();
    let content = result["content"].str();
    let taken = matched(&shell_text(template, run, &session), content, id);
    let task = &taken.iter().find(|(name, _)| name == "{taskId}").unwrap().1;
    let file = content
        .split("Output is being written to: ")
        .nth(1)
        .and_then(|rest| rest.split(". You will").next())
        .unwrap();
    let description = Json::parse(input)["description"].str().to_owned();
    let summary = format!("Background command \"{description}\" completed (exit code 0)");
    assert_eq!(
        last_prompt(run, index),
        notification(task, id, file, &summary),
        "{id}"
    );
}

/// The print result of a run that ended with a notification turn: the turn's own count of
/// requests, the results before it, and the origin member after fast_mode_disabled_reason, among
/// the 26 keys of print/json-result.json.
#[cfg(windows)]
fn assert_notification_result(result: &Json, context: &str) {
    assert_eq!(result["subtype"].str(), "success", "{context}");
    assert!(!result["is_error"].bool(), "{context}");
    assert_eq!(result["num_turns"].integer(), 1, "{context}");
    assert_eq!(result["result"].str(), "Mock reply.", "{context}");
    assert_eq!(result["result_index"].integer(), 1, "{context}");
    assert_eq!(
        result["permission_denials"],
        Json::Array(vec![]),
        "{context}"
    );
    let origin = &result["origin"];
    assert_eq!(names(origin), ["kind", "producer", "runId"], "{context}");
    assert_eq!(origin["kind"].str(), "task-notification", "{context}");
    assert_eq!(origin["producer"].str(), "session-task", "{context}");
    assert!(!origin["runId"].str().is_empty(), "{context}");
    let template = &common::fixture("print/json-result.json")["expected"]["stdoutJsonTemplate"];
    let mut keys = names(template);
    let after = keys
        .iter()
        .position(|key| *key == "fast_mode_disabled_reason")
        .unwrap();
    keys.insert(after + 1, "origin");
    assert_eq!(names(result), keys, "{context}: 27 keys");
}

/// The output of `seq 1 n`: each number on a line of its own.
#[cfg(windows)]
fn seq(n: u32) -> String {
    (1..=n).map(|number| format!("{number}\n")).collect()
}

/// authorization/bash-failures-print.json: with `--allowedTools Bash` every call runs. A nonzero
/// exit is an error result 'Exit code {n}' followed by what the command printed, standard output
/// and standard error as one stream; a timeout ends the command's tree and reports exit code 143;
/// output over 30000 characters is saved in the profile and replaced by a 2 KB preview; a
/// background command returns at once, and print mode waits for it, sends its notification as the
/// next prompt and prints that turn's result. The temporary directory keeps only an empty `ryuzi\`
/// (ADR 0019). The background command's 20 s sleep only takes time and is cut to 1 s (see the
/// clearance).
#[test]
#[cfg(windows)]
fn print_bash_failures_return_the_measured_results() {
    let fixture = common::fixture("authorization/bash-failures-print.json");
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let expect = &case["expect"];
        let id = case["toolUse"]["id"].str();
        let input = case["toolUse"]["input"]
            .to_text()
            .replace("sleep 20;", "sleep 1;");
        let argv = case["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = ToolRun::new(&argv, &setup, |_| one_call(id, "Bash", &input));

        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        assert_eq!(run.stderr(), expect["stderrUtf8"].str(), "{name}");
        let json = run.result();
        let session = json["session_id"].str().to_owned();
        let results = run.tool_results(1);
        let expected = &expect["secondRequestToolResult"];
        assert_eq!(results.len(), 1, "{name}");
        assert_eq!(names(&results[0]), names(expected), "{name}");
        assert_eq!(results[0]["is_error"], expected["is_error"], "{name}");
        let template = expected["content"].str();
        if expect.get("thirdRequest").is_some() {
            assert_eq!(run.requests.len(), 3, "{name}");
            assert_background(&run, &results[0], template, 2, (id, &input));
            assert_notification_result(&json, name);
        } else {
            assert_eq!(run.requests.len(), 2, "{name}");
            let template = template.replace("{previewLines}", &seq(527));
            let taken = matched(
                &shell_text(&template, &run, &session),
                results[0]["content"].str(),
                name,
            );
            assert_success(&json, 2, name);
            if let Some((_, id9)) = taken.iter().find(|(name, _)| name == "{id9}") {
                let saved = shell_text(
                    &format!("{{profile}}\\projects\\{{projectKey}}\\{{sessionId}}\\tool-results\\{id9}.txt"),
                    &run,
                    &session,
                );
                assert_eq!(fs::read(saved).unwrap(), seq(40_000).into_bytes(), "{name}");
            }
        }
        assert!(run.workspace().is_empty(), "{name}");
        assert_eq!(run.dirs.entries("temp"), ["ryuzi/"], "{name}");
    }
}

/// A command that ends its own shell with a signal is a success with what it printed before, as
/// one that ends by `exit 0` is; a last command that a signal ends is an error with the shell's
/// exit code, 128 and the signal's number, after the shell's own line for a signal other than
/// INT (evidence 4f6d4244-58bb-4f89-8879-73d36f3bbe7c, batch s, both products).
#[test]
#[cfg(windows)]
fn print_bash_ended_by_a_signal_returns_the_measured_results() {
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    // From 5.3 on, Bash names the command after the signal.
    let version = in_git_bash("echo ${BASH_VERSINFO[0]}.${BASH_VERSINFO[1]}");
    let (major, minor) = version.split_once('.').unwrap();
    let (major, minor): (u32, u32) = (major.parse().unwrap(), minor.parse().unwrap());
    let terminated = match (major, minor) >= (5, 3) {
        true => "Exit code 143\nsp-before\nTerminated                 bash -c 'kill -TERM $$'",
        false => "Exit code 143\nsp-before\nTerminated",
    };
    let cases = [
        (
            "echo sp-before; kill -INT $$; echo sp-after",
            false,
            "sp-before",
        ),
        (
            "echo sp-before; kill -TERM $$; echo sp-after",
            false,
            "sp-before",
        ),
        ("kill -TERM $$", false, "(Bash completed with no output)"),
        ("echo sp-before; bash -c 'kill -TERM $$'", true, terminated),
        (
            "echo sp-before; bash -c 'kill -INT $$'",
            true,
            "Exit code 130\nsp-before",
        ),
        ("echo sp-before; exit 130", true, "Exit code 130\nsp-before"),
    ];
    let argv = [
        "-p",
        "Run the command.",
        "--allowedTools",
        "Bash",
        "--output-format",
        "json",
    ];
    for (command, is_error, content) in cases {
        let input = format!(r#"{{"command": "{command}", "description": "Run the case"}}"#);
        let run = ToolRun::new(&argv, &setup, |_| {
            one_call("toolu_signal_000001", "Bash", &input)
        });

        assert_eq!(run.code(), Some(0), "{command}: {}", run.stderr());
        let results = run.tool_results(1);
        assert_eq!(results.len(), 1, "{command}");
        assert_eq!(results[0]["content"].str(), content, "{command}");
        assert_eq!(results[0]["is_error"].bool(), is_error, "{command}");
    }
}

/// The command's first word is `sleep`, so that print mode ends it at its timeout instead of
/// moving it to the background (fixtures/background/bg-switch-auto-print.json moves any other).
#[test]
#[cfg(windows)]
fn print_bash_timeout_ends_descendants_and_releases_the_callers_pipes() {
    let (out, seconds) = timed_out_tree(false);
    let end = format!(r"Exit code 143\nCommand timed out after {seconds}s");
    assert!(out.contains(&end), "{out}");
}

#[test]
#[cfg(windows)]
fn print_background_bash_timeout_ends_descendants() {
    let (out, _) = timed_out_tree(true);
    assert!(out.contains("task_notification"), "{out}");
}

/// What a run printed whose command had its processes up when its timeout ended them, and that
/// timeout in seconds. The timeout counts from the start of Git Bash, and on GitHub's runner the
/// processes once were not up 3 s later. Such a run shows nothing about their end, so the next
/// one has more time. A run that had them up is never repeated.
#[cfg(windows)]
fn timed_out_tree(background: bool) -> (String, u64) {
    for seconds in [3, 10, 30] {
        let (out, up) = tree_at_timeout(background, seconds);
        if up {
            return (out, seconds);
        }
        eprintln!("no processes after {seconds} s: {out}");
    }
    panic!("no run had both processes up at its timeout");
}

/// Like the Python alias in the incident, the PowerShell App Execution Alias can start
/// outside Bash's job. Its child waits on stdin until killed. Bound that wait even on a
/// broken build. Without the alias, exercise ordinary job inheritance with Windows PowerShell.
/// Returns what the run printed, and whether both processes were up at the timeout.
#[cfg(windows)]
fn tree_at_timeout(background: bool, seconds: u64) -> (String, bool) {
    use std::io::Read;
    use std::sync::mpsc;
    use std::thread;

    let _turn = git_bash_turn();
    let dirs = FreshDirs::new();
    let mut alias = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
        .join("Microsoft/WindowsApps/pwsh.exe");
    if !alias.is_file() {
        alias = PathBuf::from(std::env::var_os("SystemRoot").unwrap())
            .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    }
    // Longer than the timeout, so that the child does not end by itself first.
    let wait = (seconds + 9) * 1000;
    let command = format!(
        r#"sleep 0; "$TEST_SHELL" -NoProfile -NonInteractive -NoLogo -Command '
$start = [Diagnostics.ProcessStartInfo]::new("$env:SystemRoot/System32/findstr.exe", "marker")
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardInput = $true
$child = [Diagnostics.Process]::Start($start)
[IO.File]::WriteAllText("pids", "$PID $($child.Id)")
$child.WaitForExit({wait})
$child.StandardInput.Close()'"#
    );
    let input =
        json!({"command":command, "timeout":seconds * 1000, "run_in_background":background});
    let queue = dirs.harness().join("tree.sse");
    fs::write(
        &queue,
        tool_use_script("msg_tree", "toolu_tree", "Bash", &input.to_string()),
    )
    .unwrap();
    let mock =
        MockProvider::start_with(dirs.harness(), &["--queue-events", queue.to_str().unwrap()]);
    let mut child = dirs
        .command(&[
            "-p",
            "Run the command.",
            "--output-format",
            "stream-json",
            "--verbose",
            "--permission-mode",
            "bypassPermissions",
        ])
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", MODEL)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard())
        .env("TEST_SHELL", alias.to_string_lossy().replace('\\', "/"))
        .env("POWERSHELL_TELEMETRY_OPTOUT", "1")
        .env("POWERSHELL_UPDATECHECK", "Off")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    fn drain(mut pipe: impl Read + Send + 'static) -> mpsc::Receiver<String> {
        let (send, recv) = mpsc::channel();
        thread::spawn(move || {
            let mut output = String::new();
            pipe.read_to_string(&mut output).unwrap();
            let _ = send.send(output);
        });
        recv
    }
    let stdout = drain(child.stdout.take().unwrap());
    let stderr = drain(child.stderr.take().unwrap());
    let status = child.wait().unwrap();
    let out = stdout.recv_timeout(Duration::from_secs(2));
    let err = stderr.recv_timeout(Duration::from_secs(2));
    // The command writes the file once both processes run.
    let pids = fs::read_to_string(dirs.workspace.join("pids")).unwrap_or_default();
    let alive: Vec<u32> = pids
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .filter(|pid| !ryuzi_engine::adapters::output::process::gone(*pid))
        .collect();
    assert!(
        alive.is_empty() && out.is_ok() && err.is_ok(),
        "pids={pids} alive={alive:?} stdout EOF={} stderr EOF={}",
        out.is_ok(),
        err.is_ok()
    );
    assert!(status.success(), "{err:?}");
    (out.unwrap(), pids.split_whitespace().count() == 2)
}

/// authorization/bash-process-control-print.json: a timeout above the 600000 ms maximum is
/// accepted, standard error alone comes back as the result, the output limit is 30000
/// characters, a first `sleep N` of 25 s or more is refused before it runs unless it runs in the
/// background, print mode waits for a background command and prints its notification turn's
/// result, and with BASH_DEFAULT_TIMEOUT_MS and BASH_MAX_TIMEOUT_MS set, a call that needs no rule
/// has its timeout cut to the maximum. The long sleeps' two waits that only take time are cut
/// ('sleep 24.5' to 'sleep 0.5', the background 'sleep 25' to 'sleep 1'; see the clearance).
#[test]
#[cfg(windows)]
fn print_bash_process_control_returns_the_measured_results() {
    let fixture = common::fixture("authorization/bash-process-control-print.json");
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let expect = &case["expect"];
        let mut setup = Setup {
            trusted: true,
            ..Setup::default()
        };
        if let Some(Json::Object(variables)) = case.get("environment") {
            for (variable, value) in variables {
                let variable: &'static str = match variable.as_str() {
                    "BASH_DEFAULT_TIMEOUT_MS" => "BASH_DEFAULT_TIMEOUT_MS",
                    "BASH_MAX_TIMEOUT_MS" => "BASH_MAX_TIMEOUT_MS",
                    other => panic!("{name}: no variable {other}"),
                };
                setup.env.push((variable, value.str().to_owned()));
            }
        }
        let calls: Vec<(String, String)> = case["calls"]
            .array()
            .iter()
            .map(|call| {
                let id = call["id"].str().to_owned();
                let input = call["input"].to_text();
                let input = match id.as_str() {
                    "toolu_c08_090509" => input.replace("sleep 24.5", "sleep 0.5"),
                    "toolu_c08_090510" => input.replace("sleep 25", "sleep 1"),
                    _ => input,
                };
                (id, input)
            })
            .collect();
        let argv = case["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = ToolRun::new(&argv, &setup, |_| {
            calls
                .iter()
                .flat_map(|(id, input)| one_call(id, "Bash", input))
                .collect()
        });

        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        assert_eq!(run.stderr(), expect["stderrUtf8"].str(), "{name}");
        let json = run.result();
        let session = json["session_id"].str().to_owned();
        let expected = expect["toolResults"].array();
        let background = expect.get("sixthRequest").is_some();
        let requests = calls.len() + 1 + usize::from(background);
        assert_eq!(run.requests.len(), requests, "{name}");
        for (index, expected) in expected.iter().enumerate() {
            let id = expected["tool_use_id"].str();
            let results = run.tool_results(index + 1);
            assert_eq!(results.len(), 1, "{name}: {id}");
            assert_eq!(names(&results[0]), names(expected), "{name}: {id}");
            assert_eq!(results[0]["is_error"], expected["is_error"], "{name}: {id}");
            let template = expected["content"].str();
            if calls[index].1.contains("run_in_background") {
                assert_background(
                    &run,
                    &results[0],
                    template,
                    requests - 1,
                    (id, &calls[index].1),
                );
                continue;
            }
            let taken = matched(
                &shell_text(template, &run, &session),
                results[0]["content"].str(),
                &format!("{name}: {id}"),
            );
            if let Some((_, id9)) = taken.iter().find(|(name, _)| name == "{id9}") {
                let saved = shell_text(
                    &format!("{{profile}}\\projects\\{{projectKey}}\\{{sessionId}}\\tool-results\\{id9}.txt"),
                    &run,
                    &session,
                );
                assert_eq!(
                    fs::read(saved).unwrap(),
                    "x".repeat(30_001).into_bytes(),
                    "{name}"
                );
            }
        }
        match background {
            true => assert_notification_result(&json, name),
            false => {
                let turns = expect["stdoutJson"]["num_turns"].integer();
                assert_success(&json, turns, name);
            }
        }
        // The conversation keeps a Bash input in the order command, description, timeout,
        // run_in_background, whatever order it was streamed in.
        if case.get("environment").is_some() {
            assert_eq!(
                names(&run.echoed_input(1)),
                ["command", "description", "timeout"],
                "{name}"
            );
        }
        assert!(run.workspace().is_empty(), "{name}");
        assert_eq!(run.dirs.entries("temp"), ["ryuzi/"], "{name}");
    }
}

/// A background command that ends while its Turn still runs is announced within that Turn, as
/// the comparator does in the parity check of 3dbc2f3 (evidence
/// 59e84004-62b1-43e6-8509-a3f22015d2aa, o19, 2 of 2 runs: a background echo, then a foreground
/// 'sleep 3; echo'; not in a fixture yet, queued for the tool tests). The request after the foreground call's
/// result carries, after it, a system message whose one text block, with the cache marker, is the
/// notification without its system reminder; no notification turn follows, and the run prints
/// the Turn's result: num_turns 3, result_index 0, no origin. Here the background command waits
/// for a file the foreground call writes, so that it cannot end before that call starts, and the
/// foreground call waits for the file the background command writes, then 2 s, so that the end
/// falls within it.
#[test]
fn print_a_background_commands_end_during_its_turn_is_sent_within_it() {
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    let background = "{\"command\": \"until [ -f fg-started ]; do sleep 0.1; done; echo \
                      p24-bg-first > bg-done\", \"description\": \"Echo in the background\", \
                      \"run_in_background\": true}";
    let foreground = bash_input(
        "touch fg-started; until [ -f bg-done ]; do sleep 0.1; done; sleep 2; echo p24-fg",
        "Wait in the foreground",
    );
    let argv = [
        "-p",
        "Run the commands.",
        "--allowedTools",
        "Bash",
        "--output-format",
        "json",
    ];
    let run = ToolRun::new(&argv, &setup, |_| {
        let mut scripts = one_call("toolu_p24_bg", "Bash", background);
        scripts.extend(one_call("toolu_p24_fg", "Bash", &foreground));
        scripts
    });

    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.stderr(), "");
    assert_eq!(run.requests.len(), 3, "no notification turn");
    let started = run.tool_results(1);
    let content = started[0]["content"].str();
    let task = content
        .strip_prefix("Command running in background with ID: ")
        .and_then(|rest| rest.split('.').next())
        .unwrap();
    let file = content
        .split("Output is being written to: ")
        .nth(1)
        .and_then(|rest| rest.split(". You will").next())
        .unwrap();
    let summary = "Background command \"Echo in the background\" completed (exit code 0)";
    let reminder = notification(task, "toolu_p24_bg", file, summary);
    let notice = reminder
        .strip_prefix("<system-reminder>\n")
        .and_then(|rest| rest.strip_suffix("\n</system-reminder>"))
        .unwrap();
    let messages = run.bodies()[2]["messages"].array().to_vec();
    let [.., results, last] = messages.as_slice() else {
        panic!("{messages:?}");
    };
    assert_eq!(results["role"].str(), "user");
    let result = &results["content"].array()[0];
    assert_eq!(
        names(result),
        ["tool_use_id", "type", "content", "is_error"]
    );
    assert_eq!(result["tool_use_id"].str(), "toolu_p24_fg");
    assert_eq!(result["content"].str(), "p24-fg");
    assert_eq!(last["role"].str(), "system");
    let blocks = last["content"].array();
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    assert_eq!(names(&blocks[0]), ["type", "text", "cache_control"]);
    assert_eq!(blocks[0]["type"].str(), "text");
    assert_eq!(blocks[0]["text"].str(), notice);
    assert_eq!(blocks[0]["cache_control"]["type"].str(), "ephemeral");
    let json = run.result();
    assert_success(&json, 3, "an end within the Turn");
    assert_eq!(json["result_index"].integer(), 0);
    assert!(json.get("origin").is_none());
    assert_eq!(run.workspace(), ["bg-done", "fg-started"]);
    assert_eq!(run.dirs.entries("temp"), ["ryuzi/"]);
}

/// TaskStop's print cases, replayed in stream-json with the packaged binary against the mock:
/// fixtures/background/bg-unknown-stop-print.json, background-task-stop-print.json,
/// bk-stop-print.json, bk-stop-shellid-print.json and bk-stop-ended-print.json. Ryuzi loads
/// TaskStop through ToolSearch as any deferred tool (a definition text, then an ordinary
/// definition; not the comparator's tool_reference and defer_loading). Its stream-json writes the
/// recorded task records for a start and for every end, and once the run's Turn has ended waits
/// for the commands still running and sends each end's notification in a Turn of its own, as the
/// background starts and reads recorded (bg-start-1-print.json, bg-start-2-print.json and
/// background-task-read-print.json, replayed here too). The recordings' held replies are the
/// mock's `--tick-ms`, with a command that waits for a hook where its end must fall.
mod task_stop {
    use super::*;

    /// The members of an error result as Ryuzi sends one that did not run.
    const ERROR_MEMBERS: [&str; 4] = ["type", "content", "is_error", "tool_use_id"];

    /// The mock script of a recorded queue entry: its tool use, its input passed through `edit`,
    /// or its text.
    fn script(n: usize, entry: &Json, edit: &dyn Fn(String) -> String) -> String {
        let message = format!("msg_task_stop_{n}");
        match entry.get("queuedToolUse") {
            Some(call) => tool_use_script(
                &message,
                call["id"].str(),
                call["name"].str(),
                &edit(call["input"].to_text()),
            ),
            None => common::mock::text_script(&message, entry["text"].str()),
        }
    }

    /// A trusted workspace whose local settings hold the recorded `permissions`.
    fn setup(permissions: &Json) -> Setup {
        let mut setup = Setup {
            trusted: true,
            ..Setup::default()
        };
        let local = format!("{{\"permissions\":{}}}", permissions.to_text());
        setup.settings.push(("local", local));
        setup
    }

    /// The user settings that run `bash ../{script}`, the probe root's script, before each call
    /// of `tool`.
    fn hooked(setup: &mut Setup, hooks: &[(&str, &str, String)]) {
        let mut matchers = Vec::new();
        for (tool, script, body) in hooks {
            setup
                .contents
                .push((format!("root/{script}"), body.as_bytes().to_vec()));
            matchers.push(json!({"matcher":tool,
                "hooks":[{"type":"command","command":format!("bash ../{script}")}]}));
        }
        let user = json!({"hooks":{"PreToolUse":matchers}});
        setup.settings.push(("user", user.to_string()));
    }

    /// A PreToolUse hook that puts the ID of the last background command the transcript names
    /// into the call's `member`, as the recordings' mock put it in place of __BGID__.
    fn fill(member: &str) -> String {
        format!(
            r#"input=$(cat)
transcript=$(printf '%s' "$input" | sed -e 's/.*"transcript_path": *"//' -e 's/".*//' -e 's/\\\\/\\/g')
if command -v cygpath >/dev/null; then transcript=$(cygpath -u "$transcript"); fi
id=$(grep -o 'background with ID: b[a-z0-9]*' "$transcript" | tail -n 1 | sed 's/.*ID: //')
printf '{{"hookSpecificOutput":{{"hookEventName":"PreToolUse","permissionDecision":"allow","updatedInput":{{"{member}":"%s"}}}}}}' "$id"
"#
        )
    }

    /// Runs the recorded `argv` against the mock answering with `queue` in order.
    fn replay(
        argv: &Json,
        setup: &Setup,
        queue: &[Json],
        edit: &dyn Fn(String) -> String,
    ) -> ToolRun {
        let argv = argv.strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = ToolRun::new(&argv, setup, |_| {
            queue
                .iter()
                .enumerate()
                .map(|(n, entry)| script(n, entry, edit))
                .collect()
        });
        assert_eq!(run.code(), Some(0), "{}", run.stderr());
        assert_eq!(run.stderr(), "");
        run
    }

    fn records(run: &ToolRun) -> Vec<Json> {
        run.stdout().lines().map(Json::parse).collect()
    }

    /// The run's result: its last stream-json record.
    fn result(run: &ToolRun) -> Json {
        records(run).pop().unwrap()
    }

    /// Each record as the fixtures list it: its type, and its subtype after a slash.
    fn kinds(records: &[Json]) -> Vec<String> {
        records
            .iter()
            .map(|record| match record.get("subtype") {
                Some(subtype) => format!("{}/{}", record["type"].str(), subtype.str()),
                None => record["type"].str().to_owned(),
            })
            .collect()
    }

    /// The members the read and stop recordings leave out of their task records: the volatile ones
    /// and the times (background-task-read-print.json and background-task-stop-print.json,
    /// normalizations).
    const UNTIMED: [&str; 6] = [
        "uuid",
        "session_id",
        "written_at",
        "start_time",
        "end_time",
        "duration_ms",
    ];

    /// Checks each recorded task record against the stdout record at its 1-based place (`index`
    /// or `stdoutRecord`): the same members in the same order and the same values, but for the
    /// members `ignored` leaves out; `{taskId}`, the output path and `{runId}` stand for the
    /// background command's ID, its output file and one run ID, the same in every record, which
    /// is returned; `{epochMs}` and a duration are any whole number.
    fn assert_task_records(
        records: &[Json],
        recorded: &[Json],
        ignored: &[&str],
        (task, file): (&str, &str),
    ) -> String {
        let mut run = None;
        for entry in recorded {
            let at = entry.get("index").or_else(|| entry.get("stdoutRecord"));
            let at = at.unwrap().integer() as usize - 1;
            let expected = entry
                .get("record")
                .cloned()
                .unwrap_or_else(|| without(entry, "index"));
            let context = format!("stdout record {}", at + 1);
            let mut like = Like {
                ignored,
                task,
                file,
                run: &mut run,
            };
            let actual = &records[at];
            if expected["type"].str() != "user" {
                like.check(actual, &expected, &context);
                continue;
            }
            // A user record is recorded by its result block's ID and flag and by its
            // tool_use_result.
            let (block, recorded) = (&actual["message"]["content"][0], &expected["message"]);
            for key in ["type", "tool_use_id", "is_error"] {
                assert_eq!(block[key], recorded["content"][0][key], "{context}: {key}");
            }
            let used = &expected["tool_use_result"];
            like.check(&actual["tool_use_result"], used, &context);
        }
        run.expect("a run ID")
    }

    /// What a recorded value's placeholders stand for in a run.
    struct Like<'a> {
        ignored: &'a [&'a str],
        task: &'a str,
        file: &'a str,
        run: &'a mut Option<String>,
    }

    impl Like<'_> {
        fn check(&mut self, actual: &Json, expected: &Json, context: &str) {
            match expected {
                Json::Object(members) => {
                    let kept = |names: Vec<&str>| -> Vec<String> {
                        names
                            .into_iter()
                            .filter(|name| !self.ignored.contains(name))
                            .map(str::to_owned)
                            .collect()
                    };
                    let wanted = kept(members.iter().map(|(name, _)| name.as_str()).collect());
                    assert_eq!(kept(names(actual)), wanted, "{context}: members");
                    for (name, value) in members {
                        let context = format!("{context}: {name}");
                        match name.as_str() {
                            "duration_ms" => {
                                assert!(actual["duration_ms"].integer() >= 0, "{context}")
                            }
                            name if self.ignored.contains(&name) => {}
                            name => self.check(&actual[name], value, &context),
                        }
                    }
                }
                Json::Array(items) => {
                    let actual = actual.array();
                    assert_eq!(actual.len(), items.len(), "{context}: {actual:?}");
                    for (actual, item) in actual.iter().zip(items) {
                        self.check(actual, item, context);
                    }
                }
                Json::String(text) if text == "{taskId}" => {
                    assert_eq!(actual.str(), self.task, "{context}")
                }
                Json::String(text) if text.ends_with("{taskId}.output") => {
                    assert_eq!(actual.str(), self.file, "{context}")
                }
                Json::String(text) if text == "{epochMs}" => {
                    assert!(actual.integer() > 0, "{context}")
                }
                Json::String(text) if text == "{runId}" => match self.run.as_deref() {
                    Some(run) => assert_eq!(actual.str(), run, "{context}"),
                    None => *self.run = Some(actual.str().to_owned()),
                },
                _ => assert_eq!(actual, expected, "{context}"),
            }
        }
    }

    /// A recorded `toolUseResult` with the run's background command ID and output file.
    fn background_result(recorded: &Json, (task, file): (&str, &str)) -> Json {
        let text = recorded.to_text().replace("{taskId}", task);
        let mut used = Json::parse(&text);
        if let Json::Object(members) = &mut used {
            for (name, value) in members {
                if name == "backgroundOutputPath" {
                    *value = Json::String(file.to_owned());
                }
            }
        }
        used
    }

    /// The stdout user record of the call `id`'s result. A foreground sub-agent's prompt is a
    /// user record too, a text block with no tool_use_id
    /// (fixtures/print/forward-subagent-text.json).
    fn user_record<'a>(records: &'a [Json], id: &str) -> &'a Json {
        records
            .iter()
            .find(|record| {
                record["type"].str() == "user"
                    && record["message"]["content"][0]
                        .get("tool_use_id")
                        .map(Json::str)
                        == Some(id)
            })
            .unwrap_or_else(|| panic!("no user record for {id}"))
    }

    /// The run's results against the recorded ones' stable members, in order; a notification
    /// Turn's origin names the run of the task whose end started it, `run`.
    fn assert_results(records: &[Json], recorded: &[Json], run: &str) {
        let results: Vec<&Json> = records
            .iter()
            .filter(|record| record["type"].str() == "result")
            .collect();
        assert_eq!(results.len(), recorded.len());
        for (at, (result, recorded)) in results.iter().zip(recorded).enumerate() {
            for key in [
                "subtype",
                "is_error",
                "result",
                "num_turns",
                "stop_reason",
                "permission_denials",
            ] {
                assert_eq!(result[key], recorded[key], "result {at}: {key}");
            }
            assert_eq!(result["result_index"].integer(), at as i64);
            match recorded.get("origin") {
                Some(origin) => {
                    assert_eq!(names(&result["origin"]), names(origin));
                    assert_eq!(result["origin"]["kind"], origin["kind"]);
                    assert_eq!(result["origin"]["producer"], origin["producer"]);
                    assert_eq!(result["origin"]["runId"].str(), run);
                }
                None => assert!(result.get("origin").is_none(), "result {at}"),
            }
        }
    }

    /// A PreToolUse hook that leaves the call as it is and puts the file `go` in the workspace,
    /// which a replayed background command waits for before it ends, so that its end comes while
    /// the request after the hooked call is out (the recordings' held replies).
    fn release() -> String {
        "cat > /dev/null\ntouch go\n".to_owned()
    }

    /// A command that waits for the file of [`release`] or [`Setup::go_at`], then half a second,
    /// then runs `rest`. Without the file after 30 s it exits 1, so that a hook that failed cannot
    /// hang the run.
    fn released(rest: &str) -> String {
        format!(
            "for i in {{1..300}}; do [ -f go ] && break; sleep 0.1; done; [ -f go ] || exit 1; \
             sleep 0.5; {rest}"
        )
    }

    /// A workspace script that waits until the mock's log, beside the workspace, holds the
    /// record its arguments name: `request N`, the Nth request. It exits 0 then, or 1 after 30 s,
    /// so that it cannot hang the run.
    const AWAIT_LOG: &str = r#"case $1 in
  request) pattern="\"type\":\"request\",\"seq\":$2," ;;
  *) exit 2 ;;
esac
for i in $(seq 300); do
  grep -q "$pattern" ../mock.jsonl 2>/dev/null && exit 0
  sleep 0.1
done
exit 1
"#;

    /// Puts [`AWAIT_LOG`] in the workspace as `await-log.sh`.
    fn await_log(setup: &mut Setup) {
        let script = ("ws/await-log.sh".to_owned(), AWAIT_LOG.as_bytes().to_vec());
        setup.contents.push(script);
    }

    /// The tool_result for `id` that request `index` (from 0) sends, without its cache marker.
    fn sent_result(run: &ToolRun, index: usize, id: &str) -> Json {
        let body = &run.bodies()[index];
        let found = body["messages"]
            .array()
            .iter()
            .filter_map(|message| match &message["content"] {
                Json::Array(blocks) => Some(blocks.clone()),
                _ => None,
            })
            .flatten()
            .find(|block| block["type"].str() == "tool_result" && block["tool_use_id"].str() == id);
        without(
            &found.unwrap_or_else(|| panic!("no result for {id}")),
            "cache_control",
        )
    }

    /// The toolUseResult the Session's journal keeps for the call `id`, if any.
    fn journaled(run: &ToolRun, id: &str) -> Option<Json> {
        let session = result(run)["session_id"].str().to_owned();
        let path = run
            .dirs
            .entries("config")
            .into_iter()
            .find(|path| path.ends_with(&format!("{session}.jsonl")))
            .unwrap();
        let text = fs::read_to_string(run.dirs.dir("config").join(path)).unwrap();
        text.lines().map(Json::parse).find_map(|record| {
            let Json::Array(blocks) = record.get("message")?.get("content")? else {
                return None;
            };
            let block = blocks.first()?;
            (block.get("tool_use_id").map(Json::str) == Some(id))
                .then(|| record.get("toolUseResult").cloned())
                .flatten()
        })
    }

    /// The background command request 2 reports started: its ID and output file.
    fn started(run: &ToolRun, call: &str) -> (String, String) {
        started_in(run, 1, call)
    }

    /// The background command request `index` (from 0) reports the call `call` started: its ID
    /// and output file.
    fn started_in(run: &ToolRun, index: usize, call: &str) -> (String, String) {
        let content = sent_result(run, index, call)["content"].str().to_owned();
        let rest = content
            .strip_prefix("Command running in background with ID: ")
            .unwrap();
        let (id, rest) = rest.split_once(". Output is being written to: ").unwrap();
        let file = rest.split(". You will").next().unwrap();
        (id.to_owned(), file.to_owned())
    }

    /// The run's result against the recorded first result's stable members.
    fn assert_result(run: &ToolRun, recorded: &Json, context: &str) {
        let result = result(run);
        for key in [
            "subtype",
            "is_error",
            "result",
            "num_turns",
            "stop_reason",
            "permission_denials",
        ] {
            assert_eq!(result[key], recorded[key], "{context}: {key}");
        }
    }

    /// bg-unknown-stop-print.json: TaskStop, loaded by ToolSearch, on an ID with no task runs
    /// without a question, answers the error naming the ID, lists no denial, and the journal
    /// keeps the error's text.
    #[test]
    fn bg_unknown_stop_print() {
        let fixture = common::fixture("background/bg-unknown-stop-print.json");
        let expected = &fixture["expected"];
        let seeded =
            Json::parse(fixture["seededFiles"]["{ws}\\.claude\\settings.local.json"].str());
        let queue = fixture["provider"]["queueEvents"].array();
        let run = replay(
            &fixture["argv"],
            &setup(&seeded["permissions"]),
            queue,
            &|i| i,
        );

        assert_eq!(
            run.requests.len() as i64,
            expected["providerRequests"].integer()
        );
        let offered = run.offered();
        assert!(!offered[0].iter().any(|name| name == "TaskStop"));
        assert!(offered[1].iter().any(|name| name == "TaskStop"));
        assert!(offered[2].iter().any(|name| name == "TaskStop"));
        let recorded = &expected["toolResults"][1];
        let result = sent_result(&run, 2, "tu_bg_ustop_2");
        assert_eq!(names(&result), ERROR_MEMBERS);
        assert_eq!(result["content"], recorded["content"]);
        assert_eq!(result["is_error"], recorded["is_error"]);
        assert_eq!(kinds(&records(&run)), expected["stdoutSequence"].strings());
        assert_result(&run, &expected["resultRecords"][0], "bg-unknown-stop");
        assert_eq!(
            journaled(&run, "tu_bg_ustop_2"),
            Some(expected["journal"]["toolUseResults"][1]["value"].clone())
        );
    }

    /// background-task-stop-print.json: TaskStop on the placeholder ID, by task_id and by
    /// shell_id, beside a running and an ended command, answers that no task has it; an empty
    /// input is refused as missing task_id; each journal keeps the error's text. The recorded
    /// PreToolUse hooks, Python scripts that never ran for TaskStop there, are left out. In
    /// bs-stop and bs-stop-shellid the command, cut to one tick, waits for a TaskStop hook that
    /// changes nothing, and the mock holds each event 400 ms, so that the command ends while the
    /// last request is out, as the recordings' held reply let it: stdout has the recorded records,
    /// the end's before that reply's, the journal and the start's user record the start's object,
    /// and the end's notification starts a Turn of its own. In bs-stop-ended, with each event held
    /// 500 ms, the quick command ends within the Turn, whose next request carries its notice; the
    /// comparator's command ended before the Bash call's user record, while a PostToolUse hook ran
    /// that Ryuzi does not run for a background start, so there the records' order is not
    /// compared.
    #[test]
    fn background_task_stop_print() {
        let fixture = common::fixture("background/background-task-stop-print.json");
        for case in fixture["cases"].array() {
            let name = case["name"].str();
            let expect = &case["expect"];
            let permissions = &case["seeded"]["{ws}\\.claude\\settings.local.json"]["permissions"];
            let mut setup = setup(permissions);
            let held = matches!(name, "bs-stop" | "bs-stop-shellid");
            if held {
                hooked(&mut setup, &[("TaskStop", "release.sh", release())]);
                setup.mock.extend(["--tick-ms", "400"]);
            } else if name == "bs-stop-ended" {
                // As the recording's held ToolSearch reply, so that the quick command ends
                // within the Turn.
                setup.mock.extend(["--tick-ms", "500"]);
            }
            let ticks = "for i in 1 2 3 4 5 6; do echo TICK_$i; sleep 1; done";
            let run = replay(&case["argv"], &setup, case["queue"].array(), &|input| {
                input.replace(ticks, &released("echo TICK_1"))
            });

            let stdout = &expect["stdout"];
            assert_eq!(
                run.requests.len() as i64,
                expect["providerRequests"].integer(),
                "{name}"
            );
            let records = records(&run);
            let mut run_id = String::new();
            if held {
                let call = case["queue"][0]["queuedToolUse"]["id"].str();
                let started = started(&run, call);
                let started = (started.0.as_str(), started.1.as_str());
                let recorded = stdout["taskRecords"].array();
                run_id = assert_task_records(&records, recorded, &UNTIMED, started);
                let used = &user_record(&records, call)["tool_use_result"];
                assert_eq!(journaled(&run, call).as_ref(), Some(used), "{name}");
            }
            if name != "bs-stop-ended" {
                assert_eq!(kinds(&records), stdout["sequence"].strings(), "{name}");
            }
            assert_results(&records, stdout["resultRecords"].array(), &run_id);
            let recorded = expect["toolResults"].array().last().unwrap();
            let id = recorded["tool_use_id"].str();
            let result = sent_result(
                &run,
                recorded["firstSeenRequest"].integer() as usize - 1,
                id,
            );
            assert_eq!(names(&result), ERROR_MEMBERS);
            assert_eq!(result["content"], recorded["content"], "{name}");
            assert_eq!(result["is_error"], recorded["is_error"], "{name}");
            let journal = expect["journal"]["toolUseResults"].array().last().unwrap();
            assert_eq!(
                journaled(&run, id),
                Some(journal["toolUseResult"]["value"].clone()),
                "{name}"
            );
        }
    }

    /// bk-stop-print.json and bk-stop-shellid-print.json: TaskStop with the ID the Bash result
    /// gave, under `member`, stops the running command. Its result is the recorded object as text
    /// with no is_error member, stdout reports the task killed, its notification stopped and no
    /// background command left before the call's user record, the journal keeps the object, and
    /// no request carries a notification for it. A PreToolUse hook puts the ID in, as the
    /// recordings' mock did.
    fn stops_the_running_command(fixture: &str, member: &str) {
        let fixture = common::fixture(fixture);
        let expected = &fixture["expected"];
        let mut setup = setup(&fixture["localSettings"]["permissions"]);
        hooked(&mut setup, &[("TaskStop", "fill.sh", fill(member))]);
        let queue = fixture["provider"]["queueEvents"].array();
        let run = replay(&fixture["argv"], &setup, queue, &|input| input);

        assert_eq!(
            run.requests.len() as i64,
            expected["providerRequests"].integer()
        );
        let calls: Vec<&str> = queue
            .iter()
            .filter_map(|entry| Some(entry.get("queuedToolUse")?["id"].str()))
            .collect();
        let (task, file) = started(&run, calls[0]);
        let recorded = &expected["requests"][3]["messages"][9]["blocks"][0];
        let result = sent_result(&run, 3, calls[2]);
        assert_eq!(names(&result), ["tool_use_id", "type", "content"]);
        assert_eq!(
            result["content"].str(),
            recorded["content"].str().replace("{taskId}", &task)
        );
        for body in run.bodies() {
            assert!(!body.to_text().contains("task-notification"));
        }

        let records = records(&run);
        assert_eq!(kinds(&records), expected["stdout"]["records"].strings());
        // The start's records too; the recording leaves the times out.
        let recorded = expected["stdout"]["taskRecords"].array();
        assert_task_records(&records, recorded, &UNTIMED, (&task, &file));
        let start = &expected["journal"]["toolUseResults"][0]["toolUseResult"]["members"];
        let start: Vec<&str> = start.array().iter().map(|m| m["name"].str()).collect();
        let started = &user_record(&records, calls[0])["tool_use_result"];
        assert_eq!(names(started), start);
        assert_eq!(journaled(&run, calls[0]).as_ref(), Some(started));
        let used = journaled(&run, calls[2]).unwrap();
        let members = &expected["journal"]["toolUseResults"][2]["toolUseResult"]["members"];
        assert_eq!(
            names(&used),
            members
                .array()
                .iter()
                .map(|member| member["name"].str())
                .collect::<Vec<_>>()
        );
        for member in members.array() {
            let value = member["value"].str().replace("{taskId}", &task);
            assert_eq!(used[member["name"].str()].str(), value);
        }
        let user = records
            .iter()
            .find(|record| {
                record["type"].str() == "user"
                    && record["message"]["content"][0]["tool_use_id"].str() == calls[2]
            })
            .unwrap();
        assert_eq!(user["tool_use_result"], used);
        assert_result(&run, &expected["stdout"]["result"], "stop");
        assert_eq!(run.dirs.entries("temp"), ["ryuzi/"]);
    }

    #[test]
    fn bk_stop_print() {
        stops_the_running_command("background/bk-stop-print.json", "task_id");
    }

    #[test]
    fn bk_stop_shellid_print() {
        stops_the_running_command("background/bk-stop-shellid-print.json", "shell_id");
    }

    /// bk-stop-ended-print.json: the quick command ends while the request after its start is
    /// out, as the recording's delay before ToolSearch let it: here it waits until the mock has
    /// logged that request, whose events the mock holds 500 ms each. Stdout tells its end before
    /// that reply, every task record before the TaskStop call's user record and each end once,
    /// the next request carries its notification, and TaskStop with its ID then answers that no
    /// task has it and the journal keeps that text. A PreToolUse hook puts the ID in.
    #[test]
    fn bk_stop_ended_print() {
        let fixture = common::fixture("background/bk-stop-ended-print.json");
        let expected = &fixture["expected"];
        let mut setup = setup(&fixture["localSettings"]["permissions"]);
        setup.mock.extend(["--tick-ms", "500"]);
        hooked(&mut setup, &[("TaskStop", "fill.sh", fill("task_id"))]);
        await_log(&mut setup);
        let queue = fixture["provider"]["queueEvents"].array();
        let run = replay(&fixture["argv"], &setup, queue, &|input| {
            input.replace(
                "echo QUICK_END",
                "bash await-log.sh request 2 && echo QUICK_END",
            )
        });

        assert_eq!(
            run.requests.len() as i64,
            expected["providerRequests"].integer()
        );
        let (task, _) = started(&run, "tu_bk_end_1");
        let last = run.bodies()[2]["messages"].array().last().unwrap().clone();
        assert_eq!(last["role"].str(), "system");
        let third = match &last["content"] {
            Json::Array(blocks) => blocks
                .iter()
                .map(|block| block["text"].str())
                .collect::<String>(),
            content => content.str().to_owned(),
        };
        for marker in [
            format!("<task-id>{task}</task-id>"),
            "<tool-use-id>tu_bk_end_1</tool-use-id>".to_owned(),
            "<status>completed</status>".to_owned(),
            "Background command \"BK_QUICK\" completed (exit code 0)".to_owned(),
        ] {
            assert!(third.contains(&marker), "{marker}: {third}");
        }
        let recorded = &expected["requests"][3]["messages"][9]["blocks"][0];
        let result = sent_result(&run, 3, "tu_bk_end_3");
        assert_eq!(names(&result), ERROR_MEMBERS);
        assert_eq!(result["is_error"], recorded["is_error"]);
        assert_eq!(
            result["content"].str(),
            recorded["content"].str().replace("{taskId}", &task)
        );
        let journal = &expected["journal"]["toolUseResults"][2]["toolUseResult"]["value"];
        assert_eq!(
            journaled(&run, "tu_bk_end_3"),
            Some(Json::String(journal.str().replace("{taskId}", &task)))
        );
        let records = records(&run);
        let stdout = &expected["stdout"];
        assert_eq!(kinds(&records), stdout["records"].strings());
        let (_, file) = started(&run, "tu_bk_end_1");
        let recorded = stdout["taskRecords"].array();
        assert_task_records(&records, recorded, &UNTIMED, (&task, &file));
        let stop = records
            .iter()
            .position(|record| std::ptr::eq(record, user_record(&records, "tu_bk_end_3")))
            .unwrap();
        assert_eq!(stop as i64 + 1, stdout["taskStopUserRecord"].integer());
        for entry in recorded {
            assert!(entry["stdoutRecord"].integer() <= stop as i64);
        }
        let ends = records
            .iter()
            .filter(|record| record.get("subtype").map(Json::str) == Some("task_notification"));
        assert_eq!(ends.count(), 1);
        assert_result(&run, &stdout["result"], "ended");
    }

    /// bg-start-1-print.json and bg-start-2-print.json: a background start in stream-json. Its
    /// records come between the call's assistant and user records, the user record and the
    /// journal keep the start's object, the command's end, while the next request is out, is told
    /// before that reply, and once the Turn's result is written print mode waits and the end's
    /// notification, as Ryuzi words it, starts a Turn of its own whose result names the task's
    /// run. The mock holds each event 800 ms and the command's 3 s sleep is cut to 0.5 s, so
    /// that it ends while that request is out, as the recording's 7 s delay let it.
    #[test]
    fn bg_start_print() {
        for name in ["bg-start-1-print", "bg-start-2-print"] {
            let fixture = common::fixture(&format!("background/{name}.json"));
            let expected = &fixture["expected"];
            let seeded =
                Json::parse(fixture["seededFiles"]["{ws}\\.claude\\settings.local.json"].str());
            let mut setup = setup(&seeded["permissions"]);
            setup.mock.extend(["--tick-ms", "800"]);
            let queue = fixture["provider"]["queueEvents"].array();
            let run = replay(&fixture["argv"], &setup, queue, &|input| {
                input.replace("sleep 3;", "sleep 0.5;")
            });

            assert_eq!(
                run.requests.len() as i64,
                expected["providerRequests"].integer(),
                "{name}"
            );
            let records = records(&run);
            assert_eq!(
                kinds(&records),
                expected["stdoutSequence"].strings(),
                "{name}"
            );
            let call = queue[0]["queuedToolUse"]["id"].str();
            let (task, file) = started(&run, call);
            let ignored: Vec<&str> = expected["recordVolatileKeys"]
                .array()
                .iter()
                .map(Json::str)
                .collect();
            let recorded = expected["taskRecords"].array();
            let run_id = assert_task_records(&records, recorded, &ignored, (&task, &file));
            let used = background_result(&expected["toolUseResult"], (&task, &file));
            assert_eq!(
                user_record(&records, call)["tool_use_result"],
                used,
                "{name}"
            );
            assert_eq!(journaled(&run, call), Some(used), "{name}");
            let summary = "Background command \"BG_START\" completed (exit code 0)";
            assert_eq!(
                last_prompt(&run, 2),
                notification(&task, call, &file, summary),
                "{name}"
            );
            assert_results(&records, expected["resultRecords"].array(), &run_id);
            assert_eq!(
                fs::read_to_string(run.dirs.workspace.join("bg_end.txt")).unwrap(),
                "BG_END\n"
            );
            assert_eq!(run.dirs.entries("temp"), ["ryuzi/"], "{name}");
        }
    }

    /// A PreToolUse hook that puts the output file of the last background command the transcript
    /// names into a Read call's file_path, as the recording's hook did, and releases the command
    /// ([`release`]).
    fn fill_read() -> String {
        r#"input=$(cat)
transcript=$(printf '%s' "$input" | sed -e 's/.*"transcript_path": *"//' -e 's/".*//' -e 's/\\\\/\\/g')
if command -v cygpath >/dev/null; then transcript=$(cygpath -u "$transcript"); fi
file=$(grep -o 'Output is being written to: [^ ]*\.output' "$transcript" | tail -n 1 | sed 's/.*written to: //')
touch go
printf '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","updatedInput":{"file_path":"%s"}}}' "$file"
"#
        .to_owned()
    }

    /// Ask for the random path Bash reported, without granting Read through a rule or hook.
    /// The completion notice starts the Turn that reads the finished command's output.
    fn read_after_background_command(path: &str) -> String {
        let argv = [
            "-p",
            "Run it.",
            "--output-format",
            "stream-json",
            "--verbose",
            "--permission-mode",
            "acceptEdits",
            "--allowedTools",
            "Bash",
        ];
        let mut setup = Setup::default();
        await_log(&mut setup);
        let command = in_background("bash await-log.sh request 2 && echo RESULT", "Result");
        let run = ToolRun::new(&argv, &setup, |_| {
            vec![
                tool_use_script("msg_start", "toolu_start", "Bash", &command),
                common::mock::text_script("msg_wait", "Waiting."),
                tool_use_script(
                    "msg_read",
                    "toolu_read",
                    "Read",
                    &json!({"file_path":path}).to_string(),
                ),
            ]
        });
        assert_eq!(run.code(), Some(0), "{}", run.stderr());
        let (_, file) = started(&run, "toolu_start");
        assert!(last_prompt(&run, 2).contains(&file));
        sent_result(&run, 3, "toolu_read")["content"]
            .str()
            .to_owned()
    }

    #[test]
    fn task_output_read_with_only_bash_allowed() {
        let read = read_after_background_command("{{task_output}}");
        assert_eq!(read, "1\tRESULT\n2\t\n3\t[exited with code 0]\n4\t");
    }

    #[test]
    fn task_output_read_of_a_lookalike_still_needs_permission() {
        let read = read_after_background_command("{{task_output}}.other.output");
        assert!(
            read.starts_with("Ryuzi requested permissions to read from "),
            "{read}"
        );
        assert!(read.contains(".other.output"), "{read}");
    }

    #[test]
    fn task_output_read_in_another_session_still_needs_permission() {
        let read = read_after_background_command(
            "{{task_output}}/../../../7384b1e9-e382-4833-877f-c798659e274b/tasks/b12345678.output",
        );
        assert!(
            read.starts_with("Ryuzi requested permissions to read from "),
            "{read}"
        );
        assert!(
            read.contains("7384b1e9-e382-4833-877f-c798659e274b"),
            "{read}"
        );
    }

    /// background-task-read-print.json: a Read of a background command's output file while it
    /// runs (bs-read-running) and after it ended (bs-read-ended).
    #[test]
    fn background_task_read_print() {
        let fixture = common::fixture("background/background-task-read-print.json");
        read_running(&fixture["cases"][0]);
        read_ended(&fixture["cases"][1]);
    }

    /// A PostToolUse hook for the background start that keeps its input in `../hook-note.jsonl`,
    /// the start's output file, as its input names it, in `../bg-file.txt`, and returns once the
    /// file holds the command's exit marker. Fail if it never arrives.
    const NOTE: &str = r#"input=$(cat)
printf '%s\n' "$input" >> ../hook-note.jsonl
file=$(printf '%s' "$input" | sed -e 's/.*"backgroundOutputPath": *"//' -e 's/".*//')
printf '%s' "$file" > ../bg-file.txt
path=$file
if command -v cygpath >/dev/null; then path=$(cygpath -u "$(printf '%s' "$file" | sed -e 's/\\\\/\\/g')"); fi
for i in {1..300}; do
    grep -qFx '[exited with code 0]' "$path" 2>/dev/null && exit 0
    sleep 0.1
done
exit 1
"#;

    /// A PreToolUse hook for Read that puts the file [`NOTE`] kept into the call's file_path.
    const FILL_FROM_NOTE: &str = r#"cat >> ../read-calls.jsonl
file=$(cat ../bg-file.txt)
printf '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","updatedInput":{"file_path":"%s"}}}' "$file"
"#;

    fn ended_setup(case: &Json, post: &str) -> Setup {
        assert_eq!(case["name"].str(), "bs-read-ended");
        let seeded = &case["seeded"]["{ws}\\.claude\\settings.local.json"];
        let mut setup = Setup {
            trusted: true,
            ..Setup::default()
        };
        let hook = |script: &str| json!([{"type":"command","command":format!("bash ../{script}")}]);
        let hooks = json!({"PostToolUse":[{"matcher":"Bash","hooks":hook("note.sh")}],
            "PreToolUse":[{"matcher":"Read","hooks":hook("fill.sh")}]});
        let permissions = seeded["permissions"].to_text();
        let local = format!("{{\"permissions\":{permissions},\"hooks\":{hooks}}}");
        setup.settings.push(("local", local));
        for (name, body) in [("note.sh", post), ("fill.sh", FILL_FROM_NOTE)] {
            setup
                .contents
                .push((format!("root/{name}"), body.as_bytes().to_vec()));
        }
        setup
    }

    /// The ordinary whole-text Read bound (read-tool-results-more-print.json) counts the
    /// task file's exit marker too. Just below it, every byte reaches the one Read result.
    #[test]
    fn background_task_read_print_size_limit() {
        let fixture = common::fixture("background/background-task-read-print.json");
        let case = &fixture["cases"][1];
        let setup = ended_setup(case, NOTE);
        let limit = 256 * 1024;
        for size in [limit - 1, limit + 1] {
            let n = size - "\n[exited with code 0]\n".len();
            let command = format!("printf '%{n}s' x | tr ' ' x");
            let run = replay(&case["argv"], &setup, case["queue"].array(), &|input| {
                input.replace("echo OUT_1; echo OUT_2", &command)
            });
            assert_eq!(run.requests.len(), 3);
            for log in ["hook-note.jsonl", "read-calls.jsonl"] {
                let calls = fs::read_to_string(run.dirs.harness().join(log)).unwrap();
                assert_eq!(calls.matches("hook_event_name").count(), 1, "{log}");
            }
            let read = case["queue"][1]["queuedToolUse"]["id"].str();
            let result = sent_result(&run, 2, read);
            let text = result["content"].str();
            if size < limit {
                let full = format!("1\t{}\n2\t[exited with code 0]\n3\t", "x".repeat(n));
                assert_eq!(text.len(), full.len());
                assert!(text == full);
                assert!(result.get("is_error").is_none());
            } else {
                assert_eq!(result["is_error"], Json::Bool(true));
                assert!(text.contains("exceeds maximum allowed size (256KB)"));
            }
        }
    }

    /// As for a foreground Bash call (hk-post-block), exit 2 reports the hook error once
    /// alongside the successful result. The command still ends and its file is readable.
    #[test]
    fn background_task_read_print_post_hook_error() {
        let fixture = common::fixture("background/background-task-read-print.json");
        let case = &fixture["cases"][1];
        let post = NOTE.replace("exit 0", "{ echo POST_FAILED >&2; exit 2; }");
        let setup = ended_setup(case, &post);
        let run = replay(&case["argv"], &setup, case["queue"].array(), &|input| input);
        let note = fs::read_to_string(run.dirs.harness().join("hook-note.jsonl")).unwrap();
        assert_eq!(note.lines().count(), 1);
        let call = case["queue"][0]["queuedToolUse"]["id"].str();
        assert_eq!(sent_result(&run, 1, call)["is_error"], Json::Bool(false));
        let bodies = run.bodies();
        let notes: Vec<_> = bodies[1]["messages"]
            .array()
            .iter()
            .filter(|message| message.to_text().contains("POST_FAILED"))
            .collect();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0]["role"].str(), "system");
        assert_eq!(
            notes[0]["content"].str(),
            "PostToolUse:Bash hook blocking error from command: \"bash ../note.sh\": [bash ../note.sh]: POST_FAILED\n"
        );
        let read = case["queue"][1]["queuedToolUse"]["id"].str();
        assert_eq!(
            sent_result(&run, 2, read)["content"],
            case["expect"]["toolResults"][1]["content"]
        );
    }

    /// bs-read-ended: the recorded PostToolUse hook for Bash runs once at the background start,
    /// with the start's object as its tool_response, and the command ends while it runs, so that
    /// the end's records and its notice come before the call's result; a Read whose path a
    /// PreToolUse hook takes from what the first hook saw then reads the whole output with its
    /// exit marker, in the recorded three requests and stream order.
    fn read_ended(case: &Json) {
        let expect = &case["expect"];
        let setup = ended_setup(case, NOTE);
        let run = replay(&case["argv"], &setup, case["queue"].array(), &|input| input);

        assert_eq!(
            run.requests.len() as i64,
            expect["providerRequests"].integer()
        );
        let call = case["queue"][0]["queuedToolUse"]["id"].str();
        let (task, file) = started(&run, call);
        let note = fs::read_to_string(run.dirs.harness().join("hook-note.jsonl")).unwrap();
        let notes: Vec<Json> = note.lines().map(Json::parse).collect();
        assert_eq!(notes.len(), 1, "the hook ran once: {note}");
        let recorded = &expect["hooks"]["note"];
        for key in ["hook_event_name", "tool_name", "tool_use_id"] {
            assert_eq!(notes[0][key], recorded[key], "{key}");
        }
        let response = &notes[0]["tool_response"];
        assert_eq!(names(response), recorded["tool_response_keys"].strings());
        assert_eq!(response["backgroundTaskId"].str(), task);
        assert_eq!(response["backgroundOutputPath"].str(), file);
        let summary = "Background command \"BS_OUT\" completed (exit code 0)";
        let reminder = notification(&task, call, &file, summary);
        let notice = reminder
            .strip_prefix("<system-reminder>\n")
            .and_then(|rest| rest.strip_suffix("\n</system-reminder>"))
            .unwrap();
        let last = run.bodies()[1]["messages"].array().last().unwrap().clone();
        assert_eq!(last["role"].str(), "system");
        assert_eq!(last["content"][0]["text"].str(), notice);
        let read = case["queue"][1]["queuedToolUse"]["id"].str();
        let content = &expect["toolResults"][1]["content"];
        assert_eq!(&sent_result(&run, 2, read)["content"], content);
        let stdout = &expect["stdout"];
        let records = records(&run);
        assert_eq!(kinds(&records), stdout["sequence"].strings());
        let run_id = assert_task_records(
            &records,
            stdout["taskRecords"].array(),
            &UNTIMED,
            (&task, &file),
        );
        assert_eq!(
            journaled(&run, call).as_ref(),
            Some(&user_record(&records, call)["tool_use_result"])
        );
        assert_results(&records, stdout["resultRecords"].array(), &run_id);
        assert_eq!(run.dirs.entries("temp"), ["ryuzi/"]);
    }

    /// bs-read-running: a Read of a running background command's output file, which a PreToolUse
    /// hook names. The command prints three ticks, then waits for that hook and ends half a second
    /// later, while the mock holds each event 400 ms, so that it ends while the request after the
    /// Read is out, as the recording's held reply let it: stdout has the recorded records, the
    /// start's user record its object, and the end's notification starts a Turn of its own.
    fn read_running(case: &Json) {
        assert_eq!(case["name"].str(), "bs-read-running");
        let expect = &case["expect"];
        let permissions = &case["seeded"]["{ws}\\.claude\\settings.local.json"]["permissions"];
        let mut setup = setup(permissions);
        hooked(&mut setup, &[("Read", "fill-read.sh", fill_read())]);
        setup.mock.extend(["--tick-ms", "400"]);
        let ticks = "for i in 1 2 3 4 5; do echo TICK_$i; sleep 1; done";
        let command = format!(
            "echo TICK_1; echo TICK_2; echo TICK_3; {}",
            released("echo TICK_4; echo TICK_5")
        );
        let run = replay(&case["argv"], &setup, case["queue"].array(), &|input| {
            input.replace(ticks, &command)
        });

        assert_eq!(
            run.requests.len() as i64,
            expect["providerRequests"].integer()
        );
        let stdout = &expect["stdout"];
        let records = records(&run);
        assert_eq!(kinds(&records), stdout["sequence"].strings());
        let call = case["queue"][0]["queuedToolUse"]["id"].str();
        let (task, file) = started(&run, call);
        let read = sent_result(&run, 2, case["queue"][1]["queuedToolUse"]["id"].str());
        assert!(read["content"]
            .str()
            .starts_with("1\tTICK_1\n2\tTICK_2\n3\tTICK_3"));
        let run_id = assert_task_records(
            &records,
            stdout["taskRecords"].array(),
            &UNTIMED,
            (&task, &file),
        );
        assert_eq!(
            journaled(&run, call).as_ref(),
            Some(&user_record(&records, call)["tool_use_result"])
        );
        let summary = "Background command \"BS_TICKS\" completed (exit code 0)";
        assert_eq!(
            last_prompt(&run, 3),
            notification(&task, call, &file, summary)
        );
        assert_results(&records, stdout["resultRecords"].array(), &run_id);
        assert_eq!(run.dirs.entries("temp"), ["ryuzi/"]);
    }

    /// A background command whose text holds the run's key, with no description, so that its
    /// task records name it by its text, and whose output file holds it too, as Ryuzi's
    /// temporary directory is named by it, so that the start's object holds it in
    /// backgroundOutputPath: stdout names both as the call's own records do, as a stop's records
    /// do, while the journal masks the key wherever it keeps it, the end's notification and the
    /// start's object included. Neither the key nor the object's unmasked path is in the
    /// journal's text or in any of its records read back.
    #[test]
    fn a_background_command_with_a_key_is_masked_in_the_journal() {
        let mut setup = setup(&Json::parse(r#"{"allow":["Bash"]}"#));
        setup.mock.extend(["--tick-ms", "100"]);
        setup
            .contents
            .push((format!("root/{DUMMY_KEY}/.keep"), Vec::new()));
        let temporary = format!("{{root}}{}{DUMMY_KEY}", std::path::MAIN_SEPARATOR);
        setup.env.push(("RYUZI_TMPDIR", temporary));
        let command = format!("echo {DUMMY_KEY} > /dev/null; sleep 0.5");
        let input = format!(
            "{{\"command\": {}, \"run_in_background\": true}}",
            quote(&command)
        );
        let argv = [
            "-p",
            "Run it.",
            "--output-format",
            "stream-json",
            "--verbose",
        ];
        let run = ToolRun::new(&argv, &setup, |_| one_call("toolu_key_bg", "Bash", &input));

        assert_eq!(run.code(), Some(0), "{}", run.stderr());
        let records = records(&run);
        let subtype = |name: &str| {
            records
                .iter()
                .find(|record| record.get("subtype").map(Json::str) == Some(name))
                .unwrap()
        };
        assert_eq!(subtype("task_started")["description"].str(), command);
        let ended = subtype("task_notification");
        assert!(ended["summary"].str().contains(&command));
        let shown = &user_record(&records, "toolu_key_bg")["tool_use_result"];
        let path = shown["backgroundOutputPath"].str().to_owned();
        assert!(path.contains(DUMMY_KEY), "{path}");
        let used = journaled(&run, "toolu_key_bg").unwrap();
        let masked = Json::parse(&shown.to_text().replace(DUMMY_KEY, "<token>"));
        assert_eq!(used, masked);
        let session = result(&run)["session_id"].str().to_owned();
        let file = run
            .dirs
            .entries("config")
            .into_iter()
            .find(|file| file.ends_with(&format!("{session}.jsonl")))
            .unwrap();
        let journal = fs::read_to_string(run.dirs.dir("config").join(file)).unwrap();
        assert!(journal.contains("<task-notification>"));
        assert!(!journal.contains(DUMMY_KEY));
        let mut kept = Vec::new();
        for record in journal.lines().map(Json::parse) {
            texts(&record, &mut kept);
        }
        assert!(kept.contains(&path.replace(DUMMY_KEY, "<token>")));
        for text in &kept {
            assert!(!text.contains(DUMMY_KEY), "{text}");
            assert!(!text.contains(&path), "{text}");
        }
    }

    /// Every string in `value`, member names included, added to `into`.
    fn texts(value: &Json, into: &mut Vec<String>) {
        match value {
            Json::Object(members) => {
                for (name, value) in members {
                    into.push(name.clone());
                    texts(value, into);
                }
            }
            Json::Array(items) => items.iter().for_each(|item| texts(item, into)),
            Json::String(text) => into.push(text.clone()),
            _ => {}
        }
    }

    /// The run ID the task_started record of background command `task` gives it.
    fn run_of(records: &[Json], task: &str) -> String {
        records
            .iter()
            .find(|record| {
                record.get("subtype").map(Json::str) == Some("task_started")
                    && record["task_id"].str() == task
            })
            .unwrap_or_else(|| panic!("no task_started for {task}"))["run_id"]
            .str()
            .to_owned()
    }

    /// The kinds of the records from the last system/init on: the last Turn's.
    fn last_turn(records: &[Json]) -> Vec<String> {
        let kinds = kinds(records);
        let init = kinds
            .iter()
            .rposition(|kind| kind == "system/init")
            .unwrap();
        kinds[init..].to_vec()
    }

    /// The task_notification records of background command `task`.
    fn notifications<'a>(records: &'a [Json], task: &str) -> Vec<&'a Json> {
        records
            .iter()
            .filter(|record| {
                record.get("subtype").map(Json::str) == Some("task_notification")
                    && record["task_id"].str() == task
            })
            .collect()
    }

    /// The input of a background Bash call that runs `command`, described as `description`.
    fn in_background(command: &str, description: &str) -> String {
        format!(
            "{{\"command\": {}, \"description\": {}, \"run_in_background\": true}}",
            quote(command),
            quote(description)
        )
    }

    const STREAM_JSON: [&str; 5] = [
        "-p",
        "Start both.",
        "--output-format",
        "stream-json",
        "--verbose",
    ];

    /// A notification Turn whose request is answered 500 twice: first with a retry-after of 4 s,
    /// then marked not to be retried. A second background command waits for the record of the first
    /// 500, so that it ends during that wait, where no event takes its end up. Its records come
    /// after the Turn's synthetic assistant record and before the error result, once, and the
    /// result carries the origin of the task whose end started the Turn. No recording shows a
    /// failed notification Turn; the form is Ryuzi's other results'.
    #[test]
    fn a_failed_notification_turn_tells_the_ends_taken_up_before_its_result() {
        let mut setup = setup(&Json::parse(r#"{"allow":["Bash"]}"#));
        await_log(&mut setup);
        for plan in [
            "reply",
            "reply",
            "reply",
            "status:500;retry-after=4",
            "status:500;x-should-retry=false",
        ] {
            setup.mock.extend(["--respond", plan]);
        }
        setup.go_at = Some(r#""subtype":"api_retry""#);
        // The first command ends once the Turn's last request is out, so that its end starts a
        // notification Turn.
        let first = in_background("bash await-log.sh request 3 && echo FIRST", "FIRST");
        let second = in_background(&released("echo SECOND"), "SECOND");
        let run = ToolRun::new(&STREAM_JSON, &setup, |_| {
            vec![
                tool_use_script("msg_first", "toolu_first", "Bash", &first),
                tool_use_script("msg_second", "toolu_second", "Bash", &second),
                common::mock::text_script("msg_done", "Done."),
            ]
        });

        assert_eq!(run.code(), Some(1), "{}", run.stderr());
        assert_eq!(run.requests.len(), 5);
        let records = records(&run);
        let (first, _) = started_in(&run, 1, "toolu_first");
        let (second, _) = started_in(&run, 2, "toolu_second");
        assert_eq!(
            last_turn(&records),
            [
                "system/init",
                "system/api_retry",
                "assistant",
                "system/task_updated",
                "system/task_notification",
                "system/background_tasks_changed",
                "result/success",
            ],
            "{}",
            run.stdout()
        );
        let ended = notifications(&records, &second);
        assert_eq!(ended.len(), 1);
        assert_eq!(ended[0]["status"].str(), "completed");
        assert_eq!(notifications(&records, &first).len(), 1);
        let result = records.last().unwrap();
        assert!(result["is_error"].bool());
        assert_eq!(result["result_index"].integer(), 1);
        assert_eq!(result["origin"]["kind"].str(), "task-notification");
        assert_eq!(result["origin"]["producer"].str(), "session-task");
        assert_eq!(result["origin"]["runId"].str(), run_of(&records, &first));
        let order = names(result);
        let at = order
            .iter()
            .position(|name| *name == "fast_mode_disabled_reason")
            .unwrap();
        assert_eq!(order[at + 1], "origin");
    }

    /// A notification Turn interrupted by Ctrl+C before its reply's first event. The mock holds
    /// every event until the test releases it; once the Turn's request is out, the test releases
    /// a second background command and waits for its end, which no event takes up, then raises
    /// Ctrl+C in the run's console. The end's records come after the user record of the
    /// interruption and before the error result, once, and the result carries the origin of the
    /// task whose end started the Turn. No recording shows an interrupted notification Turn; the
    /// form is Ryuzi's other results'.
    #[cfg(windows)]
    #[test]
    fn an_interrupted_notification_turn_tells_the_ends_taken_up_before_its_result() {
        use std::io::{BufRead, BufReader};
        use std::os::windows::process::CommandExt;
        use std::time::Instant;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if !ctrl_c_delivered() {
            eprintln!(
                "skipping: synthetic Ctrl+C is not delivered to spawned children in this session"
            );
            return;
        }
        let dirs = FreshDirs::new();
        fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        let local = settings_file(&dirs, "local");
        fs::create_dir_all(local.parent().unwrap()).unwrap();
        fs::write(&local, r#"{"permissions":{"allow":["Bash"]}}"#).unwrap();
        fs::write(dirs.workspace.join("await-log.sh"), AWAIT_LOG).unwrap();
        // The first command ends once the first Turn's last request is out, so that its end
        // starts a notification Turn.
        let scripts = [
            tool_use_script(
                "msg_first",
                "toolu_first",
                "Bash",
                &in_background("bash await-log.sh request 3 && echo FIRST", "FIRST"),
            ),
            tool_use_script(
                "msg_second",
                "toolu_second",
                "Bash",
                &in_background(&released("echo SECOND"), "SECOND"),
            ),
            common::mock::text_script("msg_done", "Done."),
        ];
        let mut args = vec!["--manual-ticks".to_owned()];
        for (n, script) in scripts.iter().enumerate() {
            let file = dirs.harness().join(format!("queue-{}.sse", n + 1));
            fs::write(&file, script).unwrap();
            args.extend(["--queue-events".to_owned(), file.to_string_lossy().into()]);
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(dirs.harness(), &args);
        let mut command = dirs.command(&STREAM_JSON);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", MODEL)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .envs(dirs.git_guard())
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let _turn = git_bash_turn();
        let mut child = command.spawn().expect("launch the packaged binary");
        drop(child.stdin.take());
        let (lines, received) = std::sync::mpsc::channel();
        let stdout = child.stdout.take().unwrap();
        let reader = std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if lines.send(line).is_err() {
                    break;
                }
            }
        });
        // The first Turn's three replies, six events each.
        mock.tick(18);
        let mut records: Vec<Json> = Vec::new();
        while !records
            .last()
            .is_some_and(|record| record["type"].str() == "result")
        {
            let line = received
                .recv_timeout(Duration::from_secs(30))
                .expect("the first Turn's records");
            records.push(Json::parse(&line));
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        let requests = || {
            let log = mock.log();
            log.iter().filter(|r| r["type"].str() == "request").count()
        };
        while requests() < 4 {
            assert!(Instant::now() < deadline, "no notification Turn");
            std::thread::sleep(Duration::from_millis(20));
        }
        fs::write(dirs.workspace.join("go"), "").unwrap();
        let used = &user_record(&records, "toolu_second")["tool_use_result"];
        let file = used["backgroundOutputPath"].str().to_owned();
        while !fs::read_to_string(&file).is_ok_and(|text| text.contains("[exited with code 0]")) {
            assert!(Instant::now() < deadline, "the second command did not end");
            std::thread::sleep(Duration::from_millis(20));
        }
        let helper = Command::new(std::env::current_exe().unwrap())
            .args([
                "console_event_helper",
                "--exact",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(
                console::HELPER,
                format!("{}:{}", child.id(), console::CTRL_C_EVENT),
            )
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .expect("run the console helper");
        assert!(
            helper.status.success(),
            "the console helper failed: {}",
            String::from_utf8_lossy(&helper.stderr)
        );
        let status = child.wait().unwrap();
        reader.join().unwrap();
        records.extend(received.try_iter().map(|line| Json::parse(&line)));
        assert_eq!(mock.finish().len(), 4);

        assert_eq!(status.code(), Some(0));
        assert_eq!(
            last_turn(&records),
            [
                "system/init",
                "user",
                "system/task_updated",
                "system/task_notification",
                "system/background_tasks_changed",
                "result/error_during_execution",
            ]
        );
        let task_of = |call: &str| {
            let started = records.iter().find(|record| {
                record.get("subtype").map(Json::str) == Some("task_started")
                    && record["tool_use_id"].str() == call
            });
            started.unwrap()["task_id"].str().to_owned()
        };
        let (first, second) = (task_of("toolu_first"), task_of("toolu_second"));
        assert_eq!(notifications(&records, &second).len(), 1);
        assert_eq!(notifications(&records, &first).len(), 1);
        let result = records.last().unwrap();
        assert!(result["is_error"].bool());
        assert_eq!(result["origin"]["kind"].str(), "task-notification");
        assert_eq!(result["origin"]["runId"].str(), run_of(&records, &first));
        let order = names(result);
        let at = order
            .iter()
            .position(|name| *name == "fast_mode_disabled_reason")
            .unwrap();
        assert_eq!(order[at + 1], "origin");
    }

    /// The child owns its background command. Ending the child stops it before
    /// the Agent hand-back, without another Turn or waiting for the command.
    #[test]
    fn a_sub_agents_background_command_stops_with_its_owner() {
        let setup = setup(&Json::parse(r#"{"allow":["Bash"]}"#));
        let agent =
            r#"{"description":"Start it","prompt":"Start the command.","run_in_background":false}"#;
        let child = in_background("sleep 5; echo CHILD", "CHILD");
        let (run, elapsed) = ToolRun::new_with_argv_timed(
            |_| STREAM_JSON.iter().map(|arg| arg.to_string()).collect(),
            &setup,
            |_| {
                vec![
                    tool_use_script("msg_agent", "toolu_agent", "Agent", agent),
                    tool_use_script("msg_child", "toolu_child", "Bash", &child),
                    common::mock::text_script("msg_child_done", "Started."),
                    common::mock::text_script("msg_done", "Done."),
                ]
            },
        );
        assert_eq!(run.code(), Some(0), "{}", run.stderr());
        assert_eq!(run.requests.len(), 4, "no notification request");
        let records = records(&run);
        let (child, _) = started_in(&run, 2, "toolu_child");
        let tasks: Vec<&Json> = records
            .iter()
            .filter(|record| record.get("task_id").map(Json::str) == Some(child.as_str()))
            .collect();
        assert_eq!(
            tasks
                .iter()
                .map(|record| record["subtype"].str())
                .collect::<Vec<_>>(),
            ["task_started", "task_updated", "task_notification"]
        );
        assert_eq!(tasks[1]["patch"]["status"].str(), "killed");
        assert_eq!(tasks[2]["status"].str(), "stopped");
        // The recording marks the child's command as the sub-agent's and names the Agent's
        // task as its parent (agent-bash-foreground run-1, task_started and task_notification
        // of the child's command, and the background_tasks_changed list at its start).
        let handed = user_record(&records, "toolu_agent").to_text();
        let agent: String = handed
            .split("agentId: ")
            .nth(1)
            .expect("the hand-back names the agent")
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        assert!(!agent.is_empty());
        assert_eq!(tasks[0].get("owned_by_subagent"), Some(&Json::Bool(true)));
        assert_eq!(tasks[0]["parent_task_id"].str(), agent);
        assert_eq!(tasks[1].get("owned_by_subagent"), None);
        assert_eq!(tasks[2].get("owned_by_subagent"), Some(&Json::Bool(true)));
        assert_eq!(tasks[2].get("parent_task_id"), None);
        let listed: Vec<&Json> = records
            .iter()
            .filter(|record| {
                record.get("subtype").map(Json::str) == Some("background_tasks_changed")
            })
            .flat_map(|record| record["tasks"].array())
            .filter(|task| task["task_id"].str() == child)
            .collect();
        assert!(!listed.is_empty());
        for task in listed {
            assert_eq!(task["parent_task_id"].str(), agent, "{}", task.to_text());
        }
        let end = records
            .iter()
            .position(|record| std::ptr::eq(record, tasks[2]))
            .unwrap();
        let handback = records
            .iter()
            .position(|record| std::ptr::eq(record, user_record(&records, "toolu_agent")))
            .unwrap();
        assert!(end < handback);
        assert_eq!(
            records
                .iter()
                .filter(|r| r["type"].str() == "result")
                .count(),
            1
        );
        assert!(elapsed < Duration::from_secs(4), "{elapsed:?}");
    }

    /// A main-owned command still ends normally and starts a notification Turn.
    #[test]
    fn a_main_agents_background_command_is_waited_for() {
        let setup = setup(&Json::parse(r#"{"allow":["Bash"]}"#));
        let main = in_background("sleep 1; echo MAIN", "MAIN");
        let run = ToolRun::new(&STREAM_JSON, &setup, |_| {
            vec![
                tool_use_script("msg_main", "toolu_main", "Bash", &main),
                common::mock::text_script("msg_done", "Done."),
                common::mock::text_script("msg_notice", "Notified."),
            ]
        });
        assert_eq!(run.code(), Some(0), "{}", run.stderr());
        assert_eq!(run.requests.len(), 3);
        let records = records(&run);
        let (main, _) = started_in(&run, 1, "toolu_main");
        assert!(last_prompt(&run, 2).contains(&main));
        assert_eq!(notifications(&records, &main).len(), 1);
        assert_eq!(
            notifications(&records, &main)[0]["status"].str(),
            "completed"
        );
        assert_eq!(
            records
                .iter()
                .filter(|r| r["type"].str() == "result")
                .count(),
            2
        );
    }

    /// The case `name` of fixtures/background/task-records-print.json.
    fn task_case(name: &str) -> Json {
        let fixture = common::fixture("background/task-records-print.json");
        let cases = fixture["cases"].array();
        let case = cases.iter().find(|case| case["name"].str() == name);
        case.unwrap_or_else(|| panic!("no case {name}")).clone()
    }

    /// The mock script of recorded queue entry `n` of `case`, with `{ws}` the workspace: its
    /// text, or its tool uses in one reply.
    fn task_script(case: &Json, n: usize, workspace: &Path) -> String {
        let entry = &case["queue"][n];
        let message = format!("msg_task_records_{n}");
        let Some(calls) = entry.get("toolUses") else {
            return common::mock::text_script(&message, entry["text"].str());
        };
        let place = quote(&workspace.to_string_lossy());
        let place = &place[1..place.len() - 1];
        let scripts: Vec<String> = calls
            .array()
            .iter()
            .enumerate()
            .map(|(index, call)| {
                let input = call["input"].to_text();
                let input = if cfg!(windows) {
                    input
                } else {
                    input.replace(r"{ws}\\", "{ws}/")
                };
                let input = input.replace("{ws}", place);
                tool_use_script(&message, call["id"].str(), call["name"].str(), &input)
                    .replace(r#""index":0"#, &format!(r#""index":{index}"#))
            })
            .collect();
        // One reply with every block: the first script's start, each script's block, and the
        // first script's end.
        let events = |script: &str| -> Vec<String> {
            script
                .split("\n\n")
                .filter(|event| !event.is_empty())
                .map(|event| format!("{event}\n\n"))
                .collect()
        };
        let first = events(&scripts[0]);
        let mut reply = first[0].clone();
        for script in &scripts {
            reply.extend(events(script)[1..4].iter().map(String::as_str));
        }
        reply.extend(first[4..].iter().map(String::as_str));
        reply
    }

    /// Runs `case` with its recorded argv and local settings, the mock answering with the
    /// recorded queue entries in Ryuzi's request order `order`.
    fn replay_tasks(case: &Json, order: &[usize]) -> ToolRun {
        let fixture = common::fixture("background/task-records-print.json");
        let mut setup = setup(&case["localSettings"]["permissions"]);
        if let Some(settings) = case.get("userSettings") {
            setup.settings.push(("user", settings.to_text()));
        }
        if let Some(env) = case.get("env") {
            let diff = env["CLAUDE_CODE_BASH_EDIT_DIFF"].str();
            setup.env.push(("RYUZI_BASH_EDIT_DIFF", diff.to_owned()));
        }
        setup
            .contents
            .push(("ws/note.txt".to_owned(), b"NOTE-SEVENTEEN\n".to_vec()));
        let argv = fixture["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        // A background sub-agent runs beside the main conversation (ADR 0091): its replies go
        // to the request whose body does not hold the main prompt, the others to the main
        // conversation's, so that the order in which they arrive does not matter; its last
        // reply comes once the main conversation's Turn has ended, as the recording's did.
        let prompt = argv[1].to_owned();
        let background = case["name"].str().starts_with("bg-");
        let route = move |n: usize, script: String| match (background, n) {
            (false, _) | (true, 0) => script,
            (true, 1) => format!("@unless {prompt}\n\n{script}"),
            (true, 3) => format!("@unless {prompt}\n@hold {{gates}}/waiting\n\n{script}"),
            (true, _) => format!("@match {prompt}\n\n{script}"),
        };
        let run = ToolRun::new(&argv, &setup, |workspace| {
            order
                .iter()
                .map(|n| route(*n, task_script(case, *n, workspace)))
                .collect()
        });
        assert_eq!(run.code(), Some(0), "{}", run.stderr());
        assert_eq!(run.stderr(), "");
        run
    }

    /// Compares `ours` with the recorded record `recorded` at `path`: the same members in the
    /// same order, at every depth, each of the same JSON type. A recorded `{agentId}`, `{runId}`
    /// or `{sessionId}` stands for one value of the run, the same wherever it stands; the other
    /// masked strings, the text a Model wrote or the comparator derived from a call's input, and
    /// counts and durations are compared by type (the fixture's normalizations); every other
    /// string and every flag is compared by value.
    fn assert_shaped(ours: &Json, recorded: &Json, path: &str, bound: &mut Vec<(String, String)>) {
        let derived = ["summary", "output_file", "task_progress.description"];
        match (ours, recorded) {
            (Json::Object(ours), Json::Object(recorded)) => {
                let keys = |members: &[(String, Json)]| -> Vec<String> {
                    members.iter().map(|(name, _)| name.clone()).collect()
                };
                assert_eq!(keys(ours), keys(recorded), "members of {path}");
                for ((name, ours), (_, recorded)) in ours.iter().zip(recorded) {
                    assert_shaped(ours, recorded, &format!("{path}.{name}"), bound);
                }
            }
            (Json::Array(ours), Json::Array(recorded)) => {
                assert_eq!(ours.len(), recorded.len(), "items of {path}");
                for (n, (ours, recorded)) in ours.iter().zip(recorded).enumerate() {
                    assert_shaped(ours, recorded, &format!("{path}[{n}]"), bound);
                }
            }
            (_, Json::String(mask)) if mask == "{epochMs}" => {
                assert!(ours.integer() > 0, "{path}");
            }
            (Json::String(ours), Json::String(recorded)) => {
                if ["{agentId}", "{runId}", "{sessionId}"].contains(&recorded.as_str()) {
                    match bound.iter().find(|(mask, _)| mask == recorded) {
                        Some((_, value)) => assert_eq!(ours, value, "{path}"),
                        None => bound.push((recorded.clone(), ours.clone())),
                    }
                } else if !(recorded.starts_with('{') && recorded.ends_with('}'))
                    && !derived.iter().any(|end| path.ends_with(end))
                {
                    assert_eq!(ours, recorded, "{path}");
                }
            }
            (Json::Number(_), Json::Number(_)) => {}
            (ours, recorded) => assert_eq!(ours, recorded, "{path}"),
        }
    }

    /// The system records of `case` replayed in Ryuzi's request order `order`: those of the
    /// recording, in its order, each shaped as the recorded one; the subtypes the recording shows
    /// absent from stdout are not written. Returns the run's records.
    fn assert_task_case(name: &str, order: &[usize]) -> Vec<Json> {
        let case = task_case(name);
        let run = replay_tasks(&case, order);
        let records = records(&run);
        let expect = &case["expect"];
        assert_eq!(
            run.requests.len() as i64,
            expect["providerRequests"].integer(),
            "{name}"
        );
        let created = match name {
            "fg-write" => Some(("written.txt", "WRITTEN\n")),
            "fg-bash" | "fg-bash-diff" | "fg-two" | "fg-pair" => Some(("made.txt", "MADE\n")),
            "bg-bash" => Some(("made.txt", "MADE\nMADE\n")),
            _ => None,
        };
        if let Some((file, contents)) = created {
            let actual = fs::read_to_string(run.dirs.workspace.join(file)).unwrap();
            assert_eq!(actual.replace("\r\n", "\n"), contents, "{name}");
        }
        let system: Vec<&Json> = records
            .iter()
            .filter(|record| record["type"].str() == "system")
            .collect();
        let kinds: Vec<String> = system
            .iter()
            .map(|record| format!("system/{}", record["subtype"].str()))
            .collect();
        assert_eq!(
            kinds,
            expect["systemSequence"].strings(),
            "{}",
            run.stdout()
        );
        let mut bound = Vec::new();
        let later = system
            .iter()
            .filter(|record| record["subtype"].str() != "init");
        for (ours, recorded) in later.zip(expect["systemRecords"].array()) {
            let subtype = recorded["subtype"].str();
            assert_shaped(ours, recorded, subtype, &mut bound);
        }
        for absent in expect["absentFromStdout"].strings() {
            assert!(!kinds.contains(&format!("system/{absent}")), "{absent}");
        }
        records
    }

    /// The task_progress records of `records`: the sub-agent's tool uses so far and its last
    /// tool's name in each.
    fn progress(records: &[Json]) -> Vec<(i64, String)> {
        records
            .iter()
            .filter(|record| record.get("subtype").map(Json::str) == Some("task_progress"))
            .map(|record| {
                let usage = &record["usage"];
                (
                    usage["tool_uses"].integer(),
                    record["last_tool_name"].str().to_owned(),
                )
            })
            .collect()
    }

    /// A foreground task names its output independently of creating the empty file
    /// (chunk-aqsawjv1.js, Sk, and chunk-7667f2b3.js, Ay and P4a), also where the automatic
    /// switch may move it to the background (F12 R34).
    #[test]
    fn a_foreground_task_names_its_output_when_creation_fails() {
        for auto in [false, true] {
            names_its_output_when_creation_fails(auto);
        }
    }

    fn names_its_output_when_creation_fails(auto: bool) {
        let case = task_case("fg-read");
        let mut setup = setup(&case["localSettings"]["permissions"]);
        if auto {
            let switch = ("RYUZI_AUTO_BACKGROUND_TASKS", "1".to_owned());
            setup.env.push(switch);
        }
        setup.files.push(("root/blocked", "regular file"));
        setup.files.push(("ws/note.txt", "NOTE-SEVENTEEN\n"));
        setup
            .env
            .push(("RYUZI_TMPDIR", "{root}/blocked".to_owned()));
        let run = ToolRun::new(&STREAM_JSON, &setup, |ws| {
            (0..4).map(|n| task_script(&case, n, ws)).collect()
        });
        assert_eq!(run.code(), Some(0), "{}", run.stderr());
        assert_eq!(run.stderr(), "");
        let stream = records(&run);
        let notification = stream
            .iter()
            .find(|record| record.get("subtype").map(Json::str) == Some("task_notification"))
            .unwrap();
        assert_eq!(notification["status"].str(), "completed");
        let file = Path::new(notification["output_file"].str());
        assert!(file.starts_with(run.dirs.harness().join("blocked/ryuzi")));
        let suffix = Path::new(notification["session_id"].str())
            .join("tasks")
            .join(format!("{}.output", notification["task_id"].str()));
        assert!(file.ends_with(suffix));
    }

    /// A foreground sub-agent that reads a file: its start, one task_progress for its Read, its
    /// change and its notification, with no list of background tasks
    /// (fixtures/background/task-records-print.json, fg-read).
    #[test]
    fn a_foreground_sub_agents_tool_use_writes_task_progress() {
        let records = assert_task_case("fg-read", &[0, 1, 2, 3]);
        assert_eq!(progress(&records), [(1, "Read".to_owned())]);
    }

    /// A foreground sub-agent's two replies with one call each, and one reply with two calls:
    /// one task_progress per tool use, counting them (fg-two and fg-pair).
    #[test]
    fn each_tool_use_of_a_sub_agent_writes_its_own_task_progress() {
        for name in ["fg-two", "fg-pair"] {
            let order: Vec<usize> = (0..task_case(name)["queue"].array().len()).collect();
            let records = assert_task_case(name, &order);
            let expected = [(1, "Read".to_owned()), (2, "Bash".to_owned())];
            assert_eq!(progress(&records), expected, "{name}");
        }
    }

    /// A background sub-agent's tool use writes task_progress between its start and its end, as
    /// the comparator's does. The sub-agent runs beside the main conversation, as the
    /// recording's raced (bg-read): each conversation takes a Read, then the text.
    #[test]
    fn a_background_sub_agents_tool_use_writes_task_progress() {
        let records = assert_task_case("bg-read", &[0, 1, 2, 3, 4, 5]);
        assert_eq!(progress(&records), [(1, "Read".to_owned())]);
    }

    /// A sub-agent whose Bash or Write call creates a file writes no subagent_file_changes
    /// record, even with the Bash edit diff enabled. No run writes task_summary or agents_killed.
    #[test]
    fn a_sub_agents_file_change_writes_no_file_change_or_summary_record() {
        assert_task_case("fg-bash", &[0, 1, 2, 3]);
        assert_task_case("fg-bash-diff", &[0, 1, 2, 3]);
        assert_task_case("fg-write", &[0, 1, 2, 3]);
        assert_task_case("bg-bash", &[0, 1, 2, 3, 4, 5]);
    }
}

#[test]
fn print_denies_webfetch_without_a_matching_rule() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let input = format!(
        r#"{{"url":"https://{}/page.html","prompt":"Summarize the page."}}"#,
        listener.local_addr().unwrap()
    );
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch the page.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch(domain:example.com)",
        ],
        &Setup::default(),
        |_| {
            vec![tool_use_script(
                "msg_fetch",
                "toolu_fetch",
                "WebFetch",
                &input,
            )]
        },
    );
    listener.set_nonblocking(true).unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(run.bodies().len(), 2);
    assert_eq!(run.result()["permission_denials"].array().len(), 1);
    let results = run.tool_results(1);
    assert_eq!(
        results[0]["content"].str(),
        "Ryuzi requested permissions to use WebFetch, but you haven't granted it yet."
    );
    assert_eq!(results[0]["is_error"], Json::Bool(true));
}

#[test]
fn print_webfetch_refuses_an_invalid_hostname_before_dispatch() {
    let proxy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let setup = Setup {
        env: vec![(
            "HTTPS_PROXY",
            format!("http://{}", proxy.local_addr().unwrap()),
        )],
        ..Setup::default()
    };
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| {
            vec![webfetch_script(
                "toolu_fetch_invalid",
                "https://a%24b.example.invalid/",
                "Read it.",
            )]
        },
    );
    assert!(
        run.output.status.success(),
        "{}",
        String::from_utf8_lossy(&run.output.stderr)
    );
    assert_eq!(run.bodies().len(), 2);
    let result = &run.tool_results(1)[0];
    assert_eq!(result["is_error"], Json::Bool(true));
    assert!(result["content"].str().contains("InputValidationError"));
    proxy.set_nonblocking(true).unwrap();
    assert_eq!(
        proxy.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

fn fetch_setup(cert: &[u8]) -> Setup {
    Setup {
        env: vec![
            ("NO_PROXY", "127.0.0.1".into()),
            ("HTTPS_PROXY", "http://127.0.0.1:1".into()),
            ("SSL_CERT_FILE", "../webfetch-ca.pem".into()),
        ],
        contents: vec![("root/webfetch-ca.pem".into(), cert.to_vec())],
        ..Setup::default()
    }
}

fn webfetch_script(id: &str, url: &str, prompt: &str) -> String {
    let input = serde_json::json!({"url": url, "prompt": prompt}).to_string();
    tool_use_script(id, id, "WebFetch", &input)
}

#[test]
fn print_webfetch_applies_the_domain_rule_fixtures_before_transport() {
    let documents = [
        include_str!("../../../tests/fixtures/settings/webfetch-domain-rules-print.json"),
        include_str!("../../../tests/fixtures/settings/webfetch-domain-wildcards-print.json"),
    ];
    for document in documents {
        let fixture: serde_json::Value = serde_json::from_str(document).unwrap();
        for case in fixture["cases"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let outcome = case["outcome"].as_str().unwrap();
            // The TLS fixture below answers with TLS. The cleartext-only receiver is separate.
            if outcome == "tlsFailed" {
                continue;
            }
            let receiver = FetchReceiver::new();
            let target = receiver.url("https", "/c09.txt");
            let port = target.split('/').nth(2).unwrap().split(':').nth(1).unwrap();
            let url = match case["url"].as_str() {
                Some("localhost") => target.replace("127.0.0.1", "localhost"),
                Some("dotless") => target.replace("127.0.0.1", "c09host"),
                Some("httpIp") => receiver.url("http", "/c09.txt"),
                _ => target.clone(),
            };
            let mut setup = fetch_setup(&receiver.cert);
            setup.trusted = case["trusted"].as_bool().unwrap_or(true);
            for source in ["user", "project", "local"] {
                if let Some(permissions) = case["files"].get(source) {
                    setup.settings.push((
                        source,
                        serde_json::json!({"permissions": permissions})
                            .to_string()
                            .replace("{pagePort}", port),
                    ));
                }
            }
            let mut argv = vec!["-p", "Fetch the page.", "--output-format", "json"];
            if let Some(args) = case["caseArguments"].as_array() {
                argv.extend(args.iter().map(|arg| arg.as_str().unwrap()));
            }
            let mut receiver = Some(receiver);
            let fetched = outcome == "fetched";
            let server = fetched.then(|| receiver.take().unwrap().receive(|_, stream| {
                stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 5\r\n\r\nheron").unwrap();
            }, 1));
            let run = ToolRun::new(&argv, &setup, |_| {
                vec![webfetch_script("toolu_fetch_rule", &url, "Read it.")]
            });
            assert!(run.output.status.success(), "{name}");
            let count = if fetched { 3 } else { 2 };
            assert_eq!(run.bodies().len(), count, "{name}");
            let result = &run.tool_results(count - 1)[0];
            let expected = match outcome {
                "fetched" => "Mock reply.".into(),
                "notGranted" => "Ryuzi requested permissions to use WebFetch, but you haven't granted it yet.".into(),
                "denied" => format!("WebFetch denied access to domain:{}.", case["host"].as_str().unwrap_or("127.0.0.1")),
                "dotlessRefused" => "WebFetch cannot fetch localhost or other hostnames without a dot. To reach a local server, use Bash with curl instead.".into(),
                other => panic!("unrecognized outcome {other}"),
            };
            assert_eq!(result["content"].str(), expected, "{name}");
            assert_eq!(
                result.get("is_error"),
                (!fetched).then_some(&Json::Bool(true)),
                "{name}"
            );
            assert_eq!(
                run.result()["permission_denials"].array().len(),
                usize::from(matches!(outcome, "notGranted" | "denied")),
                "{name}"
            );
            if let Some(server) = server {
                assert!(
                    server.join().unwrap()[0].starts_with("GET /c09.txt "),
                    "{name}"
                );
            } else {
                receiver.unwrap().assert_idle();
            }
            let stderr = String::from_utf8_lossy(&run.output.stderr);
            if case["stderrUtf8"]
                .as_str()
                .is_some_and(|line| !line.is_empty())
            {
                assert!(stderr.contains("Ignoring 1 permissions.allow entry from .ryuzi/settings.json: this workspace has not been trusted."), "{stderr}");
            }
            for (source, expected) in &setup.settings {
                assert_eq!(
                    fs::read_to_string(settings_file(&run.dirs, source)).unwrap(),
                    *expected,
                    "{name}"
                );
            }
        }
    }
}

#[test]
fn print_webfetch_ignores_an_unavailable_extra_ca_file() {
    let (port, _client, _server) = common::refused_port::held();
    let address = format!("127.0.0.1:{port}");
    let setup = Setup {
        env: vec![
            ("NO_PROXY", "127.0.0.1".into()),
            ("SSL_CERT_FILE", "../not-found.pem".into()),
        ],
        ..Setup::default()
    };
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| {
            vec![webfetch_script(
                "toolu_fetch_no_ca",
                &format!("https://{address}/"),
                "Read it.",
            )]
        },
    );
    let result = &run.tool_results(1)[0];
    assert_eq!(result["is_error"], Json::Bool(true));
    assert_eq!(
        result["content"].str(),
        format!("connect ECONNREFUSED {address}")
    );
    assert_eq!(run.bodies().len(), 2);
}

#[test]
fn print_webfetch_upgrades_http_before_contacting_a_cleartext_server() {
    use std::io::Read;

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/page.html", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        listener.set_nonblocking(true).unwrap();
        let until = std::time::Instant::now() + Duration::from_secs(10);
        let mut stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(
                        std::time::Instant::now() < until,
                        "the client did not connect"
                    );
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("could not accept the fixture connection: {error}"),
            }
        };
        stream.set_nonblocking(false).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut first = [0];
        stream.read_exact(&mut first).unwrap();
        stream
            .write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n")
            .unwrap();
        first[0]
    });
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch(domain:127.0.0.1)",
        ],
        &Setup {
            env: vec![("NO_PROXY", "127.0.0.1".into())],
            ..Setup::default()
        },
        |_| vec![webfetch_script("toolu_fetch_cleartext", &url, "Read it.")],
    );
    assert_eq!(server.join().unwrap(), 0x16, "TLS handshake content type");
    assert_eq!(run.bodies().len(), 2);
    let result = &run.tool_results(1)[0];
    assert_eq!(result["is_error"], Json::Bool(true));
    assert!(result["content"].str().starts_with("TLS handshake failed:"));
}

#[test]
fn print_webfetch_reads_pages_at_utf16_offsets() {
    let receiver = FetchReceiver::new();
    let url = receiver.url("https", "/page.txt");
    let mut setup = fetch_setup(&receiver.cert);
    setup.scripts_for_main_model = true;
    setup
        .env
        .push(("ANTHROPIC_SMALL_FAST_MODEL", "fixture-helper".into()));
    let page = "abc🌱🍃tail";
    let server = receiver.receive(
        move |_, stream| {
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Encoding: fixture-encoding\r\nContent-Length: {}\r\n\r\n{page}",
                page.len(),
            )
            .unwrap();
        },
        1,
    );
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| {
            [5, 11]
                .into_iter()
                .map(|offset| {
                    let id = format!("toolu_fetch_offset_{offset}");
                    let input =
                        serde_json::json!({"url": url, "prompt": "Read it.", "offset": offset});
                    tool_use_script(&id, &id, "WebFetch", &input.to_string())
                })
                .collect()
        },
    );
    server.join().unwrap();
    let bodies = run.bodies();
    let helper_prompt = bodies[1]["messages"].array()[0]["content"].array()[0]["text"].str();
    assert!(
        helper_prompt.contains("\n---\n🍃tail\n---\n"),
        "{helper_prompt}"
    );
    assert_eq!(
        bodies.len(),
        4,
        "the exhausted offset makes no helper request"
    );
    assert_eq!(
        run.tool_results(3)[0]["content"].str(),
        "Nothing left to read from offset 11: this page's text is 11 characters long."
    );
}

#[test]
fn print_webfetch_reads_tls_and_summarizes_cached_pages_in_isolation() {
    let receiver = FetchReceiver::new();
    let http_url = receiver.url("http", "/page.html?test=1");
    let https_url = receiver.url("https", "/page.html?test=1");
    let mut setup = fetch_setup(&receiver.cert);
    setup.scripts_for_main_model = true;
    setup.env.extend([
        (
            "ANTHROPIC_SMALL_FAST_MODEL",
            "anthropic::fixture-helper".into(),
        ),
        (
            "ANTHROPIC_DEFAULT_HAIKU_MODEL",
            "unused-fixture-helper".into(),
        ),
    ]);
    let server = receiver.receive(
        |_, stream| {
            let html = concat!(
                "<html><head><title>Loopback document</title></head><body>",
                "<h1>Garden guide</h1><p>The marker is <strong>heron</strong>.</p></body></html>",
            );
            let wire = oxiarc_lzw::z::compress(html.as_bytes(), 16).unwrap();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Encoding: compress\r\nContent-Length: {}\r\n\r\n",
                wire.len()
            ).unwrap();
            stream.write_all(&wire).unwrap();
        },
        2,
    );
    let run = ToolRun::new_with_argv(
        |_| {
            [
                "-p",
                "Fetch the page.",
                "--output-format",
                "json",
                "--allowedTools",
                "WebFetch(domain:*.0.0.1)",
            ]
            .map(str::to_owned)
            .to_vec()
        },
        &setup,
        |_| {
            vec![
                webfetch_script("toolu_fetch_http", &http_url, "What is the marker?"),
                webfetch_script("toolu_fetch_https", &https_url, "Read the title."),
                webfetch_script("toolu_fetch_again", &https_url, "Identify the heading."),
            ]
        },
    );
    let requests = server.join().unwrap();
    assert_eq!(
        requests[0],
        format!(
            "GET /page.html?test=1 HTTP/1.1\r\nAccept: text/markdown, text/html, */*\r\n\
             User-Agent: ryuzi/{}\r\nAccept-Encoding: gzip, compress, deflate, br\r\n\
             Host: {}\r\nConnection: keep-alive\r\n",
            env!("CARGO_PKG_VERSION"),
            http_url.split('/').nth(2).unwrap()
        )
    );
    assert_eq!(requests[1], requests[0]);
    let bodies = run.bodies();
    assert_eq!(
        bodies
            .iter()
            .map(|body| body["model"].str())
            .collect::<Vec<_>>(),
        [
            MODEL,
            "fixture-helper",
            MODEL,
            "fixture-helper",
            MODEL,
            "fixture-helper",
            MODEL
        ]
    );
    for (index, question) in [
        (1, "What is the marker?"),
        (3, "Read the title."),
        (5, "Identify the heading."),
    ] {
        let body = &bodies[index];
        assert!(body
            .get("tools")
            .is_none_or(|tools| tools.array().is_empty()));
        let messages = &body["messages"].array();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["role"].str(), "user");
        let prompt = messages[0]["content"].array()[0]["text"].str();
        assert!(prompt.contains("The marker is **heron**."), "{prompt}");
        assert!(
            prompt.contains("Loopback document\n\nGarden guide\n============"),
            "{prompt}"
        );
        assert!(prompt.contains(question));
        assert!(!prompt.contains("Fetch the page."));
        assert_eq!(
            run.tool_results(index + 1)[0]["content"].str(),
            "Mock reply."
        );
    }
    assert_success(&run.result(), 4, "TLS WebFetch with cache reuse");
}

#[test]
fn print_webfetch_follows_only_the_recorded_same_origin_redirects() {
    let changed_port = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let proxy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let receiver = FetchReceiver::new();
    let paths = [
        "/redir-same",
        "/redir-other-host",
        "/redir-other-port",
        "/redir-empty",
        "/chain/10",
        "/chain/11",
    ];
    let url = |path| receiver.url("https", path);
    let urls = paths.map(url);
    let origin = url("");
    let port = origin.rsplit_once(':').unwrap().1;
    let other_host = format!("https://127.0.0.2:{port}/page.html");
    let other_port = format!("https://{}/page.html", changed_port.local_addr().unwrap());
    let mut setup = fetch_setup(&receiver.cert);
    setup.env.retain(|(name, _)| *name != "HTTPS_PROXY");
    setup.env.extend([
        (
            "HTTPS_PROXY",
            format!("http://{}", proxy.local_addr().unwrap()),
        ),
        ("ANTHROPIC_SMALL_FAST_MODEL", "fixture-helper".into()),
    ]);
    setup.scripts_for_main_model = true;
    let destinations = (other_host, other_port);
    let server = receiver.receive(move |request, stream| {
        let target = request.split_ascii_whitespace().nth(1).unwrap();
        let location = match target {
            "/redir-same" => Some("/page.html".into()),
            "/redir-other-host" => Some(destinations.0.clone()),
            "/redir-other-port" => Some(destinations.1.clone()),
            target if target.starts_with("/chain/") && target != "/chain/0" => {
                let n = target[7..].parse::<usize>().unwrap();
                Some(format!("/chain/{}", n - 1))
            }
            _ => None,
        };
        if let Some(location) = location {
            write!(stream, "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\n\r\n").unwrap();
        } else if target == "/redir-empty" {
            stream.write_all(b"HTTP/1.1 302 Found\r\nContent-Length: 0\r\n\r\n").unwrap();
        } else {
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 5\r\n\r\nheron").unwrap();
        }
    }, 27);
    let fixture = common::fixture("authorization/webfetch-limits-print.json");
    let results = fixture["cases"][0]["expect"]["toolResults"].array();
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| {
            urls.iter()
                .zip(results)
                .map(|(url, result)| {
                    webfetch_script(result["tool_use_id"].str(), url, "Summarize the page.")
                })
                .collect()
        },
    );
    assert_eq!(run.bodies().len(), 9);
    for (result, index) in results.iter().zip([2, 3, 4, 5, 7, 8]) {
        let actual = run.tool_results(index).pop().unwrap();
        let expected = result["content"].str().replace("{pagePort}", port).replace(
            "{pagePort+1}",
            &changed_port.local_addr().unwrap().port().to_string(),
        );
        assert_eq!(actual["tool_use_id"], result["tool_use_id"]);
        assert_eq!(actual["content"].str(), expected);
        assert_eq!(actual.get("is_error"), result.get("is_error"));
    }
    let mut expected_paths: Vec<_> = [
        "/redir-same",
        "/page.html",
        "/redir-other-host",
        "/redir-other-port",
        "/redir-empty",
    ]
    .map(str::to_owned)
    .to_vec();
    expected_paths.extend(
        (0..=10)
            .rev()
            .chain((1..=11).rev())
            .map(|n| format!("/chain/{n}")),
    );
    let requests = server.join().unwrap();
    assert_eq!(
        requests
            .iter()
            .map(|request| request.split_ascii_whitespace().nth(1).unwrap())
            .collect::<Vec<_>>(),
        expected_paths
    );
    for untouched in [proxy, changed_port] {
        untouched.set_nonblocking(true).unwrap();
        assert_eq!(
            untouched.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
}

#[test]
fn print_webfetch_returns_the_recorded_non_page_results_without_a_summary() {
    let receiver = FetchReceiver::new();
    let urls = [
        receiver
            .url("https", "/page.html")
            .replace("127.0.0.1", "localhost"),
        receiver
            .url("https", "/page.html")
            .replace("127.0.0.1", "ryuziprobe"),
        receiver.url("https", "/missing.html"),
        receiver.url("https", "/error500"),
        "ftp://127.0.0.1/page.html".to_owned(),
    ];
    let setup = fetch_setup(&receiver.cert);
    let fixture = common::fixture("authorization/webfetch-limits-print.json");
    let outcomes = fixture["cases"][1]["expect"]["toolResults"].array();
    // The unavailable-port case is covered separately, alongside the extra CA fallback.
    let results = [
        &outcomes[0],
        &outcomes[1],
        &outcomes[2],
        &outcomes[3],
        &outcomes[5],
    ];
    let server = receiver.receive(
        |request, stream| {
            let status = if request.starts_with("GET /missing.html ") {
                "404 Not Found"
            } else {
                "500 Internal Server Error"
            };
            write!(stream, "HTTP/1.1 {status}\r\nContent-Length: 0\r\n\r\n").unwrap();
        },
        2,
    );
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| {
            urls.iter()
                .zip(results)
                .map(|(url, result)| {
                    webfetch_script(result["tool_use_id"].str(), url, "Summarize the page.")
                })
                .collect()
        },
    );
    assert_eq!(run.bodies().len(), 6);
    for (i, result) in results.into_iter().enumerate() {
        let actual = run.tool_results(i + 1).pop().unwrap();
        assert_eq!(actual["tool_use_id"], result["tool_use_id"]);
        assert_eq!(actual["content"], result["content"]);
        assert_eq!(actual.get("is_error"), result.get("is_error"));
    }
    let requests = server.join().unwrap();
    assert!(requests[0].starts_with("GET /missing.html "));
    assert!(requests[1].starts_with("GET /error500 "));
}

#[test]
fn print_webfetch_does_not_summarize_an_incomplete_page() {
    let receiver = FetchReceiver::new();
    let url = receiver.url("https", "/incomplete");
    let setup = fetch_setup(&receiver.cert);
    let server = receiver.receive(
        |_, stream| {
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\none")
                .unwrap();
            stream.conn.send_close_notify();
        },
        1,
    );
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| vec![webfetch_script("toolu_fetch_incomplete", &url, "Read it.")],
    );
    assert!(server.join().unwrap()[0].starts_with("GET /incomplete "));
    assert_eq!(run.bodies().len(), 2);
    let result = &run.tool_results(1)[0];
    assert_eq!(result["is_error"], Json::Bool(true));
    assert!(!result["content"].str().is_empty());
}

#[test]
fn print_webfetch_saves_binary_results_under_the_session() {
    for (media, extension, bytes, size, persist) in [
        (
            "application/octet-stream",
            "bin",
            vec![1, 2, 3, 0xff],
            "4 bytes",
            true,
        ),
        (
            "application/octet-stream",
            "bin",
            (0..=255).cycle().take(4096).collect(),
            "4KB",
            true,
        ),
        ("image/png", "png", hex(PNG), "96 bytes", true),
        (
            "application/octet-stream",
            "bin",
            vec![1, 2, 3, 0xff],
            "4 bytes",
            false,
        ),
    ] {
        let receiver = FetchReceiver::new();
        let target = format!("/page.{extension}");
        let url = receiver.url("https", &target);
        let setup = fetch_setup(&receiver.cert);
        let body = bytes.clone();
        let server = receiver.receive(
            move |_, stream| {
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: {media}\r\nContent-Length: {}\r\n\r\n",
                    body.len(),
                )
                .unwrap();
                stream.write_all(&body).unwrap();
            },
            1,
        );
        let mut args = vec![
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ];
        if !persist {
            args.push("--no-session-persistence");
        }
        let run = ToolRun::new(&args, &setup, |_| {
            vec![webfetch_script("toolu_fetch_binary", &url, "Read it.")]
        });
        assert!(server.join().unwrap()[0].starts_with(&format!("GET {target} ")));
        let bodies = run.bodies();
        assert_eq!(bodies.len(), 3);
        assert_eq!(bodies[1]["model"].str(), MODEL);
        let results = run.tool_results(2);
        let result = results[0]["content"].str();
        if !persist {
            assert_eq!(result, "Mock reply.");
            assert!(!run.dirs.dir("config").join("projects").exists());
            continue;
        }
        let (summary, saved) = result
            .split_once(&format!(
                "\n\n[Binary content ({media}, {size}) also saved to "
            ))
            .unwrap_or_else(|| panic!("unexpected result for {target}: {result}"));
        assert_eq!(summary, "Mock reply.");
        let path = Path::new(saved.strip_suffix(']').unwrap());
        let directory = path.parent().unwrap();
        assert!(directory.starts_with(run.dirs.dir("config")));
        assert_eq!(directory.file_name().unwrap(), "tool-results");
        assert_eq!(
            directory.parent().unwrap().file_name().unwrap(),
            run.result()["session_id"].str()
        );
        assert_eq!(path.extension().unwrap(), extension);
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}

#[test]
fn print_webfetch_limits_the_html_and_helper_excerpts() {
    let receiver = FetchReceiver::new();
    let url = receiver.url("https", "/large.html");
    let setup = fetch_setup(&receiver.cert);
    let server = receiver.receive(
        |_, stream| {
            let html = format!("<p>{}</p>", "a".repeat(2 * 1024 * 1024));
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\r\n{html}",
                html.len(),
            )
            .unwrap();
        },
        1,
    );
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| vec![webfetch_script("toolu_fetch_large", &url, "Read it.")],
    );
    server.join().unwrap();
    let bodies = run.bodies();
    let helper_prompt = bodies[1]["messages"].array()[0]["content"].array()[0]["text"].str();
    let excerpt = helper_prompt.split("\n---\n").nth(1).unwrap();
    assert_eq!(excerpt.split_once("\n\n").unwrap().0.len(), 100_000);
    assert!(excerpt
        .trim_end()
        .ends_with("[Content truncated due to length...]"));
    assert_eq!(
        run.tool_results(2)[0]["content"].str(),
        "Mock reply.\n\n[WebFetch note: this page's text is 1048611 characters long and the answer above covers only characters 0 to 100000; the final 948611 were not read — to read on, call WebFetch again with the same url and offset: 100000.]"
    );
}

#[test]
fn print_webfetch_rejects_an_oversized_page_before_summarizing() {
    let receiver = FetchReceiver::new();
    let url = receiver.url("https", "/large.html");
    let setup = fetch_setup(&receiver.cert);
    let server = receiver.receive(
        |_, stream| {
            stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 10485761\r\n\r\n"
            ).unwrap();
        },
        1,
    );
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| vec![webfetch_script("toolu_fetch_oversized", &url, "Read it.")],
    );
    assert!(server.join().unwrap()[0].starts_with("GET /large.html "));
    assert_eq!(run.bodies().len(), 2);
    let results = run.tool_results(1);
    assert_eq!(results[0]["is_error"], Json::Bool(true));
    assert_eq!(
        results[0]["content"].str(),
        "maxContentLength size of 10485760 exceeded"
    );
}

fn websearch(input: &str) -> String {
    tool_use_script("msg_search", "toolu_search", "WebSearch", input)
}

#[test]
fn print_websearch_needs_explicit_consent_in_every_permission_mode() {
    // Owner decision 2026-12-14 names the destination in the refusal of web-tools-print.json.
    for flags in [
        &[][..],
        &["--permission-mode", "bypassPermissions"],
        &["--permission-mode", "dontAsk"],
        &["--permission-mode", "plan"],
        &["--permission-mode", "acceptEdits"],
        &["--allowedTools", "WebFetch"],
    ] {
        let mut argv = vec!["-p", "Search.", "--output-format", "json"];
        argv.extend_from_slice(flags);
        let service = Service::new(BIRD);
        let setup = Setup {
            env: vec![(ENDPOINT, service.url.clone())],
            ..Setup::default()
        };
        let run = ToolRun::new(&argv, &setup, |_| {
            vec![websearch(r#"{"query":"garden birds"}"#)]
        });
        service.check(false, None, None);
        assert_eq!(run.bodies().len(), 2);
        assert_eq!(run.result()["permission_denials"].array().len(), 1);
        let result = &run.tool_results(1)[0];
        assert_eq!(result["is_error"], Json::Bool(true));
        let expected = if flags.contains(&"dontAsk") {
            "Permission to use WebSearch via Exa (mcp.exa.ai) has been denied because Ryuzi is running in don't ask mode. \
             You may try other tools that fit the task in an ordinary way, but do not try to get \
             around this denial. If the task cannot be done without this action, stop and tell \
             the user what you were trying to do and why it needs this permission, and let them decide."
        } else {
            "Ryuzi requested permissions to use WebSearch via Exa (mcp.exa.ai), but you haven't granted it yet."
        };
        assert_eq!(result["content"].str(), expected, "{flags:?}");
    }
}

#[test]
fn print_websearch_is_an_isolated_service_request_and_returns_sources() {
    // Owner decision 2026-12-14 replaces the second Messages request in web-tools-print.json.
    for (openai, filter, key) in [
        (false, None, None),
        (true, None, None),
        (false, Some("allowed_domains"), Some("dummy-exa-key")),
    ] {
        let advanced = json!({"results":[{"title":"Heron","url":"https://example.org/birds",
            "publishedDate":"2026-12-01","text":"A garden visitor."}]})
        .to_string();
        let service = Service::new(if filter.is_some() { &advanced } else { BIRD });
        let mut setup = Setup {
            env: vec![(ENDPOINT, service.url.clone())],
            settings: vec![(
                "project",
                r#"{"env":{"EXA_API_KEY":"project-key","RYUZI_EXA_URL":"http://127.0.0.1:1"}}"#
                    .into(),
            )],
            trusted: true,
            ..Setup::default()
        };
        if let Some(key) = key {
            setup.env.push(("EXA_API_KEY", key.into()));
            setup.settings.extend([
                ("user", r#"{"webSearch":"exa"}"#.into()),
                (
                    "local",
                    r#"{"webSearch":"off","permissions":{"defaultMode":"yolo"}}"#.into(),
                ),
            ]);
        }
        let mut argv = vec![
            "-p",
            "Private conversation.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebSearch",
        ];
        if openai {
            setup
                .env
                .push(("OPENAI_API_KEY", "dummy-openai-key".into()));
            argv.extend(["--model", "openai::gpt-mock"]);
        }
        let run = ToolRun::new(&argv, &setup, |_| {
            let mut input = json!({"query":"garden birds"});
            if let Some(filter) = filter {
                input[filter] = json!(["example.org"]);
            }
            vec![if openai {
                web_search::openai_call()
            } else {
                websearch(&input.to_string())
            }]
        });
        let bodies = run.bodies();
        assert_eq!(bodies.len(), 2, "{}", run.stderr());
        service.check(true, key, filter.map(|_| "includeDomains"));
        if openai {
            let message = bodies[1]["messages"].array().last().unwrap();
            assert_eq!(message["role"].str(), "tool");
            assert_eq!(message["tool_call_id"].str(), "toolu_search");
            assert_eq!(message["content"].str(), ANSWER);
        } else {
            let result = &run.tool_results(1)[0];
            assert_eq!(result["tool_use_id"].str(), "toolu_search");
            assert_eq!(result["content"].str(), ANSWER);
        }
        assert!(run.result()["permission_denials"].array().is_empty());
        assert_eq!(
            run.result()["usage"]["server_tool_use"]["web_search_requests"].integer(),
            0
        );
        if let Some(key) = key {
            assert!(!format!("{:?}", run.requests).contains(key));
            assert!(!run.stdout().contains(key) && !run.stderr().contains(key));
            let config = run.dirs.dir("config");
            let mut journals = 0;
            for path in common::entries_of(config)
                .iter()
                .filter(|p| p.ends_with(".jsonl"))
            {
                let record = fs::read_to_string(config.join(path)).unwrap();
                assert!(!record.contains(key));
                journals += 1;
            }
            assert!(journals > 0);
        }
    }
}

#[test]
fn websearch_trims_the_key_and_cleans_the_tool_result() {
    for (raw, sent) in [(" \tsecret \t", Some("secret")), (" \t ", None)] {
        let bird = BIRD
            .replace("Heron", "Her\u{1b}[31mon")
            .replace("visitor.", "visitor.\u{1b}[0m secret");
        let service = Service::new(&bird);
        let run = ToolRun::new(
            &[
                "-p",
                "Search.",
                "--allowedTools",
                "WebSearch",
                "--output-format",
                "json",
            ],
            &Setup {
                env: vec![(ENDPOINT, service.url.clone()), ("EXA_API_KEY", raw.into())],
                ..Setup::default()
            },
            |_| vec![websearch(r#"{"query":"garden birds"}"#)],
        );
        service.check(true, sent, None);
        let result = &run.tool_results(1)[0];
        let expected = ANSWER.replace("Heron", "Her[31mon").replace(
            "visitor.",
            if sent.is_some() {
                "visitor.[0m [redacted]"
            } else {
                "visitor.[0m secret"
            },
        );
        assert_eq!(result["content"].str(), expected);
    }
}

#[test]
fn websearch_off_omits_and_refuses_the_tool_even_with_a_grant() {
    for settings in [
        vec![("user", "off")],
        vec![("project", "off")],
        vec![("local", "off")],
        vec![("user", "off"), ("project", "exa")],
        vec![("user", "off"), ("local", "exa")],
        vec![("project", "off"), ("local", "exa")],
    ] {
        let service = Service::new(BIRD);
        let setup = Setup {
            env: vec![(ENDPOINT, service.url.clone())],
            settings: settings
                .into_iter()
                .map(|(source, value)| (source, json!({"webSearch":value}).to_string()))
                .collect(),
            ..Setup::default()
        };
        let run = ToolRun::new(
            &[
                "-p",
                "Search.",
                "--allowedTools",
                "WebSearch",
                "--output-format",
                "json",
            ],
            &setup,
            |_| vec![websearch(r#"{"query":"garden birds"}"#)],
        );
        let bodies = run.bodies();
        assert!(!bodies[0]["tools"]
            .array()
            .iter()
            .any(|tool| tool["name"].str() == "WebSearch"));
        assert_eq!(bodies.len(), 2);
        let result = &run.tool_results(1)[0];
        assert!(result["is_error"].bool());
        assert!(result["content"].str().contains("WebSearch is disabled"));
        service.check(false, None, None);
    }
}

#[test]
fn print_websearch_refuses_ambiguous_or_malformed_filters_before_dispatch() {
    for input in [
        r#"{"query":" "}"#,
        r#"{"query":"birds","allowed_domains":["example.org"],"blocked_domains":["example.net"]}"#,
        r#"{"query":"birds","blocked_domains":[true]}"#,
    ] {
        let run = ToolRun::new(
            &[
                "-p",
                "Search.",
                "--output-format",
                "json",
                "--allowedTools",
                "WebSearch",
            ],
            &Setup::default(),
            |_| vec![websearch(input)],
        );
        assert_eq!(run.bodies().len(), 2);
        assert!(run.tool_results(1)[0]["content"]
            .str()
            .contains("InputValidationError"));
    }
}

#[test]
fn websearch_requires_a_personal_allow_and_honors_ask_and_deny() {
    // Owner decision 2026-12-14 keeps consent and sends approved searches to Exa.
    for (source, permission, allowed) in [
        ("project", r#"{"allow":["WebSearch"]}"#, false),
        (
            "user",
            r#"{"allow":["WebSearch"],"ask":["WebSearch"]}"#,
            false,
        ),
        (
            "local",
            r#"{"allow":["WebSearch"],"deny":["WebSearch"]}"#,
            false,
        ),
        ("local", r#"{"allow":["WebSearch"]}"#, true),
        ("user", r#"{"allow":["WebSearch"]}"#, true),
    ] {
        let service = Service::new(r#"{"results":[]}"#);
        let run = ToolRun::new(
            &["-p", "Search.", "--output-format", "json"],
            &Setup {
                env: vec![(ENDPOINT, service.url.clone())],
                settings: vec![(source, format!(r#"{{"permissions":{permission}}}"#))],
                trusted: true,
                ..Setup::default()
            },
            |_| {
                vec![websearch(
                    r#"{"query":"garden birds","blocked_domains":["example.org"]}"#,
                )]
            },
        );
        assert_eq!(run.bodies().len(), 2, "{source} {permission}");
        service.check(allowed, None, Some("excludeDomains"));
        if allowed {
            assert_eq!(run.tool_results(1)[0]["content"].str(), concat!(
                "Web search results for query: \"garden birds\"\n\nNo results were found.\n\n\n",
                "REMINDER: You MUST include the sources above in your response to the user using markdown hyperlinks.",
            ));
        }
    }
}

#[test]
fn websearch_service_error_returns_a_correlated_tool_error() {
    // Owner decision 2026-12-14 replaces hosted errors with the service failure.
    let service = Service::with_result(json!({"isError":true,"content":[
        {"type":"text","text":"\u{1b}[31mQuota exceeded"},
        {"type":"text","text":"Try again without dummy-secret"}
    ]}));
    let run = ToolRun::new(
        &[
            "-p",
            "Search.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebSearch",
        ],
        &Setup {
            env: vec![
                (ENDPOINT, service.url.clone()),
                ("EXA_API_KEY", "  dummy-secret  ".into()),
            ],
            ..Setup::default()
        },
        |_| vec![websearch(r#"{"query":"garden birds"}"#)],
    );
    service.check(true, Some("dummy-secret"), None);
    assert_eq!(run.bodies().len(), 2);
    let result = &run.tool_results(1)[0];
    assert_eq!(result["is_error"], Json::Bool(true));
    assert_eq!(result["tool_use_id"].str(), "toolu_search");
    assert_eq!(
        result["content"].str(),
        "[31mQuota exceeded\nTry again without [redacted]"
    );
}

/// The comparator's Glob traversal and Grep backend variables, recorded on Windows.
#[cfg(windows)]
fn search_variable_cases(tool: &str, includes: impl Fn(&str) -> bool) {
    let fixture = common::fixture("context/search-variables-print.json");
    for case in fixture["cases"]
        .array()
        .iter()
        .filter(|case| case["tool"].str() == tool && includes(case["name"].str()))
    {
        let name = case["name"].str();
        let contents = layout_contents(&fixture["layouts"][case["layout"].str()]);
        let modified = contents
            .iter()
            .enumerate()
            .map(|(i, (file, _))| (file.clone(), i as u64))
            .collect();
        let env = [
            ("CLAUDE_CODE_GLOB_HIDDEN", "RYUZI_GLOB_HIDDEN"),
            ("CLAUDE_CODE_GLOB_NO_IGNORE", "RYUZI_GLOB_NO_IGNORE"),
            (
                "CLAUDE_CODE_USE_NATIVE_FILE_SEARCH",
                "RYUZI_USE_NATIVE_FILE_SEARCH",
            ),
            ("USE_BUILTIN_RIPGREP", "USE_BUILTIN_RIPGREP"),
        ]
        .into_iter()
        .filter_map(|(reference, ryuzi)| {
            case["env"]
                .get(reference)
                .map(|value| (ryuzi, value.str().to_owned()))
        })
        .collect();
        let setup = Setup {
            trusted: true,
            contents: contents.clone(),
            modified,
            env,
            ..Setup::default()
        };
        let run = ToolRun::new(&["-p", "Search the sample."], &setup, |_| {
            case["inputs"]
                .array()
                .iter()
                .enumerate()
                .map(|(i, input)| {
                    let id = format!("toolu_search{i}");
                    tool_use_script(&format!("msg_{id}"), &id, tool, &input.to_text())
                })
                .collect()
        });
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.stderr(), "", "{name}");
        assert_eq!(
            run.requests.len(),
            case["inputs"].array().len() + 1,
            "{name}"
        );
        for (i, expected) in case["toolResults"].array().iter().enumerate() {
            let body = &run.bodies()[i + 1];
            let id = format!("toolu_search{i}");
            let input = body["messages"]
                .array()
                .iter()
                .filter(|message| message["role"].str() == "assistant")
                .flat_map(|message| message["content"].array())
                .find(|block| block.get("id").is_some_and(|value| value.str() == id))
                .unwrap();
            assert_eq!(
                input["input"].to_text(),
                case["inputs"].array()[i].to_text(),
                "{name}"
            );
            let result = run.sent_tool_results(i + 1).remove(0);
            let members = c07_members(expected.get("is_error").is_some());
            let members: Vec<&str> = members.iter().map(String::as_str).collect();
            assert_c07_result(&result, &members, &expected["content"], name);
        }
        assert_eq!(run.workspace(), workspace_entries(&contents), "{name}");
    }
}

#[test]
#[cfg(windows)]
fn print_glob_follows_the_recorded_variables() {
    search_variable_cases("Glob", |name| !name.starts_with("folders-"));
}

#[test]
#[cfg(windows)]
fn print_glob_follows_the_recorded_hidden_variable() {
    search_variable_cases("Glob", |name| name == "folders-hidden");
}

#[test]
#[cfg(windows)]
fn print_glob_follows_the_recorded_ignore_variable() {
    search_variable_cases("Glob", |name| name == "folders-ignore");
}

#[test]
#[cfg(windows)]
fn print_glob_follows_both_recorded_traversal_variables() {
    search_variable_cases("Glob", |name| {
        matches!(name, "folders-default" | "folders-both")
    });
}
#[test]
#[cfg(windows)]
fn print_grep_follows_the_recorded_variables() {
    search_variable_cases("Grep", |_| true);
}

/// Advance the test clock after 2,464 directories of eight files, one hit per directory.
/// The paths still depend on the filesystem's walk order.
#[test]
#[cfg(windows)]
fn print_grep_stops_at_the_recorded_timeout() {
    let fixture = common::fixture("context/search-timeout-print.json");
    let case = &fixture["grep"];
    let contents = (0..case["files"].integer() / 8)
        .flat_map(|dir| {
            (0..8).map(move |file| {
                (
                    format!("ws/many/d{dir:05}/f{file}.txt"),
                    if file == 0 {
                        b"needle\n".to_vec()
                    } else {
                        b"other\n".to_vec()
                    },
                )
            })
        })
        .collect();
    let setup = Setup {
        trusted: true,
        contents,
        files: vec![("root/config/test-search-clock", "19712")],
        env: vec![("RYUZI_GLOB_TIMEOUT_SECONDS", "1".into())],
        ..Setup::default()
    };
    let run = ToolRun::new(&["-p", "Search the sample."], &setup, |_| {
        case["inputs"]
            .array()
            .iter()
            .enumerate()
            .map(|(i, input)| {
                let id = format!("toolu_timeout{i}");
                tool_use_script(&format!("msg_{id}"), &id, "Grep", &input.to_text())
            })
            .collect()
    });
    assert_eq!(run.code(), Some(0));
    assert_eq!(run.requests.len(), 5);
    let result = run.sent_tool_results(1).remove(0);
    assert_eq!(result["content"], case["toolResults"].array()[0]["content"]);
    assert_eq!(result["is_error"], Json::Bool(true));

    for i in 1..4 {
        let result = run.sent_tool_results(i + 1).remove(0);
        let recorded = case["toolResults"].array()[i]["content"].str();
        let notice = recorded.split_once("\n\n").unwrap().0;
        let text = result["content"].str();
        let partial = text
            .strip_prefix(&format!("{notice}\n\n"))
            .expect("recorded incomplete-results notice");
        assert!(result.get("is_error").is_none());
        let file = |path: &str| {
            let folder = path
                .strip_prefix("many\\d")
                .unwrap()
                .strip_suffix("\\f0.txt")
                .unwrap();
            assert!(folder.parse::<usize>().unwrap() < 2500);
        };
        match i {
            1 => file(partial.strip_prefix("Found 1 file limit: 1\n").unwrap()),
            2 => {
                let path = partial
                    .strip_suffix(":1:needle\n\n[Showing results with pagination = limit: 1]")
                    .unwrap();
                file(path);
            }
            3 => {
                let (path, summary) = partial.split_once(":1\n\nFound ").unwrap();
                file(path);
                let (_, expected) = recorded.split_once(":1\n\nFound ").unwrap();
                assert_eq!(summary, expected);
            }
            _ => unreachable!(),
        }
    }
}

#[test]
#[cfg(windows)]
fn print_glob_stops_at_the_recorded_timeout() {
    let fixture = common::fixture("context/search-timeout-print.json");
    let case = &fixture["glob"];
    let contents = (0..case["files"].integer() / 8)
        .flat_map(|dir| {
            (0..8).map(move |file| {
                (
                    format!("ws/many/d{dir:05}/f{file}.txt"),
                    b"needle\n".to_vec(),
                )
            })
        })
        .collect();
    let setup = Setup {
        trusted: true,
        contents,
        // Hold the clock through the walk, then expire it at the modification-time stage.
        files: vec![("root/config/test-search-clock", "")],
        env: vec![("RYUZI_GLOB_TIMEOUT_SECONDS", "1".into())],
        ..Setup::default()
    };
    let run = ToolRun::new(&["-p", "Search the sample."], &setup, |_| {
        one_call(
            "toolu_globtimeout",
            "Glob",
            &case["inputs"].array()[1].to_text(),
        )
    });
    assert_eq!(run.code(), Some(0));
    assert_eq!(run.requests.len(), 2);
    let result = run.sent_tool_results(1).remove(0);
    assert!(result.get("is_error").is_none());
    // All 80,000 paths were counted. With no modification times, the first 100
    // are in walk order, so the notice, listing and truncation must all match.
    assert_eq!(result["content"], case["toolResults"].array()[1]["content"]);
}
