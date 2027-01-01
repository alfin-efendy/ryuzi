---
id: f12-background-and-delegated-work/107
type: story
title: "A print run ends when its background work is done"
status: ready-for-agent
blocked_by: []
covers: [R3, R33]
areas: [print/background-wait]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 107: A print run ends when its background work is done

## Outcome

`ryuzi -p` waits for every sub-agent and workflow that still has something to report, and ends once nothing is left, with the answer of the last piece of work as its last. Demo path: run a prompt whose Model launches a sub-agent and sets a wake-up, and see the sub-agent's report in the output past the wait ceiling.

## Why

The changelog changes when a print run ends, and R33 was built to 2.1.337. Spec: f12-background-and-delegated-work R3, R33.

- 2.1.354: "Fixed `claude -p` stopping background subagents and workflows after 10 minutes while a scheduled wakeup still kept the run open". Ryuzi does exactly that: `notification_turns` in `apps/cli/src/adapters/input/print.rs` stops them at the ceiling also while a wake-up is pending.
- 2.1.354: "Fixed `claude -p` sometimes staying open after background work had finished, and then ending on a second answer, because of a fallback timer that Claude had set".
- 2.1.354: the run sometimes ended before a background sub-agent reported back, "when its Monitor or background command ended or it got a message just as it finished".
- 2.1.352: a background sub-agent did not go on after its command had finished until the main conversation's first Turn ended.

Two parts of R3 are open as well: a stream-json record that is piped together with the first joins the launching Turn's next request in the recording (`tests/fixtures/background/print-concurrency-print.json`), where Ryuzi answers it in the Turn after, and nothing looks at the budget while print mode waits.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run in print mode under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` with `CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS=3000`, when a wake-up is pending beside a sub-agent and a workflow that take 6 s, when the work ends before a fallback wake-up of 1200 s is due, when a background sub-agent's own command ends during the main conversation's first Turn and after the sub-agent's last reply, and when a message reaches a sub-agent as it finishes, then the requests, the records, the exit status and the time of the end are recorded. Verify: the new fixture tests/fixtures/background/print-end-358-print.json exists and names 2.1.358.
- [ ] AC2 Given a pending wake-up, when the ceiling passes, then no sub-agent and no workflow is stopped and no line is written to stderr. The ceiling counts again once no wake-up is pending. Verify: a test compares the fixture, with the variable set, unset and `0`.
- [ ] AC3 Given a fallback wake-up and no work left, then the run ends as recorded, with one answer and not a second one. A wake-up of a `/loop` still holds the run, as today. Verify: a test compares the fixture, and the `loop-print.json` and `wakeup-print.json` tests stay green.
- [ ] AC4 Given a background sub-agent whose own command ends, then it goes on with that end in its next request while the main conversation's Turn still runs, and the run does not end before the sub-agent's report was told. Verify: a test compares the fixture.
- [ ] AC5 Given a message that reaches a background sub-agent as it finishes, then the run waits for the Turn that the message starts and tells its report. Verify: a test sends the message from a second sub-agent at the moment of the last reply, 20 times.
- [ ] AC6 Given a stream-json user record that is piped with the first one while the first Turn has launched a background sub-agent, then it joins the next request of that Turn as recorded. Verify: a test compares the cases input-held and input-early of `tests/fixtures/background/print-concurrency-print.json`.
- [ ] AC7 Given `--max-budget-usd` that the sub-agents' replies pass while print mode waits, then the work is stopped and the run ends with the budget's result. Verify: a test with priced replies reads the result record and counts the requests.
- [ ] AC8 The ledger rows of R3 and R33 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS1 and AS3 of the root spec: the executable in print mode with a fresh profile, its stream and the requests to the mock Provider.

## Edge cases to pin

- Ctrl+C during the wait ends the run as today.
- Two sub-agents that keep answering each other: nothing bounds them but the budget and the person, as recorded.
- An observer at work still gets its five seconds (R64).

## Scope

Owns: print/background-wait.
Touches shared: the Turn loop of print mode and the loop's wake-ups (R74).
Out of scope: the records of a workflow (108); the text at a background command's own limit (110); what a wake-up without a loop is called (131).

## Open questions

None.
