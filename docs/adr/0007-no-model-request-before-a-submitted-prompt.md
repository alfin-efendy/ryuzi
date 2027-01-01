# 0007. Send no model request before an explicitly submitted prompt

- Status: accepted
- Date: 2026-12-06
- Decided by: under owner delegation
- Kind: deliberate difference.
- Deviates from reference: yes: no session-naming or other model request before an explicitly submitted prompt
- Spec: f03/R8; f04/R25; f06/R16
- Amends: none
- Amended by: none
- Superseded by: none

## Context

A lone `/` makes the comparator send one session-naming request to the provider (small model, no tools), though no model turn starts ([unknown command](../../tests/fixtures/discovery/unknown-command.json)). Session-naming requests also accompany prompts. The discovery run's alias case sends one per session, and the streaming run's stream case one per prompt. In a populated session, each prompt is preceded by one to `claude-haiku-5-5` ([model picker, populated](../../tests/fixtures/selection/model-picker-populated-120x40.json)). The title request carries the prompt's content, paste expansions included ([composer editing](../../tests/fixtures/terminal/composer-editing-120x40.json)).

## Decision

No model request of any kind is sent before an explicitly submitted user prompt. Slash-command input, including a lone `/`, never triggers one. After a submitted prompt, a session-title helper request may go only to the Active Model's Provider, using that Provider's configured helper model. Without one, the title is derived locally.

Rationale: the acceptance spec says an unsubmitted prompt is never permission for a helper. The [parity decision](0001-parity-contract.md) forbids a built-in model list and helper requests that open a route the user did not choose.

**Amended 2026-12-23 (the Provider and Model a title request uses: commit 1ad99b44 and f02 ticket 100).**
- **Anthropic** is asked for a title only when a helper model is configured. Without one, the title is derived locally, so the sentence "Without one, the title is derived locally" now holds for Anthropic alone.
- **Any other Provider** is asked with its Active Model (commit 1ad99b44).
- **On a Combo,** the Active Model's Provider is the target that returned the Turn's first reply. The title request goes to that target's Provider, account and Model, never to a target before that reply or to one that refused (f02 ticket 100).
- **The third consequence below** now holds only for Anthropic without a helper model.

The title request still goes only after a submitted prompt and only to the Provider the Turn used.

**Amended 2027-01-01 (the check of `/model <id>`).** The user who submits `/model <id>` asks for that Model, so the comparator's check of the ID is a command whose purpose is a request, as `/compact` is. Ryuzi sends it, under these limits:
- It is one request with an output limit of one token and the text `Hi`. It carries nothing of the conversation.
- It goes only to the Active Model's Provider, and only for an ID of that Provider.
- It is not sent where the Provider's wire takes no limit of one token, or where the Session has no Active Model. The command then works as it does without a check.
- The picker, an alias and a Combo send none.

## Options not chosen

None recorded.

## Consequences

- A lone `/` still adds the `Commands are in the form /command [args]` row, but sends nothing.
- The title helper obeys the design's history dispatch rule. After a protected selection, it cannot be sent before the first prompt's dispatch.
- Where a Provider has no configured helper model, a fixture's request count differs from Ryuzi's by the title request.
- No helper request goes to a Provider other than the Active Model's.
- Commands whose purpose is a request are outside this decision: `/compact`'s model request and `/context`'s token counting are sent when the user submits the command ([ADR 0026](0026-read-agents-md-where-the-comparator-reads-claude-md.md)). The check of `/model <id>` is one of them, under the limits of the amendment of 2027-01-01.

## Evidence

Source: D5 in the wave 1 and wave 2 reports.
