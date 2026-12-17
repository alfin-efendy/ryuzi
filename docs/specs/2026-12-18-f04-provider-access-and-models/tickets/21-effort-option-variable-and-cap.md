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

`--effort` and the effort variable set the level of an interactive Session as well as a print run, and `maxEffortLevel` clamps every level above it from any source, without a notice. Demo path: launch the shell with `--effort` and a `maxEffortLevel` below it.

## Why

Row R35 is partial: `--effort` is read in print mode only, and Ryuzi reads neither effort variable. Row R37 is partial: the cap applies in print mode only and `maxEffortLevel` is not read. Spec: f04-provider-access-and-models R35, R37.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `--effort` and the effort variable in the shell, and `maxEffortLevel` from the option, the variable, the picker and a saved level is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when the shell is launched with each source, then the level in the header, the Effort panel and the request equal the recordings. Verify: a test at the terminal seam compares each fixture, and a print-mode test compares the request.
- [ ] AC3 Given `maxEffortLevel`, when a level above it comes from any source, then the request carries the cap and no notice is shown. Verify: a test at the terminal and executable seams.
- [ ] AC4 The ledger rows of R35 and R37 name the new tests as proof and have no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. Print mode is observed at AS1 and the request at AS3.

## Scope

Owns: effort/option-and-cap.
Touches shared: the effort clamp (`crates/ryuzi-engine/src/adapters/output/catalog.rs`) and the settings reader (key reads).
Out of scope: the saved effort per Model (20).

## Open questions

None.
