---
id: f12-background-and-delegated-work/124
type: story
title: "An isolated sub-agent never goes on in the main checkout"
status: ready-for-agent
blocked_by: []
covers: [R61]
areas: [worktree/agent-resume]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 124: An isolated sub-agent never goes on in the main checkout

## Outcome

A sub-agent that was launched with a worktree of its own gets a worktree again when it goes on after its unchanged one was removed. Demo path: launch an isolated sub-agent that changes nothing, send it a message to write a file, and find the file in a worktree and not in your checkout.

## Why

2.1.354: "Fixed a background subagent with its own worktree editing your main checkout if it had changed nothing yet and was resumed after a usage limit or its turn limit". Ryuzi does this by design of 2.1.337: one whose worktree was removed unchanged goes on where its conversation works, and is told that its worktree is gone (`tests/fixtures/background/agent-shell-offer-120x40.json`, resume-plain-clean; `apps/cli/tests/print/subagent_worktree/lifetime.rs::a_resumed_sub_agent_is_told_that_its_worktree_is_gone`). The entry does not say where such a sub-agent goes on instead. That it gets a new worktree is a reading, which the recording of AC1 confirms or corrects. Spec: f12-background-and-delegated-work R61.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when an isolated sub-agent that changed nothing ends, or ends at `maxTurns`, and a message resumes it with a prompt to write a file, then its folder, its next request and the worktree list are recorded, in print mode and in the shell. Verify: the new fixture tests/fixtures/background/isolated-agent-resume-358-print.json exists and names 2.1.358. The usage limit needs a signed-in account and is not recorded: a test with a refused request proves it.
- [ ] AC2 Given such a sub-agent, when it is resumed by a message, after its turn limit or after the wait at a used-up account, then it works in a worktree of its own, made anew when the first is gone, on a branch of its own, and its request names the folder as recorded. No file of the main checkout changes. Verify: a test per way reads the checkout's status.
- [ ] AC3 Given a worktree that cannot be made, then the sub-agent is not resumed and the sender hears why. It does not fall back to the checkout. Verify: a test with a git that refuses.
- [ ] AC4 Given the new worktree at the end of that run, then it is removed when it holds nothing and kept and named when it holds work, as after a first run. Verify: a test per case.
- [ ] AC5 The ledger row of R61 names the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS4 of the root spec: the executable in a temporary git repository, seen through the worktree list, the branches, the files and the requests.

## Edge cases to pin

- The conversation itself has entered a worktree meanwhile.
- The base moved on: the new worktree starts from the recorded base.

## Scope

Owns: worktree/agent-resume.
Touches shared: the resume of a sub-agent in `crates/ryuzi-engine/src/application/tools/agent/resume.rs`.
Out of scope: a resume in a later process (102); a sub-agent without isolation that an isolated one started, which stays in its launcher's worktree.

## Open questions

None.
