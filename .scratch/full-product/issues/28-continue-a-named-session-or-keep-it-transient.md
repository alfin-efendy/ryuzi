# P14: Continue a named Session, or keep it transient

ID: P14

Status: ready-for-agent

Milestone: M3

Families: F06

Seams: S4

Requires gates: D0, M1, M2

Predecessors: P13

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md); P13 is integrated (0337d40). Wave 10's entries are cleared under owner delegation (2026-12-12) against C06's fixtures and ADRs 0007, 0008, 0010, 0013 and 0036: [--session-id and --no-session-persistence](../clearances/P14.json), [named Sessions](../clearances/P14-named-sessions.json), [the exit's resume hint](../clearances/P14-exit-resume-hint.json), [each Turn's Provider-qualified Model](../clearances/P14-turn-route.json) and [the Session store port and --continue](../clearances/P14-resume-picker-and-continue.json) (partial: the picker is not built). Not delivered and not blocked: the resume picker and /resume, whose contract resume-picker-and-continue-120x40.json characterizes; schedule them in the next wave. Blocked: the report of a damaged tail, whose form no fixture or ADR states, and the shell's action when a reopened Session's recorded route names another Provider than the Model its launch resolves, which would change Model resolution under ADR 0036; no open decision covers either (plans/README.md lists D45, D46, D49–D52 and D59), so both are raised for Decide in wave 10's comment below. --fork-session is P15's.

## Delivery

- [ ] Create two Sessions, list and resume the selected one after restart, retaining route restrictions. A no-persistence run is absent after restart; a damaged tail is reported rather than silently dropped as success.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
- [ ] The exit's resume hint after a launch that ran only commands. The comparator keeps a session transcript and prints the hint after exit-paths.json's '/tui classic from the fullscreen renderer' (evidence `325ce115-577a-4221-b1f8-1dc7e26da03f`), but not after its 'relaunch in classic, then /tui fullscreen'. Ryuzi prints none, because its journal keeps no command record. ADR 0013 keeps `/login` and `/model` in the journal as non-turn events, so this is not a deliberate difference. Which command-only launches keep a Session is queued in [C06](06-characterize-session-lifecycle.md); see [the exit hint's clearance](../clearances/P14-exit-resume-hint.json) `unverified.commandOnlySessions`.

Contract tracks: [C06](06-characterize-session-lifecycle.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P13](27-recover-a-session-without-repeating-an-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-12, wave 10 (workflow under owner delegation), on `p14/w10-p14-named-sessions-resume-picker` from `main` at `83ec7f1`. Tests first at `70c72c1` (`tests/sessions.rs`: five tests failing as expected, the options refused as unsupported and the prompt record naming no Model); the Session store port, the print options, the title, the route and the exit hint at `112f27e`.
  - Checks at `112f27e`: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass (503 unit tests; `sessions` 13). Timing-bound tui tests (retry countdowns) failed once each under a loaded machine and passed alone and on the rerun.
  - Differential, evidence `417c1930-2616-4887-a64c-a3b776dcc523`, a check of `112f27e` (release build), one fresh profile per side under the probe discipline (the comparator's pin checked before and after; refusing proxy 127.0.0.1:19230 with nothing listening; the git egress stub logged nothing; 41 Credential Manager targets unchanged; no redaction needed): batches sessionid (print-session-id steps 1-4, 6, 7), nopersist (print-no-persistence steps 1-4) and title (print-resume-by-title steps 1-8, 10-12) matched on every step: exit code, stderr, JSON result text, session ID relation, request count and the last request's messages, and the journal names each side kept.
  - Unverified or not delivered, with reasons in the clearances: the resume picker and /resume (not built; interactive `--resume` without a value stays unsupported); the exit hint's ConPTY differential (unit-tested against the fixtures' rows only); interactive launches 4 and 5 on a terminal; the damaged-tail report (no stated form; print mode stays silent as the comparator is); the shell's use of a reopened route (the owner's, ADR 0036); AI titles (ADR 0007, a deliberate difference); print-session-id step 5 (--fork-session, P15).
- 2026-12-12, wave 10, the fix of the checks of `6814fd7`: the parity check, evidence `75eec986-e814-44ae-be36-861681b7f132` (checked `6814fd7`), and the Spec review of `6814fd7`. Fixed at `f6941b8`; the records follow it.
  - The console title: after a launch refused before the shell opens (`--continue` without a shell Session, launch 8; a `--session-id` the project holds, launch 5; `--no-session-persistence`, launch 6) the comparator leaves the console named 'claude', and launch 8 records the title '{command}'. Ryuzi left it unnamed. Every refusal of the shell's Session before it opens now names the console 'ryuzi' first.
  - The shell's session options with a stream piped: the comparator runs a launch without `-p` as print mode when stdout is piped (fixtures/cli/hidden-options.json `nonInteractive`), so it answers an empty stdin with its input error and a prompt on stdin with an answer. `--no-session-persistence` alone and a `--session-id` that is not a UUID are now refused only with stdin and stdout on a terminal; otherwise Ryuzi answers 'ryuzi: unsupported invocation', as for any piped launch without `-p`. `no_persistence_outside_print_mode_is_refused` asserted a refusal the comparator does not give. `shell_session_options_with_piped_streams_stay_unsupported` replaces it, with an empty stdin and with a prompt on stdin, and checks that nothing is requested or kept.
  - Terminal checks, new in `tests/terminal_sessions.rs` (pseudo-console lane):
    - launch 4: a new Session named by `--session-id {U}`, its journal, the exit hint on rows 1 and 2 and the cursor at row 3, one request to the main Model;
    - launches 5 and 6, the fixture's row 0;
    - the invalid `--session-id`, by static reading;
    - launch 8 and printSessionsOnly;
    - the classic exit hint after a blank row below the footer (classic-stream-and-esc-120x40.json rows 21 to 24).
    Each refusal also checks the cursor at row 1 column 0, no shell mode set, the console named, no request and no file changed.
  - Records:
    - [P14.json](../clearances/P14.json) restated: the refusals happen on a terminal only; the piped launches are not delivered; the interactive invalid `--session-id` rests on static reading; the console title rests on evidence `75eec986`; launch 4 is compared, and only its title request and journal layout are narrowed.
    - [P14-named-sessions.json](../clearances/P14-named-sessions.json): the local name by the last prompt is unverified and waits for the picker.
    - [P14-exit-resume-hint.json](../clearances/P14-exit-resume-hint.json): the rows, the blank row and the classic placement are checked on the pseudo console; the dim attribute is narrowed (evidence `75eec986`, tty run 4).
    - [P14-resume-picker-and-continue.json](../clearances/P14-resume-picker-and-continue.json) and [P14-turn-route.json](../clearances/P14-turn-route.json) take the parity results.
    - The Blocked-by line now says the picker and /resume are not delivered rather than blocked.
  - Checks at `f6941b8`: `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass. `cargo test --locked` passes: 503 unit tests, `sessions` 13, every suite. The pseudo-console lane ran under the serial lock, 13 suites one test at a time.
    - First pass: 97 of 109 passed, including `terminal_sessions` 3, `terminal_shell` 13, `terminal_access` 8 and `terminal_openai` 6.
    - Twelve failed on the machine's load, each at a draw or key timing: `terminal_exit` 2, `terminal_composer` 3, `terminal_default_renderer` 3, `terminal_model` 1, `terminal_retry` 1 and `terminal_discovery` 2.
    - Rerun once under the lock, eight passed. `exit_paths_under_cmd` and `forced_termination_strikes_and_fallback` failed again and passed on a second rerun.
    - `lone_esc_hold_and_meta_pairs` and `queued_composer_keys` failed on every run, at a different step each time. They failed the same way on a snapshot of `main` at `83ec7f1`, so they predate P14.
  - Raised for Decide; no open decision covers either (plans/README.md lists D45, D46, D49–D52 and D59):
    - the shell's action when a reopened Session's recorded route names another Provider than the Model its launch resolves. The options are to ask for consent as ADR 0010 part 3 asks of print mode, to reselect the recorded Model, or to keep the launch's selection as now. The first two change Model resolution under ADR 0036.
    - the damaged tail's report: the Delivery line asks for a report, while the comparator stays silent in print mode (print-torn-record.json), and neither a fixture nor ADR 0010 states its form.
  - Queued for measurement, raised from evidence `75eec986` (checked `6814fd7`):
    - [C06](06-characterize-session-lifecycle.md): the console title after launches 5 and 6, the hint's dim rows, the interactive invalid `--session-id`, and print `--name` on a titled Session;
    - [C07](07-characterize-workspace-context.md): the attribution reminder and the system message the comparator sends when a reopened Session's Model changes; Ryuzi sends neither.
  - Outside scope: after the `--continue` refusal the comparator also resets modifyOtherKeys (state [4] against Ryuzi's untouched state), an equivalent end state that is not counted.
- 2026-12-13, wave 10, the fix of the Standards review and the Spec review of `f6f8ee7` (code at `f6941b8`). Neither review has an evidence ID; no comparator was run for this fix. The regression test is at `d839bdf` and the code at `10d83da`.
  - Standards, blocking: print `-c` without access to the configured Model's Provider printed the consent refusal with an empty Provider ('Sending this conversation to  (::claude-opus-5-5)'). Main answers 'Not logged in · Please run /login'. The print adapter judged the recorded route against a Provider it did not have. The domain now judges a headless reopen (`Session::reopen`), and only with an Active Model; without one the dispatch check refuses as before. The chat maps the domain's consent to the headless refusal (`Chat::reopen_headless`). `print_without_access_is_not_logged_in_whatever_the_reopened_route` failed at `d839bdf` on `f6941b8`'s code (stdout empty) and passes at `10d83da`, with the Session's own route and with a rerouted one.
  - Standards, minor:
    - `ModelRef::qualified` writes the `provider::id` form next to `SelectedModel::parse`, and the recorder takes the checked request's Model. Neither input adapter formats it any longer.
    - `Saved.size`, `Saved.prompt`, `Saved.title` and `journal::last_prompt` are removed until the picker needs them.
    - The store's `latest` chooses the Session to continue from the files' times, reading only first records and only for the shell. Only `--resume` by title reads the project's journals.
    - `routed`'s doc comment no longer sits on `kept`'s.
  - Spec, blocking (records): [the exit hint's clearance](../clearances/P14-exit-resume-hint.json) no longer calls the command-only launch a deliberate difference. ADR 0013 stores `/login` and `/model` in the journal as non-turn events, so the record is restated as not delivered (`unverified.commandOnlySessions`). The Delivery list above gains an unchecked item, and C06 has the measurement queued (evidence `325ce115-577a-4221-b1f8-1dc7e26da03f`).
  - Spec, minor (records):
    - [P14.json](../clearances/P14.json) no longer carries the damaged-tail report or the store port sentence. This ticket's Blocked-by line and Delivery hold the report; [the store's clearance](../clearances/P14-resume-picker-and-continue.json) holds the port.
    - P14.json states the refusals' order against first run and trust as unverified, and C06 has the measurement queued.
    - The shell's reopened route and the damaged-tail report are still raised for Decide (above). Neither has a D-number yet.
  - Outside scope: Ryuzi's journal has no command record (its records are messages, prompts, titles, the no-response reply and Turn ends). ADR 0013, with ADRs 0026 and 0027, keeps `/login`, `/model`, `/memory`, `/context`, `/compact`, `/clear` and `/export` there as non-turn events that a resumed Session shows again. Raised in the wave 10 result for the ticket that owns those commands.
  - Checks at `10d83da`:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes: 505 unit tests (2 new), `sessions` 14 (1 new), `print` 28, `stream_json` 32, `tool_loop` 24, `cli_root` 23, `context` 12, `cli_auth` 10, `openai` 7, `print_interrupt` 5.
    - Pseudo-console tests, run with `--ignored` one at a time and without the serial lock, because none of them compares millisecond bounds: `terminal_sessions` 3, `terminal_shell` 13, `terminal_access` 8 and `terminal_openai` 6 all passed.
