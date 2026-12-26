//! Replays the cases of fixtures/terminal/prompt-option-clicks-120x40.json (f02-terminal-interaction
//! R65) against the packaged binary: one Turn a case, the recorded gesture on the prompt's cell,
//! and what it did there.
//!
//! Ryuzi's prompts have no auto-mode choice, so the choices above that row of a Bash prompt are
//! drawn one row lower than recorded, and its number 4 is 3.

use std::fs;
use std::path::Path;

use crate::common;
use crate::common::json::{quote, Json};
use crate::common::mock::{text_script, tool_use_script};
use crate::common::shell::{
    exit_by_ctrl_c_twice, inverse_runs, keys, quick, raw, row, sleep, text, wait_for,
    wait_for_rows, wait_gone, Capture, Probe, Step, PRODUCT, VERSION,
};
use crate::mouse::{queued, report};

const FIXTURE: &str = "terminal/prompt-option-clicks-120x40.json";
const HEIGHT: usize = 40;
const MODEL: &str = "claude-opus-5-5";
const PLAN: &str = "## Plan\n\n1. PLAN_STEP_ONE\n2. PLAN_STEP_TWO\n";

const COLOR: &str = r#"{"question":"Which color?","header":"Color","multiSelect":false,"options":[{"label":"Red","description":"Red option"},{"label":"Blue","description":"Blue option"}]}"#;
const WIDE: &str = r#"{"question":"Which color?","header":"Color","multiSelect":false,"options":[{"label":"Red","description":"Red option"},{"label":"Blue","description":"Blue option whose description is long enough to widen the list of options here"}]}"#;
const SIZE: &str = r#"{"question":"Which size?","header":"Size","multiSelect":false,"options":[{"label":"Small","description":"Small option"},{"label":"Large","description":"Large option"}]}"#;
const PARTS: &str = r#"{"question":"Which parts?","header":"Parts","multiSelect":true,"options":[{"label":"A","description":"A option"},{"label":"B","description":"B option"},{"label":"C","description":"C option"}]}"#;
const LAYOUT: &str = r###"{"question":"Which layout?","header":"Layout","multiSelect":false,"options":[{"label":"Rows","description":"Stacked rows","preview":"## Rows\n\n- one\n- two"},{"label":"Grid","description":"A grid","preview":"## Grid\n\n| a | b |\n|---|---|\n| 1 | 2 |"}]}"###;

/// What a case's gesture did to its prompt.
#[derive(PartialEq)]
enum Outcome {
    Approved,
    Declined,
    Open,
}

/// One case's Turn: its tool calls, each with its id, and the screens it goes through.
struct Turn<'a> {
    name: &'a str,
    case: &'a Json,
    prompt: &'a str,
    /// The replies of the Provider, in order.
    replies: Vec<String>,
    /// The id of the call each recorded result answers, in the recording's order.
    ids: Vec<String>,
    /// The first prompt's text, then each key and the text of the page it leads to.
    first: &'static str,
    pages: Vec<(&'static str, &'static str)>,
    /// What the prompt shows until it is gone.
    footer: &'static str,
    outcome: Outcome,
    /// The requests the Turn makes before the gesture.
    before: usize,
}

/// Replays `names` in one launch, one Turn each.
pub fn replay(names: &[&str]) {
    let fixture = common::fixture(FIXTURE);
    let probe = Probe::with_short_home();
    // Long enough that the Bash prompt's second choice wraps, as the recording's does.
    let workspace = probe.dir_of_length(72);
    probe.seed_profile(&[&workspace]);
    let turns: Vec<Turn> = names
        .iter()
        .enumerate()
        .map(|(i, name)| turn(&fixture, i, name, &workspace))
        .collect();
    let launch = turns[0].case;
    if let Some(settings) = launch.get("settings") {
        probe.write_settings(&settings.to_text());
    }
    let scripts: Vec<String> = turns.iter().flat_map(|turn| turn.replies.clone()).collect();
    let mock = queued(&probe, MODEL, &scripts);
    let log = probe.dir("clipboard").join("writes.jsonl");
    fs::write(&log, "").unwrap();
    let mut env = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ("CLIPBOARD_STAND_IN_LOG", log.to_string_lossy().into_owned()),
    ];
    if let Some(Json::Object(members)) = launch.get("env") {
        for (key, value) in members {
            assert_eq!(key, "CLAUDE_CODE_DISABLE_MOUSE_CLICKS");
            env.push(("RYUZI_DISABLE_MOUSE_CLICKS", value.str().to_owned()));
        }
    }
    let mode = match turns.iter().any(|turn| turn.prompt == "plan") {
        true => "plan",
        false => "default",
    };
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    for (i, turn) in turns.iter().enumerate() {
        steps.extend(turn.steps(&fixture, i));
    }
    // A click away from the prompts drops any selection, which Ctrl+C would copy.
    steps.push(raw(
        "clear",
        &reports(&[(0, 2, 100, 'M'), (0, 2, 100, 'm')]),
    ));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", mode],
        &workspace,
        (120, 40),
        &steps,
        &env,
    );
    assert_eq!(capture.exit_code(), 0, "{names:?}");
    let requests: Vec<Json> = mock
        .finish()
        .iter()
        .map(|request| Json::parse(request["bodyUtf8"].str()))
        .filter(|body| body.get("model").is_some_and(|model| model.str() == MODEL))
        .collect();
    let mut expected = 0;
    for (i, turn) in turns.iter().enumerate() {
        expected += turn.before + usize::from(turn.outcome == Outcome::Approved);
        turn.check(&fixture, i, &capture, &requests, &probe, &workspace);
    }
    assert_eq!(requests.len(), expected, "{names:?}");
}

/// The reports of `(button, row, column, end)`, rows and columns counted from 0.
fn reports(events: &[(u8, i64, i64, char)]) -> String {
    events
        .iter()
        .map(|&(button, row, column, end)| report(i64::from(button), row, column, end))
        .collect()
}

/// Ryuzi's row for the recording's `row` of a case of `prompt`.
fn mapped(prompt: &str, row: i64) -> i64 {
    match (prompt, row) {
        ("bash" | "bash2", 25..=35) | ("rule", 34..=35) => row + 1,
        _ => row,
    }
}

fn turn<'a>(fixture: &'a Json, i: usize, name: &'a str, workspace: &Path) -> Turn<'a> {
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    let prompt = case["prompt"].str();
    let id = |k: usize| format!("toolu_{i}_{k}");
    let call = |k: usize, tool: &str, input: &str| {
        tool_use_script(&format!("msg_{i}_{k}"), &id(k), tool, input)
    };
    let bash = |command: &str, description: &str| {
        format!(
            r#"{{"command":{},"description":{}}}"#,
            quote(command),
            quote(description)
        )
    };
    let file = |name: &str| quote(&workspace.join(name).display().to_string());
    let ask = |questions: &[&str]| {
        let input = format!(r#"{{"questions":[{}]}}"#, questions.join(","));
        vec![call(0, "AskUserQuestion", &input)]
    };
    let mut pages = Vec::new();
    let mut footer = "Esc to cancel";
    let (replies, ids, first) = match prompt {
        "bash" => {
            let input = bash(&format!("mkdir m{i}"), &format!("Create directory m{i}"));
            (
                vec![call(0, "Bash", &input)],
                vec![id(0)],
                "Do you want to proceed?",
            )
        }
        "bash2" => {
            let calls = [1, 2].map(|k| {
                let input = bash(&format!("mkdir n{k}"), &format!("Create directory n{k}"));
                (id(k), "Bash", input)
            });
            let ids = vec![id(1), id(2)];
            (
                vec![tools_script(i, &calls)],
                ids,
                "Do you want to proceed?",
            )
        }
        "rule" => {
            fs::write(
                workspace.join("package.json"),
                r#"{"name":"ws","version":"1.0.0","scripts":{"build":"echo built"}}"#,
            )
            .unwrap();
            let input = bash("npm run build", "Build the project");
            (
                vec![call(0, "Bash", &input)],
                vec![id(0)],
                "Do you want to proceed?",
            )
        }
        "edit" => {
            let name = format!("target{i}.txt");
            fs::write(workspace.join(&name), "alpha\nbeta\ngamma\n").unwrap();
            let read = format!(r#"{{"file_path":{}}}"#, file(&name));
            let edit = format!(
                r#"{{"file_path":{},"old_string":"beta","new_string":"BETA"}}"#,
                file(&name)
            );
            let replies = vec![call(0, "Read", &read), call(1, "Edit", &edit)];
            (replies, vec![id(0), id(1)], "Do you want to make this edit")
        }
        "plan" => {
            footer = "ctrl+g to edit";
            let write = format!(
                r#"{{"file_path":"{{{{plan_file}}}}","content":{}}}"#,
                quote(PLAN)
            );
            let replies = vec![call(0, "Write", &write), call(1, "ExitPlanMode", "{}")];
            (replies, vec![id(0), id(1)], "Would you like to proceed?")
        }
        "single" => (ask(&[COLOR]), vec![id(0)], "4. Chat about this"),
        "wide" => (ask(&[WIDE]), vec![id(0)], "4. Chat about this"),
        "multi" => (ask(&[PARTS]), vec![id(0)], "5. Chat about this"),
        "preview" => (ask(&[LAYOUT]), vec![id(0)], "Chat about this"),
        "review" | "page2" => {
            pages.push(("1", "❯ 1. Small"));
            if prompt == "review" {
                pages.push(("1", "❯ 1. Submit answers"));
            }
            (ask(&[COLOR, SIZE]), vec![id(0)], "❯ 1. Red")
        }
        other => panic!("unknown prompt {other}"),
    };
    let before = match prompt {
        "edit" | "plan" => 2,
        _ => 1,
    };
    let mut turn = Turn {
        name,
        case,
        prompt,
        replies,
        ids,
        first,
        pages,
        footer,
        outcome: Outcome::Open,
        before,
    };
    turn.outcome = turn.recorded_outcome();
    if case.get("select").is_some() {
        // Hold the first reply so that the transcript can be selected before the prompt opens.
        turn.replies[0].insert_str(0, "@delay 3000\n\n");
    }
    if turn.outcome == Outcome::Approved {
        turn.replies
            .push(text_script(&format!("msg_{i}_done"), &format!("DONE-{i}.")));
    }
    turn
}

/// One reply that holds several tool calls.
fn tools_script(i: usize, calls: &[(String, &str, String)]) -> String {
    let mut script = String::new();
    for (index, (id, name, input)) in calls.iter().enumerate() {
        let one = tool_use_script(&format!("msg_{i}"), id, name, input);
        // Keep one message start and one end, and number the blocks.
        let events: Vec<&str> = one.split_inclusive("\n\n").collect();
        assert_eq!(events.len(), 6, "{one}");
        if index == 0 {
            script.push_str(events[0]);
        }
        for event in &events[1..4] {
            script.push_str(&event.replace(r#""index":0"#, &format!(r#""index":{index}"#)));
        }
        if index + 1 == calls.len() {
            script.push_str(events[4]);
            script.push_str(events[5]);
        }
    }
    script
}

impl Turn<'_> {
    /// Whether the recording's screen after the gesture still shows the prompt, and if not,
    /// whether a request followed.
    fn recorded_outcome(&self) -> Outcome {
        let shown = match &self.case["after"]["rows"] {
            Json::String(same) => {
                assert_eq!(same, "same");
                true
            }
            Json::Object(rows) => rows.iter().any(|(_, text)| {
                [
                    "Do you want to",
                    "Would you like to proceed?",
                    "Enter to select",
                    "Submit answers",
                ]
                .iter()
                .any(|marker| text.str().contains(marker))
            }),
            other => panic!("{other:?}"),
        };
        let before = match self.prompt {
            "edit" | "plan" => 2,
            _ => 1,
        };
        match shown {
            true => Outcome::Open,
            false if self.case["mainRequests"].integer() > before => Outcome::Approved,
            false => Outcome::Declined,
        }
    }

    /// Whether the case's prompt is a question drawn by the fullscreen renderer, which is compared
    /// row by row.
    fn question(&self) -> bool {
        !matches!(self.prompt, "bash" | "bash2" | "rule" | "edit" | "plan")
            && self.case.get("settings").is_none()
    }

    /// The recorded screen `rows` from the dialog's upper rule down, blank rows included.
    fn dialog(&self, rows: &Json) -> Vec<(usize, String)> {
        let Json::Object(rows) = rows else {
            panic!("{rows:?}");
        };
        let at = |row: &str| row.parse::<usize>().unwrap();
        let top = rows
            .iter()
            .filter(|(row, text)| at(row) >= 20 && text.str().chars().all(|c| c == '─'))
            .map(|(row, _)| at(row))
            .min()
            .unwrap_or_else(|| panic!("{}: no rule", self.name));
        (top..HEIGHT)
            .map(|row| {
                let text = rows.iter().find(|(shown, _)| at(shown) == row);
                (row, text.map_or("", |(_, text)| text.str()).to_owned())
            })
            .collect()
    }

    /// The recorded rows after a gesture that did not answer the prompt.
    fn left<'b>(&'b self, fixture: &'b Json) -> &'b Json {
        match &self.case["after"]["rows"] {
            // The same as before the gesture.
            Json::String(_) => &fixture["screens"][self.case["before"].str()]["rows"],
            rows => rows,
        }
    }

    fn steps(&self, fixture: &Json, i: usize) -> Vec<Step> {
        let label = |what: &str| format!("{what}-{i}");
        let at = self.case.get("atMs").map(Json::integer);
        let mut steps = Vec::new();
        if self.case.get("select").is_some() {
            steps.extend([
                text(&label("go"), "Go."),
                keys(&label("enter"), &["Enter"]),
                wait_for(&label("running"), "esc to interrupt"),
            ]);
            let select = &self.case["select"];
            let cell = |end: usize, axis: usize| select[end][axis].integer();
            steps.push(raw(
                &label("select"),
                &reports(&[
                    (0, cell(0, 0), cell(0, 1), 'M'),
                    (32, cell(1, 0), cell(1, 1), 'M'),
                    (0, cell(1, 0), cell(1, 1), 'm'),
                ]),
            ));
        } else {
            steps.extend([text(&label("go"), "Go."), keys(&label("enter"), &["Enter"])]);
        }
        let mut shown = self.first;
        for (page, (key, next)) in self.pages.iter().enumerate() {
            steps.push(wait_for(&format!("page-{page}-{i}"), shown));
            // A page's click waits its own 300 ms; its keys do not.
            steps.push(text(&format!("answer-{page}-{i}"), key));
            shown = next;
        }
        let prompted = wait_for(&label("prompt"), shown);
        match at {
            // The recording's time from the prompt's words to the click.
            Some(100) => steps.push(quick(prompted)),
            Some(ms) => steps.extend([quick(prompted), sleep(&label("wait"), ms as u64)]),
            None => steps.extend([prompted, sleep(&label("wait"), 400)]),
        }
        if let Some(pre) = self.case.get("keys") {
            for (k, key) in pre.array().iter().enumerate() {
                let label = format!("key-{k}-{i}");
                steps.push(match key.str().strip_prefix("text:") {
                    Some(words) => text(&label, words),
                    None => keys(&label, &[key.str()]),
                });
            }
            if self.question() {
                // The click acts on the screen that the keys left.
                let before = &fixture["screens"][self.case["before"].str()]["rows"];
                let rows = self.dialog(before);
                steps.push(wait_for_rows(&label("keyed"), &rows, HEIGHT));
            }
        }
        steps.extend(self.gesture(i));
        match self.outcome {
            Outcome::Approved => {
                steps.push(wait_for(&label("done"), &format!("DONE-{i}.")));
            }
            Outcome::Declined => steps.push(wait_gone(&label("gone"), self.footer)),
            Outcome::Open => {
                if self.question() {
                    let rows = self.dialog(self.left(fixture));
                    steps.push(wait_for_rows(&label("drawn"), &rows, HEIGHT));
                }
                // A gesture that changes nothing has no frame to wait for.
                steps.extend([
                    sleep(&label("after"), 700),
                    keys(&label("esc"), &["Esc"]),
                    wait_gone(&label("gone"), self.footer),
                ]);
            }
        }
        steps
    }

    fn gesture(&self, i: usize) -> Vec<Step> {
        let label = format!("click-{i}");
        let cell = &self.case["cell"];
        let (row, column) = (mapped(self.prompt, cell[0].integer()), cell[1].integer());
        let click = |button| reports(&[(button, row, column, 'M'), (button, row, column, 'm')]);
        match self.case["gesture"].str() {
            "click" => vec![raw(&label, &click(0))],
            "ctrl" => vec![raw(&label, &click(16))],
            "drag" => {
                let to = &self.case["to"];
                let (to_row, to_column) = (mapped(self.prompt, to[0].integer()), to[1].integer());
                vec![raw(
                    &label,
                    &reports(&[
                        (0, row, column, 'M'),
                        (32, to_row, to_column, 'M'),
                        (0, to_row, to_column, 'm'),
                    ]),
                )]
            }
            "double" => {
                let gap = self.case["gapMs"].integer() as u64;
                let first = quick(raw(&format!("first-{i}"), &click(0)));
                // A later click waits for the prompt the first one brought up.
                let between = if self.name == "bash2-double-late" {
                    vec![
                        wait_for(&format!("second-{i}"), "Create directory n2"),
                        sleep(&format!("gap-{i}"), 400),
                    ]
                } else {
                    vec![sleep(&format!("gap-{i}"), gap)]
                };
                let mut steps = vec![first];
                steps.extend(between);
                if self.name == "multi-o2-twice" {
                    // The second click takes back the choice that the first one's frame shows. The
                    // wait adds nothing to the recorded gap once that frame is drawn.
                    steps.push(quick(wait_for(&format!("chosen-{i}"), "2. [✔] B")));
                }
                steps.push(raw(&label, &click(0)));
                steps
            }
            other => panic!("unknown gesture {other}"),
        }
    }

    /// Compares the Turn's requests and screens with what the gesture did in the recording.
    fn check(
        &self,
        fixture: &Json,
        i: usize,
        capture: &Capture,
        requests: &[Json],
        probe: &Probe,
        workspace: &Path,
    ) {
        let name = self.name;
        let recorded = self.case["toolResults"].array();
        let result = |id: &str| {
            requests.iter().find_map(|body| {
                body["messages"].array().iter().find_map(|message| {
                    let Json::Array(blocks) = &message["content"] else {
                        return None;
                    };
                    blocks.iter().find(|block| {
                        block
                            .get("tool_use_id")
                            .is_some_and(|used| used.str() == id)
                    })
                })
            })
        };
        let text = |content: &Json| match content {
            Json::String(text) => text.clone(),
            other => other.to_text(),
        };
        let normal = |content: &Json| {
            let mut text = text(content);
            for (form, path) in [("{ws}", workspace), ("{profile}", probe.profile.as_path())] {
                let path = path.display().to_string();
                text = text
                    .replace(&path, form)
                    .replace(&path.replace('\\', "/"), form);
            }
            // The plan file's name is random, and the Edit cases' files are one a Turn.
            if let Some(start) = text.find(r"{profile}\plans\") {
                let start = start + r"{profile}\plans\".len();
                let end = start + text[start..].find(".md").unwrap();
                let file = text[start..end].to_owned();
                text = text.replace(&file, "{plan}");
            }
            text.replace(&format!("target{i}.txt"), "target.txt")
        };
        let approved = |id: &str| {
            result(id).is_some_and(|result| {
                !result.get("is_error").is_some_and(Json::bool)
                    && !text(&result["content"]).contains("doesn't want to proceed")
            })
        };
        // The recording's results, call by call: those the gesture's answer added among them.
        for (k, id) in self.ids.iter().enumerate() {
            let Some(recording) = recorded.get(k) else {
                // The recording's click answered nothing for this call.
                if self.name != "bash2-double" {
                    assert!(!approved(id), "{name}: call {k} approved");
                }
                continue;
            };
            let result = result(id).unwrap_or_else(|| panic!("{name}: no result of call {k}"));
            // The rule cases' command answers as the host's npm does.
            if self.prompt == "rule" {
                continue;
            }
            assert_eq!(
                result.get("is_error").is_some_and(Json::bool),
                recording["isError"].bool(),
                "{name}: call {k}"
            );
            // The first call of an edit or a plan prepares it, and its words follow the file's
            // earlier Turns.
            if !(matches!(self.prompt, "edit" | "plan") && k == 0) {
                assert_eq!(
                    normal(&result["content"]),
                    recording["content"].str(),
                    "{name}: call {k}"
                );
            }
        }
        // Words typed for the plan go with its approval.
        for words in self.case.get("texts").map(Json::array).unwrap_or_default() {
            let sent = requests.iter().any(|body| {
                body["messages"].array().iter().any(|message| {
                    matches!(&message["content"], Json::Array(blocks) if blocks
                        .iter()
                        .any(|block| block.get("text") == Some(words)))
                })
            });
            assert!(sent, "{name}: {words:?} not sent");
        }
        if self.outcome == Outcome::Approved && self.prompt == "rule" {
            assert!(result(&self.ids[0]).is_some(), "{name}");
        }
        if self.name == "bash2-double" {
            // The first call ran; the second prompt's decline is no approval.
            assert!(workspace.join("n1").is_dir(), "{name}");
            assert!(!workspace.join("n2").exists(), "{name}");
        }
        if self.outcome == Outcome::Open {
            self.check_screen(fixture, i, capture);
        }
    }

    /// The prompt after a gesture that did not answer it, as the recording drew it.
    fn check_screen(&self, fixture: &Json, i: usize, capture: &Capture) {
        let name = self.name;
        let screen = capture.screen(&format!("after-{i}"));
        let left = self.left(fixture);
        if self.case.get("settings").is_some() {
            // The classic renderer draws the dialog from the top.
            assert!(
                (0..40).any(|at| row(screen, at) == "❯ 1. Red"),
                "{name}: the focus moved"
            );
        } else if self.question() {
            // The dialog is the recording's, from its upper rule down.
            let rows = self.dialog(left);
            let top = rows[0].0;
            for (at, want) in &rows {
                assert_eq!(&row(screen, *at), want, "{name}: row {at}");
            }
            let runs = |runs: Vec<(usize, usize, usize)>| -> Vec<(usize, usize, usize)> {
                runs.into_iter().filter(|run| run.0 >= top).collect()
            };
            let recorded = self.case["after"]["inverse"]
                .array()
                .iter()
                .map(|run| {
                    let part = |k: usize| run[k].integer() as usize;
                    (part(0), part(1), part(2))
                })
                .collect();
            assert_eq!(runs(inverse_runs(screen)), runs(recorded), "{name}");
        } else {
            // The focus is on the choice the recording gave it to.
            let Json::Object(rows) = left else {
                panic!("{left:?}");
            };
            let (at, focused) = rows
                .iter()
                .map(|(at, text)| (at.parse::<usize>().unwrap(), text.str()))
                .filter(|(at, _)| *at >= 20)
                .find_map(|(at, text)| {
                    let focused = text.trim_start().strip_prefix("❯ ")?;
                    Some((at, focused))
                })
                .unwrap_or_else(|| panic!("{name}: no focus"));
            let number = match (self.prompt, &focused[..2]) {
                ("bash" | "bash2" | "rule", "4.") => "3.",
                (_, number) => number,
            };
            let at = mapped(self.prompt, at as i64) as usize;
            assert!(
                row(screen, at)
                    .trim_start()
                    .starts_with(&format!("❯ {number}")),
                "{name}: row {at} is {:?}",
                row(screen, at)
            );
        }
    }
}
