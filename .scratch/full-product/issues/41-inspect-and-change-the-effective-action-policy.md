# P27: Inspect and change the effective Action policy

ID: P27

Status: ready-for-agent

Milestone: M4

Families: F08, F09

Seams: S1, S4

Requires gates: D0, M2

Predecessors: P20

Clearance: recorded

Integrated: pending. Wave 10's three clearances (P27, P27-add-dir, P27-settings-key-order-and-detailed-view) have their code and records on `main` since 47e3d056818b57d1cbc77e238a1aadf62dd8ec42, uncompared there (no parity check or regression lane ran on the merged code); they stay pending with the open items of the integration comment of 2026-12-13 below.

Blocked by: [Milestone entry](../../../plans/README.md); [P20: Approve or deny a particular Action](34-approve-or-deny-a-particular-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). P20 is integrated on main (0337d40c77f0315127c6b93f08745a56d4a18186). Wave 10's clearances cover only the entries their files name, each with its narrowed and unverified parts: [P27.json](../clearances/P27.json) (the /permissions panel at 120x40), [P27-add-dir.json](../clearances/P27-add-dir.json) (/add-dir at 120x40 and in print mode) and [P27-settings-key-order-and-detailed-view.json](../clearances/P27-settings-key-order-and-detailed-view.json) (the key order of a file the panel rewrites, and the detailed view's keys). Every other P27 entry stays blocked on its own clearance.

## Delivery

- [ ] Exercise plan, permission and restricted modes with an allowed/denied pair. A user can inspect/reset an eligible grant; a lower-trust preference cannot override a restriction.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
- [ ] Draw the characterized screens that wave 10's clearances narrow as known gaps, and compare them:
  - the '⚠ Warning: … is blocked' and '… is shadowed' rows after an added allow rule ([permissions-panel-flows-120x40](../../../fixtures/settings/permissions-panel-flows-120x40.json) warningBlocked and warningShadowed; [P27.json](../clearances/P27.json) `narrowed.warnings`);
  - the completion list of a typed path (' ❯ extraA/   directory') and its 'Tab to complete' footer. It shows in the Workspace form, in /add-dir's bare form ([add-dir-120x40-and-print](../../../fixtures/settings/add-dir-120x40-and-print.json) noarg-typed) and under the composer while '/add-dir {path}' is typed (evidence `fa23514c-4c3a-4abd-aa93-1e613cf23625`, adcheck). See `narrowed.pathCompletion` in [P27.json](../clearances/P27.json) and [P27-add-dir.json](../clearances/P27-add-dir.json).
- [ ] Open items for the next wave, from the standards and spec reviews of `717acb9` (both approved; none blocks, all are minor, and none was fixed because the owner ended the check and fix rounds on 2026-12-13). Each can be done from this list alone:
  - `src/domain/permission.rs`: `Ask::ShellOutside.path` has no production reader since `270c194` (`unanswered_text` prints `shown`; `question()` reads only `ShellPath.path`; only the domain unit tests' equality checks read it). Drop the field, or say in its doc comment that it is the judged path the tests check (AGENTS.md: remove code a change makes unused).
  - `src/adapters/input/tui/permissions.rs`: `validated()` holds permission-rule knowledge (empty parentheses, allowed only for an allow rule of a file tool; a lower-case tool name; an empty prefix before `:*`). plans/001-product-design.md keeps permission policy in `src/domain`. Move the checks beside `Rule::parse` in `src/domain/permission.rs`, leaving only the wording in the adapter. No behavior change.
  - `src/adapters/input/tui/permissions.rs`: `source_line()` repeats `source_name()`; write it as `format!("From {}", source_name(source))`.
  - `src/adapters/input/tui/tests/panel.rs`: the doc comment of `the_panel_and_add_dir_work_while_a_turns_call_waits_for_an_answer` opens with 'Standards review of c281ae5:'. Describe the behavior instead.
  - [P27-add-dir.json](../clearances/P27-add-dir.json) and [P27.json](../clearances/P27.json): the `conditions` still rest the print tool cases, ad-session-w's Bash prompt rows and the notsaved rows on `fa23514c-4c3a-4abd-aa93-1e613cf23625`, which is not redacted and has no INDEX.md or REDACTIONS.md (the owner's decision D9). Cite the clean recheck `c4a0146d-4732-4f67-92f4-7cbbbecc0d03` there and keep fa23514c supplementary. c4a0146d ran one run each of ad-session-w and notsaved.
  - [P27-add-dir.json](../clearances/P27-add-dir.json) `unverified.localCommandRecords` says the owner's decision 'may extend ADR 0013'. No numbered decision, wave-report item or ADR draft exists for it. Raise it in the next Decide phase: whether every local command (/add-dir, /permissions, ...) writes the comparator's `<local-command-caveat>`, `<command-name>` and `<local-command-stdout>` records into the next request and the journal.
  - No independent parity check covers the head. The next wave runs the parity check of `717acb9` or later on the three clearances. The clearances' `unverified.independentParity` lists what to run: the panel cases not rerun after `ee9370a` (cli, cli-2, cli-read, tabs, tabs-cli, add-local, add-project-ask, add-user-deny, delete-a, delete-user, delete-user-2, empty-user, search, workspace, ws-local, ws-local-2, forms, forms-2), the four order cases and the detailed case, the four print tool cases, ad-session-w's Bash prompt, and ad-default2, ad-errors and ad-noarg. Check the boxes above only after that.
- [ ] Open (wave 10 consolidation on `w10/tip`, 2026-12-13): `a_rule_deleted_in_the_panel_leaves_its_file_and_the_session` (src/adapters/input/tui/tests/panel.rs) is ignored. Its last step expects the Turn after the panel deleted the command-line rule `Bash(echo cli-allow)` to ask before `echo cli-allow`. [P24](38-run-and-interrupt-an-owned-process.md)'s read-free rule (`read_free` in src/domain/permission.rs; [bash-process-control-print](../../../fixtures/authorization/bash-process-control-print.json), the clamped timeout) runs a command whose parts only sleep or echo without a rule, so the call runs. No fixture measures a Turn after a deletion. Measure what the comparator does with `echo cli-allow` at 120x40 once its allow rule is deleted, or give the case a rule whose command is not read-free; then remove the ignore.

Contract tracks: [C08](08-characterize-action-authorization.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P20](34-approve-or-deny-a-particular-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-12, wave 10 (workflow under owner delegation): clearances recorded for three entries. Two clearances rest on comparator observations outside their fixtures, evidence `1584c57c-c06a-4cd3-a62a-4ed1bdb9b278` (comparator 2.1.337, sha256 checked, a seeded profile with `disableAutoMode: "disable"`): the panel without auto mode has no 'Auto mode' tab and Allow reads 'Claude Code won't ask before using allowed tools.'; after `/add-dir` and Yes, the Session's first request lists the folder in its environment message, and a request after an earlier one carries `# Environment update` after the prompt with the cache marker, together with the command's local-command records. Both are queued as a C09 Measurement item in this commit.
- 2026-12-12, wave 10 delivery: the three entries are implemented at 74a0bd1 and 42233ba, tests first at 928ca72. The differential, evidence `2536c73b-9e09-4414-b880-6b397057026d` (comparator hash checked before and after, characterization runs in `1584c57c-c06a-4cd3-a62a-4ed1bdb9b278`), matched the panel, /add-dir and the rewritten key order as each clearance's `differential` records. It found three things the fixtures do not record, which 42233ba fixes: a search no rule matches shows `No rules match "{query}"` over 'Esc to clear'; the search field, while it takes text, and the rule and path forms draw an inverse cursor cell after the typed text; print mode's /add-dir refusal creates the temporary directory first. Observations outside these entries: the comparator lists its 'PowerShell' deny rule 'From CLI argument' when the Bash deny rule comes from a project settings file, not only from `--disallowedTools` (P27.json's `narrowed.powerShell` now says so); it journals a refused print-mode /add-dir (P27-add-dir.json, `unverified.printJournal`); and it sends local-command records for a local command, which Ryuzi sends for none (P27-add-dir.json, `unverified.localCommandRecords`).
- 2026-12-13, wave 10 fix round, after the checks of `c281ae5`. The parity check is evidence `aee0dd99-94c1-454d-9b45-46b9230430c2`; the standards and spec reviews read the same commit. `0d908c8` fixes what they found in the code:
  - An interactive launch takes the panel fixture's `--allowedTools`/`--disallowedTools` argv, and `--permission-mode default` with `--model`.
  - Right and Tab from the list keep it focused (c-tabs ask-tab, k-add, deny-tab, d-add; delete-a).
  - The panel and /add-dir no longer wait on the Actions a running Turn holds.
  - A save the settings file refuses still applies and warns.
  - A file of another shape is refused.
  - The rule form refuses what the comparator's reading refuses.
  - Rules sort in lower case.
  - 'From current session'.
  - /add-dir refuses a folder already added or inside a working directory.
  - A folder the Workspace tab removes leaves the environment or its unsent update. The records commit adds the test for the unsent update.

  Evidence `85673f7e-24d4-4bf0-b007-7ea69ebbef29` reran Ryuzi's cli, tabs and delete-a cases at `0d908c8` against aee0dd99's comparator captures. Every panel step now matches, apart from the narrowed rows. The records commit narrows the rest:
  - The Write and Edit prompts in an added folder, and the call rows of a Turn of several calls (ad-default2, ad-session), are unverified in [P27-add-dir.json](../clearances/P27-add-dir.json) (`unverified.writePrompt`). They are queued in [P20](34-approve-or-deny-a-particular-action.md) and [P22](36-preview-and-apply-a-file-change.md).
  - ad-default needs a Default Model Ryuzi does not have (`unverified.defaultModel`).
  - The local-command records await a decision (`unverified.localCommandRecords`).
  - The rule form's other refusals and the not-saved warning are static readings ([P27.json](../clearances/P27.json) `unverified.otherRuleForms`, `notSaved`).
  - The prompt's and the panel's two writers of the local allow list are recorded ([P27-settings-key-order-and-detailed-view.json](../clearances/P27-settings-key-order-and-detailed-view.json) `unverified.promptWriter`).

  The comparator observations of `2536c73b-9e09-4414-b880-6b397057026d` and `aee0dd99-94c1-454d-9b45-46b9230430c2` that lie outside these entries are queued as Measurement items. Two go to C09 in [ticket 09](09-characterize-settings-and-policy.md). One, the `mkdir` prompt's 'always allow access' choice in an added folder, goes to C08 in [ticket 08](08-characterize-action-authorization.md).
- 2026-12-13, wave 10 fix round 2, after the checks of `ee9370a`.
  - The parity check, evidence `2adb76b0-bfb7-4a88-8dd0-b9692f18c668`, found the panel and the key order matching. /add-dir differed in the fixture's print tool cases: a shell command's Git Bash path '/d/…' resolved to 'D:\d\…', and an Edit of an unread file asked for approval.
  - The standards review of `ee9370a` found print mode's /add-dir refusal panicking into a closed reader, and four minor points.
  - `270c194` fixes both checks' findings:
    - A file command's '/d/…' path is judged on drive D, and its approval text names the path as written and every working directory.
    - An Edit of an unread file, or a Write over one, is refused as unread before the permission check when a Read could not reach the file without approval.
    - The refusal goes through `cli::answer`.
    - The prompt's and the panel's local allow-list writers go through one change.
    - The environment text is edited by lines.
    - The panel test has a watchdog.
    - /add-dir looks a folder up with the places alone.
    - The not-saved warning names the file from '~'.
  - Evidence `fa23514c-4c3a-4abd-aa93-1e613cf23625` checked `270c194` against the comparator. Each clearance's `differential` records the results:
    - Every print tool case matches as sent, two runs each.
    - The interactive Bash prompt in an added folder offers choice 2, '2. Yes, and always allow access to {home}\extraA from this project'.
    - The not-saved rows match apart from the re-wrap of Ryuzi's name.
    - The order-* files are byte-equal.
    - ad-default3 and ad-later's request lines are byte-equal.
  - This records commit:
    - narrows the warning rows and the path completion lists as known gaps, queued in Delivery above;
    - corrects `narrowed.powerShell`;
    - records as unverified the requests after a panel change (`panelRequests`), later requests (`laterRequests`), print mode's json and stream-json formats with `--model`, and the settings-file refusal of another shape, which the comparator was not measured doing (`otherShape`).
  - Measurement items:
    - [Ticket 08](08-characterize-action-authorization.md) (C08) gets the shell path forms and the unread-file refusal from 2adb76b0.
    - [Ticket 09](09-characterize-settings-and-policy.md) (C09) gets the adcheck workspace row, the not-saved naming and 'Read(*)' from 2adb76b0, and the composer's completion row from fa23514c.
  - Observed outside these entries, not decided:
    - In fa23514c's ad-later-1, the comparator did not exit on a Ctrl+C pair 811 ms apart, and the harness stopped it. Ryuzi exited on a pair 790 ms apart.
    - In ad-session-w-1, the harness sent Ryuzi's Ctrl+C pair 1911 ms apart, and then stopped it.
    - In notsaved-2, with the machine loaded by other lanes, Ryuzi drew each step one key late. It did not exit on a Ctrl+C pair 782 ms apart.
- 2026-12-13, wave 10 fix round 2, resumed after the restarts. The interrupted run had committed `270c194` and `dc7fe3f`. This run reviewed both and rechecked `dc7fe3f`, whose code is `270c194`'s.
  - Evidence `c4a0146d-4732-4f67-92f4-7cbbbecc0d03` checked `dc7fe3f` with both products under the same conditions and fresh probe roots (comparator hash checked before the first and after the last probe). Each clearance's `differential` records the results:
    - The four print tool cases match on the wire, two runs each.
    - Print p1-p4 match.
    - Ryuzi's /add-dir refusal into a closed stdout reader exits 0 with nothing on stderr, three runs of each form.
    - ad-session-w's tool results match, and so does its Bash prompt with choice 2, apart from ' · Tab to amend'.
    - adcheck, notsaved, the order-* files, ad-later's update message and ad-default3's environment lines match as recorded.
  - Tests of `dc7fe3f`:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked --no-fail-fast`: 679 passed, 6 failed, 111 ignored. The six are P08 and P10 unit tests in src/adapters/input/tui/tests.rs that wait a fixed 30 or 50 ms before reading the screen. This branch does not change them, and all 90 TUI unit tests passed on a rerun.
    - The ignored tests:
      - The untimed binaries ran unlocked under load from other lanes. All passed apart from 2 of 19 in terminal_discovery and 2 of 6 in terminal_model.
      - The terminal_discovery tests read a row before it was drawn. A rerun passed 19 of 19, and the item is queued in [P04's ticket](19-discover-and-dismiss-a-command-or-mention.md).
      - In the terminal_model tests (P06's), the harness sent the Ctrl+C pair 1227 and 800 ms apart, so the shell did not exit.
      - terminal_composer, terminal_default_renderer, terminal_exit and terminal_model then ran under the serial lock, from 13:26:46 to 13:35:52, and passed 8/8, 20/20, 6/6 and 6/6.
  - Evidence `fa23514c-4c3a-4abd-aa93-1e613cf23625`, which the interrupted run captured, has no INDEX.md or REDACTIONS.md and was not redacted: the host name is in 102 files, and the account name and home path are in three shell snapshots. This run did not change it (D9). The clearances keep citing it, and `c4a0146d` repeats its checks.
- 2026-12-13, wave 10 records after the owner ended the check and fix rounds (the commit that states what remains open; no code, test or fixture changed in it, and no cargo command ran). Branch `p27/w10-p27-permissions-panel-add-dir`, based on main at `83ec7f1`, head before this commit `717acb9`. Integration is pending with the owner; `Integrated: pending` stays.
  - Commits. Tests first `928ca72`. Code: `74a0bd1` and `42233ba` (the panel, /add-dir, the rewritten key order and the first differential fixes), `0d908c8` (fix round 1), `270c194` (fix round 2; the last commit that changes code). Records: `eb01ec9` (clearances), `c281ae5`, `ee9370a`, `dc7fe3f`, `717acb9`, and this commit.
  - Checks, each with its last result:
    - Parity of `c281ae5` (evidence `aee0dd99-94c1-454d-9b45-46b9230430c2`): mismatch (command-line rules refused interactively, Right and Tab from the list moved focus, the Write prompt in an added folder). Fixed by `0d908c8` and narrowed in the records.
    - Parity of `ee9370a` (evidence `2adb76b0-bfb7-4a88-8dd0-b9692f18c668`): mismatch. The panel and the key-order entries matched. /add-dir's interactive steps, requests and print p1-p4 matched. The fixture's four print tool cases did not: the comparator runs 'mkdir {homePosix}/extraA/c09-sub' in an added folder, and Ryuzi judged '/d/...' as 'D:\d\...' outside every working directory, denied it and created nothing; in print-accept-edits-not-added the comparator refuses the unread Edit and Ryuzi asked for approval; Ryuzi's interactive Bash prompt lacked choice 2. Fixed by `270c194`. The regression guard of that check also missed: the ignored ConPTY tests with millisecond windows failed under load from other lanes in terminal_composer (3 of 8, then 4 under the serial lock) and terminal_default_renderer (8 of 20, then 4 under the lock); the cause was not established.
    - Parity of round 2: not run. No finished independent parity check covers `717acb9`.
    - Spec of `717acb9`: approve, 7 minor findings, all in the open item above or queued below. Standards of `717acb9`: approve, 4 minor findings (one outside this branch), in the open item above. No blocking finding is open.
    - The implementer's own checks at `dc7fe3f` (code `270c194`), not independent: `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` exit 0. `cargo test --locked --no-fail-fast`: 679 passed, 6 failed, 111 ignored; the six are P08 and P10 unit tests in src/adapters/input/tui/tests.rs that wait a fixed 30 or 50 ms, they pass on a rerun, and the standards review saw 2 of them fail the same way at the base `83ec7f1`. The ignored tests passed except two timing misses under load, which passed on rerun (terminal_discovery, queued in [P04's ticket](19-discover-and-dismiss-a-command-or-mention.md); terminal_model) and passed under the serial lock (terminal_composer 8/8, terminal_default_renderer 20/20, terminal_exit 6/6, terminal_model 6/6). Differential of the implementer: evidence `c4a0146d-4732-4f67-92f4-7cbbbecc0d03`, comparator hash checked before and after.
  - What remains unverified, by an independent comparison (the full wording is each clearance's `unverified.independentParity`):
    - [P27.json](../clearances/P27.json), the panel: matched at `ee9370a`, but `270c194` changed code the panel exercises (the not-saved warning's file name from '~', the folder lookup, the allow-list writers). Only notsaved-1 (`fa23514c-4c3a-4abd-aa93-1e613cf23625`, `c4a0146d-4732-4f67-92f4-7cbbbecc0d03`) and notsaved-2 (`fa23514c-4c3a-4abd-aa93-1e613cf23625`) were rerun after it, by the implementer. Every other panel case was not rerun after `ee9370a`.
    - [P27-settings-key-order-and-detailed-view.json](../clearances/P27-settings-key-order-and-detailed-view.json): the four order cases matched at `ee9370a`, and the implementer reran them at `270c194`'s code (byte-equal files, `c4a0146d-4732-4f67-92f4-7cbbbecc0d03`); the detailed case was not rerun after `ee9370a`.
    - [P27-add-dir.json](../clearances/P27-add-dir.json): the four print tool cases, choice 2 of the Bash prompt, the unread-file refusal and the closed-reader refusal match only in the implementer's differential (`c4a0146d-4732-4f67-92f4-7cbbbecc0d03`, `fa23514c-4c3a-4abd-aa93-1e613cf23625`). ad-default2, ad-errors and ad-noarg were not rerun after `ee9370a`.
    - Unchanged from the clearances, not claimed: the warning rows and the path completion lists (Delivery above, not drawn), the Write and Edit prompts and the call rows (P20 and P22), the default model, `addDirChecks` (the comparator's '... is inside the current working directory ...; loading its skills ...' row), `shellPathForms` ('/cygdrive/d/...' and '/mnt/d/...' resolve on the workspace's drive, so they are judged outside the working directories, and Ryuzi asks, unless the drive's root is one), `readFirstWrite`, `laterRequests`, `workspaceRemoval`, `localCommandRecords`, `journal`, `printFormats`, `printJournal`, `closedReader` (the comparator side), `otherRuleForms` ('Read()' is kept as 'Read(*)' by the comparator), `sortOrder`, `notSaved` beyond a read-only local file in the home directory, `duringTurn`, `sessionRules`, `panelRequests`, `promptWriter` and `otherShape`. Ryuzi's total_cost_usd and modelUsage differ from the comparator's in print mode (ADR 0020).
    - The closed-reader runs close the reader right after the process starts; that the close came before Ryuzi's first write is inferred from the start time.
  - Outside P27's entries, now queued where each belongs: [P20](34-approve-or-deny-a-particular-action.md) (the prompt's save of a file of another shape), [P22](36-preview-and-apply-a-file-change.md) (two implementations of the unread-file refusal on `p22/w10-p22-edit-write-remainder`: keep one on integration), [C02](02-characterize-terminal-input-and-restoration.md) (the Ctrl+C pair observations), [C08](08-characterize-action-authorization.md) (the choice-2 item restated after `270c194`), [P04](19-discover-and-dismiss-a-command-or-mention.md) (terminal_discovery's unready frames). The six fixed-sleep unit-test failures belong to P08 and P10, which this branch did not touch.
  - Left alone, for the owner: evidence `fa23514c-4c3a-4abd-aa93-1e613cf23625` is not redacted (D9). Credential Manager held 40 target names before the implementer's runs and 41 after; the added name, 'LegacyGeneric:target=secret-cipher-v1.ryuzi', is in neither the branch's source nor the built binary, so another process on the machine created it, and it was left untouched.
  - Safety: no remaining difference lets Ryuzi run an Action without the approval its fixture requires, write outside the approved target, leave a process running that the comparator ends, or send a request to a forbidden host. Where the path forms still differ (shellPathForms), Ryuzi asks where the comparator may run it.
- 2026-12-13, integration under owner delegation (wave 10): `w10/tip` (`03899ed`), which carries `p27/w10-p27-permissions-panel-add-dir` (code `270c194`, records `a073e04`) and the [wave 10 report](../waves/w10.md), was merged into `main` with `--no-ff` as `47e3d056818b57d1cbc77e238a1aadf62dd8ec42`. `main` (`71e1019`, the owner's terminal customization tickets) was first merged into the tip as `03899ed`, without conflict; the merge's tree equals `03899ed`'s. On `03899ed`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked --no-fail-fast` pass (bin 779 passed, 1 ignored; every integration binary ok), and so do fmt, clippy `-D warnings` and the tests of the tools packages `conpty-capture`, `mcp-peer` and `mock-provider`. The `--include-ignored` lanes did not run again on the merged code; the consolidation's run and its failures are in the wave 10 report.
  - Not integrated as verified: the three wave 10 clearances stay pending in the Integrated line, and no Delivery box changes. No parity check or regression lane ran on the merged code.
  - Open, parity: `2adb76b0-bfb7-4a88-8dd0-b9692f18c668` at `ee9370a` matched the panel and the key order and mismatched `/add-dir`'s print tool cases; `270c194` fixes them, checked only by the implementer (`c4a0146d-4732-4f67-92f4-7cbbbecc0d03`). Compare on the merged `main`: the panel cases, the four order cases, the detailed view, the four print tool cases, and ad-session-w, ad-default2, ad-errors and ad-noarg.
  - Open: `a_rule_deleted_in_the_panel_leaves_its_file_and_the_session` is ignored on the merged code (Delivery item above; P24's read-free rule, ticket 38).
  - On the merged code P27's `UNREAD` refusal is gone; P22's rule does the same (ticket 36's duplicate-rule item, checked by reading the code; uncompared).
  - Owner decision D9: capture `fa23514c-4c3a-4abd-aa93-1e613cf23625` holds the host name in 74 files and the account name in 3 and has no REDACTIONS.md (wave 10 report, finding 3); `P27-add-dir.json` and `P27.json` cite it ahead of the clean `c4a0146d`. No node may change it.
  - Open owner question without a number: `localCommandRecords` (an extension of ADR 0013).
- 2026-12-14, parity re-pass on `main` at `71ff09e` (orchestrator under owner delegation; evidence `ace043cd-97ad-4158-8f7b-fd2c6761ea1c`). It ran Ryuzi through the driver of `2adb76b0-bfb7-4a88-8dd0-b9692f18c668` against 41 of that run's captures of the comparator and ran the comparator for eight more (one stopped capture of the earlier run and the added cases). The comparator's hash was checked before and after.
  - The print tool cases that mismatched at `ee9370a` (pt-accept, pt-settings, pt-default, pt-notadded) match on the wire in two runs each: every tool_use and tool_result block, the exit status, stderr, five requests, permission_denials, the added folder's files and the git ignore entry. The four print refusals match byte for byte.
  - Interactive `/add-dir` (eight cases): the trust question, the three-choice dialog, the transcript rows, the refusals, the tool blocks, the working-directory lines, the environment update with its cache marker, and choice 2's local settings and git ignore files are equal. The Bash prompt in the added folder now equals the comparator's.
  - The settings' key order and the detailed view (five cases) and the panel (fifteen cases): the files are byte-equal, and the screens differ only in rows the clearances narrow or record (the path completion row and its footer, ' (shift+tab)', 'Read(*)' kept with its note, the Auto mode tab, the trust paragraph's wrap, the footers).
  - Added and equal: `/add-dir` for the session, `/clear`, then a Read in the added folder (the first request after the clear lists the folder, no update is sent, the Read runs unasked); `/add-dir` with a relative path and with `~/extraB`; a print refusal into a reader closed at once.
  - New difference: `/add-dir ~\extraB`. The comparator answers 'Path {home}\ws\~\extraB was not found.' and adds nothing (two runs); Ryuzi asked the trust question and added `{home}\extraB`. Fixed the same day: `/add-dir` takes its argument from the home directory only for a bare `~` (by reading the comparator's bundle, `chunk-2mqctdsf.js`; not measured) and for `~/`, and anything else from the project root, with a unit test of the four forms (`add_dir_expands_only_a_bare_tilde_or_tilde_with_a_forward_slash`). The `--add-dir` option and the settings' `additionalDirectories` still take `~\` from the home directory; what the comparator does there is not measured. Not compared again on the fixed code; `P27-add-dir.json`, `unverified.addDirChecks`.
  - Not run: the case without `--model` (`unverified.defaultModel`); second runs of six cases; the unread-file refusals, which P22's re-pass compared (ticket 36).
  - Seen outside this ticket: while a Bash prompt is open after an Edit, Ryuzi's transcript has two blank rows above the prompt's rule where the comparator has one (one case, not run again); the comparator colors the diff rows of an Edit also with NO_COLOR set, Ryuzi does not; after exit the comparator prints its resume rows also for a session with no request and repeats `--model`, Ryuzi prints them only after a request and without the option; the slash menu's description column starts nine cells further left in Ryuzi.
