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