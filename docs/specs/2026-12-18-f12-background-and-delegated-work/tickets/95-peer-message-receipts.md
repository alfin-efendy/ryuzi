---
id: f12-background-and-delegated-work/95
type: story
title: "Tell a sender what became of its message to another Session"
status: ready-for-agent
blocked_by: [10, 71]
covers: [R20]
areas: [session-message-receipts]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 95: Tell a sender what became of its message to another Session

## Outcome

A Session that sent a message to another one learns when it is held, refused, denied or dropped, and a flood of messages is cut off. Demo path: with two shells open, send from one to the other, deny the message there, and see the first one told.

## Why

Ryuzi tells the sender that nothing reports back. A message that nobody delivers looks like one that arrived, and nothing stops two Sessions that keep answering each other. Spec: f12-background-and-delegated-work R20.

## Interfaces

Consumes (exists at this ticket's base):
- The inbox of a Session with its tokens (from 71).
- Messages between Sessions, and the review of a held one (from 10).
Produces (exact, because later tickets and the ledger build on it):
- `a peer message gets a receipt when it is not delivered`

## Acceptance criteria

- [ ] AC1 The source's receipts are listed before the first change: each status, when it is sent, to whom, once or again, and what the sender's Model and person see. Verify: the report names the line of each, and ADR 0089 gets a dated note where the inbox's messages change.
- [ ] AC2 A held, refused, denied, expired or dropped message sends one receipt to its sender, which reaches the Model in Ryuzi's words (ADR 0079). The denial choice and the result of SendMessage say so. Verify: tests in `apps/cli/tests/background/messaging.rs` with two Sessions, one for each status.
- [ ] AC3 The receiver drops duplicates, messages over the rate and relay loops by the limits of chunk-cappy2yf.js, counted per sender. Verify: unit tests on a controlled clock for each limit and for one message below it.
- [ ] AC4 A receipt goes only to an address of an inbox of this user, whose process is the one that sent the message. A receipt never causes a receipt. Verify: a test with a false address and one with a receipt sent as a message.
- [ ] AC5 The ledger row of R20 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

Two Sessions of the published CLI on one test profile, and the unit seam of the inbox.

No recording can show this, so build from the source and mark the proof as read from the source. Stop and report two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: session-message-receipts.
Touches shared: the Session's inbox and SendMessage.
Out of scope: the choice to always deliver (F02); `/peers` (F03); suggestions for a mistyped name; an inbox in print mode; platforms other than Windows.

## Hints (may be stale)

- The functions to change most are the admission of a line in `crates/ryuzi-engine/src/adapters/output/daemon/inbox.rs` and the answer in `messaging/local.rs` that says nothing reports back.
- Source: chunk-nve6b5rm.js sends `peer_message_status` with the statuses; chunk-cappy2yf.js holds the limits (30 messages, one more every 2 s, the same body within 30 s, 10 and 28 for relays).
- The harness cannot keep two comparator Clients open, so no recording can settle this.

## Open questions

None.
