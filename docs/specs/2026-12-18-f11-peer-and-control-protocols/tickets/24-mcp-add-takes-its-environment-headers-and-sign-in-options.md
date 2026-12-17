---
id: f11-peer-and-control-protocols/24
type: story
title: "mcp add takes its environment, headers and sign-in options"
status: ready-for-agent
blocked_by: []
covers: [R25]
areas: [cli/mcp-add]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: mcp add takes its environment, headers and sign-in options

## Outcome

`mcp add` parses `-e`, `--client-id`, `--client-secret`, `--callback-port`, `-t` and `--transport stdio`, and reads its options in any order. Demo path: run `mcp add -e KEY=value name command` and read the settings file.

## Why

These options are not parsed, and the options are read only in one fixed order before the name. Spec: f11-peer-and-control-protocols R25.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `mcp add` with each of the options, in different orders is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each of `-e`, `--client-id`, `--client-secret`, `--callback-port`, `-t` and `--transport stdio`, then the written entry equals the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given the options after the name and before the command, then they are read as recorded. Verify: a test at AS1.
- [ ] AC4 The existing cases in `tests/cli_mcp.rs` still pass. Verify: `cargo test --test cli_mcp` passes.
- [ ] AC5 The ledger row of R25 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records.

## Scope

Owns: cli/mcp-add.
Touches shared: none.
Out of scope: `--xaa` (the ticket of R24).

## Open questions

None.
