---
id: f07-context-and-memory/25
type: story
title: "/autocompact and --autocompact set how full the context gets"
status: ready-for-agent
blocked_by: [24]
covers: [R38]
areas: [compaction/automatic]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: /autocompact and --autocompact set how full the context gets

## Outcome

`/autocompact` and `--autocompact` set how full the context gets before it is summarized, `auto` or at least 100k tokens. Demo path: run `ryuzi --autocompact 150000` and read the point at which it summarizes.

## Why

Nothing records the command or the option, and Ryuzi lists the command and shows the option in help only. Spec: f07-context-and-memory R38.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand, where `--autocompact` is parsed and shown in help and `/autocompact` is listed (existing).
- Automatic compaction and its window: before a main request, when the context has reached the window, Ryuzi sends the summary request of `/compact` and starts the main request with the summary (from 24)
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md` and `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when `--autocompact` is given at launch and `/autocompact` is run in the shell and in print mode (`-p "/autocompact 150000"`), then the observations are recorded in a new fixture. The values are `auto`, `100k`, `500k`, `200000`, `200`, `99k`, a bad value such as `abc`, and no value. Each case records the screen rows or stdout, stderr, the exit status, the setting the command writes, and, for a valid value, the point at which the summary request is sent. Verify: the new fixture tests/fixtures/context/autocompact-command-120x40.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases, then the command's screen, its refusal, the written setting and the summary point equal the recording. The refusal of a value other than `auto` or at least 100k tokens is a short functional text on the screen or on stderr and is compared character for character. Verify: a test at the shell seam compares the fixture, and one at the executable seam compares the print cases.
- [ ] AC3 The ledger row of R38 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40 (ADR 0001), observed through the screen, with the mock Provider recording what is sent. The existing tests of the area stay as guards.

## Scope

Owns: compaction/automatic.
Touches shared: none.
Out of scope: automatic compaction itself (24), and the compaction settings that a desktop host sends (`autoCompactOfferAnswer`, `autoCompactRaisedForLoad`, deferred as R41).

## Edge cases to pin

- The reference refuses a bad `--autocompact` value at launch with the message "It must be 'auto', or at least 100k (e.g. 500k, 200000, or 200 as shorthand)" (static reading, chunk-ht86dyvc.js). The recording gives the whole stderr text and the exit status.
- The reference registers `/autocompact` twice, an interactive screen and a print-mode command (chunk-apeq4vjx.js: `isEnabled:()=>!pe()` and `isEnabled(){return pe()||Wn()}`). Both are recorded.

## Hints (may be stale)

The option is `--autocompact <auto|tokens>` with the help text "Auto-compact window size (auto, or at least 100k tokens)", and the command's argument hint is `[auto|<tokens>]`.

## Open questions

None.
