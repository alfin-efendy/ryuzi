//! Ctrl+X in the agent view at seams AS2 and AS4 (ticket f12-background-and-delegated-work/91)
//! against tests/fixtures/background/agent-view-actions-120x40.json: a real view on a pseudo
//! console over a Session in a git worktree, and what is left of it. The first press stops a
//! running Session and asks; a second within two seconds removes it as `rm` does.

use super::*;
use crate::attach::ACTIONS;
use crate::common::json::Json;
use crate::common::shell::{self, checkpoint, keys, keys_apart, row, wait_gone};

/// A repository whose remote holds its commits, and a terminal for the view on its profile.
struct Viewed {
    repo: Repo,
    term: shell::Probe,
    mock: MockProvider,
}

impl Viewed {
    fn new() -> Viewed {
        let repo = Repo::new();
        let ws = repo.probe.workspace.clone();
        let origin = ws.with_file_name("origin.git");
        let origin = origin.to_string_lossy();
        repo.git(&ws, &["init", "-q", "--bare", "-b", "main", &origin]);
        repo.git(&ws, &["remote", "add", "origin", &origin]);
        repo.git(&ws, &["push", "-q", "origin", "main"]);
        let mock = repo.probe.mock();
        let term = shell::Probe::new();
        Viewed { repo, term, mock }
    }

    /// Shows the view through `steps` and leaves it with Ctrl+C twice.
    fn view(&self, mut steps: Vec<shell::Step>, observe: impl FnMut(&Json)) -> shell::Capture {
        let probe = &self.repo.probe;
        let extra = [
            ("RYUZI_CONFIG_DIR", probe.profile.to_string_lossy().into()),
            ("ANTHROPIC_BASE_URL", self.mock.base_url()),
            ("ANTHROPIC_MODEL", MAIN_MODEL.to_owned()),
            ("PATH", self.repo.path.clone()),
            ("GIT_CONFIG_NOSYSTEM", "1".to_owned()),
            ("GIT_CONFIG_GLOBAL", "NUL".to_owned()),
        ];
        steps.extend(shell::exit_by_ctrl_c_twice());
        let (cwd, size) = (&probe.workspace, (120, 40));
        let capture = (self.term).launch_observed(&["agents"], cwd, size, &steps, &extra, observe);
        assert_eq!(capture.exit_code(), 0);
        capture
    }

    /// Requires nothing of the Session `short` in the worktree `wt` to be left but its
    /// conversation.
    fn gone(&self, short: &str, session: &str, wt: &Path) {
        assert!(!wt.exists());
        assert_eq!(self.repo.branches(), ["* main"]);
        assert_eq!(self.repo.worktrees().len(), 3);
        assert!(!self.repo.probe.exists(&format!("jobs/{short}")));
        assert!(self.repo.probe.journal(session).is_some());
    }
}

/// What a Session's row says after its name, without the age.
fn detail(row: String) -> String {
    let row: String = row.chars().skip(18).collect();
    row.rsplit_once(' ').unwrap().0.trim_end().to_owned()
}

/// The recorded row `index` of the step `label` of `launch`.
fn shown(fixture: &Value, launch: &str, label: &str, index: usize) -> String {
    let named = |of: &Value, name: &str| {
        let found = of.as_array().unwrap().iter().find(|of| of["label"] == name);
        found.unwrap().clone()
    };
    let step = named(&named(&fixture["launches"], launch)["steps"], label);
    step["rows"][index.to_string()].as_str().unwrap().to_owned()
}

/// `changes-running` and `changes-stopped`: the first Ctrl+X stops the running Session and asks;
/// once two seconds have passed nothing is removed. Two presses then remove it with its worktree,
/// the uncommitted file in it and its branch, as the recording's do without a word.
#[test]
fn ctrl_x_stops_a_running_session_and_a_confirmed_one_removes_it_with_its_changes() {
    let fixture = recorded(ACTIONS);
    let viewed = Viewed::new();
    let (repo, mock) = (&viewed.repo, &viewed.mock);
    let mut owned = Owned::new(&repo.probe);
    let short = repo.idle(&["--bg", "-w", "changes", "Say hello."], mock, &mut owned);
    let session = session_of(&repo.probe, &short);
    let process = process_of(&repo.probe.session(&short).unwrap());
    let service = service_of(&repo.probe);
    let wt = repo.worktree("changes");
    fs::write(wt.join("new.txt"), "new\n").unwrap();

    let mut stopped = None;
    let capture = viewed.view(
        vec![
            shell::wait_for("start", "space to reply"),
            keys("running-1", &["Ctrl+X"]),
            wait_gone("asked", "ctrl+x to confirm"),
            checkpoint(shell::wait_for("later", "enter to resume")),
            keys_apart("stopped-2", &["Ctrl+X", "Ctrl+X"], 300),
            shell::wait_for("removed", "nothing running"),
        ],
        |record| {
            if record["label"].str() == "later" {
                let job = repo.probe.job(&short);
                stopped = Some((job["state"].clone(), wt.join("new.txt").is_file()));
            }
        },
    );
    let asked = capture.screen("running-1");
    assert_eq!(
        detail(row(asked, 6)),
        detail(shown(&fixture, "changes-running", "running-1", 6))
    );
    assert_eq!(row(asked, 39), "  ctrl+x to confirm");
    assert_eq!(detail(row(capture.screen("later"), 6)), "stopped");
    assert_eq!(stopped, Some((json!("stopped"), true)));
    assert!(processes::ends_within(
        process.0,
        process.1,
        Duration::from_secs(5)
    ));
    assert_eq!(row(capture.screen("removed"), 39), "  ? for shortcuts");
    viewed.gone(&short, &session, &wt);
    service_gone(&repo.probe, service);
    owned.end();
}

/// `commits` and `commits-discarded`: commits that are on no remote keep the Session with its
/// worktree, and the row and the footer name them; the next two presses discard them.
#[test]
fn ctrl_x_keeps_and_names_unpushed_commits_until_it_is_pressed_again() {
    let fixture = recorded(ACTIONS);
    let viewed = Viewed::new();
    let (repo, mock) = (&viewed.repo, &viewed.mock);
    let mut owned = Owned::new(&repo.probe);
    let short = repo.stopped("commits", mock, &mut owned);
    let session = session_of(&repo.probe, &short);
    let service = service_of(&repo.probe);
    let wt = repo.worktree("commits");
    repo.commit(&wt, "one.txt", "one\n", "first work");
    repo.commit(&wt, "two.txt", "two\n", "add work");
    let head = repo.head(&wt);

    let mut left = None;
    let capture = viewed.view(
        vec![
            shell::wait_for("start", "space to reply"),
            keys_apart("first-2", &["Ctrl+X", "Ctrl+X"], 300),
            checkpoint(shell::wait_for("kept", "not removed ·")),
            keys_apart("third-2", &["Ctrl+X", "Ctrl+X"], 300),
            // The list can lose the row before the removal is answered.
            shell::wait_for("removed", "Session removed"),
        ],
        |record| {
            if record["label"].str() == "kept" {
                left = Some((repo.head(&wt), repo.probe.job(&short)["state"].clone()));
            }
        },
    );
    let kept = capture.screen("kept");
    assert_eq!(
        detail(row(kept, 6)),
        detail(shown(&fixture, "commits", "first-2", 6))
    );
    let footer = shown(&fixture, "commits", "first-2", 39);
    assert_eq!(row(kept, 39), footer.replace("7f71e95", &head[..7]));
    assert_eq!(left, Some((head, json!("stopped"))));
    let said = row(capture.screen("removed"), 39);
    let want = shown(&fixture, "commits-discarded", "third-2", 39);
    let (want, _) = want.split_once("{ws}").unwrap();
    assert!(said.starts_with(want), "{said}");
    viewed.gone(&short, &session, &wt);
    service_gone(&repo.probe, service);
    owned.end();
}
