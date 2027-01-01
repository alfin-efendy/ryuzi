---
id: f12-background-and-delegated-work/112
type: story
title: "The agent view's composer runs its own commands"
status: ready-for-agent
blocked_by: []
covers: [R42]
areas: [agent-view/commands]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 112: The agent view's composer runs its own commands

## Outcome

In the agent view `exit` leaves, `/model`, `/effort` and `/fast` set what new Sessions start with, `/resume` opens a past Session, and any other command says where to run it instead of starting a Session. Demo path: run `ryuzi agents`, type `/stop` and read the hint.

## Why

Ryuzi starts a Session with whatever is typed (`dispatch` in `apps/cli/src/adapters/input/tui/agent_view.rs`). Spec: f12-background-and-delegated-work R42.

The source of 2.1.337 (chunk-d49htyb6.js):

- `exit`, `quit`, `:q`, `:q!`, `:wq` and `:wq!` leave the view.
- `/model`, `/effort` and `/fast` with a value set it for new Sessions, and without one they open a list. `/resume` opens a list of past Sessions.
- Another command answers `/<name> isn't available in agent view. Open a session and run it there`.
- Fewer than four characters answer `Too short. Describe the task`.
- `@<agent>` chooses the agent of the new Session, and `!<command>` starts one that runs the command.

The changelog adds: 2.1.345 "Fixed `/stop` typed in `claude agents` starting a new session; it now tells you to open the session you mean and run `/stop` there", and 2.1.341 "Fixed the agents view forgetting your `/model`, `/effort` and `/fast` choices for new sessions after an update".

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when each of these lines is typed in the view, with known and unknown values, and `/stop`, `/config`, `/clear`, `/restart` and an unknown command, then the screens, the hints and the Sessions that start are recorded, and with them what the next launch of the view keeps. Verify: the new fixture tests/fixtures/background/agent-view-commands-120x40.json exists and names 2.1.358.
- [ ] AC2 Given one of the six words that leave, then the view ends with status 0 and no Session starts. Verify: a test per word.
- [ ] AC3 Given `/model <value>`, `/effort <level>` or `/fast on`, then row 2 of the view names it, the next dispatched Session starts with it, and it is kept for the next launch and over a change of version as recorded. `default` takes it back. An unknown value gives the recorded hint. Verify: tests compare the fixture and read the new Session's first request.
- [ ] AC4 Given `/model`, `/effort`, `/fast` or `/resume` without a value, then the recorded list opens in place of the composer, arrows and Enter choose, and Escape closes it. A past Session that is chosen opens in the view. Verify: tests compare the fixture.
- [ ] AC5 Given any other command of Ryuzi, then no Session starts and the recorded hint stands under the composer, with the wording for `/stop` that the recording shows. A skill or a custom command starts a Session with the line, as recorded. Verify: tests compare the fixture.
- [ ] AC6 Given a draft of fewer than four characters, then `Too short. Describe the task` is shown and no Session starts. Verify: a test at three and four characters.
- [ ] AC7 Given `@<agent>` at the start of a draft, then the new Session runs as that agent, and an unknown one is answered as recorded. Given `!<command>`, then a Session starts that runs the command and shows its output, and a restart does not run it again. Verify: tests compare the fixture and count the runs.
- [ ] AC8 The ledger row of R42 names the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec: the shell at 120x40 on conhost, keys in, the cell grid and the requests to the mock Provider out.

## Edge cases to pin

- A Model of another Provider than the last one: the new Session has no history, so nothing is asked (ADR 0075).
- `/effort ultracode` answers as recorded and starts nothing.
- A value that a launch option of `agents` set: the typed one wins until the view ends.

## Scope

Owns: agent-view/commands.
Touches shared: `apps/cli/src/adapters/input/tui/agent_view.rs`, the launch options of a new Session, and the Session that runs a shell command, which `--bg --exec` starts as well (120). Whichever of the two tickets lands first builds that Session, and the other starts the same one.
Out of scope: the reply box (115); finding and naming Sessions (114); the two settings (113); `/login` and other commands of the vendor's service in the view.

## Open questions

None.
