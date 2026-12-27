//! A background Session in a worktree that waits for an attached Client (ticket
//! f12-background-and-delegated-work/40), at seam AS5: a temporary profile and git repository, the
//! piped `--bg -w` launch, `agents --json`, git's view of the worktree, and a second Client that
//! attaches on the inbox Windows pseudo console at 120x40 and answers the permission prompt,
//! against tests/fixtures/background/bg-worktree-permission.json (`expected.launch`,
//! `waitingOnPermission`, `attach` and `afterApproval`).
//!
//! The recording's spellings become Ryuzi's: the name in the header and the launch block
//! (ADR 0003), the logo cells (ADR 0001), the `.ryuzi` project folder and the git lock reason
//! (ADR 0005, ADR 0087). The dialog has no choice that switches to auto mode (ADR 0025), so the
//! rows above that choice sit one row lower and `No` is choice 3. The Session's name, the job's
//! detail and its tempo come from the label and state requests, which Ryuzi sends after a Turn and
//! with a helper Model only (report.rs): the Session keeps its prompt as its name, no name is drawn under the dialog (so the
//! dialog sits one row lower again, as in attach-two-observers-120x40.json) and the title carries
//! the product's name. `logs` is ticket 65's and is not compared here. The header names the
//! mock Model by its id, as in terminal_context.rs.

use super::*;
use common::json::Json;
use common::shell::{self, keys, row, text, wait_exit, Step, LOGO, PRODUCT, VERSION};

const RECORDING: &str =
    include_str!("../../../../tests/fixtures/background/bg-worktree-permission.json");
const SIZE: (usize, usize) = (120, 40);
const PROMPT: &str = "Create the marker directory.";
/// The footer of a manual-mode Session that is idle with an empty composer; Ryuzi has no agent
/// view yet, so the recording's `← for agents` hint window does not open (attach.rs).
const IDLE_FOOTER: &str = "  ⏸ manual mode on · ? for shortcuts";
/// The first measured length of the worktree's path, and what the worktree adds to the
/// Workspace's (ADR 0087).
const WT_LENGTH: usize = 68;
const WT_TAIL: &str = r"\.ryuzi\worktrees\c12wt";
/// The id of the recording's Bash call (`expected.attach.steps[1].requests`).
const TOOL_ID: &str = "toolu_c12_bash01";

/// The folder that holds git, from the test's own PATH.
pub(super) fn git_folder() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    std::env::split_paths(&path)
        .find(|folder| folder.join("git.exe").is_file())
        .expect("git on PATH")
}

/// A temporary profile and git repository seeded as the recording seeds them, the recording's
/// mock and git egress guard, and the processes the profile records, ended when the test leaves.
struct Bench {
    owned: Owned,
    mock: MockProvider,
    workspace: PathBuf,
    git: Vec<(&'static str, String)>,
    term: shell::Probe,
}

impl Bench {
    /// The recording's mock: the reply to other Models, then the Bash call's command and
    /// description and the text reply, as its conditions quote them.
    fn new() -> Bench {
        let recording = recorded(RECORDING);
        let [reply, command, description, text] = quoted(s(&recording["conditions"][3]))[..] else {
            panic!("the recording's mock")
        };
        let call = json!({"command": command, "description": description}).to_string();
        let bash = common::mock::tool_use_script("msg_bash", TOOL_ID, "Bash", &call);
        Bench::answering(reply, &[bash, common::mock::text_script("msg_done", text)])
    }

    /// A Workspace that is a git repository, and a mock that answers the main Model's requests
    /// with `scripts`, in order, and other Models with `reply`.
    fn answering(reply: &str, scripts: &[String]) -> Bench {
        let term = shell::Probe::new();
        let folder = term.dir("mock");
        // The wrap of choice 2 depends on the worktree's length, measured from 68 characters
        // (`choice2Wrap.measured`): the Workspace makes it 68 where the probe root leaves room.
        let root = folder.to_string_lossy().chars().count() - r"\mock".len();
        let workspace = match root + r"\w".len() < WT_LENGTH - WT_TAIL.len() {
            true => term.dir_of_length(WT_LENGTH - WT_TAIL.len()),
            false => term.dir("ws"),
        };
        term.seed_profile(&[&workspace]);
        let mut args = ["--target-model", MAIN_MODEL, "--reply", reply]
            .map(str::to_owned)
            .to_vec();
        for (n, script) in scripts.iter().enumerate() {
            let path = folder.join(format!("reply-{n}.sse"));
            fs::write(&path, script).unwrap();
            args.extend([
                "--queue-events".to_owned(),
                path.to_str().unwrap().to_owned(),
            ]);
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&folder, &args);
        // The recording's egress guard: file remotes only, no prompt, and an ssh stub that fails.
        let stub = term.dir("guard").join("ssh-stub.sh");
        fs::write(&stub, "#!/bin/sh\nexit 255\n").unwrap();
        let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let git = vec![
            (
                "PATH",
                format!(r"{system}\System32;{system};{}", git_folder().display()),
            ),
            ("GIT_ALLOW_PROTOCOL", "file".into()),
            ("GIT_TERMINAL_PROMPT", "0".into()),
            (
                "GIT_SSH_COMMAND",
                format!("sh '{}'", stub.to_string_lossy().replace('\\', "/")),
            ),
            ("GIT_CONFIG_NOSYSTEM", "1".into()),
        ];
        let bench = Bench {
            owned: Owned {
                profile: term.profile.clone(),
                recorded: Vec::new(),
                readers: Vec::new(),
            },
            mock,
            workspace,
            git,
            term,
        };
        // `git init -b main`, a local user and README.md committed; no remote.
        bench.git_in(&bench.workspace, &["init", "-q", "-b", "main"]);
        bench.git_in(&bench.workspace, &["config", "user.name", "Probe"]);
        let email = ["config", "user.email", "probe@example.invalid"];
        bench.git_in(&bench.workspace, &email);
        fs::write(bench.workspace.join("README.md"), "probe\n").unwrap();
        bench.git_in(&bench.workspace, &["add", "README.md"]);
        bench.git_in(&bench.workspace, &["commit", "-q", "-m", "first"]);
        bench
    }

    /// Runs git in `dir` with the launch's guard, and returns its stdout.
    fn git_in(&self, dir: &Path, args: &[&str]) -> String {
        let output = Command::new(git_folder().join("git.exe"))
            .args(args)
            .current_dir(dir)
            .envs(self.git.iter().cloned())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    /// The Provider at the mock, the Model the recording's Turns name, and git on PATH.
    fn extra(&self) -> Vec<(&'static str, String)> {
        let mut extra = vec![
            ("ANTHROPIC_BASE_URL", self.mock.base_url()),
            ("ANTHROPIC_MODEL", MAIN_MODEL.to_owned()),
        ];
        extra.extend(self.git.iter().cloned());
        extra
    }

    fn piped(&self, args: &[&str]) -> std::process::Output {
        self.term
            .run_piped_with(args, &self.workspace, &self.extra())
    }

    fn read(&self, path: &str) -> Value {
        let text = fs::read_to_string(self.term.profile.join(path)).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    /// The registration of the Session of the job `short`, once its process wrote it.
    fn session(&self, short: &str) -> Option<Value> {
        let entries = fs::read_dir(self.term.profile.join("sessions")).ok()?;
        entries
            .flatten()
            .filter_map(|entry| fs::read_to_string(entry.path()).ok())
            .filter_map(|text| serde_json::from_str::<Value>(&text).ok())
            .find(|record| record["jobId"] == short)
    }

    /// Waits for the Session of `short` to register with `status`.
    fn status(&mut self, short: &str, status: &str) -> Value {
        let record = wait_for(Duration::from_secs(90), status, || {
            self.session(short)
                .filter(|record| record["status"] == status)
        });
        self.owned.record();
        record
    }

    fn agents(&self) -> Vec<Value> {
        let run = self.piped(&["agents", "--json"]);
        assert_eq!(run.status.code(), Some(0));
        serde_json::from_slice(&run.stdout).unwrap()
    }
}

/// A recorded text.
fn s(value: &Value) -> &str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("not text: {value}"))
}

/// The texts a recorded sentence quotes between single quotes, in order.
fn quoted(sentence: &str) -> Vec<&str> {
    sentence.split('\'').skip(1).step_by(2).collect()
}

/// The recording's spellings as Ryuzi's: the project folder (ADR 0005) and the git lock reason
/// (ADR 0087).
fn ours(recorded: &str) -> String {
    recorded
        .replace(".claude", ".ryuzi")
        .replace("claude session ", "ryuzi session ")
}

fn rows_of(screen: &Json) -> String {
    (0..SIZE.1)
        .map(|index| format!("{index:2} {}", row(screen, index)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// What a recorded header row shows after the reference's logo in its first 11 cells.
fn after_logo(recorded: &str) -> String {
    assert_eq!(recorded.chars().nth(10), Some(' '), "{recorded:?}");
    recorded.chars().skip(11).collect()
}

/// Header row `index` with Ryuzi's logo (ADR 0001) and `text` after it.
fn header(index: usize, text: &str) -> (usize, String) {
    (index, format!("{} {text}", LOGO[index - 1]))
}

/// Choice 2's label word-wrapped at spaces as `choice2Wrap.rule` says: `   2. ` and as many
/// words as keep the row within 119 columns, then 6 spaces and the rest.
fn wrapped_choice(label: &str) -> (String, String) {
    let mut first = "   2.".to_owned();
    let mut words = label.split(' ').peekable();
    while let Some(word) = words.peek() {
        if first.chars().count() + 1 + word.chars().count() > 119 {
            break;
        }
        first = format!("{first} {word}");
        words.next();
    }
    let rest: Vec<&str> = words.collect();
    (first, format!("      {}", rest.join(" ")))
}

/// The rows of the attached dialog (`attach.steps[0].rows`) as Ryuzi draws them: rows 23 to 38
/// without choice 3, which switches to auto mode (ADR 0025), and without the Session's name on
/// row 39 (report.rs), so each row lower by those missing below it, and `4. No` as `3. No`.
fn dialog_rows(rows: &Value, wt: &str) -> Vec<(usize, String)> {
    let label = format!("Yes, and always allow access to {wt} from this project");
    let (first, rest) = wrapped_choice(&label);
    let mut shown = Vec::new();
    for (key, text) in rows.as_object().unwrap() {
        let index: usize = key.parse().unwrap();
        if index == 35 {
            assert!(s(text).contains("switch to auto mode"), "{text}");
            continue;
        }
        if !(23..=38).contains(&index) {
            continue;
        }
        let text = s(text)
            .replace("{rule120}", &"─".repeat(SIZE.0))
            .replace("{dashedRule120}", &"╌".repeat(SIZE.0))
            .replace("{choice2First}", &first)
            .replace("{choice2Rest}", &rest)
            .replace("   4. No", "   3. No");
        let at = if index < 35 { index + 2 } else { index + 1 };
        shown.push((at, text));
    }
    shown
}

/// A crashed worker of a `-w` Session resumes it in the worktree it made, never in the Workspace,
/// and under the launch's permission mode (ticket f12-background-and-delegated-work/64,
/// chunk-dmyq58fg.js `gt`, not measured). The Bash call left waiting at its prompt is not run and
/// nothing more is sent.
#[test]
fn a_restarted_worktree_session_runs_in_its_worktree_again() {
    let mut bench = Bench::new();
    let wt = format!(
        r"{}\.ryuzi\worktrees\c12wt",
        bench.workspace.to_string_lossy()
    );
    let mode = ["--permission-mode", "default"];
    let run = bench.piped(&["--bg", "-w", "c12wt", mode[0], mode[1], PROMPT]);
    assert_eq!(run.status.code(), Some(0));
    let short = short_of(&String::from_utf8(run.stdout).unwrap());
    let first = bench.status(&short, "waiting");
    assert_eq!(s(&first["cwd"]), wt);
    let session = s(&first["sessionId"]).to_owned();
    let worker = &bench.read("daemon/roster.json")["workers"][&short];
    let worker = (number(&worker["pid"]) as u32, number(&worker["procStart"]));
    assert!(processes::end(worker.0, worker.1));

    let record = wait_for(Duration::from_secs(90), "the resumed Session", || {
        let entries = fs::read_dir(bench.term.profile.join("sessions")).ok()?;
        (entries.flatten())
            .filter_map(|entry| fs::read_to_string(entry.path()).ok())
            .filter_map(|text| serde_json::from_str::<Value>(&text).ok())
            .find(|record| record["pid"] != first["pid"] && record["status"] == "idle")
    });
    bench.owned.record();
    assert_eq!(s(&record["cwd"]), wt);
    assert_eq!(s(&record["sessionId"]), session);
    let pid = number(&record["pid"]) as u32;
    let started = processes::started(pid).expect("the resumed Session's process");
    let line = processes::command_line(pid, started).unwrap();
    let resumed = format!("--resume {session} {} {}", mode[0], mode[1]);
    assert!(line.ends_with(&resumed), "{line}");
    assert!(!Path::new(&wt).join("marker").exists());
    assert_eq!(main_requests(&bench.mock).len(), 1);
    assert!(bench.piped(&["stop", &short]).status.success());
    bench.owned.end();
}

/// AC2 with a worktree (remove-dirty-sibling-120x40.json `launches`): the Session makes it and
/// runs in it with the Model given, and its job keeps the options without it, for its worktree is
/// made only once.
#[test]
fn a_worktree_goes_along_with_the_other_options() {
    let mut bench = Bench::answering("unused", &[]);
    let prompt = "Say hi.";
    let args = [
        "--model",
        "claude-sonnet-4-6",
        "--bg",
        "-w",
        "blo-tree",
        prompt,
    ];
    let run = bench.piped(&args);
    assert_eq!(run.status.code(), Some(0));
    let short = short_of(&String::from_utf8(run.stdout).unwrap());
    let request = options::turn(&bench.mock, prompt, 1);
    assert_eq!(request["model"], "claude-sonnet-4-6");
    bench.status(&short, "idle");
    let job = bench.read(&format!("jobs/{short}/state.json"));
    let tree = bench.workspace.join(r".ryuzi\worktrees\blo-tree");
    assert_eq!(job["worktreePath"], tree.to_string_lossy().as_ref());
    let options = job["respawnFlags"].to_string();
    assert!(
        options.contains(r#""--model","claude-sonnet-4-6""#),
        "{options}"
    );
    assert!(!options.contains("blo-tree"), "{options}");
    assert!(bench.piped(&["stop", &short]).status.success());
    bench.owned.end();
}

/// A stopped Session that made a worktree is woken in it while the folder exists, and in the
/// Workspace once it is gone, with a notice that says so (background-wake-120x40.json
/// `scenarios.launchedWorktree`). The Bash call left waiting at its prompt is not run and nothing
/// more is sent.
#[test]
fn a_woken_worktree_session_runs_in_its_worktree_while_it_exists() {
    let recording = recorded(attach::WAKE);
    let mut bench = Bench::new();
    let ws = bench.workspace.to_string_lossy().into_owned();
    let wt = format!(r"{ws}\.ryuzi\worktrees\c12wt");
    let run = bench.piped(&["--bg", "-w", "c12wt", PROMPT]);
    assert_eq!(run.status.code(), Some(0));
    let short = short_of(&String::from_utf8(run.stdout).unwrap());
    let first = bench.status(&short, "waiting");
    let woken = |bench: &mut Bench, capture: &str, folder: &str| {
        let shown = bench.term.launch_with(
            &["attach", &short],
            &bench.workspace,
            SIZE,
            &[
                shell::wait_for("woken", PROMPT),
                keys("detach", &["Ctrl+Z"]),
                wait_exit("detached"),
            ],
            &bench.extra(),
        );
        // Row 3 names the folder, which the recording shows under its home folder as `~\ws`.
        let rows = attach::recorded_screen(&recording, "launchedWorktree", capture, "attached");
        let recorded = ours(&after_logo(s(&rows["3"])).replace(r"~\ws", &ws));
        assert_eq!(recorded.replace("wake-tree", "c12wt"), folder);
        let screen = shown.screen("woken");
        let (index, expected) = header(3, folder);
        assert_eq!(row(screen, index), expected, "{}", rows_of(screen));
        // The notice ends its rows at other words than the recording's shorter path.
        let notice = |row: &dyn Fn(usize) -> String| -> String {
            let rows = (0..SIZE.1).map(row).skip_while(|row| !row.starts_with('∷'));
            let rows: Vec<String> = rows.take_while(|row| !row.is_empty()).collect();
            let words: Vec<&str> = rows.iter().flat_map(|row| row.split_whitespace()).collect();
            words.join(" ")
        };
        let recorded = notice(&|at| {
            let row = rows[at.to_string()].as_str().unwrap_or_default();
            ours(row).replace("{ws}", &ws).replace("wake-tree", "c12wt")
        });
        assert_eq!(notice(&|at| row(screen, at)), recorded);
        assert_eq!(recorded.contains("no longer exists"), folder == ws);
        let record = bench.status(&short, "idle");
        assert_eq!(s(&record["cwd"]), folder);
        assert_eq!(record["sessionId"], first["sessionId"]);
        let job = bench.read(&format!("jobs/{short}/state.json"));
        assert_eq!(
            (s(&job["cwd"]), s(&job["worktreePath"])),
            (&ws[..], &wt[..])
        );
    };

    assert!(bench.piped(&["stop", &short]).status.success());
    woken(&mut bench, "wake", &wt);
    assert!(!Path::new(&wt).join("marker").exists());
    assert!(bench.piped(&["stop", &short]).status.success());
    let remove = ["worktree", "remove", "-f", "-f", &wt];
    bench.git_in(&bench.workspace, &remove);
    assert!(!Path::new(&wt).exists());
    woken(&mut bench, "wake-gone", &ws);
    assert_eq!(main_requests(&bench.mock).len(), 1);
    assert!(bench.piped(&["stop", &short]).status.success());
    bench.owned.end();
}

/// A Session whose Model entered a worktree is woken in it, and there too in the conversation
/// that /clear began, which has no Turn yet (background-wake-120x40.json
/// `scenarios.enteredWorktree` and `clearWithoutATurn`).
#[test]
fn a_session_that_entered_a_worktree_is_woken_in_it_also_after_clear() {
    let recording = recorded(attach::WAKE);
    let input = r#"{"name":"wake-tree"}"#;
    let mut bench = Bench::answering(
        "ok",
        &[
            common::mock::tool_use_script("msg_enter", "toolu_enter", "EnterWorktree", input),
            common::mock::text_script("msg_done", "ENTER_DONE"),
            common::mock::text_script("msg_second", "SECOND_DONE"),
        ],
    );
    let wt = format!(
        r"{}\.ryuzi\worktrees\wake-tree",
        bench.workspace.to_string_lossy()
    );
    let run = bench.piped(&["--bg", "ENTER_PROMPT"]);
    assert_eq!(run.status.code(), Some(0));
    let short = short_of(&String::from_utf8(run.stdout).unwrap());
    let first = bench.status(&short, "idle");
    let attached = |bench: &mut Bench, session: &Value, steps: &[Step]| {
        let capture = (bench.term).launch_with(
            &["attach", &short],
            &bench.workspace,
            SIZE,
            steps,
            &bench.extra(),
        );
        let screen = capture.screen("attached").clone();
        let (index, expected) = header(3, &wt);
        assert_eq!(row(&screen, index), expected, "{}", rows_of(&screen));
        let record = bench.status(&short, "idle");
        assert_eq!(
            (s(&record["cwd"]), &record["sessionId"]),
            (&wt[..], session)
        );
        screen
    };
    let job = |bench: &Bench| bench.read(&format!("jobs/{short}/state.json"));

    assert!(bench.piped(&["stop", &short]).status.success());
    attached(
        &mut bench,
        &first["sessionId"],
        &[
            shell::wait_for("attached", "ENTER_DONE"),
            keys("detach", &["Ctrl+Z"]),
            wait_exit("detached"),
        ],
    );
    let clear = [
        shell::wait_for("shown", "ENTER_DONE"),
        text("clear-type", "/clear"),
        keys("clear-enter", &["Enter"]),
        shell::wait_gone("cleared", "ENTER_DONE"),
        keys("detach", &["Ctrl+Z"]),
        wait_exit("detached"),
    ];
    let args = ["attach", &short];
    (bench.term).launch_with(&args, &bench.workspace, SIZE, &clear, &bench.extra());
    let cleared = job(&bench)["resumeSessionId"].clone();
    assert_ne!(cleared, first["sessionId"]);

    assert!(bench.piped(&["stop", &short]).status.success());
    let screen = attached(
        &mut bench,
        &cleared,
        &[
            shell::wait_for("ready", "❯ /clear"),
            text("second-type", "SECOND_PROMPT"),
            keys("second-enter", &["Enter"]),
            shell::wait_for("attached", "SECOND_DONE"),
            keys("detach", &["Ctrl+Z"]),
            wait_exit("detached"),
        ],
    );
    let rows = attach::recorded_screen(&recording, "clearWithoutATurn", "last", "second");
    for index in [6, 8, 10] {
        assert_eq!(row(&screen, index), s(&rows[index.to_string()]));
    }
    assert_eq!(s(&job(&bench)["worktreePath"]), wt);
    assert_eq!(main_requests(&bench.mock).len(), 3);
    assert!(bench.piped(&["stop", &short]).status.success());
    bench.owned.end();
}

/// A reader that denies replacement of the job must not lose the worktree fields silently.
/// Start the Session process directly so the test can hold its job open before it starts.
#[test]
fn a_worktree_session_reports_a_failed_job_update() {
    let bench = Bench::new();
    let id = "0c12c12c-1111-4222-8333-c12c12c00001";
    let short = &id[..8];
    let job = bench.term.profile.join("jobs").join(short);
    fs::create_dir_all(&job).unwrap();
    let state = job.join("state.json");
    let record = json!({
        "short": short, "sessionId": id, "cwd": bench.workspace, "state": "working",
        "detail": "starting…", "template": "bg", "intent": "", "createdAt": 1, "updatedAt": 1
    });
    fs::write(&state, record.to_string()).unwrap();
    let reader = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&state)
        .unwrap();
    let mut extra = bench.extra();
    extra.push(("RYUZI_BACKGROUND_JOB", short.to_owned()));
    // The shell opens after git made the worktree, which a loaded machine takes long for: the time
    // only ends a launch that hangs.
    let ready = shell::wait_for_within("ready", "manual mode on", 120_000);
    let mut steps = vec![ready];
    steps.extend(shell::exit_by_ctrl_c_twice());
    let capture = bench.term.launch_with(
        &["--session-id", id, "-w", "c12wt"],
        &bench.workspace,
        SIZE,
        &steps,
        &extra,
    );
    drop(reader);
    assert_eq!(capture.exit_code(), 0);
    assert!(bench
        .workspace
        .join(".ryuzi/worktrees/c12wt/.git")
        .is_file());
    assert_eq!(bench.read(&format!("jobs/{short}/state.json")), record);
    // Conhost repaints the main buffer on exit. Count the warning on that screen once.
    let exit = capture.screen("exit");
    assert_eq!(exit["buffer"].str(), "main");
    let warning = format!("warning: could not record the worktree for job {short}");
    assert_eq!(rows_of(exit).matches(&warning).count(), 1);
}

/// AC1 at AS5 against bg-worktree-permission.json: `--bg -w c12wt --permission-mode default`
/// in a git repository starts a Session whose own process makes the worktree on its branch,
/// locked for it, and runs there; the Model's Bash call waits at its permission prompt, listed
/// as waiting for it and blocked, with no effect and no further request; a second Client attaches
/// at 120x40, finds the dialog without the auto mode choice and answers Yes; then `marker` exists
/// in the worktree only, the call's result reaches the Model once, Ctrl+Z leaves the Session
/// running and the listing shows it idle in the worktree.
#[test]
fn a_worktree_session_waits_at_its_permission_prompt_for_an_attached_client() {
    let recording = recorded(RECORDING);
    let expected = &recording["expected"];
    let mut bench = Bench::new();
    let ws = bench.workspace.to_string_lossy().into_owned();
    let wt = format!(r"{ws}\.ryuzi\worktrees\c12wt");

    // expected.launch: the Client's block, the service started, nothing else said.
    let launch = &expected["launch"];
    let argv = words(&recording["argv"]);
    assert_eq!(
        argv,
        [
            "--bg",
            "-w",
            "c12wt",
            "--permission-mode",
            "default",
            PROMPT
        ]
    );
    let run = bench.piped(&argv);
    bench.owned.record();
    let stdout = String::from_utf8(run.stdout).unwrap();
    let stderr = String::from_utf8(run.stderr).unwrap();
    assert_eq!(
        run.status.code(),
        launch["exitCode"].as_i64().map(|c| c as i32),
        "{stderr}"
    );
    let short = short_of(&stdout);
    assert_eq!(
        s(&launch["stdoutUtf8"]),
        block("claude", "0c12c12c", None).replace("0c12c12c", "{short}")
    );
    assert_eq!(stdout, block("ryuzi", &short, None));
    assert_eq!(stderr, ryuzi(&launch["stderrUtf8"]));

    // expected.waitingOnPermission: the Session waits at the prompt it cannot answer alone.
    let waiting = bench.status(&short, "waiting");
    let session_pid = number(&waiting["pid"]);
    let session_id = s(&waiting["sessionId"]).to_owned();
    assert_eq!(waiting["cwd"], wt.as_str(), "{waiting}");
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 1, "a request after the prompt opened");
    assert_eq!(last_user_text(&requests[0]), PROMPT);
    assert!(
        !bench.workspace.join("marker").exists(),
        "marker in the main checkout"
    );
    assert!(
        !Path::new(&wt).join("marker").exists(),
        "the Bash call ran unanswered"
    );
    let state = &expected["waitingOnPermission"];
    let listed = bench.agents();
    let template = &state["agentsJson"][0];
    let entry = |template: &Value, registration: &Value| {
        let mut entry = super::entry(
            template,
            &[
                ("{sessionPid}", json!(session_pid)),
                ("{short}", json!(short)),
                ("{wt}", json!(wt)),
                ("{sessionStartMs}", registration["startedAt"].clone()),
                ("{S}", json!(session_id)),
            ],
        );
        // Without a helper Model no label is asked for: the name stays the prompt.
        entry["name"] = PROMPT.into();
        entry
    };
    assert_eq!(listed, [entry(template, &waiting)], "{listed:?}");
    assert_eq!(listed[0]["waitingFor"], "permission prompt");
    assert_eq!(listed[0]["state"], "blocked");

    // expected.launch.sessionProcess, worktree and job.
    let roster = bench.read("daemon/roster.json");
    let worker = &roster["workers"][&short];
    assert_eq!(worker["cwd"], ws.as_str(), "the worker's folder");
    assert_eq!(
        worker["dispatch"]["launch"]["args"],
        json!([
            "--session-id",
            session_id,
            "-w",
            "c12wt",
            "--permission-mode",
            "default",
            PROMPT
        ])
    );
    let made = &launch["worktree"];
    assert!(s(&made[0]).contains("holds .git (a file) and README.md"));
    assert!(Path::new(&wt).join(".git").is_file());
    assert!(Path::new(&wt).join("README.md").is_file());
    let head = bench.git_in(&bench.workspace, &["rev-parse", "HEAD"]);
    let wt_slash = wt.replace('\\', "/");
    let listing = bench.git_in(&bench.workspace, &["worktree", "list", "--porcelain"]);
    let lines: Vec<&str> = listing.lines().collect();
    for line in quoted(s(&made[1])) {
        let line = ours(line)
            .replace("{wtSlash}", &wt_slash)
            .replace("{sha}", head.trim())
            .replace("{sessionPid}", &session_pid.to_string());
        assert!(lines.contains(&line.as_str()), "{line:?} in {listing}");
    }
    let branches = bench.git_in(&bench.workspace, &["branch", "--list"]);
    let branches: Vec<&str> = branches.lines().map(str::trim_end).collect();
    assert_eq!(branches, quoted(s(&made[2])));
    let status = bench.git_in(
        &bench.workspace,
        &["status", "--porcelain", "--untracked-files=all"],
    );
    assert_eq!(
        status.lines().collect::<Vec<_>>(),
        [ours(quoted(s(&made[3]))[0])]
    );
    let job = bench.read(&format!("jobs/{short}/state.json"));
    assert_eq!(job["state"], "working");
    assert_eq!(
        s(&launch["job"]),
        "jobs/{short}: cwd {ws}, worktreePath {wt}, worktreeBranch 'worktree-c12wt'"
    );
    assert_eq!(
        (&job["cwd"], &job["worktreePath"], &job["worktreeBranch"]),
        (&json!(ws), &json!(wt), &json!("worktree-c12wt")),
        "{job}"
    );

    // Disconnecting without an answer leaves the same Session waiting on the same call.
    let attach = &expected["attach"];
    let steps = &attach["steps"];
    assert_eq!(words(&attach["argv"]), ["attach", "{short}"]);
    let rows = &steps[0]["rows"];
    let choices = dialog_rows(rows, &wt);
    let first = bench.term.launch_with(
        &["attach", &short],
        &bench.workspace,
        SIZE,
        &[
            shell::wait_for_rows("dialog", &choices, SIZE.1),
            keys("detach", &["Ctrl+Z"]),
            wait_exit("detached"),
        ],
        &bench.extra(),
    );
    assert_eq!(first.exit_code(), 0);
    assert_eq!(bench.agents(), listed);
    assert_eq!(main_requests(&bench.mock).len(), 1);
    assert!(!bench.workspace.join("marker").exists());
    assert!(!Path::new(&wt).join("marker").exists());

    // expected.attach: another Client finds the whole dialog, answers Yes and leaves.
    let capture = bench.term.launch_with(
        &["attach", &short],
        &bench.workspace,
        SIZE,
        &[
            shell::wait_for_rows("dialog", &choices, SIZE.1),
            keys("approve", &["Enter"]),
            shell::wait_for("approved", "Marker created."),
            shell::wait_for("ran", " · done "),
            keys("detach", &["Ctrl+Z"]),
            wait_exit("detached"),
        ],
        &bench.extra(),
    );
    // Row 1 names the product and its version (ADR 0003); row 3 is the worktree, which the
    // recording shows under its home folder as `~\ws`.
    assert_eq!(after_logo(s(&rows["1"])), "Claude Code v2.1.337");
    let cwd = ours(&after_logo(s(&rows["3"])).replace(r"~\ws", &ws));
    assert_eq!(cwd, wt);
    // Row 2 names the Model by its id, which Ryuzi's catalog has no display name for, as the
    // shell's other replays with this mock Model show it (terminal_context.rs).
    let model = after_logo(s(&rows["2"])).replace("Opus 5.5", MAIN_MODEL);
    let mut shown = vec![
        header(1, &format!("{PRODUCT} v{VERSION}")),
        header(2, &model),
        header(3, &cwd),
        (6, s(&rows["6"]).to_owned()),
        (9, s(&rows["9"]).to_owned()),
    ];
    shown.extend(choices);
    // Up to 63 characters choice 2 would fit on one row, which was not measured.
    assert!(wt.chars().count() >= WT_LENGTH, "{wt}");
    let forms = ["●", " "].map(|glyph| s(&rows["8"]).replace("{blinkGlyph}", glyph));
    for dialog in [first.screen("dialog"), capture.screen("dialog")] {
        let context = format!("dialog\n{}", rows_of(dialog));
        assert_eq!(dialog["buffer"].str(), s(&steps[0]["buffer"]), "{context}");
        shell::assert_shell_modes(dialog, true, &context);
        for index in (0..SIZE.1).filter(|index| *index != 8) {
            let want =
                (shown.iter().find(|(at, _)| *at == index)).map_or("", |(_, text)| text.as_str());
            assert_eq!(row(dialog, index), want, "row {index}\n{context}");
        }
        assert!(
            (0..SIZE.1).all(|index| !row(dialog, index).contains("auto mode")),
            "{context}"
        );
        assert!(
            forms.contains(&row(dialog, 8)),
            "expected {forms:?}\n{context}"
        );
        // The Client retains its console's initial title until the call is approved.
        assert_eq!(
            Path::new(dialog["title"].str()),
            Path::new(env!("CARGO_BIN_EXE_ryuzi")),
            "{context}"
        );
    }

    let ran = capture.screen("ran");
    let context = format!("ran\n{}", rows_of(ran));
    let rows = &steps[1]["rows"];
    let rule = "─".repeat(SIZE.0);
    for (index, want) in [
        (6, s(&steps[0]["rows"]["6"]).to_owned()),
        (8, s(&rows["8"]).to_owned()),
        (10, s(&rows["10"]).to_owned()),
        (36, rule.clone()),
        (37, s(&rows["37"]).to_owned()),
        (38, s(&rows["38"]).replace("{rule120}", &rule)),
        (39, IDLE_FOOTER.to_owned()),
    ] {
        assert_eq!(row(ran, index), want, "row {index}\n{context}");
    }
    let done = row(ran, 12);
    assert!(
        done.starts_with("✻ ") && done.contains(" for ") && done.contains(" · done "),
        "{context}"
    );
    // Ryuzi's title glyph (ADR 0082), and the product's name: no label is asked for.
    let title = s(&steps[1]["title"])
        .replace('✳', "▜")
        .replace("c12 probe greeting", PRODUCT);
    assert_eq!(ran["title"].str(), title, "{context}");
    let detached = capture.screen("detached");
    assert_eq!(capture.exit_code(), steps[2]["exitCode"].as_i64().unwrap());
    assert_eq!(detached["buffer"].str(), "main");
    assert!(detached["cursor"]["visible"].bool());
    assert_eq!(detached["cursor"]["row"].integer(), 0);
    assert_eq!(detached["cursor"]["col"].integer(), 0);
    assert!((0..SIZE.1).all(|index| row(detached, index).is_empty()));

    // The effect of the answer: one marker, in the worktree only, and one tool result.
    assert!(Path::new(&wt).join("marker").is_dir());
    assert!(!bench.workspace.join("marker").exists());
    assert_eq!(bench.git_in(Path::new(&wt), &["status", "--porcelain"]), "");
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2, "{requests:?}");
    let results: Vec<&Value> = (requests[1]["messages"].as_array().unwrap().iter())
        .filter_map(|message| message["content"].as_array())
        .flatten()
        .filter(|block| block["type"] == "tool_result")
        .collect();
    assert_eq!(results.len(), 1, "{results:?}");
    assert!(s(&steps[1]["requests"]).contains(&format!("for {TOOL_ID},")));
    assert_eq!(results[0]["tool_use_id"], TOOL_ID);
    assert!(quoted(s(&steps[1]["requests"])).contains(&"(Bash completed with no output)"));
    let content = match &results[0]["content"] {
        Value::String(text) => text.clone(),
        content => s(&content[0]["text"]).to_owned(),
    };
    assert_eq!(content, "(Bash completed with no output)");

    // expected.afterApproval: the same Session, idle in its worktree.
    let idle = bench.status(&short, "idle");
    assert_eq!(
        number(&idle["pid"]),
        session_pid,
        "the Session's process changed"
    );
    let after = &expected["afterApproval"]["agentsJson"][0];
    assert_eq!(bench.agents(), [entry(after, &idle)]);
    let Bench { owned, .. } = bench;
    owned.end();
}
