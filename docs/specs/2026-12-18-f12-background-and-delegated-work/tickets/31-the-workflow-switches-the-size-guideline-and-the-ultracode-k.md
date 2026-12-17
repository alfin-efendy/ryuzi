---
id: f12-background-and-delegated-work/31
type: story
title: "The workflow switches, the size guideline and the ultracode keyword"
status: ready-for-agent
blocked_by: [30]
covers: [R67, R68, R70]
areas: [workflow-switches]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: The workflow switches, the size guideline and the ultracode keyword

## Outcome

R67, R68, R70 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: set the switches, write a prompt with ultracode and read the size warning.

## Why

The open work of R67, R68, R70. Spec: f12-background-and-delegated-work R67, R68, R70.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R67, R68, R70 name (existing).
- `ledger rows R66 of the family are delivered` (from 30)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R67, R68, R70 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R67 holds in Ryuzi: `enableWorkflows`, `disableWorkflows`, `CLAUDE_CODE_WORKFLOWS` and `CLAUDE_CODE_DISABLE_WORKFLOWS` turn the workflows feature on or off. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 R68 holds in Ryuzi: `workflowSizeGuideline` and the size warning variables set the size a written workflow aims for and when its size is warned about. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC3 R70 holds in Ryuzi: The `ultracode` keyword in a prompt, switched by `workflowKeywordTriggerEnabled`, and the `ultracode` setting turn a Turn or the Session to workflow orchestration. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC4 The ledger rows of R67, R68, R70 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: workflow-switches, and the state and proof of the ledger rows of R67, R68, R70.
Touches shared: none.
Out of scope: skipWorkflowUsageWarning (deferred).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
