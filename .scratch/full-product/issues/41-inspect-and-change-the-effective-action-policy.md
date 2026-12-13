# P27: Inspect and change the effective Action policy

ID: P27

Status: ready-for-agent

Milestone: M4

Families: F08, F09

Seams: S1, S4

Requires gates: D0, M2

Predecessors: P20

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P20: Approve or deny a particular Action](34-approve-or-deny-a-particular-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). P20 is integrated on main (0337d40c77f0315127c6b93f08745a56d4a18186). Wave 10's clearances cover only the entries their files name, each with its narrowed and unverified parts: [P27.json](../clearances/P27.json) (the /permissions panel at 120x40), [P27-add-dir.json](../clearances/P27-add-dir.json) (/add-dir at 120x40 and in print mode) and [P27-settings-key-order-and-detailed-view.json](../clearances/P27-settings-key-order-and-detailed-view.json) (the key order of a file the panel rewrites, and the detailed view's keys). Every other P27 entry stays blocked on its own clearance.

## Delivery

- [ ] Exercise plan, permission and restricted modes with an allowed/denied pair. A user can inspect/reset an eligible grant; a lower-trust preference cannot override a restriction.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
- [ ] Draw the characterized screens that wave 10's clearances narrow as known gaps, and compare them:
  - the '⚠ Warning: … is blocked' and '… is shadowed' rows after an added allow rule ([permissions-panel-flows-120x40](../../../fixtures/settings/permissions-panel-flows-120x40.json) warningBlocked and warningShadowed; [P27.json](../clearances/P27.json) `narrowed.warnings`);
  - the completion list of a typed path (' ❯ extraA/   directory') and its 'Tab to complete' footer. It shows in the Workspace form, in /add-dir's bare form ([add-dir-120x40-and-print](../../../fixtures/settings/add-dir-120x40-and-print.json) noarg-typed) and under the composer while '/add-dir {path}' is typed (evidence `fa23514c-4c3a-4abd-aa93-1e613cf23625`, adcheck). See `narrowed.pathCompletion` in [P27.json](../clearances/P27.json) and [P27-add-dir.json](../clearances/P27-add-dir.json).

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
