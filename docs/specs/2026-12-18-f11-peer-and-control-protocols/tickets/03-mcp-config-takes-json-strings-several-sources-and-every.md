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

Ryuzi takes one file only and refuses JSON strings, several files and the entry fields it does not read (`timeout`, `alwaysLoad`, `oauth`, `headersHelper` and others). `tests/fixtures/protocols/mcp-config-forms-print.json` records these forms from 2.1.358. Spec: f11-peer-and-control-protocols R1.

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

- [x] AC1 The behaviour of the reference is recorded: `tests/fixtures/protocols/mcp-config-forms-print.json` holds the forms (a) to (h) of the option (several sources, repeated names, failed entries, every entry field, `${VAR}` and server names), from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given `--mcp-config` with one file and one JSON string, when a print run starts, then both servers start and appear in `system/init`, as the recording of (a) shows. Verify: a test at AS5 with the controlled peer compares the fixture.
- [ ] AC3 Given the forms of (b) and the two sources of (c), then the servers started, the winner for a repeated name and the refusal of a flag with no value equal the recording. Verify: a test at AS1 compares the fixtures.
- [ ] AC4 Given a source that fails as a whole (no such file, a directory, text that is not JSON, or no `mcpServers` object), then the run ends with exit 1, and stderr holds `Error: Invalid MCP configuration:` and one line for each error of every source. No server process starts. Given an entry that fails the server schema, or a reserved name, then the entry is skipped and the run goes on. Print mode writes nothing on stderr for it, and `system/init` carries `mcp_server_errors` with `name`, `type` and `message`. Given any other server name of (h), such as `my server`, then the server starts. All texts equal the recording (cases `b-*`, `d-*` and `h-*`). Verify: a test at AS1 compares the fixture, and for a run that ends with the error it checks that no peer log file exists.
- [ ] AC5 Given one entry for each field listed in Interfaces, then each is read and kept, and the run starts as the recording of (f) shows. Verify: a test at AS1 compares the fixture, and a unit test of the parsed configuration checks the kept values.
- [ ] AC6 Given `${VAR}` and `${VAR:-default}` in a stdio entry, then they expand as the recording of (g) shows. Verify: a test at AS1 compares the fixture.
- [ ] AC7 The tests that pin the refusals, `inline`, `several` and the forms `equals`, `repeated`, `missing` and `name` of `invalid_config_options` in `apps/cli/tests/common/mcp.rs`, are replaced by the cases above. Verify: the cases are gone or compare the recording, and `cargo test --test tool_loop mcp::` passes.
- [ ] AC8 The ledger row of R1 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records. Servers come from `tools/mcp-peer` (AS5). The tests of `apps/cli/tests/common/mcp.rs` are a module of the `tool_loop` test target, so they run with `cargo test --test tool_loop mcp::`.

## Edge cases to pin

- A value of the option that is empty or only spaces is dropped after trimming. When no value is left, the run starts with no server (cases `b-empty-value-alone`, `b-spaces-alone` and `b-equals-empty`).
- The `--mcp-config=<value>` form takes one value only (case `b-equals-then-value`). A flag with no value at the end is `error: option '--mcp-config <configs...>' argument missing`. A flag followed by another flag takes that flag as a file path (case `b-no-value-before-flag`).
- A repeated name takes the last entry and keeps the first place in `system/init`. A later entry that fails does not remove an earlier one (cases `c-*`).
- The reserved names that are skipped are `workspace`, `claude-in-chrome`, `computer-use` and `__proto__` (case `h-reserved`).
- A wrong value in `request_timeout_ms`, `displayName`, `role` or `orgMaxPermission` does not fail the entry (cases `f-all-fields` and `e-soft-values`).
- A variable that is not set and has no default stays as written, in `command`, `args`, `env`, `url` and `headers` (cases `g-*`).
- The interactive start shows no warning for a skipped entry, and `/mcp` does not list it (case `i-skipped`). A source that fails ends the start with the same text as print mode (case `i-fatal`).

## Scope

Owns: mcp/config.
Touches shared: none.
Out of scope: the `streamable-http` and `ws` type names (the tickets of R7 and R9), what each field does after it is read, starting an `sse` or `ws` entry that a file declares, in print mode or the shell (08, 09), and the refusal of a server whose tool names collide (the ticket of R17).

## Open questions

None.
