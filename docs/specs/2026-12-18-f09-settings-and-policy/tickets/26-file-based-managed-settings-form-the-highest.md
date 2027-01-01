---
id: f09-settings-and-policy/26
type: story
title: "File-based managed settings form the highest-priority source"
status: ready-for-agent
blocked_by: [03, 05, 06]
covers: [R3, R27]
areas: [managed/files]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: File-based managed settings form the highest-priority source

## Outcome

On Linux, Ryuzi reads `managed-settings.json` and the `managed-settings.d` drop-in folder from its own system folder, and they form the highest-priority source. Demo path: in the container image, place a managed file and a user file that set the same key, start a Ryuzi print run, and compare the value applied with the recording.

## Why

Nothing records the managed settings file or its drop-in folder, and Ryuzi reads no managed settings file, folder or policy key. This also completes the last tier of the precedence of R3. Spec: f09-settings-and-policy R3, R27. The recording runs in a disposable Docker container, because the pinned build ignores `CLAUDE_CODE_MANAGED_SETTINGS_PATH` and always reads the system folder of its platform (product-parity/D35, ADR 0078).

## Interfaces

Consumes (exists at this ticket's base):
- The `--settings` source: a settings source ranked after the local file and before managed settings, loaded from the file or the inline JSON that `--settings` names, in print mode and in the shell (from 03).
- The code and tests of the executable as they stand (existing).
- The safe mode of ticket 05 and the restricted mode of ticket 06, as the options and the variables they build, so that AC4 can compare a managed file with them (from 05, from 06).
- The mock Provider in `tools/mock-provider` (existing).
- Ryuzi's system folder on Linux, `/etc/ryuzi`, and the variable name `RYUZI_MANAGED_SETTINGS_PATH`, which the epic's agent's calls fix under ADR 0004 (existing: the names).
Produces (exact, because 27, 28 and 29 build on it):
- The container image built from a Dockerfile under `tools/`, in a new folder named `managed-settings-container`. This ticket creates the Dockerfile, as the first of 26 to 29 to run. The image holds the reference's Linux build, Ryuzi's Linux build from the ticket's checkout, and the mock Provider. The mock Provider runs inside the container and answers both programs on the container's loopback with a dummy key and no account.
- The image build fetches the reference's published Linux package at the exact version 2.1.358 from the vendor's package registry, with no version range. It checks the package's SHA-256 against the value that the Dockerfile records, and fails on a mismatch. Inside the image, the reference's `--version` prints 2.1.358.
- The image build copies nothing from the reference folder outside the repository, and the Dockerfile names no machine path.
- Every run of the image uses `--network none`, so that only the container's own loopback is reachable, as the rules of the stock harness require.
- On Linux, Ryuzi reads `managed-settings.json` and `managed-settings.d` from `/etc/ryuzi` as the highest-priority source. On Windows and macOS it reads no managed file until an ADR fixes those folders.

## Acceptance criteria

- [ ] AC1 Fixtures record the reference's `managed-settings.json` file tier and `managed-settings.d` drop-in folder, taken in the container image: the reference's Linux build of version 2.1.358 with `/etc/claude-code` written inside the container, in print mode against the mock Provider on the container's loopback, with a dummy key, no sign-in and nothing read from the user's home. The cases cover a managed file that sets a key also set in the user, project, local and `--settings` sources, several drop-in files (their merge order and a key set twice), a drop-in folder without a managed file, an invalid managed file, a managed file whose `maxEffortLevel` or `forceLoginMethod` holds a mistyped value (the changelog of 2.1.340 mends such a value "being ignored without a warning"), and the run that sets `CLAUDE_CODE_MANAGED_SETTINGS_PATH` to another folder that holds a managed file. Verify: manual: the fixtures exist, and the pull request names the image, the recording steps, the reference build used and its SHA-256.
- [ ] AC2 Given a managed file in `/etc/ryuzi` that sets a key also set in the other sources, when a Ryuzi print run starts in the container, then the managed value wins, as the recording says. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given files in the drop-in folder beside the managed file, when a Ryuzi print run starts in the container, then they merge in the order the recording says. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given `--safe-mode` or `--restricted` and a managed file, then the managed settings still apply. Verify: a test at the print seam compares the fixture.
- [ ] AC5 Given `RYUZI_MANAGED_SETTINGS_PATH` set to another folder that holds a managed file, then Ryuzi treats it as the recording shows the reference treating `CLAUDE_CODE_MANAGED_SETTINGS_PATH`: it moves nothing. Given a managed file only in `/etc/claude-code`, then Ryuzi applies nothing from it. Verify: a test at the print seam compares the fixture.
- [ ] AC6 Given a managed file with a mistyped `maxEffortLevel` or `forceLoginMethod`, then the run warns as recorded, and the rest of the file applies or not as recorded. Verify: a test at the print seam compares the fixture.
- [ ] AC7 No step of this ticket writes a folder or a registry key of the development machine. The recording and Ryuzi's tests write `/etc/claude-code` and `/etc/ryuzi` only inside the container. Verify: manual: the pull request shows each run inside the container with `--network none`, and a search of the new tests and scripts finds no Windows system folder path and no policy key.
- [ ] AC8 The ledger row of R3 in `ledger.md` cites the new tests and no longer names the managed tier in its gap. It is `delivered` when 35 is done too. The row of R27 has the state `partial` with the new tests as proof. Its gap names the Windows folder path and the HKLM and HKCU policy keys, which stay on static reading until a disposable Windows machine exists, and Ryuzi's own Windows and macOS folders and keys, which wait for the same measurement. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec, run inside the container image: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: managed/files.
Touches shared: `tools/` (one new folder).
Out of scope: What a managed `sandbox` object does, valid or not (f08-actions-and-tools/42, which waits for this ticket). Here its keys load and merge as any other. Remote managed settings (R31 is withdrawn, ADR 0016). The Windows folder path and the HKLM and HKCU policy keys, which stay on static reading until a disposable Windows machine exists (product-parity/D35). Ryuzi's own Windows system folder and policy keys, which an ADR decides with that measurement. A Linux parity result: Ryuzi's Linux build is only the harness of these comparisons (product-parity/D16).

## Open questions

None.
