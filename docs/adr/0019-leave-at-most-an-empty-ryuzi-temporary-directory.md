# Leave at most an empty ryuzi/ in the temporary directory

Accepted 2026-12-07 under owner delegation. Source: D17 in the [wave 4 report](../../.scratch/full-product/waves/w4.md#decisions). Kind: parity of the net state after exit under [ADR 0015](0015-compare-persistent-files-not-transient-ones.md), with [ADR 0004](0004-own-profile-and-environment-namespace.md)'s naming; deliberate difference for the comparator's per-session tree.

The comparator keeps its temporary files under `claude/` in the temporary directory, and `claude/` stays there, empty, after exit. A print run leaves `claude/`, compared alone ([`-p --model <full ID>`](../../fixtures/selection/print-model-full-id.json) `temporaryDirectory`); its file-watch probe directory is also left when the process exits before the probe settles, and is not compared. Every C02 wave 4 run left one empty `claude` directory ([ticket 02](../../.scratch/full-product/issues/02-characterize-terminal-input-and-restoration.md)). A print run that ran a Bash tool also leaves `claude/{hex16}/{sessionId}/` with its empty `started/` and `tasks/` ([user allow versus project deny](../../fixtures/settings/permission-allow-vs-deny-print.json), [merging of other keys](../../fixtures/settings/settings-merge-print.json)). Of the options hidden from help, only `--messaging-socket-path x` adds `claude/` without the full print initialization ([hidden options](../../fixtures/cli/hidden-options.json)). The file-watch probe under `claude/` is transient (ADR 0015).

P02 and P05 create an empty `ryuzi/` with Rust's `std::env::temp_dir()`. No ADR named it. ADR 0004 maps the comparator's `CLAUDE_CODE_TMPDIR` and `CLAUDE_TMPDIR` to `RYUZI_TMPDIR` but does not say what it changes. Every fixture points TEMP and TMP at the same directory, so none shows which of the two the comparator reads first.

- After exit, Ryuzi leaves at most an empty `ryuzi/` in the temporary directory, and only where the comparator leaves `claude/`. It leaves nothing else there: no file, and no directory below `ryuzi/`. Files that exist only during a launch may live under `ryuzi/` (ADR 0015), but they are gone by exit.
- A comparison treats an empty `ryuzi/` as the counterpart of the comparator's `claude/`. The comparator's `claude/{hex16}/{sessionId}/` tree is a deliberate difference: Ryuzi leaves no such tree.
- `RYUZI_TMPDIR` replaces the temporary directory root. With it set, `ryuzi/` is created under that directory.
- Without `RYUZI_TMPDIR`, Ryuzi reads TEMP and TMP in the comparator's observed order. No fixture measures that order yet. A wave 5 characterize node measures it, with TEMP and TMP set to different directories and with each set alone. This ADR then cites that fixture.

Rationale: a user or a script sees what remains after exit (ADR 0015). An empty directory named for the product matches the comparator's net state under Ryuzi's own name. The per-session tree holds only empty directories, which no user or script opens as product data, so Ryuzi does not reproduce it. The override and the lookup order decide where that directory appears, so they are part of the contract.

## Consequences

- `std::env::temp_dir()` reads TMP, then TEMP, then USERPROFILE, then the Windows directory (Rust documentation; `GetTempPath2`). If the wave 5 fixture shows TEMP read first, P02 and P05 replace that call with their own lookup. Until then, a Ryuzi check sets TEMP and TMP to the same directory, as every fixture does.
- Fixtures that list `claude/{hex16}/{sessionId}/` under `temporaryDirectoryAfterExit` are compared without that tree. `claude/` itself is compared as `ryuzi/`.
- P05's no-model refusal and its pinned refusals leave no `ryuzi/`. The comparator has no counterpart case: it falls back to its built-in default model ([ADR 0020](0020-require-a-configured-model-in-print-mode.md)).
- The comparator's use of `CLAUDE_CODE_TMPDIR` and `CLAUDE_TMPDIR` is known by static reading only (ADR 0004); no fixture sets either.
