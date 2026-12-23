---
id: f02-terminal-interaction/97
type: story
title: "Ask for a Session title until one titled reply arrives"
status: ready-for-agent
blocked_by: []
covers: [R32]
areas: [session-titles/cadence]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 97: Ask for a Session title until one titled reply arrives

## Outcome

The first title the Provider returns stays the Session's topic, and later prompts send no more title requests. Demo path: submit two prompts in a new Session with a helper that answers with a title. The terminal title takes the title of the first prompt and keeps it, and the mock Provider logs one title request. Repeat with a title reply that arrives after the Turn has ended.

## Why

Every typed prompt sends a title request, and each reply replaces the terminal title and the picker's name. On a Provider without a helper Model each extra request goes to the Active Model. A title slower than its Turn is dropped. Evidence: finding 1 of the second final review. Spec: f02-terminal-interaction R32. The request itself is f06/R16, and the name of a Session is f06/R17.

## Interfaces

Consumes (exists at this ticket's base):
- `TitleRequests` and `Outgoing::launching` in `crates/ryuzi-engine/src/application/chat.rs`, and `Record::AiTitle` in the journal (existing).
- `tests/fixtures/sessions/title-reply-json-120x40.json`, `tests/fixtures/sessions/resume-picker-and-continue-120x40.json` and `tests/fixtures/terminal/title-and-progress-120x40.json`, launch `a generated Session topic` (existing).

Produces (exact, because 100 builds on it):
- The title request belongs to the Session and not to the Turn. At most one is open at a time, and the end of the Turn neither stops it nor discards its reply.

## Acceptance criteria

- [ ] AC1 Record `title-cadence-120x40.json` in `tests/fixtures/terminal/` first, in new Sessions with a helper reply set per request. Use the cases listed under Edge cases to pin. Verify: per step the fixture gives the terminal title, the title requests with their prompt text, and the `ai-title` records. It names build 2.1.337, the evidence id, the inputs and the coverage.
- [ ] AC2 Given a new Session, when a title reply has arrived, then no later prompt of that Session sends a title request, and neither the terminal title nor the picker's name changes. When the reply was no title or the request failed, then the next prompt asks again. While a request is open, no second one is sent. The trace: `chunk-7efwbsvy.js` `_runImpl` sets `_haikuTitleAttempted` when it asks and clears it when the reply is not `titled` or fails. Verify: replay AC1 in `terminal_title` and count the requests in the mock's log.
- [ ] AC3 Which text asks follows AC1. The trace: `chunk-7sw1rd8g.js` `mjr` takes a prompt of at least `b` characters (10) after trimming. A shorter one asks only when an earlier prompt still waits for its title, and then sends that earlier text. `hjr` keeps that text after a failed request and drops it after the second reply that is no title. `Q8l` takes the first of the new prompts of one run. Verify: replay the short, failed and queued cases of AC1, and unit-test the ninth and tenth character and the second unusable reply.
- [ ] AC4 Given a Session named by `/rename`, then its prompts send no title request, and a reply that arrives after the naming is neither shown nor recorded. With `terminalTitleFromRename` `false` follow AC1. The trace: `v8` in `chunk-7efwbsvy.js` then leaves the name out of `sessionTitle`, so the reference would still ask. With `RYUZI_DISABLE_TERMINAL_TITLE` set no request is sent (`dla` in `chunk-7sw1rd8g.js`, ADR 0004). Verify: replay those cases of AC1 and check the journal at AS4.
- [ ] AC5 Given a title reply that arrives after the Turn has ended, then the terminal title, the picker's name and one `ai-title` record take it. Given `/clear`, `/resume` or an exit before it arrives, then the reply changes no other Session. After `/clear` the first prompt of the new Session asks for its own title. The trace: the promise in `_runImpl` compares the Session's id, and `resetForConversation` drops `_titleRequest`. Verify: replay the held cases of AC1. Test at the shell with a controlled reply that a late title is recorded once, in the Session that asked.
- [ ] AC6 Which Providers are asked does not change (ADR 0007, commit 1ad99b44). A Session opened by `--resume`, `--continue`, a fork or the picker still asks for no title. Anthropic without a configured helper Model is not asked. Verify: `terminal_title::session_title_requests_skip_reopens_and_forks` passes unchanged. Name each existing test whose request count this ticket changes and the case of AC1 that justifies it.
- [ ] AC7 This ticket changes the terminal test target `terminal_title`. `terminal_sessions` and `terminal_walkthrough` still pass, and so do `terminal_composer`, `terminal_launch_options`, `terminal_openai`, `terminal_web_fetch`, `terminal_web_search` and `terminal_waiting`, which count requests. Verify: run them on conhost and report the results.
- [ ] AC8 Update the ledgers. In f02, R32 loses the part of its gap that this ticket closes and keeps the Combo part for 100. In `docs/specs/2026-12-18-f06-sessions-and-history/ledger.md`, R16 loses the same part, and R17 no longer says that `terminalTitleFromRename` is not built or that no test compares the terminal title, because `terminal_title::the_title_follows_rename_and_the_title_variable` proves both. A title made from a prompt command stays in R16's gap if AC1 shows that the reference makes one. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness and the loopback mock Provider (ADRs 0001 and 0083), and the journal at AS4. Hold a title reply with the mock's `@match` and `@hold` directives, as `session_title_replaces_the_product_during_the_first_turn` does. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells and requests, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases:

- Two prompts, with a title reply to the first.
- A text reply `ok` to the first prompt and a title reply to the second.
- An error reply to the first title request and a title reply to the second.
- A title reply held until after the Turn's end.
- A second prompt sent while that reply is still held.
- `/clear` while that reply is still held.
- `/rename Beta name` before the first prompt, and between two prompts, each with `terminalTitleFromRename` unset and `false`.
- The title variable set to `1`.
- A prompt queued while the Turn runs.
- A prompt of fewer than ten characters, alone and after a failed title request.
- A prompt command, such as a project command.

The tests also pin these:

- A title reply and the Turn's last event arrive in the same poll.
- The idle glyph is `▜` where the recording has `✳` (ADR 0082).

## Scope

Owns: session-titles/cadence.
Changes most: `TitleRequests` in `crates/ryuzi-engine/src/application/chat.rs`.
Touches shared: `Conversation::submit_prepared` in `conversation/submit.rs`, `Conversation::poll` in `conversation/poll.rs` at `take_title` and at the hand-over of waiting prompts, and `reset_session`, `clear` and `rename` in `conversation.rs`.
Out of scope: the target of the request under a Combo (100), the wording of the request, a title from a prompt command, and the titles of print mode.

## Hints (may be stale)

`TitleRequests` is a field of the running Turn (`conversation/running.rs`), and its `Drop` stops the requests. `Record::AiTitle` is written at the Turn's end. `generate_titles` already marks a Session that this launch created.

## Open questions

None.
