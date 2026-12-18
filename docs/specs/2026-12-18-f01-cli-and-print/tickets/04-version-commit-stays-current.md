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

The build script can keep a stale commit: it reruns only when `HEAD`, its reflog, the branch ref or `packed-refs` change, so a state that moves none of those files leaves the old commit in the binary. Spec: f01-cli-and-print R5; ADR 0012.

## Interfaces

Consumes (exists at this ticket's base):
- The build script that records the commit as `RYUZI_BUILD_COMMIT` (existing).
- The printed form `Commit: ` and 40 lowercase hexadecimal characters and LF, and its absence when the build records none (ADR 0012, existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a repository whose branch ref is held in `packed-refs` and is then moved from another worktree of the same repository (for example by `git update-ref` run there), when the binary is rebuilt, then the commit line shows the 40-character commit that `HEAD` now names. Verify: a test of the build script's commit lookup against a temporary repository in that state.
- [ ] AC2 Given a repository on the reftable backend (`git init --ref-format=reftable`, which needs git 2.45 or later) and a new commit after the first build, when the binary is rebuilt, then the commit line shows the commit that `HEAD` names. Verify: the same test, second case.
- [ ] AC3 Given a repository with reflogs disabled (`core.logAllRefUpdates=false`) and a new commit after the first build, when the binary is rebuilt, then the commit line shows the new commit. Verify: the same test, third case.
- [ ] AC4 Given a repository with an unborn `HEAD` that is built once and then gets its first commit, when the binary is rebuilt, then the commit line shows the first commit. Verify: the same test, fourth case.
- [ ] AC5 The ledger row of R5 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The build script's commit lookup, run against temporary repositories, and the executable at AS1 for the printed line. Each case builds, changes the repository, builds again into the same target folder and reads the commit that the second build embedded, because the failure is a stale second build and cargo's decision to rerun the script is part of what is tested. The existing version tests guard the printed form.

A build where git cannot run already prints the version line only, because the script then records an empty commit. It stays a fifth case of the same test as a guard, not a criterion.

## Scope

Owns: build/commit.
Touches shared: none.
Out of scope: the version line itself and any other build metadata.

## Hints (may be stale)

ADR 0012 records the embedding of the build commit. The script is `apps/cli/build.rs`. The existing test `version_verbose_without_git_metadata` in `apps/cli/tests/cli_root.rs` builds a copy of the workspace with cargo; a package that holds a copy of the script and prints `env!("RYUZI_BUILD_COMMIT")` would keep the new cases fast. Run the tests through `./tools/test/test.ps1`, as `CONTRIBUTING.md` says.

## Open questions

None.
