---
id: f12-background-and-delegated-work/133
type: story
title: "A held message can always be delivered, and a sender learns to slow down"
status: ready-for-agent
blocked_by: []
covers: [R20]
areas: [sessions/held-messages]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 133: A held message can always be delivered, and a sender learns to slow down

## Outcome

In the review of a message from another Session the person can let all later ones through, for this Session or for every one on the computer, and a dropped message leaves a row. Demo path: open two shells, send a message to one that holds it, and choose to always deliver.

## Why

Ticket 95 built the receipts of held messages and left these parts of the source out. Spec: f12-background-and-delegated-work R20.

The source of 2.1.337 (chunk-7efwbsvy.js, chunk-cktbc012.js, chunk-nve6b5rm.js): the review has the actions `heldMessage:alwaysDeliver` and a choice for the Session or for every Session on the computer; a held message's review ends after `dialogExpiry` (60s, 5m, 10m or never); the receiver sees a row for a message that was dropped and for a review that was answered too late; the sender waits instead of sending what the recipient's rate would drop; a name that is not found suggests the closest one; and a notice that could not be sent is tried again.

The harness keeps one reference Client at a time, so an exchange between two cannot be recorded. What proves these parts is the source, and two Ryuzi shells in a test.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a held message, then the review offers the choices of the source in its order and words, with Ryuzi's name. `Always deliver` for the Session delivers this message and every later one until the Session ends. For the computer it sets `crossSessionInbound` in the user's settings. A Session that runs commands without asking pauses it, as the source does. Verify: a test with two shells per choice, which also reads the settings file.
- [ ] AC2 Given `dialogExpiry`, then a held message that nobody reviewed ends after that time, its sender gets the receipt that it expired, and `never` keeps it. Verify: a test per value on a controlled clock.
- [ ] AC3 Given a message that the guard dropped, or an answer to a review that came too late, then the receiving shell draws the source's row, once. Verify: a test reads the screen.
- [ ] AC4 Given a sender whose next message the recipient's rate would drop, then SendMessage waits or refuses as the source does and says so, and no message is lost without a word. Verify: a test sends 40 messages and counts those that arrived and those that were refused.
- [ ] AC5 Given a name that no Session has, then the answer names the closest one when the source does, and sends nothing. Given a notice whose pipe was busy, then it is tried again and arrives once. Verify: a test per case.
- [ ] AC6 The ledger row of R20 names the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS5 of the root spec: two Ryuzi shells in one temporary profile, the public message exchange and the screens of both.

## Edge cases to pin

- `crossSessionInbound` `refuse` in a project's file still wins over the choice.
- A review that stands while the Session ends.

## Scope

Owns: sessions/held-messages.
Touches shared: the message guard in `crates/ryuzi-engine/src/domain/cross_session.rs` and the review dialog.
Out of scope: messages to another computer (R21); managed values of `crossSessionInbound` (f09-settings-and-policy/26); the key of the review as a keybinding (F02).

## Open questions

None.
