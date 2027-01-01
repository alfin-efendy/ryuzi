---
id: f04-provider-access-and-models/30
type: story
title: "switchModelsOnFlag switches the Model when safeguards flag a message"
status: draft
blocked_by: []
covers: [R55]
areas: [subscriptions/switch-on-flag]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: switchModelsOnFlag switches the Model when safeguards flag a message

## Outcome

`switchModelsOnFlag` switches to a different Model when safeguards flag a message, and without it the Session pauses. Demo path: flag a message at the recording endpoint and watch the Session.

## Why

Row R55 is unmeasured: nothing records the switch, and Ryuzi accepts the key as a known key only. Since 2.1.345 the Model that takes over depends on the category: a message flagged as cryptanalysis moves Fable 5.2 to Fable 5.1 and Opus 5.5 to Opus 5 (changelog 2.1.345). The pairs are the vendor's Claude Models and come from the recording, as the lists of ADR 0105 do. Spec: f04-provider-access-and-models R55.

## Interfaces

Consumes (exists at this ticket's base):
- The handling of a refused reply (a reply that stops with the reason `refusal`): the retry or the fallback Model that f05-turns-and-streaming R37 delivers in its ticket 23. That ticket belongs to another spec, so this ticket cannot name it as a blocker.
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a flagged message, with `switchModelsOnFlag` true, false and absent, is recorded as a fixture beside the existing ones. The endpoint flags a message by ending the reply with the stop reason `refusal` and a `stop_details` member with a `category` (chunk-4zpg8dzx.js). It is recorded for each category that the strings of 2.1.358 name, cryptanalysis among them, on an Opus and on a Fable Model, with and without the two default-Model variables that the hint names. The recording goes through the comparator probe harness: print mode and a terminal at 120x40, a scripted mock Provider on loopback, an API key that is not real, no sign-in and nothing read from the user's home. The fixture names the Model that was flagged, the Model that took over, and how the reference chose it. The raw capture stays outside the repository and the fixture names its evidence ID. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording, when the endpoint flags a message, then the cells and the Model of the next request equal the recording with and without the setting, and the next request equals the recording in its functional part: the Model, the roles and number of messages, and the carried history. Any text the reference adds to that request is Ryuzi's own wording to the same behaviour (ADR 0025, ADR 0079), compared by the facts it carries. Verify: a test at the terminal seam against the recording endpoint compares the fixture.
- [ ] AC3 Given a flagged message, then every request goes to the destination of the Turn, and the Model that takes over is never a Model of another Provider, which would need the consent of R50 (ADR 0075). Given a Provider other than Anthropic, then nothing switches, because no pair names its Models. Verify: the same tests assert the destination of every request, and one runs against a mock OpenAI Provider.
- [ ] AC4 The pairs stand as one table beside the lists of older Models in `crates/ryuzi-engine/src/domain/model.rs` (ADR 0105), each with the category it is for. A Model without a pair, and one whose pair the user's or an administrator's settings block, is not switched, and the Session pauses as without the setting. Given `ANTHROPIC_DEFAULT_FABLE_MODEL` or `ANTHROPIC_DEFAULT_OPUS_MODEL`, then the Model that it names is used as recorded. Verify: a unit test of the table, and a test at the terminal seam with a blocked Model.
- [ ] AC5 The ledger row of R55 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. The flag and the next request are observed at AS3. Product names in the notices are substituted as ADR 0003 does.

## Scope

Owns: subscriptions/switch-on-flag.
Touches shared: the settings reader (one key read), the table of Claude Models that 19 also extends, and the refused-reply handling of f05-turns-and-streaming/23.
Out of scope: the history-transfer consent (delivered, R50), the refusal variables and the retry of a refused reply (F05 R37), and the `/config` row of the setting (F09).

## Hints (may be stale)

The reference reads the setting with the default true (chunk-vxc4zt44.js, `QHd` and `was`), and switches in the dialog flow of chunk-7pst6nva.js (`refusal_fallback_preference`). Its message for a third-party provider asks for `ANTHROPIC_DEFAULT_FABLE_MODEL` and `ANTHROPIC_DEFAULT_OPUS_MODEL` to name the pair (chunk-vxc4zt44.js, `pUd`).

## Open questions

- The ticket waits for f05-turns-and-streaming/23, a ticket of another spec, which builds the fallback Model for a refused reply that this one switches on.
