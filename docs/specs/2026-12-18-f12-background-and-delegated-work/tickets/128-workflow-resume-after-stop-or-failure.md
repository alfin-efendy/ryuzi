---
id: f12-background-and-delegated-work/128
type: story
title: "p resumes a stopped or failed workflow, and finished agents do not run again"
status: ready-for-agent
blocked_by: []
covers: [R66, R71]
areas: [workflow/resume]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 128: p resumes a stopped or failed workflow, and finished agents do not run again

## Outcome

In `/workflows` the key `p` takes up a run that was stopped or that failed, agents that had finished keep their results, and one that was cut off goes on from its own conversation. Demo path: stop a run of three agents after the first has finished, press `p`, and count the requests.

## Why

The changelog changes what was built to 2.1.337. Spec: f12-background-and-delegated-work R66, R71.

- 2.1.345: "Added a way to resume workflows that failed or that you stopped: press `p` in `/workflows`. Agents that had finished don't run again". Ryuzi offers `p to resume` for a paused run alone.
- 2.1.340: "Changed Esc to also cancel a workflow that you asked to resume while Claude was working".
- 2.1.353: "a resumed one no longer reruns agents that had finished out of order". Ryuzi takes the saved results up to the first call that failed, changed or never ended, and runs every later one again (`tests/fixtures/background/workflow-resume-print.json`).
- 2.1.352: "Fixed workflow agents starting over from the beginning after a usage limit reset, or when you resumed the workflow; they can now continue from where they stopped".

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a run of four agents is stopped, fails and is paused while the second runs and the third and fourth have ended, when `p` is pressed on each in `/workflows` at rest and during a Turn, when Escape follows, and when `resumeFromRunId` takes up such a run in print mode, then the footers, the requests of every agent and the journal are recorded. Verify: the new fixtures tests/fixtures/background/workflow-resume-358-120x40.json and tests/fixtures/background/workflow-resume-358-print.json exist and name 2.1.358.
- [ ] AC2 Given a run that was stopped or that failed, then its view offers `p to resume`, and `p` has the Model call Workflow with the run's ID, as for a paused one. A run without kept records, or of another Session, does not offer it. Verify: tests compare the fixture.
- [ ] AC3 Given a resume that waits for the running Turn, when Escape is pressed, then the Turn stops and the resume is cancelled, and a later `p` offers it again. Verify: a test compares the fixture and finds no Workflow call.
- [ ] AC4 Given a journal in which a later agent had ended and an earlier one had not, when the run is resumed, then no agent with a saved result and an unchanged call runs again, whatever the order of their ends. An agent whose prompt or options changed runs again, and so do those whose prompt depends on it. Verify: a test counts the requests per agent against the fixture.
- [ ] AC5 Given an agent that was cut off in its third round, when the run is resumed, then it goes on from its transcript: its next request holds the earlier rounds, and a call that was cut off is told as such and is not run twice. Given a missing or damaged transcript, it starts over. Verify: a test per case reads the request.
- [ ] AC6 Given agents that waited for a used-up account and go on (ADR 0101), then each goes on from where it stopped. Verify: a test with refused requests and a controlled clock.
- [ ] AC7 The ledger rows of R66 and R71 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS2 of the root spec: the shell at 120x40 on conhost, keys in, the cell grid and the requests to the mock Provider out. The replay is observed at AS3.

## Edge cases to pin

- A journal that 2.1.337's order wrote before this change still opens.
- A run whose script was edited since.
- An isolated agent goes on in its kept worktree.

## Scope

Owns: workflow/resume.
Touches shared: `crates/ryuzi-engine/src/application/workflow/journal.rs` and `crates/ryuzi-engine/src/application/tools/workflow/resume.rs`.
Out of scope: resuming by itself after a restart, which the changelog gives to cloud and Remote Control Sessions (F14); the throttle retry (129); the panel's other keys (134).

## Hints (may be stale)

ADR 0088 and its notes of tickets 47 and 54 describe the chain of replay keys. A change of the rule amends that ADR.

## Open questions

None.
