---
id: f04-provider-access-and-models/21
type: story
title: "--effort, its variable and maxEffortLevel apply in every mode"
status: ready-for-agent
blocked_by: []
covers: [R35, R37]
areas: [effort/option-and-cap]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: --effort, its variable and maxEffortLevel apply in every mode

## Outcome

`--effort` and `RYUZI_EFFORT_LEVEL` set the level of an interactive Session as well as a print run, and `maxEffortLevel` clamps every level above it from any source, without a notice at the start or with a request. An `/effort` level above the cap says so in its answer. Demo path: launch the shell with `--effort` and a `maxEffortLevel` below it.

## Why

Row R35 is partial: `--effort` is read in print mode only, and Ryuzi reads neither effort variable. Row R37 is partial: the cap applies in print mode only and `maxEffortLevel` is not read. Spec: f04-provider-access-and-models R35, R37.

The variables of the two rows (`research/surface.md`) are `CLAUDE_CODE_EFFORT_LEVEL`, `CLAUDE_CODE_ALWAYS_ENABLE_EFFORT` and `CLAUDE_CODE_MAX_EFFORT_REMINDER`. Ryuzi reads them as `RYUZI_EFFORT_LEVEL`, `RYUZI_ALWAYS_ENABLE_EFFORT` and `RYUZI_MAX_EFFORT_REMINDER` and never reads the `CLAUDE_` names (ADR 0004). A recording sets the comparator's name, and Ryuzi's test sets the Ryuzi name. What the reference's own text adds (`chunk-w5hzhzjk.js`, `chunk-341r7msq.js`):
- `maxEffortLevel` clamps an `/effort` or `/model` pick, `--effort`, the effort variable and a Model's default. `modelSettings.<model>.maxEffortLevel` replaces it for that Model, and across settings files the lowest value wins. An effort that arrives in the request body by another route is not clamped.
- With the effort variable set, `/effort <level>` of another level saves that level and answers `<variable>=<value> overrides this session — clear it and <level> takes over` (case `t-var-high-set-low`). For a level that is not saved, such as `max`, it answers `Not applied: <variable>=<value> overrides effort this session, and max is session-only (nothing saved)` (case `t-var-high-set-max`).
- The effort variable takes `auto` and `unset` besides the levels (`chunk-341r7msq.js`). Before 2.1.346 an organization's cap of `low` or `medium` did not apply when the variable was `auto` or `unset`, or when the effort was a number (changelog 2.1.346). Ryuzi does not copy that.
- The levels a Model takes come from the Provider's listing or the settings (ADR 0034, amended 2026-12-16), and the cap sends a level the Model takes without a notice (ADR 0034).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 49 builds on it):
- The effort level of a Session from every source, with the cap of `maxEffortLevel`

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/selection/effort-option-variable-cap-120x40.json holds the option, the variables, both caps, `/effort` and a change of level between prompts, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given the recordings, with the variables set under their Ryuzi names, when the shell is launched with each source, then the level in the header, the Effort panel and the request equal the recordings. Verify: a test at the terminal seam compares each fixture, and a print-mode test compares the request.
- [ ] AC3 Given `maxEffortLevel`, when a level above it comes from any source, `auto`, `unset` and a number in the variable included, then the request carries the cap and no notice is shown. Verify: a test at the terminal and executable seams.
- [ ] AC4 Given only the comparator's `CLAUDE_CODE_EFFORT_LEVEL` set, then the level is the Model's own. Verify: a test at the terminal seam.
- [ ] AC5 Given a Combo whose targets all name one Provider and Model, when the shell is launched with `--effort` or `/effort <level>` is submitted, then the level applies to each request of the Combo, as `--effort` does in print mode. Given a Combo of several Models, then both are refused with the line that ADR 0062 (amended 2026-12-20) gives the option, and no request is sent. Verify: a test at the terminal seam with two loopback accounts.
- [ ] AC6 The ledger rows of R35 and R37 name the new tests as proof and have no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. Print mode is observed at AS1 and the request at AS3.

## Edge cases to pin

- A level that changes between two prompts. On `claude-opus-5-5` the level stands in `output_config.effort` of the request and of a system message in `messages`. After `/effort`, the next request keeps the earlier system message and holds a new one after the prompt, with the new level and no content (`secondRequestAfterEffortChange`). The request names the beta `per-turn-control-2026-07-01`. Ryuzi's second request holds the level in the same places, its `system/init` then says `per_turn_effort_active: true`, and a change to a Model that does not take the level there writes `system/per_turn_effort_changed` (f01-cli-and-print R34, D46; from the source, not recorded). `claude-sonnet-4-6` takes `output_config.effort` alone (case `t-change-between-prompts-sonnet`).
- The variable takes the five levels in any case, `auto`, `unset` and a number. With `auto`, `unset` or a number the request has no effort, and under a cap it has the cap. The header shows no level for `auto` and `unset`, and `● high` for `50` (cases `t-var-unset`, `t-var-50`). `ultracode`, an empty value and other words are ignored.
- The variable wins over `--effort` and over a saved level. `--effort` takes the five levels in any case and `ultracode`, which sends `xhigh`. Another value prints `Warning: Unknown --effort value 'auto' — ignoring it and using the default effort. Valid values: low, medium, high, xhigh, max.` (case `p-option-auto`).
- A top-level `effortLevel` in the user's settings changes nothing, and `modelSettings.<model>.effortLevel` applies (cases `p-saved-low`, `p-saved-model-high`).
- `modelSettings.<model>.maxEffortLevel` replaces `maxEffortLevel` of the same file, also with a higher level. A lower cap in another file wins over it (cases `p-cap-low-model-cap-high-option-xhigh`, `p-model-cap-high-user-global-low-project`). A cap that is no level is ignored.
- Under a cap the Effort panel shows only the levels up to it and `Higher effort levels are capped by your settings or organization.`. `/effort high` above a `medium` cap answers `Effort 'high' exceeds the cap for claude-opus-5-5 set by your settings or organization; set to 'medium' instead (this session only): …` (case `t-cap-medium-set`).
- `/model` with the variable set answers `Set model to Opus 5.5 and saved as your default for new sessions · effort stays high (set by CLAUDE_CODE_EFFORT_LEVEL); medium is saved`, with the Ryuzi name in Ryuzi (case `t-var-high-picker`).
- `/effort auto` with the variable at a level or a number answers `Cleared effort from settings, but <variable>=<value> still controls this session`, and `Effort level set to auto` with `auto` or `unset`.
- `CLAUDE_CODE_ALWAYS_ENABLE_EFFORT` and `CLAUDE_CODE_MAX_EFFORT_REMINDER` changed nothing that the recording observed. `claude-haiku-4-5` takes no effort with or without them.

## Scope

Owns: effort/option-and-cap.
Touches shared: the effort clamp (`crates/ryuzi-engine/src/adapters/output/catalog.rs`), the settings reader (key reads) and the place of the effort in a Messages request.
Out of scope: the saved effort per Model (20), the organization's per-Model cap (a remote policy, ADR 0016), and the Models' own level tables (ADR 0034).

## Open questions

None.
