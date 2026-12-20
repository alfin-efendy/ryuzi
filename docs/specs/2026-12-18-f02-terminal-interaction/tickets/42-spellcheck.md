---
id: f02-terminal-interaction/42
type: story
title: "The draft marks misspelled words"
status: ready-for-agent
blocked_by: []
covers: [R53]
areas: [composer/spelling]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 42: The draft marks misspelled words

## Outcome

Demo path: Enable `spellcheck` and type a correct word beside a misspelling. The draft marks the misspelling with the chosen style.

## Why

The shell accepts the setting without consulting a checker. Spec: f02-terminal-interaction R53.

## Interfaces

Consumes (exists at this ticket's base):
- The settings reader, child process adapter and styled draft (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `draft-spelling-120x40.json` through the stock harness. Use only test executables such as `aspell.exe` from `tools/` on a controlled PATH for `aspell`, `hunspell` and `ispell`. Log arguments, pipe lines and responses. Try `checker` auto and each named checker, `language`, default and explicit `color`, enabled, disabled, unset and missing checker. Put the block separately in user, flag, managed and project settings. Capture styled spans before and after correction. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Only the recorded settings sources can start a checker. Match PATH selection, `-a`, language arguments (`--lang=<language>` for aspell) and `^` input lines. Compare `spellcheck.enabled` with the block absent. For unreachable sources use chunk-w5hzhzjk.js `spellcheck` and chunk-7efwbsvy.js `dbt`. Verify: compare the stand-in logs at AS4 and test source precedence.
- [ ] AC3 Match the recorded underline and colour for correct (`*`, `+`, `-`) and incorrect (`&`, `#`) answers. Ignore stale answers after edits. Verify: AS2 compares styled cells and cursor across AC1.
- [ ] AC4 Apply `BVo` and `HVo` in chunk-7efwbsvy.js to exclude words over 128 characters or containing whitespace or controls. Drop an unresponsive checker at `OVo` (15000 ms). Verify: unit tests at both limits with a controlled clock.
- [ ] AC5 Update the proof and state of R53 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: composer/spelling.
Touches shared: settings and draft styling.
Out of scope: installing a dictionary or changing the system PATH.

## Open questions

None.
