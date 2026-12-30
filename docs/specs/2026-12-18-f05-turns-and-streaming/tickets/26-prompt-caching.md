---
id: f05-turns-and-streaming/26
type: story
title: "Prompt cache marks and lifetimes follow promptCacheTtl and the caching variables"
status: cancelled
blocked_by: []
covers: []
areas: [turn/prompt-caching]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: Prompt cache marks and lifetimes follow promptCacheTtl and the caching variables

## Outcome

Cancelled on 2026-12-18 by the final review of the docs-restructure-parity-audit plan: its items are listed once, in f07-context-and-memory R28, R29 and R30 (tickets f07-context-and-memory/18, 19 and 20) (product-parity R6).

Requests mark the conversation for prompt caching with the lifetime that `promptCacheTtl` and the prompt-caching variables choose, and carry no marks when a variable turns caching off. Demo path: run a print Turn with each setting and read the cache marks of the requests.

## Why

Nothing records the setting or the variables, which Ryuzi accepts or ignores without effect. Spec: f05-turns-and-streaming R41.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `promptCacheTtl` set to each allowed value and to an invalid value, and each prompt-caching variable, with the cache marks of the requests of a two-prompt Session is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each recorded setting and variable, then the cache marks (their positions and lifetimes) of every request equal the recording. Verify: a test at the executable seam compares the fixtures against the requests the mock Provider received.
- [ ] AC3 Given a variable that turns caching off, then no request carries a mark. Verify: the same test.
- [ ] AC4 The ledger row of R41 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received.

## Scope

Owns: turn/prompt-caching.
Touches shared: the request builder (the cache marks).
Out of scope: the sub-agent cache lifetime (F12).

## Hints (may be stale)

The existing test is `apps/cli/tests/context.rs::cache_markers_and_fork_history_survive_resume_fork_and_continue`.

## Open questions

None.
