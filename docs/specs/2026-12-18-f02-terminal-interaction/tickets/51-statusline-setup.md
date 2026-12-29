---
id: f02-terminal-interaction/51
type: story
title: "The /statusline command delegates setup from the shell prompt"
status: in-progress
blocked_by: [30]
covers: [R28]
areas: [statusline/setup]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 51: The /statusline command delegates setup from the shell prompt

## Outcome

Demo path: Run `/statusline` with a mock Provider. Inspect delegation, the resulting user setting and its rendered line.

## Why

The menu entry has no setup effect. Spec: f02-terminal-interaction R28.

## Interfaces

Consumes (exists at this ticket's base):
- The `statusLine` setting and command output (from 30).
- The Agent tool (existing) and the `statusline-setup` agent type supplied by f12-background-and-delegated-work/03.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [x] AC1 Record `statusline-setup-120x40.json` through the stock harness. Use an isolated profile. Try no argument, `use my prompt` and `--safe-mode`. Save the request role, functional fields, granted rules, screen, file changes and delegation. Record facts for long prose. Check command availability in print mode. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [x] AC2 Request Agent with `subagent_type` `statusline-setup`. Pass trimmed text or the default request to configure the status line from shell PS1. Limit grants to the recorded Turn and rules `Agent`, `Read(~/**)` and `Edit(~/.ryuzi/settings.json)` (chunk-apeq4vjx.js `statusline`, ADR 0004). Verify: compare mock requests, AS4 setting and AS2 output.
- [ ] AC3 In safe mode convey that only a managed line can render and how to retry. Run no agent and edit no file. Keep the command interactive only. Verify: inspect requests, files and menu. Compare functional keys exactly and Provider prose by facts using Ryuzi wording (ADRs 0025 and 0079).
- [x] AC4 Update the proof and state of R28 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: statusline/setup.
Touches shared: the shell frame and its input adapter.
Out of scope: implementing the agent type and per-agent rows.

## Open questions

None. f12-background-and-delegated-work/03 delivered `statusline-setup`.

What the recording decided (`statusline-setup-120x40.json`):
- The grants last until the next Turn of any kind starts, not only to the end of the command's own Turn. A submission that writes a row and asks the Model nothing ends them too (leave-*); a dialog opened and closed does not.
- A shell that stands idle takes up a line that another program writes to its settings files (live-*).
- The change of the settings file is asked about in every mode but `dontAsk`, which refuses it. Ryuzi therefore grants `Read(~/**)` alone: an `Edit` rule would let the change through unasked, and an `Agent` rule decides nothing.

AC3 is met but for safe mode, which Ryuzi does not have: f09-settings-and-policy/05 builds it.
