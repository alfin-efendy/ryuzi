# Embed the build commit and print it with --version --verbose

Accepted 2026-12-06 under owner delegation. Source: D10 in the [wave 2](../../.scratch/full-product/waves/w2.md#decisions) report. Kind: parity.

The comparator answers `--version --verbose`, `-v --verbose` and `-V --verbose` with the version line, then `Commit: ` and the 40-character lowercase hexadecimal build commit, each ending in LF. `--verbose --version` prints the version line only ([version verbose](../../fixtures/cli/version-verbose.json)). By static reading, a build that records no commit prints no commit line. No decision said whether a Ryuzi build records its commit.

The build embeds the full git commit, and `--version --verbose` prints `Commit: <40 hex>` exactly as the comparator does. A build made without git metadata omits the line.

## Consequences

- `-v --verbose` and `-V --verbose` give the same bytes, and `--verbose --version` prints the version line only, as in the fixture.
- Tests compare the form (`Commit: `, 40 lowercase hexadecimal characters and LF) and the line's absence in a build without git metadata, not a fixed value.
- A later P01 cycle implements it.
