# 0024. Map only CLAUDE_CODE_TMPDIR to RYUZI_TMPDIR

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation, as an owner ruling
- Kind: parity
- Deviates from reference: no
- Spec: none
- Amends: 0004
- Amended by: none
- Superseded by: none

## Context

Source: D22 in the wave 5 report. It corrects the temporary-directory mapping of [ADR 0004](0004-own-profile-and-environment-namespace.md).

ADR 0004 maps both `CLAUDE_CODE_TMPDIR` and `CLAUDE_TMPDIR` to `RYUZI_TMPDIR`, from static reading. [ADR 0019](0019-leave-at-most-an-empty-ryuzi-temporary-directory.md) makes `RYUZI_TMPDIR` replace the temporary directory root. The CLI-arguments characterization's [temporary-directory order](../../tests/fixtures/print/temporary-directory-order.json) (evidence `6452795d-8e60-4163-ac56-e7107315e2ec`) then set each variable with TEMP and TMP pointing at other directories:

- With `CLAUDE_CODE_TMPDIR` set, `claude/` is created directly under it, and TEMP and TMP stay empty.
- With `CLAUDE_TMPDIR` set, `claude/` stays under TEMP, and the `CLAUDE_TMPDIR` directory stays empty.
- With both set, `claude/` goes under `CLAUDE_CODE_TMPDIR`, and the `CLAUDE_TMPDIR` directory stays empty.

By static reading, `CLAUDE_TMPDIR` reaches only the environment of the comparator's shell commands. The sandbox sets a sandboxed command's `TMPDIR` from `CLAUDE_CODE_TMPDIR`, else `CLAUDE_TMPDIR`, else `/tmp/claude`, and the shell tool sets `CLAUDE_TMPDIR` for the commands it runs when it is not already set. The print-result ticket reads only `RYUZI_TMPDIR` for the root (`crates/ryuzi-engine/src/adapters/output/temporary.rs`), which matches the fixture.

## Decision

- `RYUZI_TMPDIR` is the counterpart of `CLAUDE_CODE_TMPDIR` only. It replaces the temporary directory root, as ADR 0019 says.
- `CLAUDE_TMPDIR` leaves ADR 0004's mapping. It has no counterpart for the temporary root, and Ryuzi never reads it (ADR 0004).
- The shell tool's own temporary directory gets a Ryuzi counterpart only if Ryuzi offers that setting. The M4 ticket that implements the shell environment, the owned-process ticket, names it in the `RYUZI_` namespace in its clearance, after the comparator's use has been characterized.

Rationale: a variable that does not move the comparator's root must not move Ryuzi's, and one name cannot stand for two variables that do different things. ADR 0004 took both names from static reading before any fixture set them. Whether Ryuzi's shell tool needs such a setting at all depends on the shell environment Ryuzi offers, which M4 decides.

## Options not chosen

None recorded.

## Consequences

- ADR 0004's consequence on the temporary-directory variables names `CLAUDE_CODE_TMPDIR` alone and points here.
- The print-result ticket's code and tests need no change: the root comes from `RYUZI_TMPDIR`, then TEMP, then TMP. In the print-result ticket's parity check, `CLAUDE_TMPDIR` passed unchanged to both programs moved neither root.
- What the comparator's shell commands see in `TMPDIR` and `CLAUDE_TMPDIR` is known by static reading only. No fixture runs a shell command with either set.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
