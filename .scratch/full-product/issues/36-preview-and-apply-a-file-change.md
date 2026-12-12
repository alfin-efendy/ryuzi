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

- [ ] Per edit/write operation, compare proposed target/diff and final disk bytes. A denial, a deny rule's refusal included, leaves the file untouched. A stale preview leaves it untouched, except where the comparator makes an Edit again on the changed file because its old_string is there once (measured, evidence `ff0687ae-07e4-4d0a-95fc-ca48abef8fc2`). An unknown outcome is not replayed. (Restated on 2026-12-13 from "A stale preview or denial leaves the file untouched; an unknown outcome is not replayed.", which the measurement refines.)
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
    - a refusing logger on the node's assigned port, which only the driver's own liveness checks reached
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
- 2026-12-13, wave 10 fix round (workflow under owner delegation), on p22/w10-p22-edit-write-remainder.
  - The checks of `602ca8a` that asked for changes:
    - the parity check, evidence `d9f504d6-edd5-4b44-b7e2-e21ae4159e55`: entries 1, 2 and 4 matched; entry 3's 120x40 half did not, at row 0 of the replace_all Edit's prompt (blank on the comparator, '  Read 1 file' on Ryuzi), in two runs and in `ff0687ae`'s own capture;
    - the standards review of `602ca8a`: Edit's file was read and its old_string checked before its deny rules (blocking); a missing file's Edit asked without a preview and failed with an I/O error; the hunks were worked out at every frame; every result's text was cloned for the transcript;
    - the spec review of `602ca8a`: the same deny-rule finding, with a Read deny rule (blocking); acceptEdits' choice 2 for an outside Write; the record of a file created during a Create prompt; untested conditions not stated as unverified; records to route.
  - Code, `0a1d16e`:
    - A Write's or an Edit's deny rules, and a Read deny rule over its file, refuse it after only the no-change check and before the file is read, listed among the denials, in every mode ('… cannot be edited.' and '… cannot be written.' for a Read rule).
    - An Edit of a missing file fails with the Read tool's text before the permission check, unless old_string is empty, which makes the file; an empty old_string over a file with text is refused; over a blank file it fills it.
    - An unread Edit whose file came to hold old_string twice while its prompt was open answers 'Found 2 matches …', as `d9f504d6`'s stale-edit-many measured.
    - In acceptEdits a Write outside the working directories offers its folder alone ('Yes, and always allow access to {folder} for this session', add-dir-120x40-and-print's writeOutsideAddedDir).
    - The prompt works its hunks out once as it opens, and only a refusal's result text reaches the transcript. An Edit of a missing file draws 'File not found' (static reading).
    - Tests: two print tests of the new cases and one of the two fixtures' calls in bypassPermissions in tests/tool_loop.rs, four unit tests in src/application/tools.rs, one in src/domain/permission.rs, and two shell tests.
  - Differential, evidence `1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4`, with Ryuzi built from the working tree that became `0a1d16e` (only comments and tests changed after the build). Conditions:
    - the comparator's sha256 checked before the first run and after the last
    - two runs per side of four print cases: deny-default, deny-bypass, create-default and create-acceptedits
    - a refusing logger on the node's assigned port, which only the driver's own liveness checks reached
    - the git egress guard, with no stub line
    - no credential added, no non-loopback connection and no process left
    - Every request's last tool_result, the result object with its permission_denials, the exit status, stderr and the files after exit matched. No 'Did you mean' was drawn for zz-missing.txt.
  - Records, in this commit:
    - [P22.json](../clearances/P22.json): the checks before the file is read, a missing file and an empty old_string; bypassPermissions pinned by a test; unverified: 'Did you mean', a file changed after its Read before the call, other deny rule forms.
    - [P22-edit-failures.json](../clearances/P22-edit-failures.json): row 0 of step 2 narrowed as P04's scrolled transcript top-row rule and listed unverified; its differential claim corrected (`ff0687ae` compared the screens from the prompt down only).
    - [P22-stale-and-unknown.json](../clearances/P22-stale-and-unknown.json): a file created during a Create prompt corrected to what Ryuzi does (the read-first error, P20's guard) and what the comparator does (it writes); stale-edit-many measured; the reopened rows' difference recorded.
    - [P22-interactive-previews.json](../clearances/P22-interactive-previews.json): acceptEdits' choice 2; 'File not found' and 'Couldn't write file' by static reading; plain Yes, an empty old_string's prompt and row 0 unverified; P20-interactive-prompts.json's `narrowed.ownLayouts` superseded for a Write or an Edit.
    - Delivery box 1 restated, above.
  - Routed, each as an open item with its evidence:
    - [P04](19-discover-and-dismiss-a-command-or-mention.md), Delivery: row 0 of a scrolled transcript above a prompt.
    - [P20](34-approve-or-deny-a-particular-action.md), Delivery: the completion row's duration after a prompt (moved from C08), a Write over an unread file or one created during its Create prompt, and `narrowed.ownLayouts`.
    - [C05](05-characterize-turn-streaming-and-interruption.md), Measurement: the nudge after five silent calls.
    - [C08](08-characterize-action-authorization.md), Measurement: the checks before a file is read, a file changed after its Read, stale-edit-many and stale-write-new, Yes on the folder grant and plain Yes.
  - Outside this branch: the main checkout holds an untracked, empty src/domain/patch.rs (seen by both reviews). It is not touched here; the Integrate phase must remove it before it merges this branch.
  - Checks at `0a1d16e`, with `RYUZI_TEST_ROOT`, `TEMP` and `TMP` under the probe folder: `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` are clean; `cargo test --locked` passes (674 passed, 111 ignored, 0 failed; 516 in the binary and 29 in tool_loop). The ignored terminal lanes were not run.
