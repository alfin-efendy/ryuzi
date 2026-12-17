---
id: f15-distribution-and-support/04
type: story
title: "Managed version limits stop the start of a version outside the range"
status: ready-for-agent
blocked_by: []
covers: [R17]
areas: [settings/version-limits]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: Managed version limits stop the start of a version outside the range

## Outcome

With `requiredMinimumVersion` or `requiredMaximumVersion` in managed settings, a Ryuzi outside the range stops with the recorded message under Ryuzi's name and starts no Session; `update`, `install` and `doctor` still run, and a limit that is not a valid version, or one from a settings file that is not managed, is ignored. Demo path: run `ryuzi` with a managed settings file whose minimum is above the running version.

## Why

R17 is `unmeasured`: Ryuzi accepts both keys as known setting keys and acts on neither. Spec: f15-distribution-and-support R17.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build with each limit above or below its version in managed settings, when it starts, then its message, exit status and the subcommands that still run are recorded as a fixture. Verify: the fixture and the measuring notes exist and the ledger row of R17 names them.
- [ ] AC2 Given managed settings with `requiredMinimumVersion` above the running version, when Ryuzi starts, then it stops with the recorded message under Ryuzi's name and starts no Session. Verify: a test at the executable seam.
- [ ] AC3 Given the same managed settings, when `ryuzi doctor`, `ryuzi update` or `ryuzi install` runs, then each runs. Verify: a test at the executable seam.
- [ ] AC4 Given a limit that is not a valid version, or a limit in a user or project settings file, when Ryuzi starts, then the limit is ignored. Verify: a test per case at the executable seam.
- [ ] AC5 The ledger row of R17 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, environment, pipes and a fresh profile with a managed settings file.

## Edge cases to pin

- A limit equal to the running version.
- Both limits set and the range empty.

## Scope

Owns: settings/version-limits.
Touches shared: the start path of the executable, `crates/ryuzi-engine/src/adapters/output/settings.rs`.
Out of scope: managed settings as a source (F09), the updater (R15).

## Hints (may be stale)

The reference evidence is `chunk-w5hzhzjk.js` and `chunk-0ky9nj1r.js`.

## Open questions

None.
