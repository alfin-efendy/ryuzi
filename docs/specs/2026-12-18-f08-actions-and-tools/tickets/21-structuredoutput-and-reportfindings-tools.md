---
id: f08-actions-and-tools/21
type: story
title: "The StructuredOutput and ReportFindings tools are offered and answer as recorded"
status: ready-for-agent
blocked_by: []
covers: [R50, R51]
areas: [tools/structured-results]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: The StructuredOutput and ReportFindings tools are offered and answer as recorded

## Outcome

The StructuredOutput tool returns the final reply as the structured output that `--json-schema` asks for, and the ReportFindings tool returns code-review findings as a structured list. Demo path: call each tool in a print run and compare the offer, the schema and the result with the recordings.

## Why

Nothing records the StructuredOutput tool, and `fixtures/background/subagent-offer-print.json` records only the offer and schema of ReportFindings. Ryuzi has neither tool. Spec: f08-actions-and-tools R50, R51.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's StructuredOutput tool and ReportFindings tool, their gates, schemas and results is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--json-schema`, then the StructuredOutput tool is offered with the recorded schema, and a call to it returns the reply as recorded. Verify: a test at the print seam compares the fixtures.
- [ ] AC3 Given `fixtures/background/subagent-offer-print.json` and the new recordings, then the ReportFindings offer, schema and result equal the recordings. Verify: a test at the print seam compares the fixtures.
- [ ] AC4 The ledger rows of R50, R51 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: tools/structured-results.
Touches shared: the tool registry (two entries).
Out of scope: the validation of the reply against the schema and its retries (f01/R22).

## Open questions

None.
