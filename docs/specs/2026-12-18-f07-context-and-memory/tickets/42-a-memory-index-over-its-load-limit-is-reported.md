---
id: f07-context-and-memory/42
type: story
title: "A MEMORY.md over its load limit is reported"
status: ready-for-agent
blocked_by: [07, 30]
covers: [R52]
areas: [memory/size-warning]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 42: A MEMORY.md over its load limit is reported

## Outcome

With auto memory on, a `MEMORY.md` over 200 lines or 25 KB raises a warning at start and a line in `/status`. Demo path: seed an index of 201 lines, start the shell and read the warning, then run `/status`.

## Why

The index is cut when it is loaded, and a user has to learn that the rest is not read. 2.1.354 "Added a start-up warning and a `/status` line when auto memory's `MEMORY.md` is over its 200-line or 25KB load limit". The texts are not in the changelog, so the recording gives them. Spec: f07-context-and-memory R52.

## Interfaces

Consumes (exists at this ticket's base):
- The start-up warning and the `/status` line of an instruction file over its limit (from 07)
- One answer to whether auto memory is on, from `RYUZI_DISABLE_AUTO_MEMORY` (also from a settings file's `env` block), `--bare`, `--safe-mode` and `autoMemoryEnabled`, default on. (from 30)
- The auto-memory folder: `autoMemoryDirectory` when set, else `projects/<project-key>/memory/` in Ryuzi's profile, keyed by the git root or else the project root. (from 30)
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358 and the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the shell starts at 120x40 and `/status` opens, and when a print run ends, then the screens, stdout and stderr are recorded as tests/fixtures/context/memory-index-limit-120x40.json. The cases are an index of 200 and of 201 short lines, one of few lines at 24, 25 and 26 KB, one over both limits, one beside an instruction file over its own limit, and the index of 201 lines with auto memory off. Verify: manual: the fixture exists, names the build and the two limits as the cases found them, and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi starts in the same folders, then the warning and its place equal the recording, with the path and the counts of Ryuzi's own file and the product's name replaced (ADR 0003). Verify: a test at the shell seam compares each case.
- [ ] AC3 Given the same cases, when `/status` opens, then its line equals the recording, and the cases under the limit or with auto memory off have none. Verify: the same test.
- [ ] AC4 Given an index of 201 lines, when a request is sent, then it holds as much of the index as the warning says is loaded. Verify: a test at the executable seam reads the request with the limit of 30.
- [ ] AC5 Given the new tests, when the ledger is updated, then the row of R52 in `ledger.md` has the state `delivered` with them as proof and no gap. Verify: `make docs-index` and `make docs-check` pass.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40, and the executable at AS1 for print mode, with a seeded memory folder.

## Scope

Owns: memory/size-warning.
Touches shared: `/status` (one line) and the start-up warnings.
Out of scope: cutting the index (30) and the limits of instruction files (07).

## Open questions

None.
