---
id: f09-settings-and-policy/37
type: story
title: "The block keys also hold for shell commands, settings files and worktrees"
status: ready-for-agent
blocked_by: [23]
covers: [R45]
areas: [directories/block-commands]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 37: The block keys also hold for shell commands, settings files and worktrees

## Outcome

With `permissions.blockReadsOutsideWorkingDirectories`, a shell command that names a path outside the working directories asks in every permission mode, also in bypassPermissions. With `permissions.blockWritesOutsideWorkingDirectories`, no file tool writes a settings file, and the worktree tools are not offered. Demo path: set the reads key, start with `--dangerously-skip-permissions`, let the Model run `cat ../other/a.txt`, and see the question.

## Why

23 builds what the two keys do to the file tools. By their descriptions they do more (`chunk-w5hzhzjk.js`): the reads key "also binds shell commands: one that names a path outside them is asked about in every mode", and the writes key "also refuses file-tool writes to Claude Code settings files, inside the working directories too, and takes EnterWorktree and ExitWorktree" out of the tools on offer. A user who sets the key and runs without prompts would think that his other folders cannot be read. Spec: f09-settings-and-policy R45.

2.1.349 mended that plan mode asked about ordinary shell commands when the reads key is on; the file tools still refuse outside files.

## Interfaces

Consumes (exists at this ticket's base):
- `the two block keys, read from the settings sources` (from 23)
- The paths that a Bash command names, and the tools that a Session offers (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/settings/block-keys-commands-print.json and its form at 120x40. Under the reads key: `cat` of a path outside, one through `cd`, one in a redirection, `git -C` and `grep -r` outside, a command that names no path, and one whose path comes from a variable, in `default`, `acceptEdits`, `plan`, `dontAsk` and `bypassPermissions`, each with and without an allow rule. Under the writes key: a Write of the project's, the local and the user's settings file, and the tool list with and without a worktree. Each case records the decision, the result text and the tools offered. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given the reads key, then each command that names a path outside asks, or is refused in print mode, in every mode and behind every allow rule, as recorded. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given the reads key and plan mode, then an ordinary command that names no path outside is not asked about because of the key. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given the writes key, then a file tool cannot change a settings file, with the recorded text and Ryuzi's names, also inside the working directories. Verify: a test at the print seam compares the fixture.
- [ ] AC5 Given the writes key, then EnterWorktree and ExitWorktree are not offered, and a call gets the error of an absent tool, as recorded. Verify: a test at the print seam reads the tool list.
- [ ] AC6 Given a path that `/add-dir` or `additionalDirectories` added, then it counts as inside. Verify: a test at the print seam.
- [ ] AC7 The ledger row of R45 has the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Edge cases to pin

- A link inside the working directories that leads out of them.
- A command that the read-only rule of f08-actions-and-tools/26 would let run: the key comes first.

## Scope

Owns: directories/block-commands.
Touches shared: the Bash decision (F08), the tool offer (F08, F12).
Out of scope: the file tools' refusals outside the working directories (23), the launcher-only keys (30), and the sandbox, which would deny such reads and waits until after the first release (f08-actions-and-tools/25).

## Open questions

None.
