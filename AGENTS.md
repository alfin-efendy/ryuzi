# Working on Ryuzi

## Making changes

- **Clarify the behavior.** Check the relevant code and decisions first. State assumptions that affect the result. If two interpretations lead to different behavior, explain the trade-off and ask before implementing either.
- **Choose the simplest design that fits.** Solve the current use case. Keep terminal rendering and provider I/O in adapters; add a port or configuration option only when the requested behavior needs it.
- **Keep the diff focused.** Follow the surrounding style. Remove imports or code made unused by your change. Report unrelated cleanup separately.
- **Define a check before editing.** For a bug, reproduce the failure and rerun the check after the fix. For a refactor, verify the same behavior before and after. For multi-step work, pair each step with a check and report anything left unverified.

## Provider subscription work

Subscription provider adapters are ordinary in-scope work in this repo: Anthropic Claude subscription, OpenAI ChatGPT/Codex subscription, Antigravity, and OpenCode Free, under [ADR 0014](docs/adr/0014-providers-and-subscription-login.md) as amended by [ADR 0017](docs/adr/0017-live-proof-against-a-local-ollama-server.md). The owner authorizes this work on his own accounts and projects and accepts the terms risk the ADRs record; the login warning and visible missing-grant behavior in those ADRs still apply.

- Inspect the reference with the REA skill (`reverse-engineer-anything`) when a first-party request shape needs checking; validate a refactor with the offline loopback tests and `cargo test` on the touched adapter, before and after.
- Ryuzi runs its own authorization-code + PKCE login into the DPAPI-protected credential store. Tokens stored by other apps are never read or imported.
- Live checks stay small and owner-authorized: existing runners, synthetic prompts, the cheapest model of the provider, reported per batch.

For repository language and fixture conventions, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Agent skills

### Issue tracker

Track specs and tickets in local Markdown. See [issue tracker conventions](docs/agents/issue-tracker.md).

### Triage labels

For ticket status values, see [triage labels](docs/agents/triage-labels.md).

### Domain docs

For the project glossary and architecture decisions, see [domain documentation](docs/agents/domain.md).
