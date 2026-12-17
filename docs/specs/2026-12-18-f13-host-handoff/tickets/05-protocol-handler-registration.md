---
id: f13-host-handoff/05
type: story
title: "Start registers the deep link handler with the operating system"
status: ready-for-agent
blocked_by: []
covers: [R5]
areas: [deep-link/registration]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: Start registers the deep link handler with the operating system

## Outcome

At the start of an interactive Session on Windows, Ryuzi registers its own deep link protocol handler unless it is registered already, retries a failed registration only after a wait, and registers nothing when `disableDeepLinkRegistration` is `disable`. Demo path: start Ryuzi in a disposable user profile and read the registry, then start it again with the setting.

## Why

Nothing records the protocol registration on Windows or its retry marker, and Ryuzi registers no handler. Spec: f13-host-handoff R5.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's registration at start, its retry marker after a failure for lack of permission or space and its behaviour with `disableDeepLinkRegistration` set are recorded as fixtures in a disposable user profile, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a disposable user profile with no handler, when an interactive Session starts, then the handler is registered under Ryuzi's own scheme, never the reference's (ADR 0001). Verify: a test at AS6 reads the registry of the disposable profile.
- [ ] AC3 Given `disableDeepLinkRegistration` set to `disable`, when Ryuzi starts, then no protocol handler is registered. Verify: a test at AS6.
- [ ] AC4 Given a registration that failed for lack of permission or space, when Ryuzi starts again before the wait is over, then it does not retry, and a marker file records the failure. Verify: a test at AS6 reads the marker and the registry.
- [ ] AC5 Given a failed registration whose wait is over, when Ryuzi starts again, then it retries the registration once. Verify: a test at AS6 with the marker's time moved past the wait reads the registry.
- [ ] AC6 Given a handler registered already, when an interactive Session starts, then the registration is left as it is and not written again. Verify: a test at AS6 reads the registry before and after.
- [ ] AC7 The ledger row of R5 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The registration at AS6 of the root spec, in a disposable user profile, observed through the registry and the marker file. The name of Ryuzi's own scheme is the builder's, under its identity (product-parity/D1).

## Scope

Owns: deep-link/registration.
Touches shared: the settings schema (one key, `disableDeepLinkRegistration`).
Out of scope: launching from a link (06) and the options of a launched Session (07).

## Open questions

None.
