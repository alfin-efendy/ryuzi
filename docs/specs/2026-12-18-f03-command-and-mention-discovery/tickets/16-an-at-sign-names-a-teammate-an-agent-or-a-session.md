---
id: f03-command-and-mention-discovery/16
type: story
title: "An @ at the start of the draft reaches a teammate"
status: ready-for-agent
blocked_by: [11]
covers: [R29]
areas: [discovery/mention-recipients]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: An @ at the start of the draft reaches a teammate

## Outcome

With a team, `@` lists the teammates, and `@<name> <text>` goes to that teammate without a Turn of the main conversation. Named sub-agents and other Sessions are listed too. Demo path: start a team, type `@alp`, press Tab, write `status?` and press Enter. `Sent to @alpha` shows for three seconds, alpha answers, and the main Model got no request.

## Why

Nothing in Ryuzi holds `Sent to @`, and no row of F03 or F12 names it. The engine parts exist: teams, mailboxes, named sub-agents and the other Sessions of the machine. Spec: f03-command-and-mention-discovery R29.

Static reading of the reference, which the recording confirms or corrects (chunk-7efwbsvy.js):

- In a prompt draft, `@` with a query lists each teammate whose name starts with it as `@<name>` with `send message`, each named sub-agent with `subagent · <status>`, and other Sessions. A bare `@` lists sub-agents only when there is a teammate.
- A draft of the form `@<name> <text>` whose name is a teammate writes `<text>` to its mailbox, shows `Sent to @<name>` for 3 seconds and clears the draft. When the mailbox cannot be written, `Couldn't write to @<name>'s inbox — message not sent. Try again.` shows for 5 seconds and the draft stays. Any other name goes on as an ordinary prompt.

## Interfaces

Consumes (exists at this ticket's base):
- The @ list's keys and insertion forms as recorded, each insertion followed by one space (from 11).
- The team's mailboxes, the names of running sub-agents and the list of other Sessions (existing, F12).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with agent teams on and two teammates, with one named background sub-agent and no team, and with another Session on the machine, when `@`, a query for each and a query that matches a file and a teammate are typed, a row is taken with Tab and with Enter, and a message is sent to a teammate that is idle, one that works and a name that nobody has, then the rows, the draft, the notices, the mailbox and the requests are recorded. Verify: the new fixture tests/fixtures/discovery/mention-recipients-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the lists of the fixture, then the rows, their order beside files and agent types, and their texts equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given `@<teammate> <text>` and Enter, then the teammate's next Turn has the text as the recorded message, the notice shows for 3 seconds, the draft is empty, and the main conversation starts no Turn and sends no request. Verify: a test at the terminal seam reads the mock's log.
- [ ] AC4 Given a mailbox that cannot be written, then the recorded notice shows and the draft keeps its text. Verify: a test at the adapter seam with a mailbox that refuses.
- [ ] AC5 Given a submitted prompt that names another Session or a sub-agent, then what the request adds holds the recorded facts in Ryuzi's own words (ADR 0025, ADR 0079), or the prompt goes out unchanged, as recorded. Verify: a test reads the request.
- [ ] AC6 Given no team, no named sub-agent and no other Session, then the @ list is the one of today. Verify: the existing tests of the @ list pass.
- [ ] AC7 The ledger row of R29 has the state `delivered` with the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Edge cases to pin

- A teammate and a file with the same start of their names.
- A message of several lines, and one with a pasted text placeholder.
- The teammate ends between the list and Enter.

## Scope

Owns: discovery/mention-recipients.
Touches shared: the submit path of the composer.
Out of scope: SendMessage of the Model (F12 R19) and a submitted agent type (21).

## Open questions

None.
