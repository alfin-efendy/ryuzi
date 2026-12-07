# P09: Stream an OpenAI reply

ID: P09

Status: ready-for-agent

Milestone: M2

Families: F04, F05

Seams: S2, S3, S6

Requires gates: D0, M1

Predecessors: P06

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P06: Prove provider routing and consent offline](../../multi-provider-chat/issues/01-offline-provider-routing.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Drive the same user path against this Provider's protocol, including a terminal error. No duplicate reply or reroute, and no test Provider in live discovery.
- [ ] Live at S6 ([ADR 0017](../../../docs/adr/0017-live-proof-against-a-local-ollama-server.md), amending [ADR 0014](../../../docs/adr/0014-providers-and-subscription-login.md)): stream a reply from the local Ollama server through `/v1/chat/completions`. A ChatGPT/Codex subscription uses Ryuzi's own backend adapter and is checked only by the orchestrator at the end, until login succeeds and one prompt gets a reply; that check belongs to [P12](26-connect-using-an-eligible-account-method.md).
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C04](04-characterize-provider-access-and-selection.md), [C05](05-characterize-turn-streaming-and-interruption.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P06](../../multi-provider-chat/issues/01-offline-provider-routing.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
