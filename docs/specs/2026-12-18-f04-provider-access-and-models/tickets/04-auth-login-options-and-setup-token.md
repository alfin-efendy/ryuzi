---
id: f04-provider-access-and-models/04
type: story
title: "auth login options and setup-token match the reference"
status: ready-for-agent
blocked_by: []
covers: [R3, R5]
areas: [access/command-line-sign-in]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: auth login options and setup-token match the reference

## Outcome

`auth login` takes `--email`, `--sso`, `--console` and `--claudeai` as the reference does, and `setup-token` sets up a long-lived token for a subscription account. Demo path: run each form against the recording sign-in service and compare its output.

## Why

Row R3 is partial: no fixture records `auth login` and its options. Row R5 is unmeasured: Ryuzi lists `setup-token` and refuses it. Spec: f04-provider-access-and-models R3, R5.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `auth login` and each of `--email`, `--sso`, `--console` and `--claudeai` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 The reference's behaviour for `setup-token` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC3 Given the recordings, when each form runs in Ryuzi against the recording sign-in service, then stdout, stderr, the exit status and the saved profile equal the recordings, and the sign-in is Ryuzi's own (ADR 0014). Verify: a test per form at the executable seam compares its fixture.
- [ ] AC4 The ledger rows of R3 and R5 name the new tests as proof, and the gap says only what a live sign-in cannot prove. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. A live sign-in is checked only until login succeeds and one prompt gets a reply (ADR 0014).

## Scope

Owns: access/command-line-sign-in.
Touches shared: `apps/cli/tests/cli_auth.rs` (new cases).
Out of scope: the vendor's own sign-in endpoints (withdrawn R45) and gateway sign-in (31).

## Open questions

None.
