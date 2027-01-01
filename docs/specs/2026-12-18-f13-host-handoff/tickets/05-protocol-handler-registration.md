---
id: f13-host-handoff/05
type: story
title: "Start registers the deep link handler with the operating system"
status: ready-for-agent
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

At the start of an interactive Session on Windows, Ryuzi registers its own deep link protocol handler unless it is registered already, retries a failed registration only after a wait, and registers nothing when `disableDeepLinkRegistration` is `disable`. Demo path: start Ryuzi with the stand-in for `reg` and read the commands it got, then start it again with the setting.

## Why

Nothing records the protocol registration on Windows or its retry marker, and Ryuzi registers no handler. Spec: f13-host-handoff R5.

The registration writes `HKEY_CURRENT_USER`, and a test may never write the registry of the machine it runs on. `reg.exe` is in the Windows system folder, which Windows searches before `PATH`, so a stand-in on `PATH` would not be reached. So the program is named by a variable that only a build with the feature `testing` reads, as `RYUZI_TEST_KEYCHAIN` does for the Keychain. The real registry is written only on a GitHub-hosted Windows runner, which is a new machine for each job.

## Interfaces

Consumes (exists at this ticket's base):
- `--handle-uri <uri>` on the command line, the command the registration points at (from 06)
- `DEEP_LINK_SCHEME`, the text of Ryuzi's own link scheme (from 06)
- The settings files and the effective settings of the profile (existing).

Produces (exact, because no ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's registration is written down as a fixture from its source, as a static reading of chunk-e0vrc82c.js (functions `L`, `x`, `S` and `lMl`), because the harness cannot run the reference without writing the owner's `HKEY_CURRENT_USER` (the same limit as product-parity/D35 and ADR 0078 give for registry keys), and the reference may not run on a hosted runner. The fixture holds: the key `HKEY_CURRENT_USER\Software\Classes\<scheme>` with a default value `URL:<handler name>`, a `URL Protocol` value that is empty, and `shell\open\command` with the default value `"<executable>" --handle-uri "%1"`, all written with `reg add ... /f`; the check `reg query <command key> /ve`, which succeeds and holds the command text; the marker `.deep-link-register-failed` in the profile folder; and the wait of 86,400,000 ms (24 hours). Verify: manual: the fixture exists, and the pull request names the reading and the reference build used.
- [ ] AC2 Given a user with no handler for `DEEP_LINK_SCHEME`, when an interactive Session starts, then the three keys of AC1 are written under Ryuzi's own scheme (never `claude-cli`, ADR 0001), with Ryuzi's own handler name and the path of Ryuzi's executable in the command. Verify: a test at AS1 reads the log of the stand-in, and a test at AS6 reads the registry of the runner.
- [ ] AC3 Given `disableDeepLinkRegistration` set to `disable` in the effective settings, when Ryuzi starts, then the registry is neither queried nor written. Verify: a test at AS1 finds the log of the stand-in empty.
- [ ] AC4 Given a registration that failed because starting `reg` was refused for lack of permission or space, when Ryuzi starts again within 24 hours of the marker's last modification, then it does not retry, and the empty marker file `.deep-link-register-failed` in Ryuzi's profile folder (ADR 0004) records the failure. Verify: a test at AS1 with a stand-in that may not be started reads the marker and the log.
- [ ] AC5 Given a marker older than 24 hours, when Ryuzi starts, then it retries the registration once, and a successful registration deletes the marker. Verify: a test at AS1 with the marker's modification time moved back by 24 hours reads the log and the marker.
- [ ] AC6 Given a handler registered already with the path of the running executable, when an interactive Session starts, then the registry is queried and not written. Given a handler registered with another path, then it is written again. Verify: a test at AS1 reads the log, and a test at AS6 reads the registry before and after.
- [ ] AC7 Given a registration that failed with a non-zero exit status of `reg`, when Ryuzi starts again, then it retries at once, and no marker is written, because the reference writes the marker only for the permission and space errors. Verify: a test at AS1 with a stand-in that ends with status 1.
- [ ] AC8 Given any test of the default lane that starts the shell, then Ryuzi starts the stand-in and never `reg.exe`: the shared environment of the shell tests always sets the variable, and a build without the feature `testing` does not read it. Verify: a unit test of that environment, and a search of the release build's strings for the variable finds nothing.
- [ ] AC9 Given the job `windows-suite` of `.github/workflows/ci.yml`, then a step of its own runs the AS6 tests, which are `#[ignore]` in every other run and refuse to start unless `GITHUB_ACTIONS` is `true`. Verify: the log of that step in a run started by hand (`workflow_dispatch`, `systems: windows`), linked in the pull request.
- [ ] AC10 The ledger row of R5 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec with the stand-in for `reg`, observed through its log and the marker file, and AS6 on the hosted Windows runner, observed through its registry. The job `windows-suite` exists and had not run on `main` by 2027-01-01 (`docs/specs/2026-12-31-ci-security-pipeline/research/first-runs.md`), so AS6 there is planned and not yet shown to work. The start of an interactive Session on the runner goes through the pseudo-console of `tools/conpty-capture`. When the runner cannot do it, the ledger row stays `partial` with that as its gap. The name of Ryuzi's own scheme is the one 06 chose (`DEEP_LINK_SCHEME`).

## Scope

Owns: deep-link/registration.
Touches shared: the settings schema (one key, `disableDeepLinkRegistration`), the shared environment of the shell tests (one variable) and `.github/workflows/ci.yml` (one step).
Out of scope: launching from a link (06), the options of a launched Session (07), and the registration on macOS and Linux (further platforms phase, product-parity/D16).

## Open questions

None.
