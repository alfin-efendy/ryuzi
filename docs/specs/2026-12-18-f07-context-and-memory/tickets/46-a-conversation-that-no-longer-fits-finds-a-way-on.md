---
id: f07-context-and-memory/46
type: story
title: "A conversation that no longer fits finds a way on"
status: ready-for-agent
blocked_by: [33]
covers: [R37]
areas: [compaction/oversize]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 46: A conversation that no longer fits finds a way on

## Outcome

A conversation that holds one huge message, many pictures or a changed instruction file is brought below the limit and goes on. When it cannot be, the shell says what is too large and stops asking the Provider. Demo path: send a message of 900,000 characters to a Model with a window of 200,000 tokens, let the mock Provider refuse it, and send a short prompt that is answered.

## Why

Ticket 33 recovers from one refusal by one compaction. The reference repaired six cases in which that is not enough, and no recording of 2.1.337 shows them. Spec: f07-context-and-memory R37.

- 2.1.352: "one very long message making every later message fail with "Prompt is too long"", on gateways and the cloud platforms and "with telemetry off".
- 2.1.345: conversations "staying stuck" on it "when your MCP tools are too large for one request".
- 2.1.346: the same "after a large `CLAUDE.md` changes", and "summaries being cut off at the end when the model reaches its output limit".
- 2.1.341: compaction failed "in conversations with many large images", and some Turns "that read many large files" ended with `Autocompact is thrashing`.

What Ryuzi does today: `context_size` in `crates/ryuzi-engine/src/application/chat.rs` counts from the last reply, so an instruction file that grew between two launches is not counted. The summary request carries every picture. A summary without its closing tag is thrown away, and the next request is as large as before. Nothing stops a Session that compacts again and again.

## Interfaces

Consumes (exists at this ticket's base):
- One automatic boundary and a retry of the pending prompt, or a terminal refusal. (from 33)
- Automatic compaction, its threshold and its summary request (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358, the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` and a mock Provider that refuses a request over a set size with HTTP 400 and `prompt is too long`, when the cases below run, then the requests, the rows and the journal are recorded as tests/fixtures/context/conversation-too-long-120x40.json. The cases are (a) a message of 900,000 characters and then a short prompt; (b) a tool server whose definitions alone are over the size; (c) a resume after the instruction file grew to 600,000 characters; (d) a summary reply that ends with the stop reason `max_tokens`, before and after its closing tag; (e) a Session with twelve pictures of 1 MB whose summary request is refused; (f) a Turn that reads large files so that each compaction is followed by a full window, three times in a row. Verify: manual: the fixture exists, names the build, and `make docs-check` accepts it.
- [ ] AC2 Given case (a), when the short prompt is sent, then it is answered, and the requests that lead there equal the recording by their messages. Verify: a test at the shell seam compares the requests.
- [ ] AC3 Given case (b), then the row names what is too large as recorded, and no further request goes out for that prompt. Verify: a test at the shell seam counts the requests.
- [ ] AC4 Given case (c), then the conversation is compacted before its first request or after the refusal, as recorded, and the prompt is answered. Verify: the same test.
- [ ] AC5 Given case (d), then a summary that was cut is never put in place of the conversation. What is asked again, and how often, equals the recording. Verify: a test at the executable seam compares the requests and the journal.
- [ ] AC6 Given case (e), then the pictures that the recording leaves out are out of the summary request, and the conversation is compacted. Verify: the same test.
- [ ] AC7 Given case (f), then the Turn goes on or ends with the recorded text, and the number of compactions is the recorded one. Verify: a test at the shell seam compares the rows and the requests.
- [ ] AC8 Given the new tests, when the ledger is updated, then the gap of R37 in `ledger.md` no longer names these cases. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 and AS2 of the root spec against the loopback Provider, which measures each request and scripts its answer. The prose of a summary is Ryuzi's own (ADR 0025).

## Edge cases to pin

- The strings of 2.1.358 hold the text of case (f): `Autocompact is thrashing: the context refilled to the limit within 3 turns of the previous compact, 3 times in a row.` It goes on with what to do, and a recording gives the whole text.
- A picture that a Provider refuses for another reason is F08's (f08/R11).
- A summary request obeys the history dispatch rule of the root spec: it goes to the Active Model's Provider, or nowhere.

## Scope

Owns: compaction/oversize.
Touches shared: the request loop and the summary path (33), and the count of the context (39).
Out of scope: the threshold and the estimate (39), the classification of a refusal (33), `/compact` messages (23) and how many tools a tool server may offer (F11).

## Open questions

None.
