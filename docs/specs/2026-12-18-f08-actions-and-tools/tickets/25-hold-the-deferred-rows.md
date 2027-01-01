---
id: f08-actions-and-tools/25
type: story
title: "Hold the deferred rows of actions and tools"
status: draft
blocked_by: []
covers: [R9, R32, R43, R47, R48, R49, R57, R61]
areas: [actions/deferred]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: Hold the deferred rows of actions and tools

## Outcome

The eight deferred rows are held until their phase: the tool memory limit, auto mode, the parked permission dialog, `edit-sandbox-settings`, and the real sandbox with its commands and its card for a blocked site. Demo path: none until one of the phases has begun.

## Why

| Rows | Phase | Reason |
|---|---|---|
| R9 | further platforms phase | a control group exists on Linux only (product-parity/D16) |
| R32 | server and web-app phase, as its first item | auto mode asks a hosted check (product-parity/D21) |
| R43, R49 | server and web-app phase | they serve a remote client and an editor extension (product-parity/D5, D17, ADR 0076) |
| R47, R48, R57, R61 | after the first release | real confinement of commands (product-parity/D52) |

Spec: f08-actions-and-tools R9, R32, R43, R47, R48, R49, R57, R61. What Ryuzi says and does while it has no sandbox is not deferred: 38, 41, 42 and 43 build it.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the phase of each row has begun, when it is built, then each row's behaviour equals its recording. For R32 the phase's first step is a measurement of what the client sends to the hosted check, and an ADR that amends ADR 0025 and ADR 0041 (product-parity/D21), before any auto mode is offered. For R47, R48, R57 and R61 it is an ADR that names the mechanism that confines a command on Windows. Verify: waits for the specs of those phases, which restate this criterion.

## Test seam

No test: a placeholder that holds the deferred rows until their phases exist.

## Edge cases to pin

The cancelled tickets 19, 20 and 39 keep the criteria, the cases of the changelog up to 2.1.358 and the hints for the sandbox. The spec that takes it up answers these first:

- The mechanism on Windows. The reference has two (`chunk-1p5983y6.js`): a Windows account of its own with a filter on its network, and MXC, which needs no set-up, runs PowerShell only and needs Windows 11 24H2 or later.
- What turns it on. The reference has a switch of the vendor and `CLAUDE_CODE_NANKEEN_KESTREL` in front of the `sandbox` settings.
- The computer on which the reference's set-up is recorded, because it asks for administrator rights, creates an account and sets network filters, which the measuring harness must not do.
- The name of the Windows account that Ryuzi creates. The reference's is `ClaudeCodeSandbox`.
- What other families left to the sandbox: the question of `/background` about a command that would lose its network (f12-background-and-delegated-work/119), and HTTP hooks behind a proxy (f10-extensions-and-hooks/56).

## Scope

Owns: actions/deferred.
Touches shared: none.
Out of scope: everything before those phases.

## Open questions

- The specs of the phases named above. The recording of R32 then also covers the tool OtherAgentsCheck of 2.1.358, which only auto mode's server calls.
