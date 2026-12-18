---
id: f07-context-and-memory/24
type: story
title: "The conversation compacts itself when the context fills"
status: in-progress
blocked_by: []
covers: [R37]
areas: [compaction/automatic]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: The conversation compacts itself when the context fills

## Outcome

The conversation compacts itself when the context fills, at the window that the settings, the environment variables and the Model give, unless automatic compaction is off. Demo path: fill a small window with the mock Provider and watch the summary request.

## Why

Nothing records automatic compaction, and Ryuzi has none. Spec: f07-context-and-memory R37.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand, including `/compact` and its summary request (existing, R35).
Produces (exact, because 25, 26 and 27 build on it):
- Automatic compaction and its window: before a main request, when the context has reached the window, Ryuzi sends the summary request of `/compact` and starts the main request with the summary. The window comes from `autoCompactWindow`, `RYUZI_AUTO_COMPACT_WINDOW`, `RYUZI_MAX_CONTEXT_TOKENS`, `RYUZI_AUTOCOMPACT_PCT_OVERRIDE` and the Model's own window, as recorded.
- The summary request of automatic compaction, which is the summary request of `/compact`.
- Automatic compaction is off when `autoCompactEnabled` is false or `DISABLE_AUTO_COMPACT` is set, as recorded.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md` and `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the context reaches the window, then the observations are recorded in a new fixture. The cases are in print mode and interactive at 120x40: the window set by `autoCompactWindow`, by `CLAUDE_CODE_AUTO_COMPACT_WINDOW`, by `CLAUDE_CODE_MAX_CONTEXT_TOKENS` and by `CLAUDE_AUTOCOMPACT_PCT_OVERRIDE`; and automatic compaction off by `autoCompactEnabled` false, by `DISABLE_AUTO_COMPACT` and by `DISABLE_COMPACT`. Each case records the requests in order, the screen rows 28 to 40 after every step, and what the next request starts with. Verify: the new fixture tests/fixtures/context/auto-compact-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same Turns under its names, then the summary request is sent at the recorded point and the next request starts with the summary, as for `/compact`. The names are `RYUZI_AUTO_COMPACT_WINDOW`, `RYUZI_MAX_CONTEXT_TOKENS` and `RYUZI_AUTOCOMPACT_PCT_OVERRIDE` for the three `CLAUDE_` variables, `autoCompactWindow` and `autoCompactEnabled` unchanged, and `DISABLE_AUTO_COMPACT` and `DISABLE_COMPACT` unchanged (ADR 0004). With a comparator's `CLAUDE_` name set instead, the Turns run as with no variable. Verify: a test at the executable seam compares the fixture, and a second case of the same test sets the comparator's name.
- [ ] AC3 Given automatic compaction is off in each way of AC1 that the recording shows turns it off, when the context fills, then nothing is summarized, as recorded, and in each way that the recording shows leaves it on, the summary is sent. Verify: the same test.
- [ ] AC4 The ledger row of R37 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards. The screen is observed at AS2.

## Scope

Owns: compaction/automatic.
Touches shared: none.
Out of scope: `/autocompact` (25), idle compaction (26), the background summary (27), and the stream records that compaction writes (`system/status`, `system/compact_boundary`), which are F01's (f01/R35).

## Hints (may be stale)

Risk medium: it changes the Turn loop, which F05 owns.

An earlier measurement of this area exists outside the repository, with working cases: `D:/ryuzi-probes/orchestrator/stock/n111` and `n112` (`RESULT.md` and `driver/cases_ac2.py`). It found that the mock's replies report 12 input tokens, so the window is reached through `CLAUDE_AUTOCOMPACT_PCT_OVERRIDE` and long texts that the reference estimates, and that a model with a window of 1,000,000 tokens also needs `CLAUDE_CODE_AUTO_COMPACT_WINDOW`. It also found that the summary runs before the next main request, not between a tool call and its result. Use it as a start, and record the fixture again under the measuring rules.

## Open questions

None.
