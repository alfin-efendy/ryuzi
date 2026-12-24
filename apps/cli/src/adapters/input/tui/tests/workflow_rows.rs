//! The workflow runs' rows under the composer beside a background command and a sub-agent, whose
//! part of the footer comes before them: Down past its last row selects the first run's row, and
//! Up from there goes back to it (chunk-7efwbsvy.js, `footer:down` and `footer:up` over the
//! items `tasks` and `workflows`; read from the source, not recorded).

use super::background_footer::started;
use super::subagent_recordings::held_kill_agent;
use super::*;
use crate::application::tools::workflow::{State, Watch};

const STOP: &str = "  enter to view · x to stop";
const CLEAR: &str = "  enter to view · x to clear";
const SHELL: &str = " · 1 shell · enter to view tasks";

fn list(shell: &mut Shell<'_>, names: &[&str]) {
    for name in names {
        let watch = Watch::standing(name, name, State::Running);
        shell.conversation.list_run(watch);
    }
}

/// The mode row, and what the row the pointer is on names.
fn selected(shell: &Shell<'_>) -> (String, Option<String>) {
    let footer = shell
        .conversation
        .shell_footer(Mode::Default, true, 120, false);
    let named = footer.lines().find_map(|row| {
        let row = row.strip_prefix("❯ ")?;
        row.split_whitespace().nth(1).map(str::to_owned)
    });
    (footer.lines().next().unwrap().to_owned(), named)
}

fn on(mode: &str, name: &str) -> (String, Option<String>) {
    (mode.to_owned(), Some(name.to_owned()))
}

#[test]
fn the_runs_rows_follow_the_count_of_background_commands() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = started(&mut boot, 1);
    list(&mut shell, &["first-run", "second-run"]);
    let counted = |shell: &Shell<'_>| {
        let (mode, named) = selected(shell);
        assert!(mode.ends_with(SHELL), "{mode}");
        assert_eq!(named, None);
    };
    shell.key(Key::Down);
    counted(&shell);
    for name in ["first-run", "second-run", "second-run"] {
        shell.key(Key::Down);
        assert_eq!(selected(&shell), on(STOP, name));
    }
    shell.key(Key::Up);
    assert_eq!(selected(&shell), on(STOP, "first-run"));
    shell.key(Key::Up);
    counted(&shell);
    shell.key(Key::Down);
    shell.key(Key::Char('x'));
    assert_eq!(selected(&shell), on(CLEAR, "first-run"));
    assert_eq!(shell.composer.draft().text(), "");
    shell.key(Key::Esc);
    assert_eq!(selected(&shell).1, None);
}

#[test]
fn the_runs_rows_follow_the_agents_rows() {
    let mut boot = Boot::default();
    let (mut shell, _record, _release) = held_kill_agent(&mut boot);
    list(&mut shell, &["first-run"]);
    let agent = Some("general-purpose".to_owned());
    for named in [Some("main".to_owned()), agent.clone()] {
        shell.key(Key::Down);
        assert_eq!(selected(&shell).1, named);
    }
    for _ in 0..2 {
        shell.key(Key::Down);
        assert_eq!(selected(&shell), on(STOP, "first-run"));
    }
    shell.key(Key::Up);
    assert_eq!(selected(&shell).1, agent);
    // x stops the run the pointer is on, not the agent.
    shell.key(Key::Down);
    shell.key(Key::Char('x'));
    assert_eq!(selected(&shell), on(CLEAR, "first-run"));
    assert_eq!(shell.conversation.agent_count(), 1);
}

/// The way to the finished sub-agents is part of the mode row, which a selected run's row takes
/// the place of (chunk-7efwbsvy.js `Toe`, which draws `bN` alone while `workflows` is selected).
#[test]
fn a_selected_row_shows_its_keys_after_a_sub_agent_finished() {
    let mut boot = Boot::default();
    let (mut shell, record, release) = held_kill_agent(&mut boot);
    release.send(text("BG_ALPHA done")).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
    list(&mut shell, &["first-run"]);
    let (mode, _) = selected(&shell);
    assert!(mode.ends_with(" · /tasks to see subagents"), "{mode}");
    shell.key(Key::Down);
    assert_eq!(selected(&shell), on(STOP, "first-run"));
}
