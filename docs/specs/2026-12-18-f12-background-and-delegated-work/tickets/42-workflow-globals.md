---
id: f12-background-and-delegated-work/42
type: task
title: "Workflow scripts coordinate asynchronous calls and progress"
status: ready-for-agent
blocked_by: [30]
covers: [R66]
areas: [workflow-globals]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 42: Workflow scripts coordinate asynchronous calls and progress

## Outcome

An unchanged reference script can drive stub agents and return their results. Demo path: hold one pipeline item and observe a sibling finish its next stage.

## Why

Scheduling inside the script must work independently of a live Provider. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- `a bounded workflow context executes a validated async body with JSON arguments and a cancellable host interface` (from 30)
Produces (exact, because later tickets and the ledger build on it):
- `workflow globals with asynchronous agent and child workflow callbacks, progress events and budget reads`

## Acceptance criteria

- [ ] AC1 Supply `args` as a private JSON copy. Bridge `agent(prompt, opts?)` to a promise for text, a structured result or null. Pass `workflow(nameOrRef, args?)` to the child resolver with a name or scriptPath reference. Reject nesting beyond one child level. Verify: unit tests of argument isolation, missing args, both references, results, errors and recursion against `chunk-dy1shxyf.js` (`Zs`, `Zr`, `Mi`, `dn`).
- [ ] AC2 Start all `parallel(thunks)` slots together, settle before returning ordered results and map failed slots to null. Start `pipeline(items, ...stages)` items together. Each stage takes the previous value, original item and index. Stop a slot on null and advance the others independently. Verify: stub tests for reverse completion, rejection, null, invalid thunks and the 4096-item limit on each helper (`dn`, Promise.allSettled and `chunk-w22kd6jb.js` `Qg`).
- [ ] AC3 Route log(message), phase(title) and console log, info, debug, error and warn as in `Zs` and `Qr`. Support setTimeout and clearTimeout and release timers on cancellation. Verify: a test per function, including phase changes, cancelled timers and delayed promise resolution.
- [ ] AC4 Expose budget.total, spent() and remaining() from the host. With no target, total is null and remaining is Infinity. Clamp remaining to zero at exhaustion. Verify: tests with and without a target and a changing spend (`Zs`).

## Test seam

Test the application host interface with controllable promises, logs, timers and usage. No comparator launch. AC1–AC4 reach the tool in 43–46.

## Scope

Owns: workflow-globals.
Touches shared: QuickJS host bindings.
Out of scope: actual worker launches, disk lookup and the F05 budget policy.

## Open questions

None.
