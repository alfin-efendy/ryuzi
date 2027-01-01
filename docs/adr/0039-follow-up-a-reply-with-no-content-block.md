# 0039. Follow up a reply that ended with no content block, as the comparator does

- Status: accepted
- Date: 2026-12-08
- Decided by: under owner delegation, as an owner ruling
- Kind: parity, next to [ADR 0009](0009-retry-only-before-response-content.md)'s retry rules
- Deviates from reference: no
- Spec: f05/R8
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: D36 in the wave 7 report.

The Anthropic-stream ticket's wave 7 cycle observed a case outside any fixture (the Anthropic-stream ticket is not integrated). A stream holds `message_start` and `message_delta` with stop reason `end_turn`, but no content block, and then ends normally (evidence `86ddc7f9-361b-4d5f-9466-1a56d1fa8512`, re-run on both targets in `f9391fa4-092d-4289-bc24-c02191e9f370`, cases c-no-block-end-text and c-no-block-end-sj). The comparator then adds a user message with a short text that begins `[Your previous response had no visible output`, sends a follow-up request with it, prints that request's reply and exits 0. Ryuzi completed the Turn at once with an empty reply: a LF in text mode, exit 0 and one request. ADR 0009 left "the boundary for a failure after the response started but before its first content block" to the entry that implements it.

## Decision

- **Parity.** When a reply's stream ends normally with no content block, Ryuzi sends the comparator's follow-up request: to the same destination and Model, with the Turn's messages followed by the comparator's short text. The follow-up's reply is the Turn's reply.
- **The text is a short functional message** sent to the Provider, which [ADR 0025](0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) keeps, with only identity spans substituted. Its exact bytes, and the stream-json and session records around it, come from the turn-streaming characterization's fixture of the case.
- **It is not a retry under ADR 0009.** No content was streamed, the first request was answered, and the follow-up carries new content. ADR 0009's rule against re-sending after content has streamed is unchanged.
- **At most one follow-up per Turn** until the turn-streaming characterization measures what the comparator does when the follow-up also has no content block.

**Amended 2026-12-25.** A Turn also goes on, as on the comparator, from a reply that stopped before it was finished: once after a reply the Provider's safety check stopped, and up to twice in a row after one that stopped for a tool call it does not hold ([unfinished reply](../../tests/fixtures/print/unfinished-reply.json)). Such a reply may have streamed content. ADR 0009's rule still stands: the request was answered to its end, and the next one ends with a note about the reply, so nothing is sent again.

**Amended 2026-12-27.** The follow-up's text goes out after a tool round too, in the message of the results, behind them, and stays there in the history ([ADR 0099](0099-name-the-newest-model-of-a-sub-agents-model-family.md)). The Anthropic adapter left it out there: the request went out again unchanged, and a sub-agent of 2026-12-27 spent the output limit twice on thinking and was told as completed with an empty result. The recordings have no follow-up after tool use. A sub-agent or a workflow's agent whose follow-up's reply also stops at the output limit with no text has failed, as one whose replies stopped unfinished has: its result or its notification says so, with the output tokens of that reply, and a workflow's call gives `null` and counts as an error. A reply with no text that ended its turn stays an empty result, as recorded, and the main conversation's Turn ends as before.

**Amended 2026-12-27, second time.** Every reply of a sub-agent, a workflow's agent or a teammate's that stops at the output limit is judged by what it holds, its calls before its text, because its caller cannot see that it was cut:

| The reply holds | What follows |
|---|---|
| whole calls | They run, whatever tool and mode, through the hooks and permissions of any call, and the agent goes on with their results. |
| a call the limit cut | One follow-up, whatever text stands before the call. When the next reply is cut in a call too, the agent has failed, as above, and nothing of the call ran. |
| neither text nor a call | The same follow-up and the same failure, as above. |
| text alone | The text is the agent's result, with a line of Ryuzi's own behind it: `[This reply was cut at the output limit.]` |

Before, each of the first two ended the agent as completed, with a file it had announced never written, and text cut in the middle was handed back without a word. A call counts as cut when the Provider ended it before its input was whole JSON, or, as the last block of such a reply, before any of it came; the adapters of the Responses API and of Gemini, which take up no call of a cut reply, count any call as cut. One that owes a structured output is reminded of it as before.

**Amended 2027-01-01 (a long answer in the main conversation).** In the main conversation a reply with text, or with a call the output limit cut, is gone on from as on the comparator: up to three times in a Turn, each time with a request that ends with a note about the cut. It is no re-send under ADR 0009, because the request was answered to its end. The bound of one follow-up stays for a reply with no content block, and the table above stays for a sub-agent, a workflow's agent and a teammate. Kind: parity.

Rationale: an answered request with no visible output leaves the user with nothing. The comparator's follow-up turns that into a reply, and a script sees the same bytes and status from both programs. The text is a short instruction to the model, not prose that ADR 0025 has Ryuzi write itself. Bounding the follow-ups keeps F05's rule against duplicate chargeable requests until the repeated case is measured.

## Options not chosen

None recorded.

## Consequences

- ADR 0009's last Consequence points here.
- The turn-streaming characterization characterizes the case (the wave 7 report's wave 8 frontier). The Anthropic-stream ticket's next cycle implements it from that fixture and compares c-no-block-end in text and stream-json output.
- Each request is billed as the Provider bills it. The JSON and stream-json results follow the turn-streaming characterization's fixture.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
