---
id: f12-background-and-delegated-work/37
type: story
title: "Rows that wait for a later phase"
status: draft
blocked_by: []
covers: [R17, R21, R35, R60, R69, R72, R86, R88]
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

The deferred requirements R17, R21, R35, R60, R69 and R72 are built in the server and web-app phase, and R86 and R88 in the further platforms phase. Demo path: none until then; the ticket stays a draft.

## Why

The rows wait for Ryuzi's own hosts and for auto permission mode, which the owner made the first item of the server and web-app phase (product-parity/D21). R86 and R88 wait for macOS and Linux (product-parity/D16): the reference ignores the launcher on Windows, and tmux and iTerm2 do not exist there. Spec: f12-background-and-delegated-work R17, R21, R35, R60, R69, R72, R86, R88.

## Interfaces

Consumes (exists at this ticket's base):
- The server and web-app phase, whose first item is auto permission mode, and the further platforms phase; none of them exists yet.
Produces (exact, because nothing builds on it before its phase):
- `deferred rows R17, R21, R35, R60, R69, R72, R86, R88 are built`

## Acceptance criteria

- [ ] AC1 R17: test SubagentHandback with both permission modes auto, either mode different and `RYUZI_DISABLE_SUBAGENT_HANDBACK` set. Apply the remaining offer guards in `chunk-hqqbswma.js` (`H3a`, `Azn`) and `chunk-4zpg8dzx.js` (`rW`, `spawner_mode`). R21: Messages to Sessions on another machine or in the cloud, through Remote Control (`isolatePeerMachines`, the SendMessage `options`); they wait for Ryuzi's own hosts (product-parity/D17, product-parity/D19). R35: the Poll tool with its three variables, for a Session whose host queues events for it (chunk-tf66pe1g.js, `qA`), and its result records (F01). A recording shows that a local run has no such tool (ticket 14). R60: `worktree.location`, the folder where the desktop host creates the worktrees of SSH Sessions; it waits for Ryuzi's own desktop app (product-parity/D17). R69: `skipWorkflowUsageWarning`, whose warning auto permission mode shows before a workflow; it waits for auto mode, the first item of the server and web-app phase (product-parity/D21). R72: Server-launched workflow Sessions (`/workflow-launch-exec`, `CLAUDE_WORKFLOW_NAME_ONLY`); `/__remote-workflow` is F14's. They wait for Ryuzi's own server (product-parity/D5, product-parity/D19). R86: `processWrapper` and `RYUZI_PROCESS_WRAPPER`, which wins, as an argument list before the background service, its Sessions and workers; the setting is read from managed, `--settings` and user settings alone; a launcher that is missing, no program or Ryuzi itself refuses the start with the reason, and nothing starts without it; on Windows the value is ignored with a line in the debug log (chunk-btpvrvbq.js, chunk-b0yqd7z6.js). R88: a teammate in a pane of tmux or iTerm2 (chunk-8w67w3pp.js). The lead launches a shell with the options of R63, `--parent-session-id` and `--lead-verify-key`, which Ryuzi takes and drops today. Both read and write the inboxes and the roster of the team, with the names that reach nobody (`main`, `*`, a sub-agent's ID). A notice of idleness, a plan approval and a shutdown go the same way, and the teammate takes only what the lead's key has signed. `auto` takes a pane inside such a terminal and says when it cannot. Left, `/background` and `/tui` in a pane keep the team (2.1.347). Verify: the tests of the phase that builds them, named when the phase starts.

## Test seam

No test: a draft that waits for its phase. The tests are chosen when the phase's tickets are cut.

## Scope

Owns: deferred-phase.
Touches shared: none.
Out of scope: everything before the phase starts.

## Open questions

- Which tickets of the server and web-app phase carry these rows? Auto permission mode is that phase's first item, so R17 and R69 go with it; the tickets are decided when the phase is planned. R86 goes with the first platform that gets background Sessions, and R88 with the first that has tmux.
