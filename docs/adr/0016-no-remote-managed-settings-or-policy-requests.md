# 0016. Never request remote managed settings or policy limits

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation
- Kind: deliberate difference.
- Deviates from reference: yes: Ryuzi never requests remote managed settings or policy limits
- Spec: f09/R31; f15/R9
- Amends: none
- Amended by: 0078
- Superseded by: none

## Context

With an environment key and no custom base URL, the comparator's `auth status`, `auth status --text` and `auth logout` each send `GET /api/claude_code/settings` and `GET /api/claude_code/policy_limits` to `api.anthropic.com`, with the key in `x-api-key`, even with nonessential traffic disabled ([`CONNECT` purpose](../../tests/fixtures/access/auth-status-connect-purpose.json), evidence `549f9f72-77f9-4dbb-8e96-73bda4656476`). With a custom `ANTHROPIC_BASE_URL`, the interactive `/status` reports the rows "Managed settings (remote)" and "Organization policy" as not fetched. A verifier saw the plugin CLI commands send the same pair without a custom base URL (wave 3 report, finding 6). By static reading, the settings URL is a configured gateway's `/managed/settings`, or else `/api/claude_code/settings` under the base API URL. Separately, the comparator reads file-based managed settings from `managed-settings.json` and a `managed-settings.d` directory in system locations (static reading).

## Decision

- Ryuzi never requests `/api/claude_code/settings`, `/api/claude_code/policy_limits` or `/managed/settings` from any Provider or gateway, with or without a key.
- File-based managed settings stay in F09's scope, at Ryuzi's own locations ([ADR 0004](0004-own-profile-and-environment-namespace.md)).
- Until a disposable machine exists that may receive machine-wide files and policy keys, F09's managed-settings entries may rest on static reading plus the user, project and local precedence fixtures ([model precedence](../../tests/fixtures/settings/model-precedence-print.json), [setting sources](../../tests/fixtures/settings/setting-sources-print.json)).

Rationale: a Provider Credential proves access to a Provider for conversations. The comparator also uses it to fetch its vendor's organization settings and policy outside any conversation, and even for a command that only reports status. These endpoints belong to the comparator vendor's hosted organization service. [ADR 0003](0003-substitute-identity-in-root-help.md) already treats the comparator's hosted services (`--cloud`, `--environment`) as an accepted difference under F14, and the [design](../specs/2026-12-17-product-parity/spec.md#compatibility-and-release-gates) does not simulate organization-specific features.

## Options not chosen

None recorded.

## Consequences

- `auth status`, `auth logout` and the plugin commands make no settings or policy request. A comparison expects none of the requests that the `CONNECT` purpose fixture records.
- What Ryuzi shows where the comparator's `/status` has the two remote rows is fixed with the entry that delivers `/status`.
- The provider credentials work and the F09 managed-settings entries follow this decision. The register records remote managed settings and policy limits as a deliberate difference, not as a blocked F14 surface.

## Evidence

Source: D14 in the wave 3 report.
