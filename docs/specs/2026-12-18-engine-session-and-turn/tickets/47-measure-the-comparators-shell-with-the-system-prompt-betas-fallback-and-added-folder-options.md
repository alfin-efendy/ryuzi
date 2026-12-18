---
id: engine-session-and-turn/47
type: task
title: "Measure what the comparator's shell does with the system prompt, betas, fallback and added-folder options"
status: ready-for-agent
blocked_by: []
covers: [R18]
areas: [fixtures/context]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 47: Measure what the comparator's shell does with the system prompt, betas, fallback and added-folder options

## Outcome

Fixtures under `tests/fixtures/context/` record what the comparator's interactive mode does with each launch option of R18, case by case. Nothing else changes: no code and no test. The three stories of R18 (50, 51 and 52) replay these fixtures, and each one stops for a case the comparator's shell ignores or that could not be measured.

## Why

R18 is a drift fix, and a drift fix records the comparator's behaviour first, before any code changes (spec, Constraints). The cases are many and serve three stories, so the measurement is a ticket of its own. Spec: engine-session-and-turn R18; Constraints; D18, D36.

## Interfaces

Consumes (exists at this ticket's base):
- The reference build 2.1.337 outside the repository, `tools/conpty-capture` and `tools/mock-provider` (existing).
Produces (exact, because 50, 51 and 52 build on it):
- The R18 fixtures under `tests/fixtures/context/`, in the root spec's proof forms, one per case or one with a named entry per case. The cases:
  - `--system-prompt`, `--system-prompt-file`, `--append-system-prompt` and `--append-system-prompt-file`: the system field of the first request
  - a missing system prompt file: what the shell shows, and whether it starts
  - `--betas` on an Anthropic Model: the betas of the first request
  - `--betas` on a Model that is not Anthropic's, where the comparator allows one: what the shell shows, and whether it starts
  - `--fallback-model` with a first request that fails the way that triggers print mode's fallback: the requests that follow, and what the shell shows
  - `--add-dir D` with the comparator's instruction-files variable set and an instruction file in D: the first request
- A note per case in the pull request: the comparator's shell honours the option, ignores it, or could not be measured, and why.

## Acceptance criteria

- [ ] AC1 Given each case listed under Produces, when the reference build's shell runs it under `tools/conpty-capture` with `tools/mock-provider` on a loopback address and a dummy key, by the procedure of the epic's Binding constraints, then the case's fixture records the requests and the screen the case names. Verify: the fixtures are in the pull request, each naming its case; the raw captures stay outside the repository, redacted as ADR 0011 says.
- [ ] AC2 Given the pull request, then it changes only files under `tests/fixtures/context/`. Verify: `git diff --stat` against the ticket's base.

## Test seam

No test: this ticket records fixtures only. 50, 51 and 52 replay them in their tests.

## Edge cases to pin

- A case the comparator's shell ignores, as Ryuzi's shell does today, is recorded all the same, and the note says so. The story that covers it then changes no code for it, and the spec's owner narrows R18 with that reason.
- A case that cannot be measured gets a note on what blocked it and no fixture. The story that covers it stops before any code change for it, and that part of R18 stays open.

## Scope

Owns: fixtures/context (new files only).
Touches shared: none.
Out of scope: any code change and any test (50, 51, 52); `--max-budget-usd` and `--max-turns`, which stay print-only (D19).

## Hints (may be stale)

- The comparator's name of the instruction-files variable is `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD` (ADR 0026 maps it to Ryuzi's `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD`).
- Print mode's fallback is in `dispatch` in `apps/cli/src/adapters/input/print.rs`; the failure that triggers it is the one the mock Provider has to return.
- This ticket belongs to the chain of R18, which 52 ends. It lands on main with that chain, and the chain's landing follows the gate queue.

## Open questions

None.
