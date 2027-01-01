---
id: f07-context-and-memory/26
type: story
title: "An idle or expired Session compacts before its next message"
status: ready-for-agent
blocked_by: [20, 24]
covers: [R39]
areas: [compaction/idle]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: An idle or expired Session compacts before its next message

## Outcome

A long conversation is compacted while the Session is idle, or before the first message of a resume whose prompt cache expired, unless `idleCompaction` is false. After a long idle time the shell also offers the `/clear` hint. Demo path: run the shell with a 1-hour cache lifetime and a small `RYUZI_IDLE_COMPACT_MIN_TOKENS`, leave a long Session idle until the timer fires, and read the summary request and the `Compacted while idle, before the prompt cache expired` notice.

## Why

Nothing records idle compaction, and Ryuzi has none. Spec: f07-context-and-memory R39. The surface list gives `idleCompaction`, `precomputeCompactionEnabled` (read by the idle path), `CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS`, `CLAUDE_CODE_IDLE_THRESHOLD_MINUTES` and `CLAUDE_CODE_IDLE_TOKEN_THRESHOLD` to R39.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). The keys `idleCompaction` and `precomputeCompactionEnabled` are in Ryuzi's key-order list only (`crates/ryuzi-engine/src/adapters/output/settings.rs`), with no behaviour.
- The summary request of automatic compaction (from 24)
- The 1-hour prompt cache lifetime that `promptCacheTtl` and `RYUZI_PROMPT_CACHE_TTL` select (from 20)
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the cases below run, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/idle-compaction-print.json exists and `make docs-check` accepts it. The cases are:
  - Interactive at 120x40, with a 1-hour cache lifetime (`CLAUDE_CODE_PROMPT_CACHE_TTL` set to `1h`), `CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS` set to `100000`, a first reply that reports at least 100000 input tokens in its `usage` (the harness's reply builders send 12, so the case writes that reply as its own SSE script), and the case left idle until the timer fires. The reference arms the timer at 90% of the cache window, so one case takes about 54 minutes. The same case with `idleCompaction` false, with `precomputeCompactionEnabled` false, with a 5-minute lifetime, and with a context below the minimum.
  - Print mode with `--resume` of a Session whose last reply is older than its cache lifetime, with `idleCompaction` true and false, seeded by the case's `prepare` function.
  - The first interactive case again with 250,000 tokens of tool definitions and instruction files, so that the summary frees little, left idle a second time after one more prompt.
  - Interactive at 120x40 with `CLAUDE_CODE_IDLE_THRESHOLD_MINUTES` set to a small number and `CLAUDE_CODE_IDLE_TOKEN_THRESHOLD` set below and above the context size, for the idle `/clear` hint.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases, then each summary request is sent or not as recorded, the notice texts equal the recorded ones, and the `/clear` hint shows or not as recorded. Verify: a test at the executable seam and one at the shell seam compare the fixture.
- [ ] AC3 Given a controllable clock, when a Session with a 1-hour lifetime has been idle for 90% of that lifetime, then the idle summary starts, and it does not start at 89%, with a 5-minute lifetime, below the minimum, or when the timer fires more than 60000 ms late or after the cache lapsed. Verify: a unit test of the idle timer with a fake clock. It stands in for the 54-minute case when the harness cannot hold a case that long; the fixture's coverage then names that case as unrecorded.
- [ ] AC4 Given an idle summary that freed almost nothing, when the Session is idle again, then no second summary is sent, as recorded. 2.1.353 repaired idle compaction "repeating after every pause, while freeing almost nothing, in sessions with many tools or large instruction files". What counts as little is what the recording shows. Verify: a unit test of the idle timer with a fake clock, and the test of AC2.
- [ ] AC5 Given `idleCompaction` set to false, when a long Session is idle and when it is resumed after its cache expired, then no summary is sent and the next request holds the whole conversation, also when a summary was written before the setting changed. 2.1.349 repaired a summary "on your return after you had turned idle compaction off". Verify: a test at the executable seam reads the request.
- [ ] AC6 The ledger row of R39 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The idle timer and the hint are observed at AS2 on conhost at 120x40 (ADR 0001). The existing tests of the area stay as guards.

## Edge cases to pin

- The reference arms the idle timer only for an attended Session with a 1-hour cache lifetime; with a 5-minute lifetime or in an unattended run it returns `not_one_hour` or `unattended` and does nothing (chunk-apeq4vjx.js, class `opo`).
- The minimum is `CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS` with a floor of 100000 and a default of 200000. Ryuzi reads it as `RYUZI_IDLE_COMPACT_MIN_TOKENS` (ADR 0004).
- The idle path also needs automatic compaction on (R37) and `precomputeCompactionEnabled` not false; with the setting false it returns `precompute_compaction_off`.
- The four notices are short functional texts and keep their words: `Compacted while idle, before the prompt cache expired`, `Compacted using a summary written while you were away`, `Compacted because the prompt cache expired, using a summary written earlier` and `Resumed from a summary to save usage`. Each is followed by the hint to turn it off with `"idleCompaction": false` in the settings file; the separator and the file's name come from the recording, with the file name of ADR 0026.
- The idle `/clear` hint defaults to 75 minutes and 100000 tokens (`CLAUDE_CODE_IDLE_THRESHOLD_MINUTES`, `CLAUDE_CODE_IDLE_TOKEN_THRESHOLD`, read as `RYUZI_IDLE_THRESHOLD_MINUTES` and `RYUZI_IDLE_TOKEN_THRESHOLD`) and reads `new task? /clear to save <n> tokens`.
- On a resume after a cache expiry, the reference compacts only with a summary prepared earlier (`precomputedOnly`), and it prepares one in the background only when the vendor flag `tengu_sepia_moth` is on (chunk-apeq4vjx.js, `QCt()`). That flag defaults off. The resume cases are recorded with no vendor flag seeded, and Ryuzi follows what the recording shows. Ryuzi has no flag service and treats that flag as off, so R40 is withdrawn (f07 D16) and Ryuzi prepares no summary of that kind.

## Scope

Owns: compaction/idle.
Touches shared: the settings reader (two keys), the Turn loop's summary start (from 24).
Out of scope: automatic compaction (24), the background summary and its setting's own effect (27), and `CLAUDE_CODE_SLEEP_COMPACT` and `CLAUDE_CODE_SLEEP_COMPACT_AFTER_MS`, which the reference reads only for remote sessions (chunk-1wzcrj48.js: `CLAUDE_CODE_REMOTE` with `byoc`), which no harness run reaches.

## Hints (may be stale)

The idle timer is the class `opo` and its notices are in chunk-apeq4vjx.js. The `/clear` hint is in chunk-7efwbsvy.js (`CLAUDE_CODE_IDLE_THRESHOLD_MINUTES`). The idle setting is read as `kd("idleCompaction",!0)` in chunk-xprtf9ga.js.

## Open questions

None.
