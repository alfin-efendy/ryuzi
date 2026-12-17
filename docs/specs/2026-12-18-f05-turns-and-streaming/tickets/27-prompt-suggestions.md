---
id: f05-turns-and-streaming/27
type: story
title: "Prompt suggestions follow --prompt-suggestions and its setting"
status: ready-for-agent
blocked_by: []
covers: [R42]
areas: [turn/prompt-suggestions]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: Prompt suggestions follow --prompt-suggestions and its setting

## Outcome

`--prompt-suggestions`, the `promptSuggestionEnabled` setting and `CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION` turn on a predicted next prompt after each Turn, as the reference does. Demo path: finish a Turn with the option on and read the recorded suggestion in the composer.

## Why

Nothing records a prompt suggestion, and Ryuzi shows the option in help only. Spec: f05-turns-and-streaming R42.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a Turn that ends with the option on, off and with each of the setting and the variable, in print and interactive mode, with the suggestion request and the suggestion shown is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each recorded case in print mode, then the suggestion request and the record that carries the suggestion equal the recording. Verify: a test at the executable seam compares the fixtures.
- [ ] AC3 Given each recorded case in an interactive Turn, then the frames equal the recording, and a keypress takes or drops the suggestion as recorded. Verify: a test at the interactive seam compares the fixtures.
- [ ] AC4 The ledger row of R42 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/prompt-suggestions.
Touches shared: the root parser (one option becomes real).
Out of scope: the shape of the `prompt_suggestion` record (f01/R43).

## Hints (may be stale)

The reference declares the option in chunk-ht86dyvc.js.

## Open questions

None.
