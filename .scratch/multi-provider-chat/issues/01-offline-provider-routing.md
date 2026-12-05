# Prove provider routing and consent offline

ID: P06

Status: ready-for-agent

Milestone: M2

Families: F04, F05

Seams: S1, S2, S3

Requires gates: D0, M1

Predecessors: none

Clearance: pending

Integrated: pending

Blocked by: D0, M0 (F04–F05 contracts), M1

Contract tracks: [C04](../../full-product/issues/04-characterize-provider-access-and-selection.md) and [C05](../../full-product/issues/05-characterize-turn-streaming-and-interruption.md). Use the [delivery map](../../../plans/README.md) to check the prerequisites. D0 is approved; the F04–F05 contracts and M1 are still open. This ticket is specified, not cleared to start. Exercise the [multi-provider acceptance scenario](../spec.md) by recording requests at each Provider, not just reading UI labels.

## Implementation scope

Extend M1's `ryuzi` binary, command registry and Ratatui shell; do not create a parallel test-only CLI. Keep Session and model-selection rules in the domain and dispatch checks in the application use cases shared by all input adapters. Inject two deterministic Provider adapters and an in-memory credential store for tests. Fixtures must not appear as live Providers or require real keys.

## Acceptance checks

- Drive `/login`, `/model`, consent, and prompt submission through the same application path used by the terminal. The scenario's chat destinations, in order, are Anthropic, Anthropic, OpenAI.
- Assert both branches of the confirmation: while pending or after cancellation the previous selection (including none) is unchanged; after acceptance the new Model is active. None of these actions sends chat content. Inspect the next request to verify its recipient and Conversation History.
- Cover an empty Session with and without an available Default Model, an empty-history Provider switch, and a same-Provider change. With existing history, remove the active credential or Model, then log in to a second Provider with a default: no auto-selection or content transfer. Cancelling a subsequent selection leaves the Active Model unset.
- Give both catalogs the synthetic ID `org/model`. A bare `--model org/model` must fail without changing the selection or sending a request. The qualified form `--model provider-b::org/model` selects one Provider and transmits only `org/model` on authorized submission. Include a model ID containing `::` to catch splitting the suffix twice. A headless choice without required consent must fail without sending history.
- After confirming a transfer, inject manual/automatic compaction, suggestion, fallback and delegated dispatch intents before the next prompt: both adapters record zero Session payloads. A same-Provider model change cannot release the wait. The first permitted transfer is the explicitly submitted prompt to the selected Provider; even afterward a helper targeting the other Provider is denied. Use synthetic intents, not a live task or compaction engine.
- Release one stream chunk at a time. Use a Ratatui test backend to verify the first chunk is visible before the final chunk arrives and the completed stream yields one reply.
- With dependencies cached, `cargo test --offline` must pass without provider credentials. Real HTTP requests, Windows credential persistence, and live parity checks are separate work.
