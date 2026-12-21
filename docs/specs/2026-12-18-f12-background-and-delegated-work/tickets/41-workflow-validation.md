---
id: f12-background-and-delegated-work/41
type: task
title: "Read workflow metadata without running the script"
status: ready-for-agent
blocked_by: [30]
covers: [R66]
areas: [workflow-validation]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 41: Read workflow metadata without running the script

## Outcome

A caller can inspect the declared workflow and reject invalid code before launch. Demo path: parse a literal header and reject one containing a call.

## Why

Discovery and approval must inspect the same metadata as execution. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- `a bounded workflow context executes a validated async body with JSON arguments and a cancellable host interface` (from 30)
Produces (exact, because later tickets and the ledger build on it):
- `literal workflow metadata, validated body and distinct validation and compilation failures`

## Acceptance criteria

- [ ] AC1 Parse `export const meta` as the first statement and only as literal data. Require nonempty string name and description. Read title, whenToUse and phases with title, detail and model as in `chunk-619fhr2y.js`, `UP`, `M` and `X`. Verify: unit tests for each field, missing and invalid members, late and computed metadata and a body that must never run during discovery.
- [ ] AC2 Enforce the script limit at the file and inline boundaries. Distinguish the byte check in `chunk-b9n4x7ks.js` (`oen`) from the string length check in `UP` (`qP` is 524288). Reject malformed JavaScript and TypeScript. Verify: boundary and multibyte tests plus separate discovery-only and full body checks.
- [ ] AC3 Keep parse, inline determinism and compile errors distinct. Apply `ZUr` of `chunk-8d7sd4x9.js` and the rewrite checks in `chunk-dy1shxyf.js` (`Ti`, `vBt`). Verify: tests for random and clock calls, dynamic import, with, await using, the reserved `__wRg$` prefix, super writes, ambiguous slash and functions with 1000 and 1001 parameters (`chunk-w22kd6jb.js`, `a5n`). Check corresponding tokens inside inert strings and comments.

## Test seam

Unit tests with no Provider. Carry the failure category to 43 for comparison at the public tool boundary.

## Scope

Owns: workflow-validation.
Touches shared: runner input and compile diagnostics.
Out of scope: tool transport, discovery and approval.

## Open questions

None.
