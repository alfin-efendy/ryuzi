---
id: f09-settings-and-policy/27
type: story
title: "Managed sources and the parent tier compose as recorded"
status: ready-for-agent
blocked_by: [26]
covers: [R28]
areas: [managed/composition]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: Managed sources and the parent tier compose as recorded

## Outcome

The managed composition keys decide how managed sources and the parent tier of `--managed-settings` and `--managed-settings-in-initialize` compose. Demo path: in the container image, run each combination and compare the settings applied with the recording.

## Why

Nothing records how managed sources and the parent tier compose. Ryuzi accepts `--managed-settings` only to turn bypass mode off and has no managed tier. Spec: f09-settings-and-policy R28. The recording runs in the disposable Docker container of 26 (product-parity/D35). In that container the only administrator source is the file tier, so the compositions that need the MDM sources (the HKLM and HKCU keys and the macOS plist) or the server-managed source (withdrawn, ADR 0016) cannot be shown there.

## Interfaces

Consumes (exists at this ticket's base):
- The container image that 26 builds, with the reference's Linux build of version 2.1.358, Ryuzi's Linux build and the mock Provider (from 26).
- The variable name `RYUZI_DISABLE_ADMIN_ENV_UNION`, which ADR 0004's rule gives `CLAUDE_CODE_DISABLE_ADMIN_ENV_UNION`, as the epic's agent's calls record (existing: the name).
- Ryuzi reads `managed-settings.json` and `managed-settings.d` from its own system folder as the highest-priority source (from 26).
- The stream-json print input of the executable (existing). The `initialize` control request, `--await-initialize` and the `managedSettings` field that `--managed-settings-in-initialize` reads belong to F11 (f11-peer-and-control-protocols/32) and do not exist at this ticket's base.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Fixtures record the reference's `managedSourcesBehavior` and `parentSettingsBehavior` (each `first-wins` and `merge`, and unset), the parent tier from `--managed-settings`, the parent tier from `--managed-settings-in-initialize` (which needs `--await-initialize` and `--input-format=stream-json`), and `CLAUDE_CODE_DISABLE_ADMIN_ENV_UNION`. They are taken in the container image: the reference's Linux build of version 2.1.358 with `/etc/claude-code` written inside the container, in print mode against the mock Provider on the container's loopback, with a dummy key, no sign-in and nothing read from the user's home, and with `--network none`. The cases include a parent setting that would broaden authority (an allow rule) and one that restricts (a deny rule), because the reference's text says the parent's settings are filtered to restrictive-only ones (chunk-w5hzhzjk.js: "parent's restrictive-only-filtered settings union under the admin winner"). Verify: manual: the fixtures exist, and the pull request names the image, the recording steps, the reference build used and each administrator source the Linux build composes.
- [ ] AC2 Given each value of `parentSettingsBehavior` and `--managed-settings` with and without a managed file, when a Ryuzi print run starts in the container, then the settings applied equal the recording, and a parent setting that would broaden authority is dropped as the recording shows. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given each value of `managedSourcesBehavior`, when a Ryuzi print run starts in the container, then the settings applied equal the recording. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given `RYUZI_DISABLE_ADMIN_ENV_UNION`, then the administrator tier's `env` applies as the recording of `CLAUDE_CODE_DISABLE_ADMIN_ENV_UNION` says. Verify: a test at the print seam compares the fixture.
- [ ] AC5 Given the shell started with `--managed-settings`, then it accepts the argument as the recording shows and no longer refuses a member other than `permissions.disableBypassPermissionsMode`: the `--managed-settings` refusals of `explicit_settings_must_only_disable_bypass` in `apps/cli/src/adapters/input/tui/tests/default_footer.rs`, which ticket 03 leaves until this ticket, are rewritten. Verify: a test at the shell seam, and the other tests of that use still pass.
- [ ] AC6 No step of this ticket writes a folder or a registry key of the development machine. Verify: manual: the pull request shows each run inside the container, and a search of the new tests and scripts finds no Windows system folder path and no policy key.
- [ ] AC7 The ledger row of R28 in `ledger.md` has the state `partial` with the new tests as proof. Its gap names the compositions that the container cannot show, namely those with the MDM sources and the server-managed source, and `--managed-settings-in-initialize`, which waits for f11-peer-and-control-protocols/32. It is `delivered` only if the recordings of AC1 show every named composition, and the fixture of `--managed-settings-in-initialize` is then compared by a test. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec, run inside the container image: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk. The shell seam (AS2) for AC5 only.

## Scope

Owns: managed/composition.
Touches shared: the shell's start-up check of `--settings` and `--managed-settings` (`default_footer.rs` tests).
Out of scope: The files themselves (26). The HKLM and HKCU policy keys, which stay on static reading until a disposable Windows machine exists (product-parity/D35). The `initialize` control request (F11).

## Open questions

None.
