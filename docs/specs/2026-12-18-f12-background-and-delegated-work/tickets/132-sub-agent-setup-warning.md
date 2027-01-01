---
id: f12-background-and-delegated-work/132
type: story
title: "A warning names the files that ask for sub-agents"
status: ready-for-agent
blocked_by: []
covers: [R24]
areas: [subagents/setup-warning]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 132: A warning names the files that ask for sub-agents

## Outcome

With `RYUZI_SUBAGENT_CONFIG_WARNING=1`, a shell on one of the named Models says which of the person's files ask for many sub-agents. Demo path: write "always use subagents" into the user's instruction file, set the variable, send a prompt, and read the notice.

## Why

Ryuzi does not read the variable. The reference warns on three Models: Claude Fable 5.1, Claude Fable 5.2 and `claude-mythos-5-2` (chunk-7efwbsvy.js, `MUn`). The reference keeps the check off by a flag of the vendor, and `CLAUDE_CODE_SUBAGENT_CONFIG_WARNING` turns it on or off for anybody. Spec: f12-background-and-delegated-work R24.

The reference asks at the start. Ryuzi sends no Model request before a submitted prompt (ADR 0007), so it asks beside the first one.

Static reading, which the recording confirms or corrects: one short request to the helper Model reads the instruction files, the skills and the agent types of the person and the project, and answers whether they encourage sub-agents and which of the three do. The answer is kept in the profile for the same content. The notice reads `<sources> ask for subagents · editing them may save tokens on <Model>`, stands for 15 s, and shows at most three times, a day apart. At most ten such requests go out in a day, and a failure is not tried again for a day.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` with `CLAUDE_CODE_SUBAGENT_CONFIG_WARNING=1` and Claude Fable 5.2, when the files encourage sub-agents, do not, and are missing, when the shell starts again, and when the variable is unset and `0`, then the helper's request, the notice and the profile's entries are recorded. Verify: the new fixture tests/fixtures/background/subagent-config-warning-120x40.json exists and names 2.1.358.
- [ ] AC2 Given the variable set to a true value and one of the named Models, when the person has submitted the first prompt and the helper answers that the files encourage sub-agents, then the recorded notice shows with the sources it named, as often as recorded. Given another Model, another answer or an error, no notice. Verify: tests compare the fixture.
- [ ] AC3 Given the same files at the next start, then the kept answer is used and no request goes out. Given the limits of the source, then the eleventh request of a day is not sent. Verify: tests count the requests on a controlled clock.
- [ ] AC4 Given a start without a prompt, or the variable unset, then no request goes out (ADR 0007). The request goes to the Provider of the Active Model alone, with Ryuzi's own words (ADR 0025), and holds no conversation. Verify: a test counts the requests before and after the first prompt and reads the facts of the one.
- [ ] AC5 The ledger row of R24 names the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec: the shell at 120x40 on conhost, keys in, the cell grid and the requests to the mock Provider out.

## Edge cases to pin

- No helper Model: no request and no notice.
- An untrusted project's files are not read before the trust question.

## Scope

Owns: subagents/setup-warning.
Touches shared: the notices under the composer and the helper request (F04).
Out of scope: `RYUZI_SUBAGENT_HISTORY`, which is delivered.

## Open questions

None.
