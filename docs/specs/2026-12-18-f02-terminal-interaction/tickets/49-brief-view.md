---
id: f02-terminal-interaction/49
type: story
title: "Brief mode shows messages sent through SendUserMessage"
status: draft
blocked_by: [03, 24]
covers: [R19]
areas: [screen/brief]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 49: Brief mode shows messages sent through SendUserMessage

## Outcome

Demo path: Launch with `--brief` and separately with `RYUZI_BRIEF`. Compare the normal reply and a SendUserMessage delivery before and after Ctrl+Shift+B.

## Why

The tool and the shell need the same brief-mode setting. D13 gives F02 both inputs. Spec: f02-terminal-interaction R19.

## Interfaces

Consumes (exists at this ticket's base):
- `app:toggleBrief` bound to `ctrl+shift+b` (from 03).
- The starting `viewMode` (from 24).
- SendUserMessage deliveries supplied by f08-actions-and-tools/22.

Produces:
- One brief-mode switch consumed by the tool offer, stop check and view.

## Acceptance criteria

- [ ] AC1 Record `brief-view-120x40.json` through the stock harness. Try neither input, `--brief` alone, `CLAUDE_CODE_BRIEF` alone and both. Capture startup, offered tools, a plain reply, a SendUserMessage call where offered, Ctrl+Shift+B twice and the slash menu filtered to `/brief`. Include the disabled key case. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Parse `--brief` at the root and `RYUZI_BRIEF` under ADR 0004. Pass one effective switch to the shell and F08. Preserve any difference between the option alone and the variable (chunk-8wnzpmd9.js `J$s`, chunk-dtmdgz2w.js `cns`). Verify: compare parsed launch cases with AC1 and the tool offers in F08 ticket 22.
- [ ] AC3 Show only the recorded messages in brief-only view. Match the toggle rows and the disabled response. Do not register `/brief` (D15). Verify: AS2 compares every AC1 screen and the command list.
- [ ] AC4 Update the proof and state of R19 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.358, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: screen/brief.
Touches shared: the shell frame and its input adapter.
Out of scope: tool execution, its schemas and the stop check (F08 R52).

## Open questions

Waits for f08-actions-and-tools/22 to deliver SendUserMessage.
