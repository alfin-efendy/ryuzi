//! The workflow runs' rows under the composer beside a background command and a sub-agent, whose
//! part of the footer comes before them: Down past its last row selects the first run's row, and
//! Up from there goes back to it (chunk-7efwbsvy.js, `footer:down` and `footer:up` over the
//! items `tasks` and `workflows`; read from the source, not recorded).

use super::background_footer::started;
use super::subagent_recordings::{held_kill_agent, stop_chord};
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
    shell.conversation.service = |_, _| panic!("the Session was left");
    list(&mut shell, &["first-run", "second-run"]);
    let counted = |shell: &Shell<'_>| {
        let (mode, named) = selected(shell);
        assert!(mode.ends_with(SHELL), "{mode}");
        assert_eq!(named, None);
    };
    shell.key(Key::Down);
    counted(&shell);
    // Left does nothing here, as on the agents' list.
    shell.key(Key::Left);
    counted(&shell);
    for name in ["first-run", "second-run", "second-run"] {
        shell.key(Key::Down);
        assert_eq!(selected(&shell), on(STOP, name));
        shell.key(Key::Left);
        assert_eq!(selected(&shell), on(STOP, name));
    }
    assert!(!shell.conversation.modal());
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

/// Beside a run's row the count, the agents' list and a draft keep their keys.
#[test]
fn the_other_keys_of_the_footer_stay_beside_a_runs_row() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = started(&mut boot, 1);
    list(&mut shell, &["first-run"]);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    assert!(shell.conversation.modal(), "Enter opens the command");
    shell.key(Key::Esc);
    shell.key(Key::Down);
    assert!(selected(&shell).0.ends_with(SHELL));
    shell.key(Key::Esc);
    assert!(!selected(&shell).0.ends_with(SHELL));
    shell.key(Key::Char('a'));
    shell.key(Key::Down);
    assert_eq!(selected(&shell).1, None);
    assert_eq!(shell.composer.draft().text(), "a");

    let mut boot = Boot::default();
    let (mut shell, _record, _release) = held_kill_agent(&mut boot);
    list(&mut shell, &["first-run"]);
    shell.key(Key::Down);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    assert!(shell.conversation.agent_view().is_some());
    shell.key(Key::Esc);
    assert!(shell.conversation.agent_view().is_some());
    assert_eq!(selected(&shell).1, None);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    assert!(shell.conversation.agent_view().is_none());
    assert_eq!(selected(&shell).1, None);
    shell.key(Key::Down);
    shell.key(Key::Down);
    shell.key(Key::Char('x'));
    assert_eq!(shell.conversation.agent_count(), 0, "x stops the agent");
    assert!(!shell.conversation.run_selected());
}

/// The row of an agent the stop chord stopped is one of the list's, as that of one `x` stopped:
/// the pointer goes over it to the runs' rows and back, and `x` there clears it.
#[test]
fn up_from_the_first_row_reaches_a_stopped_agents_row_until_x_clears_it() {
    let mut boot = Boot::default();
    let (mut shell, _record, _release) = held_kill_agent(&mut boot);
    let now = Instant::now();
    stop_chord(&mut shell, now);
    stop_chord(&mut shell, now);
    assert_eq!(shell.conversation.agent_count(), 0);
    assert!(shell.screen()[39].contains("stopped · "));
    list(&mut shell, &["first-run"]);
    shell.key(Key::Down);
    assert_eq!(selected(&shell).1.as_deref(), Some("main"));
    shell.key(Key::Down);
    assert_eq!(selected(&shell), on(CLEAR, "general-purpose"));
    shell.key(Key::Down);
    assert_eq!(selected(&shell), on(STOP, "first-run"));
    shell.key(Key::Up);
    assert_eq!(selected(&shell), on(CLEAR, "general-purpose"));
    shell.key(Key::Char('x'));
    assert_eq!(selected(&shell).1, None);
    shell.key(Key::Down);
    assert_eq!(selected(&shell), on(STOP, "first-run"));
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

/// While a run's row is selected the composer draws no cursor
/// (fixtures/background/workflow-shell-120x40.json, t-inline: down), also where a short screen cuts
/// that row off. The agents' list has the same mode row, and there the composer draws its cursor,
/// whatever `subagentStatusLine` prints in the agent's row.
#[test]
fn only_a_runs_selected_row_takes_the_composers_cursor() {
    let mut boot = Boot::default();
    let (mut shell, _record, _release) = held_kill_agent(&mut boot);
    let id = shell.conversation.agent_tasks()[0].id.clone();
    let bar = std::collections::HashMap::from([(id, "▰▰▱▱ 50%".to_owned())]);
    shell.conversation.decorate_agents(&bar);
    list(&mut shell, &["first-run", "second-run", "third-run"]);
    let cursors =
        |shell: &Shell<'_>| [HEIGHT, 10].map(|height| shell.inverse_at(WIDTH, height).len());
    assert_eq!(cursors(&shell), [1, 1]);
    for _ in 0..2 {
        shell.key(Key::Down);
        assert_eq!(cursors(&shell), [1, 1], "{:?}", selected(&shell));
    }
    for name in ["first-run", "second-run", "third-run"] {
        shell.key(Key::Down);
        assert_eq!(selected(&shell), on(STOP, name));
        assert_eq!(cursors(&shell), [0, 0], "{name}");
    }
    assert!(!shell
        .screen_at(WIDTH, 10)
        .join(
            "
"
        )
        .contains("third-run"));
    shell.key(Key::Esc);
    assert_eq!(cursors(&shell), [1, 1]);
}
