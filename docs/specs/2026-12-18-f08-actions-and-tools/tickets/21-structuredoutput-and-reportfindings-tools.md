---
id: f08-actions-and-tools/21
type: story
title: "The ReportFindings tool is offered and answers as recorded"
status: ready-for-agent
blocked_by: []
covers: [R50, R51]
areas: [tools/structured-results]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: The ReportFindings tool is offered and answers as recorded

## Outcome

The ReportFindings tool is offered in every run and returns code-review findings as a structured list. Demo path: call it in a print run against the mock Provider and compare the offer, the schema and the result with the recordings.

## Why

`tests/fixtures/background/subagent-offer-print.json` records only the names, types and description lengths of the ReportFindings offer, and Ryuzi has no such tool. The StructuredOutput tool (R50) was a part of this ticket and is built: f01-cli-and-print/09 delivered it with `tests/fixtures/print/json-schema-structured-output.json`. Spec: f08-actions-and-tools R51, and R50 for the record.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).

Produces:
- Nothing that another ticket of this set builds on. f11-peer-and-control-protocols/47 runs the tool through `mcp serve`.

## Acceptance criteria

- [ ] AC1 The reference's ReportFindings tool is recorded as a fixture under `tests/fixtures/print/`, from the reference build 2.1.358, run only through the stock measuring harness (print mode on loopback with a scripted mock Provider; its rules are in the `TASK-HEADER.md` of the stock probe folder, outside the repository). The recording holds the definition of the tool as the request carries it, the results of 0, 1 and 2 findings, the result of a call whose input breaks the schema, and the request that follows each call (or the end of the Turn). Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given any print run, then the request offers ReportFindings with the recorded input schema (the property names, types, required members, enum values and the limits `findings` at most 32 items, `short_summary` at most 60 characters and `category` at most 40 characters), in the recorded place of the tool list, and the `tools` member of the stream-json `init` record lists it. Verify: a test at the print seam compares `tests/fixtures/background/subagent-offer-print.json` and the new recording.
- [ ] AC3 Given a call to ReportFindings with 0, 1 and 2 findings, then the tool results are `No findings reported.`, `1 finding reported.` and `2 findings reported.`, and in the default mode the call is neither asked about nor refused, as recorded. Given input that breaks the schema, then the result is the recorded error. Verify: a test at the print seam compares the fixture.
- [ ] AC4 The ledger row of R51 in `ledger.md` has the state `delivered` with the new tests as proof and no gap, and the row of R50 is unchanged. Verify: `make docs-check` prints no failure for the family folder's ledger, and the tests of `apps/cli/tests/print/structured_output.rs` pass.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

The tool's description, and each property's description, are text sent to the Provider, so they are Ryuzi's own wording to the same behaviour (ADR 0025). A test compares the tool name, the property names, types, required members, enum values and limits, and not the description text. The result texts above are short functional texts and are compared in full.

## Edge cases to pin

- The tool lists that existing tests hold, such as `OFFERED` and `SHELL_OFFERED` in `apps/cli/tests/common/mod.rs` and the lists in `apps/cli/tests/tool_loop.rs`, gain ReportFindings in the recorded place (after Read, before Skill), because Ryuzi sorts its definitions by name.
- `ryuzi mcp serve` keeps listing ReportFindings as unavailable (`apps/cli/src/adapters/input/cli/mcp.rs`, fixture `mcp-serve-stdio.json`).

## Scope

Owns: tools/structured-results.
Touches shared: the tool registry (one entry), and the list `NOT_BUILT` of `apps/cli/tests/print/limits.rs`, which loses the name.
Out of scope: the StructuredOutput tool and `--json-schema` (f01-cli-and-print/09, done).

## Hints (may be stale)

ReportFindings is in `chunk-706v46py.js`, its input schema in `chunk-mmm8b81t.js`, and its result texts are built from the count (`No findings reported.`, `<n> finding(s) reported.`). The comparator's source is in `D:\Documents\repo\reference\claude-code-2.1.337\modules`; search single files.

## Open questions

None.
