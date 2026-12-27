//! A Session that a background worker hosts is a shell's, which a person can open: at a limit of all
//! its accounts it waits as the shell does, and goes on by itself (ADR 0101,
//! f04-provider-access-and-models/R68).

use super::*;
use crate::common::accounts::seed_plan_accounts;
use ryuzi_engine::adapters::output::anthropic::Anthropic;
use ryuzi_engine::adapters::output::process;

const HOUR: u64 = 3600;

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
