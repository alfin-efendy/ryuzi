---
id: f01-cli-and-print/39
type: story
title: "Without a terminal for its output a run is print mode, also without -p"
status: ready-for-agent
blocked_by: [38]
covers: [R54]
areas: [cli/print-without-the-option]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 39: Without a terminal for its output a run is print mode, also without -p

## Outcome

`ryuzi "say hello" > answer.txt` and `echo "say hello" | ryuzi | more` answer as with `-p`, and a launch whose keyboard cannot be read says so. Demo path: run `ryuzi "say hello" | cat` against the mock Provider and read the reply.

## Why

The reference decides by the output: `return m(e)||!process.stdout.isTTY` in chunk-qeekhzgc.js, where `m` looks for `-p`, `--print`, `--init-only` and `--sdk-url`. Ryuzi does this for the word `help` and for `--verbose` alone (`RootPrompt` and `NonInteractive` in `apps/cli/src/adapters/input/cli.rs`) and ends every other such launch in `ryuzi: unsupported invocation`. With the output on a terminal and stdin piped or redirected, the reference writes two lines and ends: `Claude Code can't read the keyboard here: stdin is not a terminal (it is piped, redirected, or supplied by the program that launched claude), and on Windows it can't fall back to the console for input yet.` and `Run claude directly in Windows Terminal, PowerShell, or Command Prompt, without piping or redirecting its input.` (strings of 2.1.358). Spec: f01-cli-and-print R54.

## Interfaces

Consumes (exists at this ticket's base):
- `one reading of the root prompt operand beside every option that a launch of the shell takes` (from 38)
- Print mode with its input rules, and its error for an empty input (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with stdout piped and no `-p`, when a run has a prompt argument, a prompt on stdin, both, neither, `--continue "x"`, `--resume <id> "x"`, `--model <id> "x"`, `--output-format json "x"`, `--permission-mode plan "x"` and a folder that is not trusted, and when stdout is a terminal and stdin is a pipe with text, a file, `NUL` and closed, then stdout, stderr, the exit status and the requests are recorded. Verify: the new fixture tests/fixtures/cli/print-without-the-option.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each case with stdout piped, then Ryuzi's stdout, stderr, exit status and requests equal the recording, and equal those of the same run with `-p` where the recording shows that. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given stdin that is no terminal and stdout on one, then the two recorded lines stand on stderr with Ryuzi's names (ADR 0003), the exit status is the recorded one, and nothing is read from stdin, drawn or sent. Verify: a test at the terminal seam with a redirected stdin.
- [ ] AC4 Given `tests/fixtures/cli/help-command.json`, `tests/fixtures/cli/hidden-options.json` and `tests/fixtures/cli/combined-short-and-verbose-forms.json`, then their cases still hold. Verify: their existing tests pass.
- [ ] AC5 Given a launch with `--worktree` and piped output, then no worktree is made before the run is known to be print mode, and then it is made as with `-p`. Verify: a test looks at the repository after a refused and after a good run.
- [ ] AC6 The ledger row of R54 has the state `delivered` with the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 of the root spec: the executable with argv and pipes against the mock Provider. AC3 is observed at AS2 on conhost, with stdin redirected and the output on the console.

## Edge cases to pin

- stderr on a terminal and stdout piped: print mode.
- A prompt argument and a held stdin: the three-second warning of R16 comes as with `-p`.

## Scope

Owns: cli/print-without-the-option.
Touches shared: the dispatch of `apps/cli/src/main.rs`.
Out of scope: `--init-only` (F10), `--sdk-url` (F11), and the fallback to the terminal device on macOS and Linux (product-parity/D16).

## Open questions

None.
