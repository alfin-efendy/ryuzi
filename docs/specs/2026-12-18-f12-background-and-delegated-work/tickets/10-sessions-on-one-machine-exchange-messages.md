---
id: f12-background-and-delegated-work/10
type: story
title: "Sessions on one machine exchange messages"
status: draft
blocked_by: [09]
covers: [R20]
areas: [session-messaging]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: Sessions on one machine exchange messages

## Outcome

Two Sessions of Ryuzi on the same machine find each other, list each other with ListAgents and exchange messages with SendMessage. A Session decides whether to accept, hold or refuse an inbound message. Demo path: start two Sessions in one temporary profile, run `/list-agents` in the first, send a message to the second and read the inbound message in the second.

## Why

The open work of R20. Spec: f12-background-and-delegated-work R20.

## Interfaces

Consumes (exists at this ticket's base):
- The `ListAgents` and `SendMessage` tools, the `/list-agents` command and the `RYUZI_DISABLE_SUBAGENT_NAMES` variable (from 09)
- `ledger rows R18, R19 of the family are delivered` (from 09)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R20 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given two Sessions in one temporary profile and repository, when the first runs ListAgents, then its result lists the second Session by its name and its bracketed short id, in the line form that `list-agents-and-send-message-120x40.json` records for sub-agents, and the second lists the first. The Session that is ListAgents' caller is not listed as a peer. Verify: an AS5 test in a temporary profile and repository that starts two Sessions and compares the results, and checks that only the temporary profile's resources change.
- [ ] AC2 Given the same two Sessions, when the first calls SendMessage with `to` set to the second Session's name, then the result is the `success` `true` message that the source of the reference gives (read from `chunk-nkgzbsyw.js`; the harness has one comparator Session at a time, so no recording can show two), and the second Session's next request carries the message in an element that names the sender. With `notify_when_idle` `true` the sender gets a notice when the receiver becomes idle. The guidance sentences of the result and the element's wording are Ryuzi's own (ADR 0025, ADR 0079), compared by the facts they carry. Verify: the same AS5 test with the mock Provider, and the ledger names the case as read from the source and not measured.
- [ ] AC3 Given an inbound message, when the receiver's `crossSessionInbound` setting is `accept`, `hold` or `refuse`, then the message is delivered, kept until the user decides, or refused with a result that the sender can read. The values and what the sender reads are the ones the question below settles. Verify: the same AS5 test.
- [ ] AC4 Given a Session whose name is not unique among the running Sessions, then the ListAgents result and SendMessage give the answer the question below settles. Verify: the same AS5 test.
- [ ] AC5 The ledger row of R20 names its new proof, says which cases are read from the source, and carries the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change.

## Edge cases to pin

- A Session that has ended is not listed, and a message to it gets the unreachable result of 09.

## Scope

Owns: session-messaging, and the state and proof of the ledger row of R20.
Touches shared: the tool offer and the Session registry in the engine, after 09.
Out of scope: Remote Control and cloud messages (deferred), teammates (27), and any message to a Session of another machine or user.

## Hints (may be stale)

- Fixtures of these rows: none for two Sessions; `tests/fixtures/background/list-agents-and-send-message-120x40.json` records the single-Session listing.
- The reference's inbound setting and its description: `chunk-w5hzhzjk.js` (`crossSessionInbound`); the tool text: `chunk-nkgzbsyw.js`.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

- How do two Sessions find each other and reach each other? The reference uses its own local registry and a local socket, which the harness cannot record with two Sessions, so the mechanism is not measured. The family spec leaves how the background service names processes, pipes and profile files to a later ADR. This ticket cannot be built until that ADR or the owner fixes where a Session registers itself (a file under the Ryuzi profile, or a pipe) and who may connect. Until then the ticket stays a draft.
- What values does `crossSessionInbound` take in Ryuzi, and which is the default? The reference's description names three choices, and Ryuzi's setting lives under `.ryuzi` (ADR 0005). R20 states the setting without the values.
