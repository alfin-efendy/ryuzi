---
id: f03-command-and-mention-discovery/13
type: story
title: "The fileSuggestion setting replaces the built-in file index"
status: ready-for-agent
blocked_by: [10]
covers: [R27]
areas: [discovery/file-suggestion]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: The fileSuggestion setting replaces the built-in file index

## Outcome

The `fileSuggestion` setting replaces the built-in file index with a command's output for @ suggestions, and is skipped with the recorded debug line in a folder nobody trusted. Demo path: set the key to a script that prints two paths, type `@` and see both.

## Why

Row R27 is unmeasured: nothing records the command, and Ryuzi only knows the key's name. Spec: f03-command-and-mention-discovery R27.

## Interfaces

Consumes (exists at this ticket's base):
- The @ file index with its ignore rules (from 10).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a `fileSuggestion` command in a trusted folder, in a folder nobody trusted, and a command that fails is recorded or confirmed in new fixtures under `tests/fixtures/discovery/`, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a command that prints paths, when `@` lists suggestions in a trusted folder, then the rows equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given a folder nobody trusted, then the command is not run and the debug line equals the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC4 Given a command that fails, then the list behaves as recorded. Verify: a test at the terminal seam compares the fixture.
- [ ] AC5 The ledger row of R27 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

## Scope

Owns: discovery/file-suggestion.
Touches shared: the settings reader (one key, `fileSuggestion`).
Out of scope: the settings sources and trust (F09), the built-in index (10).

## Hints (may be stale)

The reference declares the key in chunk-w5hzhzjk.js and the skip line in chunk-apeq4vjx.js.

## Open questions

None.
