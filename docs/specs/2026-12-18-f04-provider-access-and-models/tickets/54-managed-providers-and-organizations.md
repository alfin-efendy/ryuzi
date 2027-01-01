---
id: f04-provider-access-and-models/54
type: story
title: "Managed settings decide which Providers and organizations may be used"
status: draft
blocked_by: [09]
covers: [R16]
areas: [access/managed-restrictions]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 54: Managed settings decide which Providers and organizations may be used

## Outcome

An administrator's managed settings name the Providers that may be used with `allowedProviders`, and the organizations whose accounts may sign in with `forceLoginOrgUUID`. Ryuzi refuses every other one at start, at sign-in and before the next request. Demo path: place a managed settings file with `"allowedProviders": ["openai"]`, run `ryuzi -p` with an Anthropic Model, and read the refusal.

## Why

Both act from managed settings only, so 09 leaves them out. Spec: f04-provider-access-and-models R16, and ADR 0104, by which the list holds for Ryuzi's own Providers too.

What the key's own description and the source of 2.1.337 fix (`chunk-w5hzhzjk.js`; `chunk-n7917zx3.js`, `Mn`; `chunk-48dbct1s.js`, `gC` and `v_t`):

- The list names `anthropic` (the Anthropic API on its own host), `customEndpoint` (that API at another host, and only the base URL that the `env` block of the same managed source pins), `gateway` and the cloud platforms. Unset allows every Provider, and an empty list none. An entry that it does not know is ignored.
- A Provider that is not listed "is refused at startup, at login, and when it next contacts the API, with a message naming what selected the provider and the entry that would allow it".
- With `forceLoginOrgUUID`, one UUID or a list, a sign-in to another organization is refused and not saved. A saved sign-in of another organization is refused at start, and so is one whose organization cannot be read. An API key is refused too, because it cannot be checked against the organization. An empty value refuses every sign-in.

## Interfaces

Consumes (exists at this ticket's base):
- `the sign-in restriction` (from 09).
- The managed settings file as the highest source, and the container image for its recordings, which f09-settings-and-policy/26 builds. It is a ticket of another spec.
- The check of the recipient before every dispatch (existing, R50).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded in the disposable container of ADR 0078 with the Linux build of 2.1.358, in print mode and with `auth login`: `allowedProviders` without the running API provider, empty, with an unknown entry beside a known one, and with `customEndpoint` while the managed `env` block pins the base URL, pins another one and pins none; the list changed between two Turns of a stream-json Session; `forceLoginOrgUUID` with an API key, with an OAuth token that is not real, as a list and empty; and `forceLoginMethod` in the managed and the user's file at once. Each case holds the text, its stream, the exit status and the requests. Verify: manual: the new fixture tests/fixtures/access/managed-providers-and-organizations.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given `allowedProviders`, when a run starts on a Provider that it does not name, then the run ends as recorded, the message names what selected the Provider and the entry that would allow it, and no request is sent. The entries of Ryuzi's own Providers are their IDs: `openai`, `antigravity`, `opencode-free` and `opencode-go`. Verify: a print-mode test in the container for each Provider.
- [ ] AC3 Given the same list in the shell, then a sign-in to another Provider, a choice of its Model in `/model` and by `/model <id>`, a Combo with a target there and a sub-agent sent there are refused before anything is sent. Given the list changes while a Session runs, then the next request follows the new one. Verify: a test at the terminal seam with two recording endpoints.
- [ ] AC4 Given a base URL of the user's own, then it needs the entry `customEndpoint` and the same URL in the managed `env` block, for Anthropic (`ANTHROPIC_BASE_URL`) as for OpenAI (`OPENAI_BASE_URL`). Verify: a print-mode test in the container compares the cases of AC1, and a second one runs them for OpenAI.
- [ ] AC5 Given `forceLoginOrgUUID` and a loopback sign-in service, when the account belongs to another organization or the service does not tell it, then the sign-in is refused with the reference's text (`chunk-48dbct1s.js`, `v_t`), nothing is saved and the account saved before stays. Given a saved account of another organization or an API key, then the run ends as recorded before any request. Given the right organization, then the sign-in is saved. Verify: a test against the loopback sign-in service. The harness records no sign-in, so the source gives its texts.
- [ ] AC6 Given `forceLoginMethod` in managed settings, then it wins over the user's, its refusals say `managed settings`, and it also limits a credential that is saved or in the environment, as recorded. Verify: a print-mode test in the container compares the fixture.
- [ ] AC7 Given `allowedProviders` or a list in `forceLoginOrgUUID` in a user, project, local or `--settings` file, then it has no effect. Verify: a test for each file.
- [ ] AC8 The ledger row of R16 names the new tests as proof, and its gap says only which Windows location of the managed file is not measured (product-parity/D35) and what a live sign-in cannot prove. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec, run inside the container image of f09-settings-and-policy/26, and the terminal at AS2, 120x40, with the managed file in the folder that ticket gives its tests. The requests are observed at AS3.

## Edge cases to pin

- `opencode` is not an ID of Ryuzi (the Providers are `opencode-free` and `opencode-go`), so an entry with that word names no Provider.
- The entries for the cloud platforms and for `gateway` are accepted and name nothing that Ryuzi has (R17, R21).
- A list that cannot be read refuses the run, as the reference does when its managed settings are invalid.

## Scope

Owns: access/managed-restrictions.
Touches shared: the check of 09 and the recipient check before a dispatch.
Out of scope: how the managed file is found and read (F09), blocked Models and the locked effort level (49), and a client's `claude_authenticate` beyond the check of 09.

## Open questions

- The ticket waits for f09-settings-and-policy/26, a ticket of another spec, which builds the managed source and its container.
