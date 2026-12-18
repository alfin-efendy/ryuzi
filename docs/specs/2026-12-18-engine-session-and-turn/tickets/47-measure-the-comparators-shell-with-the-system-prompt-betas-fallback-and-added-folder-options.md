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
  - no system prompt option (the baseline): the system field of the first request
  - `--system-prompt`, `--system-prompt-file`, `--append-system-prompt` and `--append-system-prompt-file`: the system field of the first request
  - a missing system prompt file: what the shell shows, and whether it starts
  - `--betas` with an API key and an Anthropic Model: the betas of the first request
  - `--fallback-model` with a first request that fails the way that triggers print mode's fallback (three consecutive 529 answers, as `tests/fixtures/print/fallback-model-after-529.json` records for print mode): the requests that follow and the Model each one names, and what the shell shows. A second prompt follows the fallback, and its first request's Model is recorded. The comparator's help says the main Model is tried again at the start of each turn (`tests/fixtures/cli/root-help.json`, the `--fallback-model` row).
  - `--add-dir D` with the comparator's instruction-files variable set and an instruction file in D: the first request
- How a system field is recorded, because the comparator's own prose is not copied (ADR 0025, ADR 0044, ADR 0011):
  - the blocks of the field, in order, each with its `cache_control` and its length
  - the identity block's length with and without an append option, to show whether the interactive mode switches it
  - the text that a case's option supplies, verbatim, and the joins around it
  - the comparator's identity and main prompt text by placeholder and length only, as `tests/fixtures/context/system-prompt-options-print.json` does with `{identityDefault}` and `{bundledPrompt}`
- A note per case in the pull request: the comparator's shell honours the option, ignores it, or could not be measured, and why.
- One case is not on the list because it cannot be recorded: `--betas` with a Model that is not Anthropic's. The comparator has no Provider other than Anthropic's, and its help text limits `--betas` to "API key users only", which is a rule about the kind of sign-in. A user of another kind needs a sign-in, which the harness does not allow (no sign-in, no real credential). The note says so. Story 51 does not wait for a recording of that case.

## Acceptance criteria

- [ ] AC1 Given each case listed under Produces, when the reference build's shell runs it under `tools/conpty-capture` with `tools/mock-provider` on a loopback address and a dummy key, by the procedure of the epic's Binding constraints, then the case's fixture records the requests and the screen the case names, in the form Produces gives. Verify: the fixtures are in the pull request, each naming its case; the raw captures stay outside the repository, redacted as ADR 0011 says.
- [ ] AC2 Given the pull request, then it changes only files under `tests/fixtures/context/`. Verify: `git diff --stat` against the ticket's base.

## Test seam

No test: this ticket records fixtures only. 50, 51 and 52 replay them in their tests.

## Edge cases to pin

- A case the comparator's shell ignores, as Ryuzi's shell does today, is recorded all the same, and the note says so. The story that covers it then changes no code for it, and the spec's owner narrows R18 with that reason.
- A case that cannot be measured gets a note on what blocked it and no fixture. The story that covers it stops before any code change for it, and that part of R18 stays open.
- If the baseline and the append case show that the interactive mode's identity block does not switch with an append option, or has another structure than print mode's, the note says so. Story 50 then stops for the identity block (ADR 0044 would need an amendment).

## Scope

Owns: fixtures/context (new files only).
Touches shared: none.
Out of scope: any code change and any test (50, 51, 52); `--max-budget-usd` and `--max-turns`, which stay print-only (D19).

## Hints (may be stale)

- The comparator's name of the instruction-files variable is `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD`, and the file it reads in D is `CLAUDE.md`. ADR 0026 maps them to Ryuzi's `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD` and `AGENTS.md`. The fixture records the comparator's names, and story 52's test uses Ryuzi's (ADR 0004).
- Print mode's fallback is in `dispatch` in `apps/cli/src/adapters/input/print.rs`; the failure that triggers it is the one the mock Provider has to return.
- This ticket belongs to the chain of R18, which 52 ends. It lands on main with that chain, and the chain's landing follows the gate queue.

## Open questions

None.
