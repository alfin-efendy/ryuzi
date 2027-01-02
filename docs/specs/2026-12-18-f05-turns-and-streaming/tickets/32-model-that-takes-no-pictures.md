---
id: f05-turns-and-streaming/32
type: story
title: "A Model that takes no pictures answers without them"
status: ready-for-agent
blocked_by: []
covers: [R29]
areas: [turn/picture-refusal]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: A Model that takes no pictures answers without them

## Outcome

After a picture came into the conversation, a Model that takes none still answers: the request goes again to the same Model without the pictures. Demo path: read a PNG with one Model, select another that answers `'<id>' does not support image input.`, send a prompt, and get a reply.

## Why

The reference failed every message and `/compact` in that state until 2.1.354. It now answers without the pictures, and does not use `--fallback-model` for it (changelog 2.1.354). Ryuzi sends a request again after a refusal of pictures only when the refusal names a limit of their size or lists their paths. One that says that the Model takes no pictures ends the Turn, and the next Turn ends the same way. Spec: f05-turns-and-streaming R29.

## Interfaces

Consumes (exists at this ticket's base):
- The resend with pictures replaced by a text, its notice in the shell and its record in stream-json (existing, R29).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/print/model-without-image-input.json holds a read and a pasted picture in print mode and in the shell at 120x40, the next Turn, a resumed Session, a change of the Model and back, `/compact`, the automatic compaction, the same with `--fallback-model`, and the wordings that count, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given a 400 whose whole message is `'<id>' does not support image input.` or another wording that the fixture's `wordings` records as this refusal, when a Turn sends its request, then it goes again once to the same Model with each picture replaced by a text, the reply is the Turn's, and no fallback Model is asked. The text is Ryuzi's own (ADR 0025) and says what the fixture's `replacementText` lists. Verify: a test at the executable seam compares the requests.
- [ ] AC3 Given the next Turn with the same Model, then its first request already goes without pictures, also in a resumed Session (case `resumed-and-back`). Given `/compact` or an automatic compaction, then the summary request is refused once at most and succeeds the same way. Verify: the same test with a second prompt, and one with `/compact`.
- [ ] AC4 Given the user then selects a Model that takes pictures, then the next request holds them again, because the Session's journal keeps them. Verify: a test at the interactive seam reads the request after the change.
- [ ] AC5 Given a Provider other than Anthropic whose refusal says the same in its own words, then the same happens. The refusals that count are those of each adapter's own error, never words of a reply. Verify: a test for the Chat Completions and the Responses form with a mock OpenAI Provider.
- [ ] AC6 Given the resend, then the shell shows the notice and stream-json writes the record as recorded, before the reply. It comes once for a Model in a Session and not in each Turn, and a compaction brings none (cases `shell-model-change` and `shell-compact-first`). Verify: the tests of AC2 and AC4 compare them.
- [ ] AC7 The ledger row of R29 in `ledger.md` names the new tests as proof and loses this gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed at AS2 of the root spec, on conhost (ADR 0001), at 120x40. The system prompt and the tool descriptions are Ryuzi's own wording (ADR 0025) and are not compared by characters.

## Edge cases to pin

- The notice is `API Error: This model can’t read images. Switch models to use them.`, with `media_reason` `unsupported_by_model`. It is not the notice of a picture that could not be processed (`wordings`).
- `This model does not support image input.` is not this refusal: it is an ordinary 400, and a fallback Model is asked. So are the same words with a 403, a 404, a 422 or a 500 (`wordings`).
- A picture that a later Read brings in never goes to the Model (case `both-and-next-prompt`).
- The Session keeps the Model as one that takes no pictures after a change to another Model and back. The journal's replies carry it as `imagesLeftOutFor` (case `shell-model-change`, and `journal`).
- The request without pictures is refused too: the Turn ends with that error and no notice, and with `--fallback-model` the fallback Model gets the pictures (the two `refused-without-pictures-too` cases).
- The same words with no picture in the request end the Turn after one request (case `no-picture-at-all`).

## Scope

Owns: turn/picture-refusal.
Touches shared: the replacement of pictures in `crates/ryuzi-engine/src/domain/image.rs` and the driver's resend.
Out of scope: pictures over a size limit (delivered, R29), pasted pictures that an adapter drops before it sends (f02-terminal-interaction R43), and the resends after another 400 (19).

## Open questions

None.
