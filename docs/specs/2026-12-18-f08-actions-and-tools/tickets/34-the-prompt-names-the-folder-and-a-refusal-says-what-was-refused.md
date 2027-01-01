---
id: f08-actions-and-tools/34
type: story
title: "The Bash prompt names its folder, and a refusal tells what was refused"
status: ready-for-agent
blocked_by: []
covers: [R35, R38, R40]
areas: [permission/prompt-details]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 34: The Bash prompt names its folder, and a refusal tells what was refused

## Outcome

The prompt for a lone `rm -r` with a relative path shows the folder it runs in. No to one of several calls no longer tells the Model that every queued call was refused. A command that a rule allows but not behind `xargs` is refused with the way out. Demo path: let the Model call `rm -rf build` in the default mode and read the folder in the prompt.

## Why

These texts were built from recordings of 2.1.337, and later versions changed them. Spec: f08-actions-and-tools R35, R38, R40.

- 2.1.353: for an `rm -r` on its own with a relative path, such as `rm -rf build`, the prompt shows the folder the command runs in.
- 2.1.353: the Model is no longer told that the user refused every queued call when the user said No to one.
- 2.1.348: in `claude -p` and in `dontAsk`, when a rule allows a program but not through `xargs`, the Model now runs the program directly instead of giving up. The strings of 2.1.358 hold "Permission rules already allow", "but not through xargs. Run" and "itself instead, with each file's path written out".

Ryuzi's rules already stop at `xargs` (f09-settings-and-policy R16), so only the refusal's words are new.

## Interfaces

Consumes (exists at this ticket's base):
- The Bash prompt, the order of several pending calls and the refusal texts (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/authorization/prompt-folder-and-one-no-120x40.json: the prompt for `rm -rf build`, `rm -r a b`, `rm -rf ./build && ls`, `rm build.txt` and an absolute target; and a reply of three calls that ask, answered with No and with Escape on the first and on the second, with the request that follows. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 The same build is recorded as tests/fixtures/authorization/xargs-refusal-print.json: `ls | xargs rm` with the allow rules `Bash(rm *)` and `Bash(ls *)`, and `xargs rm` with none, in the default mode and in `dontAsk`. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC3 Given each `rm` of AC1, then the prompt's rows equal the recording. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 Given several pending calls and No to one, then each call's result, and the prompts that follow, equal the recording. Given Escape, then as recorded. Verify: a test at the shell seam compares the next request.
- [ ] AC5 Given an allowed program behind `xargs` in print mode and in `dontAsk`, then the refusal carries the recorded facts: the rules allow the program, not through `xargs`, and how to run it instead. Given no rule for the program, then the refusal is the ordinary one. Verify: a test at the print seam compares the fixture.
- [ ] AC6 The ledger rows of R35 and R40 have the state `delivered` with the new tests as proof and no gap, and the row of R38 cites them. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, and the shell in a pseudo-console at 120x40 with keys in, and the cell grid, the requests and the Session journal out.

## Scope

Owns: permission/prompt-details.
Touches shared: the Bash prompt (27 adds the dialog of a dangerous removal).
Out of scope: which command `xargs` may run (F09), the waiting of a prompt (33), and what the Model is told of a call that had started when it was stopped (f05-turns-and-streaming/13).

## Open questions

None.
