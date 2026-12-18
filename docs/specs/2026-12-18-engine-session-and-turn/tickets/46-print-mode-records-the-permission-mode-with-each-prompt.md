---
id: engine-session-and-turn/46
type: story
title: "Print mode records the permission mode with each prompt"
status: ready-for-agent
blocked_by: [45]
covers: [R17, SC1, SC2, SC4, R21, R22]
areas: [engine/turn-driver, print/turn]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 46: Print mode records the permission mode with each prompt

## Outcome

Each prompt record that print mode writes carries the Session's permission mode in its `permissionMode` field, as the shell's records already do and as the comparator's print mode writes it. The Session input that left the field out for print mode is gone. Demo path: run `ryuzi -p hello` against the mock Provider, open the Session's journal, and read `permissionMode: default` on the prompt record, at the place the fixture's key order gives it.

## Why

The fourth drift of the spec's table. The comparator's evidence is already recorded, in `tests/fixtures/sessions/print-torn-record-variants.json` (`recordKeys.nextUser`), so this ticket measures nothing first. Spec: engine-session-and-turn R17, SC1, SC2, SC4, R21, R22; D17.

## Interfaces

Consumes (exists at this ticket's base):
- The driver counts saved tool-server results for both clients; the counting input no longer exists (from 45)
- Two Session inputs the driver follows: whether saved tool-server results are counted, and whether the prompt record carries the permission mode (from 41)
Produces (exact, because 50 builds on it):
- The driver records the Session's permission mode with every prompt, for both clients; the driver has no Session input left that differs between the clients.

## Acceptance criteria

- [ ] AC1 Given print mode with `-p hello` and no mode option, when the prompt is recorded, then its record carries the key `permissionMode` with the value `default`, at the place that `recordKeys.nextUser` of `tests/fixtures/sessions/print-torn-record-variants.json` gives it. Verify: a new integration test in `apps/cli/tests/sessions.rs`.
- [ ] AC2 Given print mode with `--permission-mode acceptEdits`, when the prompt is recorded, then `permissionMode` holds `acceptEdits`, the mode name the shell writes. Verify: the same test, second case.
- [ ] AC3 Given the driver after this ticket, then it has no input that leaves the mode out of a prompt record. Verify: a review of the driver's inputs.

## Test seam

An integration test of print mode's journal in `apps/cli/tests/sessions.rs`. If an existing test pinned the missing field, its expectation changes; the pull request names it with this fixture as the evidence (SC1). This drift fix is a chain of its own, which this ticket ends, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds this ticket before main fast-forwards to it (SC2, R22).

## Scope

Owns: engine/turn-driver, print/turn.
Touches shared: none.
Out of scope: the value of `permissionMode` on records other than the prompt record; the shell's records, which already carry it.

## Hints (may be stale)

- Tests that read `permissionMode` today: `apps/cli/tests/print/pre_tool.rs`, `apps/cli/tests/stream_json.rs`, `apps/cli/tests/tool_loop.rs` and `apps/cli/tests/terminal_retry.rs`. Check which records each reads before deciding that none pinned the drift.

## Open questions

None.
