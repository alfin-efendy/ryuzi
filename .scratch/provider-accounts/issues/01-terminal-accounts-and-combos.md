# Terminal accounts and Combos

Status: ready-for-agent
Milestone: Provider accounts
Blocked by: Live quota snapshots and credit redemption require a supported provider operation.
Integrated: pending

## Acceptance

- Select, order and remove saved credentials without moving an existing Combo to an unintended recipient.
- Exercise all six strategies with synthetic quota and clock data. Prompt before transferring history between accounts.
- Check the packaged binary and pseudo-console, including cancellation, model tests and output redaction.

## Comments

The [spec](../spec.md) extends P06–P12. Work is on `feat/provider-accounts`. [Verification](../verification.md) distinguishes the tested paths and remaining gates. This ticket does not clear or integrate any full-product ticket.

- 2026-12-17, built ([ADR 0062](../../../docs/adr/0062-pass-over-a-refused-account-and-remember-a-confirmed-limit-in-a-combo.md), amended this date): a Combo in `settings.json` may carry `"continueTurn": true`, set by the Combo editor's row "Continue Turn" in its Advanced step or by `ryuzi combo set NAME STRATEGY --continue-turn TARGET...`; absent or `false` changes nothing, and the member is left out when off. With it, a tool follow-up, a request made after an answer earlier in the same Turn, that fails before any content with a 429 or 5xx after its retries or a proven refusal of the account goes on to the next target of the Turn's attempt order, another account or Provider included; not after content, on an interruption, a service restriction, a generic 403, missing configuration. The setting is the user's standing consent for that change-over, in the shell and in print mode; the Turn's first request keeps its rule (asks in the shell, refused headless). Only a target that answered becomes the recipient. The line "Continuing on PROVIDER account LABEL: REASON" goes to the transcript or, in print mode, to stderr and into no stream-json record; it and the refusal line are masked with every key the Session knows. Reasoning goes only to its origin. Open: after a change-over that left no remembered limit, the next Turn starts on the Combo's first target again and asks, or is refused headless (whether the setting covers the first request is the owner's decision); a Claude target taking over a tool round gets it without a reasoning block, which a Model with reasoning on may refuse (not tried live); a failure after content still ends the Turn; a sub-agent's rounds never move the Turn. Evidence: the tests named in the ADR; no Provider was asked live.
