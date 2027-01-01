---
id: f12-background-and-delegated-work/140
type: story
title: "An attached Session draws straight rows, and a killed attach leaves a usable terminal"
status: ready-for-agent
blocked_by: []
covers: [R44]
areas: [sessions/attach-terminal]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 140: An attached Session draws straight rows, and a killed attach leaves a usable terminal

## Outcome

A background Session that is opened on Windows stands straight from its first drawing. When the process of `ryuzi attach` is killed, the person gets the terminal back. Demo path: attach to a Session, end the `attach` process from another window, and type a command in the first one.

## Why

Two entries on `attach` had no ticket. Spec: f12-background-and-delegated-work R44.

- 2.1.352: "Windows: Fixed rows shifting one column further left on each line after opening a background session, until the window was resized". Ryuzi's Client writes what the Session's pseudo-console gives into its own console. Reading the code does not show whether the rows can shift there, so a test does.
- 2.1.341: "Fixed the terminal being left unusable when `claude attach` is killed, and the keyboard staying stuck after another program exits; pressing Enter now brings it back". Ryuzi has the first fault, by reading: its Client gives the modes back at a detach, at an interrupt, at a panic and when the service ends (`crates/ryuzi-engine/src/adapters/output/daemon/client.rs`). A Client that is ended from outside runs none of that, and the console keeps the alternate buffer, the mouse reports and the raw input.

## Interfaces

Consumes (exists at this ticket's base):
- `attach`, its Client and the modes that it sets and resets (existing, ADR 0089).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a Session whose screen has rows of full width is attached at its own size, at a wider and at a narrower one, and when the attached process is ended from outside while a shell waits behind it, then the screen after each step, the modes of the console and what the next keys do are recorded, before and after Enter. Verify: the new fixture tests/fixtures/background/attach-terminal-120x40.json exists and names 2.1.358.
- [ ] AC2 Given each size of AC1, when a Session is opened with `attach` and from the agent view, then every row starts in its own column in the first drawing, without a resize. Verify: a test compares the rows with those of the Session's own screen.
- [ ] AC3 Given a Client that is ended by `TerminateProcess`, then the shell behind it gets its main buffer, its cursor, its input mode and no mouse reports, at once or after Enter as recorded, and the next command line is read whole. Verify: a test starts a program that reads a line behind the Client and compares what it got.
- [ ] AC4 Given the same end, then the Session runs on, and a second `attach` opens it. Verify: the same test.
- [ ] AC5 The ledger row of R44 names the new fixtures and tests as proof, and what this ticket builds or measures leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec at 120x40 on conhost, with the Client started by a small program that reads the console after it, as the tests of a detach do.

## Edge cases to pin

- A Client that the agent view started: the view is there again.
- The window is closed: nothing is left to give back, and the Session runs on.
- "another program exits" in the second entry speaks of a program that leaves its keyboard modes behind. The recording says whether Enter in the shell repairs this too. When it does, the shell does the same.

## Scope

Owns: sessions/attach-terminal.
Touches shared: the Client of the background service.
Out of scope: what a woken Session shows until it draws (116), the restart of an old version (111), and the same on the console host of Windows Terminal (f15-distribution-and-support/13 and 14).

## Hints (may be stale)

- A process that was ended cannot clean up. Something that outlives it has to: the service, which knows of the lost connection but has another console, or a helper that shares the Client's console. The recording's "pressing Enter" hints at the program that reads the next key.

## Open questions

None.
