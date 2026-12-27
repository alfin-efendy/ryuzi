//! A Session that a background worker hosts is a shell's, which a person can open: at a limit of all
//! its accounts it waits as the shell does, and goes on by itself (ADR 0101,
//! f04-provider-access-and-models/R68).

use super::restart::idle_session;
use super::*;
use crate::common::accounts::seed_plan_accounts;
use crate::common::shell::{
    self, checkpoint, keys, sleep, text, wait_exit, wait_for as until, wait_for_within,
};
use ryuzi_engine::adapters::output::anthropic::Anthropic;
use ryuzi_engine::adapters::output::process;

const HOUR: u64 = 3600;
/// The identifiers of the accounts `work`, the saved default, and `home`.
const IDS: [&str; 2] = [
    "11111111-2222-4333-8444-555555555555",
    "22222222-2222-4333-8444-555555555555",
];

/// What a mock answers at its account's own limit `claim`, which resets in `hours`.
fn refusal(claim: &str, hours: u64) -> String {
    format!(
        "status:429;anthropic-ratelimit-unified-representative-claim={claim};\
         anthropic-ratelimit-unified-reset={}",
        process::unix_now() + hours * HOUR
    )
}

/// Saves the accounts `work` and `home` in `profile`, one for each mock, with the switch on.
fn save(profile: &Path, mocks: [&MockProvider; 2]) {
    let grants = mocks.map(|mock| Anthropic::mock_grant(mock.port()));
    let [work, home] = grants;
    let accounts = [("work", IDS[0], work), ("home", IDS[1], home)];
    seed_plan_accounts(profile, "anthropic", &accounts);
    let settings = json!({"switchAccountAtLimit": {"anthropic": true}});
    fs::write(profile.join("settings.json"), settings.to_string()).unwrap();
}

/// The Turn of a hosted Session whose one account is used up stays open, nobody being there. Once
/// the clock has passed the reset, as after a night, its request goes out again and it ends.
#[test]
fn a_hosted_session_waits_for_the_reset_and_goes_on() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let limited = format!(
        "status:429;anthropic-ratelimit-unified-representative-claim=five_hour;\
         anthropic-ratelimit-unified-reset={}",
        process::unix_now() + 2 * HOUR
    );
    let args = ["--respond", &limited, "--reply", "GONE_ON"];
    let mock = MockProvider::start_with(probe.dirs.harness(), &args);
    let grant = Anthropic::mock_grant(mock.port());
    let id = "11111111-2222-4333-8444-555555555555";
    seed_plan_accounts(&probe.profile, "anthropic", &[("work", id, grant)]);
    let settings = json!({"switchAccountAtLimit": {"anthropic": true}});
    fs::write(probe.profile.join("settings.json"), settings.to_string()).unwrap();
    let clock = probe.dirs.harness().join("ahead");
    let mut command = probe.command(&probe.workspace, &["--bg", "Say hello."], &mock);
    command
        .env("RYUZI_TEST_CLOCK", &clock)
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("ANTHROPIC_BASE_URL");
    let launch = run(command);
    assert!(launch.status.success(), "{}", launch.stderr);
    owned.record();
    let short = short_of(&launch.stdout);
    registered(&probe, &short);
    owned.record();
    wait_for(Duration::from_secs(60), "the refused request", || {
        main_requests(&mock).into_iter().next()
    });
    // Without the wait the Turn ends with the error at once.
    thread::sleep(Duration::from_secs(3));
    assert_eq!(probe.session(&short).unwrap()["status"], "busy");
    assert_eq!(main_requests(&mock).len(), 1);
    fs::write(&clock, (2 * HOUR + 60).to_string()).unwrap();
    wait_for(Duration::from_secs(60), "an idle Session", || {
        (probe.session(&short)).filter(|record| record["status"] == "idle")
    });
    assert_eq!(main_requests(&mock).len(), 2);
    let journal = probe.journal(&session_of(&probe, &short)).unwrap();
    assert!(journal.contains("GONE_ON"), "{journal}");
    owned.end();
}

/// A shell whose Turn waits for a reset is handed over by `/background`. The background Session
/// starts on the account that the shell moved to and not on the saved default, which is used up,
/// asks nobody about it, waits as the shell did, and answers the Turn at the reset.
#[test]
fn a_paused_session_handed_over_goes_on_on_the_account_it_moved_to() {
    let term = shell::Probe::new();
    let workspace = term.dir("ws");
    term.seed_profile(&[&workspace]);
    let start = |name: &str, args: &[&str]| MockProvider::start_with(&term.dir(name), args);
    let five_hours = refusal("five_hour", 2);
    let work = start("work", &["--respond", &refusal("seven_day", 70)]);
    // The shell's request and the background Session's own first one.
    let twice = ["--respond", &five_hours, "--respond", &five_hours];
    let home = start("home", &[&twice[..], &["--reply", "GONE_ON"]].concat());
    save(&term.profile, [&work, &home]);
    let clock = term.dir("clock").join("ahead");
    let extra = [
        ("ANTHROPIC_MODEL", MAIN_MODEL.to_owned()),
        ("RYUZI_TEST_CLOCK", clock.to_string_lossy().into_owned()),
    ];
    let steps = [
        until("composer", "? for shortcuts"),
        text("type", "Say hello."),
        keys("enter", &["Enter"]),
        wait_for_within("paused", "All Anthropic accounts are used up.", 60_000),
        text("type-bg", "/background"),
        keys("enter-bg", &["Enter"]),
        wait_exit("gone"),
        checkpoint(sleep("check", 10)),
    ];
    let mut owned = Owned {
        profile: term.profile.clone(),
        recorded: Vec::new(),
        readers: Vec::new(),
    };
    let probe = Probe::beside(&term.profile, &workspace);
    let went = || (main_requests(&work).len(), main_requests(&home).len());
    let mut journal = None;
    let capture = term.launch_saved(&[], &workspace, (120, 40), &steps, &extra, |record| {
        if record["label"].str() != "check" {
            return;
        }
        owned.record();
        let jobs = fs::read_dir(term.profile.join("jobs")).unwrap();
        let jobs = jobs.flatten().filter(|job| job.path().is_dir());
        let shorts: Vec<String> = (jobs.map(|job| job.file_name()))
            .map(|name| name.to_string_lossy().into_owned())
            .collect();
        let [short] = &shorts[..] else {
            panic!("not one job: {shorts:?}");
        };
        wait_for(Duration::from_secs(60), "its own request", || {
            (went() == (1, 2)).then_some(())
        });
        owned.record();
        thread::sleep(Duration::from_secs(3));
        assert_eq!(probe.session(short).unwrap()["status"], "busy");
        fs::write(&clock, (2 * HOUR + 60).to_string()).unwrap();
        let entry = idle_session(&probe, short, &[]);
        journal = probe.journal(entry["sessionId"].as_str().unwrap());
        assert_eq!(went(), (1, 3));
        // Its folder names the account by its identifier and holds no secret.
        let folder = term.profile.join("jobs").join(short);
        let kept = fs::read_to_string(folder.join("carried.json")).unwrap();
        assert!(
            kept.contains(IDS[1]) && !kept.contains("mock-claude-"),
            "{kept}"
        );
        owned.record();
    });
    assert_eq!(capture.exit_code(), 0);
    let journal = journal.expect("the check ran");
    assert!(journal.contains("GONE_ON"), "{journal}");
    owned.end();
}

/// A background Session that moved while it ran goes on on that account when its process is started
/// again: nobody is asked, and its next request goes there.
#[test]
fn a_restarted_session_stays_on_the_account_it_moved_to() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let start = |name: &str, args: &[&str]| {
        let folder = probe.dirs.harness().join(name);
        fs::create_dir_all(&folder).unwrap();
        MockProvider::start_with(&folder, args)
    };
    let work = start("work", &["--respond", &refusal("seven_day", 70)]);
    let home = start("home", &["--reply", "FROM_HOME"]);
    save(&probe.profile, [&work, &home]);
    let command = |args: &[&str]| {
        let mut command = probe.command(&probe.workspace, args, &home);
        command
            .env_remove("ANTHROPIC_API_KEY")
            .env_remove("ANTHROPIC_BASE_URL");
        run(command)
    };
    let launch = command(&["--bg", "Say hello."]);
    assert!(launch.status.success(), "{}", launch.stderr);
    owned.record();
    let short = short_of(&launch.stdout);
    let first = idle_session(&probe, &short, &[]);
    owned.record();
    let went = || (main_requests(&work).len(), main_requests(&home).len());
    assert_eq!(went(), (1, 1));
    wait_for(Duration::from_secs(20), "the account in its folder", || {
        let kept = probe.profile.join("jobs").join(&short).join("carried.json");
        let kept = fs::read_to_string(kept).ok()?;
        kept.contains(IDS[1]).then_some(())
    });
    let again = command(&["respawn", &short]);
    assert!(again.status.success(), "{}{}", again.stdout, again.stderr);
    owned.record();
    idle_session(&probe, &short, &[number(&first["pid"])]);
    owned.record();
    for input in ["Go on.", "\r"] {
        let request = json!({"op": "terminal", "short": short, "input": input});
        assert_eq!(probe.control(request)["ok"], true);
        thread::sleep(Duration::from_millis(500));
    }
    wait_for(Duration::from_secs(60), "the next request", || {
        (went() == (1, 2)).then_some(())
    });
    owned.end();
}
