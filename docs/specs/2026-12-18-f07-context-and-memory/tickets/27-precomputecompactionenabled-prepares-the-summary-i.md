---
id: f07-context-and-memory/27
type: story
title: "precomputeCompactionEnabled prepares the summary in the background"
status: cancelled
blocked_by: [24]
covers: []
areas: [compaction/precompute]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: precomputeCompactionEnabled prepares the summary in the background

## Outcome

Cancelled on 2027-01-01: R40 is withdrawn (D16 of `../spec.md`), because the reference starts this summary only behind a vendor flag that is off by default. The idle path's own read of the key stays with 26. The number 27 stays with this file. The rest of this file is the text before the cancellation.

With automatic compaction on, `precomputeCompactionEnabled` prepares the summary in the background before it is needed. Demo path: set the key and watch the summary request come before the window fills.

## Why

Nothing records the background summary, and Ryuzi has none. Spec: f07-context-and-memory R40.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). The key `precomputeCompactionEnabled` is in Ryuzi's key-order list only (`crates/ryuzi-engine/src/adapters/output/settings.rs`), with no behaviour.
- Automatic compaction and its window (from 24)
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with the vendor flag `tengu_sepia_moth` seeded as on in the profile's saved flags, when `precomputeCompactionEnabled` is true, false and unset with automatic compaction on, in print mode, with a first reply that reports an input `usage` near the window (the harness's reply builders send 12, so the case writes that reply as its own SSE script), then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/precompute-compaction-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same Turns, then the background request is sent at the recorded point and its summary is used when the window fills. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R40 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Edge cases to pin

- The reference starts a precomputed summary on its default trigger only when the vendor flag `tengu_sepia_moth` is on (default off), automatic compaction is on and `precomputeCompactionEnabled` is not false (chunk-apeq4vjx.js, `QCt()`). With the flag off and no seed, `precomputeCompactionEnabled` has no effect a user or script can see.
- The flag is seeded in the `cachedFeatureFlags` member of the profile's `.claude.json`, as the hints of ticket 31 describe for its own flag, with `CLAUDE_CODE_GB_DISK_CACHE_WHEN_TELEMETRY_OFF` set if needed. If the seeded flag has no effect offline, stop and report before AC2.
- `precomputeArmTokens` is read from the flag settings only, which a desktop host sends (the deferred row of 32), and is not built here.

## Scope

Owns: compaction/precompute.
Touches shared: none.
Out of scope: the host's precompute start (the deferred row of 32), and the idle path's own read of `precomputeCompactionEnabled` (26).

## Open questions

- Does Ryuzi behave as the reference does with `tengu_sepia_moth` on, as spec D15 does for auto-dream, or is R40 withdrawn as the flag-gated item f06 D13 withdrew? The reference's flag defaults off and Ryuzi has no flag service, so a user of the reference without the flag sees no precompute either. The AC1 recording above assumes the first answer. This story waits for the answer, which is the spec's to give.
