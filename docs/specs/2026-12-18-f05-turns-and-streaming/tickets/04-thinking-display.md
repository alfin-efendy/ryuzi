---
id: f05-turns-and-streaming/04
type: story
title: "Thinking display options choose how thinking content appears"
status: ready-for-agent
blocked_by: []
covers: [R5]
areas: [turn/thinking-display]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: Thinking display options choose how thinking content appears

## Outcome

`--thinking-display`, the `showThinkingSummaries` setting and `CLAUDE_CODE_THINKING_DISPLAY_UPDATES` choose how thinking content appears in the response and in the transcript. Demo path: run a print Turn with `--thinking-display` and read the recorded difference in the reply.

## Why

No fixture records these, and Ryuzi lists the option as hidden only. Spec: f05-turns-and-streaming R5.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `--thinking-display` with each display, the `showThinkingSummaries` setting and `CLAUDE_CODE_THINKING_DISPLAY_UPDATES`, in print and interactive mode is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each recorded display, when a print Turn replies with a thinking block, then the request's display field and the output equal the recording. Verify: a test at the executable seam compares the fixtures.
- [ ] AC3 Given each recorded setting and variable, when an interactive Turn replies with a thinking block, then the screen equals the recording. Verify: a test at the interactive seam compares the fixtures.
- [ ] AC4 The ledger row of R5 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/thinking-display.
Touches shared: the root parser (one hidden option becomes real).
Out of scope: whether a request asks for thinking (03).

## Hints (may be stale)

The reference declares the option in chunk-ht86dyvc.js.

## Open questions

None.
