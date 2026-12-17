---
id: f04-provider-access-and-models/23
type: story
title: "Fast mode is turned on or off per Session or saved"
status: ready-for-agent
blocked_by: []
covers: [R39]
areas: [thinking/fast-mode]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: Fast mode is turned on or off per Session or saved

## Outcome

`/fast`, `--fast-mode` and the fast-mode settings turn fast mode on or off. Demo path: run `/fast` and read the next request.

## Why

Row R39 is unmeasured: nothing records fast mode, and Ryuzi lists `/fast` with no effect and refuses `--fast-mode`. Spec: f04-provider-access-and-models R39.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `/fast`, `--fast-mode` and the fast-mode settings is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when fast mode is turned on, off or saved, then the cells, the saved settings and the request equal the recordings, and `--fast-mode` no longer ends in `ryuzi: unsupported invocation`. Verify: a test at the terminal and executable seams compares each fixture.
- [ ] AC3 The ledger row of R39 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. The option is observed at AS1 and the request at AS3.

## Scope

Owns: thinking/fast-mode.
Touches shared: the option parser (one option).
Out of scope: the keybinding `chat:fastMode` (F02).

## Open questions

None.
