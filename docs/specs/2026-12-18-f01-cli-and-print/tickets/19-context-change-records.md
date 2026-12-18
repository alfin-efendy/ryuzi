---
id: f01-cli-and-print/19
type: story
title: "Print writes the context change records"
status: draft              # waits for the answers under Open questions
blocked_by: []
covers: [R35]
areas: [stream/context-records]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: Print writes the context change records

## Outcome

A print run whose conversation is compacted writes the `system/compact_boundary` record on stdout, as the reference does. The ledger row of R35 says, for each of the other five records (`instruction_size_warning`, `memory_recall`, `memory_saved`, `file_attachments_missing`, `file_snapshot`), whether the reference writes it on the stdout of a print run the probe harness can make. Ryuzi writes `compact_boundary` to the Session journal only today. Demo path: compact the conversation of a print run and read the boundary record on stdout.

## Why

No stream-json fixture records these records. Spec: f01-cli-and-print R35. Reading the reference shows what each one needs.

- `compact_boundary`: the print loop writes `{type, subtype, uuid, compact_metadata, logical_parent_uuid?}` when the conversation compacts (chunk-nnhbb6n2.js offset 87329). Ryuzi has no compaction in print mode at this ticket's base: it has no automatic compaction, and its print mode runs no slash command. `f07-context-and-memory/24` builds automatic compaction in print and interactive mode.
- `instruction_size_warning`: written only when the vendor's flag `tengu_jolly_aurora` (default off) is on (chunk-hmb9b88s.js offset 45916). No option, variable or setting turns a flag on locally, as `f06-sessions-and-history` D13 found for another flag. The reference writes none.
- `memory_recall`: written when a `relevant_memories` attachment reaches the print loop (chunk-nnhbb6n2.js offset 89590). Ryuzi has no code for that attachment.
- `memory_saved`: built by `f9r` for the screen's "Saved N memories" row (chunk-apeq4vjx.js offset 6342766). No print writer was found.
- `file_attachments_missing`: reports files that a remote client attached and the bridge did not store (chunk-f1eyh2mj.js offset 25831). ADR 0076: remote capabilities wait for Ryuzi's own hosts.
- `file_snapshot`: saved to the Session file with the plan text by `qLi` (chunk-apeq4vjx.js offset 4634087), and read back for rewind. No print writer was found.

## Interfaces

Consumes (exists at this ticket's base):
- The print record writer in `apps/cli/src/adapters/input/print/records.rs` (existing).
- The Session journal's `compact_boundary` entry (existing, `crates/ryuzi-engine/src/adapters/output/journal.rs`).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.337 run through the probe harness, when a print run with `--output-format stream-json --verbose` compacts its conversation (by the `/compact` prompt or by reaching the window, whichever the harness can run), and a run starts with an instruction file over the size limits, then the stdout of every run is recorded in a new fixture under `tests/fixtures/print/`, and the fixture lists each of the six subtypes as written or not written on stdout, with the reason for each that no run produced. Verify: manual: the fixture exists and `make docs-check` accepts it, and the pull request names the cases and the reference build.
- [ ] AC2 Given that fixture, when the same print run compacts its conversation in Ryuzi, then stdout holds a `system/compact_boundary` record equal in keys and order to the recorded one, with `{sessionId}` and `{uuid1}` placeholders as the existing stream-json tests use. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R35 in `ledger.md` names the new test as proof. Its gap names each of the other five subtypes that the fixture lists as not written, with its reason. Verify: `make docs-check` prints no failure for the family folder's ledger, and the row's text names each subtype.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`. Guard: the journal still holds the `compact_boundary` entry of a compaction, as the existing tests `apps/cli/tests/terminal_compaction.rs` and `apps/cli/tests/terminal_sessions.rs` show.

## Scope

Owns: stream/context-records.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: how context is compacted or remembered, which belongs to F07. The summarization request is F07's.

## Hints (may be stale)

The comparator's source is in `D:\Documents\repo\reference\claude-code-2.1.337\modules`; search single files. The harness rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`. The existing stream-json tests are in `apps/cli/tests/stream_json.rs`.

## Open questions

- `compact_boundary` needs a compaction in print mode, which `f07-context-and-memory/24` builds. This ticket starts after that ticket is done. The ticket set cannot hold an edge to another spec.
- R35 lists `instruction_size_warning` as `in`, and the reference writes it only behind an off-by-default vendor flag. `file_attachments_missing` is a remote record. The spec owner decides whether they move to a `not-copied` or `deferred` row, as `f06-sessions-and-history` D13 did for its flag.
