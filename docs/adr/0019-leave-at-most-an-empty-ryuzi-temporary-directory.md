# 0019. Leave at most an empty ryuzi/ in the temporary directory

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation
- Kind: parity of the net state after exit under [ADR 0015](0015-compare-persistent-files-not-transient-ones.md), with [ADR 0004](0004-own-profile-and-environment-namespace.md)'s naming; deliberate difference for the comparator's per-session tree.
- Deviates from reference: yes: the comparator's per-session temporary tree is not reproduced
- Spec: none
- Amends: none
- Amended by: 0031; 0033
- Superseded by: none

## Context

The comparator keeps its temporary files under `claude/` in the temporary directory, and `claude/` stays there, empty, after exit. A print run leaves `claude/`, compared alone ([`-p --model <full ID>`](../../tests/fixtures/selection/print-model-full-id.json) `temporaryDirectory`); its file-watch probe directory is also left when the process exits before the probe settles, and is not compared. Every wave 4 run of the terminal input characterization left one empty `claude` directory (ticket 02). A print run that ran a Bash tool also leaves `claude/{hex16}/{sessionId}/` with its empty `started/` and `tasks/` ([user allow versus project deny](../../tests/fixtures/settings/permission-allow-vs-deny-print.json), [merging of other keys](../../tests/fixtures/settings/settings-merge-print.json)). Of the options hidden from help, only `--messaging-socket-path x` adds `claude/` without the full print initialization ([hidden options](../../tests/fixtures/cli/hidden-options.json)). The file-watch probe under `claude/` is transient (ADR 0015).

When this decision was accepted, the trust dialog work and the print result work created an empty `ryuzi/` with Rust's `std::env::temp_dir()`, and no ADR named it. ADR 0004 mapped the comparator's `CLAUDE_CODE_TMPDIR` and `CLAUDE_TMPDIR` to `RYUZI_TMPDIR` but did not say what it changes. Every fixture pointed TEMP and TMP at the same directory, so none showed which of the two the comparator reads first.

Owner edit, 2026-12-07: the CLI arguments run's wave 5 [temporary-directory order](../../tests/fixtures/print/temporary-directory-order.json) (evidence `6452795d-8e60-4163-ac56-e7107315e2ec`) has since measured the order. With TEMP and TMP set to different directories, `claude/` is created under TEMP, and with TEMP absent, under TMP: the comparator reads TEMP before TMP. `CLAUDE_CODE_TMPDIR` replaces the root, and `CLAUDE_TMPDIR` moves nothing ([ADR 0024](0024-map-only-claude-code-tmpdir-to-ryuzi-tmpdir.md)). The case with neither TEMP nor TMP set was not measured, and neither were empty or relative values. Owner edit, 2026-12-08: the CLI arguments run's wave 7 [temporary root without TEMP or TMP](../../tests/fixtures/print/temporary-root-without-temp-or-tmp.json) (evidence `09c4fbb8-7b62-4387-b3e0-884107ebd033`) has since measured the case with neither set, and empty values, which count as unset ([ADR 0031](0031-without-temp-or-tmp-use-systemroot-temp.md), [ADR 0033](0033-without-any-temporary-root-variable-create-none.md)).

## Decision

- After exit, Ryuzi leaves at most an empty `ryuzi/` in the temporary directory, and only where the comparator leaves `claude/`. It leaves nothing else there: no file, and no directory below `ryuzi/`. Files that exist only during a launch may live under `ryuzi/` (ADR 0015), but they are gone by exit.
- A comparison treats an empty `ryuzi/` as the counterpart of the comparator's `claude/`. The comparator's `claude/{hex16}/{sessionId}/` tree is a deliberate difference: Ryuzi leaves no such tree.
- `RYUZI_TMPDIR` replaces the temporary directory root. With it set, `ryuzi/` is created under that directory. It is the counterpart of `CLAUDE_CODE_TMPDIR` only (ADR 0024).
- Without `RYUZI_TMPDIR`, Ryuzi reads TEMP, then TMP, the comparator's measured order ([temporary-directory order](../../tests/fixtures/print/temporary-directory-order.json)). With neither set, the root stays unmeasured, and no comparison covers it. Owner edit, 2026-12-07: [ADR 0031](0031-without-temp-or-tmp-use-systemroot-temp.md) (D28) replaces this sentence. With neither set, Ryuzi uses `SystemRoot`, else `windir`, plus `\temp`, the comparator's static reading, and the CLI arguments run measures the case. Owner edit, 2026-12-08: the CLI arguments run's fixture (evidence `09c4fbb8-7b62-4387-b3e0-884107ebd033`) measured it. With neither `SystemRoot` nor `windir` set either, the comparator writes under the relative `undefined\temp` of the working directory, and Ryuzi creates no temporary directory: [ADR 0033](0033-without-any-temporary-root-variable-create-none.md) (D30) records that deliberate difference.

Rationale: a user or a script sees what remains after exit (ADR 0015). An empty directory named for the product matches the comparator's net state under Ryuzi's own name. The per-session tree holds only empty directories, which no user or script opens as product data, so Ryuzi does not reproduce it. The override and the lookup order decide where that directory appears, so they are part of the contract.

## Options not chosen

None recorded.

## Consequences

- `std::env::temp_dir()` reads TMP, then TEMP, then USERPROFILE, then the Windows directory (Rust documentation; `GetTempPath2`), so it differs from the comparator when TEMP and TMP disagree. The print result work replaced that call with its own lookup (`crates/ryuzi-engine/src/adapters/output/temporary.rs`, `84864e2`), which the trust dialog work's interactive launch shares. It reads `RYUZI_TMPDIR`, then on Windows TEMP, then TMP, and falls back to `std::env::temp_dir()` only when none is set; ADR 0031 replaces that fallback. It treats an empty value as unset, which is Ryuzi's own choice, since no fixture measures empty values.
- Fixtures that list `claude/{hex16}/{sessionId}/` under `temporaryDirectoryAfterExit` are compared without that tree. `claude/` itself is compared as `ryuzi/`.
- The print result work's no-model refusal and its pinned refusals leave no `ryuzi/`. The comparator has no counterpart case: it falls back to its built-in default model ([ADR 0020](0020-require-a-configured-model-in-print-mode.md)).
- The temporary-directory order fixture sets `CLAUDE_CODE_TMPDIR` and `CLAUDE_TMPDIR`, each alone and together. Only `CLAUDE_CODE_TMPDIR` moves the root, so only it maps to `RYUZI_TMPDIR` (ADR 0024).

## Evidence

Source: D17 in the wave 4 report.
