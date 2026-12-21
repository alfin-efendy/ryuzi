---
id: f12-background-and-delegated-work/30
type: task
title: "A bounded QuickJS context runs a workflow body"
status: ready-for-agent
blocked_by: []
covers: [R66]
areas: [workflow-runtime]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: A bounded QuickJS context runs a workflow body

## Outcome

An application caller can await a script result without a Provider. Demo path: run a body that awaits a stub, returns its arguments and then repeat in a clean context.

## Why

The Workflow tool needs an isolated execution environment independent of the terminal. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- QuickJS via `rquickjs` 0.15.0 in the CLI and the application boundaries of ADR 0074 (existing).
Produces (exact, because later tickets and the ledger build on it):
- `a bounded workflow context executes a validated async body with JSON arguments and a cancellable host interface`

## Acceptance criteria

- [ ] AC1 Execute strict plain JavaScript with top-level await and return, a fresh context per run and a promise loop that handles delayed host results, exceptions and cancellation. Reference scripts run unchanged after metadata extraction. Verify: unit tests for values, rejection, a delayed callback and no state carried into a second run (`chunk-dy1shxyf.js`, `vBt` and `Zs`).
- [ ] AC2 Expose no module loader, file system, `require`, `process` or `fetch`. Disable string code generation including eval and Function constructors, and WebAssembly. Refuse Math.random, Date.now and Date calls or construction without arguments. Verify: test each operation through the runner, including indirect calls, and a deterministic date with an explicit argument (same chunk, date guards and codeGeneration).
- [ ] AC3 Bound memory and stack and interrupt after 30 seconds without yielding (`co` in the same chunk). Awaiting a host reply does not spend that interval. Verify: tests for a busy loop, excessive allocation, recursion, a yielding script, cancellation and successful reuse of the adapter after failure.
- [ ] AC4 Write an accepted ADR in the form of 0085. Record the engine and version, application port and output adapter, separate highlight.js wrapper, measured costs, chosen memory and stack bounds, interrupt, 524288-byte script bound (`chunk-xs8qwraz.js`, `qP`) and how the context matches the reference VM restrictions. Verify: inspect the dependency direction, bound tests and ADR evidence and run `make docs-check`.

## Test seam

Unit tests behind the application port. Use stub host calls and shortened test deadlines. No comparator launch. Ticket 43 records the public refusals.

## Scope

Owns: workflow-runtime.
Touches shared: engine dependencies, lockfile and application port.
Out of scope: metadata parsing (41), public globals (42), Provider I/O and changes to the highlighter.

## Open questions

None.
