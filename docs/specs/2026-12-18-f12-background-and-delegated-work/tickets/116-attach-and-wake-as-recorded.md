---
id: f12-background-and-delegated-work/116
type: story
title: "Opening a background Session shows its conversation at once"
status: ready-for-agent
blocked_by: []
covers: [R42, R43, R44]
areas: [sessions/attach]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 116: Opening a background Session shows its conversation at once

## Outcome

A background Session that is opened shows its conversation while its process still starts, keeps the Model and effort that were set in it, and is listed once. Demo path: stop a background Session, run `ryuzi attach <id>` and read its conversation with `Session is starting` under it.

## Why

These parts of R42, R43 and R44 were seen in recordings or read, and are not built. Spec: f12-background-and-delegated-work R42, R43, R44.

- Until a woken Session draws, the reference shows its transcript with `Session is starting, showing its transcript until then · Ctrl+Z to detach`.
- A running Session that draws nothing for half a second shows `Waiting for session to redraw… Ctrl+Z to detach` (chunk-1wrt1neb.js).
- A Model, an effort or a proactivity level that was changed in the Session is kept for a wake (chunk-msfk0sap.js).
- The `--resume` list marks a background Session with `bg` (`tests/fixtures/background/attach-120x40.json`, launch 4). Ryuzi's journal keeps no Session kind.
- The reference draws an attached Session in the colours that the Client's terminal has. Ryuzi sends true colours to one with 256.
- 2.1.346: "Fixed `claude agents` showing a resumed background session twice".

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a stopped Session of ten exchanges is attached and opened from the view, when its Model and effort were changed before the stop, when it is continued in a shell with `--resume` while the view is open, and when the `--resume` list is opened, then the screens are recorded at 100 ms, 500 ms and once the Session draws. Verify: the new fixture tests/fixtures/background/attach-and-wake-358-120x40.json exists and names 2.1.358.
- [ ] AC2 Given a stopped Session that is attached or opened, then its transcript is drawn under the recorded line until its own screen comes, and no key before that is lost or sent twice. Ctrl+Z leaves it. Verify: a test with a slow start compares the fixture.
- [ ] AC3 Given a running Session that draws nothing for half a second, then the recorded waiting line shows and goes with the first drawing. Verify: a test with a Session whose drawing is held.
- [ ] AC4 Given a Model, an effort or a proactivity level that was changed in a background Session, then a wake, `respawn` and a crash restart start with it. Verify: a test reads the next request after each.
- [ ] AC5 Given a background Session in the `--resume` list, then its row has the recorded mark. Verify: a test compares launch 4.
- [ ] AC6 Given a stopped background Session that goes on in a shell, by `--bg --resume` or after a crash, then the view and `agents --json --all` list it once. Verify: a test per way counts the rows.
- [ ] AC7 Given a Client whose terminal has 256 colours or none, then `attach` draws with what that terminal has. Verify: a test per level reads the bytes.
- [ ] AC8 The ledger rows of R42, R43 and R44 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS4 and AS5 of the root spec: background Sessions in a temporary profile and repository, seen through the executable, the jobs and the processes. The screens are compared at AS2.

## Edge cases to pin

- A Session without a conversation has no transcript to show.
- A Model that was changed to another Provider's: the question of ADR 0075 stands after the wake.

## Scope

Owns: sessions/attach.
Touches shared: the job record and the Session journal (F06), which gains the Session kind.
Out of scope: the keys Ctrl+C and Ctrl+B d while `attach` waits (f02-terminal-interaction/184); the idle end of a background Session (121).

## Open questions

None.
