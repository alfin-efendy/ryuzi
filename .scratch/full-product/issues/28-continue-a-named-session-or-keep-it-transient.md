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

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md); P13 is integrated (0337d40). Wave 10's entries are cleared under owner delegation (2026-12-12) against C06's fixtures and ADRs 0007, 0008, 0010, 0013 and 0036: [--session-id and --no-session-persistence](../clearances/P14.json), [named Sessions](../clearances/P14-named-sessions.json), [the exit's resume hint](../clearances/P14-exit-resume-hint.json), [each Turn's Provider-qualified Model](../clearances/P14-turn-route.json) and [the Session store port and --continue](../clearances/P14-resume-picker-and-continue.json) (partial: the picker is not built). Not delivered and not blocked: the resume picker and /resume, whose contract resume-picker-and-continue-120x40.json characterizes; schedule them in the next wave. Blocked: the report of a damaged tail, whose form no fixture or ADR states, and the shell's action when a reopened Session's recorded route names another Provider than the Model its launch resolves, which would change Model resolution under ADR 0036; no open decision covers either (plans/README.md lists D45, D46, D49–D52 and D59), so both are raised for Decide in wave 10's comment below. Also blocked, raised for Decide in the comment of 2026-12-13 on the parity check of `f91085f`: the record of a prompt refused before transport, which [ADR 0010](../../../docs/adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md) part 2 keeps as a failed Turn with "no comparator equivalent", while evidence `7621a1ab-e30c-4593-88f2-1d66b36df0a3` shows the comparator keeping the prompt and sending it again. --fork-session is P15's.

## Delivery

- [ ] Create two Sessions, list and resume the selected one after restart, retaining route restrictions. A no-persistence run is absent after restart; a damaged tail is reported rather than silently dropped as success.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
- [ ] The exit's resume hint after a launch that ran only commands. The comparator keeps a session transcript and prints the hint after exit-paths.json's '/tui classic from the fullscreen renderer' (evidence `325ce115-577a-4221-b1f8-1dc7e26da03f`), but not after its 'relaunch in classic, then /tui fullscreen'. Ryuzi prints none, because its journal keeps no command record. ADR 0013 keeps `/login` and `/model` in the journal as non-turn events, so this is not a deliberate difference. Which command-only launches keep a Session is queued in [C06](06-characterize-session-lifecycle.md); see [the exit hint's clearance](../clearances/P14-exit-resume-hint.json) `unverified.commandOnlySessions`.
- [ ] A prompt refused before transport, kept in the Session once Decide rules on [ADR 0010](../../../docs/adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md) part 2. With no key, print `-c`, `-c --output-format json` and `--resume <id>` each append the refused prompt to the comparator's journal. Its next answered request sends those prompts in one user message after the last reply, one text block each with LF appended, before the new prompt (evidence `7621a1ab-e30c-4593-88f2-1d66b36df0a3`, print/noaccess, checked `f91085f`). After a shell launch whose only prompt was refused, it keeps a transcript and prints the resume hint (evidence `b3e62910-7893-4e11-94e4-2ef709f620f0`, x-no-key-prompt). Ryuzi keeps nothing, as `main` at `83ec7f1` does. P06's records leave the failed Turn's record to M3. See [the turn route's clearance](../clearances/P14-turn-route.json) `unverified.refusedPromptJournal` and [the exit hint's clearance](../clearances/P14-exit-resume-hint.json) `unverified.refusedPromptSessions`; queued in [C06](06-characterize-session-lifecycle.md). Whatever Decide rules, `print_without_access_is_not_logged_in_whatever_the_reopened_route` (tests/sessions.rs) must change with it: it asserts an unchanged journal, which pins today's behavior, and the turn route's clearance still names it in `testName` (Spec review of `3153d50`).
- [ ] The exit's resume hint repeats the launch's options. After `--model <value>` the comparator prints '{command} --model <value> --resume {sessionId}', with the value as given ([launch model flag](../../../fixtures/selection/launch-model-flag-120x40.json), [unknown, qualified or alias model](../../../fixtures/selection/launch-model-unknown-qualified-alias-120x40.json)). After `--permission-mode default --allowedTools Bash` it prints '{command} --permission-mode default --allowedTools Bash --resume {sessionId}' ([Bash process control](../../../fixtures/authorization/bash-process-control-120x40.json), evidence `b8fe8784-28b5-4b13-abf6-81ead79bac70`). Ryuzi's hint names no option. By static reading the comparator repeats other options as well, so which ones is queued in [C06](06-characterize-session-lifecycle.md); see [the exit hint's clearance](../clearances/P14-exit-resume-hint.json) `unverified.launchFlags`, which cites only the `--model` fixtures.
- [ ] The shell's `--continue` with other launch options. `ryuzi --continue --model claude-haiku-5-5` at 120x40 prints 'ryuzi: unsupported invocation' and exits 1. The comparator opens the project's newest Session on that Model, answers, and exits with '{command} --model claude-haiku-5-5 --resume {sessionId}': its hint drops `--continue` and keeps `--model` (evidence `0ae7d7d2-e39d-4b53-846d-7df91a34f25c`, tty/run-1, launch 2, the parity check of `3153d50`). No P14 clearance claims this combination. Which options the shell's `--continue` accepts, and which of them its hint repeats, is queued in [C06](06-characterize-session-lifecycle.md)'s launch-options item. With a Model of another Provider than the recorded route, this meets the shell's reopened route raised for Decide (`narrowed.shellRoute` in [the turn route's clearance](../clearances/P14-turn-route.json)).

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
- 2026-12-13, wave 10, the fix of the parity check of `f91085f` (code `10d83da`), evidence `7621a1ab-e30c-4593-88f2-1d66b36df0a3`. Its verdict was mismatch on [the turn route](../clearances/P14-turn-route.json) only. The other four entries and the regression guard matched. This fix changes records only: no code changed, and no comparator was run.
  - The mismatch: the no-access sentence added at `f91085f` claimed 'no journal change' for print `-c` without a key.
    - On that path the comparator keeps each refused prompt in its journal (print/noaccess steps 2, 3 and 4). It sends them with the next answered prompt, merged into one user message (step 5).
    - In JSON output (step 3) the comparator writes a JSON result on stdout, where Ryuzi writes 'Error: Not logged in · Please run /login' on stderr.
    - `main` at `83ec7f1` gives Ryuzi's bytes in both cases (the evidence's baseline-main), so neither is a regression of this branch.
  - Narrowed, not changed:
    - Keeping a refused prompt is [ADR 0010](../../../docs/adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md) part 2's failed Turn, which P06's records leave to M3. ADR 0010 calls it a deliberate difference "with no comparator equivalent". Whether the failed Turn's prompt is sent again is not decided, so it is raised for Decide (below) rather than built here.
    - The JSON form is P10's under ADR 0040 in P06's records.
  - Records:
    - [P14-turn-route.json](../clearances/P14-turn-route.json):
      - The no-access sentence now claims only text output with `-c` or `--resume <id>`: stdout, stderr, the exit status and no request. It cites `7621a1ab`, which no fixture records, and the comparison is queued in C06.
      - New `unverified.refusedPromptJournal` and `unverified.refusedPromptJson`, and the differential adds `7621a1ab`.
    - [P14-exit-resume-hint.json](../clearances/P14-exit-resume-hint.json), found while reading the records against the fixtures for this fix:
      - The claim now covers launches with no option or with only `--continue` or `--session-id`.
      - [Launch model flag](../../../fixtures/selection/launch-model-flag-120x40.json), [unknown, qualified or alias model](../../../fixtures/selection/launch-model-unknown-qualified-alias-120x40.json) and [effort save](../../../fixtures/selection/effort-save-unsupported-level-120x40.json) record '{command} --model <value> --resume {sessionId}' after a `--model` launch. Ryuzi's hint names no option (`unverified.launchFlags`).
      - After a launch whose only prompt was refused, the comparator keeps a transcript and prints the hint (evidence `b3e62910-7893-4e11-94e4-2ef709f620f0`, x-no-key-prompt), and Ryuzi prints none (`unverified.refusedPromptSessions`).
      - None of `7621a1ab`'s terminal launches named `--model`, so its check could not see this.
    - Delivery above has two new unchecked items: the refused prompt kept in the Session, and the hint's launch options.
    - [C06](06-characterize-session-lifecycle.md) has two new Measurement items: the refused prompt in print and in the shell, and the hint's launch options.
  - Routed from the parity check's observations, each citing `7621a1ab`:
    - [ticket 24](24-bound-and-interrupt-a-turn.md) (P10) Delivery: the JSON and stream-json result of a prompt refused without a credential. The fresh case is already queued in [C01](01-characterize-cli-arguments-and-pipes.md) (evidence `e7879162-819e-4801-ace6-489df85bf935`).
    - [ticket 21](21-save-reload-and-disconnect-one-provider.md) (P07) and [ticket 23](23-stream-an-openai-reply.md) (P09) Delivery: three pseudo-console tests failed once at the exit wait under 91% CPU load. In two of them the logs show the two Ctrl+C presses written 862 ms and 865 ms apart, beyond the shell's 800 ms exit window. The third sent Ctrl+C after a fixed 1500 ms sleep, while the prompt's Turn may still have been running.
  - Raised for Decide (no D-number): ADR 0010 part 2's premise.
    - Evidence `7621a1ab` shows the comparator keeping a prompt refused before transport and sending it again with the next prompt, merged into one user message, while ADR 0010 says there is no comparator equivalent.
    - The options are to keep the prompt and send it again as the comparator does, to keep it as a failed Turn that is shown but not sent, or to keep nothing, as `main` does now. The first two need a journal record for the refused prompt, in print mode and in the shell.
  - Checks on this records commit, whose code is `10d83da`'s. The environment was scrubbed of provider and session variables. HOME, USERPROFILE, TEMP, TMP, RYUZI_TEST_ROOT and the target directory were under the probe root. The proxy variables and RYUZI_TEST_PROXY pointed at a refusing logger on the node's assigned port, and the git egress guard was set.
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes: 505 unit tests, `sessions` 14, `print` 28, `stream_json` 32, `tool_loop` 24, `cli_root` 23, `context` 12, `cli_auth` 10, `openai` 7, `print_interrupt` 5, `cli_version` 1.
    - Pseudo-console tests with `--ignored`, one at a time and without the serial lock, since neither compares millisecond bounds: `terminal_sessions` 3 and `terminal_shell` 13 pass.
    - The live lane against the local Ollama server passes: `print` 1, `stream_json` 2, `openai` 2.
    - The logger recorded no connection while it ran, from before the first check to after the last. The ssh stub logged nothing.
- 2026-12-12 (wave 10; checked and recorded on 2026-12-13), workflow under owner delegation: verified delivery of P14's five clearances on `p14/w10-p14-named-sessions-resume-picker` at `3153d50a18ded2e30008a74c47d622dfa66346a2`. Its code is `10d83da5e219c678f9f40993111ea7d5b3623e74`: `f91085f` and `3153d50` change only records. The branch builds on `main` at `83ec7f19eb128e0e0cbd2639ac2ea478297c0f5c` (P13 integrated at `0337d40`). The Parity, Standards and Spec checks of this workflow passed:
  - Parity matched (evidence `0ae7d7d2-e39d-4b53-846d-7df91a34f25c`, a check of `3153d50`).
  - Standards and Spec each approved `3153d50` with minor findings only. Neither names an evidence ID: neither ran the comparator or created an evidence directory.

  This is not integration.
  - Delivery: no box is checked.
    - The first box stays open. Of its entry, these parts were compared and matched:
      - a run without persistence is absent after a restart (print-no-persistence);
      - print `-c` and `--resume <id>` through the Session store port;
      - the route a reopened print Session keeps: its Provider-qualified Model is recorded, and ADR 0010 part 3's refusal follows from it. The refusal was checked on Ryuzi only, because the comparator has one Provider.

      Not delivered: listing the Sessions and resuming the selected one (the picker and /resume are not built), and the report of a damaged tail (blocked, raised for Decide).
    - The second box stays open because the first box's entry is not fully delivered. Every cleared entry and its negative paths were compared at S1, S2, S3 and S4 and matched within its narrowed scope.
    - The other boxes are not delivered: the command-only launches, the refused prompt kept in the Session, the hint's launch options and, new in this commit, the shell's `--continue` with other options. This commit also restates two of them after the Spec review (below).
  - Checks of P14, each with the commit it checked:
    - Parity, final: `0ae7d7d2-e39d-4b53-846d-7df91a34f25c` at `3153d50` (code `10d83da`); verdict match.
    - Parity, round 2: `7621a1ab-e30c-4593-88f2-1d66b36df0a3` at `f91085f` (code `10d83da`). It matched four clearances and the regression guard. Its mismatch, [the turn route](../clearances/P14-turn-route.json)'s no-access sentence, was narrowed at `3153d50`.
    - Parity, round 1: `75eec986-e814-44ae-be36-861681b7f132` at `6814fd7` (code `112f27e`). Its mismatches, the console title and the piped `--no-session-persistence` test, were fixed at `f6941b8`.
    - Standards and Spec reviewed `3153d50` and name no evidence ID. Their earlier rounds reviewed `6814fd7` and `f6f8ee7`; the blocking findings were fixed at `f6941b8` and `10d83da`.
    - The implementer's differential: `417c1930-2616-4887-a64c-a3b776dcc523` at `112f27e` (release build).
  - Entries, as Parity's `0ae7d7d2` left them:
    - [P14-turn-route.json](../clearances/P14-turn-route.json), compared in full as round 2's mismatch: match.
      - print/route, against the comparator: steps 1-3 match in exit status, stderr, JSON result, Session, Model, request count and journal. Steps 2 and 3 differ only by the comparator's re-sent attribution reminder and its 'You are powered by the model named ...' system message, and what follows from them (the second prompt kept as a two-block array, cache_control on that system message). That is `unverified.modelChangeContext`, queued in C07.
      - print/noaccess, against the comparator, steps 2 (`-c`) and 4 (`--resume <id>`) without `ANTHROPIC_API_KEY`, text output: both sides write 'Not logged in · Please run /login' and LF on stdout and nothing on stderr, exit 1 and send no request. That is exactly the narrowed sentence. Still different and not claimed: the comparator journals each refused prompt and sends them merged in step 5 (`unverified.refusedPromptJournal`), and step 3's JSON form (`unverified.refusedPromptJson`). Both compare reports are byte-identical to `7621a1ab`'s.
      - route-ryuzi, Ryuzi only: steps 1-14 as in `7621a1ab`. New steps:
        - 15: a recorded `anthropic::claude-opus-5-5` route with `--model openai::mock-model` is refused with ADR 0010 part 3's consent line.
        - 16: the same journal with the model removed from both prompt records (CRC recomputed), as P13 wrote them, reads back with no route. It exits 0, sends the four kept messages and the new prompt to OpenAI, and records `openai::mock-model`.
        - 17: the configured Anthropic Model is then refused by the new route.
      - The shell's prompt records (tty runs 1 and 2) read `anthropic::claude-opus-5-5` for the configured Model and `anthropic::claude-haiku-5-5` after `--model claude-haiku-5-5`. Run 2's `--continue` onto the configured Model matches the comparator's rows, hint, cursor and modes; its request differs only by `modelChangeContext`.
    - [P14.json](../clearances/P14.json), [P14-named-sessions.json](../clearances/P14-named-sessions.json), [P14-resume-picker-and-continue.json](../clearances/P14-resume-picker-and-continue.json) (partial: the store port and `--continue`) and [P14-exit-resume-hint.json](../clearances/P14-exit-resume-hint.json): not compared again. `3153d50` changes no code and only narrows the exit hint's claim, so they keep `7621a1ab`'s match (checked `f91085f`, the same code). This round's tty runs agree with the narrowed exit-hint record: after a launch with no option and after one with only `--continue`, both sides drew the same hint rows with the cursor at row 3, column 0.
  - Regression guard (Parity, `0ae7d7d2`, at `3153d50`). The environment was scrubbed, with RYUZI_TEST_ROOT, TEMP, TMP, HOME, USERPROFILE and the target directory under the probe root, and the git egress guard set. The proxy variables and RYUZI_TEST_PROXY pointed at a refusing logger on Parity's assigned port, alive before every run and silent throughout.
    - `cargo test --locked` passes: 505 unit tests; `sessions` 14, `print` 28 (1 ignored), `stream_json` 32 (2 ignored), `tool_loop` 24, `cli_root` 23, `context` 12, `cli_auth` 10, `openai` 7 (2 ignored), `print_interrupt` 5, `cli_version` 1, `terminal_discovery` 2, `terminal_shell` 1.
    - Pseudo-console tests with `--ignored`, without the serial lock: `terminal_sessions` 3, `terminal_shell` 13, `terminal_access` 8 and `terminal_openai` 6 pass. Under the serial lock: `terminal_exit` 6 passes. No rerun was needed.
    - The live lane against the local Ollama server (0.40.21) passes: `openai` 2, `print` 1, `stream_json` 2.
  - Standards, at `3153d50` against the merge base `83ec7f1`:
    - `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` (also in a separate target directory) and `cargo test --locked` pass with the counts above. `terminal_sessions` passes 3 of 3 with the default parallel runner. Cargo.toml and Cargo.lock are unchanged.
    - Test first, each in a temporary detached worktree with its own target directory:
      - at `70c72c1` (tests only, on the code before the implementation), 5 of the 13 `sessions` tests fail on behavior ('ryuzi: unsupported invocation', or a prompt record with no model member) and 8 pass;
      - `d839bdf`'s `print_without_access_is_not_logged_in_whatever_the_reopened_route` fails on `f6941b8`'s code: stdout is empty where 'Not logged in · Please run /login' is expected;
      - on `6814fd7`'s code, `f6941b8`'s `shell_session_options_with_piped_streams_stay_unsupported` fails (the old refusal instead of 'ryuzi: unsupported invocation'), and so do two pseudo-console tests on the console title. `the_classic_exit_hint_follows_the_footer_after_a_blank_row` passes there, because the hint shipped in `112f27e`: it checks existing behavior rather than coming first.
    - The diff names no account, host, home path, key or probe path. The only port in it is the measured run condition that the clearances record for the implementer's differential.
  - Spec, at `3153d50`: all five clearances parse, every `testName` exists, and every cited fixture, ADR and evidence directory exists. Each observation outside a fixture (`7621a1ab`, `b3e62910`, `75eec986` and the static reading) is queued in C06, or in C07 for `modelChangeContext`. Untested conditions are stated as unverified, nothing outside the cleared entries was implemented, and no gate Status changed.
  - Review findings, all minor, none blocking:
    - Standards: `shell_session_options_with_piped_streams_stay_unsupported` (tests/sessions.rs) unwraps its write to the stdin of a child that exits without reading it. If the child exits first, Windows reports a broken pipe and the test panics although Ryuzi behaved correctly. No run showed it. A fix is to ignore `ErrorKind::BrokenPipe` on that write. Not changed in this cycle.
    - Standards, nit: `name_console()` (src/adapters/input/tui/terminal.rs) repeats the `supports_ansi()` check and the OSC 0 title escape of `Console::open`. Not changed.
    - Spec: C06's launch-options item and [the exit hint's clearance](../clearances/P14-exit-resume-hint.json) `unverified.launchFlags` cite only the `--model` fixtures. [Bash process control](../../../fixtures/authorization/bash-process-control-120x40.json) (evidence `b8fe8784-28b5-4b13-abf6-81ead79bac70`) also records '{command} --permission-mode default --allowedTools Bash --resume {sessionId}'. This commit restates the Delivery item above and C06's item to cite it; the clearance's wording is left for its next edit. The narrowed claim stays correct.
    - Spec: `print_without_access_is_not_logged_in_whatever_the_reopened_route` asserts an unchanged journal. That pins the behavior the turn route's clearance marks unverified (`refusedPromptJournal`), and the clearance still names the test in `testName`. It is not a regression. The Delivery item on the refused prompt now says the assertion must change with Decide's ruling. The test exercises `-c` only: `--resume <id>` without access rests on print/noaccess step 4 of `7621a1ab` and `0ae7d7d2`.
    - Spec, merge coordination: `3153d50` adds Delivery items to tickets 21 (P07), 23 (P09) and 24 (P10), the owner's provider tickets (the [provider handover](../provider-handover.md) leaves all of P10 to the owner). `10d83da` adds `ModelRef::qualified` to src/domain/model.rs, which the handover lists as the owner's file. Routing observations as unchecked items is allowed, so this is not a violation. Integrate should expect conflicts there, and with `c06/w10-c06-*` on ticket 06.
    - Spec: the journal's missing command record, against ADR 0013 (with ADRs 0026 and 0027), is tracked only here (`commandOnlySessions`), not on the tickets that own those commands' records. It is left to Integrate to add an unchecked Delivery item there, citing evidence `325ce115-577a-4221-b1f8-1dc7e26da03f`.
  - Observations of Parity (`0ae7d7d2`) outside the cleared entries:
    - The shell takes `--continue` only alone. `ryuzi --continue --model claude-haiku-5-5` at 120x40 is refused as an unsupported invocation with exit 1. The comparator opens the Session on that Model, answers, and exits with '{command} --model claude-haiku-5-5 --resume {sessionId}' (tty/run-1, launch 2). Added above as an unchecked Delivery item, and to C06's launch-options item as a data point.
    - `unverified.launchFlags` was seen again after `--model` alone (tty/run-2, launch 1): '{command} --model claude-haiku-5-5 --resume {sessionId}' against Ryuzi's 'ryuzi --resume {sessionId}'. This is as recorded.
    - Hygiene, for the owner (D9): the `_driver` folder of evidence `7621a1ab` holds a `__pycache__` folder. It was left unchanged.
  - For the Integrate phase: `main` has moved to `5491bb9` since the merge base `83ec7f1`.
    - Standards' read-only `git merge-tree --write-tree main HEAD` reports content conflicts in src/adapters/input/print.rs, src/adapters/input/session.rs and tests/sessions.rs.
    - `763005a` on `main` ('Bind print history to its recipient ...') touches the same area as this branch's reopen and route check (ADR 0010 part 3). Integrate must reconcile the two and rerun the suites on the merged tip.
    - What these records say `main` at `83ec7f1` does may no longer describe current `main`. Parity compared the branch at its own HEAD, unmerged.
  - Raised for Decide, still without a D-number:
    - ADR 0010 part 2's premise: the record of a prompt refused before transport (evidence `7621a1ab` and `b3e62910-7893-4e11-94e4-2ef709f620f0`);
    - the shell's action on a reopened route of another Provider (`narrowed.shellRoute`);
    - the report of a damaged tail.
  - Conditions of `0ae7d7d2`:
    - Isolation: fresh run directories under the probe root and a scrubbed environment.
    - The comparator's sha256 `22c67de3...ae44a9a` was checked before the first probe, before and after every batch, and at the end.
    - Network: each batch's refusing logger on Parity's assigned port was checked alive before each run and recorded no connection, and the git ssh stubs logged nothing in 43 recorded steps and launches or during the tests.
    - Credential Manager had 41 target names before and after every batch.
    - Redaction: no capture held the account name, host name, home path or real-profile names. One driver note held the home path twice; it was redacted and recorded in REDACTIONS.md.
    - A first print batch, run before the per-run logger check was added, was deleted by Parity (it had created it) and rerun.
    - The serial lock was held only for `terminal_exit`.
    - No process was left, and the probe folder was removed.
  - Unverified or not delivered:
    - the resume picker and /resume, the picker in a git workspace and its keys, and the local name by the last prompt that comes with it;
    - the report of a damaged tail (Decide);
    - the shell's action on a reopened route of another Provider (`narrowed.shellRoute`, Decide). No fixture records a route across Providers, because the comparator has one; the route is checked by tests and Ryuzi-only runs;
    - the refused prompt kept in the Session and its exit hint (`refusedPromptJournal`, `refusedPromptSessions`, Decide), and the JSON form of that refusal (`refusedPromptJson`, ticket 24);
    - the no-access claim for `-c` and `--resume <id>` rests on evidence outside any fixture (`7621a1ab`, `0ae7d7d2`), queued in C06;
    - the hint's launch options (`launchFlags`) and the shell's `--continue` with other options;
    - command-only Sessions (`commandOnlySessions`) and the hint's dim rows without NO_COLOR;
    - `modelChangeContext` (C07);
    - AI titles (ADR 0007, a deliberate difference), /rename, an interactive `--name`, a title equal to another Session's ID, and `--resume` by title with `--fork-session`;
    - `--fork-session` (P15) and print-session-id step 5;
    - launches without `-p` with stdout piped (`pipedLaunchWithoutPrint`) and with only stdin piped (`stdinPipedOnATerminal`);
    - the interactive `--session-id` that is not a UUID (static reading), the console title after launches 5 and 6 (`75eec986`, outside any fixture), the refusals' order against first run and trust, and the shell's other refusals before it opens;
    - sizes other than 120x40, color, and Windows Terminal itself.
  - Commits:
    - tests first in `70c72c1` and `d839bdf`;
    - the implementation in `112f27e`;
    - fixes in `f6941b8` (the console title before the shell's refusals, which happen on a terminal only) and `10d83da` (the domain judges a headless reopen only with an Active Model; `ModelRef::qualified`; journals read only for a title lookup);
    - records in `6814fd7`, `f6f8ee7`, `f91085f` and `3153d50`.

    The git note on `112f27e` carries the verified result. The commit that adds this comment records the delivery.
  - Integrated stays pending with the owner: integration into `main`, the Integrated line and the gate Status cells are left to the Integrate phase.
- 2026-12-14, two findings of the owner's live test, both corrected. The command printed at exit for a Session started with `--model` (`--model … --resume {id}`) was refused as an unsupported invocation, in either order; an interactive launch now accepts `--model` with `--resume` or `--continue`. A Session started with `--model` and reopened without it had no Model; a reopened Session now uses the launch's `--model`, else the saved default, else the Model of its last recorded prompt when that Model is still available. The order of the last rule is Ryuzi's decision and is not measured against the comparator.
- 2026-12-14, On `--continue` or `--resume`, the shell and print select `--model`, then `ANTHROPIC_MODEL`, then the available Model of the last recorded prompt, then the settings in local, project and user order. The comparator's reopen order was read statically. Ryuzi checks it against the launch and Session contracts of `fixtures/selection/env-model-120x40.json` and `fixtures/sessions/print-resume.json` in `tests/sessions.rs` and `tests/terminal_sessions.rs`. A different Model with the same verified recipient opened without a transfer panel. The original live consent trigger and the comparator's alias, entitlement and retirement checks remain unverified.
- 2026-12-14, Verbose stream-json print accepts Session names, explicit IDs, resume, continue, fork and transient options. The checks use `fixtures/print/stream-json-input.json` and `fixtures/print/stream-json-two-deltas.json`. An explicit fork destination remains unverified. With record input and empty stdin, a missing resume target or an occupied explicit ID is silently accepted. Oversized Bash output can still be saved under the profile with `--no-session-persistence`. The comparator's behavior for that output is unmeasured.

- 2026-12-14, Bare `--resume` and `-r` now open the current project's interactive Session picker (`fixtures/sessions/resume-picker-and-continue-120x40.json`, evidence `e3efda01-d101-4207-b561-f98ffb8cb54e`). It lists the newest Sessions first, 50 per page, with the saved title or last prompt, age, `HEAD` and journal size. Down wraps, Up from the first row goes to search, typed text filters by case-insensitive substring, Space previews, Enter resumes and Esc from the list exits 1. Ctrl+C and Ctrl+D each have an independent double-press exit. Preview counts saved messages and shows the saved route's billing without selecting it. Enter opens the listed journal by its saved path, refuses a live writer and cannot fall back to another project's ID. New forks record their own entry point. The picker samples the first and last 64 KiB and can finish a record that crosses the first window to verify it and show the first 200 characters of a large prompt. Ryuzi discards input received before the picker or a startup screen's first frame, including the rest of an unfinished paste, so earlier keys cannot answer consent. Still open are `/resume` in the shell, Ctrl+A for all projects, Ctrl+B to filter by branch, Ctrl+R to rename, Git branch labels, and Page Up, Page Down, Home, End and wheel scrolling in previews. A replacement at the same journal path is undetected and the picker omits Sessions whose folder, entry point or label cannot be verified. Older forks keep their inherited classification. Windows Terminal, other terminal sizes and large-project latency remain unverified. The Unix input handoff has neither been built for a Unix target nor run there. In print, a taken ID now refuses before input, and long Bash output from `--no-session-persistence` is available during the run and removed on ordinary exit (`fixtures/print/session-open-refusals.json` and `fixtures/print/long-output-without-persistence.json`, evidence `6555a18b-b931-4130-9778-1b6b9168586d`). Ryuzi's cleanup checks that each entry still belongs to the run, skips entries found to have moved or been replaced and removes only empty folders it created. Ctrl+C, forced termination and Unix cleanup remain unverified.

- 2026-12-14, The Session picker preview counts a saved user message with invalid tool-result flags as one message, including when it carries valid text beside the result. The picker replay `bare_resume_picker_counts_text_beside_invalid_result` in `tests/terminal_sessions.rs` shows two messages where the preview had shown one. The picker follows `fixtures/sessions/resume-picker-and-continue-120x40.json`. The in-shell `/resume`, preview paging and scrolling, and verification in Windows Terminal and at other sizes remain open.
