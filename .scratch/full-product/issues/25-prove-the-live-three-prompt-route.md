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

Blocked by: [Milestone entry](../../../plans/README.md); [P07: Save, reload and disconnect one Provider](21-save-reload-and-disconnect-one-provider.md); [P08: Stream an Anthropic reply](22-stream-an-anthropic-reply.md); [P09: Stream an OpenAI reply](23-stream-an-openai-reply.md); accepted M0 contracts for this entry.

## Delivery

- [ ] In Windows Terminal, run the [same scenario](../../multi-provider-chat/spec.md) live and observe streaming and recipients: OpenCode Free receives the first two prompts, and one subscription Provider receives the third after consent, checked only until that prompt gets a reply ([ADR 0014](../../../docs/adr/0014-providers-and-subscription-login.md)). Redact evidence. Offline transport success is not a substitute.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C04](04-characterize-provider-access-and-selection.md), [C05](05-characterize-turn-streaming-and-interruption.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P07](21-save-reload-and-disconnect-one-provider.md), [P08](22-stream-an-anthropic-reply.md), [P09](23-stream-an-openai-reply.md); one authorized subscription account, network access to OpenCode Free and non-sensitive data.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
