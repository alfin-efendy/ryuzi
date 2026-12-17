---
id: f12-background-and-delegated-work/37
type: story
title: "Deferred to the server and web-app phase and after the daily core"
status: draft
blocked_by: []
covers: [R21, R60, R69, R72]
areas: [deferred-phase]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 37: Deferred to the server and web-app phase and after the daily core

## Outcome

The deferred requirements R21, R60, R69, R72 are built when their phase starts. Demo path: none until then; the ticket stays a draft.

## Why

The rows wait for Ryuzi's own hosts and for auto permission mode. Spec: f12-background-and-delegated-work R21, R60, R69, R72.

## Interfaces

Consumes (exists at this ticket's base):
- The server and web-app phase and auto permission mode, which do not exist yet.
Produces (exact, because nothing builds on it before its phase):
- `deferred rows R21, R60, R69, R72 are built`

## Acceptance criteria

- [ ] AC1 R21: Messages to Sessions on another machine or in the cloud, through Remote Control (`isolatePeerMachines`, the SendMessage `options`); they wait for Ryuzi's own hosts (product-parity/D17, product-parity/D19). R60: `worktree.location`, the folder where the desktop host creates the worktrees of SSH Sessions; it waits for Ryuzi's own desktop app (product-parity/D17). R69: `skipWorkflowUsageWarning`, whose warning auto permission mode shows before a workflow; it waits for auto mode (product-parity/D21). R72: Server-launched workflow Sessions (`/workflow-launch-exec`, `CLAUDE_WORKFLOW_NAME_ONLY`); `/__remote-workflow` is F14's. They wait for Ryuzi's own server (product-parity/D5, product-parity/D19). Verify: the tests of the phase that builds them, named when the phase starts.

## Test seam

No test: a draft that waits for its phase. The tests are chosen when the phase's tickets are cut.

## Scope

Owns: deferred-phase.
Touches shared: none.
Out of scope: everything before the phase starts.

## Open questions

- Which tickets of the server and web-app phase and of auto permission mode carry these rows? Decided when those phases are planned.
