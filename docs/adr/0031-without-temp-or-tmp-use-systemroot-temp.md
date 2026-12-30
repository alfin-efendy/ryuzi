# 0031. Without TEMP or TMP, put the temporary root under SystemRoot, else windir

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation, as an owner ruling
- Kind: parity, from static reading until the CLI-arguments characterization measures it
- Deviates from reference: no
- Spec: none
- Amends: 0019
- Amended by: 0033
- Superseded by: none

## Context

Source: D28 in the wave 6 report. It amends [ADR 0019](0019-leave-at-most-an-empty-ryuzi-temporary-directory.md)'s fallback.

ADR 0019 has Ryuzi read `RYUZI_TMPDIR`, then TEMP, then TMP, the comparator's measured order ([temporary-directory order](../../tests/fixtures/print/temporary-directory-order.json), evidence `6452795d-8e60-4163-ac56-e7107315e2ec`). It left the case with neither TEMP nor TMP set unmeasured. In that case, the print-result ticket's lookup (`crates/ryuzi-engine/src/adapters/output/temporary.rs`) falls back to Rust's `std::env::temp_dir()`. On Windows that function reads TMP, then TEMP, then USERPROFILE, then the Windows directory (Rust documentation; `GetTempPath2`), so Ryuzi's `ryuzi/` would land in the home directory.

The CLI-arguments characterization's wave 6 recorded the comparator's rule by static reading, in that fixture's `unmeasured` entry (evidence `66118c2d-87cd-4144-91c5-97712b3e6677`). The temporary root comes from the runtime's `os.tmpdir()`, whose Windows rule the executable embeds:

1. TEMP, then TMP, with an empty value counting as unset;
2. otherwise `SystemRoot`, else `windir`, followed by `\temp`;
3. with neither of those set either, the relative path `undefined\temp`.

The CLI-arguments characterization did not run the case. Every probe sets `SystemRoot` to the Windows directory, because the socket layer needs it for the case's loopback request. The run would then create `claude/` in the machine-wide Windows temp directory, outside the per-run directories.

## Decision

- **Measurement.** The CLI-arguments characterization measures the case with `SystemRoot` and `windir` pointed into the run's own directories, and states that as a run condition. No disposable machine is needed. The cases are:
  - both set, to different directories;
  - `windir` alone;
  - neither set.

  The fixture records whether a missing `temp` directory is created. If the changed `SystemRoot` stops the loopback request, the fixture records that too; where `claude/` appears is still the result.
- **Ryuzi follows the static reading now.** On Windows, without `RYUZI_TMPDIR`, TEMP or TMP, Ryuzi uses `SystemRoot`, else `windir`, joined with `temp`, and creates `ryuzi/` there. It no longer calls `std::env::temp_dir()`, so it never falls back to USERPROFILE. An empty value counts as unset, as in step 1.
- **With neither `SystemRoot` nor `windir` set, Ryuzi creates no `ryuzi/`.** The comparator's `undefined\temp` comes from turning a missing value into text, so Ryuzi does not copy it. ADR 0019 allows at most an empty `ryuzi/`, so creating none stays within it. The CLI-arguments characterization's [fixture](../../tests/fixtures/print/temporary-root-without-temp-or-tmp.json) (evidence `09c4fbb8-7b62-4387-b3e0-884107ebd033`) confirms `undefined\temp`: the comparator creates `undefined/temp/claude/` in the working directory. [ADR 0033](0033-without-any-temporary-root-variable-create-none.md) (D30) keeps Ryuzi's choice as a deliberate difference. Ryuzi never creates that path, creates no temporary directory, and an operation that needs one fails with one stderr line naming TEMP, TMP, `SystemRoot` and `windir`.

Rationale: where `ryuzi/` appears after exit is part of ADR 0019's contract, and the static reading names one place for the comparator's `claude/`. The USERPROFILE fallback would put Ryuzi's directory in the user's home, where the comparator puts nothing. Following the static reading now costs one lookup, and the measurement confirms or corrects it. Pointing `SystemRoot` and `windir` into the run's directories keeps the probe inside its own folders. It does change the run's environment, so the fixture states that as a condition.

## Options not chosen

None recorded.

## Consequences

- ADR 0019's lookup bullet and its first Consequence point here.
- The print-result ticket's next cycle changes the lookup's fallback in `crates/ryuzi-engine/src/adapters/output/temporary.rs` and adds a test for each step. The workspace-trust ticket's interactive launch shares the lookup. The entry's contract is this ADR with the fixture's static reading, so the cycle may be cleared now ([ADR 0029](0029-clear-a-ticket-on-its-own-prerequisites.md)).
- The CLI-arguments characterization's wave 6 entry 6 is no longer blocked, and wave 7's the CLI-arguments characterization measures it under the condition above. Once that fixture exists, an owner edit cites it here and in ADR 0019. If the measurement contradicts the static reading, Ryuzi follows the measurement. Owner edit, 2026-12-08: the fixture exists, and every case agrees with the static reading. The print-result ticket's differential `d4fb661c-0cc5-4c22-a7cc-e4520c67f8ff` and parity check `a4dd3062-908e-4752-aa4f-54f938542bc1` compared Ryuzi with it, and ADR 0033 settles the case without `SystemRoot` or `windir`.
- The [compatibility register](../specs/2026-12-18-f01-cli-and-print/research/register.md) points here from the temporary-directory rows.
- Platforms other than Windows are outside this decision.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
