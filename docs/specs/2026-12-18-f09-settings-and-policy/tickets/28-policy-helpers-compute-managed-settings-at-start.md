---
id: f09-settings-and-policy/28
type: story
title: "Policy helpers compute managed settings at start-up"
status: ready-for-agent
blocked_by: [26]
covers: [R29]
areas: [managed/policy-helpers]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: Policy helpers compute managed settings at start-up

## Outcome

`policyHelper` and `policyHelpers` run an executable that computes managed settings at start-up, honoured only from an administrator's source. Demo path: in the container image, configure a helper in a managed and in a user file and compare which one runs.

## Why

Nothing records a policy helper, and Ryuzi runs none. Spec: f09-settings-and-policy R29. The recording runs in the disposable Docker container of 26 (product-parity/D35).

## Interfaces

Consumes (exists at this ticket's base):
- The container image that 26 builds, with the reference's Linux build of version 2.1.337, Ryuzi's Linux build and the mock Provider (from 26).
- Ryuzi reads `managed-settings.json` and `managed-settings.d` from its own system folder as the highest-priority source (from 26).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Fixtures record the reference's policy helper keys, what the helper receives and returns, and the sources that may name one, by the measuring rules of `AGENTS.md`. They are taken in the container image: the reference's Linux build of version 2.1.337 with `/etc/claude-code` written inside the container, against the mock Provider with a dummy key and no account. Verify: manual: the fixtures exist, and the pull request names the image, the recording steps and the reference build used.
- [ ] AC2 Given a helper named in a managed source, when a Ryuzi print run starts in the container, then it runs and its settings apply. Named in another source, it does not run, as the recording says. Verify: a test at the print seam compares the fixture.
- [ ] AC3 No step of this ticket writes a folder or a registry key of the development machine. Verify: manual: the pull request shows each run inside the container, and a search of the new tests and scripts finds no Windows system folder path and no policy key.
- [ ] AC4 The ledger row of R29 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec, run inside the container image: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: managed/policy-helpers.
Touches shared: none.
Out of scope: The files themselves (26).

## Open questions

None.
