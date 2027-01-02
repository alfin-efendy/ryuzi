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

`--system-prompt-file` refuses a directory and a locked file with their read errors, and treats an empty argument, CRLF and a byte order mark as recorded. A system prompt of white space alone no longer makes every request fail. The `language` setting puts the preferred language of replies into the environment text of the request as recorded. Demo path: pass a directory to `--system-prompt-file` and read stderr and the exit status; then set `"language": "Japanese"` in the user settings and read the system-role message of the request.

## Why

The recorded read errors and file shapes are compared by no test, and neither is the recording of the `language` setting. 2.1.353 repaired "every turn failing with a 400 error when the system prompt was only whitespace". Ryuzi has that fault: it sends the option's text as a block of its own, whatever it holds (`system_blocks` in `crates/ryuzi-engine/src/domain/context.rs`). Spec: f07-context-and-memory R13, R15, R51; ADR 0044.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing): the system field builder with the three blocks of ADR 0044, and the user settings file.
Produces:
- Nothing that another ticket builds on. Ticket 09 follows this ticket only because both change the system prompt builder.

## Acceptance criteria

- [ ] AC1 Given the cases `system-file-invalid-dir` and `system-file-invalid-locked` of `tests/fixtures/context/system-prompt-file-inputs-print.json`, when `--system-prompt-file` names a directory, or a file that another handle holds open for reading and writing with no sharing, then stderr is, as recorded, `Error reading system prompt file: EISDIR: illegal operation on a directory, read` for the directory and `Error reading system prompt file: EBUSY: resource busy or locked, open '<ws>\locked.txt'` for the locked file (`<ws>` is the absolute working directory, written with backslashes as the fixture shows with `{ws}`), stdout is empty, the exit status is 1 and no request is sent. Verify: a test at the executable seam compares the cases of the fixture.
- [ ] AC2 Given the cases `system-file-invalid-empty`, `system-file-text-crlf` and `system-file-text-bom` of the same fixture, when the argument is the empty string, or the file holds `SYSTEM_FIRST\r\nSYSTEM_SECOND\r\n`, or the same text after a byte order mark, then the third block of the system field is, in turn, the default main prompt as without the option, `SYSTEM_FIRST\r\nSYSTEM_SECOND\r\n` with its CRLF pairs kept (29 characters), and the same text with the byte order mark kept (30 characters). The exit status is 0 and stderr is empty. Verify: a test at the executable seam compares the cases of the fixture.
- [ ] AC3 The ledger row of R15 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [x] AC4 The behaviour of the reference is recorded: tests/fixtures/context/language-setting-print.json holds the `language` setting unset, set, empty, of spaces and with outer spaces, its settings sources, a sub-agent and a Haiku Model, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC5 Given that fixture, when Ryuzi runs the same cases, then the request carries the language instruction in the recorded message, block and position and names the language exactly as set, and carries none where the recording carries none. The sentence is Ryuzi's own wording (ADR 0025, ADR 0079), so the test compares the place and the language name, not the words. Verify: a test at the executable seam compares the fixture.
- [ ] AC6 The ledger row of R51 in `ledger.md` has the state `partial` with the new test as proof, and a gap that names only the language of voice dictation, which waits for Ryuzi's own hosts (product-parity/D19, ADR 0076). Verify: `make docs-check` prints no failure for the family folder's ledger.
- [x] AC7 The behaviour of the reference is recorded: tests/fixtures/context/system-prompt-whitespace-print.json holds the four system prompt options with a text of white space alone, with outer white space and in pairs, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC8 Given that fixture, when Ryuzi runs the same cases, then its blocks and markers equal the recording, no block of white space alone is sent, and the row of R13 in `ledger.md` is `delivered` again without a gap. Verify: a test at the executable seam compares the fixture.

## Edge cases to pin

- The language instruction is not in the system field. It is a section `# Language` in the system-role message, after the line that names the Model and before the deferred tools list (case `lang-japanese`). On a Model that takes no system-role message it is a `<system-reminder>` block of its own after the model block (case `lang-japanese-haiku`).
- The value is not trimmed. A value of spaces adds the section too (cases `lang-spaces`, `lang-padded`). `""` adds nothing (case `lang-empty`).
- A value from `--settings` and one from the local settings win over the user settings (cases `lang-flag-over-user`, `lang-local-over-user`).
- The request of a general-purpose sub-agent does not name the language (case `lang-subagent`).
- White space is what JavaScript `trim` removes, U+00A0 and U+2003 included (cases `ws-sp-mixed`, `ws-sp-nbsp`).
- A replacing text of white space alone removes the main prompt: the system field has two blocks, and the default prompt does not come back (cases `ws-sp-spaces`, `ws-spfile-newline`).
- An appended text of white space alone is not dropped. The main block is the default prompt, a blank line and the white space, and the identity is the one of an appended run (cases `ws-ap-spaces`, `ws-apfile-newline`).
- A file and an option text are joined by a blank line. A replacing join is sent whole when any part of it is not white space, and removes the main prompt when all of it is (cases `ws-spfile-spaces-sp-text`, `ws-spfile-spaces-sp-spaces`). An appending join is appended in both cases (cases `ws-apfile-text-ap-spaces`, `ws-apfile-spaces-ap-spaces`).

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
