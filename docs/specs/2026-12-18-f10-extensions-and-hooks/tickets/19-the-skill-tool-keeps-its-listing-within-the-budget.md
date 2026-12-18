---
id: f10-extensions-and-hooks/19
type: story
title: "The Skill tool keeps its listing within the budget"
status: ready-for-agent
blocked_by: []
covers: [R33]
areas: [skills/listing-budget]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: The Skill tool keeps its listing within the budget

## Outcome

The listing of available skills that goes to the Model stays within `skillListingBudgetFraction`, `skillListingMaxDescChars` and `SLASH_COMMAND_TOOL_CHAR_BUDGET`. Demo path: set the keys, print a turn with many skills and read the listing in the request's system text.

## Why

The two keys and the variable are not read, and Ryuzi lists every description whole. Spec: f10-extensions-and-hooks R33.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The listing of the skills a Model may invoke, which Ryuzi puts in the request's system text, one line for each skill with its name and description (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.337 run through the probe harness (see Hints), when a print run lists skills whose descriptions are longer than the default cut and whose lines together are longer than the default budget, then the length of each skill's line, the cut descriptions and which names stay are recorded as a fixture beside the existing ones in `tests/fixtures/extensions/`, with `skillListingMaxDescChars`, `skillListingBudgetFraction` and `SLASH_COMMAND_TOOL_CHAR_BUDGET` each set in one case. The recording keeps the listing's framing sentences as their length and markers, as `tests/fixtures/extensions/skill-tool-print.json` does for the system text (ADR 0025). Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `skillListingMaxDescChars` (1536 when unset), then each skill's description in the listing is cut at that many characters, as recorded. Verify: a test at AS1 compares each skill's entry (its name and its cut description) with the fixture.
- [ ] AC3 Given `skillListingBudgetFraction` (0.01 when unset), then the listing is held to the budget of the fraction times 4 characters for each token of the Model's context window, rounded down and at least 1, and when the lines are longer, the descriptions are shortened and every skill name stays, as recorded. When Ryuzi knows no context window for the Model, the window is 200000 tokens, as the reference's own formula takes it (`chunk-apeq4vjx.js`, the function `GMn`). Verify: a test at AS1 compares the length of each skill's line and the listing's total with the fixture, for a Model whose window the recording knows. A second test pins the fallback of 200000 tokens from the source (a static reading, not a recording).
- [ ] AC4 Given `SLASH_COMMAND_TOOL_CHAR_BUDGET` set, then its value is the whole budget and `skillListingBudgetFraction` is not used, as recorded. The variable keeps its name, because it carries no `CLAUDE_` prefix (ADR 0004). Verify: a test at AS1 compares the fixture.
- [ ] AC5 The ledger row of R33 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests. The listing sits in the request's system text, which the recordings keep as lengths and markers. The tests compare the functional part of the listing, which is each skill's name and its description as cut, and the lengths. The framing sentence is Ryuzi's own wording (ADR 0025), so a test compares it by its marker and does not copy the reference's sentence.

## Scope

Owns: skills/listing-budget.
Touches shared: none.
Out of scope: The call of the tool, which is delivered. The `when_to_use` guidance that the reference joins to a description (21) and a skill that `skillOverrides` lists as `name-only` (23).

## Hints (may be stale)

The reference's budget code is in `chunk-apeq4vjx.js` of the reference modules: `gao` (the cut), `GMn` (the budget) and `t_o` (the listing); the settings' descriptions are in `chunk-w5hzhzjk.js`. Ryuzi builds the listing once for a catalog (`Catalog::skill_listing` in `crates/ryuzi-engine/src/domain/command.rs`, kept by `set_skills` in `crates/ryuzi-engine/src/application/tools.rs`), while the budget follows the Model of each request. The harness rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`.

## Open questions

None.
