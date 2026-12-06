# Drive P05 through the Anthropic Messages adapter configured from the environment

Accepted 2026-12-06 under owner delegation. Source: D6 in the [wave 1](../../.scratch/full-product/waves/w1.md#decisions) and [wave 2](../../.scratch/full-product/waves/w2.md#decisions) reports. Kind: parity.

[P05](../../.scratch/full-product/issues/20-read-and-emit-a-single-print-result.md) must exercise the production print path with a controlled result and no test-only CLI, before M2 adds login and selection. The comparator reads `ANTHROPIC_API_KEY` and `ANTHROPIC_BASE_URL`. Every print fixture points the base URL at the loopback [mock provider](../../tools/mock-provider/README.md) and records one streamed `POST /v1/messages?beta=true` ([stdin text](../../fixtures/print/stdin-text.json)).

P05 uses the real Anthropic Messages adapter, configured from `ANTHROPIC_API_KEY` and `ANTHROPIC_BASE_URL` in the environment. Both variables are a parity surface. P05 is tested against `tools/mock-provider` at seam S3. There is no test-only CLI option. Login and selection remain M2.

## Consequences

- P05 is checked at S1 (bytes, status and file effects) and at S3 (the request the mock receives).
- No CLI option, hidden flag or build feature exists for tests. The mock stays a dev-only tool ([ADR 0011](0011-tools-clearances-records-and-raw-captures.md)).
- The environment key is never persisted ([ADR 0002](0002-user-bound-credentials.md)).
- Provider login, Model selection, OpenAI and the multi-provider route remain M2 (P06–P12). P08 extends this adapter rather than adding another.
