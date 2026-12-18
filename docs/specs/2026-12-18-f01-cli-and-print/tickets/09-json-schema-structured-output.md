---
id: f01-cli-and-print/09
type: story
title: "Print validates the final reply against --json-schema"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [print/structured-output]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: Print validates the final reply against --json-schema

## Outcome

`--json-schema <schema>` validates the final reply, returns it as structured output, and ends with `error_max_structured_output_retries` when the retries run out. Demo path: run `ryuzi -p --output-format json --json-schema <schema>` against the mock Provider and read the structured output.

## Why

No fixture records the option, and Ryuzi shows it in help only. Spec: f01-cli-and-print R22.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The mock Provider with scripted replies and tool calls (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a reply that satisfies the schema, a reply that does not, retries that run out, and a schema that is not valid JSON, each in json and in stream-json, is recorded as a fixture under `tests/fixtures/print/`, from the reference build 2.1.337, run only through the stock measuring harness (print mode on loopback with a scripted mock Provider; its rules are in the `TASK-HEADER.md` of the stock probe folder, outside the repository). The recording also holds the request's offered tool for the output, the number of failed attempts before the run gives up, and the exit status of each case. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a reply that satisfies the schema, when `ryuzi -p --json-schema` runs, then the request offers a tool named `StructuredOutput` whose input schema is the schema given, and the result carries the structured output as recorded (the reference's result schema has an optional `structured_output` key), with the recorded keys in the recorded order. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given a reply that fails the schema until the retries run out, then the run ends with the result subtype `error_max_structured_output_retries` and, as the reference writes it, `is_error` true and `terminal_reason` `structured_output_retry_exhausted`; the exit status and keys are those recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 Given a schema that is not valid JSON, then stderr and the exit status equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC5 The ledger row of R22 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`. The tool's description and the message that tells the model its output failed validation are text sent to the Provider, so they are Ryuzi's own wording to the same behaviour (ADR 0025). A test compares the tool name, the schema and the facts the message carries (that validation failed, and where), not the prose.

## Scope

Owns: print/structured-output.
Touches shared: the result record (one subtype and the `structured_output` key).
Out of scope: the other result subtypes (08).

## Hints (may be stale)

The reference declares the option as `new wi("--json-schema <schema>",...)` in chunk-ht86dyvc.js. Read from the reference's source, to be confirmed by the recording: the default retry limit is 5 (`u$r=5` in chunk-ye70jqxe.js), the retry check and the `error_max_structured_output_retries` result are in chunk-hmb9b88s.js, and the result schema with `structured_output` is in chunk-ct0ywn12.js.

## Open questions

None.
