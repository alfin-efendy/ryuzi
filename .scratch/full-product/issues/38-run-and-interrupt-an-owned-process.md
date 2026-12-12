# P24: Run and interrupt an owned process

ID: P24

Status: ready-for-agent

Milestone: M4

Families: F08, F09

Seams: S1, S4

Requires gates: D0, M2

Predecessors: P20, P13

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P20: Approve or deny a particular Action](34-approve-or-deny-a-particular-action.md); [P13: Recover a Session without repeating an Action](27-recover-a-session-without-repeating-an-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). Wave 10 scope ([clearance](../clearances/P24.json)): the print fixture `bash-process-control-print.json`, the interactive `bash-process-control-120x40.json` and the cases of `bash-failures-print.json` and `bash-failures-120x40.json` that P20 leaves unclaimed. Narrowed as unverified there: the running rows' suffix and ctrl+b hint, ctrl+b and the task panel, the interactive notification turn and its rows, the exit dialog, the folded summary row, a timeout after output (the comparator moves the command to the background), `BASH_MAX_OUTPUT_LENGTH`, the other persisted-output forms, stream-json background turns, an interrupt while print mode waits, durations of a minute or more, simultaneous ends, and delivery item 2 (no fixture characterizes `CLAUDE_TMPDIR`).

## Delivery

- [ ] Start a harmless test child under the displayed scope; compare output, status and process cleanup on interrupt. Denial starts no process.
- [ ] The shell environment: whether Ryuzi offers a setting for the shell tool's own temporary directory, the comparator's `CLAUDE_TMPDIR` use, and if so its `RYUZI_` name, stated in this entry's clearance after the comparator's use is characterized ([ADR 0024](../../../docs/adr/0024-map-only-claude-code-tmpdir-to-ryuzi-tmpdir.md)).
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C08](08-characterize-action-authorization.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P20](34-approve-or-deny-a-particular-action.md), [P13](27-recover-a-session-without-repeating-an-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-12, wave 10 (workflow under owner delegation), on p24/w10-p24-bash-process-control, built on `main` at 0337d40 (P20 and P13 integrated):
  - Clearance recorded in [P24.json](../clearances/P24.json) for the scope in the Blocked-by line. Tests first in 27c5ae7: `print_bash_failures_return_the_measured_results` and `print_bash_process_control_returns_the_measured_results` (tests/tool_loop.rs) and `a_failed_shell_command_is_counted_in_its_collapsed_row` (src/adapters/input/tui/tests.rs), each failing before the change.
  - 6aa412b: the Bash tool takes `timeout` and `run_in_background`. Its timeouts follow `BASH_DEFAULT_TIMEOUT_MS` and `BASH_MAX_TIMEOUT_MS`, and a timeout ends the process tree with exit code 143. Standard output and standard error form one stream. Exit code 1 of a search or a comparison is a success. A failure is an error result in the error member order, cut as the comparator cuts it. Output over 30000 characters is saved under the Session's `tool-results` folder and previewed. A first `sleep` of 25 s or more is blocked unless it runs in the background. A background command runs in a job of its own. Print mode waits for it and prints its notification turn's result with `result_index` and `origin`. At exit, running background commands are ended and their task folders removed (ADR 0019). A part that only sleeps or echoes needs no rule. The shell's collapsed row counts a failed call (' · 1 failed').
  - 08d7be1: the test harness holds Git Bash's shared /tmp at the test root while the tests run. Git for Windows' runtime shares one mount table among the processes that run at once, with /tmp at the TEMP of whichever process came first. This wave's longer-lived commands let overlapping runs inherit a removed /tmp, and four tool_loop cases failed in one full run with 'bash.exe: warning: could not find /tmp, please create!' in their output. The mechanism was reproduced outside the tests and the fix checked there before the change.
  - Differential: evidence c7818a7c-6b52-4d85-a8b2-22bb28389765, checking 6aa412b against the pinned comparator, print mode.
    - Matched (requests, tool_result members and text, stdout JSON, exit status and saved files), with the four fixture cases of bash-failures-print, the five shape cases of bash-process-control-print and 18 observations:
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
    - Outside this entry's scope: the comparator sent a system-role progress nudge ('The user hasn't heard from you in a while. …') in p1-shapes' sixth request.
  - Three Measurement items raised for C08 in [ticket 08](08-characterize-action-authorization.md): the timeout after output, the failure text's cut and failed notification, and the progress nudge.