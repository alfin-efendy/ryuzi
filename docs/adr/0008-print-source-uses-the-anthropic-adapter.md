# 0008. Drive the print result work through the Anthropic Messages adapter configured from the environment

- Status: accepted
- Date: 2026-12-06
- Decided by: under owner delegation
- Kind: parity.
- Deviates from reference: no
- Spec: none
- Amends: none
- Amended by: none
- Superseded by: none

## Context

The print result work must exercise the production print path with a controlled result and no test-only CLI, before M2 adds login and selection. The comparator reads `ANTHROPIC_API_KEY` and `ANTHROPIC_BASE_URL`. Every print fixture points the base URL at the loopback [mock provider](../../tools/mock-provider/README.md) and records one streamed `POST /v1/messages?beta=true` ([stdin text](../../tests/fixtures/print/stdin-text.json)).

## Decision

The print result work uses the real Anthropic Messages adapter, configured from `ANTHROPIC_API_KEY` and `ANTHROPIC_BASE_URL` in the environment. Both variables are a parity surface. The print result work is tested against `tools/mock-provider` at seam S3. There is no test-only CLI option. Login and selection remain M2.

## Options not chosen

None recorded.

## Consequences

- The print result work is checked at S1 (bytes, status and file effects) and at S3 (the request the mock receives).
- No CLI option, hidden flag or build feature exists for tests. The mock stays a dev-only tool ([ADR 0011](0011-tools-clearances-records-and-raw-captures.md)).
- The environment key is never persisted ([ADR 0002](0002-user-bound-credentials.md)).
- Provider login, Model selection, OpenAI and the multi-provider route remain M2 (the routing, credentials, reply streaming, live route and account sign-in work). The Anthropic reply work extends this adapter rather than adding another.

## Evidence

Source: D6 in the wave 1 and wave 2 reports.
