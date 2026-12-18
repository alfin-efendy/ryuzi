---
id: f01-cli-and-print/05
type: story
title: "Print input checks and the stdin limit match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R13, R14]
areas: [print/input-checks]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: Print input checks and the stdin limit match their fixtures

## Outcome

A print run refuses whitespace-only and oversized input as the reference does, and sends input that only looks blank. Demo path: pipe a no-break space and then stdin beyond the limit into `ryuzi -p` and read each refusal.

## Why

One fixture of R13 (`unicode-whitespace.json`) is compared by no test, and Ryuzi has no refusal for stdin beyond the limit of R14. Spec: f01-cli-and-print R13, R14.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- The stdin reader of print mode, which stops at 10,485,760 characters of decoded text (06 changes the same reader after this ticket).

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/unicode-whitespace.json`, when each recorded input runs with `-p --output-format json` and a Model, then each ends as the recording says. U+00A0, U+2003 and U+FEFF, as the prompt argument with empty stdin or on stdin, are refused: stdout is empty, stderr is `Error: Input contained only whitespace. Provide a prompt with text through stdin or as a prompt argument when using --print` and LF, the exit status is 1, and no request is sent. U+0085, as the argument or on stdin: it is not whitespace, one request is sent with the prompt block the fixture gives, and the result is a success with exit status 0. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/print/large-stdin.json`, when `-p` gets 10,485,761 ASCII bytes and when it gets 100,000,000 ASCII bytes on stdin, then stdout is empty, stderr is `Error: piped stdin input exceeds 10MB. Pass large content as a file path in your prompt instead.` and LF, the exit status is 1, no request is sent, and the read stops as soon as the decoded text would pass 10,485,760 characters, so the writer of the 100,000,000 bytes meets a closed pipe. The limit counts the UTF-16 length of the decoded text, not bytes: 3,500,000 three-byte characters (10,500,000 bytes) do not reach this refusal. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger rows of R13 and R14 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. The writer of the oversized stdin ignores a broken pipe. The tests for input up to the limit (`print_input_limit_cases_reach_the_provider_unchanged`) stay as guards. The existing test `print_reports_a_missing_model_after_the_input_checks_and_before_the_provider_settings` already compares `tests/fixtures/print/input-checks-before-provider-settings.json` and stays as the guard for the order of the input checks and the Provider settings, so it is not a criterion here. A comparison that passes on its first run is kept as proof, and the pull request says so.

## Scope

Owns: print/input-checks.
Touches shared: the stdin reader of print mode (the size limit), which 06 changes after this ticket.
Out of scope: input that is not valid UTF-8 and held pipes (06).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/print.rs`. The reference's limit is `ae=10485760` and the test `s.length+h.length>ae` in chunk-gaks3nmw.js. Ryuzi's whitespace set is `is_whitespace` in the engine's `domain/turn.rs`.

## Open questions

None.
