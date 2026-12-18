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

`--settings` loads more settings from a file or an inline JSON string, which win over the user, project and local files, in print mode and in the shell. Malformed inline JSON stops the run with the recorded stderr line. Demo path: run `ryuzi -p` with a `--settings` file and with a malformed string, and compare the Model sent, stderr and the exit status with the recordings.

## Why

Ryuzi accepts `--settings` only to turn bypass mode off, so the fourth tier of the precedence is missing. `tests/fixtures/settings/setting-sources-print.json` records the inline string and the malformed string and is compared by no test. It does not record a file path, a permission rule in the source, or the shell. Spec: f09-settings-and-policy R3, R5.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 04, 06 and 26 build on it):
- The `--settings` source: a settings source ranked after the local file and before managed settings, loaded from the file or the inline JSON that `--settings` names, in print mode and in the shell.

## Acceptance criteria

- [ ] AC1 Fixtures record the reference's `--settings` cases that `setting-sources-print.json` marks as not measured or does not hold, through the stock harness (print mode and a terminal, against the scripted mock Provider on loopback, with a dummy key, no sign-in and nothing read under the user's home): a file path, a path of a missing file, a file that holds invalid JSON, a source whose `permissions.allow` rule sits beside a different rule in the project file, and the shell started with a `--settings` file that sets `model`. Each print run records stdout, stderr, the exit status, the number of requests, the model of the request, the decision on the call and the files left. Verify: manual: the fixtures exist in `tests/fixtures/settings/`, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--settings '{"model":"claude-opus-4-8"}'` and user, project and local files that set `claude-sonnet-4-6`, `claude-opus-4-6` and `claude-haiku-4-5`, when `ryuzi -p "Reply with one line."` runs in an untrusted workspace, then the request's model is `claude-opus-4-8`, stdout is `Mock reply.` and stderr is empty. Verify: a test at the print seam compares the first case of `tests/fixtures/settings/setting-sources-print.json`.
- [ ] AC3 Given a `--settings` file and the cases of AC1, when a print run starts, then the file's `model` wins over the three files, its permission rules and the three files' rules are unions, and a missing file and an invalid file end as the recording says. Verify: a test at the print seam compares the fixtures of AC1.
- [ ] AC4 Given `--settings '{"model":}'`, when a print run starts, then stdout is empty, stderr is exactly `Error: Invalid JSON provided to --settings` followed by a line feed, the exit status is 1, no request is sent, and nothing is written to the profile, the temporary folder or the workspace (ADR 0045). Verify: a test at the print seam compares the `negativePaths` entry of `tests/fixtures/settings/setting-sources-print.json`.
- [ ] AC5 Given the shell started with a `--settings` file that sets `model`, when the first prompt is sent, then the request carries that model, as the recording of AC1 shows. Verify: a test at the shell seam compares the fixture of AC1.
- [ ] AC6 Given `--settings` that holds only `{"permissions":{"disableBypassPermissionsMode":"disable"}}`, then the shell keeps its present handling of bypass mode. Verify: the tests of that use in `apps/cli/src/adapters/input/tui/tests/default_footer.rs` (such as `explicit_disable_requires_one_exact_json_value`) still pass, and `explicit_settings_must_only_disable_bypass` is rewritten for `--settings`, because its refusals of other members and of `-p` end with this ticket. Its `--managed-settings` refusals stay until ticket 27.
- [ ] AC7 The ledger row of R5 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk. AS2 for the shell: a pseudo-console at 120x40 on conhost, observed through the request the mock Provider receives.

## Scope

Owns: settings/sources.
Touches shared: none.
Out of scope: The managed tier of R3 (26), which closes the row of R3. `--managed-settings` (27).

## Hints (may be stale)

The shell's parser refuses a `--settings` value other than the one bypass-disable value, in `interactive_launch` of `apps/cli/src/adapters/input/cli.rs`. ADR 0025's section of 2026-12-17 on bypass permissions describes that limit as the shell's present state. The ADR's header lists no deviation from the reference for it, so R5 lifts it.

## Open questions

None.
