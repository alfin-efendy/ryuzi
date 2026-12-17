# 0021. Make no start-up reachability check

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation
- Kind: deliberate difference.
- Deviates from reference: yes: Ryuzi makes no start-up reachability check
- Spec: none
- Amends: none
- Amended by: none
- Superseded by: none

## Context

On a fresh profile, the comparator checks two of its vendor's hosts, `api.anthropic.com` and `platform.claude.com`, before it draws the theme picker (ticket 02). When both checks fail, it exits 1 before any input ([first run, 120x40](../../tests/fixtures/terminal/first-run-120x40.json) `negativePaths`, evidence `2217b26e-49f6-4fdf-8660-c9250c4b0589`; it exited 464 and 475 ms after start in the two wave 3 runs). The rows it prints say "Unable to connect to Anthropic services" and "Failed to connect to api.anthropic.com: ECONNREFUSED". They also advise checking the proxy and the internet connection, and say that the product might not be available in the user's country. In the terminal input run's wave 4 runs only the onboarding launches reached the proxy, and relaunches opened no proxy connection. No ADR gave Ryuzi's counterpart, and the trust dialog work's onboarding entries need one.

## Decision

- Ryuzi makes no start-up reachability request to any host, on a fresh profile or otherwise. This follows [ADR 0007](0007-no-model-request-before-a-submitted-prompt.md), which allows no model request before a submitted prompt, and [ADR 0016](0016-no-remote-managed-settings-or-policy-requests.md), which allows no remote settings or policy request.
- A connection failure surfaces at the first request to the selected Provider. Its message names that Provider and its base URL.
- A login flow checks its own endpoints only when the user runs that login.
- The trust dialog work's onboarding entries leave out the comparator's "Unable to connect to Anthropic services" path, and the [compatibility register](../specs/2026-12-18-f04-provider-access-and-models/research/register.md) records the difference.

Rationale: Ryuzi serves several Providers, and a check of one vendor's hosts says nothing about the Provider the user will select. A start-up request would also reach the network before the user chose any destination. Reporting the failure at the request that failed names the Provider that is actually unreachable.

## Options not chosen

None recorded.

## Consequences

- Offline, a fresh profile proceeds to Ryuzi's onboarding as it would online. The comparator's exit-1 path before the theme picker has no Ryuzi counterpart. Its rows and timing are not compared.
- The comparator's later `downloads.claude.ai` connection on a first launch has no counterpart either. It is not a reachability check, and no ADR asks Ryuzi to fetch from a vendor's host.
- The comparator's connection-error rows ([print](../../tests/fixtures/print/connection-error-before-response.json), [interactive](../../tests/fixtures/terminal/connection-error-120x40.json)) do not name a Provider or a base URL. Their retry behavior stays parity ([ADR 0009](0009-retry-only-before-response-content.md)). The final message adds the Provider's name and base URL, and the clearance that delivers those entries fixes the wording.
- The print result work prints `ryuzi: cannot reach the Provider: {error}` today. Its connection-error entry is not cleared, and the cycle that clears it follows this decision.

## Evidence

Source: D19 in the wave 4 report.
