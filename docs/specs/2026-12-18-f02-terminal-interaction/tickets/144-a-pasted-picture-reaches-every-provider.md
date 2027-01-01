---
id: f02-terminal-interaction/144
type: story
title: "A pasted picture reaches the OpenAI-shaped Providers"
status: ready-for-agent
blocked_by: []
covers: [R43]
areas: [images/openai-shapes]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 144: A pasted picture reaches the OpenAI-shaped Providers

## Outcome

A picture pasted with Alt+V is in the request of every Provider that takes pictures. Demo path: paste a picture in a Session on an OpenAI Model, send `What is this?`, and read the request at the mock Provider. It holds the picture.

## Why

The Chat Completions adapter (OpenAI, OpenCode) and the Responses adapter (a ChatGPT subscription) drop a picture of a user message without a word: their match on the blocks of `Message::UserBlocks` ends in `_ => {}` and `_ => None` (`crates/ryuzi-engine/src/adapters/output/openai.rs`, `crates/ryuzi-engine/src/adapters/output/openai/responses/input.rs`). The chip `[Image #1]` stays in the text, so the Model answers about a picture that it never got. Anthropic and Antigravity send it, and both OpenAI shapes already carry the pictures of a tool's result. Spec: f02-terminal-interaction R43.

## Interfaces

Consumes (exists at this ticket's base):
- The pasted picture as `Content::Image` in the submitted message, scaled to the limits (ADR 0095).
- The `image_url` part of a tool result's picture in the Chat Completions adapter (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given a prompt with one pasted picture on the Chat Completions adapter, then the user message holds the text and an `image_url` part with the data URL, in the order of the blocks. Given two pictures, then both. Verify: a test at the executable seam reads the mock's request.
- [ ] AC2 Given the same on the Responses adapter, with an API key and with a ChatGPT sign-in, then the user item holds an `input_image` part in the form of the API's public reference, which the pull request cites. Verify: a test with the mock for each.
- [ ] AC3 Given the next Turn and a resumed history that holds the picture, then the request still carries it. Verify: a test sends a second prompt.
- [ ] AC4 Given a Provider or Model that refuses a picture, then the refusal is shown, or the request goes again without it and says so, once f05-turns-and-streaming/32 has built that. Ryuzi never leaves a picture out without a word. Verify: a test with a mock that answers 400.
- [ ] AC5 Given a Combo whose next target gets the same Turn, then that target gets the picture too. Verify: a test with two mock Providers of different shapes.
- [ ] AC6 No adapter drops a block of a user message without a notice: the matches name every kind of block. Verify: a unit test of each adapter with every kind of `Content`.
- [ ] AC7 The ledger row of R43 cites the tests, loses this part of its gap and no longer names Antigravity. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS3 of the root spec: the shell with a stand-in clipboard, and the recorded requests of the mock Provider. No recording of the reference applies, because it has no such Provider. No live run.

## Edge cases to pin

- A picture in a question's Other input (`Content::ToolResult` with a picture beside it).
- A picture with an empty text.
- A PNG, a JPEG and a WebP.

## Scope

Owns: images/openai-shapes.
Touches shared: the OpenAI adapters of F04.
Out of scope: pictures that a prompt names as files (F07), and the picture in the prompt history (145).

## Open questions

None.
