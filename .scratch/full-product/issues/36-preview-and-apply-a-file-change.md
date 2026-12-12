# P22: Preview and apply a file change

ID: P22

Status: ready-for-agent

Milestone: M4

Families: F06, F08

Seams: S4

Requires gates: D0, M2

Predecessors: P21, P13

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P21: Read or search permitted files](35-read-or-search-permitted-files.md); [P13: Recover a Session without repeating an Action](27-recover-a-session-without-repeating-an-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). P21 and P13 are integrated at 0337d40c77f0315127c6b93f08745a56d4a18186, on `main` at 83ec7f1, which this cycle builds on. Wave 10's clearances cover only the entries their files name, each with its narrowed and unverified parts: [P22.json](../clearances/P22.json) (the remaining Edit and Write cases in print mode), [P22-interactive-previews.json](../clearances/P22-interactive-previews.json) (the interactive Edit and Write prompts, their previews and the rows after Yes and No), [P22-edit-failures.json](../clearances/P22-edit-failures.json) (the Edit failures and previews of write-over-and-edit-failures, without its Write over an unread file, which is P20's) and [P22-stale-and-unknown.json](../clearances/P22-stale-and-unknown.json) (Delivery box 1: a stale preview, a denial and an unknown outcome). Every other P22 entry stays blocked on its own clearance.

## Delivery

- [ ] Per edit/write operation, compare proposed target/diff and final disk bytes. A stale preview or denial leaves the file untouched; an unknown outcome is not replayed.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C06](06-characterize-session-lifecycle.md), [C08](08-characterize-action-authorization.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P21](35-read-or-search-permitted-files.md), [P13](27-recover-a-session-without-repeating-an-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-12, wave 10 (workflow under owner delegation), on p22/w10-p22-edit-write-remainder, built on `main` at 83ec7f1.
  - Eligibility: D0 is Approved. ADR 0029 rules out the M2 gate's Status. P21 and P13 are integrated at 0337d40c77f0315127c6b93f08745a56d4a18186. Each entry's contract is a C08 fixture on this base:
    - edit-write-remaining-print and edit-write-remaining-120x40
    - write-over-and-edit-failures-print and write-over-and-edit-failures-120x40
    - P13's killed-action-continue-120x40
  - Four clearances are recorded: [P22.json](../clearances/P22.json), [P22-interactive-previews.json](../clearances/P22-interactive-previews.json), [P22-edit-failures.json](../clearances/P22-edit-failures.json) and [P22-stale-and-unknown.json](../clearances/P22-stale-and-unknown.json). The Write over an unread file is P20's node this wave and is left out; Write's read-first guard is unchanged.
  - Tests first, in 42a65e2:
    - tests/tool_loop.rs's two new print tests failed, because Edit's input checks came after the permission check and an unread Edit failed with a read-first error.
    - Six of the seven new shell tests failed on the prompts' previews, titles and questions, the outside Write's choice, the Write and Update rows and the stale preview.
    - The reopened-Edit test passed already: P13's journal pins it.
  - Implementation, e76d852:
    - A Write or an Edit proposes its change at its check. Edit's input checks refuse it before the permission check, in every mode, and an unread Edit runs.
    - The prompt previews the change from the domain's line diff (src/domain/patch.rs).
    - A Write outside the working directories offers acceptEdits with its folder.
    - The transcript draws the Write and Update rows for what changed, what was rejected and what failed.
  - fca5329 applies a change whose file changed while its prompt was open as the comparator does. The differential measured this; it had been a static reading. A Write writes nothing. An Edit is made again on the changed file: with its old_string gone it writes nothing, and with it still there the edit is made.
    - This refines Delivery box 1. The comparator leaves the file untouched except where an Edit still applies; there it writes the edit into the changed file.
  - Differential, evidence `ff0687ae-07e4-4d0a-95fc-ca48abef8fc2`. Conditions:
    - the comparator's sha256 checked before and after
    - one run per side
    - a refusing logger on 127.0.0.1:19240, which only the driver's own liveness checks reached
    - the git egress guard, with no stub line
    - no credential added and no non-loopback connection
  - The print runs, at e76d852, were remaining-* and failures-* in the default mode, acceptEdits and bypassPermissions. Every tool_result, the result object and the files matched. The one difference is the comparator's nudge after five silent calls, which is narrowed.
  - The terminal runs at 120x40 were previews, failures and five stale cases, at fca5329's tree. Every tool_result, the files and every transcript row matched. The remaining differences:
    - the narrowed ' (shift+tab)', ' · Tab to amend' and mode footer
    - the blinking dot of an asking call
    - the turn summary's verb and duration: Ryuzi counts the time a prompt was open, and the comparator does not. This is outside P22 and is queued in C08.
  - Checks at fca5329, with `RYUZI_TEST_ROOT`, `TEMP` and `TMP` under the probe folder:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` are clean.
    - `cargo test --locked` passes, including the 509 tests of the binary.
    - One earlier full run at e76d852 had 7 Bash-running tests of tool_loop fail under the machine's load. Its tool_loop binary passed alone, and two later full runs passed.
    - The ignored terminal lanes were not run.
  - Measurement items raised in this record commit, all for C08:
    - stale previews as a fixture
    - bypassPermissions Edit and Write as a fixture case
    - an Edit outside the working directories
    - Yes on the outside Write's choice 2
    - long, wrapped and multi-hunk previews
    - the turn summary's duration after a prompt
  - Unverified, with reasons in the clearances:
    - an Edit outside the working directories
    - Yes on the outside grant
    - long previews, wrapped lines, several hunks and long new files
    - a reopened Session's rows for a change that ran
    - the Edit failures in acceptEdits interactively
    - several matches, a deleted file and a new file in a changed file
    - print mode's stale case
  - Narrowed: the nudge, file-history backups (P26), the diff's colours, ' (shift+tab)', ' · Tab to amend' and the mode footer.
