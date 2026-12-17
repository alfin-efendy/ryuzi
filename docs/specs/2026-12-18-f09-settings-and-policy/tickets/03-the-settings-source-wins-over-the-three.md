---
id: f09-settings-and-policy/03
type: story
title: "The --settings source wins over the three files"
status: ready-for-agent
blocked_by: []
covers: [R3, R5]
areas: [settings/sources]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: The --settings source wins over the three files

## Outcome

`--settings` loads more settings from a file or an inline JSON string, which win over the user, project and local files, and malformed inline JSON stops the run with the recorded stderr line. Demo path: run `ryuzi -p` with a `--settings` file and with a malformed string, and compare the Model sent, stderr and the exit status with the recordings.

## Why

Ryuzi accepts `--settings` only to turn bypass mode off, so the fourth tier of the precedence is missing and the inline-settings fixture is compared by no test. Spec: f09-settings-and-policy R3, R5.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Fixtures record the reference's `--settings` cases (a file, an inline string, malformed JSON and the precedence over the three files), by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a `--settings` file or inline JSON that sets `model` and a permission rule, when a print run starts, then its values win over the user, project and local files and rule arrays are unions, as `tests/fixtures/settings/setting-sources-print.json` records. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given malformed inline JSON, when a print run starts, then it ends with the recorded stderr line, exit 1 and no request. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given `--settings` that only turns bypass mode off, then that use keeps working. Verify: the existing test `apps/cli/src/adapters/input/tui/tests/default_footer.rs::explicit_settings_must_only_disable_bypass` still passes.
- [ ] AC5 The ledger row of R5 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: settings/sources.
Touches shared: none.
Out of scope: The managed tier of R3 (26), which closes the row of R3.

## Open questions

None.
