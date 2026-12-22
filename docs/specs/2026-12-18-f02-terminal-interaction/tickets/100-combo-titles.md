---
id: f02-terminal-interaction/100
type: story
title: "Ask the Combo target that answered for the Session title"
status: ready-for-agent
blocked_by: [97]
covers: [R32]
areas: [session-titles/combo]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 100: Ask the Combo target that answered for the Session title

## Outcome

A Session that runs on a Combo gets a topic too. Demo path: choose a Combo whose first target refuses with status 429 and whose second target answers. The title request goes to the second target, and the terminal title takes its reply.

## Why

`TitleRequests::start` reads the target before the Turn's first answer, when `Attempts::responding` is `None`, so with a Combo no title is ever asked for. The reference has no Combos. The rule is Ryuzi's own and was ruled by the orchestrator under the owner's delegation on 2026-12-22. Evidence: finding 4 of the second final review. Spec: f02-terminal-interaction R32. The request itself is f06/R16.

## Interfaces

Consumes (exists at this ticket's base):
- The title request belongs to the Session and not to the Turn. At most one is open at a time, and the end of the Turn neither stops it nor discards its reply. (from 97)
- `Attempts::responding` and `Attempts::answered` in `crates/ryuzi-engine/src/application/chat/routing.rs`, and `Outgoing::launching` in `crates/ryuzi-engine/src/application/chat.rs` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given a Combo and a prompt that asks for a title under the cadence of 97, when a target has returned the Turn's first reply, then one title request goes to that target's Provider, account and Model. Before that reply no title request is sent to any target. Verify: an engine test with two recorded Providers checks the recipient, the account, the Model and the order of the requests.
- [ ] AC2 Given a first target that refuses and a second one that answers, then the title request goes to the second and none goes to the first. Given a later request of the same Turn that moves to another target, then no second title request is sent while the first is open or once it was answered with a title. Verify: the same engine test with a 429 on the first target, and one with a tool round after the first reply.
- [ ] AC3 Given a Turn that ends without any reply, by an interruption or because every target failed, then it asks for no title, and the next prompt of the Session may ask. Verify: engine tests for both ends, followed by a Turn that answers.
- [ ] AC4 The helper Model of the target follows the rule without a Combo: Anthropic only with a configured helper Model, any other Provider with the target's own Model (ADR 0007, commit 1ad99b44). Verify: an engine test with an Anthropic target with and without the helper variable, and with another Provider.
- [ ] AC5 Given a Turn of one request, whose first reply also ends the Turn, then the title still arrives and is shown and recorded as 97 says. Verify: a test in `terminal_title` runs a Combo of two mock targets on conhost and compares the terminal title, the request log and the `ai-title` record.
- [ ] AC6 This ticket changes the terminal test target `terminal_title`. `terminal_sessions`, `terminal_discovery` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC7 R32 in the f02 ledger and R16 in `docs/specs/2026-12-18-f06-sessions-and-history/ledger.md` lose the Combo part of their gaps and name the new tests. A row without any gap left becomes `delivered` with the ticket cell that product-parity/D48 asks for. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

The engine's Combo tests with the recording Provider, and AS2 on conhost at 120x40 with the loopback mock Provider (ADRs 0001 and 0083). There is nothing to record, because the reference has no Combo.

## Scope

Owns: session-titles/combo.
Changes most: `TitleRequests` in `crates/ryuzi-engine/src/application/chat.rs`, after 97.
Touches shared: `Conversation::poll` in `conversation/poll.rs`, where the shell learns that a target has answered.
Out of scope: the order and the consent of a Combo's targets, the title cadence (97), and titles for `--resume`.

## Hints (may be stale)

`current` in `Attempts` starts at 0 and `answered` at false. Background sub-agents already read the answering target through `responding`.

## Open questions

None.
