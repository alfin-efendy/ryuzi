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

`--effort` and `RYUZI_EFFORT_LEVEL` set the level of an interactive Session as well as a print run, and `maxEffortLevel` clamps every level above it from any source, without a notice. Demo path: launch the shell with `--effort` and a `maxEffortLevel` below it.

## Why

Row R35 is partial: `--effort` is read in print mode only, and Ryuzi reads neither effort variable. Row R37 is partial: the cap applies in print mode only and `maxEffortLevel` is not read. Spec: f04-provider-access-and-models R35, R37.

The variables of the two rows (`research/surface.md`) are `CLAUDE_CODE_EFFORT_LEVEL`, `CLAUDE_CODE_ALWAYS_ENABLE_EFFORT` and `CLAUDE_CODE_MAX_EFFORT_REMINDER`. Ryuzi reads them as `RYUZI_EFFORT_LEVEL`, `RYUZI_ALWAYS_ENABLE_EFFORT` and `RYUZI_MAX_EFFORT_REMINDER` and never reads the `CLAUDE_` names (ADR 0004). A recording sets the comparator's name, and Ryuzi's test sets the Ryuzi name. What the reference's own text adds (`chunk-w5hzhzjk.js`, `chunk-341r7msq.js`):
- `maxEffortLevel` clamps an `/effort` or `/model` pick, `--effort`, the effort variable and a Model's default. `modelSettings.<model>.maxEffortLevel` replaces it for that Model, and across settings files the lowest value wins. An effort that arrives in the request body by another route is not clamped.
- With the effort variable set, `/effort` answers "Not applied: <variable>=<value> overrides effort this session, and <level> is session-only (nothing saved)", with the variable's name.
- The effort variable takes `auto` and `unset` besides the levels (`chunk-341r7msq.js`). Before 2.1.346 an organization's cap of `low` or `medium` did not apply when the variable was `auto` or `unset`, or when the effort was a number (changelog 2.1.346). Ryuzi does not copy that.
- The levels a Model takes come from the Provider's listing or the settings (ADR 0034, amended 2026-12-16), and the cap sends a level the Model takes without a notice (ADR 0034).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 49 builds on it):
- The effort level of a Session from every source, with the cap of `maxEffortLevel`

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `--effort`, `CLAUDE_CODE_EFFORT_LEVEL`, `CLAUDE_CODE_ALWAYS_ENABLE_EFFORT` and `CLAUDE_CODE_MAX_EFFORT_REMINDER` in the shell, with the effort variable set to a level, to `auto`, to `unset` and to a number, each also under a `maxEffortLevel` of `low` and of `medium`, for the `/effort` answer when the variable is set, and for `maxEffortLevel` (top-level and per Model) from the option, the variable, the picker and a saved level, and for a level that `/effort` changes between two prompts on `claude-opus-5-5`, with the whole second request, is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, with the variables set under their Ryuzi names, when the shell is launched with each source, then the level in the header, the Effort panel and the request equal the recordings. Verify: a test at the terminal seam compares each fixture, and a print-mode test compares the request.
- [ ] AC3 Given `maxEffortLevel`, when a level above it comes from any source, `auto`, `unset` and a number in the variable included, then the request carries the cap and no notice is shown. Verify: a test at the terminal and executable seams.
- [ ] AC4 Given only the comparator's `CLAUDE_CODE_EFFORT_LEVEL` set, then the level is the Model's own. Verify: a test at the terminal seam.
- [ ] AC5 Given a Combo whose targets all name one Provider and Model, when the shell is launched with `--effort` or `/effort <level>` is submitted, then the level applies to each request of the Combo, as `--effort` does in print mode. Given a Combo of several Models, then both are refused with the line that ADR 0062 (amended 2026-12-20) gives the option, and no request is sent. Verify: a test at the terminal seam with two loopback accounts.
- [ ] AC6 The ledger rows of R35 and R37 name the new tests as proof and have no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. Print mode is observed at AS1 and the request at AS3.

## Edge cases to pin

- A level that changes between two prompts. For a Model that takes it, the reference can send the new level inside the conversation, at the Turn where it changes, so that the prompt cache is kept (`chunk-ct0ywn12.js`, `per_turn_effort_active`; changelog 2.1.347 brings it to more Providers). Ryuzi sends the level in `output_config.effort` of each request. Where the recording of AC1 holds the new level in a message, Ryuzi's second request holds it there too, and what f01-cli-and-print D46 says of `per_turn_effort_changed` has to be looked at again.

## Scope

Owns: effort/option-and-cap.
Touches shared: the effort clamp (`crates/ryuzi-engine/src/adapters/output/catalog.rs`), the settings reader (key reads) and the place of the effort in a Messages request.
Out of scope: the saved effort per Model (20), the organization's per-Model cap (a remote policy, ADR 0016), and the Models' own level tables (ADR 0034).

## Open questions

None.
