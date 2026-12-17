---
id: f03-command-and-mention-discovery/10
type: story
title: "The @ file index reads ignore files and honours respectGitignore"
status: ready-for-agent
blocked_by: []
covers: [R21]
areas: [discovery/file-index]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: The @ file index reads ignore files and honours respectGitignore

## Outcome

The @ file index applies `.ignore`, `.rgignore` and `respectGitignore` and handles submodules as the reference does. Demo path: put a name in `.ignore`, type `@` and see it left out.

## Why

Row R21 is partial: Ryuzi does not read `.ignore`, `.rgignore` or `respectGitignore`, and `respectGitignore: false` and submodules are unmeasured. Spec: f03-command-and-mention-discovery R21.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- The @ file index, with its ignore rules, as the one source of file rows.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `.ignore`, `.rgignore`, `respectGitignore: false` and a submodule, in a git repository and outside it is recorded or confirmed in new fixtures under `tests/fixtures/discovery/`, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a name in `.ignore` or `.rgignore`, when `@` lists the index, then the name is left out as recorded. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given `respectGitignore: false`, then ignored files are offered as recorded. Verify: a test at the terminal seam compares the fixture.
- [ ] AC4 Given a repository with a submodule, then the index lists it as recorded. Verify: a test at the terminal seam compares the fixture.
- [ ] AC5 The ledger row of R21 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

## Scope

Owns: discovery/file-index.
Touches shared: the settings reader (one key, `respectGitignore`).
Out of scope: the `fileSuggestion` command (13), what a submitted mention sends (F07).

## Hints (may be stale)

The reference reads `[".ignore",".rgignore"]` in chunk-bvx2hrjb.js.

## Open questions

None.
