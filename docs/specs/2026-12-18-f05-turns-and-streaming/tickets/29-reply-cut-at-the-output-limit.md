---
id: f05-turns-and-streaming/29
type: story
title: "A reply cut at the output limit goes on by itself"
status: ready-for-agent
blocked_by: []
covers: [R8]
areas: [turn/output-limit-continuation]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: A reply cut at the output limit goes on by itself

## Outcome

A long answer that the output limit cuts is finished by itself, and a tool call that it cuts is asked for again. Demo path: let the mock Provider stop a reply with text at `max_tokens`, run `ryuzi -p`, and read the whole answer.

## Why

In the main conversation Ryuzi follows up only when the cut reply has no visible text, and only once (`crates/ryuzi-engine/src/domain/turn.rs`). An answer with text stops in the middle and nothing says so. The ledger row of R8 has held this gap, and no ticket did. Spec: f05-turns-and-streaming R8.

Static reading of the reference, which the recording confirms or corrects: it goes on up to three times in a Turn (`chunk-7pst6nva.js`, `li=3`, `maxOutputTokensRecoveryCount`). The note it adds depends on what the reply held (`chunk-612xhxs5.js`): `Output token limit hit. Resume directly …` after text, and `Output token limit hit while you were still reasoning …` after thinking alone. After the third one the Turn ends with the message that names the limit.

ADR 0039 (as amended 2027-01-01) takes this over for the main conversation. The request is answered to its end and the next one carries new content, so it is no re-send (ADR 0009). The rules of ADR 0039 for a sub-agent, a workflow's agent and a teammate stay as they are, because their caller gets a result and not a conversation.

## Interfaces

Consumes (exists at this ticket's base):
- The one follow-up after a reply with no visible output, its text and its place in the history (existing, ADR 0039).
- The detection of a call that the limit cut, which the sub-agents use (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in text, json and stream-json and in the shell at 120x40, for a reply that stops at `max_tokens`: with text, once, twice and four times in a row; with thinking alone; with text and a call whose input is cut; with a whole call; and with text of which a code block is open. Verify: manual: the new fixture tests/fixtures/print/output-limit-continuation.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given a cut reply with text, when the Turn goes on, then the next request holds the cut reply and the note in the recorded place, every other member is unchanged, and the output in each format equals the recording. The note is compared by ADR 0025: word for word up to `Resume directly`, and the rest by the facts it carries. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given cut replies in a row, then the Turn goes on at most three times, and the fourth ends it with the recorded message, in which `RYUZI_MAX_OUTPUT_TOKENS` stands for the reference's variable (ADR 0004), and the recorded exit status. Verify: the same test, with the requests counted.
- [ ] AC4 Given a call that the limit cut, then nothing of it runs, and the next request asks for it as recorded. Given a whole call in a cut reply, then it runs or not as recorded. Verify: a test at the executable seam with a command that writes a file.
- [ ] AC5 Given the Turn went on, then `usage`, `num_turns` and the cost add up every request, and the budget of `--max-budget-usd` and the limit of `--max-turns` hold as recorded. Verify: the json case compares the result, and one test gives each limit.
- [ ] AC6 Given the shell, then the parts stand in the transcript in their order with the recorded rows between them, one completion row ends the Turn, and Esc between two parts interrupts it and keeps what is shown. Verify: a test at the interactive seam compares the fixture.
- [ ] AC7 Given a reply of a sub-agent, a workflow's agent or a teammate that is cut, then nothing changes. Verify: the tests that the ledger row of R8 names stay green.
- [ ] AC8 The ledger row of R8 in `ledger.md` names the new tests as proof and loses the gap about the main conversation. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed at AS2 of the root spec, on conhost (ADR 0001), at 120x40. The system prompt and the tool descriptions are Ryuzi's own wording (ADR 0025) and are not compared by characters.

## Edge cases to pin

- A Turn that was followed up for no visible output and is then cut at the limit: the two counts are apart, as the recording of AC1's thinking case shows.
- `/compact` and the other helper requests: a cut summary is not gone on from.

## Scope

Owns: turn/output-limit-continuation.
Touches shared: the follow-up rule in `crates/ryuzi-engine/src/domain/turn.rs`, whose no-output half 06 compares with its fixtures.
Out of scope: `RYUZI_MAX_OUTPUT_TOKENS` itself and its message for a single reply (06), a stream that is cut (07), and the continuation for a Responses or Gemini Model whose adapter takes up no call of a cut reply, beyond its text.

## Open questions

None.
