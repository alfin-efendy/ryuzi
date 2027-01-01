---
id: f04-provider-access-and-models/15
type: story
title: "The default-Model variables remap the aliases and the picker"
status: ready-for-agent
blocked_by: []
covers: [R26]
areas: [selection/default-model-variables]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: The default-Model variables remap the aliases and the picker

## Outcome

The default-Model variables remap the aliases and the picker's rows of the Anthropic Provider, with their names and descriptions, and add one custom Model option. Demo path: set `ANTHROPIC_DEFAULT_OPUS_MODEL` to an ID and open `/model`.

## Why

Row R26 is measured: the fixture records the variables for the session-naming request only, and Ryuzi reads none of them. Spec: f04-provider-access-and-models R26 and its anti-goal (no invented Model ID).

Static reading of the reference, which the recording confirms or corrects (`chunk-48dbct1s.js`, `$Fe`, `QU` and `ADt`): `ANTHROPIC_DEFAULT_MODEL` sets what `default` means. Its value is ignored when it is `default` or `inherit`, and under `enforceAvailableModels`. A variable with the suffix `_SUPPORTED_CAPABILITIES` beside a family variable or the custom option turns effort and thinking on for an ID that the build does not know. And since 2.1.354 Enter on the row of a saved alias keeps the alias in the settings, where it wrote the resolved ID before, so that the setting went on naming an old Model (changelog 2.1.354).

The variables are Provider-owned, so they keep their names (ADR 0004) and belong to the Anthropic Provider (ADR 0042). They are, from `research/surface.md`: `ANTHROPIC_DEFAULT_OPUS_MODEL`, `ANTHROPIC_DEFAULT_SONNET_MODEL`, `ANTHROPIC_DEFAULT_HAIKU_MODEL` and `ANTHROPIC_DEFAULT_FABLE_MODEL`, each with a `_NAME`, a `_DESCRIPTION` and a `_SUPPORTED_CAPABILITIES` variable; `ANTHROPIC_DEFAULT_MODEL`; and `ANTHROPIC_CUSTOM_MODEL_OPTION` with `ANTHROPIC_CUSTOM_MODEL_OPTION_NAME`, `ANTHROPIC_CUSTOM_MODEL_OPTION_DESCRIPTION` and `ANTHROPIC_CUSTOM_MODEL_OPTION_SUPPORTED_CAPABILITIES`. Ryuzi has no built-in alias: an alias exists only through a Provider's catalog or the user's configuration (research/register.md, "Differences under ADR 0001"), and here the variable is that configuration.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because another ticket builds on it):
- The reading of the default-Model variables as aliases and picker rows, as the recordings hold them

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the picker and the aliases under each variable of the list above (each family variable alone, with its name and description variables, `ANTHROPIC_DEFAULT_MODEL` with an ID, with `default` and with `inherit`, each family and the custom option with its capabilities variable and a request after it, the custom Model option with its name and description variables, and Enter on the row of a saved alias) is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when a family variable names an ID, then `--model <family>` and `ANTHROPIC_MODEL=<family>` send that ID unchanged to the Anthropic Provider, and the picker's row for the family shows the name and the description from the recording's variables, inside the Anthropic group. Verify: a test at the terminal seam compares the label and description text of each row with its fixture, and a print-mode test compares the `model` of the request.
- [ ] AC3 Given the custom option variables, then the picker shows one extra row with the recorded name and description, which selects the ID that the variable names. Verify: a test at the terminal seam compares the row with its fixture.
- [ ] AC4 Given no default-Model variable, then no alias and no row of those families appears, and no Model ID of Ryuzi's own is sent. Verify: a test at the terminal seam and a print-mode test with the variables unset.
- [ ] AC5 Given `ANTHROPIC_DEFAULT_MODEL` with an ID, then `--model default` sends that ID to the Anthropic Provider, and a print run with no other Model configured uses it in place of the line `Error: No model is configured. …` (ADR 0020, as amended 2027-01-01). Given the values that the recording shows as ignored, then the run behaves as without the variable. Verify: a print-mode test compares the `model` of the request and the stderr line.
- [ ] AC6 Given a custom ID with its capabilities variable, then the request carries the effort and thinking members of the recording, and without the variable it carries none that the recording lacks. Verify: a test at the recording endpoint compares the fixture.
- [ ] AC7 Given an alias saved as `model`, when Enter is pressed on its row in `/model`, then the settings file still holds the alias and not the ID. Given the variable names another ID at the next launch, then the next request carries the new ID. Verify: a test at the terminal seam reads the settings file and the request.
- [ ] AC8 The ledger row of R26 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. The resolved ID is observed at AS3.

## Scope

Owns: selection/default-model-variables.
Touches shared: the Model resolver (`crates/ryuzi-engine/src/domain/model.rs`, one source of aliases).
Out of scope: the allowlist and the denylist (18), the helper Model that names a Session (16), and the catalog prices, labels and `Default (recommended)` text of the recording, which come from the reference's built-in catalog (ADR 0001).

## Open questions

None.
