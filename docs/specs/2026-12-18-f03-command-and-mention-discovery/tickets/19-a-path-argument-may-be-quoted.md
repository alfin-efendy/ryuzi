---
id: f03-command-and-mention-discovery/19
type: story
title: "A command takes a quoted or dragged-in path"
status: ready-for-agent
blocked_by: []
covers: [R32]
areas: [discovery/path-arguments]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: A command takes a quoted or dragged-in path

## Outcome

`/add-dir "D:\my data"` and `/export "my notes.txt"` take the path between the quotes, as a terminal writes it when a file is dragged in. Demo path: type `/add-dir `, drag a folder with a space in its name into the terminal and press Enter. The question names the folder.

## Why

The changelog of 2.1.339 says "Fixed `/add-dir`, `/cd` and `/export` not accepting a quoted or dragged-in path". Ryuzi passes the argument on as typed (`add_directory` in `apps/cli/src/adapters/input/tui/conversation/panels.rs`), so the quotes become part of the name. Spec: f03-command-and-mention-discovery R32.

## Interfaces

Consumes (exists at this ticket's base):
- `/add-dir` and `/export` in the shell (existing).

Produces:
- `one function that turns a command's typed path argument into the path it names`, which `/cd` (f07-context-and-memory/13) takes too

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when `/add-dir`, `/cd` and `/export` get a path in double quotes, in single quotes, with an escaped space, with a quote on one side only, with a `file://` address, and typed as a bracketed paste with a trailing space, then the path that the command takes or the error it shows is recorded. Verify: the new fixture tests/fixtures/discovery/quoted-path-arguments-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each case for `/add-dir` and `/export`, then Ryuzi takes the recorded path or shows the recorded error. Verify: a test at the terminal seam compares the fixture, with a folder whose name holds a space.
- [ ] AC3 Given a path without quotes, with spaces in it, then it is taken as today. Verify: the existing tests of both commands pass.
- [ ] AC4 Given an existing folder whose name itself holds the typed quotes, where the file system allows such a name, then the recorded rule decides. Verify: a unit test of the function.
- [ ] AC5 The ledger row of R32 names the tests. Its gap names `/cd` until f07-context-and-memory/13 has built that command. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: discovery/path-arguments.
Touches shared: `/add-dir` (F09) and `/export` (F06), one call each.
Out of scope: what the commands do with the path.

## Open questions

None.
