---
id: f12-background-and-delegated-work/37
type: story
title: "Rows that wait for a later phase"
status: draft
blocked_by: []
covers: [R17, R21, R60, R69, R72, R86]
areas: [deferred-phase]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 37: Rows that wait for a later phase

## Outcome

The deferred requirements R17, R21, R60, R69 and R72 are built in the server and web-app phase, and R86 in the further platforms phase. Demo path: none until then; the ticket stays a draft.

## Why

The rows wait for Ryuzi's own hosts and for auto permission mode, which the owner made the first item of the server and web-app phase (product-parity/D21). R86 waits for macOS and Linux (product-parity/D16): the reference ignores the launcher on Windows. Spec: f12-background-and-delegated-work R17, R21, R60, R69, R72, R86.

## Interfaces

Consumes (exists at this ticket's base):
- The server and web-app phase, whose first item is auto permission mode, and the further platforms phase; none of them exists yet.
Produces (exact, because nothing builds on it before its phase):
- `deferred rows R17, R21, R60, R69, R72, R86 are built`

## Acceptance criteria

- [ ] AC1 R17: test SubagentHandback with both permission modes auto, either mode different and `RYUZI_DISABLE_SUBAGENT_HANDBACK` set. Apply the remaining offer guards in `chunk-hqqbswma.js` (`H3a`, `Azn`) and `chunk-4zpg8dzx.js` (`rW`, `spawner_mode`). R21: Messages to Sessions on another machine or in the cloud, through Remote Control (`isolatePeerMachines`, the SendMessage `options`); they wait for Ryuzi's own hosts (product-parity/D17, product-parity/D19). R60: `worktree.location`, the folder where the desktop host creates the worktrees of SSH Sessions; it waits for Ryuzi's own desktop app (product-parity/D17). R69: `skipWorkflowUsageWarning`, whose warning auto permission mode shows before a workflow; it waits for auto mode, the first item of the server and web-app phase (product-parity/D21). R72: Server-launched workflow Sessions (`/workflow-launch-exec`, `CLAUDE_WORKFLOW_NAME_ONLY`); `/__remote-workflow` is F14's. They wait for Ryuzi's own server (product-parity/D5, product-parity/D19). R86: `processWrapper` and `RYUZI_PROCESS_WRAPPER`, which wins, as an argument list before the background service, its Sessions and workers; the setting is read from managed, `--settings` and user settings alone; a launcher that is missing, no program or Ryuzi itself refuses the start with the reason, and nothing starts without it; on Windows the value is ignored with a line in the debug log (chunk-btpvrvbq.js, chunk-b0yqd7z6.js). Verify: the tests of the phase that builds them, named when the phase starts.

## Test seam

No test: a draft that waits for its phase. The tests are chosen when the phase's tickets are cut.

## Scope

Owns: deferred-phase.
Touches shared: none.
Out of scope: everything before the phase starts.

## Open questions

- Which tickets of the server and web-app phase carry these rows? Auto permission mode is that phase's first item, so R17 and R69 go with it; the tickets are decided when the phase is planned. R86 goes with the first platform that gets background Sessions.
