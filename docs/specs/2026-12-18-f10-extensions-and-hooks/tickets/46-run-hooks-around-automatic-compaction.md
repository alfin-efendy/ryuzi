---
id: f10-extensions-and-hooks/46
type: story
title: "Automatic compaction runs PreCompact, SessionStart and PostCompact"
status: ready-for-agent
blocked_by: [08, 10]
covers: [R9, R13]
areas: [hooks/automatic-compaction]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 46: Automatic compaction runs PreCompact, SessionStart and PostCompact

## Outcome

Hooks can guide the summary and supply context for the next request. Demo path: have PreCompact print `Keep the word alpha.` and inspect the summary request when the window fills.

## Why

The settings reader knows both compaction event names. The automatic summary still runs without them. Spec: [f10-extensions-and-hooks R9 and R13](../spec.md#requirements) and [f07/R37](../../2026-12-18-f07-context-and-memory/spec.md#requirements).

## Interfaces

Consumes (exists at this ticket's base):
- SessionStart with source compact after a manual summary (from 08).
- PreCompact and PostCompact with trigger matching for manual compaction (from 10).
- The automatic summary and boundary of f07-context-and-memory/24 (existing).
Produces:
- The same hook sequence for an automatic boundary, with trigger `auto`.

## Acceptance criteria

- [ ] AC1 Before an automatic summary, the matching PreCompact command receives `trigger: auto` and `custom_instructions: null`. Its stdout `Keep the word alpha.` appears in the last user message of the summary request. A manual-only matcher stays silent. Verify: compare the hook log and mock request with the automatic recording and the opposite matcher case of 10.
- [ ] AC2 After a usable summary, SessionStart receives `source: compact` and the Model ID. PostCompact follows with the same trigger as PreCompact and the raw tagged reply in `compact_summary`. Verify: check one ordered command log across all three events for each trigger. Compare `session_id`, `transcript_path`, `cwd`, `prompt_id` and `hook_event_name` with the recorded stdin.
- [ ] AC3 The first main request after each summary carries `SessionStart:compact hook success: COMPACT_CONTEXT_LINE` once in `messages[4].content[0]`. Verify: compare both request logs and check that the instruction and the context line reach their respective requests.
- [ ] AC4 Automatic hook statuses appear only while the commands run. Manual `/compact` shows PreCompact, its output and PostCompact on rows 20–24. Verify: compare the transient terminal output and settled 120x40 grids in both recordings.
- [ ] AC5 R13 cites manual and automatic proof. R9 gains the automatic case without losing any open resume gaps. Verify: inspect the ledger, run `make docs-index` and `make docs-check`.

## Test seam

Bring `ac2-hooks-tty-120x40.json` and `ac2-hooks-manual-tty-120x40.json` into `tests/fixtures/extensions/`. They are in `fixtures/extensions/` of commit `8d758d63`, which is not in this repository: take them with `git --git-dir` from the bare repository `D:/ryuzi-probes/orchestrator/review-clones.git`. The existing `precompact-hook-120x40.json` there covers manual PreCompact only. Use AS2 and a mock Provider. Compare hook strings and protocol fields under ADR 0046, leaving bundled prompt wording out under ADR 0025.

## Edge cases to pin

Check trigger isolation in both directions. A failed summary creates no successful boundary. The two recordings cover successful commands only.

## Scope

Owns: hooks/automatic-compaction and the comparison across triggers.
Touches shared: the hook adapter and the engine's summary path used before a prompt and between tool rounds.
Out of scope: implementing the manual events a second time, Notification and permission events (10), and changing the compaction threshold.

## Hints (may be stale)

The ordered command log in `79b87bca`, in the same bare repository, complements the separate stdin files in the recordings. Follow the Session hook calls and `driver::Handle` in `crates/ryuzi-engine/src/application/driver.rs` (ADR 0063). Keep terminal rows in the shell and check the shared event order with an engine test.

## Open questions

None.
