---
id: f01-cli-and-print/04
type: story
title: "The version line keeps the commit of the build"
status: ready-for-agent
blocked_by: []
covers: [R5]
areas: [build/commit]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: The version line keeps the commit of the build

## Outcome

`--version --verbose` prints the commit the build was made from in every repository state below, and never a stale one. Demo path: make a commit, rebuild, and run `ryuzi --version --verbose`.

## Why

The build script can keep a stale commit. Spec: f01-cli-and-print R5.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a repository whose HEAD moved through a packed ref changed from another worktree, when the binary is rebuilt, then the commit line shows the 40-character commit that HEAD names. Verify: a test of the build script's commit lookup against a temporary repository in that state.
- [ ] AC2 Given a repository on the reftable backend, then the commit line shows the commit that HEAD names. Verify: the same test, second case.
- [ ] AC3 Given a repository with reflogs disabled and a new commit, then the commit line shows the new commit. Verify: the same test, third case.
- [ ] AC4 Given a repository with an unborn HEAD and then its first commit, then the commit line shows the first commit after the rebuild. Verify: the same test, fourth case.
- [ ] AC5 Given a build where git cannot run, then `--version --verbose` prints the version line only and no commit line. Verify: the same test, fifth case.
- [ ] AC6 The ledger row of R5 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The build script's commit lookup, run against temporary repositories, and the executable at AS1 for the printed line. The existing version tests guard the printed form.

## Scope

Owns: build/commit.
Touches shared: none.
Out of scope: the version line itself and any other build metadata.

## Hints (may be stale)

ADR 0012 records the embedding of the build commit.

## Open questions

None.
