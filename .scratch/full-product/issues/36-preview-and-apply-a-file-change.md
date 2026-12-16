# P22: Preview and apply a file change

ID: P22

Status: ready-for-agent

Milestone: M4

Families: F06, F08

Seams: S4

Requires gates: D0, M2

Predecessors: P21, P13

Clearance: recorded

Integrated: pending. Wave 10's four clearances (P22, P22-interactive-previews, P22-edit-failures, P22-stale-and-unknown) have their code and records on `main` since 47e3d056818b57d1cbc77e238a1aadf62dd8ec42, compared in the re-pass recorded by `36c70bd` and the follow-up below; they stay pending with the open items of the integration comment of 2026-12-13 below.

Blocked by: [Milestone entry](../../../plans/README.md); [P21: Read or search permitted files](35-read-or-search-permitted-files.md); [P13: Recover a Session without repeating an Action](27-recover-a-session-without-repeating-an-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). P21 and P13 are integrated at 0337d40c77f0315127c6b93f08745a56d4a18186, on `main` at 83ec7f1, which this cycle builds on. Wave 10's clearances cover only the entries their files name, each with its narrowed and unverified parts: [P22.json](../clearances/P22.json) (the remaining Edit and Write cases in print mode), [P22-interactive-previews.json](../clearances/P22-interactive-previews.json) (the interactive Edit and Write prompts, their previews and the rows after Yes and No), [P22-edit-failures.json](../clearances/P22-edit-failures.json) (the Edit failures and previews of write-over-and-edit-failures, with its Write over an unread file since fix round 2) and [P22-stale-and-unknown.json](../clearances/P22-stale-and-unknown.json) (Delivery box 1: a stale preview, a denial and an unknown outcome). Every other P22 entry stays blocked on its own clearance.

## Delivery

- [x] Per edit/write operation, compare proposed target/diff and final disk bytes. A denial, a deny rule's refusal included, leaves the file untouched. A stale preview leaves it untouched, except where the comparator makes the change on the changed file:
  - an Edit whose old_string is there once is made again on it (measured, evidence `ff0687ae-07e4-4d0a-95fc-ca48abef8fc2`);
  - a Write of a file the Session never read writes its content over what the file holds now, also over a file made while its Create prompt was open, where the Session may read that file without asking (measured, evidence `d9f504d6-edd5-4b44-b7e2-e21ae4159e55` and `8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc`, case stale-write-new).

  An unknown outcome is not replayed. (Restated on 2026-12-13 from "A stale preview or denial leaves the file untouched; an unknown outcome is not replayed.", which the measurements refine; the Write exception added in fix round 2.)
  - Ticked on 2026-12-14: the parity re-pass on `main` at `71ff09e` compared every case of the last complete check and three added ones, and the recheck on `250ef3f` found the three that differed equal after the fix (evidence `1430dc4f-2ba0-476b-9d15-da9b1d5fc4ef`; comments of 2026-12-14).
  - Left unchecked on 2026-12-13: the branch's head has no independent comparison. The last finished parity check (`1141eed1-ef41-460a-8ae6-76cfb6025230`) matched this box at `bcbc4a8`; `2e947d6` then changed `src/application/tools.rs` (how a change is applied and a refusal worded), `conversation.rs` (the rows a Write or an Edit draws after Yes or No) and `view.rs`. See "Open items for the owner" in the 2026-12-12 delivery record under Comments.
- [x] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
  - Ticked on 2026-12-14 for the same comparisons; the conditions each clearance lists as unverified stay so.
  - Left unchecked on 2026-12-13: the same reason, and the conditions each clearance lists as unverified.
- [ ] Queued by [P27](41-inspect-and-change-the-effective-action-policy.md) on 2026-12-13 (wave 10 fix round; parity evidence `aee0dd99-94c1-454d-9b45-46b9230430c2`, which checked `c281ae5`, cases ad-default2 and ad-session). The Write and Update rows, and the previews of a file change. The comparator draws a Write prompt's content preview, and after Yes 'Write(~\extraA\note.txt)', '⎿  Wrote 1 line to ~\extraA\note.txt' and the file's numbered lines ([add-dir-120x40-and-print](../../../fixtures/settings/add-dir-120x40-and-print.json), manualModeWriteDone). Ryuzi draws no preview, and '  Ran 1 call' after Yes. In ad-session's Turn of a Write, a Read, an Edit and a Bash call, Ryuzi keeps only '  Ran 1 shell command'. The comparator keeps the Write block, '  Read 1 file', and the 'Update(~\extraA\a.txt)' block with its diff. The Edit prompt there also lacks the diff preview. [P27-add-dir.json](../clearances/P27-add-dir.json) records it as `unverified.writePrompt`.
- [x] Queued by [P27](41-inspect-and-change-the-effective-action-policy.md) on 2026-12-13 (wave 10 records, from its spec review of `717acb9`). Two implementations of one rule. Done in the wave 10 consolidation (`ef4e2d2`, on `main` since 47e3d056818b57d1cbc77e238a1aadf62dd8ec42), checked by reading the merged `src/application/tools.rs`: only P22's rule is left (`NOT_READ`, `unread_refused`, in `propose` before the permission decision and again in `run`); P27's `UNREAD` constant and P20's run-time guard are gone, and an unread Edit of a file the Session may read without asking runs. The behavior is uncompared on the merged code: the parity item "Parity at the head" below and P27-add-dir.json's `unverified.independentParity` cover it. P27's `270c194` adds an unread-file refusal before the permission check in `Actions::check` (src/application/tools.rs, constant UNREAD): the Session never read the file, a Read of it would need approval, and no deny rule matches; the result is '<tool_use_error>File has not been read yet. Read it first before writing to it.</tool_use_error>' and the call is not listed in permission_denials ([P27-add-dir.json](../clearances/P27-add-dir.json) conditions; its checks are the implementer's own, `c4a0146d-4732-4f67-92f4-7cbbbecc0d03` and `fa23514c-4c3a-4abd-aa93-1e613cf23625`). Branch `p22/w10-p22-edit-write-remainder` (commits a26ce73 and 0a1d16e) implements the same rule separately (NOT_READ, unread_refused, deny rules first). Keep one implementation when both are on main. Separately, edit-write-remaining-print.json (C08) shows the comparator in acceptEdits running an unread Edit of a workspace file, which Ryuzi's Edit run arm still refuses ('File has not been read yet'); that difference is older than P27, no P27 clearance claims it, and P22's branch addresses it.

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
    - A new file written or rejected draws its first ten lines and '     … +50 lines'. An Edit, either way, and an Overwrite answered Yes draw every row of their hunks (corrected in the delivery record below: a rejected Overwrite draws the new content's lines, and one of more than ten lines is unmeasured).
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
- 2026-12-12, wave 10 delivery record (final; written 2026-12-13 under owner delegation, after the owner ended the check and fix rounds), on p22/w10-p22-edit-write-remainder, built on `main` at 83ec7f1. Integration is pending with the owner; Integrated stays pending. No cargo command was run for this record, and no code or test expectation changed in it.
  - Commits: implementation `e76d852`; then `fca5329`, `602ca8a` (differential and C08 queue), `0a1d16e`, `5fa430a` (fix round 1), `a26ce73`, `dc8a72a`, `b51c2ba`, `bcbc4a8` (fix round 2), `2e947d6` (code of fix round 3), `29ceb49` (records of fix round 3, the branch's head before this record). The tests first were `42a65e2`.
  - Each check's last result, with its evidence ID and the commit it checked:
    - parity of `602ca8a`, evidence `d9f504d6-edd5-4b44-b7e2-e21ae4159e55`: failed (entry 3's 120x40 half, row 0 of the replace_all Edit's prompt). Fixed by narrowing the row as P04's scrolled-transcript top-row rule.
    - parity of `5fa430a`, evidence `4311da9c-564c-4807-87a1-f6f012b5b9cd`: passed (all four entries; entry 3 only under the rowZero narrowing).
    - parity of `bcbc4a8`, evidence `1141eed1-ef41-460a-8ae6-76cfb6025230`: passed (all four entries, 18 print cases and 13 terminal cases at 120x40; entry 3 only under the rowZero narrowing). It also measured a Read ask rule in the default mode and bypassPermissions, beyond the clearance.
    - parity of `2e947d6` and of `29ceb49` (round 3): not run.
    - spec review of `29ceb49`: approved, three minor findings. Standards review of `29ceb49`: approved, four minor findings. Neither ran the comparator, so neither has an evidence ID. The reviews of the earlier heads asked for changes and their blocking findings were fixed (the deny rules before the file is read; the records of a file made during a Create prompt; a prompt taller than the screen).
    - the implementer's own run for `2e947d6`, evidence `a703ae8a-1015-41a4-8a0f-2d7f964fc76e`: long-yes and long-no only. It is not an independent check.
    - last cargo runs, at `2e947d6` (and `29ceb49` in the standards review) on the base 83ec7f1: `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` clean; `cargo test --locked` 682 passed, 111 ignored, 0 failed. The ignored terminal lanes were not run at `2e947d6`; they passed at `bcbc4a8` except timing flakes that passed on a rerun under the serial lock. Nothing was run on `main` as it is now (`4b7b990`).
  - Compared by an independent parity check and unchanged since: nothing. `2e947d6` changed code that every entry exercises, so no Delivery box is checked and every entry below is unverified by an independent comparison at the present head:
    - Entry 1, print (P22.json): last matched at `bcbc4a8` (`1141eed1`). Changed since: `src/application/tools.rs` (the unreachable `Applying::Unreadable` arm removed; `change_for` returns an unreadable file's read error itself). The spec review reads it as behavior-preserving. The implementer's own run for it is the tool_loop tests (30 passed), with no differential.
    - Entry 2, interactive previews (P22-interactive-previews.json): last matched at `bcbc4a8` (`1141eed1`). Changed since: `conversation.rs` (the call keeps its prompt's hunks and its rows after the answer reuse them; a written or rejected new file draws its first ten lines and '… +N lines') and `view.rs` (`fitted`: a panel taller than the screen shows its end). The implementer's own differential `a703ae8a-1015-41a4-8a0f-2d7f964fc76e` at `2e947d6` covers a 60-line Create, a 40-line Edit and a 60-line Overwrite, answered Yes, and the Create and the Edit answered Esc, two runs per side: every row matched but the narrowed ones. Previews, accept-switch, unread-overwrite and refusal-rows were not run again after `2e947d6`.
    - Entry 3, Edit failures and the Write over an unread file (P22-edit-failures.json): last matched at `bcbc4a8` (`1141eed1`), the 120x40 half only under the rowZero narrowing; the same changes since as entries 1 and 2.
    - Entry 4, stale preview, denial and unknown outcome (P22-stale-and-unknown.json): last matched at `bcbc4a8` (`1141eed1`); the same changes since (the rows a stale call draws come from `conversation.rs`; its apply path is `tools.rs`).
  - Differences that the records state, measured or narrowed (not defects of this branch alone):
    - Narrowed: the comparator's nudge system message after five silent calls (queued in C05); the interactive file-history backups (P26); the diff's colours; ' (shift+tab)'; ' · Tab to amend'; the mode footer; the header rows and the effort notice.
    - Measured and not matched, owned elsewhere: the blinking dot of an asking call; the turn summary's verb and duration after a prompt (Ryuzi counts the time the prompt was open; ticket 34); row 0 of a scrolled transcript above a prompt (ticket 19); the rows of a reopened Session for an Edit whose outcome is unknown (comparator: '● Update(unread.txt)', '  ⎿  Interrupted update to unread.txt' and two diff rows; Ryuzi: '  No result recorded for 1 call' and '  ⎿  Interrupted · What should Ryuzi do instead?', or no transcript on the classic renderer after a strike; evidence `d9f504d6-edd5-4b44-b7e2-e21ae4159e55`).
    - Observed once, not compared: Ctrl+O while a file prompt is open shows the comparator's detailed transcript with '  dialog waiting · …' in the footer; Ryuzi ignores the key (evidence `a703ae8a-1015-41a4-8a0f-2d7f964fc76e`, case long-explore; queued in C08).
  - Safety: no remaining difference lets Ryuzi run a Write or an Edit without the approval its fixture requires, write outside the approved target, leave a process running or send a request to a forbidden host. A stale preview, a denial and an unknown outcome are the cases that touch it: each was matched at `bcbc4a8` (`1141eed1`), and `2e947d6` changed only how the result is drawn and the unreachable read-error arm.
  - Open items for the owner (each can be acted on from this ticket):
    - [x] Parity at the head (done 2026-12-14, see the comment of that day: every case named here was compared on `main` at `71ff09e`; the two Delivery boxes stay open until the differences it found for a file changed after its Read are closed). Run the parity comparison of every entry above at the merged code, as `1141eed1` did. Its PROBE.md and drivers are in the evidence folder: print cases remaining-, deny-, create-, outside-, askrule- and notadded- in the default mode, acceptEdits and bypassPermissions; terminal cases at 120x40 previews, accept-switch, unread-overwrite, refusal-rows, failures, the five stale cases, stale-edit-many, stale-write-new, unknown-healthy, long-yes and long-no. Then check the two Delivery boxes.
    - [ ] Standards review of `29ceb49`, minor, `.scratch/full-product/issues/36-preview-and-apply-a-file-change.md` and `08-characterize-action-authorization.md`: the fix round 3 comment and C08's long-preview item said an Overwrite answered either way draws every row of its hunks. Wrong for a rejected Overwrite: fixtures/authorization/edit-write-remaining-120x40.json (rows 11-12 and 17-18) shows 'Rejected write to existing.txt' and the new content's lines, and `Call::rejected` draws the first ten lines and '… +N lines' for every Write. Corrected in C08 and in P22-interactive-previews.json's unverified.longPreview in this commit; a rejected Overwrite of more than ten lines is unmeasured (measure it).
    - [ ] Standards review, minor, `src/adapters/input/tui/conversation.rs`: `Call::done` chooses between the stored hunks and newly computed ones with a deferred `let worked_out;` and `match bool`; a `Cow` or an if/else reads more simply. The Ask arm clones the diff into `Call.hunks` while `Prompt.hunks` keeps its own copy, so a large diff is held twice while a prompt is open. Not blocking.
    - [ ] Spec review, minor, `.scratch/full-product/clearances/P22.json`: condition (4) and unverified.readRules called the Read ask rule outside acceptEdits static reading only; `1141eed1` measured it (askrule-default, askrule-acceptEdits, askrule-bypassPermissions: both calls fail with the read-first text, unlisted, the file kept; checked at `bcbc4a8`). Corrected in this commit; the Read allow rule outside the working directories stays static reading.
    - [ ] Spec review, minor, `src/adapters/input/tui/view.rs`: `fitted` applies to every permission panel (Bash, Read, MCP and the others), not only the Edit and Write prompts P22 clears, and the citation for its added-row and threshold cases is weak. The comparator's hidden-rows component is in `chunk-kjvk014p.js` and the Bash prompt uses it; it draws '{n} lines above' with a '(ctrl+o to see the first lines)' hint that depends on the column count, not the measured ' ↑ {n} more lines'. Recorded in P22-interactive-previews.json's unverified.longPreview; measure a Bash prompt taller than the screen and the narrower widths (C08's long-preview item).
    - [ ] The measurement items queued in C08 (08-characterize-action-authorization.md), each with its evidence: stale previews as a fixture; bypassPermissions Edit and Write; the unread Write and Edit; the checks before a file is read; a file changed after its Read; an Edit outside the working directories; Yes on the outside Write's choices and plain Yes; long and multi-hunk previews with the cases listed in unverified.longPreview, Ctrl+O during a prompt included.
    - [ ] Read each clearance's `unverified` object as the list of what was not compared (P22.json: editOutside, otherModes, noChangeOrder, interactiveDenyRows, notebook, modelRoster, didYouMean, changedSinceRead, readRules, denyRuleForms; P22-interactive-previews.json: outsideGrant, plainYes, failureRows, denyRows, emptyOldString, rowZero, longPreview, reopenedRows; P22-edit-failures.json: interactiveAcceptEdits, unreadWriteInteractive, createRows, rowZero; P22-stale-and-unknown.json: manyMatches, fileGone, fileNewOutside, printStale, reopenedRows). A new `unverified.notComparedAtHead` in each says the same for the present head.
    - [x] Integration (Integrate phase; done 2026-12-13: merged in `w10/tip` as `5e52a51` with the follow-up `fd4e2df`, and into `main` as 47e3d056818b57d1cbc77e238a1aadf62dd8ec42; P22's read-first rule kept; fmt, clippy and `cargo test --locked` pass on the merged code, see the integration comment below): `main` is at `4b7b990`, and a read-only `git merge-tree` of this branch with it conflicts in `src/adapters/input/tui/conversation.rs` only, at two arms of the Turn's event match (main dropped the `Ok(…)` around each event; this branch added the call's collapse and `Answered`'s content). Keep both; keep P22's read-first rule where it overlaps P20's branch (the unread-Write guard in `Actions::run`). Run every check on the merged code, because the branch's last cargo run was on the base 83ec7f1.
- 2026-12-13, integration under owner delegation (wave 10): `w10/tip` (`03899ed`), which carries `p22/w10-p22-edit-write-remainder` (code `2e947d6`, records `085374e`), merged in the tip as `5e52a51` with the consolidation's follow-up `fd4e2df` and the [wave 10 report](../waves/w10.md), was merged into `main` with `--no-ff` as `47e3d056818b57d1cbc77e238a1aadf62dd8ec42`. `main` (`71e1019`, the owner's terminal customization tickets) was first merged into the tip as `03899ed`, without conflict; the merge's tree equals `03899ed`'s. On `03899ed`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked --no-fail-fast` pass (bin 779 passed, 1 ignored; every integration binary ok), and so do fmt, clippy `-D warnings` and the tests of the tools packages `conpty-capture`, `mcp-peer` and `mock-provider`. The `--include-ignored` lanes did not run again on the merged code; the consolidation's run and its failures are in the wave 10 report.
  - Not integrated as verified: the four wave 10 clearances stay pending in the Integrated line, and both Delivery boxes stay open. No parity check or regression lane ran on the merged code.
  - Open, parity: `1141eed1-ef41-460a-8ae6-76cfb6025230` at `bcbc4a8` matched the four entries; `2e947d6` changed the code after it, checked only by the implementer (`a703ae8a-1015-41a4-8a0f-2d7f964fc76e`). Run `1141eed1`'s case set on the merged `main` (the item "Parity at the head" above). Partial capture, uncited: `cca91b79-6717-4a8a-a52e-50b595846f20`.
  - Done at this integration: the Integration item above, and P27's duplicate-rule Delivery item (one read-first rule left, P22's; behavior uncompared). P20's records are restated to match (ticket 34).
  - Known narrowing: row 0 of a scrolled transcript (`d9f504d6-edd5-4b44-b7e2-e21ae4159e55` at `602ca8a`; `rowZero`, P04's ticket 19).
- 2026-12-14, parity re-pass on `main` at `71ff09e` (orchestrator under owner delegation; evidence `1430dc4f-2ba0-476b-9d15-da9b1d5fc4ef`). It reused the comparator's captures of `cca91b79-6717-4a8a-a52e-50b595846f20` (all complete), of `1141eed1` for the notadded cases and of `a703ae8a` for the long ones, ran Ryuzi once per case through the same driver, and ran the comparator again only for three added cases. The comparator's hash was checked before the first run and after the last.
  - Compared: print cases remaining-, failures-, deny-, create-, outside-, outsidew-, askrule- and notadded- in the default mode, acceptEdits and bypassPermissions, and allowrule-default (25 cases); at 120x40 previews, accept-switch, unread-overwrite, unread-overwrite-no, refusal-rows, long-yes, long-no, failures, stale-write, stale-edit, stale-edit-kept, stale-edit-read, stale-edit-read-kept, stale-edit-many, stale-write-new and unknown-healthy.
  - Result: every case is equal apart from differences the records already state: row 0 above a prompt (`rowZero`), ' (shift+tab)' on choice 2, which in acceptEdits puts the comparator's Create prompt one row higher (case accept-switch), the rows of a reopened Session for an Edit whose outcome is unknown (`reopenedRows`), the comparator's nudge from the sixth request on, and the header rows, effort notice, mode footer, blinking dot and turn summary.
  - The unread file, where this ticket's read-first rule replaced P20's and P27's guards: both programs do the same in every case. Outside the working directories, in the default mode and acceptEdits, an Edit and a Write each get the read-first error once and the file is kept; in bypassPermissions both run. Under a Read ask rule over a workspace file both get the read-first error in all three modes. Under a Read allow rule over the outside file neither gets it, and both are denied as writes. An unread workspace file in print is denied as a write in the default mode and written in acceptEdits; interactively the Write asks with the Overwrite prompt. No case is refused after Yes, and no refusal appears twice.
  - New, a file changed on disk after the Session's Read and before the call (three added cases, the comparator run twice for the first and third, once for the second; `P22.json`, `unverified.changedSinceRead`). All three differ:
    - changed-write, a Write: the comparator asks nothing, answers 'File has been modified since read, either by the user or by a linter. Read it again before attempting to write it.' as a tool_use_error, draws "Couldn't write file" and keeps the file. Ryuzi opens the Overwrite prompt, and Yes writes over the changed file.
    - changed-edit-gone, an Edit whose old_string is no longer in the file: both refuse without a prompt, draw "Couldn't edit file" and keep the file. The comparator's text is the same 'File has been modified since read …'; Ryuzi's is 'String to replace not found in file.'
    - changed-edit, an Edit whose old_string is still there once: prompt, rows and file are equal. The comparator's result ends with the note that the file had been modified on disk since it was last read; Ryuzi's ends with 'file state is current in your context'.
  - Not run: a second Ryuzi run of the reused cases; the strike variant of the unknown outcome; accept-outside (Ryuzi refuses an interactive start in acceptEdits); a file changed after its Read in print mode; and the clearances' other unverified items (plan and dontAsk, interactive deny rows, the notebook, an Edit outside after a Read, choice 2 of the outside Write, an empty old_string interactively, previews of several hunks or wrapped lines, 80x24, a file deleted while its prompt is open).
  - Seen outside this ticket: after exit the comparator's resume command repeats the launch's options ('--permission-mode default --resume {id}') and Ryuzi's does not; restated in `P13-reopen-unknown-outcome.json`.
- 2026-12-14, the fix for a file changed on disk after the Session's Read (the three cases of the parity re-pass above):
  - The comparator, measured: cases changed-write, changed-edit-gone and changed-edit of evidence `1430dc4f-2ba0-476b-9d15-da9b1d5fc4ef`. Read in its bundle, not measured (`chunk-apeq4vjx.js`, `chunk-951pchen.js`): it remembers each Read, Write and Edit with the file's modification time and content; a later time counts as a change unless the Read was a whole one and the content is equal; a changed file's Edit still runs, with the note, when its old_string is there once, or at least once with replace_all, and the file may be read without asking, and is refused otherwise; an Edit's result ends with 'file state is current in your context' only when the Model's context holds the whole file as it is (a whole Read, or a Write, and no recovered or unread Edit since), where a Read from a line after the first, or one that reached its line limit, is not a whole one.
  - Fix, `src/application/tools.rs`: the Session keeps, for each file it read or changed, a hash of the file's bytes and whether the Model's context holds the whole file. Before any prompt a Write over a file that changed since, and an Edit of one whose old_string no longer applies or that may not be read without asking, are refused with 'File has been modified since read, either by the user or by a linter. Read it again before attempting to write it.'; an Edit that still applies asks as usual and its result ends with the modified-on-disk note. A Read, a Write and an Edit that was made replace the kept state. The rows "Couldn't write file" and "Couldn't edit file" were already drawn for a refused call. Seven unit tests named `changed_since_read_*`: the three measured cases, and by reading replace_all, a second Read under another spelling of the path, the Edit after a recovered one, and a Read of a range.
  - Changed with it, by reading only: after a Read of part of a file, and after an Edit of a file the Session never read or a recovered Edit, a later Edit's result no longer ends with 'file state is current in your context' until the file is read whole again. No fixture or capture measures these.
  - Where Ryuzi's rule can differ from the comparator's: Ryuzi compares content alone, so a file rewritten with the same bytes is unchanged for it also after a Read of a range, and a change that leaves the modification time alone is noticed; the comparator compares text after its own handling of the encoding and line endings, Ryuzi the bytes.
  - Unverified: the fixed code was not compared with the comparator again (the three cases can be run again from the evidence folder's driver); print mode; the modification-time corners above; a file deleted after its Read (Ryuzi then makes the file, as for any new one).
- 2026-12-14, recheck of the changed-since-read fix on `250ef3f` (orchestrator under owner delegation; evidence `1430dc4f-2ba0-476b-9d15-da9b1d5fc4ef`, folder `recheck-250ef3f`). Ryuzi ran again against the saved captures of the comparator, and two new cases ran once on each program.
  - Equal now: changed-write (no prompt, the 'File has been modified since read …' error, "Couldn't write file", the file kept), changed-edit-gone (the same error, "Couldn't edit file", the file kept) and changed-edit (the prompt, Yes edits the changed file, the result ends with the modified-on-disk note).
  - Equal as before: failures at 120x40 (a whole Read, then a Write and Edits of the unchanged file, the 'file state is current' note included) and its print cases in acceptEdits and bypassPermissions, on every tool_result, the result object and the files.
  - The two rules the fix took from reading alone are now measured and equal. After a Read with `limit` 1 of a three-line file, an Edit and a second Edit both answer 'The file {path} has been updated successfully.' without a note (print, acceptEdits). After a whole Read and a line appended from outside, the Edit's result ends with the modified-on-disk note and a second Edit's has no note (120x40).
  - Not run: second runs; the part-Read case interactively and the changed file in print mode (the driver cannot change a file during a print run); a Write after a Read of part of a file; a whole Read after such an Edit, to see the note come back; the rest of the re-pass's set.
  - Both Delivery boxes are ticked with this. What the clearances list as unverified stays so.
- 2026-12-14, Edit on an existing lowercase `.ipynb` with a nonempty `old_string` fails with the instruction to use NotebookEdit, whether or not the Session read the file. Write over an existing notebook needs a successful Read, including for an uppercase extension. The cases in `fixtures/authorization/notebook-edit-write-tools-print.json` (evidence `a8827271-f9a4-48ce-8dc7-f1fd83ef3639`) check the results, empty permission denials and final bytes. The comparator's interactive refusal row and precedence against oversized files and deny rules remain unverified.

- 2026-12-14, The replace-all Edit question now leaves row 0 blank when scrolling would show only the last row of the preceding Read entry. The earlier Write stays at row 2 and the transcript is restored after approval (`fixtures/authorization/write-over-and-edit-failures-120x40.json`, step 2, and `fixtures/discovery/scrolled-transcript-top-row-120x40.json` and `fixtures/discovery/scrolled-transcript-top-row-80x24.json`). This changes the display only. Separate review, comparison of other panels and Windows Terminal remain open.

- 2026-12-14, An inside Write now runs after switching to acceptEdits during a Turn and asks after switching to plan (`fixtures/authorization/turn-keys-120x40.json`, evidence `520208d8-a9fe-469f-9790-38f55359bdb5`). Write and Edit show the Shift+Tab hint on an offered Session choice and take that choice when pressed, after first closing any open amendment. The amendment order follows a static reading. Ryuzi rechecks the mode before dispatch when the decision came from the mode. The fixtures show the Write shortcut and the held Turn; corresponding Edit layouts and the intermediate footers remain outside that replay.
- 2026-12-14, The Session plan file’s unasked access now uses its own grant. When the file ceases to belong to the Session, the write-time ownership check refuses that grant alone. A Write approved by hand can proceed under its ordinary approval (`fixtures/authorization/plan-ctrlg-and-names-120x40.json` and `src/application/tools.rs`, `turn_keys_manual_plan_path` and `turn_keys_plan_ownership_during_write`). Ryuzi still requires a verified parent free of links and checks the file by identity for the stricter unasked grant, with its existing fallback for an empty regular file. Replacement between the identity check and rewrite, partial bytes if the rewrite is interrupted and rewind of plan edits remain open.

- 2026-12-16, Measured on the comparator, `fixtures/authorization/batch-running-interrupt-120x40.json` running batch and Write rows (evidence `4e89bab0-3c60-4b76-852e-b67690fd6cd7`) record the running-batch row and a Write beside running Bash; Ryuzi's screen differs there. In `fixtures/authorization/edit-prompt-amend-shift-tab-120x40.json` the comparator opens the overwrite amendment on Tab and restores ` ❯ 1. Yes` and ` Esc to cancel · Tab to amend` on Shift+Tab, without changing the file or sending another request (evidence `bda57d27-b1ae-49a7-a3b9-ca09ad04bb1d`). Ryuzi likewise closes the amendment and keeps the overwrite question open.

- 2026-12-16, line ends in Edit:
  - Seen while Ryuzi worked on a repository whose files end lines with CRLF: an `old_string` of more than one line never matched, and inserted text ended lines with LF only.
  - Cause: Edit matched and replaced on the file's raw bytes.
  - Now, as the comparator's program does it (static reading, not measured): Read shows a CRLF as LF (recorded in `fixtures/context/read-tool-results-more-print.json`); Edit matches against that LF text and saves the whole text with CRLF line ends when CRLF line ends outnumber bare LF ones in the file's first 4096 characters, and otherwise saves the text as it stands; Write saves its content as sent, so a CRLF file rewritten whole with LF content becomes LF, in the comparator too.
  - Open: a file in UTF-16 keeps the earlier byte-wise Edit; no recording shows Edit or Write on a CRLF file yet (to be measured).
