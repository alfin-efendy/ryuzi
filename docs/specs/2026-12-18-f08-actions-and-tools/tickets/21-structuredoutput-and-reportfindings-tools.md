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

With `--json-schema`, a print run offers the StructuredOutput tool, whose input schema is the schema given, and a call to it ends the Turn with the reply as the structured output. The ReportFindings tool is offered in every run and returns code-review findings as a structured list. Demo path: call each tool in a print run against the mock Provider and compare the offer, the schema and the result with the recordings.

## Why

Nothing records the StructuredOutput tool, and `tests/fixtures/background/subagent-offer-print.json` records only the names, types and description lengths of the ReportFindings offer. Ryuzi has neither tool, and it accepts `--json-schema` in help only. Spec: f08-actions-and-tools R50, R51.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).

Produces (f01-cli-and-print/09 builds on it):
- `--json-schema <schema>` is accepted in print mode, and its schema is the input schema of the offered `StructuredOutput` tool.

## Acceptance criteria

- [ ] AC1 The reference's StructuredOutput tool and ReportFindings tool are recorded as fixtures under `tests/fixtures/print/`, from the reference build 2.1.337, run only through the stock measuring harness (print mode on loopback with a scripted mock Provider; its rules are in the `TASK-HEADER.md` of the stock probe folder, outside the repository). The recording holds the definition of each tool as the request carries it, the tool result of a call with valid input and of a call whose input breaks the schema, the request that follows each call (or the end of the Turn), and for ReportFindings the results of 0, 1 and 2 findings. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--json-schema <schema>` with a valid schema, when a print run starts, then the request offers a tool named `StructuredOutput` whose input schema is the schema given (as the recording shows it, with the schema's other members unchanged), and without the option the request offers no such tool. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given that run and a call to StructuredOutput whose input satisfies the schema, then the tool result is the text `Structured output provided successfully` and the Turn ends with no further request, as recorded. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given a call to StructuredOutput whose input breaks the schema, then the tool result is an error that opens with `Output does not match required schema: ` and names the instance path of each violation (`root` for the top level), as recorded, and the Turn goes on. Verify: a test at the print seam compares the fixture. The reasons that follow each path are the schema validator's own wording and are not compared.
- [ ] AC5 Given any print run, then the request offers ReportFindings with the recorded input schema (the property names, types, required members, enum values and the limits `findings` at most 32 items, `short_summary` at most 60 characters and `category` at most 40 characters), in the recorded place of the tool list, and the `tools` member of the stream-json `init` record lists it. Verify: a test at the print seam compares `tests/fixtures/background/subagent-offer-print.json` and the new recording.
- [ ] AC6 Given a call to ReportFindings with 0, 1 and 2 findings, then the tool results are `No findings reported.`, `1 finding reported.` and `2 findings reported.`, and in the default mode the call is neither asked about nor refused, as recorded. Verify: a test at the print seam compares the fixture.
- [ ] AC7 The ledger rows of R50 and R51 in `ledger.md` name the new tests as proof and carry the state that the root spec's rules give: `delivered` for R51, and for R50 `delivered` once f01-cli-and-print/09 has landed the result record, otherwise `partial` with a gap that names it. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

Both tools' descriptions, and each property's description, are text sent to the Provider, so they are Ryuzi's own wording to the same behaviour (ADR 0025). A test compares the tool name, the property names, types, required members, enum values and limits, and not the description text. The result texts above are short functional texts and are compared in full.

## Edge cases to pin

- The tool lists that existing tests hold, such as `OFFERED` and `SHELL_OFFERED` in `apps/cli/tests/common/mod.rs` and the lists in `apps/cli/tests/tool_loop.rs`, gain ReportFindings in the recorded place (after Read, before Skill), because Ryuzi sorts its definitions by name.
- `ryuzi mcp serve` keeps listing ReportFindings as unavailable (`apps/cli/src/adapters/input/cli/mcp.rs`, fixture `mcp-serve-stdio.json`).
- A call to StructuredOutput in a run that was not given `--json-schema` still gets the `No such tool available` result.

## Scope

Owns: tools/structured-results, including the acceptance of `--json-schema <schema>` in print mode, the parsing of its JSON, and the handing of the schema to the engine.
Touches shared: the tool registry (two entries).
Out of scope: a schema that is not valid JSON, the check of the final reply against the schema and its retries, the `error_max_structured_output_retries` result and the `structured_output` key of the result record (f01-cli-and-print/09, R22).

## Hints (may be stale)

The StructuredOutput tool is in `chunk-wvbg23tp.js` (name `StructuredOutput`, result `Structured output provided successfully`, `endsTurn`, the mismatch error `Output does not match required schema: <message>`). ReportFindings is in `chunk-706v46py.js`, its input schema in `chunk-mmm8b81t.js`, and its result texts are built from the count (`No findings reported.`, `<n> finding(s) reported.`). The comparator's source is in `D:\Documents\repo\reference\claude-code-2.1.337\modules`; search single files.

## Open questions

None.
