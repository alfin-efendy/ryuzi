---
id: f12-background-and-delegated-work/120
type: story
title: "--bg takes stdin, a shell command and the remaining options"
status: ready-for-agent
blocked_by: []
covers: [R39, R47]
areas: [launch/bg-inputs]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 120: --bg takes stdin, a shell command and the remaining options

## Outcome

`ryuzi --bg` adds piped text to its prompt, runs a shell command with `--exec` and takes the options that a shell takes. Demo path: run `git diff | ryuzi --bg "Review this"` and read the diff in the Session's first request.

## Why

Ryuzi refuses these by name or ignores them. Spec: f12-background-and-delegated-work R39, R47.

- Text on stdin, which the reference adds to the prompt, up to a limit, with a warning when stdin cannot be read (chunk-06334fgv.js).
- `--exec <command>`, which starts a Session that runs the command: `--exec requires a command.`, and `--exec can't follow "<word>", so nothing was started. Remove it, also if an alias adds it: claude --bg --exec <command>`. Other options beside it draw a warning that they are ignored, but for `--name`.
- `--bg --help`, and a second operand, of which the reference takes the first as the prompt and the second as the name (`tests/fixtures/background/bg-launch-options-piped.json`).
- `--system-prompt`, its file, `--append-system-prompt-file`, `--disallowedTools` and `--agents`, which were never measured with `--bg`, and options beside `--resume`.
- 2.1.352: "Fixed a background copy made with `claude --bg --resume <id>` losing its conversation when restarted before its first turn". Ryuzi has this fault, as the source of 2.1.337 did: a copy that is stopped before its first Turn starts without the copied history (R47).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run on a pipe under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when `--bg` gets text on stdin with and without a prompt, a text above the limit, `--exec` with its refusals and a warning, two operands, `--help`, each of the named options, and `--resume` beside a Model, a mode and `-w`, then stdout, stderr, the status, the job and the Session's first request are recorded. Verify: the new fixture tests/fixtures/background/bg-inputs-piped.json exists and names 2.1.358.
- [ ] AC2 Given piped text, then it stands in the first prompt as recorded, cut at the recorded limit. Given nothing on stdin or a terminal, then the launch waits for nothing. Verify: a test per case compares the fixture.
- [ ] AC3 Given `--exec <command>`, then a Session starts that runs the command in the folder and shows its output and its end, its job is named as recorded, and no request goes to a Provider. A restart does not run it again. Each refusal has the recorded words and status. Verify: tests compare the fixture and count the runs.
- [ ] AC4 Given each of the named options, then the Session has its effect, and its job keeps it for a wake and a restart. Given an option that the reference refuses, then Ryuzi refuses it as recorded. Verify: a test per option reads the first request.
- [ ] AC5 Given two operands or `--help`, then Ryuzi does what the recording shows. Verify: tests compare the fixture.
- [ ] AC6 Given a copy made with `--bg --resume` that is stopped or crashes before its first Turn, when it starts again, then it has the copied conversation, and a prompt that was never sent is sent once. Verify: a test per kind of end, in place of the one that pins the loss.
- [ ] AC7 The ledger rows of R39 and R47 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS4 and AS5 of the root spec: background Sessions in a temporary profile and repository, seen through the executable, the jobs and the processes.

## Edge cases to pin

- Text on stdin that is not UTF-8.
- A command with quotes and a pipe after `--exec`.
- An untrusted folder is refused before stdin is read.

## Scope

Owns: launch/bg-inputs.
Touches shared: `apps/cli/src/adapters/input/cli/background.rs`, and the Session that runs a shell command, which `!<command>` in the agent view starts as well (112). Whichever of the two tickets lands first builds that Session, and the other starts the same one.
Out of scope: `--name` (f06-sessions-and-history/09); general `--settings`, `--setting-sources`, `--managed-settings` and `--restricted` (f09-settings-and-policy/03, 04, 26, 06); `--plugin-dir-no-mcp` (f10-extensions-and-hooks/26); several `--mcp-config` files (f11-peer-and-control-protocols/03).

## Open questions

None.
