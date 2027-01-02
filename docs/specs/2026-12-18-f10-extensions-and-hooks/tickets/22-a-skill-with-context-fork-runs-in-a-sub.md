---
id: f10-extensions-and-hooks/22
type: story
title: "A skill with context fork runs in a sub-agent"
status: ready-for-agent
blocked_by: [20]
covers: [R37]
areas: [skills/fork]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: A skill with context fork runs in a sub-agent

## Outcome

A skill with `context: fork` runs in a sub-agent of its `agent` type instead of expanding into the conversation, in the background unless it says `background: false`. Demo path: in the shell, type `/<name>` of a forked skill, go on typing and read its result when it comes.

## Why

Nothing records a forked skill, and Ryuzi does not read `context`, `agent` or `background`: such a skill expands into the conversation today. Spec: f10-extensions-and-hooks R37.

- The reference's schema text says: "Forks run as background agents that report back as a task notification instead of blocking the turn; set `false` to keep the caller waiting for the result in-line" (chunk-pahkf1dq.js). So the background is the default.
- The shell and print mode both offer the Agent tool and run background sub-agents from their calls on (ADR 0066 and ADR 0091, as amended), so a forked skill works in both.
- Two faults were fixed, and Ryuzi does not copy them. 2.1.349: a forked skill sometimes returned `Skill execution completed` or `Command completed` "instead of its last text". 2.1.346: it reported "only success when their agent hit `maxTurns`, or when `general-purpose` ran because their agent wasn't loaded".

## Interfaces

Consumes (exists at this ticket's base):
- The sub-agent runner, the agent types and the launcher of background sub-agents in print mode and in the shell (existing).
- The Skill tool, and the shell's `/<name>` (existing).
- `-p "/<name> <arguments>"` runs a skill or a custom command (from 20)
Produces (exact, because 75 builds on it):
- `a forked skill that returns its last text`: in print mode and in the shell, for a skill that waits for its sub-agent.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a forked skill is started by the Skill tool, by `-p "/<name>"` and by `/<name>` in the shell, then the requests, the records, the rows and the result are recorded for: an `agent` type that is the built-in `general-purpose`, one that is a user agent file, one that does not exist, and no `agent` key; `background` true, false and left out; a sub-agent that reaches its `maxTurns`; and one that ends with a tool call and no text. Verify: the new fixtures tests/fixtures/extensions/skill-fork-print.json and tests/fixtures/extensions/skill-fork-120x40.json exist and name the reference build, and `make docs-check` accepts them.
- [ ] AC2 Given `background: false`, then the caller waits, the skill runs in a sub-agent of its type, and its last text is the result under `Skill "<name>" completed (forked execution).` (chunk-zd8df33b.js). Verify: a test at AS1 compares the fixture. The prose that frames the skill's body for the sub-agent is compared by the facts it carries (ADR 0025, ADR 0079).
- [ ] AC3 Given `background` true or left out, then the call answers at once with `Skill "<name>" launched (forked execution, running in the background).`, the sub-agent runs beside the conversation, and its end is told as that of any background sub-agent (ADR 0091). Verify: a test at AS1 compares the launch text, the sub-agent's request and the notification.
- [ ] AC4 Given `/<name>` of a forked skill in the shell, then the rows, the running task and its end equal the recording, and the composer takes a prompt meanwhile. Verify: a test at AS2 compares the fixture.
- [ ] AC5 Given a sub-agent that reached its `maxTurns`, or an `agent` type that does not exist, then the result says so in the recorded words, and never only that the skill completed. Verify: a test at AS1 for both cases.
- [ ] AC6 Given a sub-agent whose last message has no text, then the result is the recorded one. Verify: a test at AS1.
- [ ] AC7 The ledger row of R37 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records. AS2 on conhost for the shell.

## Edge cases to pin

- A forked skill's `model`, `effort` and `allowed-tools` count for its sub-agent and not for the conversation (21). In a folder that is not trusted, print mode withholds `allowed-tools` there too (20, ADR 0113).
- A forked skill that a sub-agent calls counts against the depth limit of sub-agents (ADR 0066).

## Scope

Owns: skills/fork.
Touches shared: none.
Out of scope: What a sub-agent does once it runs (F12), and a plugin's agent types (43).

## Open questions

None.
