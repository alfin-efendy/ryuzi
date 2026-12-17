# 0002. Bind saved provider credentials to the Windows user

- Status: accepted
- Date: 2026-12-06 (date of the first commit)
- Decided by: not recorded
- Kind: deliberate difference (agent's call)
- Deviates from reference: yes: saved credentials are bound to the Windows user and never fall back to plaintext
- Spec: none
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Ryuzi needs to remember provider credentials across restarts without storing portable plaintext secrets.

## Decision

The Windows adapter for `CredentialStore` uses current-user DPAPI; if protection fails, the save fails rather than falling back to plaintext. Credentials supplied through environment variables are not copied to persistent storage.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

None recorded.
