---
id: f01-cli-and-print/31
type: story
title: "The result of a print run holds the whole answer"
status: ready-for-agent
blocked_by: []
covers: [R19]
areas: [print/result-text]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: The result of a print run holds the whole answer

## Outcome

`result` in json and stream-json, and stdout in text, hold all of the Model's answer, and a run whose background work starts another Turn keeps the earlier answers in `earlier_results`. Demo path: let the mock Provider answer with two text blocks around a thinking block. Both texts are in `result`.

## Why

Two entries of the changelog change what a delivered result holds. 2.1.352: "Fixed `claude -p` results holding only the last part of Claude's answer, or nothing when the reply ends in thinking". 2.1.353: "Added `earlier_results` to `claude -p --output-format json`: the answers of earlier turns, when background work starts another turn". Spec: f01-cli-and-print R19.

Ryuzi writes `reply.text`, which joins the text blocks of the last reply without a separator (`apps/cli/src/adapters/input/print.rs`, `crates/ryuzi-engine/src/domain/turn.rs`). It does not lose a text before a thinking block. What stands between two blocks in the reference, and whether a text before a tool call counts, is not known. When a background command's end starts another Turn, the earlier answer is lost.

## Interfaces

Consumes (exists at this ticket's base):
- The result object of a print run and the Turns that the end of background work starts (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode with text, json and stream-json output, when the mock replies with two text blocks, with text and then thinking, with thinking alone, with text before a tool call and text after it, and with a background sub-agent whose end starts one further Turn and then a second one, then stdout and the result objects with their keys in order are recorded. Verify: the new fixture tests/fixtures/print/result-text-and-earlier-results.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each reply of the fixture, then `result` and the text output equal the recording, the separators included. Verify: a test at the executable seam compares each case, and it also runs against the Chat Completions and Responses adapters with the same content.
- [ ] AC3 Given background work that starts another Turn, then the json result holds `earlier_results` in the recorded place, with the recorded form and order. Given no further Turn, then the key is there or absent as recorded. Verify: a test at the executable seam with a background sub-agent.
- [ ] AC4 The stream-json output writes one result for each Turn as before. Verify: the existing tests of `tests/fixtures/background/bg-start-1-print.json` pass.
- [ ] AC5 The ledger row of R19 has the state `delivered` again with the new fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 of the root spec against the mock Provider.

## Edge cases to pin

- An empty text block between two texts.
- A reply that reached the output limit and was continued by a follow-up request.

## Scope

Owns: print/result-text.
Touches shared: the reply's text in the engine, which the Session title and the sub-agent report read too.
Out of scope: `structured_output` (32), and the result of a run that changed to the fallback Model after text had arrived. Ryuzi never changes the Model then (ADR 0009, ADR 0034).

## Open questions

None.
