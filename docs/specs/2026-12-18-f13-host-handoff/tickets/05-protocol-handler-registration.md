---
id: f13-host-handoff/05
type: story
title: "Start registers the deep link handler with the operating system"
status: draft
blocked_by: [06]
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
- `--handle-uri <uri>` on the command line, the command the registration points at (from 06)
- `DEEP_LINK_SCHEME`, the text of Ryuzi's own link scheme (from 06)
- The settings files and the effective settings of the profile (existing).

Produces (exact, because no ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's registration is written down as a fixture from its source, as a static reading of chunk-e0vrc82c.js (functions `L`, `x`, `S` and `lMl`), because the harness cannot run the reference against the registry of a disposable user (it would write the owner's `HKEY_CURRENT_USER`; the same limit as product-parity/D35 and ADR 0078 give for registry keys). The fixture holds: the key `HKEY_CURRENT_USER\Software\Classes\<scheme>` with a default value `URL:<handler name>`, a `URL Protocol` value that is empty, and `shell\open\command` with the default value `"<executable>" --handle-uri "%1"`, all written with `reg add ... /f`; the check `reg query <command key> /ve`, which succeeds and holds the command text; the marker `.deep-link-register-failed` in the profile folder; and the wait of 86,400,000 ms (24 hours). Verify: manual: the fixture exists, and the pull request names the reading and the reference build used.
- [ ] AC2 Given a user with no handler for `DEEP_LINK_SCHEME`, when an interactive Session starts, then the three keys of AC1 are written under Ryuzi's own scheme (never `claude-cli`, ADR 0001), with Ryuzi's own handler name and the path of Ryuzi's executable in the command. Verify: a test at AS6 reads the registry of the disposable user.
- [ ] AC3 Given `disableDeepLinkRegistration` set to `disable` in the effective settings, when Ryuzi starts, then the registry is neither queried nor written. Verify: a test at AS6 reads the registry of the disposable user.
- [ ] AC4 Given a registration that failed because starting `reg` was refused for lack of permission or space, when Ryuzi starts again within 24 hours of the marker's last modification, then it does not retry, and the empty marker file `.deep-link-register-failed` in Ryuzi's profile folder (ADR 0004) records the failure. Verify: a test at AS6 reads the marker and the registry.
- [ ] AC5 Given a marker older than 24 hours, when Ryuzi starts, then it retries the registration once, and a successful registration deletes the marker. Verify: a test at AS6 with the marker's modification time moved back by 24 hours reads the registry and the marker.
- [ ] AC6 Given a handler registered already with the path of the running executable, when an interactive Session starts, then the registry is queried and not written. Given a handler registered with another path, then it is written again. Verify: a test at AS6 reads the registry before and after.
- [ ] AC7 Given a registration that failed with a non-zero exit status of `reg`, when Ryuzi starts again, then it retries at once, and no marker is written, because the reference writes the marker only for the permission and space errors. Verify: a test at AS6.
- [ ] AC8 The ledger row of R5 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The registration at AS6 of the root spec, in a disposable user profile, observed through the registry and the marker file. The name of Ryuzi's own scheme is the one 06 chose (`DEEP_LINK_SCHEME`).

## Scope

Owns: deep-link/registration.
Touches shared: the settings schema (one key, `disableDeepLinkRegistration`).
Out of scope: launching from a link (06), the options of a launched Session (07), and the registration on macOS and Linux (further platforms phase, product-parity/D16).

## Open questions

- AS6 asks for a disposable user profile, and none exists: product-parity/D35 and ADR 0078 say a disposable Windows machine does not exist yet, and a run of Ryuzi that writes `HKEY_CURRENT_USER` would write the owner's registry. How the registration is observed is waiting for the answer, and this story stays draft until then.
