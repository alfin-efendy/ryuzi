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

A skill with `context: fork` runs in a sub-agent of its `agent` type, in the background when it says so, instead of expanding into the conversation. Demo path: in a print run, have the Model call the Skill tool on a forked skill and read the sub-agent's records.

## Why

Nothing records a forked skill, and Ryuzi does not read `context`, `agent` or `background`. Spec: f10-extensions-and-hooks R37. A forked skill typed as `-p "/<name>"` needs the print slash run of 20. The shell offers no Agent tool (ADR 0066, f12-background-and-delegated-work spec), so a forked skill in the shell is not part of this ticket.

## Interfaces

Consumes (exists at this ticket's base):
- The Agent tool's sub-agent runner and the agent types of ADR 0066 and ADR 0072 in print mode (existing, `crates/ryuzi-engine/src/application/tools/agent.rs`).
- `-p "/<name> <arguments>"` runs a skill or a custom command (from 20)
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a forked skill is recorded as a fixture beside the existing ones. The cases cover the Skill tool call and `-p "/<name>"`, an `agent` type that is the built-in `general-purpose` and one that is a user agent file, no `agent` key, and `background` true, false and left out. The recording is made through the stock harness under the rules of its `TASK-HEADER.md` (print mode, a loopback mock Provider, no sign-in). Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a skill with `context: fork` and an `agent` type that the Agent tool offers (ADR 0066), then it runs in a sub-agent of that type, and its result returns as the AC1 recording shows. The Skill call's result text `Skill "<name>" completed (forked execution).` and the sub-agent's final answer are compared word for word (chunk-zd8df33b.js). The prose that frames the skill body for the sub-agent is compared by the facts it carries (ADR 0025, ADR 0079). Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `background` true, then the Skill call answers at once with `Skill "<name>" launched (forked execution, running in the background).`, and the sub-agent runs after the launching Turn's last reply is recorded, as ADR 0072 decides for every background sub-agent. The comparator runs it beside the main conversation, so the test compares the launch text, the sub-agent's request and its result, and does not compare the order of requests between the two conversations. Verify: a test at AS1 compares the fixture.
- [ ] AC4 The ledger row of R37 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records.

## Scope

Owns: skills/fork.
Touches shared: none.
Out of scope: What a sub-agent does once it runs (F12), a forked skill in the interactive shell, and a plugin's agent types (43).

## Open questions

None.
