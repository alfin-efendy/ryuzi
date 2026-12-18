---
id: f04-provider-access-and-models/17
type: story
title: "An unknown Model gets an assumed context window and the 1M window can be turned off"
status: draft
blocked_by: []
covers: [R30]
areas: [selection/context-window]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: An unknown Model gets an assumed context window and the 1M window can be turned off

## Outcome

A Model that the build does not know is given an assumed context window with the recorded warning, and the 1M context window can be turned off with `RYUZI_DISABLE_1M_CONTEXT`. Demo path: run `ryuzi -p --model` with an unknown ID and read stderr.

## Why

Row R30 is measured: `tests/fixtures/selection/print-model-alias-and-unknown.json` records the warning, and Ryuzi writes none and reads neither variable. The variables are `CLAUDE_CODE_DISABLE_1M_CONTEXT`, which Ryuzi reads as `RYUZI_DISABLE_1M_CONTEXT` (ADR 0004), and `CLAUDE_CODE_DISABLE_UNKNOWN_MODEL_WINDOW_ENFORCEMENT`, read as `RYUZI_DISABLE_UNKNOWN_MODEL_WINDOW_ENFORCEMENT` (both are R30 items in `research/surface.md`). Spec: f04-provider-access-and-models R30.

The ticket waits for two answers. The reference decides "unknown" and the 1M window from its built-in catalog. The recording itself says that the warning "comes from the built-in catalog and has no counterpart without one", and ADR 0020 gives a window that no listing reports as 0 and bars a table of Ryuzi's own.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the "unknownId" case of `tests/fixtures/selection/print-model-alias-and-unknown.json`, when Ryuzi runs `-p --model` with an ID that its rule calls unknown, then stderr holds the recorded line with the product name substituted (ADR 0003), the request carries the ID unchanged, and stdout and the exit status equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given `RYUZI_DISABLE_1M_CONTEXT` set, when a Model with the 1M window runs, then the window is the recorded smaller one. Given only `CLAUDE_CODE_DISABLE_1M_CONTEXT` set, then the window stays as it was, because Ryuzi never reads `CLAUDE_*` variables (ADR 0004). Verify: a test at the executable seam, after the reference's behaviour is recorded as a fixture by the measuring rules of `AGENTS.md`.
- [ ] AC3 Given `RYUZI_DISABLE_UNKNOWN_MODEL_WINDOW_ENFORCEMENT`, then the run behaves as recorded for the same unknown ID. Verify: a test at the executable seam, after the same recording.
- [ ] AC4 The ledger row of R30 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider.

## Scope

Owns: selection/context-window.
Touches shared: none.
Out of scope: the context meter (F07), the alias cases of the fixture (15) and the 404 cases of the fixture (F05).

## Open questions

- What makes a Model unknown in Ryuzi without a built-in catalog, and what window is assumed? AC1 to AC3 cannot be written before this is answered. Waits for an owner ruling.
- What does the stderr line say for Ryuzi? The recorded line ends "Update {productName}, or see {modelConfigDocsUrl} to set the window." and a second line starts with the tag `[claude-code:unrecognized_model]`, which names the comparator. Waits for an owner ruling (ADR 0003, ADR 0023).
