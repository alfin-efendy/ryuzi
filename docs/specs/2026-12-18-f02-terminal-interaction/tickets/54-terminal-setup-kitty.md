---
id: f02-terminal-interaction/54
type: story
title: "Windows Terminal reports native Shift+Enter support after the kitty query"
status: draft
blocked_by: []
covers: [R63]
areas: [terminal/kitty-query]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 54: Windows Terminal reports native Shift+Enter support after the kitty query

## Outcome

Demo path: Run `/terminal-setup` with and without a Windows Terminal keyboard protocol reply.

## Why

The setup command always displays the version advice, even when the host can answer. Spec: f02-terminal-interaction R63.

## Interfaces

Consumes (exists at this ticket's base):
- The existing terminal identity, setup command and key decoder.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `terminal-setup-kitty-120x40.json` through the stock harness. Use the Windows Terminal console host via `CONPTY_DLL` in `tools/conpty-capture`. Capture query, response, menu, draft, result and restored modes with a Windows Terminal 1.25 or later reply and without a reply. Compare the latter with `terminal-setup-120x40.json`, Windows Terminal case. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Send the recorded query and consume its answer without inserting text. Show “Shift+Enter is natively supported in Windows Terminal.” on support and retain the recorded version message without a reply (R63 gap, chunk-vd2jpngb.js `FHs`). Verify: compare both AS2 launches, split reply reads, cursor and the next ordinary key.
- [ ] AC3 Update the proof and state of R63 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on the Windows Terminal console host for this AS2 comparison (ADR 0001). Keep the conhost no-reply result separate. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.358, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: terminal/kitty-query.
Touches shared: the shell frame and its input adapter.
Out of scope: building the console host or changing other setup messages.

## Open questions

- Waits for f15-distribution-and-support/10, which adds the Windows Terminal console host to `tools/conpty-capture` via `CONPTY_DLL`. The ticket set cannot hold an edge to another spec. This ticket becomes `ready-for-agent` once 10 is done.
