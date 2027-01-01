---
id: f07-context-and-memory/08
type: story
title: "System prompt file inputs match their recording"
status: ready-for-agent
blocked_by: []
covers: [R13, R15, R51]
areas: [context/system-prompt-file]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: System prompt file inputs match their recording

## Outcome

`--system-prompt-file` refuses a directory and a locked file with their read errors, and treats an empty argument, CRLF and a byte order mark as recorded. A system prompt of white space alone no longer makes every request fail. The `language` setting puts the preferred language of replies into the system prompt as recorded. Demo path: pass a directory to `--system-prompt-file` and read stderr and the exit status; then set `"language": "Japanese"` in the user settings and read the system field of the request.

## Why

The recorded read errors and file shapes are compared by no test, and nothing records the `language` setting. 2.1.353 repaired "every turn failing with a 400 error when the system prompt was only whitespace". Ryuzi has that fault: it sends the option's text as a block of its own, whatever it holds (`system_blocks` in `crates/ryuzi-engine/src/domain/context.rs`). Spec: f07-context-and-memory R13, R15, R51; ADR 0044.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing): the system field builder with the three blocks of ADR 0044, and the user settings file.
Produces:
- Nothing that another ticket builds on. Ticket 09 follows this ticket only because both change the system prompt builder.

## Acceptance criteria

- [ ] AC1 Given the cases `system-file-invalid-dir` and `system-file-invalid-locked` of `tests/fixtures/context/system-prompt-file-inputs-print.json`, when `--system-prompt-file` names a directory, or a file that another handle holds open for reading and writing with no sharing, then stderr is, as recorded, `Error reading system prompt file: EISDIR: illegal operation on a directory, read` for the directory and `Error reading system prompt file: EBUSY: resource busy or locked, open '<ws>\locked.txt'` for the locked file (`<ws>` is the absolute working directory, written with backslashes as the fixture shows with `{ws}`), stdout is empty, the exit status is 1 and no request is sent. Verify: a test at the executable seam compares the cases of the fixture.
- [ ] AC2 Given the cases `system-file-invalid-empty`, `system-file-text-crlf` and `system-file-text-bom` of the same fixture, when the argument is the empty string, or the file holds `SYSTEM_FIRST\r\nSYSTEM_SECOND\r\n`, or the same text after a byte order mark, then the third block of the system field is, in turn, the default main prompt as without the option, `SYSTEM_FIRST\r\nSYSTEM_SECOND\r\n` with its CRLF pairs kept (29 characters), and the same text with the byte order mark kept (30 characters). The exit status is 0 and stderr is empty. Verify: a test at the executable seam compares the cases of the fixture.
- [ ] AC3 The ledger row of R15 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC4 Given the pinned reference build run through the measuring harness (see Hints), when the user settings hold no `language`, `"language": "Japanese"`, and `"language": ""`, and again with `--system-prompt` and with `--append-system-prompt`, in print mode, then the system field and the first user message are recorded in a new fixture, with the place, the block and the position of the language instruction in each case. Verify: the new fixture tests/fixtures/context/language-setting-print.json exists and `make docs-check` accepts it.
- [ ] AC5 Given that fixture, when Ryuzi runs the same cases, then the request carries the language instruction in the recorded block and position and names the language exactly as set, and carries none where the recording carries none. The sentence is Ryuzi's own wording (ADR 0025, ADR 0079), so the test compares the place and the language name, not the words. Verify: a test at the executable seam compares the fixture.
- [ ] AC6 The ledger row of R51 in `ledger.md` has the state `partial` with the new test as proof, and a gap that names only the language of voice dictation, which waits for Ryuzi's own hosts (product-parity/D19, ADR 0076). Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC7 Given the reference build 2.1.358 run through the measuring harness, when `--system-prompt`, `--append-system-prompt` and their file forms are given a text of three spaces and a text of one line end, then the system field is recorded as tests/fixtures/context/system-prompt-whitespace-print.json. Given that fixture, when Ryuzi runs the same cases, then its blocks and markers equal the recording, no block of white space is sent, and the row of R13 in `ledger.md` is `delivered` again without a gap. Verify: a test at the executable seam compares the fixture.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards. The locked file of AC1 is held open by the test with no sharing mode (`OpenOptionsExt::share_mode(0)` on Windows).

## Scope

Owns: context/system-prompt-file, and the `language` part of the system prompt.
Touches shared: the system prompt builder (one section), which 09 to 12 also change; 09 waits for this ticket.
Out of scope: a white space text in a sub-agent's prompt option (11), the missing-file message, which `apps/cli/tests/context.rs` already compares. Voice dictation, which waits for Ryuzi's own hosts (product-parity/D19, ADR 0076).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/context.rs`. The measuring harness is described in `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`: print mode and a terminal, on loopback, with no sign-in, and nothing read under the user's home. Write the fixture in the form of `tests/fixtures/context/system-prompt-options-print.json`.

## Open questions

None.
