---
id: f01-cli-and-print/06
type: story
title: "Print reads odd and held stdin as recorded"
status: ready-for-agent
blocked_by: [05]
covers: [R15, R16]
areas: [print/stdin]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: Print reads odd and held stdin as recorded

## Outcome

Input that is not valid UTF-8, unreadable or terminal stdin, and a stdin pipe held open with no data reach the Provider, or end the run, as the reference does. Demo path: run `ryuzi -p` with a held-open pipe and read the warning after 3 seconds.

## Why

Four fixtures are compared by no test, and Ryuzi writes no warning for a held pipe: it reads stdin to its end and waits for ever. Spec: f01-cli-and-print R15, R16.

## Interfaces

Consumes (exists at this ticket's base):
- The stdin reader of print mode, which stops at 10,485,760 characters of decoded text (from 05).
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/non-utf8-input.json`, when each recorded input (cut sequences, Latin-1, a byte order mark, UTF-16LE on stdin, and lone surrogates in the prompt argument) is given to `-p`, then stdout is `Mock reply.` and LF, stderr is empty, the exit status is 0, one request is sent, and the prompt block the Provider receives equals the recording: each ill-formed UTF-8 subsequence and each unpaired surrogate becomes one U+FFFD, a UTF-8 byte order mark is kept as U+FEFF, UTF-16 is not detected (its bytes read as UTF-8, NULs kept), a valid surrogate pair is kept, and the request body is valid UTF-8. Verify: a test at the executable seam compares the fixture against the mock Provider, passing the surrogate arguments as the fixture's UTF-16 units.
- [ ] AC2 Given `tests/fixtures/print/unreadable-or-terminal-stdin.json`, when each recorded stdin runs, then:
  - For stdin that is NULL, INVALID_HANDLE_VALUE, a stale handle, a write-only file or a directory, stdin reads as empty, with no wait and no warning. `-p` alone gives the no-input error `Error: Input must be provided either through stdin or as a prompt argument when using --print`, exit 1 and no request. `-p "Reply with one line."` sends the argument alone, with stdout `Mock reply.` and LF and exit 0.
  - For the write end of a pipe as stdin, stderr begins with `Warning: stdin is unreadable (ENOTCONN), proceeding without piped input. If you piped input, it was not received — pass it as a prompt argument, or check that the process launching Ryuzi wires stdin to a pipe or /dev/null.` and LF ("Ryuzi" for the reference's product name, ADR 0001), and the rest is as in the first bullet (the no-input error follows the warning for `-p` alone).
  - For a console as stdin, stdin is not read: the prompt argument is the whole input. `-p` alone shows the no-input error on the screen, as the fixture's `screenRows` give it, with exit 1. `-p "Reply with one line."` shows `Mock reply.` and exits 0. With stdout and stderr redirected to files the file bytes are the ones of the first bullet.
  Verify: a test at the executable seam compares the fixture. The console cases run at AS2 on the conhost pseudo console (ADR 0001) and compare screen rows, cursor and exit status, not the console title of the frame, which belongs to F02 (ticket 34).
- [ ] AC3 Given `tests/fixtures/cli/prompt-argument-with-held-stdin.json` and `tests/fixtures/print/argv-refusals-with-held-stdin.json`, when each recorded invocation runs with stdin held open, then stdout, stderr and the exit status equal the recording, and the argv refusals come before stdin is read. The cases:
  - `-p "Reply with one line."` held: the warning of AC4 on stderr, then the argument alone is sent, with stdout `Mock reply.` and exit 0. Data written 1000 ms after the start ends the wait with no warning and is joined to the argument by one LF (`Reply with one line.\nEarly stdin.\n`). Data due after 5000 ms changes nothing, because the run has ended.
  - `--pool ccpool_x "Reply with one line."` held: the warning of AC4, then the one line of ADR 0022 `Error: --environment is not available in Ryuzi.` in place of the reference's login error, stdout empty, exit 1. With data at 1000 ms there is no warning.
  - `-p --output-format nope`, `-p --input-format nope`, `-p --no-such-option` and `-p --input-format stream-json`: refused at once with the messages of the fixture, without waiting for stdin, exit 1, no request.
  - `-p`, `-p ""` and `-p --output-format stream-json` held: the warning of AC4, then `Error: Input must be provided either through stdin or as a prompt argument when using --print`, exit 1, no request.
  Verify: a test at the executable seam compares both fixtures.
- [ ] AC4 Given a stdin pipe held open with no data, when `-p` runs, then stderr carries `Warning: no stdin data received in 3s, proceeding without it. If piping from a slow command, redirect stdin explicitly: < /dev/null to skip, or wait longer.` and LF, written once the pipe has sent nothing for 3000 ms (the recorded runs wrote it 3222 to 3271 ms after process creation, which are observations, not bounds), and the run goes on without stdin as AC3 says. Verify: a test at the executable seam with a held pipe.
- [ ] AC5 The ledger rows of R15 and R16 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. AC2's console cases are at AS2. A comparison that passes on its first run (the UTF-8 cases of AC1 may) is kept as proof, and the pull request says so.

## Scope

Owns: print/stdin.
Touches shared: the stdin reader of print mode (changed after 05), which `--pool` also uses.
Out of scope: empty, whitespace-only and oversized input (05). Read failures beyond the six recorded handle states, a socket as stdin and a pipe that fails after data has arrived, which the fixture does not cover. The console title (F02, ticket 34).

## Hints (may be stale)

The reference writes the held-pipe warning as "no stdin data received in 3s, proceeding without it" in chunk-gaks3nmw.js, from a 3000 ms timer that the first data cancels. The reader is `read_stdin` in `apps/cli/src/adapters/input/print.rs`, and `--pool` reads input through the same function in `apps/cli/src/adapters/input/cli.rs`.

## Open questions

None.
