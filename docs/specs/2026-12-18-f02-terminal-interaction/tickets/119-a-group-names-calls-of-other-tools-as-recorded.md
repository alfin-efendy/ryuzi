---
id: f02-terminal-interaction/119
type: story
title: "A group names calls of other tools as recorded"
status: ready-for-agent
blocked_by: []
covers: [R79]
areas: [transcript/other-tool-groups]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 119: A group names calls of other tools as recorded

## Outcome

The folded row of a group says what the reference says about calls of tools that have no row of their own. Demo path: let the model call one such tool, and then two together. Each folded row has the recorded words and count.

## Why

Ryuzi writes `Ran 1 call` for such a call. The reference's source writes `called` with a number of tools, and it has other words for a call that did not run. Evidence: answer 8 of the spec verdict in the third final review, and the orchestrator's ruling 7 on it. Spec: f02-terminal-interaction R79.

## Interfaces

Consumes:
- `ran` and `not_run` in `conversation/running.rs`, and `counted` in `grouped.rs` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `grouped-other-tools-120x40.json` in `tests/fixtures/terminal/` first, with the cases listed under Edge cases to pin. Verify: the fixture gives the folded row and the detailed transcript of each case, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given calls of tools without a row of their own, then the folded row has the words and the count of AC1, while they run and after they end. In the trace, `dR` in `chunk-d6s07s7y.js` writes `calling` or `called` with `N tool` or `N tools`, from the count that `otherToolCount` in `chunk-xghz0rbr.js` holds. Verify: adapter tests replay each case.
- [ ] AC3 Given such calls in one group with reads and searches, then the parts stand in the recorded order. Verify: replay the mixed case of AC1.
- [ ] AC4 Given a call that was denied, refused or skipped, then the row says so in the recorded words. The trace writes `did not run N call(s)` and, after other parts, `other call(s)`. The recorded words for a refused Bash call stay as they are. Verify: replay the denied case and the Skill with an unknown name, and the existing test of the refused Bash call passes unchanged.
- [ ] AC5 The detailed transcript and the classic renderer show these calls as AC1 records them. Verify: replay both.
- [ ] AC6 This ticket changes the terminal test target `terminal_tool_rows`. `terminal_screen_reader`, `terminal_default_renderer`, `terminal_sessions`, `terminal_selection`, `terminal_plan`, `terminal_mcp` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC7 R79 in the ledger names the new tests and any case that AC1 could not reach. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases, in fullscreen and the first also in the classic renderer:

- One call of a tool without a row of its own, while it runs and after it ended.
- Two such calls, of the same tool and of two tools.
- Such a call between two reads.
- Such a call that fails.
- A Skill call with an unknown name.
- Such a call that a permission rule denies, alone and after a read.

## Scope

Owns: transcript/other-tool-groups.
Changes most: `ran` and `not_run` in `conversation/running.rs`.
Touches shared: `counted` in `grouped.rs`.
Out of scope: which tools have a row of their own, and the Workflow call row (114).

## Hints (may be stale)

`ran` writes `  Ran 1 {noun}` at about line 1691 of `conversation/running.rs`, and the noun `call` comes from `conversation.rs` at about line 744.

## Open questions

None.
