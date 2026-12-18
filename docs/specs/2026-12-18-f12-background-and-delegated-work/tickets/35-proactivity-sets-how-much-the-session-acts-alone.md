---
id: f12-background-and-delegated-work/35
type: story
title: "--proactivity sets how much the Session acts alone"
status: ready-for-agent
blocked_by: [33, 34]
covers: [R75]
areas: [proactivity]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 35: --proactivity sets how much the Session acts alone

## Outcome

A user can set how much initiative the Model takes, with `--proactivity <level>` or the variable, and the Model is told the level. Demo path: run print mode with `--proactivity ask`, then with `--proactivity proactive`, and read the main request: each carries a text that names the level.

## Why

The open work of R75. Spec: f12-background-and-delegated-work R75.

## Interfaces

Consumes (exists at this ticket's base):
- `CronCreate` (from 33). The text that tells the level also tells which of four tools the Session offers (AskUserQuestion, EnterPlanMode, ScheduleWakeup and CronCreate), so it can match the recording only when the last two exist.
- `ScheduleWakeup` (from 34), the other of those two tools.
- `--proactivity <level>` as a hidden root option that Ryuzi accepts and does not use (existing, `apps/cli/src/adapters/input/cli/hidden.rs`, `tests/fixtures/cli/hidden-options.json`).
Produces (exact, because no other ticket builds on it):
- `--proactivity <level>`: a hidden root option with the choices `ask`, `default` and `proactive`.

## Acceptance criteria

- [ ] AC1 Given print mode with `--proactivity ask`, then the first main request carries one added text for the setting, and that text carries these facts: the level, which of AskUserQuestion, EnterPlanMode, ScheduleWakeup and CronCreate the Session offers (in print mode the recording shows each), and that the level does not override plan mode, the permission mode or the rules on destructive and hard-to-reverse actions. Verify: an AS3 test with the mock Provider, against a new recording of the reference under `tests/fixtures/background/`. The text is prose sent to the Provider, so it is Ryuzi's own wording (ADR 0025, ADR 0079). The test asserts each fact and compares the place of the text in the request with the recording.
- [ ] AC2 Given print mode with `--proactivity default` and with no `--proactivity` and no variable, then the request carries what the recording shows for each: the added text, or none. Verify: an AS3 test against the same recording as AC1.
- [ ] AC3 Given `--proactivity proactive` alone, then the request carries what the recording shows. Given `RYUZI_PROACTIVE` set to a true value, with and without `--proactivity proactive`, and given `RYUZI_DISABLE_PROACTIVITY` set to a true value with `--proactivity ask` and with `--proactivity proactive`, then each request carries what the recording shows for that case. Verify: an AS3 test against the same recording as AC1, which sets the reference's `CLAUDE_CODE_PROACTIVE` and `CLAUDE_CODE_DISABLE_PROACTIVITY` (ADR 0004: Ryuzi reads only the `RYUZI_` names, and a recording sets the reference's names).
- [ ] AC4 Given `--proactivity bogus`, then stderr is `error: option '--proactivity <level>' argument 'bogus' is invalid. Allowed choices are ask, default, proactive.` with a newline, and the exit status is 1, before any request. Verify: an AS1 test with argv, against the reference's form for a choice option in `tests/fixtures/cli/forward-home-settings-choice.json` and a new case of the recording of AC1.
- [ ] AC5 The ledger row of R75 names its new proof and carries the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider (the requests), and an AS1 test with argv for the invalid choice. The option's name, its choices and the error texts match the recording word for word. The added text is compared by the facts it carries (ADR 0025, ADR 0079).

## Edge cases to pin

- `--proactivity` is still absent from root help (`tests/fixtures/cli/root-help.json`), because the reference's switch that shows it is off.
- `--proactivity` with no value still gives `error: option '--proactivity <level>' argument missing` (`tests/fixtures/cli/hidden-options.json`). The existing test guards it.

## Scope

Owns: proactivity, and the state and proof of the ledger row of R75.
Touches shared: the hidden-option parser (one option gains its choices).
Out of scope: changing the level during a Session (the `set_proactivity_level` control request is F11's, the keys are F02's), the text that withdraws a level, and scheduled work (33, 34).

## Hints (may be stale)

- The reference's levels are `["ask","default","proactive"]` and the default is `default` (`chunk-apeq4vjx.js`). The added text is a `proactivity` attachment there, and `proactive` also needs the proactivity gate to be on (`chunk-ck34z4n7.js`), so the recording must set `CLAUDE_CODE_PROACTIVE` where it needs it.
- Record only through the measurement harness (print mode, on loopback; its rules are in its `TASK-HEADER.md`). Cases are `argv` and `env` entries of a print case.
- Choice options are parsed like `--forward-home-settings` (`FORWARD_HOME_SETTINGS_CHOICES` in `apps/cli/src/adapters/input/cli/hidden.rs`).
- The items of this row are listed in `research/surface.md` of the family folder.

## Open questions

None.
