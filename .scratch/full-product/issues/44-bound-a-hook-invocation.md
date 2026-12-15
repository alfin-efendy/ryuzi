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

- 2026-12-15, Bare `/hooks` opens the read-only Hooks panel from the `hooks` key of Ryuzi's user, project and local settings and the hook descriptions of loaded plugins. The parser skips malformed display records and unknown events. The panel runs no hook, writes no file and sends no request to the Model. Command resolution, trust checks, hook-event reporting and `disableAllHooks` are outside the panel's scope. Hooks are grouped in event order with source, matcher when present and handler type. Up and Down select hook rows across headings. Enter opens the detail, where long commands wrap. Esc or Ctrl+C returns to the selected list row. A second dismissal closes the panel with no transcript entry. `fixtures/extensions/hooks-panel-120x40.json` launch 0 steps 1–10 (evidence `38313e63-57de-4bce-a9db-3c90050c0781`) and `fixtures/extensions/project-hooks-and-command-detail-120x40.json` `h2-project` steps 2–4 (evidence `343eb7fd-8e57-4a7f-b7a3-59b6de3ee10d`) cover the four-event and two-event lists, movement, command truncation and wrapping, a second Enter leaving detail unchanged, and return navigation and dismissal. Ryuzi uses its own name and settings paths, restores the manual-mode footer in place of the comparator's Auto-mode footer, and omits the comparator's `Learn more` link because it has no corresponding documentation link. `All events` is a nonselectable label. Opening the All events view is unmeasured. Settings hook descriptions are read when the panel opens. The shell takes its loaded-plugin hook descriptions at launch before moving the inventory's failures into the shell. `/hooks` suppresses command history. The terminal check verifies zero requests and unchanged workspace and profile contents. The 35-event order and display fields for handler kinds other than command come from static inspection. The replays cover project commands. User, local, plugin and managed rows, timeout and other options, `disableAllHooks`, untrusted workspaces and 80×24 are outside the first fixture's coverage. The comparator shows `Learn more` in the Hooks notice and restores the timed `← for agents` cell on dismissal while its timer is live. Ryuzi omits the cell (`fixtures/extensions/hooks-panel-120x40.json` launch 0 steps 1 and 8 (evidence `38313e63-57de-4bce-a9db-3c90050c0781`), `fixtures/extensions/hooks-panel-120x40.json` `timedRowsObserved` (evidence `3c622792-2ba5-4d75-a3ae-d7f200e024f3`)). At launch the comparator runs a configured SessionStart hook, leaving its log and `session-env` directory. On prompt submission it sends a project UserPromptSubmit hook's output as a success line before the date paragraph in the main request. Those launch and prompt effects are outside the read-only `/hooks` command (`fixtures/extensions/hooks-panel-120x40.json` launch 0 `entriesAfterExit` (evidence `38313e63-57de-4bce-a9db-3c90050c0781`), `fixtures/extensions/project-hooks-and-command-detail-120x40.json` `h2-project` steps 0–1 and `expected` (evidence `343eb7fd-8e57-4a7f-b7a3-59b6de3ee10d`)).
