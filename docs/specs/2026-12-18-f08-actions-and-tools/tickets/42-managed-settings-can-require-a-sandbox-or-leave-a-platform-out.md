---
id: f08-actions-and-tools/42
type: story
title: "Managed settings can require a sandbox or leave a platform out"
status: draft
blocked_by: [38]
covers: [R46]
areas: [sandbox/managed]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 42: Managed settings can require a sandbox or leave a platform out

## Outcome

An administrator who requires a sandbox in managed settings stops a run that has none, and no file of the user lifts that. One who leaves this platform out of `sandbox.enabledPlatforms` stops nothing. Demo path: in the container image, put `sandbox.enabled` and `sandbox.failIfUnavailable` into the managed file and start a print run.

## Why

`sandbox.failIfUnavailable` is meant for managed settings that make the sandbox a hard gate (`chunk-w5hzhzjk.js`, the key's description), and Ryuzi reads no managed settings yet. Spec: f08-actions-and-tools R46.

- 2.1.345: managed `sandbox` settings that hold an invalid value are "no longer ignored, and can restrict commands or stop startup".
- 2.1.341: the rules of the managed file count also when the vendor's served settings hold nothing valid, and "can now stop startup (`sandbox.failIfUnavailable`)". Ryuzi has no served settings (ADR 0016), so the file always counts.
- 2.1.353: an invalid managed `sandbox` value, such as `false`, no longer turns the sandbox on.
- `sandbox.enabledPlatforms`, which the reference reads from managed settings alone, names the platforms on which the `sandbox` settings count (`chunk-1p5983y6.js`, `sa`).

## Interfaces

Consumes (exists at this ticket's base):
- `the reason why no sandbox is there, as one text, and the check whether the settings in effect require one` (from 38)
- The container image and the managed source of f09-settings-and-policy/26, a ticket of another spec.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's Linux build 2.1.358 is recorded in the container image with `--network none`, in print mode, as a new fixture under tests/fixtures/settings/, with these managed files: `sandbox.enabled` and `failIfUnavailable` true, alone and over a user file that sets both to false; the same with `enabledPlatforms` that names Linux, names only macOS, and is empty; `sandbox` set to `false`; and a wrong type in `enabled`, in `failIfUnavailable` and in `network.allowedDomains`. Each case records stdout, stderr, the exit status and the requests. Verify: manual: the fixture exists, and the pull request names the image, the recording steps and the reference build.
- [ ] AC2 Given a managed file that requires a sandbox, then the run ends as ticket 38 has it, whatever the other sources say. Verify: a test at the print seam in the container compares the fixture.
- [ ] AC3 Given `enabledPlatforms` without this platform, then the `sandbox` settings of every source ask for nothing, and no warning is written, as recorded. Verify: a test at the print seam in the container.
- [ ] AC4 Given each invalid managed value, then the run stops or goes on, and warns, as recorded. Verify: a test at the print seam in the container compares the fixture.
- [ ] AC5 No step writes a folder or a registry key of the development machine. Verify: manual: the pull request shows each run inside the container.
- [ ] AC6 The ledger row of R46 cites the new tests and no longer names managed settings in its gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec, run inside the container image: print runs with pipes and a fresh profile, observed through stderr, the exit status and the request bodies.

## Edge cases to pin

- On Linux the reference has a sandbox and misses its programs in the image, so its reason names them. Ryuzi's reason is that of ticket 38.
- `sandbox status` with a managed file: `enabledSource` and `policyLocked` as recorded.

## Scope

Owns: sandbox/managed.
Touches shared: the check of 38.
Out of scope: the managed locks that need a real sandbox, such as `sandbox.network.allowManagedDomainsOnly` and `sandbox.allowManagedExcludedCommandsOnly` (25).

## Open questions

- This ticket waits for f09-settings-and-policy/26, which builds the container image and Ryuzi's reader of managed settings. It holds no question of its own.
