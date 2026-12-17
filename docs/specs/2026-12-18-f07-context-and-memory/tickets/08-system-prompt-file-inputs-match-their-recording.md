---
id: f07-context-and-memory/08
type: story
title: "System prompt file inputs match their recording"
status: ready-for-agent
blocked_by: []
covers: [R15, R51]
areas: [context/system-prompt-file]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: System prompt file inputs match their recording

## Outcome

`--system-prompt-file` refuses a directory and a locked file with their read errors, and treats an empty argument, CRLF and a byte order mark as recorded. Demo path: pass a directory to `--system-prompt-file` and read stderr and the exit status.

## Why

The recorded read errors and file shapes are compared by no test. Spec: f07-context-and-memory R15, R51.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/context/system-prompt-file-inputs-print.json`, when `--system-prompt-file` names a directory or a locked file, then stderr and the exit status 1 equal the recording and no request is sent. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given the same fixture, when the argument is empty, or the file holds CRLF line ends or a byte order mark, then the system field equals the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R15 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC4 R51: The `language` setting names the language of Claude's replies and of voice dictation. Verify: a test at the family's acceptance seam compares a new recording of the reference, and the ledger row of R51 names that test as its proof.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/system-prompt-file.
Touches shared: none.
Out of scope: the missing-file message, which `apps/cli/tests/context.rs` already compares.

## Hints (may be stale)

The existing tests are in `apps/cli/tests/context.rs`.

## Open questions

None.
