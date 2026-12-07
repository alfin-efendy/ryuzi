# Send no model request before an explicitly submitted prompt

Accepted 2026-12-06 under owner delegation. Source: D5 in the [wave 1](../../.scratch/full-product/waves/w1.md#decisions) and [wave 2](../../.scratch/full-product/waves/w2.md#decisions) reports. Kind: deliberate difference.

A lone `/` makes the comparator send one session-naming request to the provider (small model, no tools), though no model turn starts ([unknown command](../../fixtures/discovery/unknown-command.json)). Session-naming requests also accompany prompts. C03's alias case sends one per session, and C05's stream case one per prompt. In a populated session, each prompt is preceded by one to `claude-haiku-5-5` ([model picker, populated](../../fixtures/selection/model-picker-populated-120x40.json)). The title request carries the prompt's content, paste expansions included ([composer editing](../../fixtures/terminal/composer-editing-120x40.json)).

No model request of any kind is sent before an explicitly submitted user prompt. Slash-command input, including a lone `/`, never triggers one. After a submitted prompt, a session-title helper request may go only to the Active Model's Provider, using that Provider's configured helper model. Without one, the title is derived locally.

Rationale: the [acceptance spec](../../.scratch/full-product/spec.md) says an unsubmitted prompt is never permission for a helper. The [parity decision](0001-parity-contract.md) forbids a built-in model list and helper requests that open a route the user did not choose.

## Consequences

- A lone `/` still adds the `Commands are in the form /command [args]` row, but sends nothing.
- The title helper obeys the design's history dispatch rule. After a protected selection, it cannot be sent before the first prompt's dispatch.
- Where a Provider has no configured helper model, a fixture's request count differs from Ryuzi's by the title request.
- No helper request goes to a Provider other than the Active Model's.
- Commands whose purpose is a request are outside this decision: `/compact`'s model request and `/context`'s token counting are sent when the user submits the command ([ADR 0026](0026-read-agents-md-where-the-comparator-reads-claude-md.md)).
