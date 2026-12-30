//! What the recordings' conditions hide or do not reach: that git is told to ask nobody by Ryuzi
//! and not by the run's own variables, that a saved credential still works, and that what is
//! stopped while it fetches leaves nothing.

use std::env;
use std::fs;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use serde_json::{json, Value};

use super::replay::{text, Run, CREATE_NO_WINDOW};
use super::{fixture, FILES, GIT};

/// The process on whose console `console_event_helper` raises Ctrl+Break.
const TARGET: &str = "RYUZI_TEST_CONSOLE_EVENT_PID";

#[link(name = "kernel32")]
extern "system" {
    fn FreeConsole() -> i32;
    fn AttachConsole(pid: u32) -> i32;
    fn SetConsoleCtrlHandler(
        handler: Option<unsafe extern "system" fn(u32) -> i32>,
        add: i32,
    ) -> i32;
    fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
}

unsafe extern "system" fn ignore(_event: u32) -> i32 {
    1
}

/// Not a test of its own: `stop` runs it in a process of its own.
#[test]
fn console_event_helper() {
    let Ok(pid) = env::var(TARGET) else { return };
    // SAFETY: plain calls on this process's console state; the handler, a plain function, makes
    // this process ignore the event it raises.
    unsafe {
        FreeConsole();
        assert_ne!(AttachConsole(pid.parse().unwrap()), 0, "attach to {pid}");
        SetConsoleCtrlHandler(Some(ignore), 1);
        assert_ne!(GenerateConsoleCtrlEvent(1, 0), 0);
        // Leave time for the event to reach this process's own handler before it detaches.
        std::thread::sleep(Duration::from_millis(100));
        FreeConsole();
    }
}

/// Stops `child` as Ctrl+Break on its console does. Windows brings a Ctrl+C that a program raises
/// to no process without a window.
fn stop(child: &Child) {
    let status = Command::new(env::current_exe().unwrap())
        .args(["unattended::console_event_helper", "--exact"])
        .env(TARGET, child.id().to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "the helper failed: {status}");
}

/// The recorded case `name` of `fixture`.
fn case<'a>(fixture: &'a Value, name: &str) -> &'a Value {
    let cases = fixture["cases"].as_array().unwrap();
    let found = cases.iter().find(|case| text(case, "name") == name);
    found.unwrap_or_else(|| panic!("no case {name}"))
}

/// Nothing of what was being fetched is left, nor a record of it, and nothing waits for the server.
fn assert_nothing_left(run: &Run) {
    run.assert_nobody_waits();
    let left = run.left(Vec::new());
    let names: Vec<&String> = left.files.keys().collect();
    assert!(
        names.iter().all(|file| !file.contains("market")),
        "{names:?}"
    );
    assert_eq!(
        left.folders,
        ["profile/plugins", "profile/plugins/marketplaces"]
    );
}

/// A clone and a download whose server is silent, stopped long before their time limits.
#[test]
fn a_stopped_add_leaves_nothing_behind() {
    for (file, name) in [(GIT, "http-no-answer"), (FILES, "url-no-answer")] {
        let fixture = fixture(file);
        let run = Run::new(&fixture, case(&fixture, name));
        let mut command = run.command(&run.argv(0));
        command.env_remove("RYUZI_PLUGIN_GIT_TIMEOUT_MS");
        let mut child = command.spawn().unwrap();
        run.until_asked(&mut child);
        stop(&child);
        let said = run.said(child.wait_with_output().unwrap());
        assert_eq!(said, (String::new(), String::new(), 130), "{name}");
        assert_nothing_left(&run);
    }
}

/// In a run with the variables `env` and a marketplace whose server is silent, does `end`, which
/// ends the run while the marketplace is refreshed: the copy that was there and its record stay.
fn assert_copy_stays(env: Value, end: impl Fn(&Run)) {
    let fixture = json!({"contributions": {"trees": {}}});
    let case = json!({
        "name": "silent-long",
        "allow": "http",
        "env": env,
        // The question whether there is anything newer fails, and the clone gets no answer.
        "web": {"*": [[404, {}, ""], "silent"]},
        "seed": [],
        "launches": [],
    });
    let run = Run::new(&fixture, &case);
    let record = json!({"far": {
        "source": {"source": "git", "url": format!("http://127.0.0.1:{}/a/b.git", run.port())},
        "installLocation": run.path("profile/plugins/marketplaces/far"),
        "lastUpdated": "2026-01-01T00:00:00.000Z",
        "autoUpdate": true,
    }});
    let known = run.path("profile/plugins/known_marketplaces.json");
    let markets = run.path("profile/plugins/marketplaces");
    fs::create_dir_all(markets.join("far")).unwrap();
    fs::write(markets.join("far/note.txt"), "a copy").unwrap();
    fs::write(&known, record.to_string()).unwrap();
    end(&run);
    run.assert_nobody_waits();
    assert_eq!(fs::read_to_string(&known).unwrap(), record.to_string());
    assert_eq!(fs::read_dir(&markets).unwrap().count(), 1);
    assert!(markets.join("far/note.txt").is_file());
}

/// A print run that ends while its automatic update fetches ends that too.
#[test]
fn a_run_that_ends_stops_its_automatic_update() {
    assert_copy_stays(json!({"FORCE_AUTOUPDATE_PLUGINS": "1"}), |run| {
        let argv = ["-p", "hi"].map(str::to_owned);
        let said = run.print_until(&argv, "Done.", |child| run.until_asked(child));
        assert_eq!(said, ("Done.\n".into(), String::new(), 0));
    });
}

/// In safe mode no automatic update begins, where the run above asks the server at once.
#[test]
fn a_run_in_safe_mode_updates_nothing() {
    let env = json!({"FORCE_AUTOUPDATE_PLUGINS": "1"});
    assert_copy_stays(env, |run| {
        let argv = ["-p", "hi", "--safe-mode"].map(str::to_owned);
        let said = run.print_until(&argv, "Done.", |_| {
            std::thread::sleep(Duration::from_secs(3));
        });
        assert_eq!(said, ("Done.\n".into(), String::new(), 0));
        let asked = run.left(Vec::new()).requests;
        assert!(asked.is_empty(), "{asked:?}");
    });
}

/// An install that is stopped while it refreshes the marketplace goes no further.
#[test]
fn a_stopped_install_goes_no_further_than_its_refresh() {
    let env = json!({"CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": ""});
    assert_copy_stays(env, |run| {
        let argv = ["plugin", "install", "p@far"].map(str::to_owned);
        let mut child = run.command(&argv).spawn().unwrap();
        run.until_asked(&mut child);
        stop(&child);
        let said = run.said(child.wait_with_output().unwrap());
        assert_eq!(said, (String::new(), String::new(), 130));
    });
}

/// Adds the repository of the recorded case `http-login`, whose server wants a sign-in, for a
/// person whose git asks: none of the run's own variables keeps it from asking, and `helper` is
/// the shell function their credential helper runs.
fn add_for_a_person(run: &Run, helper: &str) -> (String, String, i64) {
    let home = run.dirs.harness().to_string_lossy().replace('\\', "/");
    let asks = run.dirs.harness().join("asks.sh");
    fs::write(
        &asks,
        format!("#!/bin/sh\necho \"$*\" >> '{home}/person-asked'\n"),
    )
    .unwrap();
    let config = run.dirs.harness().join(".gitconfig");
    let mut settings = fs::read_to_string(&config).unwrap();
    settings += &format!(
        "[credential]\n\thelper = \"!f() {{ {}; }}; f\"\n[core]\n\taskPass = {home}/asks.sh\n",
        helper.replace("{home}", &home)
    );
    fs::write(&config, settings).unwrap();
    let mut command = run.command(&run.argv(0));
    command
        .env_remove("GIT_TERMINAL_PROMPT")
        .env("SSH_ASKPASS", &asks)
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "probe.given")
        .env("GIT_CONFIG_VALUE_0", "kept");
    let said = run.said(command.output().unwrap());
    let asked = run.dirs.harness().join("person-asked");
    assert!(!asked.exists(), "{:?}", fs::read_to_string(asked));
    said
}

/// A clone that is refused for want of credentials ends by itself, says what to do and opened no
/// question: not git's own, not its askpass program's and not a credential manager's.
#[test]
fn a_sign_in_that_is_wanted_is_asked_of_nobody() {
    let fixture = fixture(GIT);
    let run = Run::new(&fixture, case(&fixture, "http-login"));
    let (_, stderr, status) = add_for_a_person(
        &run,
        "echo $GIT_TERMINAL_PROMPT,$GCM_INTERACTIVE,$(git config credential.interactive),\
         $(git config probe.given) > '{home}/told'",
    );
    assert_eq!(status, 1, "{stderr}");
    assert!(
        stderr.contains("HTTPS authentication failed. Please ensure your git credential helper"),
        "{stderr}"
    );
    let told = fs::read_to_string(run.dirs.harness().join("told")).unwrap();
    assert_eq!(told, "0,never,false,kept\n");
    assert_nothing_left(&run);
}

/// A credential that a helper holds is used, and nothing Ryuzi says or writes has it.
#[test]
fn a_saved_credential_still_works() {
    let fixture = fixture(GIT);
    let run = Run::new(&fixture, case(&fixture, "http-login"));
    let (stdout, stderr, status) =
        add_for_a_person(&run, "echo username=person; echo password=s3cr3t-word");
    assert_eq!(status, 1, "{stderr}");
    let left = run.left(Vec::new());
    let sent: Vec<&Value> = left.requests.iter().map(|r| &r["authorization"]).collect();
    assert_eq!(sent, [&Value::Null, &json!("Basic")]);
    for said in left.files.values().chain([&stdout, &stderr]) {
        assert!(!said.contains("s3cr3t-word"), "{said}");
    }
}

/// Installs from a fetched marketplace in which `linked` has become a link to the same thing
/// outside its folder: nothing is installed.
fn assert_not_followed(linked: &str) {
    let fixture = fixture(GIT);
    let run = Run::new(&fixture, case(&fixture, "github"));
    let argv = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
    let said = run.said(run.command(&run.argv(0)).output().unwrap());
    assert_eq!(said.2, 0, "{said:?}");
    let inside = run
        .path("profile/plugins/marketplaces/c10-market")
        .join(linked);
    let outside = run.dirs.harness().join("outside");
    fs::rename(&inside, &outside).unwrap();
    fs::write(outside.join("private.txt"), "s3cr3t-word").unwrap();
    let link = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([&inside, &outside].map(|path| path.to_string_lossy().replace('/', "\\")))
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .unwrap();
    assert!(link.status.success(), "{link:?}");
    let install = argv(&["plugin", "install", "c10-plugin@c10-market"]);
    let said = run.said(run.command(&install).output().unwrap());
    assert_eq!(said.2, 1, "{said:?}");
    let cache = run.path("profile/plugins/cache/c10-market/c10-plugin");
    let copies = fs::read_dir(cache).map_or(0, Iterator::count);
    assert_eq!(copies, 0);
    let records = run.path("profile/plugins/installed_plugins.json");
    assert!(!records.exists());
}

#[test]
fn a_manifest_outside_a_fetched_marketplace_is_not_read() {
    assert_not_followed(".ryuzi-plugin");
}

#[test]
fn an_entry_that_leads_out_of_a_fetched_marketplace_is_not_installed() {
    assert_not_followed("plugins/c10-plugin");
}
