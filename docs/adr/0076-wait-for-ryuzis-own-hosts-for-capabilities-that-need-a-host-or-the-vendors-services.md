# 0076. Wait for Ryuzi's own hosts for capabilities that need a host or the vendor's hosted services

- Status: accepted
- Date: 2026-12-18
- Decided by: under owner delegation
- Kind: deliberate difference (agent's call)
- Deviates from reference: yes: capabilities that depend on a host or on the vendor's hosted services wait for Ryuzi's own hosts and are never built against the vendor's services
- Spec: product-parity/D5
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Some capabilities of the reference run in a browser, a desktop app, an editor or on the vendor's servers. A reader would ask why they are missing from the terminal program.

## Decision

Capabilities that depend on a host or on the vendor's hosted services wait for Ryuzi's own hosts: a self-hosted web app, a desktop app, an editor extension and a mobile app. They are not built against the vendor's services (root spec D5 and D19). The terminal program keeps the seams those hosts will need.

## Options not chosen

- Leave them out for good: the hosts are planned, so the seams stay.
- Use the vendor's services: Ryuzi has no standing with them.

## Consequences

- The ledgers mark such rows `not-copied: not applicable` or `deferred`.
- A hosts spec is written in the server and web-app phase.

## Evidence

D5 and D19 of the root spec `product-parity`.
