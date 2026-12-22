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
use super::super::child;
use super::end_of;
use crate::adapters::output::profile::tests::Scratch;
use crate::adapters::output::tools::Local;
use crate::application::tools::Effects;
use crate::application::workflow::globals::Reference;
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
        let run = Check::Run(Grant::SavedScript);
        assert_eq!(session.writes(&scripts.join("new.js")), run);
        assert_eq!(session.writes(&scripts.join("sub").join("new.js")), run);
        let other = session.folder().with_file_name("other");
        for path in [
            scripts.join("note.txt"),
            scripts.join("new.JS"),
            session.folder().join("workflows").join("new.js"),
            other.join("workflows").join("scripts").join("new.js"),
        ] {
            let decision = session.writes(&path);
            assert!(!matches!(decision, Check::Run(_)), "{}", path.display());
        }
        // A file of its own that is already there is written too, once it was read.
        fs::write(scripts.join("own.js"), "kept").unwrap();
        session.reads(&scripts.join("own.js"));
        assert_eq!(session.writes(&scripts.join("own.js")), run);
        let outside = plain(&session.scratch.0.join("outside.js"));
        fs::write(&outside, "kept").unwrap();
        fs::hard_link(&outside, scripts.join("linked.js")).unwrap();
        session.reads(&scripts.join("linked.js"));
        let decision = session.writes(&scripts.join("linked.js"));
        assert!(!matches!(decision, Check::Run(_)), "{decision:?}");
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

/// A spelling that leads out of the saved scripts, or that Windows reads as another name, is
/// asked about as any other file is: `..`, a short 8.3 name, a stream, a trailing dot or space.
/// So is the folder in another letter case, which the comparator does not take for the
/// Session's own (chunk-jr8btpsj.js `om`, whose `uve` compares the letters as written).
#[test]
fn a_spelling_that_leaves_the_saved_scripts_asks() {
    let mut session = Session::new("wf-spelling", Policy::default());
    let scripts = session.scripts();
    fs::create_dir_all(scripts.join("sub")).unwrap();
    let run = Check::Run(Grant::SavedScript);
    let within = scripts.join("sub").join("..").join("new.js");
    assert_eq!(session.writes(&within), run);
    let (folder, flows) = (session.folder(), Path::new("workflows").join("scripts"));
    let mut paths = vec![
        scripts.join("..").join("new.js"),
        scripts.join("sub").join("..").join("..").join("new.js"),
        scripts.join("..").join("..").join("new.js"),
        folder.join("workflows").join("SCRIPTS").join("new.js"),
        folder.join("Workflows").join("scripts").join("new.js"),
        folder.with_file_name("SID").join(flows).join("new.js"),
    ];
    if cfg!(windows) {
        for name in [
            r"sub~1\new.js",
            "new~1.js",
            r"sub.\new.js",
            r"sub \new.js",
            "a.txt:new.js",
        ] {
            paths.push(PathBuf::from(format!(r"{}\{name}", scripts.display())));
        }
    }
    for path in paths {
        let decision = session.writes(&path);
        assert!(!matches!(decision, Check::Run(_)), "{}", path.display());
    }
}

/// The saved scripts are read without a question under their own letters alone: in another
/// letter case Read asks and a scriptPath is refused (chunk-jr8btpsj.js `im`, whose `q6t`
/// compares the letters as written). The files are there, so on Windows only the spelling
/// tells the two apart.
#[test]
fn another_letter_case_is_not_the_projects_folder() {
    let mut session = Session::new("wf-case", allowing());
    let written = |session: &Path| {
        let scripts = session.join("workflows").join("scripts");
        fs::create_dir_all(&scripts).unwrap();
        fs::write(scripts.join("a.js"), marker("kept")).unwrap();
        scripts.join("a.js")
    };
    let own = written(&session.folder());
    session.reads(&own);
    let decision = session.checked(&json!({"scriptPath": own}));
    assert!(matches!(decision, Check::Run(_)), "{decision:?}");
    let other = written(&plain(&session.scratch.0).join("PROJECT").join("sid"));
    let input = json!({"file_path": other}).to_string();
    let decision = session.actions.check(&call("toolu_r", "Read", &input));
    assert!(matches!(decision, Check::Ask(_)), "{decision:?}");
    let decision = session.checked(&json!({"scriptPath": other}));
    assert!(matches!(decision, Check::Refuse(..)), "{decision:?}");
}

/// A scriptPath takes any file of the project's folder, as the comparator reads the whole of it
/// without a question (chunk-jr8btpsj.js `iNe` and `im`), but a saved conversation, which holds
/// no script; and nothing beside that folder.
#[test]
fn a_script_file_loads_from_the_projects_folder() {
    let mut session = Session::new("wf-project", allowing());
    let project = session.folder().parent().unwrap().to_path_buf();
    let results = session.folder().join("tool-results");
    let mut check = |file: &Path| {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, marker("kept")).unwrap();
        session.checked(&json!({"scriptPath": file}))
    };
    for file in [
        project.join("kept.js"),
        results.join("fetched.txt"),
        project.join("other").join("notes").join("kept.js"),
    ] {
        let decision = check(&file);
        assert!(matches!(decision, Check::Run(_)), "{}", file.display());
    }
    for file in [
        project.join("sid.jsonl"),
        project.join("old.JSONL").join("part.js"),
        project.with_file_name("project.js"),
        project.with_file_name("project-2").join("kept.js"),
    ] {
        let decision = check(&file);
        assert!(matches!(decision, Check::Refuse(..)), "{}", file.display());
    }
}

/// The rules that hold a running script's workflow({ scriptPath }) are those of the moment: a
/// Read deny rule or a folder taken away while it runs keeps the file from it (the comparator
/// asks for the rules at each read, chunk-b9n4x7ks.js `y6l`).
#[test]
fn a_child_is_held_to_the_rules_of_its_moment() {
    let session = Session::new("wf-live", allowing());
    let ws = plain(&session.scratch.0.join("ws"));
    let added = plain(&session.scratch.0.join("added"));
    fs::create_dir_all(&added).unwrap();
    for folder in [&ws, &added] {
        fs::write(folder.join("flow.js"), marker("kept")).unwrap();
    }
    let beside = added.join("flow.js").to_string_lossy().into_owned();
    session.actions.judged().places.add(added.clone());
    let judged = session.actions.judged().clone();
    let reader = session.actions.script_reader(&judged).unwrap();
    let runner = session.actions.effects.workflow_runner().unwrap();
    let loads = |path: &str| {
        let named = Reference::ScriptPath(path.to_owned());
        child(&Default::default(), runner.as_ref(), Some(&reader), &named).is_ok()
    };
    assert_eq!((loads("flow.js"), loads(&beside)), (true, true));
    session.actions.judged().places.remove(&added);
    assert_eq!((loads("flow.js"), loads(&beside)), (true, false));
    let rule = Rule {
        tool: "Read".into(),
        content: Some("flow.js".into()),
    };
    (session.actions.judged().policy).add(Kind::Deny, rule, Source::Session);
    assert_eq!((loads("flow.js"), loads(&beside)), (false, false));
}

/// A saved scripts folder, or one in it, that leads elsewhere through a junction is judged by where
/// it leads:
/// outside the working directories its files are not read, and writing there asks.
#[cfg(windows)]
#[test]
fn a_saved_scripts_folder_that_leads_elsewhere_asks() {
    let mut session = Session::new("wf-junction", allowing());
    let elsewhere = plain(&session.scratch.0.join("elsewhere"));
    fs::create_dir_all(&elsewhere).unwrap();
    fs::write(elsewhere.join("a.js"), marker("elsewhere")).unwrap();
    fs::create_dir_all(session.folder().join("workflows")).unwrap();
    // The folder itself, then a folder in it.
    for link in [session.scripts(), session.scripts().join("sub")] {
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        let linked = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&elsewhere)
            .output()
            .is_ok_and(|output| output.status.success());
        assert!(linked, "no junction");
        let decision = session.checked(&json!({"scriptPath": link.join("a.js")}));
        let writing = session.writes(&link.join("new.js"));
        // The junction goes before the folders are removed.
        fs::remove_dir(&link).unwrap();
        let Check::Refuse(result, _) = decision else {
            panic!("the file was not refused");
        };
        assert!(
            result
                .content
                .starts_with("<tool_use_error>scriptPath must be a script path"),
            "{}",
            result.content
        );
        assert!(matches!(writing, Check::Ask(_)), "{writing:?}");
    }
}
