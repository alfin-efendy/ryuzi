---
id: f01-cli-and-print/37
type: story
title: "Recalled memories write memory_recall in stream-json"
status: draft
blocked_by: []
covers: [R35]
areas: [stream/memory-recall]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 37: Recalled memories write memory_recall in stream-json

## Outcome

A stream-json run that recalls saved memories for a prompt names them in a record. Demo path: seed two memories, ask for one of them in stream-json print, and read `system/memory_recall`.

## Why

The reference writes `{type: "system", subtype: "memory_recall", mode: "select", memories: [{path, scope}], uuid, session_id}` when memories were selected for the prompt, and not when a tool read them (chunk-nnhbb6n2.js). The transcript's notice `memory_saved` stays off stdout. Ryuzi has no auto memory yet. Spec: f01-cli-and-print R35.

## Interfaces

Consumes (exists at this ticket's base):
- The memories that are recalled for a prompt, which f07-context-and-memory/30 and f07-context-and-memory/41 build.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode with stream-json output and two seeded memories, when a prompt recalls one, both and none, when a Read opens a memory file, and when the Model saves one, then every record is recorded with its keys in order. Verify: the new fixture tests/fixtures/print/stream-json-memory-records.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each case, then Ryuzi's `memory_recall` record has the recorded members and place, and no `memory_saved` record stands in the stream. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given json or text output, or auto memory turned off, then no such record is written. Verify: the same test.
- [ ] AC4 The ledger row of R35 cites the fixture and tests and loses this part of its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 of the root spec against the mock Provider.

## Scope

Owns: stream/memory-recall.
Touches shared: none.
Out of scope: the memories themselves and the rows that the shell draws (F07).

## Open questions

- Waits for f07-context-and-memory/30 and f07-context-and-memory/41. The ticket set cannot hold an edge to another spec. This ticket becomes `ready-for-agent` once both are done. Nothing else is open.
