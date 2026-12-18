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

Each prompt record that print mode writes carries the Session's permission mode in its `permissionMode` member, as the shell's records already do and as the comparator's print mode writes the key. The Session input that left the member out for print mode is gone. Demo path: run `ryuzi -p hello` against the mock Provider, open the Session's journal, and read `"permissionMode":"default"` on the prompt record.

The member stands where the journal's one encoder puts it for every prompt record, shell and print. The journal's order of members is Ryuzi's own and is not a contract with the comparator's order (ADR 0025, the amendment of 2026-12-17 on the refusal members: "Ryuzi writes the two members at the start of the line, where the recording has them after the timestamp"). So the recording is evidence that the comparator writes the key, and not of its place.

## Why

The fourth drift of the spec's table. The comparator's evidence is already recorded, in `tests/fixtures/sessions/print-torn-record-variants.json` (`recordKeys.nextUser`, which lists `permissionMode` among the keys of a prompt record), so this ticket measures nothing first. That fixture holds the keys and not their values: the value `default` is D17's, "write the mode as the shell does". Spec: engine-session-and-turn R17, SC1, SC2, SC4, R21, R22; D17.

## Interfaces

Consumes (exists at this ticket's base):
- The driver counts saved tool-server results for both clients; the counting input no longer exists (from 45)
- Two Session inputs the driver follows: whether saved tool-server results are counted, and whether the prompt record carries the permission mode (from 41)
Produces (exact, because 50 and 54 build on it):
- The driver records the Session's permission mode with every prompt, for both clients. The prompt-mode input no longer exists.

## Acceptance criteria

- [ ] AC1 Given print mode with `-p hello` and no mode option, when the prompt is recorded, then the prompt record in the journal has the member `permissionMode` with the value `default`. Verify: a new integration test in `apps/cli/tests/sessions.rs` that reads the prompt record from the journal.
- [ ] AC2 Given print mode with `--permission-mode acceptEdits`, when the prompt is recorded, then `permissionMode` holds `acceptEdits`, the mode name the shell writes. Verify: the same test, second case.
- [ ] AC3 Given the driver after this ticket, then it has no Session input that leaves the mode out of a prompt record, and print mode's launch no longer sets one. Verify: a review of the driver's inputs and of print mode's Session setup in the diff.

## Test seam

An integration test of print mode's journal in `apps/cli/tests/sessions.rs`. A test that pinned the missing member changes its expectation; the pull request names it with `recordKeys.nextUser` of the fixture as the evidence (SC1). Look first in `apps/cli/tests/sessions.rs` and `apps/cli/tests/print/` for a test that compares the whole key list of a print prompt record. This drift fix is a chain of its own, which this ticket ends, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds this ticket before main fast-forwards to it (SC2, R22).

## Edge cases to pin

- A print run with `--no-session-persistence` writes no journal, so it writes no prompt record to carry the member.

## Scope

Owns: engine/turn-driver, print/turn.
Touches shared: the driver's Session inputs, which 54 changes next.
Out of scope: the order of the members of a record (Ryuzi's own, above); the value of `permissionMode` on records other than the prompt record; the shell's records, which already carry it.

## Hints (may be stale)

- The shared encoder writes `permissionMode` for a prompt record in `crates/ryuzi-engine/src/adapters/output/journal.rs`, when the mode is given.
- Tests that read `permissionMode` today read the `system/init` message of `stream-json` or a `permission-mode` record, not a prompt record: `apps/cli/tests/print/pre_tool.rs`, `apps/cli/tests/stream_json.rs`, `apps/cli/tests/tool_loop.rs`. `apps/cli/tests/terminal_retry.rs` reads a prompt record of the shell.

## Open questions

None.
