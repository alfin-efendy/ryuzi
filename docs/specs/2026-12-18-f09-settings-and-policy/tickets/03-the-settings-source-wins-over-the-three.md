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

- [x] AC1 The behaviour of the reference is recorded: `tests/fixtures/settings/settings-option-print.json` holds the print cases (file paths, inline JSON, errors, invalid content, precedence and rule unions) and `tests/fixtures/settings/settings-option-120x40.json` holds the shell cases, from 2.1.358. Verify: the fixtures exist and name the build, and `make docs-check` accepts them.
- [ ] AC2 Given `--settings '{"model":"claude-opus-4-8"}'` and user, project and local files that set `claude-sonnet-4-6`, `claude-opus-4-6` and `claude-haiku-4-5`, when `ryuzi -p "Reply with one line."` runs in an untrusted workspace, then the request's model is `claude-opus-4-8`, stdout is `Mock reply.` and stderr is empty. Verify: a test at the print seam compares the first case of `tests/fixtures/settings/setting-sources-print.json`.
- [ ] AC3 Given a `--settings` file and the cases of AC1, when a print run starts, then the file's `model` wins over the three files, its permission rules and the three files' rules are unions, and a missing file and an invalid file end as the recording says: a missing file writes `Error: Settings file not found: <absolute path>` and the status is 1 with no request (`file-missing`), and a file with invalid JSON is skipped with the print notice of ticket 07, the other sources apply and the status is 0 (`file-invalid-json`). Verify: a test at the print seam compares the fixtures of AC1.
- [ ] AC4 Given `--settings '{"model":}'`, when a print run starts, then stdout is empty, stderr is exactly `Error: Invalid JSON provided to --settings` followed by a line feed, the exit status is 1, no request is sent, and nothing is written to the profile, the temporary folder or the workspace (ADR 0045). Verify: a test at the print seam compares the `negativePaths` entry of `tests/fixtures/settings/setting-sources-print.json`.
- [ ] AC5 Given the shell started with a `--settings` file that sets `model`, when the first prompt is sent, then the request carries that model, as the recording of AC1 shows. Verify: a test at the shell seam compares the fixture of AC1.
- [ ] AC6 Given `--settings` that holds only `{"permissions":{"disableBypassPermissionsMode":"disable"}}`, then the shell keeps its present handling of bypass mode. Verify: the tests of that use in `apps/cli/src/adapters/input/tui/tests/default_footer.rs` (such as `explicit_disable_requires_one_exact_json_value`) still pass, and `explicit_settings_must_only_disable_bypass` is rewritten for `--settings`, because its refusals of other members and of `-p` end with this ticket. Its `--managed-settings` refusals stay until ticket 27.
- [ ] AC7 The ledger row of R5 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk. AS2 for the shell: a pseudo-console at 120x40 on conhost, observed through the request the mock Provider receives.

## Edge cases to pin

The cases named here are in `tests/fixtures/settings/settings-option-print.json`, unless another file is named.

- A value is inline JSON only when it starts with `{` and ends with `}` after it is trimmed. `[1]` and `{"model":` are read as file paths and fail with `Settings file not found` (`inline-array`, `inline-unclosed`, `inline-spaces`). A relative path starts from the working directory (`file-relative`).
- The other errors that stop the run: a directory writes `Error: Cannot use settings file (EISDIR: illegal operation on a directory, read): <path>`, and a file over 2 MiB writes `Error: Settings file exceeds the 2MiB limit: <path>`. `--settings` as the last argument writes `error: option '--settings <file-or-json>' argument missing`. All end with status 1 (`file-directory`, `file-too-large`, `option-no-value`).
- A `--settings` error stops the run before a `--setting-sources` error and before the notice of an invalid user file (`bad-setting-sources-and-bad-settings`, `missing-file-with-invalid-user-file`).
- An empty value, an empty file and `{}` change nothing and write nothing (`value-empty`, `file-empty`, `inline-empty-object`). A UTF-8 byte order mark and an unknown member are accepted (`file-bom`, `file-unknown-key`). `--settings=<value>` works (`value-equals-form`).
- With two `--settings` options only the last one is read (`option-twice`).
- Inline JSON with a refused value is skipped, not fatal. Its problem line names `--settings (inline JSON)` in place of a path (`inline-wrong-type`). The problems of the `--settings` source come after the local file's (`flag-and-others-invalid`). With `--output-format json` nothing is written to standard error (`file-wrong-type-json-output`).
- A rule entry that is not a string is removed and the rest of the file applies (`file-invalid-rule`).
- The source's `env` and `permissions.allow` apply in an untrusted workspace, where the project's allow rules do not (`env-untrusted`, `rules-union-untrusted`). Its `env` value wins over the local file's (`env-over-local`). A deny rule of any source wins over an allow rule of any other (`rules-deny-trusted`). `--setting-sources` does not remove it (`sources-user-with-file`).
- In the shell, a missing file and malformed inline JSON write the same line and exit with status 1 before any screen. A file with a refused value opens the `Settings Error` dialog (`settings-option-120x40.json`). The dialog belongs to ticket 08.

## Scope

Owns: settings/sources.
Touches shared: none.
Out of scope: The managed tier of R3 (26), which closes the row of R3. `--managed-settings` (27).

## Hints (may be stale)

The shell's parser refuses a `--settings` value other than the one bypass-disable value, in `interactive_launch` of `apps/cli/src/adapters/input/cli.rs`. ADR 0025's section of 2026-12-17 on bypass permissions describes that limit as the shell's present state. The ADR's header lists no deviation from the reference for it, so R5 lifts it.

## Open questions

None.
