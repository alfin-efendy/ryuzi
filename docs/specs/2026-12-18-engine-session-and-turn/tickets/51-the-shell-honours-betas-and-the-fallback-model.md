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

The shell honours `--betas` and `--fallback-model`, as print mode does, provided 47's fixtures show the comparator's shell does the same. Where print mode refuses a launch, the shell refuses it with the same message and status 1. The shell is not headless, but a launch option cannot give the consent that a fallback Model on another Provider needs (root spec, history dispatch rule; ADR 0034; ADR 0010), so the shell asks no consent for it. Demo path: launch the shell against the mock Provider with `--fallback-model` and a first request that the mock Provider fails the way that triggers the fallback; the Turn falls back once, and the mock Provider's log shows the next request naming the fallback Model.

## Why

The second part of the fifth drift of the spec's table. Spec: engine-session-and-turn R18, SC1, SC4, R21; D18, D36. The rule that the main Model is tried again at the start of each Turn is f05-turns-and-streaming R36 and the comparator's help (`tests/fixtures/cli/root-help.json`, the `--fallback-model` row).

## Interfaces

Consumes (exists at this ticket's base):
- The R18 fixtures under `tests/fixtures/context/` (from 47)
- The interactive invocation carries the four system prompt options from parsing, as `PrintOptions` does, and the shell passes them to the assembly as print mode does (from 50)
- Turn options gain a fallback Model, which the driver uses once, as print mode's `dispatch` does today (from 41)
Produces (exact, because 52 builds on it):
- The interactive invocation carries `--betas` and `--fallback-model` from parsing. The shell passes the betas to the assembly and the fallback Model to the driver as a Turn option, as print mode does.

## Acceptance criteria

- [ ] AC1 Given the arguments of an interactive launch with `--betas` and `--fallback-model`, when they are parsed, then the interactive invocation carries both values, and the checks that print mode's parser makes on them hold in the shell too: `--fallback-model` names one Model (`Error: --fallback-model requires one model.`), and `--betas` takes the characters the print parser accepts. Verify: a new unit test of the argument parsing in `apps/cli/src/adapters/input/cli.rs`.
- [ ] AC2 Given the shell launched with `--betas` on an Anthropic Model, when the first request goes out, then it carries the option's betas in the same header and form as print mode's first request does, and as 47's fixture records them. Verify: a new shell test that replays the fixture.
- [ ] AC3 Given the shell launched with `--betas` and a Model that is not Anthropic's, when the launch has chosen its Model, then the shell ends with `--betas requires an Anthropic model.` on stderr and status 1, and no request is sent, as print mode does (`apps/cli/src/main.rs`). 47 does not record this case, because the comparator has no other Provider. Verify: a new shell test.
- [ ] AC4 Given the shell launched with `--fallback-model` and a first request that fails the way that triggers the fallback, when the Turn runs, then the Turn sends its next request to the fallback Model once, and the answer of that request ends the Turn. A second prompt then goes out with the main Model in its first request. Verify: a new shell test against a recording Provider that checks the Model each request names.
- [ ] AC5 Given the shell launched with `--fallback-model` and, in turn, a fallback Model of another Provider than the launch's Model, a selector that resolves to no Model, and a Combo or an OpenCode Free route, when the launch has chosen its Model, then the shell ends with the message that print mode gives for that case and status 1, and asks no consent: `selection::refused` for the other Provider, `selection::unresolved` for the unknown Model, and `Cannot apply --fallback-model or --effort to this route.` for the route. Verify: a new shell test with the three cases; print mode's existing tests of these refusals pass unchanged.

## Test seam

Shell tests replaying 47's fixtures where a fixture exists, tests against a recording Provider for AC3 to AC5, and a unit test of the argument parsing. The existing tests guard the rest (SC1). This story passes the ticket command. It belongs to the chain of R18, which 52 ends, and the chain's landing follows the gate queue.

## Edge cases to pin

- The shell draws no new row for the fallback and writes no `model_fallback` record. Print mode's text mode says nothing of the switch (ADR 0034, f05 R36), and the record is F01's (`f01-cli-and-print` R34). If 47's fixture shows that the comparator's shell draws a notice, its note says so, and this ticket does not draw it.
- The fallback request goes only to the Provider the Turn's destination was pinned to at submit (root spec, history dispatch rule). If the user has since chosen a Model of another Provider with `/model`, no fallback request is sent, and the Turn ends with the overload error it would have without the option.
- If 47's note says the comparator's shell ignores either option, change no code for it and report. The spec's owner then narrows R18 with that reason.
- If 47 could not record a case, stop before any code change for that case and report; that part of R18 stays open. AC3 to AC5 have no such case, because print mode's behaviour decides them.
- Print mode keeps refusing these cases, with the same messages and exit codes.

## Scope

Owns: engine/session-assembly, engine/turn-driver, shell/launch, cli/arguments.
Touches shared: `apps/cli/src/adapters/input/cli.rs`.
Out of scope: the system prompt options (50); the instruction files of `--add-dir` folders (52); a notice row or a journal record for the switch; `--max-budget-usd` and `--max-turns` (D19).

## Hints (may be stale)

- Print mode's fallback is in `dispatch` in `apps/cli/src/adapters/input/print.rs` until 42, then in the driver. Its resolution is `print::fallback`, and the refusals of AC3 and AC5 are in the print arm of `apps/cli/src/main.rs`.
- `PrintOptions` and the interactive invocation are in `apps/cli/src/adapters/input/cli.rs`.

## Open questions

None.
