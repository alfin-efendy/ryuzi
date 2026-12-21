---
id: f12-background-and-delegated-work/53
type: story
title: "Review and follow a Workflow call in the shell"
status: ready-for-agent
blocked_by: [43, 44, 46]
covers: [R66]
areas: [workflow-shell]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 53: Review and follow a Workflow call in the shell

## Outcome

The user can approve or refuse a script and follow its outcome. Demo path: review a script, allow it and read its completion row.

## Why

The interactive Client must present the Action before execution. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- `Workflow` (from 43)
- `workflow agent calls share a run limit and return their results to the script` (from 44)
- `permission-checked scriptPath reads and Session script persistence` (from 46)
Produces (exact, because later tickets and the ledger build on it):
- `the shell offers Workflow and presents its approval and completion`

## Acceptance criteria

- [ ] AC1 Offer Workflow in the shell. Under a whole-tool allow rule, display the recorded call, launch, progress, completion and failure rows. Verify: AS2 compare 120×40 conhost cells and cursor for an inline script with a held agent, a named call and a thrown error. Compare the corresponding requests and terminal notifications at AS3.
- [ ] AC2 Without an allow rule show the recorded review prompt (`Review dynamic workflow before running` in `checkPermissions`) for inline, named and path inputs. Display the script and choices as captured. Do no work until approval. Verify: record accept, refusal and dismissal separately. Compare the reviewed content, rule suggestions, focus, any saved choice, next request and absence of agent effects after denial (`chunk-8d7sd4x9.js` `checkPermissions` and renderToolUseMessage).
- [ ] AC3 Keep approval tied to the displayed Action. Verify: an AS4 test changes a file during review and checks the executed contents against the approved input from `checkPermissions`. Mark the change during review source-only. Keep any missing F02 action in the gap.
- [ ] AC4 Route the workflow agent’s own question through 38’s permission channel under the inherited Session mode (`chunk-dy1shxyf.js`, `Tt.mode` and `rW`). Workflow approval alone does not grant Write. Verify: AS2 record a preapproved Workflow with a child Write under an ask rule. Compare the question, agent attribution and focus. In separate accept, refuse and dismiss cases check the next child request and file effect at AS3 and AS4. An unanswered question grants nothing.
- [ ] AC5 Add the tests and fixture members to R66 with ticket 53. Keep R66 partial and preserve earlier proof. Name outstanding slices, F10 plugin contributions and any missing F01 Task records or F10 hooks in the gap. Identify source-only cases as unmeasured. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Use an allow rule for Workflow except in permission cases. The mock shares one reply queue. Use interchangeable replies for concurrent requests, compare them as a set and assert order only where the script orders it.

Record the terminal cases above separately. AS2 on conhost. Use the captured keys for each choice. Compare guidance on what is running, where to find results and what the user approved.

## Scope

Owns: workflow-shell.
Touches shared: shell tool list, permission dialog and Task rendering.
Out of scope: new F02 keybinding actions, auto permission mode and the run browser (32).

## Open questions

None.
