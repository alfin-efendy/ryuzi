---
id: f04-provider-access-and-models/04
type: story
title: "auth login options and setup-token match the reference"
status: draft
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

`auth login` takes `--email`, `--sso`, `--console` and `--claudeai` as the reference does, and `setup-token` sets up a long-lived token for a subscription account. Demo path: run each form against a mock sign-in service and compare its output with the recording of what the reference does before it reaches the vendor's sign-in service.

## Why

Row R3 is partial: no fixture records `auth login` and its options. Row R5 is unmeasured: Ryuzi lists `setup-token` and refuses it. The harness records no sign-in and opens no window, so the recordings cover only what the reference does before any browser or network step. Since 2.1.345 the reference also answers `login` and `logout` typed as a command by naming `auth login` and `auth logout`, where it started a Session with that word as the prompt before (changelog 2.1.345). Spec: f04-provider-access-and-models R3, R5.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing): `auth login <provider>` with `--account` and `--method`, which Ryuzi's `auth` command already takes (ADR 0061).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's output and exit status for the forms that end before any browser or network step are recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder: `auth login --console --claudeai` (the source refuses it with an error line and exit 1), `auth login --help`, `setup-token --help`, `setup-token` with one extra argument, and `login` and `logout` as the only argument, each at a terminal and with stdout in a pipe. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording, when each of those forms runs in Ryuzi, then stdout, stderr and the exit status equal the recording after the substitution of the product's name and commands (ADR 0003), nothing is saved, no Session starts and no request is sent. Verify: a test per form at the executable seam compares its fixture.
- [ ] AC3 The ledger rows of R3 and R5 name the new tests as proof, and each gap says only what a live sign-in cannot prove (ADR 0014, ADR 0017). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. A live sign-in is checked only until login succeeds and one prompt gets a reply (ADR 0014), and only with the owner's go-ahead.

## Edge cases to pin

- Where `setup-token` prints a token, the token stands on one line whatever the width of the terminal, so that it can be copied whole (changelog 2.1.352).
- `ryuzi -p login` stays a prompt: only the word as a command is answered.

## Scope

Owns: access/command-line-sign-in.
Touches shared: `apps/cli/tests/cli_auth.rs` (new cases).
Out of scope: the vendor's own sign-in endpoints (withdrawn R45) and gateway sign-in (31).

## Open questions

- What each sign-in option does in Ryuzi: `--claudeai`, `--console`, `--email` and `--sso` name the vendor's two sign-in services, and ADR 0014 gives the Anthropic Provider only an API key and Claude subscription sign-in. AC2 does not cover the sign-in forms themselves until this is answered. 09 waits for the same answer (`forceLoginMethod`).
- What `setup-token` does in Ryuzi: the reference prints a long-lived token on the screen, and the spec says a credential never appears on a screen. The criteria for the forms that sign in are restated once both are answered.
