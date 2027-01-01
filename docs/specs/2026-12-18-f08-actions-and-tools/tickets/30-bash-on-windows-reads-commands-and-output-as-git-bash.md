---
id: f08-actions-and-tools/30
type: story
title: "Bash on Windows takes a command and its output whole"
status: ready-for-agent
blocked_by: []
covers: [R1]
areas: [bash/windows-text]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: Bash on Windows takes a command and its output whole

## Outcome

A Bash command reaches Git Bash with the backslashes the Model wrote, also when it is longer than a Windows command line, and its output comes back readable: Japanese, Chinese and Korean text, no NUL byte in later requests, and a failed build marked as failed also behind a pipe. Demo path: a print run calls a here-document of 50,000 characters that writes a file, and the file is there.

## Why

Four faults that the reference mended after 2.1.337 are in Ryuzi's code, and two behaviours changed. Spec: f08-actions-and-tools R1.

- Long commands. Ryuzi passes the command as the one argument of `bash -c` (`spawn_to` in `crates/ryuzi-engine/src/adapters/output/tools.rs`), and a Windows command line holds 32,767 characters. 2.1.354 mended commands "over about 30,000 characters, such as one that writes a long file".
- Garbled output. Ryuzi reads every output as UTF-8 (`crates/ryuzi-engine/src/adapters/output/tools/printed.rs`), so a program that writes in the console's code page gives replacement characters. 2.1.345 mended garbled Japanese, Chinese and Korean output.
- NUL bytes. An output such as `find -print0` keeps its NUL bytes in the history, and a gateway can then refuse every later request. 2.1.354 mended it.
- A failure behind a pipe. By the source, 2.1.337 marks a build or a linter as failed when its output shows the failure and only filters such as `tail` follow it (`chunk-apeq4vjx.js`, `$er`). 2.1.341 adds Xcode, Swift and Android Gradle test runs. Ryuzi takes the last command's exit code alone.
- Backslashes. 2.1.340 changed how Bash commands treat backslashes, to match Git Bash. 2.1.341 refuses most commands whose backslashes a `PreToolUse` hook doubled; the strings of 2.1.358 hold "This didn't run, because a hook doubles backslashes."

## Interfaces

Consumes (exists at this ticket's base):
- The start of a command through Git Bash, its output held in memory and in its task's file, and the PreToolUse hook's changed input (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/authorization/bash-windows-text-print.json. The commands are: `printf` with one, two and four backslashes, unquoted, in single and in double quotes, before a semicolon, and in a path `C:\x`; the same with a PreToolUse hook that doubles the backslashes, and a command without one under that hook; a here-document of 35,000 and one of 100,000 characters that writes a file; a stub program that prints Japanese in the code page 932 and in UTF-8; `printf 'a\0b'` and the request after it; and a stub that prints a compiler's error, a linter's count and a failed test run, alone and behind `| tail -5`. Each case records the file or output that the command made, the result text, `is_error` and the record in the journal. A command that really runs is recorded outside the harness sandbox, as `TASK-HEADER.md` describes. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given each command with backslashes, then Git Bash gets the same text as in the recording. Verify: a test at the print seam compares the output.
- [ ] AC3 Given a hook that doubled the backslashes of a command, then the command does not run, and the refusal opens with the recorded sentence and carries its facts: the hook's workaround is no longer needed, the doubled command could change the wrong files, and commands without backslashes still run. Verify: a test at the print seam with the hook.
- [ ] AC4 Given a command of 100,000 characters, then it runs as recorded, its exit code and output are its own, and no file that Ryuzi made for it is left. Verify: a test at the print seam, also for a command in the background and for one that is stopped.
- [ ] AC5 Given output in the console's code page, then the Model and the screen get the characters that the recording shows, and output in UTF-8 is unchanged. Verify: a test at the print seam with the stub.
- [ ] AC6 Given output with NUL bytes, then no request, no journal record and no hook input holds one, and what stands in their place is as recorded. Verify: a test reads the next request and the journal.
- [ ] AC7 Given a failed build, linter or test run behind a filter, then the result is marked as the recording marks it. Given the same output from a command that only prints a file, then it is not. Verify: a test at the print seam compares the fixture.
- [ ] AC8 The ledger row of R1 has the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Edge cases to pin

- A `grep` or `diff` that is killed. Ryuzi takes only the exit code 1 as "nothing matched" (`is_error` in `crates/ryuzi-engine/src/application/tools/bash.rs`), so a signal stays an error. 2.1.340 mended the reference here; keep a test for it.
- A multi-byte character that is cut by the end of a chunk or by the limit of the held output.

## Scope

Owns: bash/windows-text.
Touches shared: the start of a shell (03 and 40 also change it).
Out of scope: output limits (31), PowerShell's command length and code page (11), and what a hook may change (F10).

## Open questions

None.
