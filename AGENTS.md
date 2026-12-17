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

`AGENTS.md` is the only instruction file for agents.

### Domain documentation

Before changing behavior, read the [project glossary](GLOSSARY.md) and the relevant [architecture decisions](docs/adr/). Use the glossary's terms in code, tests, and specs. If a proposed change conflicts with a decision, identify the conflict before implementing it.

### Specs, ledgers and tickets

The state of the rewrite lives in `docs/specs/`, one folder per spec: `docs/specs/<YYYY-MM-DD>-<spec_id>/`. The root spec `product-parity` holds the rules every family follows. Each family spec holds its requirements in `spec.md`, their state and proof in `ledger.md`, and its tickets in `tickets/`. `docs/specs/2026-12-17-product-parity/index.md` is the generated overview.

- Use the `meditap-dev` skills: `brainstorming` for a spec, `to-ticket` for tickets, `implementation` for approved tickets, `fixing` for something broken, and `using-sdlc` when it is unclear which one fits.
- `make docs-check` checks ledgers, surface lists, paths, ADRs, old ids and `index.md`. Run it before a change lands.
- Ledger update rule: a change that lands a behavior updates the state and proof of its rows in `ledger.md`, runs `make docs-index` and commits the new `index.md`.
- Decisions are recorded in `docs/adr/`, in the form of the existing records.
