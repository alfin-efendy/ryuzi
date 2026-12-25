---
id: f02-terminal-interaction/126
type: bug
title: "The text of a dropped prompt asks for no title"
status: ready-for-agent
blocked_by: []
covers: [R32]
areas: [session-titles/dropped-prompt]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 126: The text of a dropped prompt asks for no title

## Outcome

After a Turn failed so early that its prompt left the Session, no later title request carries the text of that prompt. Demo path: with a test Provider that refuses the first prompt before any request, submit a long prompt and then `hi`. The mock Provider receives no title request with the long text.

## Why

A person expects that a prompt which left the Session is not sent again. In a Combo the text can even reach another Provider than the one that was asked. Evidence: the open items of `final-review-additions.md`, sorted on 2026-12-25. Spec: f02-terminal-interaction R32.

## Interfaces

Consumes:
- `TitleRequests::withdraw` in `crates/ryuzi-engine/src/application/chat.rs`, which drops the open request, the awaited one and the waiting text (existing).

Produces:
- No later ticket needs a new interface.

## Current behaviour

When a Turn ends with an error that no request caused, and nothing of it is saved, `Conversation::poll` removes the prompt from the Session. The text stays in `TitleRequests`. The next prompt of fewer than ten characters asks for a title with that text. This was read in the code and not reproduced, so AC1 shows it first.

## Acceptance criteria

- [ ] AC1 A test shows the defect first. It ends a Turn with `TurnError::Invalid` and nothing to save, submits a prompt of fewer than ten characters and reads the title requests. Verify: the test fails at this ticket's base because a title request holds the text of the dropped prompt.
- [ ] AC2 Given a Turn that removed its prompt from the Session, when the next prompt is submitted, then no title request holds the text of the removed prompt. A next prompt of ten characters or more asks with its own text. Verify: the test of AC1 passes, and a second one uses a long next prompt.
- [ ] AC3 Given the same Turn in a Combo whose title request waits for the target that answers, then no target receives the text of the removed prompt. Verify: an adapter test beside `a_combo_session_asks_for_its_title_while_the_turn_still_runs` reads the requests of both targets.
- [ ] AC4 Given a Turn that failed and keeps its prompt or its reply in the Session, then its text still waits for a title as before. Verify: `session_title_needs_ten_characters_or_an_earlier_prompt` and `session_title_is_asked_until_one_titled_reply` pass unchanged.
- [ ] AC5 This ticket changes no terminal test target. `terminal_title`, `terminal_retry` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC6 R32 in the ledger names the new tests and loses its gap. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

Adapter tests of the shell with a scripted Provider, beside the title tests in `tui/tests/session_recordings.rs` and `tui/tests/combo_carry.rs`. Nothing is recorded. By its source, the reference drops the waiting text when the conversation goes back before a prompt, and Ryuzi already does so for `/rewind` and Esc.

## Edge cases to pin

- The title request of the removed prompt is still open when the Turn fails: its reply names no Session.
- A Session that already has its title keeps it.

## Scope

Owns: session-titles/dropped-prompt.
Changes most: `Conversation::poll` in `conversation/poll.rs`.
Out of scope: which prompts ask for a title, and which errors remove a prompt from the Session.

## Hints (may be stale)

The branch calls `self.chat.fail()` and sets `omitted` at about line 444 of `conversation/poll.rs`. The call has to come before `send_awaited`. `submit.rs` and `key_handling.rs` already call `withdraw`. In the reference, `resetForConversation` in `chunk-7efwbsvy.js` clears `_titleFallback` and `_titleRequest` in its `rewound` case.

## Open questions

None.
