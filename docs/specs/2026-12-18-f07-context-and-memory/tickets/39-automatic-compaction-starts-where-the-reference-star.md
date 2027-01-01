---
id: f07-context-and-memory/39
type: story
title: "Automatic compaction starts where the reference starts it"
status: ready-for-agent
blocked_by: []
covers: [R37]
areas: [compaction/threshold]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 39: Automatic compaction starts where the reference starts it

## Outcome

A conversation compacts itself at the same number of tokens as the reference's, before its next request no longer fits. Demo path: set `autoCompactWindow` to 200000, let the mock Provider report 190000 input tokens and see the summary request before the next prompt's.

## Why

Two measured differences stand in the ledger row of R37, and tickets 33, 34 and 36 each leave them out. Spec: [f07-context-and-memory R37](../spec.md#requirements).

- With `autoCompactWindow` at 200000 the reference compacts once a reply reports 190000 input tokens, where Ryuzi waits for 200000 (`AutoCompact::past` in `crates/ryuzi-engine/src/application/chat.rs` takes a chosen window as the threshold). Ryuzi's request can then be refused as too long before it compacts.
- After two rounds of reads in one Turn, the reference's request after the summary carries the earlier round's file again and draws `⎿  Read notes1.txt (1 line)`. Ryuzi's carries none and draws no such row.

Static reading of the reference, which the recording confirms or corrects (chunk-apeq4vjx.js, `dH`, `kKe=13000`): the threshold is the window, less the Model's output reserve (at most 20,000 tokens), less 13,000 tokens, for a chosen window and for the Model's own. A percentage from the percentage variable can only lower it.

## Interfaces

Consumes (exists at this ticket's base):
- The automatic window, the percentage and the enabled state, and the summary request before a prompt and between rounds (existing).
- The attachment of a finished Read after a compaction, `compaction_restores_a_finished_read_as_an_attachment_before_the_next_prompt` (existing).
Produces (exact, because 34 builds on it):
- `the compaction threshold in tokens that the engine reports for the running Model and its settings`

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode, when the mock reports input usage on both sides of the threshold (a window of 200000 from the setting, the same from the variable, the percentage variable beside it, and no chosen window on a Model with a 200000 window and on one with a 1000000 window), then the first count that compacts and the last that does not are recorded for each case. A further case holds two rounds of reads with a compaction between them and a compaction after them, with the request that follows. Verify: the new fixture tests/fixtures/context/auto-compact-threshold-print.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs its cases, then it compacts at the recorded counts and not below them. Verify: a test at the executable seam compares each case.
- [ ] AC3 Given two rounds of reads before the compaction, then the next request carries the files of the recording in its place and form, and the shell draws their rows. Verify: a test at the executable seam compares the request, and the case of `tests/fixtures/context/auto-compact-screen-120x40.json` with two rounds no longer leaves the row out.
- [ ] AC4 Given automatic compaction turned off, or a Model whose window nobody reports, then no summary is requested at any count, as today. Verify: the `auto_compact_print_*` tests stay green.
- [ ] AC5 The ledger row of R37 cites the new fixture and tests and loses both differences from its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 of the root spec against the loopback Provider, whose scripted replies report the `usage`. The row of AC3 is read at AS2, 120x40.

## Scope

Owns: compaction/threshold.
Touches shared: the engine's context reading (34 shows it) and the history after a summary.
Out of scope: the warning row (34), the message for a request that no longer fits (33), the screen after a compaction (36, done) and `/autocompact` (25).

## Hints (may be stale)

The comment in `AutoCompact::past` says that the automatic window reserves the Model's output within a measured scale of 400,000 tokens. Keep that recording as a guard when the formula changes. The changelog of the reference says for 2.1.353 that automatic compaction no longer starts too late with code or non-English text when telemetry is off. That concerns the estimate of messages the Provider has not counted yet, which Ryuzi takes as four bytes for a token.

## Open questions

None.
