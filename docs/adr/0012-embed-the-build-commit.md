# 0012. Embed the build commit and print it with --version --verbose

- Status: accepted
- Date: 2026-12-06
- Decided by: under owner delegation
- Kind: parity.
- Deviates from reference: no
- Spec: none
- Amends: none
- Amended by: none
- Superseded by: none

## Context

The comparator answers `--version --verbose`, `-v --verbose` and `-V --verbose` with the version line, then `Commit: ` and the 40-character lowercase hexadecimal build commit, each ending in LF. `--verbose --version` prints the version line only ([version verbose](../../tests/fixtures/cli/version-verbose.json)). By static reading, a build that records no commit prints no commit line. No decision said whether a Ryuzi build records its commit.

## Decision

The build embeds the full git commit, and `--version --verbose` prints `Commit: <40 hex>` exactly as the comparator does. A build made without git metadata omits the line.

## Options not chosen

None recorded.

## Consequences

- `-v --verbose` and `-V --verbose` give the same bytes, and `--verbose --version` prints the version line only, as in the fixture.
- Tests compare the form (`Commit: `, 40 lowercase hexadecimal characters and LF) and the line's absence in a build without git metadata, not a fixed value.
- A later cycle of the CLI query work implements it.

## Evidence

Source: D10 in the wave 2 report.
