# 0006. Do not apply untrusted print-mode settings that change a request's destination or credentials

- Status: accepted
- Date: 2026-12-06
- Decided by: under owner delegation
- Kind: deliberate difference.
- Deviates from reference: yes: untrusted print-mode settings that change a request's destination or credentials are not applied
- Spec: f09/R37
- Amends: none
- Amended by: 0052
- Superseded by: none

## Context

In a workspace that was never trusted, the comparator's print mode applies the project's `model` and `env` and ignores only its `permissions.allow`, with a one-line stderr notice. Interactive mode sends nothing before the trust decision ([project values before trust](../../tests/fixtures/settings/untrusted-project-values.json)). The measured project set a same-Provider model and `ANTHROPIC_CUSTOM_HEADERS`.

## Decision

In print mode, untrusted project or local settings that would change a request's destination or credentials are not applied. That covers `env` keys for base URLs, API keys, auth tokens and proxies, credential helpers, and a model on a different Provider. A one-line stderr notice names the ignored keys. Every other value, including a same-Provider model, matches the comparator.

Rationale: the [parity decision](0001-parity-contract.md) requires consent before history goes to a new destination, and the [design](../specs/2026-12-17-product-parity/spec.md#data-recovery-and-trust) says a workspace preference cannot grant itself broader access. A cloned repository could otherwise send the user's prompt and credentials to a server of its choosing in a run that never asked for trust.

## Options not chosen

None recorded.

## Consequences

- The measured case stays a parity contract: the same-Provider model and `ANTHROPIC_CUSTOM_HEADERS` apply, and the allow-rule notice appears as measured. `ANTHROPIC_CUSTOM_HEADERS` can carry an authorization header; this decision does not withhold it.
- Examples of withheld keys: `ANTHROPIC_BASE_URL`, `OPENAI_BASE_URL`, `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN` and `HTTPS_PROXY` in `env`, and `apiKeyHelper`.
- Interactive mode is unchanged: nothing is sent before the trust decision, and an accepted workspace applies all its values.
- Untrusted local settings in print mode were not measured; the fixture covers the project file only.
- The notice wording is Ryuzi's own and is fixed by the entry that implements it.
- Owner edit, 2026-12-12, by the owner in person: [ADR 0052](0052-do-not-run-untrusted-hooks-or-project-servers-in-print-mode.md) (D54) applies this decision's rationale to what an untrusted workspace's own files would run. In print mode its project and local hooks do not run and its `.mcp.json` servers do not start, each with a stderr notice. Without that, a hook or server could read the credentials this decision keeps from an untrusted destination.

## Evidence

Source: D4 in the wave 1 and wave 2 reports.
