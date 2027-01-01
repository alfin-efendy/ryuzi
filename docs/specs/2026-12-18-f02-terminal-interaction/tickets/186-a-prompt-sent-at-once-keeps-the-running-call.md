---
id: f02-terminal-interaction/186
type: story
title: "A prompt that is sent at once leaves the running call going in the background"
status: ready-for-agent
blocked_by: []
covers: [R55]
areas: [queue/send-now-with-a-call]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 186: A prompt that is sent at once leaves the running call going in the background

## Outcome

Ctrl+X Ctrl+S gives the Model a waiting prompt while a long command runs, and the command goes on. Demo path: let the Model run a command of a minute, type `also check the docs`, press Ctrl+X Ctrl+S, and see the prompt answered while the command still runs in the background.

## Why

The reference delivers such a prompt without ending the Turn. It moves the running call to the background and hands the prompt over with the next request (`B3t` and its `deliverWithoutCancel` in chunk-7efwbsvy.js; `ie` in chunk-debmregp.js; the switch `tengu_velvet_panda` is on by default). Where no running call can move, it waits for a short time and then interrupts. The changelog calls it "Send now". 2.1.347 repaired that it was "sometimes stopping a subagent instead of moving it to the background", and 2.1.345 repaired "Stop and Esc not ending a command" that it had moved.

Ryuzi stops the Turn and the call with it, and then sends the prompt (`send_now` and `Stop::Replace` in `apps/cli/src/adapters/input/tui/conversation/submit.rs`). The recording of the key, `tests/fixtures/terminal/queued-prompt-120x40.json`, has no running call. The risk is medium, because a command that a person believes to be stopped would go on. Spec: f02-terminal-interaction R55.

## Interfaces

Consumes (exists at this ticket's base):
- The queue and its key (existing), and the move of a running command and of a call of a tool server to the background (existing, F12).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a prompt waits and Ctrl+X Ctrl+S is pressed, and when the key is pressed with the prompt still in the draft, while each of these runs: a Bash command since 1 second and since 10 seconds, a call of a tool server, a sub-agent that its call waits for, a WebFetch on the loopback, two commands of one reply, a permission prompt, a compaction, and a reply whose words come in, and the same with `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1`, then the rows, the footer, the results of the calls, every request in order and the processes that are left are recorded. Verify: the new fixture tests/fixtures/terminal/send-now-with-a-running-call-120x40.json exists, names the reference build, and `make docs-check` accepts it. A case that starts a shell is marked as the header asks.
- [ ] AC2 Given a running command, or a call of a tool server, when the prompt is sent at once, then the call goes on in the background, its result and the prompt reach the Model as recorded, and its end is told once. Verify: a test at the terminal seam compares the fixture and looks for the process.
- [ ] AC3 Given a sub-agent that its call waits for, then it goes on or ends as recorded, through the move that f12-background-and-delegated-work/109 builds for Ctrl+B. Whichever of the two tickets lands second uses the move of the other. Verify: a test counts the requests of the sub-agent.
- [ ] AC4 Given a call that cannot move, a permission prompt, a compaction or a reply that comes in, then the prompt waits or the Turn is interrupted as recorded, after the recorded time, and the prompt is sent once. Verify: a test per case, with a controlled clock where a time counts.
- [ ] AC5 Given a command that the key moved, when Esc, Ctrl+C or the stop chord is pressed, then it ends or goes on as recorded, and it stands in `/tasks` with its stop key. Verify: a test looks for the process after each key.
- [ ] AC6 Given `RYUZI_DISABLE_BACKGROUND_TASKS`, then the key does what the recording shows with the switch. The cases of `tests/fixtures/terminal/queued-prompt-120x40.json` still hold. Verify: a test for the switch, and the existing tests pass.
- [ ] AC7 The gap of R55 in the ledger loses this point, and the row cites the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Edge cases to pin

- A call ends in the same moment as the key is pressed: its result is told once.
- A queued slash command in front of the prompt keeps its place.

## Scope

Owns: queue/send-now-with-a-call.
Touches shared: the move of a call to the background (F12).
Out of scope: Enter on an empty draft, which the reference sends at once only behind a switch that is off by default, Up on a queue (146), and messages between agents (f12-background-and-delegated-work/104).

## Open questions

None.
