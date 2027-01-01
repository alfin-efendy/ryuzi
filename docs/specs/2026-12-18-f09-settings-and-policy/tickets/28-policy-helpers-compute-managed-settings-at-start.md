---
id: f09-settings-and-policy/28
type: story
title: "Policy helpers compute managed settings at start-up"
status: ready-for-agent
blocked_by: [26]
covers: [R29]
areas: [managed/policy-helpers]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: Policy helpers compute managed settings at start-up

## Outcome

`policyHelper` and `policyHelpers` run an executable that computes managed settings at start-up, honoured only from an administrator's source. Demo path: in the container image, configure a helper in a managed and in a user file and compare which one runs.

## Why

Nothing records a policy helper, and Ryuzi runs none. A helper is a program that a settings file names, so a wrong source rule would let a project file run code. Spec: f09-settings-and-policy R29. The recording runs in the disposable Docker container of 26 (product-parity/D35).

## Interfaces

Consumes (exists at this ticket's base):
- The container image that 26 builds, with the reference's Linux build of version 2.1.358, Ryuzi's Linux build and the mock Provider (from 26).
- Ryuzi reads `managed-settings.json` and `managed-settings.d` from its own system folder as the highest-priority source (from 26).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Fixtures record the reference's policy helper keys, taken in the container image: the reference's Linux build of version 2.1.358 with `/etc/claude-code` written inside the container, in print mode against the mock Provider on the container's loopback, with a dummy key, no sign-in and nothing read from the user's home, and with `--network none`. The cases cover a helper named in the managed file, in a drop-in file, in the user, project and local files and in `--settings`, and what the helper receives and returns. They also cover each key the reference's schema text names (chunk-w5hzhzjk.js: "policyHelpers"): a `path` helper, a `script` with an `interpreter` that receives the script on stdin, `timeoutMs`, `refreshIntervalMs`, the `defaultSettings` payload and the top-level `default` payload, the `linux` entry and the `default` entry for the platform of the container, a helper that fails at start-up so that the payload applies, a helper that does not exit within `timeoutMs`, and `policyHelpers` and `policyHelper` set together. Verify: manual: the fixtures exist, and the pull request names the image, the recording steps and the reference build used.
- [ ] AC2 Given a helper named in a managed source, when a Ryuzi print run starts in the container, then it runs and its settings apply as the recording says. Named in the user, project or local file or in `--settings`, it does not run, whatever the permission mode and whether or not the workspace is trusted. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given each key of the cases in AC1, when a Ryuzi print run starts in the container, then the helper's input and the settings applied equal the recording. Verify: a test at the print seam compares the fixture.
- [ ] AC4 No step of this ticket writes a folder or a registry key of the development machine. Verify: manual: the pull request shows each run inside the container, and a search of the new tests and scripts finds no Windows system folder path and no policy key.
- [ ] AC5 The ledger row of R29 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec, run inside the container image: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Edge cases to pin

- A helper path that does not exist, and a helper that writes to stderr.
- A helper named in a source that the workspace controls, in an untrusted workspace (ADR 0006 and ADR 0052 keep such a source from running code).

## Scope

Owns: managed/policy-helpers.
Touches shared: none.
Out of scope: The files themselves (26). The `wsl` entry of `policyHelpers`, which belongs to R32 (further platforms phase). The approval dialog and the remote source of the reference's helper (R31 is withdrawn, ADR 0016).

## Open questions

None.
