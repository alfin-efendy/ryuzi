---
id: engine-session-and-turn/51
type: story
title: "The shell honours --betas and --fallback-model"
status: ready-for-agent
blocked_by: [50]
covers: [R18, SC1, SC4, R21]
areas: [engine/session-assembly, engine/turn-driver, shell/launch, cli/arguments]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 51: The shell honours --betas and --fallback-model

## Outcome

The shell honours `--betas` and `--fallback-model`, as print mode does, provided 47's fixtures show the comparator's shell does the same. `--betas` without an Anthropic Model makes the shell do what the comparator's interactive mode does. Demo path: launch the shell against the mock Provider with `--fallback-model` and a first request that the mock Provider fails the way that triggers the fallback; the Turn falls back once, and the mock Provider's log shows the second request to the fallback Model.

## Why

The second part of the fifth drift of the spec's table. Spec: engine-session-and-turn R18, SC1, SC4, R21; D18, D36.

## Interfaces

Consumes (exists at this ticket's base):
- The R18 fixtures under `tests/fixtures/context/` (from 47)
- The interactive invocation carries the four system prompt options from parsing, as `PrintOptions` does, and the shell passes them to the assembly as print mode does (from 50)
- Turn options gain a fallback Model, which the driver uses once, as print mode's `dispatch` does today (from 41)
Produces (exact, because 52 builds on it):
- The interactive invocation carries `--betas` and `--fallback-model` from parsing. The shell passes the betas to the assembly and the fallback Model to the driver as a Turn option, as print mode does.

## Acceptance criteria

- [ ] AC1 Given the arguments of an interactive launch with `--betas` and `--fallback-model`, when they are parsed, then the interactive invocation carries both values. Verify: a new unit test of the argument parsing.
- [ ] AC2 Given the shell launched with `--betas` on an Anthropic Model, when the first request goes out, then it carries the betas as 47's fixture records. Verify: a new shell test that replays the fixture.
- [ ] AC3 Given the shell launched with `--betas` and a Model that is not Anthropic's, when it launches, then it does what 47's fixture records for the comparator's interactive mode. Verify: a new shell test that replays the fixture.
- [ ] AC4 Given the shell launched with `--fallback-model` and a first request that fails the way that triggers the fallback, when the Turn runs, then it sends the request once more to the fallback Model and shows what 47's fixture records. Verify: a new shell test against a recording Provider.

## Test seam

Shell tests replaying 47's fixtures, and a unit test of the argument parsing. The existing tests guard the rest (SC1). This story passes the ticket command. It belongs to the chain of R18, which 52 ends, and the chain's landing follows the gate queue.

## Edge cases to pin

- If 47's note says the comparator's shell ignores either option, change no code for it and report. The spec's owner then narrows R18 with that reason.
- If 47 could not record a case, stop before any code change for that case and report; that part of R18 stays open.
- Print mode keeps refusing `--betas` without an Anthropic Model, with the same message and exit code.

## Scope

Owns: engine/session-assembly, engine/turn-driver, shell/launch, cli/arguments.
Touches shared: `apps/cli/src/adapters/input/cli.rs`.
Out of scope: the system prompt options (50); the instruction files of `--add-dir` folders (52); `--max-budget-usd` and `--max-turns` (D19).

## Hints (may be stale)

- Print mode's fallback is in `dispatch` in `apps/cli/src/adapters/input/print.rs` until 42, then in the driver.
- `PrintOptions` and the interactive invocation are in `apps/cli/src/adapters/input/cli.rs`.

## Open questions

None.
