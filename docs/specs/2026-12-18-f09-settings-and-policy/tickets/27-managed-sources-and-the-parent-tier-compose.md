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

Nothing records how managed sources and the parent tier compose. Ryuzi accepts `--managed-settings` only to turn bypass mode off and has no managed tier. Spec: f09-settings-and-policy R28. The recording runs in the disposable Docker container of 26 (product-parity/D35).

## Interfaces

Consumes (exists at this ticket's base):
- The container image that 26 builds, with the reference's Linux build of version 2.1.337, Ryuzi's Linux build and the mock Provider (from 26).
- The variable name `RYUZI_DISABLE_ADMIN_ENV_UNION`, which ADR 0004's rule gives `CLAUDE_CODE_DISABLE_ADMIN_ENV_UNION`, as the epic's agent's calls record (existing).
- Ryuzi reads `managed-settings.json` and `managed-settings.d` from its own system folder as the highest-priority source (from 26).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Fixtures record the reference's `managedSourcesBehavior` and `parentSettingsBehavior`, the parent tier from `--managed-settings` and `--managed-settings-in-initialize`, and `CLAUDE_CODE_DISABLE_ADMIN_ENV_UNION`, by the measuring rules of `AGENTS.md`. They are taken in the container image: the reference's Linux build of version 2.1.337 with `/etc/claude-code` written inside the container, against the mock Provider with a dummy key and no account. Verify: manual: the fixtures exist, and the pull request names the image, the recording steps, the reference build used and each admin source the Linux build composes.
- [ ] AC2 Given each composition value and both options, when a Ryuzi print run starts in the container, then the settings applied equal the recording. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given `RYUZI_DISABLE_ADMIN_ENV_UNION`, then the admin tier's `env` applies as the recording of `CLAUDE_CODE_DISABLE_ADMIN_ENV_UNION` says. Verify: a test at the print seam compares the fixture.
- [ ] AC4 No step of this ticket writes a folder or a registry key of the development machine. Verify: manual: the pull request shows each run inside the container, and a search of the new tests and scripts finds no Windows system folder path and no policy key.
- [ ] AC5 The ledger row of R28 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. If the container cannot show a composition that R28 names, such as one with the HKLM keys, the row is `partial` and its gap names that composition. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec, run inside the container image: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: managed/composition.
Touches shared: none.
Out of scope: The files themselves (26). The HKLM and HKCU policy keys, which stay on static reading until a disposable Windows machine exists (product-parity/D35).

## Open questions

None.
