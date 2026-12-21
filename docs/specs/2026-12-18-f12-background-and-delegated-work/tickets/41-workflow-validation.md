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

- [ ] AC1 Read `export const meta` as the first statement, split off the body and never evaluate metadata. Follow `chunk-619fhr2y.js` (`UP`, `z`, `T`, `I`, `G`, `K`, `M`, `X`). Require nonempty string name and description. Keep nonempty string title, string whenToUse and phases with string title and optional string detail and model. Verify: unit tests for comments, objects, arrays, escaped strings, plain templates, negative numbers, booleans, null and optional field filtering. Reject late or computed metadata, calls, interpolation, methods, spread, sparse arrays and keys `__proto__`, `constructor` and `prototype`. Discovery must not execute or require a valid body.
- [ ] AC2 Check the inline string length in UTF-16 units (`UP`) and file bytes (`chunk-b9n4x7ks.js`, `oen`) against 524288 (`chunk-xs8qwraz.js`, `qP`). Give 30 a compile-only entry behind its application port. Check plain JavaScript without executing the body. Preserve top-level await and return. Verify: boundary and multibyte tests, malformed syntax and TypeScript, plus a body with a throwing side effect. Compare the rule and location after `Invalid workflow script:` in Ryuzi’s own words (ADRs 0025 and 0079).
- [ ] AC3 Use a small token scan for the observable checks. For inline determinism match direct noncomputed `Date.now` and `Math.random` member reads and zero-argument `new Date` (`chunk-gwsjqgy4.js`, `ZUr` called by `chunk-8d7sd4x9.js`, `validateInput`). Distinguish computed reads and bare `Date()`, still subject to 30’s runtime guards. Reject dynamic import, `with` statements, `await using` and reserved `__wRg$` identifiers at the validation or compilation stage seen in 43 (`chunk-dy1shxyf.js`, `Ti` and `vBt`). Verify: unit tests for each, including whitespace, intervening comments, inert strings, template text versus expressions, regex literals and lookalike property names. Separate validation from compilation failures.
- [ ] AC4 List three source-only rewrite differences in R66’s gap. The reference checks over 1000 parameters (`chunk-w22kd6jb.js`, `a5n`), writes to super members (`Ti`) and disagreement over division versus a regex (`chunk-5j9ffekg.js`, `ZAo` and `exo`). Ryuzi leaves each to QuickJS. Verify: test 1000 and 1001 parameters, a super write and both slash readings. Record for each whether the engine runs it or refuses it with its own diagnostic. Mark these reference cases read from source and unmeasured. Preserve the ledger state and existing proof.
- [ ] AC5 Add a dated amendment to 30’s ADR in the existing form. Record the literal reader, token checks, compile-only step and limitations of matching a syntax tree without a parser. Keep them behind the same application port (ADR 0074). The engine checks syntax but exposes no tree to extract metadata. Its interrupt handles loops. Verify: inspect the amendment and dependencies for no new crate, second engine or script rewriting. Run `make docs-check`.

## Test seam

Unit tests with no Provider or comparator. The reference uses a literal fast path for discovery and a full parse for normal execution (`UP`). Its tree walks (`chunk-p47dhze5.js`, `parse` and `chunk-td0gwq93.js`, `simple` and `full`) supply `ZUr` and `Ti`. Slash checking needs parser tokens and an independent engine parse (`chunk-d3v31s2z.js`, `a$r` and `Y1o`). Carry the failure category to 43 for comparison at the public tool boundary.

## Scope

Owns: workflow-validation.
Touches shared: runner input and compile diagnostics.
Out of scope: tool transport, discovery and approval.

## Open questions

None.
