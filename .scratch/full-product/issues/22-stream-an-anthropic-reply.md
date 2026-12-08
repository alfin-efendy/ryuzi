# P08: Stream an Anthropic reply

ID: P08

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

- [ ] Against a controlled protocol endpoint, inspect exact Model ID and ordered payload, release chunks separately, then cancel a second request. No secret in the public output.
- [ ] Live at S6 ([ADR 0017](../../../docs/adr/0017-live-proof-against-a-local-ollama-server.md), amending [ADR 0014](../../../docs/adr/0014-providers-and-subscription-login.md)): stream a reply from the local Ollama server through `/v1/messages`. A Claude subscription is checked only by the orchestrator at the end, until login succeeds and one prompt gets a reply; that check belongs to [P12](26-connect-using-an-eligible-account-method.md).
- [ ] The stream-json formats in print mode, moved here from P05 by [ADR 0028](../../../docs/adr/0028-close-m1-with-p01-cycle-6-and-p05-cycle-3.md). They are `--output-format stream-json` with the `--verbose` it requires and `--input-format stream-json`, compared with C05's stream-json fixtures, such as [two text deltas](../../../fixtures/print/stream-json-two-deltas.json), and C01's argument rules. Until this entry delivers them, they stay refused as [P05-uncleared-boundaries.json](../clearances/P05-uncleared-boundaries.json) pins. The replay, partial-message and schema options stay with [P18](32-read-and-write-ordered-stream-records.md).
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md), [C04](04-characterize-provider-access-and-selection.md), [C05](05-characterize-turn-streaming-and-interruption.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P06](../../multi-provider-chat/issues/01-offline-provider-routing.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-08, integration under owner delegation: not integrated. P08's wave 7 cycle on `p08/w7-p08-stream-anthropic-reply` (`f6e5b13`) did not pass its checks, so the [wave 7 report](../waves/w7.md) left it out of `w7/tip`, and the merge of `w7/tip` into `main` as `219958a52c8e7c2fbb5ae152d305de3462b49396` does not carry it. Its clearances and records stay on that branch.
  - Its final parity check, `c9084acf-50fc-4d1d-9914-b553780ab1cb`, checked `f6e5b13` (code `0a5f3ac`) and found two mismatches: with several `signature_delta` events Ryuzi joins the signatures where the comparator keeps the last, and a whole-number float `estimated_tokens` (7.0) is ignored and the text estimate written instead. Every other group matched. No commit cited it before this one (wave 7 report, outcome table and finding 2).
  - The interactive entries (E1 at 80x24, E3) were never attempted. P08's next cycle starts from that branch with `main` merged (wave 7 report, frontier item 1). D34 and D36 (Open decisions in the [delivery map](../../../plans/README.md)) are to be settled before P08 clears.
- 2026-12-08, owner rulings under delegation: D34 and D36 are settled, so P08's next cycle may clear against them. P08 is still not integrated.
  - [ADR 0037](../../../docs/adr/0037-keep-protocol-keys-and-substitute-product-values.md), which amends ADR 0020: stream-json `system/init` keeps every key, `claude_code_version` holds Ryuzi's version, `apiKeySource` names the source used, and each vendor feature key takes the value that describes Ryuzi. Request headers are the ones the Provider's API defines, plus `User-Agent: ryuzi/<version>`.
  - [ADR 0039](../../../docs/adr/0039-follow-up-a-reply-with-no-content-block.md), parity: after a stream that ends with no content block, Ryuzi sends the comparator's follow-up request, at most once per Turn until C05 measures a repeated empty reply. C05's fixture of `c-no-block-end` comes first.
