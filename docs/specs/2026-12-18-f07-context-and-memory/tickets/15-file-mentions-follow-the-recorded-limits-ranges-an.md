---
id: f07-context-and-memory/15
type: story
title: "File mentions follow the recorded limits, ranges and replay"
status: ready-for-agent
blocked_by: []
covers: [R25]
areas: [context/mentions]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: File mentions follow the recorded limits, ranges and replay

## Outcome

Mentions with line ranges, quoted paths, folders and several mentions attach what the reference attaches within its byte and token limits, in print and stream-json, and a continued Session replays them. Demo path: mention a large file with a range and read the attachment.

## Why

The limits, range forms and replay after `-c` of the recording are compared by no test that names the fixture. Spec: f07-context-and-memory R25.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/context/file-mentions-more-print.json`, when each recorded mention runs, then the byte and token limits cut the attachment as recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given the same fixture, when a mention carries a line range, a quoted path, a folder or several mentions, then the attachments equal the recording. Verify: the same test.
- [ ] AC3 Given the same fixture, when the Session continues with `-c`, then the attachments replay as recorded. Verify: the same test.
- [ ] AC4 The ledger row of R25 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/mentions.
Touches shared: none.
Out of scope: the mention selector (F03).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/context.rs` and `apps/cli/tests/terminal_discovery.rs`.

## Open questions

None.
