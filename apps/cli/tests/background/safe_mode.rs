//! A background Session is in the mode of the launch that made it (F09 R7,
//! tests/fixtures/settings/safe-mode-print.json `background`), at seam AS4: over a profile and a
//! Workspace that hold every customization, what its requests carry and which hooks and servers
//! run, after its launch and each time it is started again.

use super::customized::{marks, Customized};
use super::restart::idle_session;
use super::*;

/// The marks in the request of `prompt`.
fn sent(mock: &MockProvider, prompt: &str) -> Vec<String> {
    marks(&options::turn(mock, prompt, 1).to_string())
}

#[test]
fn a_background_session_keeps_the_mode_of_its_launch() {
    let probe = Probe::seeded();
    let made = Customized::new(&probe.profile, &probe.workspace, probe.dirs.harness());
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();

    // This launch starts the service too, which the variable must not reach. The comparator's
    // Session is not in safe mode by the variable; Ryuzi's keeps the mode of its launch.
    let mut command = probe.command(&probe.workspace, &["--bg", "By the variable."], &mock);
    command.env("RYUZI_SAFE_MODE", "1");
    let by_variable = run(command);
    let by_option = probe.bg(&["--bg", "--safe-mode", "By the option."], &mock);
    owned.record();
    let safe: Vec<(String, &str)> = [
        (by_variable, "By the variable."),
        (by_option, "By the option."),
    ]
    .into_iter()
    .map(|(launch, prompt)| {
        assert_eq!(launch.status.code(), Some(0), "{}", launch.stderr);
        (short_of(&launch.stdout), prompt)
    })
    .collect();
    for (short, prompt) in &safe {
        assert_eq!(sent(&mock, prompt), [""; 0], "{prompt}");
        idle_session(&probe, short, &[]);
        let kept = &probe.job(short)["respawnFlags"];
        assert_eq!(*kept, json!(["--launched", "--safe-mode"]), "{prompt}");
    }
    owned.record();

    for (short, how) in [
        (&safe[0].0, "respawn"),
        (&safe[1].0, "respawn"),
        (&safe[1].0, "wake"),
        (&safe[1].0, "restart"),
    ] {
        let last = number(&idle_session(&probe, short, &[])["pid"]);
        match how {
            "respawn" => {
                let restarted = format!("restarted {short}\n");
                probe.answers(&["respawn", short], &mock, &restarted);
            }
            "wake" => {
                probe.answers(&["stop", short], &mock, &format!("stopped {short}\n"));
                let answer =
                    probe.control(json!({"op": "wake", "short": short, "cols": 120, "rows": 40}));
                assert_eq!(answer["ok"], true, "{answer}");
            }
            _ => {
                let worker = worker_of(&probe, short);
                assert!(processes::end(worker.0, worker.1));
            }
        }
        idle_session(&probe, short, &[last]);
        owned.record();
        let prompt = format!("After the {how} of {short}.");
        let mut pipe = resume::attached(&probe, short, "manual mode on");
        resume::type_keys(&mut pipe, format!("{prompt}\r").as_bytes());
        assert_eq!(sent(&mock, &prompt), [""; 0], "{prompt}");
        idle_session(&probe, short, &[]);
    }
    assert_eq!(made.ran(), [""; 0]);
    assert_eq!(made.started(), [""; 0]);

    // Another Session of the same service is not in safe mode.
    let normal = probe.bg(&["--bg", "As ever."], &mock);
    assert_eq!(normal.status.code(), Some(0), "{}", normal.stderr);
    assert!(!sent(&mock, "As ever.").is_empty());
    idle_session(&probe, &short_of(&normal.stdout), &[]);
    owned.record();
    assert!(made.ran().iter().any(|name| name == "user"));
    assert!(!made.started().is_empty());
    owned.end();
}
