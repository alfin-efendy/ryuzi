---
id: f11-peer-and-control-protocols/24
type: story
title: "mcp add takes its environment, headers and sign-in options"
status: ready-for-agent
blocked_by: [21]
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

These options are not parsed, and the options are read only in one fixed order before the name (`parse` in `apps/cli/src/adapters/input/cli/mcp.rs`). A client secret is a peer credential, so it goes to the protected store and never to a settings file (ADR 0050, part 3). Spec: f11-peer-and-control-protocols R25.

## Interfaces

Consumes (exists at this ticket's base):
- `per-server sign-in state in the protected store of ADR 0050` (from 21): the secret saved by `--client-secret` is kept under the server's scope in that store.
- The code and tests of the executable as they stand, with `mcp add` and its fixture replays in `apps/cli/tests/cli_mcp.rs` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `mcp add` is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. Each step is one print-mode run of the harness, as `tests/fixtures/protocols/mcp-cli-add-list-get-remove.json` records them. The cases are: (a) each of `-e KEY=value` (once and with several values), `-t stdio`, `-t http`, `-t sse`, `--transport streamable-http`, `--client-id`, `--callback-port` and `--client-secret` with `MCP_CLIENT_SECRET` set, on a stdio server and on an HTTP server; (b) the options before the name, between the name and the command, and after the command; (c) `-e` with a value that has no `=`, an unknown `-t` value, `--callback-port` 0, 70000 and `abc`, and `--client-secret` with no `--client-id`; (d) `--client-secret` with `MCP_CLIENT_SECRET` unset and stdin not a terminal; (e) a stdio server with `--client-id` or `--client-secret`, and a command that starts with `http://` or ends in `/sse` or `/mcp` with no `-t`. (f) `--client-secret` with `MCP_CLIENT_SECRET` unset on the terminal of the harness, with a typed secret, an empty one and Ctrl+C; (g) `mcp xaa` and `mcp add --xaa`, which 2.1.352 removed. The recording says where the profile keeps the client secret. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each option of case (a), then stdout, stderr, exit status and the entry written to the scope equal the recording. For stdio the entry holds `type`, `command`, `args` and `env`. For HTTP and SSE a `--client-id` or `--callback-port` is written as the `oauth` member, as the reference does. The recorded messages are compared with `claude` in command hints replaced by `ryuzi` (ADR 0003). `MCP_CLIENT_SECRET` keeps its name (ADR 0004). Verify: a test at AS1 compares the fixtures.
- [ ] AC3 Given the options of case (b) in any order around the name and the command, then they are read as recorded, including the refusal that case (b) records for a variadic option placed before the name. Verify: a test at AS1 compares the fixtures.
- [ ] AC4 Given the invalid values of case (c), and the cases (d) and (e), then stderr and exit status equal the recording, and no file changes when the run fails. Verify: a test at AS1 compares the fixtures.
- [ ] AC5 Given `--client-secret` with `--client-id`, then the secret is saved in the protected store under the server's scope and appears in no file under the profile or the workspace. Verify: a test at AS1 reads every file of the profile and the workspace after the run and finds no secret, and a unit test reads the store.
- [ ] AC6 The replays of `mcp add` in `apps/cli/tests/cli_mcp.rs` still pass, and the tests that pin a refusal of a form this ticket builds are replaced by AC2 to AC4. Verify: `cargo test --test cli_mcp` passes.
- [ ] AC7 The ledger row of R25 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC8 Given case (f), then the prompt `Enter OAuth client secret: ` takes the secret without showing it, and an empty one and Ctrl+C end as recorded with no file changed. Verify: a test at AS2 compares the fixture and looks for the secret on the screen.
- [ ] AC9 Given case (g), then `mcp xaa` and `--xaa` are answered as an unknown command and an unknown option, and the word `xaa` is gone from `apps/cli/src/adapters/input/cli/hidden.rs`. Verify: a test at AS1 compares the fixture.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, stderr, the exit status and the settings files. A unit test of the store for AC5.

## Scope

Owns: cli/mcp-add.
Touches shared: the `mcp` parser (`Command` and `parse` in `apps/cli/src/adapters/input/cli/mcp.rs`), which tickets 25 to 28 also change.
Out of scope: `--web` (R34, deferred), whether `mcp add` prints a secret header (59), the refusal of a name or a server by managed policy (ticket 29), and the sign-in that reads the saved secret (tickets 20 and 21).

## Open questions

None.
