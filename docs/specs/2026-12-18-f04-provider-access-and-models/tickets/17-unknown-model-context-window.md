---
id: f04-provider-access-and-models/17
type: story
title: "An unknown Model gets an assumed context window and the 1M window can be turned off"
status: ready-for-agent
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

The reference decides "unknown" and the 1M window from its built-in catalog. Ryuzi has no catalog, but its Anthropic Provider already knows the window of the Model families that the compaction threshold needs, and it assumes 1,000,000 tokens for every other ID (`compaction_limits` in `crates/ryuzi-engine/src/adapters/output/anthropic/client.rs`). That last case is Ryuzi's "unknown". The window of another Provider's Model comes from its listing or stays unknown (ADR 0020), so no warning is written there.

Static reading of the reference, which the recordings confirm or correct (`chunk-dwrsmw7f.js`, `chunk-apeq4vjx.js`):

- The warning has two forms. For an ID near a known one it is `… doesn't recognize the model "<id>". Did you mean "<known id>"?`, and otherwise it is the recorded line.
- With `CLAUDE_CODE_MAX_CONTEXT_TOKENS` set to a positive number, no warning is written for an ID that the variable's window applies to.
- With `CLAUDE_CODE_DISABLE_UNKNOWN_MODEL_WINDOW_ENFORCEMENT` set, the window does not bound automatic compaction and no warning is written.
- With `CLAUDE_CODE_DISABLE_1M_CONTEXT` set, an alias with the suffix `[1m]` is refused with a text of its own that names the variable.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the "unknownId" case of `tests/fixtures/selection/print-model-alias-and-unknown.json`, when Ryuzi runs `-p --model` at the Anthropic Provider with an ID for which `compaction_limits` only assumes a window, then stderr holds the line `Ryuzi doesn't recognize the model "<id>", so it assumes a context window of 1m tokens. Update Ryuzi, or set RYUZI_MAX_CONTEXT_TOKENS to its real window.` and a second line that starts with `[ryuzi:unrecognized_model]` and carries the recorded JSON object, the request carries the ID unchanged, and stdout and the exit status equal the recording. The first line names the variable where the recorded one names a page of the vendor's manual (ADR 0003, ADR 0023). Given an ID near a known one, then the first line is the "Did you mean" form of the recording. Given another Provider, then neither line is written. Verify: a test at the executable seam compares the fixture, one case per form.
- [ ] AC2 Given `RYUZI_DISABLE_1M_CONTEXT` set, when a Model with the 1M window runs, then the window is the recorded smaller one. Given only `CLAUDE_CODE_DISABLE_1M_CONTEXT` set, then the window stays as it was, because Ryuzi never reads `CLAUDE_*` variables (ADR 0004). Verify: a test at the executable seam, after the reference's behaviour is recorded as a fixture by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, in print mode and in the shell at 120x40.
- [ ] AC3 Given `RYUZI_DISABLE_UNKNOWN_MODEL_WINDOW_ENFORCEMENT`, then the run behaves as recorded for the same unknown ID. Given `RYUZI_MAX_CONTEXT_TOKENS` set to a positive number, then the two lines are written or left out as the recording of `CLAUDE_CODE_MAX_CONTEXT_TOKENS` shows. Verify: a test at the executable seam, after the same recording, which also holds the "Did you mean" form.
- [ ] AC4 Given the shell instead of print mode, when it runs with the unknown ID, then the notice is drawn as the row that the recording of AC2 holds for the shell (`chunk-dwrsmw7f.js`, `M`), once, and with `RYUZI_MAX_CONTEXT_TOKENS` set as the recording shows. Verify: a test at the terminal seam, 120x40, compares the fixture.
- [ ] AC5 The ledger row of R30 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. The row of AC4 is observed at AS2.

## Scope

Owns: selection/context-window.
Touches shared: none.
Out of scope: the context meter (F07), the alias cases of the fixture (15) and the 404 cases of the fixture (F05).

## Open questions

None.
