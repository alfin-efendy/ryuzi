# P08: Stream an Anthropic reply

ID: P08

Status: ready-for-agent

Milestone: M2

Families: F04, F05

Seams: S2, S3, S6

Requires gates: D0, M1

Predecessors: P06

Clearance: recorded ([P08.json](../clearances/P08.json), [P08-stream-json-input.json](../clearances/P08-stream-json-input.json), [P08-dropped-stream.json](../clearances/P08-dropped-stream.json), [P08-live-ollama.json](../clearances/P08-live-ollama.json))

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P06: Prove provider routing and consent offline](../../multi-provider-chat/issues/01-offline-provider-routing.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). For the four recorded entries (stream-json output, stream-json input, a stream cut after its response started, and the live S6 run in print mode), P06 is verified on its branch with its integration pending, and their contracts are C05's characterized print fixtures named in each record. Still blocked by their own clearance: the cancel of a second request (P10's interrupt), and the interactive entries (80x24, markdown, replies taller than the screen, three prompts, the thinking display and the failure display), whose C05 fixtures are characterized but not cleared by this run.

## Delivery

- [ ] Against a controlled protocol endpoint, inspect exact Model ID and ordered payload, release chunks separately, then cancel a second request. No secret in the public output.
- [ ] Live at S6 ([ADR 0017](../../../docs/adr/0017-live-proof-against-a-local-ollama-server.md), amending [ADR 0014](../../../docs/adr/0014-providers-and-subscription-login.md)): stream a reply from the local Ollama server through `/v1/messages`. A Claude subscription is checked only by the orchestrator at the end, until login succeeds and one prompt gets a reply; that check belongs to [P12](26-connect-using-an-eligible-account-method.md).
- [ ] The stream-json formats in print mode, moved here from P05 by [ADR 0028](../../../docs/adr/0028-close-m1-with-p01-cycle-6-and-p05-cycle-3.md). They are `--output-format stream-json` with the `--verbose` it requires and `--input-format stream-json`, compared with C05's stream-json fixtures, such as [two text deltas](../../../fixtures/print/stream-json-two-deltas.json), and C01's argument rules. Until this entry delivers them, they stay refused as [P05-uncleared-boundaries.json](../clearances/P05-uncleared-boundaries.json) pins. The replay, partial-message and schema options stay with [P18](32-read-and-write-ordered-stream-records.md).
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md), [C04](04-characterize-provider-access-and-selection.md), [C05](05-characterize-turn-streaming-and-interruption.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P06](../../multi-provider-chat/issues/01-offline-provider-routing.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
