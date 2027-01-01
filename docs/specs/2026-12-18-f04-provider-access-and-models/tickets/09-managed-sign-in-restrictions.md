---
id: f04-provider-access-and-models/09
type: story
title: "Managed settings and variables restrict sign-in"
status: draft
blocked_by: []
covers: [R16]
areas: [access/managed-restrictions]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: Managed settings and variables restrict sign-in

## Outcome

A forced login method, required organizations, the allowed API Providers and the disabled `/login` and `/logout` restrict sign-in as the reference does. Demo path: set `forceLoginMethod` and open `/login`.

## Why

Row R16 is unmeasured: nothing records these restrictions, and Ryuzi accepts `forceLoginMethod`, `forceLoginOrgUUID` and `allowedProviders` as known keys only. The reference reads `forceLoginMethod` and `forceLoginOrgUUID` from the highest settings source that sets them, `allowedProviders` from managed settings only, and `DISABLE_LOGIN_COMMAND` and `DISABLE_LOGOUT_COMMAND` from the environment. Spec: f04-provider-access-and-models R16.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `forceLoginMethod` set to `claudeai` and to `console`, for `DISABLE_LOGIN_COMMAND` and `DISABLE_LOGOUT_COMMAND`, and for `forceLoginOrgUUID` as far as it shows before any sign-in, is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. The recording covers the Login panel, `auth login` and the command list of the shell. A key that the reference reads from its managed settings is recorded in the disposable container of ADR 0078, and the others in the harness of `stock/TASK-HEADER.md`. In the container `allowedProviders` is recorded with a list that leaves the running API provider out: the reference refuses the session "at startup, at login, and when it next contacts the API" (`chunk-w5hzhzjk.js`), and the fixture holds the text, the stream and the exit status of each of the three. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each restriction is set, then the Login panel, `auth login`, the command list and the refusals equal the recordings after the substitution of the product's name and commands (ADR 0003). The names `DISABLE_LOGIN_COMMAND` and `DISABLE_LOGOUT_COMMAND` stay, as generic names (ADR 0004). Verify: a test per restriction at the terminal and executable seams compares its fixture.
- [ ] AC3 Given a mock sign-in service that returns an organization other than `forceLoginOrgUUID`, when the sign-in ends, then it is refused with the reference's refusal (`chunk-vakqknqa.js`, the `refusal` result of the sign-in), and nothing is saved. The harness records no sign-in, so this criterion has no recording. Verify: a test at the executable seam against the mock sign-in service.
- [ ] AC4 The ledger row of R16 names the new tests as proof, and the gap says only what a live sign-in cannot prove. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. `auth login` is observed at AS1.

## Scope

Owns: access/managed-restrictions.
Touches shared: the settings reader (`crates/ryuzi-engine/src/adapters/output/settings.rs`, key reads).
Out of scope: the settings sources and policy (F09), the gateway method of `forceLoginMethod` (`gateway`, R21).

## Open questions

- What `forceLoginMethod` `console` does in Ryuzi: it waits for the answer of the open question on `--console` in 04.
- What `allowedProviders` does to Ryuzi's own Providers (OpenAI, Antigravity, OpenCode Free), which its values do not name, and how the keys that the reference reads from its managed settings (`allowedProviders` and the organization pin `forceLoginOrgUUID`) are read before Ryuzi has a managed source (F09 builds it, and it is a ticket of another spec).
