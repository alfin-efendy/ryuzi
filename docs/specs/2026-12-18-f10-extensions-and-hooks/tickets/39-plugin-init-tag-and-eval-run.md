---
id: f10-extensions-and-hooks/39
type: story
title: "plugin init, tag and eval run"
status: ready-for-agent
blocked_by: []
covers: [R64, R65, R76]
areas: [plugins/authoring]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 39: plugin init, tag and eval run

## Outcome

`plugin init` scaffolds a plugin, `plugin tag` tags a release, and `plugin eval`, `plugin eval init` and the hidden `plugin test` run and scaffold evaluation cases. Demo path: run `plugin init` in an empty folder and read what it writes.

## Why

Nothing records the five forms, and Ryuzi answers them as unsupported. Spec: f10-extensions-and-hooks R64, R65, R76.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `plugin init`, `plugin tag`, `plugin eval`, `plugin eval init` and `plugin test` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an empty folder, then `plugin init` writes the recorded files and `plugin tag` tags as recorded. Verify: a test at AS1 compares the fixtures.
- [ ] AC3 Given a plugin with evaluation cases, then `plugin eval`, `plugin eval init` and `plugin test` run and scaffold as recorded. Verify: a test per form at AS1 against the mock Provider.
- [ ] AC4 The ledger rows of R64, R65 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC5 R76: The hidden `code-review` subcommand tests the code review on a repository: `code-review eval` sets up the cases, reviews them and scores the comments, shows and labels them, exports them and finds reverts in the history. Verify: a test at the family's acceptance seam compares a new recording of the reference, and the ledger row of R76 names that test as its proof.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, the exit status and the files and tags.

## Scope

Owns: plugins/authoring.
Touches shared: none.
Out of scope: Validation (38).

## Open questions

None.
