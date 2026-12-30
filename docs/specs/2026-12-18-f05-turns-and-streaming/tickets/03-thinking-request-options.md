---
id: f05-turns-and-streaming/03
type: story
title: "Thinking options choose what a request asks for"
status: cancelled
blocked_by: []
covers: []
areas: [turn/thinking-request]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: Thinking options choose what a request asks for

## Outcome

Cancelled on 2026-12-18 by the final review of the docs-restructure-parity-audit plan: its items are listed once, in f04-provider-access-and-models R38 (ticket f04-provider-access-and-models/22) (product-parity R6).

`--thinking`, `--max-thinking-tokens`, the `alwaysThinkingEnabled` setting and the thinking variables choose whether a request asks for thinking, adaptive or with a token budget, as the reference does. Demo path: run `ryuzi -p --thinking disabled` against the mock Provider and read that the request carries no thinking.

## Why

No fixture records these options, and Ryuzi always asks for adaptive thinking and lists two of the options as hidden only. Spec: f05-turns-and-streaming R4.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `--thinking` with each mode, `--max-thinking-tokens`, the `alwaysThinkingEnabled` setting and each thinking variable, with the thinking field of the request that each sends is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each recorded combination of option, setting and variable, when a print Turn sends its request, then the thinking field of the request equals the recording. Verify: a test at the executable seam compares the fixtures against the requests the mock Provider received.
- [ ] AC3 Given an invalid mode or token count, then stderr and the exit status equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 The ledger row of R4 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received.

## Scope

Owns: turn/thinking-request.
Touches shared: the request builder (the thinking field) and the root parser (two hidden options become real).
Out of scope: how thinking is shown (04) and effort (F04).

## Hints (may be stale)

The reference declares the option in chunk-ht86dyvc.js; the budget rule is in chunk-apeq4vjx.js.

## Open questions

None.
