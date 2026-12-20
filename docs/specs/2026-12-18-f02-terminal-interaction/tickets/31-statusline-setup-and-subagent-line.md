---
id: f02-terminal-interaction/31
type: story
title: "subagentStatusLine draws a line for each background agent"
status: ready-for-agent
blocked_by: [30]
covers: [R29]
areas: [statusline/subagent]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: subagentStatusLine draws a line for each background agent

## Outcome

Demo path: Hold two sub-agents at the mock Provider. Print their Task ids and different labels from a `subagentStatusLine` command and inspect the panel.

## Why

The agent panel already has rows for the command to decorate (F12 tickets 07 and 08). Spec: f02-terminal-interaction R29.

## Interfaces

Consumes (exists at this ticket's base):
- The `statusLine` command runner and base stdin members (from 30).
- Background Task rows in the existing agent panel.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `subagent-status-line-120x40.json` through the stock harness. Configure `subagentStatusLine` with type `command`. Log stdin and execution times for two held Tasks, then one and none. Emit `{"id":<task id>,"content":<text>}` lines out of order, a malformed line and an unknown id. Keep panel snapshots, the reference warning and suppression under D17. Use the stock rules for cases that start a shell. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Compare the base fields, `columns` and each `tasks` member by id. In chunk-7efwbsvy.js `Xht` includes `id name type agentType status description label startTime model effort contextWindowSize tokenCount tokenSamples cwd` when applicable. Verify: AS4 compares the captured JSON and AC1.
- [ ] AC3 Match each row by id and remove stale decorations. Match invalid input handling and refresh timing (`GMe`, `qHo` 300 ms and `Zht` 5000 ms). Skip an untrusted Workspace (`VMe`). Verify: AS2 compares rows, a clock test covers refreshes and a marker file checks skips.
- [ ] AC4 Show no deprecation notice. Ryuzi has neither the replacement mods nor a planned removal (D17, chunk-de30x3em.js `subagentStatusLine`). Verify: compare startup and panel notices with that one exclusion in `coverage` and R29.
- [ ] AC5 Update the proof and state of R29 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: statusline/subagent.
Touches shared: the command runner and agent panel.
Out of scope: setup (51) and creating the panel.

## Open questions

None.
