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
