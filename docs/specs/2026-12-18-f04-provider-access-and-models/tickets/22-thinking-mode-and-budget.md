---
id: f04-provider-access-and-models/22
type: story
title: "Thinking is turned on, off or adaptive, with a token budget"
status: ready-for-agent
blocked_by: []
covers: [R38]
areas: [thinking/mode]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: Thinking is turned on, off or adaptive, with a token budget

## Outcome

Thinking is turned on, off or adaptive, and its token budget set, by `--thinking`, `--max-thinking-tokens`, the settings and the variables. Demo path: run with `--thinking` and read the request.

## Why

Row R38 is unmeasured: nothing records thinking on or off or its budget, and Ryuzi refuses an invocation that uses `--thinking` or `--max-thinking-tokens`. Spec: f04-provider-access-and-models R38 (the display of thinking is F05's).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each thinking mode, the budget, the setting `alwaysThinkingEnabled` and the variables is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each source is set, then the request's thinking parameter equals the recording, and the options no longer end in `ryuzi: unsupported invocation`. Verify: a test per source at the recording endpoint compares its fixture.
- [ ] AC3 The ledger row of R38 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint. The options are observed at AS1.

## Scope

Owns: thinking/mode.
Touches shared: the option parser (two options).
Out of scope: `--thinking-display` and `showThinkingSummaries` (F05).

## Open questions

None.
