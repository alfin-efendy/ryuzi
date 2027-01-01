---
id: f01-cli-and-print/32
type: story
title: "Structured output holds beside an agent's tool list and background work"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [print/structured-output-cases]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: Structured output holds beside an agent's tool list and background work

## Outcome

`--json-schema` returns its output also when the run uses an agent with its own tool list, and when background work is still running as the output is accepted. Demo path: run `ryuzi -p --json-schema <schema> --agent reader` with an agent whose `tools` names only `Read`. The result has `structured_output`.

## Why

The changelog fixes two cases. 2.1.354: "`claude -p --json-schema` returning no structured output when `--agent` names an agent with a `tools` list". 2.1.353: "`structured_output` missing ... when background work or another session's message started a later turn". Spec: f01-cli-and-print R22.

Ryuzi adds the StructuredOutput tool after the agent's list was applied (`offered_for` in `crates/ryuzi-engine/src/application/tools/judgement.rs`), so the first case should hold, and no test shows it. For the second, Ryuzi ends the run at the accepted output and does not wait for background work (`notification_turns` waits only after a Turn that ended as completed). What the reference does then is not recorded.

## Interfaces

Consumes (exists at this ticket's base):
- `--json-schema`, `--agent` and background sub-agents in print mode (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode with json and stream-json output, when `--json-schema` runs with an agent whose `tools` names only `Read`, with an agent whose `disallowedTools` names StructuredOutput, and with a background sub-agent that is still running when the output is accepted and ends later, then the offered tools, the result objects and the order of the records are recorded. Verify: the new fixture tests/fixtures/print/structured-output-with-agent-and-background.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the agent with `tools: Read`, then the request offers Read and StructuredOutput and the result holds `structured_output`. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given the background sub-agent, then Ryuzi waits or ends as recorded, the last result holds `structured_output`, and nothing the run started is left behind. Verify: a test at the executable seam compares the fixture and looks for processes of the run.
- [ ] AC4 The ledger row of R22 has the state `delivered` with the new fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 of the root spec against the mock Provider.

## Scope

Owns: print/structured-output-cases.
Touches shared: the wait for background work at the end of a print run.
Out of scope: a workflow agent's schema (F12), and a message of another Session: a print run has no inbox of its own.

## Open questions

None.
