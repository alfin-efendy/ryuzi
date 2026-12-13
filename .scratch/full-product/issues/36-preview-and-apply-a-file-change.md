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

Blocked by: [Milestone entry](../../../plans/README.md); [P21: Read or search permitted files](35-read-or-search-permitted-files.md); [P13: Recover a Session without repeating an Action](27-recover-a-session-without-repeating-an-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). P21 and P13 are integrated at 0337d40c77f0315127c6b93f08745a56d4a18186, on `main` at 83ec7f1, which this cycle builds on. Wave 10's clearances cover only the entries their files name, each with its narrowed and unverified parts: [P22.json](../clearances/P22.json) (the remaining Edit and Write cases in print mode), [P22-interactive-previews.json](../clearances/P22-interactive-previews.json) (the interactive Edit and Write prompts, their previews and the rows after Yes and No), [P22-edit-failures.json](../clearances/P22-edit-failures.json) (the Edit failures and previews of write-over-and-edit-failures, with its Write over an unread file since fix round 2) and [P22-stale-and-unknown.json](../clearances/P22-stale-and-unknown.json) (Delivery box 1: a stale preview, a denial and an unknown outcome). Every other P22 entry stays blocked on its own clearance.

## Delivery

- [ ] Per edit/write operation, compare proposed target/diff and final disk bytes. A denial, a deny rule's refusal included, leaves the file untouched. A stale preview leaves it untouched, except where the comparator makes the change on the changed file:
  - an Edit whose old_string is there once is made again on it (measured, evidence `ff0687ae-07e4-4d0a-95fc-ca48abef8fc2`);
  - a Write of a file the Session never read writes its content over what the file holds now, also over a file made while its Create prompt was open, where the Session may read that file without asking (measured, evidence `d9f504d6-edd5-4b44-b7e2-e21ae4159e55` and `8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc`, case stale-write-new).

  An unknown outcome is not replayed. (Restated on 2026-12-13 from "A stale preview or denial leaves the file untouched; an unknown outcome is not replayed.", which the measurements refine; the Write exception added in fix round 2.)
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
- 2026-12-13, wave 10 fix round 2 (workflow under owner delegation), on p22/w10-p22-edit-write-remainder.
  - Independent checks so far:
    - the parity check, evidence `d9f504d6-edd5-4b44-b7e2-e21ae4159e55`, checked `602ca8a`;
    - the spec review checked `5fa430a`;
    - `0a1d16e` has had no independent parity check: evidence `1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4` was the implementer's own run, on the uncommitted tree that became `0a1d16e`;
    - nor have this round's commits: `8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc` below is the implementer's own run.
  - The spec review of `5fa430a` asked for changes.
    - Blocking: the records of a file made during a Create prompt (stale-write-new) were wrong. P22-stale-and-unknown.json stated the Write's stale rule generally. Its `unverified.fileNew` said no file change is made in either program, which is false, and blamed P20's guard alone. Delivery box 1 named only the Edit's exception, and ticket 34's routed item would have misled P20.
    - Minor:
      - screen comparisons at 120x40 labelled S4, not S2, and the reopened rows called outside S3 and S4;
      - strings from static reading only;
      - "in every mode" claims beyond what was measured, the no-change order among them, which check()'s doc comment called measured;
      - no independent check of `0a1d16e`.
  - Code. This round makes the Write write as measured instead of restating the records around P20's guard.
    - `a26ce73`:
      - A Write is judged against the Session's read of its file, not its proposal. Over a file made while its Create prompt was open, an unread Write writes its content and reports the update.
      - The read-first refusal of a Write and of an Edit follows the comparator's rule, by static reading of `chunk-apeq4vjx.js`. The refusal comes at the check and again at the run, before the permission decision, and only where the Session may not read the file without asking: outside the working directories in the default mode and acceptEdits, and under a Read ask rule. P20's run-time guard is gone, so the Write over unread.txt in write-over-and-edit-failures-print runs in acceptEdits.
      - check()'s doc comment now separates what was measured from the static reading.
      - Tests first:
        - the shell test's new stale-write-new case and three print tests failed before the change: the fixture's acceptEdits run with all eight calls, bypassPermissions with the unread Write, and add-dir-120x40-and-print's print-accept-edits-not-added;
        - two unit tests were added.
    - `dc8a72a`: an Edit refused for a file the Session never read draws 'File must be read first', as the differential measured. A shell test failed before the change.
    - `b51c2ba`: a shell test pins Yes on an unread Write's Overwrite prompt. Doc comments cite the differential.
  - Differential, evidence `8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc`, Ryuzi built from clean trees: `a26ce73` for every case, and `dc8a72a` for refusal-rows runs 3-4. Conditions:
    - the comparator's sha256 checked before the first run, before the second refusal-rows batch and after the last
    - two runs per side, three for stale-write-new
    - a refusing logger on the node's assigned port, which logged no connection
    - the git egress guard, with no stub line
    - no credential added or removed, and no non-loopback connection
    - every process ended; the probe folder removed
  - Results:
    - Print:
      - failures-bypassPermissions with all seven calls; outside-default, outside-acceptEdits and outside-bypassPermissions, an unread Edit then Write of a file outside; askrule-acceptEdits, an unread Write then Edit under 'Read(ask/**)'.
      - Every tool_result, the result object, the exit status, stderr and the files matched.
      - The comparator refuses the unread calls with the read-first text except in bypassPermissions, where they run.
    - Interactive, 120x40:
      - stale-write-new, unread-overwrite and refusal-rows.
      - Every tool_result and file matched, and every row but the blinking dot, the turn summary and the narrowed effort notice. At `a26ce73` there was one exception, 'File must be read first', which `dc8a72a` fixed and runs 3-4 matched.
    - The turn summary after a prompt, untimed, ranged 0-1 s on the comparator and 3-9 s on Ryuzi. This is already open in ticket 34.
  - Records, in this commit:
    - [P22-stale-and-unknown.json](../clearances/P22-stale-and-unknown.json):
      - the Write's stale rule restated;
      - stale-write-new moved to `outsideFixture.fileNew` as matched;
      - a file made outside during the prompt is unverified (static reading);
      - the seams are now S2, S3 and S4, with the reopened rows S2, measured and not claimed.
    - [P22-interactive-previews.json](../clearances/P22-interactive-previews.json):
      - seam S2;
      - the unread Overwrite and the three refusal rows measured;
      - unverified: the static rows that remain, and the rows of a deny rule's refusal.
    - [P22-edit-failures.json](../clearances/P22-edit-failures.json):
      - seam S2;
      - the unread Write is included, and `narrowed.unreadWrite` is removed.
    - [P22.json](../clearances/P22.json):
      - condition (4), the read-first rule;
      - modes stated as measured;
      - unverified: plan mode and dontAsk, the no-change order, the interactive deny rows, .ipynb and the comparator's server-side model list;
      - `outsideFixture.unreadRefused`.
    - Delivery box 1 restated, above, with the Write's exception.
  - Routed:
    - [P20](34-approve-or-deny-a-particular-action.md), Delivery: the unread-Write item restated as a correction of P20.json's `writeOverExisting`, which still says Ryuzi refuses that Write. P22 does not edit P20's clearance.
    - [C08](08-characterize-action-authorization.md), Measurement: the unread Write and Edit as a fixture, the modes and rules left unmeasured, and the stale-write-new and bypassPermissions items updated.
  - Outside this branch: the main checkout holds an untracked, empty src/domain/patch.rs and uncommitted edits to src/adapters/input/tui/conversation.rs and src/application/tools.rs. None of this was written by this node, and none of it is touched here; the Integrate phase must resolve them before it merges this branch.
  - Checks at `b51c2ba`, with `RYUZI_TEST_ROOT`, `TEMP` and `TMP` under the probe folder: `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` are clean; `cargo test --locked` passes (679 passed, 111 ignored, 0 failed; 520 in the binary and 30 in tool_loop). The ignored terminal lanes were not run.
    - One earlier full run, at `a26ce73`'s tree, had five Bash-running tests of tool_loop fail with Git Bash's 'could not find /tmp' warning. Its tool_loop binary passed alone right after.
- 2026-12-13, wave 10 fix round 3 (workflow under owner delegation), on p22/w10-p22-edit-write-remainder.
  - Independent checks so far: the spec review of `bcbc4a8` approved it with minor findings; the standards review of `bcbc4a8` asked for changes. Neither ran the comparator, so neither has an evidence ID. `2e947d6` has had no independent check: evidence `a703ae8a-1015-41a4-8a0f-2d7f964fc76e` below is the implementer's own run.
  - The standards review's findings:
    - Blocking: a file prompt taller than the screen hid its question, choices and hint. The panel was placed at row 0 and its rows below the screen dropped. On `main` the prompt had no preview, so this was new on the branch, for any Write of more than about 28 lines at 120x40 and any long diff.
    - Minor:
      - by static reading of `chunk-bf09em2v.js`, the comparator's rows for a written file stop at ten lines, then '… +N lines', where Ryuzi drew every line;
      - an unreachable `Applying::Unreadable` arm in the Write branch of `Actions::run`;
      - a file change's diff worked out up to three times on the UI thread;
      - `a_reopened_edit_with_its_outcome_unknown_is_not_applied_again` passes without P22's code: it guards P13's journal and is not evidence of P22's work.
  - The comparator, measured first (evidence `a703ae8a-1015-41a4-8a0f-2d7f964fc76e`, cases long-yes and long-no, 120x40, default mode, two runs). Static reading of `chunk-7efwbsvy.js` explains the result:
    - A prompt taller than the screen shows its end: the preview's last rows, the dashed rule, a blank row, the question, the choices, ' ↑ {n} more lines' in place of the blank row above the hint, and ' Esc to cancel'. n counts the prompt's rows above the screen without the blank row above its rule: 33 for a 60-line Create, 59 for a 40-line Edit, 93 for a 60-line Overwrite.
    - A new file written or rejected draws its first ten lines and '     … +50 lines'. An Edit or an Overwrite, either way, draws every row of its hunks.
  - Code, `2e947d6`:
    - A panel taller than the screen shows its end and the count (`fitted` in view.rs). Its cursor moves with it.
    - A Write's rows after Yes on a new file, and after a rejection, are its first ten lines and '… +{n} lines'.
    - The call keeps the prompt's hunks, and its rows after the answer reuse them.
    - `Applying::Unreadable` is gone: `change_for` gives the read error itself, so neither branch has an unreachable arm.
    - Tests first: `a_long_prompt_shows_its_end_and_yes_draws_the_comparators_rows` and `a_rejected_long_write_draws_its_first_ten_lines_and_an_edit_every_row` failed on the code before the change. The unit test `a_panel_taller_than_the_screen_shows_its_end_and_counts_the_rows_above` pins the count and the added row.
  - Differential, evidence `a703ae8a-1015-41a4-8a0f-2d7f964fc76e`, Ryuzi at `2e947d6` built from a clean tree. Conditions:
    - the comparator's sha256 checked before the first run and after the last
    - two runs per side
    - a refusing logger on the node's assigned port, which logged no connection
    - the git egress guard, with no stub line
    - no credential added or removed, and no non-loopback connection
    - every process ended; the probe folder removed
  - Results: every tool_result, every workspace file and every row of every snapshot matched, except the header's identity rows, the effort notice and mode footer, ' (shift+tab)', ' · Tab to amend' (all narrowed) and the turn summary's verb and duration (ticket 34).
  - Observed once, not compared (case long-explore): Ctrl+O while a file prompt is open shows the comparator's detailed transcript with '  dialog waiting · …' in the footer; Ryuzi ignores it.
  - Records, in this commit:
    - [P22-interactive-previews.json](../clearances/P22-interactive-previews.json):
      - the long prompt and the Write's ten lines are conditions now;
      - `unverified.longPreview` narrowed to what is unmeasured: wrapped lines, two hunks, other lengths, 80x24, a panel with no blank row, other prompts and Ctrl+O;
      - the three new tests named.
    - [P22-stale-and-unknown.json](../clearances/P22-stale-and-unknown.json): the reopened-Edit test moved out of `testName` into `regressionGuard`, as P13's guard.
    - [P22-edit-failures.json](../clearances/P22-edit-failures.json):
      - `unverified.createRows` restated;
      - src/application/tools.rs added to its tests, a nit of the spec review.
    - [P22.json](../clearances/P22.json): the spec review's other minor finding. Condition (4)'s Read allow rule, and its ask rule outside acceptEdits, are static reading, listed in `unverified.readRules`.
  - Routed: [C08](08-characterize-action-authorization.md), Measurement. The long-preview item is restated with what `a703ae8a-1015-41a4-8a0f-2d7f964fc76e` measured, to record as a fixture, and with what is still to measure, Ctrl+O during a prompt included.
  - For the Integrate phase:
    - `main` has moved to `5491bb9`. A read-only `git merge-tree` of this branch with it conflicts in src/adapters/input/tui/conversation.rs only, at two arms of the Turn's event match: `main` dropped the `Ok(…)` around each event, and this branch added the call's collapse and `Answered`'s content.
    - The spec review's scope overlap with P20's branch stands: keep P22's read-first rule.
  - Checks at `2e947d6`, with `RYUZI_TEST_ROOT`, `TEMP` and `TMP` under the probe folder: `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` are clean; `cargo test --locked` passes (682 passed, 111 ignored, 0 failed; 523 in the binary and 30 in tool_loop). The ignored terminal lanes were not run.
