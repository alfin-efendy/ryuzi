# P01: Query the native CLI

ID: P01

Status: ready-for-agent

Milestone: M1

Families: F01

Seams: S1

Requires gates: D0

Predecessors: none

Clearance: recorded

Integrated: pending

Blocked by: none for the recorded entries: [root version](../clearances/P01.json), [root help](../clearances/P01-root-help.json), [`--model` without a value](../clearances/P01-missing-model-value.json), [`-h`/`-v` alone](../clearances/P01-short-aliases.json), [`--version --help`](../clearances/P01-version-then-help.json), [`--help --version`](../clearances/P01-help-then-version.json), [`--version` with one operand](../clearances/P01-version-extra-operand.json), [`--no-such-option` alone](../clearances/P01-unknown-option.json) and [`--output-format` without a value](../clearances/P01-missing-output-format-value.json). Every other invocation requires its own scoped cycle; root help rows with undecided identity spans stay unverified until D1.

## Delivery

- [x] `ryuzi --version` alone matches the [version fixture](../../../fixtures/cli/root-version.json) after product identity substitution, without opening a TUI or creating profile or workspace entries.
- [x] Compare `ryuzi --help` with the [root help contract](../../../fixtures/cli/root-help.json); checking its structure alone does not establish full text parity.
- [x] `ryuzi --model` without a value matches the [parser error](../../../fixtures/cli/missing-model-value.json) byte-for-byte without opening the TUI.
- [x] Check the applicable [acceptance seam](../spec.md#testing-decisions-acceptance-seams) for all three. Keep untested conditions unverified; do not mark P01 integrated on the strength of the first entry.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md). A track being open or partially measured is not clearance for this slice.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-06, workflow under owner delegation: root help, `-h`/`-v` and `--model` without a value pass `root_help_in_a_fresh_pipe`, `short_aliases_in_a_fresh_pipe` and `missing_model_value_in_a_fresh_pipe` on `p01/w1-p01-root-help-and-parser-error`; all three failed against the stub first. A differential against the pinned comparator, two fresh runs per side for each case at piped EOF, matched stdout, stderr, status and empty directories after the ADR 0001 substitutions and the recorded re-wrap. `--model` matched byte-for-byte, and `--version` still matched. Evidence: `2584e683-08e7-4721-bf0d-54adde3da346`. Unverified: the 10 help rows with undecided identity spans, help on a terminal or at other widths, and every invocation outside the recorded entries. Review and integration are pending.
- 2026-12-06, workflow under owner delegation: verified delivery of the recorded entries (root version, root help, `--model` without a value, `-h`/`-v` alone) on `p01/w1-p01-root-help-and-parser-error` at `a2672e33d73d9890734998d9a7b4f7e154bef07f`. Each Delivery box above is checked because its entry was compared with the pinned comparator under S1 and matched; this is not integration.
  - Commits: `8dfae081a3f6020acdcb0e163dfaa7794c028f80` (clearance), `8d1e63a5e8f0101c32f9e23b0781f31e0d18b6b4` (failing tests), `3b2d371dac3cb89497fe816eb8ba4fefa8aaf379` (implementation), `a2672e33d73d9890734998d9a7b4f7e154bef07f` (differential record). The branch merges C01 wave 1 at `613db982bcb82780cab4793e3cf36a6946f4d209` and builds on the version entry at `ae4adde0453696bf5481c1c76d49124f80e4ccd5`; neither is integrated.
  - Test first: at `8d1e63a` the three new tests failed against the stub for the expected reasons (exit 1 and `ryuzi: unsupported invocation`), and `root_version_in_a_fresh_pipe` passed before and after moving onto `tests/common/mod.rs`. All four pass at `a2672e3`.
  - Checks at `a2672e3`: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` (4/4 in the dev and release profiles) pass.
  - Parity, evidence `daa662b4-2a82-4bef-a525-e250e7ea9a90`: 90 runs of `--help`, `-h`, `--version`, `-v` and `--model` on the comparator and on Ryuzi debug and release builds, two fresh runs each under three environment and home layouts, at piped EOF with a scrubbed environment, the loopback proxy and no credentials. All 770 checks passed: stdout and stderr bytes after only the fixture normalizations (ADR 0001 substitutions and the recorded re-wrap for help; version and display name for `--version`/`-v`), exit status, empty observed directories, one process per run with none left after exit, no proxy connection, run-to-run stability, and short forms byte-identical to their long forms. The comparator hash was unchanged before the first and after the last probe. The implementer's differential `2584e683-08e7-4721-bf0d-54adde3da346` also ended ALL MATCH.
  - Review: Standards approved and Spec approved with no blocking finding. Minor follow-ups for a later cycle or the owner: help and version use `print!`/`println!`, so with stdout closed by the reader both exit 101 with Rust panic text on stderr (comparator behavior uncharacterized); [P01.json](../clearances/P01.json) lists only `tests/cli_version.rs`, not `tests/common/mod.rs`; the version line is still formatted in `src/main.rs` rather than the CLI adapter; `cli::help` shares its name with the private `help` module; the root help clearance says other terminal widths stay non-successful, but help on a terminal prints the 80-column layout and exits 0; per-entry clearance file names differ from the `<ID>.json` convention; the two prose edits in `plans/README.md` await owner review; `plans/compatibility-register.md` line 79 has been stale since C01.
  - Unverified: the 10 help rows holding the 11 `identity.undecided` spans (they print the comparator wording but await the owner's decision); help on a terminal, at other widths or in a Windows Terminal session; a reader closing the pipe early; non-UTF-8 argv; file effects outside the observed directories; every invocation outside the recorded entries.
  - Integrated: pending until the owner integrates the branch.
