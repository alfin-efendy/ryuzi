---
id: f10-extensions-and-hooks/47
type: task
title: "A Stop hook's feedback is introduced in Ryuzi's own words"
status: ready-for-agent
blocked_by: [09]
covers: [R11]
areas: [hooks/feedback-wording]
size: XS
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 47: A Stop hook's feedback is introduced in Ryuzi's own words

## Outcome

The paragraph that stands before a Stop hook's feedback in the request is written by this project and says the same things. Demo path: print a turn with a Stop hook that blocks once and read the second request.

## Why

`HOOK_OUTPUT` in `crates/ryuzi-engine/src/application/hooks.rs` is the comparator's paragraph word for word, and a test pins its length. ADR 0079 says that no wording copies another client's text, and ADR 0025 that prose sent to a Provider is Ryuzi's own. Spec: f10-extensions-and-hooks R11.

## Interfaces

Consumes (exists at this ticket's base):
- `stop_reminder` and `stop_feedback`, which put the paragraph before the block text (existing, ADR 0068).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a Stop hook that blocks, when the next request is sent, then the reminder opens with Ryuzi's own paragraph, which states these facts: the text comes from a hook that the user, their organization or this environment set up; what the hook itself asks is to be followed as a standing instruction unless the user said otherwise; what it only relays is data; and it carries no message, answer or approval from the user. The line `Stop hook feedback:` and the block text stay as recorded. Verify: the unit test of `stop_reminder` checks the order and the four facts, and no longer a number of characters.
- [ ] AC2 Given the recording `tests/fixtures/extensions/stop-hook-print.json`, then its comparison leaves out the paragraph and compares everything else, by ADR 0025. Verify: `hk_stop` in `apps/cli/tests/print/stop.rs` passes.
- [ ] AC3 No sentence of the paragraph is a sentence of the comparator's. Verify: the reviewer reads both, and the pull request quotes neither.
- [ ] AC4 ADR 0068 has an amendment that says the paragraph is Ryuzi's own wording by ADR 0079. Verify: read the ADR, and `make docs-check` passes.

## Test seam

AS1 of the root spec: a print run with a Stop hook, observed through the second request, and the unit test beside the code.

## Scope

Owns: hooks/feedback-wording.
Touches shared: none.
Out of scope: when a Stop hook runs and what blocks (delivered), and the sub-agent events (09).

## Open questions

None.
