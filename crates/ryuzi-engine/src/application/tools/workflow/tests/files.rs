//! Script files over the machine's file system (F12 R66; ticket 46): what the print-mode replay
//! of fixtures/background/workflow-paths-print.json cannot put in a queued reply. A launch's
//! returned path is edited and passed to a later call; a file changes between the review of a
//! call and its launch (chunk-8d7sd4x9.js, `checkPermissions` hands `call` the script it read);
//! and the question a write into the Session's saved scripts does or does not ask.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::super::super::tests::call;
use super::super::super::{Actions, Cancel, Check, Report};
use super::end_of;
use crate::adapters::output::profile::tests::Scratch;
use crate::adapters::output::tools::Local;
use crate::domain::permission::{Grant, Kind, Mode, Places, Policy, Rule, Source};
use crate::domain::session::Entrypoint;

/// The script of a workflow that returns `value`.
fn marker(value: &str) -> String {
    format!(
        "export const meta = {{ name: 'reused', description: 'Marker reused' }};\nreturn \
         '{value}';\n"
    )
}

/// A Session in `scratch`: the working directory `ws`, and its folder under the profile's
/// project.
struct Session {
    scratch: Scratch,
    actions: Actions<Local>,
}

impl Session {
    fn new(name: &str, policy: Policy) -> Session {
        let scratch = Scratch::new(name);
        fs::create_dir_all(scratch.0.join("ws")).unwrap();
        let places = Places {
            working: vec![plain(&scratch.0.join("ws"))],
            home: None,
        };
        let mut actions = Actions::new(policy, places, Local::new(|_| None, false))
            .for_client(Default::default(), Entrypoint::Print);
        let results = plain(&scratch.0).join("project").join("sid");
        actions.set_session("sid", results.join("tool-results"));
        Session { scratch, actions }
    }

    fn folder(&self) -> PathBuf {
        plain(&self.scratch.0).join("project").join("sid")
    }

    fn scripts(&self) -> PathBuf {
        self.folder().join("workflows").join("scripts")
    }

    /// Checks a Workflow call of `input`: the decision.
    fn checked(&mut self, input: &Value) -> Check {
        self.actions
            .check(&call("toolu_wf46", "Workflow", &input.to_string()))
    }

    /// Launches the Workflow call of `input`, which was checked: the path it reports.
    fn launched(&mut self, input: &Value, grant: Grant) -> String {
        let call = call("toolu_wf46", "Workflow", &input.to_string());
        let (result, report) = self.actions.run_workflow(&call, grant);
        let Report::Workflow { record, .. } = report else {
            panic!("no launch: {}", result.content);
        };
        record["scriptPath"].as_str().expect("a path").to_owned()
    }

    /// The notice of the next run that ends.
    fn ended(&mut self) -> String {
        end_of(&mut self.actions.workflows).notice
    }

    /// Reads the file at `path`, which a Write or an Edit of an existing file needs first.
    fn reads(&mut self, path: &Path) {
        let call = call("toolu_r", "Read", &json!({"file_path": path}).to_string());
        let Check::Run(grant) = self.actions.check(&call) else {
            panic!("{} is not read without a question", path.display());
        };
        self.actions.run(&call, grant, &Cancel::default());
    }

    fn writes(&mut self, path: &Path) -> Check {
        let input = json!({"file_path": path, "content": marker("written")});
        self.actions
            .check(&call("toolu_w", "Write", &input.to_string()))
    }
}

/// `path` without the verbatim prefix a canonical path carries on Windows.
fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text))
}

/// A policy that lets Workflow run.
fn allowing() -> Policy {
    let mut policy = Policy::default();
    let rule = Rule {
        tool: "Workflow".into(),
        content: None,
    };
    policy.allow(rule, Source::Local);
    policy
}

/// An inline launch saves its script and names the file; the file, edited, runs its new text when
/// its returned path is passed back, is reported by that path and saves no other file.
#[test]
fn a_returned_path_runs_the_edited_script() {
    let mut session = Session::new("wf-reuse", allowing());
    let input = json!({"script": marker("first")});
    assert!(matches!(session.checked(&input), Check::Run(_)));
    let saved = session.launched(&input, Grant::Rule(Source::Local));
    assert_eq!(Path::new(&saved).parent(), Some(&*session.scripts()));
    let name = Path::new(&saved).file_name().unwrap().to_string_lossy();
    assert!(
        name.starts_with("reused-wf_") && name.ends_with(".js"),
        "{name}"
    );
    assert_eq!(fs::read_to_string(&saved).unwrap(), marker("first"));
    assert!(session.ended().contains("<result>\"first\"</result>"));

    fs::write(&saved, marker("second").replace('\n', "\r\n")).unwrap();
    let again = json!({"scriptPath": saved});
    assert!(matches!(session.checked(&again), Check::Run(_)));
    assert_eq!(session.launched(&again, Grant::Rule(Source::Local)), saved);
    assert!(session.ended().contains("<result>\"second\"</result>"));
    assert_eq!(fs::read_dir(session.scripts()).unwrap().count(), 1);
}

/// What was read for the review is what runs: the file may change or go after the question.
#[test]
fn a_file_changed_after_its_review_does_not_change_what_runs() {
    let mut session = Session::new("wf-review", Policy::default());
    let file = plain(&session.scratch.0.join("ws").join("flow.js"));
    fs::write(&file, marker("reviewed")).unwrap();
    let input = json!({"scriptPath": "flow.js"});
    assert!(matches!(session.checked(&input), Check::Ask(_)));
    fs::write(&file, marker("unreviewed")).unwrap();
    session.launched(&input, Grant::Mode);
    assert!(session.ended().contains("<result>\"reviewed\"</result>"));

    assert!(matches!(session.checked(&input), Check::Ask(_)));
    fs::remove_file(&file).unwrap();
    session.launched(&input, Grant::Mode);
    assert!(session.ended().contains("<result>\"unreviewed\"</result>"));
}

/// A `.js` file of the Session's saved scripts is written without a question, in dontAsk too; a
/// file of another name there is not, nor one in another Session's folder, nor a second hard
/// link of a file that lies elsewhere. A deny or ask rule still decides.
#[test]
fn only_the_sessions_own_saved_scripts_are_written_without_a_question() {
    for mode in [Mode::Default, Mode::DontAsk] {
        let mut policy = Policy::default();
        policy.mode = mode;
        let mut session = Session::new("wf-write", policy);
        let scripts = session.scripts();
        fs::create_dir_all(&scripts).unwrap();
        let run = Check::Run(Grant::Workspace);
        assert_eq!(session.writes(&scripts.join("new.js")), run);
        assert_eq!(session.writes(&scripts.join("sub").join("new.js")), run);
        let other = session.folder().with_file_name("other");
        for path in [
            scripts.join("note.txt"),
            scripts.join("new.JS"),
            session.folder().join("workflows").join("new.js"),
            other.join("workflows").join("scripts").join("new.js"),
        ] {
            assert_ne!(session.writes(&path), run, "{}", path.display());
        }
        // A file of its own that is already there is written too, once it was read.
        fs::write(scripts.join("own.js"), "kept").unwrap();
        session.reads(&scripts.join("own.js"));
        assert_eq!(session.writes(&scripts.join("own.js")), run);
        let outside = plain(&session.scratch.0.join("outside.js"));
        fs::write(&outside, "kept").unwrap();
        fs::hard_link(&outside, scripts.join("linked.js")).unwrap();
        session.reads(&scripts.join("linked.js"));
        assert_ne!(session.writes(&scripts.join("linked.js")), run);
    }
    for kind in [Kind::Deny, Kind::Ask] {
        let mut policy = Policy::default();
        let rule = Rule {
            tool: "Write".into(),
            content: None,
        };
        policy.add(kind, rule, Source::Local);
        let mut session = Session::new("wf-write-ruled", policy);
        let file = session.scripts().join("new.js");
        assert!(
            !matches!(session.writes(&file), Check::Run(_)),
            "{kind:?} rule"
        );
    }
}

/// A saved scripts folder that leads elsewhere through a junction is judged by where it leads:
/// outside the working directories its files are not read, and writing there asks.
#[cfg(windows)]
#[test]
fn a_saved_scripts_folder_that_leads_elsewhere_asks() {
    let mut session = Session::new("wf-junction", allowing());
    let elsewhere = plain(&session.scratch.0.join("elsewhere"));
    fs::create_dir_all(&elsewhere).unwrap();
    fs::write(elsewhere.join("a.js"), marker("elsewhere")).unwrap();
    fs::create_dir_all(session.folder().join("workflows")).unwrap();
    let linked = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(session.scripts())
        .arg(&elsewhere)
        .output()
        .is_ok_and(|output| output.status.success());
    assert!(linked, "no junction");
    let file = session.scripts().join("a.js");
    let Check::Refuse(result, _) = session.checked(&json!({"scriptPath": file})) else {
        panic!("the file was not refused");
    };
    assert!(
        result
            .content
            .starts_with("<tool_use_error>scriptPath must be a script path"),
        "{}",
        result.content
    );
    assert!(matches!(
        session.writes(&session.scripts().join("new.js")),
        Check::Ask(_)
    ));
    // The junction goes before the folders are removed.
    fs::remove_dir(session.scripts()).unwrap();
}
