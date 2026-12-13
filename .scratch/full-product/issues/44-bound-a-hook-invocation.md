# P30: Bound a hook invocation

ID: P30

Status: ready-for-agent

Milestone: M5

Families: F08, F10

Seams: S4, S5

Requires gates: D0, M3, M4

Predecessors: P28

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P28: Install and remove a project-owned plugin](42-install-and-remove-a-project-owned-plugin.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Trigger an allowed hook, then time out or fail a second one. Preserve typed results, report the failure and clean up. A hook's exit status or plain output never approves an Action; only the typed decision of the PreToolUse stage does ([ADR 0046](../../../docs/adr/0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md)'s owner edit of 2026-12-12, D58).
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
- [ ] A PreToolUse hook's `permissionDecision` (`allow`, `deny`, `ask`) acts as [the bounds and JSON decisions](../../../fixtures/extensions/pretooluse-hook-bounds-and-json-print.json) record (D58). Against a deny rule, against an ask rule and under managed settings it stays unverified until C10's queued items are recorded.
- [ ] In print mode, do not run an untrusted Workspace's project and local hooks ([ADR 0052](../../../docs/adr/0052-do-not-run-untrusted-hooks-or-project-servers-in-print-mode.md), D54). No hook command of those files is started, and one stderr notice per file in the ADR's form names the trust remedy. Hooks from the user's own file, managed settings and the command line run. A test proves that no such command starts.
- [ ] Accept `--include-hook-events` in print mode and report the hook event records the comparator reports with it. Ryuzi refuses the flag now (`ryuzi: unsupported invocation`, exit 1), so P28's clearances checked the cases of [the enabledPlugins and disableAllHooks record](../../../fixtures/extensions/enabled-plugins-and-disable-all-hooks-print.json) with its argument list less the flag ([P28-enabled-plugins-and-panel.json](../clearances/P28-enabled-plugins-and-panel.json), [P28-plugin-dir.json](../clearances/P28-plugin-dir.json)). Recheck those cases with the full argument list once the flag is delivered.

Contract tracks: [C08](08-characterize-action-authorization.md), [C10](10-characterize-extension-lifecycle.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P28](42-install-and-remove-a-project-owned-plugin.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-09, owner rulings under delegation: [ADR 0046](../../../docs/adr/0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md) (D44) fixes the hook vocabulary. Event names, stdin members, matcher syntax and output JSON keys are parity, and hook processes get `RYUZI=1` and `RYUZI_ENTRYPOINT`. A timed-out hook is reported as the comparator reports it, and Ryuzi then ends its whole process tree (a deliberate difference).
- 2026-12-12, owner rulings under delegation:
  - [ADR 0046](../../../docs/adr/0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md)'s owner edit (D58): for a hook that runs, a PreToolUse hook's typed `permissionDecision` acts as the comparator's does (parity). The first Delivery item's "a hook cannot approve an Action" is restated: a hook's exit status or plain output never approves an Action, and only the typed decision of the PreToolUse stage does. The decision against a deny rule, against an ask rule and under managed settings waits for C10.
  - D54 stays open with the owner. [ADR 0037](../../../docs/adr/0037-keep-protocol-keys-and-substitute-product-values.md) rules the `.mcp.json` half, and the owner has been asked whether it stands together with the hooks half. Until the owner answers, nothing delivers an untrusted Workspace's project or local hooks in print mode. A hook runner delivered before then runs them only where the Workspace is trusted, and its clearance lists the untrusted print case as not delivered, pending D54.
- 2026-12-12, owner ruling given by the owner in person: D54 is settled by [ADR 0052](../../../docs/adr/0052-do-not-run-untrusted-hooks-or-project-servers-in-print-mode.md), a deliberate difference. The comment above that calls D54 open is superseded, and the last Delivery item states what to deliver.
