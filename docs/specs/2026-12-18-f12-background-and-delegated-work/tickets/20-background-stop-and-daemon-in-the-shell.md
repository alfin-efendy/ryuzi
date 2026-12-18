---
id: f12-background-and-delegated-work/20
type: story
title: "/background, /stop and /daemon in the shell"
status: ready-for-agent
blocked_by: [16, 18]
covers: [R49, R50, R51]
areas: [background-slash]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: /background, /stop and /daemon in the shell

## Outcome

R49, R50 and R51 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: in the interactive shell, run `/background` after one Turn, and see the terminal freed and the Session listed by `agents --json`. Attach to it, run `/stop`, and see it stopped with its transcript kept. Run `/daemon` and read the service's state.

## Why

The open work of R49, R50 and R51. Spec: f12-background-and-delegated-work R49, R50, R51. Ryuzi lists the names of the three commands today and runs none. None has a recording yet: the first work of this ticket is to record the reference.

In every message below the reference's `claude` is Ryuzi's `ryuzi` (ADR 0003).

## Interfaces

Consumes (exists at this ticket's base):
- `A background Session is a Session whose process the background service starts, owns and restarts` (from 16)
- `A launch request from a client to the service` (from 16)
- `A client can ask the service to attach it to a Session, to resize the Session's pseudo terminal, and to wake a stopped Session from its journal` (from 18)
- The interactive shell's slash command table and its panels (existing).
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R49, R50, R51 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given the interactive shell with one finished Turn (`❯ Say hello.`, `● Hello from the mock.`), when `/background` runs with no prompt, then the shell leaves its screen as the new recording tests/fixtures/background/slash-background-120x40.json shows, the client exits with the status the recording shows, and the same Session (the same Session id and journal) is a background Session: `agents --json` lists it with `kind` `background` and `status` `idle`, and the mock receives no request. Verify: an AS2 test on conhost (ADR 0001) against the recording, and an AS4 read of `agents --json`.
- [ ] AC2 Given the same with `/bg Second prompt.`, then the Session runs `Second prompt.` as a Turn after it has moved: the mock receives one request whose history is the Session's, followed by that prompt, and the journal of the same Session id holds the reply. Verify: an AS2 test against `slash-background-120x40.json` and an AS4 read of the journal. By ADR 0025 only the history's facts and the prompt are compared, not any prose that Ryuzi's own system prompt adds.
- [ ] AC3 Given `/background` run in a Session that is already a background Session (attached), then the result is what the recording shows (a message, or the client leaving), and no second Session exists. Verify: an AS2 test against the recording.
- [ ] AC4 Given the background service cannot be started, when `/background` runs, then the Session stays in the terminal, the screen shows an error as the recording shows (in Ryuzi's own words if the reference's text names its service), and no `backgrounded` result appears. Verify: an AS2 test with a launcher that fails.
- [ ] AC5 Given an attached background Session, when `/stop` runs, then the screen and the client's exit are as the new recording tests/fixtures/background/slash-stop-120x40.json shows; `agents --json` no longer lists the Session and `agents --json --all` lists it as `stopped`; its process tree has ended; its journal and its worktree folder (when it has one) are kept. Verify: an AS2 test on conhost against the recording, and an AS4 test of the journal and the folder.
- [ ] AC6 Given the interactive shell that is not a background Session, when `/stop` runs, then the screen shows what the recording shows (an error row or the command's absence), and nothing is stopped. Verify: an AS2 test against the recording.
- [ ] AC7 Given the service runs with one Session, when `/daemon` runs, then the screen shows the panel of the new recording tests/fixtures/background/slash-daemon-120x40.json: the service's state and the Sessions it owns, with the rows and keys the recording shows. Verify: an AS2 test against the recording.
- [ ] AC8 Given no service runs, then `/daemon` shows the panel the recording shows for that case. Verify: an AS2 test against the recording.
- [ ] AC9 Given the panel, when its actions that need no change outside the temporary profile are used (the ones the recording could run), then the service's state changes as the recording shows. Verify: an AS2 test and an AS4 read of the profile.
- [ ] AC10 The ledger rows of R49 and R50 name their new proof and are `delivered`. The row of R51 names its proof and carries the state the root rules give: it is `partial` when a panel action had to be left out (see Scope) and names it as a gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`, and `make docs-index` leaves `index.md` unchanged afterwards.

## Test seam

AC1 to AC3 and AC5 to AC9: an AS2 test on conhost (ADR 0001), which compares the screen, with an AS4 read of the profile where the criterion names one. The test sets `RYUZI_CONFIG_DIR` to a temporary folder and ends only the processes it recorded by id. By ADR 0025 the prose the Provider receives is not compared here.

Guards, true today and kept: the three names appear in the slash command list.

## Edge cases to pin

- `/background` typed while a Turn runs: what the recording shows (queued, refused, or moved after the Turn).
- `/bg` and `/background` behave the same.

## Scope

Owns: background-slash, and the state and proof of the ledger rows of R49, R50 and R51.
Touches shared: the shell's slash command table (three entries, which exist as names).
Out of scope: cloud routines (F14). `/daemon`'s actions that install the service persistently or change the machine (the `ask` value of `daemonColdStart`, an installed service): they are not run in the recording and the ledger row of R51 names them as a gap, until the owner answers the question reported with this review.

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first, through the harness of `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`: tty `launches` with `argv`, `env` and `input` steps; `attach <short>` in `argv` for the case inside a background Session.
- Source: `chunk-2r1tn8qs.js` (`/background`: `argumentHint` `[prompt]`, immediate when the argument is empty), `chunk-t1ea5qt1.js` (`/stop`), `chunk-dq0qkezy.js` (`/daemon`: "Manage background services and routines", needs the terminal UI).
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
