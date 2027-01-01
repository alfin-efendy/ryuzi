---
id: f11-peer-and-control-protocols/03
type: story
title: "--mcp-config takes JSON strings, several sources and every entry field"
status: ready-for-agent
blocked_by: []
covers: [R1]
areas: [mcp/config]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: --mcp-config takes JSON strings, several sources and every entry field

## Outcome

`--mcp-config` loads servers from several JSON files and JSON strings at once, reads every entry field the reference reads for the transports Ryuzi starts, and checks each entry against the server schema before any server starts. Demo path: run a print turn with one file and one JSON string and read `mcp_servers` in `system/init`.

## Why

Ryuzi takes one file only and refuses JSON strings, several files and the entry fields it does not read (`timeout`, `alwaysLoad`, `oauth`, `headersHelper` and others). No fixture records these forms, so this ticket records them first. Spec: f11-peer-and-control-protocols R1.

## Interfaces

Consumes (exists at this ticket's base):
- The reader of the file, `config` in `crates/ryuzi-engine/src/adapters/output/mcp.rs`, and the option parsers of `apps/cli/src/adapters/input/cli.rs` (existing). The option is one option of the reference, `--mcp-config <configs...>`, so the print parser and the shell's launch parser both take the new forms.
Produces:
- A parsed `--mcp-config` entry, validated against the server schema before any server starts, with the fields below per `type`. These are the reference's schemas (`chunk-w5hzhzjk.js`). Tickets 07, 08, 09 and 10 build on them: they read `type`, `url`, `headers` and `headersHelper`.
  - `stdio` (the `type` may be left out): `type`, `command` (not empty), `args` (strings, none by default), `env` (string values), `timeout`, `alwaysLoad`, `bareElicitationCapability`, `role`.
  - `sse` and `http`: `type`, `url`, `headers`, `headersHelper`, `oauth` (`clientId`, `callbackPort`, `authServerMetadataUrl`, `scopes`), `timeout`, `request_timeout_ms`, `tools`, `alwaysLoad`, `displayName`, `bareElicitationCapability`, `discoveryCache`, `role`, `toolPermissions`, `orgMaxPermission`.
  - The reading only keeps a field. What a field does is the work of the ticket that owns it: `timeout`, `request_timeout_ms` and `discoveryCache` (12), `headersHelper` (10), `oauth` (20), `alwaysLoad`, `tools` and `toolPermissions` (53), and `bareElicitationCapability` (60). `role`, `displayName` and `orgMaxPermission` are set only by the vendor's connectors and hosts (R34, R55), so this ticket keeps their values and nothing reads them.
  - `oauth.xaa` is an unknown member: 2.1.352 removed it with the whole XAA sign-in (R24, withdrawn).

## Acceptance criteria

- [ ] AC1 The reference's behaviour for these `--mcp-config` forms is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder: (a) one file and one JSON string in the same option; (b) several values after one flag, the flag repeated, the `--mcp-config=<value>` form, and the flag with no value; (c) two sources that declare the same server name; (d) an entry that fails its schema, once alone and once beside a valid entry; (e) an entry with a field the schema does not name; (f) one entry for each field listed in Interfaces; (g) `${VAR}` and `${VAR:-default}` in a stdio entry's `command`, `args` and `env`; (h) a server name with a space or another character outside letters, digits, `_` and `-`, which Ryuzi refuses today (`name` in `invalid_config_options`). The servers are stdio probes of the harness on loopback. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--mcp-config` with one file and one JSON string, when a print run starts, then both servers start and appear in `system/init`, as the recording of (a) shows. Verify: a test at AS5 with the controlled peer compares the fixture.
- [ ] AC3 Given the forms of (b) and the two sources of (c), then the servers started, the winner for a repeated name and the refusal of a flag with no value equal the recording. Verify: a test at AS1 compares the fixtures.
- [ ] AC4 Given an entry that fails the server schema, or a server name of (h), then stderr and the exit status equal the recording of (d), (e) and (h), and the diagnostic is written before any server process starts. The reference does this by static reading: a source that fails as a whole ends the run with `Error: Invalid MCP configuration: <path>: <message>`, and a failed entry of a valid source is skipped with `<n> MCP server(s) skipped due to invalid config:` (`chunk-8wnzpmd9.js`). Verify: a test at AS1 compares the fixtures, and for a run that ends with the error it checks that no peer log file exists.
- [ ] AC5 Given one entry for each field listed in Interfaces, then each is read and kept, and the run starts as the recording of (f) shows. Verify: a test at AS1 compares the fixture, and a unit test of the parsed configuration checks the kept values.
- [ ] AC6 Given `${VAR}` and `${VAR:-default}` in a stdio entry, then they expand as the recording of (g) shows. Verify: a test at AS1 compares the fixture.
- [ ] AC7 The tests that pin the refusals, `inline`, `several` and the forms `equals`, `repeated`, `missing` and `name` of `invalid_config_options` in `apps/cli/tests/common/mcp.rs`, are replaced by the cases above. Verify: the cases are gone or compare the recording, and `cargo test --test tool_loop mcp::` passes.
- [ ] AC8 The ledger row of R1 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records. Servers come from `tools/mcp-peer` (AS5). The tests of `apps/cli/tests/common/mcp.rs` are a module of the `tool_loop` test target, so they run with `cargo test --test tool_loop mcp::`.

## Edge cases to pin

- A value of the option that is empty or only spaces: the reference trims each value and drops the empty ones (`chunk-8wnzpmd9.js`). The recording of (b) includes it.

## Scope

Owns: mcp/config.
Touches shared: none.
Out of scope: the `streamable-http` and `ws` type names (the tickets of R7 and R9), what each field does after it is read, starting an `sse` or `ws` entry that a file declares, in print mode or the shell (08, 09), and the refusal of a server whose tool names collide (the ticket of R17).

## Open questions

None.
