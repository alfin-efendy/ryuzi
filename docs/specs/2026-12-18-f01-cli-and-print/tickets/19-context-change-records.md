---
id: f01-cli-and-print/19
type: story
title: "Print writes the user summary after a successful compaction"
status: ready-for-agent
blocked_by: []
covers: [R35]
areas: [stream/context-records]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: Print writes the user summary after a successful compaction

## Outcome

A script sees the summary that follows `system/compact_boundary` on stdout (R35). Demo path: trigger automatic compaction after a tool result and read the `user` record before the Turn continues.

## Why

Automatic compaction is available from f07-context-and-memory/24. `tests/fixtures/context/compact-boundary-records.json` pins the boundary. The comparisons in `apps/cli/tests/print.rs` select status and boundary records, so they cannot detect an omitted summary. R20 covers tool results and R25 covers replay of stdin. R35 owns this summary (D18).

## Interfaces

Consumes the successful compaction and summary from the engine and the print writer in `apps/cli/src/adapters/input/print/records.rs`. Pass the summary of that compaction to the writer once. Keep the Session journal and the next Model request intact. No other ticket consumes a new interface.

## Acceptance criteria

- [ ] AC1 Record first in tests/fixtures/print/stream-json-compact-summary.json. Use the automatic compaction after a tool result in `apps/cli/tests/print.rs::auto_compact_print_after_tool_result`. Give the mock summary a distinct marker. Record success, exhausted summary failure and a Turn below the threshold, without `--replay-user-messages`. Keep stderr, exit status and the ordered stdout records, including every `user` record. Record a run with plan text in the Session as a snapshot control. If no plan is available, name that gap in `coverage`. Verify: check these cases in the fixture.
- [ ] AC2 For success, record the complete summary envelope, nested `message` keys, role, content representation, marker and order relative to the boundary and next reply. Pin presence, values or absence of `parent_tool_use_id`, `session_id`, `uuid`, `timestamp`, `isSynthetic`, `isReplay` and any additional fields. Check identifier relationships across the sequence. Compare the summary facts and marker using Ryuzi's own Provider prose (ADR 0025, ADR 0079). Verify: read the success case in the AC1 fixture.
- [ ] AC3 In `apps/cli/tests/print.rs` compare AC1 and AC2 without filtering out user messages. Expect one summary per successful boundary and none on failure or without compaction. If the recording differs, match its count, fields and position for each case. Keep tool results distinct. Compare `file_snapshot` separately from stdout using the saved Session after exit. If the recording has only a saved entry or none, assert no such stream record. Match any recorded stdout entry exactly. Verify: run `./tools/test/test.ps1 --test print auto_compact_print`.
- [ ] AC4 Name the new tests under the `auto_compact_print` prefix. Keep the existing status sequence, boundary metadata, journal and subsequent request checks passing. Verify: run `./tools/test/test.ps1 --test print auto_compact_print`.
- [ ] AC5 In `../ledger.md` keep R35 `partial` with the new fixture and test alongside the existing proof. Keep `memory_recall` and `memory_saved` open for f07-context-and-memory/30. Name any case AC1 did not reach. Verify: run `make docs-index` and `make docs-check`.

## Test seam

Use the executable at AS1 with a fresh profile, piped stdin, separate stdout and stderr, and the loopback mock Provider. This ticket records the comparator. Follow the stock probe harness in `TASK-HEADER.md` for Claude Code 2.1.337. Use a dummy key and no sign-in. Keep raw captures outside the repository.

Use the fixture fields of `tests/fixtures/extensions/stop-hook-print.json`. Keep the build, evidence ID, conditions, argv, normalizations and coverage. Record stream-json with `-p --output-format stream-json --verbose`. Preserve record order, key order, types, values and omissions. Mask changing paths, identifiers and times consistently across records. Report the case file, command and build pin.

## Scope

Owns summary output and the snapshot comparison.
Out of scope: compaction policy, memory selection and storage (F07). Ticket 15 owns status. `instruction_size_warning` and `file_attachments_missing` follow D19 and D20.

## Hints (may be stale)

In chunk-nnhbb6n2.js:24 the loop yields `compact_metadata:wWo(h.compactMetadata)` and forwards messages with `yield _e(h)`. In chunk-zm3v3y1y.js:8 `Ren` reads `e.isCompactSummary`. Record the emitted fields before choosing how to serialize them. In chunk-apeq4vjx.js:2474 `qLi` saves plan text via `await Mv([g]` when a plan exists. A run without a plan cannot prove what the snapshot contains.

## Open questions

None.
