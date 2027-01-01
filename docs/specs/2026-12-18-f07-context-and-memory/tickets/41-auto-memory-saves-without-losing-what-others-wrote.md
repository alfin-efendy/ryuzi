---
id: f07-context-and-memory/41
type: story
title: "Auto memory saves without losing what others wrote, and the shell shows it"
status: ready-for-agent
blocked_by: [30]
covers: [R42]
areas: [memory/saves]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 41: Auto memory saves without losing what others wrote, and the shell shows it

## Outcome

A save never overwrites a memory that the Model has not read, or a line that another Session added to the index. Saving ends when auto memory is turned off, also in an open or a resumed Session. The shell shows which memories were recalled and saved. Demo path: change a memory file from a second shell, let the mock Provider write the same file in the first, and read the refused write and the file.

## Why

Ticket 30 builds the folder, the index and the switches. This ticket holds what the reference repaired after 2.1.337 and the rows that no ticket names. Spec: f07-context-and-memory R42.

- 2.1.347 repaired "overwriting saved memories that it hadn't read, or lines that another session had added to `MEMORY.md`".
- 2.1.345 repaired "still saving memories in an open conversation after you turn auto-memory off", and 2.1.352 the same for a resumed conversation with the variable or `--safe-mode`.
- Since 2.1.345 the Model "can again act on a go-ahead that you asked it to remember".
- The reference draws a dim row `Recalled <n> memories` and a row for what a Turn saved, and the detailed transcript lists the files (chunk-d6s07s7y.js, `relevant_memories` and `memory_saved`).

## Interfaces

Consumes (exists at this ticket's base):
- One answer to whether auto memory is on, from `RYUZI_DISABLE_AUTO_MEMORY` (also from a settings file's `env` block), `--bare`, `--safe-mode` and `autoMemoryEnabled`, default on. (from 30)
- The auto-memory folder: `autoMemoryDirectory` when set, else `projects/<project-key>/memory/` in Ryuzi's profile, keyed by the git root or else the project root. (from 30)
- The rule that refuses a `Write` of a file that was not read or that changed since (existing, F08).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358 and the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the cases below run, then they are recorded as tests/fixtures/context/auto-memory-saves-120x40.json with the calls' results, the files, the next request and the rows. The cases are (a) a `Write` over a saved memory that the Session has not read, and over one that changed after its `Read`; (b) a `Write` of `MEMORY.md` after another process added a line; (c) auto memory turned off in `/memory` of an open Session, then a prompt whose scripted reply writes into the folder; (d) a Session with memories resumed with the variable set, and with `--safe-mode`; (e) a Turn that reads two memories and saves one, in the short and in the detailed transcript. Verify: manual: the fixture exists, names the build, and `make docs-check` accepts it.
- [ ] AC2 Given case (a), when Ryuzi runs it, then each write is refused as recorded, and the file on disk is unchanged. Verify: a test at the executable seam compares the results and the files.
- [ ] AC3 Given case (b), then the line that the other process added is still in `MEMORY.md` after the save. Verify: the same test.
- [ ] AC4 Given the cases (c) and (d), when the next prompt is sent, then its request carries no memory section and no index, and a write into the folder gets the permission question that any file outside the Workspace gets, as recorded. Verify: a test at the shell seam compares the requests and the prompt.
- [ ] AC5 Given case (e), then the rows of the recording show, with their counts, and Ctrl+O lists the files as recorded. Verify: a test at the shell seam compares the rows.
- [ ] AC6 Given auto memory on, when a request is sent, then the memory section of the system prompt says that a go-ahead which the user asked to remember may be acted on without asking again. Verify: a unit test of the section's facts; the words are Ryuzi's own (ADR 0025, ADR 0079).
- [ ] AC7 Given the new tests, when the ledger is updated, then the row of R42 in `ledger.md` has the state `delivered` with them as proof and no gap. Verify: `make docs-index` and `make docs-check` pass.

## Test seam

The executable at AS1 of the root spec for the saves and the shell at AS2, 120x40, for the switch and the rows, against the mock Provider, compared after the file name substitutions of ADR 0026.

## Edge cases to pin

- A new memory file needs no read first.
- Two Sessions that save at the same moment: the second write finds the index changed and reads it again.
- The `memory_saved` record on stdout is F01's (f01/R35).

## Scope

Owns: memory/saves.
Touches shared: the read state of the file tools (F08) and the shell's rows of a Turn (F02).
Out of scope: the folder, the index in the request and the panel (30), the limit of the index (42), consolidation (31) and team memory (R45, deferred).

## Open questions

None.
