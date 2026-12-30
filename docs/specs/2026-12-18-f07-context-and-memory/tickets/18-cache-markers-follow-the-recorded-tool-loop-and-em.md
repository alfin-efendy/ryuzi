---
id: f07-context-and-memory/18
type: story
title: "Cache markers follow the recorded tool loop and empty records"
status: draft
blocked_by: []
covers: [R28]
areas: [context/cache-markers]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: Cache markers follow the recorded tool loop and empty records

## Outcome

The message cache marker sits where the reference puts it in a tool loop and after a blank stream-json record, which is sent as the text `(no content)`. It also moves as the two recorded variables move it, if the open question below is answered yes. Demo path: run `ryuzi -p "Reply with one line." --allowedTools Read` against the mock Provider with one `Read` call queued, and read which block of each request carries `cache_control`.

## Why

No test compares those markers with `tests/fixtures/context/message-cache-marker-print.json`. Spec: f07-context-and-memory R28.

## Interfaces

Consumes (exists at this ticket's base):
- The request builder and the code that places the markers, as they stand (existing).
Produces (exact, because 19 builds on it):
- Cache markers: `cache_control` of type `ephemeral` on `system[1]`, `system[2]` and on exactly one message block, which is the last block of the request's last message (the environment message's block when that message is the last).

## Acceptance criteria

- [ ] AC1 Given the fixture's case `tool loop` (`-p "Reply with one line." --allowedTools Read`, one queued `Read` call of `{ws}\ten.txt` with `limit` 2), when Ryuzi runs it, then request 1 carries markers on `system[1]`, `system[2]` and the environment message's block (`messages[1].content[0]`). Request 2 has the message roles user, system, assistant, user, and carries them on `system[1]`, `system[2]` and the `tool_result` block `messages[3].content[0]`, with the environment message sent as a plain string. Verify: a test at the executable seam compares the fixture's case.
- [ ] AC2 Given the fixture's stream-json cases, when a second record holds one blank text block of three spaces after a first record `Reply with one line.`, then request 2 has the roles user, system, assistant, user, and `messages[3]` is one text block with the text `(no content)` and `cache_control`. The markers are `system[1]`, `system[2]` and `messages[3].content[0]`. When a first record holds one blank or one empty text block, then one request is sent whose first message holds only the attribution reminder, with the markers of the baseline. When a first record holds a text block and a blank block, then the blank block is left out of the request. Verify: a test at the executable seam compares the fixture's cases, one case per record.
- [ ] AC3 Given the fixture's cases `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1` and `CLAUDE_CODE_SIMULATE_PROXY_USAGE=1`, when each variable is set under the name that Ryuzi gives it, then the markers are `system[1]`, `system[2]` and the prompt block `messages[0].content[1]`, and the environment message is a plain string without a marker. Verify: the same test.
- [ ] AC4 The ledger row of R28 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026. The prose of each block is left out (ADR 0025), which means two things here. `(no content)` is a short functional text and is compared character for character. The attribution reminder and the environment text are Ryuzi's own prose, so they are compared by their position and by the facts they carry, not by their sentences. The existing tests of the area stay as guards.

## Edge cases to pin

- A stream-json record whose `content` is a blank string sends no request and ends with a success result. This is a guard of F01 (f01/R23), pinned here only because the fixture records it beside the cases above.

## Scope

Owns: context/cache-markers.
Touches shared: none.
Out of scope: removing the markers (19), the lifetime of the cache (20), and the effect of the two variables on the `anthropic-beta` header, which is F04's (f04/24).

## Hints (may be stale)

The existing test is `apps/cli/tests/context.rs::cache_markers_and_fork_history_survive_resume_fork_and_continue`. The marker is placed in `request_body` and `wire_messages` in `crates/ryuzi-engine/src/adapters/output/anthropic.rs`. The fixture's `staticReading.systemMessageMarker` gives the comparator's rule for the two variables of AC3.

## Open questions

- Does Ryuzi offer variables that move the marker as `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS` and `CLAUDE_CODE_SIMULATE_PROXY_USAGE` do, and under which names? AC3 and the part of AC4 that clears the ledger gap wait for the answer. The surface list of this family leaves both to F04 and F05, but F04 ticket 24 builds only the header effect of `RYUZI_DISABLE_EXPERIMENTAL_BETAS`, and F04 withdraws `CLAUDE_CODE_SIMULATE_PROXY_USAGE` as an internal switch (f04 R56). Nobody owns the marker's move. The recommended answer is no: drop AC3, and let the ledger gap of R28 say that the two variables are not copied.
