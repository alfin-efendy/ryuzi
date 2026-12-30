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
Produces (exact, because no other ticket builds on it):
- Nothing.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/context/file-mentions-more-print.json`, cases `mention-limits-bytes` and `mention-limits-tokens`, when a file of 262143 bytes and a file of 180115 bytes are mentioned, then a token-count request that holds the file's text as one string goes first, and the main request then attaches the whole numbered text, as recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given case `mention-ranges-history`, when its first launch runs, then the mentions with a line range (the forms `#L<first>-<last>`, `#L<line>` and `#<first>-<last>`, and a range past the end of the file) and the quoted path attach as recorded. Verify: the same test.
- [ ] AC3 Given case `mention-folders`, when the prompt mentions a small folder and a folder of 400 files, then each folder attaches as a `Bash` `ls` call and its listing, with the hidden file and the nested folder listed and no entry left out of the 400, as recorded. Verify: the same test.
- [ ] AC4 Given cases `mention-multiple` and `mention-stream`, when a prompt mentions four files, one of them binary and one missing, and when a stream-json record mentions a file, then the attachments equal the recording, and the missing path stays in the prompt. Verify: the same test.
- [ ] AC5 Given case `mention-ranges-history`, when its second launch continues the Session with `-c`, then the request replays the first launch's attachments as recorded. Verify: the same test.
- [ ] AC6 The ledger row of R25 in `ledger.md` has the state `delivered` with the new test as proof, and its gap names only case `mention-limits-tokens-max1` while no ticket of F08 has delivered `RYUZI_FILE_READ_MAX_OUTPUT_TOKENS`. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The text of a mentioned file and the functional parts of its `Read` call and result are compared verbatim, and the attribution and environment blocks are not (ADR 0025, ADR 0044). The existing tests of the area stay as guards.

## Scope

Owns: context/mentions.
Touches shared: none.
Out of scope: the mention selector (F03). Case `mention-limits-tokens-max1`, which sets the comparator's `CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS`: Ryuzi reads no such variable at this ticket's base, and the read limit variables belong to the `Read` tool (f08-actions-and-tools/05).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/context.rs` and `apps/cli/tests/terminal_discovery.rs`. Many of these cases may already pass, and then the ticket is the test that names the fixture.

## Open questions

None.
