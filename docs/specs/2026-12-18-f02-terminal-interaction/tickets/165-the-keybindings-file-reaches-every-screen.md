---
id: f02-terminal-interaction/165
type: story
title: "The keybindings file reaches the agents view and the footer, and its faults are logged"
status: ready-for-agent
blocked_by: []
covers: [R57, R58]
areas: [keys/contexts-and-diagnostics]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 165: The keybindings file reaches the agents view and the footer, and its faults are logged

## Outcome

A key that the user rebinds works in the agents view and on a selected footer item too, a fault of the file stands in the debug log, and the table knows the actions that 2.1.358 added. Demo path: bind `ctrl+j` to `agents:nextGroup`, start with `--debug`, misspell another action, and press Ctrl+J in the agents view.

## Why

The ledger of R57 names contexts that read their keys past the action table: the agents view and the selected footer items. The ledger of R58 says that the diagnostics of the file wait for f01-cli-and-print/24, which is done; the code writes none. The strings of 2.1.358 hold three actions that 2.1.337 lacks: `permissionPrompt:denyBlocked`, `permissionPrompt:allowBlockedOnce` and `selection:openLink`, and its changelog gives the first one the key `ctrl+x d` (2.1.353). The first two act on the card of the sandbox, which waits for real confinement after the first release (product-parity/D52), so the table only knows them. Spec: f02-terminal-interaction R57, R58.

## Interfaces

Consumes (exists at this ticket's base):
- The action table, the reader of the keybindings file with its list of faults, and the debug log (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with a keybindings file that rebinds and unbinds keys of the Agents and Footer contexts, `select:next` and `confirm:no`, when the agents view and a footer item that can be selected are used with the old and the new keys, and when the file holds an unknown action, an unknown context, a repeated key, a reserved key and broken JSON with `--debug-file` set, then the screens and the log lines are recorded. The default file that `/keybindings` writes is recorded too. Verify: the new fixture tests/fixtures/terminal/keybindings-everywhere-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each screen, then the rebound keys act, the unbound ones do nothing, and the hints name the key that is bound. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given each fault, then the debug log holds the recorded line under `[keybindings]`, and the screen shows nothing. Verify: a test reads the log.
- [ ] AC4 The table holds the default keys of 2.1.358 as the default file shows them, `ctrl+x d` among them, and the three new actions are known to the file (148 adds `selection:openLink` with its effect; the ticket that lands second keeps the entry of the first). A key whose effect is not built does nothing and does not type. Verify: `every_context_holds_exactly_the_reference_bindings` compares the new default file.
- [ ] AC5 A file of the user that was valid stays valid. Verify: the existing tests of the file pass.
- [ ] AC6 The ledger rows of R57 and R58 cite the fixture and tests. R57's gap loses the agents view and the footer items, and keeps the two keys of the sandbox's card, the panels of plugins, the feedback survey (R39) and each key whose ticket is still open. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: keys/contexts-and-diagnostics.
Touches shared: the agents view of F12.
Out of scope: denying a blocked command or site, which f08-actions-and-tools/25 holds for after the first release, and finding in the agents view (F12).

## Open questions

None.
