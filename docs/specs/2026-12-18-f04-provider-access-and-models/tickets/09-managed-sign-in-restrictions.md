---
id: f04-provider-access-and-models/09
type: story
title: "Settings and variables restrict sign-in"
status: ready-for-agent
blocked_by: [04]
covers: [R16]
areas: [access/sign-in-restrictions]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: Settings and variables restrict sign-in

## Outcome

`forceLoginMethod`, `forceLoginOrgUUID`, `DISABLE_LOGIN_COMMAND` and `DISABLE_LOGOUT_COMMAND` restrict sign-in to Anthropic from the settings files and the environment that Ryuzi reads today. Demo path: set `"forceLoginMethod": "console"` in the user's settings, run `ryuzi setup-token`, and read the refusal.

## Why

Row R16 is unmeasured: nothing records these restrictions, and Ryuzi accepts the keys as known keys only and reads neither variable. What only managed settings can do is 54. Spec: f04-provider-access-and-models R16. ADR 0104 decides what a forced sign-in to the Anthropic Console means in Ryuzi.

What the source of 2.1.337 shows (`chunk-48dbct1s.js`, `VE`, `qO` and `FAi`; `chunk-qs179zhm.js`; `chunk-apeq4vjx.js`):

- `forceLoginMethod` is read from the merged settings, so a user's own file counts. With `claudeai` or `console` the Login panel asks for no method, and with `claudeai` it says `Login method pre-selected: Claude subscription (claude.ai account)`. A sign-in of the other method is refused, for example with `forceLoginMethod is 'claudeai' in settings; log in with a Claude.ai subscription account instead.` `gateway` names the sign-in of R21, which is deferred.
- `setup-token` under `console` writes the refusal and then `setup-token creates a long-lived Claude.ai subscription token, which this policy does not permit.` It ends with exit status 1, before any browser.
- One UUID in `forceLoginOrgUUID` goes into the sign-in address as `orgUUID`. That a sign-in to another organization is refused holds for managed settings only.
- The two variables turn off the slash commands, and not `auth login` and `auth logout`.

## Interfaces

Consumes (exists at this ticket's base):
- `the Console line` (from 04)
- The commands `auth login` and `setup-token` and the sign-in address of a Claude subscription (existing once 04 is done).
- The settings reader with its sources and their order, and the notice for the values of an untrusted Workspace (existing, ADR 0006).
- The Login panel and its methods for each Provider (existing, R46).
Produces (exact, because 54 builds on it):
- `the sign-in restriction`: one check that takes a Provider and a method and answers that the sign-in may start, or gives the refusal with the name of the source that set it.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, each case ending before a browser would open: `setup-token` with `forceLoginMethod` `console` in the user, the project, the local and the `--settings` source and in two of them at once, and with `claudeai` in one and `console` in another; `/login` and `/logout` in the command list and typed in full at 120x40, with `DISABLE_LOGIN_COMMAND` and `DISABLE_LOGOUT_COMMAND` unset, `1` and `0`; and a prompt without a credential while `/login` is off. A case that would open a browser is not run, and the fixture names it. Verify: manual: the new fixture tests/fixtures/access/sign-in-restrictions.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given `forceLoginMethod` `claudeai`, when a sign-in to Anthropic starts in the panel, then it shows the line named above, offers no other method and goes straight to the subscription sign-in. Given `auth login anthropic --method api_key`, then the refusal named above stands on stderr, nothing is saved and the exit status is 1. Verify: a test at the terminal seam with the loopback sign-in service, and one at the executable seam.
- [ ] AC3 Given `forceLoginMethod` `console`, then a subscription sign-in is refused with the Console line, in the panel and in `auth login`, and an API key is accepted, because it is what the setting asks for (ADR 0104). `setup-token` ends as recorded, with the Console line in place of the sentence that asks for a Console account. Verify: a test at the terminal seam and one for each command at the executable seam.
- [ ] AC4 Given the key in each source, then it counts where the recording shows it, and a value of an untrusted Workspace's project or local file is withheld with the notice of ADR 0006. `gateway` and a value that the key does not have restrict nothing. Verify: a test at the executable seam for each source with `setup-token`.
- [ ] AC5 Given `DISABLE_LOGIN_COMMAND` or `DISABLE_LOGOUT_COMMAND`, then the command list, the typed command and the refused prompt equal the recording, and `auth login` and `auth logout` still work. `/connect` opens the same panel as `/login` (ADR 0061), so the first variable turns both off. Both names stay, as generic names (ADR 0004). Verify: a test at the terminal seam compares the fixture, and one at the executable seam.
- [ ] AC6 Given one UUID in `forceLoginOrgUUID`, then the address of a subscription sign-in to Anthropic holds it as `orgUUID`. Given a list, then it holds none. Verify: a test at the executable seam reads the printed address.
- [ ] AC7 Given either setting, then the sign-in to another Provider, its accounts and its requests are unchanged. Verify: the tests of AC2 and AC3 sign in to OpenAI with a key beside them.
- [ ] AC8 The ledger row of R16 names the new tests as proof, and its gap names what managed settings decide (54) and what a live sign-in cannot prove. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. `auth login` and `setup-token` are observed at AS1.

## Edge cases to pin

- A saved account of the other method goes on working: these sources limit the sign-in and not the use of a credential. Managed settings limit both (54).
- Ryuzi reads `--settings` as a source once f09-settings-and-policy/03 has landed. Its cases are recorded here and compared from then on. Until then the gap of R16 names them.
- A client's `claude_authenticate` (f11-peer-and-control-protocols/43) follows the same restriction. Whichever ticket lands second holds the test.

## Scope

Owns: access/sign-in-restrictions.
Touches shared: the settings reader (`crates/ryuzi-engine/src/adapters/output/settings.rs`, key reads) and the Login panel's list of methods.
Out of scope: `allowedProviders`, the refusal of another organization and every managed source (54), the settings sources and policy (F09), and the gateway method (R21).

## Open questions

None.
