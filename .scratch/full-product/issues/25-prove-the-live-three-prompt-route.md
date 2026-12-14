# P11: Prove the live three-prompt route

ID: P11

Status: ready-for-human

Milestone: M2

Families: F04, F05

Seams: S2, S3, S6

Requires gates: D0, M1

Predecessors: P07, P08, P09

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P07: Save, reload and disconnect one Provider](21-save-reload-and-disconnect-one-provider.md); [P08: Stream an Anthropic reply](22-stream-an-anthropic-reply.md); [P09: Stream an OpenAI reply](23-stream-an-openai-reply.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] On the S2 terminal (conhost until [P50](64-close-the-release-scope-against-evidence.md), [ADR 0001](../../../docs/adr/0001-parity-contract.md)), run the [same scenario](../../multi-provider-chat/spec.md) live and observe streaming and recipients. Both Providers point at the local Ollama server: Anthropic, through `/v1/messages`, receives the first two prompts, and OpenAI, through `/v1/chat/completions`, receives the third after consent ([ADR 0017](../../../docs/adr/0017-live-proof-against-a-local-ollama-server.md)). Redact evidence. The live `p11_three_live_prompts_switch_providers_after_consent` test in `tests/terminal_live.rs` exercised all three prompts and history consent before the Provider switch, as recorded in the [Provider verification](../../provider-accounts/verification.md). First-draw timing remains unverified.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C04](04-characterize-provider-access-and-selection.md), [C05](05-characterize-turn-streaming-and-interruption.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P07](21-save-reload-and-disconnect-one-provider.md), [P08](22-stream-an-anthropic-reply.md), [P09](23-stream-an-openai-reply.md); the local Ollama server of ADR 0017 and non-sensitive data.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
