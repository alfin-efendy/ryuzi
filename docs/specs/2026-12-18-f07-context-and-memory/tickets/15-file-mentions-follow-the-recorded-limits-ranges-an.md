---
id: f07-context-and-memory/15
type: story
title: "File mentions follow the recorded limits, ranges and replay"
status: ready-for-agent
blocked_by: []
covers: [R24, R25]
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

Mentions with line ranges, quoted paths, folders and several mentions attach what the reference attaches within its byte and token limits, in print and stream-json, and a continued Session replays them. A PDF is attached, and a link that leads outside the project is attached only with a rule for its target. Demo path: mention a large file with a range and read the attachment.

## Why

The limits, range forms and replay after `-c` of the recording are compared by no test that names the fixture. Spec: f07-context-and-memory R24, R25.

Two entries changed what a mention attaches, and Ryuzi has the older behaviour (`attachments_unless` in `crates/ryuzi-engine/src/adapters/output/files.rs`):

- Since 2.1.347 the reference "opens short PDFs that you @-mention, reads the first 10 pages of long ones", with telemetry off as well. The recordings of 2.1.337 were made with telemetry off and attach none, and Ryuzi leaves out every PDF.
- Since 2.1.354 a mention leaves out "some symlinks that lead outside the project; to attach one, add a `Read` allow rule for the file that it leads to". Ryuzi attaches every one.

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
- [ ] AC6 Given the reference build 2.1.358 and the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a prompt mentions a PDF of 2 pages, one of 12 pages and a damaged one, and when it mentions a file link and a folder link that lead outside the project, each with no rule, with a `Read` allow rule for the target and with one for the link's own path, then the request and the rows are recorded as tests/fixtures/context/mention-pdf-and-links-120x40.json. Verify: manual: the fixture exists, names the build, and `make docs-check` accepts it.
- [ ] AC7 Given that fixture, when Ryuzi mentions the same PDFs, then the short one is attached in the recorded form, and the others give what the recording shows. Where the reference draws pages with a program that the harness does not have, the result is the recorded one without it, and the gap names f08/R11, which owns page images. Verify: a test at the shell seam compares the request and the rows.
- [ ] AC8 Given the links of that fixture, then a link that the recording leaves out is left out, its path stays in the prompt, and the recorded rule attaches the file. Verify: the same test.
- [ ] AC9 The ledger rows of R24 and R25 in `ledger.md` have the state `delivered` with the new tests as proof, and the gap of R25 names only case `mention-limits-tokens-max1` while no ticket of F08 has delivered `RYUZI_FILE_READ_MAX_OUTPUT_TOKENS`. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The text of a mentioned file and the functional parts of its `Read` call and result are compared verbatim, and the attribution and environment blocks are not (ADR 0025, ADR 0044). The existing tests of the area stay as guards.

## Scope

Owns: context/mentions.
Touches shared: none.
Out of scope: the mention selector and which links it lists (f03-command-and-mention-discovery/10). Case `mention-limits-tokens-max1`, which sets the comparator's `CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS`: Ryuzi reads no such variable at this ticket's base, and the read limit variables belong to the `Read` tool (f08-actions-and-tools/05).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/context.rs` and `apps/cli/tests/terminal_discovery.rs`. Many of these cases may already pass, and then the ticket is the test that names the fixture.

## Open questions

None.
