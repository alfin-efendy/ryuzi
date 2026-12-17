---
id: f01-cli-and-print/11
type: story
title: "Print re-emits user records with --replay-user-messages"
status: ready-for-agent
blocked_by: []
covers: [R25]
areas: [print/replay-user-messages]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: Print re-emits user records with --replay-user-messages

## Outcome

`--replay-user-messages` re-emits the user records read from stdin on stdout as an acknowledgment. Demo path: send two user records on stdin to `ryuzi -p --input-format stream-json --output-format stream-json --verbose --replay-user-messages` and read the replayed records.

## Why

The stream-json fixtures list the option as not covered, and Ryuzi shows it in help only. Spec: f01-cli-and-print R25.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for two user records sent with `--replay-user-messages`, in stream-json is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording, when the same two records are sent to Ryuzi with the option, then the re-emitted user records equal the recorded ones in type, keys and order. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given the option, when `ryuzi -p --replay-user-messages` runs, then it does not end in `ryuzi: unsupported invocation`. Verify: a test at the executable seam.
- [ ] AC4 The ledger row of R25 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`.

## Scope

Owns: print/replay-user-messages.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: the other options of stream-json input.

## Hints (may be stale)

The reference option is declared in chunk-ht86dyvc.js.

## Open questions

None.
