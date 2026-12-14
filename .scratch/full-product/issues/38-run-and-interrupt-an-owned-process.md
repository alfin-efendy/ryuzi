# P24: Run and interrupt an owned process

ID: P24

Status: ready-for-agent

Milestone: M4

Families: F08, F09

Seams: S1, S4

Requires gates: D0, M2

Predecessors: P20, P13

Clearance: recorded

Integrated: pending. Wave 10's three clearances (P24, P24-bash-failures, P24-interactive) have their code and records on `main` since 47e3d056818b57d1cbc77e238a1aadf62dd8ec42, uncompared there (no parity check or regression lane ran on the merged code); they stay pending with the open items of the integration comment of 2026-12-13 below.

Blocked by: [Milestone entry](../../../plans/README.md); [P20: Approve or deny a particular Action](34-approve-or-deny-a-particular-action.md); [P13: Recover a Session without repeating an Action](27-recover-a-session-without-repeating-an-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). Wave 10 scope, one clearance per entry: the print fixture `bash-process-control-print.json` ([P24.json](../clearances/P24.json)), the interactive `bash-process-control-120x40.json` ([P24-interactive.json](../clearances/P24-interactive.json)) and the cases of `bash-failures-print.json` and `bash-failures-120x40.json` that P20 leaves unclaimed ([P24-bash-failures.json](../clearances/P24-bash-failures.json)). Delivery item 2 is not cleared (no fixture characterizes `CLAUDE_TMPDIR`). Narrowed as unverified there: the progress message in the print fixture's first case, the notification prompt's opening (Ryuzi's own until the owner classes the comparator's), the exit-code-1 list beyond grep and test, the rule-free echo and sleep parts beyond the one measured command, text output's wait, an interrupt while print mode waits (handled, not measured), a timeout after output (the comparator moves the command to the background), `BASH_MAX_OUTPUT_LENGTH`, the other persisted-output forms, stream-json background turns, durations of a minute or more, simultaneous ends, whether an end just after its call falls within the Turn; interactively, the folded summary row, the running rows' suffix and ctrl+b hint, ctrl+b and the task panel, the shell count in the completion row and footer, the exit dialog, and the interactive differential.

## Delivery

- [ ] Start a harmless test child under the displayed scope; compare output, status and process cleanup on interrupt. Denial starts no process.
- [ ] The shell environment: whether Ryuzi offers a setting for the shell tool's own temporary directory, the comparator's `CLAUDE_TMPDIR` use, and if so its `RYUZI_` name, stated in this entry's clearance after the comparator's use is characterized ([ADR 0024](../../../docs/adr/0024-map-only-claude-code-tmpdir-to-ryuzi-tmpdir.md)).
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
- [ ] Find why the clamp case of `print_bash_process_control_returns_the_measured_results` (tests/tool_loop.rs) saw 4 mock requests where 2 were expected, once, in a full `cargo test` run at 100% CPU at 3217972 (it passed alone and in two later full runs, and its run left no log to say why). It is P24's own fixture case and may be a defect of print mode under load, for example a retry (ADR 0009) or a follow-up (ADR 0039); not established (2026-12-12 record, open).

Contract tracks: [C08](08-characterize-action-authorization.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P20](34-approve-or-deny-a-particular-action.md), [P13](27-recover-a-session-without-repeating-an-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-12, wave 10 (workflow under owner delegation), on p24/w10-p24-bash-process-control, built on `main` at 83ec7f1 (P20 and P13 integrated at 0337d40; base corrected 2026-12-13):
  - Clearance recorded in [P24.json](../clearances/P24.json) for the scope in the Blocked-by line. Tests first in 27c5ae7: `print_bash_failures_return_the_measured_results` and `print_bash_process_control_returns_the_measured_results` (tests/tool_loop.rs) and `a_failed_shell_command_is_counted_in_its_collapsed_row` (src/adapters/input/tui/tests.rs), each failing before the change.
  - 6aa412b: the Bash tool takes `timeout` and `run_in_background`. Its timeouts follow `BASH_DEFAULT_TIMEOUT_MS` and `BASH_MAX_TIMEOUT_MS`, and a timeout ends the process tree with exit code 143. Standard output and standard error form one stream. Exit code 1 of a search or a comparison is a success. A failure is an error result in the error member order, cut as the comparator cuts it. Output over 30000 characters is saved under the Session's `tool-results` folder and previewed. A first `sleep` of 25 s or more is blocked unless it runs in the background. A background command runs in a job of its own. Print mode waits for it and prints its notification turn's result with `result_index` and `origin`. At exit, running background commands are ended and their task folders removed (ADR 0019). A part that only sleeps or echoes needs no rule. The shell's collapsed row counts a failed call (' · 1 failed').
  - 08d7be1: the test harness holds Git Bash's shared /tmp at the test root while the tests run. Git for Windows' runtime shares one mount table among the processes that run at once, with /tmp at the TEMP of whichever process came first. This wave's longer-lived commands let overlapping runs inherit a removed /tmp, and four tool_loop cases failed in one full run with 'bash.exe: warning: could not find /tmp, please create!' in their output. The mechanism was reproduced outside the tests and the fix checked there before the change.
  - Differential: evidence c7818a7c-6b52-4d85-a8b2-22bb28389765, checking 6aa412b against the pinned comparator, print mode.
    - Matched (requests, tool_result members and text, stdout JSON, exit status and saved files), with the four fixture cases of bash-failures-print, the five shape cases of bash-process-control-print and 18 observations (restated 2026-12-13: p1-shapes' sixth request differed by the comparator's progress message, and o15 and o18 differed in the later parity check; see the next comment):
      - untimed, batches b1 and b2;
      - timed, under the serial lock, batches b3 and b4: the timeouts, the clamp, the background notification turn and the long sleeps at full length.
    - Differed only as narrowed: o2, the timeout after output, still differed on its rerun under the lock.
    - Timings and the temporary-directory difference are in the clearance's `differential`. The interactive fixtures were not run (`narrowed.interactiveDifferential`).
  - Checks at 08d7be1 (evidence c7818a7c-6b52-4d85-a8b2-22bb28389765 for the differential):
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` are clean.
    - `cargo test --locked` passes, every target included (`--no-fail-fast`), and tool_loop passed three more times.
    - Under the serial lock, the pseudo-console lane terminal_shell passes 13 of 13.
    - Before 08d7be1, three full runs failed. Two failed in tool_loop on the /tmp warning, with one case and then four. The third failed on the unit test `a_draft_typed_during_a_retry_wait_stays_in_the_composer`, a timed retry row that P24 does not touch; it passed five times alone and in every later full run.
  - Unverified, with reasons in the clearance's `narrowed`: the running rows, ctrl+b and the task panel, the interactive notification turn, the exit dialog, the folded summary row, the timeout after output, `BASH_MAX_OUTPUT_LENGTH`, the other persisted-output forms, stream-json background turns, an interrupt while print mode waits, durations of a minute or more, simultaneous ends, the interactive differential, and Delivery item 2 (no fixture characterizes `CLAUDE_TMPDIR`; Ryuzi offers no such setting).
  - For the owner (`registerNotes`):
    - `BASH_DEFAULT_TIMEOUT_MS` and `BASH_MAX_TIMEOUT_MS` are read unprefixed (ADR 0004's open class).
    - The sleep-block text names the comparator's Monitor tool, which Ryuzi does not offer.
    - ADR 0019's premise is contradicted: the comparator's per-session tree holds `.output` files.
    - The comparator sent a system-role progress nudge ('The user hasn't heard from you in a while. …') in p1-shapes' sixth request. (Restated 2026-12-13: this is within the entry, a difference in the print fixture's first case; see the next comment.)
  - Three Measurement items raised for C08 in [ticket 08](08-characterize-action-authorization.md): the timeout after output, the failure text's cut and failed notification, and the progress nudge.
- 2026-12-13, wave 10 fix round (workflow under owner delegation), on p24/w10-p24-bash-process-control at 74cd821, base `main` at 83ec7f1. Answers the parity check of 7e400a5 (evidence 079430d1-40da-4a7d-a4c1-39db844627f4) and the spec review:
  - The clearance is split by entry: [P24.json](../clearances/P24.json) (print mode), [P24-interactive.json](../clearances/P24-interactive.json) and [P24-bash-failures.json](../clearances/P24-bash-failures.json). Delivery item 2 is not cleared.
  - Launch: under the interactive fixtures' `--permission-mode default --allowedTools Bash` Ryuzi printed 'ryuzi: unsupported invocation' and exited 1 (entries 2 and 3 of evidence 079430d1). Reproduced with the branch's debug build of the same code. 74cd821 takes `--allowedTools` and `--allowed-tools` beside `--permission-mode default` and `--add-dir` (`allowed_tools_start_the_shell_with_their_rules`; the pseudo-console test `a_background_commands_end_starts_a_turn_with_allowed_tools_given_at_launch`).
  - Rows: the record said each call collapses to its own row, but the shell kept one call slot, so of four single-call replies only the last call's 'Did not run 1 call' rows stayed (evidence 079430d1). Each call now collapses when the next starts (`calls_in_replies_of_their_own_each_keep_a_row`, failing before the change). The comparator's folded row stays narrowed.
  - The interactive notification turn is built: the background command's end draws '● Background command "…" completed (exit code 0)', sends the notification on its own and draws the reply; a reopen shows the row (`a_background_commands_end_starts_a_turn_of_its_own`, failing without it). The interactive started text no longer promises a notification that never comes. The shell count in the completion row and footer is not built.
  - An interrupt while print mode waits: Ctrl+C was taken by the run's console handler and the wait went on; Ctrl+Break exited and left the task folder (ADR 0019). Now Ctrl+C ends the wait and prints the last result, and Ctrl+Break ends the background commands and removes their folders before exiting 0 (`print_ctrl_c_while_waiting_for_a_background_command_ends_the_wait`, `print_ctrl_break_while_waiting_for_a_background_command_leaves_no_task_folder`, both failing without the change). The comparator's behavior there is not measured.
  - The notification prompt's reminder had been copied from raw captures. It is now Ryuzi's own sentence (ADR 0025's prose), keeping the comparator's `<task-notification>`. Whether the comparator's reminder is a short functional message is a question for the Decide phase (P24.json, `registerNotes.notificationReminder`, citing evidence c7818a7c-6b52-4d85-a8b2-22bb28389765, batch b0); ticket 08 queues its text.
  - Record corrections:
    - p1-shapes was recorded as matched but differed. The comparator's sixth request carries the progress message, as request 5 of both runs of the fixture's first case does in evidence fa95d5f3-f1e0-43e3-a5b6-eb5bc332d28b (`narrowed.progressNudge`).
    - o15 and o18, reported as matching in c7818a7c, differ in 079430d1. Both are outside the entry and already in P20's C08 item.
    - Code comments cite evidence c7818a7c-6b52-4d85-a8b2-22bb28389765 in place of "probe batch b0".
    - The testName lists now name every test, `timeouts_read_in_milliseconds_or_seconds` included.
    - The first comment's base is corrected to 83ec7f1.
  - Checks at 74cd821:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` are clean.
    - `cargo test --locked --no-fail-fast` passes, every target included.
    - An earlier full run of the same code failed five timed retry and thinking-row unit tests. It ran while other nodes ran pseudo-console and parity runs without the lock. Those tests wait fixed times in their helpers and use a scripted shell without Actions, so P24's paths do not reach them. They passed 3 of 3 alone, and in 2 of 3 further unit runs (`a_persistent_401_counts_down_each_wait_and_ends_with_the_invalid_key_row` failed once).
    - Under the serial lock, terminal_shell passes 14 of 14 and terminal_context 2 of 2. Two earlier lane runs under the same load each failed one or two other tests waiting for an exit after Ctrl+C twice (`invalid_project_settings_dialog_exit_escape_and_continue`, then `the_first_prompt_lists_a_loading_local_settings_file_in_the_git_ignore_file` and `trust_in_a_workspace_grants_nothing_to_its_sibling`); each passed alone and in the clean run.
  - Unverified, with reasons in the clearances' `narrowed`:
    - print mode:
      - the progress message;
      - the notification text;
      - the exit-code-1 list beyond grep and test (static reading);
      - the rule-free echo and sleep parts beyond the one measured print command, in every mode;
      - text output's wait;
      - the comparator's side of an interrupt while print mode waits;
      - the timeout after output;
      - `BASH_MAX_OUTPUT_LENGTH`;
      - the other persisted-output forms;
      - stream-json background turns;
      - durations of a minute or more;
      - simultaneous ends.
    - interactively:
      - the folded summary row;
      - the running rows;
      - ctrl+b and the task panel;
      - the shell count;
      - the exit dialog;
      - Esc during a notification turn;
      - a pseudo-console differential against the comparator after the launch fix (not run in this round).
    - Delivery item 2.
  - C08 Measurement items added in ticket 08:
    - the merged stream and stream-json's `stderr` (o1);
    - exit code 1 as a success (o3, o7, and the static list);
    - the '700ms' form and durations of a minute or more (o8);
    - the notification text;
    - text output's wait and an interrupt while waiting;
    - the rule-free parts (o18);
    - the folded row's rules.

    The progress-message item now cites fa95d5f3 (both runs) and c7818a7c batch b1.
  - Out of scope, for whoever records them:
    - o15 and o18, already P20's C08 item;
    - the comparator left a conhost.exe in one interactive run of evidence 079430d1;
    - rows other tickets own: the header's model name, footer row 39 ('  ⏸ manual mode on · ? for shortcuts', blank in Ryuzi), the effort row 35, and the resume hint at exit, which Ryuzi does not print;
    - the verifier reported that its own run ended another node's processes.
- 2026-12-13, wave 10 fix round 2 (workflow under owner delegation), on p24/w10-p24-bash-process-control at 3217972, base `main` at 83ec7f1. Answers the parity check of 3dbc2f3 (evidence 59e84004-62b1-43e6-8509-a3f22015d2aa) and the standards review:
  - A background command that ends while its Turn runs. In o19 (batches w1 and w2) a background echo ended during a later 'sleep 3' call. The comparator announced it within the Turn: the next request carried a role 'system' message after the tool result, holding the reminder and the <task-notification> with the request's cache marker. Ryuzi ran a notification turn of its own. 3217972 sends Ryuzi's notice there in print mode and stream-json and records it in the journal; no notification turn follows for it (`a_background_commands_end_during_its_turn_is_sent_within_the_turn`, `print_a_background_commands_end_during_its_turn_is_sent_within_it`, both failing with the change disabled). The interactive shell keeps its notification turn after the Turn (P24-interactive.json, narrowed.interactiveNotificationTurn). For o4bt's quick echo the comparator itself raced: within the Turn in 2 of 3 runs, a turn of its own in w1 (P24.json, narrowed.endWithinTurnRace).
  - Launch order (x1). '--permission-mode plan --allowedTools Bash -p "Say ok." --output-format json' gave 'ryuzi: unsupported invocation' and exit 1, because the interactive launch's parser refused plan mode before it reached -p. Its refusals now stand only when every argument is its own; -p anywhere makes a print launch (`allowed_tools_start_the_shell_with_their_rules`, failing with the change disabled).
  - Standards review:
    - The non-Windows build broke on `job::end`. `end_background` and `background::end_all` are now Windows-only.
    - `a_background_commands_end_starts_a_turn_with_allowed_tools_given_at_launch` waits for the notification turn's completion row before Ctrl+C, in place of a fixed 500 ms.
    - The `keep_bash_tmp` comment says it is best effort.
    - This file ends with a newline.
  - Ryuzi alone against tools/mock-provider, first with a build of the uncommitted change (evidence 2bafb12b-f1d2-4173-be5f-d7a9beb04e16, built before 3217972 was committed), then with the debug build of 3217972 itself (evidence 7c031548-c698-4aab-9d4d-5cc012709154). Both gave the same results. o19's queued scripts, run twice and compared with the comparator's w1 and w2 captures, gave 3 requests. In each request, every message from the third on (after the prompt and the system message that follows it) was equal in order and bytes, once paths, task IDs and the narrowed opening are normalized. stdout had the same keys, num_turns 3, result_index 0 and no origin. x1's four orders, and plan mode with --add-dir before -p, exited 0 with the reply. The comparator was not rerun.
  - Records:
    - P24.json: the conditions describe the end within a Turn; `endWithinTurnRace` is new; `streamJsonBackground` and `notificationOrder` are restated; the probe and differential cite 59e84004.
    - P24-interactive.json: the conditions state the argv order; the differential, `rowsOutsideThisEntry` and `interactiveDifferential` restate batch i1.
    - P24-bash-failures.json: the differential and `interactiveDifferential` restate batches u1, t1 and i1.
  - Checks at 3217972:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` are clean.
    - `cargo test --locked --no-fail-fast` (scrubbed environment, RYUZI_TEST_ROOT, TEMP and TMP under the probe root): every target passed except two on the first run, while other nodes' builds and runs held the CPU at 100% (23 rustc and 20 ryuzi processes). Unit tests: 508 passed and 4 failed. The four failures were timed retry-row tests (`a_draft_typed_during_a_retry_wait_stays_in_the_composer`, `a_persistent_401_counts_down_each_wait_and_ends_with_the_invalid_key_row`, `esc_during_a_retry_wait_withdraws_the_turn_and_gives_back_the_prompt`, `the_spinner_row_comes_back_when_the_request_is_sent_again`). tool_loop: 28 passed and 1 failed. In `print_bash_process_control_returns_the_measured_results`, the clamp case's mock logged 4 requests where 2 were expected; its run left no log to say why. Run alone, each passed. Rerun of both targets in full at 54-65% CPU: 512/512 and 29/29.
    - `cargo check --locked --target x86_64-unknown-linux-gnu --bin ryuzi` passes with one warning (`Resize` never constructed, in src/adapters/input/tui/terminal.rs, which this branch does not change).
    - Pseudo-console lane `cargo test --locked --test terminal_shell -- --ignored`, under the serial lock (13:02:38-13:03:28 local): 14/14 in 49.43 s. This includes `a_background_commands_end_starts_a_turn_with_allowed_tools_given_at_launch`, which now waits for the completion row.
    - The refusing logger on the node's assigned port ran from 12:46:18 to the end of the checks. It logged three connections that sent no bytes, at 12:59:58, 13:00:03 and 13:00:07. These were the liveness checks that open evidence 7c031548's three driver runs. No run of Ryuzi or of the tests connected to it. The ssh stub logged no line.
  - Unverified, with reasons in the clearances' `narrowed`: as in the comment above, and now also when the comparator looks for ended commands (the race), the order of two ends within a Turn and beside a directory update, stream-json's records of a notice sent within a Turn, and the interactive shell's handling of an end during a Turn. The comparator was not rerun after 3217972.
  - C08 Measurement item added in ticket 08: a background command that ends while its Turn still runs.
  - Out of scope, for whoever records them:
    - `cargo check --all-targets --target x86_64-unknown-linux-gnu` fails on `main` at 83ec7f1 too: tests/terminal_context.rs imports `common::shell`, which is Windows-only. This was observed by the round's first, interrupted run and not rechecked.
    - In batch u1 the capture read Ryuzi's background output file empty in o4-bg-fail and o4b-bg-quick (runs of 1.21 s and 0.16 s); with held streams (v1, o4t-bg-fail-tick) the files were equal. This looks like the capture's polling against Ryuzi's quick removal, not a product difference.
    - In plan mode the comparator's request carries the account name as user_identity (evidence 59e84004, REDACTIONS.md).
    - The first full test run's tool_loop failure above: under load, 2 extra requests in a print run with no background command. This branch's change within the Turn sends no request, so the source is likely ADR 0009's retries or ADR 0039's follow-up. That is not established.
- 2026-12-12, wave 10 close (workflow under owner delegation; the owner ended the wave's check and fix rounds on 2026-12-13), on p24/w10-p24-bash-process-control at 0c960fe (code 3217972), base `main` at 83ec7f1. Records only; no code, no test and no cargo command in this commit. Integration is pending with the owner (`Integrated: pending`).
  - Commits: tests 27c5ae7; implementation 6aa412b, 74cd821 and 3217972; test-root support 08d7be1; records 7e400a5, 3dbc2f3, 0c960fe and this one. The git note on 3217972 names the checks.
  - Evidence: c7818a7c-6b52-4d85-a8b2-22bb28389765 (differential, checked 6aa412b), 079430d1-40da-4a7d-a4c1-39db844627f4 (parity check, checked 7e400a5), 59e84004-62b1-43e6-8509-a3f22015d2aa (parity check, checked 3dbc2f3), 2bafb12b-f1d2-4173-be5f-d7a9beb04e16 (Ryuzi alone, 3dbc2f3 plus the uncommitted fix) and 7c031548-c698-4aab-9d4d-5cc012709154 (Ryuzi alone, 3217972); fixture evidence fa95d5f3-f1e0-43e3-a5b6-eb5bc332d28b.
  - Each check's last result:
    - Spec: round 0 changes (3 blocking, answered in 74cd821), round 1 approve, round 2 approve at 0c960fe (3 minor findings, listed below).
    - Standards: round 0 approve, round 1 changes (1 blocking: the non-Windows build, fixed in 3217972), round 2 approve at 0c960fe (5 minor findings, listed below).
    - Parity: round 0 mismatch at 7e400a5 (evidence 079430d1), round 1 mismatch at 3dbc2f3 (evidence 59e84004: o19 and x1, both fixed in 3217972). Round 2 never finished and does not run: **no finished parity check covers the head**.
    - Fix rounds: r1 (74cd821) and r2 (3217972, 0c960fe) ended ready. At 3217972 `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` were clean; `cargo test --locked --no-fail-fast` failed on a first run under load (4 timed retry-row unit tests and the clamp case above) and passed in full on the rerun (512/512 and 29/29); the terminal_shell lane passed 14/14 under the serial lock; `cargo check --locked --target x86_64-unknown-linux-gnu --bin ryuzi` passes. Not rerun after the last commit, and the consolidation runs every check on the merged code.
  - No Delivery box is checked. The last finished parity check matched entries 2 and 3 only at 3dbc2f3, and 3217972 later changed `src/adapters/input/cli.rs`, `src/application/tools.rs`, `src/application/tools/bash.rs`, `src/adapters/input/print.rs` and `src/adapters/output/tools.rs`, which all three entries exercise. Entry 1 (print) did not match at 3dbc2f3 (o19, x1). Each clearance's `parityStatus` states the same.
  - Unverified by an independent comparison at the head (the implementer's own differential, evidence 7c031548 and 2bafb12b, covers o19 and x1 only, against the comparator's earlier captures; the comparator was not rerun):
    - every case of P24.json (f1 to f4, p1-shapes, p2, p3, o1 to o16, the fix of o19 and x1);
    - P24-interactive.json, the interactive control scenario (matched at 3dbc2f3 apart from the rows below);
    - P24-bash-failures.json, the failures scenario and the unclaimed print cases (matched at 3dbc2f3 apart from the notice opening and the rows below);
    - Delivery item 2 (CLAUDE_TMPDIR), not cleared.
  - Differences that remain, comparator against Ryuzi, each in a clearance's `narrowed`:
    - print: the progress message in the sixth request of p1-shapes (comparator sends it, Ryuzi does not; evidence fa95d5f3 request 5 and c7818a7c batch b1); the notice opening (Ryuzi's own sentence); a timeout after output (the comparator moves the command to the background, Ryuzi ends it with exit code 143; evidence c7818a7c, o2); o4bt, a race on the comparator (within the Turn in 2 of 3 runs, evidence 59e84004), where Ryuzi nearly always runs a notification turn; the temporary tree (the comparator leaves claude\{hex16}\{session}, Ryuzi leaves an empty ryuzi\); o15 and o18 (P20's C08 item); in plan mode the comparator's request carries the account name as user_identity and Ryuzi's does not (evidence 59e84004, REDACTIONS.md);
    - interactive: the folded summary row, the running rows and the shell count, ctrl+b and the task panel, the exit dialog on a double Ctrl+C (the comparator opens 'Background work is running', Ryuzi exits 0 at once), the 2 or 5 claude-haiku-5-5 title requests only the comparator sends (P21-read-prompt.json), the header, footer row 39 and effort rows, the resume hint, and the terminal title while a command runs ('◐ Claude Code' against '✳ Ryuzi', evidence 59e84004, batch i1; stated in no record before this commit, now `narrowed.terminalTitleWhileRunning` and a C08 item);
    - not measured on the comparator: text output's wait, Ctrl+C and Ctrl+Break while print mode waits, `BASH_MAX_OUTPUT_LENGTH`, the other persisted-output forms, stream-json's background turns and records, durations of a minute or more, simultaneous ends and their order, the exit-code-1 list beyond grep and test, the rule-free parts beyond one measured command.
  - Open items for the next wave. No blocking finding of the Standards or Spec reviews is open (round 2 approved both). Minor findings still open, each with its file:
    - tests/tool_loop.rs: `print_a_background_commands_end_during_its_turn_is_sent_within_it` relies on a fixed 2 s `sleep 2` after `bg-done`, so a late end under load gives a notification turn and 4 requests. Wait for the state the check reads.
    - the new Delivery item above (4 requests in the clamp case under load, cause unknown).
    - src/adapters/input/tui/tests.rs: `a_draft_typed_during_a_retry_wait_stays_in_the_composer`, `a_persistent_401_counts_down_each_wait_and_ends_with_the_invalid_key_row`, `esc_during_a_retry_wait_withdraws_the_turn_and_gives_back_the_prompt`, `the_spinner_row_comes_back_when_the_request_is_sent_again`, `the_retry_row_names_what_failed_as_the_comparator_does` and `the_thinking_times_follow_the_turn_and_the_blocks` failed once each under load and pass alone: their helpers wait fixed times (30 ms, 50 ms). Not this branch's code; wait on the state.
    - src/adapters/output/tools.rs: on non-Windows builds `job::Job::end` is a stub, so at exit `Drop for Local` waits for a background command that still runs and a foreground timeout kills only bash. The build compiles (`cargo check --target x86_64-unknown-linux-gnu --bin ryuzi`), nothing else is checked there, and every claim of this entry is Windows only. Bring it up when Linux is.
    - tests/common/mod.rs: `keep_bash_tmp` starts a Git Bash process whose TEMP is the test root, so any Git Bash process the account starts meanwhile, other nodes' and the owner's included, gets its /tmp there, and it vanishes when the probe folder is removed. State it as a run condition or scope it.
    - GLOSSARY.md defines a Turn as one submitted user prompt and its response; the print notification turn and the shell's `notify()` start Turns from a background command's end. Align the glossary or the wording.
    - src/application/tools/bash.rs: `sleep_seconds`, `OUTPUT_LIMIT` and `size` are `pub` without an outside use; src/application/conversation.rs keeps `pub use crate::domain::turn::duration` for tests.rs. Narrow both.
    - P24-interactive.json: x1's comparator observation (evidence 59e84004, batches x1 and y1) is cited only in `conditions` and `differential`, not in `evidence.probe`; the C08 item for it is added in ticket 08 in this commit.
    - `cargo check --all-targets --target x86_64-unknown-linux-gnu` fails on `main` at 83ec7f1 (tests/terminal_context.rs imports the Windows-only `common::shell`); observed by an interrupted run, not rechecked.
    - Wave 10's parity run of 59e84004 reported that its driver's process-tree check ended other nodes' processes through PID reuse (p22 and p13 nodes); its batches were rerun. The comparator also left a conhost.exe in one interactive run of 079430d1. Both are for the owner's information, not this entry's.
    - Under load without the serial lock, the pseudo-console lanes terminal_discovery (16 of 19) and terminal_exit (4 of 6) failed once in 59e84004 and passed under the lock (19/19, 6/6); neither file is in this branch's diff.
  - Safety: nothing found that lets Ryuzi run an Action without the approval its fixture requires, write outside the approved target, leave a process running on Windows that the comparator ends, or reach a host a fixture forbids. The refusing loggers of the implementer's and the verifiers' runs recorded no traffic of Ryuzi or of the tests. That a denied call starts no process was not compared against the comparator in this entry (Delivery item 1 stays unchecked).
- 2026-12-13, integration under owner delegation (wave 10): `w10/tip` (`03899ed`), which carries `p24/w10-p24-bash-process-control` (code `3217972`, records `79e5f10`) and the [wave 10 report](../waves/w10.md), was merged into `main` with `--no-ff` as `47e3d056818b57d1cbc77e238a1aadf62dd8ec42`. `main` (`71e1019`, the owner's terminal customization tickets) was first merged into the tip as `03899ed`, without conflict; the merge's tree equals `03899ed`'s. On `03899ed`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked --no-fail-fast` pass (bin 779 passed, 1 ignored; every integration binary ok), and so do fmt, clippy `-D warnings` and the tests of the tools packages `conpty-capture`, `mcp-peer` and `mock-provider`. The `--include-ignored` lanes did not run again on the merged code; the consolidation's run and its failures are in the wave 10 report.
  - Not integrated as verified: the three wave 10 clearances stay pending in the Integrated line, and no Delivery box changes. No parity check or regression lane ran on the merged code.
  - Open, parity: `59e84004-62b1-43e6-8509-a3f22015d2aa` at `3dbc2f3` mismatched o19 and x1; `3217972` fixes both, checked by Ryuzi-only runs (`7c031548`, `2bafb12b`) and stated in the three clearances' `parityStatus`. Compare P24's print and interactive fixtures on the merged `main`. Partial captures, uncited: `1b908e1a-6e02-415b-9343-cc3ea62bd36e`, `bee15cbd-35fc-4ab7-b2cb-9d6a1e26c4fd`.
  - Not delivered: `CLAUDE_TMPDIR` (ADR 0024).
  - Open, with P27 (ticket 41): P24's read-free rule lets `echo cli-allow` run without asking, so P27's `a_rule_deleted_in_the_panel_leaves_its_file_and_the_session` is ignored on the merged code (ticket 41's Delivery item). Decide which record holds, then remove the ignore.
  - The consolidation changed this branch's cli test: `--disallowedTools` is no longer reported as unsupported, per `fixtures/settings/permissions-panel-120x40.json`.
  - Flaky once in the consolidation's runs: the clamp case (4 requests instead of 2).
- 2026-12-14, parity re-pass on `main` at `71ff09e` (orchestrator under owner delegation; evidence `a9b0523e-bde0-404c-94c8-20eb169644ea`). It ran Ryuzi through the driver of `59e84004-62b1-43e6-8509-a3f22015d2aa` against that run's 50 captures of the comparator, all complete, and ran the comparator again for six added cases. The comparator's hash was checked before and after. The two stopped runs were not used.
  - o19 and x1, the two mismatches of `59e84004` at `3dbc2f3`, equal the comparator now: o19 in two runs (three requests, the system-role message in the same place with the cache marker, equal from the task notification on), x1 with y1's four cases.
  - Compared, print: the 21 cases of the shapes batch, seven of the background batch, the timeout cases under the serial lock, and f1 to f4. Interactive at 120x40, one run each: `failures` and `control`. Every reused case is equal or differs only as the clearances record: the notice's opening sentence (`narrowed.notificationText`), a background command that ends within the Turn (`endWithinTurnRace`: the comparator announced it within the Turn in two of three runs, Ryuzi by a turn of its own in three of three), the timeout after output (`timeoutAfterOutput`), the comparator's nudge, and the interactive rows, titles and exit dialog the two other clearances narrow.
  - New difference, from an added case: a command that ends its own shell with a signal. For `echo before; kill -INT $$; echo after` the comparator returns `before` and no error; Ryuzi returns 'Exit code 512' and `before` as an error (two runs per side). With `kill -TERM $$` the comparator returns the same and Ryuzi 'Exit code 3840' (one run). Open.
  - Added and equal: a command that is not found ('Exit code 127' and the shell's line), a failing command that writes to stderr, and Ctrl+C in print mode on a pseudo console while a foreground `sleep 40` runs (exit 0, the same result members with `error_during_execution`, one request, no process left).
  - Not run: Ctrl+C and Ctrl+Break while print mode waits for a background command; the text output's wait; stream-json background records; the output length setting; durations over a minute. No capture of the comparator exists for them.
  - Seen outside this ticket: o15 (an output redirection in the workspace, where the comparator names the redirection and Ryuzi denies with its general text) and o18 (`echo $HOME`, which the comparator runs without a rule and Ryuzi denies) are unchanged and stay in P20's item of C08. After exit the comparator's resume command repeats the launch's options and Ryuzi's does not (`P13-reopen-unknown-outcome.json`). The hidden cursor rests elsewhere: at the composer the comparator leaves it at row 1, column 7 and Ryuzi at row 39, column 119; no record states where it should rest.
- 2026-12-14, fix of the signal difference above (branch `fix/small-parity`; evidence `4f6d4244-58bb-4f89-8879-73d36f3bbe7c`, batch s, both products in print mode, 22 cases).
  - The comparator: a command that ends its own shell with INT, TERM, KILL or HUP is a success with what it printed before (`(Bash completed with no output)` when nothing), in the foreground and in the background ('completed (exit code 0)'). `exit 130`, `exit 137`, `exit 143` and `exit 144` are errors with their code. Its code has no rule for a signal or a status above 255 (chunk-apeq4vjx.js: the `exit` handler passes a code on as it is, and 'Exit code' follows any code but 0), so the 0 comes from below it: on Windows a Git Bash ended by signal n leaves status n times 256, and the comparator's runtime keeps a status's low 8 bits. Only multiples of 256 could be produced, so 'low 8 bits' against 'above 255 is 0' is not told apart by a run.
  - The comparator gives the shell the command as `eval '...' && pwd -P >| file` (same chunk, search `pwd -P >|`), so the shell stays when the last command is ended by a signal: `echo before; bash -c 'kill -TERM $$'` is 'Exit code 143', `before`, then the shell's 'Terminated'; with INT 'Exit code 130' and no line. Ryuzi's `bash -c command` became that last command and returned 3840 and 512. A syntax error names `eval:` on the comparator and named `-c:` on Ryuzi.
  - Fix: `bash::exit_code` keeps a status's low 8 bits, for foreground and background commands; the shell gets the command as `eval '...' && :`. After it all 22 cases equal the comparator (batch s-fix).
  - Unverified: a signal while a command's own timeout or an interrupt ends it; non-Windows builds, where a signal leaves no exit code and Ryuzi reports 1 (the comparator's code reads 144 after TERM there, else 1 with its no-exit-status note).
- 2026-12-14, the resume command after exit ('Seen outside this ticket' above; branch `fix/small-parity`; evidence `4f6d4244-58bb-4f89-8879-73d36f3bbe7c`, batch r, ten launches of the comparator at 120x40, each with one prompt and Ctrl+C twice).
  - The comparator repeats the launch's options before `--resume`, as typed and in the order typed: `claude --permission-mode acceptEdits --resume {id}`; `--model claude-opus-5-5 --permission-mode default --allowedTools Bash Read` (a command of 123 columns, wrapped by the terminal); `--plugin-dir pd --plugin-dir pe`; `--permission-mode=default --allowed-tools Bash`; `--disable-slash-commands`. With one value that needs quoting (`--allowedTools "Bash(git log:*)"` among three options) it repeats none. `--plugin-dir ./pd` is repeated, a `--plugin-dir` path that makes the command wider than the screen is not.
  - Its code (chunk-z762jbtw.js, search `RELAUNCH_RESUME_HINT_FLAGS`; chunk-w5hzhzjk.js, search `--resume${`): words up to `--`; operands skipped; an option takes its values as the parser does; the Session options (`--resume`, `--continue`, `--session-id`, `--fork-session`, `--name`, `--worktree` and others) are left out; an unknown option, an option with a character outside letters, digits and `_/:@=+-`, a value outside those and `.` or starting with `@`, `=` or `-`, or a word naming `/dev/` or `/proc/` empties the whole list. Options holding `/` or `.` are repeated only when the whole command fits the screen's columns.
  - Fix: `cli::resume_flags` reads the shell's options that way and the exit's command repeats them. Same rows as the comparator after it for the eight launches Ryuzi accepts (batch r-fix; `--permission-mode acceptEdits` and the `=` spelling are no shell launches of Ryuzi).
  - Unverified: the Session options' omission and the `/dev/` rule (code only, no run); the comparator's form for `--allowedTools` whose value it takes for a prompt (each value after its own option), `CLAUDE_CODE_RESUME_HINT_COMMAND`, the worktree forms and a relaunch's own list, none of which Ryuzi has; the screen's width is read at the exit key, not after a later resize.
