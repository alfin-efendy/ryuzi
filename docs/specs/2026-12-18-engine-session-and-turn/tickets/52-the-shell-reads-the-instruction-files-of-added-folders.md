---
id: engine-session-and-turn/52
type: story
title: "The shell reads the instruction files of added folders"
status: ready-for-agent
blocked_by: [51]
covers: [R18, SC1, SC2, SC4, R21, R22]
areas: [engine/session-assembly, shell/launch]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 52: The shell reads the instruction files of added folders

## Outcome

With `--add-dir` and `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD` set, the shell reads the instruction files of the added folders and sends them to the Model, as print mode does, provided 47's fixture shows the comparator's shell does the same. The added folders already reach the shell's permission Places and environment message, and stay as they are. Demo path: launch the shell against the mock Provider with `--add-dir D`, the variable set and an instruction file in D, send a prompt, and read the file's instructions in the recorded request.

## Why

The last part of the fifth drift of the spec's table. Spec: engine-session-and-turn R18, SC1, SC2, SC4, R21, R22; D18, D36.

## Interfaces

Consumes (exists at this ticket's base):
- The R18 fixtures under `tests/fixtures/context/` (from 47)
- The interactive invocation accepts `--betas` and keeps none of its values, and it carries `--fallback-model` from parsing. The shell passes the fallback Model to the driver as a Turn option, as print mode does (from 51)
Produces (exact, because 48 comes after it in the assembly's module):
- The assembly reads the instruction files of `--add-dir` folders for both clients when `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD` is set.

## Acceptance criteria

- [ ] AC1 Given `--add-dir D` with `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD` set and an instruction file in D, when the shell's first request goes out, then it carries that file's instructions at the place 47's fixture records. Verify: a new shell test that replays the fixture.
- [ ] AC2 Given the assembly after this ticket, then it reads the instruction files of added folders for the shell entrypoint as for print, with no input that turns the reading off for one client. Verify: a review of the assembly's inputs and of the diff.

## Test seam

A shell test replaying 47's fixture. Guards: the same launch without the variable sends no instructions from D, as before (a second case of the new test); the existing tests guard the rest (SC1), among them print mode's tests of added folders, unchanged. This story ends the chain of R18, which also holds 47, 50 and 51, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds the whole chain before main fast-forwards to it (SC2, R22).

## Edge cases to pin

- If 47's note says the comparator's shell does not read these files, change no code and report. The spec's owner then narrows R18 with that reason.
- If 47 could not record the case, stop before any code change and report; that part of R18 stays open.

## Scope

Owns: engine/session-assembly, shell/launch.
Touches shared: the assembly's instruction context, which 48 changes after it.
Out of scope: the permission Places and the environment message of `--add-dir`, which the shell already has; the other options of R18 (50, 51).

## Hints (may be stale)

- ADR 0026 maps the comparator's `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD` to Ryuzi's `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD`.
- Instruction files are read in `crates/ryuzi-engine/src/adapters/output/instructions.rs`.
- The comparator's shell reads an added folder's instruction files only after the user answers "Yes, add it" in that folder's trust dialog. `tests/fixtures/context/added-folder-instructions-shell.json` records the dialog's rows (`trustScreen`) and the steps through it.

## Open questions

None.
