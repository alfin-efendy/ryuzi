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

`--prompt-suggestions`, the `promptSuggestionEnabled` setting and the variable (`CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION` in the reference, `RYUZI_ENABLE_PROMPT_SUGGESTION` in Ryuzi, by ADR 0004) decide whether a predicted next prompt follows each Turn, as the reference does. Demo path: finish a Turn with the option on and read the recorded suggestion in the composer.

## Why

Nothing records a prompt suggestion, and Ryuzi shows the option in help only. Spec: f05-turns-and-streaming R42.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).

Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a Turn that ends is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, in print and in an interactive Turn at 120x40, for these cases: nothing set, `--prompt-suggestions` bare and with each of `true`, `false`, `1`, `0`, `yes`, `no`, `on` and `off`, an invalid value, the `promptSuggestionEnabled` setting `false` and `true`, the variable on and off, and an option that disagrees with the setting or the variable. The fixture records whether a suggestion request follows the Turn, that request (its Model, its tools, its messages and where the instruction to predict the prompt sits), the `prompt_suggestion` record in stream-json, the composer frame that shows the suggestion, the effect of Tab, Enter and a typed character on it, and for an invalid value the stderr bytes and the exit status. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each recorded case in print mode, when Ryuzi runs it with the variable as `RYUZI_ENABLE_PROMPT_SUGGESTION`, then a suggestion request follows the Turn or not, as recorded, with the recorded Model relation to the Turn (where the recording shows a Model other than the Turn's, the Provider's configured helper Model carries the request, and without one the Turn's own Model does, because Ryuzi has no built-in Model, ADR 0001 and ADR 0007), tools, messages and instruction position, the `prompt_suggestion` record carries the reply's text as `suggestion`, and an invalid option value gives the recorded stderr and exit status. The instruction text is Ryuzi's own wording to the same behaviour (ADR 0025), compared by the facts the recording lists, not by its characters. Verify: a test at the executable seam compares the fixtures, and the review of the diff finds no copy of the reference's instruction.
- [ ] AC3 Given each recorded case in an interactive Turn, then the frames equal the recording, and a keypress takes or drops the suggestion as recorded. Verify: a test at the interactive seam compares the fixtures.
- [ ] AC4 Given a suggestion request in either mode, then it goes only to the Provider of the Turn's Active Model, and no suggestion request is sent after a Provider selection until a new prompt is submitted. Verify: the tests of AC2 and AC3 assert the destination of every request, and a test selects another Provider in a Session with history and sees no request before the next prompt (ADR 0001, ADR 0007, and the row "Selection confirmed; no new prompt submitted" of `research/interaction-contract.md`).
- [ ] AC5 The ledger row of R42 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`. A run that the recording gives no `--model` gets `--model claude-opus-5-5` (ADR 0020). The recorded lengths of the comparator's own prose are not compared (ADR 0025).

## Scope

Owns: turn/prompt-suggestions.
Touches shared: the root parser (one option becomes real) and the stream-json record writer (one record, which f01-cli-and-print/23 also records).
Out of scope: the keys and order of the `prompt_suggestion` record (f01/R43).

## Hints (may be stale)

The reference declares the option in chunk-ht86dyvc.js, with the choices `true`, `false`, `1`, `0`, `yes`, `no`, `on`, `off`, the preset `true` and the refusal text `Allowed choices are true, false, 1, 0, yes, no, on, off.`. Its setting text says suggestions are on when the key is absent or true (chunk-w5hzhzjk.js). The record is written after each result (chunk-jweyq8hm.js).

## Open questions

None.
