---
id: engine-session-and-turn/51
type: story
title: "The shell ignores --betas and honours --fallback-model"
status: ready-for-agent
blocked_by: [50]
covers: [R18, SC1, SC4, R21]
areas: [engine/session-assembly, engine/turn-driver/fallback, shell/launch, cli/arguments]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 51: The shell ignores --betas and honours --fallback-model

## Outcome

The shell ignores `--betas`, as `tests/fixtures/context/betas-shell.json` records for the comparator's shell: no beta header, no warning and no refusal, also with a Model that is not Anthropic's. The shell honours `--fallback-model`, as print mode does and as `tests/fixtures/context/fallback-model-shell.json` records. Where print mode refuses a launch for `--fallback-model`, the shell refuses it with the same message and status 1. The shell is not headless, but a launch option cannot give the consent that a fallback Model on another Provider needs (root spec, history dispatch rule; ADR 0034; ADR 0010), so the shell asks no consent for it. Demo path: launch the shell against the mock Provider with `--fallback-model` and a first request that the mock Provider fails the way that triggers the fallback; the Turn falls back once, and the mock Provider's log shows the next request naming the fallback Model.

## Why

The second part of the fifth drift of the spec's table. Spec: engine-session-and-turn R18, SC1, SC4, R21; D18, D36, D51. The rule that the main Model is tried again at the start of each Turn is f05-turns-and-streaming R36 and the comparator's help (`tests/fixtures/cli/root-help.json`, the `--fallback-model` row).

## Interfaces

Consumes (exists at this ticket's base):
- The R18 fixtures under `tests/fixtures/context/` (from 47)
- The interactive invocation carries the four system prompt options from parsing, as `PrintOptions` does, and the shell passes them to the assembly as print mode does (from 50)
- Turn options gain a fallback Model, which the driver uses once, as print mode's `dispatch` does today (from 41)
Produces (exact, because 52 builds on it):
- The interactive invocation accepts `--betas` and keeps none of its values, and it carries `--fallback-model` from parsing. The shell passes the fallback Model to the driver as a Turn option, as print mode does.

## Acceptance criteria

- [ ] AC1 Given the arguments of an interactive launch with `--betas` and `--fallback-model`, when they are parsed, then the launch is accepted, the interactive invocation carries the fallback Model and keeps no betas. The check that print mode's parser makes on `--fallback-model` holds in the shell too: it names one Model (`Error: --fallback-model requires one model.`). `--betas` takes the values the print parser accepts. Verify: a new unit test of the argument parsing in `apps/cli/src/adapters/input/cli.rs`.
- [ ] AC2 Given the shell launched with `--betas` on an Anthropic Model, when the first requests go out, then their beta headers equal those of the same launch without the option, as 47's fixture records. The shell shows no warning and writes nothing to stderr about the option. Verify: a new shell test that replays the fixture.
- [ ] AC3 Given the shell launched with `--betas` and a Model that is not Anthropic's, when the launch has chosen its Model, then the shell starts and sends its requests as it does without the option, with no refusal and no message about the option. Print mode's refusal does not apply, because the option has no effect in the shell (R18, D51). 47 does not record this case, because the comparator has no other Provider. Verify: a new shell test against a recording Provider.
- [ ] AC4 Given the shell launched with `--fallback-model` and a first request that fails the way that triggers the fallback, when the Turn runs, then the Turn sends its next request to the fallback Model once, and the answer of that request ends the Turn. A second prompt then goes out with the main Model in its first request. Verify: a new shell test against a recording Provider that checks the Model each request names.
- [ ] AC5 Given the shell launched with `--fallback-model` and, in turn, a fallback Model of another Provider than the launch's Model, a selector that resolves to no Model, and a Combo or an OpenCode Free route, when the launch has chosen its Model, then the shell ends with the message that print mode gives for that case and status 1, and asks no consent: `selection::refused` for the other Provider, `selection::unresolved` for the unknown Model, and `Cannot apply --fallback-model or --effort to this route.` for the route. Verify: a new shell test with the three cases; print mode's existing tests of these refusals pass unchanged.

## Test seam

Shell tests replaying 47's fixtures where a fixture exists, tests against a recording Provider for AC3 to AC5, and a unit test of the argument parsing. The existing tests guard the rest (SC1). This story passes the ticket command. It belongs to the chain of R18, which 52 ends, and the chain's landing follows the gate queue.

## Edge cases to pin

- The shell draws no new row for the fallback and writes no `model_fallback` record. Print mode's text mode says nothing of the switch (ADR 0034, f05 R36), and the record is F01's (`f01-cli-and-print` R34). 47's fixture shows that the comparator's shell draws a switch notice row above the reply (`tests/fixtures/context/fallback-model-shell.json`, `screen`). This ticket does not draw it; that row is a follow-up of its own.
- The fallback request goes only to the Provider the Turn's destination was pinned to at submit (root spec, history dispatch rule). If the user has since chosen a Model of another Provider with `/model`, no fallback request is sent, and the Turn ends with the overload error it would have without the option.
- `--betas` is ignored in the shell, as 47 recorded (R18, D51). No code adds a beta header, a warning or a refusal for it in the shell.
- If 47 could not record a case, stop before any code change for that case and report; that part of R18 stays open. AC4 and AC5 have no such case, because print mode's behaviour decides them, and AC3 follows R18.
- Print mode keeps refusing these cases, with the same messages and exit codes.

## Scope

Owns: engine/session-assembly, engine/turn-driver/fallback, shell/launch, cli/arguments.
Touches shared: `apps/cli/src/adapters/input/cli.rs`.
Out of scope: a beta header for `--betas` in the shell; the system prompt options (50); the instruction files of `--add-dir` folders (52); a notice row or a journal record for the switch; `--max-budget-usd` and `--max-turns` (D19).

## Hints (may be stale)

- Print mode's fallback is in `dispatch` in `apps/cli/src/adapters/input/print.rs` until 42, then in the driver. Its resolution is `print::fallback`. Print mode's refusal of `--betas` without an Anthropic Model, which the shell does not take over, and the refusals of AC5 are in the print arm of `apps/cli/src/main.rs`.
- `PrintOptions` and the interactive invocation are in `apps/cli/src/adapters/input/cli.rs`.

## Open questions

None.
