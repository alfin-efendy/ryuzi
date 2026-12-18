---
id: f11-peer-and-control-protocols/39
type: story
title: "The client reads and writes settings over the control protocol"
status: ready-for-agent
blocked_by: [02]
covers: [R48]
areas: [control/settings]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 39: The client reads and writes settings over the control protocol

## Outcome

The client reads the effective and per-source settings (`get_settings`), applies flag settings (`apply_flag_settings`), and writes the local or user settings file (`update_settings`) over the control protocol. Demo path: write `get_settings`, then `apply_flag_settings`, then `get_settings` again, and read the replies.

## Why

Nothing records the settings requests, and Ryuzi has no settings source above the local file. Spec: f11-peer-and-control-protocols R48.

## Interfaces

Consumes (exists at this ticket's base):
- The reader of `control_request` lines and the single writer of `control_response`, one reply per request and correlated by `request_id` (from 02).
- The user, project and local settings files, their merge and the writer of settings files (existing). The files are `.ryuzi/settings.json` and `.ryuzi/settings.local.json` (ADR 0005) and the user's file in the profile (ADR 0004).
Produces:
- The session-scoped flag layer of settings, held in memory above the local file, which `apply_flag_settings` merges into and `get_settings` lists as the source `flagSettings`.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the three requests is recorded as the fixture tests/fixtures/protocols/stream-json-control-settings.json, through the comparator probe harness of `stock/TASK-HEADER.md`: a scripted stream-json client on piped stdin and stdout, the scripted mock Provider on loopback (`tools/mock-provider/README.md`), no sign-in and nothing read from the user's home. The cases are `get_settings` with a user, a project and a local settings file that set different keys and one key in all three, and again after `apply_flag_settings`; `apply_flag_settings` with a key that the reference reads (a `permissions.allow` rule decides the next call) and with a key it does not; `update_settings` with `source` `localSettings` and the key `outputStyle`, with a key outside it and with a value that is not a string; `update_settings` with `source` `userSettings` and the key `effortLevel` (with `max`, which is session-only, and with another level), and with another key. The raw capture stays outside the repository; the fixture names its evidence ID and lists in `coverage` what it does not cover. The source `policySettings` needs managed settings, which this harness cannot set (ADR 0078), and is listed there. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `get_settings`, then the reply is a `success` with the request's `request_id` and `effective`, `sources` and `applied` as in the recording. `sources` is ordered from low to high priority and lists `userSettings`, `projectSettings` and `localSettings` with the raw settings of each file, and `flagSettings` once `apply_flag_settings` set a key. Ryuzi has no managed source yet, so `policySettings` is not listed. A value in `applied` that Ryuzi cannot derive is the type's zero value (ADR 0020, ADR 0037). Verify: a test at AS1 compares the fixture and reads the profile after the run.
- [ ] AC3 Given `apply_flag_settings` with `settings`, then they are merged into the flag layer, the reply is as recorded, the effective settings change at once for the keys Ryuzi reads, a later request of the same key replaces the value, and no settings file changes. Verify: a test at AS1 compares the fixture and reads the profile and the workspace after the run.
- [ ] AC4 Given `update_settings` with `source` `localSettings` and `outputStyle`, then the key is merged into `.ryuzi/settings.local.json`, the other keys of the file stay, and the reply is as recorded. Given `source` `userSettings` and `effortLevel`, then the level is saved in the user's settings file as the reference saves it, and `max` is not written. Given any other key, a value that is not a string or any other source, then the reply is the recorded error and no file changes. Verify: a test at AS1 compares the fixture and reads the profile after the run.
- [ ] AC5 The ledger row of R48 in `ledger.md` has the state `delivered`, names the new tests as proof and has no gap, `make docs-index` was run and its `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the files of the profile and workspace after the run.

## Scope

Owns: control/settings.
Touches shared: the settings merge (one more layer above the local file) and the settings writer.
Out of scope: the keys of the settings and their sources, `--settings` and `--setting-sources`, and the managed source (F09), the effect of `outputStyle` (F10) and of `effortLevel` (F04).

## Hints (may be stale)

The reference describes the three requests in `chunk-9p64a4yc.js` (the request schemas): `update_settings` refuses a source outside `localSettings` and `userSettings`, takes only string values and cannot delete a key.

## Open questions

None.
